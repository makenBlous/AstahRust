---
name: data-flow-design
description: Use when the human asks for a 数据流图 or DFD, or the requirement describes data moving among external people or systems, transforms, and stores. Also when those data-flow nodes or flow edges must be added, renamed, or removed. Not for control flow or an activity diagram.
---

# 数据流图

数据流图只画数据在外部、加工和存储之间怎么移动。`kind` 只能是 `data-flow`。这里不画控制流，也不把活动图拿来代替。

调用方式、路径和禁止手改 JSON，遵循 `modeling`（`plugin/modeling/SKILL.md`）。

## 工具与词汇

只用这些工具：`extract_docx`、`create_project`、`open_project`、`add_diagram`、`add_node`、`add_edge`、`set_label`、`delete_element`、`layout_diagram`。没有保存工具。宿主已注册同名工具就直接调用，参数名不要改。否则按 `plugin/modeling/SKILL.md` 启动 stdio。

`add_diagram` 的 `kind` 只能是：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。本技能只用 `data-flow`。不要改成 `activity` 或 `class`。

`semantic` 只能是：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。本图只用 `actor`（外部的人或系统）、`process`（加工）、`datastore`（正文点名的存储）。`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。

## 何时使用

- 人要数据流图或 DFD，或要改已有数据流图上的节点与数据流。
- 正文在讲数据从哪里来、经过什么加工、落到哪里。

正文只有步骤先后、审批通过或驳回，没有被传递的数据名词：说明这不是数据流图并停止。不要改用 `activity` 硬画。

## 步骤

1. 人给了 `.docx` 就先 `extract_docx`。失败就报告并停止。不要按文件名猜主题。
2. 外部、加工、存储和数据流的名字只从返回的 `text` 或人的原话里取。
3. 已有 `.json` 用 `open_project`。路径不存在才 `create_project`。已有文件禁止 `create_project`。路径规则同 `modeling`：人指定的 `.json`，否则与 `.docx` 同目录且文件名来自正文标题；没有标题就问人。
4. `add_diagram`：`kind` 为 `data-flow`。图名用正文或人的原话。
5. `add_node` 的 `x`、`y` 传 `0`。`semantic` 按下表，不要自造。记下 `node_id`。
6. 每条数据流一次 `add_edge`。`source` 是正文里的产出方，`target` 是接收方，两端都必须是本图已有的 `node_id`。正文没写方向时仍然只连正文点名的两端，并告诉人方向未知。
7. 这张新建的图调用一次 `layout_diagram`。之后的修改不要再布局，除非人明确要求整理布局。
8. 告诉人项目绝对路径、图种和显示名，请人在画布打开。不要声称画布已经打开。

修改继续用 MCP：`set_label` 改名，`delete_element` 删除，重接则先删边再 `add_edge`。`set_label` 和 `delete_element` 的 `kind` 只能是 `node` 或 `edge`。

## 节点与边

| 正文里的东西 | `semantic` | 不使用 |
| --- | --- | --- |
| 外部的人或外部系统 | `actor` | `entity`、`class` |
| 对数据的加工 | `process` | 活动图步骤、控制动作 |
| 正文点名的数据存放处 | `datastore` | 正文没写的库、文件、账 |
| 被传递的数据 | 边的 `label` | 不要做成节点，除非正文把它写成加工或存储 |

边的 `label` 是数据名词，用正文里的说法，例如正文写的那份数据的名称。不要把动词、审批结果或「然后」写进标签。一条边只标正文里同一次传递的数据名；正文分开传递的，分成多条边。

没有被正文提到的存储，一个都不要建。加工只建正文写出的变换，不要把每个动词都做成 `process`。

## 常见错误

| 错误 | 纠正 |
| --- | --- |
| `kind` 用 `activity`，或按步骤先后连线 | 停止。控制流不是本技能要建的图 |
| 边标签用「提交」「审批」「通过」 | 改成正文里的数据名词。没有数据名词就不要这条边 |
| 补一个「数据库」或「文件」节点 | 删掉。存储必须是正文点名的 |
| 外部系统用 `entity` 或 `process` | 外部的人或系统用 `actor` |
| 加工用 `datastore`，存储用 `process` | 按上表改 `semantic`。已建错就 `delete_element` 后重加，不要手改 JSON |
| 用类图或 ER 表示数据流动 | `data-flow` 才是数据流图 |

## 合理化表

| 借口 | 现实 |
| --- | --- |
| 活动图更能表现先后 | 人要的是数据流。先后控制不是数据名词。 |
| 边只写动词也看得懂 | 边是被传递的数据，不是动作。 |
| 系统总会有地方存数据 | 正文没写存储就不建 `datastore`。 |
| 外部实体的 semantic 用 `entity` 更准确 | 本图外部使用 `actor`。`entity` 留给 ER。 |
| 多建几个加工更完整 | 只建正文写出的变换。 |
| 手改 JSON 改标签更快 | 用 `set_label`。手改会丢 id。 |
| 布局两次更整齐 | 新建图只 `layout_diagram` 一次。人拖过之后不要再调用。 |

## 红线

- 未从本次 `text` 或人的原话取名就开始建节点或边。
- 图种不是 `data-flow`，或用活动图、类图、ER 代替。
- 出现正文没有的 `datastore`，或边标签不是数据名词。
- `semantic` 不是 `actor`、`process`、`datastore` 三者之一。
- 手改 JSON，或对新建图第二次布局。

工具返回错误时，把错误告诉人并停止。不要换自造的 `kind` 或 `semantic` 再写一遍。
