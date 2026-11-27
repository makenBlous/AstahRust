---
name: requirement-tracing
description: Use when the human asks for 需求追溯 or 需求跟踪 from requirements onto 用例 or 构件 already stored in a project. Also when a named target might be missing and must not be invented.
---

# 需求追溯与全链路闭环校验

本技能负责执行 V2 项目的 **阶段 ④ 四重客观印证**：维护需求与各层模型元素之间的精确多对多追溯关系，依托 `query_project(scope="traceability")` 核对 4 列设计覆盖核对表与成员级 OOAD 缺口，并通过 `validate_project` 将全量 10 类静态规则码清零。

工具调用契约见 `plugin/modeling/SKILL.md`，**严禁手改项目 JSON**。

## 核心铁律：跨图复用同一 `SemanticElement.id`

在 AstahRust V2 双层语义架构中，`SemanticElement` 存储在项目级仓库，`NodePresentation` 只是元素在特定图表中的视觉投影：

- **严禁为建立追溯而重复 `upsert_element` 新建同名节点**！
- 若需求已在 L0 用例或 L1 类图绑定某个 `SemanticElement`（例如 `Appointment`），要在时序图或状态机或需求追溯图中引用它时，**只能使用同一个 `element_id` 调用 `add_node_presentation`** 在目标图中新增投影。
- 若目标元素在当前项目中确实不存在，应先检查是漏建还是人类尚未确认，再在授权下通过 `apply_batch` 补建，严禁凭空捏造无关元素充数。

## 四维追溯绑定清单

要让一条 `RequirementSpec` 达成 `TraceabilityConclusion::FullLoop`（深层闭环），必须落实以下四重绑定：

1. **源条款溯源（`source_clause_ids`）**：需求必须引用至少一条有效的 `SourceClause.id`（清除 `SRC-UNMAPPED-01`）。
2. **需求拍板态（`status`）**：需求状态必须经人类或流程通过 `confirm_requirement` 拍板为 `"confirmed"`（清除 `REQ-OPEN-01`）。
3. **语义元素绑定（`element.requirement_ids`）**：
   - `functional`（`FR`）需求：**必须同时覆盖** 列 2「业务与流程设计」（`flow_elements`：`use_case` / `process` / `lifeline` / `action` 等）与 列 3「领域模型与数据表」（`model_db_elements`：`class` / `interface` / `service` / `state` / `table` 等），且至少有一个元素已投影到图表上；
   - `business_rule`（`BR`）与 `non_functional`（`NFR`）需求：至少绑定至列 3 `model_db_elements` 并完成图表投影；
   - **禁止孤儿设计**：每个非注记/伪节点核心 `SemanticElement` 的 `requirement_ids` 都必须非空（清除 `DES-ORPHAN-01`）。
4. **验收标准印证（`acceptance_criteria`）**：每条 `AcceptanceCriterion` 的 `verified_by_element_ids` 或 `verified_by_relation_ids` 必须绑定真实存在的语义元素或关系（如 `alt` 组合片段、带 `guard` 的状态转移或物理 `er-non-identifying` 关系，清除 `REQ-AC-03`）。

## 使用 `query_project(scope="traceability")` 诊断核对表

调用 `query_project(path, scope="traceability", requirement_id?)` 后，系统实时返回 `TraceabilityReport`：

### 1. 四级覆盖率漏斗（`metrics`）
- `clause_decomposition_rate`（L1 条款拆解率）：有效原文条款中被拆解引用的比例，目标 `1.0`；
- `requirement_confirmation_rate`（L2 需求确认率）：`Confirmed` 需求占比，目标 `1.0`；
- `deep_coverage_rate`（L3 架构深层覆盖率）：`conclusion == "full_loop"` 需求占比，目标 `1.0`；
- `ac_verification_rate`（L4 验收标准印证率）：已绑定设计元素或关系的 `AC` 占比，目标 `1.0`。

### 2. 四列设计覆盖核对表（`rows[]`）
逐行核对：
- **列 1 专业需求**：`code`、`category`、`priority`、`status`、`title`；
- **列 2 业务与流程设计（`flow_elements`）**：L0/L1 用例、DFD 加工/存储、时序生命线与活动节点；
- **列 3 领域模型与数据表（`model_db_elements`）**：L1/L2 类、接口、服务、构件、状态机状态与物理 ER 表；
- **列 4 覆盖状态（`conclusion`）**：`full_loop`（深层闭环）、`shallow`（浅层覆盖）、`uncovered`（完全未覆盖）。

### 3. 成员级 OOAD 补建（`missing_ooad_members` + `provision_ooad_member`）

当需求 `ooad.behaviors` 或 `ooad.attributes` 中提取的方法/属性/字段尚未在目标类或表上实现时，`row.missing_ooad_members` 会精确列出缺口（导致 `conclusion` 停留在 `shallow`）。

**补建操作**：直接通过 `apply_batch` 提交 `provision_ooad_member` 指令，无需重写整个元素：

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "补建 OOAD 缺失成员以闭合 FR-01",
  "ops": [
    {
      "op": "provision_ooad_member",
      "requirement_id": "<req_id>",
      "target_element_id": "<target_class_or_table_id>",
      "kind": "method",
      "member_dsl": "+ cancelSlot(reason: String): void"
    }
  ]
}
```

- `kind` 可选 `"method"`、`"attribute"` 或 `"column"`；
- `provision_ooad_member` 会自动解析 `member_dsl`、幂等追加成员到目标元素、将 `requirement_id` 写入元素 `requirement_ids`，并回填对应 `ooad` 条目的 `target_element_id`。

## 10 类静态规则码清零指南（`validate_project`）

调用 `validate_project(path)` 并逐一消解：

| 规则码 | 触发原因 | 消解动作 |
| :--- | :--- | :--- |
| `SRC-UNMAPPED-01` | 有效原文条款未被任何需求引用 | 补建 `upsert_requirement` 覆盖或确认无业务含义后置 `ignored: true` |
| `REQ-OPEN-01` | 存在 `assumption` / `question` 需求 | 与人类确认后执行 `confirm_requirement` 拍板转正 |
| `REQ-UNCOV-01` | 需求无任何设计元素引用 | 补建或关联领域元素写入 `requirement_ids` |
| `REQ-SHALLOW-02` | 需求处于 `shallow` 态 | 补全流程/模型双侧要素、调用 `provision_ooad_member` 补成员、完善 `AC` 绑定并确认已投影 |
| `REQ-AC-03` | `AC` 未绑定验证元素或关系 | 通过 `upsert_requirement` 写入 `verified_by_element_ids` / `verified_by_relation_ids` |
| `DES-ORPHAN-01` | 核心元素 `requirement_ids` 为空 | 补充关联所属 `RequirementSpec.id` |
| `GLS-DRIFT-01` | 命名或描述命中 `forbidden_synonyms` | 按 `GlossaryTerm` 标准中英文重命名元素或成员 |
| `DFD-BAL-01` | DFD 加工或存储缺少入流或出流 | 补齐缺失的数据流关系与图上边投影 |
| `UML-INT-02` | 接口无 `realization` 或核心元素零投影 | 为接口补充实现关系；为未上图的语义元素添加 `add_node_presentation` |
| `ER-FK-03` | `fk: true` 外键列所属表无出向 ER 关系 | 补充 `er-identifying` 或 `er-non-identifying` 关系指向主表 |

## 汇报规范

追溯核对完成后，向人类报告：
1. 项目绝对路径；
2. 四级漏斗指标数值；
3. 尚未 `full_loop` 的需求列表及所缺维度（flow / model_db / `missing_ooad_members` / `AC`）；
4. `validate_project` 剩余问题清单（按规则码分类），并说明本轮执行了哪些 `provision_ooad_member` 或关系补全。
