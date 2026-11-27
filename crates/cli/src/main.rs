//! AstahRust V2 精简命令行入口。
//!
//! 仅保留 5 个核心工程子命令：
//! - `mcp`：启动换行分隔 JSON-RPC 2.0 stdio MCP 服务；
//! - `validate`：校验项目引用不变量、10 类静态规则码与 4 级覆盖率指标；
//! - `layout`：执行分图种确定性自动布局并原子写盘；
//! - `export`：导出矢量 SVG 或标准 Mermaid 文本至标准输出；
//! - `docx`：解析 `.docx` 文档输出结构化章节、Markdown 与条款切片 JSON。

use std::env;
use std::path::Path;
use std::process::ExitCode;

use astahrust_diagram::{auto_layout_diagram, export_mermaid, export_svg};
use astahrust_model::ValidationSeverity;
use astahrust_project::{
    compute_traceability, extract_docx, load_project, save_project_atomic, validate_rules,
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
          astahrust docx <file.docx>"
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
}
