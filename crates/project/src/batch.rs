//! 强类型批量事务（`apply_batch`）与原子回滚（`rollback_journal`）引擎。
//!
//! 支持 `$ref` 临时变量绑定、OOAD 成员级补建（[`BatchOp::ProvisionOoadMember`]）、
//! 执行前全量 `validate_invariants()` 校验、日志截断（保留最近 30 条）以及整批原子回滚。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use astahrust_model::{
    parse_member_dsl, AcceptanceCriterion, AttributeDef, ColumnDef, DiagramDocument, DiagramKind,
    DiagramLevel, EdgePresentation, EdgeRouteStyle, ErDisplayMode, GlossaryTerm, JournalActor,
    JournalEntry, ModelLayer, NodePresentation, NodeViewOptions, OoadExtraction, OoadMemberKind,
    OperationDef, PackageNode, ParsedMember, Point2D, ProjectDocument, RelationEnd, RelationKind,
    RequirementCategory, RequirementPriority, RequirementSpec, RequirementStatus, SemanticElement,
    SemanticKind, SemanticRelation, SourceClause, SourceDocument, SourceFormat, StateBehaviors,
};
use serde::{Deserialize, Serialize};

use crate::docx::extract_docx_with_prefix;
use crate::store::{
    acquire_project_lock, compute_sha256_hex, current_utc_timestamp, load_project_unlocked,
    save_project_atomic_unlocked, ProjectError,
};

/// 变更日志最大保留条数（防止历史快照无限膨胀）。
const MAX_JOURNAL_ENTRIES: usize = 30;

/// 反序列化双重 `Option<Option<T>>`：字段缺失走 `#[serde(default)]` 得 `None`，
/// 显式传入 `null` 得 `Some(None)` 以清空字段，传入具体值 `v` 得 `Some(Some(v))`。
fn deserialize_some<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    serde::Deserialize::deserialize(deserializer).map(Some)
}

/// 强类型批量原子事务操作指令。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum BatchOp {
    // ------------------------------------------------------------------------
    // 包管理
    // ------------------------------------------------------------------------
    UpsertPackage {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        name: String,
        #[serde(default)]
        logical_name: Option<String>,
        #[serde(default)]
        parent_id: Option<String>,
        #[serde(default)]
        language: Option<String>,
        #[serde(default)]
        module_root: Option<String>,
        #[serde(default)]
        layer: Option<ModelLayer>,
    },
    DeletePackage {
        id: String,
    },

    // ------------------------------------------------------------------------
    // 需求基线与 OOAD
    // ------------------------------------------------------------------------
    UpsertSourceDocument {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        title: String,
        format: SourceFormat,
        #[serde(default)]
        raw_path: Option<String>,
        #[serde(default)]
        imported_at: String,
        #[serde(default)]
        clauses: Vec<SourceClause>,
    },
    /// 直接从磁盘 `.docx` 或 `.emmx` 解析提取条款并原子导入为项目 `SourceDocument`。
    ImportDocxSource {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        docx_path: String,
        title: String,
        #[serde(default)]
        code_prefix: Option<String>,
    },
    /// 批量调整指定源文档条款（支持单条 code/id 或 `"CODE_A..CODE_B"` 闭区间）的 `ignored` 标记。
    SetClausesIgnored {
        source_id: String,
        clause_codes: Vec<String>,
        ignored: bool,
    },
    DeleteSourceDocument {
        id: String,
    },
    UpsertGlossaryTerm {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        term_zh: String,
        term_en: String,
        #[serde(default)]
        definition: String,
        #[serde(default)]
        forbidden_synonyms: Vec<String>,
    },
    DeleteGlossaryTerm {
        id: String,
    },
    UpsertRequirement {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        code: String,
        category: RequirementCategory,
        priority: RequirementPriority,
        status: RequirementStatus,
        title: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        probe_dimension: Option<String>,
        #[serde(default)]
        gap_note: Option<String>,
        #[serde(default)]
        source_clause_ids: Vec<String>,
        #[serde(default)]
        acceptance_criteria: Vec<AcceptanceCriterion>,
        #[serde(default)]
        ooad: OoadExtraction,
        #[serde(default)]
        stakeholder: Option<String>,
    },
    ConfirmRequirement {
        id: String,
        #[serde(default)]
        resolved_note: Option<String>,
    },
    /// 按成员 DSL 补建目标类/接口/表成员，并自动绑定需求追溯与 OOAD 目标元素引用。
    ProvisionOoadMember {
        #[serde(default)]
        requirement_id: Option<String>,
        target_element_id: String,
        kind: OoadMemberKind,
        member_dsl: String,
    },
    DeleteRequirement {
        id: String,
    },

    // ------------------------------------------------------------------------
    // 语义元素与关系
    // ------------------------------------------------------------------------
    UpsertElement {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        kind: SemanticKind,
        name: String,
        #[serde(default)]
        logical_name: Option<String>,
        #[serde(default)]
        package_id: Option<String>,
        #[serde(default)]
        code: Option<String>,
        #[serde(default)]
        stereotypes: Vec<String>,
        #[serde(default)]
        description: String,
        #[serde(default)]
        attributes: Vec<AttributeDef>,
        #[serde(default)]
        operations: Vec<OperationDef>,
        #[serde(default)]
        columns: Vec<ColumnDef>,
        #[serde(default)]
        enum_literals: Vec<String>,
        #[serde(default)]
        state_behaviors: Option<StateBehaviors>,
        #[serde(default)]
        requirement_ids: Vec<String>,
        #[serde(default)]
        source_path: Option<String>,
        #[serde(default)]
        mapped_table_id: Option<String>,
        #[serde(default)]
        origin: Option<ModelLayer>,
        #[serde(default)]
        realized_by_ids: Option<Vec<String>>,
        #[serde(default)]
        agent_added: bool,
    },
    DeleteElement {
        id: String,
    },
    UpsertRelation {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        kind: RelationKind,
        #[serde(default)]
        name: String,
        #[serde(default)]
        logical_name: Option<String>,
        source_id: String,
        target_id: String,
        #[serde(default)]
        stereotype: Option<String>,
        #[serde(default)]
        guard: Option<String>,
        #[serde(default)]
        effect: Option<String>,
        #[serde(default)]
        source_end: RelationEnd,
        #[serde(default)]
        target_end: RelationEnd,
    },
    DeleteRelation {
        id: String,
    },

    // ------------------------------------------------------------------------
    // 图表与视图投影
    // ------------------------------------------------------------------------
    CreateDiagram {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        kind: DiagramKind,
        name: String,
        #[serde(default)]
        logical_name: Option<String>,
        #[serde(default)]
        level: DiagramLevel,
        #[serde(default)]
        owner_package_id: Option<String>,
        #[serde(default)]
        owner_element_id: Option<String>,
        #[serde(default)]
        parent_diagram_id: Option<String>,
        #[serde(default)]
        agent_added: bool,
    },
    UpdateDiagram {
        id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default, deserialize_with = "deserialize_some")]
        logical_name: Option<Option<String>>,
        #[serde(default)]
        level: Option<DiagramLevel>,
        #[serde(default)]
        owner_package_id: Option<Option<String>>,
        #[serde(default)]
        owner_element_id: Option<Option<String>>,
        #[serde(default)]
        parent_diagram_id: Option<Option<String>>,
        #[serde(default)]
        er_display_mode: Option<ErDisplayMode>,
        #[serde(default)]
        pan_x: Option<f64>,
        #[serde(default)]
        pan_y: Option<f64>,
        #[serde(default)]
        zoom: Option<f64>,
    },
    DeleteDiagram {
        id: String,
    },
    AddNodePresentation {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        diagram_id: String,
        #[serde(default)]
        element_id: Option<String>,
        #[serde(default)]
        custom_title: Option<String>,
        #[serde(default)]
        custom_guard: Option<String>,
        #[serde(default)]
        custom_else: Option<String>,
        node_type: String,
        x: f64,
        y: f64,
        #[serde(default)]
        w: Option<f64>,
        #[serde(default)]
        h: Option<f64>,
        #[serde(default)]
        pinned: bool,
        #[serde(default)]
        parent_node_id: Option<String>,
        #[serde(default)]
        view: Option<NodeViewOptions>,
    },
    UpdateNodePresentation {
        diagram_id: String,
        node_id: String,
        #[serde(default)]
        custom_title: Option<Option<String>>,
        #[serde(default)]
        custom_guard: Option<Option<String>>,
        #[serde(default)]
        custom_else: Option<Option<String>>,
        #[serde(default)]
        x: Option<f64>,
        #[serde(default)]
        y: Option<f64>,
        #[serde(default)]
        w: Option<f64>,
        #[serde(default)]
        h: Option<f64>,
        #[serde(default)]
        pinned: Option<bool>,
        #[serde(default)]
        parent_node_id: Option<Option<String>>,
        #[serde(default)]
        view: Option<NodeViewOptions>,
    },
    RemoveNodePresentation {
        diagram_id: String,
        node_id: String,
    },
    AddEdgePresentation {
        #[serde(default)]
        ref_id: Option<String>,
        #[serde(default)]
        id: Option<String>,
        diagram_id: String,
        #[serde(default)]
        relation_id: Option<String>,
        kind: RelationKind,
        source_node_id: String,
        target_node_id: String,
        #[serde(default)]
        label: String,
        #[serde(default)]
        style: EdgeRouteStyle,
        #[serde(default)]
        waypoints: Vec<Point2D>,
        #[serde(default)]
        y_offset: Option<f64>,
        #[serde(default)]
        source_label: Option<String>,
        #[serde(default)]
        target_label: Option<String>,
        #[serde(default)]
        source_handle: Option<String>,
        #[serde(default)]
        target_handle: Option<String>,
    },
    UpdateEdgePresentation {
        diagram_id: String,
        edge_id: String,
        #[serde(default)]
        kind: Option<RelationKind>,
        #[serde(default)]
        source_node_id: Option<String>,
        #[serde(default)]
        target_node_id: Option<String>,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        style: Option<EdgeRouteStyle>,
        #[serde(default)]
        waypoints: Option<Vec<Point2D>>,
        #[serde(default)]
        y_offset: Option<Option<f64>>,
        #[serde(default)]
        source_label: Option<Option<String>>,
        #[serde(default)]
        target_label: Option<Option<String>>,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "deserialize_some"
        )]
        source_handle: Option<Option<String>>,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "deserialize_some"
        )]
        target_handle: Option<Option<String>>,
    },
    RemoveEdgePresentation {
        diagram_id: String,
        edge_id: String,
    },
}

/// 批量事务提交结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchResult {
    pub applied_ops: usize,
    pub created_ids: BTreeMap<String, String>,
    pub journal_id: String,
    pub sha256: String,
}

/// 在内存中原子执行一组 [`BatchOp`]，校验全量领域不变量并追加事务日志。
///
/// 若任意步骤或最终不变量校验失败，原 `doc` 保持原样不被修改。
pub fn apply_batch_in_memory(
    doc: &mut ProjectDocument,
    actor: JournalActor,
    summary: &str,
    ops: Vec<BatchOp>,
) -> Result<BatchResult, ProjectError> {
    // 剥离历史日志避免 before_snapshot 指数级递归膨胀
    let mut snap_doc = doc.clone();
    snap_doc.journal.clear();
    let before_snapshot = serde_json::to_string(&snap_doc)?;

    let mut working = doc.clone();
    let ops_count = ops.len();

    let mut ref_map: HashMap<String, String> = HashMap::new();
    let mut created_ids: BTreeMap<String, String> = BTreeMap::new();
    let mut affected_diagrams: BTreeSet<String> = BTreeSet::new();
    let mut affected_elements: BTreeSet<String> = BTreeSet::new();

    // Pass 1：预分配并绑定本批次全部 $ref 临时变量（支持前向与相互引用）
    preallocate_batch_refs(&mut working, &ops, &mut ref_map, &mut created_ids)?;

    // Pass 2：顺序执行全部事务操作
    for op in ops {
        execute_single_op(
            &mut working,
            op,
            &mut ref_map,
            &mut created_ids,
            &mut affected_diagrams,
            &mut affected_elements,
        )?;
    }

    working
        .validate_invariants()
        .map_err(ProjectError::InvariantViolation)?;

    let journal_id = working.allocate_id("jrn");
    working.journal.push(JournalEntry {
        id: journal_id.clone(),
        timestamp: current_utc_timestamp(),
        actor,
        summary: summary.to_string(),
        ops_count,
        affected_diagram_ids: affected_diagrams.into_iter().collect(),
        affected_element_ids: affected_elements.into_iter().collect(),
        before_snapshot: Some(before_snapshot),
    });

    if working.journal.len() > MAX_JOURNAL_ENTRIES {
        let excess = working.journal.len() - MAX_JOURNAL_ENTRIES;
        working.journal.drain(0..excess);
    }

    let bytes = serde_json::to_vec_pretty(&working)?;
    let sha256 = compute_sha256_hex(&bytes);
    *doc = working;

    Ok(BatchResult {
        applied_ops: ops_count,
        created_ids,
        journal_id,
        sha256,
    })
}

/// 持跨进程排他锁加载项目、执行批量事务并原子写盘。
pub fn apply_batch(
    path: &Path,
    actor: JournalActor,
    summary: &str,
    ops: Vec<BatchOp>,
) -> Result<BatchResult, ProjectError> {
    let _lock = acquire_project_lock(path)?;
    let mut doc = load_project_unlocked(path)?;
    let mut res = apply_batch_in_memory(&mut doc, actor, summary, ops)?;
    let sha256 = save_project_atomic_unlocked(path, &doc)?;
    res.sha256 = sha256;
    Ok(res)
}

/// 在内存中将项目文档回滚至指定日志（或最近一条日志）执行前的快照。
pub fn rollback_journal_in_memory(
    doc: &mut ProjectDocument,
    journal_id: Option<&str>,
) -> Result<(), ProjectError> {
    let idx = match journal_id {
        Some(jid) => doc.journal.iter().rposition(|j| j.id == jid).ok_or_else(|| {
            ProjectError::NotFound(format!("未找到事务日志 `{jid}`"))
        })?,
        None => doc
            .journal
            .len()
            .checked_sub(1)
            .ok_or_else(|| ProjectError::NotFound("当前项目不存在可回滚的事务日志".to_string()))?,
    };

    let snapshot = doc.journal[idx].before_snapshot.as_deref().ok_or_else(|| {
        ProjectError::BatchError(format!("事务日志 `{}` 缺少回滚快照", doc.journal[idx].id))
    })?;
    let mut restored: ProjectDocument = serde_json::from_str(snapshot)?;
    restored.journal = doc.journal[..idx].to_vec();
    restored
        .validate_invariants()
        .map_err(ProjectError::InvariantViolation)?;
    *doc = restored;
    Ok(())
}

/// 持跨进程排他锁从磁盘加载项目、回滚指定（或最近）事务并原子落盘。
pub fn rollback_journal(
    path: &Path,
    journal_id: Option<&str>,
) -> Result<ProjectDocument, ProjectError> {
    let _lock = acquire_project_lock(path)?;
    let mut doc = load_project_unlocked(path)?;
    rollback_journal_in_memory(&mut doc, journal_id)?;
    save_project_atomic_unlocked(path, &doc)?;
    Ok(doc)
}

fn execute_single_op(
    doc: &mut ProjectDocument,
    op: BatchOp,
    ref_map: &mut HashMap<String, String>,
    created_ids: &mut BTreeMap<String, String>,
    affected_diagrams: &mut BTreeSet<String>,
    affected_elements: &mut BTreeSet<String>,
) -> Result<(), ProjectError> {
    match op {
        BatchOp::UpsertPackage {
            ref_id,
            id,
            name,
            logical_name,
            parent_id,
            language,
            module_root,
            layer,
        } => {
            let pid = resolve_opt(parent_id, ref_map)?;
            let target_id = resolve_or_alloc_id(doc, id, "pkg", ref_id, ref_map, created_ids)?;
            if let Some(pkg) = doc.packages.iter_mut().find(|p| p.id == target_id) {
                pkg.name = name;
                if logical_name.is_some() {
                    pkg.logical_name = logical_name;
                }
                pkg.parent_id = pid;
                if language.is_some() {
                    pkg.language = language;
                }
                if module_root.is_some() {
                    pkg.module_root = module_root;
                }
                if layer.is_some() {
                    pkg.layer = layer;
                }
            } else {
                doc.packages.push(PackageNode {
                    id: target_id,
                    name,
                    logical_name,
                    parent_id: pid,
                    language,
                    module_root,
                    layer,
                });
            }
        }
        BatchOp::DeletePackage { id } => {
            let target_id = resolve_str(&id, ref_map)?;
            let before = doc.packages.len();
            doc.packages.retain(|p| p.id != target_id);
            if doc.packages.len() == before {
                return Err(ProjectError::NotFound(format!("包 `{target_id}` 不存在")));
            }
        }
        BatchOp::UpsertSourceDocument {
            ref_id,
            id,
            title,
            format,
            raw_path,
            imported_at,
            mut clauses,
        } => {
            let target_id = resolve_or_alloc_id(doc, id, "src", ref_id, ref_map, created_ids)?;
            for c in &mut clauses {
                if c.id.trim().is_empty() {
                    c.id = doc.allocate_id("clause");
                } else if c.id.starts_with('$') {
                    c.id = resolve_str(&c.id, ref_map)?;
                }
            }
            let ts = if imported_at.trim().is_empty() {
                current_utc_timestamp()
            } else {
                imported_at
            };
            doc.source_documents.insert(
                target_id.clone(),
                SourceDocument {
                    id: target_id,
                    title,
                    format,
                    raw_path,
                    imported_at: ts,
                    clauses,
                },
            );
        }
        BatchOp::ImportDocxSource {
            ref_id,
            id,
            docx_path,
            title,
            code_prefix,
        } => {
            let target_id = resolve_or_alloc_id(doc, id, "src", ref_id, ref_map, created_ids)?;
            let prefix = code_prefix.as_deref().unwrap_or("SRC");
            let mut extracted = extract_docx_with_prefix(Path::new(&docx_path), prefix)?;
            for c in &mut extracted.clauses {
                c.id = doc.allocate_id("clause");
            }
            doc.source_documents.insert(
                target_id.clone(),
                SourceDocument {
                    id: target_id,
                    title,
                    format: extracted.format,
                    raw_path: Some(docx_path),
                    imported_at: current_utc_timestamp(),
                    clauses: extracted.clauses,
                },
            );
        }
        BatchOp::SetClausesIgnored {
            source_id,
            clause_codes,
            ignored,
        } => {
            let target_src_id = resolve_str(&source_id, ref_map)?;
            let src = doc.source_documents.get_mut(&target_src_id).ok_or_else(|| {
                ProjectError::NotFound(format!("源文档 `{target_src_id}` 不存在"))
            })?;
            let matched_ids = resolve_clause_targets_in_doc(src, &clause_codes)?;
            for c in &mut src.clauses {
                if matched_ids.contains(&c.id) {
                    c.ignored = ignored;
                }
            }
        }
        BatchOp::DeleteSourceDocument { id } => {
            let target_id = resolve_str(&id, ref_map)?;
            let removed = doc.source_documents.remove(&target_id).ok_or_else(|| {
                ProjectError::NotFound(format!("源文档 `{target_id}` 不存在"))
            })?;
            let removed_cids: BTreeSet<String> =
                removed.clauses.into_iter().map(|c| c.id).collect();
            for req in doc.requirements.values_mut() {
                req.source_clause_ids.retain(|cid| !removed_cids.contains(cid));
            }
        }
        BatchOp::UpsertGlossaryTerm {
            ref_id,
            id,
            term_zh,
            term_en,
            definition,
            forbidden_synonyms,
        } => {
            let target_id = resolve_or_alloc_id(doc, id, "gls", ref_id, ref_map, created_ids)?;
            doc.glossary.insert(
                target_id.clone(),
                GlossaryTerm {
                    id: target_id,
                    term_zh,
                    term_en,
                    definition,
                    forbidden_synonyms,
                },
            );
        }
        BatchOp::DeleteGlossaryTerm { id } => {
            let target_id = resolve_str(&id, ref_map)?;
            if doc.glossary.remove(&target_id).is_none() {
                return Err(ProjectError::NotFound(format!("术语 `{target_id}` 不存在")));
            }
        }
        BatchOp::UpsertRequirement {
            ref_id,
            id,
            code,
            category,
            priority,
            status,
            title,
            description,
            probe_dimension,
            gap_note,
            source_clause_ids,
            mut acceptance_criteria,
            mut ooad,
            stakeholder,
        } => {
            let target_id = resolve_or_alloc_id(doc, id, "req", ref_id, ref_map, created_ids)?;
            let raw_clauses = resolve_vec(source_clause_ids, ref_map)?;
            let resolved_clauses = resolve_clause_refs_or_ranges(doc, raw_clauses)?;
            for ac in &mut acceptance_criteria {
                if ac.id.trim().is_empty() {
                    ac.id = doc.allocate_id("ac");
                } else if ac.id.starts_with('$') {
                    ac.id = resolve_str(&ac.id, ref_map)?;
                }
                ac.verified_by_element_ids =
                    resolve_vec(std::mem::take(&mut ac.verified_by_element_ids), ref_map)?;
                ac.verified_by_relation_ids =
                    resolve_vec(std::mem::take(&mut ac.verified_by_relation_ids), ref_map)?;
            }
            for obj in &mut ooad.objects {
                obj.element_id = resolve_opt(obj.element_id.take(), ref_map)?;
            }
            for mem in ooad
                .behaviors
                .iter_mut()
                .chain(ooad.attributes.iter_mut())
            {
                mem.target_element_id = resolve_opt(mem.target_element_id.take(), ref_map)?;
            }
            doc.requirements.insert(
                target_id.clone(),
                RequirementSpec {
                    id: target_id,
                    code,
                    category,
                    priority,
                    status,
                    title,
                    description,
                    probe_dimension,
                    gap_note,
                    source_clause_ids: resolved_clauses,
                    acceptance_criteria,
                    ooad,
                    stakeholder,
                },
            );
        }
        BatchOp::ConfirmRequirement { id, resolved_note } => {
            let target_id = resolve_str(&id, ref_map)?;
            let req = doc.requirements.get_mut(&target_id).ok_or_else(|| {
                ProjectError::NotFound(format!("需求 `{target_id}` 不存在"))
            })?;
            req.status = RequirementStatus::Confirmed;
            if let Some(note) = resolved_note {
                req.gap_note = Some(note);
            }
        }
        BatchOp::ProvisionOoadMember {
            requirement_id,
            target_element_id,
            kind,
            member_dsl,
        } => {
            let resolved_eid = resolve_str(&target_element_id, ref_map)?;
            let resolved_req_id = resolve_opt(requirement_id, ref_map)?;
            if let Some(ref rid) = resolved_req_id {
                if !doc.requirements.contains_key(rid) {
                    return Err(ProjectError::NotFound(format!("需求 `{rid}` 不存在")));
                }
            }

            let parsed = parse_member_dsl(&member_dsl).map_err(|err| {
                ProjectError::BatchError(format!("成员 DSL `{member_dsl}` 解析失败: {err}"))
            })?;

            let el = doc.elements.get_mut(&resolved_eid).ok_or_else(|| {
                ProjectError::NotFound(format!("目标语义元素 `{resolved_eid}` 不存在"))
            })?;

            let member_name = match (kind, parsed) {
                (OoadMemberKind::Attribute, ParsedMember::Attribute(attr)) => {
                    let name = attr.name.clone();
                    if !el.attributes.iter().any(|a| a.name == name) {
                        el.attributes.push(attr);
                    }
                    name
                }
                (OoadMemberKind::Method, ParsedMember::Operation(op_def)) => {
                    let name = op_def.name.clone();
                    if !el.operations.iter().any(|o| o.name == name) {
                        el.operations.push(op_def);
                    }
                    name
                }
                (OoadMemberKind::Column, ParsedMember::Attribute(attr)) => {
                    let name = attr.name.clone();
                    if !el.columns.iter().any(|c| c.name == name) {
                        el.columns.push(ColumnDef {
                            name: attr.name,
                            logical_name: None,
                            data_type: attr.data_type,
                            pk: false,
                            fk: false,
                            not_null: false,
                            unique: false,
                            default_value: attr.default_value,
                        });
                    }
                    name
                }
                (expected_kind, actual) => {
                    return Err(ProjectError::BatchError(format!(
                        "成员类型 {:?} 与 DSL 解析结果 `{:?}` 不匹配",
                        expected_kind, actual
                    )));
                }
            };

            if let Some(ref rid) = resolved_req_id {
                if !el.requirement_ids.contains(rid) {
                    el.requirement_ids.push(rid.clone());
                }
                if let Some(req) = doc.requirements.get_mut(rid) {
                    let list = match kind {
                        OoadMemberKind::Method => &mut req.ooad.behaviors,
                        OoadMemberKind::Attribute | OoadMemberKind::Column => {
                            &mut req.ooad.attributes
                        }
                    };
                    for mem in list.iter_mut() {
                        if mem.member_name == member_name || mem.member_dsl == member_dsl {
                            mem.target_element_id = Some(resolved_eid.clone());
                        }
                    }
                }
            }
            affected_elements.insert(resolved_eid);
        }
        BatchOp::DeleteRequirement { id } => {
            let target_id = resolve_str(&id, ref_map)?;
            if doc.requirements.remove(&target_id).is_none() {
                return Err(ProjectError::NotFound(format!("需求 `{target_id}` 不存在")));
            }
            for el in doc.elements.values_mut() {
                el.requirement_ids.retain(|rid| rid != &target_id);
                for op in &mut el.operations {
                    op.requirement_ids.retain(|rid| rid != &target_id);
                }
            }
        }
        BatchOp::UpsertElement {
            ref_id,
            id,
            kind,
            name,
            logical_name,
            package_id,
            code,
            stereotypes,
            description,
            attributes,
            mut operations,
            columns,
            enum_literals,
            state_behaviors,
            requirement_ids,
            source_path,
            mapped_table_id,
            origin,
            realized_by_ids,
            agent_added,
        } => {
            let target_id = resolve_or_alloc_id(doc, id, "el", ref_id, ref_map, created_ids)?;
            let pkg_id = resolve_opt(package_id, ref_map)?;
            let req_ids = resolve_vec(requirement_ids, ref_map)?;
            let resolved_mapped_table_id = resolve_opt(mapped_table_id, ref_map)?;
            for op in &mut operations {
                op.requirement_ids =
                    resolve_vec(std::mem::take(&mut op.requirement_ids), ref_map)?;
            }
            let existing = doc.elements.get(&target_id);
            let tags = existing
                .map(|e| e.tags.clone())
                .unwrap_or_default();
            let resolved_origin = origin.or_else(|| existing.and_then(|e| e.origin));
            let resolved_realized = match realized_by_ids {
                Some(ids) => resolve_vec(ids, ref_map)?,
                None => existing
                    .map(|e| e.realized_by_ids.clone())
                    .unwrap_or_default(),
            };

            doc.elements.insert(
                target_id.clone(),
                SemanticElement {
                    id: target_id.clone(),
                    kind,
                    name,
                    logical_name,
                    package_id: pkg_id,
                    code,
                    stereotypes,
                    description,
                    attributes,
                    operations,
                    columns,
                    enum_literals,
                    state_behaviors,
                    requirement_ids: req_ids,
                    source_path,
                    mapped_table_id: resolved_mapped_table_id,
                    origin: resolved_origin,
                    realized_by_ids: resolved_realized,
                    tags,
                    agent_added,
                },
            );
            affected_elements.insert(target_id);
        }
        BatchOp::DeleteElement { id } => {
            let target_id = resolve_str(&id, ref_map)?;
            let related_refs: Vec<String> = doc
                .elements
                .iter()
                .filter(|(eid, el)| {
                    eid.as_str() != target_id.as_str()
                        && (el.mapped_table_id.as_deref() == Some(target_id.as_str())
                            || el.realized_by_ids.iter().any(|rid| rid == &target_id))
                })
                .map(|(eid, _)| eid.clone())
                .collect();
            if !doc.delete_element_cascade(&target_id) {
                return Err(ProjectError::NotFound(format!(
                    "语义元素 `{target_id}` 不存在"
                )));
            }
            for eid in related_refs {
                affected_elements.insert(eid);
            }
            affected_elements.insert(target_id);
        }
        BatchOp::UpsertRelation {
            ref_id,
            id,
            kind,
            name,
            logical_name,
            source_id,
            target_id,
            stereotype,
            guard,
            effect,
            source_end,
            target_end,
        } => {
            let rel_id = resolve_or_alloc_id(doc, id, "rel", ref_id, ref_map, created_ids)?;
            let src = resolve_str(&source_id, ref_map)?;
            let tgt = resolve_str(&target_id, ref_map)?;
            let resolved_logical_name = logical_name.or_else(|| {
                doc.relations
                    .get(&rel_id)
                    .and_then(|existing| existing.logical_name.clone())
            });
            doc.relations.insert(
                rel_id.clone(),
                SemanticRelation {
                    id: rel_id,
                    kind,
                    name,
                    logical_name: resolved_logical_name,
                    source_id: src,
                    target_id: tgt,
                    stereotype,
                    guard,
                    effect,
                    source_end,
                    target_end,
                },
            );
        }
        BatchOp::DeleteRelation { id } => {
            let rel_id = resolve_str(&id, ref_map)?;
            if doc.relations.remove(&rel_id).is_none() {
                return Err(ProjectError::NotFound(format!(
                    "语义关系 `{rel_id}` 不存在"
                )));
            }
            for diag in doc.diagrams.values_mut() {
                let before = diag.edges.len();
                diag.edges
                    .retain(|e| e.relation_id.as_deref() != Some(rel_id.as_str()));
                if diag.edges.len() != before {
                    affected_diagrams.insert(diag.id.clone());
                }
            }
            for req in doc.requirements.values_mut() {
                for ac in &mut req.acceptance_criteria {
                    ac.verified_by_relation_ids.retain(|r| r != &rel_id);
                }
            }
        }
        BatchOp::CreateDiagram {
            ref_id,
            id,
            kind,
            name,
            logical_name,
            level,
            owner_package_id,
            owner_element_id,
            parent_diagram_id,
            agent_added,
        } => {
            let diag_id = resolve_or_alloc_id(doc, id, "diag", ref_id, ref_map, created_ids)?;
            let mut diag = DiagramDocument::empty(diag_id.clone(), kind, name, level);
            diag.logical_name = logical_name;
            diag.owner_package_id = resolve_opt(owner_package_id, ref_map)?;
            diag.owner_element_id = resolve_opt(owner_element_id, ref_map)?;
            diag.parent_diagram_id = resolve_opt(parent_diagram_id, ref_map)?;
            diag.agent_added = agent_added;
            doc.diagrams.insert(diag_id.clone(), diag);
            if !doc.open_diagram_ids.contains(&diag_id) {
                doc.open_diagram_ids.push(diag_id.clone());
            }
            if doc.active_diagram_id.is_none() {
                doc.active_diagram_id = Some(diag_id.clone());
            }
            affected_diagrams.insert(diag_id);
        }
        BatchOp::UpdateDiagram {
            id,
            name,
            logical_name,
            level,
            owner_package_id,
            owner_element_id,
            parent_diagram_id,
            er_display_mode,
            pan_x,
            pan_y,
            zoom,
        } => {
            let diag_id = resolve_str(&id, ref_map)?;
            let resolved_pkg = match owner_package_id {
                Some(inner) => Some(resolve_opt(inner, ref_map)?),
                None => None,
            };
            let resolved_el = match owner_element_id {
                Some(inner) => Some(resolve_opt(inner, ref_map)?),
                None => None,
            };
            let resolved_parent = match parent_diagram_id {
                Some(inner) => Some(resolve_opt(inner, ref_map)?),
                None => None,
            };
            let diag = doc.diagrams.get_mut(&diag_id).ok_or_else(|| {
                ProjectError::NotFound(format!("图表 `{diag_id}` 不存在"))
            })?;
            if let Some(v) = name {
                diag.name = v;
            }
            if let Some(v) = logical_name {
                diag.logical_name = v;
            }
            if let Some(v) = level {
                diag.level = v;
            }
            if let Some(v) = resolved_pkg {
                diag.owner_package_id = v;
            }
            if let Some(v) = resolved_el {
                diag.owner_element_id = v;
            }
            if let Some(v) = resolved_parent {
                diag.parent_diagram_id = v;
            }
            if let Some(v) = er_display_mode {
                diag.er_display_mode = v;
            }
            if let Some(v) = pan_x {
                diag.pan_x = v;
            }
            if let Some(v) = pan_y {
                diag.pan_y = v;
            }
            if let Some(v) = zoom {
                diag.zoom = v;
            }
            affected_diagrams.insert(diag_id);
        }
        BatchOp::DeleteDiagram { id } => {
            let diag_id = resolve_str(&id, ref_map)?;
            if doc.diagrams.remove(&diag_id).is_none() {
                return Err(ProjectError::NotFound(format!("图表 `{diag_id}` 不存在")));
            }
            doc.open_diagram_ids.retain(|d| d != &diag_id);
            if doc.active_diagram_id.as_deref() == Some(diag_id.as_str()) {
                doc.active_diagram_id = doc.open_diagram_ids.first().cloned();
            }
            for other in doc.diagrams.values_mut() {
                if other.parent_diagram_id.as_deref() == Some(diag_id.as_str()) {
                    other.parent_diagram_id = None;
                }
            }
            affected_diagrams.insert(diag_id);
        }
        BatchOp::AddNodePresentation {
            ref_id,
            id,
            diagram_id,
            element_id,
            custom_title,
            custom_guard,
            custom_else,
            node_type,
            x,
            y,
            w,
            h,
            pinned,
            parent_node_id,
            view,
        } => {
            let diag_id = resolve_str(&diagram_id, ref_map)?;
            let node_id = resolve_or_alloc_id(doc, id, "node", ref_id, ref_map, created_ids)?;
            let el_id = resolve_opt(element_id, ref_map)?;
            let parent_nid = resolve_opt(parent_node_id, ref_map)?;

            let diag = doc.diagrams.get_mut(&diag_id).ok_or_else(|| {
                ProjectError::NotFound(format!("图表 `{diag_id}` 不存在"))
            })?;
            diag.nodes.push(NodePresentation {
                id: node_id,
                element_id: el_id.clone(),
                custom_title,
                custom_guard,
                custom_else,
                divider_ratio: None,
                node_type,
                x,
                y,
                w: w.unwrap_or(180.0),
                h: h.unwrap_or(100.0),
                pinned,
                parent_node_id: parent_nid,
                view: view.unwrap_or_default(),
            });
            affected_diagrams.insert(diag_id);
            if let Some(eid) = el_id {
                affected_elements.insert(eid);
            }
        }
        BatchOp::UpdateNodePresentation {
            diagram_id,
            node_id,
            custom_title,
            custom_guard,
            custom_else,
            x,
            y,
            w,
            h,
            pinned,
            parent_node_id,
            view,
        } => {
            let diag_id = resolve_str(&diagram_id, ref_map)?;
            let nid = resolve_str(&node_id, ref_map)?;
            let resolved_parent = match parent_node_id {
                Some(inner) => Some(resolve_opt(inner, ref_map)?),
                None => None,
            };
            let diag = doc.diagrams.get_mut(&diag_id).ok_or_else(|| {
                ProjectError::NotFound(format!("图表 `{diag_id}` 不存在"))
            })?;
            let node = diag
                .nodes
                .iter_mut()
                .find(|n| n.id == nid)
                .ok_or_else(|| ProjectError::NotFound(format!("节点投影 `{nid}` 不存在")))?;
            if let Some(v) = custom_title {
                node.custom_title = v;
            }
            if let Some(v) = custom_guard {
                node.custom_guard = v;
            }
            if let Some(v) = custom_else {
                node.custom_else = v;
            }
            if let Some(v) = x {
                node.x = v;
            }
            if let Some(v) = y {
                node.y = v;
            }
            if let Some(v) = w {
                node.w = v;
            }
            if let Some(v) = h {
                node.h = v;
            }
            if let Some(v) = pinned {
                node.pinned = v;
            }
            if let Some(v) = resolved_parent {
                node.parent_node_id = v;
            }
            if let Some(v) = view {
                node.view = v;
            }
            affected_diagrams.insert(diag_id);
        }
        BatchOp::RemoveNodePresentation {
            diagram_id,
            node_id,
        } => {
            let diag_id = resolve_str(&diagram_id, ref_map)?;
            let nid = resolve_str(&node_id, ref_map)?;
            if !doc.remove_node_from_diagram(&diag_id, &nid) {
                return Err(ProjectError::NotFound(format!(
                    "图表 `{diag_id}` 中不存在节点投影 `{nid}`"
                )));
            }
            affected_diagrams.insert(diag_id);
        }
        BatchOp::AddEdgePresentation {
            ref_id,
            id,
            diagram_id,
            relation_id,
            kind,
            source_node_id,
            target_node_id,
            label,
            style,
            waypoints,
            y_offset,
            source_label,
            target_label,
            source_handle,
            target_handle,
        } => {
            let diag_id = resolve_str(&diagram_id, ref_map)?;
            let edge_id = resolve_or_alloc_id(doc, id, "edge", ref_id, ref_map, created_ids)?;
            let rel_id = resolve_opt(relation_id, ref_map)?;
            let src_nid = resolve_str(&source_node_id, ref_map)?;
            let tgt_nid = resolve_str(&target_node_id, ref_map)?;
            let diag = doc.diagrams.get_mut(&diag_id).ok_or_else(|| {
                ProjectError::NotFound(format!("图表 `{diag_id}` 不存在"))
            })?;
            diag.edges.push(EdgePresentation {
                id: edge_id,
                relation_id: rel_id,
                kind,
                source_node_id: src_nid,
                target_node_id: tgt_nid,
                label,
                style,
                waypoints,
                y_offset,
                source_label,
                target_label,
                source_handle,
                target_handle,
            });
            affected_diagrams.insert(diag_id);
        }
        BatchOp::UpdateEdgePresentation {
            diagram_id,
            edge_id,
            kind,
            source_node_id,
            target_node_id,
            label,
            style,
            waypoints,
            y_offset,
            source_label,
            target_label,
            source_handle,
            target_handle,
        } => {
            let diag_id = resolve_str(&diagram_id, ref_map)?;
            let eid = resolve_str(&edge_id, ref_map)?;
            let resolved_src_nid = source_node_id
                .map(|s| resolve_str(&s, ref_map))
                .transpose()?;
            let resolved_tgt_nid = target_node_id
                .map(|s| resolve_str(&s, ref_map))
                .transpose()?;

            let (rel_id_to_sync, src_el_id, tgt_el_id) = {
                let diag = doc.diagrams.get_mut(&diag_id).ok_or_else(|| {
                    ProjectError::NotFound(format!("图表 `{diag_id}` 不存在"))
                })?;
                // 先检索新源/目标图元对应的语义元素 ID，供后续同步更新 SemanticRelation
                let new_src_el = resolved_src_nid.as_ref().and_then(|nid| {
                    diag.nodes
                        .iter()
                        .find(|n| &n.id == nid)
                        .and_then(|n| n.element_id.clone())
                });
                let new_tgt_el = resolved_tgt_nid.as_ref().and_then(|nid| {
                    diag.nodes
                        .iter()
                        .find(|n| &n.id == nid)
                        .and_then(|n| n.element_id.clone())
                });

                let edge = diag
                    .edges
                    .iter_mut()
                    .find(|e| e.id == eid)
                    .ok_or_else(|| ProjectError::NotFound(format!("边投影 `{eid}` 不存在")))?;
                if let Some(v) = kind {
                    edge.kind = v;
                }
                if let Some(v) = resolved_src_nid.clone() {
                    edge.source_node_id = v;
                }
                if let Some(v) = resolved_tgt_nid.clone() {
                    edge.target_node_id = v;
                }
                if let Some(v) = label {
                    edge.label = v;
                }
                if let Some(v) = style {
                    edge.style = v;
                }
                if let Some(v) = waypoints {
                    edge.waypoints = v;
                }
                if let Some(v) = y_offset {
                    edge.y_offset = v;
                }
                if let Some(v) = source_label {
                    edge.source_label = v;
                }
                if let Some(v) = target_label {
                    edge.target_label = v;
                }
                if let Some(v) = source_handle {
                    edge.source_handle = v;
                }
                if let Some(v) = target_handle {
                    edge.target_handle = v;
                }

                (edge.relation_id.clone(), new_src_el, new_tgt_el)
            };

            // 若边绑定了语义关系且变更了 kind / 源节点 / 目标节点，则同步更新 SemanticRelation
            if let Some(rid) = rel_id_to_sync {
                if kind.is_some() || resolved_src_nid.is_some() || resolved_tgt_nid.is_some() {
                    if let Some(rel) = doc.relations.get_mut(&rid) {
                        if let Some(k) = kind {
                            rel.kind = k;
                        }
                        if resolved_src_nid.is_some() {
                            if let Some(el_id) = src_el_id {
                                rel.source_id = el_id;
                            }
                        }
                        if resolved_tgt_nid.is_some() {
                            if let Some(el_id) = tgt_el_id {
                                rel.target_id = el_id;
                            }
                        }
                    }
                }
            }
            affected_diagrams.insert(diag_id);
        }
        BatchOp::RemoveEdgePresentation {
            diagram_id,
            edge_id,
        } => {
            let diag_id = resolve_str(&diagram_id, ref_map)?;
            let eid = resolve_str(&edge_id, ref_map)?;
            let diag = doc.diagrams.get_mut(&diag_id).ok_or_else(|| {
                ProjectError::NotFound(format!("图表 `{diag_id}` 不存在"))
            })?;
            let before = diag.edges.len();
            diag.edges.retain(|e| e.id != eid);
            if diag.edges.len() == before {
                return Err(ProjectError::NotFound(format!(
                    "图表 `{diag_id}` 中不存在边投影 `{eid}`"
                )));
            }
            affected_diagrams.insert(diag_id);
        }
    }
    Ok(())
}

fn preallocate_batch_refs(
    doc: &mut ProjectDocument,
    ops: &[BatchOp],
    ref_map: &mut HashMap<String, String>,
    created_ids: &mut BTreeMap<String, String>,
) -> Result<(), ProjectError> {
    for op in ops {
        match op {
            BatchOp::UpsertPackage { ref_id, id, .. } => {
                prebind(doc, id.as_deref(), "pkg", ref_id.as_deref(), ref_map, created_ids)?;
            }
            BatchOp::UpsertSourceDocument {
                ref_id,
                id,
                clauses,
                ..
            } => {
                prebind(doc, id.as_deref(), "src", ref_id.as_deref(), ref_map, created_ids)?;
                for c in clauses {
                    if c.id.starts_with('$') {
                        let real = doc.allocate_id("clause");
                        bind_ref(ref_map, created_ids, c.id.clone(), real)?;
                    }
                }
            }
            BatchOp::ImportDocxSource { ref_id, id, .. } => {
                prebind(doc, id.as_deref(), "src", ref_id.as_deref(), ref_map, created_ids)?;
            }
            BatchOp::SetClausesIgnored { .. } => {}
            BatchOp::UpsertGlossaryTerm { ref_id, id, .. } => {
                prebind(doc, id.as_deref(), "gls", ref_id.as_deref(), ref_map, created_ids)?;
            }
            BatchOp::UpsertRequirement {
                ref_id,
                id,
                acceptance_criteria,
                ..
            } => {
                prebind(doc, id.as_deref(), "req", ref_id.as_deref(), ref_map, created_ids)?;
                for ac in acceptance_criteria {
                    if ac.id.starts_with('$') {
                        let real = doc.allocate_id("ac");
                        bind_ref(ref_map, created_ids, ac.id.clone(), real)?;
                    }
                }
            }
            BatchOp::UpsertElement { ref_id, id, .. } => {
                prebind(doc, id.as_deref(), "el", ref_id.as_deref(), ref_map, created_ids)?;
            }
            BatchOp::UpsertRelation { ref_id, id, .. } => {
                prebind(doc, id.as_deref(), "rel", ref_id.as_deref(), ref_map, created_ids)?;
            }
            BatchOp::CreateDiagram { ref_id, id, .. } => {
                prebind(doc, id.as_deref(), "diag", ref_id.as_deref(), ref_map, created_ids)?;
            }
            BatchOp::AddNodePresentation { ref_id, id, .. } => {
                prebind(doc, id.as_deref(), "node", ref_id.as_deref(), ref_map, created_ids)?;
            }
            BatchOp::AddEdgePresentation { ref_id, id, .. } => {
                prebind(doc, id.as_deref(), "edge", ref_id.as_deref(), ref_map, created_ids)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn prebind(
    doc: &mut ProjectDocument,
    explicit_id: Option<&str>,
    prefix: &str,
    ref_id: Option<&str>,
    ref_map: &mut HashMap<String, String>,
    created_ids: &mut BTreeMap<String, String>,
) -> Result<(), ProjectError> {
    let Some(r) = ref_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let real_id = match explicit_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(eid) if !eid.starts_with('$') => eid.to_string(),
        _ => doc.allocate_id(prefix),
    };
    bind_ref(ref_map, created_ids, r.to_string(), real_id)
}

fn resolve_or_alloc_id(
    doc: &mut ProjectDocument,
    explicit_id: Option<String>,
    prefix: &str,
    ref_id: Option<String>,
    ref_map: &mut HashMap<String, String>,
    created_ids: &mut BTreeMap<String, String>,
) -> Result<String, ProjectError> {
    if let Some(ref r) = ref_id {
        let trimmed = r.trim();
        if !trimmed.is_empty() {
            if let Some(pre) = ref_map.get(trimmed) {
                return Ok(pre.clone());
            }
        }
    }
    let real_id = match explicit_id {
        Some(raw) if !raw.trim().is_empty() => resolve_str(&raw, ref_map)?,
        _ => doc.allocate_id(prefix),
    };
    if let Some(r) = ref_id {
        if !r.trim().is_empty() {
            bind_ref(ref_map, created_ids, r, real_id.clone())?;
        }
    }
    Ok(real_id)
}

fn bind_ref(
    ref_map: &mut HashMap<String, String>,
    created_ids: &mut BTreeMap<String, String>,
    ref_id: String,
    real_id: String,
) -> Result<(), ProjectError> {
    if ref_map.contains_key(&ref_id) {
        return Err(ProjectError::BatchError(format!(
            "同批次存在重复的临时引用 `{ref_id}`"
        )));
    }
    ref_map.insert(ref_id.clone(), real_id.clone());
    created_ids.insert(ref_id, real_id);
    Ok(())
}

fn resolve_str(raw: &str, ref_map: &HashMap<String, String>) -> Result<String, ProjectError> {
    if raw.starts_with('$') {
        ref_map.get(raw).cloned().ok_or_else(|| {
            ProjectError::BatchError(format!("无法解析临时引用 `{raw}`"))
        })
    } else {
        Ok(raw.to_string())
    }
}

fn resolve_opt(
    opt: Option<String>,
    ref_map: &HashMap<String, String>,
) -> Result<Option<String>, ProjectError> {
    match opt {
        Some(s) if !s.trim().is_empty() => Ok(Some(resolve_str(&s, ref_map)?)),
        _ => Ok(None),
    }
}

fn resolve_vec(
    items: Vec<String>,
    ref_map: &HashMap<String, String>,
) -> Result<Vec<String>, ProjectError> {
    items
        .into_iter()
        .map(|s| resolve_str(&s, ref_map))
        .collect()
}

fn resolve_clause_targets_in_doc(
    src: &SourceDocument,
    specs: &[String],
) -> Result<BTreeSet<String>, ProjectError> {
    let mut matched = BTreeSet::new();
    for spec in specs {
        let token = spec.trim();
        if let Some((start_code, end_code)) = token.split_once("..") {
            let s_idx = src
                .clauses
                .iter()
                .position(|c| c.code == start_code.trim() || c.id == start_code.trim())
                .ok_or_else(|| {
                    ProjectError::NotFound(format!(
                        "源文档 `{}` 未找到起始条款 `{start_code}`",
                        src.id
                    ))
                })?;
            let e_idx = src
                .clauses
                .iter()
                .position(|c| c.code == end_code.trim() || c.id == end_code.trim())
                .ok_or_else(|| {
                    ProjectError::NotFound(format!(
                        "源文档 `{}` 未找到结束条款 `{end_code}`",
                        src.id
                    ))
                })?;
            if s_idx > e_idx {
                return Err(ProjectError::BatchError(format!(
                    "条款区间 `{token}` 起始位置晚于结束位置"
                )));
            }
            for c in &src.clauses[s_idx..=e_idx] {
                matched.insert(c.id.clone());
            }
        } else if let Some(c) = src
            .clauses
            .iter()
            .find(|c| c.id == token || c.code == token)
        {
            matched.insert(c.id.clone());
        } else {
            return Err(ProjectError::NotFound(format!(
                "源文档 `{}` 未找到条款 `{token}`",
                src.id
            )));
        }
    }
    Ok(matched)
}

fn resolve_clause_refs_or_ranges(
    doc: &ProjectDocument,
    raw_items: Vec<String>,
) -> Result<Vec<String>, ProjectError> {
    let all_ids: BTreeSet<&str> = doc
        .source_documents
        .values()
        .flat_map(|s| s.clauses.iter().map(|c| c.id.as_str()))
        .collect();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();

    for item in raw_items {
        let token = item.trim();
        if token.is_empty() {
            continue;
        }
        if all_ids.contains(token) {
            if seen.insert(token.to_string()) {
                out.push(token.to_string());
            }
            continue;
        }
        if let Some((start_code, end_code)) = token.split_once("..") {
            let s_key = start_code.trim();
            let e_key = end_code.trim();
            let mut found_range = false;
            for src in doc.source_documents.values() {
                if let (Some(si), Some(ei)) = (
                    src.clauses
                        .iter()
                        .position(|c| c.code == s_key || c.id == s_key),
                    src.clauses
                        .iter()
                        .position(|c| c.code == e_key || c.id == e_key),
                ) {
                    if si > ei {
                        return Err(ProjectError::BatchError(format!(
                            "条款区间 `{token}` 起始位置晚于结束位置"
                        )));
                    }
                    let slice = &src.clauses[si..=ei];
                    let active: Vec<&SourceClause> =
                        slice.iter().filter(|c| !c.ignored).collect();
                    let chosen: Vec<&SourceClause> = if active.is_empty() {
                        slice.iter().collect()
                    } else {
                        active
                    };
                    for c in chosen {
                        if seen.insert(c.id.clone()) {
                            out.push(c.id.clone());
                        }
                    }
                    found_range = true;
                    break;
                }
            }
            if !found_range {
                return Err(ProjectError::NotFound(format!(
                    "未找到条款区间 `{token}` 对应的同一源文档起止编码"
                )));
            }
            continue;
        }
        // 按条款编码精确查找（如 "SRS-0452" / "RAW-10"）
        if let Some(c) = doc
            .source_documents
            .values()
            .flat_map(|s| s.clauses.iter())
            .find(|c| c.code == token)
        {
            if seen.insert(c.id.clone()) {
                out.push(c.id.clone());
            }
            continue;
        }
        // 保留未匹配文本交由后续 validate_invariants() 报错以兼容原有显式报错行为
        if seen.insert(token.to_string()) {
            out.push(token.to_string());
        }
    }
    Ok(out)
}
