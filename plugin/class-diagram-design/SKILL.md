---
name: class-diagram-design
description: "Use when the user asks to draw, update, or explain a 类图, including types, attributes, operations, inheritance, or associations taken from a Word file or from the user's own names."
---

# 类图

类图只画这一次正文或人点名的类型。协议、选图和禁止手改 JSON 见 `plugin/modeling/SKILL.md`。本篇只规定类盒和类图上的边。

人没要求审查原则或套用模式时，不要转去另外两篇。原则见 `plugin/design-principles/SKILL.md`，模式见 `plugin/design-patterns/SKILL.md`。

## 何时使用

- 人要求画、改或读类图。
- 正文里有被点名的类型、字段或操作，而选图结果是类图。
- 人要求把属性、操作、继承或关联画出来。

人不给 `.docx`、也没有已有项目路径时，先要路径。不要凭文件名猜类型。

## 类盒

画布只显示节点的 `name` 和边的 `label`。节点除位置外只有 `name` 和 `semantic`，没有属性栏、操作栏或第二套标签。属性或操作若不写进 `name`，图上就没有。

`add_node` 的 `name`，以及之后对节点调用 `set_label` 时的 `label`，都是下面这一整串。JSON 的名字是一个字符串，分格用 ` | `，不要换行。

形状样品（这些词禁止写入项目）：

`Order | id: string; total: number | place(): void`

| 段 | 写什么 | 怎么连 |
| --- | --- | --- |
| 类型名 | 正文或人给出的类型名，原词 | 第一段，不要加竖线 |
| 属性 | 该类型自己的字段 | 段内用 `; `。每项是 `名: 类型`；正文没写类型就只写名 |
| 操作 | 该类型自己的行为 | 段内用 `; `。每项是 `名(参数): 返回类型`；参数之间用 `, ` |

三段之间是空格、竖线、空格。操作名和 `(` 之间没有空格。缺段时用下面的整串，不要照抄里面的「类型名」「名」：

```text
类型名
类型名 | 名: 类型
类型名 | | 名()
类型名 | 名: 类型; 名: 类型 | 名(): 返回类型
```

只有类型时不要补空段。有属性、没有操作时不要补第三段。没有属性、有操作时保留空的属性段，避免把操作读成字段。

类型词、参数名、返回类型都用正文里的词。正文没写，就不要补 `string`、`number`、`void`，也不要补 `+`、`-`、`#` 或 `<<interface>>`。正文把某个类型叫做接口时，类型名就用正文的叫法，`semantic` 仍是 `class`。

`set_label` 会替换整个显示名。改一个字段时，先保留另外两段，再把整串写回去。不要再调一次 `set_label` 把节点改成纯类型名。

回复里用表格重列类型名、属性、操作，并与写入的 `name` 一致。图上已经有的内容，回复里再列一遍，便于人核对；只写在回复里、不写入 `name`，等于没画。

## 边

关联是边，不是属性段里的一项。泛化和依赖也是边。不要把字段列表或操作列表写进 `label`。

| 正文里的关系 | source | target | label |
| --- | --- | --- | --- |
| 继承、泛化、是一种、父类/子类 | 子类的 `node_id` | 父类的 `node_id` | `继承` |
| 依赖、使用但不持有 | 依赖方的 `node_id` | 被依赖方的 `node_id` | `依赖` |
| 关联、包含、持有、实现等其它关系 | 按正文方向 | 另一端 | 正文里的那个关系词 |
| 正文没写关系词 | — | — | 不画这条边 |

两个类相似，不是继承。正文没写父类，就不画父类，也不要为了整齐发明一个。

字段的类型若只是正文里的基本词（字符串、数字、日期、布尔之类），留在属性段，不要为这个词建节点。字段的类型若是另一个被点名的类型，画边，不要在属性段再写一遍。

## 步骤

1. 人给了 `.docx` 就先 `extract_docx`。失败就报告并停止。没有 `text` 之前不建节点。
2. 只保留正文或人点名的类型。没点名的类不画，包括控制器、管理器、基类、工具类。
3. 项目路径和「已有文件不得 `create_project`」按 `plugin/modeling/SKILL.md`。图的 `kind` 只能是 `class`。图的 `name` 用正文标题；没有标题就用人对这张图的叫法。
4. 类型节点：`add_node`，`semantic` 为 `class`，`x` 和 `y` 先传 `0`，`name` 用类盒整串。记下 `node_id`。后续只用 id，不用显示名当 id。
5. `add_edge`。`source` 和 `target` 必须是本图已有的 `node_id`。
6. 这一轮新建了类图时，对该图调用一次 `layout_diagram`。人没要求整理时不要再调用。只改名或改边时不要布局。
7. 把项目绝对路径交给人，说明请在画布中打开这一份文件。列出图名、每个类盒、每条边的两端和标签。不要声称画布已经打开。

已有项目要改类盒或边时，先 `open_project`，用返回的 `diagrams[].id`、`nodes[].id`、`edges[].id`。改类盒用 `set_label`（`kind` 为 `node`，`label` 为整串类盒）。改关系词用 `set_label`（`kind` 为 `edge`）。重接没有改端点的工具：`delete_element` 删边，再 `add_edge`。

## 工具

不要发明工具。没有 `save`、`add_attribute`、`add_operation`、`add_note`。调用方式见 `plugin/modeling/SKILL.md`。

| 工具 | 本技能里的用法 |
| --- | --- |
| `extract_docx` | 先取 `text` |
| `create_project` | 仅当路径不存在 |
| `open_project` | 路径已存在，或要改已有图 |
| `add_diagram` | `kind` 为 `class` |
| `add_node` | `semantic` 为 `class`，`name` 为类盒整串 |
| `add_edge` | 关联、`继承`、`依赖` |
| `set_label` | `kind` 只能是 `node` 或 `edge` |
| `delete_element` | 删错边或删错节点；删节点会带走它的边 |
| `layout_diagram` | 新建类图后一次 |

## 常见错误

- 节点 `name` 只写类型名，属性只出现在回复里。
- 用 `set_label` 把已经写好的类盒覆盖成纯类型名。
- 把属性或操作写进边的 `label`。
- 关联已经画了边，又在属性段重复该类型。
- 正文没出现的类也画上。
- 自造 `string`、`number`、`void`，或加上 `+` / `-`。
- `kind` 写成 `class-diagram`、`uml` 或 `class_diagram`。
- 类型的 `semantic` 写成 `interface`、`type` 或 `entity`。人要的是 ER 图时，按 modeling 选图，不要把本技能套上去。
- 手改项目 JSON。
- 新建类图后多次调用 `layout_diagram`。
- 把形状样品里的 `Order`、`id`、`place` 写进项目。

## 红线

| 借口 | 现实 |
| --- | --- |
| 属性该放在单独字段里 | 节点没有这个字段。不写进 `name`，画布上看不见。 |
| 先 `set_label` 成类型名，属性记在回复里 | `set_label` 写的就是显示名。类型名会盖掉类盒。 |
| 属性和操作写在边标签上更像 UML | 边标签只放关系。关联才是边。 |
| 两个类差不多，补一个父类 | 正文没点名的类不画。 |
| 示例里的 Order 可以占位 | 名字只能来自这一次正文或人的原话。 |
| 手改 JSON 更快 | 手改会丢 id，也会绕过校验。 |
| 再建一张类图更全 | 正文没有第二张类图的需要，就只改已有的那张。 |
| 布局两次更整齐 | 新建后一次。人拖过的坐标不要再排。 |
