//! `ProjectDocument` 领域引用不变量静态校验。
//!
//! 严格落实规范第 5.5 节的 4 大类不变量：
//! 1. `schema_version == SCHEMA_VERSION` 与全局 ID / 编码唯一性；
//! 2. 需求基线与 OOAD 溯源引用完整性；
//! 3. 包层级无环、语义元素/关系与父子图引用完整性；
//! 4. 视图投影（节点、嵌套父节点、边与关系）一致性。

use crate::schema::{ProjectDocument, RelationKind, SCHEMA_VERSION};
use std::collections::{HashMap, HashSet};

/// 对 [`ProjectDocument`] 执行全量领域引用不变量校验。
///
/// 通过时返回 `Ok(())`；若存在任何违反不变量的条目，收集所有错误描述并返回 `Err(errors)`。
pub fn validate_document_invariants(doc: &ProjectDocument) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();

    // 1. Schema 版本检查
    if doc.schema_version != SCHEMA_VERSION {
        errors.push(format!(
            "schema_version 必须为 {SCHEMA_VERSION}，当前为 {}",
            doc.schema_version
        ));
    }

    // 2. 全局 ID 唯一性 & 编码唯一性
    let mut global_ids: HashMap<&str, &'static str> = HashMap::new();

    let mut all_clause_ids: HashSet<&str> = HashSet::new();
    for (key, src) in &doc.source_documents {
        if key != &src.id {
            errors.push(format!(
                "source_documents 键 `{key}` 与 SourceDocument.id `{}` 不一致",
                src.id
            ));
        }
        register_id(&mut global_ids, &src.id, "SourceDocument", &mut errors);

        let mut doc_clause_codes: HashSet<&str> = HashSet::new();
        for clause in &src.clauses {
            register_id(&mut global_ids, &clause.id, "SourceClause", &mut errors);
            all_clause_ids.insert(clause.id.as_str());

            if clause.code.trim().is_empty() {
                errors.push(format!(
                    "SourceDocument `{}` 中条款 `{}` 的 code 不能为空",
                    src.id, clause.id
                ));
            } else if !doc_clause_codes.insert(clause.code.as_str()) {
                errors.push(format!(
                    "SourceDocument `{}` 内存在重复的 SourceClause.code `{}`",
                    src.id, clause.code
                ));
            }
        }
    }

    for (key, term) in &doc.glossary {
        if key != &term.id {
            errors.push(format!(
                "glossary 键 `{key}` 与 GlossaryTerm.id `{}` 不一致",
                term.id
            ));
        }
        register_id(&mut global_ids, &term.id, "GlossaryTerm", &mut errors);
    }

    let mut req_codes: HashSet<&str> = HashSet::new();
    for (key, req) in &doc.requirements {
        if key != &req.id {
            errors.push(format!(
                "requirements 键 `{key}` 与 RequirementSpec.id `{}` 不一致",
                req.id
            ));
        }
        register_id(&mut global_ids, &req.id, "RequirementSpec", &mut errors);

        if req.code.trim().is_empty() {
            errors.push(format!("RequirementSpec `{}` 的 code 不能为空", req.id));
        } else if !req_codes.insert(req.code.as_str()) {
            errors.push(format!(
                "全项目存在重复的 RequirementSpec.code `{}`",
                req.code
            ));
        }

        for ac in &req.acceptance_criteria {
            register_id(&mut global_ids, &ac.id, "AcceptanceCriterion", &mut errors);
        }
    }

    let mut package_map: HashMap<&str, Option<&str>> = HashMap::new();
    for pkg in &doc.packages {
        register_id(&mut global_ids, &pkg.id, "PackageNode", &mut errors);
        package_map.insert(pkg.id.as_str(), pkg.parent_id.as_deref());
    }

    for (key, el) in &doc.elements {
        if key != &el.id {
            errors.push(format!(
                "elements 键 `{key}` 与 SemanticElement.id `{}` 不一致",
                el.id
            ));
        }
        register_id(&mut global_ids, &el.id, "SemanticElement", &mut errors);
    }

    for (key, rel) in &doc.relations {
        if key != &rel.id {
            errors.push(format!(
                "relations 键 `{key}` 与 SemanticRelation.id `{}` 不一致",
                rel.id
            ));
        }
        register_id(&mut global_ids, &rel.id, "SemanticRelation", &mut errors);
    }

    let mut diagram_parent_map: HashMap<&str, Option<&str>> = HashMap::new();
    for (key, diag) in &doc.diagrams {
        if key != &diag.id {
            errors.push(format!(
                "diagrams 键 `{key}` 与 DiagramDocument.id `{}` 不一致",
                diag.id
            ));
        }
        register_id(&mut global_ids, &diag.id, "DiagramDocument", &mut errors);
        diagram_parent_map.insert(diag.id.as_str(), diag.parent_diagram_id.as_deref());

        for node in &diag.nodes {
            register_id(&mut global_ids, &node.id, "NodePresentation", &mut errors);
        }
        for edge in &diag.edges {
            register_id(&mut global_ids, &edge.id, "EdgePresentation", &mut errors);
        }
    }

    // 3. 需求基线与 OOAD 溯源引用完整性
    for req in doc.requirements.values() {
        for cid in &req.source_clause_ids {
            if !all_clause_ids.contains(cid.as_str()) {
                errors.push(format!(
                    "RequirementSpec `{}` 引用了不存在的 SourceClause `{cid}`",
                    req.id
                ));
            }
        }
        for ac in &req.acceptance_criteria {
            for eid in &ac.verified_by_element_ids {
                if !doc.elements.contains_key(eid) {
                    errors.push(format!(
                        "AcceptanceCriterion `{}` (需求 `{}`) 引用了不存在的 SemanticElement `{eid}`",
                        ac.id, req.id
                    ));
                }
            }
            for rid in &ac.verified_by_relation_ids {
                if !doc.relations.contains_key(rid) {
                    errors.push(format!(
                        "AcceptanceCriterion `{}` (需求 `{}`) 引用了不存在的 SemanticRelation `{rid}`",
                        ac.id, req.id
                    ));
                }
            }
        }
        for obj in &req.ooad.objects {
            if let Some(eid) = &obj.element_id {
                if !doc.elements.contains_key(eid) {
                    errors.push(format!(
                        "RequirementSpec `{}` 的 OOAD 对象 `{}` 指向了不存在的 SemanticElement `{eid}`",
                        req.id, obj.term
                    ));
                }
            }
        }
        for mem in req.ooad.behaviors.iter().chain(req.ooad.attributes.iter()) {
            if let Some(eid) = &mem.target_element_id {
                if !doc.elements.contains_key(eid) {
                    errors.push(format!(
                        "RequirementSpec `{}` 的 OOAD 成员 `{}` 指向了不存在的 SemanticElement `{eid}`",
                        req.id, mem.term
                    ));
                }
            }
        }
    }

    // 4. 包层级无环与存在性、语义元素/关系引用完整性
    for pkg in &doc.packages {
        if let Some(pid) = &pkg.parent_id {
            if !package_map.contains_key(pid.as_str()) {
                errors.push(format!(
                    "PackageNode `{}` 的 parent_id `{pid}` 不存在",
                    pkg.id
                ));
            }
        }
    }
    detect_cycles(&package_map, "包层级 (PackageNode)", &mut errors);

    for el in doc.elements.values() {
        if let Some(pid) = &el.package_id {
            if !package_map.contains_key(pid.as_str()) {
                errors.push(format!(
                    "SemanticElement `{}` 引用了不存在的 PackageNode `{pid}`",
                    el.id
                ));
            }
        }
        if let Some(tid) = &el.mapped_table_id {
            if !doc.elements.contains_key(tid) {
                errors.push(format!(
                    "SemanticElement `{}` 的 mapped_table_id 引用了不存在的 SemanticElement `{tid}`",
                    el.id
                ));
            }
        }
        for rid in &el.realized_by_ids {
            if rid == &el.id {
                errors.push(format!(
                    "SemanticElement `{}` 的 realized_by_ids 禁止引用自身 `{rid}`",
                    el.id
                ));
            } else if !doc.elements.contains_key(rid) {
                errors.push(format!(
                    "SemanticElement `{}` 的 realized_by_ids 引用了不存在的 SemanticElement `{rid}`",
                    el.id
                ));
            }
        }
        for rid in &el.requirement_ids {
            if !doc.requirements.contains_key(rid) {
                errors.push(format!(
                    "SemanticElement `{}` 引用了不存在的 RequirementSpec `{rid}`",
                    el.id
                ));
            }
        }
        for op in &el.operations {
            for rid in &op.requirement_ids {
                if !doc.requirements.contains_key(rid) {
                    errors.push(format!(
                        "SemanticElement `{}` 的方法 `{}` 引用了不存在的 RequirementSpec `{rid}`",
                        el.id, op.name
                    ));
                }
            }
        }
    }

    for rel in doc.relations.values() {
        if !doc.elements.contains_key(&rel.source_id) {
            errors.push(format!(
                "SemanticRelation `{}` 的 source_id `{}` 不存在",
                rel.id, rel.source_id
            ));
        }
        if !doc.elements.contains_key(&rel.target_id) {
            errors.push(format!(
                "SemanticRelation `{}` 的 target_id `{}` 不存在",
                rel.id, rel.target_id
            ));
        }
        if rel.source_id == rel.target_id {
            match rel.kind {
                RelationKind::ErSubtype => {
                    errors.push(format!(
                        "SemanticRelation `{}` 为 ER 子类型关系（er-subtype），禁止自环引用 `{}`",
                        rel.id, rel.source_id
                    ));
                }
                RelationKind::ErLink => {
                    errors.push(format!(
                        "SemanticRelation `{}` 为 ER 概念连线（er-link），禁止在同一元素 `{}` 自连",
                        rel.id, rel.source_id
                    ));
                }
                _ => {}
            }
        }
    }

    // 5. 图表层级与视图投影一致性
    for diag in doc.diagrams.values() {
        if let Some(pid) = &diag.owner_package_id {
            if !package_map.contains_key(pid.as_str()) {
                errors.push(format!(
                    "DiagramDocument `{}` 的 owner_package_id `{pid}` 不存在",
                    diag.id
                ));
            }
        }
        if let Some(eid) = &diag.owner_element_id {
            if !doc.elements.contains_key(eid) {
                errors.push(format!(
                    "DiagramDocument `{}` 的 owner_element_id `{eid}` 不存在",
                    diag.id
                ));
            }
        }
        if let Some(pdid) = &diag.parent_diagram_id {
            if !doc.diagrams.contains_key(pdid) {
                errors.push(format!(
                    "DiagramDocument `{}` 的 parent_diagram_id `{pdid}` 不存在",
                    diag.id
                ));
            }
        }

        let mut local_node_parents: HashMap<&str, Option<&str>> = HashMap::new();
        for node in &diag.nodes {
            local_node_parents.insert(node.id.as_str(), node.parent_node_id.as_deref());
            if let Some(eid) = &node.element_id {
                if !doc.elements.contains_key(eid) {
                    errors.push(format!(
                        "DiagramDocument `{}` 中节点 `{}` 引用了不存在的 SemanticElement `{eid}`",
                        diag.id, node.id
                    ));
                }
            }
        }

        for node in &diag.nodes {
            if let Some(pnid) = &node.parent_node_id {
                if !local_node_parents.contains_key(pnid.as_str()) {
                    errors.push(format!(
                        "DiagramDocument `{}` 中节点 `{}` 的 parent_node_id `{pnid}` 不在本图内",
                        diag.id, node.id
                    ));
                }
            }
        }
        detect_cycles(
            &local_node_parents,
            &format!("图表 `{}` 嵌套节点 (NodePresentation)", diag.id),
            &mut errors,
        );

        for edge in &diag.edges {
            if let Some(rid) = &edge.relation_id {
                if !doc.relations.contains_key(rid) {
                    errors.push(format!(
                        "DiagramDocument `{}` 中边 `{}` 引用了不存在的 SemanticRelation `{rid}`",
                        diag.id, edge.id
                    ));
                }
            }
            if !local_node_parents.contains_key(edge.source_node_id.as_str()) {
                errors.push(format!(
                    "DiagramDocument `{}` 中边 `{}` 的 source_node_id `{}` 不在本图内",
                    diag.id, edge.id, edge.source_node_id
                ));
            }
            if !local_node_parents.contains_key(edge.target_node_id.as_str()) {
                errors.push(format!(
                    "DiagramDocument `{}` 中边 `{}` 的 target_node_id `{}` 不在本图内",
                    diag.id, edge.id, edge.target_node_id
                ));
            }
            if edge.source_node_id == edge.target_node_id {
                match edge.kind {
                    RelationKind::ErSubtype => {
                        errors.push(format!(
                            "DiagramDocument `{}` 中边 `{}` 为 ER 子类型关系（er-subtype），禁止同一节点 `{}` 自环",
                            diag.id, edge.id, edge.source_node_id
                        ));
                    }
                    RelationKind::ErLink => {
                        errors.push(format!(
                            "DiagramDocument `{}` 中边 `{}` 为 ER 概念连线（er-link），禁止在同一节点 `{}` 自连",
                            diag.id, edge.id, edge.source_node_id
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    detect_cycles(
        &diagram_parent_map,
        "图表父子层级 (DiagramDocument)",
        &mut errors,
    );

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// 注册并校验全局 ID 非空且唯一。
fn register_id<'a>(
    global_ids: &mut HashMap<&'a str, &'static str>,
    id: &'a str,
    kind: &'static str,
    errors: &mut Vec<String>,
) {
    if id.trim().is_empty() {
        errors.push(format!("{kind} 的 ID 不能为空"));
        return;
    }
    if let Some(prev_kind) = global_ids.insert(id, kind) {
        errors.push(format!(
            "全局 ID 冲突: `{id}` 同时被 `{prev_kind}` 与 `{kind}` 使用"
        ));
    }
}

/// 检查有向父链映射中是否存在环路（如自环或 A -> B -> A）。
fn detect_cycles(
    parent_map: &HashMap<&str, Option<&str>>,
    label: &str,
    errors: &mut Vec<String>,
) {
    // state: 0/absent = 未访问, 1 = 访问中, 2 = 已确认无环
    let mut state: HashMap<&str, u8> = HashMap::new();
    let mut reported: HashSet<&str> = HashSet::new();

    for &start in parent_map.keys() {
        if state.get(start).copied() == Some(2) {
            continue;
        }
        let mut path = Vec::new();
        let mut cur = Some(start);
        while let Some(node) = cur {
            match state.get(node).copied() {
                Some(2) => break,
                Some(1) => {
                    if reported.insert(node) {
                        errors.push(format!("{label} 存在循环引用（涉及节点 `{node}`）"));
                    }
                    break;
                }
                _ => {
                    state.insert(node, 1);
                    path.push(node);
                    cur = parent_map.get(node).copied().flatten();
                }
            }
        }
        for visited in path {
            state.insert(visited, 2);
        }
    }
}
