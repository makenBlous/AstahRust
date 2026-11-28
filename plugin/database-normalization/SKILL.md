---
name: database-normalization
description: Use when the human asks to check or repair 范式, including 1NF, 2NF, 3NF, or BCNF, on logical table nodes. Also when named columns repeat, depend on only part of a composite key, or depend transitively. Not for creating an ER diagram from scratch or writing SQL.
---

# 数据库范式审查与拆分（Edgar F. Codd 关系代数与函数依赖理论）

本技能基于 **Edgar F. Codd 关系代数与函数依赖（Functional Dependency）理论**，通过 `query_project(scope="elements", kind="table")` 与 `query_project(scope="relations")` 精确读取结构化 `ColumnDef[]`，依据正文或人类确认的函数依赖进行 1NF、2NF、3NF 与 BCNF 审查；当且仅当违反条件明确成立且不属于受控业务快照时，通过 `apply_batch` 原子拆表。

工具调用契约见 `plugin/modeling/SKILL.md`，表结构基础规范见 `plugin/database-design/SKILL.md`。**严禁手改 JSON 或输出 SQL 脚本文件**。

## 何时使用

- 人类要求检查或修复已有 `table` 元素的 1NF、2NF、3NF、BCNF 范式缺陷（重复组、部分依赖、传递依赖、非候选码决定因素）。
- 项目中尚无 `table` 元素时，先向人类说明缺少数据表基线，未经授权不得凭空编造列。

## 关系代数与函数依赖形式化基础

规范化的根本目的不是追求形式美观，而是从数学上彻底消除三类**更新异常（Update Anomalies）**：
1. **插入异常（Insertion Anomaly）**：由于非主属性依附于错误的主表，导致某独立实体在尚未产生业务关联前无法录入（例如：未产生任何预约的新科室无法录入科室名称）；
2. **删除异常（Deletion Anomaly）**：删除一条从属记录时，连带丢失了本应独立保留的维度事实（例如：取消某科室最后一条预约后，该科室编码与名称从系统中彻底消失）；
3. **修改不一致（Modification Anomaly）**：同一事实冗余重复存储在多行中，修改其中一处而遗漏他处导致数据矛盾。

在判定前须严格界定以下形式化概念：
- **函数依赖（$X \to Y$）**：在关系模式的任意合法实例中，属性集 $X$ 的取值唯一决定属性集 $Y$ 的取值，称 $X$ 为决定因素（Determinant）；
- **候选码（Candidate Key, $K$）**：能够唯一标识元组且不含多余属性的最小属性集（若取真子集 $K' \subset K$，则无法唯一决定全部属性）；
- **主属性 vs 非主属性**：包含在**任意一个**候选码中的属性称为**主属性（Prime Attribute）**；不出现在任何候选码中的属性称为**非主属性（Non-prime Attribute）**；
- **部分依赖 vs 传递依赖**：若非主属性仅函数依赖于复合候选码的真子集（$K' \subset K$ 且 $K' \to A$），则为**部分依赖**；若 $K \to B$、$B \to C$ 且 $B \not\to K$（$B$ 非候选码、$C \notin K$），则 $C$ 对 $K$ 存在**传递依赖**。

## 范式判定与结构化拆分规则

1. **查询现有表与关系**：
   - 先调用 `query_project(path, scope="elements", kind="table")` 获取所有表的 `columns`、`requirement_ids`、`package_id`；
   - 再调用 `query_project(path, scope="relations")` 获取已有 `er-identifying` / `er-non-identifying` 外键关系。
2. **四级判定准则（证据不足时如实注明「无法检查」，禁止臆断）**：
   - **1NF（域原子性与无重复组）**：
     - *判定*：每个列的值域必须不可再分，检查是否存在重复组列（如 `phone1`, `phone2`、`tag_a`, `tag_b`）或正文写明单列用分隔符/JSON 存储多值集合；
     - *拆分*：将重复或集合属性拆出为独立从表（`pk` + 指向原表的 `fk: true` 列），建立 `er-identifying` 或 `er-non-identifying` 关系。
   - **2NF（消除非主属性对候选码的部分函数依赖）**：
     - *判定*：在满足 1NF 基础上，**仅当表存在复合候选码（多列组合 `pk: true` 或复合唯一键）**且某个非主属性只函数依赖于复合码的真子集时触发违反（单列主键且无其他复合候选码的表天然满足 2NF）；
     - *拆分*：将部分依赖列及其所依赖的那部分主码拆成独立主表，原表保留该部分主码作为 `fk: true` 外键并连线。
   - **3NF（消除非主属性对候选码的传递函数依赖）**：
     - *判定*：在满足 2NF 基础上，若存在非主属性 $C$ 传递依赖于非候选码决定因素 $B$（$PK \to B \to C$ 且 $B \not\to PK$，且有明确业务语义依据）时触发违反；
     - *拆分*：以 $B$ 为主键（`pk: true`）建立新维度表容纳 $B$ 与 $C$，原表删除 $C$ 并将 $B$ 标记为 `fk: true, not_null: true`，建立外键关系指向新表。
   - **BCNF（Boyce-Codd 范式：所有决定因素皆为候选码）**：
     - *判定*：在满足 3NF 基础上，检查每一个**非平凡**函数依赖 $X \to Y$（$Y \not\subseteq X$），若决定因素 $X$ 不包含任何候选码（典型情形：多个复合候选码重叠，导致某个主属性反过来函数依赖于非码属性），即违反 BCNF；
     - *拆分*：按违反依赖 $X \to Y$ 拆出独立表（$X$ 为主键，$Y$ 为非键属性），原表保留 $X$ 并建立外键指向新表。
3. **不变量与规则码同步保障**：
   - 拆出的新表必须继承原表的 `requirement_ids`（防 `DES-ORPHAN-01`），命名须对齐 `GlossaryTerm`（防 `GLS-DRIFT-01`）；
   - 原表更新为 `fk: true` 的列必须同步在同一次 `apply_batch` 中建立指向新表的 ER 关系及图上 `add_edge_presentation`（防 `ER-FK-03`），并将新表通过 `add_node_presentation` 投影到原有 ER 图中（防 `UML-INT-02`）。

## 受控反范式工程权衡指南（Controlled Denormalization Trade-off）

范式审查必须严格区分**“设计失误造成的脏冗余”**与**“合法的业务不变式或受控读加速冗余”**，切忌机械拆表破坏业务正确性：

1. **业务历史事实快照（非范式违反！）**：
   - *典型案例*：订单明细表 `order_items` 中同时存有 `product_id`（外键）和下单时刻成交价 `unit_price` / 商品标题 `product_title_snapshot`；
   - *理论判定*：商品主表的当前售价会随时间调价，但订单成交价一旦下单即冻结为历史事实不变式——真实的函数依赖是 `(order_id, item_id) -> unit_price`，而非 `product_id -> unit_price`；
   - *处理准则*：**严禁将此类历史快照列当作 3NF 传递依赖拆回主表**，应在 `logical_name` 中明确注明「下单价格快照」以与当前主数据区分。
2. **高并发读路径的受控物化冗余（NFR 明确授权）**：
   - *触发条件*：仅当需求基线中有明确的读延迟、大表热点 `JOIN` 吞吐或历史统计汇总 `NFR`（如分页列表高频展示 `address_count` 或 `dept_name_cache`），且经评估索引优化不足以达标时，才允许保留受控冗余列；
   - *三条强制护栏*：
     1. **源头真相表不可废除**：必须保留范式化后的主表与外键（作为唯一权威数据源 SoT）；
     2. **显式标明冗余语义**：冗余列在 `logical_name` 中标注 `[冗余缓存]`，并绑定对应的 `NFR` `requirement_ids`；
     3. **声明同步一致性机制**：必须明确说明如何维持一致（如：同库事务双写、基于领域事件/CDC 的异步最终一致、或定期对账修复任务），无同步契约的宽表堆砌一律视为范式缺陷予以拆分。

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
      "diagram_id": "<diag_er_or_existing>",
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
- 运行 `validate_project` 确认 `ER-FK-03`、`DES-ORPHAN-01`、`UML-INT-02` 与 `GLS-DRIFT-01` 全部为 0，在回复中逐表列出候选码、函数依赖、1NF/2NF/3NF/BCNF 评估结论以及保留的快照/受控反范式说明。
