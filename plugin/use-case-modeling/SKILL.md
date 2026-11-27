---
name: use-case-modeling
description: Use when the human asks for 用例 or a 用例图 from a .docx or from their own wording, including 参与者, 包含, and 扩展. Also when those actors and use cases would otherwise be drawn as a class diagram.
---

# 用例建模（L0 宏观边界）

用例图处于三阶渐进建模的 **第 1 阶（`level: "L0"`）**，用于界定系统的外部参与者、系统边界与核心业务用例，并为后续 L1 时序子图提供下钻挂载点（`owner_element_id`）。

工具调用契约与准备闸门见 `plugin/modeling/SKILL.md`，**严禁将用例图画成类图，严禁手改 JSON**。

## 何时使用

- 人类要求建立或调整系统 L0 业务边界、参与者（`actor`）、用例（`use_case`）、系统边界（`system_boundary`）以及 `include` / `extend` 关系。
- 需求基线中的功能需求（`FR`）需要建立列 2「业务与流程设计（`flow_elements`）」入口。

## 建模规范

1. **图种与层级**：`create_diagram` 时 `kind: "use-case"`、`level: "L0"`。
2. **语义元素（`SemanticKind`）**：
   - `actor`：使用系统的人、业务角色或外部系统（**本系统本身不能画成 `actor`**）；
   - `use_case`：参与者通过系统达成的完整业务目标，必须绑定所属 `requirement_ids`（防 `DES-ORPHAN-01`）；
   - `system_boundary`：可选的系统边界框，作为用例节点的 `parent_node_id` 容器。
3. **语义关系（`RelationKind`）**：
   - `association`：参与者与用例之间的交互连线；
   - `include`：基础用例（`source_id`）必经包含子用例（`target_id`）；
   - `extend`：扩展用例（`source_id`）在特定条件下扩展基础用例（`target_id`）；
   - 仅当原文或需求明确存在包含或扩展逻辑时才建 `include` / `extend`，方向不清时先向人类确认。
4. **跨层下钻衔接**：每个核心 `use_case` 的 `SemanticElement.id` 在后续 L1 阶段可直接作为 `sequence` 时序图或 `activity` 活动图的 `owner_element_id`，实现画布双击下钻。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建 L0 业务边界与用例图",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_actor",
      "kind": "actor",
      "name": "患者",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_uc_main",
      "kind": "use_case",
      "name": "在线预约挂号",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>", "<req_br1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_uc_auth",
      "kind": "use_case",
      "name": "实名身份核验",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_act_uc",
      "kind": "association",
      "name": "发起",
      "source_id": "$el_actor",
      "target_id": "$el_uc_main"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_inc",
      "kind": "include",
      "name": "include",
      "source_id": "$el_uc_main",
      "target_id": "$el_uc_auth"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_uc",
      "kind": "use-case",
      "name": "L0_系统业务用例图",
      "level": "L0",
      "owner_package_id": "<pkg_l0_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_actor",
      "diagram_id": "$diag_uc",
      "element_id": "$el_actor",
      "node_type": "actor",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_uc_main",
      "diagram_id": "$diag_uc",
      "element_id": "$el_uc_main",
      "node_type": "use_case",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_uc_auth",
      "diagram_id": "$diag_uc",
      "element_id": "$el_uc_auth",
      "node_type": "use_case",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_uc",
      "relation_id": "$rel_act_uc",
      "kind": "association",
      "source_node_id": "$n_actor",
      "target_node_id": "$n_uc_main",
      "label": "发起"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_uc",
      "relation_id": "$rel_inc",
      "kind": "include",
      "source_node_id": "$n_uc_main",
      "target_node_id": "$n_uc_auth",
      "label": "<<include>>"
    }
  ]
}
```

## 布局与自检

- 新建用例图后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；已有图修改时不轻易重排人类固定节点；
- 调用 `query_project(path, scope="traceability")` 确认所有 `FR` 均在 `flow_elements` 出现，并调用 `validate_project` 排查孤儿节点或术语漂移。
