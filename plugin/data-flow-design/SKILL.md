---
name: data-flow-design
description: Use when the human asks for a 数据流图 or DFD, or the requirement describes data moving among external people or systems, transforms, and stores. Also when those data-flow nodes or flow edges must be added, renamed, or removed. Not for control flow or an activity diagram.
---

# 数据流图（Yourdon/DeMarco 三级平衡与流聚合规范）

数据流图（`kind: "data-flow"`）严格遵循 **Tom DeMarco & Edward Yourdon 结构化分析三级平衡规范** 与 **Gane-Sarson 符号体系**，用于表达静态结构化的数据变换管道——即数据在外部实体、加工处理与数据存储之间的流动与归宿，必须按 **`L0` Context DFD ➔ `L1` Level-0 DFD ➔ `L2` Level-1 DFD** 逐层挂载下钻，严禁把所有加工和数据存储塞入同一张大杂烩图。

工具调用契约（10 个 V2 MCP 工具、16 种 `DiagramKind`）见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**；若正文描述的是时间顺序控制流、审批分支或并发调度，请使用 `plugin/activity-diagram-design/SKILL.md`。

## 强类型元素、边聚合与双语规范

1. **四类标准 `SemanticKind`**：
   - `external_entity`：系统外部的数据源点或终点（人、组织或外部系统，呈现为矩形/双线框）；**硬性禁令：DFD 中严禁使用人偶 `actor`，也禁止用 `class`/`table` 充当外部实体**；
   - `process`：对输入数据进行结构变换、过滤或计算的功能加工节点（建议附 `code` 如 `"P0"`、`"P1"`、`"P2.1"` 标明分层编号）；
   - `data_store`：静态持久化或暂存的数据存放处（如 `code: "D1"`，`logical_name: "D1 预约单存储"`）；**`L0` 上下文图中禁止出现任何 `data_store`**；
   - `dfd_anchor`（可选）：跨分页或异步事件流转的端接锚点（如 `"A1"`）；
   - **全部绑定 `requirement_ids`**（防 `DES-ORPHAN-01`）。
2. **数据流边（`RelationKind::DataFlow`）与同向聚合铁律**：
   - `kind: "data-flow"` 必须表达**流动的数据载体、报文或结构化名词包（Data in Motion）**，**严禁绘制控制流分支或过程动作词**（如 `"审核通过"`、`"下一步"`、`"如果余额不足"`、`"调用 lock()"`）；
   - **同向边聚合铁律**：任意两节点之间存在多条同向细分数据时，**必须聚合为一束逻辑数据流**（如 `BookingRequestBundle` / `"预约请求数据包"`，细项可在下级 DFD 或需求说明中展开），**严禁在任意两个节点之间铺 5~8 条平行线**造成视觉污染。
3. **中英双语物理/逻辑分离规范**：
   - `name` 始终使用**纯正英文物理标识符**（如 `OutpatientBookingSystem`、`PatientTerminal`、`SlotReservation`、`AppointmentStore`、`BookingRequestBundle`），**严禁写入 `"PatientTerminal (患者终端)"` 这类中英拼接串**；
   - `logical_name` 始终承载**简明中文逻辑业务名**（如 `"P0 门诊预约系统"`、`"患者终端"`、`"P1 挂号锁号加工"`、`"D1 预约单存储"`、`"预约请求数据包"`）。

## Yourdon/DeMarco 三级平衡划分与反模式防治

### 1. 严格三级平衡下钻体系（Level Balancing）

| DFD 层级 | `level` | 节点构成与容量上限 | 父子下钻挂载与守恒规则 |
| :--- | :--- | :--- | :--- |
| **L0 Context DFD**（上下文图） | `"L0"` | **仅 1 个总加工 `P0`** + 全部 `external_entity`（**0 个 `data_store`**） | 确立系统与外界的净输入/净输出数据边界；**严禁用人偶 `actor`**，**严禁放入任何内部存储** |
| **L1 Level-0 DFD**（一级分解图） | `"L1"` | 将 `P0` 拆解为 **4~7 个一级加工（`P1`~`P7`）** + 关键 `data_store`（`D1`, `D2`...） | 设置 `owner_element_id: "<P0_id>"`、`parent_diagram_id: "<l0_dfd_id>"`；对外边界流入/流出与 L0 严格等价守恒 |
| **L2 Level-1 DFD**（二级子加工图） | `"L2"` | 仅展开**单个复杂一级加工**的内部子加工（如 `P1.1`, `P1.2`...）与局部 `data_store` | 设置 `owner_element_id: "<P1_id>"`、`parent_diagram_id: "<l1_dfd_id>"`；子加工的净入出流必须与父加工 `P1` 严格守恒 |

### 2. 四大经典 DFD 病态反模式与 `DFD-BAL-01`

静态校验规则 `DFD-BAL-01` 会逐图且跨语义层核查：**每一个 `process` 和 `data_store` 节点必须同时具备至少 1 条入流（`in_deg >= 1`）和 1 条出流（`out_deg >= 1`）**。建模时必须杜绝以下四大反模式：

| 病态反模式 | 特征表现 | 工程危害与规则联动 |
| :--- | :--- | :--- |
| **黑洞（Black Hole）** | `process` 或 `data_store` 只有入流没有出流（`in_deg >= 1, out_deg == 0`） | 数据流入后去向不明、只写不读，直接触发 **`DFD-BAL-01`** 告警 |
| **奇迹（Miracle）** | `process` 或 `data_store` 没有入流却凭空产生出流（`in_deg == 0, out_deg >= 1`） | 无源之水、违背信息输入决定输出原则，直接触发 **`DFD-BAL-01`** 告警 |
| **灰洞（Gray Hole）** | 形式上既有入流也有出流，但输出数据中包含输入数据及读取存储中根本不存在的字段或来源 | 信息不守恒，存在隐藏依赖或漏画输入存储流，需补齐前置数据源或存储读入边 |
| **非法直连（Illegal Direct Flow）** | `external_entity` 跳过 `process` 直接读写 `data_store`；或 `external_entity` 之间直接连线；或两个 `data_store` 之间不经 `process` 直接连线 | 破坏系统加工封装边界与结构化分析纪律，任何外部读写与存储同步必须经过至少一个 `process` 中转变换 |

## 批量事务 JSON 示例（L0 Context DFD + 下钻 L1 Level-0 DFD）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建标准 L0 Context DFD（仅 P0 与外部实体，0 存储）并下钻 L1 Level-0 DFD",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_ext_patient",
      "kind": "external_entity",
      "name": "PatientTerminal",
      "logical_name": "患者终端",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_p0",
      "kind": "process",
      "name": "OutpatientBookingSystem",
      "logical_name": "P0 门诊预约系统",
      "code": "P0",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_l0_in",
      "kind": "data-flow",
      "name": "BookingRequestBundle",
      "logical_name": "预约与退改请求数据包",
      "source_id": "$el_ext_patient",
      "target_id": "$el_p0"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_l0_out",
      "kind": "data-flow",
      "name": "BookingResultReceipt",
      "logical_name": "挂号结果凭证包",
      "source_id": "$el_p0",
      "target_id": "$el_ext_patient"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_dfd_l0",
      "kind": "data-flow",
      "name": "L0_ContextDFD",
      "logical_name": "L0 门诊预约上下文数据流图",
      "level": "L0",
      "owner_package_id": "<pkg_l0_id>"
    },
    { "op": "add_node_presentation", "ref_id": "$n0_ext", "diagram_id": "$diag_dfd_l0", "element_id": "$el_ext_patient", "node_type": "external_entity", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n0_p0", "diagram_id": "$diag_dfd_l0", "element_id": "$el_p0", "node_type": "process", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_dfd_l0", "relation_id": "$rel_l0_in", "kind": "data-flow", "source_node_id": "$n0_ext", "target_node_id": "$n0_p0", "label": "预约与退改请求数据包" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_dfd_l0", "relation_id": "$rel_l0_out", "kind": "data-flow", "source_node_id": "$n0_p0", "target_node_id": "$n0_ext", "label": "挂号结果凭证包" },
    {
      "op": "upsert_element",
      "ref_id": "$el_p1",
      "kind": "process",
      "name": "SlotReservationProcess",
      "logical_name": "P1 挂号锁号加工",
      "code": "P1",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_ds_appt",
      "kind": "data_store",
      "name": "AppointmentStore",
      "logical_name": "D1 预约单存储",
      "code": "D1",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_l1_in",
      "kind": "data-flow",
      "name": "BookingRequestBundle",
      "logical_name": "预约与退改请求数据包",
      "source_id": "$el_ext_patient",
      "target_id": "$el_p1"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_l1_w",
      "kind": "data-flow",
      "name": "LockedSlotRecord",
      "logical_name": "锁号写入记录",
      "source_id": "$el_p1",
      "target_id": "$el_ds_appt"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_l1_r",
      "kind": "data-flow",
      "name": "AppointmentSnapshot",
      "logical_name": "预约单状态数据",
      "source_id": "$el_ds_appt",
      "target_id": "$el_p1"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_l1_out",
      "kind": "data-flow",
      "name": "BookingResultReceipt",
      "logical_name": "挂号结果凭证包",
      "source_id": "$el_p1",
      "target_id": "$el_ext_patient"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_dfd_l1",
      "kind": "data-flow",
      "name": "L1_Level0DFD",
      "logical_name": "L1 门诊预约一级分解数据流图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>",
      "owner_element_id": "$el_p0",
      "parent_diagram_id": "$diag_dfd_l0"
    },
    { "op": "add_node_presentation", "ref_id": "$n1_ext", "diagram_id": "$diag_dfd_l1", "element_id": "$el_ext_patient", "node_type": "external_entity", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n1_p1", "diagram_id": "$diag_dfd_l1", "element_id": "$el_p1", "node_type": "process", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n1_ds", "diagram_id": "$diag_dfd_l1", "element_id": "$el_ds_appt", "node_type": "data_store", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_dfd_l1", "relation_id": "$rel_l1_in", "kind": "data-flow", "source_node_id": "$n1_ext", "target_node_id": "$n1_p1", "label": "预约与退改请求数据包" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_dfd_l1", "relation_id": "$rel_l1_w", "kind": "data-flow", "source_node_id": "$n1_p1", "target_node_id": "$n1_ds", "label": "锁号写入记录" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_dfd_l1", "relation_id": "$rel_l1_r", "kind": "data-flow", "source_node_id": "$n1_ds", "target_node_id": "$n1_p1", "label": "预约单状态数据" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_dfd_l1", "relation_id": "$rel_l1_out", "kind": "data-flow", "source_node_id": "$n1_p1", "target_node_id": "$n1_ext", "label": "挂号结果凭证包" }
  ]
}
```

## 布局与闭环自检

- 新建后逐图调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 逐项复核 **三级平衡与绘图铁律**：
  1. `L0` Context DFD 仅含 1 个总加工 `P0` + `external_entity`（无 `actor`），且包含 0 个 `data_store`；
  2. `L1` Level-0 DFD 限 4~7 个一级加工 + 关键 `data_store`，且与 `L0` 挂载 `owner_element_id` + `parent_diagram_id`；复杂加工已下钻至 `L2` Level-1 DFD；
  3. 任意两节点间同向边已聚合为一束逻辑数据流，无 5~8 条平行细碎连线；
  4. `name` 为纯英文标识符、`logical_name` 为简明中文业务名，无中英拼接串，边标签为纯数据名词包；
- 立即调用 `validate_project` 确认 `DFD-BAL-01` 为 0 告警，并检查 `query_project(scope="traceability")` 中 `flow_elements` 已收录对应加工与存储。
