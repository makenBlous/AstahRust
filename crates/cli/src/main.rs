//! AstahRust V2 精简命令行入口。
//!
//! 保留 7 个核心工程子命令：
//! - `mcp`：启动换行分隔 JSON-RPC 2.0 stdio MCP 服务；
//! - `validate`：校验项目引用不变量、10 类静态规则码与 4 级覆盖率指标；
//! - `layout`：执行分图种确定性自动布局并原子写盘；
//! - `export`：导出矢量 SVG 或标准 Mermaid 文本至标准输出；
//! - `docx`：解析 `.docx` 文档输出结构化章节、Markdown 与条款切片 JSON；
//! - `export-code`：从项目模型导出纯 Java 源码包目录；
//! - `sync-code`：检测或反向同步 Java 代码变更回项目模型与类图。

use std::env;
use std::path::Path;
use std::process::ExitCode;

use astahrust_diagram::{auto_layout_diagram, export_mermaid, export_svg};
use astahrust_model::ValidationSeverity;
use astahrust_project::{
    compute_traceability, export_java_modules, extract_docx, inspect_java_drift, load_project,
    save_project_atomic, sync_java_to_model, validate_rules, JavaCodeOptions,
};
use serde_json::json;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    run_cli(&args)
}

fn run_cli(args: &[String]) -> ExitCode {
    if args.is_empty() {
        print_usage();
        return ExitCode::from(2);
    }

    let cmd = args[0].as_str();
    if matches!(cmd, "-h" | "--help" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    match cmd {
        "mcp" => {
            if args.len() != 1 {
                eprintln!("用法错误: astahrust mcp 不接受额外参数");
                return ExitCode::from(2);
            }
            match astahrust_mcp::serve_stdio() {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("MCP 服务运行失败: {err}");
                    ExitCode::from(1)
                }
            }
        }
        "validate" => {
            if args.len() != 2 {
                eprintln!("用法: astahrust validate <project.json>");
                return ExitCode::from(2);
            }
            match execute_validate(Path::new(&args[1])) {
                Ok((output, has_error)) => {
                    println!("{output}");
                    if has_error {
                        ExitCode::from(1)
                    } else {
                        ExitCode::SUCCESS
                    }
                }
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::from(1)
                }
            }
        }
        "layout" => match parse_layout_args(&args[1..]) {
            Ok((path, diagram_id, preserve_pinned)) => {
                match execute_layout(Path::new(&path), &diagram_id, preserve_pinned) {
                    Ok(output) => {
                        println!("{output}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("{err}");
                        ExitCode::from(1)
                    }
                }
            }
            Err(msg) => {
                eprintln!("{msg}");
                ExitCode::from(2)
            }
        },
        "export" => match parse_export_args(&args[1..]) {
            Ok((path, diagram_id, format)) => {
                match execute_export(Path::new(&path), &diagram_id, &format) {
                    Ok(content) => {
                        print!("{content}");
                        if !content.ends_with('\n') {
                            println!();
                        }
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("{err}");
                        ExitCode::from(1)
                    }
                }
            }
            Err(msg) => {
                eprintln!("{msg}");
                ExitCode::from(2)
            }
        },
        "docx" => {
            if args.len() != 2 {
                eprintln!("用法: astahrust docx <file.docx>");
                return ExitCode::from(2);
            }
            match execute_docx(Path::new(&args[1])) {
                Ok(output) => {
                    println!("{output}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::from(1)
                }
            }
        }
        "export-code" => match parse_export_code_args(&args[1..]) {
            Ok((path, out_dir, opts)) => {
                match execute_export_code(Path::new(&path), Path::new(&out_dir), &opts) {
                    Ok(output) => {
                        println!("{output}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("{err}");
                        ExitCode::from(1)
                    }
                }
            }
            Err(msg) => {
                eprintln!("{msg}");
                ExitCode::from(2)
            }
        },
        "sync-code" => match parse_sync_code_args(&args[1..]) {
            Ok((path, src_dir, opts, apply)) => {
                match execute_sync_code(Path::new(&path), Path::new(&src_dir), &opts, apply) {
                    Ok(output) => {
                        println!("{output}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("{err}");
                        ExitCode::from(1)
                    }
                }
            }
            Err(msg) => {
                eprintln!("{msg}");
                ExitCode::from(2)
            }
        },
        other => {
            eprintln!("未知子命令 `{other}`");
            print_usage();
            ExitCode::from(2)
        }
    }
}

fn print_usage() {
    eprintln!(
        "AstahRust V2 建模工作台 CLI\n\n\
        用法:\n  \
          astahrust mcp\n  \
          astahrust validate <project.json>\n  \
          astahrust layout <project.json> <diagram_id> [--no-preserve-pinned]\n  \
          astahrust export <project.json> <diagram_id> [--format svg|mermaid]\n  \
          astahrust docx <file.docx>\n  \
          astahrust export-code <project.json> --out <dir> [--base-package <pkg>] [--package <ids>] [--include-er]\n  \
          astahrust sync-code <project.json> --src <dir> [--base-package <pkg>] [--package <ids>] [--target-diagram <id>] [--apply]"
    );
}

fn parse_layout_args(rest: &[String]) -> Result<(String, String, bool), String> {
    if rest.len() < 2 || rest.len() > 3 {
        return Err("用法: astahrust layout <project.json> <diagram_id> [--no-preserve-pinned]".to_string());
    }
    let mut preserve_pinned = true;
    if let Some(flag) = rest.get(2) {
        if flag == "--no-preserve-pinned" {
            preserve_pinned = false;
        } else {
            return Err(format!("未知选项 `{flag}`"));
        }
    }
    Ok((rest[0].clone(), rest[1].clone(), preserve_pinned))
}

fn parse_export_args(rest: &[String]) -> Result<(String, String, String), String> {
    if rest.len() < 2 {
        return Err(
            "用法: astahrust export <project.json> <diagram_id> [--format svg|mermaid]"
                .to_string(),
        );
    }
    let path = rest[0].clone();
    let diagram_id = rest[1].clone();
    let mut format = "svg".to_string();
    let mut idx = 2;
    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if arg == "--format" {
            let Some(val) = rest.get(idx + 1) else {
                return Err("`--format` 缺少格式参数（svg 或 mermaid）".to_string());
            };
            format = val.clone();
            idx += 2;
        } else if let Some(val) = arg.strip_prefix("--format=") {
            format = val.to_string();
            idx += 1;
        } else {
            return Err(format!("未知选项 `{arg}`"));
        }
    }
    if format != "svg" && format != "mermaid" {
        return Err(format!("不支持的导出格式 `{format}`（仅支持 svg 或 mermaid）"));
    }
    Ok((path, diagram_id, format))
}

fn execute_validate(path: &Path) -> Result<(String, bool), String> {
    let doc = load_project(path).map_err(|e| e.to_string())?;
    let issues = validate_rules(&doc);
    let report = compute_traceability(&doc);
    let error_count = issues
        .iter()
        .filter(|i| i.severity == ValidationSeverity::Error)
        .count();
    let warning_count = issues
        .iter()
        .filter(|i| i.severity == ValidationSeverity::Warning)
        .count();
    let info_count = issues
        .iter()
        .filter(|i| i.severity == ValidationSeverity::Info)
        .count();
    let payload = json!({
        "issue_count": issues.len(),
        "error_count": error_count,
        "warning_count": warning_count,
        "info_count": info_count,
        "issues": issues,
        "metrics": report.metrics,
    });
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    Ok((text, error_count > 0))
}

fn execute_layout(
    path: &Path,
    diagram_id: &str,
    preserve_pinned: bool,
) -> Result<String, String> {
    let mut doc = load_project(path).map_err(|e| e.to_string())?;
    auto_layout_diagram(&mut doc, diagram_id, preserve_pinned)?;
    let sha256 = save_project_atomic(path, &doc).map_err(|e| e.to_string())?;
    let node_count = doc.diagrams.get(diagram_id).map_or(0, |d| d.nodes.len());
    let payload = json!({
        "diagram_id": diagram_id,
        "preserve_pinned": preserve_pinned,
        "node_count": node_count,
        "sha256": sha256,
    });
    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

fn execute_export(path: &Path, diagram_id: &str, format: &str) -> Result<String, String> {
    let doc = load_project(path).map_err(|e| e.to_string())?;
    match format {
        "svg" => export_svg(&doc, diagram_id),
        "mermaid" => export_mermaid(&doc, diagram_id),
        other => Err(format!("不支持的导出格式 `{other}`")),
    }
}

fn execute_docx(path: &Path) -> Result<String, String> {
    let docx = extract_docx(path).map_err(|e| e.to_string())?;
    let sections: Vec<_> = docx
        .sections
        .into_iter()
        .map(|s| {
            json!({
                "heading": s.heading,
                "level": s.level,
                "body": s.body,
            })
        })
        .collect();
    let payload = json!({
        "markdown": docx.markdown,
        "sections": sections,
        "clauses": docx.clauses,
    });
    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

fn push_package_ids(val: &str, out: &mut Vec<String>) -> Result<(), String> {
    let mut count = 0usize;
    for part in val.split(',') {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            if !out.iter().any(|existing| existing == trimmed) {
                out.push(trimmed.to_string());
            }
            count += 1;
        }
    }
    if count == 0 {
        return Err("`--package` 至少需要提供一个非空包 ID".to_string());
    }
    Ok(())
}

fn parse_export_code_args(rest: &[String]) -> Result<(String, String, JavaCodeOptions), String> {
    if rest.is_empty() {
        return Err(
            "用法: astahrust export-code <project.json> --out <dir> [--base-package <pkg>] [--package <ids>] [--include-er]"
                .to_string(),
        );
    }
    let path = rest[0].clone();
    let mut out_dir: Option<String> = None;
    let mut base_package: Option<String> = None;
    let mut package_ids: Vec<String> = Vec::new();
    let mut include_er_entities = false;
    let mut idx = 1;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if arg == "--out" {
            let Some(val) = rest.get(idx + 1) else {
                return Err("`--out` 缺少输出目录参数".to_string());
            };
            out_dir = Some(val.clone());
            idx += 2;
        } else if let Some(val) = arg.strip_prefix("--out=") {
            out_dir = Some(val.to_string());
            idx += 1;
        } else if arg == "--base-package" {
            let Some(val) = rest.get(idx + 1) else {
                return Err("`--base-package` 缺少包名参数".to_string());
            };
            base_package = Some(val.clone());
            idx += 2;
        } else if let Some(val) = arg.strip_prefix("--base-package=") {
            base_package = Some(val.to_string());
            idx += 1;
        } else if arg == "--package" || arg == "--package-id" {
            let Some(val) = rest.get(idx + 1) else {
                return Err("`--package` 缺少包 ID 参数".to_string());
            };
            push_package_ids(val, &mut package_ids)?;
            idx += 2;
        } else if let Some(val) = arg
            .strip_prefix("--package=")
            .or_else(|| arg.strip_prefix("--package-id="))
        {
            push_package_ids(val, &mut package_ids)?;
            idx += 1;
        } else if arg == "--include-er" {
            include_er_entities = true;
            idx += 1;
        } else {
            return Err(format!("未知选项 `{arg}`"));
        }
    }

    let Some(out) = out_dir.filter(|s| !s.trim().is_empty()) else {
        return Err("缺少必需选项 `--out <dir>`".to_string());
    };
    let opts = JavaCodeOptions {
        base_package: base_package.filter(|s| !s.trim().is_empty()),
        package_ids,
        include_er_entities,
        target_diagram_id: None,
    };
    Ok((path, out, opts))
}

fn parse_sync_code_args(rest: &[String]) -> Result<(String, String, JavaCodeOptions, bool), String> {
    if rest.is_empty() {
        return Err(
            "用法: astahrust sync-code <project.json> --src <dir> [--base-package <pkg>] [--package <ids>] [--target-diagram <id>] [--apply]"
                .to_string(),
        );
    }
    let path = rest[0].clone();
    let mut src_dir: Option<String> = None;
    let mut base_package: Option<String> = None;
    let mut package_ids: Vec<String> = Vec::new();
    let mut target_diagram_id: Option<String> = None;
    let mut apply = false;
    let mut idx = 1;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if arg == "--src" {
            let Some(val) = rest.get(idx + 1) else {
                return Err("`--src` 缺少源码目录参数".to_string());
            };
            src_dir = Some(val.clone());
            idx += 2;
        } else if let Some(val) = arg.strip_prefix("--src=") {
            src_dir = Some(val.to_string());
            idx += 1;
        } else if arg == "--base-package" {
            let Some(val) = rest.get(idx + 1) else {
                return Err("`--base-package` 缺少包名参数".to_string());
            };
            base_package = Some(val.clone());
            idx += 2;
        } else if let Some(val) = arg.strip_prefix("--base-package=") {
            base_package = Some(val.to_string());
            idx += 1;
        } else if arg == "--package" || arg == "--package-id" {
            let Some(val) = rest.get(idx + 1) else {
                return Err("`--package` 缺少包 ID 参数".to_string());
            };
            push_package_ids(val, &mut package_ids)?;
            idx += 2;
        } else if let Some(val) = arg
            .strip_prefix("--package=")
            .or_else(|| arg.strip_prefix("--package-id="))
        {
            push_package_ids(val, &mut package_ids)?;
            idx += 1;
        } else if arg == "--target-diagram" {
            let Some(val) = rest.get(idx + 1) else {
                return Err("`--target-diagram` 缺少图表 ID 参数".to_string());
            };
            target_diagram_id = Some(val.clone());
            idx += 2;
        } else if let Some(val) = arg.strip_prefix("--target-diagram=") {
            target_diagram_id = Some(val.to_string());
            idx += 1;
        } else if arg == "--apply" {
            apply = true;
            idx += 1;
        } else {
            return Err(format!("未知选项 `{arg}`"));
        }
    }

    let Some(src) = src_dir.filter(|s| !s.trim().is_empty()) else {
        return Err("缺少必需选项 `--src <dir>`".to_string());
    };
    let opts = JavaCodeOptions {
        base_package: base_package.filter(|s| !s.trim().is_empty()),
        package_ids,
        include_er_entities: false,
        target_diagram_id: target_diagram_id.filter(|s| !s.trim().is_empty()),
    };
    Ok((path, src, opts, apply))
}

fn execute_export_code(
    path: &Path,
    out_dir: &Path,
    opts: &JavaCodeOptions,
) -> Result<String, String> {
    let doc = load_project(path).map_err(|e| e.to_string())?;
    let report = export_java_modules(&doc, out_dir, opts).map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&report).map_err(|e| e.to_string())
}

fn execute_sync_code(
    path: &Path,
    src_dir: &Path,
    opts: &JavaCodeOptions,
    apply: bool,
) -> Result<String, String> {
    if !apply {
        let doc = load_project(path).map_err(|e| e.to_string())?;
        let report = inspect_java_drift(&doc, src_dir, opts).map_err(|e| e.to_string())?;
        return serde_json::to_string_pretty(&report).map_err(|e| e.to_string());
    }

    let mut doc = load_project(path).map_err(|e| e.to_string())?;
    let result = sync_java_to_model(&mut doc, src_dir, opts).map_err(|e| e.to_string())?;
    if let Some(ref diag_id) = result.diagram_id {
        auto_layout_diagram(&mut doc, diag_id, true)?;
    }
    let sha256 = save_project_atomic(path, &doc).map_err(|e| e.to_string())?;
    let issues = validate_rules(&doc);
    let payload = json!({
        "drift": result.drift,
        "applied_ops_count": result.applied_ops_count,
        "diagram_id": result.diagram_id,
        "journal_id": result.journal_id,
        "issues": issues,
        "sha256": sha256,
    });
    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use astahrust_model::{DiagramKind, DiagramLevel, JournalActor, SemanticKind};
    use astahrust_project::{apply_batch, create_project, BatchOp};
    use serde_json::Value;

    #[test]
    fn cli_parses_layout_and_export_flags() {
        let (p, d, preserve) =
            parse_layout_args(&["a.json".into(), "diag-1".into()]).unwrap();
        assert_eq!(p, "a.json");
        assert_eq!(d, "diag-1");
        assert!(preserve);

        let (_, _, preserve) = parse_layout_args(&[
            "a.json".into(),
            "diag-1".into(),
            "--no-preserve-pinned".into(),
        ])
        .unwrap();
        assert!(!preserve);
        assert!(parse_layout_args(&["a.json".into()]).is_err());

        let (_, _, fmt) = parse_export_args(&["a.json".into(), "diag-1".into()]).unwrap();
        assert_eq!(fmt, "svg");
        let (_, _, fmt) = parse_export_args(&[
            "a.json".into(),
            "diag-1".into(),
            "--format".into(),
            "mermaid".into(),
        ])
        .unwrap();
        assert_eq!(fmt, "mermaid");
        let (_, _, fmt) =
            parse_export_args(&["a.json".into(), "diag-1".into(), "--format=svg".into()]).unwrap();
        assert_eq!(fmt, "svg");
        assert!(parse_export_args(&[
            "a.json".into(),
            "diag-1".into(),
            "--format".into(),
            "png".into()
        ])
        .is_err());
    }

    #[test]
    fn cli_validate_layout_export_work_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("demo.json");
        create_project(&proj, "Demo", "desc").unwrap();

        let res = apply_batch(
            &proj,
            JournalActor::Agent,
            "seed class diagram",
            vec![
                BatchOp::UpsertElement {
                    ref_id: Some("$c1".into()),
                    id: None,
                    kind: SemanticKind::Class,
                    name: "Account".into(),
                    logical_name: None,
                    package_id: None,
                    code: None,
                    stereotypes: Vec::new(),
                    description: String::new(),
                    attributes: Vec::new(),
                    operations: Vec::new(),
                    columns: Vec::new(),
                    enum_literals: Vec::new(),
                    state_behaviors: None,
                    requirement_ids: Vec::new(),
                    agent_added: true,
                },
                BatchOp::CreateDiagram {
                    ref_id: Some("$d1".into()),
                    id: None,
                    kind: DiagramKind::Class,
                    name: "Domain".into(),
                    logical_name: None,
                    level: DiagramLevel::L1,
                    owner_package_id: None,
                    owner_element_id: None,
                    parent_diagram_id: None,
                    agent_added: true,
                },
                BatchOp::AddNodePresentation {
                    ref_id: None,
                    id: None,
                    diagram_id: "$d1".into(),
                    element_id: Some("$c1".into()),
                    custom_title: None,
                    custom_guard: None,
                    custom_else: None,
                    node_type: "class".into(),
                    x: 10.0,
                    y: 20.0,
                    w: None,
                    h: None,
                    pinned: false,
                    parent_node_id: None,
                    view: None,
                },
            ],
        )
        .unwrap();
        let diag_id = &res.created_ids["$d1"];

        let (val_json, has_err) = execute_validate(&proj).unwrap();
        assert!(!has_err);
        let parsed: Value = serde_json::from_str(&val_json).unwrap();
        assert!(parsed["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == "DES-ORPHAN-01"));

        let layout_json = execute_layout(&proj, diag_id, true).unwrap();
        let layout_val: Value = serde_json::from_str(&layout_json).unwrap();
        assert_eq!(layout_val["node_count"], 1);

        let svg = execute_export(&proj, diag_id, "svg").unwrap();
        assert!(svg.contains("<svg"));
        let mermaid = execute_export(&proj, diag_id, "mermaid").unwrap();
        assert!(mermaid.contains("class Account"));
    }

    #[test]
    fn cli_parses_export_code_and_sync_code_flags() {
        let (p, out, opts) = parse_export_code_args(&[
            "a.json".into(),
            "--out".into(),
            "out_java".into(),
            "--base-package".into(),
            "com.demo".into(),
            "--include-er".into(),
        ])
        .unwrap();
        assert_eq!(p, "a.json");
        assert_eq!(out, "out_java");
        assert_eq!(opts.base_package.as_deref(), Some("com.demo"));
        assert!(opts.include_er_entities);

        let (_, out2, opts2) = parse_export_code_args(&[
            "a.json".into(),
            "--out=out2".into(),
            "--base-package=org.example".into(),
        ])
        .unwrap();
        assert_eq!(out2, "out2");
        assert_eq!(opts2.base_package.as_deref(), Some("org.example"));
        assert!(!opts2.include_er_entities);
        assert!(parse_export_code_args(&["a.json".into()]).is_err());

        let (sp, src, sopts, apply) = parse_sync_code_args(&[
            "a.json".into(),
            "--src".into(),
            "src_java".into(),
            "--base-package=com.demo".into(),
            "--target-diagram".into(),
            "diag-1".into(),
        ])
        .unwrap();
        assert_eq!(sp, "a.json");
        assert_eq!(src, "src_java");
        assert_eq!(sopts.base_package.as_deref(), Some("com.demo"));
        assert_eq!(sopts.target_diagram_id.as_deref(), Some("diag-1"));
        assert!(!apply);

        let (_, _, _, apply_true) = parse_sync_code_args(&[
            "a.json".into(),
            "--src=src_java".into(),
            "--apply".into(),
        ])
        .unwrap();
        assert!(apply_true);
        assert!(parse_sync_code_args(&["a.json".into()]).is_err());
    }

    #[test]
    fn cli_export_code_and_sync_code_work_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("demo.json");
        create_project(&proj, "CodeSyncDemo", "CLI 代码同步测试").unwrap();

        let res = apply_batch(
            &proj,
            JournalActor::Agent,
            "初始化类与类图",
            vec![
                BatchOp::UpsertPackage {
                    ref_id: Some("$pkg".into()),
                    id: None,
                    name: "domain".into(),
                    logical_name: None,
                    parent_id: None,
                },
                BatchOp::UpsertElement {
                    ref_id: Some("$c1".into()),
                    id: None,
                    kind: SemanticKind::Class,
                    name: "Account".into(),
                    logical_name: None,
                    package_id: Some("$pkg".into()),
                    code: None,
                    stereotypes: Vec::new(),
                    description: String::new(),
                    attributes: Vec::new(),
                    operations: Vec::new(),
                    columns: Vec::new(),
                    enum_literals: Vec::new(),
                    state_behaviors: None,
                    requirement_ids: Vec::new(),
                    agent_added: false,
                },
                BatchOp::CreateDiagram {
                    ref_id: Some("$d1".into()),
                    id: None,
                    kind: DiagramKind::Class,
                    name: "Domain".into(),
                    logical_name: None,
                    level: DiagramLevel::L1,
                    owner_package_id: Some("$pkg".into()),
                    owner_element_id: None,
                    parent_diagram_id: None,
                    agent_added: false,
                },
                BatchOp::AddNodePresentation {
                    ref_id: None,
                    id: None,
                    diagram_id: "$d1".into(),
                    element_id: Some("$c1".into()),
                    custom_title: None,
                    custom_guard: None,
                    custom_else: None,
                    node_type: "class".into(),
                    x: 10.0,
                    y: 20.0,
                    w: None,
                    h: None,
                    pinned: false,
                    parent_node_id: None,
                    view: None,
                },
            ],
        )
        .unwrap();
        let diag_id = res.created_ids["$d1"].clone();

        let out_dir = dir.path().join("java_out");
        let export_opts = JavaCodeOptions {
            base_package: Some("com.cli".into()),
            package_ids: Vec::new(),
            include_er_entities: false,
            target_diagram_id: None,
        };
        let export_json = execute_export_code(&proj, &out_dir, &export_opts).unwrap();
        let export_val: Value = serde_json::from_str(&export_json).unwrap();
        assert_eq!(export_val["files"].as_array().unwrap().len(), 1);

        // 新增异常类制造漂移
        let domain_dir = out_dir.join("com/cli/domain");
        std::fs::write(
            domain_dir.join("AccountLockedException.java"),
            "package com.cli.domain;\npublic class AccountLockedException extends RuntimeException {\n    private String reason;\n}\n",
        )
        .unwrap();

        let sync_opts = JavaCodeOptions {
            base_package: Some("com.cli".into()),
            package_ids: Vec::new(),
            include_er_entities: false,
            target_diagram_id: Some(diag_id.clone()),
        };
        // 只读检查模式
        let check_json = execute_sync_code(&proj, &out_dir, &sync_opts, false).unwrap();
        let check_val: Value = serde_json::from_str(&check_json).unwrap();
        assert_eq!(check_val["in_sync"], false);
        assert!(check_val["added_in_code"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["target"] == "com.cli.domain.AccountLockedException"));

        // 写回模式
        let apply_json = execute_sync_code(&proj, &out_dir, &sync_opts, true).unwrap();
        let apply_val: Value = serde_json::from_str(&apply_json).unwrap();
        assert!(apply_val["applied_ops_count"].as_u64().unwrap() > 0);
        assert_eq!(apply_val["diagram_id"], diag_id);
        let reloaded = load_project(&proj).unwrap();
        assert!(reloaded
            .elements
            .values()
            .any(|e| e.name == "AccountLockedException" && e.agent_added));
    }

    #[test]
    fn cli_sync_code_supports_package_filter() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("pkg_filter.json");
        create_project(&proj, "PkgFilter", "").unwrap();

        let res = apply_batch(
            &proj,
            JournalActor::Agent,
            "准备双包类模型",
            vec![
                BatchOp::UpsertPackage {
                    ref_id: Some("$p1".into()),
                    id: None,
                    name: "domain".into(),
                    logical_name: Some("领域模型".into()),
                    parent_id: None,
                },
                BatchOp::UpsertPackage {
                    ref_id: Some("$p2".into()),
                    id: None,
                    name: "system".into(),
                    logical_name: Some("系统架构".into()),
                    parent_id: None,
                },
                BatchOp::UpsertElement {
                    ref_id: Some("$c1".into()),
                    id: None,
                    kind: SemanticKind::Class,
                    name: "CareSubject".into(),
                    logical_name: Some("受照护人".into()),
                    package_id: Some("$p1".into()),
                    code: None,
                    stereotypes: Vec::new(),
                    description: String::new(),
                    attributes: Vec::new(),
                    operations: Vec::new(),
                    columns: Vec::new(),
                    enum_literals: Vec::new(),
                    state_behaviors: None,
                    requirement_ids: Vec::new(),
                    agent_added: false,
                },
                BatchOp::UpsertElement {
                    ref_id: Some("$c2".into()),
                    id: None,
                    kind: SemanticKind::Component,
                    name: "CloudGateway".into(),
                    logical_name: Some("云端网关".into()),
                    package_id: Some("$p2".into()),
                    code: None,
                    stereotypes: Vec::new(),
                    description: String::new(),
                    attributes: Vec::new(),
                    operations: Vec::new(),
                    columns: Vec::new(),
                    enum_literals: Vec::new(),
                    state_behaviors: None,
                    requirement_ids: Vec::new(),
                    agent_added: false,
                },
            ],
        )
        .unwrap();
        let p1 = res.created_ids["$p1"].clone();

        let args = vec![
            proj.to_string_lossy().into_owned(),
            "--src".into(),
            dir.path().join("java_out").to_string_lossy().into_owned(),
            "--base-package".into(),
            "com.pkgtest".into(),
            "--package".into(),
            format!("{p1}, pkg-extra"),
            "--package=pkg-extra".into(),
        ];
        let (_p, out_str, export_opts) = parse_export_code_args(&[
            proj.to_string_lossy().into_owned(),
            "--out".into(),
            dir.path().join("java_out").to_string_lossy().into_owned(),
            "--base-package=com.pkgtest".into(),
            format!("--package={p1}"),
        ])
        .unwrap();
        assert_eq!(export_opts.package_ids, vec![p1.clone()]);
        execute_export_code(&proj, Path::new(&out_str), &export_opts).unwrap();

        let (_p2, src_str, sync_opts, apply) = parse_sync_code_args(&args).unwrap();
        assert!(!apply);
        assert_eq!(sync_opts.package_ids, vec![p1.clone(), "pkg-extra".to_string()]);
        let report_json = execute_sync_code(&proj, Path::new(&src_str), &sync_opts, false).unwrap();
        let report: Value = serde_json::from_str(&report_json).unwrap();
        assert_eq!(report["in_sync"], true);
        assert_eq!(report["missing_in_code"].as_array().unwrap().len(), 0);
    }
}
