---
name: requirements-engineering
description: Use when the human asks for 需求工程 from a .docx, SRS Markdown, or their own wording, including 问题边界, 干系人, 领域术语表, EARS 规范化, 功能需求, 业务规则, 非功能需求, 约束, or 工程缺口澄清, and is not asking for 用例图 or 需求追溯.
---

# 需求工程（V2 全链路结构化基线）

本技能负责四阶全链路工程闭环的 **阶段 ① 与阶段 ②（含显式假设拍板闸门）**：依据 **Michael Jackson 问题框架（Problem Frames）** 锚定系统边界并将原始输入持久化为带词性标注的 `SourceDocument`，融合 **Eric Evans DDD 统一语言（Ubiquitous Language）**、**Mavin EARS 五大无歧义句式（对标 IEEE 29148 可验证性准则）**、**Abbott 动名词五维映射与 1:N 原子拆解（`FR` / `BR` / `NFR`）**，以及 **Robertson Volere 六维工程缺口探针与显式假设拍板闸门**，沉淀统一领域词典 `GlossaryTerm` 与可验证 `AcceptanceCriterion`。

全系统精准提供 **10 个 V2 MCP 工具**（`extract_docx`、`create_project`、`query_project`、`apply_batch`、`auto_layout`、`validate_project`、`rollback_journal`、`export_diagram`、`export_code`、`sync_code`），**严禁直接手改项目 JSON**；全局协议、16 种 `DiagramKind` 与通道规范见 `plugin/modeling/SKILL.md`。

## 何时使用

- 人类提供 `.docx` 需求文档、SRS Markdown 文本或口述业务描述，要求梳理问题边界、领域术语、功能需求（FR）、业务规则（BR）、非功能需求（NFR）与验收标准（AC）。
- 人类要求补充、拆分、消除二义性、澄清或拍板确认已有项目中的需求条目。

## 阶段 ①：原文切片锚定、问题框架定界与词性标注

无论输入形态如何，**必须先将原始依据持久化为一等公民 `SourceDocument`**，严禁跳过原文直接凭记忆或文件名臆造需求：

1. **无格式 `.docx` / `.emmx` 输入**：
   - 中小文档直接调用 `extract_docx(path)` 提取结构化 `markdown`、`sections` 与预切片的 `clauses`；
   - **百页级大型商业 SRS 或多源脑图输入**：先调用 `extract_docx(path, mode="toc", code_prefix="SRS")` 读取完整目录与各章条款编码起止区间，再按章节分页调用 `extract_docx(path, mode="section", section_query="<章节>", limit=100)` 精读正文；严禁跳过原文直接凭记忆或文件名臆造需求。
   - **大文档零拷贝入库与区间溯源**：在 `apply_batch` 中优先使用 `{"op":"import_docx_source","ref_id":"$src_srs","docx_path":"...","title":"...","code_prefix":"SRS"}` 直接导入全部条款，可用 `set_clauses_ignored` 批量屏蔽目录/封面/模板噪声；写 `upsert_requirement` 时，`source_clause_ids` 支持直接填 `"SRS-0452"` 或闭区间 `"SRS-0450..SRS-0478"`（自动展开区间内所有非 `ignored` 条款），并通过 `query_project(scope="sources", query="unmapped_summary")` 核对尚未拆解的条款区间，逐段清零 `SRC-UNMAPPED-01`。
2. **SRS Markdown 或口述原话输入**：按标题、段落、列表项与表格行切分为稳定 `SRC-01..` 条款，标注 `format`（`srs_markdown` 或 `plain_text`）及 `ClauseKind`（`heading` / `paragraph` / `list_item` / `table_row`）。
3. **Michael Jackson 问题框架（Problem Frames）边界界定**：
   在筛选与拆解条款前，先厘清三元问题边界，避免范围失真：
   - **现实环境（World / Problem Domain）**：独立于软件存在的物理实体、业务角色、外部机构与现实规则；
   - **待建系统（Machine）**：由目标软件负责计算、状态裁决与持久化落盘的自动化核心；
   - **边界共享现象（Shared Phenomena）**：World 与 Machine 交互边界上双方可观测的现象，按控制权分为三类：
     - **触发事件（Triggered Events）**：外部环境主动向系统发起的请求或信号（如“患者提交挂号申请”）；
     - **状态观测（Observable States）**：外部环境可感知的系统状态或查询视图（如“候补队列状态”）；
     - **受控指令（Controlled Commands）**：系统向外发送的约束、回执或驱动动作（如“锁定号源并下发电子凭证”）。
   - **定界红线**：**严禁把纯线下人工步骤**（如“导诊员口头指引患者到窗口排队”）或**纯内部实现细节**（如“使用 Redis Lua 脚本加锁”）误作系统业务需求；前者标记 `ignored: true` 避免污染覆盖率分母，后者下沉至 L1/L2 架构设计。
4. **过滤无效噪声与标注词性**：
   - 封面、目录、纯标题、寒暄或纯线下人工行政步骤标记 `ignored: true`；
   - 为有效条款补充 `annotations: Vec<ClauseAnnotation>`，标记三类 `PosKind`：
     - `noun_object`：候选领域对象/实体/外部角色名词；
     - `verb_behavior`：核心业务动作/服务行为动词；
     - `constraint_metric`：阈值、时延、唯一性、并发量等约束指标。

## 阶段 ②：统一语言、EARS 规范化、1:N 拆解与 OOAD 映射

在一次或少数几次 `apply_batch` 事务中完成基线入库（支持 `$ref` 临时变量跨操作绑定）：

### 1. Eric Evans DDD 统一语言（`upsert_glossary_term`）

提取高频核心领域名词并明确概念边界，建立 `GlossaryTerm`：
- `term_zh` / `term_en`：界定清晰的中英文标准命名（如「预约单 / Appointment」）；
- `definition`：领域语义边界与业务职责定义，确保同一限界上下文内“一词一义”；
- `forbidden_synonyms`：**同义词防火墙**——明确禁止在后续类、接口、数据表、枚举与属性命名中漂移使用的混用词（如禁用“抢号单”“排队票”），预防静态规则 `GLS-DRIFT-01`。

### 2. Mavin EARS 五大无歧义句式与 IEEE 29148 可验证性准则

改写并沉淀 `RequirementSpec.description` 与 `AcceptanceCriterion.description` 时，强制采用 **EARS（Easy Approach to Requirements Syntax）五大标准句式**，彻底消除自然语言二义性：

| EARS 句式类型 | 标准语法模板 | 适用需求类别 |
| :--- | :--- | :--- |
| **普适型（Ubiquitous）** | 系统应当 `<动作或全局不变量>` | 始终成立的全局能力或安全/审计底线（`FR` / `NFR`） |
| **事件驱动型（Event-Driven）** | 当 `<触发事件>` 发生时，系统应当 `<响应行为>` | 参与者交互、回调通知与异步处理（`FR`） |
| **状态驱动型（State-Driven）** | 在处于 `<前置状态或条件>` 期间，系统应当 `<持续约束或行为>` | 业务守卫、冻结窗口与状态期行为（`BR`） |
| **异常拦截型（Unwanted Behavior）** | 若 `<异常或违例条件>` 发生，则系统应当 `<拦截、补偿或告警动作>` | 边界校验、超限熔断与并发冲突处理（`BR` / `NFR`） |
| **可选特性型（Optional Feature）** | 在包含 `<配置开关/特定角色特性>` 的情况下，系统应当 `<特定行为>` | 多租户、VIP 特权或分阶段启用特性（`FR` / `BR`） |

> **不可测试模糊词黑名单（对标 IEEE 29148 可验证性准则）**：
> 在需求描述与 AC 中**严禁出现无法量化测试的模糊词**，包括但不限于：**“快速、迅速、高效、友好、美观、灵活、稳定、合理、适当、尽可能、尽量、支持相关处理、若干、等等”**。必须将模糊表述转化为可观测阈值（如 `P99 < 150ms`）、枚举终态或具体边界条件。

### 3. 1:N 原子拆解与 `FR` / `BR` / `NFR` 正交分离（`upsert_requirement`）

一段复合原文必须拆解为多条单一职责、正交分离的原子化 `RequirementSpec`（同一 `source_clause_ids` 可被 1:N 多条需求共同溯源）：
- `category: "functional"`（编号 `FR-01..`）：系统向参与者提供的业务能力与共享交互流；
- `category: "business_rule"`（编号 `BR-01..`）：业务校验阈值、权限边界、状态转移守卫与计费/风控规则；
- `category: "non_functional"`（编号 `NFR-01..`）：性能时延、并发吞吐、幂等唯一、容灾审计与合规约束；
- `category: "goal"`（可选）：高阶业务目标。

### 4. Abbott 动名词语法五维映射（`ooad: OoadExtraction`）

依据 Abbott 语法分析法，将原文词性标注映射为结构化 OOAD 线索，供后续阶段自动核对与 `provision_ooad_member` 一键补建：
- `objects`（名词/主宾语）：候选语义对象 `{ term, target, kind }`（`kind` 可取 `actor` / `use_case` / `class` / `interface` / `service` / `table` 等真实 `SemanticKind`）；
- `behaviors`（及物/不及物动词）：候选操作方法 `{ term, member_dsl, member_name, kind: "method" }`（标准成员 DSL 如 `+ cancelSlot(reason: String): void`）；
- `attributes`（所有格/修饰名词）：候选属性或字段 `{ term, member_dsl, member_name, kind: "attribute" | "column" }`（如 `- status: AppointmentStatus`）；
- `metrics`（数量/时间/约束副词）：量化指标 `{ label, value }`（如 `{ "label": "锁号响应时间", "value": "< 150ms" }`）。

### 5. 结构化验收标准（`acceptance_criteria`）

每条核心需求沉淀至少一条基于 EARS 条件的 `AcceptanceCriterion`（`AC-01..`），清晰描述可客观判定的正常/异常验证标准，初始 `verified_by_element_ids` 与 `verified_by_relation_ids` 置空，待建模阶段绑定印证图元（清零 `REQ-AC-03`）。

## 阶段 ③：Robertson Volere 六维工程缺口探针与显式假设拍板闸门

借鉴 Robertson Volere 需求规格探针体系，对每条核心需求逐项扫描六个工程维度；发现原文未明确说明的边界缺口时，**严禁自行静默硬编**：
1. **角色与外部边界**：谁发起、谁审批、是否有外部系统回调或辅参与者协同？
2. **前置与后置条件**：执行前需要什么状态或凭证，完成后产生什么领域事件或持久化副作用？
3. **逆向与异常边界**：超时、库存/号源不足、重复提交、并发冲突与回滚补偿如何处理？
4. **状态生命周期闭环**：有哪些合法终态与中间态，退单/取消守卫阈值是多少？
5. **数据口径与留痕规则**：字段精度与币种/时区口径、逻辑删除还是物理删除、是否保留审计快照？
6. **非功能与合规约束**：P99 耗时、幂等唯一键、敏感字段脱敏或行级权限隔离要求？

**显式假设拍板闸门（Explicit Assumption Gate）**：
- 若探针命中缺口，必须将 `status` 显式设为 `"assumption"`（写明 `probe_dimension` 与白话化的 `gap_note` 说明假设依据与待验证风险）或 `"question"`（待人类回答）；
- **严禁将存在未决缺口的需求擅自设为 `"confirmed"`**；
- 只有经人类评审拍板确认后，方可通过 `apply_batch` 的 `confirm_requirement`（附 `resolved_note`）转正为 `"confirmed"`（清零 `REQ-OPEN-01`），作为进入设计建模的准入闸门。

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
      "description": "当患者提交预约挂号请求时，系统应当校验目标排班余号；若余号充足则锁定号源并生成预约单，若余号不足则返回候补提示。",
      "source_clause_ids": ["$cl_1"],
      "acceptance_criteria": [
        {
          "id": "$ac_1",
          "code": "AC-01",
          "description": "当排班余号 >= 1 时，提交挂号应返回状态为已锁定的预约单且余号减 1；当余号 == 0 时，应返回候补提示且不生成有效预约单。",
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
      "description": "在处于距就诊时段开始不足 2 小时的期间，若患者发起在线退号请求，则系统应当拦截取消操作并提示改走线下核验。",
      "probe_dimension": "状态生命周期闭环",
      "gap_note": "假设由状态机取消转移守卫校验时间差（cutoff < 2h），超期需导诊台线下人工特批核验",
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
- 自检所有 `description` 与 `acceptance_criteria` 是否已按 EARS 句式消除模糊词；
- 向人类清晰列出：问题边界（World / Machine 界定与 `ignored` 过滤项）、已录入的 `SourceClause` 列表、领域词典与禁用同义词、按 `FR` / `BR` / `NFR` 分类的拆解结果，以及所有处于 `assumption` / `question` 的显式假设待拍板项（写明 `probe_dimension` 与 `gap_note`），请人类拍板确认后再进入 `plugin/modeling/SKILL.md` 准备闸门。
