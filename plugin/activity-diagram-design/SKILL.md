---
name: activity-diagram-design
description: "Use when the human asks for an 活动图, or for cross-role workflow steps, concurrency, and branches, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 状态机, 组件图, or 部署图."
---

# 活动图设计（工作流编排与并发分支）

活动图（`kind: "activity"`）基于 **UML 2.x Token 语义（Petri 网控制令牌与对象令牌流动）**，用于精确表达跨角色泳道责任分工、条件分支、并行分叉/同步汇合与单据对象流转。工具调用契约（10 个 V2 MCP 工具、16 种 `DiagramKind`）见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**。

## 行为与流程五视图精确选型决策矩阵

在动笔建模前，先对照决策矩阵选择最贴切的视图，避免图种错配：

| 建模关注核心 | 首选 `DiagramKind` | 适用特征与禁止混用边界 |
| :--- | :--- | :--- |
| **跨角色流程编排与并发同步** | **`activity`**（本技能） | 需明确岗位/子系统泳道（`swimlane`）、并行分叉汇合（`fork_join`）、条件分支（`decision`）与流转单据（`object_node`） |
| **直观业务步骤、I/O 与文档归档** | `flowchart` | 偏向通俗单线或条件流、输入/输出表单与生成文档批注（见 `plugin/supplementary-diagrams/SKILL.md`） |
| **对象间精确消息调用契约** | `sequence` | 聚焦具体类/服务实例之间按时间轴排列的同步/异步方法调用与 `alt`/`opt` 片段（见 `plugin/sequence-diagram-design/SKILL.md`） |
| **单一领域实体的生命周期不变式** | `state-machine` | 聚焦**单个实体**（如 `Order`、`Appointment`）在离散状态间受事件与守卫驱动的迁跃（见 `plugin/state-machine-design/SKILL.md`） |
| **数据变换管道与存储平衡** | `data-flow` | 聚焦静态数据名词包在外部实体、加工与存储间的变换与守恒，严禁画控制分支（见 `plugin/data-flow-design/SKILL.md`） |

## 强类型节点与 Petri 网 Token 流规范

1. **图种与层级**：`create_diagram` 设置 `kind: "activity"`，按颗粒度选 `level: "L0"` 或 `"L1"`；若细化某用例内部流程，必须绑定 `owner_element_id` 指向对应 `use_case` ID。
2. **标准 `SemanticKind`**：
   - `swimlane`：RACI 责任泳道容器（内部动作节点通过 `parent_node_id` 归属泳道）；
   - `initial_node`：令牌起点伪节点；
   - `action`：具体业务动作或处理步骤（绑定 `requirement_ids`）；
   - `decision`：条件判定（Branch）或互斥汇聚（Merge）菱形节点；
   - `fork_join`：并发分叉（Fork）与同步汇合（Join）条；
   - `object_node`：流程中承载业务载荷的数据或单据对象节点（可配合 `data-flow` 表达数据传递）；
   - `final_node`：令牌消费终点伪节点。
3. **控制流边（`RelationKind::ControlFlow`）**：
   - 使用 `kind: "control-flow"`；
   - 分支判定边在 `SemanticRelation.guard` 与 `EdgePresentation.label` 中写入正文中的分支条件（如 `"[审核通过]"`、`"[退回修改]"`），无条件衔接可留空或简写动作衔接。

## 核心工程校验准则

### 1. 泳道（`swimlane`）RACI 责任切分与跨泳道交接点（Handoff）风险识别

- **责任单归属**：每条泳道必须对应一个明确的**执行主体（RACI 中的 Responsible/Accountable 角色、部门、外部系统或微服务边界）**；
- **跨泳道交接点（Handoff）审查**：凡是 `control-flow` 或 `data-flow` 跨越 `swimlane` 容器边界的连线，均属于高风险工程交接点（涉及权限交割、网络异步、超时等待、重复投递或状态不一致）。建议在关键交接点附带 `object_node` 明确传递契约，或在需求/设计中核对幂等与超时补偿规则。

### 2. 分支决策完备互斥性（`decision`）

- **MECE 完备互斥铁律**：从同一 `decision` 引出的全部出口控制流必须附带**互斥且穷尽（MECE）**的 `[guard]` 条件（如 `[距就诊 >= 2h]` 与 `[距就诊 < 2h]`，或使用 `[else]` 兜底），防止 Token 在运行时陷入死锁或出现二义性双触发；
- 多条互斥分支重新汇流时，应使用 `decision`（Merge 菱形，多入一出的逻辑或汇聚），**严禁把互斥分支接入 `fork_join` 同步条**。

### 3. 并发分叉汇合对称性（`fork_join`）

- **对称配对与反混用铁律**：`fork_join` 分叉出的多条并行 Token 流，在逻辑上**必须配对使用 `fork_join` 同步汇合（Join，等待所有并发行流到达后再向下释放单个 Token）**，或使各独立并行支路各自合法到达 `final_node` 消费终结；
- **绝对禁令**：**严禁混用 `fork_join` 与 `decision`**——若将 `decision` 引出的单选互斥支路直接连向 `fork_join` 汇合条，另一侧永远无 Token 到达，按 Petri 网语义将导致流程永久死锁。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建 L1 业务活动图（含泳道、动作、判定分支与控制流）",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_lane",
      "kind": "swimlane",
      "name": "门诊导诊台",
      "package_id": "<pkg_l1_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_init",
      "kind": "initial_node",
      "name": "开始",
      "package_id": "<pkg_l1_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_act1",
      "kind": "action",
      "name": "核验退号凭证",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_br1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_dec",
      "kind": "decision",
      "name": "是否符合退号条件",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_br1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_act_ok",
      "kind": "action",
      "name": "执行退号并释放号源",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_act_reject",
      "kind": "action",
      "name": "拦截并提示线下特批",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_br1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_final",
      "kind": "final_node",
      "name": "结束",
      "package_id": "<pkg_l1_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_1",
      "kind": "control-flow",
      "name": "",
      "source_id": "$el_init",
      "target_id": "$el_act1"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_2",
      "kind": "control-flow",
      "name": "",
      "source_id": "$el_act1",
      "target_id": "$el_dec"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_3",
      "kind": "control-flow",
      "name": "符合条件",
      "guard": "距就诊 >= 2h 或人工特批",
      "source_id": "$el_dec",
      "target_id": "$el_act_ok"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_3b",
      "kind": "control-flow",
      "name": "超期拦截",
      "guard": "距就诊 < 2h 且未特批",
      "source_id": "$el_dec",
      "target_id": "$el_act_reject"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_4",
      "kind": "control-flow",
      "name": "",
      "source_id": "$el_act_ok",
      "target_id": "$el_final"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_5",
      "kind": "control-flow",
      "name": "",
      "source_id": "$el_act_reject",
      "target_id": "$el_final"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_act",
      "kind": "activity",
      "name": "L1_人工退号审批活动图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_lane",
      "diagram_id": "$diag_act",
      "element_id": "$el_lane",
      "node_type": "swimlane",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_init",
      "diagram_id": "$diag_act",
      "element_id": "$el_init",
      "node_type": "initial_node",
      "parent_node_id": "$n_lane",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_act1",
      "diagram_id": "$diag_act",
      "element_id": "$el_act1",
      "node_type": "action",
      "parent_node_id": "$n_lane",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_dec",
      "diagram_id": "$diag_act",
      "element_id": "$el_dec",
      "node_type": "decision",
      "parent_node_id": "$n_lane",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_act_ok",
      "diagram_id": "$diag_act",
      "element_id": "$el_act_ok",
      "node_type": "action",
      "parent_node_id": "$n_lane",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_act_reject",
      "diagram_id": "$diag_act",
      "element_id": "$el_act_reject",
      "node_type": "action",
      "parent_node_id": "$n_lane",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_final",
      "diagram_id": "$diag_act",
      "element_id": "$el_final",
      "node_type": "final_node",
      "parent_node_id": "$n_lane",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_act",
      "relation_id": "$rel_1",
      "kind": "control-flow",
      "source_node_id": "$n_init",
      "target_node_id": "$n_act1",
      "label": ""
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_act",
      "relation_id": "$rel_2",
      "kind": "control-flow",
      "source_node_id": "$n_act1",
      "target_node_id": "$n_dec",
      "label": ""
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_act",
      "relation_id": "$rel_3",
      "kind": "control-flow",
      "source_node_id": "$n_dec",
      "target_node_id": "$n_act_ok",
      "label": "[距就诊 >= 2h 或人工特批]"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_act",
      "relation_id": "$rel_3b",
      "kind": "control-flow",
      "source_node_id": "$n_dec",
      "target_node_id": "$n_act_reject",
      "label": "[距就诊 < 2h 且未特批]"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_act",
      "relation_id": "$rel_4",
      "kind": "control-flow",
      "source_node_id": "$n_act_ok",
      "target_node_id": "$n_final",
      "label": ""
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_act",
      "relation_id": "$rel_5",
      "kind": "control-flow",
      "source_node_id": "$n_act_reject",
      "target_node_id": "$n_final",
      "label": ""
    }
  ]
}
```

## 布局与自检

- 新建后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 核查所有 `decision` 出口是否互斥穷尽、`fork_join` 是否成对同步或合法终结、跨泳道 Handoff 是否缺失异常与异步兜底；
- 运行 `validate_project` 与 `query_project(scope="traceability")` 确认所有 `action` / `decision` 节点均已绑定 `requirement_ids` 并纳入 `flow_elements`。
