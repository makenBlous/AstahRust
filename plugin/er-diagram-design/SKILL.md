---
name: er-diagram-design
description: Use when the human asks for an 实体关系图 or ER diagram, or a requirement names stored entities, attributes, and relationships to draw or edit. Also when entities or relationship edges on an existing ER diagram must change. Not when the human asked for a class diagram instead.
---

# 实体关系图

实体关系图只画正文里被保存的实体，以及正文写出的关系。`kind` 只能是 `entity-relationship`。类图不能代替 ER。

调用方式、路径和禁止手改 JSON，遵循 `modeling`（`plugin/modeling/SKILL.md`）。下面只加 ER 的规则。

## 工具与词汇

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。没有保存工具。宿主已注册同名工具就直接调用，参数名不要改。否则按 `plugin/modeling/SKILL.md` 启动 stdio。

`add_diagram` 的 `kind` 只能是：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。本技能只用 `entity-relationship`。`class` 不能代替 ER。

`semantic` 只能是：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。实体节点只用 `entity`。`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。

## 何时使用

- 人要实体关系图、ER 图，或要改已有 ER 上的实体与关系。
- 正文在讲被保存的名词、字段和它们之间的关系。

人不给 `.docx`、也不给已有项目，就不要建图。先要路径。没有被保存的名词，就不要建 ER。

## 步骤

1. 人给了 `.docx` 就先 `extract_docx`。失败就报告并停止。不要按文件名猜主题。
2. 实体、属性和关系只从返回的 `text` 或人的原话里取。没有的词不写进图。
3. 人指定了已有 `.json` 就 `open_project`。路径还不存在才 `create_project`。已有文件禁止 `create_project`（会写成空项目）。路径必须以 `.json` 结尾；人没指定时，放在该 `.docx` 同目录，文件名来自正文标题，没有标题就问人。
4. `add_diagram`：`kind` 为 `entity-relationship`。图名用正文或人的原话，正文是中文就用中文。
5. 每个实体一次 `add_node`。`semantic` 为 `entity`，`x` 和 `y` 为 `0`。记下 `node_id`。
6. 每条关系一次 `add_edge`。`source` 和 `target` 用已记下的 `node_id`，方向按正文的主语到宾语。正文没有方向时仍连接双方，并告诉人方向未知。
7. 这张新建的图调用一次 `layout_diagram`。人之后只要求改名、添加或删除时，不要再布局。
8. 把项目绝对路径、图种和显示名告诉人，请人在画布打开这一份文件。不要声称画布已经打开。基数未知时，在回复里写明哪些关系的基数未知。

改已有图：先 `open_project`，用返回的 `diagrams[].id`、`nodes[].id`、`edges[].id`。改名用 `set_label`，删除用 `delete_element`。重接没有改端点的工具：先删边再 `add_edge`。

## 名称与标签

| 写入处 | 形状 | 规则 |
| --- | --- | --- |
| 节点 `name` | 只有实体名 | 正文没有点名属性 |
| 节点 `name` | 实体名、空格、竖线、空格、属性 | 只写正文点名的属性。多个属性用分号加一个空格分开 |
| 边 `label` | 动词 | 正文没有写出基数。回复里说明该关系基数未知 |
| 边 `label` | 动词、一个空格、基数字样 | 正文写出了基数。基数保持原词，不翻译 |
| 边 `label` | 空字符串 | 正文没有关系动词 |

节点名有属性时写成 `实体 | 属性1; 属性2`。正文若同时写出动词「下单」和基数 `1:N`，边标签才是 `下单 1:N`。正文写「一对多」就不要改成 `1:N`。`下单`、`1:N`、`属性1` 不是默认内容；本次 `text` 或人的原话里没有，就禁止写入。

节点 `semantic` 固定为 `entity`。不要把属性拆成节点，也不要另造 `semantic`。基数写在边上，不写进节点名。

## 常见错误

| 错误 | 纠正 |
| --- | --- |
| `kind` 用 `class` | 停下来告诉人。不要用类图再画一遍。ER 只能是 `entity-relationship` |
| 给没写数量的关系加上 `1:N` | 标签只留动词，并告诉人基数未知 |
| 把属性做成独立节点或写进边标签 | 属性放进该实体的 `name`：竖线两侧各一个空格，属性之间用分号加空格 |
| 自造「关联」「属于」 | 没有动词就用空标签，并告诉人缺关系词 |
| 建完再抽正文核对 | 先 `extract_docx`。已经写错的名字不能靠后抽补救 |
| 手改项目 JSON | 改用 `set_label`、`add_node`、`add_edge`、`delete_element` |

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 类图一样能表达实体 | `class` 不能代替 `entity-relationship`。 |
| 不写基数图不完整 | 正文没写就是未知。猜 `1:N` 是编造。 |
| 属性分开更清晰 | 画布节点没有属性栏。点名的属性只放在 `name` 里。 |
| 这个领域通常有这些实体 | 名字只来自本次 `text` 或人的原话。 |
| 手改 JSON 更快 | 手改会丢 id，也会绕过校验。 |
| 再布局一次更整齐 | 新建的图只调用一次 `layout_diagram`。人拖过的坐标要留下。 |
| 英文名更标准 | 正文是中文就用中文，不要翻译主题。 |

## 红线

- 未拿到本次 `extract_docx` 的 `text` 或人的原话，就写入实体、属性或关系词。
- 用 `class` 或其他图种充当 ER。
- 正文没有的基数、属性、实体或关系动词。
- 手改 JSON，或调用未列出的工具。
- 对同一张新建图调用第二次 `layout_diagram`，或在人没要求时重排已有图。

以上任何一条出现，停下来，按 MCP 改正。工具返回错误时，把错误告诉人并停止，不要换一个自造的 `kind` 或 `semantic`。
