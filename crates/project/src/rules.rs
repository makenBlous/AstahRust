//! 正反向工程与需求追溯静态规则校验引擎。
//!
//! 覆盖需求与术语溯源、结构工程语义、图表几何质量与建模反模式静态规则：
//! - 需求与术语溯源规则：`SRC-UNMAPPED-01`, `REQ-OPEN-01`, `REQ-UNCOV-01`, `REQ-SHALLOW-02`, `REQ-AC-03`, `DES-ORPHAN-01`, `REV-REQ-01`, `GLS-DRIFT-01`
//! - 结构与工程语义规则：`DFD-BAL-01`, `UML-INT-02`, `ER-FK-03`
//! - 图表几何与建模反模式规则：`LAY-OVERLAP-01`, `LAY-PIERCE-02`, `LAY-CROSS-03`, `MOD-DENSITY-01`, `UML-UC-01`, `UML-DEP-01`

use std::collections::{HashMap, HashSet};

use astahrust_diagram::audit_diagram_geometry;
use astahrust_model::{
    DiagramDocument, DiagramKind, NodePresentation, ProjectDocument, RelationKind, SemanticKind,
    TraceabilityConclusion, ValidationIssue, ValidationSeverity,
};

use crate::gap_analysis::{is_gap_summary_node, is_reversed_element};
use crate::traceability::compute_traceability;

/// 对 [`ProjectDocument`] 执行全量静态规则校验（需求追溯 + 工程语义 + 几何与反模式门禁）。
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

    // 6. DES-ORPHAN-01 / REV-REQ-01：纯代码逆向初始骨架仅汇总提示 REV-REQ-01，其余情况逐元素检查 DES-ORPHAN-01
    if is_reverse_code_initial_state(doc) {
        issues.push(ValidationIssue {
            code: "REV-REQ-01".to_string(),
            severity: ValidationSeverity::Info,
            resolved: false,
            message: "项目尚未建立需求基线，可通过 MCP `query_project(scope=\"enrichment_todo\")` + `apply_batch` 归纳现状功能需求".to_string(),
            diagram_id: None,
            element_id: None,
        });
    } else {
        for el in doc.elements.values() {
            if is_reversed_element(doc, el) || is_gap_summary_node(el) {
                continue;
            }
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

    // 11. 图表几何质量与建模反模式静态门禁
    check_diagram_geometry_and_antipatterns(doc, &mut issues);

    issues
}

/// 判断项目是否处于「纯代码逆向初始态」（尚无需求与原文基线，且存在代码逆向产出的源码路径/推断标签/包元数据）。
fn is_reverse_code_initial_state(doc: &ProjectDocument) -> bool {
    if !doc.requirements.is_empty() || !doc.source_documents.is_empty() || doc.elements.is_empty() {
        return false;
    }
    let has_reversed_element = doc.elements.values().any(|el| {
        el.tags
            .get("semantic_source")
            .map(|v| v == "inferred")
            .unwrap_or(false)
            || el.source_path.is_some()
    });
    let has_code_package = doc
        .packages
        .iter()
        .any(|pkg| pkg.language.is_some() || pkg.module_root.is_some());
    has_reversed_element || has_code_package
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
            if is_reversed_element(doc, el) || is_gap_summary_node(el) {
                continue;
            }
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
        if is_reversed_element(doc, el) || is_gap_summary_node(el) {
            continue;
        }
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
        if is_reversed_element(doc, el) || is_gap_summary_node(el) {
            continue;
        }
        let is_folded_noise = el.tags.get("folded_noise").is_some_and(|v| v == "true");
        let is_framework_proxy_iface = el.stereotypes.iter().any(|s| {
            s.eq_ignore_ascii_case("mapper")
                || s.eq_ignore_ascii_case("repository")
                || s.eq_ignore_ascii_case("feignclient")
        });

        if el.kind == SemanticKind::Interface
            && !is_folded_noise
            && !is_framework_proxy_iface
            && !realized_targets.contains(el.id.as_str())
        {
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

        if !is_folded_noise
            && !is_pure_annotation_or_pseudo(el.kind)
            && !element_diagrams.contains_key(el.id.as_str())
        {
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

fn resolve_node_semantic_kind(
    doc: &ProjectDocument,
    node: &NodePresentation,
) -> Option<SemanticKind> {
    if let Some(eid) = node.element_id.as_deref() {
        if let Some(el) = doc.elements.get(eid) {
            return Some(el.kind);
        }
    }
    match node.node_type.trim().to_ascii_lowercase().as_str() {
        "actor" => Some(SemanticKind::Actor),
        "use_case" | "usecase" => Some(SemanticKind::UseCase),
        "system_boundary" | "systemboundary" => Some(SemanticKind::SystemBoundary),
        "node" => Some(SemanticKind::Node),
        "component" => Some(SemanticKind::Component),
        "artifact" => Some(SemanticKind::Artifact),
        _ => None,
    }
}

/// 校验图表几何布局质量（重叠/穿芯/交叉/超密度）与 UML 用例/部署反模式。
fn check_diagram_geometry_and_antipatterns(
    doc: &ProjectDocument,
    issues: &mut Vec<ValidationIssue>,
) {
    for diag in doc.diagrams.values() {
        let audit = audit_diagram_geometry(diag, &doc.elements);

        if audit.node_overlaps > 0 {
            issues.push(ValidationIssue {
                code: "LAY-OVERLAP-01".to_string(),
                severity: ValidationSeverity::Warning,
                resolved: false,
                message: format!(
                    "图表「{}」({:?}) 存在 {} 处非容器节点框重叠，请执行 auto_layout 或调整位置",
                    diag.name, diag.kind, audit.node_overlaps
                ),
                diagram_id: Some(diag.id.clone()),
                element_id: None,
            });
        }

        if !matches!(diag.kind, DiagramKind::Sequence | DiagramKind::Timing)
            && audit.edge_node_pierces > 0
        {
            issues.push(ValidationIssue {
                code: "LAY-PIERCE-02".to_string(),
                severity: ValidationSeverity::Warning,
                resolved: false,
                message: format!(
                    "图表「{}」({:?}) 存在 {} 处连线穿过非端点非容器图元，请重路由或调整节点布局",
                    diag.name, diag.kind, audit.edge_node_pierces
                ),
                diagram_id: Some(diag.id.clone()),
                element_id: None,
            });
        }

        if audit.edge_crossings > 2 {
            issues.push(ValidationIssue {
                code: "LAY-CROSS-03".to_string(),
                severity: ValidationSeverity::Warning,
                resolved: false,
                message: format!(
                    "图表「{}」({:?}) 存在 {} 处连线交叉（> 2），建议按视角拆分或重排节点顺序",
                    diag.name, diag.kind, audit.edge_crossings
                ),
                diagram_id: Some(diag.id.clone()),
                element_id: None,
            });
        }

        if diag.kind != DiagramKind::MindMap
            && (audit.core_node_count > 25 || audit.edge_count > 30)
        {
            issues.push(ValidationIssue {
                code: "MOD-DENSITY-01".to_string(),
                severity: ValidationSeverity::Warning,
                resolved: false,
                message: format!(
                    "图表「{}」({:?}) 超出单图认知密度红线（核心节点 {} / 边 {}，上限 25/30），未按 L0➔L1➔L2 下钻分拆",
                    diag.name, diag.kind, audit.core_node_count, audit.edge_count
                ),
                diagram_id: Some(diag.id.clone()),
                element_id: None,
            });
        }

        if diag.kind == DiagramKind::UseCase {
            check_use_case_antipattern(doc, diag, issues);
        } else if diag.kind == DiagramKind::Deployment {
            check_deployment_antipattern(doc, diag, issues);
        }
    }
}

/// `UML-UC-01`：用例图中单个 Actor 关联超过 3 条 `Association` 边，或 `Association` 边自带标签长度 `> 12` 字符。
fn check_use_case_antipattern(
    doc: &ProjectDocument,
    diag: &DiagramDocument,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut actor_assoc_counts: HashMap<&str, usize> = HashMap::new();
    let mut long_label_count = 0usize;

    for edge in &diag.edges {
        if edge.kind != RelationKind::Association {
            continue;
        }
        *actor_assoc_counts.entry(edge.source_node_id.as_str()).or_insert(0) += 1;
        if edge.target_node_id != edge.source_node_id {
            *actor_assoc_counts.entry(edge.target_node_id.as_str()).or_insert(0) += 1;
        }
        if edge.label.trim().chars().count() > 12 {
            long_label_count += 1;
        }
    }

    let mut violated_actors: Vec<(&NodePresentation, usize)> = Vec::new();
    for node in &diag.nodes {
        if resolve_node_semantic_kind(doc, node) == Some(SemanticKind::Actor) {
            let count = actor_assoc_counts.get(node.id.as_str()).copied().unwrap_or(0);
            if count > 3 {
                violated_actors.push((node, count));
            }
        }
    }

    if !violated_actors.is_empty() || long_label_count > 0 {
        let first_el = violated_actors
            .first()
            .and_then(|(n, _)| n.element_id.clone());
        let actor_detail = violated_actors
            .iter()
            .map(|(n, c)| {
                let name = n
                    .element_id
                    .as_deref()
                    .and_then(|eid| doc.elements.get(eid))
                    .map(|e| e.name.as_str())
                    .unwrap_or(n.id.as_str());
                format!("{name}({c}条)")
            })
            .collect::<Vec<_>>()
            .join(", ");
        issues.push(ValidationIssue {
            code: "UML-UC-01".to_string(),
            severity: ValidationSeverity::Warning,
            resolved: false,
            message: format!(
                "用例图「{}」违反 UML 2.5 规范：{}（超过 3 条 Association 关联或 Association 自带标签 > 12 字符）",
                diag.name,
                if !actor_detail.is_empty() && long_label_count > 0 {
                    format!("参与者高扇出 [{actor_detail}] 且存在 {long_label_count} 条过长关联标签")
                } else if !actor_detail.is_empty() {
                    format!("参与者关联过载 [{actor_detail}]")
                } else {
                    format!("存在 {long_label_count} 条长度超过 12 字符的 Association 标签")
                }
            ),
            diagram_id: Some(diag.id.clone()),
            element_id: first_el,
        });
    }
}

/// `UML-DEP-01`：部署图存在 `Node` 与 `>= 3` 个构件/制品，但全部未设置 `parent_node_id` 嵌套且外部部署连线 `>= 6`。
fn check_deployment_antipattern(
    doc: &ProjectDocument,
    diag: &DiagramDocument,
    issues: &mut Vec<ValidationIssue>,
) {
    let has_node = diag
        .nodes
        .iter()
        .any(|n| resolve_node_semantic_kind(doc, n) == Some(SemanticKind::Node));
    let comp_or_artifact: Vec<&NodePresentation> = diag
        .nodes
        .iter()
        .filter(|n| {
            matches!(
                resolve_node_semantic_kind(doc, n),
                Some(SemanticKind::Component | SemanticKind::Artifact)
            )
        })
        .collect();
    let all_unnested = !comp_or_artifact.is_empty()
        && comp_or_artifact
            .iter()
            .all(|n| n.parent_node_id.as_deref().map_or(true, |p| p.trim().is_empty()));

    if has_node && comp_or_artifact.len() >= 3 && all_unnested && diag.edges.len() >= 6 {
        issues.push(ValidationIssue {
            code: "UML-DEP-01".to_string(),
            severity: ValidationSeverity::Warning,
            resolved: false,
            message: format!(
                "部署图「{}」存在 {} 个未嵌套构件/制品且外部连线达 {} 条，建议改用物理 Node 容器的 parent_node_id 嵌套表示部署关系",
                diag.name,
                comp_or_artifact.len(),
                diag.edges.len()
            ),
            diagram_id: Some(diag.id.clone()),
            element_id: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astahrust_model::{
        DiagramLevel, EdgePresentation, EdgeRouteStyle, PackageNode, Point2D, SemanticElement,
    };

    #[test]
    fn geometry_and_modeling_antipattern_rules_detect_violations() {
        let mut doc = ProjectDocument::new("p-rules", "RulesTest", "");
        // 添加一个虚拟需求防止触发 REV-REQ-01，以完整验证其他规则
        doc.elements.insert(
            "a1".into(),
            SemanticElement::minimal("a1", SemanticKind::Actor, "User"),
        );
        for i in 1..=4 {
            let id = format!("uc{i}");
            doc.elements.insert(
                id.clone(),
                SemanticElement::minimal(id, SemanticKind::UseCase, format!("UseCase{i}")),
            );
        }

        // 1. 构造含节点重叠 (LAY-OVERLAP-01) 与用例反模式 (UML-UC-01) 的用例图
        let mut uc_diag =
            DiagramDocument::empty("d_uc", DiagramKind::UseCase, "BadUseCase", DiagramLevel::L1);
        let mut n_actor = NodePresentation::for_element("na", "a1", "actor", 100.0, 100.0);
        n_actor.w = 80.0;
        n_actor.h = 80.0;
        uc_diag.nodes.push(n_actor);
        for i in 1..=4 {
            // uc1 与 uc2 故意重叠
            let y = if i <= 2 { 100.0 } else { 240.0 + (i as f64) * 90.0 };
            let mut n = NodePresentation::for_element(
                format!("nuc{i}"),
                format!("uc{i}"),
                "use_case",
                260.0,
                y,
            );
            n.w = 140.0;
            n.h = 60.0;
            uc_diag.nodes.push(n);
            uc_diag.edges.push(EdgePresentation {
                id: format!("e_uc_{i}"),
                relation_id: None,
                kind: RelationKind::Association,
                source_node_id: "na".into(),
                target_node_id: format!("nuc{i}"),
                label: if i == 1 {
                    "这是一段超过十二个字符的错误关联线标签描述".into()
                } else {
                    String::new()
                },
                style: EdgeRouteStyle::Straight,
                waypoints: vec![],
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: None,
                target_handle: None,
            });
        }
        doc.diagrams.insert(uc_diag.id.clone(), uc_diag);

        // 2. 构造含穿芯与交叉、及未嵌套部署图 (UML-DEP-01)
        doc.elements.insert(
            "node1".into(),
            SemanticElement::minimal("node1", SemanticKind::Node, "AppServer"),
        );
        for i in 1..=3 {
            doc.elements.insert(
                format!("comp{i}"),
                SemanticElement::minimal(format!("comp{i}"), SemanticKind::Component, format!("Svc{i}")),
            );
        }
        let mut dep_diag = DiagramDocument::empty(
            "d_dep",
            DiagramKind::Deployment,
            "FlatDeployment",
            DiagramLevel::L2,
        );
        dep_diag
            .nodes
            .push(NodePresentation::for_element("dn", "node1", "node", 40.0, 40.0));
        for i in 1..=3 {
            let mut cn = NodePresentation::for_element(
                format!("dc{i}"),
                format!("comp{i}"),
                "component",
                300.0 + (i as f64) * 220.0,
                100.0,
            );
            cn.w = 140.0;
            cn.h = 80.0;
            dep_diag.nodes.push(cn);
        }
        for i in 1..=6 {
            let target = format!("dc{}", ((i - 1) % 3) + 1);
            dep_diag.edges.push(EdgePresentation {
                id: format!("ed{i}"),
                relation_id: None,
                kind: RelationKind::Dependency,
                source_node_id: "dn".into(),
                target_node_id: target,
                label: "deploy".into(),
                style: EdgeRouteStyle::Straight,
                waypoints: vec![
                    Point2D { x: 100.0, y: 100.0 + (i as f64) * 5.0 },
                    Point2D { x: 800.0, y: 140.0 },
                ],
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: None,
                target_handle: None,
            });
        }
        doc.diagrams.insert(dep_diag.id.clone(), dep_diag);

        // 2.5 构造超密度类图 (>25 节点) 与 >2 处交叉边 (MOD-DENSITY-01 & LAY-CROSS-03)
        let mut dense_diag =
            DiagramDocument::empty("d_dense", DiagramKind::Class, "DenseClass", DiagramLevel::L1);
        for i in 1..=26 {
            let cid = format!("dense_c_{i}");
            doc.elements.insert(
                cid.clone(),
                SemanticElement::minimal(cid.clone(), SemanticKind::Class, format!("DenseC{i}")),
            );
            let mut cn = NodePresentation::for_element(
                format!("dn_{i}"),
                cid,
                "class",
                ((i - 1) % 6) as f64 * 220.0,
                ((i - 1) / 6) as f64 * 140.0,
            );
            cn.w = 120.0;
            cn.h = 60.0;
            dense_diag.nodes.push(cn);
        }
        // 3 条边交叉出 > 2 个内点交点
        for (idx, (p0, p1)) in [
            (Point2D { x: 0.0, y: 0.0 }, Point2D { x: 200.0, y: 200.0 }),
            (Point2D { x: 0.0, y: 200.0 }, Point2D { x: 200.0, y: 0.0 }),
            (Point2D { x: 20.0, y: 100.0 }, Point2D { x: 180.0, y: 100.0 }),
            (Point2D { x: 100.0, y: 20.0 }, Point2D { x: 100.0, y: 180.0 }),
        ]
        .into_iter()
        .enumerate()
        {
            dense_diag.edges.push(EdgePresentation {
                id: format!("ex_{idx}"),
                relation_id: None,
                kind: RelationKind::Dependency,
                source_node_id: format!("dn_{}", idx * 2 + 1),
                target_node_id: format!("dn_{}", idx * 2 + 2),
                label: String::new(),
                style: EdgeRouteStyle::Straight,
                waypoints: vec![p0, p1],
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: None,
                target_handle: None,
            });
        }
        doc.diagrams.insert(dense_diag.id.clone(), dense_diag);

        let issues = validate_rules(&doc);
        let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"LAY-OVERLAP-01"), "missing LAY-OVERLAP-01: {codes:?}");
        assert!(codes.contains(&"LAY-PIERCE-02"), "missing LAY-PIERCE-02: {codes:?}");
        assert!(codes.contains(&"LAY-CROSS-03"), "missing LAY-CROSS-03: {codes:?}");
        assert!(codes.contains(&"MOD-DENSITY-01"), "missing MOD-DENSITY-01: {codes:?}");
        assert!(codes.contains(&"UML-UC-01"), "missing UML-UC-01: {codes:?}");
        assert!(codes.contains(&"UML-DEP-01"), "missing UML-DEP-01: {codes:?}");

        // 3. 验证纯代码逆向初始态仅产生 REV-REQ-01 Info 而不刷屏 DES-ORPHAN-01
        let mut rev_doc = ProjectDocument::new("p-rev", "Reversed", "");
        rev_doc.packages.push(PackageNode {
            id: "pkg-1".into(),
            name: "service".into(),
            logical_name: None,
            parent_id: None,
            language: Some("java".into()),
            module_root: Some("src/main/java".into()),
            layer: None,
        });
        let mut cls = SemanticElement::minimal("c1", SemanticKind::Class, "OrderService");
        cls.source_path = Some("src/main/java/OrderService.java".into());
        cls.tags.insert("semantic_source".into(), "inferred".into());
        rev_doc.elements.insert(cls.id.clone(), cls);

        let rev_issues = validate_rules(&rev_doc);
        assert!(
            rev_issues
                .iter()
                .any(|i| i.code == "REV-REQ-01" && i.severity == ValidationSeverity::Info),
            "expected REV-REQ-01 info: {rev_issues:?}"
        );
        assert!(
            !rev_issues.iter().any(|i| i.code == "DES-ORPHAN-01"),
            "reverse initial state should not emit DES-ORPHAN-01: {rev_issues:?}"
        );
    }

    #[test]
    fn test_folded_noise_and_mapper_skip_uml_int_02() {
        let mut doc = ProjectDocument::new("p-noise", "NoiseCheck", "");

        let mut folded_cls = SemanticElement::minimal("el_noise", SemanticKind::Class, "SysLogHelper");
        folded_cls.tags.insert("folded_noise".into(), "true".into());
        doc.elements.insert(folded_cls.id.clone(), folded_cls);

        let mut mapper_iface =
            SemanticElement::minimal("el_mapper", SemanticKind::Interface, "OrderMapper");
        mapper_iface.stereotypes.push("Mapper".into());
        mapper_iface.tags.insert("folded_noise".into(), "true".into());
        doc.elements.insert(mapper_iface.id.clone(), mapper_iface);

        let mut visible_mapper =
            SemanticElement::minimal("el_vis_mapper", SemanticKind::Interface, "DeviceMapper");
        visible_mapper.stereotypes.push("Mapper".into());
        doc.elements.insert(visible_mapper.id.clone(), visible_mapper);

        let mut class_diag =
            DiagramDocument::empty("d_cls", DiagramKind::Class, "DomainClasses", DiagramLevel::L1);
        class_diag.nodes.push(NodePresentation::for_element(
            "n_vis_mapper",
            "el_vis_mapper",
            "interface",
            100.0,
            100.0,
        ));
        doc.diagrams.insert(class_diag.id.clone(), class_diag);

        let issues = validate_rules(&doc);
        let uml_int_02: Vec<_> = issues.iter().filter(|i| i.code == "UML-INT-02").collect();
        assert!(
            uml_int_02.is_empty(),
            "folded noise and Mapper/Repository interfaces should skip UML-INT-02: {uml_int_02:?}"
        );
    }

    #[test]
    fn dual_space_reversed_elements_skip_orphan_int_dfd_but_keep_geometry_audit() {
        use astahrust_model::{ModelLayer, RequirementCategory, RequirementPriority, RequirementSpec, RequirementStatus};

        let mut doc = ProjectDocument::new("p-dual-rules", "DualRules", "");
        doc.packages.push(PackageNode {
            id: "pkg_des".into(),
            name: "03_domain".into(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: Some(ModelLayer::Design),
        });
        doc.packages.push(PackageNode {
            id: "pkg_rev".into(),
            name: "90_code_reality".into(),
            logical_name: None,
            parent_id: None,
            language: Some("java".into()),
            module_root: None,
            layer: Some(ModelLayer::Reversed),
        });
        doc.requirements.insert(
            "req1".into(),
            RequirementSpec {
                id: "req1".into(),
                code: "FR-01".into(),
                category: RequirementCategory::Functional,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Confirmed,
                title: "核心需求".into(),
                description: String::new(),
                probe_dimension: None,
                gap_note: None,
                source_clause_ids: vec![],
                acceptance_criteria: vec![],
                ooad: Default::default(),
                stakeholder: None,
            },
        );

        let mut des_cls = SemanticElement::minimal("el_des", SemanticKind::Class, "CoreOrder");
        des_cls.package_id = Some("pkg_des".into());
        des_cls.origin = Some(ModelLayer::Design);
        des_cls.requirement_ids.push("req1".into());
        doc.elements.insert(des_cls.id.clone(), des_cls);

        // 逆向元素：无需求、未实现接口、孤立 Process，都不应触发 DES-ORPHAN-01 / UML-INT-02 / DFD-BAL-01
        let mut rev_cls =
            SemanticElement::minimal("el_rev_cls", SemanticKind::Class, "LegacyHelper");
        rev_cls.package_id = Some("pkg_rev".into());
        rev_cls.origin = Some(ModelLayer::Reversed);
        doc.elements.insert(rev_cls.id.clone(), rev_cls);

        let mut rev_iface =
            SemanticElement::minimal("el_rev_iface", SemanticKind::Interface, "LegacyPort");
        rev_iface.package_id = Some("pkg_rev".into());
        rev_iface.origin = Some(ModelLayer::Reversed);
        doc.elements.insert(rev_iface.id.clone(), rev_iface);

        let mut rev_proc =
            SemanticElement::minimal("el_rev_proc", SemanticKind::Process, "P1_Legacy");
        rev_proc.package_id = Some("pkg_rev".into());
        rev_proc.origin = Some(ModelLayer::Reversed);
        doc.elements.insert(rev_proc.id.clone(), rev_proc);

        let mut des_diag =
            DiagramDocument::empty("d_des", DiagramKind::Class, "DesignClass", DiagramLevel::L1);
        des_diag.nodes.push(NodePresentation::for_element(
            "n_des", "el_des", "class", 50.0, 50.0,
        ));
        doc.diagrams.insert(des_diag.id.clone(), des_diag);

        // 逆向图存在故意重叠节点，应继续触发 LAY-OVERLAP-01 几何门禁
        let mut rev_diag =
            DiagramDocument::empty("d_rev", DiagramKind::Class, "RevClass", DiagramLevel::L1);
        rev_diag.owner_package_id = Some("pkg_rev".into());
        rev_diag.nodes.push(NodePresentation::for_element(
            "n_rev_1",
            "el_rev_cls",
            "class",
            100.0,
            100.0,
        ));
        rev_diag.nodes.push(NodePresentation::for_element(
            "n_rev_2",
            "el_rev_iface",
            "interface",
            110.0,
            110.0,
        ));
        doc.diagrams.insert(rev_diag.id.clone(), rev_diag);

        let issues = validate_rules(&doc);
        assert!(
            !issues
                .iter()
                .any(|i| matches!(i.code.as_str(), "DES-ORPHAN-01" | "UML-INT-02" | "DFD-BAL-01")),
            "Reversed 元素不应触发正向孤儿/未实现/DFD失衡规则: {issues:?}"
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code == "LAY-OVERLAP-01" && i.diagram_id.as_deref() == Some("d_rev")),
            "逆向图表仍须严格执行 LAY-OVERLAP-01 几何门禁: {issues:?}"
        );
    }
}
