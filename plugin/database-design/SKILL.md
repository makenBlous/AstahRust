---
name: database-design
description: Use when the human asks for 数据库设计, a logical schema, tables, primary keys, or foreign keys from an existing ER diagram. Also when those table nodes must be drawn or edited on an 实体关系图. Not for SQL files.
---

# 数据库物理表设计（L2 逻辑/物理双视图与结构化列）

本技能负责将概念/逻辑实体落地为可持久化的数据表结构，处于三阶建模的 **第 3 阶（`level: "L2"`）**。在 AstahRust V2 中，数据表使用 `SemanticKind::Table` 与结构化 `columns: ColumnDef[]`，**彻底废除竖线分隔符表定义字符串拼接黑魔法**，也支持逻辑/物理双视图切换（`er_display_mode`）。

工具调用契约见 `plugin/modeling/SKILL.md`，概念实体关系建模见 `plugin/er-diagram-design/SKILL.md`，范式检查见 `plugin/database-normalization/SKILL.md`。**严禁手改 JSON 或额外输出未要求的独立 SQL 文件**。

## 结构化表与字段契约

1. **图种与显示模式**：
   - 使用 `create_diagram(kind: "entity-relationship", level: "L2")`；
   - 可通过 `update_diagram` 设置 `er_display_mode: "physical" | "logical" | "both"`，使画布在逻辑中文名（`logical_name`）与物理英文列名/类型（`name` / `data_type`）之间无损切换。
2. **表元素（`SemanticKind::Table`）**：
   - `name`：物理表名（如 `appointments`）；
   - `logical_name`：逻辑中文表名（如 `预约单物理表`）；
   - `columns: ColumnDef[]` 每列精确声明：
     - `name`（物理列名，如 `schedule_id`）
     - `logical_name`（逻辑中文列名，如 `排班外键`）
     - `data_type`（SQL 类型，如 `BIGINT`、`VARCHAR(64)`、`INT`、`TIMESTAMP`）
     - `pk`（主键布尔标记）
     - `fk`（外键布尔标记）
     - `not_null`（非空约束）
     - `unique`（唯一约束——用于消化 `NFR` 业务幂等唯一键）
     - `default_value`（可选默认值）
   - 若基于需求 OOAD 缺口增量补列，可使用 `provision_ooad_member`（`kind: "column"`）。
3. **外键必须有对应 ER 关系（防 `ER-FK-03`）**：
   - 凡表中有任意列标记 `fk: true`，该表（`source_id`）必须建立至少一条指向主表（`target_id`）的 `er-identifying` 或 `er-non-identifying` 关系，并同步投影到 ER 图中，否则 `validate_project` 将报错 `ER-FK-03`。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "设计 L2 物理数据表结构（含 PK/FK/UQ 与非空约束）",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_tbl_sched",
      "kind": "table",
      "name": "clinic_schedules",
      "logical_name": "科室排班表",
      "package_id": "<pkg_l2_id>",
      "columns": [
        {
          "name": "id",
          "logical_name": "排班主键",
          "data_type": "BIGINT",
          "pk": true,
          "fk": false,
          "not_null": true,
          "unique": true
        },
        {
          "name": "remaining_quota",
          "logical_name": "剩余号源",
          "data_type": "INT",
          "pk": false,
          "fk": false,
          "not_null": true,
          "unique": false
        }
      ],
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_tbl_appt",
      "kind": "table",
      "name": "appointments",
      "logical_name": "预约单物理表",
      "package_id": "<pkg_l2_id>",
      "columns": [
        {
          "name": "id",
          "logical_name": "预约主键",
          "data_type": "BIGINT",
          "pk": true,
          "fk": false,
          "not_null": true,
          "unique": true
        },
        {
          "name": "schedule_id",
          "logical_name": "排班外键",
          "data_type": "BIGINT",
          "pk": false,
          "fk": true,
          "not_null": true,
          "unique": false
        },
        {
          "name": "idempotency_key",
          "logical_name": "患者排班幂等键",
          "data_type": "VARCHAR(64)",
          "pk": false,
          "fk": false,
          "not_null": true,
          "unique": true
        }
      ],
      "requirement_ids": ["<req_fr1_id>", "<req_nfr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_fk",
      "kind": "er-non-identifying",
      "name": "关联排班",
      "source_id": "$el_tbl_appt",
      "target_id": "$el_tbl_sched",
      "source_end": { "cardinality": "zero-many" },
      "target_end": { "cardinality": "one" }
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_er",
      "kind": "entity-relationship",
      "name": "L2_物理数据库模型",
      "level": "L2",
      "owner_package_id": "<pkg_l2_id>"
    },
    {
      "op": "update_diagram",
      "id": "$diag_er",
      "er_display_mode": "physical"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_sched",
      "diagram_id": "$diag_er",
      "element_id": "$el_tbl_sched",
      "node_type": "table",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_appt",
      "diagram_id": "$diag_er",
      "element_id": "$el_tbl_appt",
      "node_type": "table",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_er",
      "relation_id": "$rel_fk",
      "kind": "er-non-identifying",
      "source_node_id": "$n_appt",
      "target_node_id": "$n_sched",
      "label": "关联排班"
    }
  ]
}
```

## 布局与自检

- 新建图后执行 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 调用 `validate_project` 验证 `ER-FK-03`、`DES-ORPHAN-01` 与 `GLS-DRIFT-01` 全部清零，并在回复中以清晰表格汇总每张表的逻辑名、物理名、列约束及外键引用。
