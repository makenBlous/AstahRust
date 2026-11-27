---
name: er-diagram-design
description: Use when the human asks for an 实体关系图 or ER diagram, or a requirement names stored entities, attributes, and relationships to draw or edit. Also when entities or relationship edges on an existing ER diagram must change. Not when the human asked for a class diagram instead.
---

# 实体关系图设计（ER 逻辑/物理模型与 IE 乌鸦脚基数）

实体关系图（`kind: "entity-relationship"`）用于建模持久化业务实体（`SemanticKind::Table`）、数据域（`SemanticKind::ErDomain`）以及实体间的标识性/非标识性关联与 IE Crow's Foot 基数。

工具调用契约见 `plugin/modeling/SKILL.md`，物理库表细化见 `plugin/database-design/SKILL.md`。**禁止用类图（`class`）代替 ER 图，严禁手改 JSON**。

## 何时使用

- 人类要求建立或调整实体关系图（ER 图），或需要持久化需求基线中的实体、字段及基数关系。
- 需求中的 `ooad.objects`（`kind: "table"`）与 `NFR` 数据约束需要进入第 3 阶（`level: "L2"`）或逻辑数据视角。

## 结构化 ER 建模规范

1. **图种与显示模式**：
   - `create_diagram` 设置 `kind: "entity-relationship"`（`level: "L1"` 逻辑视图或 `level: "L2"` 物理视图）；
   - 通过 `update_diagram` 设置 `er_display_mode`：`logical`（侧重中文逻辑名）、`physical`（侧重物理列名与 SQL 类型）或 `both`（双语对照展示）。
2. **实体与属性（`SemanticKind::Table` + `ColumnDef[]`）**：
   - 实体 `name` 写实体标准名（如 `orders` 或 `Appointment`），`logical_name` 写中文名（如 `预约单`）；
   - 字段直接写入结构化 `columns` 数组（`name`、`logical_name`、`data_type`、`pk`、`fk`、`not_null`、`unique`），**严禁把字段拼进节点 `name`**；
   - 数据域复用约束可使用 `SemanticKind::ErDomain`。
3. **ER 关系与 IE 基数（`RelationKind` + `ErCardinality`）**：
   - `er-identifying`：标识性联系（子实体主键依赖父实体外键，画布实线）；
   - `er-non-identifying`：非标识性联系（子实体持有父实体外键但不作为主键组成部分，画布虚线）；
   - 在 `source_end.cardinality` 与 `target_end.cardinality` 中精确指定四类 IE Crow's Foot 枚举值：`"one"`（`1`）、`"zero-one"`（`0..1`）、`"one-many"`（`1..*`）、`"zero-many"`（`0..*`）；
   - 若原文未明确基数，向人类注明假设或待确认基数，不得静默伪造。
4. **外键一致性（防 `ER-FK-03`）**：任何含 `fk: true` 列的实体表，必须建立出向 `er-identifying` 或 `er-non-identifying` 关系指向被引用的主表。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "创建实体关系图并配置双视图与 IE 基数",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_patient",
      "kind": "table",
      "name": "patients",
      "logical_name": "患者档案",
      "package_id": "<pkg_l2_id>",
      "columns": [
        { "name": "id", "logical_name": "患者主键", "data_type": "BIGINT", "pk": true, "fk": false, "not_null": true, "unique": true },
        { "name": "full_name", "logical_name": "患者姓名", "data_type": "VARCHAR(64)", "pk": false, "fk": false, "not_null": true, "unique": false }
      ],
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_appt",
      "kind": "table",
      "name": "appointments",
      "logical_name": "预约单",
      "package_id": "<pkg_l2_id>",
      "columns": [
        { "name": "id", "logical_name": "预约主键", "data_type": "BIGINT", "pk": true, "fk": false, "not_null": true, "unique": true },
        { "name": "patient_id", "logical_name": "患者外键", "data_type": "BIGINT", "pk": false, "fk": true, "not_null": true, "unique": false }
      ],
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_p_a",
      "kind": "er-non-identifying",
      "name": "预约发起",
      "source_id": "$el_appt",
      "target_id": "$el_patient",
      "source_end": { "cardinality": "zero-many" },
      "target_end": { "cardinality": "one" }
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_er",
      "kind": "entity-relationship",
      "name": "L2_门诊预约实体关系图",
      "level": "L2",
      "owner_package_id": "<pkg_l2_id>"
    },
    {
      "op": "update_diagram",
      "id": "$diag_er",
      "er_display_mode": "both"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_p",
      "diagram_id": "$diag_er",
      "element_id": "$el_patient",
      "node_type": "table",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_a",
      "diagram_id": "$diag_er",
      "element_id": "$el_appt",
      "node_type": "table",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_er",
      "relation_id": "$rel_p_a",
      "kind": "er-non-identifying",
      "source_node_id": "$n_a",
      "target_node_id": "$n_p",
      "label": "预约发起"
    }
  ]
}
```

## 布局与自检

- 新建图后执行 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 运行 `validate_project` 与 `query_project(scope="traceability")` 确认所有实体已绑定需求且 `ER-FK-03` 为 0。
