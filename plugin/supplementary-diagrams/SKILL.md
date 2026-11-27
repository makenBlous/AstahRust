---
name: supplementary-diagrams
description: Use when the text needs a communication diagram, a timing diagram, a matrix, or a mind map, and the other modeling skills do not cover that kind. 当需要通信图、时间图、矩阵图或思维导图时使用。
---

# 补充视图设计（通信图 / 时间图 / 矩阵图 / 思维导图）

本技能覆盖除核心 UML/DFD/ER 之外的 4 类补充视图：`communication`（通信图）、`timing`（时间约束图）、`matrix`（交叉对照矩阵）与 `mind-map`（主题思维导图）。仅当需求正文明确需要对应视角时才按需创建，不替代核心用例、时序、类图与 ER 图。

工具调用契约见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**。

## 四种视图的结构化选型与语义映射

| 适用场景 | `DiagramKind` | 推荐 `SemanticKind` | 推荐 `RelationKind` |
| :--- | :--- | :--- | :--- |
| 强调对象间的协作拓扑而不强调严格时间轴 | `communication` | 复用已有 `actor` / `class` / `service` ID | `association` / `sync-message`（可带消息编号前缀 `1: ...`） |
| 强调状态随精确时间刻度、超时阈值与截止窗口变化 | `timing` | 复用已有 `state` / `lifeline` ID | `transition`（`guard` / `label` 标注时间约束原文如 `<= 150ms`） |
| 展示两组要素（如角色×用例、需求×组件）之间的交叉映射关系 | `matrix` | 复用已有 `requirement` / `use_case` / `component` / `table` | `trace` / `satisfy` / `verify` / `derive` |
| 梳理高阶愿景、干系人关切或非行为类主题层级分解 | `mind-map` | `mind_topic`（或复用 `requirement`） | `derive` / `trace` |

> **跨图复用原则**：`communication`、`timing` 与 `matrix` 中引用已有类、状态、用例或需求时，**必须复用原 `SemanticElement.id`** 创建 `NodePresentation`，严禁为补充图另建同名重复元素。

## 批量事务 JSON 示例（创建思维导图与时间约束图）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "创建主题思维导图整理系统顶层目标分支",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_topic_root",
      "kind": "mind_topic",
      "name": "智慧门诊预约体系",
      "package_id": "<pkg_l0_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_topic_book",
      "kind": "mind_topic",
      "name": "在线分时预约",
      "package_id": "<pkg_l0_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_topic_queue",
      "kind": "mind_topic",
      "name": "候诊智能叫号",
      "package_id": "<pkg_l0_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_t1",
      "kind": "derive",
      "name": "分支",
      "source_id": "$el_topic_root",
      "target_id": "$el_topic_book"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_t2",
      "kind": "derive",
      "name": "分支",
      "source_id": "$el_topic_root",
      "target_id": "$el_topic_queue"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_mm",
      "kind": "mind-map",
      "name": "L0_业务全景思维导图",
      "level": "L0",
      "owner_package_id": "<pkg_l0_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_root",
      "diagram_id": "$diag_mm",
      "element_id": "$el_topic_root",
      "node_type": "mind_topic",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_book",
      "diagram_id": "$diag_mm",
      "element_id": "$el_topic_book",
      "node_type": "mind_topic",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_queue",
      "diagram_id": "$diag_mm",
      "element_id": "$el_topic_queue",
      "node_type": "mind_topic",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_mm",
      "relation_id": "$rel_t1",
      "kind": "derive",
      "source_node_id": "$n_root",
      "target_node_id": "$n_book",
      "label": ""
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_mm",
      "relation_id": "$rel_t2",
      "kind": "derive",
      "source_node_id": "$n_root",
      "target_node_id": "$n_queue",
      "label": ""
    }
  ]
}
```

## 布局与自检

- 新建补充视图后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`（`mind-map` 将采用树形自动排布）；
- 运行 `validate_project` 确保无孤儿节点或未实现接口告警。
