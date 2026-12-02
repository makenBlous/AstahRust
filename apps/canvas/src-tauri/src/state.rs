//! Tauri 桌面端多项目会话状态与业务协调核心。
//!
//! 负责：
//! - 管理彼此完全隔离的多项目会话（内置演示项目 + 用户打开/创建的本地磁盘 `.json` 项目）；
//! - 计算并缓存全链路追溯报告 [`TraceabilityReport`] 与 10 类静态规则问题 [`ValidationIssue`]；
//! - 维护 `last_written_sha256` 与文件元数据指纹，屏蔽本进程自写事件，仅在外部进程（如 MCP）改写时推送刷新；
//! - 统一调度 `astahrust-project` 与 `astahrust-diagram` 完成事务提交、节点拖拽锁定、布局、导入、三阶脚手架与回滚。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use astahrust_diagram::{auto_layout_diagram, export_mermaid, export_svg};
use astahrust_model::{
    ArchitectureGapReport, JournalActor, ProjectDocument, SourceClause, SourceDocument,
    SourceFormat, TraceabilityReport, ValidationIssue,
};
use astahrust_project::{
    apply_batch, apply_batch_in_memory, apply_three_stage_scaffold, compute_architecture_gap,
    compute_traceability, create_project, draft_requirements_from_clauses, export_java_modules,
    extract_docx, inspect_java_drift, load_project, preview_three_stage_scaffold,
    promote_shadow_elements_to_design, reverse_java_sql_into_project, rollback_journal,
    rollback_journal_in_memory, save_project_atomic, slice_plain_text_clauses, sync_java_to_model,
    validate_rules, BatchOp, CodeDriftReport, JavaCodeOptions, JavaExportReport, JavaSyncResult,
    ReverseCodeOptions, ReverseCodeReport, ScaffoldPreview, ScaffoldSelection,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::demo::build_demo_projects;

/// 左侧项目/会话切换栏使用的精简会话摘要（统一使用 `snake_case`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub session_id: String,
    pub title: String,
    #[serde(default)]
    pub logical_name: Option<String>,
    pub file_path: Option<String>,
    pub is_demo: bool,
    pub dirty: bool,
    pub element_count: usize,
    pub diagram_count: usize,
    pub last_sha256: String,
}

/// 单个项目会话的完整实时快照（含工程文档、追溯报告、双空间架构差距报告与静态校验结果）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub session_id: String,
    pub file_path: Option<String>,
    pub is_demo: bool,
    pub dirty: bool,
    pub project: ProjectDocument,
    pub traceability: TraceabilityReport,
    pub gap_report: ArchitectureGapReport,
    pub issues: Vec<ValidationIssue>,
    pub external_update: bool,
}

/// 桌面工作台引导与会话切换返回的聚合快照。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkbenchSnapshot {
    pub sessions: Vec<SessionSummary>,
    pub active_session_id: String,
    pub active: SessionSnapshot,
}

/// 监听文件磁盘元数据指纹，用于低开销判别外部写入与屏蔽自写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchedFileMeta {
    pub modified_ms: u128,
    pub len: u64,
    pub sha256: String,
}

/// 画布节点拖拽坐标更新载荷。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeMoveUpdate {
    pub node_id: String,
    pub x: f64,
    pub y: f64,
}

/// Java 代码反向同步至语义模型与架构类图的聚合响应。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeSyncSessionResponse {
    pub snapshot: SessionSnapshot,
    pub result: JavaSyncResult,
}

/// 黑盒 Java + SQL 源码四阶金字塔逆向建模并激活项目会话的聚合响应。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReverseCodeSessionResponse {
    pub snapshot: SessionSnapshot,
    pub report: ReverseCodeReport,
}

/// 内部单个项目会话状态。
#[derive(Debug, Clone)]
struct ProjectSession {
    session_id: String,
    file_path: Option<PathBuf>,
    is_demo: bool,
    dirty: bool,
    project: ProjectDocument,
    last_written_sha256: String,
    watched_meta: Option<WatchedFileMeta>,
    order: u64,
}

#[derive(Debug)]
struct AppStateInner {
    sessions: BTreeMap<String, ProjectSession>,
    active_session_id: String,
    next_session_seq: u64,
    next_order: u64,
}

/// 线程安全的桌面应用全局状态容器（可脱离 Tauri 运行时独立单元测试）。
#[derive(Debug)]
pub struct AppState {
    inner: Mutex<AppStateInner>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::with_demos()
    }
}

impl AppState {
    /// 初始化工作台并载入 3 套内置演示项目，默认激活 `order-center`。
    pub fn with_demos() -> Self {
        let mut sessions = BTreeMap::new();
        let mut order_seq = 1u64;
        for doc in build_demo_projects() {
            let sid = doc.id.clone();
            let sha256 = compute_doc_sha256(&doc);
            sessions.insert(
                sid.clone(),
                ProjectSession {
                    session_id: sid,
                    file_path: None,
                    is_demo: true,
                    dirty: false,
                    project: doc,
                    last_written_sha256: sha256,
                    watched_meta: None,
                    order: order_seq,
                },
            );
            order_seq += 1;
        }

        let active_session_id = if sessions.contains_key("order-center") {
            "order-center".to_string()
        } else {
            sessions.keys().next().cloned().unwrap_or_default()
        };

        Self {
            inner: Mutex::new(AppStateInner {
                sessions,
                active_session_id,
                next_session_seq: 1,
                next_order: order_seq,
            }),
        }
    }

    /// 初始化工作台：自动挂载工作区 `examples/` 下的真实磁盘测试项目，并附加 3 套内置演示项目。
    ///
    /// 若成功挂载了至少 1 个实战测试项目，默认优先激活第一个实战项目（如本地示例工程），
    /// 让用户打开软件即可在顶栏下拉框首项直接查看与切换；否则回退至 `order-center`。
    pub fn with_demos_and_examples() -> Self {
        let mut state_inner = AppStateInner {
            sessions: BTreeMap::new(),
            active_session_id: String::new(),
            next_session_seq: 1,
            next_order: 1,
        };

        let mut first_example_sid: Option<String> = None;
        for path in discover_example_project_paths() {
            let Ok(doc) = load_project(&path) else {
                continue;
            };
            let norm_path = normalize_path(&path);
            if find_session_by_path(&state_inner, &norm_path).is_some() {
                continue;
            }
            let sha256 = fs::read(&norm_path)
                .map(|bytes| compute_sha256_hex(&bytes))
                .unwrap_or_else(|_| compute_doc_sha256(&doc));
            let watched_meta = read_watched_meta(&norm_path, &sha256);

            let base_sid = if doc.id.trim().is_empty() {
                allocate_unique_session_id(&mut state_inner)
            } else {
                let candidate = format!("example-{}", doc.id.trim());
                if state_inner.sessions.contains_key(&candidate) {
                    allocate_unique_session_id(&mut state_inner)
                } else {
                    candidate
                }
            };

            let order = state_inner.next_order;
            state_inner.next_order += 1;
            if first_example_sid.is_none() {
                first_example_sid = Some(base_sid.clone());
            }
            state_inner.sessions.insert(
                base_sid.clone(),
                ProjectSession {
                    session_id: base_sid,
                    file_path: Some(norm_path),
                    is_demo: false,
                    dirty: false,
                    project: doc,
                    last_written_sha256: sha256,
                    watched_meta,
                    order,
                },
            );
        }

        for doc in build_demo_projects() {
            let sid = if state_inner.sessions.contains_key(&doc.id) {
                allocate_unique_session_id(&mut state_inner)
            } else {
                doc.id.clone()
            };
            let sha256 = compute_doc_sha256(&doc);
            let order = state_inner.next_order;
            state_inner.next_order += 1;
            state_inner.sessions.insert(
                sid.clone(),
                ProjectSession {
                    session_id: sid,
                    file_path: None,
                    is_demo: true,
                    dirty: false,
                    project: doc,
                    last_written_sha256: sha256,
                    watched_meta: None,
                    order,
                },
            );
        }

        state_inner.active_session_id = first_example_sid
            .or_else(|| {
                if state_inner.sessions.contains_key("order-center") {
                    Some("order-center".to_string())
                } else {
                    state_inner.sessions.keys().next().cloned()
                }
            })
            .unwrap_or_default();

        Self {
            inner: Mutex::new(state_inner),
        }
    }

    /// 获取工作台初始化聚合快照（包含全部会话摘要与当前激活项目全量数据）。
    pub fn bootstrap_workbench(&self) -> Result<WorkbenchSnapshot, String> {
        let inner = self.lock_inner()?;
        build_workbench_snapshot(&inner)
    }

    /// 列出所有已打开项目会话摘要（按打开顺序排序）。
    pub fn list_sessions(&self) -> Result<Vec<SessionSummary>, String> {
        let inner = self.lock_inner()?;
        Ok(build_session_summaries(&inner))
    }

    /// 切换当前激活的项目会话并返回工作台聚合快照。
    pub fn switch_session(&self, session_id: &str) -> Result<WorkbenchSnapshot, String> {
        let mut inner = self.lock_inner()?;
        if !inner.sessions.contains_key(session_id) {
            return Err(format!("项目会话 `{session_id}` 不存在"));
        }
        inner.active_session_id = session_id.to_string();
        build_workbench_snapshot(&inner)
    }

    /// 打开本地磁盘上的 V2 项目 JSON 文件并激活会话；若已打开则刷新并激活原会话。
    pub fn open_project_file(&self, path_str: &str) -> Result<WorkbenchSnapshot, String> {
        let raw_path = Path::new(path_str.trim());
        if path_str.trim().is_empty() {
            return Err("项目文件路径不能为空".to_string());
        }
        let norm_path = normalize_path(raw_path);
        let doc = load_project(&norm_path).map_err(|e| e.to_string())?;
        let bytes = fs::read(&norm_path).map_err(|e| format!("读取项目文件失败: {e}"))?;
        let sha256 = compute_sha256_hex(&bytes);
        let watched_meta = read_watched_meta(&norm_path, &sha256);

        let mut inner = self.lock_inner()?;
        if let Some(existing_id) = find_session_by_path(&inner, &norm_path) {
            if let Some(session) = inner.sessions.get_mut(&existing_id) {
                session.project = doc;
                session.last_written_sha256 = sha256;
                session.watched_meta = watched_meta;
                session.dirty = false;
            }
            inner.active_session_id = existing_id;
            return build_workbench_snapshot(&inner);
        }

        let sid = allocate_unique_session_id(&mut inner);
        let order = inner.next_order;
        inner.next_order += 1;
        inner.sessions.insert(
            sid.clone(),
            ProjectSession {
                session_id: sid.clone(),
                file_path: Some(norm_path),
                is_demo: false,
                dirty: false,
                project: doc,
                last_written_sha256: sha256,
                watched_meta,
                order,
            },
        );
        inner.active_session_id = sid;
        build_workbench_snapshot(&inner)
    }

    /// 在指定路径创建一个全新的空 V2 项目文件并激活为当前会话。
    pub fn create_project_file(
        &self,
        path_str: &str,
        name: &str,
        description: &str,
    ) -> Result<WorkbenchSnapshot, String> {
        let trimmed_path = path_str.trim();
        if trimmed_path.is_empty() {
            return Err("新建项目路径不能为空".to_string());
        }
        let trimmed_name = name.trim();
        let project_name = if trimmed_name.is_empty() {
            "未命名建模项目"
        } else {
            trimmed_name
        };

        let target_path = Path::new(trimmed_path);
        let doc = create_project(target_path, project_name, description.trim())
            .map_err(|e| e.to_string())?;
        let norm_path = normalize_path(target_path);
        let bytes = fs::read(&norm_path).map_err(|e| format!("读取新建项目失败: {e}"))?;
        let sha256 = compute_sha256_hex(&bytes);
        let watched_meta = read_watched_meta(&norm_path, &sha256);

        let mut inner = self.lock_inner()?;
        if let Some(existing_id) = find_session_by_path(&inner, &norm_path) {
            if let Some(session) = inner.sessions.get_mut(&existing_id) {
                session.project = doc;
                session.last_written_sha256 = sha256;
                session.watched_meta = watched_meta;
                session.dirty = false;
            }
            inner.active_session_id = existing_id;
            return build_workbench_snapshot(&inner);
        }

        let sid = allocate_unique_session_id(&mut inner);
        let order = inner.next_order;
        inner.next_order += 1;
        inner.sessions.insert(
            sid.clone(),
            ProjectSession {
                session_id: sid.clone(),
                file_path: Some(norm_path),
                is_demo: false,
                dirty: false,
                project: doc,
                last_written_sha256: sha256,
                watched_meta,
                order,
            },
        );
        inner.active_session_id = sid;
        build_workbench_snapshot(&inner)
    }

    /// 将当前会话另存为指定路径的磁盘项目文件，并绑定后续文件监听与原子写盘。
    pub fn save_session_as(
        &self,
        session_id: &str,
        path_str: &str,
    ) -> Result<WorkbenchSnapshot, String> {
        let trimmed = path_str.trim();
        if trimmed.is_empty() {
            return Err("保存路径不能为空".to_string());
        }
        let target_path = Path::new(trimmed);

        let mut inner = self.lock_inner()?;
        let doc_clone = {
            let session = inner
                .sessions
                .get(session_id)
                .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;
            session.project.clone()
        };

        let sha256 = save_project_atomic(target_path, &doc_clone).map_err(|e| e.to_string())?;
        let norm_path = normalize_path(target_path);
        let watched_meta = read_watched_meta(&norm_path, &sha256);

        if let Some(session) = inner.sessions.get_mut(session_id) {
            session.file_path = Some(norm_path);
            session.is_demo = false;
            session.dirty = false;
            session.last_written_sha256 = sha256;
            session.watched_meta = watched_meta;
        }
        inner.active_session_id = session_id.to_string();
        build_workbench_snapshot(&inner)
    }

    /// 关闭指定项目会话（至少保留一个活动会话），返回更新后的工作台聚合快照。
    pub fn close_session(&self, session_id: &str) -> Result<WorkbenchSnapshot, String> {
        let mut inner = self.lock_inner()?;
        if !inner.sessions.contains_key(session_id) {
            return Err(format!("项目会话 `{session_id}` 不存在"));
        }
        if inner.sessions.len() <= 1 {
            return Err("至少保留一个活动项目会话，无法关闭最后一个项目".to_string());
        }

        inner.sessions.remove(session_id);
        if inner.active_session_id == session_id {
            let next_active = inner
                .sessions
                .values()
                .min_by_key(|s| s.order)
                .map(|s| s.session_id.clone())
                .unwrap_or_default();
            inner.active_session_id = next_active;
        }
        build_workbench_snapshot(&inner)
    }

    /// 对指定会话原子执行一批 [`BatchOp`] 事务（磁盘会话自动持锁落盘并刷新自写指纹）。
    pub fn apply_batch(
        &self,
        session_id: &str,
        actor: JournalActor,
        summary: &str,
        ops: Vec<BatchOp>,
    ) -> Result<SessionSnapshot, String> {
        let mut inner = self.lock_inner()?;
        let session = inner
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

        if let Some(path) = session.file_path.clone() {
            let res = apply_batch(&path, actor, summary, ops).map_err(|e| e.to_string())?;
            let updated_doc = load_project(&path).map_err(|e| e.to_string())?;
            session.project = updated_doc;
            session.last_written_sha256 = res.sha256.clone();
            session.watched_meta = read_watched_meta(&path, &res.sha256);
            session.dirty = false;
        } else {
            let mut working = session.project.clone();
            let res =
                apply_batch_in_memory(&mut working, actor, summary, ops).map_err(|e| e.to_string())?;
            session.project = working;
            session.last_written_sha256 = res.sha256;
            session.dirty = true;
        }

        Ok(build_session_snapshot(session, false))
    }

    /// 拖拽移动画布节点坐标，强制置 `pinned = true` 并同步落盘/记录事务日志。
    pub fn move_nodes(
        &self,
        session_id: &str,
        diagram_id: &str,
        updates: Vec<NodeMoveUpdate>,
    ) -> Result<SessionSnapshot, String> {
        if updates.is_empty() {
            let inner = self.lock_inner()?;
            let session = inner
                .sessions
                .get(session_id)
                .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;
            return Ok(build_session_snapshot(session, false));
        }

        let ops: Vec<BatchOp> = updates
            .into_iter()
            .map(|u| BatchOp::UpdateNodePresentation {
                diagram_id: diagram_id.to_string(),
                node_id: u.node_id,
                custom_title: None,
                custom_guard: None,
                custom_else: None,
                x: Some(u.x),
                y: Some(u.y),
                w: None,
                h: None,
                pinned: Some(true),
                parent_node_id: None,
                view: None,
            })
            .collect();

        self.apply_batch(session_id, JournalActor::Human, "拖拽调整画布节点位置", ops)
    }

    /// 运行分图种确定性自动布局；当 `preserve_pinned == true` 时严格保留人工锁定节点坐标。
    pub fn run_layout(
        &self,
        session_id: &str,
        diagram_id: &str,
        preserve_pinned: bool,
    ) -> Result<SessionSnapshot, String> {
        let ops = {
            let inner = self.lock_inner()?;
            let session = inner
                .sessions
                .get(session_id)
                .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

            let mut working = match &session.file_path {
                Some(path) => load_project(path).map_err(|e| e.to_string())?,
                None => session.project.clone(),
            };

            let before_diag = working
                .diagrams
                .get(diagram_id)
                .ok_or_else(|| format!("图表 `{diagram_id}` 不存在"))?
                .clone();

            auto_layout_diagram(&mut working, diagram_id, preserve_pinned)?;

            let after_diag = working
                .diagrams
                .get(diagram_id)
                .ok_or_else(|| format!("图表 `{diagram_id}` 不存在"))?;

            let mut ops = Vec::new();
            for after_node in &after_diag.nodes {
                let changed = before_diag
                    .nodes
                    .iter()
                    .find(|n| n.id == after_node.id)
                    .is_some_and(|b| {
                        (b.x - after_node.x).abs() > f64::EPSILON
                            || (b.y - after_node.y).abs() > f64::EPSILON
                            || (b.w - after_node.w).abs() > f64::EPSILON
                            || (b.h - after_node.h).abs() > f64::EPSILON
                    });
                if changed {
                    ops.push(BatchOp::UpdateNodePresentation {
                        diagram_id: diagram_id.to_string(),
                        node_id: after_node.id.clone(),
                        custom_title: None,
                        custom_guard: None,
                        custom_else: None,
                        x: Some(after_node.x),
                        y: Some(after_node.y),
                        w: Some(after_node.w),
                        h: Some(after_node.h),
                        pinned: None,
                        parent_node_id: None,
                        view: None,
                    });
                }
            }
            for after_edge in &after_diag.edges {
                let changed = before_diag
                    .edges
                    .iter()
                    .find(|e| e.id == after_edge.id)
                    .is_some_and(|b| {
                        b.waypoints != after_edge.waypoints || b.y_offset != after_edge.y_offset
                    });
                if changed {
                    ops.push(BatchOp::UpdateEdgePresentation {
                        diagram_id: diagram_id.to_string(),
                        edge_id: after_edge.id.clone(),
                        kind: None,
                        source_node_id: None,
                        target_node_id: None,
                        label: None,
                        style: None,
                        waypoints: Some(after_edge.waypoints.clone()),
                        y_offset: Some(after_edge.y_offset),
                        source_label: None,
                        target_label: None,
                        source_handle: None,
                        target_handle: None,
                    });
                }
            }

            if ops.is_empty() {
                return Ok(build_session_snapshot(session, false));
            }
            ops
        };

        let summary = if preserve_pinned {
            "增量自动布局（保留锁定节点）"
        } else {
            "全图重新自动布局"
        };
        self.apply_batch(session_id, JournalActor::Human, summary, ops)
    }

    /// 导入 `.docx` 需求文档作为 [`SourceDocument`]，可选启发式 1:N 拆解初稿需求与词典。
    pub fn import_docx_as_source(
        &self,
        session_id: &str,
        docx_path: &str,
        auto_draft: bool,
    ) -> Result<SessionSnapshot, String> {
        let path = Path::new(docx_path.trim());
        if docx_path.trim().is_empty() {
            return Err("DOCX 文件路径不能为空".to_string());
        }
        let parsed = extract_docx(path).map_err(|e| e.to_string())?;
        if parsed.clauses.is_empty() {
            return Err("DOCX 文档中未提取到有效的需求条款".to_string());
        }
        let title = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("导入的 Word 文档.docx")
            .to_string();

        self.import_clauses_as_source(
            session_id,
            title,
            SourceFormat::Docx,
            Some(docx_path.trim().to_string()),
            parsed.clauses,
            auto_draft,
        )
    }

    /// 导入粘贴的纯文本/Markdown 需求作为 [`SourceDocument`]，可选启发式 1:N 拆解初稿需求与词典。
    pub fn import_plain_text_as_source(
        &self,
        session_id: &str,
        title: &str,
        text: &str,
        auto_draft: bool,
    ) -> Result<SessionSnapshot, String> {
        if text.trim().is_empty() {
            return Err("需求文本不能为空".to_string());
        }
        let clauses = slice_plain_text_clauses(text, 1);
        if clauses.is_empty() {
            return Err("未从输入文本中切片出有效条款".to_string());
        }
        let clean_title = if title.trim().is_empty() {
            "粘贴导入需求文本".to_string()
        } else {
            title.trim().to_string()
        };

        self.import_clauses_as_source(
            session_id,
            clean_title,
            SourceFormat::PlainText,
            None,
            clauses,
            auto_draft,
        )
    }

    /// 内部共用逻辑：重新分配全局唯一条款 ID 并通过事务提交原文与可选 1:N 初稿。
    fn import_clauses_as_source(
        &self,
        session_id: &str,
        title: String,
        format: SourceFormat,
        raw_path: Option<String>,
        mut clauses: Vec<SourceClause>,
        auto_draft: bool,
    ) -> Result<SessionSnapshot, String> {
        let (ops, summary) = {
            let inner = self.lock_inner()?;
            let session = inner
                .sessions
                .get(session_id)
                .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

            let mut working = match &session.file_path {
                Some(path) => load_project(path).map_err(|e| e.to_string())?,
                None => session.project.clone(),
            };

            let src_id = working.allocate_id("src");
            let mut active_clause_ids = Vec::new();
            for clause in &mut clauses {
                clause.id = working.allocate_id("cl");
                if !clause.ignored {
                    active_clause_ids.push(clause.id.clone());
                }
            }

            let timestamp = current_utc_iso_timestamp();
            let src_doc = SourceDocument {
                id: src_id.clone(),
                title: title.clone(),
                format,
                raw_path: raw_path.clone(),
                imported_at: timestamp.clone(),
                clauses: clauses.clone(),
            };

            let mut ops = vec![BatchOp::UpsertSourceDocument {
                ref_id: None,
                id: Some(src_id.clone()),
                title: title.clone(),
                format,
                raw_path,
                imported_at: timestamp,
                clauses,
            }];

            if auto_draft && !active_clause_ids.is_empty() {
                working.source_documents.insert(src_id, src_doc);
                let prev_glossary_ids: BTreeSet<String> =
                    working.glossary.keys().cloned().collect();
                let created_req_ids =
                    draft_requirements_from_clauses(&mut working, &active_clause_ids);

                for (gid, term) in &working.glossary {
                    if !prev_glossary_ids.contains(gid) {
                        ops.push(BatchOp::UpsertGlossaryTerm {
                            ref_id: None,
                            id: Some(term.id.clone()),
                            term_zh: term.term_zh.clone(),
                            term_en: term.term_en.clone(),
                            definition: term.definition.clone(),
                            forbidden_synonyms: term.forbidden_synonyms.clone(),
                        });
                    }
                }
                for rid in created_req_ids {
                    if let Some(req) = working.requirements.get(&rid) {
                        ops.push(BatchOp::UpsertRequirement {
                            ref_id: None,
                            id: Some(req.id.clone()),
                            code: req.code.clone(),
                            category: req.category,
                            priority: req.priority,
                            status: req.status,
                            title: req.title.clone(),
                            description: req.description.clone(),
                            probe_dimension: req.probe_dimension.clone(),
                            gap_note: req.gap_note.clone(),
                            source_clause_ids: req.source_clause_ids.clone(),
                            acceptance_criteria: req.acceptance_criteria.clone(),
                            ooad: req.ooad.clone(),
                            stakeholder: req.stakeholder.clone(),
                        });
                    }
                }
            }

            let summary = if auto_draft {
                format!("导入「{title}」并启发式拆解需求初稿")
            } else {
                format!("导入原文需求「{title}」")
            };
            (ops, summary)
        };

        self.apply_batch(session_id, JournalActor::Human, &summary, ops)
    }

    /// 预览三阶渐进建模脚手架与准备闸门检查结果。
    pub fn preview_scaffold(
        &self,
        session_id: &str,
        selection: ScaffoldSelection,
    ) -> Result<ScaffoldPreview, String> {
        let inner = self.lock_inner()?;
        let session = inner
            .sessions
            .get(session_id)
            .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;
        Ok(preview_three_stage_scaffold(&session.project, &selection))
    }

    /// 执行 `L0 ➔ L1 ➔ L2` 三阶渐进建模脚手架生成，自动排版新建图表并写入事务日志。
    pub fn apply_scaffold(
        &self,
        session_id: &str,
        selection: ScaffoldSelection,
    ) -> Result<SessionSnapshot, String> {
        let mut inner = self.lock_inner()?;
        let session = inner
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

        let mut working = match &session.file_path {
            Some(path) => load_project(path).map_err(|e| e.to_string())?,
            None => session.project.clone(),
        };

        let existing_diag_ids: BTreeSet<String> = working.diagrams.keys().cloned().collect();
        let res = apply_three_stage_scaffold(&mut working, &selection, JournalActor::Agent)
            .map_err(|e| e.to_string())?;

        let new_diag_ids: Vec<String> = working
            .diagrams
            .keys()
            .filter(|id| !existing_diag_ids.contains(*id))
            .cloned()
            .collect();

        for did in &new_diag_ids {
            let _ = auto_layout_diagram(&mut working, did, false);
            if !working.open_diagram_ids.contains(did) {
                working.open_diagram_ids.push(did.clone());
            }
        }
        if let Some(first_new) = new_diag_ids.first() {
            working.active_diagram_id = Some(first_new.clone());
        }

        if let Some(path) = session.file_path.clone() {
            let sha256 = save_project_atomic(&path, &working).map_err(|e| e.to_string())?;
            session.project = working;
            session.last_written_sha256 = sha256.clone();
            session.watched_meta = read_watched_meta(&path, &sha256);
            session.dirty = false;
        } else {
            let sha256 = compute_doc_sha256(&working);
            let _ = res.sha256;
            session.project = working;
            session.last_written_sha256 = sha256;
            session.dirty = true;
        }

        Ok(build_session_snapshot(session, false))
    }

    /// 将项目会话回滚至指定日志（或最近一条事务）执行前快照。
    pub fn rollback_journal(
        &self,
        session_id: &str,
        journal_id: Option<String>,
    ) -> Result<SessionSnapshot, String> {
        let mut inner = self.lock_inner()?;
        let session = inner
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

        if let Some(path) = session.file_path.clone() {
            let restored =
                rollback_journal(&path, journal_id.as_deref()).map_err(|e| e.to_string())?;
            let bytes = fs::read(&path).map_err(|e| format!("读取回滚后文件失败: {e}"))?;
            let sha256 = compute_sha256_hex(&bytes);
            session.project = restored;
            session.last_written_sha256 = sha256.clone();
            session.watched_meta = read_watched_meta(&path, &sha256);
            session.dirty = false;
        } else {
            let mut working = session.project.clone();
            rollback_journal_in_memory(&mut working, journal_id.as_deref())
                .map_err(|e| e.to_string())?;
            let sha256 = compute_doc_sha256(&working);
            session.project = working;
            session.last_written_sha256 = sha256;
            session.dirty = true;
        }

        Ok(build_session_snapshot(session, false))
    }

    /// 导出指定图表为工程矢量 `svg` 或标准 `mermaid` 文本。
    pub fn export_diagram(
        &self,
        session_id: &str,
        diagram_id: &str,
        format: &str,
    ) -> Result<String, String> {
        let inner = self.lock_inner()?;
        let session = inner
            .sessions
            .get(session_id)
            .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

        match format.trim().to_ascii_lowercase().as_str() {
            "svg" => export_svg(&session.project, diagram_id),
            "mermaid" | "mmd" => export_mermaid(&session.project, diagram_id),
            other => Err(format!("不支持的导出格式 `{other}`，仅支持 svg 或 mermaid")),
        }
    }

    /// 将指定会话的语义模型导出为纯净的 Java 21 代码模块目录与 `.java` 文件。
    pub fn export_code(
        &self,
        session_id: &str,
        out_dir: &str,
        options: JavaCodeOptions,
    ) -> Result<JavaExportReport, String> {
        let trimmed = out_dir.trim();
        if trimmed.is_empty() {
            return Err("导出目标目录不能为空".to_string());
        }
        let project = {
            let inner = self.lock_inner()?;
            let session = inner
                .sessions
                .get(session_id)
                .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;
            session.project.clone()
        };
        export_java_modules(&project, Path::new(trimmed), &options).map_err(|e| e.to_string())
    }

    /// 扫描本地 Java 源码目录并与当前会话模型比对，返回结构漂移报告。
    pub fn inspect_code_drift(
        &self,
        session_id: &str,
        src_dir: &str,
        options: JavaCodeOptions,
    ) -> Result<CodeDriftReport, String> {
        let trimmed = src_dir.trim();
        if trimmed.is_empty() {
            return Err("Java 源码目录不能为空".to_string());
        }
        let project = {
            let inner = self.lock_inner()?;
            let session = inner
                .sessions
                .get(session_id)
                .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;
            session.project.clone()
        };
        inspect_java_drift(&project, Path::new(trimmed), &options).map_err(|e| e.to_string())
    }

    /// 将 Java 源码目录中的新增类型、成员与关系反向同步到语义模型并呈现到架构类图。
    pub fn sync_code_to_model(
        &self,
        session_id: &str,
        src_dir: &str,
        options: JavaCodeOptions,
        auto_layout: bool,
    ) -> Result<(SessionSnapshot, JavaSyncResult), String> {
        let trimmed = src_dir.trim();
        if trimmed.is_empty() {
            return Err("Java 源码目录不能为空".to_string());
        }

        let mut inner = self.lock_inner()?;
        let session = inner
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

        let mut working = match &session.file_path {
            Some(path) => load_project(path).map_err(|e| e.to_string())?,
            None => session.project.clone(),
        };

        let result = sync_java_to_model(&mut working, Path::new(trimmed), &options)
            .map_err(|e| e.to_string())?;

        if auto_layout {
            if let Some(ref diag_id) = result.diagram_id {
                auto_layout_diagram(&mut working, diag_id, true)?;
            }
        }

        if let Some(ref diag_id) = result.diagram_id {
            if working.diagrams.contains_key(diag_id) {
                if !working.open_diagram_ids.contains(diag_id) {
                    working.open_diagram_ids.push(diag_id.clone());
                }
                working.active_diagram_id = Some(diag_id.clone());
            }
        }

        let mutated = result.applied_ops_count > 0 || (auto_layout && result.diagram_id.is_some());
        if mutated {
            if let Some(path) = session.file_path.clone() {
                let sha256 = save_project_atomic(&path, &working).map_err(|e| e.to_string())?;
                session.project = working;
                session.last_written_sha256 = sha256.clone();
                session.watched_meta = read_watched_meta(&path, &sha256);
                session.dirty = false;
            } else {
                let sha256 = compute_doc_sha256(&working);
                session.project = working;
                session.last_written_sha256 = sha256;
                session.dirty = true;
            }
        }

        Ok((build_session_snapshot(session, false), result))
    }

    /// 扫描本地 Java + SQL 源码目录，执行四阶金字塔逆向建模并幂等合入当前会话的 `90_code_reality` 空间。
    ///
    /// - 保留当前会话的全部正向需求、设计与图表，绝不新建分裂项目；
    /// - 磁盘会话同步原子落盘并刷新自写指纹；内存会话置 `dirty = true`。
    pub fn reverse_session_codebase(
        &self,
        session_id: &str,
        src_dir: &Path,
        sql_dir: Option<&Path>,
        base_package: Option<String>,
        auto_bridge: bool,
    ) -> Result<(SessionSnapshot, ReverseCodeReport), String> {
        if src_dir.as_os_str().is_empty() {
            return Err("Java 源码根目录不能为空".to_string());
        }
        let cleaned_sql_dir = sql_dir
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf);
        let cleaned_base_package = base_package
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let mut inner = self.lock_inner()?;
        let session = inner
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

        let mut working = match &session.file_path {
            Some(path) => load_project(path).map_err(|e| e.to_string())?,
            None => session.project.clone(),
        };

        let opts = ReverseCodeOptions {
            sql_dir: cleaned_sql_dir,
            base_package: cleaned_base_package,
            project_name: Some(working.name.clone()),
            max_nodes_per_diagram: None,
            auto_bridge,
        };
        let report = reverse_java_sql_into_project(&mut working, src_dir, &opts)
            .map_err(|e| e.to_string())?;

        if let Some(path) = session.file_path.clone() {
            let sha256 = save_project_atomic(&path, &working).map_err(|e| e.to_string())?;
            session.project = working;
            session.last_written_sha256 = sha256.clone();
            session.watched_meta = read_watched_meta(&path, &sha256);
            session.dirty = false;
        } else {
            let sha256 = compute_doc_sha256(&working);
            session.project = working;
            session.last_written_sha256 = sha256;
            session.dirty = true;
        }

        Ok((build_session_snapshot(session, false), report))
    }

    /// 一键纳管逆向代码空间的野生元素至正向设计空间，并写入支持 `rollback_journal` 的事务日志。
    pub fn promote_session_shadow_to_design(
        &self,
        session_id: &str,
        reversed_element_ids: Vec<String>,
        target_package_id: Option<String>,
        create_requirement: bool,
    ) -> Result<SessionSnapshot, String> {
        let cleaned_pkg = target_package_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let mut inner = self.lock_inner()?;
        let session = inner
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| format!("项目会话 `{session_id}` 不存在"))?;

        let mut working = match &session.file_path {
            Some(path) => load_project(path).map_err(|e| e.to_string())?,
            None => session.project.clone(),
        };

        let (promoted_count, _journal_id) = promote_shadow_elements_to_design(
            &mut working,
            &reversed_element_ids,
            cleaned_pkg.as_deref(),
            create_requirement,
        )
        .map_err(|e| e.to_string())?;

        if promoted_count > 0 {
            if let Some(path) = session.file_path.clone() {
                let sha256 = save_project_atomic(&path, &working).map_err(|e| e.to_string())?;
                session.project = working;
                session.last_written_sha256 = sha256.clone();
                session.watched_meta = read_watched_meta(&path, &sha256);
                session.dirty = false;
            } else {
                let sha256 = compute_doc_sha256(&working);
                session.project = working;
                session.last_written_sha256 = sha256;
                session.dirty = true;
            }
        }

        Ok(build_session_snapshot(session, false))
    }

    /// 扫描全部绑定了本地磁盘路径的会话，比对 mtime/len 与 SHA-256 指纹：
    /// 屏蔽本进程自写事件，仅当外部进程确实改写了文件内容时重新加载并返回快照列表。
    pub fn poll_external_changes(&self) -> Vec<SessionSnapshot> {
        let mut inner = match self.inner.lock() {
            Ok(guard) => guard,
            Err(_) => return Vec::new(),
        };

        let mut updates = Vec::new();
        for session in inner.sessions.values_mut() {
            let Some(path) = session.file_path.as_ref() else {
                continue;
            };
            let Ok(meta) = fs::metadata(path) else {
                continue;
            };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            let modified_ms = modified
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let len = meta.len();

            if let Some(prev) = &session.watched_meta {
                if prev.modified_ms == modified_ms && prev.len == len {
                    continue;
                }
            }

            let Ok(bytes) = fs::read(path) else {
                continue;
            };
            let sha256 = compute_sha256_hex(&bytes);

            if sha256 == session.last_written_sha256 {
                // 本进程自写事件：刷新元数据时间戳与长度后静默忽略
                session.watched_meta = Some(WatchedFileMeta {
                    modified_ms,
                    len,
                    sha256,
                });
                continue;
            }

            if let Ok(reloaded) = load_project(path) {
                session.project = reloaded;
                session.last_written_sha256 = sha256.clone();
                session.watched_meta = Some(WatchedFileMeta {
                    modified_ms,
                    len,
                    sha256,
                });
                session.dirty = false;
                updates.push(build_session_snapshot(session, true));
            }
        }

        updates
    }

    fn lock_inner(&self) -> Result<std::sync::MutexGuard<'_, AppStateInner>, String> {
        self.inner
            .lock()
            .map_err(|_| "应用状态互斥锁已被毒化".to_string())
    }
}

fn build_session_summaries(inner: &AppStateInner) -> Vec<SessionSummary> {
    let mut list: Vec<&ProjectSession> = inner.sessions.values().collect();
    list.sort_by_key(|s| s.order);
    list.into_iter()
        .map(|s| SessionSummary {
            session_id: s.session_id.clone(),
            title: s.project.name.clone(),
            logical_name: s.project.logical_name.clone(),
            file_path: s.file_path.as_ref().map(|p| display_path(p)),
            is_demo: s.is_demo,
            dirty: s.dirty,
            element_count: s.project.elements.len(),
            diagram_count: s.project.diagrams.len(),
            last_sha256: s.last_written_sha256.clone(),
        })
        .collect()
}

fn build_session_snapshot(session: &ProjectSession, external_update: bool) -> SessionSnapshot {
    let traceability = compute_traceability(&session.project);
    let gap_report = compute_architecture_gap(&session.project);
    let issues = validate_rules(&session.project);
    SessionSnapshot {
        session_id: session.session_id.clone(),
        file_path: session.file_path.as_ref().map(|p| display_path(p)),
        is_demo: session.is_demo,
        dirty: session.dirty,
        project: session.project.clone(),
        traceability,
        gap_report,
        issues,
        external_update,
    }
}

fn build_workbench_snapshot(inner: &AppStateInner) -> Result<WorkbenchSnapshot, String> {
    let active_session = inner
        .sessions
        .get(&inner.active_session_id)
        .ok_or_else(|| format!("当前激活会话 `{}` 不存在", inner.active_session_id))?;
    Ok(WorkbenchSnapshot {
        sessions: build_session_summaries(inner),
        active_session_id: inner.active_session_id.clone(),
        active: build_session_snapshot(active_session, false),
    })
}

fn allocate_unique_session_id(inner: &mut AppStateInner) -> String {
    loop {
        let candidate = format!("session-{}", inner.next_session_seq);
        inner.next_session_seq += 1;
        if !inner.sessions.contains_key(&candidate) {
            return candidate;
        }
    }
}

fn find_session_by_path(inner: &AppStateInner, norm_path: &Path) -> Option<String> {
    let target = path_compare_key(norm_path);
    inner.sessions.iter().find_map(|(sid, s)| {
        s.file_path
            .as_ref()
            .filter(|p| path_compare_key(p) == target)
            .map(|_| sid.clone())
    })
}

fn path_compare_key(path: &Path) -> String {
    let text = display_path(path);
    if cfg!(windows) {
        text.to_ascii_lowercase()
    } else {
        text
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    PathBuf::from(display_path(&resolved))
}

fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy().to_string();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

/// 探测工作区 `examples/` 目录并返回其中所有顶层或一级子目录下的实战工程 `.json` 路径（按路径有序去重）。
fn discover_example_project_paths() -> Vec<PathBuf> {
    let mut candidate_dirs: Vec<PathBuf> = Vec::new();
    candidate_dirs.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join("examples"),
    );

    if let Ok(cwd) = std::env::current_dir() {
        let mut cursor = Some(cwd.as_path());
        for _ in 0..5 {
            if let Some(dir) = cursor {
                candidate_dirs.push(dir.join("examples"));
                cursor = dir.parent();
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut cursor = exe.parent();
        for _ in 0..6 {
            if let Some(dir) = cursor {
                candidate_dirs.push(dir.join("examples"));
                cursor = dir.parent();
            }
        }
    }

    let mut seen_dirs = BTreeSet::new();
    let mut seen_files = BTreeSet::new();
    let mut out = Vec::new();

    for raw_dir in candidate_dirs {
        if !raw_dir.is_dir() {
            continue;
        }
        let norm_dir = normalize_path(&raw_dir);
        if !seen_dirs.insert(path_compare_key(&norm_dir)) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&norm_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                let norm_file = normalize_path(&path);
                if seen_files.insert(path_compare_key(&norm_file)) {
                    out.push(norm_file);
                }
            } else if path.is_dir() {
                if let Ok(sub_entries) = fs::read_dir(&path) {
                    for sub in sub_entries.flatten() {
                        let sub_path = sub.path();
                        if sub_path.is_file()
                            && sub_path
                                .extension()
                                .and_then(|e| e.to_str())
                                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                        {
                            let norm_file = normalize_path(&sub_path);
                            if seen_files.insert(path_compare_key(&norm_file)) {
                                out.push(norm_file);
                            }
                        }
                    }
                }
            }
        }
    }

    out.sort_by_key(|p| path_compare_key(p));
    out
}

fn read_watched_meta(path: &Path, sha256: &str) -> Option<WatchedFileMeta> {
    let meta = fs::metadata(path).ok()?;
    let modified_ms = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis();
    Some(WatchedFileMeta {
        modified_ms,
        len: meta.len(),
        sha256: sha256.to_string(),
    })
}

fn compute_doc_sha256(doc: &ProjectDocument) -> String {
    serde_json::to_vec_pretty(doc)
        .map(|bytes| compute_sha256_hex(&bytes))
        .unwrap_or_default()
}

fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn current_utc_iso_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}
