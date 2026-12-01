---
name: supplementary-diagrams
description: Use when the text needs a SysML requirement diagram, flowchart, communication diagram, timing diagram, traceability matrix, or mind map, and the other modeling skills do not cover that kind. 当需要 SysML 需求图（requirement）、业务流程图（flowchart）、通信图、时间图、矩阵图或思维导图时使用。
---

# 补充与系统工程视图（需求图 / 流程图 / 通信图 / 时间图 / 矩阵图 / 思维导图）

本技能覆盖除核心 UML/DFD/ER 之外的 **6 类补充与系统工程视图**：`requirement`（SysML 需求工程视图）、`flowchart`（ISO 5807 通用/算法流程图）、`communication`（协作空间拓扑图）、`timing`（实时系统时间约束波形图）、`matrix`（双向追溯与 CRUD 矩阵）与 `mind-map`（问题域发散收敛树）。仅当需求正文或治理目标明确需要对应视角时按需创建，不替代核心用例、时序、类图与 ER 图。

工具调用契约（10 个 V2 MCP 工具、全系统 16 种 `DiagramKind`）见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**。

## 六种视图的结构化选型与语义映射

| 适用场景 | `DiagramKind` | 推荐 `SemanticKind` / `node_type` | 推荐 `RelationKind` |
| :--- | :--- | :--- | :--- |
| 构建 SysML 端到端需求派生、架构满足与测试验证治理树 | `requirement` | `requirement`、`test_case`，以及**跨图复用**既有 `class` / `component` / `service` / `table` / `use_case` ID | `derive`、`satisfy`、`verify`、`trace` |
| 表达 ISO 5807 通用业务流转、算法步骤与条件分支注释 | `flowchart` | `initial_node`、`action` / `process`、`decision` / `choice_state`、`note`、`final_node`、`system_boundary` / `swimlane`（**严禁混入 DFD `data_store`**） | `control-flow`（实线主流程，分支注明条件）、`note-link` / `dependency`（虚线文档或步骤注释） |
| 强调对象间的协作空间拓扑而不强调严格垂直时间轴 | `communication` | 复用已有 `actor` / `lifeline` / `class` / `service` ID | `sync-message` / `async-message` / `return-message` / `association`（带层级消息编号前缀 `1: ...`, `1.1: ...`） |
| 强调实时系统状态随精确时间刻度、超时阈值与截止窗口变化 | `timing` | 顶层轨道复用 `lifeline` / `actor`；轨道内状态使用 `state`（`parent_node_id` 指向轨道） | `transition`（同轨演进，标明 `guard`/超时如 `"paid < 15m"`）、`async-message` / `sync-message`（跨轨事件） |
| 展示两组要素（需求/用例 × 类/组件/表/测试用例）的双向追溯与 CRUD 映射 | `matrix` | 全局动态矩阵（画布 `nodes` 可留空），自动聚合 `requirement` / `use_case` × `class` / `component` / `table` / `er_entity` / `test_case` | `satisfy`、`verify`、`trace`、`derive`、`data-flow` |
| 梳理问题域高阶愿景、干系人关切与发散收敛层级树 | `mind-map` | `mind_topic`（或复用 `requirement`） | `association` / `derive` / `trace` |

> **跨图复用与双语分离铁律**：在 `requirement`、`flowchart`、`communication` 与 `timing` 中引用已有需求对应实体、用例、类、服务、组件或状态时，**必须复用原 `SemanticElement.id`** 创建 `NodePresentation`，严禁为补充图另建同名重复元素。同时遵循中英双语物理/逻辑分离规范：`name` 保持纯英文物理标识符、`logical_name` 承载简明中文业务名（严禁 `"English (中文)"` 拼接），UML/系统关键字保持英文原样。

## 重点视图建模与导出规范

### 1. SysML 需求工程视图（`requirement`）

用于建立从高层需求、派生细化规则到架构实现元素与测试用例的**端到端需求治理树**：
- **核心节点**：
  - `requirement`：需求图元节点（建议填入 `code` 如 `"FR-01"`、`"BR-01"` 并绑定 `requirement_ids`）；
  - `test_case`：测试验证用例节点（填入 `code` 如 `"TC-01"` 并绑定 `requirement_ids`）；
  - **既有设计节点复用**：直接使用项目内已有 `class`、`component`、`service`、`table` 或 `use_case` 的 `SemanticElement.id` 挂载 `NodePresentation`。
- **四大治理关系及方向铁律**：
  - `derive`（派生细化）：由子需求/派生规则（`source_id`）指向父需求/上位目标（`target_id`），表达需求分解与约束派生；
  - `satisfy`（架构/领域满足）：由实现该需求的设计/架构元素（`source_id`，如核心类或组件）指向 `requirement`（`target_id`）；
  - `verify`（验证印证）：由 `test_case` 或验证手段（`source_id`）指向 `requirement`（`target_id`）；
  - `trace`（一般追溯）：由其他相关工程元素（`source_id`）指向 `requirement`（`target_id`），补齐端到端追溯链路。

#### SysML 需求图批量 `ops` 示例片段

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "创建 SysML 需求治理视图并建立 derive/satisfy/verify/trace 追溯关系",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_rq_fr1",
      "kind": "requirement",
      "name": "在线预约挂号与库存锁号",
      "code": "FR-01",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_rq_br1",
      "kind": "requirement",
      "name": "就诊前两小时退号冻结守卫",
      "code": "BR-01",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_br1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_tc_01",
      "kind": "test_case",
      "name": "test_lock_slot_and_cutoff_guard",
      "code": "TC-01",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>", "<req_br1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_rq_drv",
      "kind": "derive",
      "name": "",
      "source_id": "$el_rq_br1",
      "target_id": "$el_rq_fr1"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_rq_sat",
      "kind": "satisfy",
      "name": "",
      "source_id": "<existing_appointment_class_id>",
      "target_id": "$el_rq_fr1"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_rq_ver",
      "kind": "verify",
      "name": "",
      "source_id": "$el_tc_01",
      "target_id": "$el_rq_fr1"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_rq_trc",
      "kind": "trace",
      "name": "",
      "source_id": "<existing_appointment_component_id>",
      "target_id": "$el_rq_br1"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_req",
      "kind": "requirement",
      "name": "L0_系统需求治理追溯图",
      "level": "L0",
      "owner_package_id": "<pkg_l0_id>"
    },
    { "op": "add_node_presentation", "ref_id": "$nrq_1", "diagram_id": "$diag_req", "element_id": "$el_rq_fr1", "node_type": "requirement", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nrq_2", "diagram_id": "$diag_req", "element_id": "$el_rq_br1", "node_type": "requirement", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nrq_tc", "diagram_id": "$diag_req", "element_id": "$el_tc_01", "node_type": "test_case", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nrq_cls", "diagram_id": "$diag_req", "element_id": "<existing_appointment_class_id>", "node_type": "class", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nrq_cmp", "diagram_id": "$diag_req", "element_id": "<existing_appointment_component_id>", "node_type": "component", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_req", "relation_id": "$rel_rq_drv", "kind": "derive", "source_node_id": "$nrq_2", "target_node_id": "$nrq_1", "label": "" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_req", "relation_id": "$rel_rq_sat", "kind": "satisfy", "source_node_id": "$nrq_cls", "target_node_id": "$nrq_1", "label": "" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_req", "relation_id": "$rel_rq_ver", "kind": "verify", "source_node_id": "$nrq_tc", "target_node_id": "$nrq_1", "label": "" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_req", "relation_id": "$rel_rq_trc", "kind": "trace", "source_node_id": "$nrq_cmp", "target_node_id": "$nrq_2", "label": "" }
  ]
}
```

### 2. 业务/算法流程图（`flowchart`）
- **工程选型判据（`flowchart` vs `activity`）与边界禁令**：遵循 ISO 5807 规范的 `flowchart` 专注展示**单一局部流程的控制步骤、算法判断与业务规则注释（`note` + `note-link`）**；**严禁在 `flowchart` 中混入 DFD 的 `data_store`（数据存储节点应归入 `data-flow` 或 `entity-relationship` 视图）**。若正文强调跨角色 RACI 泳道并发（`fork_join`）、Petri 网 Token 同步与 `object_node` 严格 UML 活动语义，应改选 `activity`（见 `plugin/activity-diagram-design/SKILL.md`）。
- **单图认知负荷控制与父子图下钻**：
  - 单张 `flowchart` 严格控制在 **6~12 个判断/动作节点**（`action` / `decision` / `choice_state`）；
  - 严禁把整个系统的主干流程与所有异常子流程全塞入同一张长图；复杂子步骤应新建子 `flowchart` 并通过 `owner_element_id` + `parent_diagram_id` 挂载下钻。
- **节点形状与语义映射**：
  - `initial_node` / `final_node`：流程起点与终点（Mermaid 导出为双圆 `(("..."))`）；
  - `action` / `process`：业务或算法处理步骤（Mermaid 导出为圆角胶囊 `(["..."])`）；
  - `decision` / `choice_state`：条件判断菱形（Mermaid 导出为 `{"..."}`），每个出口必须标注清晰互斥的分支条件（如 `"是"` / `"否"`）；
  - `note`：关键算法说明、阈值规则或合规批注，通过 `note-link` 挂载到对应动作或判断节点；
  - `system_boundary` / `swimlane`：可选容器节点（通过子节点 `parent_node_id` 嵌套，Mermaid 自动导出为 `subgraph`）。
- **连线与导出注意**：主路径使用 `control-flow`（分支边填写清晰条件标签），步骤注释连接使用 `note-link`（导出为虚线 `-.->`）。`auto_layout` 采用 Sugiyama 分层流布局；`export_diagram(format="mermaid")` 输出 `flowchart TD`。

### 3. 实时系统时间约束波形图（`timing`）
- **工程选型判据**：当 `NFR` 或协议交互存在**硬时间窗口、超时阈值、截止期限（Deadline）或跨对象时延耦合**（如 `"paid < 15m"`、`"ack <= 150ms"`）时使用 `timing`；若仅表达调用顺序而不强调精确时间轴刻度，优先用 `sequence`。
- **多轨道组织规范**：
  - 顶层轨道节点必须为 `lifeline` 或 `actor`；
  - 每条轨道下的时序状态节点（`state`）**必须设置 `parent_node_id` 指向所属轨道的 `NodePresentation.id`**，引擎才会将其横向排列于该轨道内部时间线上；
  - 同一轨道内的状态演进使用 `transition`（在 `label` 或 `guard` 中写明精确时间窗口或超时阈值，如 `"<= 150ms"`、`"paid < 15m"`）；跨轨道超时/回调触发使用 `async-message` 或 `sync-message`。
- **布局与导出注意**：
  - `auto_layout` 会自动按多轨道水平时间轴排列（轨道纵向对齐，轨内状态横向等距排列）；
  - `export_diagram(format="mermaid")` 导出为 Mermaid `gantt` 阶段时间轴（每条 `lifeline`/`actor` 映射为一个 `section`，无子状态轨道自动生成 `Idle` 占位，未挂载轨道的独立事件映射为 `milestone`）。

### 4. 双向追溯与 CRUD 矩阵（`matrix`）
- **动态矩阵免手工排布**：`matrix` 图采用全局动态建模投影，创建 `create_diagram(kind: "matrix")` 时**画布 `nodes` 与 `edges` 可直接留空**，无需逐个手工摆格。
- **矩阵行、列与单元格徽标语义**：
  - **行（Rows）**：自动汇总项目中的 `RequirementSpec`（带 `code`）与 `use_case`；
  - **列（Cols）**：自动汇总项目中的核心 `class`、`interface`、`abstract_class`、`service`、`component`、`table`、`er_entity`、`test_case`、`data_store`、`process`；
  - **徽标优先级**：`✓ Satisfy`（需求实现）、`✓ Verify`（用例验证或 `AC` 印证）、`R·W`（表/实体/数据存储读写关联）、`• Trace`（追溯与 OOAD 关联）。
- **导出注意**：`export_diagram(format="svg")` 生成带顶部表头与底部图例的交叉矩阵表格；`export_diagram(format="mermaid")` 导出为 `flowchart LR`（划分为 `Rows["需求与用例基线"]` 与 `Cols["领域类 / 组件 / 数据实体"]` 两个 `subgraph` 并按徽标类型输出实线/虚线）。

### 5. 通信图（`communication`）与思维导图（`mind-map`）
- **通信图（`communication` vs `sequence`）**：两者底层交互语义等价，均复用 L1 `actor` / `lifeline` / `class` / `service` 语义 ID。当需要聚焦**对象之间的空间连接拓扑与职责分工**（而非垂直时间轴上的生命线激活与组合片段）时选用 `communication`，消息边采用带层级序号前缀的 `sync-message` / `async-message` / `return-message` / `association`（如 `1: placeOrder`、`1.1: lockStock`、`1.2: locked`）。
- **思维导图（`mind-map`）**：用于问题域发散探索与需求范围收敛，以中心主题 `mind_topic` 为根，使用 `association` / `derive` / `trace` 展开树状层级分支（支持跨分支 `trace` 关联），`auto_layout` 自动执行树形排布。

## 批量事务 JSON 示例（创建业务流程图与时间约束图）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "创建计价业务流程图与支付超时时间约束图",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_fc_start",
      "kind": "initial_node",
      "name": "StartPricing",
      "logical_name": "开始",
      "package_id": "<pkg_l1_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_fc_calc",
      "kind": "action",
      "name": "CalculateDiscountAndTax",
      "logical_name": "计算优惠与税费",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_fc_dec",
      "kind": "decision",
      "name": "IsAmountValid",
      "logical_name": "金额是否有效",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_fc_fallback",
      "kind": "action",
      "name": "ClampToZeroFloor",
      "logical_name": "按零元兜底并记告警",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_fc_end",
      "kind": "final_node",
      "name": "EndPricing",
      "logical_name": "结束",
      "package_id": "<pkg_l1_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_fc_1",
      "kind": "control-flow",
      "name": "",
      "source_id": "$el_fc_start",
      "target_id": "$el_fc_calc"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_fc_2",
      "kind": "control-flow",
      "name": "",
      "source_id": "$el_fc_calc",
      "target_id": "$el_fc_dec"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_fc_3",
      "kind": "control-flow",
      "name": "yes",
      "logical_name": "是",
      "source_id": "$el_fc_dec",
      "target_id": "$el_fc_end"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_fc_4",
      "kind": "control-flow",
      "name": "no",
      "logical_name": "否",
      "source_id": "$el_fc_dec",
      "target_id": "$el_fc_fallback"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_fc_5",
      "kind": "control-flow",
      "name": "",
      "source_id": "$el_fc_fallback",
      "target_id": "$el_fc_end"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_fc",
      "kind": "flowchart",
      "name": "L1_PricingFlowchart",
      "logical_name": "L1 计价业务流程图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>"
    },
    { "op": "add_node_presentation", "ref_id": "$nf_1", "diagram_id": "$diag_fc", "element_id": "$el_fc_start", "node_type": "initial_node", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nf_2", "diagram_id": "$diag_fc", "element_id": "$el_fc_calc", "node_type": "action", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nf_3", "diagram_id": "$diag_fc", "element_id": "$el_fc_dec", "node_type": "decision", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nf_3b", "diagram_id": "$diag_fc", "element_id": "$el_fc_fallback", "node_type": "action", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nf_4", "diagram_id": "$diag_fc", "element_id": "$el_fc_end", "node_type": "final_node", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_fc", "relation_id": "$rel_fc_1", "kind": "control-flow", "source_node_id": "$nf_1", "target_node_id": "$nf_2", "label": "" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_fc", "relation_id": "$rel_fc_2", "kind": "control-flow", "source_node_id": "$nf_2", "target_node_id": "$nf_3", "label": "" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_fc", "relation_id": "$rel_fc_3", "kind": "control-flow", "source_node_id": "$nf_3", "target_node_id": "$nf_4", "label": "是" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_fc", "relation_id": "$rel_fc_4", "kind": "control-flow", "source_node_id": "$nf_3", "target_node_id": "$nf_3b", "label": "否" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_fc", "relation_id": "$rel_fc_5", "kind": "control-flow", "source_node_id": "$nf_3b", "target_node_id": "$nf_4", "label": "" },
    {
      "op": "upsert_element",
      "ref_id": "$el_tm_ll",
      "kind": "lifeline",
      "name": "OrderFSM",
      "package_id": "<pkg_l2_id>",
      "requirement_ids": ["<req_nfr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_tm_s1",
      "kind": "state",
      "name": "AwaitingPay",
      "package_id": "<pkg_l2_id>",
      "requirement_ids": ["<req_nfr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_tm_s2",
      "kind": "state",
      "name": "Confirmed",
      "package_id": "<pkg_l2_id>",
      "requirement_ids": ["<req_nfr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_tm_1",
      "kind": "transition",
      "name": "paid < 15m",
      "guard": "elapsed <= 900s",
      "source_id": "$el_tm_s1",
      "target_id": "$el_tm_s2"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_tm",
      "kind": "timing",
      "name": "L2_PaymentTimeoutTiming",
      "logical_name": "L2 支付超时时间图",
      "level": "L2",
      "owner_package_id": "<pkg_l2_id>"
    },
    { "op": "add_node_presentation", "ref_id": "$nt_ll", "diagram_id": "$diag_tm", "element_id": "$el_tm_ll", "node_type": "lifeline", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nt_s1", "diagram_id": "$diag_tm", "element_id": "$el_tm_s1", "node_type": "state", "parent_node_id": "$nt_ll", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$nt_s2", "diagram_id": "$diag_tm", "element_id": "$el_tm_s2", "node_type": "state", "parent_node_id": "$nt_ll", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_tm", "relation_id": "$rel_tm_1", "kind": "transition", "source_node_id": "$nt_s1", "target_node_id": "$nt_s2", "label": "paid < 15m" }
  ]
}
```

## 布局与自检

- 新建补充视图后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`（`requirement` / `flowchart` 走分层流，`timing` 走多轨道水平轴，`mind-map` 走树形排布，`matrix` 为动态表格可省略节点排布）；
- 复核 `flowchart` 节点控制（6~12 个判断/动作节点、无 `data_store` 混用、分支条件清晰且配注释）、父子图下钻（`owner_element_id` + `parent_diagram_id`）及双语分离（`name` 纯英文、`logical_name` 中文）；
- 调用 `export_diagram` 验证 `svg` 与 `mermaid` 输出是否符合预期；
- 运行 `validate_project` 确保无孤儿节点（`DES-ORPHAN-01`）或未实现接口告警（`UML-INT-02`）。
