---
name: data-flow-design
description: Use when the human asks for a 数据流图 or DFD, or the requirement describes data moving among external people or systems, transforms, and stores. Also when those data-flow nodes or flow edges must be added, renamed, or removed. Not for control flow or an activity diagram.
---

# 数据流图（DFD 分层流与平衡校验）

数据流图（`kind: "data-flow"`）用于表达数据在外部实体、加工处理与数据存储之间的流动与归宿，常用于 **第 1 阶（`level: "L0"`）上下文数据流** 与 **第 2 阶（`level: "L1"`）子系统加工分解**。

工具调用契约见 `plugin/modeling/SKILL.md`，**严禁手改 JSON**；若正文描述的是控制流步骤或分支审批，请使用 `plugin/activity-diagram-design/SKILL.md`。

## 强类型元素与数据流规范

1. **三类标准 `SemanticKind`**：
   - `external_entity`：系统外部的人、组织或外部系统（也可用复用自用例图的 `actor`，但禁止用 `class`/`table` 充当外部实体）；
   - `process`：对输入数据进行转换或计算的功能加工节点（可附 `code` 如 `"P1"`, `"P2"` 区分层级编号）；
   - `data_store`：持久化的数据存放处（如预约记录表、排班缓存）；
   - **全部绑定 `requirement_ids`**（防 `DES-ORPHAN-01`）。
2. **数据流边（`RelationKind::DataFlow`）**：
   - `kind: "data-flow"`，`name` 与 `EdgePresentation.label` 填写流动的数据名词短语（如 `"挂号申请单"`, `"锁号凭证"`），不写纯控制词。
3. **强制流平衡规则（防 `DFD-BAL-01`）**：
   - 静态校验规则 `DFD-BAL-01` 要求：**每一个 `process` 和 `data_store` 节点在语义层与所在图内必须同时具备至少 1 条入流（`in_deg >= 1`）和 1 条出流（`out_deg >= 1`）**；
   - 任何「黑洞加工（只进不出）」或「无源之水（只出不进）」均会触发 `DFD-BAL-01` 告警。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "构建 L0 上下文数据流图并确保加工与存储流平衡",
  "ops": [
    {
      "op": "upsert_element",
      "ref_id": "$el_ext_patient",
      "kind": "external_entity",
      "name": "患者终端",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_proc_book",
      "kind": "process",
      "name": "P1 挂号锁号处理",
      "code": "P1",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_element",
      "ref_id": "$el_ds_appt",
      "kind": "data_store",
      "name": "D1 预约单存储",
      "code": "D1",
      "package_id": "<pkg_l0_id>",
      "requirement_ids": ["<req_fr1_id>"]
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_df_in",
      "kind": "data-flow",
      "name": "预约请求参数",
      "source_id": "$el_ext_patient",
      "target_id": "$el_proc_book"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_df_write",
      "kind": "data-flow",
      "name": "锁号写入记录",
      "source_id": "$el_proc_book",
      "target_id": "$el_ds_appt"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_df_read",
      "kind": "data-flow",
      "name": "预约单回执数据",
      "source_id": "$el_ds_appt",
      "target_id": "$el_proc_book"
    },
    {
      "op": "upsert_relation",
      "ref_id": "$rel_df_out",
      "kind": "data-flow",
      "name": "挂号结果凭证",
      "source_id": "$el_proc_book",
      "target_id": "$el_ext_patient"
    },
    {
      "op": "create_diagram",
      "ref_id": "$diag_dfd",
      "kind": "data-flow",
      "name": "L0_门诊挂号数据流图",
      "level": "L0",
      "owner_package_id": "<pkg_l0_id>"
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_ext",
      "diagram_id": "$diag_dfd",
      "element_id": "$el_ext_patient",
      "node_type": "external_entity",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_proc",
      "diagram_id": "$diag_dfd",
      "element_id": "$el_proc_book",
      "node_type": "process",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_node_presentation",
      "ref_id": "$n_ds",
      "diagram_id": "$diag_dfd",
      "element_id": "$el_ds_appt",
      "node_type": "data_store",
      "x": 0.0,
      "y": 0.0
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dfd",
      "relation_id": "$rel_df_in",
      "kind": "data-flow",
      "source_node_id": "$n_ext",
      "target_node_id": "$n_proc",
      "label": "预约请求参数"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dfd",
      "relation_id": "$rel_df_write",
      "kind": "data-flow",
      "source_node_id": "$n_proc",
      "target_node_id": "$n_ds",
      "label": "锁号写入记录"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dfd",
      "relation_id": "$rel_df_read",
      "kind": "data-flow",
      "source_node_id": "$n_ds",
      "target_node_id": "$n_proc",
      "label": "预约单回执数据"
    },
    {
      "op": "add_edge_presentation",
      "diagram_id": "$diag_dfd",
      "relation_id": "$rel_df_out",
      "kind": "data-flow",
      "source_node_id": "$n_proc",
      "target_node_id": "$n_ext",
      "label": "挂号结果凭证"
    }
  ]
}
```

## 布局与闭环自检

- 新建后调用 `auto_layout(path, diagram_id, preserve_pinned=true)`；
- 立即调用 `validate_project` 确认 `DFD-BAL-01` 为 0 告警，并检查 `query_project(scope="traceability")` 中 `flow_elements` 已收录对应加工与存储。
