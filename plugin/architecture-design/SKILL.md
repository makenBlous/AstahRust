---
name: architecture-design
description: "Use when the human asks for 架构设计 from a .docx or an existing project, or asks to rename, add, or rewire that architecture. This is not the request for a standalone 时序图, 活动图, 状态机, 组件图, or 部署图."
---

# 架构设计

先抽出这一次的正文，再只建架构所需要的图。节点名和边所连接的对象只能来自 `extract_docx` 返回的 `text`，或人在对话里说出的原词。stdio 协议不在这里重写，见 `plugin/modeling/SKILL.md`。

## 何时使用

- 人要求做架构设计，或要求改已有架构图上的名字、节点、连线。
- 正文在讲软件构件，以及构件之间的依赖。
- 正文点名了机器或环境时，才加部署图。
- 正文描述了某一个构件的内部部件时，才加组合结构图。

人只要求时序图、活动图、状态机、组件图或部署图，而没有要求架构设计时，不要用本技能建图。组件图加部署图用 `component-deployment-design`。不要一次建满 15 种图。

## 工具与词汇

宿主已经注册同名工具时，直接调用，参数名不要改。否则按 `plugin/modeling/SKILL.md` 启动 stdio。不要另造传输格式，不要往 stdout 写日志。

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。没有单独的保存工具。不要发明导出、打开画布或改坐标的工具。

`add_diagram` 的 `kind` 只能是：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。本技能只用 `component`、`deployment`、`composite-structure`。没有 `architecture` 这一种。

`semantic` 只能是：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。不要自造。

`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。这不是图种。

`add_edge` 的 `source` / `target` 必须是该图上已有的 `node_id`。未知图种会失败，且文件保持不变。失败就告诉人并停止。不要改 JSON 补救，也不要换一个自造的 `kind` 或 `semantic` 再试。

## 步骤

1. `extract_docx`，参数 `path` 为人给出的 `.docx` 绝对路径。失败就停止。不要按文件名猜测正文。
2. 只根据返回的 `text` 列出构件。没有构件就不要建图，先问人。文件名、目录名、上一份文档和训练记忆都不是名字来源。
3. 人指定了项目路径就用该路径，且必须以 `.json` 结尾。否则放在该 `.docx` 的同目录。文件名和 `name` 来自正文标题或人的原话；没有就问人。路径已存在时只用 `open_project`。`create_project` 会写成空项目，覆盖等于删图。
4. `add_diagram`，`kind` 为 `component`。图名用正文或人的原词。记下 `diagram_id`。
5. 每个构件 `add_node`，`semantic` 为 `component`，`x` 和 `y` 传 `0`。记下 `node_id`。
6. 正文表明构件之间有依赖时，`add_edge`，`label` 为 `依赖`。方向以正文为准：谁依赖谁不清楚就问人，不要猜。正文没写的依赖不要连。
7. 正文点名了机器或环境（含服务器、主机，以及被称作环境的运行位置）时，再 `add_diagram`，`kind` 为 `deployment`。机器和环境的 `semantic` 为 `node`。被部署的构件若要出现在这张图上，`semantic` 仍为 `component`。`label` 为 `部署`：被部署的一端指向运行位置。没点名机器或环境，就不要建部署图，也不要发明机器名。
8. 只有正文描述了某一个构件的内部部件时，才为该构件 `add_diagram`，`kind` 为 `composite-structure`。部件用正文原名，`semantic` 为 `component`。部件之间的边仍然只写 `依赖` 或 `部署`，且必须是正文表明的关系。不要为每个构件都建一张组合结构图。
9. 每张新建的图，在节点和边都添加完之后，调用一次 `layout_diagram`。不要每加一个元素就布局。
10. 把项目绝对路径告诉人，并说明请在画布中打开这一份文件。列出图种和显示名。不要声称画布已经打开。

人要求修改时，继续调用 MCP。本次会话没有 id 时，先 `open_project`，用返回 JSON 里的 id。改名用 `set_label`。加元素用 `add_node` 或 `add_edge`。删除用 `delete_element`。没有修改端点的工具：先删边再 `add_edge`。人没要求整理布局时，不要调用 `layout_diagram`。人拖过的坐标必须留下。

## 映射表

| 正文里有什么 | `kind` | `semantic` | 边 `label` |
| --- | --- | --- | --- |
| 软件构件 | `component` | `component` | 有依赖才写 `依赖` |
| 点名的机器或环境 | `deployment` | `node` | 部署关系写 `部署` |
| 部署图上的被部署构件 | `deployment` | `component` | `部署` |
| 某一个构件的内部部件 | `composite-structure` | `component` | 只写 `依赖` 或 `部署` |

边的 `label` 只使用 `依赖` 或 `部署`。不要写成 depend、deploy、调用、包含。正文没有对应关系时，不要为了填表而加边。

## 常见错误

- 还没调用 `extract_docx` 就起名，或用文件名里的词当节点名。
- 自造图种 `architecture`，或自造 `semantic`。
- 正文没点名机器或环境，仍建部署图，并补上「服务器」「生产环境」。
- 每个构件都建组合结构图，尽管正文没写内部部件。
- 把类、用例或状态放到组件图或部署图上。
- 边标签用英文，或使用 `依赖` / `部署` 以外的词。
- 方向不清楚仍连线。
- 手改项目 JSON。
- 建图过程中多次 `layout_diagram`，或人拖过之后又布局。
- 声称画布已经打开。MCP 不打开画布。

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 架构图当然要有部署 | 正文没点名机器或环境，就不要建 `deployment`。 |
| 组合结构更完整 | 只有正文描述了某一个构件的内部部件，才用 `composite-structure`。 |
| 依赖关系按常识都有 | 正文没表明的依赖不要连。方向不清就问人。 |
| 类也是架构的一部分 | 本技能不在这些图上放 `class`。 |
| 手改 JSON 更快 | 画布和 MCP 读同一份文件。手改会丢 id，也会绕过校验。 |
| 再布局一次更整齐 | 除非人明确说整理布局，否则不要再调用 `layout_diagram`。 |
| 15 种图都建更完整 | 本技能只建上面三种里正文需要的那些。 |
| 示例里的构件可以直接用 | 名字只能来自本次 `text` 或人的原话。 |
