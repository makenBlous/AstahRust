---
name: design-principles
description: "Use when the user asks to review, apply, or repair 六大设计原则, including 单一职责, 开闭, 里氏替换, 接口隔离, 依赖倒置, and 迪米特."
---

# 面向对象设计原则体系化审查与重构（类级 ➔ 包级）

本技能建立从 **类级 SOLID + 组合优于继承（CRP）+ 迪米特法则（LoD）** 到 **包级内聚与耦合原则（ADP / SDP / SAP）** 的结构化设计审查与重构体系，并通过 `apply_batch` 对语义类、接口、包及关系执行原子级架构修复。

工具调用契约见 `plugin/modeling/SKILL.md`，类与接口结构规范见 `plugin/class-diagram-design/SKILL.md`。**严禁手改 JSON**。

## 何时使用

- 人类要求按六大设计原则（SOLID + LoD）、组合复用或包级架构原则审校当前类图、时序图或架构模型。
- 在模型审查中观测到“上帝类”、出向依赖扇出过大、退化继承、胖接口、基础设施反向入侵核心域或跨包依赖环等坏味道时执行结构化重构。

## 诊断前准备

先并行调用只读查询收集全貌，禁止凭主观臆测动手修改：
1. `query_project(path, scope="elements")`、`query_project(path, scope="relations")` 与 `query_project(path, scope="diagram", kind="class")`：核对 `attributes`、`operations`、`requirement_ids` 与类图连线；
2. `query_project(path, scope="architecture_overview")`：核对跨包拓扑与出向/入向依赖扇出；
3. `query_project(path, scope="requirements")`：确认哪些变化点拥有真实 `FR`/`BR`/`NFR` 依据。

## 类级原则：结构坏味道信号与重构动作矩阵

| 原则 | 模型图上的可观测结构坏味道（Bad Smells） | 结构化重构动作（`apply_batch`） |
| :--- | :--- | :--- |
| **单一职责（SRP）** | ① 同一 `class`/`service` 的 `attributes` 与 `operations` 形成互不相交的成员簇；② 某方法参数冗长且**业务语义零引用本类任何属性**（依恋情结，应归属参数所属信息专家）；③ 单类绑定了跨多个不相关子域的 `requirement_ids`。 | 通过 `upsert_element` 拆分出高内聚新 `class` / `value_object` / `service`（按职责切分 `requirement_ids`），或将游离方法迁回信息专家类，更新 `association` / `dependency` 并补充图投影。 |
| **开闭原则（OCP）** | 核心 `class`/`service` 中出现随枚举类别增长而不断修改同一方法的分支膨胀信号（如每新增一种通知/计费方式都要在服务里改核心调度方法）。 | 仅针对**有需求变化轴证据**的分支抽取 `interface` 或 `abstract_class`，各变体通过 `realization` / `generalization` 扩展，高层仅依赖抽象。 |
| **里氏替换（LSP）** | 子类与父类存在 `generalization`，但在子类 `operations` 或交互中出现**空实现、拒绝执行父类契约、退化掉父类能力**，或为复用代码强行继承（如 `Square` 继承 `Rectangle`）。 | `delete_relation` 移除不当 `generalization`，改用 `composition` / `aggregation` 委托或重新抽取平等的公共 `interface`。 |
| **接口隔离（ISP）** | 单个 `interface` 暴露大量方法，不同出向调用方实际各自只用到其中互斥子集，**迫使某个实现类空挂载无用操作**。 | 将胖接口拆分为多个角色内聚的小粒度 `interface`，更新各调用方 `dependency` 指向所需最小接口，并确保每个新接口都有对应 `realization`（防 `UML-INT-02`）。 |
| **依赖倒置（DIP）** | 高层核心领域 `service`/`class` 的出向 `dependency` 或 `association` **直接指向低层技术细节实现类**（如直接依赖 `SmsSender`、`MySqlOrderRepo`），导致核心域随底层技术抖动。 | 在领域层定义端口 `interface`，将高层出向 `dependency` 改指接口，低层实现类通过 `realization` 实现该接口。 |
| **迪米特法则（LoD）** | 类 `A` 出向依赖扇出（Fan-Out）异常庞大，或跨越中间对象 `B` 直接连接陌生对象 `C`（在时序图表现为 `A -> B.getC() -> C.op()` 链式穿透）。 | 将聚合协作意图收拢至直接朋友 `B`（Tell, Don't Ask），通过 `delete_relation` 移除 `A -> C` 的跨级 `dependency` 与边投影。 |
| **组合复用（CRP）** | 仅为了复用某基类的几个工具方法或字段，用 `generalization` 建立非 `is-a` 语义的强继承耦合。 | 删除 `generalization` 白盒继承，改为在目标类中以 `composition` / `association` 持有协作者实例并通过黑盒委托调用。 |

## 包级架构原则：内聚与耦合防线

在 `architecture_overview` 视图下，同步审校多级 `PackageNode` 之间的边界健康度：

1. **无环依赖原则（ADP, Acyclic Dependencies Principle）**：
   - *坏味道信号*：包 `A` 中的元素依赖包 `B`，同时包 `B` 中的元素又反向依赖包 `A`（形成双向环或环形依赖链），导致无法独立编译、测试与发布。
   - *重构动作*：运用 DIP 在被依赖方提取 `interface` 下沉至公共契约包，或将共享概念提取为独立 `value_object` / 内核包打破循环。
2. **稳定依赖原则（SDP, Stable Dependencies Principle）**：
   - *坏味道信号*：入向被广泛依赖的核心领域包（高稳定度）反而发出 `dependency` 指向频繁变动的外围应用/适配器包（低稳定度）。
   - *重构动作*：翻转依赖方向，让外围适配器包依赖核心领域包定义 Port `interface`。
3. **稳定抽象原则（SAP, Stable Abstractions Principle）**：
   - *坏味道信号*：被众多模块依赖的稳定包中全是具体 `class`，没有任何 `interface` / `abstract_class` 扩展点（僵化）；或者相反，一个没有任何调用方依赖的孤立包里堆满抽象接口（无用抽象）。
   - *重构动作*：核心稳定层保持适度抽象度，易变实现层保持具体实现。

## 防过度拆分反原则提醒（Anti-Over-Engineering Guardrail）

设计原则的目的是降低复杂度与变化成本，**严禁机械教条地把设计原则变成“制造垃圾抽象”的借口**：

1. **禁止“接口通胀（Interface Inflation）”**：如果需求基线中某个能力（如某单一内部计算器或单库仓储实现）**只有一个稳定实现且没有任何多实现/可替换需求依据**，严禁为了形式上的 DIP/OCP 强行拆分出单方法空壳 `interface`；没有真实变化轴的接口只会增加跳转成本并触发多余 `UML-INT-02` 维护负担。
2. **禁止“伪 SRP 碎片化”**：不要把本属于同一内聚业务概念的几个紧密协同方法拆成十几个只有 1 个方法的微小类；高内聚优先于绝对的类体积最小化。
3. **每一笔拆分必须有需求与变化轴支撑**：拆分新类/新接口前，必须在心智或报告中指明其消除的坏味道证据及对应的 `FR`/`BR`/`NFR`。

## 重构硬约束

1. **名称必须有领域依据**：新抽象与拆分类的命名须贴合正文与 `GlossaryTerm`，禁止命中 `forbidden_synonyms`（防 `GLS-DRIFT-01`）。
2. **禁止制造孤儿设计或未实现接口**：拆分或新建的每个类型必须绑定 `requirement_ids`（防 `DES-ORPHAN-01`），每个 `interface` 必须有至少一条 `realization` 关系（防 `UML-INT-02`）。
3. **保护人工布局**：在已有类图增删节点或连线后，若人类已拖拽固定位置，不得覆盖 `pinned: true` 节点坐标。

## 批量重构 JSON 示例（应用依赖倒置 DIP）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "应用依赖倒置原则：抽取 INotificationGateway 接口解除高层服务对短信实现的直接依赖",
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
      "op": "upsert_relation",
      "ref_id": "$rel_real",
      "kind": "realization",
      "name": "implements",
      "source_id": "<sms_service_id>",
      "target_id": "$el_iface"
    },
    {
      "op": "delete_relation",
      "id": "<old_direct_dep_rel_id>"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_dip",
      "kind": "dependency",
      "name": "依赖抽象网关",
      "source_id": "<booking_service_id>",
      "target_id": "$el_iface"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_iface",
      "diagram_id": "<class_diagram_id>",
      "element_id": "$el_iface",
      "node_type": "interface",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "<class_diagram_id>",
      "relation_id": "$rel_real",
      "kind": "realization",
      "source_node_id": "<sms_node_id>",
      "target_node_id": "$n_iface",
      "label": "implements"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "<class_diagram_id>",
      "relation_id": "$rel_dip",
      "kind": "dependency",
      "source_node_id": "<booking_node_id>",
      "target_node_id": "$n_iface",
      "label": "依赖抽象网关"
    }
  ]
}
```

## 自检与交付

- 提交后执行 `validate_project` 与 `query_project(scope="architecture_overview")`，确认 `UML-INT-02`、`DES-ORPHAN-01` 与 `GLS-DRIFT-01` 为 0 且无跨包循环依赖；
- 在回复中说明每项原则的**可观测结构坏味道依据**、实际修改的元素/关系 ID、明确拒绝的过度拆分项及项目绝对路径。
