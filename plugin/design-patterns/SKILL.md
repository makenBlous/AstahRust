---
name: design-patterns
description: "Use when the user asks which of the 23 种设计模式 or which GoF pattern a requirement actually needs, or asks to apply, select, or refuse those patterns."
---

# 23 种 GoF 设计模式演化选型与落图

本技能以 **Joshua Kerievsky《重构与模式》（Refactoring to Patterns）演化设计思想**、**YAGNI（You Aren't Gonna Need It）** 与 **变化轴证据审查法** 为核心准则，评估业务需求中是否存在真实的扩展变化点，按需从 23 种 GoF 设计模式中精准选型并通过 `apply_batch` 落入 L1 类图。**没有真实变化轴证据时，零模式（简单直接的设计）即为最优架构，必须显式拒绝过度设计**。

落图前请先查阅 `plugin/design-patterns/references/gof.md`，类图结构化字段见 `plugin/class-diagram-design/SKILL.md`，工具契约见 `plugin/modeling/SKILL.md`。**严禁手改 JSON**。

## 演化设计核心信条：变化轴证据审查法

在引入任何 GoF 模式之前，必须先通过 `query_project(scope="requirements")` 审查原文，完成以下**变化轴证据三问**，缺一不可：

1. **变化轴锚点**：必须明确指出需求正文中**哪一条具体的 `FR` / `BR` / `NFR`** 构成了独立的变化轴（如“支持微信、短信、App 推送多种通知渠道，且后期按配置扩展新渠道”）；若需求仅存在单一固定流程，**严禁为了“以后可能会改”而提前套用模式**（YAGNI）；
2. **简单设计的痛点**：说明如果不使用该模式（仅用普通 `class`、`value_object`、`enum` 或简单方法参数），在当前需求下会遭遇什么具体的耦合或修改爆炸痛点；
3. **收益成本比**：确认引入模式所增加的抽象层与文件数量，确实换来了清晰的多态替换边界，而不是平白多出一层无谓的转发空壳。

## 选型四步法

1. **提取并锚定真实变化轴**：基于 `FR`/`BR`/`NFR` 标出真实扩展点；普通 CRUD、单通道校验或一次性线性流程**直接判定为「零模式」**。
2. **对照意图与误判矩阵筛选**：查阅 `plugin/design-patterns/references/gof.md` 的「核心意图」、「需求变化轴触发信号（When to Use）」与「误用警示（When NOT to Use）」，每个独立变化轴最多选用一种最简模式。
3. **领域命名替换角色槽位**：GoF 参考表中的「策略 / 上下文 / 具体策略」仅为结构槽位，落图时必须替换为对齐 `GlossaryTerm` 的真实业务命名（如 `IWaitlistNotifyStrategy` / `SmsWaitlistStrategy`，防 `GLS-DRIFT-01`），并绑定对应的 `requirement_ids`（防 `DES-ORPHAN-01`）。
4. **使用真实语义与关系落图**：
   - 抽象角色使用 `interface` 或 `abstract_class`；
   - 实现与继承分别使用 `realization` 与 `generalization`（确保每个 `interface` 至少有一条 `realization`，防 `UML-INT-02`）；
   - 上下文持有或使用抽象角色使用 `association` / `composition` / `dependency`。

## 高频易混模式辨析矩阵

| 易混模式组 | 核心区分维度（结构、意图与驱动源） | 选型裁决口诀 |
| :--- | :--- | :--- |
| **Strategy vs State vs Template Method** | ① **Strategy（策略）**：封装一族外部可互换的平行算法（组合委托 `interface`），调用方主动选择或按配置注入；<br>② **State（状态）**：行为随对象内部生命周期状态流转自动切换（需配合 L2 `state-machine`），各状态类常知晓下一跳迁移；<br>③ **Template Method（模板方法）**：算法主干顺序绝对固定（`abstract_class` 继承），仅个别子步骤钩子交由子类微调。 | **外部选算法用 Strategy；内部状态跃迁用 State；骨架固定换局部步骤用 Template Method。** |
| **Adapter vs Proxy vs Decorator vs Facade** | ① **Adapter（适配器）**：两边接口不兼容，做**异构接口签名转换**以接入既有/第三方类；<br>② **Proxy（代理）**：实现**完全相同的接口**，侧重控制访问（鉴权、缓存、限流、远程代理），客户通常不感知内部被代理对象；<br>③ **Decorator（装饰）**：实现**完全相同的接口**，支持运行时**多层递归套娃**动态叠加增强职责（如“加密+压缩+签名”）；<br>④ **Facade（外观）**：为复杂多模块子系统提供**全新的高层简化粗粒度入口**，不要求与子系统保持同接口。 | **接口不同硬转换用 Adapter；同接口控访问用 Proxy；同接口叠职责用 Decorator；多子系统合口用 Facade。** |
| **Factory Method / Abstract Factory vs Builder** | ① **Factory Method / Abstract Factory（工厂方法 / 抽象工厂）**：关注“创建**哪一类**产品”或“成套兼容的产品族”（多态实例化），产品通常一步生成；<br>② **Builder（建造者）**：关注“如何**分步骤装配**一个内部参数繁杂、带约束校验的复杂组合对象”，同一建造流程可产出不同配置表示。 | **按产品类型/产品族多态选型用 Factory；按多步骤复杂拼装校验用 Builder。** |
| **Observer vs Mediator** | ① **Observer（观察者）**：一对多单向事件广播，主题只管发布状态变化通知，不关心也不协调订阅者彼此关系；<br>② **Mediator（中介者）**：封装一组同事对象之间**复杂的多对多网状双向协同规则**，将网状耦合收拢为星形枢纽。 | **一对多广播解耦用 Observer；多对多网状协调收拢用 Mediator。** |

## 常见过度设计误判快速排查

| 表面信号 | 常见误判 | 精确区分 |
| :--- | :--- | :--- |
| 有多个 `if/else` 分支 | 见分支就套策略模式 | 仅当分支对应独立扩展变化轴且频繁新增时用 **Strategy**；固定 2~3 个静态条件直接用 `if/else` 或 `enum` 即可 |
| 存在一个转发类 | 把普通 Service 当成 Facade/Proxy | 没有子系统简化或访问控制隔离需求的普通委托只是正常分层调用，无需标榜模式 |
| 需要发通知 | 强行引入 Observer 接口体系 | 仅当多个独立下游订阅者需动态增删且解耦发布者时用 **Observer**；固定调用 1 个通知网关用普通端口 `interface` 即可 |
| 需要全系统唯一对象 | 强行手写 Singleton 单例类 | 业务数据唯一不等于内存全局单例；现代应用由容器托管单实例即可，避免引入全局隐式状态 |

## 批量事务 JSON 示例（策略模式落图）

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "在 L1 类图落地 Strategy 模式支持多渠道候补通知",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_strategy",
      "kind": "interface",
      "name": "IWaitlistNotifyStrategy",
      "package_id": "<pkg_l1_id>",
      "operations": [
        {
          "visibility": "public",
          "name": "sendWaitlistAlert",
          "params": [{ "name": "patientId", "data_type": "Long" }],
          "return_type": "void"
        }
      ],
      "requirement_ids": ["<req_fr_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_sms",
      "kind": "class",
      "name": "SmsWaitlistStrategy",
      "package_id": "<pkg_l1_id>",
      "operations": [
        {
          "visibility": "public",
          "name": "sendWaitlistAlert",
          "params": [{ "name": "patientId", "data_type": "Long" }],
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
      "source_id": "$el_sms",
      "target_id": "$el_strategy"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_ctx",
      "kind": "association",
      "name": "使用通知策略",
      "source_id": "<existing_waitlist_service_id>",
      "target_id": "$el_strategy"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_strat",
      "diagram_id": "<class_diagram_id>",
      "element_id": "$el_strategy",
      "node_type": "interface",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_sms",
      "diagram_id": "<class_diagram_id>",
      "element_id": "$el_sms",
      "node_type": "class",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "<class_diagram_id>",
      "relation_id": "$rel_real",
      "kind": "realization",
      "source_node_id": "$n_sms",
      "target_node_id": "$n_strat",
      "label": "implements"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "<class_diagram_id>",
      "relation_id": "$rel_ctx",
      "kind": "association",
      "source_node_id": "<existing_waitlist_service_node_id>",
      "target_node_id": "$n_strat",
      "label": "使用通知策略"
    }
  ]
}
```

## 终验与汇报

- 提交后运行 `validate_project` 确认 `UML-INT-02`、`DES-ORPHAN-01` 与 `GLS-DRIFT-01` 为 0；
- 在回复中明确列出：**采用的设计模式（若无则明确说明「零模式」）、所锚定的具体需求 `FR`/`BR`/`NFR` 变化轴证据、显式拒绝的备选模式及原因**，以及项目绝对路径。
