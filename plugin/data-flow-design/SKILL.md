---
name: data-flow-design
description: Use when the human asks for a 数据流图 or DFD, or the requirement describes data moving among external people or systems, transforms, and stores. Also when those data-flow nodes or flow edges must be added, renamed, or removed. Not for control flow or an activity diagram.
---

# 数据流图（DFD 分层流与平衡校验）

数据流图（`kind: "data-flow"`）秉持 **Tom DeMarco & Edward Yourdon 结构化分析思想** 与 **Gane-Sarson 规范**，用于表达**静态结构化的数据变换管道**——即数据在外部实体、加工处理与数据存储之间的流动与归宿，常用于 **第 1 阶（`level: "L0"`）上下文图（Context Diagram）** 与 **第 2 阶（`level: "L1"`）子系统加工分解图**。

工具调用契约（10 个 V2 MCP 工具、16 种 `DiagramKind`）见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**；若正文描述的是时间顺序控制流、审批分支或并发调度，请使用 `plugin/activity-diagram-design/SKILL.md`。

## 强类型元素与数据流规范

1. **四类标准 `SemanticKind`**：
   - `external_entity`：系统外部的数据源点或终点（如人、组织或外部系统；也可用跨图复用的 `actor`，但禁止用 `class`/`table` 充当外部实体）；
   - `process`：对输入数据进行结构变换、过滤或计算的功能加工节点（建议附 `code` 如 `"P0"`、`"P1"`、`"P2"` 标明分层编号）；
   - `data_store`：静态持久化或暂存的数据存放处（如 `"D1 预约单存储"`、`"D2 排班缓存"`）；
   - `dfd_anchor`（可选）：跨分页或异步事件流转的端接锚点（如 `"A1"`）；
   - **全部绑定 `requirement_ids`**（防 `DES-ORPHAN-01`）。
2. **数据流边（`RelationKind::DataFlow`）—— 流动的数据名词包（Data in Motion）**：
   - `kind: "data-flow"`，`name` 与 `EdgePresentation.label` **必须填写流动的数据载体、报文或结构化名词短语**（如 `"预约请求参数"`、`"锁号写入记录"`、`"挂号结果凭证"`）；
   - **严禁在 DFD 边上绘制控制流分支或过程动作词**（如 `"审核通过"`、`"下一步"`、`"如果余额不足"`、`"调用 lock()"`）。DFD 只关心“什么数据从哪里流向哪里被加工”，不关心“何时执行”与“if-else 控制跳转”。

## 分层守恒与四大经典病态反模式

### 1. 父子图层数据守恒定律（Data Conservation / Level Balancing）

- **`L0` 上下文图（Context Diagram）**：将整个待建系统视作唯一或顶层核心加工（如 `P0`），明确与全部 `external_entity` 之间的净输入流与净输出流；
- **`L1` 分解图（Level-1 DFD）**：将顶层加工拆解为多个子加工（`P1`, `P2`...）并引入系统内部 `data_store`（`D1`, `D2`...）；
- **守恒铁律**：父层加工的所有外部输入数据流与外部输出数据流，**必须在子层分解图的边界上等价守恒**（子图净输入/输出的数据内容不得凭空增加外部未声明的流，也不得丢失父层已约定的输出）。

### 2. 四大经典 DFD 病态反模式与 `DFD-BAL-01`

静态校验规则 `DFD-BAL-01` 会逐图且跨语义层核查：**每一个 `process` 和 `data_store` 节点必须同时具备至少 1 条入流（`in_deg >= 1`）和 1 条出流（`out_deg >= 1`）**。建模时必须杜绝以下四大反模式：

| 病态反模式 | 特征表现 | 工程危害与规则联动 |
| :--- | :--- | :--- |
| **黑洞（Black Hole）** | `process` 或 `data_store` 只有入流没有出流（`in_deg >= 1, out_deg == 0`） | 数据流入后去向不明、只写不读，直接触发 **`DFD-BAL-01`** 告警 |
| **奇迹（Miracle）** | `process` 或 `data_store` 没有入流却凭空产生出流（`in_deg == 0, out_deg >= 1`） | 无源之水、违背信息输入决定输出原则，直接触发 **`DFD-BAL-01`** 告警 |
| **灰洞（Gray Hole）** | 形式上既有入流也有出流，但输出数据中包含输入数据及读取存储中根本不存在的字段或来源 | 信息不守恒，存在隐藏依赖或漏画输入存储流，需补齐前置数据源或存储读入边 |
| **非法直连（Illegal Direct Flow）** | `external_entity` 跳过 `process` 直接读写 `data_store`；或 `external_entity` 之间直接连线；或两个 `data_store` 之间不经 `process` 直接连线 | 破坏系统加工封装边界与结构化分析纪律，任何外部读写与存储同步必须经过至少一个 `process` 中转变换 |

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建 L0 上下文数据流图并确保加工与存储流平衡",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_ext_patient",
      "kind": "external_entity",
      "name": "患者终端",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_proc_book",
      "kind": "process",
      "name": "P1 挂号锁号处理",
      "code": "P1",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_ds_appt",
      "kind": "data_store",
      "name": "D1 预约单存储",
      "code": "D1",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_df_in",
      "kind": "data-flow",
      "name": "预约请求参数",
      "source_id": "$el_ext_patient",
      "target_id": "$el_proc_book"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_df_write",
      "kind": "data-flow",
      "name": "锁号写入记录",
      "source_id": "$el_proc_book",
      "target_id": "$el_ds_appt"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_df_read",
      "kind": "data-flow",
      "name": "预约单回执数据",
      "source_id": "$el_ds_appt",
      "target_id": "$el_proc_book"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_df_out",
      "kind": "data-flow",
      "name": "挂号结果凭证",
      "source_id": "$el_proc_book",
      "target_id": "$el_ext_patient"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_dfd",
      "kind": "data-flow",
      "name": "L0_门诊挂号数据流图",
      "level": "L0",
      "owner_package_id": "<pkg_l0_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_ext",
      "diagram_id": "$diag_dfd",
      "element_id": "$el_ext_patient",
      "node_type": "external_entity",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_proc",
      "diagram_id": "$diag_dfd",
      "element_id": "$el_proc_book",
      "node_type": "process",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_ds",
      "diagram_id": "$diag_dfd",
      "element_id": "$el_ds_appt",
      "node_type": "data_store",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dfd",
      "relation_id": "$rel_df_in",
      "kind": "data-flow",
      "source_node_id": "$n_ext",
      "target_node_id": "$n_proc",
      "label": "预约请求参数"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dfd",
      "relation_id": "$rel_df_write",
      "kind": "data-flow",
      "source_node_id": "$n_proc",
      "target_node_id": "$n_ds",
      "label": "锁号写入记录"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dfd",
      "relation_id": "$rel_df_read",
      "kind": "data-flow",
      "source_node_id": "$n_ds",
      "target_node_id": "$n_proc",
      "label": "预约单回执数据"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dfd",
      "relation_id": "$rel_df_out",
      "kind": "data-flow",
      "source_node_id": "$n_proc",
      "target_node_id": "$n_ext",
      "label": "挂号结果凭证"
    }
  ]
}
```

## 布局与闭环自检

- 新建后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 人工复核是否违反父子图层数据守恒、是否存在“灰洞”或“非法直连”，以及所有边标签是否为纯数据名词短语；
- 立即调用 `validate_project` 确认 `DFD-BAL-01` 为 0 告警，并检查 `query_project(scope="traceability")` 中 `flow_elements` 已收录对应加工与存储。
