---
name: activity-diagram-design
description: "Use when the human asks for an 活动图, or for process steps and branches, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 状态机, 组件图, or 部署图."
---

# 活动图设计（业务流程与并发分支）

活动图用于描述业务流程或用例内部的控制流步骤、跨角色泳道分工、条件判定与并发分叉/汇合。工具调用契约见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**。

## 何时使用

- 人类要求绘制或修改活动图，或正文着重描述流程步骤顺序、条件分支、并行处理或跨岗位流转。
- 若正文关注数据流向与存储平衡，请使用 `plugin/data-flow-design/SKILL.md`；若关注对象生命周期状态变迁，请使用 `plugin/state-machine-design/SKILL.md`。

## 强类型节点与控制流规范

1. **图种与层级**：`create_diagram` 设置 `kind: "activity"`，按颗粒度选 `level: "L0"` 或 `"L1"`；若细化某用例，可绑定 `owner_element_id`。
2. **标准 `SemanticKind`**：
   - `swimlane`：角色/部门泳道容器（节点投影通过 `parent_node_id` 归属泳道）；
   - `initial_node`：流程起点伪节点；
   - `action`：具体业务动作或处理步骤（绑定 `requirement_ids`）；
   - `decision`：条件判定菱形节点；
   - `fork_join`：并发分叉与同步汇合条；
   - `object_node`：流程中流转的数据或单据对象节点；
   - `final_node`：流程终点伪节点。
3. **控制流边（`RelationKind::ControlFlow`）**：
   - 使用 `kind: "control-flow"`；
   - 分支判定边在 `SemanticRelation.guard` 与 `EdgePresentation.label` 中写入正文中的分支条件（如 `"[审核通过]"`、`"[退回修改]"`），无条件步骤可留空或简写动作衔接。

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
      "ref_id": "$rel_4",
      "kind": "control-flow",
      "name": "",
      "source_id": "$el_act_ok",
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
      "relation_id": "$rel_4",
      "kind": "control-flow",
      "source_node_id": "$n_act_ok",
      "target_node_id": "$n_final",
      "label": ""
    }
  ]
}
```

## 布局与自检

- 新建后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 运行 `validate_project` 与 `query_project(scope="traceability")` 确认所有 `action` / `decision` 节点均已绑定 `requirement_ids` 并纳入 `flow_elements`。
