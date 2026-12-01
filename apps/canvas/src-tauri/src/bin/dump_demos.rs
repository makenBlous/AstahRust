//! 输出全部内置演示项目（`build_demo_projects()`）JSON 的轻量辅助工具，供 Vite 浏览器预览模式复用。

fn main() {
    let demos = astahrust_app::demo::build_demo_projects();
    println!(
        "{}",
        serde_json::to_string(&demos).expect("序列化内置演示项目失败")
    );
}
