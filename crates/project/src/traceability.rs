//! 四级需求追溯覆盖率漏斗与 4 列设计核对表只读计算引擎。
//!
//! 实时计算 [`TraceabilityReport`]（不落盘冗余字段），包括：
//! - L1 条款拆解率、L2 需求确认率、L3 深层设计覆盖率、L4 验收标准印证率；
//! - 列 2 `flow_elements`（用例 / 数据流 / 时序 / 活动）；
//! - 列 3 `model_db_elements`（领域类 / 接口 / 服务 / 状态机 / 物理 ER 表）；
//! - 成员级 OOAD 落地缺口 `missing_ooad_members`。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use astahrust_model::{
    CodeLandingStatus, CoverageMetrics, DiagramKind, MissingOoadMember, OoadMemberKind,
    ProjectDocument, RequirementCategory, RequirementSpec, RequirementStatus, SemanticElement,
    SemanticKind, TraceElementRef, TraceabilityConclusion, TraceabilityReport, TraceabilityRow,
};

use crate::gap_analysis::{
    has_reversed_layer, is_design_codable_kind, is_gap_summary_node, is_reversed_element,
};

/// 实时计算项目全链路需求追溯诊断报告。
pub fn compute_traceability(doc: &ProjectDocument) -> TraceabilityReport {
    // 1. 索引每个语义元素投影到的图表列表与图种
    let mut element_diagrams: HashMap<&str, Vec<String>> = HashMap::new();
    let mut element_diagram_kinds: HashMap<&str, BTreeSet<DiagramKind>> = HashMap::new();
    for diag in doc.diagrams.values() {
        for node in &diag.nodes {
            if let Some(eid) = node.element_id.as_deref() {
                let list = element_diagrams.entry(eid).or_default();
                if !list.contains(&diag.id) {
                    list.push(diag.id.clone());
                }
                element_diagram_kinds
                    .entry(eid)
                    .or_default()
                    .insert(diag.kind);
            }
        }
    }

    // 2. 统计 L1 条款拆解率
    let mut total_clauses = 0usize;
    let mut active_clauses = 0usize;
    let mut active_clause_ids: BTreeSet<&str> = BTreeSet::new();
    for src in doc.source_documents.values() {
        for clause in &src.clauses {
            total_clauses += 1;
            if !clause.ignored {
                active_clauses += 1;
                active_clause_ids.insert(clause.id.as_str());
            }
        }
    }

    let mut mapped_clause_set: BTreeSet<&str> = BTreeSet::new();
    for req in doc.requirements.values() {
        for cid in &req.source_clause_ids {
            if active_clause_ids.contains(cid.as_str()) {
                mapped_clause_set.insert(cid.as_str());
            }
        }
    }
    let mapped_clauses = mapped_clause_set.len();
    let clause_decomposition_rate = safe_rate(mapped_clauses, active_clauses);

    // 3. 识别单项目双空间形态并逐条计算 TraceabilityRow
    let has_reversed = has_reversed_layer(doc);
    let has_design = doc.elements.values().any(|el| {
        !is_reversed_element(doc, el)
            && !is_gap_summary_node(el)
            && !is_non_design_annotation(el.kind)
    });
    let dual_space = has_reversed && has_design;

    let mut rows = Vec::with_capacity(doc.requirements.len());
    let mut confirmed_requirements = 0usize;
    let mut assumption_requirements = 0usize;
    let mut question_requirements = 0usize;
    let mut full_loop_requirements = 0usize;
    let mut shallow_requirements = 0usize;
    let mut uncovered_requirements = 0usize;
    let mut total_acceptance_criteria = 0usize;
    let mut verified_acceptance_criteria = 0usize;
    let mut code_landed_requirements = 0usize;
    let mut code_partial_requirements = 0usize;

    for req in doc.requirements.values() {
        match req.status {
            RequirementStatus::Confirmed => confirmed_requirements += 1,
            RequirementStatus::Assumption => assumption_requirements += 1,
            RequirementStatus::Question => question_requirements += 1,
        }

        let mut flow_elements = Vec::new();
        let mut model_db_elements = Vec::new();
        let mut code_element_ids: BTreeSet<String> = BTreeSet::new();
        let mut linked_codable_design_total = 0usize;
        let mut linked_codable_design_realized = 0usize;

        for el in doc.elements.values() {
            let linked_to_req = el.requirement_ids.contains(&req.id)
                || el
                    .operations
                    .iter()
                    .any(|op| op.requirement_ids.contains(&req.id));
            if !linked_to_req || is_gap_summary_node(el) || is_non_design_annotation(el.kind) {
                continue;
            }
            let is_rev = is_reversed_element(doc, el);

            if is_rev {
                if el.tags.get("folded_noise").is_none_or(|v| v != "true") {
                    code_element_ids.insert(el.id.clone());
                }
                // 双空间模式下，逆向元素不混入正向 flow_elements / model_db_elements
                if dual_space {
                    continue;
                }
            } else if dual_space && is_design_codable_kind(el.kind) {
                linked_codable_design_total += 1;
                let realized_targets: Vec<&str> = el
                    .realized_by_ids
                    .iter()
                    .filter(|rid| {
                        doc.elements
                            .get(rid.as_str())
                            .is_some_and(|r| is_reversed_element(doc, r))
                    })
                    .map(String::as_str)
                    .collect();
                if !realized_targets.is_empty() {
                    linked_codable_design_realized += 1;
                    for rid in realized_targets {
                        code_element_ids.insert(rid.to_string());
                    }
                }
            }

            let diagram_ids = element_diagrams
                .get(el.id.as_str())
                .cloned()
                .unwrap_or_default();
            let diag_kinds = element_diagram_kinds.get(el.id.as_str());

            let trace_ref = TraceElementRef {
                element_id: el.id.clone(),
                name: el.name.clone(),
                kind: el.kind,
                diagram_ids,
            };

            let in_flow = is_flow_element(el.kind)
                || diag_kinds.is_some_and(|ks| ks.iter().any(|&k| is_flow_diagram(k)));
            let in_model_db = is_model_db_element(el.kind)
                || diag_kinds.is_some_and(|ks| ks.iter().any(|&k| is_model_db_diagram(k)));

            if in_flow {
                flow_elements.push(trace_ref.clone());
            }
            if in_model_db {
                model_db_elements.push(trace_ref);
            }
        }

        let code_elements: Vec<TraceElementRef> = code_element_ids
            .iter()
            .filter_map(|eid| doc.elements.get(eid))
            .map(|el| TraceElementRef {
                element_id: el.id.clone(),
                name: el.name.clone(),
                kind: el.kind,
                diagram_ids: element_diagrams
                    .get(el.id.as_str())
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect();

        let code_status = if !has_reversed {
            CodeLandingStatus::NotReversed
        } else if dual_space {
            if code_elements.is_empty() {
                CodeLandingStatus::Unimplemented
            } else if linked_codable_design_total > 0
                && linked_codable_design_realized < linked_codable_design_total
            {
                CodeLandingStatus::Partial
            } else {
                CodeLandingStatus::Landed
            }
        } else if code_elements.is_empty() {
            CodeLandingStatus::Unimplemented
        } else {
            CodeLandingStatus::Landed
        };

        match code_status {
            CodeLandingStatus::Landed => code_landed_requirements += 1,
            CodeLandingStatus::Partial => code_partial_requirements += 1,
            _ => {}
        }

        let missing_ooad_members = compute_missing_ooad_members(doc, req, dual_space);

        let ac_total = req.acceptance_criteria.len();
        let ac_verified = req
            .acceptance_criteria
            .iter()
            .filter(|ac| {
                !ac.verified_by_element_ids.is_empty() || !ac.verified_by_relation_ids.is_empty()
            })
            .count();
        total_acceptance_criteria += ac_total;
        verified_acceptance_criteria += ac_verified;

        let conclusion = determine_conclusion(
            req,
            &flow_elements,
            &model_db_elements,
            &missing_ooad_members,
            ac_total,
            ac_verified,
        );

        match conclusion {
            TraceabilityConclusion::FullLoop => full_loop_requirements += 1,
            TraceabilityConclusion::Shallow => shallow_requirements += 1,
            TraceabilityConclusion::Uncovered => uncovered_requirements += 1,
        }

        rows.push(TraceabilityRow {
            requirement_id: req.id.clone(),
            code: req.code.clone(),
            category: req.category,
            priority: req.priority,
            status: req.status,
            title: req.title.clone(),
            flow_elements,
            model_db_elements,
            code_elements,
            code_status,
            missing_ooad_members,
            ac_total,
            ac_verified,
            conclusion,
        });
    }

    let total_requirements = doc.requirements.len();
    let metrics = CoverageMetrics {
        total_clauses,
        active_clauses,
        mapped_clauses,
        clause_decomposition_rate,
        total_requirements,
        confirmed_requirements,
        assumption_requirements,
        question_requirements,
        requirement_confirmation_rate: safe_rate(confirmed_requirements, total_requirements),
        full_loop_requirements,
        shallow_requirements,
        uncovered_requirements,
        deep_coverage_rate: safe_rate(full_loop_requirements, total_requirements),
        total_acceptance_criteria,
        verified_acceptance_criteria,
        ac_verification_rate: safe_rate(verified_acceptance_criteria, total_acceptance_criteria),
        code_landed_requirements,
        code_partial_requirements,
        code_landing_rate: if has_reversed {
            safe_rate(code_landed_requirements, total_requirements)
        } else {
            0.0
        },
    };

    TraceabilityReport { metrics, rows }
}

fn compute_missing_ooad_members(
    doc: &ProjectDocument,
    req: &RequirementSpec,
    dual_space: bool,
) -> Vec<MissingOoadMember> {
    let mut missing = Vec::new();

    // 若未指定 target_element_id，可尝试在绑定元素或 ooad.objects 中按名称查找
    let bound_elements: Vec<&SemanticElement> = doc
        .elements
        .values()
        .filter(|el| {
            (!dual_space || !is_reversed_element(doc, el))
                && !is_gap_summary_node(el)
                && (el.requirement_ids.contains(&req.id)
                    || el
                        .operations
                        .iter()
                        .any(|op| op.requirement_ids.contains(&req.id)))
                && is_model_db_element(el.kind)
        })
        .collect();
    let object_targets: BTreeMap<&str, &SemanticElement> = req
        .ooad
        .objects
        .iter()
        .filter_map(|obj| {
            obj.element_id
                .as_deref()
                .and_then(|eid| doc.elements.get(eid))
                .map(|el| (obj.target.as_str(), el))
        })
        .collect();

    for mem in req.ooad.behaviors.iter().chain(req.ooad.attributes.iter()) {
        let target_el = mem
            .target_element_id
            .as_deref()
            .and_then(|eid| doc.elements.get(eid))
            .or_else(|| object_targets.values().next().copied())
            .or_else(|| bound_elements.first().copied());

        let implemented = target_el.is_some_and(|el| match mem.kind {
            OoadMemberKind::Method => el.operations.iter().any(|op| op.name == mem.member_name),
            OoadMemberKind::Attribute => el.attributes.iter().any(|a| a.name == mem.member_name),
            OoadMemberKind::Column => {
                el.columns.iter().any(|c| c.name == mem.member_name)
                    || el.attributes.iter().any(|a| a.name == mem.member_name)
            }
        });

        if !implemented {
            missing.push(MissingOoadMember {
                kind: mem.kind,
                term: mem.term.clone(),
                member_dsl: mem.member_dsl.clone(),
                member_name: mem.member_name.clone(),
                target_element_id: mem
                    .target_element_id
                    .clone()
                    .or_else(|| target_el.map(|el| el.id.clone())),
            });
        }
    }

    missing
}

fn determine_conclusion(
    req: &RequirementSpec,
    flow_elements: &[TraceElementRef],
    model_db_elements: &[TraceElementRef],
    missing_ooad_members: &[MissingOoadMember],
    ac_total: usize,
    ac_verified: usize,
) -> TraceabilityConclusion {
    if flow_elements.is_empty() && model_db_elements.is_empty() {
        return TraceabilityConclusion::Uncovered;
    }

    let has_diagram_projection = flow_elements
        .iter()
        .chain(model_db_elements.iter())
        .any(|r| !r.diagram_ids.is_empty());

    let has_flow_if_functional = !matches!(req.category, RequirementCategory::Functional)
        || !flow_elements.is_empty();

    if req.status == RequirementStatus::Confirmed
        && !model_db_elements.is_empty()
        && has_flow_if_functional
        && missing_ooad_members.is_empty()
        && (ac_total == 0 || ac_verified == ac_total)
        && has_diagram_projection
    {
        TraceabilityConclusion::FullLoop
    } else {
        TraceabilityConclusion::Shallow
    }
}

fn safe_rate(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

fn is_non_design_annotation(kind: SemanticKind) -> bool {
    matches!(
        kind,
        SemanticKind::Requirement | SemanticKind::TestCase | SemanticKind::MindTopic | SemanticKind::Note | SemanticKind::Text
    )
}

pub(crate) fn is_flow_element(kind: SemanticKind) -> bool {
    matches!(
        kind,
        SemanticKind::Actor
            | SemanticKind::UseCase
            | SemanticKind::SystemBoundary
            | SemanticKind::Lifeline
            | SemanticKind::CombinedFragment
            | SemanticKind::Action
            | SemanticKind::Decision
            | SemanticKind::ForkJoin
            | SemanticKind::Swimlane
            | SemanticKind::InitialNode
            | SemanticKind::FinalNode
            | SemanticKind::ObjectNode
            | SemanticKind::Process
            | SemanticKind::ExternalEntity
            | SemanticKind::DataStore
    )
}

pub(crate) fn is_model_db_element(kind: SemanticKind) -> bool {
    matches!(
        kind,
        SemanticKind::Class
            | SemanticKind::Interface
            | SemanticKind::AbstractClass
            | SemanticKind::Enum
            | SemanticKind::Service
            | SemanticKind::ValueObject
            | SemanticKind::Component
            | SemanticKind::Node
            | SemanticKind::Artifact
            | SemanticKind::Port
            | SemanticKind::State
            | SemanticKind::InitialState
            | SemanticKind::FinalState
            | SemanticKind::ChoiceState
            | SemanticKind::Table
            | SemanticKind::ErDomain
            | SemanticKind::ErEntity
            | SemanticKind::ErAttribute
            | SemanticKind::ErRelationship
    )
}

fn is_flow_diagram(kind: DiagramKind) -> bool {
    matches!(
        kind,
        DiagramKind::UseCase
            | DiagramKind::DataFlow
            | DiagramKind::Sequence
            | DiagramKind::Activity
            | DiagramKind::Communication
            | DiagramKind::Timing
    )
}

fn is_model_db_diagram(kind: DiagramKind) -> bool {
    matches!(
        kind,
        DiagramKind::Class
            | DiagramKind::Component
            | DiagramKind::Deployment
            | DiagramKind::CompositeStructure
            | DiagramKind::StateMachine
            | DiagramKind::EntityRelationship
    )
}
