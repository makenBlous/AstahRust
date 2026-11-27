use astahrust_model::{Class, Diagram, DiagramKind, Model, Package};

pub fn figures_svg(model: &Model) -> String {
    if model.figures.is_empty() {
        return String::new();
    }
    let min_x = model.figures.iter().map(|figure| figure.x).fold(f64::INFINITY, f64::min);
    let min_y = model.figures.iter().map(|figure| figure.y).fold(f64::INFINITY, f64::min);
    let mut body = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg">"#);
    body.push('\n');
    for figure in &model.figures {
        let x = figure.x - min_x;
        let y = figure.y - min_y;
        let width = if figure.width > 0.0 { figure.width } else { 8.0 };
        let height = if figure.height > 0.0 { figure.height } else { 8.0 };
        body.push_str(&format!(
            r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" data-kind="{}"/>"#,
            escape_xml(&figure.kind)
        ));
        body.push('\n');
        if !figure.name.is_empty() {
            body.push_str(&format!(
                r#"<text x="{x}" y="{}">{}</text>"#,
                y + 12.0,
                escape_xml(&figure.name)
            ));
            body.push('\n');
        }
    }
    body.push_str("</svg>\n");
    body
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn diagrams_in(model: &Model) -> Vec<Diagram> {
    model.diagrams.clone()
}

/// Group recovered diagrams and their related elements by modeling kind.
pub fn engineering_diagram_text(model: &Model) -> String {
    let mut lines = Vec::new();
    let mut kinds: Vec<DiagramKind> = model.diagrams.iter().map(|diagram| diagram.kind).collect();
    if !model.entities.is_empty() {
        kinds.push(DiagramKind::EntityRelationship);
    }
    if !model.use_cases.is_empty() {
        kinds.push(DiagramKind::UseCase);
    }
    if !model.data_flow_nodes.is_empty() {
        kinds.push(DiagramKind::DataFlow);
    }
    kinds.sort();
    kinds.dedup();
    for kind in kinds {
        lines.push(kind.label().to_string());
        for diagram in model.diagrams.iter().filter(|diagram| diagram.kind == kind) {
            lines.push(format!("  {}", diagram.name));
        }
        if kind == DiagramKind::EntityRelationship {
            for name in &model.entities {
                lines.push(format!("  entity {name}"));
            }
        }
        if kind == DiagramKind::UseCase {
            for name in &model.use_cases {
                lines.push(format!("  use-case {name}"));
            }
        }
        if kind == DiagramKind::DataFlow {
            for name in &model.data_flow_nodes {
                lines.push(format!("  node {name}"));
            }
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    lines.push(String::new());
    lines.join("\n")
}

/// Text layout of classes and binary associations already stored on the model.
pub fn class_diagram_text(model: &Model) -> String {
    let mut classes = Vec::new();
    for class in &model.classes {
        collect_class(class, &mut classes);
    }
    for package in &model.packages {
        collect_package(package, &mut classes);
    }
    classes.sort_by(|left, right| left.name.cmp(&right.name));

    let mut lines = Vec::new();
    for class in classes {
        lines.push(format!("[{}]", class.name));
        for attribute in &class.attributes {
            lines.push(format!(
                "  attr {} {}: {}",
                attribute.visibility, attribute.name, attribute.type_expression
            ));
        }
        for operation in &class.operations {
            lines.push(format!(
                "  op {} {}(): {}",
                operation.visibility, operation.name, operation.return_type
            ));
        }
    }
    for association in &model.associations {
        if association.ends.len() >= 2 {
            lines.push(format!(
                "association {}: {} -- {}",
                association.name, association.ends[0], association.ends[1]
            ));
        }
    }
    lines.join("\n")
}

fn collect_class<'a>(class: &'a Class, out: &mut Vec<&'a Class>) {
    out.push(class);
    for nested in &class.nested {
        collect_class(nested, out);
    }
}

fn collect_package<'a>(package: &'a Package, out: &mut Vec<&'a Class>) {
    for class in &package.classes {
        collect_class(class, out);
    }
    for child in &package.packages {
        collect_package(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astahrust_model::{
        Association, Attribute, Class, Diagram, DiagramKind, Figure, Operation, Package,
    };

    #[test]
    fn figures_svg_draws_shifted_rect() {
        let model = Model {
            figures: vec![Figure {
                kind: "UseCasePresentation".into(),
                id: "id".into(),
                name: "Withdraw".into(),
                x: -37.0,
                y: 43.5,
                width: 200.0,
                height: 59.0,
                points: Vec::new(),
            }],
            ..Model::default()
        };
        let svg = figures_svg(&model);
        assert!(svg.contains(r#"width="200""#), "{svg}");
        assert!(svg.contains(r#"height="59""#), "{svg}");
        assert!(svg.contains(r#"x="0""#), "{svg}");
        assert!(svg.contains("Withdraw"), "{svg}");
    }

    #[test]
    fn engineering_diagram_text_groups_er_use_case_and_data_flow() {
        let model = Model {
            diagrams: vec![
                Diagram {
                    name: "ER Diagram(IE)".into(),
                    kind: DiagramKind::EntityRelationship,
                },
                Diagram {
                    name: "UseCase Diagram".into(),
                    kind: DiagramKind::UseCase,
                },
                Diagram {
                    name: "Orders".into(),
                    kind: DiagramKind::DataFlow,
                },
            ],
            entities: vec!["Customer".into()],
            use_cases: vec!["Withdraw".into()],
            data_flow_nodes: vec!["Order store".into()],
            ..Model::default()
        };
        let text = engineering_diagram_text(&model);
        assert!(text.contains("entity-relationship\n  ER Diagram(IE)\n  entity Customer"), "{text}");
        assert!(text.contains("use-case\n  UseCase Diagram\n  use-case Withdraw"), "{text}");
        assert!(text.contains("data-flow\n  Orders\n  node Order store"), "{text}");
    }

    #[test]
    fn class_diagram_text_renders_members_and_association_end() {
        let model = Model {
            classes: vec![Class {
                name: "ClassA".into(),
                attributes: vec![Attribute {
                    name: "attribute0".into(),
                    type_expression: "int".into(),
                    visibility: "private".into(),
                }],
                operations: vec![Operation {
                    name: "operation0".into(),
                    return_type: "void".into(),
                    visibility: "public".into(),
                }],
                ..Class::default()
            }],
            associations: vec![Association {
                name: "link".into(),
                ends: vec!["ClassA".into(), "ClassB".into()],
            }],
            ..Model::default()
        };

        let text = class_diagram_text(&model);
        assert!(text.contains("[ClassA]"), "{text}");
        assert!(text.contains("attribute0"), "{text}");
        assert!(text.contains("operation0"), "{text}");
        assert!(text.contains("ClassB"), "{text}");
        assert!(text.contains("  attr private attribute0: int"), "{text}");
        assert!(text.contains("  op public operation0(): void"), "{text}");
        assert!(
            text.contains("association link: ClassA -- ClassB"),
            "{text}"
        );
    }

    #[test]
    fn class_diagram_text_orders_classes_and_skips_short_associations() {
        let model = Model {
            classes: vec![Class {
                name: "Zed".into(),
                ..Class::default()
            }],
            packages: vec![Package {
                packages: vec![Package {
                    classes: vec![Class {
                        name: "Alpha".into(),
                        attributes: vec![Attribute {
                            name: "kept".into(),
                            type_expression: "bool".into(),
                            visibility: "public".into(),
                        }],
                        ..Class::default()
                    }],
                    ..Package::default()
                }],
                ..Package::default()
            }],
            associations: vec![
                Association {
                    name: "short".into(),
                    ends: vec!["only".into()],
                },
                Association {
                    name: "pair".into(),
                    ends: vec!["Alpha".into(), "Zed".into()],
                },
            ],
            ..Model::default()
        };

        let text = class_diagram_text(&model);
        let alpha = text.find("[Alpha]").expect(&text);
        let zed = text.find("[Zed]").expect(&text);
        assert!(alpha < zed, "{text}");
        assert!(text.contains("  attr public kept: bool"), "{text}");
        assert!(!text.contains("short"), "{text}");
        assert!(text.contains("association pair: Alpha -- Zed"), "{text}");
        assert!(diagrams_in(&model).is_empty());
    }
}
