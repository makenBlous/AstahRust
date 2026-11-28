---
name: requirement-tracing
description: Use when the human asks for 需求追溯 or 需求跟踪 from requirements onto 用例 or 构件 already stored in a project. Also when a named target might be missing and must not be invented.
---

# 需求追溯与五维正交交叉证伪

本技能贯彻 **IEEE 29148 双向可追溯性工程准则**，负责执行 V2 项目的 **阶 5 正交交叉证伪与可追溯性门禁**：维护源条款、需求规约、流程/领域模型、数据库表与验收标准之间的精确多对多追溯关系，依托 `query_project(scope="traceability")` 核对四级漏斗与 4 列设计覆盖核对表，通过五维正交交叉证伪消解视图间的结构裂缝，并将 `validate_project` 全量 10 类静态规则码清零。

工具调用契约见 `plugin/modeling/SKILL.md`，**严禁手改项目 JSON**。

## 双向追溯哲学：前向防漏失 × 后向防黑盒

双向可追溯性是连接需求空间与设计/代码空间的唯一工程标尺：

1. **前向追溯（Forward Traceability：`SourceClause ➔ RequirementSpec ➔ Flow ➔ Model/DB ➔ AC`）**：
   - 保证源文档中的每一条有效业务陈述（`SourceClause`）都有确定需求承接（无 `SRC-UNMAPPED-01`），且每条需求均经过人类拍板（无 `REQ-OPEN-01`）；
   - 防止出现「只在用例图画了个椭圆、却没有领域类方法或数据表字段落地」的**半截子浅层实现（`REQ-SHALLOW-02`）**，迫使每一项 `FR` / `BR` / `NFR` 都穿透至可验证的 `OperationDef`、`ColumnDef`、状态转移守卫与 `AcceptanceCriterion`。
2. **后向追溯（Backward Traceability：`Code/Design Element ➔ RequirementSpec ➔ SourceClause`）**：
   - 要求项目中的每一个核心语义元素（含反向代码同步新增的 `agent_added = true` 类、服务、异常或表）都必须挂载非空的 `requirement_ids`（无 `DES-ORPHAN-01`）；
   - 从机制上阻断工程师或 Agent 凭空编造需求之外的**镀金设计（Gold-Plating）**与脱离架构控制面的**代码黑盒蔓延**：任何无法回溯到源需求的设计节点，要么补录/关联真实需求，要么作为架构冗余或越权变更予以清理或回滚。

## 核心铁律：跨图复用同一 `SemanticElement.id`

在 AstahRust V2 双层语义架构中，`SemanticElement` 存储在项目级语义仓库，`NodePresentation` 只是元素在特定图表中的视觉投影：

- **严禁为建立追溯而重复 `upsert_element` 新建同名节点**！
- 若需求已在 L0 用例或 L1 类图绑定某个 `SemanticElement`（例如 `Appointment`），要在时序图、状态机或需求追溯图中引用它时，**只能使用同一个 `element_id` 调用 `add_node_presentation`** 在目标图中新增投影。
- 若目标元素在当前项目中确实不存在，应先检查是漏建还是人类尚未确认，再在授权下通过 `apply_batch` 补建，严禁凭空捏造无关元素充数。

## 五维正交交叉证伪清单（Orthogonal Cross-View Falsification Matrix）

单一图表内部的自洽往往掩盖全局裂缝，必须利用不同视图的正交视角进行交叉证伪。每次门禁审校必须逐维核对：

| 证伪维度 | 交叉比对视角 | 证伪检查规则与必查裂缝 | 消解与修复动作 |
| :--- | :--- | :--- | :--- |
| **维度 1：用例 ⇄ 时序** | L0 `use-case` ⇄ L1 `sequence` | ① 每个核心 `use_case` 的主流程及关键异常分支是否在挂载时序图（`owner_element_id` + `parent_diagram_id`）中落地为消息交互与 `alt`/`opt` 片段？<br>② 时序图是否引入了用例图外部未声明的参与者？ | 补建挂载时序子图或用 `add_node_presentation` 复用既有元素；修正用例参与者边界并绑定同一 `requirement_ids`。 |
| **维度 2：时序 ⇄ 类图** | L1 `sequence` ⇄ L1 `class` | ① 时序每条 `sync-message` / `async-message` 调用的目标 `lifeline`，其对应 `SemanticElement` 上是否真实声明了兼容的 `OperationDef`？<br>② `missing_ooad_members` 是否为空？ | 立即调用 `apply_batch` 的 **`provision_ooad_member`**（`kind: "method"`）自动解析 `member_dsl` 幂等补齐成员并绑定 `requirement_id`。 |
| **维度 3：类图 ⇄ 状态机** | L1 `class` ⇄ L2 `state-machine` | ① 含复杂生命周期与 `BR` 规则的核心领域类是否挂载了 `state-machine`（`owner_element_id`）？<br>② `transition.guard` / `effect` 及 `state_behaviors` 是否与类的状态字段、`enum` 字面量及触发操作一致？是否存在不可达状态或死胡同？ | 补全状态迁移 `guard` / `effect`、补充类中缺失的状态字段或转移触发方法，并将 `AC` 关联到对应状态关系。 |
| **维度 4：类图 / DFD ⇄ ER 表** | L1 `class` / L0 `data-flow` ⇄ L2 `entity-relationship` | ① L1 持久化实体及 DFD `data_store` 是否在 `entity-relationship` 图中落地为 `table`（或概念 `er_entity`）及结构化 `columns`（`pk`/`fk`/`not_null`/`unique`）？<br>② DFD 加工与存储是否保持输入输出流平衡？ | 补全 `table.columns` 或调用 `provision_ooad_member(kind="column")` 补字段；补齐 DFD 缺失数据流边消解 `DFD-BAL-01`。 |
| **维度 5：接口 / 外键 ⇄ 实现 / 引用** | `interface` / `table.fk` ⇄ `realization` / `er-*` | ① 每个 `interface` 是否至少有一条 `realization` 连向实现类，且所有非注记核心元素均已投影到至少一张图？<br>② 所有标记 `fk: true` 的外键列所在表是否均有出向 `er-identifying` 或 `er-non-identifying` 关系指向主表？ | 补齐 `realization` 关系与 `add_node_presentation` 投影以清零 **`UML-INT-02`**；补齐 ER 外键关系连线以清零 **`ER-FK-03`**。 |

## 四维追溯绑定清单

要让一条 `RequirementSpec` 达成 `TraceabilityConclusion::FullLoop`（深层闭环），必须落实以下四重绑定：

1. **源条款溯源（`source_clause_ids`）**：需求必须引用至少一条有效的 `SourceClause.id`（清除 `SRC-UNMAPPED-01`）。
2. **需求拍板态（`status`）**：需求状态必须经人类或流程通过 `confirm_requirement` 拍板为 `"confirmed"`（清除 `REQ-OPEN-01`）。
3. **语义元素绑定（`element.requirement_ids`）**：
   - `functional`（`FR`）需求：**必须同时覆盖** 列 2「业务与流程设计」（`flow_elements`：`use_case` / `process` / `lifeline` / `action` 等）与 列 3「领域模型与数据表」（`model_db_elements`：`class` / `interface` / `service` / `state` / `table` 等），且至少有一个元素已投影到图表上；
   - `business_rule`（`BR`）与 `non_functional`（`NFR`）需求：至少绑定至列 3 `model_db_elements` 并完成图表投影；
   - **禁止孤儿设计**：每个非注记/伪节点核心 `SemanticElement` 的 `requirement_ids` 都必须非空（清除 `DES-ORPHAN-01`）。
4. **验收标准印证（`acceptance_criteria`）**：每条 `AcceptanceCriterion` 的 `verified_by_element_ids` 或 `verified_by_relation_ids` 必须绑定真实存在的语义元素或关系（如 `alt` 组合片段、带 `guard` 的状态转移或物理 `er-non-identifying` 关系，清除 `REQ-AC-03`）。

## 使用 `query_project(scope="traceability")` 诊断核对表

调用 `query_project(path, scope="traceability", requirement_id?)` 后，系统实时返回 `TraceabilityReport`：

### 1. 四级覆盖率漏斗（`metrics`）
- `clause_decomposition_rate`（L1 条款拆解率）：有效原文条款中被拆解引用的比例，目标 `1.0`；
- `requirement_confirmation_rate`（L2 需求确认率）：`Confirmed` 需求占比，目标 `1.0`；
- `deep_coverage_rate`（L3 架构深层覆盖率）：`conclusion == "full_loop"` 需求占比，目标 `1.0`；
- `ac_verification_rate`（L4 验收标准印证率）：已绑定设计元素或关系的 `AC` 占比，目标 `1.0`。

### 2. 四列设计覆盖核对表（`rows[]`）
逐行核对：
- **列 1 专业需求**：`code`、`category`、`priority`、`status`、`title`；
- **列 2 业务与流程设计（`flow_elements`）**：L0/L1 用例、DFD 加工/存储、时序生命线与活动节点；
- **列 3 领域模型与数据表（`model_db_elements`）**：L1/L2 类、接口、服务、构件、状态机状态与物理 ER 表；
- **列 4 覆盖状态（`conclusion`）**：`full_loop`（深层闭环）、`shallow`（浅层覆盖）、`uncovered`（完全未覆盖）。

### 3. 成员级 OOAD 补建（`missing_ooad_members` + `provision_ooad_member`）

当需求 `ooad.behaviors` 或 `ooad.attributes` 中提取的方法/属性/字段尚未在目标类或表上实现时，`row.missing_ooad_members` 会精确列出缺口（导致 `conclusion` 停留在 `shallow`）。

**补建操作**：直接通过 `apply_batch` 提交 `provision_ooad_member` 指令，无需重写整个元素：

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "补建 OOAD 缺失成员以闭合 FR-01",
  "ops": [
    {
      "op": "provision_ooad_member",
      "requirement_id": "<req_id>",
      "target_element_id": "<target_class_or_table_id>",
      "kind": "method",
      "member_dsl": "+ cancelSlot(reason: String): void"
    }
  ]
}
```

- `kind` 可选 `"method"`、`"attribute"` 或 `"column"`；
- `provision_ooad_member` 会自动解析 `member_dsl`、幂等追加成员到目标元素、将 `requirement_id` 写入元素 `requirement_ids`，并回填对应 `ooad` 条目的 `target_element_id`。

## 10 类静态规则码清零指南（`validate_project`）

调用 `validate_project(path)` 并逐一消解：

| 规则码 | 触发原因 | 消解动作 |
| :--- | :--- | :--- |
| `SRC-UNMAPPED-01` | 有效原文条款未被任何需求引用 | 补建 `upsert_requirement` 覆盖或确认无业务含义后置 `ignored: true` |
| `REQ-OPEN-01` | 存在 `assumption` / `question` 需求 | 与人类确认后执行 `confirm_requirement` 拍板转正 |
| `REQ-UNCOV-01` | 需求无任何设计元素引用 | 补建或关联领域元素写入 `requirement_ids` |
| `REQ-SHALLOW-02` | 需求处于 `shallow` 态 | 补全流程/模型双侧要素、调用 `provision_ooad_member` 补成员、完善 `AC` 绑定并确认已投影 |
| `REQ-AC-03` | `AC` 未绑定验证元素或关系 | 通过 `upsert_requirement` 写入 `verified_by_element_ids` / `verified_by_relation_ids` |
| `DES-ORPHAN-01` | 核心元素 `requirement_ids` 为空 | 补充关联所属 `RequirementSpec.id`（或对非法孤儿变更回滚） |
| `GLS-DRIFT-01` | 命名或描述命中 `forbidden_synonyms` | 按 `GlossaryTerm` 标准中英文重命名元素或成员 |
| `DFD-BAL-01` | DFD 加工或存储缺少入流或出流 | 补齐缺失的数据流关系与图上边投影 |
| `UML-INT-02` | 接口无 `realization` 或核心元素零投影 | 为接口补充实现关系；为未上图的语义元素添加 `add_node_presentation` |
| `ER-FK-03` | `fk: true` 外键列所属表无出向 ER 关系 | 补充 `er-identifying` 或 `er-non-identifying` 关系指向主表 |

## 汇报规范

追溯核对完成后，向人类报告：
1. 项目绝对路径；
2. 四级漏斗指标数值；
3. 五维正交交叉证伪检查结果及尚未 `full_loop` 的需求列表与所缺维度（flow / model_db / `missing_ooad_members` / `AC`）；
4. `validate_project` 剩余问题清单（按 10 类规则码分类），并说明本轮执行了哪些 `provision_ooad_member`、跨图投影复用或关系补全。
