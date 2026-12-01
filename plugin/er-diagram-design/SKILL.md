---
name: er-diagram-design
description: Use when the human asks for a 实体关系图 or ER diagram (conceptual Chen-style or logical/physical IE notation), or a requirement names stored entities, attributes, and relationships to draw or edit. Also when entities, Chen attributes/diamonds, or relationship edges on an existing ER diagram must change. Not when the human asked for a class diagram instead.
---

# 实体关系图设计（Peter Chen 概念建模 ➔ IE Crow's Foot 逻辑/物理双模规范）

实体关系图（`kind: "entity-relationship"`）完整打通 **Peter Chen（1976）概念数据建模** 与 **Astah Pro IE Crow's Foot（乌鸦脚）/ IDEF1X 逻辑/物理关系建模** 两大范式，并可通过 `er_display_mode` 实现同项目多视角切换。

工具调用契约见 `plugin/modeling/SKILL.md`，物理库表契约见 `plugin/database-design/SKILL.md`，范式审查与受控反范式见 `plugin/database-normalization/SKILL.md`。**禁止用类图（`class`）代替 ER 图，严禁手改 JSON**。

## 何时使用

- 人类要求建立或调整实体关系图（ER 图），无论是需求早期的概念 ER 语义梳理，还是工程落地的逻辑/物理数据库实体建模。
- 需求中的持久化实体、`ooad.objects`（`kind: "table"` / `"er_entity"`）与 `NFR` 数据约束需要落图或调整基数与主外键关系。

## 建模时机与双模演进策略：`er_display_mode`

通过 `update_diagram` 设置 `DiagramDocument.er_display_mode`，支持以下 4 种枚举值：

| 模式枚举值 | 适用阶段与视图重点 | 画布渲染行为 |
| :--- | :--- | :--- |
| `conceptual` | 概念分析阶段（`L0`/`L1`） | 以 Chen 氏概念实体（`er_entity`）、椭圆属性（`er_attribute`）与菱形联系（`er_relationship`）为主，即使同图含 `table` 亦聚焦概念视角 |
| `logical` | 逻辑设计阶段（`L1` 默认值） | 优先展示中文逻辑名（`logical_name`）与逻辑字段语义 |
| `physical` | 物理建表阶段（`L2`） | 优先展示物理表名（`name`）、英文列名（`ColumnDef.name`）与 SQL 数据类型（`data_type`） |
| `both` | 评审与对照阶段（`L1`/`L2`） | 逻辑中文名与物理英文名/类型双语对照展示，兼顾业务审校与研发落地 |

### 为何 L0/L1 早期必须先用 Chen 氏概念视图？

在需求分析早期（`L0`/`L1`），过早陷入外键迁移、代理主键、SQL 数据类型与索引选型会制造大量技术噪音，干扰业务专家审校核心业务语义。Chen 氏概念模型（`er_display_mode: "conceptual"`）的核心价值在于：
1. **对齐领域边界与词汇表（`GlossaryTerm`）**：直接围绕业务名词与联系动词讨论“有什么概念、谁依附于谁、有哪些固有特征”，防止后续 `GLS-DRIFT-01` 术语漂移；
2. **显性暴露生命周期依附关系**：通过强实体与 `weak` 弱实体 + `identifying` 标识性联系，先拍板“子概念能否脱离父概念独立存在”；
3. **保留未裁决属性的原始形态**：通过 `multivalued`（多值）与 `derived`（派生）椭圆属性如实记录业务直觉，再由后续转换法则统一转化为从表或计算逻辑。

## 模式一：Chen 氏概念 ER 建模规范

适用于 `L0`/`L1` 概念分析阶段，聚焦业务概念、键属性语义与多方参与约束：

1. **概念实体（`SemanticKind::ErEntity`，`kind: "er_entity"`）**：
   - **强实体（Strong Entity）**：默认单线矩形，拥有独立的业务身份标识（主码）与独立生命周期；
   - **弱实体（Weak Entity）**：在 `stereotypes` 中添加 `"weak"`（画布渲染为双线外框矩形）。弱实体没有独立主键，无法脱离属主强实体单独存在（如“收货地址”依附“客户”、“订单明细”依附“订单”），必须配合 `"identifying"` 菱形联系；
   - `name` 写标准英文名或实体名，`logical_name` 写中文业务名；均应绑定 `requirement_ids`（防 `DES-ORPHAN-01`）。
2. **椭圆属性（`SemanticKind::ErAttribute`，`kind: "er_attribute"`）**：
   - 每个概念属性作为独立语义元素与画布节点存在，通过 `er-link` 连向所属 `er_entity`（或联系菱形 `er_relationship`）；
   - 通过 `stereotypes` 精确区分三类 Chen 氏特殊属性样式：
     - `"pk"`：主码/键属性（Key Attribute），SVG 文本自动带**下划线**并加粗；
     - `"multivalued"`：多值属性（如客户的多个联系电话、商品标签列表），渲染为**双同心椭圆**；
     - `"derived"`：派生属性（可由其他属性或关联明细计算得出，如 `address_count`、`order_total`），渲染为**虚线描边椭圆**。
3. **菱形联系（`SemanticKind::ErRelationship`，`kind: "er_relationship"`）**：
   - 表达两个或多个实体之间的业务联系动词（如 `Owns` / `拥有`、`Places` / `下单`）；联系本身若携带业务属性（如“下单时间”），可直接用 `er-link` 将 `er_attribute` 连到菱形上；
   - 普通联系渲染为单线菱形；连接弱实体与其依赖的强实体时，添加 `stereotypes: ["identifying"]`，画布渲染为**双菱形**。
4. **概念连线与全参与约束（`RelationKind::ErLink`，`kind: "er-link"`）**：
   - 连接 `er_entity` ↔ `er_attribute`（标签可留空）；
   - 连接 `er_entity` ↔ `er_relationship` 时，在 `name` / `label` 中标注 Chen 氏基数（如 `"1"`、`"N"`、`"M"`）；
   - **全参与（Total Participation）vs 部分参与（Partial Participation）**：当该实体的每一个实例都**必须**参与此联系时，在 `SemanticRelation.stereotype` 设置 `"total"`，画布将渲染为**双实线**（可选参与则保持单实线）。

## 模式二：Astah Pro 逻辑 / 物理 ER 建模规范

适用于进入系统设计阶段（`L1` 逻辑定稿 / `L2` 物理建表），表达实体表结构、结构化列约束、外键依赖与子类型继承：

1. **实体表与数据域（`SemanticKind::Table` + `SemanticKind::ErDomain`）**：
   - 实体 `name` 写实体标准名（如 `orders` 或 `appointments`），`logical_name` 写中文名（如 `预约单`）；
   - 字段写入结构化 `columns: ColumnDef[]`（`name`、`logical_name`、`data_type`、`pk`、`fk`、`not_null`、`unique`、`default_value?`），**严禁把字段拼进节点 `name`**；
   - 数据域复用约束可使用 `SemanticKind::ErDomain`（`kind: "er_domain"`）。
2. **四类逻辑/物理 ER 关系（`RelationKind`）**：
   - `er-identifying`：标识性联系（子表外键同时作为其主键组成部分，画布**实线**，对应 IDEF1X 依赖实体关系）；
   - `er-non-identifying`：非标识性联系（子表持有父表外键但仅作普通外键列，画布**虚线**，对应 IDEF1X 独立实体关系）；
   - `er-many-to-many`：多对多联系（逻辑层尚未拆解中间关联表前的直接 N:M 表达，两端默认乌鸦脚，物理化时按七步法则第 ④ 步拆解为交叉表）；
   - `er-subtype`：子类型 / 超类型继承联系（如 `vip_appointments` 继承 `appointments`，空心三角箭头从子实体指向父实体）。
3. **IE Crow's Foot 乌鸦脚基数（`ErCardinality`）**：
   - 在 `source_end.cardinality` 与 `target_end.cardinality` 中精确指定枚举：`"one"`（`1`）、`"zero-one"`（`0..1`）、`"one-many"`（`1..*`）、`"zero-many"`（`0..*`）；
   - 若原文未明确基数，向人类注明假设或待确认基数，不得静默伪造。
4. **外键一致性红线（防 `ER-FK-03`）**：
   - 任何含 `fk: true` 列的 `table` 实体，必须建立至少一条出向 `er-identifying` 或 `er-non-identifying` 关系指向被引用的主表，否则 `validate_project` 将报错 `ER-FK-03`。

## 概念 ER ➔ 逻辑/物理 ER 无损转换七步工程法则

从 Chen 氏概念模型向 `L2` 逻辑/物理关系模型演进时，严格按以下七步执行无损转换：

1. **① 强实体映射主表**：
   - 每个强 `er_entity` 映射为一张独立 `table`（`kind: "table"`）；
   - 概念视图中 `stereotypes: ["pk"]` 的键属性转为 `columns` 中 `pk: true, not_null: true` 的主键列（或按 `plugin/database-design/SKILL.md` 选用代理主键 + 业务 `unique: true` 唯一键）；其余单值属性映射为普通列并继承原 `requirement_ids`。
2. **② 弱实体映射带 `er-identifying` 复合/依赖主键从表**：
   - 标记 `stereotypes: ["weak"]` 的弱实体映射为从表，必须引入其属主强实体的主键作为 `fk: true, pk: true, not_null: true` 列（与弱实体自身部分标识键组成复合主键，或在存在代理键时保持 `er-identifying` 标识依赖语义）；
   - 建立从弱实体表指向强实体表的 `er-identifying`（实线）关系；概念视图中的 `"total"` 全参与约束体现为外键列 `not_null: true` 且强实体端基数为 `"one"`。
3. **③ `1:N`（及 `1:1`）联系外键向 N 端迁移**：
   - 消除 Chen 氏 `1:N` 菱形联系，将 `1` 端主表的主键迁入 `N` 端从表作为 `fk: true` 外键列，并建立从 `N` 端指向 `1` 端的 `er-non-identifying`（虚线）或 `er-identifying` 关系；
   - 若菱形联系自身带有属性，随外键一并迁入 `N` 端表；对于 `1:1` 联系，优先将外键置入全参与（`"total"`）端并附加 `unique: true` 约束。
4. **④ `M:N` 联系拆解为关联交叉实体（Associative Table）**：
   - 逻辑层用 `er-many-to-many` 表达的多对多关系，在物理建表前必须拆解为独立关联交叉表（如 `order_items`、`user_role_bindings`）；
   - 交叉表同时持有两端主表的主键作为 `fk: true` 列（可组合成双 `pk: true` 复合主键，或采用独立代理主键 + 双外键组合唯一约束防止重复绑定），并吸纳原联系上的业务属性与业务审计时间戳（如 `created_at` / `assigned_at`），分别向两端主表建立两条 `er-identifying` 或 `er-non-identifying` 关系。
5. **⑤ `multivalued` 属性独立拆表**：
   - 凡标有 `stereotypes: ["multivalued"]` 的多值属性，**严禁**在主表中用逗号拼接字符串或增设 `phone1`、`phone2` 重复列（违反 1NF）；
   - 必须拆出独立从表（含自身主键/序号列 + 指向主表的 `fk: true, not_null: true` 外键列 + 属性值列），并建立 `er-identifying` 或 `er-non-identifying` 关系指向主表。
6. **⑥ `derived` 属性转为计算逻辑或受控缓存列**：
   - 标有 `stereotypes: ["derived"]` 的派生属性（如 `address_count`、`total_amount`），默认**不落地为物理存储列**，而是由应用服务层或数据库视图按需聚合计算，避免产生更新一致性风险；
   - 仅当 `NFR` 明确要求高频读加速或固定历史快照时，方可作为物理列保留，且必须在 `logical_name` 或设计说明中明示同步更新/对账机制（详见 `plugin/database-normalization/SKILL.md` 受控反范式权衡指南）。
7. **⑦ `er-subtype` 超类/子类泛化的三种落地权衡**：
   - 当存在子类型继承结构时，结合查询模式与扩展频率在三种策略间择一落地：
     - **单表继承（STI, Single Table Inheritance）**：超类与全部子类字段合并进同一张宽表，新增 `type` / `subtype_code` 判别列，子类专有列置 `not_null: false` —— 适合子类字段少、高频统一列表查询的场景；
     - **类表继承（CTI, Class Table Inheritance）**：超类建主表存公共属性，每个子类各自建子表并以超类主键作为共享主键（`pk: true, fk: true`），通过 `er-subtype` 连向超类表（见示例 B） —— 最符合 3NF 与面向对象语义同构；
     - **具体表继承（TPC, Table Per Concrete Class）**：不建超类物理表，各子类表各自完整携带超类公共列 —— 适合各子类数据物理隔离、极少跨子类联合查询的分表/归档场景。

## 双模协同与导出注意事项

1. **跨阶段同项目共存**：同一业务项目可同时保留 `L1` Chen 概念 ER 图（`conceptual`）与 `L2` 物理 ER 图（`physical` / `both`）；
2. **Mermaid 导出差异提示**：调用 `export_diagram(format="mermaid")` 导出 `erDiagram` 时，为符合 Mermaid 语法，渲染器会自动跳过独立的 `er_attribute` 与 `er_relationship` 节点，重点输出实体/表及连线基数；完整 Chen 氏椭圆与双菱形图形请使用 `export_diagram(format="svg")` 或画布查看。

## 批量事务 JSON 示例

### 示例 A：Chen 氏概念 ER（强/弱实体 + 椭圆属性 + 菱形联系 + 全参与）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "创建 Chen 氏概念 ER 图（含弱实体、pk/derived 属性与全参与联系）",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_cust",
      "kind": "er_entity",
      "name": "Customer",
      "logical_name": "客户",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_addr",
      "kind": "er_entity",
      "name": "ShippingAddress",
      "logical_name": "收货地址",
      "stereotypes": ["weak"],
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_attr_pk",
      "kind": "er_attribute",
      "name": "customer_id",
      "logical_name": "客户编号",
      "stereotypes": ["pk"],
      "package_id": "<pkg_l1_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_attr_drv",
      "kind": "er_attribute",
      "name": "address_count",
      "logical_name": "地址总数",
      "stereotypes": ["derived"],
      "package_id": "<pkg_l1_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_rel_owns",
      "kind": "er_relationship",
      "name": "Owns",
      "logical_name": "拥有",
      "stereotypes": ["identifying"],
      "package_id": "<pkg_l1_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_attr_pk",
      "kind": "er-link",
      "name": "",
      "source_id": "$el_cust",
      "target_id": "$el_attr_pk"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_attr_drv",
      "kind": "er-link",
      "name": "",
      "source_id": "$el_cust",
      "target_id": "$el_attr_drv"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_c_owns",
      "kind": "er-link",
      "name": "1",
      "source_id": "$el_cust",
      "target_id": "$el_rel_owns"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_owns_addr",
      "kind": "er-link",
      "name": "N",
      "stereotype": "total",
      "source_id": "$el_rel_owns",
      "target_id": "$el_addr"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_cer",
      "kind": "entity-relationship",
      "name": "L1_客户概念ER图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>"
    },
    {
      "op": "update_diagram",
      "id": "$diag_cer",
      "er_display_mode": "conceptual"
    },
    { "op": "add_node_presentation", "ref_id": "$n_cust", "diagram_id": "$diag_cer", "element_id": "$el_cust", "node_type": "er_entity", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_addr", "diagram_id": "$diag_cer", "element_id": "$el_addr", "node_type": "er_entity", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_pk", "diagram_id": "$diag_cer", "element_id": "$el_attr_pk", "node_type": "er_attribute", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_drv", "diagram_id": "$diag_cer", "element_id": "$el_attr_drv", "node_type": "er_attribute", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_owns", "diagram_id": "$diag_cer", "element_id": "$el_rel_owns", "node_type": "er_relationship", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_cer", "relation_id": "$rel_attr_pk", "kind": "er-link", "source_node_id": "$n_cust", "target_node_id": "$n_pk", "label": "" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_cer", "relation_id": "$rel_attr_drv", "kind": "er-link", "source_node_id": "$n_cust", "target_node_id": "$n_drv", "label": "" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_cer", "relation_id": "$rel_c_owns", "kind": "er-link", "source_node_id": "$n_cust", "target_node_id": "$n_owns", "label": "1" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_cer", "relation_id": "$rel_owns_addr", "kind": "er-link", "source_node_id": "$n_owns", "target_node_id": "$n_addr", "label": "N" }
  ]
}
```

### 示例 B：逻辑 / 物理 ER（`table` + 双语 `both` + IE 基数 + 子类型 CTI）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "创建 L2 物理实体关系图并配置双语视图与子类型继承",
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
      "op": "upsert_element",
      "ref_id": "$el_vip_appt",
      "kind": "table",
      "name": "vip_appointments",
      "logical_name": "特需预约子表",
      "package_id": "<pkg_l2_id>",
      "columns": [
        { "name": "appointment_id", "logical_name": "预约主键", "data_type": "BIGINT", "pk": true, "fk": true, "not_null": true, "unique": true },
        { "name": "concierge_code", "logical_name": "专员编码", "data_type": "VARCHAR(32)", "pk": false, "fk": false, "not_null": true, "unique": false }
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
      "op": "upsert_relation",
      "ref_id": "$rel_vip_sub",
      "kind": "er-subtype",
      "name": "isA",
      "source_id": "$el_vip_appt",
      "target_id": "$el_appt"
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
    { "op": "add_node_presentation", "ref_id": "$n_p", "diagram_id": "$diag_er", "element_id": "$el_patient", "node_type": "table", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_a", "diagram_id": "$diag_er", "element_id": "$el_appt", "node_type": "table", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_v", "diagram_id": "$diag_er", "element_id": "$el_vip_appt", "node_type": "table", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_er", "relation_id": "$rel_p_a", "kind": "er-non-identifying", "source_node_id": "$n_a", "target_node_id": "$n_p", "label": "预约发起" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_er", "relation_id": "$rel_vip_sub", "kind": "er-subtype", "source_node_id": "$n_v", "target_node_id": "$n_a", "label": "isA" }
  ]
}
```

## 布局、灰盒映射与静态图面自检

- **代码⇄物理表双向映射**：当使用 `sync_code(mode="reverse")` 从 Java+SQL 仓逆向或进行灰盒开发时，领域实体通过 `SemanticElement.mapped_table_id` 精确关联 `table`/`er_entity`；开发前通过 `query_project(scope="context_pack", requirement_id=...)` 或 `astahrust context-pack` 一次性获取需求 AC、方法契约、`source_path` 与完整物理表列结构，绝不瞎猜黑盒实现；逆向后结合 `query_project(scope="enrichment_todo")` 补齐表与列中文 `logical_name` 并消除 `orphan_table` 等异味；
- **布局保护**：新建或修改图后执行 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- **静态图面质量红线**：每次改图后必须运行 `validate_project` 自检全过，确保 **`LAY-OVERLAP-01` / `LAY-PIERCE-02` / `LAY-CROSS-03` / `MOD-DENSITY-01` / `UML-UC-01` / `UML-DEP-01`** 以及 `DES-ORPHAN-01`、`GLS-DRIFT-01`、`UML-INT-02`、`ER-FK-03` 全部归零。
