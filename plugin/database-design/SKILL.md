---
name: database-design
description: Use when the human asks for 数据库设计, a logical schema, tables, primary keys, or foreign keys from an existing ER diagram. Also when those table nodes must be drawn or edited on an 实体关系图. Not for SQL files.
---

# 数据库物理表设计（L2 关系物理契约与高可靠持久化规范）

本技能负责将概念/逻辑实体落地为可高可靠持久化的数据表结构，处于三阶建模的 **第 3 阶（`level: "L2"`）**。在 AstahRust V2 中，数据表使用 `SemanticKind::Table` 与结构化 `columns: ColumnDef[]`，**彻底废除竖线分隔符表定义字符串拼接黑魔法**，并支持逻辑/物理双视图切换（`er_display_mode`）。

工具调用契约见 `plugin/modeling/SKILL.md`，概念实体关系与七步转换见 `plugin/er-diagram-design/SKILL.md`，范式审查与受控反范式见 `plugin/database-normalization/SKILL.md`。**严禁手改 JSON 或额外输出未要求的独立 SQL 文件**。

## 结构化表与字段契约

1. **图种与显示模式**：
   - 使用 `create_diagram(kind: "entity-relationship", level: "L2")`；
   - 可通过 `update_diagram` 设置 `er_display_mode: "physical" | "logical" | "both"`，使画布在逻辑中文名（`logical_name`）与物理英文列名/类型（`name` / `data_type`）之间无损切换。
2. **表元素（`SemanticKind::Table`）**：
   - `name`：物理表名（如 `appointments`），须遵循小写蛇形复数约定并符合 `GlossaryTerm`（防 `GLS-DRIFT-01`）；
   - `logical_name`：逻辑中文表名（如 `预约单物理表`）；
   - `columns: ColumnDef[]` 每列精确声明：
     - `name`（物理列名，如 `schedule_id`）
     - `logical_name`（逻辑中文列名，如 `排班外键`）
     - `data_type`（SQL 类型，如 `BIGINT`、`VARCHAR(64)`、`DECIMAL(18, 2)`、`INT`、`TIMESTAMP`）
     - `pk`（主键布尔标记）
     - `fk`（外键布尔标记）
     - `not_null`（非空约束）
     - `unique`（唯一约束——用于消化 `NFR` 业务防重与幂等唯一键）
     - `default_value`（可选默认值，如 `"0"`）
   - 若基于需求 OOAD 缺口增量补列，可使用 `provision_ooad_member`（`kind: "column"`）；所有表均须绑定 `requirement_ids`（防 `DES-ORPHAN-01`）。

## 关系数据库物理契约与高可靠持久化准则

### 1. 主键设计权衡：自然业务键 vs 代理键 + 业务唯一键组合防御

| 主键策略 | 适用场景 | 工程权衡与防御措施 |
| :--- | :--- | :--- |
| **无意义代理键（Surrogate Key）+ 业务唯一键** | 核心交易主表、状态流转表、用户/订单/预约等高并发写入表（如 `id: BIGINT` / `UUID`） | 主键永远不可变，避免业务编码规则调整引发全库外键级联重构；聚簇索引顺序递增写性能更稳。**必须同时将业务编号或防重键（如 `order_no`、`idempotency_key`）声明为 `unique: true, not_null: true` 唯一索引防御重复数据** |
| **自然业务键（Natural Key）** | 稳定不变的静态维度表、国标码表（如 `departments.dept_code`、币种代码 `currency_code`） | 减少无谓的关联回表；严禁将手机号、身份证号、可变名称或含敏感 PII 的字段直接作全库外键传播的 `pk: true` |

### 2. NFR 持久化战术映射（直译为 `ColumnDef` 准则）

每一条可靠性、并发与精度类 `NFR` 都必须在列定义上留下明确契约：

- **高并发幂等防重（Idempotency）**：
  - 面对网络超时重试、重复提交风险，在订单/预约/支付流水表显式增加 `idempotency_key`（`VARCHAR(64)`, `not_null: true, unique: true`）或联合业务防重键，利用数据库唯一约束在存储层兜底“至多一次（At-Most-Once）”写入。
- **防超卖与乐观并发控制（Optimistic Concurrency Control）**：
  - 在号源、库存、钱包余额等热点争用表上显式添加乐观锁版本号列 `version`（`INT` 或 `BIGINT`, `not_null: true`, `default_value: "0"`），支持在无长时间行锁阻塞下执行基于版本的条件更新（CAS）。
- **状态机持久化、审计溯源与软删除唯一键冲突防范**：
  - 核心生命周期表标配 `status`（`VARCHAR(32)` / `SMALLINT`, `not_null: true`）、`created_at` 与 `updated_at`（`TIMESTAMP`, `not_null: true`）；
  - 资金变动、审批流转与冷链告警应采用**只追加（Append-Only）事件流水子表**记录历史不可变事实，而非原地覆盖状态；
  - 若业务采用软删除列（如 `deleted_at`），**必须警惕其与 `unique: true` 业务列的冲突**（同一唯一键删除后再重建会被数据库唯一索引拦截）：应在 `logical_name` 或表设计说明中明确采用“未删除置 `0` 哨兵值联合唯一”或“条件部分唯一索引（`WHERE deleted_at IS NULL`）”。
- **货币、计量与冷链阈值精确类型选型**：
  - **严禁使用 `FLOAT` / `DOUBLE` 等二进制浮点类型**存储金额、税率、折扣或高精度冷链温湿度阈值；
  - 金额统一使用定点精确类型 `DECIMAL(18, 2)` / `DECIMAL(18, 4)` 或最小货币单位整数 `BIGINT`（分）；冷链/精密传感阈值统一使用 `DECIMAL(6, 2)` 等定点数，防止浮点舍入误差突破告警边界。

### 3. 物理外键边界决策：DDD 聚合边界与 `ER-FK-03` 协同

1. **同聚合 / 同库强一致性边界内（强制物理外键）**：
   - 聚合根与内部子实体/值对象表（如 `clinic_schedules` ➔ `appointments`、订单 ➔ 订单明细）处于同一事务边界与同一数据库中，应将外键列标记为 `fk: true`，并建立 `er-identifying` 或 `er-non-identifying` 关系，利用数据库引擎强制保障引用完整性。
2. **跨限界上下文（Bounded Context）或跨微服务/分库边界（逻辑 ID 引用）**：
   - 在微服务分库或跨上下文协作场景下，严禁跨库建立数据库级联物理外键约束，避免分布式耦合与锁传播；
   - 在本服务物理表模型中，跨边界关联字段（如引用外部用户中心的 `operator_user_id`）应保持 `fk: false, not_null: true` 并仅在 `logical_name` 中标注「逻辑引用（跨上下文 ID）」。
3. **外键一致性铁律（防 `ER-FK-03`）**：
   - **只要任意表中有列被标记为 `fk: true`**，该表（`source_id`）就**必须**在同一次事务中建立至少一条指向同项目主表（`target_id`）的 `er-identifying` 或 `er-non-identifying` 关系，并同步投影到 ER 图中，否则 `validate_project` 将报错 `ER-FK-03`（同时确保无孤立接口实现缺失 `UML-INT-02`）。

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
- 调用 `validate_project` 验证 `ER-FK-03`、`DES-ORPHAN-01`、`UML-INT-02` 与 `GLS-DRIFT-01` 全部清零，并在回复中以清晰表格汇总每张表的逻辑名、物理名、主键/幂等/并发列约束及外键引用边界。
