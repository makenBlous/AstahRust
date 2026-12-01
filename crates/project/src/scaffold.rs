//! 准备闸门检查与 `L0 ➔ L1 ➔ L2` 三阶渐进建模脚手架引擎。
//!
//! 根据需求基线、OOAD 提取结果与当前追溯缺口，预览并原子生成：
//! - **OOAD 成员补建**：自动补齐 `missing_ooad_members`；
//! - **L0 宏观边界**：用例图与缺失的 `UseCase` / `Actor` 节点；
//! - **L1 领域与交互**：缺失领域类、`Class` 图与带 `alt` 异常分支的下钻 `Sequence` 时序图；
//! - **L2 状态与 ER 实体关系模型**：状态机图与 `EntityRelationship` 实体投影及追溯连线。

use std::collections::BTreeSet;

use astahrust_model::{
    ColumnDef, DiagramKind, DiagramLevel, EdgeRouteStyle, JournalActor, ProjectDocument,
    RelationEnd, RelationKind, RequirementCategory, RequirementStatus, SemanticKind,
    TraceabilityReport,
};
use serde::{Deserialize, Serialize};

use crate::batch::{apply_batch_in_memory, BatchOp, BatchResult};
use crate::store::ProjectError;
use crate::traceability::compute_traceability;

/// 三阶渐进建模向导选项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaffoldSelection {
    pub l0: bool,
    pub l1: bool,
    pub l2: bool,
    #[serde(default)]
    pub skip_unconfirmed: bool,
}

impl ScaffoldSelection {
    /// 全选 L0/L1/L2 三个阶段（不跳过未确认需求检查）。
    pub fn all() -> Self {
        Self {
            l0: true,
            l1: true,
            l2: true,
            skip_unconfirmed: false,
        }
    }
}

impl Default for ScaffoldSelection {
    fn default() -> Self {
        Self::all()
    }
}

/// 准备闸门检查结论。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaffoldGateCheck {
    pub ready: bool,
    pub unmapped_clauses: usize,
    pub open_requirements: usize,
    pub missing_ooad_members: usize,
    pub blocking_reasons: Vec<String>,
}

/// 单条脚手架待生成动作预览。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaffoldActionPreview {
    pub stage: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}

/// 按建模阶段分组的预览清单。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaffoldStagePreview {
    pub stage: String,
    pub title: String,
    pub items: Vec<ScaffoldActionPreview>,
}

/// 三阶脚手架完整预览报告。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaffoldPreview {
    pub gate: ScaffoldGateCheck,
    pub stages: Vec<ScaffoldStagePreview>,
    pub items: Vec<ScaffoldActionPreview>,
}

/// 预览准备闸门与 `L0 -> L1 -> L2` 三阶建模待生成动作。
pub fn preview_three_stage_scaffold(
    doc: &ProjectDocument,
    sel: &ScaffoldSelection,
) -> ScaffoldPreview {
    let report = compute_traceability(doc);
    let gate = evaluate_gate(doc, &report, sel);

    let mut l0_items = Vec::new();
    let mut l1_items = Vec::new();
    let mut l2_items = Vec::new();

    if sel.l0 {
        collect_l0_previews(doc, &report, sel, &mut l0_items);
    }
    if sel.l1 {
        collect_l1_previews(doc, &report, sel, &mut l1_items);
    }
    if sel.l2 {
        collect_l2_previews(doc, &report, sel, &mut l2_items);
    }

    let mut all_items = Vec::new();
    all_items.extend(l0_items.clone());
    all_items.extend(l1_items.clone());
    all_items.extend(l2_items.clone());

    let stages = vec![
        ScaffoldStagePreview {
            stage: "L0".to_string(),
            title: "L0 宏观边界与用例入口".to_string(),
            items: l0_items,
        },
        ScaffoldStagePreview {
            stage: "L1".to_string(),
            title: "L1 领域类、OOAD 成员补建与下钻时序".to_string(),
            items: l1_items,
        },
        ScaffoldStagePreview {
            stage: "L2".to_string(),
            title: "L2 状态机与 ER 实体关系模型".to_string(),
            items: l2_items,
        },
    ];

    ScaffoldPreview {
        gate,
        stages,
        items: all_items,
    }
}

/// 按所选阶段生成完整 `BatchOp` 序列，并通过 `apply_batch_in_memory` 原子落入模型与日志。
pub fn apply_three_stage_scaffold(
    doc: &mut ProjectDocument,
    sel: &ScaffoldSelection,
    actor: JournalActor,
) -> Result<BatchResult, ProjectError> {
    let report = compute_traceability(doc);
    let mut ops: Vec<BatchOp> = Vec::new();

    // 基础命名空间包（若项目尚无包，建立一个根业务域包）
    let domain_pkg_ref = if let Some(existing_pkg) = doc.packages.first() {
        existing_pkg.id.clone()
    } else {
        let ref_id = "$pkg_domain".to_string();
        ops.push(BatchOp::UpsertPackage {
            ref_id: Some(ref_id.clone()),
            id: None,
            name: "domain".to_string(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        });
        ref_id
    };

    // 按需筛出待参与建模的需求列表
    let target_reqs: Vec<_> = doc
        .requirements
        .values()
        .filter(|r| !sel.skip_unconfirmed || r.status == RequirementStatus::Confirmed)
        .collect();

    let mut l0_uc_refs: Vec<(String, String)> = Vec::new(); // (req_id, uc_ref_or_id)
    let mut l1_class_refs: Vec<(String, String, String)> = Vec::new(); // (req_id, el_ref_or_id, name)

    // ------------------------------------------------------------------------
    // L0: 用例图与缺失 UseCase / Actor
    // ------------------------------------------------------------------------
    if sel.l0 {
        let uc_diag_ref = find_or_create_diagram_op(
            doc,
            DiagramKind::UseCase,
            DiagramLevel::L0,
            "L0 业务用例总览",
            Some(domain_pkg_ref.clone()),
            None,
            None,
            "$diag_l0_uc",
            &mut ops,
        );

        let actor_ref = if let Some(existing_actor) = doc
            .elements
            .values()
            .find(|el| el.kind == SemanticKind::Actor)
        {
            existing_actor.id.clone()
        } else {
            let actor_id_ref = "$el_actor_main".to_string();
            ops.push(BatchOp::UpsertElement {
                ref_id: Some(actor_id_ref.clone()),
                id: None,
                kind: SemanticKind::Actor,
                name: "PrimaryUser".to_string(),
                logical_name: Some("主要使用者".to_string()),
                package_id: Some(domain_pkg_ref.clone()),
                code: None,
                stereotypes: Vec::new(),
                description: "三阶向导生成的业务核心角色".to_string(),
                attributes: Vec::new(),
                operations: Vec::new(),
                columns: Vec::new(),
                enum_literals: Vec::new(),
                state_behaviors: None,
                requirement_ids: target_reqs.iter().map(|r| r.id.clone()).collect(),
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            });
            actor_id_ref
        };

        let actor_node_ref = "$node_l0_actor".to_string();
        if !diagram_has_element(doc, &uc_diag_ref, &actor_ref) {
            ops.push(BatchOp::AddNodePresentation {
                ref_id: Some(actor_node_ref.clone()),
                id: None,
                diagram_id: uc_diag_ref.clone(),
                element_id: Some(actor_ref.clone()),
                custom_title: None,
                custom_guard: None,
                custom_else: None,
                node_type: "actor".to_string(),
                x: 80.0,
                y: 160.0,
                w: Some(100.0),
                h: Some(120.0),
                pinned: false,
                parent_node_id: None,
                view: None,
            });
        }

        if target_reqs.is_empty() {
            // 空项目也生成一个示例系统用例，保证脚手架立即可视化
            let uc_ref = "$el_uc_core".to_string();
            ops.push(BatchOp::UpsertElement {
                ref_id: Some(uc_ref.clone()),
                id: None,
                kind: SemanticKind::UseCase,
                name: "CoreWorkflow".to_string(),
                logical_name: Some("核心业务流程".to_string()),
                package_id: Some(domain_pkg_ref.clone()),
                code: None,
                stereotypes: Vec::new(),
                description: "L0 初始用例占位".to_string(),
                attributes: Vec::new(),
                operations: Vec::new(),
                columns: Vec::new(),
                enum_literals: Vec::new(),
                state_behaviors: None,
                requirement_ids: Vec::new(),
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            });
            let uc_node_ref = "$node_l0_uc_core".to_string();
            ops.push(BatchOp::AddNodePresentation {
                ref_id: Some(uc_node_ref.clone()),
                id: None,
                diagram_id: uc_diag_ref.clone(),
                element_id: Some(uc_ref.clone()),
                custom_title: None,
                custom_guard: None,
                custom_else: None,
                node_type: "use-case".to_string(),
                x: 320.0,
                y: 160.0,
                w: Some(180.0),
                h: Some(90.0),
                pinned: false,
                parent_node_id: None,
                view: None,
            });
            let rel_ref = "$rel_l0_core".to_string();
            ops.push(BatchOp::UpsertRelation {
                ref_id: Some(rel_ref.clone()),
                id: None,
                kind: RelationKind::Association,
                name: String::new(),
                logical_name: None,
                source_id: actor_ref,
                target_id: uc_ref,
                stereotype: None,
                guard: None,
                effect: None,
                source_end: RelationEnd::default(),
                target_end: RelationEnd::default(),
            });
            ops.push(BatchOp::AddEdgePresentation {
                ref_id: None,
                id: None,
                diagram_id: uc_diag_ref,
                relation_id: Some(rel_ref),
                kind: RelationKind::Association,
                source_node_id: actor_node_ref,
                target_node_id: uc_node_ref,
                label: String::new(),
                style: EdgeRouteStyle::Straight,
                waypoints: Vec::new(),
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: None,
                target_handle: None,
            });
        } else {
            for (idx, req) in target_reqs.iter().enumerate() {
                let existing_uc = doc.elements.values().find(|el| {
                    el.kind == SemanticKind::UseCase && el.requirement_ids.contains(&req.id)
                });
                let uc_id_or_ref = if let Some(uc) = existing_uc {
                    uc.id.clone()
                } else {
                    let r = format!("$el_uc_{idx}");
                    ops.push(BatchOp::UpsertElement {
                        ref_id: Some(r.clone()),
                        id: None,
                        kind: SemanticKind::UseCase,
                        name: req.title.clone(),
                        logical_name: Some(req.code.clone()),
                        package_id: Some(domain_pkg_ref.clone()),
                        code: Some(req.code.clone()),
                        stereotypes: Vec::new(),
                        description: req.description.clone(),
                        attributes: Vec::new(),
                        operations: Vec::new(),
                        columns: Vec::new(),
                        enum_literals: Vec::new(),
                        state_behaviors: None,
                        requirement_ids: vec![req.id.clone()],
                        source_path: None,
                        mapped_table_id: None,
                        origin: None,
                        realized_by_ids: None,
                        agent_added: true,
                    });
                    r
                };
                l0_uc_refs.push((req.id.clone(), uc_id_or_ref.clone()));

                if !diagram_has_element(doc, &uc_diag_ref, &uc_id_or_ref) {
                    let node_ref = format!("$node_l0_uc_{idx}");
                    ops.push(BatchOp::AddNodePresentation {
                        ref_id: Some(node_ref.clone()),
                        id: None,
                        diagram_id: uc_diag_ref.clone(),
                        element_id: Some(uc_id_or_ref.clone()),
                        custom_title: None,
                        custom_guard: None,
                        custom_else: None,
                        node_type: "use-case".to_string(),
                        x: 340.0,
                        y: 80.0 + (idx as f64) * 130.0,
                        w: Some(190.0),
                        h: Some(90.0),
                        pinned: false,
                        parent_node_id: None,
                        view: None,
                    });
                    if !actor_ref.is_empty() && !diagram_has_element(doc, &uc_diag_ref, &actor_ref) {
                        let rel_ref = format!("$rel_l0_uc_{idx}");
                        ops.push(BatchOp::UpsertRelation {
                            ref_id: Some(rel_ref.clone()),
                            id: None,
                            kind: RelationKind::Association,
                            name: String::new(),
                            logical_name: None,
                            source_id: actor_ref.clone(),
                            target_id: uc_id_or_ref,
                            stereotype: None,
                            guard: None,
                            effect: None,
                            source_end: RelationEnd::default(),
                            target_end: RelationEnd::default(),
                        });
                        ops.push(BatchOp::AddEdgePresentation {
                            ref_id: None,
                            id: None,
                            diagram_id: uc_diag_ref.clone(),
                            relation_id: Some(rel_ref),
                            kind: RelationKind::Association,
                            source_node_id: actor_node_ref.clone(),
                            target_node_id: node_ref,
                            label: String::new(),
                            style: EdgeRouteStyle::Straight,
                            waypoints: Vec::new(),
                            y_offset: None,
                            source_label: None,
                            target_label: None,
                            source_handle: None,
                            target_handle: None,
                        });
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------------
    // L1: 领域类图 + OOAD 成员补建 + 带 alt 异常分支的下钻时序图
    // ------------------------------------------------------------------------
    if sel.l1 {
        let cls_diag_ref = find_or_create_diagram_op(
            doc,
            DiagramKind::Class,
            DiagramLevel::L1,
            "L1 领域类模型",
            Some(domain_pkg_ref.clone()),
            None,
            None,
            "$diag_l1_cls",
            &mut ops,
        );

        let mut seen_classes: BTreeSet<String> = BTreeSet::new();
        for (idx, req) in target_reqs.iter().enumerate() {
            // 先找现有关联类，否则根据 ooad.objects 或默认名称建类
            let existing_cls = doc.elements.values().find(|el| {
                matches!(
                    el.kind,
                    SemanticKind::Class | SemanticKind::Service | SemanticKind::Interface
                ) && el.requirement_ids.contains(&req.id)
            });
            let (cls_id_or_ref, cls_name) = if let Some(el) = existing_cls {
                (el.id.clone(), el.name.clone())
            } else {
                let candidate_name = req
                    .ooad
                    .objects
                    .iter()
                    .find(|o| !matches!(o.kind, SemanticKind::Actor))
                    .map(|o| o.target.clone())
                    .unwrap_or_else(|| format!("DomainService{}", idx + 1));
                if let Some(by_name) = doc.elements.values().find(|e| e.name == candidate_name) {
                    (by_name.id.clone(), by_name.name.clone())
                } else {
                    let r = format!("$el_cls_{idx}");
                    if seen_classes.insert(candidate_name.clone()) {
                        ops.push(BatchOp::UpsertElement {
                            ref_id: Some(r.clone()),
                            id: None,
                            kind: SemanticKind::Class,
                            name: candidate_name.clone(),
                            logical_name: None,
                            package_id: Some(domain_pkg_ref.clone()),
                            code: None,
                            stereotypes: Vec::new(),
                            description: format!("为需求 {} 构建的领域核心类", req.code),
                            attributes: Vec::new(),
                            operations: Vec::new(),
                            columns: Vec::new(),
                            enum_literals: Vec::new(),
                            state_behaviors: None,
                            requirement_ids: vec![req.id.clone()],
                            source_path: None,
                            mapped_table_id: None,
                            origin: None,
                            realized_by_ids: None,
                            agent_added: true,
                        });
                    }
                    (r, candidate_name)
                }
            };
            l1_class_refs.push((req.id.clone(), cls_id_or_ref.clone(), cls_name.clone()));

            if !diagram_has_element(doc, &cls_diag_ref, &cls_id_or_ref) {
                ops.push(BatchOp::AddNodePresentation {
                    ref_id: None,
                    id: None,
                    diagram_id: cls_diag_ref.clone(),
                    element_id: Some(cls_id_or_ref.clone()),
                    custom_title: None,
                    custom_guard: None,
                    custom_else: None,
                    node_type: "class".to_string(),
                    x: 120.0 + ((idx % 3) as f64) * 260.0,
                    y: 100.0 + ((idx / 3) as f64) * 180.0,
                    w: Some(210.0),
                    h: Some(130.0),
                    pinned: false,
                    parent_node_id: None,
                    view: None,
                });
            }

            // 补建该需求的缺口 OOAD 成员
            if let Some(row) = report.rows.iter().find(|r| r.requirement_id == req.id) {
                for missing in &row.missing_ooad_members {
                    let target = missing
                        .target_element_id
                        .clone()
                        .unwrap_or_else(|| cls_id_or_ref.clone());
                    ops.push(BatchOp::ProvisionOoadMember {
                        requirement_id: Some(req.id.clone()),
                        target_element_id: target,
                        kind: missing.kind,
                        member_dsl: missing.member_dsl.clone(),
                    });
                }
            }

            // 为功能需求或有验收标准的需求生成带 `alt` 异常分支的下钻时序图
            if matches!(req.category, RequirementCategory::Functional)
                || !req.acceptance_criteria.is_empty()
            {
                let seq_diag_ref = format!("$diag_seq_{idx}");
                let owner_uc = l0_uc_refs
                    .iter()
                    .find(|(rid, _)| rid == &req.id)
                    .map(|(_, uc)| uc.clone());
                let parent_diag = if sel.l0 {
                    Some("$diag_l0_uc".to_string())
                } else {
                    None
                };
                // 仅在不存在同名时序图时创建
                let seq_name = format!("L1 时序：{}", req.code);
                if !doc.diagrams.values().any(|d| d.name == seq_name) {
                    ops.push(BatchOp::CreateDiagram {
                        ref_id: Some(seq_diag_ref.clone()),
                        id: None,
                        kind: DiagramKind::Sequence,
                        name: seq_name,
                        logical_name: None,
                        level: DiagramLevel::L1,
                        owner_package_id: Some(domain_pkg_ref.clone()),
                        owner_element_id: owner_uc,
                        parent_diagram_id: parent_diag,
                        agent_added: true,
                    });
                    let caller_ref = format!("$el_seq_caller_{idx}");
                    let callee_ref = format!("$el_seq_callee_{idx}");
                    ops.push(BatchOp::UpsertElement {
                        ref_id: Some(caller_ref.clone()),
                        id: None,
                        kind: SemanticKind::Lifeline,
                        name: "ClientBoundary".to_string(),
                        logical_name: Some("调用入口".to_string()),
                        package_id: Some(domain_pkg_ref.clone()),
                        code: None,
                        stereotypes: Vec::new(),
                        description: format!("{} 交互入口生命线", req.code),
                        attributes: Vec::new(),
                        operations: Vec::new(),
                        columns: Vec::new(),
                        enum_literals: Vec::new(),
                        state_behaviors: None,
                        requirement_ids: vec![req.id.clone()],
                        source_path: None,
                        mapped_table_id: None,
                        origin: None,
                        realized_by_ids: None,
                        agent_added: true,
                    });
                    ops.push(BatchOp::UpsertElement {
                        ref_id: Some(callee_ref.clone()),
                        id: None,
                        kind: SemanticKind::Lifeline,
                        name: cls_name.clone(),
                        logical_name: None,
                        package_id: Some(domain_pkg_ref.clone()),
                        code: None,
                        stereotypes: Vec::new(),
                        description: format!("{} 领域执行生命线", req.code),
                        attributes: Vec::new(),
                        operations: Vec::new(),
                        columns: Vec::new(),
                        enum_literals: Vec::new(),
                        state_behaviors: None,
                        requirement_ids: vec![req.id.clone()],
                        source_path: None,
                        mapped_table_id: None,
                        origin: None,
                        realized_by_ids: None,
                        agent_added: true,
                    });
                    let alt_ref = format!("$el_seq_alt_{idx}");
                    ops.push(BatchOp::UpsertElement {
                        ref_id: Some(alt_ref.clone()),
                        id: None,
                        kind: SemanticKind::CombinedFragment,
                        name: "alt".to_string(),
                        logical_name: None,
                        package_id: Some(domain_pkg_ref.clone()),
                        code: None,
                        stereotypes: Vec::new(),
                        description: "前置校验通过 / 异常拦截分支".to_string(),
                        attributes: Vec::new(),
                        operations: Vec::new(),
                        columns: Vec::new(),
                        enum_literals: Vec::new(),
                        state_behaviors: None,
                        requirement_ids: vec![req.id.clone()],
                        source_path: None,
                        mapped_table_id: None,
                        origin: None,
                        realized_by_ids: None,
                        agent_added: true,
                    });

                    let n1 = format!("$node_seq_1_{idx}");
                    let n2 = format!("$node_seq_2_{idx}");
                    ops.push(BatchOp::AddNodePresentation {
                        ref_id: Some(n1.clone()),
                        id: None,
                        diagram_id: seq_diag_ref.clone(),
                        element_id: Some(caller_ref.clone()),
                        custom_title: None,
                        custom_guard: None,
                        custom_else: None,
                        node_type: "lifeline".to_string(),
                        x: 120.0,
                        y: 60.0,
                        w: Some(140.0),
                        h: Some(360.0),
                        pinned: false,
                        parent_node_id: None,
                        view: None,
                    });
                    ops.push(BatchOp::AddNodePresentation {
                        ref_id: Some(n2.clone()),
                        id: None,
                        diagram_id: seq_diag_ref.clone(),
                        element_id: Some(callee_ref.clone()),
                        custom_title: None,
                        custom_guard: None,
                        custom_else: None,
                        node_type: "lifeline".to_string(),
                        x: 380.0,
                        y: 60.0,
                        w: Some(140.0),
                        h: Some(360.0),
                        pinned: false,
                        parent_node_id: None,
                        view: None,
                    });
                    ops.push(BatchOp::AddNodePresentation {
                        ref_id: None,
                        id: None,
                        diagram_id: seq_diag_ref.clone(),
                        element_id: Some(alt_ref),
                        custom_title: Some("alt".to_string()),
                        custom_guard: Some("[校验通过]".to_string()),
                        custom_else: Some("[规则拒绝 / 异常回退]".to_string()),
                        node_type: "combined-fragment".to_string(),
                        x: 92.0,
                        y: 156.0,
                        w: Some(460.0),
                        h: Some(150.0),
                        pinned: false,
                        parent_node_id: None,
                        view: None,
                    });

                    let msg_rel = format!("$rel_seq_msg_{idx}");
                    ops.push(BatchOp::UpsertRelation {
                        ref_id: Some(msg_rel.clone()),
                        id: None,
                        kind: RelationKind::SyncMessage,
                        name: format!("execute{}", req.code.replace('-', "")),
                        logical_name: None,
                        source_id: caller_ref,
                        target_id: callee_ref,
                        stereotype: None,
                        guard: None,
                        effect: None,
                        source_end: RelationEnd::default(),
                        target_end: RelationEnd::default(),
                    });
                    ops.push(BatchOp::AddEdgePresentation {
                        ref_id: None,
                        id: None,
                        diagram_id: seq_diag_ref,
                        relation_id: Some(msg_rel),
                        kind: RelationKind::SyncMessage,
                        source_node_id: n1,
                        target_node_id: n2,
                        label: req.title.clone(),
                        style: EdgeRouteStyle::Straight,
                        waypoints: Vec::new(),
                        y_offset: Some(200.0),
                        source_label: None,
                        target_label: None,
                        source_handle: None,
                        target_handle: None,
                    });
                }
            }
        }

        if target_reqs.is_empty() {
            let cls_ref = "$el_cls_core".to_string();
            ops.push(BatchOp::UpsertElement {
                ref_id: Some(cls_ref.clone()),
                id: None,
                kind: SemanticKind::Class,
                name: "DomainService".to_string(),
                logical_name: Some("核心领域服务".to_string()),
                package_id: Some(domain_pkg_ref.clone()),
                code: None,
                stereotypes: vec!["«service»".to_string()],
                description: "L1 初始领域服务占位".to_string(),
                attributes: Vec::new(),
                operations: Vec::new(),
                columns: Vec::new(),
                enum_literals: Vec::new(),
                state_behaviors: None,
                requirement_ids: Vec::new(),
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            });
            ops.push(BatchOp::AddNodePresentation {
                ref_id: None,
                id: None,
                diagram_id: cls_diag_ref,
                element_id: Some(cls_ref),
                custom_title: None,
                custom_guard: None,
                custom_else: None,
                node_type: "class".to_string(),
                x: 160.0,
                y: 120.0,
                w: Some(200.0),
                h: Some(120.0),
                pinned: false,
                parent_node_id: None,
                view: None,
            });
        }
    }

    // ------------------------------------------------------------------------
    // L2: 状态机图与 ER 实体关系模型
    // ------------------------------------------------------------------------
    if sel.l2 {
        let er_diag_ref = find_or_create_diagram_op(
            doc,
            DiagramKind::EntityRelationship,
            DiagramLevel::L2,
            "L2 ER 实体关系模型",
            Some(domain_pkg_ref.clone()),
            None,
            None,
            "$diag_l2_er",
            &mut ops,
        );

        let st_diag_ref = find_or_create_diagram_op(
            doc,
            DiagramKind::StateMachine,
            DiagramLevel::L2,
            "L2 生命周期状态机",
            Some(domain_pkg_ref.clone()),
            None,
            None,
            "$diag_l2_state",
            &mut ops,
        );

        if target_reqs.is_empty() {
            let tbl_ref = "$el_er_core".to_string();
            ops.push(BatchOp::UpsertElement {
                ref_id: Some(tbl_ref.clone()),
                id: None,
                kind: SemanticKind::ErEntity,
                name: "DomainRecord".to_string(),
                logical_name: Some("核心领域实体".to_string()),
                package_id: Some(domain_pkg_ref.clone()),
                code: None,
                stereotypes: Vec::new(),
                description: "L2 初始 ER 实体占位".to_string(),
                attributes: Vec::new(),
                operations: Vec::new(),
                columns: vec![ColumnDef {
                    name: "id".to_string(),
                    logical_name: Some("主键".to_string()),
                    data_type: "BIGINT".to_string(),
                    pk: true,
                    fk: false,
                    not_null: true,
                    unique: true,
                    default_value: None,
                }],
                enum_literals: Vec::new(),
                state_behaviors: None,
                requirement_ids: Vec::new(),
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            });
            ops.push(BatchOp::AddNodePresentation {
                ref_id: None,
                id: None,
                diagram_id: er_diag_ref,
                element_id: Some(tbl_ref),
                custom_title: None,
                custom_guard: None,
                custom_else: None,
                node_type: "er_entity".to_string(),
                x: 160.0,
                y: 120.0,
                w: Some(220.0),
                h: Some(140.0),
                pinned: false,
                parent_node_id: None,
                view: None,
            });
            let st_ref = "$el_st_init".to_string();
            ops.push(BatchOp::UpsertElement {
                ref_id: Some(st_ref.clone()),
                id: None,
                kind: SemanticKind::State,
                name: "Pending".to_string(),
                logical_name: Some("待处理".to_string()),
                package_id: Some(domain_pkg_ref),
                code: None,
                stereotypes: Vec::new(),
                description: "L2 初始状态占位".to_string(),
                attributes: Vec::new(),
                operations: Vec::new(),
                columns: Vec::new(),
                enum_literals: Vec::new(),
                state_behaviors: None,
                requirement_ids: Vec::new(),
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            });
            ops.push(BatchOp::AddNodePresentation {
                ref_id: None,
                id: None,
                diagram_id: st_diag_ref,
                element_id: Some(st_ref),
                custom_title: None,
                custom_guard: None,
                custom_else: None,
                node_type: "state".to_string(),
                x: 180.0,
                y: 120.0,
                w: Some(160.0),
                h: Some(80.0),
                pinned: false,
                parent_node_id: None,
                view: None,
            });
        } else {
            for (idx, req) in target_reqs.iter().enumerate() {
                let existing_er = doc.elements.values().find(|el| {
                    matches!(el.kind, SemanticKind::ErEntity | SemanticKind::Table)
                        && el.requirement_ids.contains(&req.id)
                });
                let tbl_ref = if let Some(t) = existing_er {
                    t.id.clone()
                } else {
                    let r = format!("$el_er_{idx}");
                    ops.push(BatchOp::UpsertElement {
                        ref_id: Some(r.clone()),
                        id: None,
                        kind: SemanticKind::ErEntity,
                        name: format!("Entity_{}", req.code.replace('-', "_")),
                        logical_name: Some(format!("{} 实体", req.title)),
                        package_id: Some(domain_pkg_ref.clone()),
                        code: None,
                        stereotypes: Vec::new(),
                        description: format!("{} ER 实体", req.code),
                        attributes: Vec::new(),
                        operations: Vec::new(),
                        columns: vec![ColumnDef {
                            name: "id".to_string(),
                            logical_name: Some("主键".to_string()),
                            data_type: "BIGINT".to_string(),
                            pk: true,
                            fk: false,
                            not_null: true,
                            unique: true,
                            default_value: None,
                        }],
                        enum_literals: Vec::new(),
                        state_behaviors: None,
                        requirement_ids: vec![req.id.clone()],
                        source_path: None,
                        mapped_table_id: None,
                        origin: None,
                        realized_by_ids: None,
                        agent_added: true,
                    });
                    r
                };
                if !diagram_has_element(doc, &er_diag_ref, &tbl_ref) {
                    ops.push(BatchOp::AddNodePresentation {
                        ref_id: None,
                        id: None,
                        diagram_id: er_diag_ref.clone(),
                        element_id: Some(tbl_ref),
                        custom_title: None,
                        custom_guard: None,
                        custom_else: None,
                        node_type: "er_entity".to_string(),
                        x: 120.0 + ((idx % 3) as f64) * 260.0,
                        y: 100.0 + ((idx / 3) as f64) * 180.0,
                        w: Some(220.0),
                        h: Some(130.0),
                        pinned: false,
                        parent_node_id: None,
                        view: None,
                    });
                }

                // 若该需求涉及状态或业务规则，补充状态节点
                if matches!(req.category, RequirementCategory::BusinessRule) || idx == 0 {
                    let st_ref = format!("$el_st_{idx}");
                    ops.push(BatchOp::UpsertElement {
                        ref_id: Some(st_ref.clone()),
                        id: None,
                        kind: SemanticKind::State,
                        name: format!("State_{}", req.code),
                        logical_name: Some(req.title.clone()),
                        package_id: Some(domain_pkg_ref.clone()),
                        code: None,
                        stereotypes: Vec::new(),
                        description: req.description.clone(),
                        attributes: Vec::new(),
                        operations: Vec::new(),
                        columns: Vec::new(),
                        enum_literals: Vec::new(),
                        state_behaviors: None,
                        requirement_ids: vec![req.id.clone()],
                        source_path: None,
                        mapped_table_id: None,
                        origin: None,
                        realized_by_ids: None,
                        agent_added: true,
                    });
                    ops.push(BatchOp::AddNodePresentation {
                        ref_id: None,
                        id: None,
                        diagram_id: st_diag_ref.clone(),
                        element_id: Some(st_ref),
                        custom_title: None,
                        custom_guard: None,
                        custom_else: None,
                        node_type: "state".to_string(),
                        x: 140.0 + ((idx % 3) as f64) * 240.0,
                        y: 100.0 + ((idx / 3) as f64) * 140.0,
                        w: Some(170.0),
                        h: Some(80.0),
                        pinned: false,
                        parent_node_id: None,
                        view: None,
                    });
                }
            }
        }
    }

    let _ = l1_class_refs;
    apply_batch_in_memory(doc, actor, "三阶渐进建模脚手架生成", ops)
}

fn evaluate_gate(
    doc: &ProjectDocument,
    report: &TraceabilityReport,
    sel: &ScaffoldSelection,
) -> ScaffoldGateCheck {
    let unmapped_clauses = report
        .metrics
        .active_clauses
        .saturating_sub(report.metrics.mapped_clauses);
    let open_requirements =
        report.metrics.assumption_requirements + report.metrics.question_requirements;
    let missing_ooad_members: usize = report
        .rows
        .iter()
        .map(|r| r.missing_ooad_members.len())
        .sum();

    let mut blocking_reasons = Vec::new();
    if unmapped_clauses > 0 {
        blocking_reasons.push(format!("尚有 {unmapped_clauses} 条有效原文条款未拆解为需求"));
    }
    if open_requirements > 0 && !sel.skip_unconfirmed {
        blocking_reasons.push(format!(
            "尚有 {open_requirements} 条待拍板需求（Assumption/Question）"
        ));
    }
    if doc.glossary.is_empty() && !doc.requirements.is_empty() {
        blocking_reasons.push("术语表为空，建议先确认领域对象统一命名".to_string());
    }

    ScaffoldGateCheck {
        ready: blocking_reasons.is_empty(),
        unmapped_clauses,
        open_requirements,
        missing_ooad_members,
        blocking_reasons,
    }
}

fn collect_l0_previews(
    doc: &ProjectDocument,
    report: &TraceabilityReport,
    sel: &ScaffoldSelection,
    out: &mut Vec<ScaffoldActionPreview>,
) {
    if !doc.diagrams.values().any(|d| d.kind == DiagramKind::UseCase) {
        out.push(ScaffoldActionPreview {
            stage: "L0".to_string(),
            action: "create_diagram".to_string(),
            target: "L0 业务用例总览".to_string(),
            detail: "新建 UseCase 总览图并挂载主要角色".to_string(),
        });
    }
    for row in &report.rows {
        if sel.skip_unconfirmed && row.status != RequirementStatus::Confirmed {
            continue;
        }
        if row.flow_elements.is_empty() {
            out.push(ScaffoldActionPreview {
                stage: "L0".to_string(),
                action: "create_use_case".to_string(),
                target: row.code.clone(),
                detail: format!("为需求「{}」生成用例节点与边界连线", row.title),
            });
        }
    }
}

fn collect_l1_previews(
    doc: &ProjectDocument,
    report: &TraceabilityReport,
    sel: &ScaffoldSelection,
    out: &mut Vec<ScaffoldActionPreview>,
) {
    if !doc.diagrams.values().any(|d| d.kind == DiagramKind::Class) {
        out.push(ScaffoldActionPreview {
            stage: "L1".to_string(),
            action: "create_diagram".to_string(),
            target: "L1 领域类模型".to_string(),
            detail: "新建领域类图承载核心实体与服务".to_string(),
        });
    }
    for row in &report.rows {
        if sel.skip_unconfirmed && row.status != RequirementStatus::Confirmed {
            continue;
        }
        for m in &row.missing_ooad_members {
            out.push(ScaffoldActionPreview {
                stage: "L1".to_string(),
                action: "provision_ooad_member".to_string(),
                target: m.member_name.clone(),
                detail: format!("向目标类补建 `{}`（来自 {}）", m.member_dsl, row.code),
            });
        }
        if row.model_db_elements.is_empty() {
            out.push(ScaffoldActionPreview {
                stage: "L1".to_string(),
                action: "create_class_and_sequence".to_string(),
                target: row.code.clone(),
                detail: format!("生成领域类并下钻构建带 alt 分支的「{}」时序图", row.title),
            });
        }
    }
}

fn collect_l2_previews(
    doc: &ProjectDocument,
    report: &TraceabilityReport,
    sel: &ScaffoldSelection,
    out: &mut Vec<ScaffoldActionPreview>,
) {
    if !doc
        .diagrams
        .values()
        .any(|d| d.kind == DiagramKind::EntityRelationship)
    {
        out.push(ScaffoldActionPreview {
            stage: "L2".to_string(),
            action: "create_diagram".to_string(),
            target: "L2 ER 实体关系模型".to_string(),
            detail: "新建 ER 图承载核心实体关系模型".to_string(),
        });
    }
    if !doc
        .diagrams
        .values()
        .any(|d| d.kind == DiagramKind::StateMachine)
    {
        out.push(ScaffoldActionPreview {
            stage: "L2".to_string(),
            action: "create_diagram".to_string(),
            target: "L2 生命周期状态机".to_string(),
            detail: "新建状态机图承载状态流转闭环".to_string(),
        });
    }
    for row in &report.rows {
        if sel.skip_unconfirmed && row.status != RequirementStatus::Confirmed {
            continue;
        }
        let has_er_entity = row
            .model_db_elements
            .iter()
            .any(|e| matches!(e.kind, SemanticKind::ErEntity | SemanticKind::Table));
        if !has_er_entity {
            out.push(ScaffoldActionPreview {
                stage: "L2".to_string(),
                action: "create_er_entity".to_string(),
                target: format!("Entity_{}", row.code.replace('-', "_")),
                detail: format!("为 {} 生成 ER 实体节点与主键定义", row.code),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn find_or_create_diagram_op(
    doc: &ProjectDocument,
    kind: DiagramKind,
    level: DiagramLevel,
    default_name: &str,
    owner_package_id: Option<String>,
    owner_element_id: Option<String>,
    parent_diagram_id: Option<String>,
    ref_name: &str,
    ops: &mut Vec<BatchOp>,
) -> String {
    if let Some(existing) = doc.diagrams.values().find(|d| d.kind == kind) {
        return existing.id.clone();
    }
    ops.push(BatchOp::CreateDiagram {
        ref_id: Some(ref_name.to_string()),
        id: None,
        kind,
        name: default_name.to_string(),
        logical_name: None,
        level,
        owner_package_id,
        owner_element_id,
        parent_diagram_id,
        agent_added: true,
    });
    ref_name.to_string()
}

fn diagram_has_element(doc: &ProjectDocument, diag_id_or_ref: &str, el_id_or_ref: &str) -> bool {
    let Some(diag) = doc.diagrams.get(diag_id_or_ref) else {
        return false;
    };
    diag.nodes
        .iter()
        .any(|n| n.element_id.as_deref() == Some(el_id_or_ref))
}
