---
name: class-diagram-design
description: "Use when the user asks to draw, update, or explain a 类图, including types, attributes, operations, inheritance, or associations taken from a Word file or from the user's own names."
---

# 类图设计（L1 战术领域建模与 OOAD 职责分配）

类图用于在第 2 阶（`level: "L1"`）构建系统的静态领域结构。在 AstahRust V2 中，属性与操作通过结构化的 `attributes` 与 `operations` 数组直接存储，**彻底废除竖线分隔符字符串拼接协议**；同时全面支持真实 `SemanticKind`（`class`、`interface`、`abstract_class`、`enum`、`service`、`value_object`）与规范关系。

工具调用契约与准备闸门见 `plugin/modeling/SKILL.md`，设计原则见 `plugin/design-principles/SKILL.md`，GoF 模式见 `plugin/design-patterns/SKILL.md`。**严禁手改 JSON**。

## 何时使用

- 人类要求绘制、修改或分析类图，或将需求基线中的 `ooad.objects`、`ooad.attributes`、`ooad.behaviors` 落地为领域模型。
- 需要表达类型之间的泛化、实现、组合、聚合、关联或依赖关系，并完成高内聚、低耦合的面向对象职责分配。

## 三大经典 OOAD 领域建模支柱

从 L0 用例走向 L1 类图时，禁止机械地“一个用例建一个大 Service + 一堆仅有 getter/setter 的数据结构体”。必须严格遵循以下三大工程支柱进行战术建模：

### 1. Ivar Jacobson 鲁棒性分析（BCE：Boundary / Control / Entity）

从 L0 `use_case` 向 L1 类图过渡时，先将参与用例的对象划分为三类职责角色（对应 AstahRust V2 元模型落点），并严格执行**四条交互铁律**：

| BCE 角色 | 工程职责定位 | V2 `SemanticKind` 映射建议 |
| :--- | :--- | :--- |
| **Boundary（边界）** | 隔离外部参与者、UI 控制器、外部第三方网关与消息入口，负责协议转换与入参解包 | `interface`（外部端口契约，配 `realization` 实现类）或边界 `class` |
| **Control（控制）** | 编排单一用例流程、协调跨聚合事务与调用外部端口（如 `BookingService`） | `service` |
| **Entity（实体）** | 承载长期状态、领域业务不变式（Invariants）与核心业务规则（如 `Appointment`） | `class`（聚合根/实体）、`value_object`（不可变值对象）、`enum`（状态枚举） |

**BCE 四条交互铁律**：
1. **参与者只连 Boundary**：`actor` 仅允许与 Boundary 边界交互，严禁跳过边界直连 Control 服务或 Entity 领域实体；
2. **Boundary 只连 Control**：Boundary 仅负责接收外部请求并转交 Control（或接收 Control 对外输出），严禁 Boundary 直接操纵 Entity 内部状态或持久层；
3. **Entity 绝不耦合外部接口与 UI 细节**：Entity 及其 `value_object` 只表达纯粹业务语义，禁止持有 HTTP Request/Response、DTO、UI 控件或第三方 SDK 类型；
4. **Control 只编排、不吞噬不变式**：Control 负责串联流程、加载聚合与发布事件，**严禁将本属 Entity 的业务判断与状态合法性校验（如“距就诊时间 >= 2h 才允许取消”）写进 Control 服务里**，必须下沉为 Entity 的业务方法。

### 2. Craig Larman GRASP 核心职责分配原则

在决定“哪个方法放到哪个类里”以及“何时抽取接口”时，优先依据 GRASP 原则做客观裁决：

- **Information Expert（信息专家）—— 根治贫血模型的第一准则**：将计算、规则校验与状态迁移职责分配给**拥有执行该职责所需信息的类**。例如“判断预约单能否取消、扣减排班号源”的数据在 `Appointment` 与 `Schedule` 内部，就应声明为 `Appointment.cancelSlot(reason)` 与 `Schedule.deductQuota()`，而不是让外部 `BookingService` 成为吞噬所有逻辑的“上帝类”。
- **Creator（创建者）**：如果类 `B` 组合/强拥有类 `A`、记录 `A` 的生命周期或掌握初始化 `A` 所需的全部数据（如 `Order` 创建 `OrderItem`），由 `B` 承担创建 `A` 的工厂/构造职责，避免外部过程代码直接拼装内部细节。
- **High Cohesion & Low Coupling（高内聚与低耦合）**：当一个 `class` 或 `service` 的操作横跨多个不相干业务子域（内聚度下降），或出向依赖过多（耦合度飙升）时，按变化方向拆出独立领域服务或辅助值对象。
- **Polymorphism & Protected Variations（多态与受保护变化）**：仅当需求基线中存在**明确的变化点**（如多种通知渠道、多种计费规则、不稳定外部网关）时，方才抽取 `interface` 封装变化点并由具体类 `realization`，隔离调用方。

### 3. Eric Evans DDD 战术设计元模型映射

结合 AstahRust V2 强类型 `SemanticKind` 与 `export_code`（Java 21 导出契约），精确界定各类领域要素：

- **`class`（聚合根 Aggregate Root / 实体 Entity）**：具有唯一业务标识（如 `id`），有连续生命周期与内部状态转移（可下钻挂载 L2 `state-machine`）。**核心业务不变式必须收敛在聚合根方法内保护**，外部不得绕过聚合根直接修改其内部子实体。
- **`value_object`（值对象）—— 根治基本类型偏执（Primitive Obsession）**：无独立身份标识、由全部属性共同决定相等性、**不可变且自带合法性校验**（如 `Money`、`TempRange`、`TimeSlot`、`Address`）。在 `export_code` 中直接映射为 Java 21 `record`，避免用裸 `String` / `Double` / `Long` 在多个类之间裸传金额、区间或坐标。
- **`enum`（领域枚举）**：表达有限离散的领域状态或分类（如 `AppointmentStatus`、`PayChannel`），配合 `enum_literals: string[]` 声明合法枚举项。
- **`service`（领域服务 / 应用服务）**：必须是**无状态**的。仅用于承载跨越多个聚合根的协调动作（如转账涉及两个账户聚合）或 BCE 中的用例编排入口（如 `BookingService`）。
- **`interface`（领域端口 / 策略契约）**：定义系统边界端口（如仓储契约、外部通知网关 `INotificationGateway`）或受保护变化的多态策略接口。注意：`validate_project` 的 **`UML-INT-02`** 规则强制要求每个 `interface` 至少有一条来自类/服务/组件的 `realization` 实现关系。
- **`abstract_class`（抽象基类）**：仅在多个子类存在稳定且真实的 `is-a` 共享骨架逻辑时使用，谨防过度继承。

## 关系耦合强度精确标尺（`RelationKind` 选型判据）

在建立类型连线时，必须严格按耦合强度**从弱到强**精准选型（严禁随手全用 `association` 或滥用 `generalization`）：

| 耦合强度 | `RelationKind` | 语义判定准则与工程约束 |
| :--- | :--- | :--- |
| **1. 最弱（瞬时使用）** | `dependency` | 仅在方法参数、返回值或局部变量中临时使用目标类型，不保存长期引用（虚线箭头，`source_id` 为使用方）。 |
| **2. 较弱（长期引用）** | `association` | 长期持有目标引用，支持 `source_end` / `target_end` 配置 `role`、`multiplicity`（如 `"0..*"`, `"1"`）、`navigable`。**DDD 铁律：跨聚合根关联优先仅持有目标聚合根的 ID 值对象，而非直接对象引用或级联关系**。 |
| **3. 中等（弱整体-部分）** | `aggregation` | 空心菱形（整体指向部分或按方向标注），表达“集合包含”，部分对象可脱离当前整体独立存在或被其他对象共享（如 `Department` 与 `Doctor`）。 |
| **4. 较强（强生命周期共生死）** | `composition` | 实心菱形，表达**聚合边界内的强整体-部分从属关系**；部分对象不能脱离整体独立存在，随整体创建而创建、随整体销毁而销毁（如 `Order` 与 `OrderItem`）。 |
| **5. 契约耦合（面向抽象）** | `realization` | 具体类/服务实现 `interface` 契约（`source_id` 为实现类，`target_id` 为接口），是执行 DIP 与隔离变化点的首选强结构关系。 |
| **6. 最强（白盒代码复用）** | `generalization` | 子类继承父类（`source_id` 为子类，`target_id` 为父类）。**严格警惕滥用继承**：仅当满足严格的“is-a”里氏可替换语义时才允许使用，否则一律改用 `composition` 组合委托。 |

## 结构化 `attributes`、`operations` 与灰盒契约

- **禁止将属性/方法拼进 `name`**！`name` 只保留类型名（如 `Appointment`），中文领域名可填在 `logical_name`；
- **`attributes`**：`{ visibility: "public" | "private" | "protected" | "package", name, data_type, multiplicity?, default_value? }`；领域实体字段原则上设为 `private`，通过业务意图方法暴露行为而非暴露裸露 `setter`；
- **`operations`**：`{ visibility, name, params: [{ name, data_type }], return_type, endpoint?, preconditions?, postconditions?, requirement_ids? }`；方法命名应体现业务意图（如 `cancelSlot`、`lockInventory`），并按需标注对外 `endpoint`、前置/后置契约条件与方法级 `requirement_ids`；
- **包与元素灰盒映射**：`PackageNode` 支持 `language` 与 `module_root` 定位模块根路径；`SemanticElement` 支持 `source_path`（相对源码路径）与 `mapped_table_id`（关联 ER 物理表 ID），实现「代码 ⇄ 类图 ⇄ 物理表」全链路直连；
- **成员级快速补建**：当需要基于需求 OOAD 缺口或时序图消息反哺补充单个属性或方法时，优先使用 `apply_batch` 的 `provision_ooad_member` 配合 `member_dsl`（如 `+ cancelSlot(reason: String): void`）。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建 L1 领域类图（含结构化属性、操作与接口实现）",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_iface",
      "kind": "interface",
      "name": "INotificationGateway",
      "package_id": "<pkg_l1_id>",
      "operations": [
        {
          "visibility": "public",
          "name": "notifyPatient",
          "params": [{ "name": "appointmentId", "data_type": "String" }],
          "return_type": "void"
        }
      ],
      "requirement_ids": ["<req_fr_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_cls",
      "kind": "class",
      "name": "Appointment",
      "logical_name": "预约单",
      "package_id": "<pkg_l1_id>",
      "attributes": [
        { "visibility": "private", "name": "id", "data_type": "Long" },
        { "visibility": "private", "name": "status", "data_type": "AppointmentStatus" }
      ],
      "operations": [
        {
          "visibility": "public",
          "name": "cancelSlot",
          "params": [{ "name": "reason", "data_type": "String" }],
          "return_type": "void"
        }
      ],
      "requirement_ids": ["<req_fr_id>", "<req_br_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_dep",
      "kind": "dependency",
      "name": "通知",
      "source_id": "$el_cls",
      "target_id": "$el_iface"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_cls",
      "kind": "class",
      "name": "L1_核心领域类图",
      "level": "L1",
      "owner_package_id": "<pkg_l1_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_iface",
      "diagram_id": "$diag_cls",
      "element_id": "$el_iface",
      "node_type": "interface",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_cls",
      "diagram_id": "$diag_cls",
      "element_id": "$el_cls",
      "node_type": "class",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_cls",
      "relation_id": "$rel_dep",
      "kind": "dependency",
      "source_node_id": "$n_cls",
      "target_node_id": "$n_iface",
      "label": "通知"
    }
  ]
}
```

> 注：实际完整项目中，还需为示例中的 `INotificationGateway` 补齐具体实现类（如 `SmsNotificationGateway`）并通过 `realization` 相连，同时确保 `AppointmentStatus` 枚举已建，从而满足 `validate_project` 的 `UML-INT-02` 门禁。

## 规模控制与限界上下文分图原则

1. **单图认知负荷上限（8–18 个核心类型）**：单张类图建议控制在 8~18 个核心类型以内，避免将整个系统的 30–50 个类全部塞入同一张宽达数千像素的大图中。
2. **DDD 限界上下文按域分拆专题类图**：当领域规模较大时，应在共享同一套底层 `SemanticElement` 仓库与 `PackageNode` 分层树的前提下，按限界上下文拆建多张聚焦专题类图（如「安全守护域上下文类图」、「主动关怀与记忆域类图」、「交易账本与权益上下文类图」），核心跨上下文枢纽类直接跨图复用同一 `element_id`。

## 工程规范与校验闭环

1. **术语同源**：所有类名、属性名、方法名必须对齐 `GlossaryTerm`，禁止命中 `forbidden_synonyms`（防 `GLS-DRIFT-01`）。
2. **需求追溯必填**：每个核心类型必须绑定 `requirement_ids`（防 `DES-ORPHAN-01`），严禁出现脱离需求的孤儿类。
3. **跨图复用**：若同一类需出现在时序图（生命线）或挂载状态机子图（`owner_element_id`），复用同一个 `SemanticElement.id`，严禁新建同名类。
4. **视图选项**：可通过 `NodePresentation.view` 控制 `show_attributes`、`show_operations`、`hide_private` 等渲染细节。
5. **黑盒逆向与灰盒契约 SOP**：
   - 逆向工程：调用 `sync_code(mode="reverse")` 生成类图后，按 `query_project(scope="enrichment_todo")` 补齐 `logical_name`、归纳 As-Is 需求并清理架构异味；
   - 开发前契约查询：优先调用 `query_project(scope="context_pack", requirement_id=...)` 或 `astahrust context-pack` 读取方法契约、`source_path` 与 `mapped_table_id` 物理表结构，绝不瞎猜黑盒实现。
6. **布局与静态图面质量红线**：新建图表后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；修改已有图表时默认保留人类 `pinned` 坐标；每次改图后必须用 `validate_project` 自检全过，确保 `LAY-OVERLAP-01`、`LAY-PIERCE-02`、`LAY-CROSS-03`、`MOD-DENSITY-01`、`UML-UC-01`、`UML-DEP-01` 与 `UML-INT-02`、`DES-ORPHAN-01`、`GLS-DRIFT-01` 全数归零。
