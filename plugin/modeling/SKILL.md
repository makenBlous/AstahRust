---
name: modeling
description: 当人给出与本工具无关的 Word 需求（.docx）、Markdown 或口述描述，要求建成可在画布打开的 V2 建模项目，或要求对已有项目增删改模型、图元、布局与追溯验证时使用。也用于必须通过 astahrust mcp 读写项目、且不能手改 JSON 的场景。
---

# 从需求到全链路建模（V2 总控编排）

本技能确立 AstahRust V2 的标准工程闭环：**① 基线收口准备闸门 ➔ ② 第 1 阶 L0 宏观边界 ➔ ③ 第 2 阶 L1 类图与时序图互证 ➔ ④ 第 3 阶 L2 状态机与物理 ER/组件 ➔ ⑤ 四重闭环终验**。

所有项目读写必须通过 MCP 原子事务通道完成，**严禁直接修改或拼接磁盘 JSON 文件**；所有命名必须严格源自本次抽取的正文、人类原话与 `GlossaryTerm` 标准词典，严禁套用无关示例主题。

## 何时使用

- 人类提供 `.docx` 或口头需求，要求端到端建立包含需求基线、多层级架构/设计模型与视图投影的 V2 项目（`schema_version = 2`）。
- 人类要求在已有项目上新增、修改、重构、布局、校验、回滚或导出图表。
- 宿主尚未配置工具时，需要启动 `astahrust mcp`（Windows 为 `astahrust.exe mcp`）以换行分隔 JSON-RPC 2.0（`2024-11-05`）通信。

## 8 个 V2 核心 MCP 工具

严禁幻想或调用已废弃的单步工具名。全系统仅提供以下 8 个工具：

| 工具名 | 核心职责 | 关键参数 |
| :--- | :--- | :--- |
| `extract_docx` | 解析 `.docx` 提取 Markdown、章节与带 `SRC-xx` 和词性标注的条款 | `path` |
| `create_project` | 初始化空 `schema_version = 2` 项目 JSON（路径已存在时禁止覆盖） | `path`, `name`, `description?` |
| `query_project` | 只读查询工程摘要、包、元素、关系、图表、源文档、词典、需求与追溯报告 | `path`, `scope`, `diagram_id?`, `kind?`, `element_id?`, `requirement_id?` |
| `apply_batch` | **唯一写操作事务入口**（支持 `$ref` 前向绑定、全量不变量校验与日志记录） | `path`, `summary`, `ops[]` |
| `auto_layout` | 按图种执行确定性自动布局并原子保存，默认保护人类 `pinned` 坐标 | `path`, `diagram_id`, `preserve_pinned?` |
| `validate_project` | 执行全量 10 类正反向静态规则校验并返回四级覆盖率漏斗指标 | `path` |
| `rollback_journal` | 回滚指定 `journal_id`（或最近一条事务）执行前的项目快照 | `path`, `journal_id?` |
| `export_diagram` | 将图表导出为工程矢量 SVG 或标准 Mermaid 文本 | `path`, `diagram_id`, `format` (`svg` / `mermaid`) |

> **`query_project` 支持的 9 种 `scope`**：`summary`、`packages`、`elements`、`relations`、`diagram`、`sources`、`glossary`、`requirements`、`traceability`。

## 语义模型与 15 种图表词表

全面使用真实强类型字段，**彻底废除 `"|"` 字符串拼接黑魔法与旧单步词汇限制**：

- **15 种 `DiagramKind`**：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。按正文需要按需创建，禁止无意义建满 15 种。
- **全量 `SemanticKind`**（结构化类型，不再局限于少数简化词）：
  - 结构与架构：`class`、`interface`、`abstract_class`、`enum`、`service`、`value_object`、`component`、`node`、`artifact`、`port`
  - 用例：`actor`、`use_case`、`system_boundary`
  - 交互与行为：`lifeline`、`combined_fragment`、`action`、`decision`、`fork_join`、`swimlane`、`initial_node`、`final_node`、`object_node`
  - 状态机：`state`、`initial_state`、`final_state`、`choice_state`
  - 数据流与实体关系：`process`、`external_entity`、`data_store`、`table`、`er_domain`
  - 需求与标注：`requirement`、`test_case`、`mind_topic`、`note`、`text`
- **全量 `RelationKind`**：`association`、`aggregation`、`composition`、`generalization`、`realization`、`dependency`、`include`、`extend`、`sync-message`、`async-message`、`return-message`、`transition`、`control-flow`、`data-flow`、`er-identifying`、`er-non-identifying`、`derive`、`satisfy`、`verify`、`trace`、`note-link`。
- **结构化成员**：类/接口/服务使用 `attributes: AttributeDef[]`（`visibility`, `name`, `data_type`, `multiplicity?`, `default_value?`）与 `operations: OperationDef[]`（`visibility`, `name`, `params`, `return_type`）；ER 表使用 `columns: ColumnDef[]`（`name`, `logical_name?`, `data_type`, `pk`, `fk`, `not_null`, `unique`, `default_value?`）。

## 五阶段总纲编排流

### ① 基线收口准备闸门

进入建模前，先按 `plugin/requirements-engineering/SKILL.md` 完成基线入库，并执行闸门核对：
1. 若项目已存在，先 `query_project(scope="requirements")`、`query_project(scope="sources")`、`query_project(scope="glossary")` 与 `validate_project`；
2. 确认所有有效 `SourceClause` 均已拆解（无 `SRC-UNMAPPED-01`）；
3. 检查 `REQ-OPEN-01`：若存在阻塞后续设计的 `assumption` 或 `question`，先请人类拍板并调用 `apply_batch` 的 `confirm_requirement` 转正为 `confirmed`（或记录明确的阶段放行说明）；
4. 对齐 `GlossaryTerm` 词典，确认后续包名、类名、表名、属性名绝不命中 `forbidden_synonyms`（防 `GLS-DRIFT-01`）。

### ② 第 1 阶 L0 宏观边界（`level: "L0"`）

建立多级包命名空间（`upsert_package`），构建系统级边界入口：
- **用例图（`use-case`）**：创建 `actor`、`use_case`、`system_boundary` 及 `association` / `include` / `extend`，详见 `plugin/use-case-modeling/SKILL.md`；
- **上下文数据流（`data-flow`）**：若正文描述数据流向，创建 `external_entity`、`process`、`data_store` 及 `data-flow`，保证输入/输出流平衡（防 `DFD-BAL-01`），详见 `plugin/data-flow-design/SKILL.md`；
- 所有核心业务节点均需绑定 `requirement_ids`。

### ③ 第 2 阶 L1 领域类图与时序图互证（`level: "L1"`）

将需求 `ooad` 要素与功能流程落实为结构与交互双翼互证：
- **领域类图（`class`）**：将 `ooad.objects` / `attributes` 落地为 `class`、`interface`、`abstract_class`、`enum`、`service`、`value_object`，写入结构化 `attributes` / `operations`，接口必须有 `realization` 实现类（防 `UML-INT-02`），详见 `plugin/class-diagram-design/SKILL.md`；
- **时序子图（`sequence`）**：挂载在对应 `UseCase` 下（设置 `owner_element_id` 与 `parent_diagram_id` 构成面包屑下钻）。**跨图复用同一 `SemanticElement.id`** 创建 `NodePresentation`（`node_type: "lifeline"`），将 `FR` 异常条件与 `AC` 消化为 `combined_fragment`（`alt` / `opt` 配合 `custom_guard` / `custom_else`），详见 `plugin/sequence-diagram-design/SKILL.md`；
- **OOAD 反哺补齐**：若时序消息揭示了类上尚未声明的方法，或 `query_project(scope="traceability")` 提示 `missing_ooad_members`，调用 `apply_batch` 的 `provision_ooad_member` 自动解析 `member_dsl` 补齐目标元素成员并绑定 `requirement_id`。

### ④ 第 3 阶 L2 状态机与物理 ER / 架构（`level: "L2"`）

消化 `BR` 业务规则与 `NFR` 非功能约束：
- **状态机子图（`state-machine`）**：挂载在核心领域类下（`owner_element_id` 指向类），将 `BR` 守卫条件与动作分别写入 `SemanticRelation` 的 `guard` / `effect` 与 `State.state_behaviors`（`entry` / `do_activity` / `exit`），详见 `plugin/state-machine-design/SKILL.md`；
- **物理 ER 模型（`entity-relationship`）**：将持久化对象与 `NFR` 唯一/幂等约束落地为 `table` 与结构化 `columns`（`pk` / `fk` / `not_null` / `unique`），所有 `fk: true` 字段所在表必须建立出向 `er-identifying` / `er-non-identifying` 关系（防 `ER-FK-03`），详见 `plugin/er-diagram-design/SKILL.md` 与 `plugin/database-design/SKILL.md`；
- **组件与部署架构（`component` / `deployment` / `composite-structure`）**：按需消化高并发、隔离、部署拓扑等 `NFR`，详见 `plugin/architecture-design/SKILL.md` 与 `plugin/component-deployment-design/SKILL.md`。

### ⑤ 四重闭环终验

建模提交完成后，依次执行布局与终验：
1. **分图种布局**：仅对本轮新建图表或明确要求重排的图表调用 `auto_layout(path, diagram_id, preserve_pinned=true)`。**默认必须保持 `preserve_pinned=true`，尊重人类手工拖拽固定的坐标**；
2. **更新 AC 印证**：确保每条 `AcceptanceCriterion` 的 `verified_by_element_ids` 或 `verified_by_relation_ids` 已绑定对应设计元素或关系；
3. **追溯漏斗核对**：调用 `query_project(path, scope="traceability")` 检查四级覆盖率指标与 4 列核对表，确保核心需求达到 `full_loop` 且 `missing_ooad_members` 清零，详见 `plugin/requirement-tracing/SKILL.md`；
4. **全量规则门禁**：调用 `validate_project(path)`，确认 `error_count == 0` 且 10 类静态规则码归零；若有 `export` 请求则调用 `export_diagram`；若需撤销误提交则调用 `rollback_journal`。

## 子技能路由表

| 需求与建模任务 | 必读子技能 |
| :--- | :--- |
| 源文档切片、词性标注、1:N 拆解、OOAD、六维探针、术语表 | `plugin/requirements-engineering/SKILL.md` |
| 4 列追溯核对、跨图复用、`provision_ooad_member`、10 类规则码排查 | `plugin/requirement-tracing/SKILL.md` |
| 用例图（L0 业务边界、参与者、include/extend） | `plugin/use-case-modeling/SKILL.md` |
| 类图（L1 结构化属性/操作、接口实现、泛化组合） | `plugin/class-diagram-design/SKILL.md` |
| 时序图（L1 挂载用例、生命线复用、`alt`/`opt` 组合片段） | `plugin/sequence-diagram-design/SKILL.md` |
| 状态机（L2 挂载领域类、`guard`/`effect` 消化 BR） | `plugin/state-machine-design/SKILL.md` |
| 活动图（泳道、动作、分支判断、并发分叉汇合） | `plugin/activity-diagram-design/SKILL.md` |
| 架构设计（多图协同、组件/部署/组合结构） | `plugin/architecture-design/SKILL.md` |
| 组件图与部署图（端口、构件、运行节点与工件） | `plugin/component-deployment-design/SKILL.md` |
| 数据流图（外部实体、加工、数据存储与流平衡校验） | `plugin/data-flow-design/SKILL.md` |
| ER 实体关系图（逻辑/物理双视图、IE 乌鸦脚基数） | `plugin/er-diagram-design/SKILL.md` |
| 数据库物理表设计（结构化 `columns`、`PK`/`FK`/`UQ`） | `plugin/database-design/SKILL.md` |
| 数据库范式审查与拆分（1NF/2NF/3NF/BCNF） | `plugin/database-normalization/SKILL.md` |
| 六大面向对象设计原则审查与重构 | `plugin/design-principles/SKILL.md` |
| 23 种 GoF 设计模式判定与落图（附 `references/gof.md`） | `plugin/design-patterns/SKILL.md` |
| 通信图、时间约束图、矩阵图、思维导图 | `plugin/supplementary-diagrams/SKILL.md` |

## 绝对红线

- **严禁手改 JSON**：任何修改必须通过 `apply_batch` 提交，确保通过 `validate_invariants()` 与 `JournalEntry` 日志记录。
- **严禁新建同名重复语义节点**：同一语义概念在不同图中必须复用同一个 `SemanticElement.id` 添加 `NodePresentation`。
- **严禁批外覆写人类坐标**：除非人类明确要求全图重排，否则 `auto_layout` 必须保留 `preserve_pinned: true`。
- **严禁跳过闭环自证**：交付前必须附带项目绝对路径、`validate_project` 问题统计与 `query_project(scope="traceability")` 四级覆盖率指标摘要，不得声称画布已自动打开。
