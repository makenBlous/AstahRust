---
name: state-machine-design
description: "Use when the human asks for a 状态机, or for lifecycle states and transitions, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 活动图, 组件图, or 部署图."
---

# 状态机设计（L2 生命周期与规则守卫）

状态机位于 **第 3 阶（`level: "L2"`）**，用于刻画核心领域对象（如订单、预约单、工单等 `Class`）的完整生命周期，将需求中的 **业务规则（`BR`）** 精确消化为状态转移的守卫条件（`guard`）、副作用（`effect`）与状态内部行为（`state_behaviors`）。

工具调用契约见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**。

## 何时使用

- 人类要求建立或修改状态机图，或需求基线包含核心实体的状态流转与 `BR` 校验守卫。
- 当正文描述的是「步骤先后与并发分叉」而非「对象状态迁移」时，请使用 `plugin/activity-diagram-design/SKILL.md`。

## 强类型状态与转移规范

1. **挂载到所属领域类**：在 `create_diagram` 中设置 `kind: "state-machine"`、`level: "L2"`、`owner_element_id: "<domain_class_id>"`、`parent_diagram_id: "<l1_class_diagram_id>"`。
2. **四类标准 `SemanticKind`**：
   - `initial_state`：初始伪状态（仅当正文或生命周期存在明确起点时使用，画布渲染为实心黑点）；
   - `state`：业务生命周期状态，可附加结构化 `state_behaviors: { entry?, do_activity?, exit? }` 并绑定 `requirement_ids`；
   - `choice_state`：条件分支伪状态；
   - `final_state`：终态伪状态（画布渲染为双圈黑点）。
3. **转移边（`RelationKind::Transition`）**：
   - 在 `SemanticRelation` 中设置 `kind: "transition"`、`name`（触发事件名）、`guard`（状态守卫条件，消化 `BR` 规则如 `"距就诊时间 >= 2h"`）、`effect`（转移动作如 `"releaseQuota()"`）；
   - 在 `add_edge_presentation` 的 `label` 中可采用标准 UML 格式 `事件 [守卫] / 动作` 供画布和 Mermaid `stateDiagram-v2` 清晰展示。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "为 Appointment 构建 L2 生命周期状态机消化 BR 守卫",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_init",
      "kind": "initial_state",
      "name": "初始",
      "package_id": "<pkg_l2_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_wait",
      "kind": "state",
      "name": "待就诊",
      "package_id": "<pkg_l2_id>",
      "state_behaviors": { "entry": "锁定排班号源" },
      "requirement_ids": ["<req_fr_id>", "<req_br_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_cancel",
      "kind": "state",
      "name": "已取消",
      "package_id": "<pkg_l2_id>",
      "state_behaviors": { "entry": "释放号源并记录审计日志" },
      "requirement_ids": ["<req_br_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_final",
      "kind": "final_state",
      "name": "结束",
      "package_id": "<pkg_l2_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_init",
      "kind": "transition",
      "name": "锁号成功",
      "source_id": "$el_init",
      "target_id": "$el_wait"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_cancel",
      "kind": "transition",
      "name": "取消预约",
      "guard": "距就诊时间 >= 2h",
      "effect": "releaseQuota()",
      "source_id": "$el_wait",
      "target_id": "$el_cancel"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_done",
      "kind": "transition",
      "name": "终结归档",
      "source_id": "$el_cancel",
      "target_id": "$el_final"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_sm",
      "kind": "state-machine",
      "name": "L2_Appointment状态机",
      "level": "L2",
      "owner_package_id": "<pkg_l2_id>",
      "owner_element_id": "<domain_class_id>",
      "parent_diagram_id": "<l1_class_diagram_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_init",
      "diagram_id": "$diag_sm",
      "element_id": "$el_init",
      "node_type": "initial_state",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_wait",
      "diagram_id": "$diag_sm",
      "element_id": "$el_wait",
      "node_type": "state",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_cancel",
      "diagram_id": "$diag_sm",
      "element_id": "$el_cancel",
      "node_type": "state",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_final",
      "diagram_id": "$diag_sm",
      "element_id": "$el_final",
      "node_type": "final_state",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_sm",
      "relation_id": "$rel_init",
      "kind": "transition",
      "source_node_id": "$n_init",
      "target_node_id": "$n_wait",
      "label": "锁号成功"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_sm",
      "relation_id": "$rel_cancel",
      "kind": "transition",
      "source_node_id": "$n_wait",
      "target_node_id": "$n_cancel",
      "label": "取消预约 [距就诊时间 >= 2h] / releaseQuota()"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_sm",
      "relation_id": "$rel_done",
      "kind": "transition",
      "source_node_id": "$n_cancel",
      "target_node_id": "$n_final",
      "label": "终结归档"
    }
  ]
}
```

## 布局与闭环核对

- 提交后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 将 `BR` 需求对应 `AcceptanceCriterion` 的 `verified_by_relation_ids` 绑定到守卫转移关系 `$rel_cancel`，再运行 `validate_project` 与 `query_project(scope="traceability")` 验证状态机已纳入 `model_db_elements` 闭环。
