---
name: design-patterns
description: "Use when the user asks which of the 23 种设计模式 or which GoF pattern a requirement actually needs, or asks to apply, select, or refuse those patterns."
---

# 23 种 GoF 设计模式判定与落地

本技能用于评估业务需求中是否存在真实的扩展变化点，按需从 23 种 GoF 设计模式中精准选型，并通过 `apply_batch` 将标准类/接口/关系结构落入 L1 类图。**不需要模式时显式拒绝过度设计（零模式是合法结果）**。

落图前请先查阅 `plugin/design-patterns/references/gof.md`，类图结构化字段见 `plugin/class-diagram-design/SKILL.md`，工具契约见 `plugin/modeling/SKILL.md`。**严禁手改 JSON**。

## 选型四步法

1. **提取真实变化点**：通过 `query_project(scope="requirements")` 审视需求原文中的扩展点（可替换算法、多渠道通知、复杂对象分步构建、状态驱动行为切换、跨接口适配、责任链审批等）。没有真实变化点的普通 CRUD 严禁硬套模式。
2. **对照意图与误判表筛选**：以 `plugin/design-patterns/references/gof.md` 的「意图」列对齐问题本质，每个变化点最多选用一种最简模式。
3. **领域命名替换角色槽位**：GoF 参考表中的「策略 / 上下文 / 具体策略」仅为角色槽位，落图时必须替换为对齐 `GlossaryTerm` 的真实业务命名（如 `INotificationStrategy` / `SmsNotifyStrategy`），并绑定 `requirement_ids`（防 `DES-ORPHAN-01`）。
4. **使用真实语义与关系落图**：
   - 抽象角色使用 `interface` 或 `abstract_class`；
   - 实现与继承分别使用 `realization` 与 `generalization`（确保每个接口都有实现类，防 `UML-INT-02`）；
   - 上下文持有或使用抽象角色使用 `association` / `composition` / `dependency`。

## 常见误判排查

| 表面信号 | 常见误判 | 精确区分 |
| :--- | :--- | :--- |
| 有多个 `if/else` 分支 | 直接套策略模式 | 仅当算法族需独立扩展替换且上下文稳定时用 **策略（Strategy）**；若随内部生命周期迁移切换行为，用 **状态（State）** |
| 存在一个转发类 | 混淆适配器与代理 | 接口不兼容需转换用 **适配器（Adapter）**；接口相同仅做鉴权/缓存/限流控制用 **代理（Proxy）** |
| 需要发通知 | 过度引入观察者 | 仅当一对多松耦合订阅、增删订阅者不影响发布方时用 **观察者（Observer）** |
| 需要唯一对象 | 强行写单例类 | 业务数据唯一不等同于内存单例；现代服务由容器托管生命周期即可 |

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

- 提交后运行 `validate_project` 确认无未实现接口与孤儿元素；
- 在回复中明确列出：采用的设计模式、对应的需求条文、显式拒绝的备选模式原因及项目绝对路径。
