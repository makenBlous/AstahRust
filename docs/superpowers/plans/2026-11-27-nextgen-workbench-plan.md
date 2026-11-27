# AstahRust 下一代建模工作台重构实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 以零兼容彻底重构的方式，构建基于 `schema_version = 2` 双层语义-视图模型、事务化 MCP 服务、分图种自动布局引擎与 Tauri v2 + React/@xyflow/react 桌面工作台的下一代 AI+人类双向协同建模软件。

**Architecture:** 根目录统一 Cargo Workspace 管理 `crates/{model, project, diagram, mcp, cli}` 与 `apps/canvas/src-tauri`；`crates/model` 独占权威 `ProjectDocument`（一等公民需求与术语基线 + 语义仓库 + 视图投影 + 变更日志）与全量引用不变量校验；`crates/project` 负责跨进程文件锁、原子 JSON 读写、批量事务/回滚、基于 `quick-xml` 的结构化 `.docx` 与文本切片提取、四级追溯覆盖率计算及正反向规则校验；`crates/diagram` 提供分图种布局（Sugiyama / 时序 / 树形，支持 `pinned` 增量保护）与导出；`crates/mcp` 与 `apps/canvas` 共用底层原子写盘，桌面端通过 `notify` + `app.emit` 实时同步外部 Agent 变更。

**Tech Stack:** Rust (edition 2021), serde / serde_json, quick-xml, zip, sha2, fs2, notify, Tauri v2 (`tauri::State`, `tauri::menu`, `tauri-plugin-dialog`, `tauri-plugin-fs`), React 18, TypeScript 5.7, Vite 6, `@xyflow/react` 12.

**Spec:** [2026-11-27-nextgen-workbench-design.md](../specs/2026-11-27-nextgen-workbench-design.md)

## Global Constraints

- Windows 构建与测试环境前置指令：`$env:PATH = "D:\make\tools\winlibs\mingw64\bin;D:\make\tools\nodejs;C:\Users\cimi\.cargo\bin;" + $env:PATH` 与 `$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"`。
- 项目持久化唯一权威版本号 `SCHEMA_VERSION = 2`；严禁编写任何读取或迁移 `version: 1` 扁平 JSON 或 `.asta` 二进制的代码。
- 彻底删除 `.asta` 逆向模块（`archive.rs`、`inventory.rs`、`graph.rs`、`ser.rs`）及一切 JRE/OSGi/Launch4j/yFiles 残留配置。
- 仅支持清爽独立的多项目会话切换，**禁止**实现跨项目只读引用。
- 15 种 `DiagramKind::label()` 保持准确字符串：`class`, `use-case`, `sequence`, `communication`, `activity`, `state-machine`, `component`, `deployment`, `composite-structure`, `requirement`, `mind-map`, `data-flow`, `entity-relationship`, `timing`, `matrix`。
- 前端禁止重新实现领域校验、ID 生成、轮询（`setInterval`）或假网格布局；严格遵守顶栏 38px 零新增按钮铁律；所有桌面 UI、错误提示与 17 篇 Skills 文本统一使用规范简体中文（保留标准英文标识符与技术术语）。
- `apps/canvas/src-tauri` 必须作为根 Cargo Workspace 成员构建，启用严格 CSP 与最小 `capabilities`。

## Review Focus

- **ID 永不复用与双层删除语义隔离**：删除节点或元素后再次新增必须依靠 `next_seq` 保持 ID 全局唯一；`Delete` 仅移除当前图上的 `NodePresentation`，而 `Ctrl+Delete` 必须级联清理语义元素及其在所有图上的投影、关系与 `AcceptanceCriterion` 绑定。（覆盖于 **Task 2**、**Task 6**）
- **需求基线与溯源引用强不变量**：悬空的 `SemanticElement.requirement_ids`、`RequirementSpec.source_clause_ids`、`RequirementSpec.ooad`（`OoadObjectRef.element_id` / `OoadMemberRef.target_element_id`）、`AcceptanceCriterion.verified_by_element_ids` / `verified_by_relation_ids` 以及重复的 `RequirementSpec.code` 必须被 `validate_invariants()` 严格拒绝。（覆盖于 **Task 2**、**Task 3**）
- **四级覆盖率、4 列核对与正反向静态规则码自洽**：`compute_traceability` 必须准确区分 `FullLoop` / `Shallow` / `Uncovered` 并输出四级指标与 4 列核对结构（`flow_elements` / `model_db_elements` / `missing_ooad_members`）；`validate_rules` 必须准确命中与消解 `DFD-BAL-01`、`UML-INT-02`、`ER-FK-03`、`SRC-UNMAPPED-01`、`REQ-OPEN-01`、`REQ-UNCOV-01`、`REQ-SHALLOW-02`、`REQ-AC-03`、`DES-ORPHAN-01`、`GLS-DRIFT-01`。（覆盖于 **Task 3**、**Task 5**、**Task 7**）
- **自写回环屏蔽与人类拖拽坐标保护**：桌面端写入触发的 `notify` 事件必须通过 SHA-256 指纹去重静默忽略；外部或手工执行 `auto_layout(..., preserve_pinned=true)` 不得覆盖已被人类拖拽置为 `pinned = true` 的节点坐标。（覆盖于 **Task 3**、**Task 4**、**Task 6**）
- **残缺 `.docx` 与复杂 XML 实体解析**：缺失 `word/document.xml` 的 ZIP 或纯坏文件必须返回明确 `DocxError`；包含 `&apos;`、十六进制/十进制实体（`&#x4E2D;`、`&#38;`）、表格与多级标题段落的 `.docx` 必须无损输出换行、Markdown 结构及带稳定 `SRC-xx` 锚点的 `SourceClause`。（覆盖于 **Task 3**）
- **`apply_batch` 事务原子性与 `$ref` 解析失败保护**：批处理内只要任意一条操作出现未知 `$ref`、未知 `DiagramKind` 或构成包/子图循环引用，磁盘上的原项目 JSON 必须保持字节级完全不变，且不产生脏 `JournalEntry`。（覆盖于 **Task 3**、**Task 5**）
- **多独立项目会话隔离与路径安全**：桌面端同时打开项目 A 与项目 B 时，切换或编辑项目 A 不得污染项目 B 状态，未通过会话打开授权的路径不得被前端 Command 直接读写。（覆盖于 **Task 6**、**Task 7**）

---

### Task 1: 统一 Cargo Workspace 底座与清退全部逆向/v1 遗产代码

**Files:**
- Delete: `crates/project/src/archive.rs`
- Delete: `crates/project/src/inventory.rs`
- Delete: `crates/project/src/graph.rs`
- Delete: `crates/project/src/ser.rs`
- Delete: `crates/model/src/project_file.rs`
- Delete: `apps/canvas/src-tauri/Cargo.lock`
- Delete: `apps/canvas/src/project.ts`
- Delete: `apps/canvas/src/project.test.ts`
- Delete: `apps/canvas/sample-project.json`
- Modify: `Cargo.toml`
- Modify: `.env.example`
- Modify: `scripts/dev.ps1`
- Modify: `apps/canvas/src-tauri/Cargo.toml`
- Modify: `apps/canvas/vite.config.ts`
- Modify: `apps/canvas/package.json`
- Modify: `crates/model/src/lib.rs`, `crates/project/src/lib.rs`, `crates/diagram/src/lib.rs`, `crates/mcp/src/lib.rs`, `crates/cli/src/main.rs`（移除对已删除模块的引用，保持 workspace 可编译）

**Interfaces:**
- Consumes: 无（基础工程清理任务）
- Produces: 统一的根 `Cargo.toml`（包含 `crates/*` 与 `apps/canvas/src-tauri`）、精简的 workspace 共享依赖声明，以及零逆向/v1 遗留的干净目录树。

- [ ] **Step 1: 删除全部指定逆向与 v1 遗产文件**

删除清单：`crates/project/src/archive.rs`、`crates/project/src/inventory.rs`、`crates/project/src/graph.rs`、`crates/project/src/ser.rs`、`crates/model/src/project_file.rs`、`apps/canvas/src-tauri/Cargo.lock`、`apps/canvas/src/project.ts`、`apps/canvas/src/project.test.ts`、`apps/canvas/sample-project.json`。

- [ ] **Step 2: 升级根 `Cargo.toml` 与 `apps/canvas/src-tauri/Cargo.toml`**

在根 `Cargo.toml` 中将 `members` 扩展为 `["crates/model", "crates/project", "crates/diagram", "crates/mcp", "crates/cli", "apps/canvas/src-tauri"]`，定义 `[workspace.dependencies]`（`serde`, `serde_json`, `quick-xml`, `zip`, `sha2`, `fs2`, `notify`, `chrono`）。删除 `apps/canvas/src-tauri/Cargo.toml` 中的 `[workspace]` 空表，将其 `package.name` 从 `"astahrust"` 重命名为 `"astahrust-desktop"`（避免与 `crates/cli` 的 `astahrust` 包重名冲突），改为引用 workspace 依赖并添加 `tauri-plugin-fs = "2"`、`notify`、`sha2`、`astahrust-diagram`。

- [ ] **Step 3: 清理 `.env.example`、`scripts/dev.ps1`、`apps/canvas/vite.config.ts` 与 `package.json`**

移除 `.env.example` 与 `scripts/dev.ps1` 中的 `JAVA_HOME`、`ASTAHRUST_UI`、`ASTAHRUST_PROJECT`。将 `apps/canvas/vite.config.ts` 迁移至 `TAURI_ENV_DEBUG`、`TAURI_ENV_PLATFORM` 并设置 `base: './'`；在 `apps/canvas/package.json` 添加 `@tauri-apps/plugin-fs` 与标准 `"test"` 脚本。

- [ ] **Step 4: 清理 `crates/*` 与 `src-tauri/src/lib.rs` 中失效模块的 `mod`/`use` 引用使其进入干净桩状态**

移除所有对 `archive`、`inventory`、`graph`、`ser`、`project_file`、`open_asta`、`read_plugins`、`apply_env_file` 的引用，使 workspace 各 crate 保持最小可编译骨架。

- [ ] **Step 5: 验证统一 Workspace 编译与文件清退结果**

Run:
```powershell
$env:PATH = "D:\make\tools\winlibs\mingw64\bin;D:\make\tools\nodejs;C:\Users\cimi\.cargo\bin;" + $env:PATH
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
cargo check --workspace
```
Expected: 退出码 `0`，无未解析模块报错；`crates/project/src/{archive,inventory,graph,ser}.rs` 与 `apps/canvas/src-tauri/Cargo.lock` 均不存在。

- [ ] **Step 6: Commit**

```bash
git add -A
git commit -m "chore: unify cargo workspace and remove legacy asta/v1 files"
```

---

### Task 2: 在 `crates/model` 实现 `schema_version = 2` 双层权威领域模型与引用不变量校验

**Files:**
- Create: `crates/model/src/schema.rs`
- Create: `crates/model/src/dsl.rs`
- Create: `crates/model/src/validation.rs`
- Modify: `crates/model/src/lib.rs`
- Test: `crates/model/tests/model_invariants.rs`

**Interfaces:**
- Consumes: `serde`, `serde_json`
- Produces:
  - `pub const SCHEMA_VERSION: u32 = 2;`
  - Spec 第 5 节全部公开结构体与枚举：`ProjectDocument`, `PackageNode`, `SourceFormat`, `ClauseKind`, `PosKind`, `ClauseAnnotation`, `SourceClause`, `SourceDocument`, `GlossaryTerm`, `RequirementCategory`, `RequirementPriority`, `RequirementStatus`, `AcceptanceCriterion`, `OoadObjectRef`, `OoadMemberKind`, `OoadMemberRef`, `OoadMetric`, `OoadExtraction`, `ProvisionOoadMember`, `RequirementSpec`, `SemanticKind`, `Visibility`, `AttributeDef`, `ParameterDef`, `OperationDef`, `ColumnDef`, `StateBehaviors`, `SemanticElement`（含 `requirement_ids: Vec<String>`）, `RelationKind`, `ErCardinality`, `RelationEnd`, `SemanticRelation`, `DiagramKind`, `DiagramLevel`, `ErDisplayMode`, `EdgeRouteStyle`, `Point2D`, `DiagramDocument`, `NodeViewOptions`, `NodePresentation`, `EdgePresentation`, `JournalActor`, `JournalEntry`, `ValidationSeverity`, `ValidationIssue`
  - Spec 第 5.4 节只读追溯诊断结构：`TraceabilityConclusion`, `CoverageMetrics`, `TraceElementRef`, `MissingOoadMember`, `TraceabilityRow`, `TraceabilityReport`
  - `ProjectDocument::new(id: impl Into<String>, name: impl Into<String>, description: impl Into<String>) -> Self`
  - `ProjectDocument::allocate_id(&mut self, prefix: &str) -> String`
  - `ProjectDocument::validate_invariants(&self) -> Result<(), Vec<String>>`
  - `ProjectDocument::delete_element_cascade(&mut self, element_id: &str) -> bool`
  - `ProjectDocument::remove_node_from_diagram(&mut self, diagram_id: &str, node_id: &str) -> bool`
  - `ProjectDocument::provision_ooad_member(&mut self, op: &ProvisionOoadMember) -> Result<(), String>`
  - `pub enum ParsedMember { Attribute(AttributeDef), Operation(OperationDef) }`
  - `pub fn parse_member_dsl(input: &str) -> Result<ParsedMember, String>`

- [ ] **Step 1: 编写失败的领域不变量与成员 DSL 单元测试**

Create `crates/model/tests/model_invariants.rs`:
```rust
use astahrust_model::{
    parse_member_dsl, AcceptanceCriterion, ClauseAnnotation, ClauseKind, DiagramDocument,
    DiagramKind, DiagramLevel, NodePresentation, OoadExtraction, OoadMemberKind, OoadMemberRef,
    OoadMetric, OoadObjectRef, PackageNode, ParsedMember, PosKind, ProjectDocument,
    RequirementCategory, RequirementPriority, RequirementSpec, RequirementStatus, SemanticElement,
    SemanticKind, SourceClause, SourceDocument, SourceFormat, Visibility, SCHEMA_VERSION,
};

#[test]
fn diagram_kind_supports_all_fifteen_labels_roundtrip() {
    assert_eq!(DiagramKind::ALL.len(), 15);
    for kind in DiagramKind::ALL {
        assert_eq!(DiagramKind::parse(kind.label()), Some(*kind));
    }
}

#[test]
fn allocate_id_never_reuses_deleted_sequence_and_cascade_deletes_cross_diagram_views() {
    let mut doc = ProjectDocument::new("proj-1", "Test", "");
    let cls_id = doc.allocate_id("el");
    let d1_id = doc.allocate_id("diag");
    let d2_id = doc.allocate_id("diag");

    doc.elements.insert(
        cls_id.clone(),
        SemanticElement::minimal(cls_id.clone(), SemanticKind::Class, "Order"),
    );
    let n1 = doc.allocate_id("node");
    let n2 = doc.allocate_id("node");
    doc.diagrams.insert(d1_id.clone(), DiagramDocument::empty(&d1_id, DiagramKind::Class, "D1", DiagramLevel::L1));
    doc.diagrams.insert(d2_id.clone(), DiagramDocument::empty(&d2_id, DiagramKind::Sequence, "D2", DiagramLevel::L1));
    doc.diagrams.get_mut(&d1_id).unwrap().nodes.push(NodePresentation::for_element(&n1, &cls_id, "class", 10.0, 20.0));
    doc.diagrams.get_mut(&d2_id).unwrap().nodes.push(NodePresentation::for_element(&n2, &cls_id, "lifeline", 30.0, 40.0));

    assert_eq!(doc.schema_version, SCHEMA_VERSION);
    assert!(doc.validate_invariants().is_ok());

    // 仅从 D1 移除视图，语义实体与 D2 必须保留
    assert!(doc.remove_node_from_diagram(&d1_id, &n1));
    assert!(doc.elements.contains_key(&cls_id));
    assert_eq!(doc.diagrams[&d2_id].nodes.len(), 1);

    // 新增节点 ID 不得复用 n1
    let n3 = doc.allocate_id("node");
    assert_ne!(n3, n1);
    assert_ne!(n3, n2);

    // 彻底级联删除语义元素，D2 视图同步消失
    assert!(doc.delete_element_cascade(&cls_id));
    assert!(doc.diagrams[&d2_id].nodes.is_empty());
}

#[test]
fn validate_invariants_rejects_package_cycle_diagram_cycle_and_dangling_node_ref() {
    let mut doc = ProjectDocument::new("proj-2", "Cycle", "");
    doc.packages.push(PackageNode { id: "p1".into(), name: "A".into(), parent_id: Some("p2".into()) });
    doc.packages.push(PackageNode { id: "p2".into(), name: "B".into(), parent_id: Some("p1".into()) });
    let mut d1 = DiagramDocument::empty("d1", DiagramKind::UseCase, "L0", DiagramLevel::L0);
    d1.parent_diagram_id = Some("d2".into());
    d1.nodes.push(NodePresentation::for_element("n1", "el-missing", "use-case", 0.0, 0.0));
    let mut d2 = DiagramDocument::empty("d2", DiagramKind::Sequence, "L1", DiagramLevel::L1);
    d2.parent_diagram_id = Some("d1".into());
    doc.diagrams.insert("d1".into(), d1);
    doc.diagrams.insert("d2".into(), d2);

    let err = doc.validate_invariants().unwrap_err();
    assert!(err.iter().any(|m| m.contains("包") || m.contains("cycle")));
    assert!(err.iter().any(|m| m.contains("父子图") || m.contains("parent_diagram_id")));
    assert!(err.iter().any(|m| m.contains("el-missing")));
}

#[test]
fn validate_invariants_rejects_dangling_requirement_ooad_refs_and_duplicate_req_codes() {
    let mut doc = ProjectDocument::new("proj-3", "ReqInv", "");
    doc.source_documents.insert(
        "src-1".into(),
        SourceDocument {
            id: "src-1".into(),
            title: "SRS".into(),
            format: SourceFormat::PlainText,
            raw_path: None,
            imported_at: "2026-11-27T00:00:00Z".into(),
            clauses: vec![SourceClause {
                id: "cl-1".into(),
                code: "SRC-01".into(),
                kind: ClauseKind::Paragraph,
                section: "1".into(),
                text: "用户可取消未支付订单".into(),
                ignored: false,
                annotations: vec![
                    ClauseAnnotation { pos: PosKind::NounObject, phrase: "订单".into() },
                    ClauseAnnotation { pos: PosKind::VerbBehavior, phrase: "取消".into() },
                ],
            }],
        },
    );

    // 1. 悬空 SemanticElement.requirement_ids 必须被拒绝
    let mut el = SemanticElement::minimal("el-1", SemanticKind::Class, "Order");
    el.requirement_ids.push("req-missing".into());
    doc.elements.insert("el-1".into(), el);
    assert!(doc.validate_invariants().is_err());

    // 2. 修复 element，测试悬空 source_clause_ids、悬空 AC 验证引用与悬空 ooad 引用
    doc.elements.get_mut("el-1").unwrap().requirement_ids.clear();
    doc.requirements.insert(
        "req-1".into(),
        RequirementSpec {
            id: "req-1".into(),
            code: "FR-01".into(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "取消订单".into(),
            description: "允许取消未支付订单".into(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: vec!["cl-missing".into()],
            acceptance_criteria: vec![AcceptanceCriterion {
                id: "ac-1".into(),
                code: "AC-01".into(),
                description: "已支付订单不可取消".into(),
                verified_by_element_ids: vec!["el-missing".into()],
                verified_by_relation_ids: vec![],
            }],
            ooad: OoadExtraction {
                objects: vec![OoadObjectRef {
                    term: "订单".into(),
                    target: "Order".into(),
                    kind: SemanticKind::Class,
                    element_id: Some("el-ooad-missing".into()),
                }],
                behaviors: vec![OoadMemberRef {
                    term: "取消".into(),
                    member_dsl: "+ cancel(): void".into(),
                    target_element_id: Some("el-member-missing".into()),
                    member_name: "cancel".into(),
                    kind: OoadMemberKind::Method,
                }],
                attributes: vec![],
                metrics: vec![OoadMetric { label: "响应".into(), value: "<200ms".into() }],
            },
            stakeholder: None,
        },
    );
    let err = doc.validate_invariants().unwrap_err();
    assert!(err.iter().any(|m| m.contains("source_clause_ids") || m.contains("cl-missing")));
    assert!(err.iter().any(|m| m.contains("verified_by_element_ids") || m.contains("el-missing")));
    assert!(err.iter().any(|m| m.contains("el-ooad-missing")));
    assert!(err.iter().any(|m| m.contains("el-member-missing")));

    // 3. 修复引用后校验重复 RequirementSpec.code 必须被拒绝
    let req1 = doc.requirements.get_mut("req-1").unwrap();
    req1.source_clause_ids = vec!["cl-1".into()];
    req1.acceptance_criteria[0].verified_by_element_ids = vec!["el-1".into()];
    req1.ooad.objects[0].element_id = Some("el-1".into());
    req1.ooad.behaviors[0].target_element_id = Some("el-1".into());
    doc.elements.get_mut("el-1").unwrap().requirement_ids = vec!["req-1".into()];
    assert!(doc.validate_invariants().is_ok());

    doc.requirements.insert(
        "req-2".into(),
        RequirementSpec {
            id: "req-2".into(),
            code: "FR-01".into(), // 重复 code
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Assumption,
            title: "重复编号".into(),
            description: "".into(),
            probe_dimension: Some("逆向与异常边界".into()),
            gap_note: Some("假设超时自动关闭".into()),
            source_clause_ids: vec!["cl-1".into()],
            acceptance_criteria: vec![],
            ooad: OoadExtraction::default(),
            stakeholder: None,
        },
    );
    let dup_err = doc.validate_invariants().unwrap_err();
    assert!(dup_err.iter().any(|m| m.contains("FR-01")));
}

#[test]
fn parse_member_dsl_parses_visibility_params_and_defaults() {
    match parse_member_dsl("- amountCents: Long = 0").unwrap() {
        ParsedMember::Attribute(a) => {
            assert_eq!(a.visibility, Visibility::Private);
            assert_eq!(a.name, "amountCents");
            assert_eq!(a.data_type, "Long");
            assert_eq!(a.default_value.as_deref(), Some("0"));
        }
        _ => panic!("expected attribute"),
    }
    match parse_member_dsl("+ submit(orderId: String, amount: Decimal): Boolean").unwrap() {
        ParsedMember::Operation(op) => {
            assert_eq!(op.visibility, Visibility::Public);
            assert_eq!(op.name, "submit");
            assert_eq!(op.params.len(), 2);
            assert_eq!(op.return_type, "Boolean");
        }
        _ => panic!("expected operation"),
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p astahrust-model --test model_invariants`
Expected: FAIL（`ProjectDocument` 等符号尚未定义）。

- [ ] **Step 3: 实现 `schema.rs`、`dsl.rs`、`validation.rs` 并导出于 `crates/model/src/lib.rs`**

在 `schema.rs` 定义全部 Spec 第 5 节结构体（含 `PosKind`、`ClauseAnnotation`、`OoadObjectRef`、`OoadMemberKind`、`OoadMemberRef`、`OoadMetric`、`OoadExtraction`、`ProvisionOoadMember` 及第 5.4 节只读追溯结构 `TraceabilityConclusion`、`CoverageMetrics`、`TraceElementRef`、`MissingOoadMember`、`TraceabilityRow`、`TraceabilityReport`）及便捷构造器（`minimal`, `empty`, `for_element`, `DiagramKind::ALL` 与 `parse`/`label`）；在 `validation.rs` 实现 `validate_invariants`（全局 ID 唯一性涵盖 `source_documents`/`clauses`/`glossary`/`requirements`/`acceptance_criteria`/`packages`/`elements`/`relations`/`diagrams`/`nodes`/`edges`、`SourceClause.code` 文档内唯一性、`RequirementSpec.code` 全局唯一性、`source_clause_ids`/`requirement_ids`/`verified_by_element_ids`/`verified_by_relation_ids`/`ooad.objects[].element_id`/`ooad.behaviors[].target_element_id`/`ooad.attributes[].target_element_id` 引用存在性、包环与父子图 `parent_diagram_id` 环检测、`element_id`/`relation_id`/`source_node_id`/`target_node_id` 引用存在性、`schema_version == 2`）；在 `dsl.rs` 实现 `parse_member_dsl`（识别前缀 `+`/`-`/`#`/`~`，含括号识别为 `OperationDef`，否则为 `AttributeDef`）与 `provision_ooad_member` 成员补建辅助（按 `OoadMemberKind` 写入 `attributes`/`operations`/`columns` 并绑定 `requirement_id`）。在 `lib.rs` 实现 `allocate_id`（递增 `next_seq` 直到生成全库未占用的 `<prefix>-<seq>`）、`remove_node_from_diagram`（同步移除关联边）和 `delete_element_cascade`（移除元素、关联关系、清理 `AcceptanceCriterion` 验证引用及全图对应 `NodePresentation`/`EdgePresentation`）。

- [ ] **Step 4: 运行测试验证全部通过**

Run: `cargo test -p astahrust-model`
Expected: PASS（含 15 种 `DiagramKind` 往返解析、不变量检查、包环与父子图环拦截、悬空 `requirement_ids`/`source_clause_ids`/`ooad` 引用与重复 `RequirementSpec.code` 拦截、ID 不复用、双层删除隔离、DSL 解析）。

- [ ] **Step 5: Commit**

```bash
git add crates/model
git commit -m "feat(model): implement schema_version=2 dual-layer model and invariants"
```

---

### Task 3: 在 `crates/project` 实现原子存储、`apply_batch` 事务回滚、结构化 `.docx`/文本切片、四级追溯计算与正反向规则校验

**Files:**
- Create: `crates/project/src/store.rs`
- Create: `crates/project/src/batch.rs`
- Create: `crates/project/src/rules.rs`
- Create: `crates/project/src/traceability.rs`
- Create: `crates/project/src/scaffold.rs`
- Modify: `crates/project/src/docx.rs`
- Modify: `crates/project/src/lib.rs`
- Test: `crates/project/tests/project_store_and_batch.rs`

**Interfaces:**
- Consumes: `astahrust_model::*`, `quick-xml`, `zip`, `sha2`, `fs2`
- Produces:
  - `pub enum ProjectError { Io(std::io::Error), Json(serde_json::Error), InvalidSchema(u32), InvariantViolation(Vec<String>), DocxError(String), NotFound(String), BatchError(String) }`
  - `pub struct DocxSection { pub heading: String, pub level: u8, pub body: String }`
  - `pub struct DocxDocument { pub markdown: String, pub sections: Vec<DocxSection>, pub clauses: Vec<SourceClause> }`
  - `pub fn extract_docx(path: &Path) -> Result<DocxDocument, ProjectError>`
  - `pub fn slice_plain_text_clauses(text: &str) -> Vec<SourceClause>`（自动切分并生成带 `PosKind` 词性标注的 `annotations: Vec<ClauseAnnotation>`）
  - `pub fn draft_requirements_from_clauses(clauses: &[SourceClause]) -> (Vec<GlossaryTerm>, Vec<RequirementSpec>)`（根据切片条款及词性标注生成 OOAD 动名词初稿与待审 `RequirementSpec`）
  - `pub fn create_project(path: &Path, name: &str, description: &str) -> Result<ProjectDocument, ProjectError>`
  - `pub fn load_project(path: &Path) -> Result<ProjectDocument, ProjectError>`
  - `pub fn save_project_atomic(path: &Path, doc: &ProjectDocument) -> Result<String, ProjectError>`
  - `pub enum BatchOp { ... }`（包含 `UpsertSourceDocument`, `DeleteSourceDocument`, `UpsertGlossaryTerm`, `DeleteGlossaryTerm`, `UpsertRequirement`, `ConfirmRequirement`, `DeleteRequirement`, `ProvisionOoadMember`[按 `member_dsl` 补建目标类/表成员并绑定 `requirement_id`] 以及 `Package`/`Element`/`Relation`/`Diagram`/`NodePresentation`/`EdgePresentation` 原子操作，支持 `$ref` 临时变量绑定并在同批次后续操作中引用）
  - `pub struct BatchResult { pub applied_ops: usize, pub created_ids: BTreeMap<String, String>, pub journal_id: String, pub sha256: String }`
  - `pub fn apply_batch_in_memory(doc: &mut ProjectDocument, actor: JournalActor, summary: &str, ops: Vec<BatchOp>) -> Result<BatchResult, ProjectError>`
  - `pub fn apply_batch(path: &Path, actor: JournalActor, summary: &str, ops: Vec<BatchOp>) -> Result<BatchResult, ProjectError>`
  - `pub fn rollback_journal(path: &Path, journal_id: Option<&str>) -> Result<ProjectDocument, ProjectError>`
  - `pub fn compute_traceability(doc: &ProjectDocument) -> TraceabilityReport`（导出自 `traceability.rs`，计算 `CoverageMetrics` 与 4 列 `TraceabilityRow` 含 `flow_elements`、`model_db_elements` 与成员级 `missing_ooad_members`）
  - `scaffold.rs`: `ScaffoldGateCheck`, `ScaffoldStagePreview`, `ScaffoldPreview`, `ScaffoldSelection`, `pub fn preview_three_stage_scaffold(doc: &ProjectDocument) -> ScaffoldPreview`, `pub fn apply_three_stage_scaffold(doc: &mut ProjectDocument, selection: &ScaffoldSelection) -> Result<BatchResult, ProjectError>`
  - `pub fn validate_rules(doc: &ProjectDocument) -> Vec<ValidationIssue>`（全量 10 类静态规则码）

- [ ] **Step 1: 编写失败的原子存储、批处理事务回滚、`.docx` 切片提取、四级追溯与正反向规则校验测试**

Create `crates/project/tests/project_store_and_batch.rs`:
```rust
use std::io::Write;
use astahrust_model::{
    AcceptanceCriterion, ColumnDef, DiagramKind, DiagramLevel, JournalActor, OoadExtraction,
    OoadMemberKind, OoadMemberRef, OoadObjectRef, ProjectDocument, RequirementCategory,
    RequirementPriority, RequirementStatus, SemanticKind, SourceFormat, TraceabilityConclusion,
};
use astahrust_project::{
    apply_batch, apply_batch_in_memory, apply_three_stage_scaffold, compute_traceability,
    create_project, draft_requirements_from_clauses, extract_docx, load_project,
    preview_three_stage_scaffold, rollback_journal, slice_plain_text_clauses, validate_rules,
    BatchOp, ProjectError, ScaffoldSelection,
};

#[test]
fn docx_rejects_missing_document_xml_and_preserves_headings_tables_entities_and_clauses() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.docx");
    {
        let f = std::fs::File::create(&bad).unwrap();
        let mut w = zip::ZipWriter::new(f);
        w.start_file("other.xml", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"<root/>").unwrap();
        w.finish().unwrap();
    }
    assert!(matches!(extract_docx(&bad), Err(ProjectError::DocxError(_))));

    let good = dir.path().join("req.docx");
    {
        let f = std::fs::File::create(&good).unwrap();
        let mut w = zip::ZipWriter::new(f);
        w.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Order &amp; Pay&#x3A; Flow&apos;s</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Field</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Type</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
        </w:body></w:document>"#).unwrap();
        w.finish().unwrap();
    }
    let extracted = extract_docx(&good).unwrap();
    assert!(extracted.markdown.contains("# Order & Pay: Flow's"));
    assert!(extracted.markdown.contains("| Field | Type |"));
    assert_eq!(extracted.sections.len(), 1);
    assert!(extracted.clauses.len() >= 2);
    assert_eq!(extracted.clauses[0].code, "SRC-01");

    let plain_clauses = slice_plain_text_clauses("# 1. 退单\n\n用户可在发货前发起退款申请，响应时间 <200ms。");
    assert_eq!(plain_clauses.len(), 2);
    assert_eq!(plain_clauses[0].code, "SRC-01");
    assert_eq!(plain_clauses[1].code, "SRC-02");
    assert!(!plain_clauses[1].annotations.is_empty());

    let (draft_terms, draft_reqs) = draft_requirements_from_clauses(&plain_clauses);
    assert!(!draft_terms.is_empty() && !draft_reqs.is_empty());
}

#[test]
fn apply_batch_is_atomic_on_invalid_ref_and_supports_rollback() {
    let dir = tempfile::tempdir().unwrap();
    let proj_path = dir.path().join("demo.json");
    create_project(&proj_path, "Demo", "").unwrap();
    let initial_bytes = std::fs::read(&proj_path).unwrap();

    // 包含无效 $ref 的批次必须整体失败且字节级零改动
    let bad_ops = vec![
        BatchOp::UpsertElement {
            ref_id: Some("$order".into()),
            id: None,
            kind: SemanticKind::Class,
            name: "Order".into(),
            logical_name: None,
            package_id: None,
            code: None,
            stereotypes: vec![],
            description: "".into(),
            attributes: vec![],
            operations: vec![],
            columns: vec![],
            enum_literals: vec![],
            state_behaviors: None,
            requirement_ids: vec![],
            agent_added: true,
        },
        BatchOp::CreateDiagram {
            ref_id: Some("$d1".into()),
            id: None,
            kind: DiagramKind::Class,
            name: "Main".into(),
            level: DiagramLevel::L1,
            owner_package_id: None,
            owner_element_id: Some("$nonexistent".into()),
            parent_diagram_id: None,
            agent_added: true,
        },
    ];
    assert!(apply_batch(&proj_path, JournalActor::Agent, "bad", bad_ops).is_err());
    assert_eq!(std::fs::read(&proj_path).unwrap(), initial_bytes);

    // 合法批处理 + 规则校验 + 回滚验证
    let good_ops = vec![
        BatchOp::UpsertElement {
            ref_id: Some("$svc".into()),
            id: None,
            kind: SemanticKind::Service,
            name: "InventoryService".into(),
            logical_name: None,
            package_id: None,
            code: None,
            stereotypes: vec!["«service»".into()],
            description: "".into(),
            attributes: vec![],
            operations: vec![],
            columns: vec![],
            enum_literals: vec![],
            state_behaviors: None,
            requirement_ids: vec![],
            agent_added: true,
        },
    ];
    let res = apply_batch(&proj_path, JournalActor::Agent, "add service", good_ops).unwrap();
    let loaded = load_project(&proj_path).unwrap();
    let issues = validate_rules(&loaded);
    assert!(issues.iter().any(|i| i.code == "UML-INT-02" && !i.resolved));
    assert!(issues.iter().any(|i| i.code == "DES-ORPHAN-01" && !i.resolved));

    let rolled = rollback_journal(&proj_path, Some(&res.journal_id)).unwrap();
    assert!(rolled.elements.is_empty());
    assert!(rolled.journal.is_empty());
}

#[test]
fn compute_traceability_and_requirement_rules_detect_shallow_open_orphan_and_drift() {
    let dir = tempfile::tempdir().unwrap();
    let proj_path = dir.path().join("trace.json");
    create_project(&proj_path, "Trace", "").unwrap();

    let clauses = slice_plain_text_clauses("用户可提交退款申请。\n支付成功后系统自动扣减库存。");
    let c1_id = clauses[0].id.clone();
    let c2_id = clauses[1].id.clone();

    // 阶段 1：写入原文切片、术语（禁用同义词 "退货单"）、FR-01(Confirmed, 仅L0浅层)、BR-01(Assumption, 未覆盖)、以及孤儿漂移设计元素
    apply_batch(
        &proj_path,
        JournalActor::Agent,
        "seed baseline and shallow model",
        vec![
            BatchOp::UpsertSourceDocument {
                ref_id: Some("$src".into()),
                id: None,
                title: "核心交易需求".into(),
                format: SourceFormat::PlainText,
                raw_path: None,
                imported_at: "2026-11-27T00:00:00Z".into(),
                clauses,
            },
            BatchOp::UpsertGlossaryTerm {
                ref_id: Some("$gls".into()),
                id: None,
                term_zh: "退款单".into(),
                term_en: "RefundOrder".into(),
                definition: "用户发起的资金原路退回凭据".into(),
                forbidden_synonyms: vec!["退货单".into()],
            },
            BatchOp::UpsertRequirement {
                ref_id: Some("$fr1".into()),
                id: None,
                code: "FR-01".into(),
                category: RequirementCategory::Functional,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Confirmed,
                title: "提交退款申请".into(),
                description: "允许用户发起退款".into(),
                probe_dimension: None,
                gap_note: None,
                source_clause_ids: vec![c1_id],
                acceptance_criteria: vec![AcceptanceCriterion {
                    id: "ac-1".into(),
                    code: "AC-01".into(),
                    description: "生成待审退款记录".into(),
                    verified_by_element_ids: vec![],
                    verified_by_relation_ids: vec![],
                }],
                ooad: OoadExtraction {
                    objects: vec![OoadObjectRef {
                        term: "退款单".into(),
                        target: "RefundOrder".into(),
                        kind: SemanticKind::Class,
                        element_id: Some("$cls1".into()),
                    }],
                    behaviors: vec![OoadMemberRef {
                        term: "提交退款".into(),
                        member_dsl: "+ submitRefund(): void".into(),
                        target_element_id: Some("$cls1".into()),
                        member_name: "submitRefund".into(),
                        kind: OoadMemberKind::Method,
                    }],
                    attributes: vec![],
                    metrics: vec![],
                },
                stakeholder: Some("买家".into()),
            },
            BatchOp::UpsertRequirement {
                ref_id: Some("$br1".into()),
                id: None,
                code: "BR-01".into(),
                category: RequirementCategory::BusinessRule,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Assumption,
                title: "超时自动审核".into(),
                description: "假设 48h 未处理自动同意".into(),
                probe_dimension: Some("逆向与异常边界".into()),
                gap_note: Some("原文未说明审核超时规则".into()),
                source_clause_ids: vec![],
                acceptance_criteria: vec![],
                ooad: OoadExtraction::default(),
                stakeholder: None,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$uc1".into()),
                id: None,
                kind: SemanticKind::UseCase,
                name: "提交退款".into(),
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$fr1".into()],
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$cls1".into()),
                id: None,
                kind: SemanticKind::Class,
                name: "RefundOrder".into(),
                logical_name: Some("退款单".into()),
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$orphan".into()),
                id: None,
                kind: SemanticKind::Class,
                name: "退货单".into(), // 命中禁用同义词且无 requirement_ids，且未投影
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$ds1".into()),
                id: None,
                kind: SemanticKind::DataStore,
                name: "D1 退款库".into(), // 孤立 DataStore，触发 DFD-BAL-01
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$fr1".into()],
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$tbl1".into()),
                id: None,
                kind: SemanticKind::Table,
                name: "t_refund".into(),
                logical_name: Some("退款表".into()),
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![ColumnDef {
                    name: "order_id".into(),
                    logical_name: Some("订单ID".into()),
                    data_type: "BIGINT".into(),
                    pk: false,
                    fk: true,
                    not_null: true,
                    unique: false,
                    default_value: None,
                }], // fk && !pk && !unique，触发 ER-FK-03
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$fr1".into()],
                agent_added: true,
            },
        ],
    )
    .unwrap();

    let mut doc1 = load_project(&proj_path).unwrap();
    let report1 = compute_traceability(&doc1);
    assert_eq!(report1.metrics.active_clauses, 2);
    assert_eq!(report1.metrics.mapped_clauses, 1); // c2_id 未映射
    assert_eq!(report1.metrics.shallow_requirements, 1);
    assert_eq!(report1.metrics.uncovered_requirements, 1);
    assert_eq!(report1.rows[0].conclusion, TraceabilityConclusion::Shallow);
    assert!(!report1.rows[0].flow_elements.is_empty());
    assert!(!report1.rows[0].model_db_elements.is_empty());
    assert_eq!(report1.rows[0].missing_ooad_members.len(), 1);
    assert_eq!(report1.rows[0].missing_ooad_members[0].member_name, "submitRefund");
    assert_eq!(report1.rows[1].conclusion, TraceabilityConclusion::Uncovered);

    let issues1 = validate_rules(&doc1);
    let codes1: Vec<&str> = issues1.iter().map(|i| i.code.as_str()).collect();
    for expected in [
        "DFD-BAL-01",
        "UML-INT-02",
        "ER-FK-03",
        "SRC-UNMAPPED-01",
        "REQ-OPEN-01",
        "REQ-UNCOV-01",
        "REQ-SHALLOW-02",
        "REQ-AC-03",
        "DES-ORPHAN-01",
        "GLS-DRIFT-01",
    ] {
        assert!(codes1.contains(&expected), "missing rule code {expected}, got {codes1:?}");
    }

    // 阶段 2：验证 ProvisionOoadMember 补建成员并绑定 requirement_id，消除 missing_ooad_members
    let cls_id = report1.rows[0].missing_ooad_members[0].target_element_id.clone().unwrap();
    let req_id = report1.rows[0].requirement_id.clone();
    apply_batch_in_memory(
        &mut doc1,
        JournalActor::Human,
        "provision ooad member",
        vec![BatchOp::ProvisionOoadMember {
            element_id: cls_id.clone(),
            requirement_id: Some(req_id),
            kind: OoadMemberKind::Method,
            member_dsl: "+ submitRefund(): void".into(),
        }],
    )
    .unwrap();
    let report2 = compute_traceability(&doc1);
    assert!(report2.rows[0].missing_ooad_members.is_empty());
    assert!(doc1.elements[&cls_id].operations.iter().any(|op| op.name == "submitRefund"));

    // 阶段 3：验证三阶建模向导预览与生成
    let mut blank = ProjectDocument::new("p-scaf", "ScaffoldDemo", "");
    let preview = preview_three_stage_scaffold(&blank);
    assert!(preview.stages.len() == 3);
    apply_three_stage_scaffold(&mut blank, &ScaffoldSelection::all()).unwrap();
    assert!(!blank.diagrams.is_empty());
    let _ = c2_id;
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p astahrust-project --test project_store_and_batch`
Expected: FAIL（新接口尚未实现）。

- [ ] **Step 3: 实现 `store.rs`、`batch.rs`、`docx.rs`、`traceability.rs`、`scaffold.rs`、`rules.rs` 与 `lib.rs`**

- `store.rs`: 使用 `fs2::FileExt::lock_exclusive` 锁定同目录 `.astahrust.lock` 文件；`load_project` 校验 `schema_version == 2`（拒绝 v1）；`save_project_atomic` 写入同目录临时文件 + `sync_all` + `rename` 并返回 `sha2::Sha256` hex 指纹。
- `batch.rs`: 实现 `apply_batch_in_memory`（在内存克隆副本上执行 `BatchOp` 并以 `HashMap<String, String>` 解析 `$ref` 临时变量），支持 `UpsertSourceDocument`、`DeleteSourceDocument`、`UpsertGlossaryTerm`、`DeleteGlossaryTerm`、`UpsertRequirement`、`ConfirmRequirement`（将 `Assumption`/`Question` 拍板转正为 `Confirmed`）、`DeleteRequirement`（同步清理 `SemanticElement.requirement_ids`）与 **`ProvisionOoadMember`**（按 `member_dsl` 解析补齐目标类/表的 `attributes`/`operations`/`columns` 并绑定 `requirement_id`），先记录 `before_snapshot` 再执行全部操作、跑 `validate_invariants()`、写入 `JournalEntry`；`apply_batch` 加锁并调用 `apply_batch_in_memory` 后原子落盘；`rollback_journal` 根据 `journal_id`（或最后一条）恢复快照并原子落盘。
- `docx.rs`: 使用 `quick-xml` 流式扫描 `word/document.xml`，正确解码全部命名与数值 XML 实体，识别 `w:pStyle` 标题层级（`Heading1..6`）、列表项（`w:numPr`）、`</w:p>` 换行与 `w:tbl`/`w:tr`/`w:tc` Markdown 表格，并同步切片生成带稳定编码 `SRC-01`.. 及启发式词性标注 `annotations` 的 `Vec<SourceClause>`；提供 `slice_plain_text_clauses(text: &str) -> Vec<SourceClause>`（带 `PosKind` 词性标注）与 `draft_requirements_from_clauses(clauses: &[SourceClause])`（生成初稿词条与 OOAD 需求规格）。缺少 `word/document.xml` 返回 `ProjectError::DocxError`。
- `traceability.rs`: 实现 `compute_traceability(doc: &ProjectDocument) -> TraceabilityReport`，归类每条 `RequirementSpec` 关联的 `SemanticElement` 到 4 列核对结构：`flow_elements`（L0 业务入口 + L1 交互/活动流）与 `model_db_elements`（L1 领域结构 + L1/L2 状态与物理表），同步扫描 `ooad.behaviors` / `ooad.attributes` 在目标元素的 `attributes`/`operations`/`columns` 中的落地情况生成 `missing_ooad_members: Vec<MissingOoadMember>`，统计 AC 印证覆盖，判定 `TraceabilityConclusion`（`Uncovered` / `FullLoop` / `Shallow`），并计算四级 `CoverageMetrics`。
- `scaffold.rs`: 实现 `preview_three_stage_scaffold(doc: &ProjectDocument) -> ScaffoldPreview`（输出准备闸门检查结果 + `L0 ➔ L1 ➔ L2` 三阶待生成图元/关系/成员预览清单）与 `apply_three_stage_scaffold(doc: &mut ProjectDocument, selection: &ScaffoldSelection) -> Result<BatchResult, ProjectError>`（通过 `apply_batch_in_memory` 原子写入并记录 `JournalEntry`）。
- `rules.rs`: 实现静态规则校验引擎：
  - `DFD-BAL-01`：检查 DFD `DataStore` 是否同时存在读写流或 L0/L1 外部输入输出平衡；
  - `UML-INT-02`：检查非标注类语义实体是否已投影至至少 1 张图；
  - `ER-FK-03`：检查 `Table` 中 `fk == true && pk == false && unique == false` 外键列提醒；
  - `SRC-UNMAPPED-01`：`ignored == false` 的 `SourceClause` 尚未被任何 `RequirementSpec.source_clause_ids` 引用；
  - `REQ-OPEN-01`：存在 `RequirementStatus::Assumption` 或 `Question` 尚未拍板转正；
  - `REQ-UNCOV-01`：`RequirementSpec` 未被任何 `SemanticElement.requirement_ids` 绑定；
  - `REQ-SHALLOW-02`：`compute_traceability` 判定为 `TraceabilityConclusion::Shallow`；
  - `REQ-AC-03`：`AcceptanceCriterion` 的 `verified_by_element_ids` 与 `verified_by_relation_ids` 均为空；
  - `DES-ORPHAN-01`：非标注类核心 `SemanticElement`（排除 `Note`/`Text`/`MindTopic`）的 `requirement_ids` 为空；
  - `GLS-DRIFT-01`：`SemanticElement.name` 或 `description` 命中了 `GlossaryTerm.forbidden_synonyms`。

- [ ] **Step 4: 运行测试验证通过**

Run: `cargo test -p astahrust-project`
Expected: PASS。

- [ ] **Step 5: Commit**

```bash
git add crates/project
git commit -m "feat(project): add atomic store, batch transactions, quick-xml docx, and rule validation"
```

---

### Task 4: 在 `crates/diagram` 实现分图种自动布局与 SVG/Mermaid 导出

**Files:**
- Create: `crates/diagram/src/layout.rs`
- Create: `crates/diagram/src/export_svg.rs`
- Create: `crates/diagram/src/export_mermaid.rs`
- Modify: `crates/diagram/src/lib.rs`
- Test: `crates/diagram/tests/layout_and_export.rs`

**Interfaces:**
- Consumes: `astahrust_model::*`
- Produces:
  - `pub enum LayoutDirection { TopBottom, LeftRight }`
  - `pub struct LayoutOptions { pub preserve_pinned: bool, pub direction: LayoutDirection }`
  - `pub enum DiagramError { DiagramNotFound(String), UnsupportedExport(String) }`
  - `pub fn layout_diagram(doc: &mut ProjectDocument, diagram_id: &str, opts: LayoutOptions) -> Result<(), DiagramError>`
  - `pub fn export_svg(doc: &ProjectDocument, diagram_id: &str) -> Result<String, DiagramError>`
  - `pub fn export_mermaid(doc: &ProjectDocument, diagram_id: &str) -> Result<String, DiagramError>`

- [ ] **Step 1: 编写失败的分图种布局（含 `pinned` 增量保护）与导出测试**

Create `crates/diagram/tests/layout_and_export.rs`:
```rust
use astahrust_diagram::{export_mermaid, export_svg, layout_diagram, LayoutDirection, LayoutOptions};
use astahrust_model::{
    DiagramDocument, DiagramKind, DiagramLevel, EdgePresentation, EdgeRouteStyle, NodePresentation,
    ProjectDocument, RelationKind, SemanticElement, SemanticKind,
};

#[test]
fn sugiyama_orders_hierarchy_and_preserves_pinned_coordinates() {
    let mut doc = ProjectDocument::new("p", "LayoutTest", "");
    doc.elements.insert("e1".into(), SemanticElement::minimal("e1", SemanticKind::AbstractClass, "Base"));
    doc.elements.insert("e2".into(), SemanticElement::minimal("e2", SemanticKind::Class, "Child"));
    let mut diag = DiagramDocument::empty("d1", DiagramKind::Class, "Main", DiagramLevel::L1);
    let mut n_base = NodePresentation::for_element("n1", "e1", "class", 0.0, 0.0);
    n_base.pinned = true;
    n_base.x = 420.0;
    n_base.y = 55.0;
    let n_child = NodePresentation::for_element("n2", "e2", "class", 0.0, 0.0);
    diag.nodes = vec![n_base, n_child];
    diag.edges.push(EdgePresentation::direct("edge1", RelationKind::Generalization, "n2", "n1", ""));
    doc.diagrams.insert("d1".into(), diag);

    layout_diagram(&mut doc, "d1", LayoutOptions { preserve_pinned: true, direction: LayoutDirection::TopBottom }).unwrap();
    let d = &doc.diagrams["d1"];
    assert_eq!((d.nodes[0].x, d.nodes[0].y), (420.0, 55.0)); // pinned 坐标不被覆盖
    assert!(d.nodes[1].y > d.nodes[0].y); // 子类位于基类下方分层

    let svg = export_svg(&doc, "d1").unwrap();
    assert!(svg.contains("<svg") && svg.contains("Base") && svg.contains("Child"));
    let mmd = export_mermaid(&doc, "d1").unwrap();
    assert!(mmd.starts_with("classDiagram"));
}

#[test]
fn sequence_layout_arranges_lifelines_horizontally_and_messages_vertically() {
    let mut doc = ProjectDocument::new("p", "SeqTest", "");
    doc.elements.insert("a".into(), SemanticElement::minimal("a", SemanticKind::Lifeline, "Client"));
    doc.elements.insert("b".into(), SemanticElement::minimal("b", SemanticKind::Lifeline, "OrderSvc"));
    let mut diag = DiagramDocument::empty("seq1", DiagramKind::Sequence, "Seq", DiagramLevel::L1);
    diag.nodes = vec![
        NodePresentation::for_element("n1", "a", "lifeline", 0.0, 0.0),
        NodePresentation::for_element("n2", "b", "lifeline", 0.0, 0.0),
    ];
    diag.edges = vec![
        EdgePresentation::direct("m1", RelationKind::SyncMessage, "n1", "n2", "create()"),
        EdgePresentation::direct("m2", RelationKind::ReturnMessage, "n2", "n1", "ok"),
    ];
    doc.diagrams.insert("seq1".into(), diag);

    layout_diagram(&mut doc, "seq1", LayoutOptions { preserve_pinned: false, direction: LayoutDirection::LeftRight }).unwrap();
    let d = &doc.diagrams["seq1"];
    assert!(d.nodes[1].x > d.nodes[0].x);
    assert_eq!(d.nodes[0].y, d.nodes[1].y);
    assert!(d.edges[1].y_offset.unwrap() > d.edges[0].y_offset.unwrap());
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p astahrust-diagram --test layout_and_export`
Expected: FAIL。

- [ ] **Step 3: 实现 `layout.rs`、`export_svg.rs`、`export_mermaid.rs` 与 `lib.rs`**

- `layout.rs`:
  - `DiagramKind::Sequence` → 生命线等距水平对齐（统一顶高 `y`），消息边按顺序步进分配 `y_offset`，自动拉长生命线高度与覆盖组合片段包围盒；
  - `DiagramKind::MindMap | DiagramKind::Requirement` → 根向外树形辐射/缩进布局；
  - 其余图种（`Class`, `DataFlow`, `EntityRelationship`, `UseCase`, `Activity`, `StateMachine`, `Component`, `Deployment` 等）→ Sugiyama 分层布局（破环 -> 最长路径定层 -> 重心法交叉最小化 -> 分层坐标与最小节点间距避让）；若 `preserve_pinned == true`，固定 `pinned == true` 节点位置并在碰撞时仅平移未固定节点。
- `export_svg.rs`: 输出含 `<defs>` 箭头标记、多态节点盒、关系连线与标签的纯净矢量 SVG。
- `export_mermaid.rs`: 按 `DiagramKind` 输出标准 Mermaid（`classDiagram`、`sequenceDiagram`、`stateDiagram-v2`、`erDiagram`、`flowchart TD` 等）。

- [ ] **Step 4: 运行测试验证通过**

Run: `cargo test -p astahrust-diagram`
Expected: PASS。

- [ ] **Step 5: Commit**

```bash
git add crates/diagram
git commit -m "feat(diagram): implement diagram-aware Sugiyama/sequence layouts and SVG/Mermaid export"
```

---

### Task 5: 重构 `crates/mcp`（8 个批量事务工具）与精简 `crates/cli`

**Files:**
- Modify: `crates/mcp/src/lib.rs`
- Modify: `crates/mcp/Cargo.toml`
- Modify: `crates/cli/src/main.rs`
- Test: `crates/mcp/tests/mcp_protocol.rs`

**Interfaces:**
- Consumes: `astahrust_model::*`, `astahrust_project::*`, `astahrust_diagram::*`
- Produces:
  - `astahrust_mcp::{serve_stdio, dispatch_line, call_tool}`
  - 8 个 MCP 工具：
    - `extract_docx`（返回 `markdown`、`sections` 与预切片 `clauses`）
    - `create_project`
    - `query_project`（`scope` 扩展支持 `"summary" | "packages" | "elements" | "relations" | "diagram" | "sources" | "glossary" | "requirements" | "traceability"`；`"traceability"` 返回 `TraceabilityReport`，含 `CoverageMetrics` 与 4 列 `TraceabilityRow`：`flow_elements`、`model_db_elements`、`missing_ooad_members`）
    - `apply_batch`（支持 `upsert_source_document`、`upsert_glossary_term`、`upsert_requirement`[含 `ooad: OoadExtraction`]、`confirm_requirement`、`provision_ooad_member`[`ProvisionOoadMember`] 等全量需求与建模原子操作）
    - `auto_layout`, `validate_project`, `rollback_journal`, `export_diagram`
  - 精简 CLI 子命令：`astahrust mcp` | `validate <file>` | `layout <file> <diagram_id>` | `export <file> <diagram_id> --format svg|mermaid` | `docx <file.docx>`

- [ ] **Step 1: 编写失败的 MCP 工具列表与事务调度测试**

Create `crates/mcp/tests/mcp_protocol.rs`:
```rust
use astahrust_mcp::{call_tool, dispatch_line};
use serde_json::{json, Value};

#[test]
fn tools_list_exposes_exact_eight_v2_tools_without_legacy_add_node() {
    let resp: Value = serde_json::from_str(&dispatch_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap()).unwrap();
    let names: Vec<&str> = resp["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        vec![
            "extract_docx",
            "create_project",
            "query_project",
            "apply_batch",
            "auto_layout",
            "validate_project",
            "rollback_journal",
            "export_diagram"
        ]
    );
}

#[test]
fn apply_batch_query_traceability_confirm_layout_and_export_work_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("app.json");
    let p = proj.to_str().unwrap();

    call_tool("create_project", &json!({ "path": p, "name": "App" })).unwrap();
    let batch = call_tool("apply_batch", &json!({
        "path": p,
        "summary": "init baseline and class diagram",
        "ops": [
            {
                "op": "upsert_source_document",
                "ref_id": "$src1",
                "title": "需求原文",
                "format": "plain_text",
                "imported_at": "2026-11-27T00:00:00Z",
                "clauses": [
                    {
                        "id": "cl-1",
                        "code": "SRC-01",
                        "kind": "paragraph",
                        "section": "1",
                        "text": "系统维护用户账号并支持停用",
                        "ignored": false,
                        "annotations": [
                            { "pos": "noun_object", "phrase": "用户账号" },
                            { "pos": "verb_behavior", "phrase": "停用" }
                        ]
                    }
                ]
            },
            {
                "op": "upsert_glossary_term",
                "ref_id": "$g1",
                "term_zh": "用户",
                "term_en": "User",
                "definition": "已注册账号主体",
                "forbidden_synonyms": ["会员账号"]
            },
            {
                "op": "upsert_requirement",
                "ref_id": "$req1",
                "code": "FR-01",
                "category": "functional",
                "priority": "P0",
                "status": "assumption",
                "title": "用户主数据",
                "description": "维护基础账号",
                "probe_dimension": "数据口径与留痕规则",
                "gap_note": "假设采用逻辑删标记",
                "source_clause_ids": ["cl-1"],
                "acceptance_criteria": [],
                "ooad": {
                    "objects": [{ "term": "用户", "target": "User", "kind": "class", "element_id": "$c1" }],
                    "behaviors": [{ "term": "停用", "member_dsl": "+ disable(): void", "target_element_id": "$c1", "member_name": "disable", "kind": "method" }],
                    "attributes": [],
                    "metrics": []
                }
            },
            {
                "op": "upsert_element",
                "ref_id": "$c1",
                "kind": "class",
                "name": "User",
                "requirement_ids": ["$req1"],
                "attributes": [{ "visibility": "private", "name": "id", "data_type": "Long" }]
            },
            { "op": "create_diagram", "ref_id": "$d1", "kind": "class", "name": "Domain", "level": "L1" },
            { "op": "add_node_presentation", "diagram_id": "$d1", "element_id": "$c1", "node_type": "class", "x": 0.0, "y": 0.0 }
        ]
    })).unwrap();
    let diagram_id = batch["created_ids"]["$d1"].as_str().unwrap().to_string();
    let req_id = batch["created_ids"]["$req1"].as_str().unwrap().to_string();
    let cls_id = batch["created_ids"]["$c1"].as_str().unwrap().to_string();

    // 拍板转正 Assumption -> Confirmed
    call_tool("apply_batch", &json!({
        "path": p,
        "summary": "confirm requirement",
        "ops": [{ "op": "confirm_requirement", "id": req_id }]
    })).unwrap();

    let reqs = call_tool("query_project", &json!({ "path": p, "scope": "requirements" })).unwrap();
    assert_eq!(reqs["requirements"][0]["status"], "confirmed");

    // 验证 4 列 traceability 输出及补建前的 missing_ooad_members
    let trace_before = call_tool("query_project", &json!({ "path": p, "scope": "traceability" })).unwrap();
    assert_eq!(trace_before["metrics"]["confirmed_requirements"], 1);
    assert_eq!(trace_before["rows"][0]["code"], "FR-01");
    assert!(trace_before["rows"][0]["flow_elements"].as_array().unwrap().is_empty());
    assert_eq!(trace_before["rows"][0]["model_db_elements"][0]["name"], "User");
    assert_eq!(trace_before["rows"][0]["missing_ooad_members"][0]["member_name"], "disable");

    // 调用 ProvisionOoadMember 补建成员并验证缺口清零
    call_tool("apply_batch", &json!({
        "path": p,
        "summary": "provision missing ooad method",
        "ops": [{
            "op": "provision_ooad_member",
            "element_id": cls_id,
            "requirement_id": req_id,
            "kind": "method",
            "member_dsl": "+ disable(): void"
        }]
    })).unwrap();

    let trace_after = call_tool("query_project", &json!({ "path": p, "scope": "traceability" })).unwrap();
    assert!(trace_after["rows"][0]["missing_ooad_members"].as_array().unwrap().is_empty());

    let summary = call_tool("query_project", &json!({ "path": p, "scope": "summary" })).unwrap();
    assert_eq!(summary["element_count"], 1);
    call_tool("auto_layout", &json!({ "path": p, "diagram_id": diagram_id })).unwrap();
    let exported = call_tool("export_diagram", &json!({ "path": p, "diagram_id": diagram_id, "format": "mermaid" })).unwrap();
    assert!(exported["content"].as_str().unwrap().contains("class User"));
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p astahrust-mcp --test mcp_protocol`
Expected: FAIL。

- [ ] **Step 3: 重写 `crates/mcp/src/lib.rs` 与 `crates/cli/src/main.rs`**

在 `crates/mcp/Cargo.toml` 添加 `astahrust-diagram` 依赖；重写 `crates/mcp/src/lib.rs` 实现严格 schema 的 8 个工具（含 `extract_docx` 返回 `clauses`、`query_project` 支持 `sources`/`glossary`/`requirements`/`traceability` 4 列输出、`apply_batch` 支持 `SourceDocument`/`GlossaryTerm`/`RequirementSpec`[含 `OoadExtraction`]/`ConfirmRequirement`/`ProvisionOoadMember`）与 newline-delimited JSON-RPC 2.0 `serve_stdio`/`dispatch_line`；重写 `crates/cli/src/main.rs` 仅保留 5 个核心子命令，移除全部手拼 JSON/XML 与逆向命令。

- [ ] **Step 4: 运行测试验证通过**

Run: `cargo test -p astahrust-mcp -p astahrust`
Expected: PASS。

- [ ] **Step 5: Commit**

```bash
git add crates/mcp crates/cli
git commit -m "feat(mcp,cli): implement 8 transactional MCP tools and streamline CLI"
```

---

### Task 6: 按 Tauri v2 标准重构 `apps/canvas` 后端与模块化 React + `@xyflow/react` 前端

**Files:**
- Create: `apps/canvas/src-tauri/src/state.rs`
- Create: `apps/canvas/src-tauri/src/menu.rs`
- Create: `apps/canvas/src-tauri/src/watcher.rs`
- Create: `apps/canvas/src-tauri/src/demo.rs`
- Create: `apps/canvas/src/types/model.ts`
- Create: `apps/canvas/src/api/tauriClient.ts`
- Create: `apps/canvas/src/store/workbenchStore.ts`
- Create: `apps/canvas/src/components/{TopBar,CommandPalette,LeftSidebar,CanvasArea,QuickEditBar,RightInspector,BottomDrawer,StatusBar,RequirementsWorkbench,ScaffoldWizardModal}.tsx`
- Create: `apps/canvas/src/components/nodes/PolymorphicNode.tsx`
- Create: `apps/canvas/src/components/edges/ModelingEdge.tsx`
- Modify: `apps/canvas/src-tauri/{tauri.conf.json, capabilities/default.json, src/lib.rs}`
- Modify: `apps/canvas/src/{App.tsx, App.css, files.ts, main.tsx}`
- Delete (if superseded): `apps/canvas/src/ModelNode.tsx`（由 `components/nodes/PolymorphicNode.tsx` 替换）
- Test: `apps/canvas/src-tauri/tests/session_state.rs` & `apps/canvas/src/store/workbenchStore.test.ts`

**Interfaces:**
- Consumes: `astahrust_model::*`, `astahrust_project::*`, `astahrust_diagram::*`, `@tauri-apps/api`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-fs`, `@xyflow/react`
- Produces:
  - Rust `demo.rs`：内置三套中文演示项目（含完整闭环项目、缺口待审项目、以及 0 图待建模项目，供桌面端首次启动或新建演示打开）。
  - Rust `AppState`（`tauri::State<'_, AppState>`）管理独立多项目会话 `BTreeMap<String, ProjectSession>` 与 `last_written_sha256` 自写屏蔽指纹。
  - Tauri Commands：`open_project_session`, `create_project_session`, `open_demo_project_session`, `close_project_session`, `switch_project_session`, `list_project_sessions`, `apply_project_batch`, `move_nodes`, `run_diagram_layout`, `rollback_project_journal`, `parse_quick_edit_member`, `export_diagram_file`, `import_plain_requirement_text`, `extract_docx_preview`, `confirm_requirement`, `provision_ooad_member`, `get_traceability_report`, `preview_scaffold`, `apply_scaffold`。
  - Tauri Events：`project-updated`, `validation-updated`, `menu-action`, `session-error`。
  - 前端完整对齐 Spec 第 4 节及原型交互：
    - 38px 极简顶栏 `TopBar.tsx`（零新增按钮）；
    - 256px `LeftSidebar.tsx`：`模型树` 置顶 **`00_需求工程`** 6 项专业分层树（`📄 原始需求文档`、`📊 设计覆盖核对`、`功能性需求 (FR)`、`业务与状态规则 (BR)`、`性能与质量要求 (NFR)`、`🔤 候选领域对象词典`；一级展开、二级明细收起，支持拖拽 `FR/BR/NFR` 到画布图元建立追溯）+ `图层级` + `追溯` 分段 + 下区可折叠 2 列图元工具栏；
    - 中央多标签栏混排画布 Tab 与单一工程视图 **`📄 项目需求`**（`RequirementsWorkbench.tsx`）+ 建模收口向导（`ScaffoldWizardModal.tsx`）：
      - `RequirementsWorkbench.tsx`：42px 导览顶栏（`① 原文 ➔ 需求拆解` | `② 需求 ➔ 设计覆盖核对`、问题筛选胶囊、`候选领域对象词典` 浮层开关、`+ 粘贴/导入需求`、`生成建模草图 ➔`）；子视图 ① 为左纸面正文词性下划线（`PosKind` 蓝/紫/青）`➔` 右 `1:N` 聚光灯紧凑单行手风琴清单（含白话追问、`[确认采纳]`、OOAD 动名词映射与 `[+ 补建]`）；子视图 ② 为 4 列设计覆盖核对表（`专业需求` | `业务与流程设计` | `领域模型与数据表` | `覆盖状态`，含 `仅看未完成项` 过滤与图元胶囊直达）；
      - `ScaffoldWizardModal.tsx`：建模收口闸门（待确认规则一键采纳/跳过、未拆解原话一键拆解、词典冲突检查）+ `L0 ➔ L1 ➔ L2` 三阶渐进建模预览清单与分阶勾选；
    - `PolymorphicNode.tsx` 支持全部核心图种专业符号与画布级 `Coverage Lens`（绿色 `✓ N 项需求`、琥珀色 `⚠ 含待确认假设`、虚线灰框 `? 无需求依据`）；
    - 272px 上下文多态 `RightInspector.tsx`：自动切换 **需求模式**（`[规格定义 | 动名词拆解 | 溯源与落点]`，含成员级缺口检测与 `[+ 补建]`）`↔` **模型模式**（`[语义属性 | 图元视图 | 关联需求]`，含 `Coverage Lens` 开关、单图 `hide_private`、ER 显示模式切换与多选需求绑定）；
    - `BottomDrawer.tsx`（`Agent 变更日志` 含整批回滚 & 全量 10 类规则码 `模型校验`）、26px `StatusBar.tsx`、浅/深主题。

- [ ] **Step 1: 编写失败的多项目会话隔离、自写屏蔽与前端 Store 单元测试**

Create `apps/canvas/src-tauri/tests/session_state.rs` 测试多独立项目同时打开与路径隔离、`demo.rs` 三套内置中文示例（含 0 图待建模项目）、自写指纹跳过重复事件、`move_nodes` 置 `pinned = true` 并持久化、`import_plain_requirement_text` / `confirm_requirement` / `provision_ooad_member` / `get_traceability_report` / `preview_scaffold` / `apply_scaffold` 命令逻辑；Create `apps/canvas/src/store/workbenchStore.test.ts` 测试独立项目切换、`📄 项目需求` 单一工程视图与画布 Tab 混排切换、`RequirementsWorkbench` 子视图切换、`RightInspector` 需求模式 ↔ 模型模式自动切换、`ScaffoldWizardModal` 闸门与三阶预览状态、子图面包屑导航栈、单图 `hide_private`、`Coverage Lens` 开关与 ER 显示模式切换。

- [ ] **Step 2: 运行后端与前端测试确认失败**

Run:
```powershell
cargo test -p astahrust-desktop --test session_state
node --experimental-strip-types --test apps/canvas/src/store/workbenchStore.test.ts
```
Expected: FAIL。

- [ ] **Step 3: 升级 `tauri.conf.json`、`capabilities/default.json` 并实现 Rust Tauri v2 后端**

- `tauri.conf.json`: 配置严格 CSP（`"default-src 'self' asset: http://asset.localhost; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost"`）。
- `capabilities/default.json`: 添加 `"$schema": "../gen/schemas/desktop-schema.json"` 与最小 `core:default`、`dialog:allow-open`/`dialog:allow-save`、`fs:default` 权限。
- `demo.rs`/`state.rs`/`watcher.rs`/`menu.rs`/`lib.rs`: 提供 `demo.rs` 三套内置中文示例项目（含 0 图待建模项目）；使用 `tauri::State`、`tauri::menu` 构建 6 组中文原生菜单、`notify` 监听已授权项目文件变更并比对 SHA-256 过滤自写事件后 `app.emit("project-updated", ...)` 与 `validation-updated`；注册全部项目会话、建模及 `import_plain_requirement_text`、`extract_docx_preview`、`confirm_requirement`、`provision_ooad_member`、`get_traceability_report`、`preview_scaffold`、`apply_scaffold` Tauri Commands。

- [ ] **Step 4: 实现模块化 React + `@xyflow/react` 前端与工程视图 / 多态节点染色**

按 Spec 第 4 节与定稿原型实现全部 UI 组件（含 `RequirementsWorkbench.tsx`、`ScaffoldWizardModal.tsx`、`LeftSidebar.tsx` 置顶 `00_需求工程` 6 项树、上下文多态 `RightInspector.tsx` 及 `PolymorphicNode.tsx`）与主题 CSS 变量（`html[data-theme="dark"]` 与浅色工程纸面感），严格确保无 `setInterval`、顶栏零新增按钮、无跨项目只读引用逻辑、无前端校验/ID/布局双写代码。

- [ ] **Step 5: 运行后端测试、前端类型检查与打包校验**

Run:
```powershell
$env:PATH = "D:\make\tools\winlibs\mingw64\bin;D:\make\tools\nodejs;C:\Users\cimi\.cargo\bin;" + $env:PATH
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
cargo test -p astahrust-desktop
node --experimental-strip-types --test apps/canvas/src/store/workbenchStore.test.ts
npm --prefix apps/canvas run build
```
Expected: 全部 PASS 且 `tsc --noEmit && vite build` 零错误。

- [ ] **Step 6: Commit**

```bash
git add apps/canvas
git commit -m "feat(canvas): rebuild Tauri v2 backend and modular xyflow workbench UI"
```

---

### Task 7: 全面重写 `plugin/*` 17 篇 Skills 与端到端集成验收测试

**Files:**
- Modify: `plugin/modeling/SKILL.md`、`plugin/requirements-engineering/SKILL.md`、`plugin/requirement-tracing/SKILL.md` 及全部其余 14 篇 `plugin/*/SKILL.md`
- Modify: `plugin/design-patterns/references/gof.md`
- Create: `crates/mcp/tests/e2e_workflow.rs`

**Interfaces:**
- Consumes: Task 5 MCP 工具集（8 个工具）与 Task 2 `schema_version = 2` 一等公民需求基线/双层结构化类型
- Produces: 全套无 `"|"` 拼接协议、无 10 词限制、支持四阶全链路需求精炼印证与跨图语义复用的 17 篇 Skills + GoF 参考，以及全链路集成测试套件。

- [ ] **Step 1: 编写端到端全链路验收测试 `crates/mcp/tests/e2e_workflow.rs`**

验证闭环链路：
1. 生成动态领域 `.docx`（含标题/列表/表格，不含任何写死示例词）→ `extract_docx` 获取 Markdown、章节与预切片 `clauses`（`SRC-01`.. 及 `PosKind` 词性标注 `annotations`）；
2. `create_project` → `apply_batch` 写入 `SourceDocument`、统一术语表 `GlossaryTerm`（含禁用同义词）、`1:N` 结构化 `FR`（含 `ooad: OoadExtraction`）与带六维探针标记的 `BR(Assumption)` 及 `AcceptanceCriterion`；
3. 调用 `ConfirmRequirement` 将 `BR(Assumption)` 拍板转正为 `Confirmed`；
4. 调用 `apply_batch` 创建多级 `PackageNode`、同源命名语义实体（L0 `UseCase`/`Process` + L1 `Class`/`Service` + L1 `Lifeline` + L1/L2 `State`/`Table`，全部绑定 `requirement_ids` 与 `AC` 印证关系）、L0→L1→L2 挂载子图与跨图共享 `SemanticElement`，并显式调用 **`ProvisionOoadMember`**（`provision_ooad_member`）按 `member_dsl` 补齐目标类/表中的缺失成员并绑定 `requirement_id`；
5. 调用 `auto_layout` → 模拟人类拖拽置 `pinned = true` 后再次 `auto_layout(preserve_pinned=true)` 确认人类坐标完好；
6. 调用 `query_project(scope="traceability")` 验证四级漏斗指标、4 列结构（`flow_elements`、`model_db_elements` 与 `missing_ooad_members` 清零）及 `TraceabilityConclusion::FullLoop` 深层闭环，调用 `validate_project` 确认 `DES-ORPHAN-01`、`REQ-UNCOV-01`、`REQ-OPEN-01`、`SRC-UNMAPPED-01` 全部清零，并验证未投影分支命中 `UML-INT-02` 与 `rollback_journal` 恢复能力。

- [ ] **Step 2: 运行端到端测试（按需调整或确认基线）**

Run: `cargo test -p astahrust-mcp --test e2e_workflow`
Expected: PASS（验证前后端依赖库完全联动）。

- [ ] **Step 3: 全面重写 `plugin/*/SKILL.md`（17 篇）与 `plugin/design-patterns/references/gof.md`**

重点重构与清退内容：
- **`plugin/requirements-engineering/SKILL.md`**：明确 `1:N` 复合原话拆解规范 + **Abbott OOAD 动名词五维拆解**（`objects`/`behaviors`/`attributes`/`metrics` + `member_dsl`）+ `FR`/`BR`/`NFR` 三分法 + 六维工程缺口探针（输出显式 `Assumption`/`Question` 与 `AC`）+ `GlossaryTerm` 同源约束。
- **`plugin/modeling/SKILL.md`**：明确建模前的**准备闸门**检查（拍板或显式跳过未确认规则、消除未拆解 `SourceClause`、确认词典命名无漂移）+ **`L0 ➔ L1 ➔ L2` 三阶渐进编排**（L0 用例/上下文 DFD ➔ L1 领域类与交互时序[消化 AC 为 `alt`/`opt` 组合片段] ➔ L2 状态机与物理 ER 表[消化 BR/NFR 与索引约束]），并通过 `ProvisionOoadMember` 补全成员缺口与跨图复用 `SemanticElement.id`。
- **`plugin/requirement-tracing/SKILL.md`**：强制基于 `query_project(scope="traceability")`（4 列核对 `flow_elements` / `model_db_elements` / `missing_ooad_members`）与 `validate_project`（10 类规则码）自证四重闭环。
- **其余 15 篇 Skills**：移除 `add_node` / `add_edge` / `set_label` / `delete_element` / `open_project` / `layout_diagram` 工具名；统一改为 `extract_docx`、`create_project`、`query_project`、`apply_batch`、`auto_layout`、`validate_project`、`rollback_journal`、`export_diagram`；移除 `"类名 | 属性 | 操作"` / `"table 表名 | PK ..."` 字符串黑魔法，解除 10 词禁令，跨图复用同一 `SemanticElement.id`。

- [ ] **Step 4: 全量搜索校验 `plugin/` 无 v1 残余与全 Workspace 回归测试**

Run:
```powershell
rg -n "add_node|add_edge|set_label|delete_element|layout_diagram|10 个|禁用.*lifeline" plugin/
```
Expected: 0 匹配。

Run:
```powershell
$env:PATH = "D:\make\tools\winlibs\mingw64\bin;D:\make\tools\nodejs;C:\Users\cimi\.cargo\bin;" + $env:PATH
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
cargo test --workspace
npm --prefix apps/canvas run build
```
Expected: 全量 Rust 单元测试、集成测试及前端构建 100% PASS。

- [ ] **Step 5: Commit**

```bash
git add plugin crates/mcp/tests/e2e_workflow.rs
git commit -m "docs(plugin): rewrite all 17 skills for v2 structured MCP and add e2e tests"
```
