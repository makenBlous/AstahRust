---
name: database-normalization
description: Use when the human asks to check or repair 范式, including 1NF, 2NF, 3NF, or BCNF, on logical table nodes. Also when named columns repeat, depend on only part of a composite key, or depend transitively. Not for creating an ER diagram from scratch or writing SQL.
---

# 数据库范式审查与拆分（1NF / 2NF / 3NF / BCNF）

本技能通过 `query_project(scope="elements", kind="table")` 与 `query_project(scope="relations")` 精确读取结构化 `ColumnDef[]`，依据正文或人类确认的函数依赖进行 1NF、2NF、3NF 与 BCNF 审查；当且仅当违反条件明确成立时，通过 `apply_batch` 原子拆表。

工具调用契约见 `plugin/modeling/SKILL.md`，表结构基础规范见 `plugin/database-design/SKILL.md`。**严禁手改 JSON 或输出 SQL 脚本文件**。

## 何时使用

- 人类要求检查或修复已有 `table` 元素的 1NF、2NF、3NF、BCNF 范式缺陷（重复组、部分依赖、传递依赖、非候选键决定因素）。
- 项目中尚无 `table` 元素时，先向人类说明缺少数据表基线，未经授权不得凭空编造列。

## 范式判定与结构化拆分规则

1. **查询现有表与关系**：
   - 先调用 `query_project(path, scope="elements", kind="table")` 获取所有表的 `columns`、`requirement_ids`、`package_id`；
   - 再调用 `query_project(path, scope="relations")` 获取已有 `er-identifying` / `er-non-identifying` 外键关系。
2. **四级判定准则（证据不足时如实注明「无法检查」，禁止臆断）**：
   - **1NF**：检查是否存在重复组列（如 `phone1`, `phone2`）或正文写明单列存储多值。拆分方式：将重复属性拆出为独立从表（`pk` + 指向原表的 `fk: true` 列），建立 `er-identifying` 或 `er-non-identifying` 关系；
   - **2NF**：仅当表存在复合主键（多列 `pk: true`）且某个非键列只函数依赖于复合主键的真子集时触发违反。拆分方式：将部分依赖列及其所依赖的那部分主键列拆成新表，并保留外键连接；
   - **3NF**：当某非键列 `C` 传递依赖于非键决定因素 `B`（`PK -> B -> C` 且有业务依赖依据）时触发违反。拆分方式：以 `B` 为主键（`pk: true`）建立新表容纳 `B` 与 `C`，原表删除 `C` 并将 `B` 标记为 `fk: true, not_null: true` 建立外键关系指向新表；
   - **BCNF**：当存在非候选键的决定因素时，按函数依赖拆出独立字典/关联表。
3. **不变量与规则码同步保障**：
   - 拆出的新表必须继承原表的 `requirement_ids`（防 `DES-ORPHAN-01`），命名须对齐 `GlossaryTerm`（防 `GLS-DRIFT-01`）；
   - 原表更新为 `fk: true` 的列必须同步在同一次 `apply_batch` 中建立指向新表的 ER 关系及图上 `add_edge_presentation`（防 `ER-FK-03`），并将新表通过 `add_node_presentation` 投影到原有 ER 图中（防 `UML-INT-02`）。

## 批量拆表事务 JSON 示例（消除 3NF 传递依赖）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "消除 appointments 表对科室名称的 3NF 传递依赖",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_tbl_dept",
      "kind": "table",
      "name": "departments",
      "logical_name": "科室表",
      "package_id": "<pkg_l2_id>",
      "columns": [
        { "name": "dept_code", "logical_name": "科室编码", "data_type": "VARCHAR(32)", "pk": true, "fk": false, "not_null": true, "unique": true },
        { "name": "dept_name", "logical_name": "科室名称", "data_type": "VARCHAR(64)", "pk": false, "fk": false, "not_null": true, "unique": false }
      ],
      "requirement_ids": ["<inherited_req_id>"]
    },
    {
      "op": "upsert_element",
      "id": "<existing_appt_table_id>",
      "kind": "table",
      "name": "appointments",
      "logical_name": "预约单物理表",
      "package_id": "<pkg_l2_id>",
      "columns": [
        { "name": "id", "logical_name": "预约主键", "data_type": "BIGINT", "pk": true, "fk": false, "not_null": true, "unique": true },
        { "name": "dept_code", "logical_name": "科室编码外键", "data_type": "VARCHAR(32)", "pk": false, "fk": true, "not_null": true, "unique": false }
      ],
      "requirement_ids": ["<inherited_req_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_dept_fk",
      "kind": "er-non-identifying",
      "name": "所属科室",
      "source_id": "<existing_appt_table_id>",
      "target_id": "$el_tbl_dept",
      "source_end": { "cardinality": "zero-many" },
      "target_end": { "cardinality": "one" }
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_dept",
      "diagram_id": "<existing_er_diagram_id>",
      "element_id": "$el_tbl_dept",
      "node_type": "table",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_er_or_existing",
      "relation_id": "$rel_dept_fk",
      "kind": "er-non-identifying",
      "source_node_id": "<existing_appt_node_id>",
      "target_node_id": "$n_dept",
      "label": "所属科室"
    }
  ]
}
```

## 校验与汇报

- 拆表修改已有 ER 图时，**默认不强制调用 `auto_layout` 重排全局**（仅对新增节点或人类明确要求整理时调用且保持 `preserve_pinned: true`）；
- 运行 `validate_project` 确认 `ER-FK-03` 与 `DES-ORPHAN-01` 为 0，在回复中逐表列出所用函数依赖及 1NF/2NF/3NF/BCNF 评估结论。
