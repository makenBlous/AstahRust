//! Newline-delimited JSON-RPC 2.0 MCP server (protocol `2024-11-05`).
//!
//! One JSON object per line on stdin, one response per line on stdout.
//! Content-Length framing is not accepted. Empty lines are ignored.
//! Notifications (requests without `id`) produce no response.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use astahrust_model::ProjectFile;
use astahrust_project::ProjectError;
use serde_json::{json, Value};

const PROTOCOL_VERSION: &str = "2024-11-05";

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
        return Some(error_response(id.as_ref().unwrap_or(&Value::Null), -32600, "Invalid Request"));
    };
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    match method {
        "initialize" => Some(ok_response(id.as_ref().unwrap_or(&Value::Null), initialize_result())),
        "notifications/initialized" | "initialized" => None,
        "ping" => id.map(|id| ok_response(&id, json!({}))),
        "tools/list" => id.map(|id| ok_response(&id, json!({ "tools": tool_specs() }))),
        "tools/call" => id.map(|id| ok_response(&id, call_tool_result(&params))),
        other if other.starts_with("notifications/") => None,
        _ => id.map(|id| error_response(&id, -32601, "Method not found")),
    }
}

pub fn call_tool(name: &str, arguments: &Value) -> Result<Value, String> {
    let empty = json!({});
    let arguments = if arguments.is_null() { &empty } else { arguments };
    match name {
        "extract_docx" => {
            let path = path_arg(arguments)?;
            let text = astahrust_project::extract_docx(&path).map_err(message)?;
            Ok(json!({ "text": text }))
        }
        "create_project" => {
            let path = path_arg(arguments)?;
            let name = string_arg(arguments, "name")?;
            let project = astahrust_project::create_project(&path, &name).map_err(message)?;
            Ok(json!({
                "path": path_text(arguments),
                "name": project.name,
            }))
        }
        "open_project" => {
            let path = path_arg(arguments)?;
            let project = astahrust_project::load_project(&path).map_err(message)?;
            serde_json::to_value(project).map_err(|err| err.to_string())
        }
        "add_diagram" => {
            let path = path_arg(arguments)?;
            let kind = string_arg(arguments, "kind")?;
            let name = string_arg(arguments, "name")?;
            if astahrust_model::DiagramKind::parse(&kind).is_none() {
                return Err(format!("unknown diagram kind {kind}"));
            }
            let id = with_project(&path, |project| {
                astahrust_project::add_diagram(project, &kind, &name)
            })?;
            Ok(json!({
                "path": path_text(arguments),
                "id": id,
                "diagram_id": id,
            }))
        }
        "add_node" => {
            let path = path_arg(arguments)?;
            let diagram_id = string_arg(arguments, "diagram_id")?;
            let name = string_arg(arguments, "name")?;
            let semantic = string_arg(arguments, "semantic")?;
            let x = number_arg(arguments, "x")?;
            let y = number_arg(arguments, "y")?;
            let id = with_project(&path, |project| {
                astahrust_project::add_node(project, &diagram_id, &name, &semantic, x, y)
            })?;
            Ok(json!({
                "path": path_text(arguments),
                "id": id,
                "node_id": id,
            }))
        }
        "add_edge" => {
            let path = path_arg(arguments)?;
            let diagram_id = string_arg(arguments, "diagram_id")?;
            let source = string_arg(arguments, "source")?;
            let target = string_arg(arguments, "target")?;
            let label = string_arg(arguments, "label")?;
            let id = with_project(&path, |project| {
                astahrust_project::add_edge(project, &diagram_id, &source, &target, &label)
            })?;
            Ok(json!({
                "path": path_text(arguments),
                "id": id,
                "edge_id": id,
            }))
        }
        "set_label" => {
            let path = path_arg(arguments)?;
            let diagram_id = string_arg(arguments, "diagram_id")?;
            let element_id = string_arg(arguments, "element_id")?;
            let kind = string_arg(arguments, "kind")?;
            let label = string_arg(arguments, "label")?;
            with_project(&path, |project| {
                astahrust_project::set_label(project, &diagram_id, &element_id, &kind, &label)
            })?;
            Ok(json!({ "path": path_text(arguments), "ok": true }))
        }
        "delete_element" => {
            let path = path_arg(arguments)?;
            let diagram_id = string_arg(arguments, "diagram_id")?;
            let element_id = string_arg(arguments, "element_id")?;
            let kind = string_arg(arguments, "kind")?;
            with_project(&path, |project| {
                astahrust_project::delete_element(project, &diagram_id, &element_id, &kind)
            })?;
            Ok(json!({ "path": path_text(arguments), "ok": true }))
        }
        "layout_diagram" => {
            let path = path_arg(arguments)?;
            let diagram_id = string_arg(arguments, "diagram_id")?;
            with_project(&path, |project| astahrust_project::layout_diagram(project, &diagram_id))?;
            Ok(json!({ "path": path_text(arguments), "ok": true }))
        }
        other => Err(format!("unknown tool {other}")),
    }
}

fn with_project<T>(
    path: &Path,
    mutate: impl FnOnce(&mut ProjectFile) -> Result<T, ProjectError>,
) -> Result<T, String> {
    let mut project = astahrust_project::load_project(path).map_err(message)?;
    let value = mutate(&mut project).map_err(message)?;
    astahrust_project::save_project(path, &project).map_err(message)?;
    Ok(value)
}

fn message(err: ProjectError) -> String {
    err.message
}

fn path_arg(arguments: &Value) -> Result<PathBuf, String> {
    let text = string_arg(arguments, "path")?;
    if text.is_empty() {
        return Err("missing path".to_string());
    }
    Ok(PathBuf::from(text))
}

fn path_text(arguments: &Value) -> String {
    arguments.get("path").and_then(Value::as_str).unwrap_or_default().to_string()
}

fn string_arg(arguments: &Value, key: &str) -> Result<String, String> {
    match arguments.get(key) {
        Some(Value::String(value)) => Ok(value.clone()),
        Some(_) => Err(format!("{key} must be a string")),
        None => Err(format!("missing {key}")),
    }
}

fn number_arg(arguments: &Value, key: &str) -> Result<f64, String> {
    match arguments.get(key) {
        Some(value) => value.as_f64().ok_or_else(|| format!("{key} must be a number")),
        None => Err(format!("missing {key}")),
    }
}

fn initialize_result() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "astahrust", "version": env!("CARGO_PKG_VERSION") },
        "instructions": "Mutating tools load the project at path, apply one change, and save. Unknown diagram kinds fail and do not write the file."
    })
}

fn tool_specs() -> Vec<Value> {
    vec![
        tool(
            "extract_docx",
            "Extract plain text from a .docx file. Returns {\"text\":\"...\"}.",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string", "description": "Path to the .docx file." } },
                "required": ["path"]
            }),
        ),
        tool(
            "create_project",
            "Create a project file at path and save it. Returns {\"path\",\"name\"}.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Project file path to create." },
                    "name": { "type": "string", "description": "Project name." }
                },
                "required": ["path", "name"]
            }),
        ),
        tool(
            "open_project",
            "Load a project file and return its JSON (version, name, diagrams).",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string", "description": "Project file path." } },
                "required": ["path"]
            }),
        ),
        tool(
            "add_diagram",
            "Add a diagram and save. kind is class, use-case, sequence, communication, activity, state-machine, component, deployment, composite-structure, requirement, mind-map, data-flow, entity-relationship, timing, or matrix. Unknown kinds fail and do not write. Returns {\"path\",\"id\",\"diagram_id\"}.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "kind": { "type": "string" },
                    "name": { "type": "string" }
                },
                "required": ["path", "kind", "name"]
            }),
        ),
        tool(
            "add_node",
            "Add a node to a diagram and save. Returns {\"path\",\"id\",\"node_id\"}.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "diagram_id": { "type": "string" },
                    "name": { "type": "string" },
                    "semantic": { "type": "string" },
                    "x": { "type": "number" },
                    "y": { "type": "number" }
                },
                "required": ["path", "diagram_id", "name", "semantic", "x", "y"]
            }),
        ),
        tool(
            "add_edge",
            "Add an edge between two nodes on a diagram and save. Returns {\"path\",\"id\",\"edge_id\"}.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "diagram_id": { "type": "string" },
                    "source": { "type": "string" },
                    "target": { "type": "string" },
                    "label": { "type": "string" }
                },
                "required": ["path", "diagram_id", "source", "target", "label"]
            }),
        ),
        tool(
            "set_label",
            "Set a node name or edge label and save. kind is node or edge.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "diagram_id": { "type": "string" },
                    "element_id": { "type": "string" },
                    "kind": { "type": "string", "enum": ["node", "edge"] },
                    "label": { "type": "string" }
                },
                "required": ["path", "diagram_id", "element_id", "kind", "label"]
            }),
        ),
        tool(
            "delete_element",
            "Delete a node or edge and save. kind is node or edge. Deleting a node also deletes edges that used it.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "diagram_id": { "type": "string" },
                    "element_id": { "type": "string" },
                    "kind": { "type": "string", "enum": ["node", "edge"] }
                },
                "required": ["path", "diagram_id", "element_id", "kind"]
            }),
        ),
        tool(
            "layout_diagram",
            "Lay out a diagram, write node coordinates, and save.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "diagram_id": { "type": "string" }
                },
                "required": ["path", "diagram_id"]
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
    let arguments = params.get("arguments").filter(|value| !value.is_null()).cloned().unwrap_or_else(|| json!({}));
    match call_tool(name, &arguments) {
        Ok(value) => tool_content(&serde_json::to_string(&value).unwrap_or_else(|err| err.to_string()), false),
        Err(message) => tool_content(&message, true),
    }
}

fn tool_content(text: &str, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    })
}

fn ok_response(id: &Value, result: Value) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    }))
    .unwrap_or_else(|_| error_response(id, -32603, "failed to encode response"))
}

fn error_response(id: &Value, code: i64, message: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":{code},"message":{}}}}}"#,
        json_id(id),
        serde_json::to_string(message).unwrap_or_else(|_| "\"error\"".to_string())
    )
}

fn json_id(id: &Value) -> String {
    match id {
        Value::Null => "null".to_string(),
        Value::String(text) => serde_json::to_string(text).unwrap_or_else(|_| "null".to_string()),
        Value::Number(number) => number.to_string(),
        _ => "null".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("astahrust-mcp-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lists_protocol_tools() {
        let response = dispatch_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap();
        let value: Value = serde_json::from_str(&response).unwrap();
        assert_eq!(value["id"], 1);
        let names: Vec<&str> = value["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            vec![
                "extract_docx",
                "create_project",
                "open_project",
                "add_diagram",
                "add_node",
                "add_edge",
                "set_label",
                "delete_element",
                "layout_diagram",
            ]
        );
        let init = dispatch_line(
            r#"{"jsonrpc":"2.0","id":"a","method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
        )
        .unwrap();
        let init: Value = serde_json::from_str(&init).unwrap();
        assert_eq!(init["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert!(dispatch_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
    }

    #[test]
    fn unknown_diagram_kind_returns_error_and_does_not_write() {
        let dir = temp_dir("kind");
        let missing = dir.join("missing.astahrust.json");
        let missing_args = json!({
            "path": missing.to_str().unwrap(),
            "kind": "not-a-kind",
            "name": "Nope",
        });
        let err = call_tool("add_diagram", &missing_args).unwrap_err();
        assert!(err.contains("unknown diagram kind"), "{err}");
        assert!(!missing.exists(), "unknown kind must not create {missing:?}");

        let existing = dir.join("shop.astahrust.json");
        call_tool(
            "create_project",
            &json!({ "path": existing.to_str().unwrap(), "name": "Shop" }),
        )
        .unwrap();
        let before = std::fs::read(&existing).unwrap();
        let err = call_tool(
            "add_diagram",
            &json!({
                "path": existing.to_str().unwrap(),
                "kind": "not-a-kind",
                "name": "Nope",
            }),
        )
        .unwrap_err();
        assert!(err.contains("unknown diagram kind"), "{err}");
        assert_eq!(std::fs::read(&existing).unwrap(), before);

        let framed = dispatch_line(&format!(
            r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"add_diagram","arguments":{}}}}}"#,
            missing_args
        ))
        .unwrap();
        let framed: Value = serde_json::from_str(&framed).unwrap();
        assert_eq!(framed["result"]["isError"], true);
        assert!(!missing.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn add_node_then_layout_persists_coordinates() {
        let dir = temp_dir("layout");
        let path = dir.join("shop.astahrust.json");
        let path_text = path.to_str().unwrap();
        call_tool("create_project", &json!({ "path": path_text, "name": "Shop" })).unwrap();
        let diagram = call_tool(
            "add_diagram",
            &json!({ "path": path_text, "kind": "class", "name": "Model" }),
        )
        .unwrap();
        let diagram_id = diagram["diagram_id"].as_str().unwrap();
        let first = call_tool(
            "add_node",
            &json!({
                "path": path_text,
                "diagram_id": diagram_id,
                "name": "Order",
                "semantic": "class",
                "x": 10.0,
                "y": 20.0,
            }),
        )
        .unwrap();
        call_tool(
            "add_node",
            &json!({
                "path": path_text,
                "diagram_id": diagram_id,
                "name": "Line",
                "semantic": "class",
                "x": 5.0,
                "y": 6.0,
            }),
        )
        .unwrap();
        let loaded = astahrust_project::load_project(&path).unwrap();
        assert_eq!(loaded.diagrams[0].nodes[0].x, 10.0);
        assert_eq!(loaded.diagrams[0].nodes[0].y, 20.0);

        call_tool(
            "layout_diagram",
            &json!({ "path": path_text, "diagram_id": diagram_id }),
        )
        .unwrap();
        let loaded = astahrust_project::load_project(&path).unwrap();
        assert_eq!(loaded.diagrams[0].nodes[0].id, first["node_id"].as_str().unwrap());
        assert_eq!(loaded.diagrams[0].nodes[0].name, "Order");
        assert_eq!(loaded.diagrams[0].nodes[0].x, 0.0);
        assert_eq!(loaded.diagrams[0].nodes[0].y, 0.0);
        assert_eq!(loaded.diagrams[0].nodes[1].x, 220.0);
        assert_eq!(loaded.diagrams[0].nodes[1].y, 0.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
