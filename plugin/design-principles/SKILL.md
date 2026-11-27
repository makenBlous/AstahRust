---
name: design-principles
description: "Use when the user asks to review, apply, or repair 六大设计原则, including 单一职责, 开闭, 里氏替换, 接口隔离, 依赖倒置, and 迪米特."
---

# 六大面向对象设计原则审查与重构

本技能用于基于领域类图与需求基线审查 **单一职责（SRP）、开闭（OCP）、里氏替换（LSP）、接口隔离（ISP）、依赖倒置（DIP）与迪米特法则（LoD）**，并通过 `apply_batch` 对语义类、接口及关系进行原子重构。

工具调用契约见 `plugin/modeling/SKILL.md`，类与接口结构规范见 `plugin/class-diagram-design/SKILL.md`。**严禁手改 JSON**。

## 何时使用

- 人类要求按六大设计原则审校当前类图或组件模型。
- 发现类过于臃肿、高层直接依赖低层实现、接口胖大或继承体系违反可替换性时执行重构。

## 六大原则结构化判定与重构矩阵

先调用 `query_project(path, scope="elements")`、`query_project(path, scope="relations")` 与 `query_project(path, scope="diagram", kind="class")` 读取当前结构化 `attributes` / `operations` 与关系图：

| 原则 | 缺陷信号 | 结构化重构动作（`apply_batch`） |
| :--- | :--- | :--- |
| **单一职责（SRP）** | 同一 `class` 的 `attributes` 或 `operations` 跨多个独立变化维度 | 通过 `upsert_element` 拆分出新 `class`/`service`（继承对应 `requirement_ids`），更新原类移除分离职责，建立 `association` / `dependency` 并补充图投影 |
| **开闭原则（OCP）** | 核心业务类随新增策略/渠道不断修改分支操作 | 抽象出 `interface` 或 `abstract_class`，各变体通过 `realization` / `generalization` 扩展，高层仅依赖抽象 |
| **里氏替换（LSP）** | 子类与父类存在 `generalization`，但语义上破坏父类契约或退化方法 | `delete_relation` 移除不当继承，改用 `composition` / `aggregation` 委托或重新抽象公共接口 |
| **接口隔离（ISP）** | 单个 `interface` 暴露过多方法，调用方只使用其中子集 | 拆分为多个职责内聚的细粒度 `interface`，确保每个新接口都被对应实现类 `realization`（防 `UML-INT-02`） |
| **依赖倒置（DIP）** | 高层 `service`/`class` 直接 `dependency` 指向具体低层实现类 | 新增或复用 `interface`，将高层出向 `dependency` 改指接口，低层实现类建立 `realization` 指向该接口 |
| **迪米特法则（LoD）** | 类 `A` 跨越中间对象 `B` 直接依赖陌生对象 `C` | 将耦合操作收拢至 `B`，移除 `A -> C` 的 `dependency` 关系及边投影 |

## 重构硬约束

1. **名称必须有领域依据**：新抽象与拆分类的命名须贴合正文与 `GlossaryTerm`，禁止命中 `forbidden_synonyms`（防 `GLS-DRIFT-01`）。
2. **禁止制造孤儿设计或未实现接口**：拆分或新建的每个类型必须绑定 `requirement_ids`（防 `DES-ORPHAN-01`），每个 `interface` 必须有至少一条 `realization` 关系（防 `UML-INT-02`）。
3. **保护人工布局**：在已有类图增删节点或连线后，若人类已拖拽固定位置，不得覆盖 `pinned: true` 节点坐标。

## 批量重构 JSON 示例（应用依赖倒置 DIP）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "应用依赖倒置原则：抽取 INotificationGateway 接口解除高层服务对短信实现的直接依赖",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_iface",
      "kind": "interface",
      "name": "INotificationGateway",
      "package_id": "<pkg_l1_id>",
      "operations": [
        {
          "visibility": "public",
          "name": "notifyPatient",
          "params": [{ "name": "appointmentId", "data_type": "String" }],
          "return_type": "void"
        }
      ],
      "requirement_ids": ["<req_fr_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_real",
      "kind": "realization",
      "name": "implements",
      "source_id": "<sms_service_id>",
      "target_id": "$el_iface"
    },
    {
      "op": "delete_relation",
      "id": "<old_direct_dep_rel_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_dip",
      "kind": "dependency",
      "name": "依赖抽象网关",
      "source_id": "<booking_service_id>",
      "target_id": "$el_iface"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_iface",
      "diagram_id": "<class_diagram_id>",
      "element_id": "$el_iface",
      "node_type": "interface",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "<class_diagram_id>",
      "relation_id": "$rel_real",
      "kind": "realization",
      "source_node_id": "<sms_node_id>",
      "target_node_id": "$n_iface",
      "label": "implements"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_id_if_new_else_existing_class_diag>",
      "relation_id": "$rel_dip",
      "kind": "dependency",
      "source_node_id": "<booking_node_id>",
      "target_node_id": "$n_iface",
      "label": "依赖抽象网关"
    }
  ]
}
```

## 自检与交付

- 提交后执行 `validate_project` 确认 `UML-INT-02`、`DES-ORPHAN-01` 与 `GLS-DRIFT-01` 为 0；
- 在回复中说明每项原则的诊断依据、实际修改的元素/关系 ID 及项目绝对路径。
