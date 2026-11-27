---
name: sequence-diagram-design
description: "Use when the human asks for a 时序图, or for participants and the order of their messages, from a .docx or an existing project. This is not a request for 架构设计, 活动图, 状态机, 组件图, or 部署图."
---

# 时序图设计（L1 交互互证与组合片段）

时序图位于 **第 2 阶（`level: "L1"`）**，用于将 L0 用例细化为参与者、领域服务与类之间的时序消息交互，并将功能需求中的异常边界与 `AcceptanceCriterion` 消化为 `alt` / `opt` 组合片段。

工具调用契约与准备闸门见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**。

## 核心规则

1. **挂载下钻**：时序图通常作为某 L0 `use_case` 的细化子图创建，在 `create_diagram` 中设置 `kind: "sequence"`、`level: "L1"`、`owner_element_id: "<use_case_id>"`、`parent_diagram_id: "<l0_diagram_id>"`。
2. **生命线选型与跨图复用**：
   - 发起交互的人类角色或外部系统，直接复用 L0 用例图已有的 `actor` `SemanticElement.id`（`node_type: "actor"`），实现跨图语义同源；
   - 参与交互的系统组件/领域对象生命线使用 `kind: "lifeline"` 创建（命名可采用 `"实例名: 类名"` 格式如 `"挂号服务: BookingService"`）并绑定 `requirement_ids`。
3. **组合片段（`combined_fragment`）消化异常 AC**：
   - 使用 `SemanticKind::CombinedFragment`（如 `name: "alt"` 或 `"opt"`）并在 `add_node_presentation` 设置 `node_type: "combined_fragment"`、`custom_guard`（主条件）与 `custom_else`（备选/异常分支）；
   - 将对应 `AcceptanceCriterion.verified_by_element_ids` 绑定到该组合片段或相关消息关系，完成 L4 验收印证。
4. **三种消息类型（`RelationKind`）**：
   - `sync-message`：同步调用消息；
   - `async-message`：异步事件/队列消息；
   - `return-message`：返回消息；
   - `apply_batch` 中 `add_edge_presentation` 的顺序即时间先后顺序，`auto_layout` 会自动分配递增的 `y_offset` 并包裹 `combined_fragment` 边界。
5. **反哺类图方法**：若时序消息 `submitBooking()`、`lockQuota()` 揭示了接收方类上缺失的操作方法，立即通过 `apply_batch` 的 `provision_ooad_member` 补齐目标类的方法，保持类图与时序图严格互证。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "创建挂载于用例的 L1 时序图（含跨图复用生命线与 alt 组合片段）",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_cf_alt",
      "kind": "combined_fragment",
      "name": "alt",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_msg1",
      "kind": "sync-message",
      "name": "submitBooking(scheduleId)",
      "source_id": "<existing_actor_id>",
      "target_id": "<existing_class_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_msg2",
      "kind": "return-message",
      "name": "appointmentReceipt",
      "source_id": "<existing_class_id>",
      "target_id": "<existing_actor_id>"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_seq",
      "kind": "sequence",
      "name": "L1_在线预约挂号时序图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>",
      "owner_element_id": "<use_case_id>",
      "parent_diagram_id": "<l0_diagram_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_actor",
      "diagram_id": "$diag_seq",
      "element_id": "<existing_actor_id>",
      "node_type": "lifeline",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_cls",
      "diagram_id": "$diag_seq",
      "element_id": "<existing_class_id>",
      "node_type": "lifeline",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_alt",
      "diagram_id": "$diag_seq",
      "element_id": "$el_cf_alt",
      "node_type": "combined_fragment",
      "custom_guard": "号源充足",
      "custom_else": "无号返回候补提示",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_seq",
      "relation_id": "$rel_msg1",
      "kind": "sync-message",
      "source_node_id": "$n_actor",
      "target_node_id": "$n_cls",
      "label": "submitBooking(scheduleId)"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_seq",
      "relation_id": "$rel_msg2",
      "kind": "return-message",
      "source_node_id": "$n_cls",
      "target_node_id": "$n_actor",
      "label": "appointmentReceipt"
    }
  ]
}
```

## 布局与终验

- 全部生命线、组合片段和按先后顺序排列的消息提交后，调用一次 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 如需插入或重排消息顺序，在 `apply_batch` 中调整或通过 `update_edge_presentation` 更新 `y_offset`；
- 调用 `validate_project` 与 `query_project(scope="traceability")` 确认时序图参与者及组合片段已计入 `FR` 闭环与 `AC` 印证。
