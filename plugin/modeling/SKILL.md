---
name: modeling
description: 当人给出与本工具无关的 Word 需求（.docx）、Markdown 或口述描述，要求建成可在画布打开的 V2 建模项目，或要求对已有项目增删改模型、图元、布局、追溯验证，以及导出纯净代码模块与双向架构把控时使用。也用于必须通过 astahrust mcp 读写项目、且不能手改 JSON 的场景。
---

# 从需求到全链路建模与架构把控（V2 总控编排）

本技能确立 AstahRust V2 的核心软件工程方法论——**「五阶双环·风险驱动软件工程流（Five-Phase Dual-Loop SE Workflow）」**：以**正向契约收敛环**将模糊业务诉求收敛为可证伪、可追溯的语义架构基线，再以**反向演进治理环**通过纯净代码投影、适应度偏离显影与人类专家读图裁决，持续锁死架构边界、消灭代码黑盒。

所有项目读写必须通过 MCP 原子事务通道完成，**严禁直接修改或拼接磁盘 JSON 文件**；所有命名必须严格源自本次抽取的正文、人类原话与 `GlossaryTerm` 标准词典，严禁套用无关示例主题。

## 何时使用

- 人类提供 `.docx` 或口头需求，要求端到端建立包含需求基线、多层级架构/设计模型与视图投影的 V2 项目（`schema_version = 2`）。
- 人类要求在已有项目上新增、修改、重构、布局、校验、回滚或导出图表。
- 人类要求从定稿模型导出纯净代码模块目录，或检查/反向同步代码结构变更回架构图以进行架构把控。
- 宿主尚未配置工具时，需要启动 `astahrust mcp`（Windows 为 `astahrust.exe mcp`）以换行分隔 JSON-RPC 2.0（`2024-11-05`）通信。

## 10 个 V2 核心 MCP 工具

严禁幻想或调用已废弃的单步工具名。全系统精确提供以下 **10 个** 核心工具（所有工具均开启 `additionalProperties: false`，禁止传入未定义参数）：

| 工具名 | 核心职责 | 精确参数契约 |
| :--- | :--- | :--- |
| `extract_docx` | 解析 `.docx`/`.emmx` 文档，支持 `toc` 目录大纲、`section` 分章切片与全量条款提取 | `path`, `mode?` (`"full" \| "toc" \| "section"`), `section_query?`, `offset?`, `limit?`, `code_prefix?` |
| `create_project` | 初始化空 `schema_version = 2` 项目 JSON（路径已存在时禁止覆盖） | `path`, `name`, `description?` |
| `query_project` | 只读查询工程摘要、包、元素、关系、图表、源文档未拆解区间、词典、需求、追溯报告、架构总览、灰盒契约包、待富化清单与双空间架构差距分析 | `path`, `scope`, `diagram_id?`, `kind?`, `element_id?`, `requirement_id?`, `query?`, `offset?`, `limit?` |
| `apply_batch` | **唯一写操作事务入口**（支持 `import_docx_source` 大文档入库、`set_clauses_ignored`、`$ref` 前向绑定、全量不变量校验与日志记录） | `path`, `summary`, `ops[]` |
| `auto_layout` | 按图种执行确定性自动布局并原子保存，默认保护人类 `pinned` 坐标 | `path`, `diagram_id`, `preserve_pinned?` |
| `validate_project` | 执行全量静态规则校验（含几何布局、建模反模式与四级覆盖率漏斗指标） | `path` |
| `rollback_journal` | 回滚指定 `journal_id`（或最近一条事务）执行前的项目快照 | `path`, `journal_id?` |
| `export_diagram` | 将图表导出为工程矢量 SVG 或标准 Mermaid 文本 | `path`, `diagram_id`, `format` (`"svg" \| "mermaid"`) |
| `export_code` | 将定稿模型导出为纯净的代码模块目录与源码骨架（绝不生成 `pom.xml`/`build.gradle`/Spring 等构建或框架配置） | `path`, `out_dir`, `lang?` (`"java"`), `base_package?`, `package_ids?`, `include_er_entities?` |
| `sync_code` | 审查代码与模型结构偏离（`check`）、原子反向同步（`apply`）或 Java+SQL 全量黑盒逆向建模（`reverse`） | `path`, `src_dir`, `mode?` (`"check" \| "apply" \| "reverse"`), `lang?`, `base_package?`, `sql_dir?`, `project_name?`, `max_nodes_per_diagram?`, `target_diagram_id?`, `include_er_entities?`, `auto_layout?` |

> **`query_project` 精确支持的 13 种 `scope`**：`summary`、`packages`、`elements`、`relations`、`diagram`、`sources`、`glossary`、`requirements`、`traceability`、`architecture_overview`、`context_pack`、`enrichment_todo`、`gap_analysis`。
>
> **参数边界提示**：`sync_code` **没有** `package_ids` 参数且开启了 `additionalProperties: false`；需要按包范围导出时仅可在 `export_code` 中传入 `package_ids`。

## 语义模型与 16 种图表词表

全面使用真实强类型字段，**彻底废除 `"|"` 字符串拼接黑魔法与旧单步词汇限制**：

- **16 种 `DiagramKind`**：`class`、`use-case`、`sequence`、`communication`、`activity`、`flowchart`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。按工程风险与正文需要按需创建，禁止无意义建满 16 种。
- **全量 `SemanticKind`**：
  - 结构与架构：`class`、`interface`、`abstract_class`、`enum`、`service`、`value_object`、`component`、`node`、`artifact`、`port`
  - 用例：`actor`、`use_case`、`system_boundary`
  - 交互与行为：`lifeline`、`combined_fragment`、`action`、`decision`、`fork_join`、`swimlane`、`initial_node`、`final_node`、`object_node`
  - 状态机：`state`、`initial_state`、`final_state`、`choice_state`
  - 数据流与实体关系：`process`、`external_entity`、`data_store`、`dfd_anchor`、`table`、`er_domain`、`er_entity`、`er_attribute`、`er_relationship`
  - 需求、脑图与标注：`requirement`、`test_case`、`mind_topic`、`note`、`text`
- **全量 `RelationKind`**：`association`、`aggregation`、`composition`、`generalization`、`realization`、`dependency`、`include`、`extend`、`sync-message`、`async-message`、`return-message`、`transition`、`control-flow`、`data-flow`、`er-identifying`、`er-non-identifying`、`er-link`、`er-many-to-many`、`er-subtype`、`derive`、`satisfy`、`verify`、`trace`、`note-link`。
- **结构化成员**：类/接口/服务使用 `attributes: AttributeDef[]`（`visibility`, `name`, `data_type`, `multiplicity?`, `default_value?`）与 `operations: OperationDef[]`（`visibility`, `name`, `params`, `return_type`）；ER 物理/逻辑表使用 `columns: ColumnDef[]`（`name`, `logical_name?`, `data_type`, `pk`, `fk`, `not_null`, `unique`, `default_value?`）。

## 全局编码与分层视图准则

### 1. 中英双语物理/逻辑分离规范
- **`name` 纯正英文物理标识**：类名、方法名、属性名、表名、列名、包名、参与者及流程/加工节点 `name` 始终使用规范英文标识符（如 `CareSubject`、`SafetyEvent`、`submitBooking(scheduleId)`），**严禁写入 `"CareSubject (受照护人)"` 这类中英拼接串**。
- **`logical_name` 承载简明中文**：所有元素的业务可读名称统一写入 `logical_name`（如 `"受照护人"`、`"安全事件"`）。
- **关键字原样保留**：所有 UML/DB 关键字与构造型（`alt`、`opt`、`loop`、`«interface»`、`«include»`、`«extend»`、`PK`、`FK` 等）一律保持英文原样。

### 2. 父子图分层与单图认知负荷控制
严禁将所有用例、所有数据流或所有对象全塞进一张大杂烩图。父图只保留顶层抽象，子图必须通过 `owner_element_id` + `parent_diagram_id` 挂载下钻、聚焦局部展开：
- **用例图（`use-case`）**：遵循海平面（Sea-level）目标分层——`L0` 仅放 3~6 个顶层宏用例 + `actor`（直线放射连接，非 `include`/`extend` 满天飞）；`L1` 子用例图放 4~7 个海平面用例，整图总节点 `<= 12`。
- **数据流图（`data-flow`）**：严守 Yourdon/DeMarco 三级平衡划分——`L0` Context DFD 仅 1 个总加工 `P0` + `external_entity`（严禁用人偶 `actor`）+ 0 个 `data_store`；`L1` Level-0 DFD 限 4~7 个一级加工 + 关键 `data_store`；`L2` Level-1 DFD 展开单个复杂加工内部流转；同向边必须聚合为一束逻辑数据流，严禁任意两节点间铺 5~8 条平行线。
- **流程图（`flowchart`）**：严禁混入 DFD 的 `data_store`；单图控制在 6~12 个判断/动作节点，每步配清晰分支标签与注释。
- **时序图（`sequence`）**：严禁在消息文本中手写序号（`1:`、`4a:`），统一由引擎动态生成；`alt`/`opt`/`loop` 组合片段须精准覆盖对应消息行。

## 五阶双环·风险驱动软件工程流

```text
  [正向契约收敛环：需求 ──▶ 模型 ──▶ 门禁]
  阶 1 问题空间界定（Jackson 问题框架 + DDD 统一语言 + EARS 句式）
         │
         ▼
  阶 2 L0 宏观上下文与目标边界（C4 Context + Cockburn 目标分级 + DeMarco 流守恒）
         │
         ▼
  阶 3 L1 战术领域结构与交互互证（Jacobson BCE 三明治 + Larman GRASP + Tell, Don't Ask）
         │
         ▼
  阶 4 L2 状态不变式、数据范式与清洁架构（Harel 状态图 + Chen/IDEF1X/Codd + 六边形/ATAM）
         │
         ▼
  阶 5 正交交叉证伪与可追溯性门禁（五维交叉证伪 + 四级漏斗 + 10 规则清零 + pinned 保护布局）
         │
         ▼
  [反向演进治理环：代码 ──▶ 显影 ──▶ 裁决]
  export_code（纯净模块投影） ──▶ 局部实现自治与异常暴露 ──▶ sync_code(check -> apply, agent_added=true)
         ▲                                                                     │
         └──── 人类专家读图裁决（补绑 requirement_ids 吸纳 vs rollback_journal 整批驳回）
```

### 正向契约收敛环（阶段 1 – 5）

#### 阶段 1 · 问题空间界定（Problem Framing）
进入建模前，按 `plugin/requirements-engineering/SKILL.md` 完成基线入库与闸门核对：
1. **问题框架界定**：以 Michael Jackson 问题框架区分受控物理/业务领域（Domain）、系统机器（Machine）与共享现象接口，避免把外部世界规则误建为机器内部逻辑；
2. **统一语言与规范句式**：建立 DDD `GlossaryTerm` 标准词典（禁止后续命名命中 `forbidden_synonyms`，防 `GLS-DRIFT-01`），将原始陈述按 **EARS 句式**做 1:N 原子拆解（清零 `SRC-UNMAPPED-01`）；
3. **歧义拍板闸门**：对既有项目先运行 `query_project(scope="requirements"|"sources"|"glossary")` 与 `validate_project`；若存在阻塞设计的 `assumption` 或 `question`（`REQ-OPEN-01`），必须先由人类拍板并调用 `confirm_requirement` 转正为 `confirmed`。

#### 阶段 2 · L0 宏观上下文与目标边界（`level: "L0"`）
建立多级包命名空间（`upsert_package`），刻画系统级上下文与数据边界：
- **用例边界（`use-case`）**：融合 C4 Context 与 Alistair Cockburn 目标分级——`L0` 仅放 3~6 个顶层宏用例与 `actor`（直线放射连接），再通过 `owner_element_id` + `parent_diagram_id` 下钻到 `L1` 子用例图（4~7 个海平面用例，总节点 `<= 12`），拒绝把单字段 CRUD 碎裂成伪用例或把全量用例塞进一张图，详见 `plugin/use-case-modeling/SKILL.md`；
- **上下文数据守恒（`data-flow`）**：按 Tom DeMarco & Yourdon 三级平衡划分构建 `L0` Context DFD（仅 1 个 `P0` + `external_entity` + 0 个 `data_store`，严禁用人偶 `actor`）及 `L1`/`L2` 下钻分解图，同向边聚合为一束逻辑数据流，严守流平衡（防 `DFD-BAL-01`），详见 `plugin/data-flow-design/SKILL.md`；
- 所有核心 L0 业务节点均需绑定 `requirement_ids`。

#### 阶段 3 · L1 战术领域结构与交互互证（`level: "L1"`）
将 `ooad` 要素与功能流程落实为「结构 + 交互」双翼互证：
- **领域类图（`class`）**：遵循 Ivar Jacobson **BCE 鲁棒性三明治**（Boundary 接入 / Control 用例编排 / Entity 领域实体隔离）与 Craig Larman **GRASP 九大职责分配原则**（信息专家、创建者、低耦合、高内聚、多态、纯虚构、受保护变化），践行 **Tell, Don't Ask**（让数据所有者承担行为而非沦为贫血模型）。将 `ooad` 落地为 `class`、`interface`、`abstract_class`、`enum`、`service`、`value_object`，接口必须有 `realization` 实现类（防 `UML-INT-02`），详见 `plugin/class-diagram-design/SKILL.md`、`plugin/design-principles/SKILL.md` 与 `plugin/design-patterns/SKILL.md`；
- **时序子图（`sequence`）**：挂载在对应 `UseCase` 下（`owner_element_id` + `parent_diagram_id` 构成面包屑下钻）。**跨图复用同一 `SemanticElement.id`** 创建 `NodePresentation`（`node_type: "lifeline"`），消息文本严禁手写序号（统一由引擎动态生成），将 `FR` 异常分支与 `AC` 消化为精准包裹消息行的 `combined_fragment`（`alt` / `opt` / `loop`），详见 `plugin/sequence-diagram-design/SKILL.md`；
- **OOAD 成员反哺补齐**：若时序消息揭示了类上尚未声明的方法，或 `query_project(scope="traceability")` 提示 `missing_ooad_members`，调用 `apply_batch` 的 `provision_ooad_member` 自动解析 `member_dsl` 补齐目标成员并绑定 `requirement_id`。

#### 阶段 4 · L2 状态不变式、数据范式与清洁架构（`level: "L2"`）
彻底消化 `BR` 业务规则、持久化不变式与 `NFR` 质量属性：
- **状态机子图（`state-machine`）**：依据 David Harel Statecharts 语义挂载在核心领域类下（`owner_element_id` 指向类），将 `BR` 守卫条件与迁移副作用精确写入 `SemanticRelation` 的 `guard` / `effect` 及 `State.state_behaviors`（`entry` / `do_activity` / `exit`），详见 `plugin/state-machine-design/SKILL.md`；
- **双模 ER 与范式工程（`entity-relationship`）**：概念阶段采用 Peter Chen 氏 `er_entity` / `er_attribute` / `er_relationship` / `er-link`；逻辑/物理阶段按 IDEF1X 与 Edgar F. Codd 1NF–BCNF 范式规则落地为 `table` 与结构化 `columns`（`pk` / `fk` / `not_null` / `unique`），所有 `fk: true` 列所在表必须建立出向 `er-identifying` / `er-non-identifying` 关系（防 `ER-FK-03`），详见 `plugin/er-diagram-design/SKILL.md`、`plugin/database-design/SKILL.md` 与 `plugin/database-normalization/SKILL.md`；
- **清洁/六边形架构与 ATAM（`component` / `deployment` / `composite-structure`）**：遵循依赖倒置（外层基础设施通过端口适配器依赖内层领域接口），按需消化高并发、隔离、容灾等 SEI ATAM 质量属性场景，详见 `plugin/architecture-design/SKILL.md` 与 `plugin/component-deployment-design/SKILL.md`。

#### 阶段 5 · 正交交叉证伪与可追溯性门禁
提交前执行全链路证伪与闭环门禁（详见 `plugin/requirement-tracing/SKILL.md`）：
1. **五维正交交叉证伪**：逐项核验「用例⇄时序、时序⇄类图、类图⇄状态机、类图/DFD⇄ER表、接口/外键⇄实现/引用」五条一致性约束；
2. **分图种确定性布局**：仅对本轮新建或明确要求重排的图表调用 `auto_layout(path, diagram_id, preserve_pinned=true)`，**严禁破坏人类 `pinned` 坐标**；
3. **AC 印证与四级漏斗达标**：确保每条 `AcceptanceCriterion` 的 `verified_by_element_ids` 或 `verified_by_relation_ids` 已绑定，运行 `query_project(path, scope="traceability")` 核对四级漏斗指标与 4 列核对表，确保核心需求达 `full_loop` 且 `missing_ooad_members` 清零；
4. **全量规则清零**：调用 `validate_project(path)`，确认 `error_count == 0` 且 10 类静态规则码归零；若有导出需要则调用 `export_diagram`。

### 反向演进治理环与黑盒逆向 SOP（编码与存量代码治理）

模型通过阶段 5 门禁后，或面对既有黑盒代码仓时，按以下 SOP 执行治理（详见 `plugin/architecture-code-governance/SKILL.md`）：
1. **黑盒代码逆向与单项目双空间 SOP**：对新建或既有设计项目调用 `sync_code(mode="reverse")` 生成/幂等刷新 `90_code_reality`（`layer="reversed"`）分层空间，自动保留已富化逻辑名、需求绑定与 `realized_by_ids` 桥接 ➔ 调用 `query_project(scope="gap_analysis")` 审查未编码设计、野生代码与契约偏离 ➔ 调用 `query_project(scope="enrichment_todo")` 拉取待富化清单 ➔ 通过 `apply_batch` 补齐中文 `logical_name`、归纳 As-Is 现状需求并消除架构异味；
2. **灰盒开发契约查询 SOP**：开发前优先调用 `query_project(scope="context_pack", requirement_id=...)` 或 `astahrust context-pack <项目.json> --req <REQ_ID>` 获取需求 AC、方法契约（`endpoint`、`preconditions`、`postconditions`）、已桥接的 `reversed_implementations`、`source_path` 与 `mapped_table_id` 物理表结构，**绝不瞎猜黑盒实现**；
3. **纯净代码契约投影与偏离显影**：调用 `export_code` 输出纯净 Java 21 骨架（绝不生成构建/框架配置），编码后通过 `sync_code(mode="check" -> "apply", agent_added=true)` 显影漂移并由人类专家读图裁决（补绑 `requirement_ids` 吸纳或 `rollback_journal` 整批驳回）。

## Kruchten 4+1 视图与 C4 渐进缩放对齐表

| Kruchten 4+1 视图 | C4 缩放层级 | AstahRust `level` | 对应 `DiagramKind` | 核心关注点与职责 |
| :--- | :--- | :--- | :--- | :--- |
| **Scenario 视图**（+1 中心） | L0 Context | `L0` | `use-case`、`requirement`、`mind-map`、`matrix` | 系统边界、干系人/外部系统目标与需求-设计映射矩阵 |
| **Logical 逻辑视图** | L1 Container / Domain | `L1` | `class`、`sequence`、`communication`、`data-flow` | 领域词汇、BCE 分层、GRASP 职责、对象间消息协作与数据守恒 |
| **Process 进程与行为视图** | L1 – L2 | `L1` / `L2` | `activity`、`flowchart`、`state-machine`、`timing` | 并发分叉、泳道职责、状态生命期不变式与时序约束 |
| **Development 开发视图** | L2 Component / Code | `L2` | `component`、`composite-structure` | 模块依赖倒置、端口适配器内部装配与包导出拓扑 |
| **Physical 物理与数据视图** | L2 Data / Infra | `L2` | `entity-relationship`、`deployment` | 概念/逻辑/物理数据范式、外键约束及运行节点/制品部署拓扑 |

## George Fairbanks 风险驱动选型矩阵（Risk-Driven Modeling）

反对教条式建满 16 张图——**建模精度必须精准投入到最高风险与最高复杂度的领域**：

| 业务复杂度 / 架构风险信号 | 必选核心图（Must-Have） | 按需补充图（On-Demand） | 禁止冗余场景 |
| :--- | :--- | :--- | :--- |
| **需求边界模糊 / 多干系人博弈** | `use-case` + `requirement` | `mind-map`（发散梳理）、`matrix`（覆盖评审） | 禁止直接跳过需求拆解硬画 `class` 或 `table` |
| **跨系统数据交换 / 批处理管道** | `data-flow` + `use-case` | `activity`（带对象流/泳道） | 纯无状态内存计算无需强行建 `entity-relationship` |
| **复杂核心域逻辑 / 多策略分支** | `class` + `sequence` | `communication`（聚焦拓扑）、`design-patterns` | 简单 CRUD 实体禁止滥用抽象工厂/访问者等过度模式 |
| **严格生命周期 / 并发状态迁移** | `state-machine` + `class` | `timing`（硬实时/超时窗口） | 无状态转换的值对象或常量枚举禁止画 `state-machine` |
| **强一致性持久化 / 多表关联** | `entity-relationship` + `class` | `database-normalization`（消解冗余） | 仅内存临时 DTO 禁止混入物理 `table` |
| **分布式隔离 / 高可用 / 多端部署** | `component` + `deployment` | `composite-structure`（端口内部连接） | 单体原型未涉及独立进程与网络拓扑时不建 `deployment` |

## 全部 18 个子技能路由表

| 阶段 / 类别 | 任务场景与工程关注点 | 必读技能文件 |
| :--- | :--- | :--- |
| **总控编排** | 端到端五阶双环编排、MCP 工具契约、跨图协调与全局红线 | `plugin/modeling/SKILL.md`（本文件） |
| **阶 1 · 需求** | `.docx` 切片、词性标注、EARS 1:N 拆解、OOAD 提取、术语词典 | `plugin/requirements-engineering/SKILL.md` |
| **阶 2 · L0/L1** | 用例图（L0 宏用例 3~6 个直线连接、L1 海平面子图 `<=12` 节点下钻） | `plugin/use-case-modeling/SKILL.md` |
| **阶 2 · L0–L2** | 数据流图（Yourdon/DeMarco 三级平衡、严禁用 `actor`、同向流聚合） | `plugin/data-flow-design/SKILL.md` |
| **阶 3 · L1** | 类图（结构化属性/操作、BCE 分层、接口实现、泛化组合） | `plugin/class-diagram-design/SKILL.md` |
| **阶 3 · L1** | 时序图（挂载用例、跨图复用、禁止手写序号、`alt`/`opt` 精准覆盖） | `plugin/sequence-diagram-design/SKILL.md` |
| **阶 3 · L1** | 活动图（泳道职责、动作流、分支判断、并发分叉与汇合） | `plugin/activity-diagram-design/SKILL.md` |
| **阶 3 · 审校** | 面向对象六大设计原则（SRP/OCP/LSP/ISP/DIP/LoD）与 GRASP 重构 | `plugin/design-principles/SKILL.md` |
| **阶 3 · 审校** | 23 种 GoF 设计模式适用性判定与落图（附 `references/gof.md`） | `plugin/design-patterns/SKILL.md` |
| **阶 4 · L2** | 状态机（挂载核心领域类、Harel 守卫 `guard`/`effect` 消化 BR） | `plugin/state-machine-design/SKILL.md` |
| **阶 4 · L2** | ER 实体关系图（Chen 氏概念模型与 Astah 逻辑/物理双模、IE 乌鸦脚） | `plugin/er-diagram-design/SKILL.md` |
| **阶 4 · L2** | 数据库物理表设计（结构化 `columns`、`PK`/`FK`/`UQ` 与约束） | `plugin/database-design/SKILL.md` |
| **阶 4 · L2** | 数据库范式审查与拆分（1NF/2NF/3NF/BCNF 消解传递与部分依赖） | `plugin/database-normalization/SKILL.md` |
| **阶 4 · L2** | 多图协同架构设计（清洁/六边形边界、ATAM 质量属性、分层拓扑） | `plugin/architecture-design/SKILL.md` |
| **阶 4 · L2** | 组件图与部署图（接口端口、构件装配、运行节点与物理制品） | `plugin/component-deployment-design/SKILL.md` |
| **阶 4 · 补充** | 业务流程图（`flowchart`）、通信图、时间图、追溯矩阵、思维导图 | `plugin/supplementary-diagrams/SKILL.md` |
| **阶 5 · 门禁** | 双向追溯、五维正交交叉证伪、`provision_ooad_member`、10 规则清零 | `plugin/requirement-tracing/SKILL.md` |
| **反向治理环** | 纯净代码导出、适应度漂移审查、反向同步 `agent_added` 上图与回滚 | `plugin/architecture-code-governance/SKILL.md` |

## 绝对红线

- **严禁手改 JSON**：任何修改必须通过 `apply_batch`（或 `sync_code(mode="apply")`）提交，确保通过 `validate_invariants()` 与 `JournalEntry` 日志记录。
- **严禁中英拼接命名**：`name` 必须保持纯英文物理标识符，中文业务名写入 `logical_name`，严禁 `"CareSubject (受照护人)"` 类拼接；UML/DB 关键字保持英文原样。
- **严禁大杂烩单图**：必须严格执行父子图分层下钻（`owner_element_id` + `parent_diagram_id`）与单图认知负荷上限，严禁把全量用例、全量加工/存储或几十个流程节点塞入同一张图。
- **严禁新建同名重复语义节点**：同一语义概念在不同图中必须复用同一个 `SemanticElement.id` 添加 `NodePresentation`。
- **严禁瞎猜黑盒实现**：开发前必须优先通过 `query_project(scope="context_pack")` 或 `astahrust context-pack` 查询需求 AC、方法契约、`source_path` 与物理表结构。
- **严禁破坏人类锁定版面**：除非人类明确要求全图重排，否则 `auto_layout` 必须保持 `preserve_pinned: true`。
- **严禁越界生成构建配置**：`export_code` 只输出纯净代码模块结构，严禁混入 `pom.xml`、`build.gradle`、Spring XML/YAML 等项目构建配置或框架基础设施代码。
- **静态图面质量红线**：每次改图后必须用 `validate_project` 自检全过，确保 **`LAY-OVERLAP-01` / `LAY-PIERCE-02` / `LAY-CROSS-03` / `MOD-DENSITY-01` / `UML-UC-01` / `UML-DEP-01`** 零告警。
- **严禁跳过闭环自证**：交付前必须附带项目绝对路径、`validate_project` 问题统计与 `query_project(scope="traceability")` 四级覆盖率指标摘要，不得声称画布已自动打开。
