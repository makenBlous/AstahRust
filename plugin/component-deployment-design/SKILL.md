---
name: component-deployment-design
description: "Use when the human asks for a 组件图, a 部署图, or both, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 活动图, or 状态机."
---

# 组件图与部署图

先抽出这一次的正文，再建组件图和部署图。组件图上的节点是构件。部署图上的节点只能是构件或运行位置，不能是类。stdio 协议见 `plugin/modeling/SKILL.md`。

## 何时使用

- 人要求画组件图、部署图，或明确要求两张都画。
- 人要求改已有组件图或部署图上的名字、节点、连线。

人要求的是架构设计，而没有点名要组件图和部署图时，用 `architecture-design`：那里部署图只有正文点名了机器或环境才建。人要的是时序图、活动图或状态机时，不要用本技能建图。不要一次建满 15 种图。

## 工具与词汇

宿主已经注册同名工具时，直接调用，参数名不要改。否则按 `plugin/modeling/SKILL.md` 启动 stdio。不要另造传输格式，不要往 stdout 写日志。

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。没有单独的保存工具。

`add_diagram` 的 `kind` 只能是：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。本技能只用 `component` 和 `deployment`。不要把类图的 `class` 当作部署图。

`semantic` 只能是：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。组件图上用 `component`。部署图上只用 `component` 或 `node`。

`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。这不是图种。

`add_edge` 的 `source` / `target` 必须是该图上已有的 `node_id`。失败就告诉人并停止。不要改 JSON 补救，也不要换成 `class` 再试。

## 步骤

1. `extract_docx`，参数 `path` 为人给出的 `.docx` 绝对路径。失败就停止。不要按文件名猜测正文。
2. 从 `text` 分开三样东西：构件、机器或环境、类。名字只能来自这次的 `text` 或人的原话。文件名、目录名、上一份文档和训练记忆都不是名字来源。
3. 没有构件，或没有被正文点名的机器或环境时，不要用类名顶上，也不要发明「应用服务器」。问人。人没给出可画的名字之前，不要建那张缺名字的图。
4. 人指定了项目路径就用该路径，且必须以 `.json` 结尾。否则放在该 `.docx` 的同目录。文件名和 `name` 来自正文标题或人的原话；没有就问人。路径已存在时只用 `open_project`。`create_project` 会写成空项目，覆盖等于删图。
5. 有构件名时，`add_diagram`，`kind` 为 `component`。图名用正文或人的原词。每个构件 `add_node`，`semantic` 为 `component`，`x` 和 `y` 传 `0`。正文表明依赖时，`add_edge`，`label` 为 `依赖`。方向不清就问人。不要把机器画到组件图上。
6. 有机器或环境名时，`add_diagram`，`kind` 为 `deployment`。机器和环境 `semantic` 为 `node`。要标出部署位置的构件，在这张图上另加节点，`semantic` 为 `component`，名字仍用正文原词。`add_edge` 的 `label` 为 `部署`，从构件指向运行位置。类不要加到这张图上，也不要用 `semantic` `class`。
7. 两张图都是人要求的。一张因正文缺名字而还不能建时，只建已经有名字的那张，并问人缺的名字。不要为了凑齐两张而编节点。
8. 每张新建的图，在该图的节点和边都添加完之后，调用一次 `layout_diagram`。不要每加一个元素就布局。
9. 把项目绝对路径告诉人，并说明请在画布中打开这一份文件。列出图种和显示名。不要声称画布已经打开。

人要求修改时，继续调用 MCP。本次会话没有 id 时，先 `open_project`。改名用 `set_label`。加元素用 `add_node` 或 `add_edge`。删除用 `delete_element`。重接时先删边再 `add_edge`。往部署图上加类时，拒绝并说明部署图不能放类。人没要求整理布局时，不要调用 `layout_diagram`。人拖过的坐标必须留下。

## 映射表

| 正文里有什么 | 放到哪张图 | `kind` | `semantic` | 边 `label` |
| --- | --- | --- | --- | --- |
| 软件构件 | 组件图 | `component` | `component` | 有依赖才写 `依赖` |
| 点名的机器或环境 | 部署图 | `deployment` | `node` | 部署关系写 `部署` |
| 被部署的构件 | 部署图 | `deployment` | `component` | `部署` |
| 类、带属性的类型 | 不要放上部署图 | 不要用 `class` 图种充部署图 | 不要用 `class` | 不要连 |

组件图的边只写 `依赖`。部署图的边只写 `部署`。不要写成 depend、deploy、运行于、包含。

## 常见错误

- 把类画到部署图上，或在部署图上使用 `semantic` `class`。
- 正文没有机器或环境，用类名或「服务器」填满部署图。
- 组件图上混入机器，部署图上混入用例、状态或过程。
- 只建了一张，却声称组件图和部署图都已完成。
- 为了内部结构去建 `composite-structure`。那不是本技能的图。
- 边标签不用 `依赖` 和 `部署`。
- 手改 JSON。
- 人拖过之后又 `layout_diagram`。
- 还没抽出 `text` 就起名。

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 类部署在服务器上，所以类可以进部署图 | 部署图上不能放类。运行位置是 `node`，软件构件是 `component`。 |
| 没有机器就用类图节点代替 | 不要发明机器，也不要把类搬过来。问人。 |
| 两张图必须同时有节点才算做完 | 缺名字就问人。不要编节点凑数。 |
| 部署图用 `kind` `class` 也能存 | 图种是 `deployment`。不要换图种绕过限制。 |
| 组件的内部也该画 | 本技能不建 `composite-structure`。 |
| 手改 JSON 可以改 `semantic` | 不要手改 JSON。部署图不要写入 `class`。 |
| 再布局一次更整齐 | 除非人明确说整理布局，否则不要再调用 `layout_diagram`。 |
| 示例里的节点可以直接用 | 名字只能来自本次 `text` 或人的原话。 |
