---
name: state-machine-design
description: "Use when the human asks for a 状态机, or for lifecycle states and transitions, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 活动图, 组件图, or 部署图."
---

# 状态机

先抽出这一次的正文，再把正文点名的状态和转移画成状态机图。节点的 `semantic` 用 `state`。转移名用正文原词。只有正文点名了起始状态时，才有一个初始节点。stdio 协议见 `plugin/modeling/SKILL.md`。

## 何时使用

- 人要求画状态机，或要求改已有状态机上的状态、转移、名字。
- 正文在讲生命周期中的状态，以及状态之间如何转移。

人要的是架构设计、时序图、活动图、组件图或部署图时，不要用本技能建图。正文讲的是步骤和分支、不是状态时，不要把活动硬画成状态机。不要一次建满 15 种图。

## 工具与词汇

宿主已经注册同名工具时，直接调用，参数名不要改。否则按 `plugin/modeling/SKILL.md` 启动 stdio。不要另造传输格式，不要往 stdout 写日志。

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。没有单独的保存工具，也没有标记初始状态的工具。

`add_diagram` 的 `kind` 只能是：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。本技能的图种是 `state-machine`。

`semantic` 只能是：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。本技能的节点用 `state`。不要自造 `initial`、`final`、`transition`。

`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。这不是图种。

`add_edge` 的 `source` / `target` 必须是该图上已有的 `node_id`。失败就告诉人并停止。不要改 JSON 补救。

## 步骤

1. `extract_docx`，参数 `path` 为人给出的 `.docx` 绝对路径。失败就停止。不要按文件名猜测正文。
2. 从 `text` 列出状态和转移。名字只能来自这次的 `text` 或人的原话。文件名、目录名、上一份文档和训练记忆都不是名字来源。
3. 正文没点名起始状态，就不要指定初始节点，也不要加一个叫「初始」的节点。正文点名了起始状态，那个状态就是唯一的初始节点，名字用正文原词。不要再加第二个初始节点，也不要加一个黑点或「开始」。正文点了两个起始状态时，问人保留哪一个，不要两个都当成初始。
4. 正文没点名终止状态，就不要加「结束」或「终态」。转移方向或转移名不清楚时，问人，不要按生命周期常识补。
5. 人指定了项目路径就用该路径，且必须以 `.json` 结尾。否则放在该 `.docx` 的同目录。文件名和 `name` 来自正文标题或人的原话；没有就问人。路径已存在时只用 `open_project`。`create_project` 会写成空项目，覆盖等于删图。
6. `add_diagram`，`kind` 为 `state-machine`。图名用正文或人的原词。记下 `diagram_id`。
7. 每个正文点名的状态 `add_node`，`semantic` 为 `state`，`x` 和 `y` 传 `0`。记下 `node_id`。初始节点只是其中被正文点名为起始的那一个，不是额外节点。
8. 每条正文表明的转移 `add_edge`。`source` 是转出状态，`target` 是转入状态。`label` 用正文里的转移原词。正文表明有转移但没写名字时，`label` 用空字符串，不要补「开始」「完成」「触发」。
9. 节点和边都添加完之后，调用一次 `layout_diagram`。
10. 把项目绝对路径告诉人，并说明请在画布中打开这一份文件。列出图种和显示名。不要声称画布已经打开。若正文没点名起始状态，要一并说明本图没有初始节点。

人要求修改时，继续调用 MCP。本次会话没有 id 时，先 `open_project`。改名用 `set_label`。加状态或转移用 `add_node` 或 `add_edge`。删除用 `delete_element`。重接时先删边再 `add_edge`。人没要求整理布局时，不要调用 `layout_diagram`。人拖过的坐标必须留下。

## 映射表

| 正文里有什么 | `kind` | `semantic` | 边 `label` |
| --- | --- | --- | --- |
| 生命周期中的状态 | `state-machine` | `state` | 不单独成边 |
| 点名的起始状态 | 同一个状态节点，全图只此一个初始 | `state`，名字用正文原词 | 不另加「初始」节点 |
| 正文表明的转移 | 一条边 | 两端都是 `state` | 转移名用正文原词；没写名则空字符串 |
| 没点名起始状态 | 不加初始节点 | 不要自造 | 不要为了有初始而加边 |

## 常见错误

- 每张状态机都加「初始」「开始」或黑点，尽管正文没点名起始状态。
- 加了两个初始节点：一个自造的「初始」，加上正文里的起始状态。
- 转移名写成 start、finish、trigger，或补上正文没有的事件。
- 节点用 `process` 或自造的 `initial`，而不是 `state`。
- 把步骤流程画成 `activity`，或把时间约束画成 `timing`，来代替状态机。
- 方向不清仍连转移。
- 手改 JSON，指望写出工具没有的初始标记。
- 人拖过之后又 `layout_diagram`。

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 状态机必须有初始节点 | 只有正文点名了起始状态，才有一个初始节点。工具也没有初始标记可写。 |
| 再加一个「初始」更标准 | 那个词不在正文里。起始状态本身就是唯一的初始节点。 |
| 两个都能当起点 | 初始节点只能有一个。正文点了两个起始状态就问人。 |
| 转移名可以按动词补 | 转移名只用正文原词。没写就用空字符串，不要编。 |
| 终态总是有的 | 正文没点名终止状态，就不要加「结束」。 |
| 这里画成活动图更顺 | 人要状态机时，图种是 `state-machine`，节点是 `state`。 |
| 手改 JSON 能标初始 | 不要手改 JSON。没有的字段不要补。 |
| 再布局一次更整齐 | 除非人明确说整理布局，否则不要再调用 `layout_diagram`。 |
