use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::rc::Rc;

use astahrust_model::{
    Association, Attribute, Class, Diagram, DiagramKind, Element, ElementKind, Fact, Figure, Model,
    Operation, Package,
};

mod archive;
mod docx;
mod graph;
mod inventory;
mod ser;
mod store;

pub use docx::extract_docx;
pub use store::{
    add_diagram, add_edge, add_node, create_project, delete_diagram, delete_element, layout_diagram, load_project,
    save_project, set_label,
};

pub use archive::{extract_install, ClassSummary, InstallExtract, StoredFile, TextFile};
pub use graph::{open_graph, ExtractedGraph, GraphField, GraphNode, GraphValue};
pub use inventory::{plugin_entries, JarEntry};

use ser::{annotation_objects, field_obj, field_str, simple_class_name, Obj};

#[derive(Debug)]
pub struct ProjectError {
    pub message: String,
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ProjectError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRecord {
    pub file_name: String,
    pub symbolic_name: String,
    pub version: String,
}

pub fn read_plugins(dir: &Path) -> Result<Vec<PluginRecord>, ProjectError> {
    let mut records = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|err| ProjectError {
        message: format!("failed to read plugin directory {}: {err}", dir.display()),
    })?;
    for entry in entries {
        let entry = entry.map_err(|err| ProjectError {
            message: format!("failed to read plugin entry: {err}"),
        })?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("jar") {
            continue;
        }
        let file = File::open(&path).map_err(|err| ProjectError {
            message: format!("failed to open {}: {err}", path.display()),
        })?;
        let mut archive = zip::ZipArchive::new(file).map_err(|err| ProjectError {
            message: format!("failed to read plugin jar: {err}"),
        })?;
        let mut manifest = archive
            .by_name("META-INF/MANIFEST.MF")
            .map_err(|err| ProjectError {
                message: format!("plugin jar has no manifest: {err}"),
            })?;
        let mut text = String::new();
        manifest.read_to_string(&mut text).map_err(|err| ProjectError {
            message: format!("failed to read plugin manifest: {err}"),
        })?;
        let headers = manifest_headers(&text);
        records.push(PluginRecord {
            file_name: path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_string(),
            symbolic_name: headers
                .get("Bundle-SymbolicName")
                .cloned()
                .unwrap_or_default(),
            version: headers.get("Bundle-Version").cloned().unwrap_or_default(),
        });
    }
    records.sort_by(|left, right| left.file_name.cmp(&right.file_name));
    Ok(records)
}

fn manifest_headers(text: &str) -> std::collections::BTreeMap<String, String> {
    let mut headers = std::collections::BTreeMap::new();
    let mut current: Option<(String, String)> = None;
    for line in text.lines() {
        if line.starts_with(' ') {
            if let Some((_, value)) = current.as_mut() {
                value.push_str(line.trim());
            }
            continue;
        }
        if let Some((key, value)) = current.take() {
            headers.insert(key, value);
        }
        if let Some((key, value)) = line.split_once(':') {
            current = Some((key.trim().to_string(), value.trim().to_string()));
        }
    }
    if let Some((key, value)) = current {
        headers.insert(key, value);
    }
    headers
}

pub(crate) fn read_entity_store(path: &Path) -> Result<Vec<u8>, ProjectError> {
    let file = File::open(path).map_err(|err| ProjectError {
        message: format!("failed to open {}: {err}", path.display()),
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| ProjectError {
        message: format!("failed to read asta zip: {err}"),
    })?;
    let mut entry = archive.by_name("EntityStore").map_err(|err| ProjectError {
        message: format!("asta archive has no EntityStore member: {err}"),
    })?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).map_err(|err| ProjectError {
        message: format!("failed to inflate EntityStore: {err}"),
    })?;
    Ok(bytes)
}

pub fn open_asta(path: &Path) -> Result<Model, ProjectError> {
    let bytes = read_entity_store(path)?;
    let stream = ser::parse_entity_store(&bytes)?;
    Ok(model_from_objects(&stream.objects))
}

fn model_from_objects(objects: &[Rc<Obj>]) -> Model {
    let models: Vec<_> = objects
        .iter()
        .filter(|obj| is_class(obj, "UModelImp"))
        .cloned()
        .collect();
    let packages: Vec<_> = objects
        .iter()
        .filter(|obj| is_package(obj))
        .cloned()
        .collect();
    let classes: Vec<_> = objects
        .iter()
        .filter(|obj| is_classifier(obj))
        .cloned()
        .collect();
    let attributes: Vec<_> = objects
        .iter()
        .filter(|obj| is_class(obj, "UAttributeImp"))
        .cloned()
        .collect();
    let operations: Vec<_> = objects
        .iter()
        .filter(|obj| is_class(obj, "UOperationImp"))
        .cloned()
        .collect();
    let associations: Vec<_> = objects
        .iter()
        .filter(|obj| is_association(obj))
        .cloned()
        .collect();
    let ends: Vec<_> = objects
        .iter()
        .filter(|obj| is_class(obj, "UAssociationEndImp"))
        .cloned()
        .collect();

    let mut model = Model::default();
    if let Some(root) = models
        .iter()
        .find(|obj| namespace_parent(obj).is_none())
        .or(models.first())
    {
        model.name = element_name(root);
        model.definition = element_definition(root);
    }

    let mut stack = Vec::new();
    model.packages = packages
        .iter()
        .filter(|pkg| !parent_is_package(pkg))
        .map(|pkg| {
            build_package(
                pkg,
                &packages,
                &classes,
                &attributes,
                &operations,
                &mut stack,
            )
        })
        .collect();
    model.classes = classes
        .iter()
        .filter(|class| {
            class_parent_package(class).is_none() && class_parent_class(class).is_none()
        })
        .map(|class| build_class(class, &classes, &attributes, &operations, &mut stack))
        .collect();
    model.associations = associations
        .iter()
        .map(|assoc| Association {
            name: element_name(assoc),
            ends: association_ends(assoc, &ends),
        })
        .filter(|assoc| !assoc.name.is_empty())
        .collect();
    attach_unowned_features(&mut model, &classes, &attributes, &operations);
    model.diagrams = diagrams_from(objects);
    model.entities = named_of(objects, "EREntityImp");
    model.use_cases = named_of(objects, "UUseCaseImp");
    model.data_flow_nodes = objects
        .iter()
        .filter(|obj| is_data_flow_node(obj))
        .map(|obj| element_name(obj))
        .filter(|name| !name.is_empty())
        .collect();
    model.data_flow_nodes.sort();
    model.data_flow_nodes.dedup();
    model.elements = elements_from(objects);
    model.figures = figures_from(objects);
    model.facts = facts_from(objects);
    model
}

fn facts_from(objects: &[Rc<Obj>]) -> Vec<Fact> {
    let mut facts = Vec::new();
    for obj in objects {
        let simple = simple_class_name(&obj.class_name);
        if is_runtime_object(simple) || already_extracted(obj) {
            continue;
        }
        let name = element_label(obj);
        let mut detail = endpoint_label(obj);
        if detail.is_empty() {
            detail = linked_name(obj, "namespace");
            let owned = linked_name(obj, "ownedElement");
            if !owned.is_empty() {
                detail = if detail.is_empty() {
                    owned
                } else {
                    format!("{detail} -> {owned}")
                };
            }
        }
        if name.is_empty() && detail.is_empty() && field_str(obj, "id").is_none() {
            continue;
        }
        facts.push(Fact {
            class_name: simple.to_string(),
            name: if name.is_empty() {
                field_str(obj, "id").unwrap_or_default()
            } else {
                name
            },
            detail,
        });
    }
    facts.sort_by(|left, right| {
        left.class_name
            .cmp(&right.class_name)
            .then(left.name.cmp(&right.name))
            .then(left.detail.cmp(&right.detail))
    });
    facts.dedup();
    facts
}

fn already_extracted(obj: &Obj) -> bool {
    let simple = simple_class_name(&obj.class_name);
    element_kind(&obj.class_name).is_some()
        || diagram_kind(&obj.class_name, &element_name(obj)).is_some()
        || simple.ends_with("Presentation")
        || is_classifier(obj)
        || is_package(obj)
        || is_association(obj)
        || is_class(obj, "UAttributeImp")
        || is_class(obj, "UOperationImp")
        || is_class(obj, "UAssociationEndImp")
        || is_class(obj, "EREntityImp")
        || is_class(obj, "UUseCaseImp")
        || is_class(obj, "UModelImp")
}

fn is_runtime_object(simple: &str) -> bool {
    matches!(
        simple,
        "HashMap"
            | "HashSet"
            | "LinkedHashMap"
            | "ArrayList"
            | "Integer"
            | "Long"
            | "Double"
            | "EntityRoot"
            | "ModelManageInfo"
    ) || simple.ends_with("Kind")
}

fn figures_from(objects: &[Rc<Obj>]) -> Vec<Figure> {
    let mut figures = Vec::new();
    for obj in objects {
        let kind = simple_class_name(&obj.class_name);
        if !kind.ends_with("Presentation") {
            continue;
        }
        let Some(point) = field_obj(obj, "location") else {
            continue;
        };
        let Some(x) = ser::field_f64(&point, "x") else {
            continue;
        };
        let Some(y) = ser::field_f64(&point, "y") else {
            continue;
        };
        figures.push(Figure {
            kind: kind.to_string(),
            id: field_str(obj, "id").unwrap_or_default(),
            name: element_label(obj),
            x,
            y,
            width: ser::field_f64(obj, "width").unwrap_or(0.0),
            height: ser::field_f64(obj, "height").unwrap_or(0.0),
            points: ser::field_points(obj, "points"),
        });
    }
    figures.sort_by(|left, right| {
        left.kind
            .cmp(&right.kind)
            .then(left.id.cmp(&right.id))
            .then(left.name.cmp(&right.name))
    });
    figures
}

fn elements_from(objects: &[Rc<Obj>]) -> Vec<Element> {
    let mut elements = Vec::new();
    for obj in objects {
        let Some(kind) = element_kind(&obj.class_name) else {
            continue;
        };
        let name = element_label(obj);
        if name.is_empty() {
            continue;
        }
        let detail = element_detail(obj);
        elements.push(Element { kind, name, detail });
    }
    elements.sort_by(|left, right| {
        left.kind
            .cmp(&right.kind)
            .then(left.name.cmp(&right.name))
            .then(left.detail.cmp(&right.detail))
    });
    elements.dedup();
    elements
}

fn element_kind(class_name: &str) -> Option<ElementKind> {
    match simple_class_name(class_name) {
        "UIncludeImp" => Some(ElementKind::UseCaseInclude),
        "UExtendImp" => Some(ElementKind::UseCaseExtend),
        "UExtensionPointImp" => Some(ElementKind::ExtensionPoint),
        "ERAttributeImp" => Some(ElementKind::ErAttribute),
        "ERRelationshipImp" => Some(ElementKind::ErRelationship),
        "UMessageImp" => Some(ElementKind::Message),
        "UClassifierRoleImp" => Some(ElementKind::Lifeline),
        "UInteractionUseImp" => Some(ElementKind::InteractionUse),
        "UCombinedFragmentImp" => Some(ElementKind::CombinedFragment),
        "UStateImp" | "USimpleStateImp" | "UFinalStateImp" | "UCompositeStateImp"
        | "UActionStateImp" | "USubactivityStateImp" | "USubmachineStateImp" => {
            Some(ElementKind::State)
        }
        "UTransitionImp" => Some(ElementKind::Transition),
        "UActionImp" => Some(ElementKind::Action),
        "UPartitionImp" => Some(ElementKind::Partition),
        "UPseudostateImp" => Some(ElementKind::Pseudostate),
        "UObjectFlowStateImp" => Some(ElementKind::ObjectFlow),
        "UComponentImp" => Some(ElementKind::Component),
        "UArtifactImp" => Some(ElementKind::Artifact),
        "UNodeImp" => Some(ElementKind::Node),
        "UPortImp" => Some(ElementKind::Port),
        "UConnectorImp" => Some(ElementKind::Connector),
        "UUsageImp" => Some(ElementKind::Usage),
        "UGeneralizationImp" => Some(ElementKind::Generalization),
        "UDependencyImp" => Some(ElementKind::Dependency),
        "JUStereotypeImp" | "UStereotypeImp" => Some(ElementKind::Stereotype),
        "UCommentImp" => Some(ElementKind::Comment),
        "UConstraintImp" => Some(ElementKind::Constraint),
        "UGuardImp" => Some(ElementKind::Guard),
        "UEventImp" => Some(ElementKind::Event),
        "RequirementPresentation" => Some(ElementKind::Requirement),
        "MMTopicPresentation" => Some(ElementKind::MindMapTopic),
        "MMLinkPresentation" => Some(ElementKind::MindMapLink),
        "UTaggedValueImp" => Some(ElementKind::TaggedValue),
        "ERRelationshipEndImp" => Some(ElementKind::ErRelationshipEnd),
        _ => None,
    }
}

fn element_label(obj: &Obj) -> String {
    if simple_class_name(&obj.class_name) == "UTaggedValueImp" {
        if let Some(tag) = field_obj(obj, "tag") {
            let key = one_line(string_field(&tag, "body"));
            if !key.is_empty() {
                return key;
            }
        }
    }
    if simple_class_name(&obj.class_name) == "UCombinedFragmentImp" {
        if let Some(operator) = field_obj(obj, "operator") {
            let label = one_line(string_field(&operator, "label"));
            if !label.is_empty() {
                return label;
            }
        }
    }
    if simple_class_name(&obj.class_name) == "ERRelationshipEndImp" {
        let entity = one_line(linked_name(obj, "type"));
        if !entity.is_empty() {
            return entity;
        }
    }
    if simple_class_name(&obj.class_name) == "MMLinkPresentation" {
        let id = field_str(obj, "id").unwrap_or_default();
        if !id.is_empty() {
            return id;
        }
    }
    let named = one_line(element_name(obj));
    if !named.is_empty() {
        return named;
    }
    for field in ["text", "body", "label", "condition"] {
        let value = one_line(string_field(obj, field));
        if !value.is_empty() {
            return value;
        }
    }
    if let Some(model) = field_obj(obj, "model") {
        let name = one_line(element_name(&model));
        if !name.is_empty() {
            return name;
        }
    }
    one_line(endpoint_label(obj))
}

fn one_line(text: String) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn element_detail(obj: &Obj) -> String {
    if simple_class_name(&obj.class_name) == "UTaggedValueImp" {
        if let Some(value) = field_obj(obj, "value") {
            let body = one_line(string_field(&value, "body"));
            if !body.is_empty() {
                return body;
            }
        }
    }
    if let Some(navigable) = field_str(obj, "navigableType") {
        if !navigable.is_empty() {
            return navigable;
        }
    }
    let ends = endpoint_label(obj);
    if !ends.is_empty() && ends != element_name(obj) {
        return ends;
    }
    string_field(obj, "condition")
}

fn endpoint_label(obj: &Obj) -> String {
    for (from, to) in [
        ("addition", "base"),
        ("extension", "base"),
        ("subtype", "supertype"),
        ("client", "supplier"),
    ] {
        let left = linked_name(obj, from);
        let right = linked_name(obj, to);
        if !left.is_empty() || !right.is_empty() {
            return format!("{left} -> {right}");
        }
    }
    String::new()
}

fn linked_name(obj: &Obj, field: &str) -> String {
    let Some(value) = field_obj(obj, field) else {
        return String::new();
    };
    let direct = element_name(&value);
    if !direct.is_empty() {
        return direct;
    }
    list_objects(&value)
        .iter()
        .map(|item| element_name(item))
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn string_field(obj: &Obj, field: &str) -> String {
    if let Some(text) = field_str(obj, field) {
        if !text.is_empty() {
            return text;
        }
    }
    if let Some(child) = field_obj(obj, field) {
        if let Some(text) = field_str(&child, "body") {
            if !text.is_empty() {
                return text;
            }
        }
        let name = element_name(&child);
        if !name.is_empty() {
            return name;
        }
    }
    String::new()
}

fn diagrams_from(objects: &[Rc<Obj>]) -> Vec<Diagram> {
    let mut diagrams = Vec::new();
    for obj in objects {
        let name = element_name(obj);
        let Some(kind) = diagram_kind(&obj.class_name, &name) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        diagrams.push(Diagram { name, kind });
    }
    diagrams.sort_by(|left, right| left.kind.cmp(&right.kind).then(left.name.cmp(&right.name)));
    diagrams.dedup();
    diagrams
}

fn named_of(objects: &[Rc<Obj>], simple: &str) -> Vec<String> {
    let mut names: Vec<_> = objects
        .iter()
        .filter(|obj| is_class(obj, simple))
        .map(|obj| element_name(obj))
        .filter(|name| !name.is_empty())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn diagram_kind(class_name: &str, diagram_name: &str) -> Option<DiagramKind> {
    let simple = simple_class_name(class_name);
    let simple = simple.split('$').next().unwrap_or(simple);
    match simple {
        "UActivityDiagramImp" | "UActivityDiagram" => Some(DiagramKind::Activity),
        "USequenceDiagramImp" | "USequenceDiagram" => Some(DiagramKind::Sequence),
        "UCollaborationDiagramImp" | "UCollaborationDiagram" => Some(DiagramKind::Communication),
        "UStateChartDiagramImp" | "UStateChartDiagram" => Some(DiagramKind::StateMachine),
        "UERDiagramImp" | "UERDiagram" => Some(DiagramKind::EntityRelationship),
        "UTimingDiagramImp" | "UTimingDiagram" => Some(DiagramKind::Timing),
        "UMatrixDiagramImp" | "UMatrixDiagram" => Some(DiagramKind::Matrix),
        "UMindMapDiagramImp" | "UMindMapDiagram" => Some(DiagramKind::MindMap),
        "UDiagramImp" | "UDiagram" => kind_from_title(diagram_name),
        _ => kind_from_class_token(simple).or_else(|| {
            if simple.ends_with("DiagramImp") {
                kind_from_title(diagram_name)
            } else {
                None
            }
        }),
    }
}

fn kind_from_class_token(simple: &str) -> Option<DiagramKind> {
    if simple.contains("DataFlowDiagram") {
        Some(DiagramKind::DataFlow)
    } else if simple.contains("UseCaseDiagram") {
        Some(DiagramKind::UseCase)
    } else if simple.contains("ClassDiagram") {
        Some(DiagramKind::Class)
    } else if simple.contains("ComponentDiagram") {
        Some(DiagramKind::Component)
    } else if simple.contains("DeploymentDiagram") {
        Some(DiagramKind::Deployment)
    } else if simple.contains("RequirementDiagram") {
        Some(DiagramKind::Requirement)
    } else if simple.contains("CompositeStructure") {
        Some(DiagramKind::CompositeStructure)
    } else {
        None
    }
}

fn kind_from_title(name: &str) -> Option<DiagramKind> {
    let title = name.to_ascii_lowercase();
    if title.contains("data flow") || title.contains("dataflow") || title.contains("dfd") {
        Some(DiagramKind::DataFlow)
    } else if title.contains("use case") || title.contains("usecase") {
        Some(DiagramKind::UseCase)
    } else if title.contains("composite") {
        Some(DiagramKind::CompositeStructure)
    } else if title.contains("component") {
        Some(DiagramKind::Component)
    } else if title.contains("deployment") {
        Some(DiagramKind::Deployment)
    } else if title.contains("requirement") {
        Some(DiagramKind::Requirement)
    } else if title.contains("sequence") {
        Some(DiagramKind::Sequence)
    } else if title.contains("activity") || title.contains("flowchart") {
        Some(DiagramKind::Activity)
    } else if title.contains("state") {
        Some(DiagramKind::StateMachine)
    } else if title.contains("mind") {
        Some(DiagramKind::MindMap)
    } else if title.contains("timing") {
        Some(DiagramKind::Timing)
    } else if title.contains("matrix") || title == "crud" {
        Some(DiagramKind::Matrix)
    } else if title.contains("collaboration") || title.contains("communication") {
        Some(DiagramKind::Communication)
    } else if title.starts_with("er ") || title.contains("er diagram") {
        Some(DiagramKind::EntityRelationship)
    } else if title.contains("class") {
        Some(DiagramKind::Class)
    } else {
        None
    }
}

fn is_data_flow_node(obj: &Obj) -> bool {
    let name = simple_class_name(&obj.class_name);
    name.ends_with("ProcessBoxImp")
        || name.ends_with("DataStoreImp")
        || name.ends_with("ExternalEntityImp")
        || (name.contains("DataFlow") && name.ends_with("Imp") && !name.contains("Diagram"))
}

fn build_package(
    pkg: &Rc<Obj>,
    packages: &[Rc<Obj>],
    classes: &[Rc<Obj>],
    attributes: &[Rc<Obj>],
    operations: &[Rc<Obj>],
    stack: &mut Vec<*const Obj>,
) -> Package {
    let ptr = Rc::as_ptr(pkg);
    if stack.contains(&ptr) {
        return Package {
            name: element_name(pkg),
            definition: element_definition(pkg),
            ..Package::default()
        };
    }
    stack.push(ptr);
    let nested = packages
        .iter()
        .filter(|child| namespace_parent(child).is_some_and(|parent| Rc::ptr_eq(&parent, pkg)))
        .map(|child| build_package(child, packages, classes, attributes, operations, stack))
        .collect();
    let owned_classes = classes
        .iter()
        .filter(|class| class_parent_package(class).is_some_and(|parent| Rc::ptr_eq(&parent, pkg)))
        .map(|class| build_class(class, classes, attributes, operations, stack))
        .collect();
    stack.pop();
    Package {
        name: element_name(pkg),
        definition: element_definition(pkg),
        packages: nested,
        classes: owned_classes,
    }
}

fn build_class(
    class_obj: &Rc<Obj>,
    classes: &[Rc<Obj>],
    attributes: &[Rc<Obj>],
    operations: &[Rc<Obj>],
    stack: &mut Vec<*const Obj>,
) -> Class {
    let ptr = Rc::as_ptr(class_obj);
    if stack.contains(&ptr) {
        return Class {
            name: element_name(class_obj),
            definition: element_definition(class_obj),
            ..Class::default()
        };
    }
    stack.push(ptr);
    let nested = classes
        .iter()
        .filter(|child| {
            class_parent_class(child).is_some_and(|parent| Rc::ptr_eq(&parent, class_obj))
        })
        .map(|child| build_class(child, classes, attributes, operations, stack))
        .collect();
    stack.pop();
    Class {
        name: element_name(class_obj),
        definition: element_definition(class_obj),
        attributes: features_of(class_obj, attributes),
        operations: operations_of(class_obj, operations),
        nested,
    }
}

fn features_of(owner: &Rc<Obj>, attributes: &[Rc<Obj>]) -> Vec<Attribute> {
    attributes
        .iter()
        .filter(|attr| feature_owner(attr).is_some_and(|parent| Rc::ptr_eq(&parent, owner)))
        .map(|attr| Attribute {
            name: element_name(attr),
            type_expression: type_name(attr),
            visibility: visibility_label(attr),
        })
        .filter(|attr| !attr.name.is_empty())
        .collect()
}

fn operations_of(owner: &Rc<Obj>, operations: &[Rc<Obj>]) -> Vec<Operation> {
    operations
        .iter()
        .filter(|op| feature_owner(op).is_some_and(|parent| Rc::ptr_eq(&parent, owner)))
        .map(|op| Operation {
            name: element_name(op),
            return_type: return_type(op),
            visibility: visibility_label(op),
        })
        .filter(|op| !op.name.is_empty())
        .collect()
}

/// Names whose owner link is not a recovered class still have to be queryable.
fn attach_unowned_features(
    model: &mut Model,
    classes: &[Rc<Obj>],
    attributes: &[Rc<Obj>],
    operations: &[Rc<Obj>],
) {
    let owned = |obj: &Rc<Obj>| {
        feature_owner(obj)
            .is_some_and(|owner| classes.iter().any(|class| Rc::ptr_eq(class, &owner)))
    };
    let mut loose_attributes: Vec<_> = attributes
        .iter()
        .filter(|attr| !owned(attr))
        .map(|attr| Attribute {
            name: element_name(attr),
            type_expression: type_name(attr),
            visibility: visibility_label(attr),
        })
        .filter(|attr| !attr.name.is_empty())
        .collect();
    let mut loose_operations: Vec<_> = operations
        .iter()
        .filter(|op| !owned(op))
        .map(|op| Operation {
            name: element_name(op),
            return_type: return_type(op),
            visibility: visibility_label(op),
        })
        .filter(|op| !op.name.is_empty())
        .collect();
    if loose_attributes.is_empty() && loose_operations.is_empty() {
        return;
    }
    let host = first_class_mut(model);
    match host {
        Some(class) => {
            class.attributes.append(&mut loose_attributes);
            class.operations.append(&mut loose_operations);
        }
        None => {
            model.classes.push(Class {
                attributes: loose_attributes,
                operations: loose_operations,
                ..Class::default()
            });
        }
    }
}

fn first_class_mut(model: &mut Model) -> Option<&mut Class> {
    if let Some(class) = model.classes.first_mut() {
        return Some(class);
    }
    fn walk(packages: &mut [Package]) -> Option<&mut Class> {
        for package in packages {
            if let Some(class) = package.classes.first_mut() {
                return Some(class);
            }
            if let Some(class) = walk(&mut package.packages) {
                return Some(class);
            }
        }
        None
    }
    walk(&mut model.packages)
}

fn association_ends(assoc: &Rc<Obj>, ends: &[Rc<Obj>]) -> Vec<String> {
    if let Some(connection) = field_obj(assoc, "connection") {
        let listed = list_objects(&connection);
        if !listed.is_empty() {
            return listed
                .iter()
                .map(|end| end_label(end))
                .filter(|name| !name.is_empty())
                .collect();
        }
    }
    ends.iter()
        .filter(|end| field_obj(end, "association").is_some_and(|owner| Rc::ptr_eq(&owner, assoc)))
        .map(|end| end_label(end))
        .filter(|name| !name.is_empty())
        .collect()
}

fn end_label(end: &Obj) -> String {
    let name = element_name(end);
    if !name.is_empty() {
        name
    } else {
        type_name(end)
    }
}

fn list_objects(list: &Obj) -> Vec<Rc<Obj>> {
    annotation_objects(list)
}

fn element_name(obj: &Obj) -> String {
    field_obj(obj, "name")
        .and_then(|name| field_str(&name, "body"))
        .unwrap_or_default()
}

fn element_definition(obj: &Obj) -> String {
    field_obj(obj, "definition")
        .and_then(|definition| field_str(&definition, "body"))
        .unwrap_or_default()
}

fn visibility_label(obj: &Obj) -> String {
    field_obj(obj, "visibility")
        .and_then(|visibility| field_str(&visibility, "label"))
        .unwrap_or_default()
}

fn type_name(obj: &Obj) -> String {
    field_obj(obj, "type")
        .map(|typed| element_name(&typed))
        .unwrap_or_default()
}

fn return_type(op: &Obj) -> String {
    let Some(parameters) = field_obj(op, "parameter") else {
        return String::new();
    };
    for parameter in list_objects(&parameters) {
        let kind = field_obj(&parameter, "kind")
            .and_then(|kind| field_str(&kind, "label"))
            .unwrap_or_default();
        if kind == "return" {
            return type_name(&parameter);
        }
    }
    String::new()
}

fn namespace_parent(obj: &Obj) -> Option<Rc<Obj>> {
    let ownership = field_obj(obj, "namespaceOwnership")?;
    let namespace = field_obj(&ownership, "namespace")?;
    let owned = field_obj(&ownership, "ownedElement")?;
    if std::ptr::eq(obj, Rc::as_ptr(&owned)) {
        Some(namespace)
    } else {
        None
    }
}

fn feature_owner(obj: &Obj) -> Option<Rc<Obj>> {
    if let Some(owner) = field_obj(obj, "owner") {
        if is_classifier(&owner) || is_package(&owner) || is_class(&owner, "UModelImp") {
            return Some(owner);
        }
    }
    namespace_parent(obj).filter(|parent| {
        is_classifier(parent) || is_package(parent) || is_class(parent, "UModelImp")
    })
}

fn parent_is_package(obj: &Obj) -> bool {
    namespace_parent(obj).is_some_and(|parent| is_package(&parent))
}

fn class_parent_package(class: &Obj) -> Option<Rc<Obj>> {
    namespace_parent(class).filter(|parent| is_package(parent))
}

fn class_parent_class(class: &Obj) -> Option<Rc<Obj>> {
    namespace_parent(class).filter(|parent| is_classifier(parent))
}

fn is_class(obj: &Obj, simple: &str) -> bool {
    let name = simple_class_name(&obj.class_name);
    name == simple
}

fn is_package(obj: &Obj) -> bool {
    let name = simple_class_name(&obj.class_name);
    name == "UPackageImp" || (name.ends_with("PackageImp") && name != "UModelImp")
}

fn is_classifier(obj: &Obj) -> bool {
    let name = simple_class_name(&obj.class_name);
    name == "UClassifierImp" || (name.ends_with("ClassifierImp") && !name.contains("Package"))
}

fn is_association(obj: &Obj) -> bool {
    let name = simple_class_name(&obj.class_name);
    name == "UAssociationImp" || (name.ends_with("AssociationImp") && !name.contains("End"))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn write_fixture_docx(path: &std::path::Path) {
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", opts).unwrap();
        zip.write_all(br#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"></Types>"#).unwrap();
        zip.start_file("word/document.xml", opts).unwrap();
        zip.write_all(br#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Actor Cashier places Entity Order</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
        zip.finish().unwrap();
    }

    fn sample_path() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../_unpacked/app/api/sample/simpleRead/SampleModel.asta")
    }

    #[test]
    fn project_round_trip_keeps_dragged_position_and_docx_text() {
        let dir = std::env::temp_dir().join(format!("astahrust-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shop.astahrust.json");
        let mut project = create_project(&path, "Shop").unwrap();
        let diagram = add_diagram(&mut project, "use-case", "Checkout").unwrap();
        let cashier = add_node(&mut project, &diagram, "Cashier", "actor", 10.0, 20.0).unwrap();
        let order = add_node(&mut project, &diagram, "Order", "entity", 30.0, 40.0).unwrap();
        let edge = add_edge(&mut project, &diagram, &cashier, &order, "places").unwrap();
        set_label(&mut project, &diagram, &cashier, "node", "Cashier").unwrap();
        save_project(&path, &project).unwrap();
        let loaded = load_project(&path).unwrap();
        let node = loaded.diagrams[0].nodes.iter().find(|node| node.id == cashier).unwrap();
        assert_eq!(node.x, 10.0);
        assert_eq!(node.y, 20.0);
        assert!(loaded.diagrams[0].edges.iter().any(|item| item.id == edge));
        delete_element(&mut project, &diagram, &cashier, "node").unwrap();
        assert!(project.diagrams[0].edges.is_empty());
        assert!(add_diagram(&mut project, "not-a-kind", "Nope").is_err());
        let docx = dir.join("req.docx");
        write_fixture_docx(&docx);
        let text = extract_docx(&docx).unwrap();
        assert!(text.contains("Cashier"));
        assert!(text.contains("Order"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn opens_sample_model() {
        let model = open_asta(&sample_path()).expect("SampleModel.asta");
        assert!(model.package_named("PackageA").is_some(), "{model:?}");
        assert!(model.class_named("ClassA").is_some(), "{model:?}");
        assert!(model.class_named("ClassB").is_some(), "{model:?}");

        let class_a = model.class_named("ClassA").expect("ClassA");
        assert!(
            class_a
                .attributes
                .iter()
                .any(|attr| attr.name == "attribute0"),
            "attribute0 owner is ClassA, got {model:?}"
        );
        let association = model
            .associations
            .iter()
            .find(|assoc| assoc.name == "association name")
            .expect("association was present in the stream");
        assert!(
            association.ends.iter().any(|end| end == "classA end"),
            "{model:?}"
        );
        assert!(
            association.ends.iter().any(|end| end == "classB end"),
            "{model:?}"
        );
        assert_eq!(model.name, "SampleModel");
        assert_eq!(class_a.definition, "Definition of ClassA");
        let attribute = class_a
            .attributes
            .iter()
            .find(|attr| attr.name == "attribute0")
            .unwrap();
        assert_eq!(attribute.type_expression, "int");
        assert_eq!(attribute.visibility, "private");
        let operation = class_a
            .operations
            .iter()
            .find(|op| op.name == "operation0")
            .expect("operation0");
        assert_eq!(operation.return_type, "void");
        assert_eq!(operation.visibility, "public");
        let package = model.package_named("PackageA").unwrap();
        assert!(package.classes.iter().any(|class| class.name == "ClassA"));
        assert!(package.classes.iter().any(|class| class.name == "ClassB"));
    }

    #[test]
    fn reads_engineering_diagrams_from_shipped_sample() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../_unpacked/app/Sample.asta");
        let model = open_asta(&path).expect("Sample.asta");
        let has = |kind: DiagramKind, name: &str| {
            model
                .diagrams
                .iter()
                .any(|diagram| diagram.kind == kind && diagram.name == name)
        };
        assert!(has(DiagramKind::Class, "Class Diagram"), "{:?}", model.diagrams);
        assert!(has(DiagramKind::UseCase, "UseCase Diagram"), "{:?}", model.diagrams);
        assert!(has(DiagramKind::EntityRelationship, "ER Diagram(IDEF1X)"));
        assert!(has(DiagramKind::EntityRelationship, "ER Diagram(IE)"));
        assert!(has(DiagramKind::Sequence, "Sequence Diagram"));
        assert!(has(DiagramKind::Activity, "Activity Diagram"));
        assert!(has(DiagramKind::Activity, "Flowchart"));
        assert!(has(DiagramKind::StateMachine, "Statemachine Diagram"));
        assert!(has(
            DiagramKind::Communication,
            "Communication (Collaboration) Diagram"
        ));
        assert!(has(DiagramKind::Component, "Component Diagram"));
        assert!(has(DiagramKind::Deployment, "Deployment Diagram"));
        assert!(has(
            DiagramKind::CompositeStructure,
            "Composite Structure Diagram"
        ));
        assert!(has(DiagramKind::Requirement, "Requirement Diagram0"));
        assert!(has(DiagramKind::MindMap, "Process & Artifact"));
        assert!(has(DiagramKind::Timing, "User Accepted"));
        assert!(has(DiagramKind::Matrix, "CRUD"));
        assert_eq!(
            diagram_kind("com.example.DataFlowDiagramImp", "Orders"),
            Some(DiagramKind::DataFlow)
        );
        assert!(
            model.use_cases.iter().any(|name| !name.is_empty()),
            "use cases: {:?}",
            model.use_cases
        );
        assert!(
            model.entities.iter().any(|name| !name.is_empty()),
            "entities: {:?}",
            model.entities
        );
    }

    #[test]
    fn extracts_software_engineering_elements() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../_unpacked/app/Sample.asta");
        let model = open_asta(&path).expect("Sample.asta");
        let has = |kind: ElementKind, name: &str| {
            model
                .elements
                .iter()
                .any(|element| element.kind == kind && element.name == name)
        };
        assert!(has(ElementKind::ErAttribute, "ProductID"), "{:?}", model.elements);
        assert!(has(ElementKind::ErRelationship, "r1"));
        assert!(has(ElementKind::Action, "Deliver order"));
        assert!(has(ElementKind::Partition, "Customer"));
        assert!(has(ElementKind::Message, "setChanged"));
        assert!(has(ElementKind::Lifeline, "bell"));
        assert!(has(ElementKind::InteractionUse, "EstablishAccess"));
        assert!(has(ElementKind::Artifact, "CatalogJAR"));
        assert!(has(ElementKind::Component, "Catalog"));
        assert!(has(ElementKind::Node, "Client"));
        assert!(has(ElementKind::Connector, "axle"));
        assert!(has(
            ElementKind::ExtensionPoint,
            "additional requests : after creation of the order"
        ));
        assert!(has(ElementKind::Stereotype, "actor"));
        assert!(has(ElementKind::Constraint, "PRIMARY KEY"));
        assert!(has(ElementKind::Event, "pushed RUN button"));
        assert!(model.elements.iter().any(|element| element.kind == ElementKind::UseCaseInclude));
        assert!(model.elements.iter().any(|element| element.kind == ElementKind::UseCaseExtend));
        assert!(model.elements.iter().any(|element| element.kind == ElementKind::Generalization));
        assert!(model.elements.iter().any(|element| element.kind == ElementKind::Dependency));
        assert!(model.elements.iter().any(|element| element.kind == ElementKind::MindMapTopic));
        assert!(model
            .elements
            .iter()
            .any(|element| element.kind == ElementKind::Requirement));
        let plugins = read_plugins(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../_unpacked/app/plugins"))
            .expect("plugins");
        assert!(plugins.iter().any(|plugin| plugin.symbolic_name.starts_with("astah.ai-reverse")));
        assert!(plugins.iter().any(|plugin| plugin.symbolic_name.starts_with("astah-copilot")));
        assert!(plugins.iter().any(|plugin| plugin.version == "2.3.0"));
        for class_name in [
            "JUParameterImp",
            "UComponentInstanceImp",
            "UNodeInstanceImp",
            "UStateInvariantImp",
            "UTemplateBindingImp",
            "UActivityGraphImp",
            "UDurationConstraintImp",
            "UTimeConstraintImp",
            "UArgumentImp",
            "UGateImp",
        ] {
            assert!(
                model.facts.iter().any(|fact| fact.class_name == class_name),
                "missing {class_name}"
            );
        }
        assert!(
            model.figures.iter().any(|figure| !figure.points.is_empty()),
            "line points were not extracted"
        );
        assert!(has(ElementKind::TaggedValue, "jude.profiles"));
        assert!(has(ElementKind::CombinedFragment, "opt"));
        assert!(model.elements.iter().any(|element| element.kind == ElementKind::ErRelationshipEnd && !element.name.is_empty()));
        assert!(model.elements.iter().any(|element| element.kind == ElementKind::MindMapLink));
        assert!(
            model.figures.iter().any(|figure| {
                figure.kind == "UseCasePresentation"
                    && figure.width == 200.0
                    && figure.height == 59.0
                    && figure.x == -37.0
                    && figure.y == 43.5
            }),
            "{:?}",
            model.figures.iter().take(3).collect::<Vec<_>>()
        );
    }
}
