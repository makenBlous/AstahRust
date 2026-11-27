# Modeling Tool Implementation Plan

> [!WARNING]
> **已作废历史档案（Superseded）**：本文档为初代扁平 v1 MVP 档案，已被零兼容重构规范 [2026-11-27-nextgen-workbench-design.md](../specs/2026-11-27-nextgen-workbench-design.md) 与实施计划 [2026-11-27-nextgen-workbench-plan.md](../plans/2026-11-27-nextgen-workbench-plan.md) 完全取代。严禁按本文档保留或编写任何 v1 兼容代码。

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A local Rust modeling tool whose MCP plugin and xyflow canvas share one JSON project, so an AI can model a Word requirements file and a person can drag and reconnect the result.

**Architecture:** `astahrust-model` owns the version-1 project file. `astahrust-project` loads, saves, imports `.asta`, extracts `.docx` text, and lays out a diagram. `astahrust mcp` exposes those operations over stdio. A Tauri window hosts xyflow against the same JSON. Skills live in `plugin/modeling/SKILL.md`.

**Tech Stack:** Rust workspace, serde_json, Tauri 2, Vite, React, @xyflow/react, stdio MCP.

**Spec:** `docs/superpowers/specs/2026-11-26-modeling-tool-design.md`

## Global Constraints

- Project JSON `version` is `1`.
- Diagram `kind` strings are `DiagramKind::label()` values: `class`, `use-case`, `sequence`, `communication`, `activity`, `state-machine`, `component`, `deployment`, `composite-structure`, `requirement`, `mind-map`, `data-flow`, `entity-relationship`, `timing`, `matrix`.
- Ordinary save must not reset `x`/`y`.
- `.asta` import is one-way into this JSON.
- Do not vendor JRE, Launch4j, RLM, or yFiles.
- Cargo tests: `C:\Users\cimi\.cargo\bin\rustup.exe run stable-x86_64-pc-windows-gnu cargo test -p <package>`
- Node is `D:\make\tools\nodejs`.

## Review Focus

- A second save after a drag must keep the dragged coordinates.
- An unknown diagram kind must fail the MCP call and leave the file unchanged.
- A `.docx` with no `word/document.xml` must return an error, not empty success.
- Deleting a node must delete edges that used it.
- The canvas must open a file written by MCP without a manual schema translation.

## Interfaces

```rust
// crates/model/src/project_file.rs
pub struct ProjectFile { pub version: u32, pub name: String, pub diagrams: Vec<DiagramFile> }
pub struct DiagramFile { pub id: String, pub kind: String, pub name: String, pub nodes: Vec<NodeFile>, pub edges: Vec<EdgeFile> }
pub struct NodeFile { pub id: String, pub name: String, pub semantic: String, pub x: f64, pub y: f64 }
pub struct EdgeFile { pub id: String, pub source: String, pub target: String, pub label: String }

// crates/project/src/store.rs
pub fn create_project(path: &Path, name: &str) -> Result<ProjectFile, ProjectError>;
pub fn load_project(path: &Path) -> Result<ProjectFile, ProjectError>;
pub fn save_project(path: &Path, project: &ProjectFile) -> Result<(), ProjectError>;
pub fn add_diagram(project: &mut ProjectFile, kind: &str, name: &str) -> Result<String, ProjectError>;
pub fn add_node(project: &mut ProjectFile, diagram_id: &str, name: &str, semantic: &str, x: f64, y: f64) -> Result<String, ProjectError>;
pub fn add_edge(project: &mut ProjectFile, diagram_id: &str, source: &str, target: &str, label: &str) -> Result<String, ProjectError>;
pub fn set_label(project: &mut ProjectFile, diagram_id: &str, element_id: &str, kind: &str, label: &str) -> Result<(), ProjectError>;
pub fn delete_element(project: &mut ProjectFile, diagram_id: &str, element_id: &str, kind: &str) -> Result<(), ProjectError>;
pub fn layout_diagram(project: &mut ProjectFile, diagram_id: &str) -> Result<(), ProjectError>;
pub fn extract_docx(path: &Path) -> Result<String, ProjectError>;
```

MCP tool names match those function names. Each mutating tool loads the path, mutates, saves, and returns ids.

## Tasks

- [ ] Task 1: project file store and docx extract (`crates/model`, `crates/project`)
- [ ] Task 2: `astahrust mcp` stdio server (`crates/mcp`, cli subcommand)
- [ ] Task 3: Tauri + xyflow canvas (`apps/canvas`)
- [ ] Task 4: `plugin/modeling/SKILL.md`
