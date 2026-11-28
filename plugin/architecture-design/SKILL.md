---
name: architecture-design
description: "Use when the human asks for 架构设计 from a .docx or an existing project, or asks to rename, add, or rewire that architecture. This is not the request for a standalone 时序图, 活动图, 状态机, 组件图, or 部署图."
---

# 系统架构设计（4+1 视图、六边形依赖边界与 ATAM 质量属性战术）

架构设计用于将系统级非功能需求（`NFR`：高并发、容灾隔离、安全边界、服务拆分）及核心功能模块规划为高内聚、低耦合、可演进的分层多视图架构，覆盖 `component`（组件图）、`deployment`（部署图）与 `composite-structure`（组合结构图），并向上统领 `PackageNode` 分包布局与代码双向治理。

工具调用契约见 `plugin/modeling/SKILL.md`，组件与部署图细节见 `plugin/component-deployment-design/SKILL.md`，代码导出与架构腐化审查见 `plugin/architecture-code-governance/SKILL.md`。**严禁手改 JSON**。

## 何时使用

- 人类要求完成系统或子系统的架构设计、服务边界划分、包结构规划、构件依赖梳理、部署拓扑或构件内部端口装配。
- 需求基线中包含吞吐、隔离、异步解耦、容灾与部署约束等 `NFR`。

## Kruchten 4+1 架构视图模型与 16 种图表映射

AstahRust V2 精准支持 **16 种标准图表（`DiagramKind`）**。架构设计以 **Kruchten 4+1 视图模型** 为总纲，按正文实际需要选用对应图种（架构图一般归属 `level: "L2"` 或 `"L1"`）：

| Kruchten 4+1 视图 | 工程关注点 | 映射 `DiagramKind` | 核心 `SemanticKind` / 结构载体 |
| :--- | :--- | :--- | :--- |
| **逻辑视图（Logical View）** | 领域抽象、核心业务对象与模块契约依赖 | `class`、`component`、`entity-relationship` | `class`、`interface`、`component`、`port`、`service` |
| **开发视图（Development View）** | 源码静态组织、分层分包与编译/模块依赖方向（直接指导 `export_code` / `sync_code`） | `PackageNode` 层级 + `class` / `component` | `PackageNode`、`component`、`interface`、`realization`、`dependency` |
| **进程视图（Process View）** | 运行时并发协作、跨组件交互、异步削峰与时序约束 | `sequence`、`activity`、`timing`、`communication` | `lifeline`、`combined_fragment`、`action`、`swimlane` |
| **物理视图（Physical View）** | 交付制品、计算节点、故障域与网络部署拓扑 | `deployment` | `node`、`artifact`、`component` |
| **+1 场景视图（Scenarios）** | 驱动并验证上述四视图端到端闭环的关键业务场景 | `use-case` | `actor`、`use_case`、`system_boundary` |

其中三大核心架构图种的语义与关系约束如下：

| 架构视角 | `DiagramKind` | 核心 `SemanticKind` | 核心 `RelationKind` |
| :--- | :--- | :--- | :--- |
| 模块拆分与契约依赖 | `component` | `component`、`interface`、`port`、`service` | `realization`、`dependency`、`association` |
| 运行节点与物理部署 | `deployment` | `node`、`artifact`、`component` | `dependency`、`association` |
| 构件内部装配与端口连接 | `composite-structure` | `component`、`port`、`class`、`service` | `composition`、`dependency`、`association` |

## 六边形架构与整洁架构依赖铁律

在规划 `PackageNode` 分包结构与 `component` 依赖方向时，严格贯彻 **六边形架构（Ports & Adapters）** 与 **整洁架构（Clean Architecture）** 的**单向向内依赖原则**：

```text
[ infrastructure / adapter ]  ──(realization / dependency)──▶  [ application (UseCase & Port) ]  ──▶  [ domain (纯粹领域内核) ]
  Web控制器 / DB仓储 / MQ适配器                                   用例编排、入站/出站端口 interface         实体、值对象、业务不变式(零外泄依赖)
```

1. **领域内核纯净性（Zero External Leakage）**：`domain` 层只承载核心业务实体、值对象、枚举与领域规则，**严禁**对基础设施适配器、具体数据库驱动或外部网关组件产生任何出向 `dependency`；
2. **端口定义与依赖倒置（DIP）**：外部依赖（持久化仓储、短信/支付网关、消息队列）必须在 `application` 或 `domain` 侧抽象为端口 `interface`（如 `IQuotaLockService`、`IOrderRepository`），由 `infrastructure` / `adapter` 层构件通过 `realization` 实现该接口；
3. **直接驱动 `export_code` 与 `sync_code` 架构把控**：
   - 多级 `PackageNode` 推荐按分层或限界上下文组织（如 `01_adapter`、`02_application`、`03_domain`、`04_infrastructure`），使 `export_code` 直接生成边界清晰的纯净包目录；
   - 执行 `sync_code(mode="check")` 或 `sync_code(mode="apply")` 反向呈现代码变更时，若在架构图上发现内层（`domain` / `application`）反向新增了指向外层（`infrastructure` / `adapter`）的非法依赖，立即判定为架构腐化并调用 `rollback_journal` 整批阻断。

## 包设计六原则（内聚与耦合度量标尺）

划分 `PackageNode` 与 `component` 边界时，必须用以下六项原则进行结构审查：

- **内聚三原则（决定模块归并边界）**：
  1. **REP（复用发布等价原则）**：可独立复用的构件粒度应当与其独立版本发布/部署粒度一致；
  2. **CCP（共同闭包原则）**：因相同业务原因、在同一时期发生变更的类或服务应归入同一 `PackageNode` / `component`（将变更影响隔离在单一包内）；
  3. **CRP（共同复用原则）**：不要强迫调用方依赖它并不使用的接口或类，将高频共用与低频可选能力拆包隔离。
- **耦合三原则（决定依赖拓扑健康度）**：
  4. **ADP（无环依赖原则 — DAG 铁律）**：包与组件依赖图**必须是严格的有向无环图（DAG）**！一旦发现 `A -> B -> A` 循环依赖，必须通过提取抽象端口 `interface` 实施依赖倒置，或将共同依赖下沉至独立共享内核包破环；
  5. **SDP（稳定依赖原则）**：易变层（接入网关、前端适配器）只能依赖更稳定的层（应用端口、核心领域组件），禁止核心组件反向依赖易变适配层；
  6. **SAP（稳定抽象原则）**：越稳定的核心包/组件，越应通过高比例的 `interface` / `abstract_class` 保持抽象扩展能力，避免“既难改又难扩”的僵化区。

## SEI ATAM 质量属性场景驱动战术与内部装配

禁止无业务或性能依据地堆砌组件。每一项系统级 `NFR` 都必须经过 **SEI ATAM 质量属性场景四段式映射**，落实为具体的 `component` / `port` / `node`：

> **刺激源（Stimulus） ➔ 环境（Environment） ➔ 架构战术（Architectural Tactics） ➔ 可度量响应（Response Measure）**

| 典型质量属性与刺激场景 | 推荐架构战术 | V2 模型落地载体 |
| :--- | :--- | :--- |
| **高并发峰值写入**（如瞬时抢号） | **异步削峰 + 队列解耦 + 限流网关** | 接入网关 `component` + 异步缓冲队列/事件组件 + `async-message` / `dependency` |
| **单点故障与容灾**（如可用区宕机） | **无状态冗余集群 + 故障域隔离 + 舱壁隔离** | 多实例/多可用区 `node` + 独立部署映射 `dependency(stereotype="deploy")` |
| **外部依赖超时雪崩** | **超时控制 + 熔断降级 + 出站端口隔离** | 独立网关/防腐层 `component` + `port` 端口契约 + 降级策略接口 |
| **高吞吐低延迟读访问** | **旁路缓存 + 读写分离** | 独立缓存组件/只读副本节点 + 绑定性能类 `AcceptanceCriterion.verified_by_element_ids` |

### 构件内部装配指南（`composite-structure`）

- **挂载条件**：仅当正文明确描述了某复合构件内部的部件协作、职责拆解、委托端口与内部连接器时，才创建 `kind: "composite-structure"`；
- **父子关联**：必须设置 `owner_element_id` 指向所属上层 `component`，并设置 `parent_diagram_id` 指向上层 `component` 图（形成面包屑下钻）；
- **装配要素**：复用或细化内部子 `component` / `service` / `class` 与边界 `port`，使用 `composition`、`dependency` 与 `association` 表达内部零件如何承接外部端口请求。

## 架构建模硬约束

1. **接口必须被实现（防 `UML-INT-02`）**：凡在架构中定义 `interface` 暴露服务契约，必须建立提供方 `component` 或 `service` 到该 `interface` 的 `realization` 关系。
2. **跨图语义同源**：部署图与组合结构图中引用的构件，必须复用组件图中已创建的 `component` `SemanticElement.id` 添加 `NodePresentation`，严禁为部署图再建一套同名重复 `component`。
3. **NFR 追溯闭环**：每个核心构件、端口与运行节点必须绑定所属 `NFR` / `FR` 的 `requirement_ids`（防 `DES-ORPHAN-01`），并将高可用/性能类 `AcceptanceCriterion.verified_by_element_ids` 关联至对应架构节点或网关构件；命名须严格对齐 `GlossaryTerm`（防 `GLS-DRIFT-01`）。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建系统组件架构与服务部署拓扑",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_iface_lock",
      "kind": "interface",
      "name": "IQuotaLockService",
      "package_id": "<pkg_arch_id>",
      "requirement_ids": ["<req_nfr_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_comp_booking",
      "kind": "component",
      "name": "BookingGatewayComponent",
      "logical_name": "预约接入网关",
      "package_id": "<pkg_arch_id>",
      "requirement_ids": ["<req_fr_id>", "<req_nfr_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_comp_sched",
      "kind": "component",
      "name": "ScheduleCoreComponent",
      "logical_name": "排班锁号核心组件",
      "package_id": "<pkg_arch_id>",
      "requirement_ids": ["<req_nfr_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_node_k8s",
      "kind": "node",
      "name": "OutpatientClusterNode",
      "logical_name": "门诊高可用计算节点",
      "package_id": "<pkg_arch_id>",
      "requirement_ids": ["<req_nfr_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_real",
      "kind": "realization",
      "name": "提供锁号接口",
      "source_id": "$el_comp_sched",
      "target_id": "$el_iface_lock"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_dep",
      "kind": "dependency",
      "name": "RPC 调用",
      "source_id": "$el_comp_booking",
      "target_id": "$el_iface_lock"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_deploy",
      "kind": "dependency",
      "name": "部署于",
      "stereotype": "deploy",
      "source_id": "$el_comp_sched",
      "target_id": "$el_node_k8s"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_comp",
      "kind": "component",
      "name": "L2_系统组件架构图",
      "level": "L2",
      "owner_package_id": "<pkg_arch_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_c_book",
      "diagram_id": "$diag_comp",
      "element_id": "$el_comp_booking",
      "node_type": "component",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_c_iface",
      "diagram_id": "$diag_comp",
      "element_id": "$el_iface_lock",
      "node_type": "interface",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_c_sched",
      "diagram_id": "$diag_comp",
      "element_id": "$el_comp_sched",
      "node_type": "component",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_comp",
      "relation_id": "$rel_real",
      "kind": "realization",
      "source_node_id": "$n_c_sched",
      "target_node_id": "$n_c_iface",
      "label": "提供"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_comp",
      "relation_id": "$rel_dep",
      "kind": "dependency",
      "source_node_id": "$n_c_book",
      "target_node_id": "$n_c_iface",
      "label": "调用"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_dep",
      "kind": "deployment",
      "name": "L2_物理部署拓扑图",
      "level": "L2",
      "owner_package_id": "<pkg_arch_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_d_node",
      "diagram_id": "$diag_dep",
      "element_id": "$el_node_k8s",
      "node_type": "node",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_d_sched",
      "diagram_id": "$diag_dep",
      "element_id": "$el_comp_sched",
      "node_type": "component",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dep",
      "relation_id": "$rel_deploy",
      "kind": "dependency",
      "source_node_id": "$n_d_sched",
      "target_node_id": "$n_d_node",
      "label": "<<deploy>>"
    }
  ]
}
```

## 布局与终验

- 为新建的各架构图分别执行 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 执行 `validate_project`、`query_project(scope="architecture_overview")` 与 `query_project(scope="traceability")`，确认 `UML-INT-02`、`DES-ORPHAN-01` 与 `GLS-DRIFT-01` 全部清零，且不存在循环依赖与越权依赖方向。
