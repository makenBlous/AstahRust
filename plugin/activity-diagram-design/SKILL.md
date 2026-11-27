---
name: activity-diagram-design
description: "Use when the human asks for an 活动图, or for process steps and branches, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 状态机, 组件图, or 部署图."
---

# 活动图

先抽出这一次的正文，再把正文里的步骤画成活动图。节点的 `semantic` 用 `process`。边只表示 `顺序` 或 `分支`。判定用词必须来自正文或人的原话。stdio 协议见 `plugin/modeling/SKILL.md`。

## 何时使用

- 人要求画活动图，或要求改已有活动图上的步骤、分支、名字。
- 正文在讲有先后的过程，而不是在讲状态生命周期或消息顺序。

人要的是架构设计、时序图、状态机、组件图或部署图时，不要用本技能建图。正文只在讲数据存放、没有步骤时，不要建活动图，也不要改建成 `data-flow`。不要一次建满 15 种图。

## 工具与词汇

宿主已经注册同名工具时，直接调用，参数名不要改。否则按 `plugin/modeling/SKILL.md` 启动 stdio。不要另造传输格式，不要往 stdout 写日志。

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。没有单独的保存工具。

`add_diagram` 的 `kind` 只能是：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。本技能的图种是 `activity`。

`semantic` 只能是：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。本技能的节点用 `process`。不要自造 `decision`、`start`、`end`。

`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。这不是图种。

`add_edge` 的 `source` / `target` 必须是该图上已有的 `node_id`。失败就告诉人并停止。不要改 JSON 补救。

## 步骤

1. `extract_docx`，参数 `path` 为人给出的 `.docx` 绝对路径。失败就停止。不要按文件名猜测正文。
2. 从 `text` 列出步骤和分叉。名字只能来自这次的 `text` 或人的原话。文件名、目录名、上一份文档和训练记忆都不是名字来源。
3. 正文没写先后，就不要排步骤。分叉没有判定词，就不要写「是」「否」「成功」「失败」。两种情况都先问人。
4. 人指定了项目路径就用该路径，且必须以 `.json` 结尾。否则放在该 `.docx` 的同目录。文件名和 `name` 来自正文标题或人的原话；没有就问人。路径已存在时只用 `open_project`。`create_project` 会写成空项目，覆盖等于删图。
5. `add_diagram`，`kind` 为 `activity`。图名用正文或人的原词。记下 `diagram_id`。
6. 每个步骤 `add_node`，`semantic` 为 `process`，`x` 和 `y` 传 `0`。判定所在的节点，名字用正文里的判定原词。正文没点名开始或结束，就不要加「开始」「结束」节点。记下 `node_id`。
7. `add_edge`。无条件的下一步，`label` 为 `顺序`。分叉的边，`label` 为 `分支`。不要把判定词改写进边里，也不要换成 flow、yes、no。判定标签留在节点名上，且必须是正文原词。
8. 两条分支无法由正文里的节点名区分时，不要自造条件。问人，用人给出的原词命名节点，边仍然写 `分支`。
9. 节点和边都添加完之后，调用一次 `layout_diagram`。不要每加一步就布局。
10. 把项目绝对路径告诉人，并说明请在画布中打开这一份文件。列出图种和显示名。不要声称画布已经打开。

人要求修改时，继续调用 MCP。本次会话没有 id 时，先 `open_project`。改名用 `set_label`。加步骤或边用 `add_node` 或 `add_edge`。删除用 `delete_element`。重接时先删边再 `add_edge`。人没要求整理布局时，不要调用 `layout_diagram`。人拖过的坐标必须留下。

## 映射表

| 正文里有什么 | `kind` | `semantic` | 边 `label` |
| --- | --- | --- | --- |
| 过程中的一步 | `activity` | `process` | 无条件下一步写 `顺序` |
| 正文写了判定的步骤 | `activity` | `process`，节点名用判定原词 | 分叉写 `分支` |
| 正文没写判定词的分叉 | 先不要连 | `process` | 问人，不要写「是」或「否」 |
| 数据存放处，且没有步骤 | 不要建活动图 | 不要改用 `datastore` 硬画 | 问人 |

边的 `label` 只写 `顺序` 或 `分支`。工具只有一个 `label`，判定原词不能再写进同一条边。判定标签来自正文，写在发出分支的节点名上。

## 常见错误

- 还没抽出 `text` 就按常见流程补「提交」「审批」「结束」。
- 节点用了 `state`、`action` 或 `decision`，而不是 `process`。
- 边标签写成「是」「否」，但正文里没有这两个字。
- 正文没写开始或结束，仍加开始节点和结束节点。
- 把活动图建成 `state-machine` 或 `data-flow`。
- 先后不清仍按常识连 `顺序`。
- 手改 JSON。
- 人拖过之后又 `layout_diagram`。

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 活动图必须有开始和结束 | 正文没点名，就不要加。不要自造「开始」「结束」。 |
| 分支当然是是否 | 判定词必须来自正文或人的原话。没有就问。 |
| 边标签写成条件更清楚 | 边只写 `顺序` 或 `分支`。判定原词放在节点名上。 |
| 步骤顺序可以按业务补全 | 正文没写先后就问人，不要排一条常识流程。 |
| 这里其实是状态机 | 人要活动图时，图种是 `activity`，节点是 `process`。不要改图种。 |
| 手改 JSON 更快 | 手改会丢 id。继续用 MCP。 |
| 再布局一次更整齐 | 除非人明确说整理布局，否则不要再调用 `layout_diagram`。 |
| 示例流程可以直接套 | 名字只能来自本次 `text` 或人的原话。 |
