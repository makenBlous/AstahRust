//! AstahRust V2 换行分隔 JSON-RPC 2.0 MCP 服务（协议版本 `2024-11-05`）。
//!
//! 本 crate 仅暴露 10 个 V2 批量事务、需求追溯与纯代码正反向工程 MCP 工具：
//! `extract_docx`、`create_project`、`query_project`、`apply_batch`、
//! `auto_layout`、`validate_project`、`rollback_journal`、`export_diagram`、
//! `export_code`、`sync_code`。
//!
//! 通信约束：
//! - `stdin` 每行读取一条独立 JSON-RPC 2.0 请求，`stdout` 每行输出一条响应；
//! - 空行自动忽略；无 `id` 的通知（如 `notifications/initialized`）不返回响应。

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use astahrust_diagram::{auto_layout_diagram, export_mermaid, export_svg};
use astahrust_model::{
    DiagramKind, JournalActor, ProjectDocument, RelationKind, RequirementCategory,
    RequirementStatus, SemanticKind, ValidationSeverity, Visibility,
};
use astahrust_project::{
    apply_batch, compute_traceability, create_project, export_java_modules,
    extract_docx_with_prefix, inspect_java_drift, load_project, rollback_journal,
    save_project_atomic, sync_java_to_model, validate_rules, BatchOp, JavaCodeOptions,
    ProjectError,
};
use serde_json::{json, Value};

const PROTOCOL_VERSION: &str = "2024-11-05";
const SERVER_NAME: &str = "astahrust";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 启动标准输入/输出（stdio）换行分隔 JSON-RPC 2.0 MCP 服务循环。
pub fn serve_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let mut stdout = io::stdout().lock();
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(response) = dispatch_line(trimmed) {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
}

/// 解析并分派单行 JSON-RPC 2.0 请求；对于通知类消息返回 `None`。
pub fn dispatch_line(line: &str) -> Option<String> {
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(_) => return Some(error_response(&Value::Null, -32700, "Parse error")),
    };
    if !request.is_object() {
        return Some(error_response(&Value::Null, -32600, "Invalid Request"));
    }
    if let Some(version) = request.get("jsonrpc") {
        if version != "2.0" {
            return Some(error_response(
                request.get("id").unwrap_or(&Value::Null),
                -32600,
                "Invalid Request",
            ));
        }
    }

    let id = request.get("id").cloned();
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return Some(error_response(
            id.as_ref().unwrap_or(&Value::Null),
            -32600,
            "Invalid Request",
        ));
    };
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));

    match method {
        "initialize" => Some(ok_response(
            id.as_ref().unwrap_or(&Value::Null),
            initialize_result(),
        )),
        "notifications/initialized" | "initialized" => None,
        other if other.starts_with("notifications/") => None,
        "ping" => id.map(|id| ok_response(&id, json!({}))),
        "tools/list" => id.map(|id| ok_response(&id, json!({ "tools": tool_specs() }))),
        "tools/call" => id.map(|id| ok_response(&id, call_tool_result(&params))),
        _ => id.map(|id| error_response(&id, -32601, "Method not found")),
    }
}

/// 直接按工具名称与 JSON 参数调用对应的 V2 MCP 工具。
///
/// 该函数同时被 `tools/call` 处理器和集成测试直接复用。
pub fn call_tool(name: &str, arguments: &Value) -> Result<Value, String> {
    let empty = json!({});
    let args = if arguments.is_null() { &empty } else { arguments };
    if !args.is_object() {
        return Err("工具参数必须为 JSON 对象".to_string());
    }

    match name {
        "extract_docx" => handle_extract_docx(args),
        "create_project" => handle_create_project(args),
        "query_project" => handle_query_project(args),
        "apply_batch" => handle_apply_batch(args),
        "auto_layout" => handle_auto_layout(args),
        "validate_project" => handle_validate_project(args),
        "rollback_journal" => handle_rollback_journal(args),
        "export_diagram" => handle_export_diagram(args),
        "export_code" => handle_export_code(args),
        "sync_code" => handle_sync_code(args),
        other => Err(format!("未知工具 `{other}`")),
    }
}

fn handle_extract_docx(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let mode = optional_nonempty_string_arg(args, "mode")?;
    let section_query = optional_nonempty_string_arg(args, "section_query")?;
    let offset = optional_usize_arg(args, "offset")?.unwrap_or(0);
    let limit = optional_usize_arg(args, "limit")?;
    let code_prefix = optional_nonempty_string_arg(args, "code_prefix")?;

    let docx = extract_docx_with_prefix(&path, code_prefix.as_deref().unwrap_or("SRC"))
        .map_err(project_err)?;
    let total_clauses = docx.clauses.len();
    let active_clauses = docx.clauses.iter().filter(|c| !c.ignored).count();

    match mode.as_deref().unwrap_or("full") {
        "toc" => {
            let mut section_stats: Vec<Value> = Vec::new();
            let mut cursor = 0usize;
            for (sec_idx, sec) in docx.sections.iter().enumerate() {
                let start_pos = docx.clauses[cursor..]
                    .iter()
                    .position(|c| !c.ignored && c.section.ends_with(&sec.heading))
                    .map(|p| cursor + p);
                let next_heading = docx.sections.get(sec_idx + 1).map(|s| s.heading.as_str());
                let (cnt, start_code, end_code) = if let Some(sp) = start_pos {
                    let ep = next_heading
                        .and_then(|nh| {
                            docx.clauses[sp + 1..]
                                .iter()
                                .position(|c| {
                                    !c.ignored
                                        && matches!(c.kind, astahrust_model::ClauseKind::Heading)
                                        && c.text == nh
                                })
                                .map(|p| sp + 1 + p)
                        })
                        .unwrap_or(docx.clauses.len());
                    cursor = ep;
                    let active_slice: Vec<_> = docx.clauses[sp..ep]
                        .iter()
                        .filter(|c| !c.ignored)
                        .collect();
                    (
                        active_slice.len(),
                        active_slice.first().map(|c| c.code.clone()),
                        active_slice.last().map(|c| c.code.clone()),
                    )
                } else {
                    (0, None, None)
                };
                section_stats.push(json!({
                    "heading": sec.heading,
                    "level": sec.level,
                    "clause_count": cnt,
                    "start_code": start_code,
                    "end_code": end_code,
                }));
            }
            Ok(json!({
                "mode": "toc",
                "format": docx.format,
                "total_clauses": total_clauses,
                "active_clauses": active_clauses,
                "ignored_clauses": total_clauses.saturating_sub(active_clauses),
                "section_count": docx.sections.len(),
                "sections": section_stats,
            }))
        }
        "section" => {
            let q_lower = section_query.as_deref().unwrap_or("").to_ascii_lowercase();
            let filtered: Vec<_> = docx
                .clauses
                .into_iter()
                .filter(|c| !c.ignored)
                .filter(|c| {
                    q_lower.is_empty()
                        || c.section.to_ascii_lowercase().contains(&q_lower)
                        || c.text.to_ascii_lowercase().contains(&q_lower)
                })
                .collect();
            let matched_total = filtered.len();
            let page_limit = limit.unwrap_or(120);
            let page: Vec<_> = filtered
                .into_iter()
                .skip(offset)
                .take(page_limit)
                .collect();
            let sections: Vec<Value> = docx
                .sections
                .into_iter()
                .filter(|sec| q_lower.is_empty() || sec.heading.to_ascii_lowercase().contains(&q_lower))
                .map(|sec| {
                    json!({
                        "heading": sec.heading,
                        "level": sec.level,
                    })
                })
                .collect();
            Ok(json!({
                "mode": "section",
                "format": docx.format,
                "matched_total": matched_total,
                "offset": offset,
                "returned": page.len(),
                "sections": sections,
                "clauses": page,
            }))
        }
        "full" => {
            let sections: Vec<Value> = docx
                .sections
                .into_iter()
                .map(|sec| {
                    json!({
                        "heading": sec.heading,
                        "level": sec.level,
                        "body": sec.body,
                    })
                })
                .collect();
            let clauses = if offset > 0 || limit.is_some() {
                let page_limit = limit.unwrap_or(total_clauses);
                let slice: Vec<_> = docx
                    .clauses
                    .into_iter()
                    .skip(offset)
                    .take(page_limit)
                    .collect();
                serde_json::to_value(slice).map_err(|e| e.to_string())?
            } else {
                serde_json::to_value(&docx.clauses).map_err(|e| e.to_string())?
            };
            Ok(json!({
                "format": docx.format,
                "total_clauses": total_clauses,
                "active_clauses": active_clauses,
                "markdown": docx.markdown,
                "sections": sections,
                "clauses": clauses,
            }))
        }
        other => Err(format!("不支持的 extract_docx mode `{other}`（可选 full/toc/section）")),
    }
}

fn handle_create_project(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let name = required_string_arg(args, "name")?;
    let description = optional_string_arg(args, "description")?.unwrap_or_default();
    let doc = create_project(&path, &name, &description).map_err(project_err)?;
    Ok(json!({
        "path": path_text(args),
        "id": doc.id,
        "name": doc.name,
        "description": doc.description,
        "schema_version": doc.schema_version,
    }))
}

fn handle_query_project(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let scope = required_string_arg(args, "scope")?;
    let diagram_id = optional_string_arg(args, "diagram_id")?;
    let kind = optional_string_arg(args, "kind")?;
    let element_id = optional_string_arg(args, "element_id")?;
    let requirement_id = optional_string_arg(args, "requirement_id")?;
    let query = optional_nonempty_string_arg(args, "query")?;
    let offset = optional_usize_arg(args, "offset")?.unwrap_or(0);
    let limit = optional_usize_arg(args, "limit")?;

    let doc = load_project(&path).map_err(project_err)?;
    query_project_doc(
        &doc,
        &scope,
        diagram_id.as_deref(),
        kind.as_deref(),
        element_id.as_deref(),
        requirement_id.as_deref(),
        query.as_deref(),
        offset,
        limit,
    )
}

#[allow(clippy::too_many_arguments)]
fn query_project_doc(
    doc: &ProjectDocument,
    scope: &str,
    diagram_id: Option<&str>,
    kind: Option<&str>,
    element_id: Option<&str>,
    requirement_id: Option<&str>,
    query: Option<&str>,
    offset: usize,
    limit: Option<usize>,
) -> Result<Value, String> {
    match scope {
        "summary" => {
            let report = compute_traceability(doc);
            let diagrams: Vec<Value> = doc
                .diagrams
                .values()
                .map(|diag| {
                    json!({
                        "id": diag.id,
                        "name": diag.name,
                        "kind": diag.kind,
                        "level": diag.level,
                        "node_count": diag.nodes.len(),
                        "edge_count": diag.edges.len(),
                    })
                })
                .collect();
            Ok(json!({
                "id": doc.id,
                "name": doc.name,
                "description": doc.description,
                "schema_version": doc.schema_version,
                "next_seq": doc.next_seq,
                "package_count": doc.packages.len(),
                "source_document_count": doc.source_documents.len(),
                "glossary_count": doc.glossary.len(),
                "requirement_count": doc.requirements.len(),
                "element_count": doc.elements.len(),
                "relation_count": doc.relations.len(),
                "diagram_count": doc.diagrams.len(),
                "journal_count": doc.journal.len(),
                "active_diagram_id": doc.active_diagram_id,
                "open_diagram_ids": doc.open_diagram_ids,
                "diagrams": diagrams,
                "metrics": report.metrics,
            }))
        }
        "packages" => Ok(json!({ "packages": doc.packages })),
        "elements" => {
            let kind_filter: Option<SemanticKind> = match kind {
                Some(raw) => Some(parse_serde_enum(raw, "kind")?),
                None => None,
            };
            let elements: Vec<_> = doc
                .elements
                .values()
                .filter(|el| element_id.map_or(true, |eid| el.id == eid))
                .filter(|el| kind_filter.map_or(true, |k| el.kind == k))
                .filter(|el| {
                    requirement_id.map_or(true, |rid| el.requirement_ids.iter().any(|r| r == rid))
                })
                .collect();
            Ok(json!({ "elements": elements }))
        }
        "relations" => {
            let kind_filter: Option<RelationKind> = match kind {
                Some(raw) => Some(parse_serde_enum(raw, "kind")?),
                None => None,
            };
            let relations: Vec<_> = doc
                .relations
                .values()
                .filter(|rel| kind_filter.map_or(true, |k| rel.kind == k))
                .filter(|rel| {
                    element_id.map_or(true, |eid| rel.source_id == eid || rel.target_id == eid)
                })
                .collect();
            Ok(json!({ "relations": relations }))
        }
        "diagram" => {
            if let Some(did) = diagram_id {
                let diag = doc
                    .diagrams
                    .get(did)
                    .ok_or_else(|| format!("未找到图表 `{did}`"))?;
                Ok(json!({ "diagram": diag }))
            } else {
                let kind_filter: Option<DiagramKind> = match kind {
                    Some(raw) => Some(
                        DiagramKind::parse(raw)
                            .ok_or_else(|| format!("未知图表类型 `{raw}`"))?,
                    ),
                    None => None,
                };
                let diagrams: Vec<_> = doc
                    .diagrams
                    .values()
                    .filter(|d| kind_filter.map_or(true, |k| d.kind == k))
                    .collect();
                Ok(json!({ "diagrams": diagrams }))
            }
        }
        "sources" => {
            if query == Some("unmapped_summary") {
                let mapped_ids: HashSet<&str> = doc
                    .requirements
                    .values()
                    .flat_map(|r| r.source_clause_ids.iter().map(String::as_str))
                    .collect();
                let mut summaries = Vec::new();
                let page_limit = limit.unwrap_or(60);
                for src in doc.source_documents.values() {
                    let active: Vec<(usize, &astahrust_model::SourceClause)> = src
                        .clauses
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| !c.ignored)
                        .collect();
                    let unmapped: Vec<(usize, &astahrust_model::SourceClause)> = active
                        .iter()
                        .copied()
                        .filter(|(_, c)| !mapped_ids.contains(c.id.as_str()))
                        .collect();
                    let ranges = collapse_clause_ranges(&unmapped);
                    let samples: Vec<Value> = unmapped
                        .iter()
                        .skip(offset)
                        .take(page_limit)
                        .map(|(_, c)| {
                            json!({
                                "id": c.id,
                                "code": c.code,
                                "kind": c.kind,
                                "section": c.section,
                                "text": c.text,
                            })
                        })
                        .collect();
                    summaries.push(json!({
                        "id": src.id,
                        "title": src.title,
                        "format": src.format,
                        "total_clauses": src.clauses.len(),
                        "active_clauses": active.len(),
                        "ignored_clauses": src.clauses.len().saturating_sub(active.len()),
                        "mapped_active_clauses": active.len().saturating_sub(unmapped.len()),
                        "unmapped_active_count": unmapped.len(),
                        "unmapped_ranges": ranges,
                        "sample_unmapped": samples,
                    }));
                }
                Ok(json!({ "sources_summary": summaries }))
            } else if query.is_some() || offset > 0 || limit.is_some() {
                let q_lower = query.unwrap_or("").to_ascii_lowercase();
                let page_limit = limit.unwrap_or(100);
                let mut rows = Vec::new();
                for src in doc.source_documents.values() {
                    let matched: Vec<_> = src
                        .clauses
                        .iter()
                        .filter(|c| !c.ignored)
                        .filter(|c| {
                            q_lower.is_empty()
                                || c.section.to_ascii_lowercase().contains(&q_lower)
                                || c.text.to_ascii_lowercase().contains(&q_lower)
                                || c.code.to_ascii_lowercase().contains(&q_lower)
                        })
                        .collect();
                    let matched_total = matched.len();
                    let page: Vec<_> = matched.into_iter().skip(offset).take(page_limit).collect();
                    rows.push(json!({
                        "id": src.id,
                        "title": src.title,
                        "format": src.format,
                        "matched_total": matched_total,
                        "clauses": page,
                    }));
                }
                Ok(json!({ "sources": rows }))
            } else {
                let sources: Vec<_> = doc.source_documents.values().collect();
                Ok(json!({ "sources": sources }))
            }
        }
        "glossary" => {
            let glossary: Vec<_> = doc.glossary.values().collect();
            Ok(json!({ "glossary": glossary }))
        }
        "requirements" => {
            let cat_filter: Option<RequirementCategory> = kind
                .and_then(|raw| serde_json::from_value(Value::String(raw.to_string())).ok());
            let status_filter: Option<RequirementStatus> = kind
                .and_then(|raw| serde_json::from_value(Value::String(raw.to_string())).ok());
            if let Some(raw) = kind {
                if cat_filter.is_none() && status_filter.is_none() {
                    return Err(format!("未知需求类别或状态 `{raw}`"));
                }
            }
            let requirements: Vec<_> = doc
                .requirements
                .values()
                .filter(|req| requirement_id.map_or(true, |rid| req.id == rid || req.code == rid))
                .filter(|req| cat_filter.map_or(true, |c| req.category == c))
                .filter(|req| status_filter.map_or(true, |s| req.status == s))
                .collect();
            Ok(json!({ "requirements": requirements }))
        }
        "traceability" => {
            let mut report = compute_traceability(doc);
            if let Some(rid) = requirement_id {
                report
                    .rows
                    .retain(|row| row.requirement_id == rid || row.code == rid);
            }
            serde_json::to_value(report).map_err(|e| e.to_string())
        }
        "architecture_overview" => Ok(build_architecture_overview(doc)),
        other => Err(format!("不支持的查询 scope `{other}`")),
    }
}

fn handle_apply_batch(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let summary = required_string_arg(args, "summary")?;
    let ops_val = args
        .get("ops")
        .ok_or_else(|| "缺少必需参数 `ops`".to_string())?;
    let ops: Vec<BatchOp> = serde_json::from_value(ops_val.clone())
        .map_err(|err| format!("`ops` 反序列化失败: {err}"))?;
    let result = apply_batch(&path, JournalActor::Agent, &summary, ops).map_err(project_err)?;
    serde_json::to_value(result).map_err(|e| e.to_string())
}

fn handle_auto_layout(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let diagram_id = required_string_arg(args, "diagram_id")?;
    let preserve_pinned = match args.get("preserve_pinned") {
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("参数 `preserve_pinned` 必须为布尔值".to_string()),
        None => true,
    };

    let mut doc = load_project(&path).map_err(project_err)?;
    auto_layout_diagram(&mut doc, &diagram_id, preserve_pinned)?;
    let sha256 = save_project_atomic(&path, &doc).map_err(project_err)?;
    let node_count = doc
        .diagrams
        .get(&diagram_id)
        .map_or(0, |diag| diag.nodes.len());
    Ok(json!({
        "path": path_text(args),
        "diagram_id": diagram_id,
        "preserve_pinned": preserve_pinned,
        "node_count": node_count,
        "sha256": sha256,
    }))
}

fn handle_validate_project(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let doc = load_project(&path).map_err(project_err)?;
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
    Ok(json!({
        "issue_count": issues.len(),
        "error_count": error_count,
        "warning_count": warning_count,
        "info_count": info_count,
        "issues": issues,
        "metrics": report.metrics,
    }))
}

fn handle_rollback_journal(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let journal_id = optional_string_arg(args, "journal_id")?;
    let doc = rollback_journal(&path, journal_id.as_deref()).map_err(project_err)?;
    Ok(json!({
        "path": path_text(args),
        "restored_journal_count": doc.journal.len(),
        "next_seq": doc.next_seq,
        "source_document_count": doc.source_documents.len(),
        "glossary_count": doc.glossary.len(),
        "requirement_count": doc.requirements.len(),
        "element_count": doc.elements.len(),
        "relation_count": doc.relations.len(),
        "diagram_count": doc.diagrams.len(),
    }))
}

fn handle_export_diagram(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let diagram_id = required_string_arg(args, "diagram_id")?;
    let format = required_string_arg(args, "format")?;
    let doc = load_project(&path).map_err(project_err)?;
    let content = match format.as_str() {
        "svg" => export_svg(&doc, &diagram_id)?,
        "mermaid" => export_mermaid(&doc, &diagram_id)?,
        other => return Err(format!("不支持的导出格式 `{other}`（仅支持 `svg` 或 `mermaid`）")),
    };
    Ok(json!({
        "format": format,
        "diagram_id": diagram_id,
        "content": content,
    }))
}

fn handle_export_code(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let out_dir = required_path_arg(args, "out_dir")?;
    validate_java_lang(optional_string_arg(args, "lang")?.as_deref())?;
    let base_package = optional_nonempty_string_arg(args, "base_package")?;
    let package_ids = optional_string_array_arg(args, "package_ids")?;
    let include_er_entities = optional_bool_arg(args, "include_er_entities")?.unwrap_or(false);

    let doc = load_project(&path).map_err(project_err)?;
    let opts = JavaCodeOptions {
        base_package,
        package_ids,
        include_er_entities,
        target_diagram_id: None,
    };
    let report = export_java_modules(&doc, &out_dir, &opts).map_err(project_err)?;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

fn handle_sync_code(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let src_dir = required_path_arg(args, "src_dir")?;
    let mode = optional_string_arg(args, "mode")?.unwrap_or_else(|| "check".to_string());
    if mode != "check" && mode != "apply" {
        return Err(format!(
            "不支持的同步模式 `{mode}`（仅支持 `check` 或 `apply`）"
        ));
    }
    validate_java_lang(optional_string_arg(args, "lang")?.as_deref())?;
    let base_package = optional_nonempty_string_arg(args, "base_package")?;
    let target_diagram_id = optional_nonempty_string_arg(args, "target_diagram_id")?;
    let include_er_entities = optional_bool_arg(args, "include_er_entities")?.unwrap_or(false);
    let auto_layout = optional_bool_arg(args, "auto_layout")?.unwrap_or(true);

    let opts = JavaCodeOptions {
        base_package,
        package_ids: Vec::new(),
        include_er_entities,
        target_diagram_id,
    };

    if mode == "check" {
        let doc = load_project(&path).map_err(project_err)?;
        let report = inspect_java_drift(&doc, &src_dir, &opts).map_err(project_err)?;
        return serde_json::to_value(report).map_err(|e| e.to_string());
    }

    let mut doc = load_project(&path).map_err(project_err)?;
    let result = sync_java_to_model(&mut doc, &src_dir, &opts).map_err(project_err)?;
    if auto_layout {
        if let Some(ref diag_id) = result.diagram_id {
            auto_layout_diagram(&mut doc, diag_id, true)?;
        }
    }
    let sha256 = save_project_atomic(&path, &doc).map_err(project_err)?;
    let issues = validate_rules(&doc);
    Ok(json!({
        "drift": result.drift,
        "applied_ops_count": result.applied_ops_count,
        "diagram_id": result.diagram_id,
        "journal_id": result.journal_id,
        "issues": issues,
        "sha256": sha256,
    }))
}

/// 构建全局架构概览视图，供开发 Agent 与人类专家审阅多级包结构、核心类型、关系拓扑与状态机规则。
fn build_architecture_overview(doc: &ProjectDocument) -> Value {
    let pkg_map: HashMap<&str, (&str, Option<&str>)> = doc
        .packages
        .iter()
        .map(|p| (p.id.as_str(), (p.name.as_str(), p.parent_id.as_deref())))
        .collect();

    let packages: Vec<Value> = doc
        .packages
        .iter()
        .map(|pkg| {
            let qualified_path = resolve_pkg_qualified_path(&pkg_map, &pkg.id);
            json!({
                "id": pkg.id,
                "name": pkg.name,
                "parent_id": pkg.parent_id,
                "qualified_path": qualified_path,
            })
        })
        .collect();

    let package_tree = build_package_tree(doc);

    let types: Vec<Value> = doc
        .elements
        .values()
        .filter(|el| is_core_architecture_kind(el.kind))
        .map(|el| {
            let methods: Vec<String> = el
                .operations
                .iter()
                .map(|op| {
                    let vis = visibility_symbol(op.visibility);
                    let params: Vec<String> = op
                        .params
                        .iter()
                        .map(|p| format!("{}: {}", p.name, p.data_type))
                        .collect();
                    format!("{vis} {}({}): {}", op.name, params.join(", "), op.return_type)
                })
                .collect();

            let mut attributes: Vec<String> = el
                .attributes
                .iter()
                .map(|attr| {
                    let vis = visibility_symbol(attr.visibility);
                    format!("{vis} {}: {}", attr.name, attr.data_type)
                })
                .collect();
            if attributes.is_empty() && !el.columns.is_empty() {
                attributes = el
                    .columns
                    .iter()
                    .map(|col| format!("{} {}", col.name, col.data_type))
                    .collect();
            }

            let requirement_codes: Vec<String> = el
                .requirement_ids
                .iter()
                .map(|rid| {
                    doc.requirements
                        .get(rid)
                        .map(|r| r.code.clone())
                        .unwrap_or_else(|| rid.clone())
                })
                .collect();

            json!({
                "id": el.id,
                "kind": el.kind,
                "name": el.name,
                "logical_name": el.logical_name,
                "package_id": el.package_id,
                "stereotypes": el.stereotypes,
                "agent_added": el.agent_added,
                "methods": methods,
                "attributes": attributes,
                "enum_literals": el.enum_literals,
                "requirement_codes": requirement_codes,
                "requirement_ids": el.requirement_ids,
            })
        })
        .collect();

    let relations: Vec<Value> = doc
        .relations
        .values()
        .map(|rel| {
            let source_name = doc
                .elements
                .get(&rel.source_id)
                .map(|e| e.name.as_str())
                .unwrap_or("");
            let target_name = doc
                .elements
                .get(&rel.target_id)
                .map(|e| e.name.as_str())
                .unwrap_or("");
            json!({
                "id": rel.id,
                "kind": rel.kind,
                "name": rel.name,
                "source_id": rel.source_id,
                "source_name": source_name,
                "target_id": rel.target_id,
                "target_name": target_name,
                "stereotype": rel.stereotype,
            })
        })
        .collect();

    let state_machines: Vec<Value> = doc
        .diagrams
        .values()
        .filter(|diag| diag.kind == DiagramKind::StateMachine)
        .map(|diag| {
            let mut node_to_name: HashMap<&str, String> = HashMap::new();
            let mut states: Vec<Value> = Vec::new();
            for node in &diag.nodes {
                let Some(eid) = node.element_id.as_deref() else {
                    continue;
                };
                let Some(el) = doc.elements.get(eid) else {
                    continue;
                };
                node_to_name.insert(node.id.as_str(), el.name.clone());
                if matches!(
                    el.kind,
                    SemanticKind::State
                        | SemanticKind::InitialState
                        | SemanticKind::FinalState
                        | SemanticKind::ChoiceState
                ) {
                    states.push(json!({
                        "element_id": el.id,
                        "kind": el.kind,
                        "name": el.name,
                        "entry": el.state_behaviors.as_ref().and_then(|sb| sb.entry.clone()),
                        "do_activity": el.state_behaviors.as_ref().and_then(|sb| sb.do_activity.clone()),
                        "exit": el.state_behaviors.as_ref().and_then(|sb| sb.exit.clone()),
                    }));
                }
            }

            let transitions: Vec<Value> = diag
                .edges
                .iter()
                .map(|edge| {
                    let rel = edge
                        .relation_id
                        .as_deref()
                        .and_then(|rid| doc.relations.get(rid));
                    let source = node_to_name
                        .get(edge.source_node_id.as_str())
                        .cloned()
                        .unwrap_or_else(|| edge.source_node_id.clone());
                    let target = node_to_name
                        .get(edge.target_node_id.as_str())
                        .cloned()
                        .unwrap_or_else(|| edge.target_node_id.clone());
                    json!({
                        "relation_id": edge.relation_id,
                        "source": source,
                        "target": target,
                        "label": if !edge.label.is_empty() {
                            edge.label.clone()
                        } else {
                            rel.map(|r| r.name.clone()).unwrap_or_default()
                        },
                        "guard": rel.and_then(|r| r.guard.clone()),
                        "effect": rel.and_then(|r| r.effect.clone()),
                    })
                })
                .collect();

            json!({
                "diagram_id": diag.id,
                "name": diag.name,
                "owner_element_id": diag.owner_element_id,
                "owner_element_name": diag
                    .owner_element_id
                    .as_deref()
                    .and_then(|eid| doc.elements.get(eid))
                    .map(|e| e.name.clone()),
                "states": states,
                "transitions": transitions,
            })
        })
        .collect();

    let report = compute_traceability(doc);
    json!({
        "project": {
            "id": doc.id,
            "name": doc.name,
            "description": doc.description,
        },
        "packages": packages,
        "package_tree": package_tree,
        "types": types,
        "relations": relations,
        "state_machines": state_machines,
        "metrics": report.metrics,
    })
}

fn resolve_pkg_qualified_path(
    pkg_map: &HashMap<&str, (&str, Option<&str>)>,
    pkg_id: &str,
) -> String {
    let mut parts = Vec::new();
    let mut visited = HashSet::new();
    let mut cur = Some(pkg_id);
    while let Some(id) = cur {
        if !visited.insert(id) {
            break;
        }
        if let Some(&(name, parent_id)) = pkg_map.get(id) {
            parts.push(name);
            cur = parent_id;
        } else {
            break;
        }
    }
    parts.reverse();
    parts.join(".")
}

fn build_package_tree(doc: &ProjectDocument) -> Vec<Value> {
    fn render_node(
        pkg_id: &str,
        doc: &ProjectDocument,
        children_map: &HashMap<&str, Vec<&str>>,
        visited: &mut HashSet<String>,
    ) -> Option<Value> {
        if !visited.insert(pkg_id.to_string()) {
            return None;
        }
        let pkg = doc.packages.iter().find(|p| p.id == pkg_id)?;
        let mut children = Vec::new();
        if let Some(child_ids) = children_map.get(pkg_id) {
            for cid in child_ids {
                if let Some(child_val) = render_node(cid, doc, children_map, visited) {
                    children.push(child_val);
                }
            }
        }
        Some(json!({
            "id": pkg.id,
            "name": pkg.name,
            "children": children,
        }))
    }

    let id_set: HashSet<&str> = doc.packages.iter().map(|p| p.id.as_str()).collect();
    let mut children_map: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut roots: Vec<&str> = Vec::new();
    for pkg in &doc.packages {
        match pkg.parent_id.as_deref() {
            Some(pid) if id_set.contains(pid) => {
                children_map.entry(pid).or_default().push(pkg.id.as_str());
            }
            _ => roots.push(pkg.id.as_str()),
        }
    }
    let mut visited = HashSet::new();
    roots
        .into_iter()
        .filter_map(|rid| render_node(rid, doc, &children_map, &mut visited))
        .collect()
}

fn is_core_architecture_kind(kind: SemanticKind) -> bool {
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
            | SemanticKind::Table
            | SemanticKind::ErEntity
    )
}

fn visibility_symbol(v: Visibility) -> &'static str {
    match v {
        Visibility::Public => "+",
        Visibility::Private => "-",
        Visibility::Protected => "#",
        Visibility::Package => "~",
    }
}

fn validate_java_lang(lang: Option<&str>) -> Result<(), String> {
    if let Some(raw) = lang {
        if !raw.trim().eq_ignore_ascii_case("java") {
            return Err(format!("不支持的目标语言 `{raw}`（当前仅支持 `java`）"));
        }
    }
    Ok(())
}

fn project_err(err: ProjectError) -> String {
    err.to_string()
}

fn parse_serde_enum<T: serde::de::DeserializeOwned>(raw: &str, field: &str) -> Result<T, String> {
    serde_json::from_value(Value::String(raw.to_string()))
        .map_err(|_| format!("非法的 `{field}` 枚举值 `{raw}`"))
}

fn path_arg(args: &Value) -> Result<PathBuf, String> {
    required_path_arg(args, "path")
}

fn required_path_arg(args: &Value, key: &str) -> Result<PathBuf, String> {
    let raw = required_string_arg(args, key)?;
    if raw.trim().is_empty() {
        return Err(format!("参数 `{key}` 不能为空"));
    }
    Ok(PathBuf::from(raw))
}

fn path_text(args: &Value) -> String {
    args.get("path")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn required_string_arg(args: &Value, key: &str) -> Result<String, String> {
    match args.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(format!("参数 `{key}` 必须为字符串")),
        None => Err(format!("缺少必需参数 `{key}`")),
    }
}

fn optional_string_arg(args: &Value, key: &str) -> Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("参数 `{key}` 必须为字符串")),
    }
}

fn optional_nonempty_string_arg(args: &Value, key: &str) -> Result<Option<String>, String> {
    Ok(optional_string_arg(args, key)?
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty()))
}

fn optional_bool_arg(args: &Value, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("参数 `{key}` 必须为布尔值")),
    }
}

fn optional_usize_arg(args: &Value, key: &str) -> Result<Option<usize>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .map(|v| Some(v as usize))
            .ok_or_else(|| format!("参数 `{key}` 必须为非负整数")),
        Some(_) => Err(format!("参数 `{key}` 必须为非负整数")),
    }
}

fn collapse_clause_ranges(items: &[(usize, &astahrust_model::SourceClause)]) -> Vec<String> {
    if items.is_empty() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut start_idx = items[0].0;
    let mut prev_idx = items[0].0;
    let mut start_code = items[0].1.code.as_str();
    let mut prev_code = items[0].1.code.as_str();

    for &(idx, c) in items.iter().skip(1) {
        if idx == prev_idx + 1 {
            prev_idx = idx;
            prev_code = c.code.as_str();
        } else {
            if start_idx == prev_idx {
                ranges.push(start_code.to_string());
            } else {
                ranges.push(format!("{start_code}..{prev_code}"));
            }
            start_idx = idx;
            prev_idx = idx;
            start_code = c.code.as_str();
            prev_code = c.code.as_str();
        }
    }
    if start_idx == prev_idx {
        ranges.push(start_code.to_string());
    } else {
        ranges.push(format!("{start_code}..{prev_code}"));
    }
    ranges
}

fn optional_string_array_arg(args: &Value, key: &str) -> Result<Vec<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(arr)) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let Some(s) = item.as_str() else {
                    return Err(format!("参数 `{key}` 的数组元素必须为字符串"));
                };
                out.push(s.to_string());
            }
            Ok(out)
        }
        Some(_) => Err(format!("参数 `{key}` 必须为字符串数组")),
    }
}

fn initialize_result() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": { "tools": {} },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": SERVER_VERSION,
        }
    })
}

fn tool_specs() -> Vec<Value> {
    vec![
        tool(
            "extract_docx",
            "解析 .docx 或 .emmx 需求文档，支持按 mode=toc（目录大纲） / mode=section（章节分页切片） / mode=full 返回 Markdown、层级章节与带稳定编号和词性标注的 SourceClause 条款。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": ".docx 或 .emmx 文件路径。" },
                    "mode": { "type": "string", "enum": ["full", "toc", "section"], "description": "提取模式：full（默认全量）、toc（仅章节目录统计）、section（按 section_query 与分页返回切片）。" },
                    "section_query": { "type": "string", "description": "mode=section 时的章节/内容关键词过滤。" },
                    "offset": { "type": "integer", "minimum": 0, "description": "可选条款分页偏移量。" },
                    "limit": { "type": "integer", "minimum": 1, "description": "可选条款分页返回条数上限。" },
                    "code_prefix": { "type": "string", "description": "可选条款编号前缀（默认 SRC，例如 SRS / RAW / EMMX）。" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
        tool(
            "create_project",
            "创建空的 AstahRust V2 项目工程文件（schema_version = 2）并原子写入磁盘。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目标项目 JSON 文件路径。" },
                    "name": { "type": "string", "description": "项目名称。" },
                    "description": { "type": "string", "description": "可选项目简介。" }
                },
                "required": ["path", "name"],
                "additionalProperties": false
            }),
        ),
        tool(
            "query_project",
            "按 scope 只读查询 V2 项目工程信息（summary / packages / elements / relations / diagram / sources / glossary / requirements / traceability / architecture_overview）。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" },
                    "scope": {
                        "type": "string",
                        "enum": [
                            "summary",
                            "packages",
                            "elements",
                            "relations",
                            "diagram",
                            "sources",
                            "glossary",
                            "requirements",
                            "traceability",
                            "architecture_overview"
                        ],
                        "description": "查询范围。"
                    },
                    "diagram_id": { "type": "string", "description": "可选图表 ID（scope=diagram 时定位单张图表）。" },
                    "kind": { "type": "string", "description": "可选类型过滤（元素/关系/图表/需求类别或状态）。" },
                    "element_id": { "type": "string", "description": "可选语义元素 ID 过滤。" },
                    "requirement_id": { "type": "string", "description": "可选需求 ID 或编号过滤。" },
                    "query": { "type": "string", "description": "scope=sources 时传 unmapped_summary 可汇总未拆解有效条款区间；或传章节/正文过滤词。" },
                    "offset": { "type": "integer", "minimum": 0, "description": "scope=sources 时的分页偏移。" },
                    "limit": { "type": "integer", "minimum": 1, "description": "scope=sources 时的返回数量上限。" }
                },
                "required": ["path", "scope"],
                "additionalProperties": false
            }),
        ),
        tool(
            "apply_batch",
            "以整批原子事务提交一组强类型 BatchOp（支持 $ref 临时变量、import_docx_source 原生导入大文档、confirm_requirement、provision_ooad_member 及图表投影），校验全部引用不变量并记录可回滚日志。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" },
                    "summary": { "type": "string", "description": "本次事务变更摘要（写入 JournalEntry）。" },
                    "ops": {
                        "type": "array",
                        "description": "强类型 BatchOp 操作指令列表。",
                        "items": {
                            "type": "object",
                            "properties": {
                                "op": {
                                    "type": "string",
                                    "enum": [
                                        "upsert_package",
                                        "delete_package",
                                        "upsert_source_document",
                                        "import_docx_source",
                                        "set_clauses_ignored",
                                        "delete_source_document",
                                        "upsert_glossary_term",
                                        "delete_glossary_term",
                                        "upsert_requirement",
                                        "confirm_requirement",
                                        "provision_ooad_member",
                                        "delete_requirement",
                                        "upsert_element",
                                        "delete_element",
                                        "upsert_relation",
                                        "delete_relation",
                                        "create_diagram",
                                        "update_diagram",
                                        "delete_diagram",
                                        "add_node_presentation",
                                        "update_node_presentation",
                                        "remove_node_presentation",
                                        "add_edge_presentation",
                                        "update_edge_presentation",
                                        "remove_edge_presentation"
                                    ]
                                }
                            },
                            "required": ["op"]
                        }
                    }
                },
                "required": ["path", "summary", "ops"],
                "additionalProperties": false
            }),
        ),
        tool(
            "auto_layout",
            "对指定图表执行分图种确定性自动布局并原子保存，默认保护人工已锁定（pinned=true）节点坐标。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" },
                    "diagram_id": { "type": "string", "description": "目标图表 ID。" },
                    "preserve_pinned": { "type": "boolean", "description": "是否保留 pinned 节点原坐标，默认 true。" }
                },
                "required": ["path", "diagram_id"],
                "additionalProperties": false
            }),
        ),
        tool(
            "validate_project",
            "校验项目引用不变量、全量 10 类正反向工程与追溯规则码，并附带四级覆盖率漏斗指标。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
        tool(
            "rollback_journal",
            "将项目工程文档回滚至指定事务日志（或最近一次批提交）执行前的快照状态。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" },
                    "journal_id": { "type": "string", "description": "可选目标日志 ID；省略时回滚最近一条日志。" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
        tool(
            "export_diagram",
            "将指定图表导出为自包含工程矢量 SVG 或标准 Mermaid 文本。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" },
                    "diagram_id": { "type": "string", "description": "目标图表 ID。" },
                    "format": {
                        "type": "string",
                        "enum": ["svg", "mermaid"],
                        "description": "导出格式：svg 或 mermaid。"
                    }
                },
                "required": ["path", "diagram_id", "format"],
                "additionalProperties": false
            }),
        ),
        tool(
            "export_code",
            "从项目模型导出纯净 Java 21 包目录与 .java 源码模块（绝不生成 pom.xml/build.gradle 等构建配置污染）。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" },
                    "out_dir": { "type": "string", "description": "Java 源码导出目标根目录。" },
                    "lang": {
                        "type": "string",
                        "enum": ["java"],
                        "description": "目标代码语言，缺省为 java。"
                    },
                    "base_package": { "type": "string", "description": "可选基础包名前缀（如 com.coldchain.wms）。" },
                    "package_ids": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "可选限制导出的模型包 ID 列表。"
                    },
                    "include_er_entities": { "type": "boolean", "description": "是否同时导出 ER 表/实体，默认 false。" }
                },
                "required": ["path", "out_dir"],
                "additionalProperties": false
            }),
        ),
        tool(
            "sync_code",
            "检查 Java 源码与模型结构的双向漂移（mode=check），或将代码新增类型/成员/异常标牌/继承实现关系原子反向同步回模型并投影上类图（mode=apply）。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" },
                    "src_dir": { "type": "string", "description": "待扫描的 Java 源码根目录。" },
                    "mode": {
                        "type": "string",
                        "enum": ["check", "apply"],
                        "description": "执行模式：check（只读检查漂移，默认）或 apply（原子写回模型并落盘）。"
                    },
                    "lang": {
                        "type": "string",
                        "enum": ["java"],
                        "description": "目标代码语言，缺省为 java。"
                    },
                    "base_package": { "type": "string", "description": "可选基础包名前缀（如 com.coldchain.wms）。" },
                    "target_diagram_id": { "type": "string", "description": "可选目标类图 ID，用于投影反向同步的新增节点与关系边。" },
                    "include_er_entities": { "type": "boolean", "description": "是否将 ER 表/实体纳入结构比对，默认 false。" },
                    "auto_layout": { "type": "boolean", "description": "mode=apply 且存在 target_diagram_id 时是否自动执行增量布局，默认 true。" }
                },
                "required": ["path", "src_dir"],
                "additionalProperties": false
            }),
        ),
    ]
}

fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema,
    })
}

fn call_tool_result(params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let arguments = params
        .get("arguments")
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));

    match call_tool(name, &arguments) {
        Ok(value) => {
            let text = serde_json::to_string_pretty(&value).unwrap_or_else(|e| e.to_string());
            json!({
                "content": [{ "type": "text", "text": text }],
                "structuredContent": value,
                "isError": false,
            })
        }
        Err(message) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true,
        }),
    }
}

fn ok_response(id: &Value, result: Value) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    }))
    .unwrap_or_else(|_| error_response(id, -32603, "Failed to encode response"))
}

fn error_response(id: &Value, code: i64, message: &str) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": normalize_id(id),
        "error": {
            "code": code,
            "message": message,
        }
    }))
    .unwrap_or_else(|_| {
        r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"Internal error"}}"#
            .to_string()
    })
}

fn normalize_id(id: &Value) -> Value {
    match id {
        Value::String(_) | Value::Number(_) => id.clone(),
        _ => Value::Null,
    }
}
