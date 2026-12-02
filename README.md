# AstahRust

**[简体中文](#简体中文) | [English](#english)**

![Rust 2021](https://img.shields.io/badge/Rust-2021-000000?logo=rust)
![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri)
![React 18](https://img.shields.io/badge/React-18-61DAFB?logo=react)
![MCP 2024-11-05](https://img.shields.io/badge/MCP-2024--11--05-4A5568)
![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)

---

<a id="简体中文"></a>

## 简体中文

**AstahRust** 是一款本地优先（Local-First）的软件工程建模桌面工作台与 MCP（Model Context Protocol）协同引擎，基于 **Rust + Tauri v2 + React 18** 构建。它以强类型确定性引擎与原子 JSON 工程为单一真源，打通需求规格解析、分层架构建模、静态几何与语义门禁、代码正逆向工程以及设计-代码四维差距分析，旨在消除 AI 辅助研发中的“黑盒代码漂移”。

### 1. 核心理念

- **桌面工作台 + 确定性引擎 + MCP 智能体协同**：人类工程师在 Tauri v2 桌面端进行可视化审校、拖拽微调（`pinned` 坐标保护）与规则核查；AI Agent 通过标准 stdio JSON-RPC 2.0 MCP 服务执行结构化批量事务（`apply_batch`）与只读查询（`query_project`），双方基于跨进程文件锁与 SHA-256 指纹屏蔽实现无冲突实时同步。
- **单项目正逆向双空间融合**：正向设计模型（`Design`）与 Java + SQL 黑盒逆向现状模型（`Reversed`，挂载于 `90_code_reality`）保存在同一个 `schema_version = 2` 项目文件中，通过自动桥接、四维架构差距分析（`gap_analysis`）与 `80_gap_views` 差距对照图实现持续对齐与治理，而非分裂成两套独立文件。
- **可验证工程门禁取代黑盒生成**：禁止用脆弱的拼接字符串代替语义建模，所有图元布局、连线防穿模、命名规范与需求覆盖率均由确定性 Rust 引擎静态审计。

### 2. 核心功能特性

- **V2 语义 / 视图彻底分离与双语视角**：
  - `astahrust-model` 将语义仓库（包、元素、属性、方法、表列、关系、需求、术语表）与图表投影（坐标、尺寸、折点、显隐）解耦，支持一处修改、全图同步。
  - 支持英文物理命名（`name`）与中文逻辑命名（`logical_name`）分离，工作台支持「逻辑名 | 物理名 | 双语」视图切换。
- **全量 16 种软件工程图与 `L0 ➔ L1 ➔ L2` 分层下钻**：
  - 支持 `class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`、`flowchart` 全部 16 种 `DiagramKind`。
  - 支持多级包树与子图挂载下钻，配合 `L0 ➔ L1 ➔ L2` 三阶脚手架（`preview_scaffold` / `apply_scaffold`）与容器范围框穿透交互。
- **分图种确定性自动布局与静态几何 / 工程门禁**：
  - `astahrust-diagram` 提供按图种定制的自动布局（Sugiyama 分层、时序图二维约束、脑图树形展开等），默认 `preserve_pinned = true` 保护人工锁定节点，支持自包含工程矢量 **SVG** 与标准 **Mermaid** 导出。
  - `astahrust-project` 内置 **17 项静态校验规则码**，涵盖：
    - 需求与术语溯源：`SRC-UNMAPPED-01`、`REQ-OPEN-01`、`REQ-UNCOV-01`、`REQ-SHALLOW-02`、`REQ-AC-03`、`DES-ORPHAN-01`、`REV-REQ-01`、`GLS-DRIFT-01`
    - 工程语义：`DFD-BAL-01`、`UML-INT-02`、`ER-FK-03`
    - 图表几何与建模反模式：`LAY-OVERLAP-01`、`LAY-PIERCE-02`、`LAY-CROSS-03`、`MOD-DENSITY-01`、`UML-UC-01`、`UML-DEP-01`
- **结构化需求工程与四级追溯漏斗**：
  - 原生 `zip` + `quick-xml` 解析 `.docx` 与 `.emmx` 文档，输出带稳定编号和词性标注的 `SourceClause`，支持启发式 Abbott OOAD 初稿拆解与四级覆盖漏斗（原文条款 ➔ 确认需求 ➔ 深度语义设计 ➔ 验收标准印证）。
- **单项目双空间融合（`Design ⇄ Reversed`）与代码闭环**：
  - **正向纯代码导出（`export_code`）**：导出纯净 Java 21 包目录与 `.java` 模块（不生成 `pom.xml` / `build.gradle` 构建配置污染）。
  - **双向代码漂移检测与同步（`sync_code`）**：`check` 模式检测代码与模型漂移，`apply` 模式将源码变更原子同步回模型与类图。
  - **Java + SQL 黑盒逆向与差距视图（`reverse-code` / `gap-analysis`）**：按自然迁移版本号演化合并 SQL DDL（`CREATE TABLE` / `ALTER TABLE`），折叠基础设施胶水噪音，生成 `90_code_reality` 与 `80_gap_views` 差距对照图，支持未纳管代码一键纳管转正与原子回滚（`JournalEntry`）。
  - **单任务灰盒契约包（`context_pack`）**：面向编码 Agent 输出聚焦目标需求、关联类图契约、上下游依赖与约束的精简上下文包。

### 3. 系统架构与仓库结构

```mermaid
flowchart LR
    CLI["crates/cli (astahrust)"] --> MCP["crates/mcp (astahrust-mcp)"]
    CLI --> PRJ["crates/project (astahrust-project)"]
    CLI --> DIAG["crates/diagram (astahrust-diagram)"]
    CLI --> MOD["crates/model (astahrust-model)"]
    MCP --> PRJ
    MCP --> DIAG
    MCP --> MOD
    TAURI["apps/canvas/src-tauri (astahrust-desktop)"] --> PRJ
    TAURI --> DIAG
    TAURI --> MOD
    UI["apps/canvas (React 18 + @xyflow/react)"] -->|Tauri IPC| TAURI
    PRJ --> DIAG
    PRJ --> MOD
    DIAG --> MOD
```

| 路径 | 说明 |
| :--- | :--- |
| `crates/model` | `astahrust-model`：V2 核心元模型（`schema_version = 2`）、成员 DSL 解析与引用不变量校验（仅依赖 `serde`） |
| `crates/diagram` | `astahrust-diagram`：节点尺寸估算、分图种自动布局、几何质量审计与矢量 SVG / Mermaid 导出 |
| `crates/project` | `astahrust-project`：跨进程文件锁与原子存盘、批量事务与回滚、`.docx`/`.emmx` 解析、静态规则、Java/SQL 正逆向与差距分析 |
| `crates/mcp` | `astahrust-mcp`：基于 stdio 的换行分隔 JSON-RPC 2.0 MCP 服务端（暴露 10 个 V2 工具） |
| `crates/cli` | `astahrust`：统一 CLI 二进制入口（含 `mcp` 服务及工程校验、布局、导出、正逆向分析子命令） |
| `apps/canvas` | `astahrust-canvas` & `astahrust-desktop`：React 18 + TypeScript + React Flow 前端画布与 Tauri v2 桌面端宿主 |
| `plugin/` | 面向建模与架构治理 Agent 的 18 个专业建模 Skill（用例、类图、时序、状态机、DFD、ER、GoF 设计模式等） |
| `scripts/` | 本地桌面开发启动脚本 `dev.ps1` 与 MCP stdio 调试客户端 `mcp_client.py` |
| `docs/` | 架构设计规范、审计报告、HTML 交互原型与迭代实施计划 |

### 4. 环境要求与快速启动

#### 环境要求

- **Rust 工具链**：Rust `stable`（2021 Edition）
- **Node.js**：Node.js 20+（建议 v22+，用于 `apps/canvas` 前端构建与内置 `node --experimental-strip-types --test` 单测）
- **系统构建依赖**：遵循 [Tauri v2 前置条件](https://tauri.app/start/prerequisites/)（Windows 需 MSVC 或 MinGW-w64 工具链与 WebView2）
- **JDK 21**（可选）：仅在运行 Java 编译验证或扩展 Java 代码生成闭环测试时需要

#### 运行自动化测试

```bash
# 运行核心 Rust workspace 测试（model / diagram / project / mcp / cli）
cargo test -p astahrust-model -p astahrust-diagram -p astahrust-project -p astahrust-mcp -p astahrust

# 运行 Tauri 桌面后端状态与内置演示工程测试
cargo test -p astahrust-desktop

# 安装前端依赖并运行前端单元测试与构建检查
npm --prefix apps/canvas install
npm --prefix apps/canvas test
npm --prefix apps/canvas run build
```

#### 启动桌面端与 Web 预览

项目内置 3 套开箱即用的演示工程（`order-center`、`smart-academic`、`after-sales`），首次启动无需外部文件即可体验完整建模闭环：

```bash
# 方式 A：纯浏览器预览模式（默认监听 http://127.0.0.1:1420）
npm --prefix apps/canvas run dev

# 方式 B：启动 Tauri v2 桌面端开发窗口
npm --prefix apps/canvas run tauri dev

# 方式 C：构建 Tauri v2 桌面端二进制（custom-protocol 特性）
cargo build -p astahrust-desktop --features custom-protocol
```

> Windows 本地若需指定 MinGW / Node 工具链路径，可参考 `scripts/dev.ps1` 通过 `.env` 注入环境变量启动。

### 5. CLI 与 MCP 使用指南

#### CLI 子命令速查（`astahrust`）

```bash
cargo build --bin astahrust
```

| 子命令 | 用途 |
| :--- | :--- |
| `astahrust mcp` | 启动换行分隔 JSON-RPC 2.0 stdio MCP 服务 |
| `astahrust validate <project.json>` | 校验引用不变量、静态规则门禁与四级覆盖率漏斗指标 |
| `astahrust layout <project.json> (<diagram_id> \| --all) [--force] [--no-preserve-pinned]` | 执行分图种确定性自动布局并原子写盘 |
| `astahrust export <project.json> <diagram_id> [--format svg\|mermaid]` | 导出矢量 SVG 或 Mermaid 文本至标准输出 |
| `astahrust docx <file.docx>` | 解析 `.docx` 文档并输出章节、Markdown 与条款 JSON |
| `astahrust export-code <project.json> --out <dir> [--base-package <pkg>] [--package <ids>] [--include-er]` | 从项目模型导出纯净 Java 21 源码目录 |
| `astahrust sync-code <project.json> --src <dir> [--base-package <pkg>] [--package <ids>] [--target-diagram <id>] [--apply]` | 检查或反向同步 Java 代码变更回模型 |
| `astahrust reverse-code <project.json> --src <java_dir> [--sql <sql_dir>] [--base-package <pkg>] [--name <title>] [--max-nodes <n>]` | 从 Java + SQL 代码库黑盒逆向生成或增量刷新 `90_code_reality` |
| `astahrust gap-analysis <project.json> [--rebuild-views]` | 计算 `Design ⇄ Reversed` 架构差距报告并可选重建 `80_gap_views` |
| `astahrust context-pack <project.json> [--req <REQ_CODE_OR_ID>] [--element <EL_ID>] [--query <PKG_OR_KW>]` | 提取单任务灰盒开发契约包 JSON |

#### MCP Client 接入配置

将编译后的 `astahrust`（Windows 下为 `astahrust.exe`）以 `mcp` 子命令接入任意兼容 MCP（协议版本 `2024-11-05`）的 AI 客户端：

```json
{
  "mcpServers": {
    "astahrust": {
      "command": "/absolute/path/to/astahrust",
      "args": ["mcp"]
    }
  }
}
```

也可通过仓库自带脚本快速自测：

```bash
python scripts/mcp_client.py --list-tools
```

#### 10 个 V2 MCP 工具概览

| 工具名 | 职责说明 |
| :--- | :--- |
| `extract_docx` | 解析 `.docx` / `.emmx` 文档，支持 `toc` / `section` / `full` 模式与条款分页切片 |
| `create_project` | 创建空的 `schema_version = 2` 项目工程文件并原子落盘 |
| `query_project` | 按 `scope` 只读查询（`summary`、`packages`、`elements`、`relations`、`diagram`、`sources`、`glossary`、`requirements`、`traceability`、`architecture_overview`、`context_pack`、`enrichment_todo`、`gap_analysis`） |
| `apply_batch` | 提交强类型 `BatchOp` 原子事务（支持 `$ref` 临时变量、`import_docx_source`、`confirm_requirement`、`provision_ooad_member` 等）并记录可回滚日志 |
| `auto_layout` | 对指定图表执行分图种确定性自动布局并原子保存（默认 `preserve_pinned = true`） |
| `validate_project` | 校验项目引用不变量、全量静态规则码并计算四级覆盖率指标 |
| `rollback_journal` | 将项目工程回滚至指定 `journal_id` 或最近一次批事务执行前的快照 |
| `export_diagram` | 将指定图表导出为矢量 `svg` 或 `mermaid` 文本 |
| `export_code` | 从模型导出纯净 Java 21 包目录与 `.java` 模块 |
| `sync_code` | 支持 `check`（漂移检测）、`apply`（增量同步回模型）与 `reverse`（Java + SQL 黑盒逆向建模） |

### 6. 设计文档与工程演进

- 下一代工作台设计规范：[docs/superpowers/specs/2026-11-27-nextgen-workbench-design.md](docs/superpowers/specs/2026-11-27-nextgen-workbench-design.md)
- 初代建模工具架构规范：[docs/superpowers/specs/2026-11-26-modeling-tool-design.md](docs/superpowers/specs/2026-11-26-modeling-tool-design.md)
- Tauri v2 规范对标与审计报告：[docs/research/tauri2-and-legacy-audit.md](docs/research/tauri2-and-legacy-audit.md)
- 前端交互视觉原型：[docs/prototypes/workbench-preview.html](docs/prototypes/workbench-preview.html)
- Agent 建模技能库：[plugin/](plugin/)（共 18 组建模、工程治理与设计模式规范）

### 7. 开源协议

本项目基于 [MIT License](LICENSE) 开源。

---

<a id="english"></a>

## English

**AstahRust** is a local-first software engineering modeling desktop workbench and MCP (Model Context Protocol) collaboration engine built with **Rust + Tauri v2 + React 18**. Driven by a strongly typed deterministic engine and an atomic JSON single source of truth, it unifies requirements parsing, hierarchical architecture modeling, static geometry/semantic gates, bidirectional Java + SQL code engineering, and design-vs-code gap analysis to eliminate black-box code drift in AI-assisted development.

### 1. Core Philosophy

- **Desktop IDE + Deterministic Engine + MCP Agent Collaboration**: Human engineers visually inspect diagrams, fine-tune layouts (`pinned` node protection), and audit rules inside the Tauri v2 workbench, while AI agents execute structured atomic batch transactions (`apply_batch`) and scoped read-only queries (`query_project`) over stdio JSON-RPC 2.0 MCP. Both sides stay conflict-free via cross-process file locking and SHA-256 fingerprint suppression.
- **Single-Project Dual-Space Fusion (`Design ⇄ Reversed`)**: Forward design models (`Design`) and reverse-engineered Java + SQL code reality models (`Reversed`, mounted under `90_code_reality`) coexist inside the same `schema_version = 2` project file. Auto-bridging, 4-dimensional gap analysis (`gap_analysis`), and visual diff diagrams (`80_gap_views`) keep design and implementation continuously aligned.
- **Verifiable Engineering Gates Over String Concatenation**: Replaces brittle text-concatenation modeling with strongly typed semantic metamodels, deterministic layout routing, and static audit rules.

### 2. Key Capabilities

- **V2 Semantic / Presentation Separation & Bilingual Views**:
  - `astahrust-model` decouples semantic definitions (packages, elements, attributes, operations, table columns, relations, requirements, glossary terms) from diagram presentations (coordinates, dimensions, waypoints, member filters), keeping all diagrams synchronized when a semantic item changes.
  - Separates physical identifiers (`name`) from localized logical labels (`logical_name`), supporting live switching between Logical, Physical, and Bilingual display modes.
- **All 16 Software Engineering Diagram Kinds & `L0 ➔ L1 ➔ L2` Drill-Down**:
  - Supports all 16 `DiagramKind` variants: `class`, `use-case`, `sequence`, `communication`, `activity`, `state-machine`, `component`, `deployment`, `composite-structure`, `requirement`, `mind-map`, `data-flow`, `entity-relationship`, `timing`, `matrix`, and `flowchart`.
  - Provides nested package trees, element-to-subdiagram drill-down, a 3-stage `L0 ➔ L1 ➔ L2` modeling scaffold (`preview_scaffold` / `apply_scaffold`), and border-only container hit testing for seamless canvas panning.
- **Deterministic Auto-Layout & Static Geometry / Engineering Gates**:
  - `astahrust-diagram` implements diagram-aware deterministic layout algorithms (Sugiyama layered routing, 2D sequence constraints, radial/tree mind-map layout) with `preserve_pinned = true` support, plus self-contained **SVG** and standard **Mermaid** export.
  - `astahrust-project` enforces **17 static rule codes**:
    - Requirements & Glossary Traceability: `SRC-UNMAPPED-01`, `REQ-OPEN-01`, `REQ-UNCOV-01`, `REQ-SHALLOW-02`, `REQ-AC-03`, `DES-ORPHAN-01`, `REV-REQ-01`, `GLS-DRIFT-01`
    - Engineering Semantics: `DFD-BAL-01`, `UML-INT-02`, `ER-FK-03`
    - Diagram Geometry & Modeling Anti-Patterns: `LAY-OVERLAP-01`, `LAY-PIERCE-02`, `LAY-CROSS-03`, `MOD-DENSITY-01`, `UML-UC-01`, `UML-DEP-01`
- **Structured Requirements Engineering & 4-Level Traceability Funnel**:
  - Parses `.docx` and `.emmx` files natively via `zip` + `quick-xml` into stably coded, POS-annotated `SourceClause` items, supporting heuristic Abbott OOAD extraction and a 4-level traceability funnel (Source Clauses ➔ Confirmed Requirements ➔ Deep Semantic Design ➔ Verified Acceptance Criteria).
- **Dual-Space Governance (`Design ⇄ Reversed`) & Code Loop**:
  - **Pure Java 21 Export (`export_code`)**: Exports clean Java 21 package trees and `.java` modules without polluting output directories with `pom.xml` or `build.gradle`.
  - **Bidirectional Code Drift & Sync (`sync_code`)**: Detects structural drift (`check`), atomically syncs Java changes back into models and class diagrams (`apply`), and performs full Java + SQL black-box reverse engineering (`reverse`).
  - **Java + SQL Reverse Engineering & Gap Views (`reverse-code` / `gap-analysis`)**: Evolves and merges SQL DDL migrations in natural version order (`CREATE TABLE` / `ALTER TABLE`), folds infrastructure noise, builds `90_code_reality` + `80_gap_views`, and supports one-click promotion of shadow code into design with atomic `JournalEntry` rollback.
  - **Task-Scoped Contract Bundles (`context_pack`)**: Extracts concise gray-box engineering context packs (target requirements, class contracts, upstream/downstream dependencies, and constraints) for coding agents.

### 3. Architecture & Repository Layout

```mermaid
flowchart LR
    CLI["crates/cli (astahrust)"] --> MCP["crates/mcp (astahrust-mcp)"]
    CLI --> PRJ["crates/project (astahrust-project)"]
    CLI --> DIAG["crates/diagram (astahrust-diagram)"]
    CLI --> MOD["crates/model (astahrust-model)"]
    MCP --> PRJ
    MCP --> DIAG
    MCP --> MOD
    TAURI["apps/canvas/src-tauri (astahrust-desktop)"] --> PRJ
    TAURI --> DIAG
    TAURI --> MOD
    UI["apps/canvas (React 18 + @xyflow/react)"] -->|Tauri IPC| TAURI
    PRJ --> DIAG
    PRJ --> MOD
    DIAG --> MOD
```

| Path | Description |
| :--- | :--- |
| `crates/model` | `astahrust-model`: V2 core metamodel (`schema_version = 2`), member DSL parser, and invariant validator (`serde`-only) |
| `crates/diagram` | `astahrust-diagram`: Node sizing, diagram-specific auto-layout, geometry audit, and SVG / Mermaid exporters |
| `crates/project` | `astahrust-project`: Cross-process file locking, atomic JSON persistence, batch transactions/rollback, `.docx`/`.emmx` extraction, static rules, Java/SQL forward & reverse engineering, and gap analysis |
| `crates/mcp` | `astahrust-mcp`: Newline-delimited stdio JSON-RPC 2.0 MCP server exposing 10 V2 tools |
| `crates/cli` | `astahrust`: Unified CLI binary (`mcp`, `validate`, `layout`, `export`, `docx`, code sync/reverse, gap analysis, and context pack) |
| `apps/canvas` | `astahrust-canvas` & `astahrust-desktop`: React 18 + TypeScript + React Flow frontend and Tauri v2 desktop host |
| `plugin/` | 18 modeling and architecture governance Skills for AI agents (use case, class, sequence, state machine, DFD, ER, GoF patterns, etc.) |
| `scripts/` | Local desktop launcher (`dev.ps1`) and MCP stdio driver (`mcp_client.py`) |
| `docs/` | Architecture design specifications, audit reports, HTML UI prototypes, and implementation plans |

### 4. Prerequisites & Quick Start

#### Prerequisites

- **Rust Toolchain**: Rust `stable` (2021 Edition)
- **Node.js**: Node.js 20+ (v22+ recommended for `apps/canvas` builds and `node --experimental-strip-types --test`)
- **System Dependencies**: [Tauri v2 Prerequisites](https://tauri.app/start/prerequisites/) (MSVC or MinGW-w64 + WebView2 on Windows)
- **JDK 21** *(Optional)*: Needed only if compiling exported Java modules externally

#### Running Tests

```bash
# Run core Rust workspace tests (model / diagram / project / mcp / cli)
cargo test -p astahrust-model -p astahrust-diagram -p astahrust-project -p astahrust-mcp -p astahrust

# Run Tauri desktop backend state & built-in demo tests
cargo test -p astahrust-desktop

# Install frontend dependencies and run unit tests & build check
npm --prefix apps/canvas install
npm --prefix apps/canvas test
npm --prefix apps/canvas run build
```

#### Launching Desktop Workbench & Web Preview

Three built-in demo projects (`order-center`, `smart-academic`, and `after-sales`) are embedded out of the box—no external project file is required on first launch:

```bash
# Option A: Browser-only preview mode (http://127.0.0.1:1420)
npm --prefix apps/canvas run dev

# Option B: Launch Tauri v2 desktop development window
npm --prefix apps/canvas run tauri dev

# Option C: Build Tauri v2 desktop binary (custom-protocol feature)
cargo build -p astahrust-desktop --features custom-protocol
```

> On Windows, if you manage MinGW/Node paths via `.env`, you can launch with `scripts/dev.ps1`.

### 5. CLI & MCP Guide

#### CLI Subcommands (`astahrust`)

```bash
cargo build --bin astahrust
```

| Subcommand | Purpose |
| :--- | :--- |
| `astahrust mcp` | Start newline-delimited JSON-RPC 2.0 stdio MCP server |
| `astahrust validate <project.json>` | Validate reference invariants, static rules, and 4-level traceability metrics |
| `astahrust layout <project.json> (<diagram_id> \| --all) [--force] [--no-preserve-pinned]` | Run deterministic auto-layout and save atomically |
| `astahrust export <project.json> <diagram_id> [--format svg\|mermaid]` | Export SVG or Mermaid text to stdout |
| `astahrust docx <file.docx>` | Extract structured sections, Markdown, and clauses from `.docx` |
| `astahrust export-code <project.json> --out <dir> [--base-package <pkg>] [--package <ids>] [--include-er]` | Export pure Java 21 source modules |
| `astahrust sync-code <project.json> --src <dir> [--base-package <pkg>] [--package <ids>] [--target-diagram <id>] [--apply]` | Check Java code drift or sync changes back to model |
| `astahrust reverse-code <project.json> --src <java_dir> [--sql <sql_dir>] [--base-package <pkg>] [--name <title>] [--max-nodes <n>]` | Reverse-engineer Java + SQL codebase into `90_code_reality` |
| `astahrust gap-analysis <project.json> [--rebuild-views]` | Compute `Design ⇄ Reversed` gap report and optionally rebuild `80_gap_views` |
| `astahrust context-pack <project.json> [--req <REQ_CODE_OR_ID>] [--element <EL_ID>] [--query <PKG_OR_KW>]` | Extract task-scoped gray-box contract JSON |

#### MCP Client Configuration

Configure the compiled `astahrust` binary with the `mcp` subcommand in any MCP-compatible client (protocol `2024-11-05`):

```json
{
  "mcpServers": {
    "astahrust": {
      "command": "/absolute/path/to/astahrust",
      "args": ["mcp"]
    }
  }
}
```

You can also inspect tools directly with the included driver script:

```bash
python scripts/mcp_client.py --list-tools
```

#### 10 V2 MCP Tools

| Tool | Responsibility |
| :--- | :--- |
| `extract_docx` | Parse `.docx` / `.emmx` documents with `toc`, `section`, or `full` modes and paginated clauses |
| `create_project` | Create an empty `schema_version = 2` project JSON file atomically |
| `query_project` | Read-only scoped query (`summary`, `packages`, `elements`, `relations`, `diagram`, `sources`, `glossary`, `requirements`, `traceability`, `architecture_overview`, `context_pack`, `enrichment_todo`, `gap_analysis`) |
| `apply_batch` | Commit strongly typed `BatchOp` transactions (with `$ref` variables, `import_docx_source`, `confirm_requirement`, `provision_ooad_member`, etc.) with rollback journal |
| `auto_layout` | Run diagram-specific deterministic layout and save atomically (`preserve_pinned = true` by default) |
| `validate_project` | Validate invariants, static rules, and 4-level traceability metrics |
| `rollback_journal` | Roll back project state to a specified `journal_id` or the latest batch entry |
| `export_diagram` | Export a diagram as self-contained vector `svg` or `mermaid` text |
| `export_code` | Export clean Java 21 package directories and `.java` modules |
| `sync_code` | Run drift checks (`check`), sync Java changes to model (`apply`), or reverse-engineer Java + SQL (`reverse`) |

### 6. Design Docs & Skills

- Next-gen Workbench Design Spec: [docs/superpowers/specs/2026-11-27-nextgen-workbench-design.md](docs/superpowers/specs/2026-11-27-nextgen-workbench-design.md)
- Core Modeling Tool Spec: [docs/superpowers/specs/2026-11-26-modeling-tool-design.md](docs/superpowers/specs/2026-11-26-modeling-tool-design.md)
- Tauri v2 & Legacy Audit Report: [docs/research/tauri2-and-legacy-audit.md](docs/research/tauri2-and-legacy-audit.md)
- Interactive UI Prototype: [docs/prototypes/workbench-preview.html](docs/prototypes/workbench-preview.html)
- Agent Modeling Skills: [plugin/](plugin/) (18 structured modeling, governance, and design pattern skills)

### 7. License

Licensed under the [MIT License](LICENSE).
