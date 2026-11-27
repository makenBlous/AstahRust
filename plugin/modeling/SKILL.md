---
name: modeling
description: 当人给出与本工具无关的 Word 需求（.docx），要求建成可在画布打开的建模项目，或要求对已有项目改名、添加、删除、重接连线时使用。也用于必须通过 astahrust mcp 读写项目、且不能手改 JSON 的场景。
---

# 从需求建模

先抽出 `.docx` 正文，再按**这一次**的正文选图、起名、连线。项目只通过 MCP 写入。布局完成后把项目路径交给人，由人在画布打开。

测试用的 Word 与本工具无关。正文里出现什么就建什么，禁止预设主题，禁止套用任何示例、夹具或上一份文档里的词。

## 何时使用

- 人给出 `.docx`，要求建成可打开的图。
- 人要求对已有项目改名、加元素、删除或重接连线。
- 宿主没有这些工具时，需要自己启动 `astahrust mcp`。

人不给文件、只要求「把 15 种图都画出来」时，不要建图。先要 `.docx` 路径。

## 红线

| 借口 | 现实 |
| --- | --- |
| 我知道测试文档讲什么 | 测试 Word 与本工具无关。没拿到 `extract_docx` 的 `text` 之前，主题未知。 |
| 示例里的角色可以直接用 | 节点名、边标签、项目名只能来自本次正文或人的原话。 |
| 15 种图都建更完整 | 只建正文需要的图。 |
| 手改 JSON 更快 | 画布和 MCP 读同一份文件。手改会丢 id，也会绕过校验。 |
| 建完再抽文本核对 | 必须先抽文本。后抽不能补救已经写死的名字。 |
| 人拖过之后再布局一次更整齐 | 除非人明确要求整理布局，否则不要再调用 `layout_diagram`。 |

以上任何一条出现，停下来，改走 MCP，不要补写文件。

## 怎么调用

宿主已经注册同名工具时，直接调用，参数名不要改。不要再启动第二个进程。

否则启动 `astahrust mcp`（Windows 上是 `astahrust.exe mcp`）。协议是 stdio：一行一个 JSON-RPC 2.0 对象，一行一个响应，UTF-8，以换行结束。不要用 `Content-Length` 帧，不要往 stdout 写日志。

1. 发送 `initialize`，读一行响应。
2. 发送无 `id` 的 `notifications/initialized`。这条没有响应。
3. 每次 `tools/call` 写一行，读完一行再发下一次。

`error` 表示失败。成功时，结果可能在 `result` 顶层，也可能在 `result.content[].text` 的 JSON 字符串里。从中取出 `text`、`path`、`diagram_id`、`node_id`、`edge_id`。后续调用只用这些 id，不用显示名当 id。

修改类工具会自己读盘、修改、保存。没有单独的 save 工具。MCP 不打开画布。

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"modeling","version":"0.1.0"}}}
```

```json
{"jsonrpc":"2.0","method":"notifications/initialized"}
```

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"extract_docx","arguments":{"path":"<人给出的.docx绝对路径>"}}}
```

## 工具

路径一律用绝对路径。

| 工具 | 参数 | 取回 |
| --- | --- | --- |
| `extract_docx` | `path` | `text` |
| `create_project` | `path`, `name` | 项目 JSON，含 `path` |
| `open_project` | `path` | 项目 JSON |
| `add_diagram` | `path`, `kind`, `name` | `diagram_id` |
| `add_node` | `path`, `diagram_id`, `name`, `semantic`, `x`, `y` | `node_id` |
| `add_edge` | `path`, `diagram_id`, `source`, `target`, `label` | `edge_id` |
| `set_label` | `path`, `diagram_id`, `element_id`, `kind`, `label` | 成功或错误 |
| `delete_element` | `path`, `diagram_id`, `element_id`, `kind` | 成功或错误 |
| `layout_diagram` | `path`, `diagram_id` | 成功或错误 |

`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。这不是图种。

`add_edge` 的 `source` / `target` 必须是该图上已有的 `node_id`。未知图种会失败，且文件保持不变。

## 先打开对应技能

总控只负责抽文本、选哪一篇技能、以及禁止手改 JSON。具体画法以那一篇为准。宿主能加载同目录其它技能时，读完正文后打开匹配的一篇，再调用 MCP。

| 正文或人的要求 | 技能 |
| --- | --- |
| 干系人、目标、功能需求、质量需求、术语 | `requirements-engineering` |
| 参与者与用例、include、extend | `use-case-modeling` |
| 需求追溯到用例或构件 | `requirement-tracing` |
| 架构、构件依赖、部署、内部结构 | `architecture-design` 或 `component-deployment-design` |
| 消息的先后顺序 | `sequence-diagram-design` |
| 过程步骤与分支 | `activity-diagram-design` |
| 状态与转移 | `state-machine-design` |
| 类、属性、操作、继承 | `class-diagram-design` |
| 单一职责、开闭、里氏替换、接口隔离、依赖倒置、迪米特 | `design-principles` |
| 23 种设计模式、GoF | `design-patterns` |
| 实体、联系、基数 | `er-diagram-design` |
| 加工、数据存储、数据流 | `data-flow-design` |
| 逻辑表、主键、外键 | `database-design` |
| 1NF、2NF、3NF、BCNF、范式 | `database-normalization` |
| 通信图、时间约束、矩阵、思维导图 | `supplementary-diagrams` |

匹配到一篇就按那一篇建图。一篇覆盖不了时，按上表依次打开，仍只建正文需要的图。

## 选图

调用 `extract_docx` 之后，只根据返回的 `text` 选择。不要建满 15 种，除非正文确实每种都需要。

| 正文里有什么 | `kind` |
| --- | --- |
| 人和系统，以及人要完成的事 | `use-case` |
| 被保存的名词、字段、记录 | `class` 或 `entity-relationship` |
| 被描述的过程；数据如何流动时用数据流图 | `activity` 或 `data-flow` |

正文还明确写了下列内容时才加对应图：

| 正文 | `kind` |
| --- | --- |
| 参与者之间有先后的消息 | `sequence` |
| 交互，但不强调时间顺序 | `communication` |
| 状态与转移 | `state-machine` |
| 软件构件 | `component` |
| 部署到哪些机器 | `deployment` |
| 构件或类的内部结构 | `composite-structure` |
| 需求条目及追溯 | `requirement` |
| 主题层级，而不是系统行为 | `mind-map` |
| 时间约束 | `timing` |
| 两组成分的交叉对照 | `matrix` |

图和节点的名字用正文里的词。正文是中文就用中文，不要改成工具自己的英文主题。

## 语义

`semantic` 只能取最接近的一个：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。不要自造。

| 正文里的东西 | `semantic` |
| --- | --- |
| 人、角色、外部系统 | `actor` |
| 参与者要达成的功能 | `use-case` |
| 带属性的类型 | `class` |
| 被存储的记录 | `entity` |
| 过程中的一步 | `process` |
| 数据存放处 | `datastore` |
| 软件构件 | `component` |
| 机器、运行节点 | `node` |
| 生命周期中的状态 | `state` |
| 一条需求陈述 | `requirement` |

## 新建项目

按这个顺序做，不要跳步。

1. `extract_docx`。失败就报告错误并停止。不要根据文件名猜测正文。
2. 用 `text` 决定图种、节点、边。没有人和系统，就不要建用例图；没有被保存的名词，就不要建类图或 ER 图；没有过程，就不要建活动图或数据流图。
3. 人指定了项目路径就用该路径，且必须以 `.json` 结尾。否则放在该 `.docx` 的同目录，文件名来自正文标题；没有标题就问人。`name` 同样来自正文，不要写成工具名。
4. 仅当该路径还不存在时调用 `create_project`。已有项目改用 `open_project`。`create_project` 会写成空项目，覆盖已有文件等于删图。
5. 对每张需要的图调用 `add_diagram`，记下 `diagram_id`。
6. `add_node` 的 `x`、`y` 先传 `0`。记下每个 `node_id`。
7. `add_edge`。关系词来自正文；正文没写关系词时 `label` 用空字符串。
8. 每张新建的图调用一次 `layout_diagram`。
9. 把项目绝对路径告诉人，并说明请在画布中打开这一份文件。列出图种和显示名。不要声称画布已经打开。

## 人要求修改

继续调用 MCP。本次会话没有 id 时，先 `open_project`，用返回 JSON 里的 `diagrams[].id`、`nodes[].id`、`edges[].id`。

- 改名：`set_label`。改节点时 `kind` 为 `node`，`label` 写入节点显示名。改边时 `kind` 为 `edge`。
- 添加：`add_node` 或 `add_edge`。
- 删除：`delete_element`。删除节点会连带删除以它为端点的边。
- 重接：没有修改 `source` / `target` 的工具。先 `delete_element` 删掉旧边，再 `add_edge`。不要手改 JSON。

人没要求整理布局时，不要调用 `layout_diagram`。人拖过的坐标必须留下。

工具返回错误时，把错误告诉人并停止。不要改 JSON 补救，也不要换一个自造的 `kind` 或 `semantic` 硬写进去。
