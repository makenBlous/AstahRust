---
name: sequence-diagram-design
description: "Use when the human asks for a 时序图, or for participants and the order of their messages, from a .docx or an existing project. This is not a request for 架构设计, 活动图, 状态机, 组件图, or 部署图."
---

# 时序图设计（L1 职责驱动交互与类图互证）

时序图位于 **第 2 阶（`level: "L1"`）**，用于将 L0 用例细化为参与者、领域服务与类之间的动态消息协作，通过 **职责驱动设计（RDD）** 检验静态类图职责分配是否合理，并将功能需求中的异常边界与 `AcceptanceCriterion` 消化为 `alt` / `opt` / `loop` 组合片段。

工具调用契约与准备闸门见 `plugin/modeling/SKILL.md`，类与成员结构规范见 `plugin/class-diagram-design/SKILL.md`。**严禁手改 JSON**。

## 面向对象交互设计哲学

时序图不是“把过程式代码翻译成箭头”，而是校验类图是否真正做到了高内聚、低耦合的试金石：

### 1. Rebecca Wirfs-Brock 职责驱动设计（RDD）与 Tell, Don't Ask（命令而非盘问）

发送消息时必须遵循 **Tell, Don't Ask（告诉对象做什么，而不是盘问其内部数据再代劳计算）**：

- **反模式警示 —— 「审讯式交互（Interrogative Interaction）」**：
  - *错误示例*：`BookingService` 先同步调用 `schedule.getRemainingQuota()`，再调用 `schedule.getStatus()`，接着在外部用 `if/else` 算完后再调用 `schedule.setRemainingQuota(n - 1)`，最后调用 `appointment.setStatus("CONFIRMED")`。
  - *结构危害*：把领域对象降格为纯数据容器（贫血模型），外部服务紧耦合实体内部字段格式，业务规则散落四处。
- **正模式规范 —— 「意图驱动高内聚命令」**：
  - *正确示例*：`BookingService` 直接向聚合根发送表达业务意图的高内聚命令 `schedule.reserveSlot(patientId)` 或 `wave.lockInventory(orderItems)`；聚合根依据自身内部状态与不变式完成核验、扣减并给出成功回执或领域异常。

### 2. 迪米特法则（Law of Demeter, LoD）与杜绝链式火车残骸

- 一个对象在一次交互中**只应与直接朋友对话**（自身成员、方法参数、自己创建的对象），严禁在时序图中出现跨越中间对象的穿透式链式调用（如 `order.getCustomer().getAccount().deduct(amount)` 的“火车残骸 Train Wreck”）；
- 若需要与深层对象协作，应将业务意图委派给直接协作者（如 `order.chargeCustomer(amount)`），由其内部逐层路由，从而压低跨层耦合。

### 3. Bertrand Meyer 契约式设计（Design by Contract, DbC）

每条核心同步消息交互都应隐含清晰的契约边界：
- **前置条件（Precondition）**：调用方必须满足的前提（如已通过身份认证、参数值对象合法），或由分支守卫（`alt` 的 `custom_guard`）显式拦截；
- **后置条件（Postcondition）**：消息执行完成返回时被调方保证达成的业务结果（如号源已锁定且状态跃迁为待就诊）；
- **不变式（Invariant）**：无论交互走入成功路径还是异常路径，聚合根核心业务不变式（如“剩余号源 >= 0”）在消息前后必须始终成立。

## 核心规则与消息选型判据

### 1. 挂载下钻、单图认知负荷与双语分离
- **挂载下钻与认知负荷控制**：时序图通常作为某 L1 海平面 `use_case` 的细化子图创建，在 `create_diagram` 中设置 `kind: "sequence"`、`level: "L1"`、`owner_element_id: "<use_case_id>"`、`parent_diagram_id: "<l1_usecase_diagram_id>"`。严禁把多个用例的几十条消息全塞进同一张超长时序图；复杂交互按子流程继续拆分子图下钻。
- **生命线选型、跨图复用与双语分离**：
  - 发起交互的人类角色或外部系统，直接复用用例图已有的 `actor` `SemanticElement.id`（`node_type: "lifeline"`），实现跨图语义同源；
  - 参与交互的领域类/服务生命线**必须优先复用 L1 类图已有的 `SemanticElement.id`**；仅当需要额外实例级生命线时使用 `kind: "lifeline"` 创建，并严格执行**中英双语物理/逻辑分离**：`name` 保持纯英文实例/类标识（如 `"bookingService: BookingService"`），`logical_name` 承载简明中文业务名（如 `"挂号服务"`），**严禁写成 `"BookingService (挂号服务)"` 或中英混拼串**，同时绑定 `requirement_ids`（防 `DES-ORPHAN-01`）。

### 2. 三种消息类型（`RelationKind`）精确选型与动态序号铁律

- **严禁手写消息序号**：**严禁在消息 `name` 或 `EdgePresentation.label` 中手写任何序号（如 `"1: submitBooking()"`、`"4a: retry()"`）**！时序消息序号**统一由引擎按调用层级与 `y_offset` 动态生成**；消息 `name` 保持纯英文方法签名，中文业务说明可填在 `logical_name`。
- **UML 关键字原样保留**：`alt`、`opt`、`loop`、`par`、`break`、`ref` 等操作符关键字保持英文原样。

| `RelationKind` | 语义与一致性特征 | 适用场景与建模约定 |
| :--- | :--- | :--- |
| **`sync-message`** | 同步阻塞调用，受 DbC 前置/后置契约约束 | 同一聚合或同一事务边界内的即时业务指令、查询校验与强一致性操作；发送方等待执行结果。 |
| **`return-message`** | 显式返回值、凭证或失败/异常结果回传 | 需要向调用方明确交待返回载荷（如 `appointmentReceipt`）或异常分支回执时使用；**按 UML 时序序号规则，返回消息不占主调用递增序号**，避免无意义的纯虚线刷屏。 |
| **`async-message`** | 异步非阻塞投递、领域事件（Domain Event）或队列消息 | **跨聚合边界的最终一致性协同**（如 `AppointmentConfirmedEvent`）、耗时外部通知（短信/邮件）或削峰解耦；发送方不阻塞等待下游完成。 |

> `apply_batch` 中 `add_edge_presentation` 的顺序即时间先后顺序，`auto_layout` 会自动分配递增的 `y_offset` 并包裹 `combined_fragment` 边界。

### 3. `combined_fragment` 精准消息行覆盖与异常边界闭环

使用 `SemanticKind::CombinedFragment`（`name` 保持英文关键字 `"alt"`、`"opt"`、`"loop"`）并在 `add_node_presentation` 设置 `node_type: "combined_fragment"`、`custom_guard` 与 `custom_else`：

- **精准覆盖消息行**：`combined_fragment` 必须**精准包裹受该条件/循环控制的对应消息行区间**，严禁框选范围错位、把无关前后置消息框入片段或遗留空片段；

- **`alt`（互斥条件分支）**：系统化消化 `FR` 中的正/异常分流（如 `[号源充足]` 主流程 vs `[无号]` 返回候补提示/错误码），严禁只画“阳光路径（Happy Path）”而遗漏异常分支；
- **`opt`（单条件可选分支）**：表达“仅当条件成立时才执行”的附加动作（如 `[存在关联优惠券]` 才触发核销消息）；
- **`loop`（有界循环）**：批量处理集合条目时使用，**必须在 `custom_guard` 写明明确上界或集合边界**（如 `遍历每条预约明细 [1..N]`），严禁无界抽象循环；
- **绑定 L4 验收印证**：将对应 `AcceptanceCriterion.verified_by_element_ids` 或 `verified_by_relation_ids` 绑定到该 `combined_fragment` 或关键消息关系，确保异常场景进入可追溯闭环（防 `REQ-AC-03`）。

### 4. 时序驱动类图演进协议（Sequence-Driven Class Refinement）

时序图与类图构成**双向互证闭环**：
1. **消息必有操作支撑**：发送给领域 `class`、`service` 或 `interface` 的每一条 `sync-message`（以及异步消息消费端的处理方法），在类图目标元素上**必须存在对应名称与参数签名的 `operations` 成员**；
2. **发现缺口立即反哺**：若在绘制时序消息（如 `submitBooking(scheduleId)`、`wave.lockInventory()`）时发现接收方类尚未声明该方法，或 `query_project(scope="traceability")` 提示 `missing_ooad_members`，**必须立即通过 `apply_batch` 的 `provision_ooad_member`**（`kind: "method"` 配合 `member_dsl`）补齐目标类方法并绑定 `requirement_id`；
3. **反向审查类图耦合**：若在画时序图时发现某条生命线被频繁调用一堆 `getXxx()`/`setXxx()`，或某根生命线连出十几条杂乱依赖，应立即暂停并回退重构 L1 类图职责分配。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "创建挂载于用例的 L1 时序图（含跨图复用生命线与 alt 组合片段）",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_cf_alt",
      "kind": "combined_fragment",
      "name": "alt",
      "package_id": "<pkg_l1_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_msg1",
      "kind": "sync-message",
      "name": "submitBooking(scheduleId)",
      "logical_name": "提交预约挂号",
      "source_id": "<existing_actor_id>",
      "target_id": "<existing_class_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_msg2",
      "kind": "return-message",
      "name": "appointmentReceipt",
      "logical_name": "返回预约回执",
      "source_id": "<existing_class_id>",
      "target_id": "<existing_actor_id>"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_seq",
      "kind": "sequence",
      "name": "L1_OnlineBookingSequence",
      "logical_name": "L1 在线预约挂号时序图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>",
      "owner_element_id": "<use_case_id>",
      "parent_diagram_id": "<l1_uc_diagram_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_actor",
      "diagram_id": "$diag_seq",
      "element_id": "<existing_actor_id>",
      "node_type": "lifeline",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_cls",
      "diagram_id": "$diag_seq",
      "element_id": "<existing_class_id>",
      "node_type": "lifeline",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_alt",
      "diagram_id": "$diag_seq",
      "element_id": "$el_cf_alt",
      "node_type": "combined_fragment",
      "custom_guard": "号源充足",
      "custom_else": "无号返回候补提示",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_seq",
      "relation_id": "$rel_msg1",
      "kind": "sync-message",
      "source_node_id": "$n_actor",
      "target_node_id": "$n_cls",
      "label": "submitBooking(scheduleId)"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_seq",
      "relation_id": "$rel_msg2",
      "kind": "return-message",
      "source_node_id": "$n_cls",
      "target_node_id": "$n_actor",
      "label": "appointmentReceipt"
    }
  ]
}
```

## 布局与终验

- 全部生命线、组合片段和按先后顺序排列的消息提交后，调用一次 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 如需插入或重排消息顺序，在 `apply_batch` 中调整或通过 `update_edge_presentation` 更新 `y_offset`；
- 人工核对消息文本无手写序号（`1:`、`4a:`）、`combined_fragment` 精确覆盖目标消息行、且所有实体保持 `name`（英文）与 `logical_name`（中文）分离；
- 核对术语符合 `GlossaryTerm`（防 `GLS-DRIFT-01`），调用 `validate_project` 与 `query_project(scope="traceability")` 确认时序图参与者、组合片段与目标类方法补全已计入 `FR` 闭环、`missing_ooad_members` 清零及 `AC` 印证。
