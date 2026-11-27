---
name: database-design
description: Use when the human asks for 数据库设计, a logical schema, tables, primary keys, or foreign keys from an existing ER diagram. Also when those table nodes must be drawn or edited on an 实体关系图. Not for SQL files.
---

# 数据库设计

在已有实体关系图之后，给出人能读的逻辑表：表名、列、主键、外键。画布节点只有 `name` 和 `semantic`，所以每张表仍是一个节点。不写 SQL 文件，不发明正文和 ER 里都没有的列。

调用方式与禁止手改 JSON，遵循 `modeling`（`plugin/modeling/SKILL.md`）。建 ER 本身遵循 `er-diagram-design`。

## 工具与词汇

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。没有保存工具，也不能写 SQL 文件。宿主已注册同名工具就直接调用，参数名不要改。否则按 `plugin/modeling/SKILL.md` 启动 stdio。

`add_diagram` 的 `kind` 只能是：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。逻辑表仍用 `entity-relationship`。`class` 不能代替它。

`semantic` 只能是：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。表节点只用 `entity`。不要自造 `table`。`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。

## 何时使用

- 人要逻辑库表、主键或外键，且已经有实体关系图，或明确要求先建 ER 再设计表。
- 人要改已有逻辑表节点上的列或 `FK` 边。

人没要求先建 ER，而项目里没有实体图：说明缺 ER 并停止。不要先造一张空的 ER，也不要直接编表。

## 步骤

1. `open_project`。从返回 JSON 里找 `kind` 为 `entity-relationship`、且节点是实体的图：`semantic` 为 `entity`，`name` 不以 `table ` 开头。只有名为 `逻辑表` 的图、或根本没有这种实体图，都算没有 ER。
2. 没有 ER：人明确要求先建时，按 `er-diagram-design` 建完再继续。否则说明缺哪一份项目、停止。
3. 列只来自实体节点 `name` 里已写的属性、本次 `extract_docx` 的 `text`（人给了 `.docx` 才抽），以及人的原话。三者都没有的列，不添加。
4. 默认新建第二张图：`add_diagram`，`kind` 为 `entity-relationship`，`name` 正好是 `逻辑表`。已有同名图就用它的 `diagram_id`，不要再建一张。人明确要求画在原 ER 上时，才把表节点加到那张实体图。
5. 每张表一次 `add_node`。`semantic` 为 `entity`，`x` 和 `y` 为 `0`。
6. 只有某列已经是外键、并且正文或 ER 写明它引用哪张表时，才 `add_edge`。`source` 是带着该外键列的表，`target` 是被引用的表。`label` 正好是 `FK`。
7. 仅当这一次新建了 `逻辑表` 这张图时，对它调用一次 `layout_diagram`。加在已有图上时不要布局。
8. 在回复里用表列出逻辑结构，并给出项目绝对路径。不要声称画布已经打开，不要附带或创建 SQL 文件。

主键正文没写：节点名里不放 `PK`，回复里主键写「正文未给出」。外键列没被点名：不编 `*_id`，不连 `FK` 边，并指出哪条关系没有可写的外键列。

## 节点形状

`name` 的形状是：

`table orders | PK id; FK customer_id; total`

标记位置以此为准：`table` 前缀、空格、表名、空格、竖线、空格，然后列。主键列前写 `PK `，外键列前写 `FK `，其余列不带前缀。列与列之间是分号加一个空格。复合主键的每一列都标 `PK`。没有列时不要竖线，只写 `table` 和表名。

`orders`、`id`、`customer_id`、`total` 只说明标记放在哪。本次正文、ER 和人的原话里没有这些词，就禁止写上。表名和列名保持正文语言。`table`、`PK`、`FK` 是标记，不是把中文翻译成英文的理由。

## 回复里的逻辑结构

| 表 | 列 | 主键 | 外键 |
| --- | --- | --- | --- |
| 来自节点名的表名 | 来自节点名的列 | 已标 `PK` 的列，或「正文未给出」 | 已标 `FK` 的列及其引用的表，或「无」 |

这张回复表是给人读的摘要，不能代替 MCP 节点。

## 常见错误

| 错误 | 纠正 |
| --- | --- |
| 没有 ER 就开始编表 | 说明缺失并停止。人要求先建 ER 时才先建 ER |
| 每张表自动加 `id` 或 `*_id` | 删掉发明的列。只保留文本和 ER 已有的列 |
| 写出 `.sql` 或 `CREATE TABLE` 文件 | 停止写文件。结构在 `逻辑表` 节点和回复表格里 |
| 边标签写成列名或「引用」 | 外键边的 `label` 只能是 `FK` |
| `kind` 用 `class`，或 `semantic` 用 `table` | 图种仍是 `entity-relationship`，节点 `semantic` 为 `entity` |
| 在已有实体图上再次 `layout_diagram` | 会改掉人拖过的坐标。只有新建的 `逻辑表` 布局一次 |

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 没有主键就没法设计 | 正文没给主键就标明未给出，不要造代理键。 |
| 有关系就一定有外键列 | 列名必须来自文本或 ER。没有点名就不要边，也不要编列名。 |
| SQL 更像数据库设计 | 人要的是画布上的逻辑表。不产出 SQL 文件。 |
| 表和实体放一起更省事，再布局一次 | 默认第二张图，名字为 `逻辑表`。已有图不再布局。 |
| 类图更能表示表 | 逻辑表的 `kind` 仍是 `entity-relationship`。 |
| 手改 JSON 能写入主键字段 | 节点没有单独的主键字段。主键写在 `name` 里，经 MCP 写入。 |

## 红线

- 项目里没有实体图，人又没要求先建 ER，却创建表。
- 列、主键、外键或表名不是来自 ER、本次正文或人的原话。
- 写出 SQL 文件，或用 `class` 代替 `entity-relationship`。
- 外键边的标签不是 `FK`，或给没有点名的引用连边。
- 手改 JSON；对不是这次新建的图调用 `layout_diagram`。

工具返回错误时，告诉人并停止。
