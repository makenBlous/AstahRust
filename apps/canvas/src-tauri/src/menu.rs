//! 中文原生桌面菜单栏定义。
//!
//! 使用 Tauri v2 `tauri::menu` 构建 6 组中文原生菜单（`文件`、`编辑`、`模型`、`视图`、`布局`、`Agent`），
//! 菜单触发时统一通过 `menu-action` 事件通知前端执行对应指令。

use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

/// 构建并安装 AstahRust 中文原生桌面菜单栏。
pub fn build_app_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    // 1. 文件菜单
    let file_menu = SubmenuBuilder::new(app, "文件")
        .item(
            &MenuItemBuilder::with_id("file:new", "新建项目...")
                .accelerator("CmdOrCtrl+N")
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("file:open", "打开项目...")
                .accelerator("CmdOrCtrl+O")
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("file:save_as", "另存为...")
                .accelerator("CmdOrCtrl+Shift+S")
                .build(app)?,
        )
        .separator()
        .item(&MenuItemBuilder::with_id("file:import_docx", "导入 Word 需求文档 (.docx)...").build(app)?)
        .item(&MenuItemBuilder::with_id("file:import_text", "粘贴/导入需求文本...").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file:export_svg", "导出当前图为 SVG...").build(app)?)
        .item(&MenuItemBuilder::with_id("file:export_mermaid", "导出当前图为 Mermaid...").build(app)?)
        .item(&MenuItemBuilder::with_id("file:export_code", "导出代码模块 (Java)...").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("file:close_session", "关闭当前项目会话").build(app)?)
        .item(&PredefinedMenuItem::quit(app, Some("退出 AstahRust"))?)
        .build()?;

    // 2. 编辑菜单
    let edit_menu = SubmenuBuilder::new(app, "编辑")
        .item(
            &MenuItemBuilder::with_id("edit:undo", "回滚最近事务")
                .accelerator("CmdOrCtrl+Z")
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("edit:command_palette", "打开命令面板...")
                .accelerator("CmdOrCtrl+K")
                .build(app)?,
        )
        .item(&MenuItemBuilder::with_id("edit:copy_mermaid", "复制当前图 Mermaid 文本").build(app)?)
        .build()?;

    // 3. 模型菜单
    let model_menu = SubmenuBuilder::new(app, "模型")
        .item(&MenuItemBuilder::with_id("model:requirements", "打开项目需求工作台").build(app)?)
        .item(&MenuItemBuilder::with_id("model:traceability", "打开设计覆盖核对表").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("model:scaffold", "生成建模草图向导 (L0➔L1➔L2)...").build(app)?)
        .item(&MenuItemBuilder::with_id("model:validate", "运行全量模型校验").build(app)?)
        .build()?;

    // 4. 视图菜单
    let view_menu = SubmenuBuilder::new(app, "视图")
        .item(&MenuItemBuilder::with_id("view:toggle_left", "切换左栏模型树").build(app)?)
        .item(&MenuItemBuilder::with_id("view:toggle_right", "切换右栏属性检视").build(app)?)
        .item(&MenuItemBuilder::with_id("view:toggle_bottom", "切换底部校验/日志抽屉").build(app)?)
        .separator()
        .item(
            &MenuItemBuilder::with_id("view:toggle_coverage_lens", "切换需求覆盖透视镜 (Coverage Lens)")
                .build(app)?,
        )
        .item(&MenuItemBuilder::with_id("view:toggle_theme", "切换浅色 / 深色主题").build(app)?)
        .build()?;

    // 5. 布局菜单
    let layout_menu = SubmenuBuilder::new(app, "布局")
        .item(
            &MenuItemBuilder::with_id("layout:auto_preserve", "增量自动布局（保留锁定节点）")
                .accelerator("CmdOrCtrl+L")
                .build(app)?,
        )
        .item(&MenuItemBuilder::with_id("layout:auto_reset", "全图重新自动布局").build(app)?)
        .item(&MenuItemBuilder::with_id("layout:fit_view", "画布适应窗口").build(app)?)
        .build()?;

    // 6. Agent 菜单
    let agent_menu = SubmenuBuilder::new(app, "Agent")
        .item(&MenuItemBuilder::with_id("agent:sync_code", "代码现状审查与反向成图...").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("agent:open_mcp_info", "查看 MCP 协同状态").build(app)?)
        .item(&MenuItemBuilder::with_id("agent:reload_disk", "从磁盘刷新当前项目").build(app)?)
        .build()?;

    MenuBuilder::new(app)
        .items(&[
            &file_menu,
            &edit_menu,
            &model_menu,
            &view_menu,
            &layout_menu,
            &agent_menu,
        ])
        .build()
}
