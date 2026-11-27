fn main() {
    tauri_build::build();

    // 在 Windows 测试目标中也链接 tauri_build 生成的 Common-Controls v6 清单资源，
    // 防止集成测试加载 comctl32.dll v5.82 时找不到 TaskDialogIndirect 入口点。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if let Ok(out_dir) = std::env::var("OUT_DIR") {
            let out_path = std::path::Path::new(&out_dir);
            for candidate in ["libresource.a", "resource.lib"] {
                let res_path = out_path.join(candidate);
                if res_path.exists() {
                    println!("cargo:rustc-link-arg-tests={}", res_path.display());
                    break;
                }
            }
        }
    }
}
