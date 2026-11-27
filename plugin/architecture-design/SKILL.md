---
name: architecture-design
description: "Use when the human asks for 架构设计 from a .docx or an existing project, or asks to rename, add, or rewire that architecture. This is not the request for a standalone 时序图, 活动图, 状态机, 组件图, or 部署图."
---

# 系统架构设计（多层级组件、部署与内部结构协同）

架构设计用于将系统级非功能需求（`NFR`：高并发、容灾隔离、安全边界、服务拆分）及核心功能模块规划为分层多视图架构，覆盖 `component`（组件图）、`deployment`（部署图）与 `composite-structure`（组合结构图）。

工具调用契约见 `plugin/modeling/SKILL.md`，单纯绘制组件与部署图亦可参考 `plugin/component-deployment-design/SKILL.md`。**严禁手改 JSON**。

## 何时使用

- 人类要求完成系统或子系统的架构设计、服务边界划分、构件依赖梳理、部署拓扑或构件内部端口装配。
- 需求基线中包含吞吐、隔离、异步解耦、容灾与部署约束等 `NFR`。

## 架构视图选型与分层映射

AstahRust V2 支持 15 种标准图表，架构设计按正文实际需要选用以下三种图种（一般归属 `level: "L2"` 或 `"L1"`）：

| 架构视角 | `DiagramKind` | 核心 `SemanticKind` | 核心 `RelationKind` |
| :--- | :--- | :--- | :--- |
| 模块拆分与契约依赖 | `component` | `component`、`interface`、`port`、`service` | `realization`、`dependency`、`association` |
| 运行节点与物理部署 | `deployment` | `node`、`artifact`、`component` | `dependency`、`association` |
| 构件内部装配与端口连接 | `composite-structure` | `component`、`port`、`class`、`service` | `composition`、`dependency`、`association` |

## 架构建模硬约束

1. **接口必须被实现（防 `UML-INT-02`）**：凡在架构中定义 `interface` 暴露服务契约，必须建立提供方 `component` 或 `service` 到该 `interface` 的 `realization` 关系。
2. **跨图语义同源**：部署图与组合结构图中引用的构件，必须复用组件图中已创建的 `component` `SemanticElement.id` 添加 `NodePresentation`，严禁为部署图再建一套同名重复 `component`。
3. **NFR 追溯闭环**：每个核心构件、端口与运行节点必须绑定所属 `NFR` / `FR` 的 `requirement_ids`（防 `DES-ORPHAN-01`），并将高可用/性能类 `AcceptanceCriterion.verified_by_element_ids` 关联至对应架构节点或网关构件。
4. **构件内部细化挂载**：仅当正文描述了某构件内部部件装配时，才创建 `kind: "composite-structure"` 并设置 `owner_element_id` 指向该构件及 `parent_diagram_id` 指向上层组件图。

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
- 执行 `validate_project` 与 `query_project(scope="traceability")` 确认所有接口均已实现且无孤儿构件或未投影元素。
