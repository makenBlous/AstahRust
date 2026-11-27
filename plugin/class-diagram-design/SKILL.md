---
name: class-diagram-design
description: "Use when the user asks to draw, update, or explain a 类图, including types, attributes, operations, inheritance, or associations taken from a Word file or from the user's own names."
---

# 类图设计（L1 结构化领域建模）

类图用于在第 2 阶（`level: "L1"`）构建系统的静态领域结构。在 AstahRust V2 中，属性与操作通过结构化的 `attributes` 与 `operations` 数组直接存储，**彻底废除竖线分隔符字符串拼接协议**；同时全面支持真实 `SemanticKind`（`class`、`interface`、`abstract_class`、`enum`、`service`、`value_object`）与规范关系。

工具调用契约与准备闸门见 `plugin/modeling/SKILL.md`，设计原则见 `plugin/design-principles/SKILL.md`，GoF 模式见 `plugin/design-patterns/SKILL.md`。

## 何时使用

- 人类要求绘制、修改或分析类图，或将需求基线中的 `ooad.objects`、`ooad.attributes`、`ooad.behaviors` 落地为领域模型。
- 需要表达类型之间的泛化、实现、组合、聚合、关联或依赖关系。

## 结构化类型与成员契约

### 1. 真实 `SemanticKind` 选型
- `class`：核心领域实体与业务类（含状态与行为）；
- `interface`：契约接口（注意：`validate_project` 的 `UML-INT-02` 规则要求每个接口必须至少被一个类/服务/组件通过 `realization` 实现）；
- `abstract_class`：抽象基类；
- `enum`：枚举值类型，配合 `enum_literals: string[]` 声明枚举项；
- `value_object`：不可变值对象；
- `service`：无状态领域服务或应用服务。

### 2. 结构化 `attributes` 与 `operations`
- **禁止将属性/方法拼进 `name`**！`name` 只保留类型名（如 `Appointment`），中文领域名可填在 `logical_name`；
- **`attributes`**：`{ visibility: "public" | "private" | "protected" | "package", name, data_type, multiplicity?, default_value? }`；
- **`operations`**：`{ visibility, name, params: [{ name, data_type }], return_type }`；
- **成员级快速补建**：当需要基于需求 OOAD 缺口补充单个属性或方法时，优先使用 `apply_batch` 的 `provision_ooad_member` 配合 `member_dsl`（如 `+ cancelSlot(reason: String): void`）。

### 3. 语义关系与多重性（`RelationKind`）
- `generalization`：继承/泛化（`source_id` 为子类，`target_id` 为父类）；
- `realization`：接口实现（`source_id` 为实现类/服务，`target_id` 为接口）；
- `composition` / `aggregation`：组合（强整体-部分生命周期）/ 聚合（弱包含）；
- `association`：关联关系，支持在 `source_end` / `target_end` 设置 `role`、`multiplicity`（如 `"0..*"`, `"1"`）、`navigable`；
- `dependency`：使用/依赖关系。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建 L1 领域类图（含结构化属性、操作与接口实现）",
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
      "op": "upsert_element",
      "ref_id": "$el_cls",
      "kind": "class",
      "name": "Appointment",
      "logical_name": "预约单",
      "package_id": "<pkg_l1_id>",
      "attributes": [
        { "visibility": "private", "name": "id", "data_type": "Long" },
        { "visibility": "private", "name": "status", "data_type": "AppointmentStatus" }
      ],
      "operations": [
        {
          "visibility": "public",
          "name": "cancelSlot",
          "params": [{ "name": "reason", "data_type": "String" }],
          "return_type": "void"
        }
      ],
      "requirement_ids": ["<req_fr_id>", "<req_br_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_dep",
      "kind": "dependency",
      "name": "通知",
      "source_id": "$el_cls",
      "target_id": "$el_iface"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_cls",
      "kind": "class",
      "name": "L1_核心领域类图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_iface",
      "diagram_id": "$diag_cls",
      "element_id": "$el_iface",
      "node_type": "interface",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_cls",
      "diagram_id": "$diag_cls",
      "element_id": "$el_cls",
      "node_type": "class",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_cls",
      "relation_id": "$rel_dep",
      "kind": "dependency",
      "source_node_id": "$n_cls",
      "target_node_id": "$n_iface",
      "label": "通知"
    }
  ]
}
```

## 工程规范与校验闭环

1. **术语同源**：所有类名、属性名、方法名必须对齐 `GlossaryTerm`，禁止命中 `forbidden_synonyms`（防 `GLS-DRIFT-01`）。
2. **需求追溯必填**：每个类型必须绑定 `requirement_ids`（防 `DES-ORPHAN-01`），严禁出现脱离需求的孤儿类。
3. **跨图复用**：若同一类需出现在时序图（生命线）或挂载状态机子图（`owner_element_id`），复用同一个 `SemanticElement.id`，严禁新建同名类。
4. **视图选项**：可通过 `NodePresentation.view` 控制 `show_attributes`、`show_operations`、`hide_private` 等渲染细节。
5. **布局与终验**：新建图表后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；修改已有图表时默认保留人类 `pinned` 坐标；提交后调用 `validate_project` 与 `query_project(scope="traceability")` 核验 `UML-INT-02` 与 `missing_ooad_members`。
