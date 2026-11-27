---
name: sequence-diagram-design
description: "Use when the human asks for a 时序图, or for participants and the order of their messages, from a .docx or an existing project. This is not a request for 架构设计, 活动图, 状态机, 组件图, or 部署图."
---

# 时序图

先抽出这一次的正文，再按正文已经表明的顺序画消息。节点是参与者。正文没表明的消息不要补。顺序不清楚就问人，不要猜一条序列。stdio 协议见 `plugin/modeling/SKILL.md`。

## 何时使用

- 人要求画时序图，或要求改已有时序图上的参与者、消息、名字。
- 正文写了参与者，以及他们之间有先后的消息。

人要的是架构设计、活动图、状态机、组件图或部署图时，不要用本技能建图。交互但不强调时间顺序时，不要改画 `communication` 来回避提问；人要的是时序图，顺序不清就问。不要一次建满 15 种图。

## 工具与词汇

宿主已经注册同名工具时，直接调用，参数名不要改。否则按 `plugin/modeling/SKILL.md` 启动 stdio。不要另造传输格式，不要往 stdout 写日志。

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。没有单独的保存工具，也没有 `add_message`。消息就是 `add_edge`。

`add_diagram` 的 `kind` 只能是：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。本技能的图种是 `sequence`。不要用 `timing` 代替时序图。

`semantic` 只能是：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。没有 `participant` 或 `lifeline`。

`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。这不是图种。

`add_edge` 的 `source` / `target` 必须是该图上已有的 `node_id`。调用顺序就是消息顺序。失败就告诉人并停止。不要改 JSON 补救。

## 步骤

1. `extract_docx`，参数 `path` 为人给出的 `.docx` 绝对路径。失败就停止。不要按文件名猜测正文。
2. 从 `text` 列出参与者和消息。名字只能来自这次的 `text` 或人的原话。文件名、目录名、上一份文档和训练记忆都不是名字来源。
3. 只画正文表明的消息，或正文已经能推出的消息。推不出的不要加，包括确认、日志、错误返回，除非正文写了这些。消息用正文里的词，不要另起一个名字。谁发给谁、或几条消息的先后确定不了时，先问人，不要猜一条序列。不要先按常识连上再改。
4. 人指定了项目路径就用该路径，且必须以 `.json` 结尾。否则放在该 `.docx` 的同目录。文件名和 `name` 来自正文标题或人的原话；没有就问人。路径已存在时只用 `open_project`。`create_project` 会写成空项目，覆盖等于删图。
5. `add_diagram`，`kind` 为 `sequence`。图名用正文或人的原词。记下 `diagram_id`。
6. 每个参与者 `add_node`，`x` 和 `y` 传 `0`。人、角色、外部系统用 `actor`。软件构件用 `component`。正文把它写成带属性的类型时用 `class`。不要自造 `semantic`。记下 `node_id`。
7. 按正文顺序逐条 `add_edge`。`source` 是发送方的 `node_id`，`target` 是接收方的 `node_id`。`label` 用正文里的消息原词，不要改写成英文或技能自己的「请求」「响应」。正文表明有这条消息但没给词时，问人，不要留一个空标签充数，也不要编一个名字。
8. 节点和按顺序添加的边都完成之后，调用一次 `layout_diagram`。不要每加一条消息就布局。
9. 把项目绝对路径告诉人，并说明请在画布中打开这一份文件。列出图种和显示名。不要声称画布已经打开。

人要求修改时，继续调用 MCP。本次会话没有 id 时，先 `open_project`。改名用 `set_label`。加参与者或消息用 `add_node` 或 `add_edge`。删消息用 `delete_element`。要调整消息顺序时，没有重排工具：按正文顺序删掉需重排的边，再按新顺序 `add_edge`。不要手改 JSON。人没要求整理布局时，不要调用 `layout_diagram`。

## 映射表

| 正文里有什么 | 画成 | `semantic` 或 `label` |
| --- | --- | --- |
| 人、角色、外部系统 | 参与者节点 | `actor` |
| 软件构件 | 参与者节点 | `component` |
| 被写成带属性的类型 | 参与者节点 | `class` |
| 一条已表明先后的消息 | 一条边，调用顺序即消息顺序 | `label` 为正文原词 |
| 顺序或收发方不清楚 | 不连线 | 问人，不要猜 |

## 常见错误

- 还没抽出 `text` 就按文件名或常见业务补参与者。
- 自造 `semantic`：`participant`、`lifeline`、`message`。
- 正文只写了参与者，却补上登录、确认、异常等消息。
- 正文写了消息，但先后不清，仍按「先请求再响应」排好。
- 用 `communication` 或 `timing` 代替 `sequence`。
- `label` 写成 request、response，或改写正文用词。
- 边的调用顺序和正文顺序不一致，指望布局去排序。布局不决定消息顺序。
- 手改 JSON，或人拖过之后又 `layout_diagram`。

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 有请求就一定有响应 | 正文没表明、也推不出的消息不要加。 |
| 顺序可以按常识排 | 顺序不清就问人。猜出来的序列不是时序图。 |
| 先连上再问也一样 | 边的调用顺序就是消息顺序。猜错再删，仍然是先猜了。 |
| 通信图不需要顺序 | 人要的是时序图。不要改图种来跳过提问。 |
| 空标签可以以后再填 | 没给消息词就问人。不要编「请求」「响应」。 |
| 手改 JSON 能调整顺序 | 没有重排工具。删边再按顺序 `add_edge`。不要手改 JSON。 |
| 再布局一次消息会按时间排好 | `layout_diagram` 只写坐标。人没说整理布局就不要再调用。 |
| 示例里的角色可以直接用 | 名字只能来自本次 `text` 或人的原话。 |
