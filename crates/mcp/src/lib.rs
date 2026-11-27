//! AstahRust V2 换行分隔 JSON-RPC 2.0 MCP 服务（协议版本 `2024-11-05`）。
//!
//! 本 crate 仅暴露 8 个 V2 批量事务与需求追溯 MCP 工具：
//! `extract_docx`、`create_project`、`query_project`、`apply_batch`、
//! `auto_layout`、`validate_project`、`rollback_journal`、`export_diagram`。
//!
//! 通信约束：
//! - `stdin` 每行读取一条独立 JSON-RPC 2.0 请求，`stdout` 每行输出一条响应；
//! - 空行自动忽略；无 `id` 的通知（如 `notifications/initialized`）不返回响应。

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use astahrust_diagram::{auto_layout_diagram, export_mermaid, export_svg};
use astahrust_model::{
    DiagramKind, JournalActor, ProjectDocument, RelationKind, RequirementCategory,
    RequirementStatus, SemanticKind, ValidationSeverity,
};
use astahrust_project::{
    apply_batch, compute_traceability, create_project, extract_docx, load_project,
    rollback_journal, save_project_atomic, validate_rules, BatchOp, ProjectError,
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
        other => Err(format!("未知工具 `{other}`")),
    }
}

fn handle_extract_docx(args: &Value) -> Result<Value, String> {
    let path = path_arg(args)?;
    let docx = extract_docx(&path).map_err(project_err)?;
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
    let clauses = serde_json::to_value(&docx.clauses).map_err(|e| e.to_string())?;
    Ok(json!({
        "markdown": docx.markdown,
        "sections": sections,
        "clauses": clauses,
    }))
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

    let doc = load_project(&path).map_err(project_err)?;
    query_project_doc(
        &doc,
        &scope,
        diagram_id.as_deref(),
        kind.as_deref(),
        element_id.as_deref(),
        requirement_id.as_deref(),
    )
}

fn query_project_doc(
    doc: &ProjectDocument,
    scope: &str,
    diagram_id: Option<&str>,
    kind: Option<&str>,
    element_id: Option<&str>,
    requirement_id: Option<&str>,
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
            let sources: Vec<_> = doc.source_documents.values().collect();
            Ok(json!({ "sources": sources }))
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

fn project_err(err: ProjectError) -> String {
    err.to_string()
}

fn parse_serde_enum<T: serde::de::DeserializeOwned>(raw: &str, field: &str) -> Result<T, String> {
    serde_json::from_value(Value::String(raw.to_string()))
        .map_err(|_| format!("非法的 `{field}` 枚举值 `{raw}`"))
}

fn path_arg(args: &Value) -> Result<PathBuf, String> {
    let raw = required_string_arg(args, "path")?;
    if raw.trim().is_empty() {
        return Err("参数 `path` 不能为空".to_string());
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
            "解析 .docx 需求文档，提取保留标题/列表/表格的 Markdown、章节结构以及带稳定 SRC-xx 编号和词性标注的 SourceClause 条款切片。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": ".docx 文件路径。" }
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
            "按 scope 只读查询 V2 项目工程信息（summary / packages / elements / relations / diagram / sources / glossary / requirements / traceability）。",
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
                            "traceability"
                        ],
                        "description": "查询范围。"
                    },
                    "diagram_id": { "type": "string", "description": "可选图表 ID（scope=diagram 时定位单张图表）。" },
                    "kind": { "type": "string", "description": "可选类型过滤（元素/关系/图表/需求类别或状态）。" },
                    "element_id": { "type": "string", "description": "可选语义元素 ID 过滤。" },
                    "requirement_id": { "type": "string", "description": "可选需求 ID 或编号过滤。" }
                },
                "required": ["path", "scope"],
                "additionalProperties": false
            }),
        ),
        tool(
            "apply_batch",
            "以整批原子事务提交一组强类型 BatchOp（支持 $ref 临时变量、需求基线、confirm_requirement、provision_ooad_member 及图表投影），校验全部引用不变量并记录可回滚日志。",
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
