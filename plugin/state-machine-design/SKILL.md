---
name: state-machine-design
description: "Use when the human asks for a 状态机, or for lifecycle states and transitions, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 活动图, 组件图, or 部署图."
---

# 状态机设计（L2 David Harel 状态图与形式化守卫）

状态机位于 **第 3 阶（`level: "L2"`）**，依托 **David Harel Statecharts（状态图理论）** 与 **状态不变式形式化准则**，刻画核心领域对象（如订单、预约单、工单等聚合根 `class`）的完整生命周期，将需求中的 **业务规则（`BR`）** 精确消化为状态转移的守卫条件（`guard`）、转移动作（`effect`）与状态内部行为（`state_behaviors`）。

工具调用契约见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**。

## 何时使用

- 人类要求建立或修改状态机图，或需求基线包含核心实体的生命周期流转与 `BR` 校验守卫。
- **第一性原理区分「状态（State）」与「步骤（Step/Action）」**：
  - **`state` 必须是实体持续停留的静止阶段**：一个合法的 `state` 必须满足三条判据——① 具有可观测的持续停留时间并等待外部事件触发迁移；② 对应明确的数据不变式（如 `待就诊` 态下必已关联有效 `scheduleId` 且号源已被占用）；③ 使用**名词或状态形容词**命名（如 `待支付`、`已锁号`、`待就诊`、`已取消`）。
  - **严禁将瞬时过程步骤伪装成状态机**：如果图中的节点是“校验参数 ➔ 查询库存 ➔ 扣减余额 ➔ 保存记录”这类一次性连续执行的动词短语，**它不是状态机，而是工作流步骤**，必须改用 `activity`（活动图）或 `flowchart`（流程图），详见 `plugin/activity-diagram-design/SKILL.md` 与 `plugin/supplementary-diagrams/SKILL.md`。

## 三大形式化质量门禁（Formal Quality Gates）

在提交状态机前，必须逐态、逐边通过以下三条形式化门禁审查：

### 1. 确定性（Determinism）
- 从同一个 `state` 出发、响应同一个触发事件（`transition.name`）的多条转移边，其 `[guard]` 守卫条件必须**严格互斥且无任何交集**（例如 `[距就诊时间 >= 2h]` 与 `[距就诊时间 < 2h]`）；
- 严禁在同一状态+同一事件下出现两条没有 `guard` 或条件重叠的分支；若需基于条件将单次事件分流到不同目标态，显式使用 `choice_state` 伪状态并保证出向 `guard` 互斥完备。

### 2. 完备性（Completeness）
- 对每一个非终态 `state`，系统化盘点五类事件覆盖情况，消除隐性状态漏洞：
  1. **正常推进事件**：推动主生命周期向下一状态演进；
  2. **主动取消 / 退单事件**：明确哪些状态下允许取消、哪些状态禁止取消（或需走审核）；
  3. **超时 / 过期事件**：如“超时未支付自动关闭”等定时触发转换；
  4. **失败补偿 / 回滚事件**：外部回调失败或支付异常时的回退路径；
  5. **重复事件幂等保护**：同一外部事件重复到达时，明确保持自环幂等（不触发重复副作用）或显式拒绝。

### 3. 可达性与无死锁（Reachability & Liveness）
- **全图可达**：从 `initial_state` 出发，沿 `transition` 有向边必须能到达图中的每一个 `state` 与 `final_state`，严禁出现无入边的孤立幽灵状态；
- **无意外死胡同**：除明确标记为 `final_state`（或业务上真正允许长期归档驻留的终局业务态并接入 `final_state`）外，任何中间状态都必须存在至少一条可触发的出向迁移，杜绝实体陷入无法推进也无法退出的死锁态。

## 强类型状态、行为与 DDD 聚合根映射规范

### 1. 挂载与四类标准 `SemanticKind`
- **挂载到所属领域类**：在 `create_diagram` 中设置 `kind: "state-machine"`、`level: "L2"`、`owner_element_id: "<domain_class_id>"`、`parent_diagram_id: "<l1_class_diagram_id>"`。
- **`initial_state`**：初始伪状态（仅当正文或生命周期存在明确起点时使用，画布渲染为实心黑点）。
- **`state`**：业务生命周期状态，可附加结构化 `state_behaviors: { entry?, do_activity?, exit? }` 并绑定 `requirement_ids`（防 `DES-ORPHAN-01`）。
- **`choice_state`**：条件分支伪状态（动态评估分支守卫并分流）。
- **`final_state`**：终态伪状态（画布渲染为双圈黑点）。

### 2. `state_behaviors` 与 `transition`（`guard` / `effect`）职责精确分界

| 元模型字段 | 触发时机与语义约束 | 与 DDD 聚合根方法的映射关系 |
| :--- | :--- | :--- |
| **`transition.name`** | 外部触发事件或指令名（如 `取消预约`、`支付成功`） | 对应 `owner_element_id` 聚合根 `class` 上的高内聚业务方法（如 `cancelSlot(reason)`） |
| **`transition.guard`** | 转移发生前必须满足的**纯布尔谓词**（消化 `BR` 规则如 `"距就诊时间 >= 2h"`）；**严禁包含任何修改状态的副作用** | 映射为聚合根业务方法入口处的不变式前置断言（如不满足则拒绝迁移并抛出领域异常） |
| **`transition.effect`** | 仅当 `guard` 为真、沿着该条特定迁移边发生切换时执行的**瞬时原子动作**（如 `"releaseQuota()"` 或发布领域事件） | 映射为该业务方法内的特定路径动作或领域事件发射 |
| **`state_behaviors.entry`** | **每次进入该目标状态必定执行的统一动作**，无论从哪条入向边进入（避免在多条入向边的 `effect` 中重复写同一动作） | 映射为目标状态确立时的统一状态初始化或审计登记 |
| **`state_behaviors.do_activity`** | 实体持续驻留在该状态期间进行的**可中断活动**（如持续轮询或倒计时等待） | 对应驻留期间的异步/后台协同任务 |
| **`state_behaviors.exit`** | **无论从哪条出向边离开该状态前都必须执行的清理动作** | 映射为离开前必执行的资源释放或上下文清理 |

- **边标签展示**：在 `add_edge_presentation` 的 `label` 中采用标准 UML 格式 `事件 [守卫] / 动作` 供画布和 Mermaid `stateDiagram-v2` 清晰展示。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "为 Appointment 构建 L2 生命周期状态机消化 BR 守卫",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_init",
      "kind": "initial_state",
      "name": "初始",
      "package_id": "<pkg_l2_id>"
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_wait",
      "kind": "state",
      "name": "待就诊",
      "package_id": "<pkg_l2_id>",
      "state_behaviors": { "entry": "锁定排班号源" },
      "requirement_ids": ["<req_fr_id>", "<req_br_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_cancel",
      "kind": "state",
      "name": "已取消",
      "package_id": "<pkg_l2_id>",
      "state_behaviors": { "entry": "释放号源并记录审计日志" },
      "requirement_ids": ["<req_br_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_final",
      "kind": "final_state",
      "name": "结束",
      "package_id": "<pkg_l2_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_init",
      "kind": "transition",
      "name": "锁号成功",
      "source_id": "$el_init",
      "target_id": "$el_wait"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_cancel",
      "kind": "transition",
      "name": "取消预约",
      "guard": "距就诊时间 >= 2h",
      "effect": "releaseQuota()",
      "source_id": "$el_wait",
      "target_id": "$el_cancel"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_done",
      "kind": "transition",
      "name": "终结归档",
      "source_id": "$el_cancel",
      "target_id": "$el_final"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_sm",
      "kind": "state-machine",
      "name": "L2_Appointment状态机",
      "level": "L2",
      "owner_package_id": "<pkg_l2_id>",
      "owner_element_id": "<domain_class_id>",
      "parent_diagram_id": "<l1_class_diagram_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_init",
      "diagram_id": "$diag_sm",
      "element_id": "$el_init",
      "node_type": "initial_state",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_wait",
      "diagram_id": "$diag_sm",
      "element_id": "$el_wait",
      "node_type": "state",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_cancel",
      "diagram_id": "$diag_sm",
      "element_id": "$el_cancel",
      "node_type": "state",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_final",
      "diagram_id": "$diag_sm",
      "element_id": "$el_final",
      "node_type": "final_state",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_sm",
      "relation_id": "$rel_init",
      "kind": "transition",
      "source_node_id": "$n_init",
      "target_node_id": "$n_wait",
      "label": "锁号成功"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_sm",
      "relation_id": "$rel_cancel",
      "kind": "transition",
      "source_node_id": "$n_wait",
      "target_node_id": "$n_cancel",
      "label": "取消预约 [距就诊时间 >= 2h] / releaseQuota()"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_sm",
      "relation_id": "$rel_done",
      "kind": "transition",
      "source_node_id": "$n_cancel",
      "target_node_id": "$n_final",
      "label": "终结归档"
    }
  ]
}
```

## 布局与闭环核对

- 提交后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 核对状态名与转移事件名对齐 `GlossaryTerm`（防 `GLS-DRIFT-01`），且每个 `transition.name` 都能在挂载的领域类 `operations` 中找到业务方法对应（缺失时用 `provision_ooad_member` 补齐）；
- 将 `BR` 需求对应 `AcceptanceCriterion` 的 `verified_by_relation_ids` 绑定到守卫转移关系 `$rel_cancel`，再运行 `validate_project` 与 `query_project(scope="traceability")` 验证状态机已纳入 `model_db_elements` 闭环且 `REQ-AC-03` 归零。
