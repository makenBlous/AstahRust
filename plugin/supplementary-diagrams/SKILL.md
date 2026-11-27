---
name: supplementary-diagrams
description: Use when the text needs a communication diagram, a timing diagram, a matrix, or a mind map, and the other modeling skills do not cover that kind. 当需要通信图、时间图、矩阵图或思维导图时使用。
---

# 通信图、时间图、矩阵图、思维导图

这四种图不替代用例、时序、活动、类、ER 或数据流。正文明确出现对应内容时才建。名字只来自 `extract_docx` 的 `text` 或人的原话。协议见 `plugin/modeling/SKILL.md`。

## 步骤

1. 已有正文则直接用。没有则 `extract_docx`。失败就停止。
2. 项目不存在才 `create_project`。已有项目用 `open_project`。
3. 只建下表命中的图。`add_node` 的 `x`、`y` 先传 `0`。
4. `add_edge`。然后对该图调用一次 `layout_diagram`。
5. 把项目路径告诉人。

## 映射

| 正文 | kind | semantic | 边标签 |
| --- | --- | --- | --- |
| 交互，但不强调时间顺序 | `communication` | `actor` 或 `class` | 正文里的消息名 |
| 时间约束、时长、截止 | `timing` | `state` | 约束原文，例如 `不超过 200 ms` |
| 两组成分的交叉对照 | `matrix` | 行与列用正文里的名词，semantic 取最接近的允许值 | 交叉格上的词；没有词则空字符串 |
| 主题层级，而不是系统行为 | `mind-map` | `requirement` | `包含` |

允许的 semantic 只有：`actor`、`use-case`、`class`、`entity`、`process`、`datastore`、`component`、`node`、`state`、`requirement`。

## 常见错误

- 把通信图画成带编号的时序图。时间顺序不清时用通信图，顺序清楚时改用 `sequence-diagram-design`。
- 矩阵没有两个轴。只有一列名单时不要建矩阵。
- 思维导图画上控制流。那是活动图。

## 借口与改法

| 借口 | 改法 |
| --- | --- |
| 四种都建更全 | 只建正文命中的那一种。 |
| 时间约束可以写进时序图注释 | 正文把时长或截止当作主题时，建 `timing`。 |
| 手改 JSON 补交叉格 | 用 `add_edge` 或 `set_label`。 |
