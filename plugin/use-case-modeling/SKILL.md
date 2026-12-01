---
name: use-case-modeling
description: Use when the human asks for 用例 or a 用例图 from a .docx or from their own wording, including 参与者, 用例粒度, 系统边界, 包含, and 扩展. Also when those actors and use cases would otherwise be drawn as a class diagram.
---

# 用例建模（L0 宏边界与 L1 海平面目标分层下钻）

用例建模融合 **Ivar Jacobson 用例驱动方法（Use-Case Driven）** 与 **Alistair Cockburn《编写有效用例》海洋深度目标分级法（Goal Levels）**，采用 **「L0 顶层宏用例总览 ➔ L1 海平面子用例下钻」** 的严格父子分层体系，防止把全部用例和连线塞入同一张大杂烩图。

工具调用契约（10 个 V2 MCP 工具、16 种 `DiagramKind`）与准备闸门见 `plugin/modeling/SKILL.md`，**严禁将用例图画成类图，严禁手改 JSON**。

## 何时使用

- 人类要求建立或调整系统 `L0` 宏业务边界、`L1` 子用例分解、主/辅参与者（`actor`）、用例（`use_case`）、系统边界（`system_boundary`）以及 `include` / `extend` / `generalization` 关系。
- 需求基线中的功能需求（`FR`）需要建立列 2「业务与流程设计（`flow_elements`）」宏观及海平面入口。

## 严格父子图分层与单图认知负荷控制

严禁将所有系统用例平铺在同一张图中！必须按以下两级层次展开：

| 层级 | `level` | 节点与容量红线 | 连线与下钻规则 |
| :--- | :--- | :--- | :--- |
| **L0 顶层宏用例图** | `"L0"` | **仅放 3~6 个顶层宏用例** + 外部 `actor` + `system_boundary` | `actor` 与宏用例采用**直线放射状 `association` 连接**；**严禁在 L0 出现 `include` / `extend` 满天飞的网状依赖** |
| **L1 海平面子用例图** | `"L1"` | 聚焦单个宏用例展开 **4~7 个海平面（Sea-level）用例**，**整图总节点数 `<= 12`**（含 `system_boundary` 与 `actor`） | 必须设置 `owner_element_id`（指向对应 L0 宏用例 ID）+ `parent_diagram_id`（指向 L0 用例图 ID）；仅在存在跨用例真实公共复用或明确扩展点时克制使用 `include` / `extend` |

> **跨层下钻衔接（L0 ➔ L1 ➔ 交互/活动）**：L0 宏用例向下挂载 L1 子用例图；L1 的每个海平面 `use_case` 可继续作为 `sequence` 时序图或 `activity` 活动图的 `owner_element_id`（配合 `parent_diagram_id` 指向 L1 子用例图），构成清晰的面包屑下钻树。

## 方法论准则：Cockburn 海洋深度目标分级法

依据 Alistair Cockburn 目标分级法，用例不是功能清单或屏幕点击树，而是外部参与者通过系统达成一次契约级业务价值的完整交互：

| 海洋深度层级 | 业务特征与时间跨度 | 建模策略与粒度红线 |
| :--- | :--- | :--- |
| ☁️ **云层（Summary Level）** | 跨多个业务阶段、多人协同或业务模块总括（如“门诊挂号服务域”） | 仅在 **`L0` 顶层宏用例图**作为 3~6 个顶层宏用例入口呈现，并**必须下钻到 `L1` 子用例图**拆解为海平面用例 |
| 🌊 **海平面（User-Goal Level）** | **`L1` 子用例图主体黄金粒度**。主参与者在**一次连续会话**内完成、产生独立业务价值，且能通过 **“咖啡休息测试（Coffee Break Test）”**（完成该事后即可起身喝杯咖啡休息，如“在线预约挂号”“提交退号申请”） | 作为 `L1` 核心 `use_case` 挂载在 `system_boundary` 内（每张 L1 图限 4~7 个），一对一或一对多绑定核心 `FR` |
| 🐟 **水下级（Subfunction Level）** | 服务于海平面用例的底层步骤或公共校验（如“实名身份核验”“统一支付扣款”） | **仅在 `L1` 子用例图中且跨越 2 个及以上海平面用例确实存在公共复用时**，才抽取为子用例并通过 `«include»` 复用；绝不提升到 `L0` |

> **严格粒度禁令**：
> 1. **严禁把 UI 交互动作画成用例**（如“点击下拉框选择科室”“输入短信验证码”“点击提交按钮”）；
> 2. **严禁把单表 CRUD 碎片硬拆为用例**（若“新增/编辑/查看/删除某主数据”在业务上属于同一管理目标，优先收拢为“维护XX档案”，除非权限、审批流或触发频次截然不同）。

## 建模规范、双语分离与边界界定

1. **中英双语物理/逻辑分离铁律**：
   - `name` 始终保留**纯正英文物理标识符**（如 `Patient`、`OutpatientBookingDomain`、`OnlineAppointmentBooking`、`OutpatientBookingSystem`），**严禁写入 `"Patient (患者)"` 这类中英拼接串**；
   - `logical_name` 始终承载**简明中文逻辑业务名**（如 `"患者"`、`"门诊挂号服务"`、`"在线预约挂号"`、`"在线预约挂号系统"`）；
   - 关系构造型关键字 `«include»`、`«extend»` 保持英文原样。
2. **语义元素（`SemanticKind`）**：
   - `actor`：使用系统或被系统调用的外部实体，必须严格区分两类角色：
     - **主参与者（Primary Actor）**：怀抱业务目标、主动触发用例的外部人或外部系统（画布上通常位于系统边界左侧，如 `Patient` / `"患者"`）；
     - **辅参与者（Supporting Actor）**：被动响应本系统请求以协助完成目标的外部系统或第三方服务（画布上通常位于系统边界右侧，如 `PaymentGateway` / `"第三方支付网关"`）；
     - **硬性禁令**：**待建本系统本身绝不能画成 `actor`**。
   - `use_case`：绑定所属 `requirement_ids`（防 `DES-ORPHAN-01`）。
   - `system_boundary`：系统边界框，作为用例节点的 `parent_node_id` 容器，清晰隔离内部用例与外部参与者。
3. **语义关系（`RelationKind`）及 `«include»` vs `«extend»` 严格判据**：
   - `association`：主参与者触发用例、或用例调用辅参与者的交互连线（**L0 仅使用直线放射状 `association`**）；
   - `include`（必经子目标抽取，仅用于 L1）：基础用例每次执行**无条件必经**包含子用例，用于提取跨用例复用的水下级公共逻辑。**方向铁律：`source_id` 为基础用例 ➔ `target_id` 为被包含子用例**；
   - `extend`（条件式增量插拔，仅用于 L1）：基础用例自身语义独立完整，仅当特定**扩展点（Extension Point）与触发条件**满足时，扩展用例才向基础用例增量插入附加行为。**方向铁律：`source_id` 为扩展用例 ➔ `target_id` 为基础用例**；
   - `generalization`：参与者角色泛化（如 `VipPatient` 泛化 `Patient`）或明确的特化用例继承；
   - **关系反模式警告**：
     - 切忌画反 `extend` 箭头方向（扩展用例必须指向基础用例，基础用例不能依赖扩展用例）；
     - 切忌把普通 `if-else` 业务分支误滥用为十几个碎片的 `extend` 用例；普通条件分支留在 L1 时序图 `alt` 片段或活动图 `decision` 中消化。仅当原文或需求明确存在复用或可选扩展点时才建 `include` / `extend`，方向不清时先向人类确认。

## 批量事务 JSON 示例（L0 宏边界 + 下钻 L1 海平面子用例图）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建 L0 宏用例总览并下钻创建 L1 海平面子用例图（遵循双语分离）",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_bnd",
      "kind": "system_boundary",
      "name": "OutpatientBookingSystem",
      "logical_name": "在线预约挂号系统",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_actor",
      "kind": "actor",
      "name": "Patient",
      "logical_name": "患者",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_uc_macro",
      "kind": "use_case",
      "name": "OutpatientBookingDomain",
      "logical_name": "门诊预约与退改管理",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_act_macro",
      "kind": "association",
      "name": "triggers",
      "logical_name": "发起",
      "source_id": "$el_actor",
      "target_id": "$el_uc_macro"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_uc_l0",
      "kind": "use-case",
      "name": "L0_SystemUseCaseOverview",
      "logical_name": "L0 系统顶层宏用例图",
      "level": "L0",
      "owner_package_id": "<pkg_l0_id>"
    },
    { "op": "add_node_presentation", "ref_id": "$n_bnd_l0", "diagram_id": "$diag_uc_l0", "element_id": "$el_bnd", "node_type": "system_boundary", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_actor_l0", "diagram_id": "$diag_uc_l0", "element_id": "$el_actor", "node_type": "actor", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_uc_macro", "diagram_id": "$diag_uc_l0", "element_id": "$el_uc_macro", "node_type": "use_case", "parent_node_id": "$n_bnd_l0", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_uc_l0", "relation_id": "$rel_act_macro", "kind": "association", "source_node_id": "$n_actor_l0", "target_node_id": "$n_uc_macro", "label": "" },
    {
      "op": "upsert_element",
      "ref_id": "$el_uc_book",
      "kind": "use_case",
      "name": "OnlineAppointmentBooking",
      "logical_name": "在线预约挂号",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>", "<req_br1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_uc_auth",
      "kind": "use_case",
      "name": "RealNameVerification",
      "logical_name": "实名身份核验",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_act_book",
      "kind": "association",
      "name": "triggers",
      "logical_name": "发起",
      "source_id": "$el_actor",
      "target_id": "$el_uc_book"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_inc",
      "kind": "include",
      "name": "include",
      "source_id": "$el_uc_book",
      "target_id": "$el_uc_auth"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_uc_l1",
      "kind": "use-case",
      "name": "L1_OutpatientBookingUseCases",
      "logical_name": "L1 门诊预约与退改子用例图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>",
      "owner_element_id": "$el_uc_macro",
      "parent_diagram_id": "$diag_uc_l0"
    },
    { "op": "add_node_presentation", "ref_id": "$n_bnd_l1", "diagram_id": "$diag_uc_l1", "element_id": "$el_bnd", "node_type": "system_boundary", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_actor_l1", "diagram_id": "$diag_uc_l1", "element_id": "$el_actor", "node_type": "actor", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_uc_book", "diagram_id": "$diag_uc_l1", "element_id": "$el_uc_book", "node_type": "use_case", "parent_node_id": "$n_bnd_l1", "x": 0.0, "y": 0.0 },
    { "op": "add_node_presentation", "ref_id": "$n_uc_auth", "diagram_id": "$diag_uc_l1", "element_id": "$el_uc_auth", "node_type": "use_case", "parent_node_id": "$n_bnd_l1", "x": 0.0, "y": 0.0 },
    { "op": "add_edge_presentation", "diagram_id": "$diag_uc_l1", "relation_id": "$rel_act_book", "kind": "association", "source_node_id": "$n_actor_l1", "target_node_id": "$n_uc_book", "label": "" },
    { "op": "add_edge_presentation", "diagram_id": "$diag_uc_l1", "relation_id": "$rel_inc", "kind": "include", "source_node_id": "$n_uc_book", "target_node_id": "$n_uc_auth", "label": "<<include>>" }
  ]
}
```

## 布局与自检

- 新建用例图后分别调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；已有图修改时不轻易重排人类固定节点；
- 核对 **认知负荷与分层**：`L0` 仅含 3~6 个宏用例且无 `include`/`extend` 乱飞；`L1` 子用例图已挂载 `owner_element_id` + `parent_diagram_id`，含 4~7 个海平面用例且总节点 `<= 12`；
- 核对 **双语物理/逻辑分离**：`name` 为纯英文标识符、`logical_name` 为中文业务名，无中英拼接串；
- 调用 `query_project(path, scope="traceability")` 确认所有 `FR` 均在 `flow_elements` 出现，并调用 `validate_project` 排查孤儿节点（`DES-ORPHAN-01`）或术语漂移（`GLS-DRIFT-01`）。
