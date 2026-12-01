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
    apply_batch, compute_architecture_gap, compute_traceability, create_project,
    export_java_modules, extract_docx_with_prefix, inspect_java_drift, is_reversed_element,
    load_project, reverse_java_sql_into_project, reverse_java_sql_to_new_project, rollback_journal,
    save_project_atomic, sync_java_to_model, validate_rules, BatchOp, JavaCodeOptions,
    ProjectError, ReverseCodeOptions,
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
        "context_pack" => build_context_pack(doc, requirement_id, element_id, query, limit),
        "enrichment_todo" => Ok(build_enrichment_todo(doc, query, offset, limit)),
        "gap_analysis" => serde_json::to_value(compute_architecture_gap(doc)).map_err(|e| e.to_string()),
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
    if !matches!(mode.as_str(), "check" | "apply" | "reverse") {
        return Err(format!(
            "不支持的同步模式 `{mode}`（仅支持 `check`、`apply` 或 `reverse`）"
        ));
    }
    validate_java_lang(optional_string_arg(args, "lang")?.as_deref())?;
    let base_package = optional_nonempty_string_arg(args, "base_package")?;
    let target_diagram_id = optional_nonempty_string_arg(args, "target_diagram_id")?;
    let include_er_entities = optional_bool_arg(args, "include_er_entities")?.unwrap_or(false);
    let auto_layout = optional_bool_arg(args, "auto_layout")?.unwrap_or(true);
    let sql_dir = optional_nonempty_string_arg(args, "sql_dir")?.map(PathBuf::from);
    let project_name = optional_nonempty_string_arg(args, "project_name")?;
    let max_nodes_per_diagram = optional_usize_arg(args, "max_nodes_per_diagram")?;

    if mode == "reverse" {
        let rev_opts = ReverseCodeOptions {
            sql_dir,
            base_package,
            project_name,
            max_nodes_per_diagram,
            auto_bridge: true,
        };
        let (doc, report) = if path.exists() {
            let mut doc = load_project(&path).map_err(project_err)?;
            let report = reverse_java_sql_into_project(&mut doc, &src_dir, &rev_opts)
                .map_err(project_err)?;
            (doc, report)
        } else {
            reverse_java_sql_to_new_project(&src_dir, &rev_opts).map_err(project_err)?
        };
        let sha256 = save_project_atomic(&path, &doc).map_err(project_err)?;
        let gap_summary = compute_architecture_gap(&doc).summary;
        let issues = validate_rules(&doc);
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
        return Ok(json!({
            "mode": "reverse",
            "path": path_text(args),
            "report": report,
            "gap_summary": gap_summary,
            "issues_summary": {
                "issue_count": issues.len(),
                "error_count": error_count,
                "warning_count": warning_count,
                "info_count": info_count,
            },
            "issues": issues,
            "sha256": sha256,
        }));
    }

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
        .map(|diag| build_state_machine_summary(doc, diag))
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

fn build_state_machine_summary(
    doc: &ProjectDocument,
    diag: &astahrust_model::DiagramDocument,
) -> Value {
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
}

/// 构建单任务可执行灰盒开发契约包（按需求 ID/编号、元素 ID 或包/关键词聚合领域契约、物理表、时序与状态机）。
fn build_context_pack(
    doc: &ProjectDocument,
    requirement_id: Option<&str>,
    element_id: Option<&str>,
    query: Option<&str>,
    limit: Option<usize>,
) -> Result<Value, String> {
    let pkg_map: HashMap<&str, (&str, Option<&str>)> = doc
        .packages
        .iter()
        .map(|p| (p.id.as_str(), (p.name.as_str(), p.parent_id.as_deref())))
        .collect();
    let pkg_by_id: HashMap<&str, &astahrust_model::PackageNode> = doc
        .packages
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect();

    let matched_req = if let Some(rid) = requirement_id {
        let req = doc
            .requirements
            .values()
            .find(|r| r.id == rid || r.code.eq_ignore_ascii_case(rid))
            .ok_or_else(|| format!("未找到需求 `{rid}`"))?;
        Some(req)
    } else {
        None
    };

    let mut seed_ids: HashSet<String> = HashSet::new();
    if let Some(req) = matched_req {
        for el in doc.elements.values() {
            let el_linked = el.requirement_ids.iter().any(|r| r == &req.id)
                || el
                    .operations
                    .iter()
                    .any(|op| op.requirement_ids.iter().any(|r| r == &req.id));
            if el_linked {
                seed_ids.insert(el.id.clone());
            }
        }
        for obj in &req.ooad.objects {
            if let Some(eid) = obj.element_id.as_deref() {
                if doc.elements.contains_key(eid) {
                    seed_ids.insert(eid.to_string());
                }
            }
        }
        for m in req.ooad.behaviors.iter().chain(req.ooad.attributes.iter()) {
            if let Some(eid) = m.target_element_id.as_deref() {
                if doc.elements.contains_key(eid) {
                    seed_ids.insert(eid.to_string());
                }
            }
        }
        for ac in &req.acceptance_criteria {
            for eid in &ac.verified_by_element_ids {
                if doc.elements.contains_key(eid) {
                    seed_ids.insert(eid.clone());
                }
            }
        }
    } else {
        if let Some(eid) = element_id {
            if !doc.elements.contains_key(eid) {
                return Err(format!("未找到元素 `{eid}`"));
            }
            seed_ids.insert(eid.to_string());
        }
        if let Some(q) = query {
            let q_lower = q.to_ascii_lowercase();
            let matched_pkg_ids: HashSet<&str> = doc
                .packages
                .iter()
                .filter(|p| {
                    p.name.to_ascii_lowercase().contains(&q_lower)
                        || p.logical_name
                            .as_deref()
                            .map_or(false, |l| l.to_ascii_lowercase().contains(&q_lower))
                        || resolve_pkg_qualified_path(&pkg_map, &p.id)
                            .to_ascii_lowercase()
                            .contains(&q_lower)
                })
                .map(|p| p.id.as_str())
                .collect();

            for el in doc.elements.values() {
                let hit = el.name.to_ascii_lowercase().contains(&q_lower)
                    || el
                        .logical_name
                        .as_deref()
                        .map_or(false, |l| l.to_ascii_lowercase().contains(&q_lower))
                    || el
                        .source_path
                        .as_deref()
                        .map_or(false, |s| s.to_ascii_lowercase().contains(&q_lower))
                    || el.description.to_ascii_lowercase().contains(&q_lower)
                    || el
                        .package_id
                        .as_deref()
                        .map_or(false, |pid| matched_pkg_ids.contains(pid))
                    || el.operations.iter().any(|op| {
                        op.name.to_ascii_lowercase().contains(&q_lower)
                            || op
                                .endpoint
                                .as_deref()
                                .map_or(false, |ep| ep.to_ascii_lowercase().contains(&q_lower))
                    });
                if hit {
                    seed_ids.insert(el.id.clone());
                }
            }
        }
        if element_id.is_none() && query.is_none() {
            let cap = limit.unwrap_or(40);
            for el in doc
                .elements
                .values()
                .filter(|e| is_core_architecture_kind(e.kind))
                .take(cap)
            {
                seed_ids.insert(el.id.clone());
            }
        }
    }

    // 扩展一跳上下游调用/依赖关系中的关联元素，形成完整模块契约簇
    let mut cluster_ids = seed_ids.clone();
    for rel in doc.relations.values() {
        if seed_ids.contains(&rel.source_id) && doc.elements.contains_key(&rel.target_id) {
            cluster_ids.insert(rel.target_id.clone());
        }
        if seed_ids.contains(&rel.target_id) && doc.elements.contains_key(&rel.source_id) {
            cluster_ids.insert(rel.source_id.clone());
        }
    }

    // 收集映射物理表 ID
    let mut table_ids: HashSet<String> = HashSet::new();
    for eid in &cluster_ids {
        if let Some(el) = doc.elements.get(eid) {
            if matches!(el.kind, SemanticKind::Table | SemanticKind::ErEntity) {
                table_ids.insert(el.id.clone());
            }
            if let Some(tid) = el.mapped_table_id.as_deref() {
                if doc.elements.contains_key(tid) {
                    table_ids.insert(tid.to_string());
                }
            }
        }
    }

    // 构造设计元素详情（带包语言/module_root、方法契约、属性、mapped_table_id）
    let mut elements_json: Vec<Value> = Vec::new();
    let mut touched_pkg_ids: HashSet<String> = HashSet::new();
    for el in doc.elements.values() {
        if !cluster_ids.contains(&el.id) {
            continue;
        }
        let pkg = el
            .package_id
            .as_deref()
            .and_then(|pid| pkg_by_id.get(pid).copied());
        if let Some(p) = pkg {
            touched_pkg_ids.insert(p.id.clone());
        }
        let package_path = el
            .package_id
            .as_deref()
            .map(|pid| resolve_pkg_qualified_path(&pkg_map, pid));
        let reversed_implementations: Vec<Value> = el
            .realized_by_ids
            .iter()
            .filter_map(|rid| doc.elements.get(rid))
            .filter(|rev| is_reversed_element(doc, rev))
            .map(|rev| {
                let endpoints: Vec<Value> = rev
                    .operations
                    .iter()
                    .filter_map(|op| {
                        op.endpoint.as_ref().map(|ep| {
                            json!({
                                "operation": op.name,
                                "endpoint": ep,
                                "preconditions": op.preconditions,
                            })
                        })
                    })
                    .collect();
                let operations_summary: Vec<Value> = rev
                    .operations
                    .iter()
                    .map(|op| {
                        json!({
                            "name": op.name,
                            "logical_name": op.logical_name,
                            "return_type": op.return_type,
                            "endpoint": op.endpoint,
                        })
                    })
                    .collect();
                json!({
                    "id": rev.id,
                    "name": rev.name,
                    "logical_name": rev.logical_name,
                    "kind": rev.kind,
                    "source_path": rev.source_path,
                    "mapped_table_id": rev.mapped_table_id,
                    "endpoints": endpoints,
                    "operations_summary": operations_summary,
                })
            })
            .collect();
        elements_json.push(json!({
            "id": el.id,
            "kind": el.kind,
            "name": el.name,
            "logical_name": el.logical_name,
            "package_id": el.package_id,
            "package_path": package_path,
            "language": pkg.and_then(|p| p.language.clone()),
            "module_root": pkg.and_then(|p| p.module_root.clone()),
            "origin": el.origin,
            "realized_by_ids": el.realized_by_ids,
            "reversed_implementations": reversed_implementations,
            "stereotypes": el.stereotypes,
            "description": el.description,
            "source_path": el.source_path,
            "mapped_table_id": el.mapped_table_id,
            "requirement_ids": el.requirement_ids,
            "attributes": el.attributes,
            "operations": el.operations,
            "enum_literals": el.enum_literals,
            "tags": el.tags,
        }));
    }
    if let Some(lim) = limit {
        elements_json.truncate(lim);
    }

    // 构造关联物理表与 ER 外键关系
    let mut mapped_tables: Vec<Value> = Vec::new();
    for tbl in doc.elements.values() {
        if !table_ids.contains(&tbl.id) {
            continue;
        }
        if let Some(pid) = tbl.package_id.as_deref() {
            touched_pkg_ids.insert(pid.to_string());
        }
        let pk_cols: Vec<&str> = tbl
            .columns
            .iter()
            .filter(|c| c.pk)
            .map(|c| c.name.as_str())
            .collect();
        let fk_cols: Vec<&str> = tbl
            .columns
            .iter()
            .filter(|c| c.fk)
            .map(|c| c.name.as_str())
            .collect();
        mapped_tables.push(json!({
            "id": tbl.id,
            "kind": tbl.kind,
            "name": tbl.name,
            "logical_name": tbl.logical_name,
            "source_path": tbl.source_path,
            "primary_keys": pk_cols,
            "foreign_keys": fk_cols,
            "columns": tbl.columns,
        }));
    }

    let er_relations: Vec<Value> = doc
        .relations
        .values()
        .filter(|rel| {
            matches!(
                rel.kind,
                RelationKind::ErIdentifying
                    | RelationKind::ErNonIdentifying
                    | RelationKind::ErLink
                    | RelationKind::ErManyToMany
                    | RelationKind::ErSubtype
            ) && (table_ids.contains(&rel.source_id) || table_ids.contains(&rel.target_id))
        })
        .map(|rel| {
            json!({
                "id": rel.id,
                "kind": rel.kind,
                "name": rel.name,
                "source_id": rel.source_id,
                "source_name": doc.elements.get(&rel.source_id).map(|e| e.name.as_str()).unwrap_or(""),
                "target_id": rel.target_id,
                "target_name": doc.elements.get(&rel.target_id).map(|e| e.name.as_str()).unwrap_or(""),
            })
        })
        .collect();

    // 构造上下游关系列表
    let relations_json: Vec<Value> = doc
        .relations
        .values()
        .filter(|rel| cluster_ids.contains(&rel.source_id) || cluster_ids.contains(&rel.target_id))
        .map(|rel| {
            json!({
                "id": rel.id,
                "kind": rel.kind,
                "name": rel.name,
                "logical_name": rel.logical_name,
                "source_id": rel.source_id,
                "source_name": doc.elements.get(&rel.source_id).map(|e| e.name.as_str()).unwrap_or(""),
                "target_id": rel.target_id,
                "target_name": doc.elements.get(&rel.target_id).map(|e| e.name.as_str()).unwrap_or(""),
                "stereotype": rel.stereotype,
                "guard": rel.guard,
                "effect": rel.effect,
            })
        })
        .collect();

    // 构造关联时序调用链（按 y_offset 排序）
    let mut sequence_chains: Vec<Value> = Vec::new();
    for diag in doc.diagrams.values() {
        if diag.kind != DiagramKind::Sequence {
            continue;
        }
        let node_el_map: HashMap<&str, (&str, &str)> = diag
            .nodes
            .iter()
            .filter_map(|n| {
                let eid = n.element_id.as_deref()?;
                let el = doc.elements.get(eid)?;
                Some((n.id.as_str(), (el.id.as_str(), el.name.as_str())))
            })
            .collect();
        let touches_cluster = diag
            .owner_element_id
            .as_deref()
            .map_or(false, |oid| cluster_ids.contains(oid))
            || node_el_map
                .values()
                .any(|(eid, _)| cluster_ids.contains(*eid));
        if !touches_cluster {
            continue;
        }
        let mut sorted_edges: Vec<&astahrust_model::EdgePresentation> = diag.edges.iter().collect();
        sorted_edges.sort_by(|a, b| {
            a.y_offset
                .unwrap_or(0.0)
                .partial_cmp(&b.y_offset.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let messages: Vec<Value> = sorted_edges
            .into_iter()
            .enumerate()
            .map(|(idx, edge)| {
                let from = node_el_map.get(edge.source_node_id.as_str()).copied();
                let to = node_el_map.get(edge.target_node_id.as_str()).copied();
                json!({
                    "seq": idx + 1,
                    "kind": edge.kind,
                    "label": edge.label,
                    "from_element_id": from.map(|x| x.0),
                    "from_name": from.map(|x| x.1).unwrap_or(edge.source_node_id.as_str()),
                    "to_element_id": to.map(|x| x.0),
                    "to_name": to.map(|x| x.1).unwrap_or(edge.target_node_id.as_str()),
                    "y_offset": edge.y_offset,
                })
            })
            .collect();
        sequence_chains.push(json!({
            "diagram_id": diag.id,
            "diagram_name": diag.name,
            "level": diag.level,
            "owner_element_id": diag.owner_element_id,
            "messages": messages,
        }));
    }

    // 构造关联状态机的状态与迁移路径
    let state_machines: Vec<Value> = doc
        .diagrams
        .values()
        .filter(|diag| diag.kind == DiagramKind::StateMachine)
        .filter(|diag| {
            diag.owner_element_id
                .as_deref()
                .map_or(false, |oid| cluster_ids.contains(oid))
                || diag.nodes.iter().any(|n| {
                    n.element_id
                        .as_deref()
                        .map_or(false, |eid| cluster_ids.contains(eid))
                })
        })
        .map(|diag| build_state_machine_summary(doc, diag))
        .collect();

    // 收集关联包元数据
    let packages: Vec<Value> = doc
        .packages
        .iter()
        .filter(|p| touched_pkg_ids.contains(&p.id))
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "logical_name": p.logical_name,
                "qualified_path": resolve_pkg_qualified_path(&pkg_map, &p.id),
                "language": p.language,
                "module_root": p.module_root,
            })
        })
        .collect();

    // 收集关联需求（无论通过 requirement_id 还是 element_id/query 命中）
    let mut linked_req_ids: HashSet<&str> = HashSet::new();
    if let Some(req) = matched_req {
        linked_req_ids.insert(req.id.as_str());
    }
    for eid in &cluster_ids {
        if let Some(el) = doc.elements.get(eid) {
            for rid in &el.requirement_ids {
                linked_req_ids.insert(rid.as_str());
            }
            for op in &el.operations {
                for rid in &op.requirement_ids {
                    linked_req_ids.insert(rid.as_str());
                }
            }
        }
    }
    let related_requirements: Vec<Value> = doc
        .requirements
        .values()
        .filter(|r| linked_req_ids.contains(r.id.as_str()))
        .map(requirement_contract_json)
        .collect();

    Ok(json!({
        "scope": "context_pack",
        "requirement": matched_req.map(requirement_contract_json),
        "related_requirements": related_requirements,
        "packages": packages,
        "elements": elements_json,
        "mapped_tables": mapped_tables,
        "er_relations": er_relations,
        "relations": relations_json,
        "sequence_chains": sequence_chains,
        "state_machines": state_machines,
    }))
}

fn requirement_contract_json(req: &astahrust_model::RequirementSpec) -> Value {
    json!({
        "id": req.id,
        "code": req.code,
        "category": req.category,
        "priority": req.priority,
        "status": req.status,
        "title": req.title,
        "description": req.description,
        "stakeholder": req.stakeholder,
        "acceptance_criteria": req.acceptance_criteria,
        "ooad": req.ooad,
    })
}

/// 生成待 Agent 灰盒语义富化清单（缺失中文逻辑名/推断元素、未追溯入口点、缺中文逻辑名包）。
fn build_enrichment_todo(
    doc: &ProjectDocument,
    query: Option<&str>,
    offset: usize,
    limit: Option<usize>,
) -> Value {
    let q_lower = query.map(|s| s.to_ascii_lowercase());
    let matches_query = |name: &str, logical: Option<&str>, source_path: Option<&str>| -> bool {
        let Some(ref q) = q_lower else {
            return true;
        };
        name.to_ascii_lowercase().contains(q)
            || logical.map_or(false, |l| l.to_ascii_lowercase().contains(q))
            || source_path.map_or(false, |p| p.to_ascii_lowercase().contains(q))
    };

    let all_inferred: Vec<Value> = doc
        .elements
        .values()
        .filter(|el| !is_pure_annotation_or_pseudo_mcp(el.kind))
        .filter(|el| {
            let missing_logical = el
                .logical_name
                .as_deref()
                .map_or(true, |s| s.trim().is_empty());
            let inferred_tag = el
                .tags
                .get("semantic_source")
                .map(|v| v == "inferred")
                .unwrap_or(false);
            missing_logical || inferred_tag
        })
        .filter(|el| {
            matches_query(
                &el.name,
                el.logical_name.as_deref(),
                el.source_path.as_deref(),
            )
        })
        .map(|el| {
            let endpoints: Vec<Value> = el
                .operations
                .iter()
                .filter_map(|op| {
                    op.endpoint.as_ref().map(|ep| {
                        json!({
                            "operation": op.name,
                            "endpoint": ep,
                        })
                    })
                })
                .collect();
            let doc_hint = el
                .tags
                .get("doc_hint")
                .cloned()
                .or_else(|| (!el.description.trim().is_empty()).then(|| el.description.clone()));
            json!({
                "id": el.id,
                "kind": el.kind,
                "name": el.name,
                "current_logical_name": el.logical_name,
                "source_path": el.source_path,
                "endpoints": endpoints,
                "doc_hint": doc_hint,
            })
        })
        .collect();

    let total_inferred = all_inferred.len();
    let page_limit = limit.unwrap_or(80);
    let inferred_elements: Vec<Value> = all_inferred
        .into_iter()
        .skip(offset)
        .take(page_limit)
        .collect();

    let mut untraced_entrypoints: Vec<Value> = Vec::new();
    for el in doc.elements.values() {
        if !matches_query(
            &el.name,
            el.logical_name.as_deref(),
            el.source_path.as_deref(),
        ) {
            continue;
        }
        let is_controller_or_service = el.kind == SemanticKind::Service
            || el.name.ends_with("Controller")
            || el.name.ends_with("Service")
            || el.stereotypes.iter().any(|s| {
                let sl = s.to_ascii_lowercase();
                sl.contains("controller") || sl.contains("service") || sl.contains("rest")
            });

        let mut pushed_op = false;
        for op in &el.operations {
            let has_endpoint = op
                .endpoint
                .as_deref()
                .map_or(false, |s| !s.trim().is_empty());
            let untraced = op.requirement_ids.is_empty() && el.requirement_ids.is_empty();
            if untraced
                && (has_endpoint || (is_controller_or_service && op.visibility == Visibility::Public))
            {
                let params: Vec<String> = op
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, p.data_type))
                    .collect();
                untraced_entrypoints.push(json!({
                    "element_id": el.id,
                    "element_name": el.name,
                    "element_kind": el.kind,
                    "source_path": el.source_path,
                    "operation_name": op.name,
                    "endpoint": op.endpoint,
                    "signature": format!("{}({}): {}", op.name, params.join(", "), op.return_type),
                }));
                pushed_op = true;
            }
        }
        if !pushed_op && is_controller_or_service && el.requirement_ids.is_empty() {
            untraced_entrypoints.push(json!({
                "element_id": el.id,
                "element_name": el.name,
                "element_kind": el.kind,
                "source_path": el.source_path,
                "operation_name": Value::Null,
                "endpoint": Value::Null,
                "signature": Value::Null,
            }));
        }
    }

    let pkg_map: HashMap<&str, (&str, Option<&str>)> = doc
        .packages
        .iter()
        .map(|p| (p.id.as_str(), (p.name.as_str(), p.parent_id.as_deref())))
        .collect();
    let packages: Vec<Value> = doc
        .packages
        .iter()
        .filter(|p| {
            p.logical_name
                .as_deref()
                .map_or(true, |s| s.trim().is_empty())
        })
        .filter(|p| matches_query(&p.name, p.logical_name.as_deref(), p.module_root.as_deref()))
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "qualified_path": resolve_pkg_qualified_path(&pkg_map, &p.id),
                "language": p.language,
                "module_root": p.module_root,
            })
        })
        .collect();

    json!({
        "scope": "enrichment_todo",
        "total_inferred_elements": total_inferred,
        "returned_inferred_elements": inferred_elements.len(),
        "inferred_elements": inferred_elements,
        "untraced_entrypoints": untraced_entrypoints,
        "packages": packages,
    })
}

fn is_pure_annotation_or_pseudo_mcp(kind: SemanticKind) -> bool {
    matches!(
        kind,
        SemanticKind::Note
            | SemanticKind::Text
            | SemanticKind::MindTopic
            | SemanticKind::InitialNode
            | SemanticKind::FinalNode
            | SemanticKind::InitialState
            | SemanticKind::FinalState
    )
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
            "按 scope 只读查询 V2 项目工程信息（summary / packages / elements / relations / diagram / sources / glossary / requirements / traceability / architecture_overview / context_pack / enrichment_todo / gap_analysis）。",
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
                            "architecture_overview",
                            "context_pack",
                            "enrichment_todo",
                            "gap_analysis"
                        ],
                        "description": "查询范围。"
                    },
                    "diagram_id": { "type": "string", "description": "可选图表 ID（scope=diagram 时定位单张图表）。" },
                    "kind": { "type": "string", "description": "可选类型过滤（元素/关系/图表/需求类别或状态）。" },
                    "element_id": { "type": "string", "description": "可选语义元素 ID 过滤（支持 context_pack）。" },
                    "requirement_id": { "type": "string", "description": "可选需求 ID 或编号过滤（支持 context_pack）。" },
                    "query": { "type": "string", "description": "scope=sources 时传 unmapped_summary 汇总未拆解条款；scope=context_pack/enrichment_todo 时传包名或关键词过滤。" },
                    "offset": { "type": "integer", "minimum": 0, "description": "分页偏移量。" },
                    "limit": { "type": "integer", "minimum": 1, "description": "返回数量上限（enrichment_todo 默认 80）。" }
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
            "检查 Java 源码与模型结构的双向漂移（mode=check），将代码新增类型/成员/继承实现关系原子同步回模型（mode=apply），或从 Java+SQL 代码库黑盒逆向生成/更新分层项目工程模型（mode=reverse）。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "项目 JSON 文件路径。" },
                    "src_dir": { "type": "string", "description": "待扫描的 Java 源码根目录。" },
                    "sql_dir": { "type": "string", "description": "可选 SQL DDL 目录（mode=reverse 时协同解析物理表与外键）。" },
                    "mode": {
                        "type": "string",
                        "enum": ["check", "apply", "reverse"],
                        "description": "执行模式：check（只读检查漂移，默认）、apply（增量同步回模型）或 reverse（Java+SQL 全量黑盒逆向建模）。"
                    },
                    "lang": {
                        "type": "string",
                        "enum": ["java"],
                        "description": "目标代码语言，缺省为 java。"
                    },
                    "base_package": { "type": "string", "description": "可选基础包名前缀（如 com.coldchain.wms）。" },
                    "project_name": { "type": "string", "description": "可选项目名称（mode=reverse 且目标项目不存在时生效）。" },
                    "max_nodes_per_diagram": { "type": "integer", "minimum": 1, "description": "可选单图最大节点数阈值（mode=reverse 时用于自动分层拆图）。" },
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
