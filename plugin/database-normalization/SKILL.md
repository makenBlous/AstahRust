---
name: database-normalization
description: Use when the human asks to check or repair 范式, including 1NF, 2NF, 3NF, or BCNF, on logical table nodes. Also when named columns repeat, depend on only part of a composite key, or depend transitively. Not for creating an ER diagram from scratch or writing SQL.
---

# 范式检查

只复查已有的逻辑表节点：`name` 以 `table ` 开头。违反必须能从已写出的列和正文里的依赖看出来，才通过 MCP 拆表。列不够就说明哪一级无法检查。没有列出所用依赖，不得声称达到 3NF。

调用方式与禁止手改 JSON，遵循 `modeling`（`plugin/modeling/SKILL.md`）。没有逻辑表时，遵循 `database-design`，但人没要求设计表就停止。

## 工具与词汇

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。拆表时只调用 `add_node`、`add_edge`、`set_label`、`delete_element`。不要 `create_project`。没有保存工具，也不写 SQL。宿主已注册同名工具就直接调用。否则按 `plugin/modeling/SKILL.md` 启动 stdio。

`semantic` 仍只用 `entity`。不要自造范式专用的 `kind` 或 `semantic`。`set_label` 与 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。允许的图种与 `semantic` 词汇同 `modeling`，本技能不新建其他图。

## 何时使用

- 人要检查或修改 1NF、2NF、3NF、BCNF，或问列是否重复、是否部分依赖、是否传递依赖。
- 项目里已经有 `table ` 节点。

没有这种节点：说明还没有逻辑表并停止。不要把实体节点当成表，不要为了检查而发明列。

## 步骤

1. `open_project`。只读 `name` 以 `table ` 开头的节点，解析竖线后的列。`PK `、`FK ` 是标记，剩下的才是列名。
2. 依赖只采用正文（人给了 `.docx` 才 `extract_docx`）或人的原话。两列经常一起出现，不足以认定依赖。
3. 按下面的顺序判断。某一级缺少键或依赖说明：写下「无法检查」和缺什么，不要判成通过，也不要拆。
4. 只有违反已经可见时才拆：`add_node` 新表，需要的话 `add_edge`，再用 `set_label` 改旧节点，或 `delete_element` 删除被完全替代的旧节点。
5. 不要 `layout_diagram`，除非人明确要求整理布局。
6. 回复里逐表给出判断。声称 3NF 时，先列出所用依赖。不要写 SQL 文件。

新表名只用正文、人的原话、原表名或被拆出的列名里已有的词。拆表不得添加原来没有的列。缺一个连接列才能拆时，不要造代理键；说明缺哪一列，然后停止这一次拆分。

`add_node` 的 `semantic` 仍为 `entity`，`x` 和 `y` 为 `0`。新名称保持 `table 表名 | …` 的形状。外键边的 `label` 只能是 `FK`，`source` 是带着该外键列的表。删除节点会连带删除它的边；仍然成立的 `FK` 要按返回的新 `node_id` 重连。

## 判断

| 范式 | 可见的违反 | 信息不够时 |
| --- | --- | --- |
| 1NF | 重复组（同一属性拆成带序号的多列），或正文写明一列里有多个值 | 已命名列看不出重复组，且正文没说多值：写「按已命名列未见重复组」。不要改写成「已证明原子」 |
| 2NF | 正文给出复合主键，且某个非键列只依赖其中一部分 | 没有复合主键，或没有这种依赖说明：写「2NF 无法检查」 |
| 3NF | 正文给出传递依赖：非键列依赖另一个非键列 | 没有这些依赖：写「3NF 无法检查」。不得声称已是 3NF |
| BCNF | 正文指出某个决定因素不是候选键 | 没有这种决定因素就不提 BCNF，也不要写成满足 BCNF |

2NF 只在复合主键上检查部分依赖。单列主键或主键未给出时，不要说「自然满足 2NF」。

拆分时：部分依赖的列跟它所依赖的那一部分主键离开原表；传递依赖里，被依赖的非键列成为新表里的 `PK` 列（该列原本就存在），原表保留该列并标 `FK`。旧表还剩列就 `set_label`；旧表不再保留就 `delete_element`，`kind` 为 `node`。

## 回复

每张表写明：

- 1NF：未见重复组，或指出哪几列违反，或无法检查的原因。
- 2NF：违反、或「无法检查」加缺的键或依赖。
- 3NF：只有在列出依赖之后才能写满足。依赖写出来源是正文还是人的原话。没有依赖就写无法检查。
- BCNF：仅在决定因素不是候选键时写这一行。

拆过的表要写出旧 `node_id`、新 `node_id` 和项目路径。

## 常见错误

| 错误 | 纠正 |
| --- | --- |
| 由列名猜测传递依赖 | 删掉猜测。依赖必须是正文或人说过的 |
| 拆表时加上新的 `id` | 停止。只移动已有列；缺连接列就告诉人 |
| 没列依赖却说「已到 3NF」 | 改成「3NF 无法检查」，并写缺哪些依赖 |
| 每张表都声明满足 BCNF | 删掉。只有决定因素不是候选键才提 BCNF |
| 直接改 JSON 或只在回复里写拆分结果 | 用 `add_node`、`add_edge`、`set_label`、`delete_element` |
| 拆完调用 `layout_diagram` | 这是修改已有图。人没要求整理就不布局 |
| 把实体节点或 ER 关系当成逻辑表 | 只复查 `table ` 节点。没有就停止 |

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 列名已经暗示了依赖 | 暗示不是正文给出的依赖。不能用来拆表或声称 3NF。 |
| 单列主键显然满足 2NF | 主键未作为复合键给出时，2NF 无法检查，不是通过。 |
| 补一个代理键才能拆 | 代理键是发明的列。缺列就停，并说明缺什么。 |
| BCNF 每次都要写，才完整 | 没有「决定因素不是候选键」就不提 BCNF。 |
| 回复里讲清楚就不需要改图 | 可见的违反必须落到 MCP 的节点和边上。 |
| 手改 JSON 才能表达范式 | 拆分后的表仍把 `table`、`PK`、`FK` 写在 `name` 里，经 MCP 写入。 |
| 拆完布局更整齐 | 会覆盖人拖过的坐标。 |

## 红线

- 对不以 `table ` 开头的节点做范式拆分，或在没有逻辑表时编表。
- 使用正文和人的原话之外的依赖、列或表名。
- 未列出依赖就声称 3NF，或在没有对应决定因素时声称 BCNF。
- 可见违反只写在回复里，不调用 MCP；或手改 JSON。
- 人没要求时调用 `layout_diagram`。

工具返回错误时，告诉人并停止。不要改用 SQL 或别的图种补救。
