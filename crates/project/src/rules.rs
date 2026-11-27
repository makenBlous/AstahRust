//! 正反向工程与需求追溯静态规则校验引擎。
//!
//! 完整实现全部 10 类静态规则码：
//! - 需求与术语溯源规则：`SRC-UNMAPPED-01`, `REQ-OPEN-01`, `REQ-UNCOV-01`, `REQ-SHALLOW-02`, `REQ-AC-03`, `DES-ORPHAN-01`, `GLS-DRIFT-01`
//! - 结构与工程语义规则：`DFD-BAL-01`, `UML-INT-02`, `ER-FK-03`

use std::collections::{HashMap, HashSet};

use astahrust_model::{
    DiagramKind, ProjectDocument, RelationKind, SemanticKind, TraceabilityConclusion,
    ValidationIssue, ValidationSeverity,
};

use crate::traceability::compute_traceability;

/// 对 [`ProjectDocument`] 执行全量 10 类正反向静态规则校验。
pub fn validate_rules(doc: &ProjectDocument) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let report = compute_traceability(doc);

    // 1. SRC-UNMAPPED-01：存在 ignored == false 但未被任何需求引用的原文条款
    let mut mapped_clauses: HashSet<&str> = HashSet::new();
    for req in doc.requirements.values() {
        for cid in &req.source_clause_ids {
            mapped_clauses.insert(cid.as_str());
        }
    }
    for src in doc.source_documents.values() {
        for clause in &src.clauses {
            if !clause.ignored && !mapped_clauses.contains(clause.id.as_str()) {
                issues.push(ValidationIssue {
                    code: "SRC-UNMAPPED-01".to_string(),
                    severity: ValidationSeverity::Warning,
                    resolved: false,
                    message: format!(
                        "原文条款 {} ({}) 尚未被任何需求规格拆解引用",
                        clause.code, src.title
                    ),
                    diagram_id: None,
                    element_id: None,
                });
            }
        }
    }

    // 2. REQ-OPEN-01：存在 status != Confirmed 的待拍板假设或疑问
    for req in doc.requirements.values() {
        if req.status != astahrust_model::RequirementStatus::Confirmed {
            let note = req
                .gap_note
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("待人工拍板确认");
            issues.push(ValidationIssue {
                code: "REQ-OPEN-01".to_string(),
                severity: ValidationSeverity::Warning,
                resolved: false,
                message: format!(
                    "需求 {}「{}」处于 {:?} 状态：{note}",
                    req.code, req.title, req.status
                ),
                diagram_id: None,
                element_id: None,
            });
        }
    }

    // 3 & 4. REQ-UNCOV-01 与 REQ-SHALLOW-02
    for row in &report.rows {
        match row.conclusion {
            TraceabilityConclusion::Uncovered => {
                issues.push(ValidationIssue {
                    code: "REQ-UNCOV-01".to_string(),
                    severity: ValidationSeverity::Error,
                    resolved: false,
                    message: format!(
                        "需求 {}「{}」尚未绑定任何设计元素（Uncovered）",
                        row.code, row.title
                    ),
                    diagram_id: None,
                    element_id: None,
                });
            }
            TraceabilityConclusion::Shallow => {
                issues.push(ValidationIssue {
                    code: "REQ-SHALLOW-02".to_string(),
                    severity: ValidationSeverity::Warning,
                    resolved: false,
                    message: format!(
                        "需求 {}「{}」处于浅层覆盖状态（Shallow）：缺口 OOAD 成员 {} 项，AC 已印证 {}/{}",
                        row.code,
                        row.title,
                        row.missing_ooad_members.len(),
                        row.ac_verified,
                        row.ac_total
                    ),
                    diagram_id: None,
                    element_id: None,
                });
            }
            TraceabilityConclusion::FullLoop => {}
        }
    }

    // 5. REQ-AC-03：验收标准缺少有效 verified_by_element_ids / verified_by_relation_ids 印证
    for req in doc.requirements.values() {
        for ac in &req.acceptance_criteria {
            let has_valid_el = ac
                .verified_by_element_ids
                .iter()
                .any(|eid| doc.elements.contains_key(eid));
            let has_valid_rel = ac
                .verified_by_relation_ids
                .iter()
                .any(|rid| doc.relations.contains_key(rid));
            if !has_valid_el && !has_valid_rel {
                issues.push(ValidationIssue {
                    code: "REQ-AC-03".to_string(),
                    severity: ValidationSeverity::Warning,
                    resolved: false,
                    message: format!(
                        "需求 {} 的验收标准 {}「{}」尚未绑定设计元素或关系印证",
                        req.code, ac.code, ac.description
                    ),
                    diagram_id: None,
                    element_id: None,
                });
            }
        }
    }

    // 统计每个元素在所有图中的投影次数与所在图表
    let mut element_diagrams: HashMap<&str, Vec<&str>> = HashMap::new();
    for diag in doc.diagrams.values() {
        for node in &diag.nodes {
            if let Some(eid) = node.element_id.as_deref() {
                element_diagrams
                    .entry(eid)
                    .or_default()
                    .push(diag.id.as_str());
            }
        }
    }

    // 6. DES-ORPHAN-01：非注记/伪节点核心语义元素无任何 requirement_ids 追溯
    for el in doc.elements.values() {
        if !is_pure_annotation_or_pseudo(el.kind) && el.requirement_ids.is_empty() {
            issues.push(ValidationIssue {
                code: "DES-ORPHAN-01".to_string(),
                severity: ValidationSeverity::Warning,
                resolved: false,
                message: format!(
                    "设计元素「{}」({:?}) 缺少 requirement_ids 需求追溯依据（孤儿设计）",
                    el.name, el.kind
                ),
                diagram_id: element_diagrams
                    .get(el.id.as_str())
                    .and_then(|d| d.first().copied())
                    .map(str::to_string),
                element_id: Some(el.id.clone()),
            });
        }
    }

    // 7. GLS-DRIFT-01：元素或成员命名/描述命中 GlossaryTerm.forbidden_synonyms
    for el in doc.elements.values() {
        let mut haystacks = vec![el.name.as_str(), el.description.as_str()];
        if let Some(ln) = el.logical_name.as_deref() {
            haystacks.push(ln);
        }
        for attr in &el.attributes {
            haystacks.push(attr.name.as_str());
        }
        for op in &el.operations {
            haystacks.push(op.name.as_str());
        }
        for col in &el.columns {
            haystacks.push(col.name.as_str());
            if let Some(ln) = col.logical_name.as_deref() {
                haystacks.push(ln);
            }
        }

        'term_loop: for term in doc.glossary.values() {
            for syn in &term.forbidden_synonyms {
                let s = syn.trim();
                if s.is_empty() {
                    continue;
                }
                let s_lower = s.to_ascii_lowercase();
                if haystacks
                    .iter()
                    .any(|h| h.to_ascii_lowercase().contains(&s_lower))
                {
                    issues.push(ValidationIssue {
                        code: "GLS-DRIFT-01".to_string(),
                        severity: ValidationSeverity::Warning,
                        resolved: false,
                        message: format!(
                            "元素「{}」命中术语表「{}({})」禁用同义词「{s}」，请统一命名",
                            el.name, term.term_zh, term.term_en
                        ),
                        diagram_id: element_diagrams
                            .get(el.id.as_str())
                            .and_then(|d| d.first().copied())
                            .map(str::to_string),
                        element_id: Some(el.id.clone()),
                    });
                    break 'term_loop;
                }
            }
        }
    }

    // 8. DFD-BAL-01：DFD 加工节点或数据存储缺少输入/输出流平衡
    check_dfd_balance(doc, &element_diagrams, &mut issues);

    // 9. UML-INT-02：接口未被 Realization 实现，或非注记核心元素未投影到任何图表
    check_uml_interface_and_projection(doc, &element_diagrams, &mut issues);

    // 10. ER-FK-03：标记 fk == true 的外键列在所属 Table 中无有效出向 ER 关系
    check_er_foreign_keys(doc, &element_diagrams, &mut issues);

    issues
}

fn check_dfd_balance(
    doc: &ProjectDocument,
    element_diagrams: &HashMap<&str, Vec<&str>>,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut reported_elements: HashSet<&str> = HashSet::new();

    // 图内 DFD 节点连线平衡检查（按图局部边统计）
    for diag in doc.diagrams.values() {
        if diag.kind != DiagramKind::DataFlow {
            continue;
        }
        let mut in_deg: HashMap<&str, usize> = HashMap::new();
        let mut out_deg: HashMap<&str, usize> = HashMap::new();
        for edge in &diag.edges {
            *out_deg.entry(edge.source_node_id.as_str()).or_insert(0) += 1;
            *in_deg.entry(edge.target_node_id.as_str()).or_insert(0) += 1;
        }
        for node in &diag.nodes {
            let Some(eid) = node.element_id.as_deref() else {
                continue;
            };
            let Some(el) = doc.elements.get(eid) else {
                continue;
            };
            if matches!(el.kind, SemanticKind::Process | SemanticKind::DataStore) {
                let ins = in_deg.get(node.id.as_str()).copied().unwrap_or(0);
                let outs = out_deg.get(node.id.as_str()).copied().unwrap_or(0);
                if ins == 0 || outs == 0 {
                    reported_elements.insert(eid);
                    issues.push(ValidationIssue {
                        code: "DFD-BAL-01".to_string(),
                        severity: ValidationSeverity::Warning,
                        resolved: false,
                        message: format!(
                            "DFD 节点「{}」在图「{}」内流不平衡（入流 {ins}，出流 {outs}）",
                            el.name, diag.name
                        ),
                        diagram_id: Some(diag.id.clone()),
                        element_id: Some(el.id.clone()),
                    });
                }
            }
        }
    }

    // 语义层孤立或单向 Process / DataStore 检查
    let mut sem_in: HashMap<&str, usize> = HashMap::new();
    let mut sem_out: HashMap<&str, usize> = HashMap::new();
    for rel in doc.relations.values() {
        *sem_out.entry(rel.source_id.as_str()).or_insert(0) += 1;
        *sem_in.entry(rel.target_id.as_str()).or_insert(0) += 1;
    }
    for el in doc.elements.values() {
        if matches!(el.kind, SemanticKind::Process | SemanticKind::DataStore)
            && !reported_elements.contains(el.id.as_str())
        {
            let ins = sem_in.get(el.id.as_str()).copied().unwrap_or(0);
            let outs = sem_out.get(el.id.as_str()).copied().unwrap_or(0);
            if ins == 0 || outs == 0 {
                issues.push(ValidationIssue {
                    code: "DFD-BAL-01".to_string(),
                    severity: ValidationSeverity::Warning,
                    resolved: false,
                    message: format!(
                        "DFD 语义元素「{}」缺少完整的输入/输出数据流平衡（入流 {ins}，出流 {outs}）",
                        el.name
                    ),
                    diagram_id: element_diagrams
                        .get(el.id.as_str())
                        .and_then(|d| d.first().copied())
                        .map(str::to_string),
                    element_id: Some(el.id.clone()),
                });
            }
        }
    }
}

fn check_uml_interface_and_projection(
    doc: &ProjectDocument,
    element_diagrams: &HashMap<&str, Vec<&str>>,
    issues: &mut Vec<ValidationIssue>,
) {
    let realized_targets: HashSet<&str> = doc
        .relations
        .values()
        .filter(|rel| rel.kind == RelationKind::Realization)
        .map(|rel| rel.target_id.as_str())
        .collect();

    for el in doc.elements.values() {
        if el.kind == SemanticKind::Interface && !realized_targets.contains(el.id.as_str()) {
            issues.push(ValidationIssue {
                code: "UML-INT-02".to_string(),
                severity: ValidationSeverity::Warning,
                resolved: false,
                message: format!(
                    "接口「{}」尚未被任何类或组件通过 Realization 关系实现",
                    el.name
                ),
                diagram_id: element_diagrams
                    .get(el.id.as_str())
                    .and_then(|d| d.first().copied())
                    .map(str::to_string),
                element_id: Some(el.id.clone()),
            });
        }

        if !is_pure_annotation_or_pseudo(el.kind) && !element_diagrams.contains_key(el.id.as_str()) {
            issues.push(ValidationIssue {
                code: "UML-INT-02".to_string(),
                severity: ValidationSeverity::Info,
                resolved: false,
                message: format!(
                    "语义元素「{}」({:?}) 尚未在任何图表中有视图投影（投影数 0）",
                    el.name, el.kind
                ),
                diagram_id: None,
                element_id: Some(el.id.clone()),
            });
        }
    }
}

fn check_er_foreign_keys(
    doc: &ProjectDocument,
    element_diagrams: &HashMap<&str, Vec<&str>>,
    issues: &mut Vec<ValidationIssue>,
) {
    let tables_with_er_out: HashSet<&str> = doc
        .relations
        .values()
        .filter(|rel| {
            matches!(
                rel.kind,
                RelationKind::ErIdentifying
                    | RelationKind::ErNonIdentifying
                    | RelationKind::Association
            )
        })
        .map(|rel| rel.source_id.as_str())
        .collect();

    for el in doc.elements.values() {
        if el.kind != SemanticKind::Table {
            continue;
        }
        let has_er_rel = tables_with_er_out.contains(el.id.as_str());
        for col in &el.columns {
            if col.fk && !has_er_rel {
                issues.push(ValidationIssue {
                    code: "ER-FK-03".to_string(),
                    severity: ValidationSeverity::Warning,
                    resolved: false,
                    message: format!(
                        "表「{}」的外键列「{}」缺少指向主表的 ER 关系连线（ErIdentifying/ErNonIdentifying/Association）",
                        el.name, col.name
                    ),
                    diagram_id: element_diagrams
                        .get(el.id.as_str())
                        .and_then(|d| d.first().copied())
                        .map(str::to_string),
                    element_id: Some(el.id.clone()),
                });
            }
        }
    }
}

fn is_pure_annotation_or_pseudo(kind: SemanticKind) -> bool {
    matches!(
        kind,
        SemanticKind::Note
            | SemanticKind::Text
            | SemanticKind::MindTopic
            | SemanticKind::InitialNode
            | SemanticKind::FinalNode
            | SemanticKind::InitialState
            | SemanticKind::FinalState
    )
}
