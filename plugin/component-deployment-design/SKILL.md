---
name: component-deployment-design
description: "Use when the human asks for a 组件图, a 部署图, or both, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 活动图, or 状态机."
---

# 组件图与部署图设计（Szyperski 构件契约与分布式生产拓扑准则）

本技能以 **Clemens Szyperski 构件软件工程（契约组装与封装边界）** 与 **分布式生产部署工程准则** 为核心，专注软件构件依赖（`component`）与运行环境物理拓扑（`deployment`）的精确建模。工具调用契约与通用工程规则见 `plugin/modeling/SKILL.md`，宏观多视图与分层依赖规划见 `plugin/architecture-design/SKILL.md`。**严禁手改 JSON**。

## 何时使用

- 人类明确要求画组件图、部署图或同时绘制两张图，或要求修改已有组件图/部署图。
- 若涉及全局多视角架构规划（含 4+1 视图、组合结构与 NFR 战术分解），请协同 `plugin/architecture-design/SKILL.md`。

## Clemens Szyperski 构件工程原则（`component` 图）

构件不是简单的代码目录，而是**具备显式契约接口、隐藏内部实现且可独立替换部署的软件单元**：

1. **提供接口（Provided Interface）vs 需求接口（Required Interface）**：
   - **提供接口（Provided Interface）**：构件向外承诺履行的服务契约。建模时由提供方 `component` 或 `service` 建立 `realization` 关系指向 `interface`（防 `UML-INT-02`）；
   - **需求接口（Required Interface）**：构件完成自身职责所依赖的外部契约。建模时由消费方 `component` 建立 `dependency` 关系指向所需 `interface`，**严禁消费方跳过 `interface` 直接耦合提供方内部实现类**，确保未来可无痛替换实现。
2. **`port` 端口契约边界**：
   - 当构件对外暴露多个通道（如面向外部接入的 REST 端口与面向内部异步总线的事件端口）或需要隔离入站/出站流量边界时，使用 `SemanticKind::Port`（`kind: "port"`）显式声明构件边界交互点，使内外部连线统一收口至端口。
3. **组件图语义边界（`kind: "component"`）**：
   - 允许核心元素：`component`（软件模块/微服务/SDK）、`interface`（提供/需求接口）、`port`（对外契约端口）、`service`；
   - 关系类型：`realization`（构件实现提供接口）、`dependency`（构件消费需求接口或模块调用依赖）、`association`；
   - **禁止**把物理服务器、容器宿主机或云节点画在组件图上。

## 编译期制品、运行期构件与计算节点三元分离（`deployment` 图）

在部署视图中，必须严格区分以下三种不同生命周期的工程实体：

| 语义元素 (`kind`) | 工程定义与典型实例 | 核心关系映射 |
| :--- | :--- | :--- |
| **`artifact`**（编译/交付期代码制品） | 经构建打包产出的静态交付物，如 `outpatient-api.jar`、Docker 容器镜像、静态前端包、配置清单 | 通过 `dependency(stereotype: "manifest")` 指向它所具体化/打包的逻辑 `component` |
| **`component`**（运行期逻辑单元） | 被加载执行的软件模块或服务实体。**跨图复用同一语义 ID**：必须直接复用组件图中已创建的 `component` `SemanticElement.id` 添加 `NodePresentation`，严禁重复 `upsert_element` | 通过 `realization` / `dependency` 表达服务契约，或直接通过 `deploy` 映射到计算节点 |
| **`node`**（基础设施计算节点） | 承载执行的物理或虚拟计算环境，如物理服务器、K8s 集群节点、数据库实例、负载均衡器、客户端设备 | 接收来自 `artifact` 或 `component` 的 `dependency(stereotype: "deploy")`；节点之间通过 `association` 表达网络通信链路 |

> **禁止事项**：严禁把普通业务类（`class`）直接当成部署运行节点；若原文缺乏环境节点或构件命名，必须先询问人类或标记需求澄清，不得静默伪造。

## 部署拓扑工程审查五维清单

绘制或评审 `deployment` 部署图时，必须逐一核查以下五个生产可靠性维度：

1. **① 单点故障排查（SPOF）**：
   - 核心网关、无状态应用节点、缓存与数据库主节点是否标明了主备、多副本集群（如 Cluster / Active-Standby）或负载均衡冗余？任何承载核心 `NFR` 的单实例节点都必须显式暴露风险或补全冗余节点。
2. **② 故障域与容灾隔离（Availability Zone / Region）**：
   - 关键有状态节点与高可用计算集群是否体现跨可用区（Multi-AZ）或跨机房/跨区域灾备隔离，防止单一电力、网络或宿主机故障导致全业务不可用。
3. **③ 网络安全隔离带（DMZ / 应用区 / 数据区）**：
   - 外网接入区（DMZ，放置反向代理/API 网关）、受保护的应用计算区与核心数据持久化区（数据库/对象存储）是否分层清晰；**严禁 DMZ 或公网节点越权直连底层数据区节点**。
4. **④ 跨节点网络协议与超时标注**：
   - `node` 与 `node` 之间的 `association` 网络通信链路，必须在 `name` / `label` 中清晰标注传输协议、端口或关键通信策略（如 `HTTPS/443`、`gRPC/9090 (timeout 2s)`、`JDBC-TLS/5432`）。
5. **⑤ 扩展性瓶颈识别**：
   - 明确区分可水平弹性扩缩容的无状态计算节点与受限于状态同步/单主写入的瓶颈节点（如单主写数据库、本地内存会话节点），确保扩展策略与系统 `NFR` 一致。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建组件图与部署图并建立部署映射",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_comp_api",
      "kind": "component",
      "name": "OutpatientApiService",
      "package_id": "<pkg_l2_id>",
      "requirement_ids": ["<req_fr_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_art_bin",
      "kind": "artifact",
      "name": "outpatient-api.jar",
      "package_id": "<pkg_l2_id>",
      "requirement_ids": ["<req_nfr_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_node_app",
      "kind": "node",
      "name": "AppServer-01",
      "package_id": "<pkg_l2_id>",
      "requirement_ids": ["<req_nfr_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_manifest",
      "kind": "dependency",
      "name": "打包制品",
      "stereotype": "manifest",
      "source_id": "$el_art_bin",
      "target_id": "$el_comp_api"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_deploy",
      "kind": "dependency",
      "name": "部署运行",
      "stereotype": "deploy",
      "source_id": "$el_art_bin",
      "target_id": "$el_node_app"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_comp",
      "kind": "component",
      "name": "L2_核心组件图",
      "level": "L2",
      "owner_package_id": "<pkg_l2_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_comp",
      "diagram_id": "$diag_comp",
      "element_id": "$el_comp_api",
      "node_type": "component",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_dep",
      "kind": "deployment",
      "name": "L2_运行部署图",
      "level": "L2",
      "owner_package_id": "<pkg_l2_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_node",
      "diagram_id": "$diag_dep",
      "element_id": "$el_node_app",
      "node_type": "node",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_art",
      "diagram_id": "$diag_dep",
      "element_id": "$el_art_bin",
      "node_type": "artifact",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dep",
      "relation_id": "$rel_deploy",
      "kind": "dependency",
      "source_node_id": "$n_art",
      "target_node_id": "$n_node",
      "label": "<<deploy>>"
    }
  ]
}
```

## 布局与自检

- 为新建图表执行 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 运行 `validate_project` 确认所有组件/接口/端口/工件/节点均有 `requirement_ids`（无 `DES-ORPHAN-01`）、命名符合 `GlossaryTerm`（无 `GLS-DRIFT-01`）、无未实现接口或零投影元素（无 `UML-INT-02`），并逐项完成部署拓扑五维清单核查。
