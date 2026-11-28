---
name: use-case-modeling
description: Use when the human asks for 用例 or a 用例图 from a .docx or from their own wording, including 参与者, 用例粒度, 系统边界, 包含, and 扩展. Also when those actors and use cases would otherwise be drawn as a class diagram.
---

# 用例建模（L0 宏观边界）

用例图处于三阶渐进建模的 **第 1 阶（`level: "L0"`）**，融合 **Ivar Jacobson 用例驱动方法（Use-Case Driven）** 与 **Alistair Cockburn《编写有效用例》海洋深度目标分级法（Goal Levels）**，用于精确界定系统外部主/辅参与者、系统边界与具备独立业务价值的用户目标用例，并为后续 L1 时序图或活动图提供下钻挂载点（`owner_element_id`）。

工具调用契约（10 个 V2 MCP 工具、16 种 `DiagramKind`）与准备闸门见 `plugin/modeling/SKILL.md`，**严禁将用例图画成类图，严禁手改 JSON**。

## 何时使用

- 人类要求建立或调整系统 L0 业务边界、主/辅参与者（`actor`）、用例（`use_case`）、系统边界（`system_boundary`）以及 `include` / `extend` / `generalization` 关系。
- 需求基线中的功能需求（`FR`）需要建立列 2「业务与流程设计（`flow_elements`）」宏观入口。

## 方法论准则：Cockburn 海洋深度目标分级法

依据 Alistair Cockburn 目标分级法，用例不是功能清单或屏幕点击树，而是外部参与者通过系统达成一次契约级业务价值的完整交互：

| 海洋深度层级 | 业务特征与时间跨度 | 建模策略与粒度红线 |
| :--- | :--- | :--- |
| ☁️ **云层（Summary Level）** | 跨多个业务阶段、多人协同或跨数天/异步长流程（如“患者全周期就医管理”） | **不宜直接画作单个 L0 用例**。应拆解为多个海平面目标用例，或改用 `activity`（跨泳道流程）/`mind-map`（主题分解）表达全景 |
| 🌊 **海平面（User-Goal Level）** | **用例图主体黄金粒度**。主参与者在**一次连续会话**内完成、产生独立业务价值，且能通过 **“咖啡休息测试（Coffee Break Test）”**（完成该事后即可起身喝杯咖啡休息，如“在线预约挂号”“提交退号申请”） | 作为核心 `use_case` 挂载在 `system_boundary` 内，一对一或一对多绑定核心 `FR` |
| 🐟 **水下级（Subfunction Level）** | 服务于海平面用例的底层步骤或公共校验（如“实名身份核验”“统一支付扣款”） | **仅当跨越 2 个及以上海平面用例确实存在公共复用时**，才抽取为子用例并通过 `«include»` 复用 |

> **严格粒度禁令**：
> 1. **严禁把 UI 交互动作画成用例**（如“点击下拉框选择科室”“输入短信验证码”“点击提交按钮”）；
> 2. **严禁把单表 CRUD 碎片硬拆为用例**（若“新增/编辑/查看/删除某主数据”在业务上属于同一管理目标，优先收拢为“维护XX档案”，除非权限、审批流或触发频次截然不同）。

## 建模规范与边界界定

1. **图种与层级**：`create_diagram` 时 `kind: "use-case"`、`level: "L0"`。
2. **语义元素（`SemanticKind`）**：
   - `actor`：使用系统或被系统调用的外部实体，必须严格区分两类角色：
     - **主参与者（Primary Actor）**：怀抱业务目标、主动触发用例的外部人或外部系统（画布上通常位于系统边界左侧，如“患者”）；
     - **辅参与者（Supporting Actor）**：被动响应本系统请求以协助完成目标的外部系统或第三方服务（画布上通常位于系统边界右侧，如“第三方支付网关”“公安实名核验中心”）；
     - **硬性禁令**：**待建本系统本身绝不能画成 `actor`**。
   - `use_case`：海平面（及确需复用的水下级）业务目标，**必须绑定所属 `requirement_ids`**（防 `DES-ORPHAN-01`）。
   - `system_boundary`：系统边界框，作为用例节点的 `parent_node_id` 容器，清晰隔离内部用例与外部参与者。
3. **语义关系（`RelationKind`）及 `«include»` vs `«extend»` 严格判据**：
   - `association`：主参与者触发用例、或用例调用辅参与者的交互连线；
   - `include`（必经子目标抽取）：基础用例每次执行**无条件必经**包含子用例，用于提取跨用例复用的水下级公共逻辑。**方向铁律：`source_id` 为基础用例 ➔ `target_id` 为被包含子用例**；
   - `extend`（条件式增量插拔）：基础用例自身语义独立完整，仅当特定**扩展点（Extension Point）与触发条件**满足时，扩展用例才向基础用例增量插入附加行为（如“核销优惠券”在“存在可用优惠券”条件下扩展“提交订单”）。**方向铁律：`source_id` 为扩展用例 ➔ `target_id` 为基础用例**；
   - `generalization`：参与者角色泛化（如“VIP患者”泛化“普通患者”）或明确的特化用例继承；
   - **关系反模式警告**：
     - 切忌画反 `extend` 箭头方向（扩展用例必须指向基础用例，基础用例不能依赖扩展用例）；
     - 切忌把普通 `if-else` 业务分支误滥用为十几个碎片的 `extend` 用例；普通条件分支留在 L1 时序图 `alt` 片段或活动图 `decision` 中消化。仅当原文或需求明确存在复用或可选扩展点时才建 `include` / `extend`，方向不清时先向人类确认。
4. **跨层下钻衔接（L0 ➔ L1）**：每个核心海平面 `use_case` 的 `SemanticElement.id` 在后续 L1 阶段可直接作为 `sequence` 时序图或 `activity` 活动图的 `owner_element_id`（配合 `parent_diagram_id` 指向本用例图），实现画布双击下钻与全链路追溯。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建 L0 业务边界与用例图",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_bnd",
      "kind": "system_boundary",
      "name": "在线预约挂号系统",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_actor",
      "kind": "actor",
      "name": "患者",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_uc_main",
      "kind": "use_case",
      "name": "在线预约挂号",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>", "<req_br1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_uc_auth",
      "kind": "use_case",
      "name": "实名身份核验",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_act_uc",
      "kind": "association",
      "name": "发起",
      "source_id": "$el_actor",
      "target_id": "$el_uc_main"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_inc",
      "kind": "include",
      "name": "include",
      "source_id": "$el_uc_main",
      "target_id": "$el_uc_auth"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_uc",
      "kind": "use-case",
      "name": "L0_系统业务用例图",
      "level": "L0",
      "owner_package_id": "<pkg_l0_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_bnd",
      "diagram_id": "$diag_uc",
      "element_id": "$el_bnd",
      "node_type": "system_boundary",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_actor",
      "diagram_id": "$diag_uc",
      "element_id": "$el_actor",
      "node_type": "actor",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_uc_main",
      "diagram_id": "$diag_uc",
      "element_id": "$el_uc_main",
      "node_type": "use_case",
      "parent_node_id": "$n_bnd",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_uc_auth",
      "diagram_id": "$diag_uc",
      "element_id": "$el_uc_auth",
      "node_type": "use_case",
      "parent_node_id": "$n_bnd",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_uc",
      "relation_id": "$rel_act_uc",
      "kind": "association",
      "source_node_id": "$n_actor",
      "target_node_id": "$n_uc_main",
      "label": "发起"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_uc",
      "relation_id": "$rel_inc",
      "kind": "include",
      "source_node_id": "$n_uc_main",
      "target_node_id": "$n_uc_auth",
      "label": "<<include>>"
    }
  ]
}
```

## 布局与自检

- 新建用例图后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；已有图修改时不轻易重排人类固定节点；
- 逐一检查用例是否满足海平面粒度（通过咖啡休息测试）、`include`/`extend` 方向是否无误；
- 调用 `query_project(path, scope="traceability")` 确认所有 `FR` 均在 `flow_elements` 出现，并调用 `validate_project` 排查孤儿节点（`DES-ORPHAN-01`）或术语漂移（`GLS-DRIFT-01`）。
