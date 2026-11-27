---
name: requirements-engineering
description: Use when the human asks for 需求工程 from a .docx or from their own wording, including 干系人, 目标, 功能需求, 质量需求, 约束, or 术语表, and is not asking for 用例 or 需求追溯.
---

# 需求工程（V2 全链路结构化基线）

本技能负责四阶全链路工程闭环的 **阶段 ① 与阶段 ②**：将原始输入锚定为带词性标注的 `SourceDocument`，执行 **Abbott OOAD 动名词五维分析法** 与 **1:N 复合拆解（`FR` / `BR` / `NFR`）**，运行 **六维工程缺口探针** 显式记录假设或疑问，并沉淀统一领域词典 `GlossaryTerm` 与可验证 `AcceptanceCriterion`。

只允许使用 8 个 V2 MCP 工具（`extract_docx`、`create_project`、`query_project`、`apply_batch`、`auto_layout`、`validate_project`、`rollback_journal`、`export_diagram`），**严禁直接手改项目 JSON**，协议与通道规范见 `plugin/modeling/SKILL.md`。

## 何时使用

- 人类提供 `.docx` 需求文档、SRS Markdown 文本或口述业务描述，要求梳理需求基线、领域术语、功能需求（FR）、业务规则（BR）、非功能需求（NFR）与验收标准（AC）。
- 人类要求补充、拆分、澄清或拍板确认已有项目中的需求条目。

## 阶段 ①：原文切片锚定与词性标注

无论输入形态如何，**必须先将原始依据持久化为一等公民 `SourceDocument`**，严禁跳过原文直接凭记忆或文件名臆造需求：

1. **无格式 `.docx` 输入**：先调用 `extract_docx(path)` 提取结构化 `markdown`、`sections` 与预切片的 `clauses`（含稳定 `SRC-01`, `SRC-02`... 编码、`ClauseKind` 与启发式 `annotations`）。若工具报错则立即停止并向人类报告，不得猜测正文。
2. **SRS Markdown 或口述原话输入**：按标题、段落、列表项与表格行切分为稳定 `SRC-01..` 条款，标注 `format`（`srs_markdown` 或 `plain_text`）及 `ClauseKind`（`heading` / `paragraph` / `list_item` / `table_row`）。
3. **过滤无效噪声与标注词性**：
   - 封面、目录、纯标题或寒暄等无实质需求含义的条款标记 `ignored: true`，避免污染覆盖率分母；
   - 为有效条款补充 `annotations: Vec<ClauseAnnotation>`，标记三类 `PosKind`：
     - `noun_object`：候选领域对象/实体/角色名词；
     - `verb_behavior`：核心业务动作/服务行为动词；
     - `constraint_metric`：阈值、时延、唯一性、并发量等约束指标。

## 阶段 ②：1:N 复合拆解、OOAD 提取与六维探针

在一次或少数几次 `apply_batch` 事务中完成基线入库（支持 `$ref` 临时变量跨操作绑定）：

### 1. 统一领域词典（`upsert_glossary_term`）

提取高频核心领域名词建立 `GlossaryTerm`：
- `term_zh` / `term_en`：中英文标准命名（如「预约单 / Appointment」）；
- `definition`：领域边界定义；
- `forbidden_synonyms`：明确禁止在后续类、接口、表与属性命名中漂移使用的同义词，防止触发 `GLS-DRIFT-01`。

### 2. 1:N 复合拆解与三分法（`upsert_requirement`）

一段复合原文必须拆解为多条独立原子化的 `RequirementSpec`（同一 `source_clause_ids` 可被 1:N 多条需求共同溯源）：
- `category: "functional"`（编号 `FR-01..`）：系统向参与者提供的业务能力与交互流；
- `category: "business_rule"`（编号 `BR-01..`）：业务校验、权限边界、状态流转守卫与计费/风控规则；
- `category: "non_functional"`（编号 `NFR-01..`）：性能时延、并发吞吐、幂等唯一、容灾审计与合规约束；
- `category: "goal"`（可选）：高阶业务目标。

### 3. Abbott OOAD 五维要素提取（`ooad: OoadExtraction`）

每条需求必须同步沉淀结构化 OOAD 映射线索，供后续阶段自动核对与一键补建：
- `objects`：候选语义对象 `{ term, target, kind }`（`kind` 可取 `actor` / `use_case` / `class` / `interface` / `service` / `table` 等真实 `SemanticKind`）；
- `behaviors`：候选操作方法 `{ term, member_dsl, member_name, kind: "method" }`（标准成员 DSL 如 `+ cancelSlot(reason: String): void`）；
- `attributes`：候选属性或字段 `{ term, member_dsl, member_name, kind: "attribute" | "column" }`（如 `- status: AppointmentStatus`）；
- `metrics`：量化指标 `{ label, value }`（如 `{ "label": "锁号响应时间", "value": "< 150ms" }`）。

### 4. 六维工程缺口探针（严禁静默硬编）

对每条核心需求逐项扫描六个工程维度，发现原文未明确说明的规则缺口时，**严禁自行静默硬编**：
1. **角色与外部边界**：谁发起、谁审批、是否有外部系统回调？
2. **前置与后置条件**：执行前需要什么状态或凭证，完成后产生什么副作用？
3. **逆向与异常边界**：超时、库存/号源不足、重复提交、并发冲突如何处理？
4. **状态生命周期闭环**：有哪些合法终态与中间态，退单/取消守卫阈值是多少？
5. **数据口径与留痕规则**：字段精度、逻辑删除还是物理删除、是否保留审计快照？
6. **非功能与合规约束**：P99 耗时、幂等唯一键、脱敏或权限隔离要求？

若探针命中缺口：
- 必须将 `status` 显式设为 `"assumption"`（写明 `probe_dimension` 与白话化的 `gap_note` 说明假设依据）或 `"question"`（待人类回答）；
- 严禁擅自设为 `"confirmed"`；人类拍板确认后，使用 `confirm_requirement` 转正为 `"confirmed"`。

### 5. 结构化验收标准（`acceptance_criteria`）

每条核心需求沉淀至少一条 `AcceptanceCriterion`（`AC-01..`），清晰描述可验证的正常/异常判定条件，初始 `verified_by_element_ids` 与 `verified_by_relation_ids` 置空，待建模阶段绑定印证图元。

## 批量事务 JSON 示例

```json
{
  "path": "<项目绝对路径.json>",
  "summary": "导入源文档、领域术语与 1:N 结构化需求基线",
  "ops": [
    {
      "op": "upsert_source_document",
      "ref_id": "$src_1",
      "title": "业务需求说明书",
      "format": "docx",
      "clauses": [
        {
          "id": "$cl_1",
          "code": "SRC-01",
          "kind": "paragraph",
          "section": "1.1 核心流程",
          "text": "患者提交预约挂号，若号源不足则返回候补提示；就诊前两小时内禁止在线退号。",
          "ignored": false,
          "annotations": [
            { "pos": "noun_object", "phrase": "患者" },
            { "pos": "noun_object", "phrase": "预约挂号" },
            { "pos": "verb_behavior", "phrase": "提交" },
            { "pos": "constraint_metric", "phrase": "就诊前两小时内" }
          ]
        }
      ]
    },
    {
      "op": "upsert_glossary_term",
      "ref_id": "$gls_1",
      "term_zh": "预约单",
      "term_en": "Appointment",
      "definition": "锁定指定科室排班号源的就诊凭证",
      "forbidden_synonyms": ["抢号单", "排队票"]
    },
    {
      "op": "upsert_requirement",
      "ref_id": "$req_fr1",
      "code": "FR-01",
      "category": "functional",
      "priority": "P0",
      "status": "confirmed",
      "title": "在线预约挂号与候补",
      "description": "患者选择排班锁号，无号时返回候补提示。",
      "source_clause_ids": ["$cl_1"],
      "acceptance_criteria": [
        {
          "id": "$ac_1",
          "code": "AC-01",
          "description": "号源充足时锁号成功，无号时进入候补分支",
          "verified_by_element_ids": [],
          "verified_by_relation_ids": []
        }
      ],
      "ooad": {
        "objects": [
          { "term": "预约单", "target": "Appointment", "kind": "class" }
        ],
        "behaviors": [
          {
            "term": "锁号",
            "member_dsl": "+ lockSlot(scheduleId: Long): Boolean",
            "member_name": "lockSlot",
            "kind": "method"
          }
        ],
        "attributes": [],
        "metrics": []
      }
    },
    {
      "op": "upsert_requirement",
      "ref_id": "$req_br1",
      "code": "BR-01",
      "category": "business_rule",
      "priority": "P0",
      "status": "assumption",
      "title": "就诊前两小时退号冻结守卫",
      "description": "距就诊时段不足两小时禁止在线取消预约。",
      "probe_dimension": "状态生命周期闭环",
      "gap_note": "假设由状态机取消转移守卫校验时间差，超期需线下人工核验",
      "source_clause_ids": ["$cl_1"],
      "acceptance_criteria": [],
      "ooad": { "objects": [], "behaviors": [], "attributes": [], "metrics": [] }
    }
  ]
}
```

## 自检与输出要求

提交后立即调用 `validate_project(path)` 与 `query_project(path, scope="traceability")`：
- 确认 `SRC-UNMAPPED-01` 已清零（`clause_decomposition_rate == 1.0`）；
- 向人类清晰列出：已录入的 `SourceClause` 列表、领域词典与禁用同义词、按 `FR` / `BR` / `NFR` 分类的拆解结果，以及所有处于 `assumption` / `question` 待拍板项（写明 `probe_dimension` 与 `gap_note`），请人类确认后再进入 `plugin/modeling/SKILL.md` 准备闸门。
