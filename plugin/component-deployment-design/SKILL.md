---
name: component-deployment-design
description: "Use when the human asks for a 组件图, a 部署图, or both, from a .docx or an existing project. This is not a request for 架构设计, 时序图, 活动图, or 状态机."
---

# 组件图与部署图设计

本技能专注软件构件依赖（`component`）与运行环境物理拓扑（`deployment`）的精确建模。工具调用契约与通用工程规则见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**。

## 何时使用

- 人类明确要求画组件图、部署图或同时绘制两张图，或要求修改已有组件图/部署图。
- 若涉及全局多视角架构规划（含组合结构与 NFR 分解），请协同 `plugin/architecture-design/SKILL.md`。

## 元素与关系规范

1. **组件图（`kind: "component"`）**：
   - 允许核心元素：`component`（软件模块/微服务/SDK）、`interface`（提供/需求接口）、`port`（对外端口）、`service`；
   - 关系类型：`realization`（构件实现接口，防 `UML-INT-02`）、`dependency`（构件调用依赖）、`association`；
   - **禁止**把机器或物理服务器画在组件图上。
2. **部署图（`kind: "deployment"`）**：
   - 允许核心元素：`node`（物理服务器、容器集群、客户端设备或云环境）、`artifact`（可执行包、镜像、配置制品）、`component`（复用组件图中的构件 ID 进行部署投影）；
   - 关系类型：`dependency`（可配 `stereotype: "deploy"` / `"manifest"`，从 `component`/`artifact` 指向 `node`）或 `association`（网络通信链路，可标注协议/端口）；
   - **禁止**把普通业务类（`class`）直接当成部署运行节点；若缺乏环境或构件命名，必须先询问人类再建图。
3. **跨图复用同一语义 ID**：同一个 `component` 在组件图与部署图中必须指向同一个 `SemanticElement.id`，不得重复 `upsert_element`。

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
- 运行 `validate_project` 确认所有组件/工件/节点均有 `requirement_ids`（无 `DES-ORPHAN-01`）且无零投影元素（无 `UML-INT-02`）。
