//! 本地项目文件外部变更监听器。
//!
//! 基于标准库后台线程每 `350ms` 轮询一次 [`AppState::poll_external_changes`]：
//! 结合文件修改时间、字节长度与内容 SHA-256 指纹屏蔽本进程自写操作；
//! 当外部进程（如 MCP 服务端）原子改写已打开项目文件时，立即向前端推送
//! `project-updated` 与 `validation-updated` 事件，实现无感零轮询刷新。

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// 轮询间隔（毫秒）。
const WATCH_INTERVAL: Duration = Duration::from_millis(350);

/// 启动后台项目文件监听线程。
pub fn spawn_project_watcher(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("astahrust-project-watcher".to_string())
        .spawn(move || loop {
            std::thread::sleep(WATCH_INTERVAL);
            let snapshots = {
                let state = app.state::<AppState>();
                state.poll_external_changes()
            };
            for snapshot in snapshots {
                let _ = app.emit("validation-updated", &snapshot.issues);
                let _ = app.emit("project-updated", &snapshot);
            }
        });
}
