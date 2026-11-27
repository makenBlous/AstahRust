---
name: requirement-tracing
description: Use when the human asks for 需求追溯 or 需求跟踪 from requirements onto 用例 or 构件 already stored in a project. Also when a named target might be missing and must not be invented.
---

# 需求追溯

## 概述

把需求连到项目里已经存在的用例或构件。边的 `label` 固定为 `追溯`。目标不在项目里就说明并停止，人没要求添加之前不补造。

传输、参数名、id 取法只在 `plugin/modeling/SKILL.md`。本技能不另造工具。需求名只取 `extract_docx` 返回的 `text`，或人的原话。用例名和构件名只取 `open_project` 结果里已有的 `name`。不要手改项目 JSON。

`kind` 这一次只用 `requirement`。允许的图种仅：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。`semantic` 仅：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。

## 步骤

人给了 `.docx` 就先 `extract_docx`。失败则报告并停止。人用原话点名需求时，用那些原话，跳过 `extract_docx`。没有项目绝对路径则停下问人。不要 `create_project`。

1. `open_project`。从返回的 JSON 找已有图、节点的 `id` 和 `name`。
2. 列出人要求追溯的每对：需求陈述，以及目标用例或构件。目标的 `name` 必须已经出现在该 JSON 里，且对应节点的 `semantic` 是 `use-case` 或 `component`。
3. 有任一目标对不上：列出缺失的显示名，停止。不要 `add_diagram`，不要 `add_node`，不要用正文里的新主题顶上。人明确要求添加缺失元素时才停止本技能，不在这里补造。
4. 还没有需求图时 `add_diagram`，`kind` 为 `requirement`。已有一张则用它的 `diagram_id`。
5. 每条需求 `add_node`，`semantic` 为 `requirement`，名字用正文或人的原话。每个要连上的用例或构件在本图再 `add_node` 一次：`name` 与项目里已有元素相同，`semantic` 分别为 `use-case` 或 `component`。`x`、`y` 传 `0`。别的图上的 `node_id` 不能当作本图的端点。
6. `add_edge`：`source` 为本图需求节点的 `node_id`，`target` 为本图用例或构件节点的 `node_id`，`label` 为 `追溯`。正文或人没点明的配对不要连。不要把两条需求连成 `追溯`。
7. 本步是本次 `add_diagram` 新建的图时，`layout_diagram` 一次。`diagram_id` 来自已有项目时不调用，除非人要求整理布局。

同名元素多于一个且人没指出是哪一个时，停下问人，不挑一个。改已有追溯：删边用 `delete_element`（`kind` 为 `edge`），重接则再 `add_edge`。`set_label` 的 `kind` 只能是 `node` 或 `edge`。不要把 `追溯` 改成别的词。

把项目绝对路径、图的 `diagram_id`、两端显示名和 `node_id` 交给人。不要声称画布已打开。

## 对照

| 已有事实 | 写入 | 取值 |
| --- | --- | --- |
| 正文或人给出的需求陈述 | 本图节点 | `semantic` `requirement` |
| 项目里已有的用例 | 本图再放一个同名节点 | `semantic` `use-case`，`name` 照抄 |
| 项目里已有的构件 | 本图再放一个同名节点 | `semantic` `component`，`name` 照抄 |
| 人点明的需求到用例或构件 | 边 | `label` 为 `追溯`，需求为 `source` |
| 目标 `name` 不在 `open_project` 结果里 | 不写文件 | 报告缺失名并停止 |
| 两条需求之间 | 不加 `追溯` | — |
| 项目里没有需求图 | `add_diagram` | `kind` `requirement` |

## 常见错误

- 目标不在项目里仍 `add_node` 造一个用例或构件。
- `create_project` 覆盖已有文件。
- `label` 写成 `trace`、`dependency` 或正文里的别的动词。
- 把另一张图的 `node_id` 直接当作 `source` 或 `target`。
- 没点明的需求和用例全部互连。
- 人拖过的需求图上再 `layout_diagram`。
- 手改 JSON。

## 借口

| 借口 | 改为 |
| --- | --- |
| 没有这个用例就补上，否则追溯不完整 | 报出缺失名并停止；人没要求添加就不 `add_node` |
| 先建一个空项目再追溯 | 只 `open_project`，不 `create_project` |
| `trace` 比「追溯」更标准 | `label` 固定为 `追溯` |
| 别的图上已有 id，拿来当端点 | 在本图 `add_node`，用本图返回的 `node_id` |
| 正文里的构件名可以现起 | 目标 `name` 必须已经在 `open_project` 的结果里 |
| 同名有两个，选第一个即可 | 停下问人 |
| 人拖完再布局一次更整齐 | 已有图不再 `layout_diagram`，除非人要求整理布局 |
