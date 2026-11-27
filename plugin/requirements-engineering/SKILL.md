---
name: requirements-engineering
description: Use when the human asks for 需求工程 from a .docx or from their own wording, including 干系人, 目标, 功能需求, 质量需求, 约束, or 术语表, and is not asking for 用例 or 需求追溯.
---

# 需求工程

## 概述

从本次正文分出干系人、目标、功能需求、质量需求、约束和术语。图上只放需求陈述。术语表写进人读的报告，不新建工具。

传输、参数名、id 取法只在 `plugin/modeling/SKILL.md`。本技能不另造工具。节点名只取 `extract_docx` 返回的 `text`，或人的原话。没拿到文本之前不建节点。不要手改项目 JSON。

`kind` 这一次只用 `requirement`。允许的图种仅：`class`、`use-case`、`sequence`、`communication`、`activity`、`state-machine`、`component`、`deployment`、`composite-structure`、`requirement`、`mind-map`、`data-flow`、`entity-relationship`、`timing`、`matrix`。`semantic` 仅：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。需求陈述只用 `requirement`。

## 步骤

人给了 `.docx` 就先 `extract_docx`。失败则报告并停止，不按文件名猜主题。人没给文件、只用原话陈述时，用那些原话，跳过 `extract_docx`。两者都没有则停下问人。

路径用绝对路径，且以 `.json` 结尾。人指定了路径就用该路径；否则与 `.docx` 同目录，文件名来自正文标题。没有标题就问人。`name` 来自正文，不用技能名。

1. 路径不存在才 `create_project`。已存在则 `open_project`。`create_project` 会写成空项目。
2. 项目里还没有需求图时 `add_diagram`，`kind` 为 `requirement`。已有一张则用它的 `diagram_id`，不要再加一张。
3. 每条需求陈述 `add_node` 一次。`semantic` 为 `requirement`。`x`、`y` 传 `0`。记下 `node_id`。
4. 仅当正文写明甲依赖于乙，或甲约束乙时，`add_edge`。`source`、`target` 用本图的 `node_id`。`label` 用正文里的关系词，不翻译。
5. 本步是本次 `add_diagram` 新建的图时，`layout_diagram` 一次。`diagram_id` 来自已有项目时不调用，除非人要求整理布局。

之后人要求改名用 `set_label`，添加用 `add_node` 或 `add_edge`，删除用 `delete_element`。这两个工具的 `kind` 只能是 `node` 或 `edge`。不要再 `layout_diagram`，除非人要求整理布局。

报告按这个顺序交给人，缺的段写「正文没有」：项目绝对路径；图名与 `diagram_id`；干系人；目标；功能需求；质量需求；约束；术语表；实际添加的边（`label` 与两端 `node_id`）。功能、质量、约束三段写节点显示名和 `node_id`。术语表每行是「术语：正文中的定义」。不要声称画布已打开。

## 对照

| 正文里有什么 | 写入 | 取值 |
| --- | --- | --- |
| 干系人 | 只写进报告 | 不建节点 |
| 目标，且该句不是需求陈述 | 只写进报告 | 不建节点 |
| 功能需求：系统要做的事 | 节点 | `semantic` `requirement` |
| 质量需求：性能、可靠、安全、可用等质量 | 节点 | `semantic` `requirement` |
| 约束：技术、法规、时间、资源等限制 | 节点 | `semantic` `requirement` |
| 目标句本身就是需求陈述 | 节点，并在报告的目标段重复原句 | `semantic` `requirement` |
| 术语及其定义 | 报告中的术语表 | 不建节点，不新工具 |
| 写明依赖于、前提是、depends on | 边 | `label` 为正文关系词 |
| 写明约束、constrains | 边 | `label` 为正文关系词 |
| 没写依赖或约束 | 不加边 | — |

分不清功能、质量还是约束时，仍把该句建成一个 `requirement` 节点，报告里注明正文未分类。不要自造 `semantic`。

## 常见错误

- 给节点名加上正文没有的「功能」「质量」前缀。
- 把干系人、术语或目标层级建成 `actor`、`mind-map` 或其他图。
- 正文没写关系却把节点连成网，或把 `label` 写成工具自选的英文。
- 用显示名当 `source` 或 `target`。
- 人拖过节点后再 `layout_diagram`。
- 手改 JSON，或在 `extract_docx` 失败后继续 `add_node`。

## 借口

| 借口 | 改为 |
| --- | --- |
| 质量需求正文没有，按常见非功能项补几条 | 该段写「正文没有」，不 `add_node` |
| 干系人应该出现在图上 | 干系人只留在报告里 |
| 术语表该另建一张图或一个工具 | 术语表只写在报告里 |
| 节点不连边，图不完整 | 正文写了依赖或约束才 `add_edge` |
| 这类文档我知道主题 | 名字只用本次 `text` 或人的原话 |
| 手改 JSON 改标签更快 | 用 `set_label` |
| 人拖完再布局一次更整齐 | 已有图不再 `layout_diagram`，除非人要求整理布局 |
