//! `astahrust_app` —— AstahRust 下一代软件工程建模工作台 Tauri v2 桌面端后端。
//!
//! 整合多项目隔离会话容器 [`AppState`]、中文原生菜单栏、基于 SHA-256 自写屏蔽的文件监听线程
//! 以及全部 17 个面向 React 前端的强类型 `#[tauri::command]` 接口。

pub mod demo;
pub mod menu;
pub mod state;
pub mod watcher;

use astahrust_model::{parse_member_dsl, JournalActor, ParsedMember};
use astahrust_project::{
    BatchOp, CodeDriftReport, JavaCodeOptions, JavaExportReport, ScaffoldPreview,
    ScaffoldSelection,
};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::{
    AppState, CodeSyncSessionResponse, NodeMoveUpdate, ReverseCodeSessionResponse,
    SessionSnapshot, SessionSummary, WorkbenchSnapshot,
};

/// 启动或重置工作台：返回全部已打开会话摘要与当前激活会话完整快照。
#[tauri::command]
fn bootstrap_workbench(state: State<'_, AppState>) -> Result<WorkbenchSnapshot, String> {
    state.bootstrap_workbench()
}

/// 列出当前全部已打开项目会话摘要。
#[tauri::command]
fn list_sessions(state: State<'_, AppState>) -> Result<Vec<SessionSummary>, String> {
    state.list_sessions()
}

/// 切换当前激活项目会话，返回更新后的工作台快照。
#[tauri::command]
fn switch_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<WorkbenchSnapshot, String> {
    state.switch_session(&session_id)
}

/// 打开本地磁盘上的 V2 项目 JSON 文件并激活会话。
#[tauri::command]
fn open_project_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<WorkbenchSnapshot, String> {
    state.open_project_file(&path)
}

/// 在指定路径创建一个全新 V2 空项目并激活会话。
#[tauri::command]
fn create_project_file(
    state: State<'_, AppState>,
    path: String,
    name: String,
    description: Option<String>,
) -> Result<WorkbenchSnapshot, String> {
    state.create_project_file(&path, &name, description.as_deref().unwrap_or(""))
}

/// 将指定会话另存为本地磁盘项目文件并启用外部变更监听。
#[tauri::command]
fn save_session_as(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
) -> Result<WorkbenchSnapshot, String> {
    state.save_session_as(&session_id, &path)
}

/// 关闭指定项目会话并返回更新后的工作台快照。
#[tauri::command]
fn close_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<WorkbenchSnapshot, String> {
    state.close_session(&session_id)
}

/// 在指定会话内原子执行一组强类型批量事务，并返回最新会话快照。
#[tauri::command]
fn apply_session_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    actor: Option<JournalActor>,
    summary: String,
    ops: Vec<BatchOp>,
) -> Result<SessionSnapshot, String> {
    let snapshot = state.apply_batch(
        &session_id,
        actor.unwrap_or(JournalActor::Human),
        &summary,
        ops,
    )?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    Ok(snapshot)
}

/// 批量更新画布节点坐标并自动置 `pinned = true`（支持事务回滚与磁盘持久化）。
#[tauri::command]
fn move_diagram_nodes(
    state: State<'_, AppState>,
    session_id: String,
    diagram_id: String,
    updates: Vec<NodeMoveUpdate>,
) -> Result<SessionSnapshot, String> {
    state.move_nodes(&session_id, &diagram_id, updates)
}

/// 对指定图表执行确定性分图种自动布局。
#[tauri::command]
fn run_session_layout(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    diagram_id: String,
    preserve_pinned: bool,
) -> Result<SessionSnapshot, String> {
    let snapshot = state.run_layout(&session_id, &diagram_id, preserve_pinned)?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    Ok(snapshot)
}

/// 解析 UML 类成员 DSL 字符串（如 `+apportionDiscount(couponAmount: Decimal): Decimal`）。
#[tauri::command]
fn parse_member_dsl_cmd(dsl: String) -> Result<ParsedMember, String> {
    parse_member_dsl(&dsl)
}

/// 导入 `.docx` 文档作为需求原文（可选启发式 1:N 拆解需求与领域词典）。
#[tauri::command]
fn import_docx_file(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    docx_path: String,
    auto_draft: bool,
) -> Result<SessionSnapshot, String> {
    let snapshot = state.import_docx_as_source(&session_id, &docx_path, auto_draft)?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    Ok(snapshot)
}

/// 导入粘贴的纯文本/Markdown 需求作为原文文档（可选启发式 1:N 拆解）。
#[tauri::command]
fn import_plain_requirement_text(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    title: String,
    text: String,
    auto_draft: bool,
) -> Result<SessionSnapshot, String> {
    let snapshot = state.import_plain_text_as_source(&session_id, &title, &text, auto_draft)?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    Ok(snapshot)
}

/// 预览准备闸门状态与 `L0 ➔ L1 ➔ L2` 三阶渐进建模脚手架待生成清单。
#[tauri::command]
fn preview_scaffold(
    state: State<'_, AppState>,
    session_id: String,
    selection: ScaffoldSelection,
) -> Result<ScaffoldPreview, String> {
    state.preview_scaffold(&session_id, selection)
}

/// 执行 `L0 ➔ L1 ➔ L2` 三阶渐进建模脚手架生成并自动排版新建图表。
#[tauri::command]
fn apply_scaffold(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    selection: ScaffoldSelection,
) -> Result<SessionSnapshot, String> {
    let snapshot = state.apply_scaffold(&session_id, selection)?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    Ok(snapshot)
}

/// 回滚指定会话的最近一条（或指定 ID）批量事务日志。
#[tauri::command]
fn rollback_session_journal(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    journal_id: Option<String>,
) -> Result<SessionSnapshot, String> {
    let snapshot = state.rollback_journal(&session_id, journal_id)?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    Ok(snapshot)
}

/// 导出指定图表为工程矢量 `svg` 或标准 `mermaid` 文本。
#[tauri::command]
fn export_session_diagram(
    state: State<'_, AppState>,
    session_id: String,
    diagram_id: String,
    format: String,
) -> Result<String, String> {
    state.export_diagram(&session_id, &diagram_id, &format)
}

/// 导出指定会话模型为纯净 Java 21 代码模块目录与 `.java` 文件清单。
#[tauri::command]
fn export_session_code(
    state: State<'_, AppState>,
    session_id: String,
    out_dir: String,
    options: JavaCodeOptions,
) -> Result<JavaExportReport, String> {
    state.export_code(&session_id, &out_dir, options)
}

/// 扫描本地 Java 源码目录并检查与模型之间的结构偏离。
#[tauri::command]
fn inspect_session_code_drift(
    state: State<'_, AppState>,
    session_id: String,
    src_dir: String,
    options: JavaCodeOptions,
) -> Result<CodeDriftReport, String> {
    state.inspect_code_drift(&session_id, &src_dir, options)
}

/// 将 Java 源码目录中的新增结构反向同步至模型并呈现到架构类图。
#[tauri::command]
fn sync_session_code_to_model(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    src_dir: String,
    options: JavaCodeOptions,
    auto_layout: bool,
) -> Result<CodeSyncSessionResponse, String> {
    let (snapshot, result) =
        state.sync_code_to_model(&session_id, &src_dir, options, auto_layout)?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    Ok(CodeSyncSessionResponse { snapshot, result })
}

/// 扫描本地 Java + SQL 源码目录，将逆向代码空间 (`90_code_reality`) 幂等合入当前激活会话。
#[tauri::command]
fn reverse_session_codebase(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    src_dir: String,
    sql_dir: Option<String>,
    base_package: Option<String>,
    auto_bridge: Option<bool>,
) -> Result<ReverseCodeSessionResponse, String> {
    let trimmed_src = src_dir.trim();
    if trimmed_src.is_empty() {
        return Err("Java 源码根目录不能为空".to_string());
    }
    let sql_path = sql_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(std::path::Path::new);
    let cleaned_base_pkg = base_package
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let (snapshot, report) = state.reverse_session_codebase(
        &session_id,
        std::path::Path::new(trimmed_src),
        sql_path,
        cleaned_base_pkg,
        auto_bridge.unwrap_or(true),
    )?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    if let Ok(sessions) = state.list_sessions() {
        let _ = app.emit("sessions-updated", &sessions);
    }
    Ok(ReverseCodeSessionResponse { snapshot, report })
}

/// 一键纳管逆向代码空间的野生元素至正向设计空间（支持 `rollback_journal` 原子回滚）。
#[tauri::command]
fn promote_session_shadow_to_design(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    reversed_element_ids: Vec<String>,
    target_package_id: Option<String>,
    create_requirement: Option<bool>,
) -> Result<SessionSnapshot, String> {
    let snapshot = state.promote_session_shadow_to_design(
        &session_id,
        reversed_element_ids,
        target_package_id,
        create_requirement.unwrap_or(true),
    )?;
    let _ = app.emit("validation-updated", &snapshot.issues);
    if let Ok(sessions) = state.list_sessions() {
        let _ = app.emit("sessions-updated", &sessions);
    }
    Ok(snapshot)
}

/// Tauri 2 桌面应用主入口。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::with_demos_and_examples())
        .setup(|app| {
            let menu = menu::build_app_menu(app.handle())?;
            app.set_menu(menu)?;

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("AstahRust — 软件工程建模工作台");
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }

            watcher::spawn_project_watcher(app.handle().clone());
            Ok(())
        })
        .on_menu_event(|app, event| {
            let _ = app.emit("menu-action", event.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap_workbench,
            list_sessions,
            switch_session,
            open_project_file,
            create_project_file,
            save_session_as,
            close_session,
            apply_session_batch,
            move_diagram_nodes,
            run_session_layout,
            parse_member_dsl_cmd,
            import_docx_file,
            import_plain_requirement_text,
            preview_scaffold,
            apply_scaffold,
            rollback_session_journal,
            export_session_diagram,
            export_session_code,
            inspect_session_code_drift,
            sync_session_code_to_model,
            reverse_session_codebase,
            promote_session_shadow_to_design
        ])
        .run(tauri::generate_context!())
        .expect("error while running AstahRust desktop application");
}
