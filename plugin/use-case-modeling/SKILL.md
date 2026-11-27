---
name: use-case-modeling
description: Use when the human asks for 用例 or a 用例图 from a .docx or from their own wording, including 参与者, 包含, and 扩展. Also when those actors and use cases would otherwise be drawn as a class diagram.
---

# 用例建模

## 概述

只建一张用例图：参与者，以及他们要完成的用例。包含和扩展只在正文写明时才连。不要建成类图。

传输、参数名、id 取法只在 `plugin/modeling/SKILL.md`。本技能不另造工具。节点名只取 `extract_docx` 返回的 `text`，或人的原话。没拿到文本之前不建节点。不要手改项目 JSON。

`kind` 这一次只用 `use-case`，且只一张。允许的图种仅：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。`semantic` 仅：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。本图只用 `actor` 或 `use-case`。

## 步骤

人给了 `.docx` 就先 `extract_docx`。失败则报告并停止，不按文件名猜主题。人只用原话陈述时，用那些原话，跳过 `extract_docx`。两者都没有则停下问人。

路径用绝对路径，且以 `.json` 结尾。人指定了路径就用该路径；否则与 `.docx` 同目录，文件名来自正文标题。没有标题就问人。图名同样来自正文或人的原话，不用技能名。

1. 路径不存在才 `create_project`。已存在则 `open_project`。`create_project` 会写成空项目。
2. 还没有用例图时 `add_diagram` 一次，`kind` 为 `use-case`。已有一张则用它的 `diagram_id`，不要再 `add_diagram`。
3. 每个参与者、每个用例各 `add_node` 一次。`x`、`y` 传 `0`。记下 `node_id`。
4. `add_edge`。`source`、`target` 只用本图的 `node_id`。
5. 本步是本次 `add_diagram` 新建的图时，`layout_diagram` 一次。`diagram_id` 来自已有项目时不调用，除非人要求整理布局。

正文没提包含或扩展，就不要加用例之间的这类边，继续做参与者与用例的边。正文提了包含或扩展，但没写明谁包含谁、谁扩展谁时，停下问人，不要猜方向。不要另建 `class` 或其他 `kind`。

之后改名用 `set_label`，添加用 `add_node` 或 `add_edge`，删除用 `delete_element`。这两个工具的 `kind` 只能是 `node` 或 `edge`。不要再 `layout_diagram`，除非人要求整理布局。

把项目绝对路径、图名、`diagram_id`、节点显示名和边交给人。不要声称画布已打开。

## 对照

| 正文里有什么 | 写入 | 取值 |
| --- | --- | --- |
| 人、角色，或被写成参与者的外部系统 | 节点 | `semantic` `actor` |
| 参与者要完成的一件事 | 节点 | `semantic` `use-case` |
| 正在建设的本系统 | 不建节点 | 本系统不是参与者 |
| 参与者做这件用例，正文没有关系词 | 边 | `label` 为空字符串 |
| 参与者做这件用例，正文有动词 | 边 | `label` 为该动词原词 |
| 写明 A 包含 B | 边 | `source` 为 A，`target` 为 B，`label` 为正文的包含词 |
| 写明 B 扩展 A | 边 | `source` 为 B，`target` 为 A，`label` 为正文的扩展词 |
| 没写包含或扩展 | 不加用例之间的边 | — |
| 被保存的名词、字段、类 | 不在本技能建图 | 不要 `kind` `class` |

## 常见错误

- 顺手再 `add_diagram` 一张类图、活动图或顺序图。
- 正文没写包含或扩展，仍画 `include` 或 `extend`。
- 把用例拆成步骤节点，或把本系统画成 `actor`。
- `semantic` 用了 `class` 或自造值。
- 用显示名当 `source` 或 `target`。
- 已有用例图仍再加一张，或人拖过之后再 `layout_diagram`。

## 借口

| 借口 | 改为 |
| --- | --- |
| 名词都在，补一张类图更完整 | 只保留这一张 `use-case` |
| 用例之间通常都有包含 | 正文写明包含或扩展才连 |
| 拆成步骤更好懂 | 节点只做正文里的参与者和用例 |
| 系统边界要有一个 actor | 本系统不建节点 |
| 包含箭头按习惯画就行 | 正文没写明方向就停下问人；正文根本没提包含或扩展就不加这条边 |
| 手改 JSON 补一条边更快 | 用 `add_edge`；重接则先 `delete_element` 再 `add_edge` |
| 人拖完再布局一次更整齐 | 已有图不再 `layout_diagram`，除非人要求整理布局 |
