---
name: architecture-code-governance
description: Use when the human wants to export pure code modules from a validated V2 model, check structural drift between source code and architecture diagrams, sync code-side additions (classes, exceptions, interfaces, signatures, relations) back onto the class diagram for visual governance, or rollback a sync via journal_id.
---

# 架构与代码双向把控规范（演进式适应度函数 × 反黑盒视觉治理）

本技能确立 AstahRust V2 在编码实现阶段的双向架构治理哲学，融合 **Neal Ford 演进式架构适应度函数（Fitness Functions）**、**模型-代码同构性（Model-Code Isomorphism）** 与 **人类专家认知负荷最小化（Visual Architecture Governance）**：

- **适应度函数自动化护栏**：把经 `validate_project` 门禁的语义模型视为架构适应度基线，通过 `sync_code(mode="check")` 持续探测代码与架构的结构性漂移（新增类型、缺失契约、签名畸变与越权依赖）。
- **模型-代码同构性**：保持包分层、类型契约与依赖拓扑在模型和源码目录之间同构映射，消除传统「设计图一交付即腐化过时、源码彻底沦为黑盒」的工程断层。
- **反黑盒显影与认知负荷最小化**：通过 `sync_code(mode="apply")` 将编码阶段的结构演进以 `agent_added = true` 高亮显影在架构类图上，让人类专家只需**「读图拍板」**而非「通读万行源码」，即可决定**补绑需求吸纳转正**还是调用 `rollback_journal` **整批驳回**。

工具调用契约见 `plugin/modeling/SKILL.md`，**严禁手改项目 JSON**。

## 核心职责边界（Strict Boundary）

在「模型 ⇄ 代码」协作中，双方有不可逾越的职责分界：

1. **模型只把控代码架构（Architecture & Contract Only）**：
   - **包结构与分层**：多级 `PackageNode` 映射到标准包目录（自动剥离编号前缀如 `03_domain` ➔ `domain`，映射多级子包路径）；
   - **类型契约**：`class`、`interface`、`abstract_class`、`enum`、`service`、`value_object`（映射为 Java 21 `record`）及可选 `er_entity`；
   - **成员签名与依赖方向**：`attributes`、`operations`（参数列表、返回类型、可见性）、继承（`generalization`）、接口实现（`realization`）、关联与依赖方向；
   - **行为约束提示**：挂载于类下的状态机（`state-machine` 守卫条件 `guard` / 动作 `effect`）与时序调用链契约。
2. **导出纯净代码模块目录，绝不干预构建与内部实现**：
   - `export_code` 仅输出干净的包目录结构与纯粹的源码文件（Java 21 `.java` 文件，附带 `@modelElement <id>` 溯源标签）；
   - **严禁生成**任何项目构建配置文件（如 `pom.xml`、`build.gradle`、`settings.gradle`）或框架 XML/YAML 配置（如 Spring Boot 配置文件）；
   - **不干预内部实现算法**：方法体仅生成标准骨架占位（如 `throw new UnsupportedOperationException("TODO: implement per model");`），具体算法逻辑、并发锁策略与底层异常捕获由开发工程师或编码 Agent 在代码侧自治填充。

## 四权分立式工程闭环（「立法 — 执法 — 司法显影 — 终审裁决」）

```text
① 立法：模型锁定分层契约与拓扑 (query_project[architecture_overview] + validate_project)
       │
       ▼
② 执法：导出纯净代码模块骨架 (export_code)  ──▶  代码局部实现自治（可能暴露异常/新策略/改签名）
       │                                                            │
       │                                                            ▼
       └──── ④ 终审裁决：人类专家读图拍板 ◀──── ③ 司法显影：适应度漂移审查与上图 (sync_code)
             (合法演进 -> 补绑 requirement_ids | 架构腐化 -> rollback_journal 整批驳回)
```

### ① 立法阶段：架构适应度基线门禁
在导出代码模块前，必须确保模型自身满足全部架构不变量：
1. 调用 `query_project(path, scope="architecture_overview")` 审查多级包层级、可导出类型清单、接口实现闭环与依赖方向；
2. 调用 `validate_project(path)`，确认 `error_count == 0`，尤其是 `UML-INT-02`（接口必须有实现类且核心元素已投影）、`DES-ORPHAN-01`（无孤儿设计）与 `GLS-DRIFT-01`（术语零漂移）全部归零。

### ② 执法阶段：导出纯净代码模块（`export_code`）
通过 `export_code` 将定稿模型投影到目标源码目录（推荐直接指向既有工程的 `src/main/java` 或独立模块源码目录）：
- **精确参数契约**（`additionalProperties: false`）：
  - `path`（必填）：V2 项目 JSON 绝对路径；
  - `out_dir`（必填）：Java 源码导出目标根目录；
  - `lang?`：目标代码语言，仅支持 `"java"`（缺省为 `"java"`）；
  - `base_package?`：可选根包名前缀（如 `"com.acme.wms"`），缺省时按模型 `PackageNode` 路径推导；
  - `package_ids?`：可选数组，仅导出指定模型包及其子包（用于分模块增量导出）；
  - `include_er_entities?`：布尔值，是否把 `er_entity` / `table` 一并导出，默认 `false`。
- 导出后向人类汇报 `out_dir` 与生成的 `files[]` 清单（`relative_path`、`java_package`、`type_name`、`element_id`、`kind`）。

**`export_code` 标准调用示例**：
```json
{
  "path": "D:/projects/coldchain/model.json",
  "out_dir": "D:/projects/coldchain/src/main/java",
  "lang": "java",
  "base_package": "com.coldchain.wms",
  "include_er_entities": false
}
```

### ③ 司法显影阶段：适应度偏离审查与反向呈现（`sync_code`）

当编码或修 Bug 阶段修改了代码结构（如新增业务异常类、提取策略实现、增删字段/方法或调整接口签名），执行两步显影：

1. **步骤 3a：只读适应度漂移审查（`sync_code(mode="check")`）**
   - 调用 `sync_code`（默认 `mode: "check"`），静态解析源码并比对模型契约，返回结构化 `CodeDriftReport`：
     - `in_sync`（布尔值，是否完全同构）与 `scanned_files`（扫描文件数）；
     - `added_in_code`：代码新增但模型尚未收录的类型、继承/实现/关联关系、字段与方法；
     - `missing_in_code`：模型已定义但代码目录缺失的类型或成员；
     - `signature_mismatches`：同名方法参数列表、可见性或返回类型与模型契约不一致的破损记录。
2. **步骤 3b：原子反向同步上图（`sync_code(mode="apply")`）**
   - 传入 `mode: "apply"`（可选指定 `target_diagram_id` 投影目标类图，缺省时自动定位或新建同步类图）：
   - 引擎以**原子批事务**执行反向同步：
     - 自动创建缺失的包节点与语义元素；
     - 自动识别继承异常基类的类型并打上 `stereotypes: ["exception"]`；
     - 自动补全 `realization` / `generalization` / `association` 关系及类图边投影；
     - **全部代码侧反向新增的元素强制标记 `agent_added = true`**（画布视觉高亮标牌）并生成可审计的 **`journal_id`**；
     - 自动过滤构造器及字符串文本块中的伪代码片段，防止污染模型。
   - `sync_code` 内置 `auto_layout` 参数（默认 `true`），且在有 `target_diagram_id` 时以 `preserve_pinned = true` 执行增量布局，**严禁破坏人类已锁定的核心版面**。

**`sync_code` 精确参数契约**（注意：**无 `package_ids` 参数**，且开启 `additionalProperties: false`，切勿传入未定义字段）：
- `path`（必填）：项目 JSON 文件路径；
- `src_dir`（必填）：待扫描的 Java 源码根目录；
- `mode?`：`"check"`（默认，只读检查漂移）、`"apply"`（增量同步回模型并落盘）或 `"reverse"`（Java+SQL 四阶金字塔全量黑盒逆向建模）；
- `lang?`：仅支持 `"java"`（缺省为 `"java"`）；
- `base_package?`：可选基础包名前缀（如 `"com.coldchain.wms"`）；
- `sql_dir?`：`mode="reverse"` 时可选 SQL DDL 迁移目录（协同解析物理表与外键）；
- `project_name?`：`mode="reverse"` 且目标项目新建时生效的项目名；
- `max_nodes_per_diagram?`：`mode="reverse"` 时单图最大节点数阈值；
- `target_diagram_id?`：可选目标类图 ID，用于投影反向同步的新增节点与关系边；
- `include_er_entities?`：是否将 ER 表/实体纳入结构比对，默认 `false`；
- `auto_layout?`：`mode="apply"` 且存在 `target_diagram_id` 时是否自动执行增量布局（保护 `pinned`），默认 `true`。

**`sync_code` 标准调用示例**：
```json
{
  "path": "D:/projects/coldchain/model.json",
  "src_dir": "D:/projects/coldchain/src/main/java",
  "mode": "check",
  "lang": "java",
  "base_package": "com.coldchain.wms"
}
```
```json
{
  "path": "D:/projects/coldchain/model.json",
  "src_dir": "D:/projects/coldchain/src/main/java",
  "mode": "apply",
  "lang": "java",
  "base_package": "com.coldchain.wms",
  "target_diagram_id": "diag_l1_domain_class",
  "include_er_entities": false,
  "auto_layout": true
}
```

### ④ 终审裁决阶段：五大架构腐化审校准则与决策闭环

`sync_code(mode="apply")` 完成后，向人类汇报 `journal_id`、`diagram_id`、标记 `agent_added = true` 的新增元素列表、`signature_mismatches` 与 `issues`。人类专家（与辅助审校 Agent）对照以下 **五大架构腐化审校准则** 在画布上完成读图裁决：

| 审校准则 | 核心诊断问题 | 判定结论与工程处置 |
| :--- | :--- | :--- |
| **① 依赖方向违例** | 新增 `association` / `dependency` / `realization` 是否违背整洁/六边形架构「依赖向内指向领域核心」原则？（例如 `domain` 包内类直接依赖 `infrastructure` 或 `adapter` 具体实现类） | **严重架构腐化** ➔ 调用 `rollback_journal` 整批撤销，要求外层实现内层定义的 `interface` 端口。 |
| **② 分层跨级穿透** | 表现层/接入边界（Boundary）是否跳过应用编排服务（Control/Service）直连仓储实现，或外部直接篡改聚合根内部状态？ | **分层边界坍塌** ➔ 调用 `rollback_journal` 整批撤销，恢复 BCE 鲁棒性三明治隔离。 |
| **③ 公开契约擅自破损** | `signature_mismatches` 中是否存在未经模型评审擅自删改接口参数、返回类型或可见性，破坏上下游调用契约的变更？ | **契约破坏风险** ➔ 核对受影响时序图调用链；未经授权则回滚，确需演进则同步修订时序图与 `AC`。 |
| **④ 贫血与上帝类畸变** | 代码新增字段与方法是否导致核心领域类退化为仅有 getter/setter 的贫血数据袋，或把无关职责全部塞入单个「上帝类」违背 SRP？ | **模型质量退化** ➔ 拒绝直接放行，指导重构将领域规则归位至所属实体或拆出独立领域服务。 |
| **⑤ 良性演进识别与吸纳** | 新增节点是否属于合理局部演进？（例如：因异常场景暴露新增的 `«exception»` 领域异常、遵循 OCP 提取的策略 `realization` 实现类、或消除基本类型偏执的 `value_object`） | **良性演进放行** ➔ 保留同步结果，按 `plugin/requirement-tracing/SKILL.md` 为 `agent_added = true` 核心元素**补绑 `requirement_ids`** 消除 `DES-ORPHAN-01`，执行 `validate_project` 归零转正。 |

**整批回滚标准调用示例**：
```json
{
  "path": "D:/projects/coldchain/model.json",
  "journal_id": "<sync_code 返回的 journal_id>"
}
```

## 黑盒代码逆向、单项目双空间分析与灰盒契约 SOP

### 1. 黑盒代码逆向与单项目双空间同构治理 SOP
AstahRust 支持在同一项目工程（`ProjectDocument`）内共存**正向设计空间（`layer="design"`）**与**代码现状逆向空间（`90_code_reality`，`layer="reversed"`）**，并通过正向元素 `realized_by_ids` 建立跨空间落地桥接：
1. **阶段 A（幂等结构逆向落图与自动桥接）**：对新建或已有正向设计项目调用 `sync_code(path, src_dir, mode="reverse", sql_dir?)`（或 CLI `astahrust reverse-code <project.json> --src ...`），自动完成 Flyway SQL 演进合并、Spring/MyBatis 语义解析、`InfraGlue`/`Mapper` 噪音折叠、业务子域聚类及 `L0 ➔ L1 ➔ L2` 金字塔图表生成；在已有项目上执行时会**幂等无损刷新 `90_code_reality` 空间**（保留已富化 `logical_name`、`requirement_ids` 与桥接关系，绝不篡改正向设计图表/包与当前打开焦点页），自动执行 `Design ↔ Reversed` 语义桥接，并附带 `gap_summary`；
2. **阶段 B（双空间架构差距诊断）**：调用 `query_project(path, scope="gap_analysis")`（或 CLI `astahrust gap-analysis <project.json>`），核查三类核心差距：
   - **设计未编码缺口（`unimplemented_designs`）**：已有正向契约但尚无对应逆向代码落地的设计类/接口/服务/表；
   - **野生代码与子域聚合（`shadow_code_items` / `shadow_subdomains`）**：代码侧存在但尚未纳管回正向设计与需求基线的核心模块（可通过纳管流程转为设计元素并补建 `REQ-ASIS-xxx`）；
   - **已映射契约偏离（`contract_drifts`）**：已建立 `realized_by_ids` 桥接的设计元素与真实代码实现之间存在的方法/字段/列缺失或显著规模落差；
3. **阶段 C（语义富化与债务清理）**：调用 `query_project(path, scope="enrichment_todo")` 拉取待补全中文名、待归纳需求及架构异味清单，通过 `apply_batch`（`UpsertPackage.layer`、`UpsertElement.origin` / `realized_by_ids`）补齐包/类/方法/字段 `logical_name`、归纳 As-Is 现状需求并绑定 `requirement_ids`（以及 `source_path`、`mapped_table_id`、方法 `endpoint`/`preconditions`/`postconditions`），协同消除 `cyclic_domain` / `god_class` / `orphan_table` / `direct_controller_mapper` 等异味；
4. **双空间静态校验与代码导出隔离**：`validate_project` 中 `DES-ORPHAN-01`、`UML-INT-02`、`DFD-BAL-01` 会自动跳过 `Reversed` 代码现状元素（但继续严格审计逆向图表的几何布局红线），`export_code` / `sync_code(check|apply)` 默认隔离 `90_code_reality` 空间，防止把现状代码误当成正向待生成契约。

### 2. 灰盒开发契约查询 SOP（严禁瞎猜黑盒实现）
在修改任何代码或实现新需求前，**必须先查询灰盒契约包**，禁止直接盲猜黑盒实现或全仓瞎搜：
- 通过 MCP 调用 `query_project(path, scope="context_pack", requirement_id="<需求ID或编号>")`（或按 `element_id` / `query` 检索）；
- 或在终端执行 CLI：`astahrust context-pack <项目.json> --req <REQ_ID>`；
- 若正向设计元素已通过 `realized_by_ids` 桥接至 `Reversed` 元素，`context_pack` 会自动附带 `reversed_implementations` 详情（真实 `source_path`、HTTP `endpoints`、前置条件与方法摘要）；
- 直接基于返回的**需求验收标准（AC）、关联方法签名与 `endpoint`/`preconditions`/`postconditions`、`source_path` 定位、`reversed_implementations` 及 `mapped_table_id` 对应物理表结构**开展精准编码。

## 绝对红线

- **严禁生成构建与框架配置**：绝不通过本工具体系输出 `pom.xml`、`build.gradle`、Spring XML/YAML 等项目配置，保持模块输出纯净。
- **严禁向 `sync_code` 传入未定义参数**：严格遵守 `sync_code` 的 schema 契约（`additionalProperties: false`，绝不传入 `package_ids`）。
- **严禁跳过 `mode="check"` 盲目同步**：在反向落图前应先执行 `sync_code(mode="check")`，明确呈现漂移全貌后再决定是否 `apply`。
- **严禁瞎猜黑盒实现**：编码前必须先调 `query_project(scope="context_pack")` 或 `astahrust context-pack` 获取契约、`source_path` 与关联物理表。
- **静态图面质量红线**：每次改图或同步上图后必须调用 `validate_project` 自检全过，确保 **`LAY-OVERLAP-01`（节点重叠）/ `LAY-PIERCE-02`（连线穿芯）/ `LAY-CROSS-03`（连线交叉）/ `MOD-DENSITY-01`（单图过密）/ `UML-UC-01` / `UML-DEP-01`** 零告警。
- **严禁抹除 `agent_added` 或丢失 `journal_id`**：必须保留代码反向新增元素的 `agent_added = true` 标识，并在汇报中明示 `journal_id`，确保任何架构偏离都可随时无损回滚。
- **严禁破坏已锁定版面**：同步后或独立调用 `auto_layout` 必须保持 `preserve_pinned: true`。
