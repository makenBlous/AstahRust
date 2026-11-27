# AstahRust 下一代建模工作台设计规范（Zero-Compatibility V2）

> **日期**：2026-11-27  
> **状态**：已拍板定稿（正式基线）  
> **前端交互视觉原型**：[workbench-preview.html](../../prototypes/workbench-preview.html)  
> **调研依据**：
> - [StarUML 8.1.0 深度调研报告](../../research/staruml-8.1.0-analysis.md)
> - [Astah Professional 12.0.0 提炼报告](../../research/astah-12.0.0-analysis.md)
> - [Tauri v2 规范对标与存量代码清退审计报告](../../research/tauri2-and-legacy-audit.md)

---

## 1. 意图与核心设计哲学

AstahRust 旨在打造一款面向 **AI Agent 与人类工程师双向实时协同** 的本地优先软件工程建模工作台。当人类提供与本工具无关的 `.docx` 需求文档或口头架构指令时，任意兼容 MCP（Model Context Protocol）与 Skill 文本的 AI 宿主都能通过结构化语义事务工具自动完成分层建模与可阅读排布；与此同时，人类设计师在 Tauri v2 桌面工作台中以接近传统专业建模 IDE 的流畅度进行可视化拖拽、连线、局部视图裁剪、规则审校与精细化微调，双方通过原子 JSON 文件与后端事件总线实现零冲突、无感实时同步。

本架构的设计哲学直接吸取业界两大标杆产品的精华，并贯彻**零兼容代码彻底重构**：

1. **StarUML 8.1.0 的极简低噪外壳**：
   - **高克制 UI 密度**：取消冗余常驻图标条与阻塞式模态弹窗；所有侧栏、底部抽屉、Minimap 均可独立折叠或一键进入专注模式。
   - **图种感知动态工具箱**：左侧图元栏严格按当前激活图种动态过滤，仅默认展开高频常用分组，折叠高级分组。
   - **键盘优先与内联编辑**：双击图元即在原地弹出浮动 `QuickEdit` 条，内置单行成员 DSL 表达式解析（如 `+ remark: String`、`cancel(reason: String): void`）；配备 `Ctrl+K`（兼容 `Ctrl+P`）全局命令面板；严格隔离 `Delete`（仅移出当前视图）与 `Ctrl+Delete`（从语义仓库彻底删除）。
2. **Astah Professional 12.0.0 的严谨工程内核**：
   - **语义与视图彻底分离（Single Semantic Source, Multiple Diagram Presentations）**：语义元素（包、类、接口、属性、方法、表、列、加工、数据存储、状态、用例、关系）与图表投影（坐标、宽高、颜色、折点、局部显隐开关）完全解耦并支持双向索引。修改一次语义名称或成员，所有引用该元素的图表同步刷新。
   - **分层建模能力**：单项目支持多级命名空间（`PackageNode` 嵌套树）、元素挂载子图下钻（`L0 上下文 → L1 领域/交互/存储 → L2 状态机`）、单图实例级成员过滤（如仅在本图隐藏 `private` 成员）、ER 图逻辑/物理/双名切换视图、静态规则码校验与 `.docx` 需求条款追溯。
3. **零兼容彻底重构原则**：
   - 彻底废除初代 v1 扁平 `ProjectFile` 格式（`schema_version: 1`）、早期 `.asta` 逆向实验代码、前后端重复领域逻辑及 `setInterval` 轮询机制。全系统统一采用 `schema_version: 2` 权威结构，不留任何 v1 降级分支或格式迁移兼容包袱。

---

## 2. 目标、非目标与反目标

### 2.1 目标（Goals）
- **双层权威模型**：在 Rust `crates/model` 建立 `schema_version = 2` 的强类型领域模型，彻底分离语义层与视图投影层，支持跨图共享语义元素与多层次子图下钻。
- **确定性布局与专业图元**：在 `crates/diagram` 实现分图种自动布局（Sugiyama 分层、时序图二维约束、树形/辐射布局）并支持局部增量布局，配合前端多态 SVG/React Flow 节点渲染全部 15 种建模视图的核心符号体系。
- **事务化 MCP 与结构化需求提取**：在 `crates/project` 与 `crates/mcp` 实现基于 `quick-xml` 的结构化 `.docx` 提取、唯一单调 ID 生成、跨进程文件锁、原子写盘、事务日志与回滚机制、以及面向语义/视图的 8 个批量化 MCP 工具。
- **规范化 Tauri v2 桌面端**：以 `tauri::State` 为唯一运行时权威、`tauri::menu` 构建原生菜单、`notify` 文件监听 + `app.emit` 实时推送变更，配合严格的 CSP 与 `capabilities` 权限边界。
- **领域无关的 AI 建模闭环**：全面重写 `plugin/*` 17 篇 Skills 与参考文档，AI 严格依据本次需求正文创建结构化模型，不依赖任何写死关键词、不依赖 `"|"` 字符串拼接黑魔法、不限制于 10 个固定词汇。

### 2.2 非目标（Non-Goals）
- **不保留 `.asta` 二进制导入/解析**：不再维护或拆分 `archive.rs`、`inventory.rs`、`graph.rs`、`ser.rs` 或任何 Java `ObjectOutputStream` 逆向代码，也不捆绑 JRE、Launch4j、RLM 或 yFiles。
- **不保留 v1 扁平 JSON 兼容**：不再支持读取或自动迁移旧版 `version: 1` `ProjectFile` 或 `sample-project.json`。
- **不做跨项目只读引用**：多项目间保持完全清爽独立的项目会话与文件边界，不引入跨工程只读外部依赖图、版本锁定或只读引用角标。
- **不嵌入重型语言运行库或商业授权**：不引入 QuickJS、OSGi 或全量 14 语言 `tree-sitter` 代码生成/逆向器（保留聚焦高效的 Rust 建模核心与 Mermaid/SVG 导出）。

### 2.3 反目标（Anti-Goals，出现即判定架构回归）
- 在顶栏堆砌密集多排图标按钮，或用模态弹窗阻塞日常改名/加属性操作。
- 使用 `"类名 | 属性 | 操作"` 或 `"table 表名 | PK id"` 等 `"|"` 字符串拼接协议替代结构化字段。
- 在前端（TypeScript）重新实现模型校验、ID 生成器、文件轮询或 4 列网格假布局。
- 使用 `len + 1` 生成实体 ID（会导致删除后新增 ID 碰撞）。
- 依赖写死的特定需求文档词语（如电商示例词汇）才能正确建图或校验。

---

## 3. 已拍板的架构决策

### 决策 1：彻底清退 `.asta` 及逆向遗产代码
- **决定**：从仓库中彻底删除 `crates/project/src/{archive.rs, inventory.rs, graph.rs, ser.rs}`、`crates/model/src/project_file.rs`、旧版逆向 `Model`/`Figure`/`Fact` 结构以及 `crates/cli` 中所有 `open|xml|diagrams|layout|elements|svg|graph|save|plugins|files` 逆向验证子命令，移除 `.env.example` 与 `scripts/dev.ps1` 中的 `JAVA_HOME`、`ASTAHRUST_UI`、`ASTAHRUST_PROJECT` 残留。
- **理由**：`.asta` 逆向使命已完成（已提炼至 [astah-12.0.0-analysis.md](../../research/astah-12.0.0-analysis.md)）；继续保留 `ser.rs`（733 行）与相关实验代码只会污染依赖、增加维护面并诱发新旧模型割裂。

### 决策 2：全面采用 Tauri v2 + React 18 + TypeScript + `@xyflow/react` 规范底座
- **决定**：
  1. 将 `apps/canvas/src-tauri` 纳入根目录 `Cargo.toml` 的 `[workspace]`，删除 `apps/canvas/src-tauri/Cargo.lock` 与其内部的空 `[workspace]`。
  2. 启用严格 CSP（移除 `"csp": null`），在 `capabilities/default.json` 声明 `"$schema"` 与最小作用域权限（`core`、`dialog`、`fs`、`event`）。
  3. 桌面端采用 `tauri::State<'_, AppState>` 管理多独立打开项目会话与写盘保护窗口；使用 `tauri::menu` 构建原生系统菜单（替代 DOM 伪菜单栏）；使用 `notify` 监听已打开项目文件变更并通过 `app.emit("project-updated", ...)` 实时推送至前端（彻底删除 `setInterval(1500)` 轮询、`project_file_stamp` 和 9 个并发控制 ref）。
  4. 清理 `apps/canvas/src/App.tsx` 760 行巨石组件及 `project.ts` 重复领域逻辑，按职责拆分为状态 Store、命令客户端、原生画布包装（`@xyflow/react`）、多态节点/边渲染器、侧栏与检查器模块。

### 决策 3：原子 JSON（`schema_version: 2`）+ 跨进程文件锁实现双向无感协同
- **决定**：
  1. 所有项目文件采用单一权威 JSON 格式（`schema_version: 2`），排序确定性序列化（`serde_json::to_string_pretty` + `BTreeMap` 键序）。
  2. 任何写入（无论来自 MCP Server 还是 Tauri 桌面端）统一经由 `crates/project` 的文件锁（`fs2` / `std::fs::File::lock` 建议锁或同目录 `.lock` 锁文件）与「写入同目录临时文件 -> `sync_all` -> 原子 `rename` 覆盖目标文件」管线完成，杜绝半截文件或并发写覆盖。
  3. 桌面端 `AppState` 维护当前已打开项目的最近写入指纹（内容 SHA-256 或自写事务标记）：自写触发的 `notify` 事件静默消抖忽略；外部 MCP 进程写入的变更则瞬间触发后端重新校验并推送增量载荷到前端画布，同时更新底部 `Agent 变更日志`。

### 决策 4：清爽独立多项目切换 + 单项目多级命名空间 + 元素挂载子图下钻
- **决定**：
  1. **多独立项目工作区切换**：桌面端 `AppState` 允许同时打开并缓存多个彼此完全独立的本地项目文件（每个项目绑定独立的绝对路径、项目状态与回滚历史），用户通过顶栏项目胶囊在多个独立项目间瞬时切换、新建或关闭，**不支持也不实现任何跨项目只读引用**。
  2. **单项目多级命名空间**：单个项目内部通过 `PackageNode`（`id`, `name`, `parent_id`）支持任意深度的业务域/系统分层命名空间（如 `03_领域模型 / domain`、`04_数据存储 / persistence`）。
  3. **元素挂载子图下钻（L0 → L1 → L2）**：支持将任意语义元素（如 DFD L0 核心加工、UML 用例、领域类）通过 `DiagramDocument.owner_element_id` 与 `parent_diagram_id` 挂载 1 张或多张子图（例如从 L0 用例下钻至 L1 时序图、从 L1 类下钻至 L2 状态机图）。图元节点右上角显示 `⊞` 下钻角标，点击即可导航进入子图；进入子图后画布左上角自动出现极简情境面包屑（`父图名称 › 当前子图名称`）支持一键返回。

---

## 4. 开发者 IDE 界面布局规范

界面骨架与交互细节以已确认的静态原型 [workbench-preview.html](../../prototypes/workbench-preview.html) 为蓝本实现（严格采用独立多项目切换，移除任何跨项目只读引用与锁角标逻辑）：

```text
+------------------------------------------------------------------------------------+
| 顶栏 (38px): [原生MenuBar由tauri::menu接管] | [独立项目切换胶囊 ▾] | [Ctrl+K 搜索栏] | [左/右/底/专注/Agent胶囊/主题] |
+-----------------+-----------------------------------------------+------------------+
| 左侧栏 (256px)  | 中央主工作区 (flex: 1)                        | 右侧栏 (272px)   |
| ┌─模型导航器──┐ | [打开的标签: 📄 项目需求 | 图Tab1 | 图Tab2 | +] | ┌─多态检查器───┐ |
| │[模型树|图层级| ├─────────────────────────────────────────────┤ │需求检查器:     │ |
| │ 追溯]       │ | ┌─(项目需求 Tab) 42px 导览顶栏──────────────┐ │ │[规格|动名词|溯源]│
| │ 00_需求工程 │ | │ ①原文➔需求拆解 | ②需求➔设计覆盖核对 | 词典 │ │ │                │
| │ (6项专业树) │ | │ 筛选胶囊 | +粘贴/导入 | [生成建模草图 ➔]  │ │ │模型检查器:     │
| │ 包/元素/图树│ | └───────────────────────────────────────────┘ │ │[属性|视图|需求]│
| ├─图元工具栏──┤ | ┌─(画布 Tab) 情境面包屑: 父图 › 本图────────┐ │ │                │
| │[选择V|抓手H]│ | │ @xyflow/react 无限画布 / L0➔L1➔L2 向导弹窗│ │ │ OOAD [+补建]   │
| │ 常用分组(展开)│ | │  · ⊞ 下钻 / QuickEdit / Delete隔离       │ │ │ 覆盖透视开关   │
| │ 高级分组(折叠)│ | │  · Coverage Lens 透视染色                │ │ │ 多选需求绑定   │
| └─────────────┘ | ├─────────────────────────────────────────────┤ └────────────────┘ |
|                 | | 底部抽屉 (默认收起): [Agent 变更日志 | 模型校验]               |
+-----------------+-----------------------------------------------+------------------+
| 状态栏 (26px): [当前项目 · 层级与图种 · 当前选区]              [校验数] · [缩放比例] |
+------------------------------------------------------------------------------------+
```

### 4.1 38px 极简顶栏（TopBar）与原生菜单
- **极简 UI 铁律（顶栏零新增按钮）**：顶栏严格维持原有控件密度，**不新增任何按钮**；工程视图统一收敛为中央多标签栏中的单一标签 **`📄 项目需求`**（内含 `① 原文 ➔ 需求拆解` 与 `② 需求 ➔ 设计覆盖核对` 两子视图），由左侧栏置顶 `00_需求工程` 目录树或 `追溯` 分段一键打开或直达切换。
- **系统原生菜单栏**：由 Rust 侧 `tauri::menu` 构建并托管 `文件`（新建/打开/保存/另存为/关闭当前项目/导出 SVG & Mermaid）、`编辑`（撤销/重做/从当前图移除 `Delete`/从模型彻底删除 `Ctrl+Delete`）、`模型`（新建包/新建图/规则校验）、`视图`（左/右/底部面板切换、专注模式、深浅主题）、`布局`（当前图整理布局、局部重排）、`Agent`（查看变更日志、回滚最近一批变更），点击事件通过 `on_menu_event` 路由。
- **顶栏前端控件**（高度 `38px`）：
  - **独立项目切换胶囊**：展示当前激活项目名及已打开独立项目数（如 `工作区 · 2`），点击弹出工作区切换浮层（列出已打开的独立项目，支持切换、打开本地 `.json` 项目、新建项目、关闭项目）。
  - **中央命令面板触发框（`Ctrl+K` / `Ctrl+P`）**：点击或快捷键呼出模糊检索面板，覆盖已打开项目、需求规格、术语、图表、语义元素、包与内置命令，支持键盘上下选择回车直达跳转。
  - **右侧 6 个紧凑开关**：左侧栏显隐开关、右侧检查器显隐开关、底部抽屉开关、`专注` 按钮（一键隐藏左右及底部所有停靠面板）、`Agent · N 批新变更` 状态胶囊（有外部 Agent 新变更时高亮脉动提示，点击展开底部日志抽屉）、`浅色 / 深色` 主题切换按钮（默认浅色工程纸面感 / StarUML 风格暗色）。

### 4.2 左侧栏（256px）：模型导航器 + 动态图元工具栏
1. **上区：模型导航器**（支持整区折叠，内部分 3 个分段标签）：
   - **模型树**：
     - 顶部固定置顶 **`00_需求工程`** 6 项专业分层树（默认**一级展开、二级明细收起**，保持视觉聚焦与低噪音）：
       1. `📄 原始需求文档`（统计段落数，点击直达 `📄 项目需求` 的 `① 原文 ➔ 需求拆解`）；
       2. `📊 设计覆盖核对`（展示闭环计数，点击直达 `② 需求 ➔ 设计覆盖核对`）；
       3. `功能性需求 (FR)`（按分类折叠收纳 FR 条目）；
       4. `业务与状态规则 (BR)`（按分类折叠收纳 BR 条目，含待确认状态圆点计数）；
       5. `性能与质量要求 (NFR)`（展示量化 SLA 徽标，如 `<200ms` / `99.95%`）；
       6. `🔤 候选领域对象词典`（统计词条数，点击打开或切换词典浮层）。
     - **支持直接从左侧 `00_需求工程` 需求树拖拽任意 `FR/BR/NFR` 条目到中央画布图元上建立需求追溯绑定**（自动追加至目标 `SemanticElement.requirement_ids`）。
     - 下方按 `PackageNode` 多级嵌套展示包、语义元素、元素在多少张图中被投影（`×N` 徽标，未投影元素标示 `未投影` 提醒）、以及挂接在包或元素下的子图入口。
   - **图层级**：以 `L0 → L1 → L2` 缩进树形直观呈现全部图表及父子下钻关系，双击打开或切换标签。
   - **追溯**：顶部展示紧凑摘要卡（条款拆解率 / 需求确认率 / 架构深层覆盖率 / 验收标准印证率）与一键跳去 `① 原文 ➔ 需求拆解` / `② 需求 ➔ 设计覆盖核对` 的快捷入口；下方列示简洁需求/元素追溯索引，支持一键跳转定位对应原文条款、需求卡片或画布节点。
2. **下区：可折叠 2 列图元工具栏**（默认 2 列网格，节省垂直空间）：
   - 顶部保留极简 `选择 (V)` / `抓手 (H)` 两个模式切换键。
   - 下方根据当前激活画布的 `DiagramKind` 动态加载对应图元工具（激活 `📄 项目需求` 非画布工程视图 Tab 时自动禁用提示），严格分为 **「常用（默认展开）」** 与 **「高级 / 标注（默认折叠）」** 两组。点击节点工具进入单次画布放置模式（顶部出现极简 `点击画布放置新元素 [取消 Esc]` 提示条），点击连线工具进入源节点→目标节点连线模式。

### 4.3 中央多标签工作区（单一工程视图 `📄 项目需求` + `@xyflow/react` 无限画布 + 三阶建模向导）
- **多标签管理栏**：统一混排当前项目已打开的单一工程视图标签 **`📄 项目需求`** 与 **建模画布 Tab**（含层级角标与关闭按钮）及 `+` 新建图按钮；支持从 `L0` 节点点击 `⊞` 角标直接新开并激活其 `L1`/`L2` 子图标签。
- **内置工程视图 **`📄 项目需求`**（合并原文拆解与覆盖核对）**：
  - **42px 导览顶栏**：左侧分段切换 **`① 原文 ➔ 需求拆解`** | **`② 需求 ➔ 设计覆盖核对`**；中部提供重点问题摘要筛选胶囊（`已完成` / `待确认` / `未画完`）；右侧提供 **`候选领域对象词典`** 浮层开关（平时 0 占地，按需弹出审校）、**`+ 粘贴/导入需求`**（导入 `.docx` 或直接粘贴非结构化文本，经后端切片锚定并生成带 `SRC-xx` 与词性标注的 `SourceClause`）与主推进按钮 **`生成建模草图 ➔`**。
  1. **子视图 `① 原文 ➔ 需求拆解`（1:N 纸面聚光灯对照）**：
     - **左栏（连续纸面正文）**：以真实工程纸面排版流式渲染原始文档，每段具备 `SRC-xx` 锚点与状态标记；点击选中某个原话段落时，轻量浮现词性下划线标注（**蓝色** = 对象名词 `PosKind::NounObject`、**紫色** = 行为动词 `PosKind::VerbBehavior`、**青色** = 性能/约束规则 `PosKind::ConstraintMetric`）及 **`➔ 拆出 N 项规格`** 提示胶囊。
     - **中缝箭头微标**：左右两栏中缝渲染流向箭头微标，直观强化「原文 `➔` 规格」因果映射。
     - **右栏（1:N 聚光灯点亮与紧凑单行焦点清单）**：选中左侧某段原话后，右侧实时以聚光灯高亮该原话拆出的全部 `1:N` 规格条目（FR / BR / NFR），其余条目弱化退居背景；默认以紧凑单行呈现（含编号徽标、标题、量化 SLA 胶囊及状态），若为 `Assumption` / `Question` 待确认项，行内直接显示一句白话追问与 **`[确认采纳]`** 按钮；点击任意行手风琴展开补充说明、**OOAD 动名词四维映射**（对象/行为/属性/约束，缺口项带 **`[+ 补建]`** 按钮）、`AC` 验收标准印证及画布关联图元胶囊。
  2. **子视图 `② 需求 ➔ 设计覆盖核对`（4 列清爽核对表）**：
     - 精简为 4 列工程核对表：**`专业需求`**（编号/分类/标题/状态） | **`业务与流程设计`**（`flow_elements`：L0 业务入口与 L1 交互/活动节点胶囊） | **`领域模型与数据表`**（`model_db_elements`：L1 类/服务/状态与物理 ER 表胶囊，含 OOAD 成员级落地缺口提示 `missing_ooad_members`） | **`覆盖状态`**（`✓ 完整闭环` / `⚠ 深度不足` / `✗ 未覆盖` 及 `AC` 印证计数）。
     - 顶部配备 **`仅看未完成项`** 过滤开关；点击任意设计元素胶囊直接切换至目标画布 Tab 并居中闪烁高亮该图元。
- **建模收口闸门 & `L0 ➔ L1 ➔ L2` 三阶渐进建模向导（`ScaffoldWizardModal`）**：
  - 点击 **`生成建模草图 ➔`** 弹出双段式收口向导模态框：
    - **第一部分「① 准备闸门 · 需求基线收口检查」**：
      1. **待确认规则检查**：列出全部未拍板的 `Assumption` / `Question` 及白话追问，支持 **`一键确认采纳建议方案`** 或勾选 `暂跳过未拍板项，仅对已确认需求生成模型`；
      2. **未拆解原话检查**：列出尚未映射任何需求的 `SourceClause`，支持 **`一键拆解此段`**；
      3. **候选名词词典对齐检查**：校验 `GlossaryTerm` 英文/中文命名与 `forbidden_synonyms` 禁用同义词冲突状态。
    - **第二部分「② L0 ➔ L1 ➔ L2 三阶渐进建模预览清单与勾选」**：
      - 按 **`第1阶 L0 宏观边界`**（用例/上下文 DFD）`➔` **`第2阶 L1 类与时序（消化 AC 为 alt/opt 组合片段）`** `➔` **`第3阶 L2 状态与物理 ER（消化 BR/NFR 与约束）`** 展示待生成的图元、关系与成员预览清单，支持分阶勾选生成；
      - 执行时通过底层事务引擎 `generate_three_stage_scaffold` + `apply_batch` 原子写入并记录 `JournalEntry`，执行后可直接在底部抽屉执行 **`整批回滚`**。
- **情境子图面包屑**：当激活画布图表的 `parent_diagram_id` 非空时，在画布左上角悬浮显示极简半透明面包屑（如 `L0 · 订单系统上下文 DFD › L1 · 订单处理 1层 DFD`），点击父图即可回退。
- **多态专业图元渲染**：彻底淘汰单调矩形卡片，按元素与图种渲染专业工程符号：
  - **UML 类/接口/服务/枚举**：三隔间（构造型 + 名称 / 属性区 / 方法区），支持可见性符号 `+ - # ~` 与单图级 `hide_private` 折叠提示；
  - **IE ER 表**：实体标题栏 + 列名/类型 + `PK` / `FK` / `NN` / `UQ` 徽标，随图表 `er_display_mode` 动态渲染逻辑中文名、物理表/列名或双名对照；连线端点支持 IE Crow's Foot 标记（`1 ||`、`0..1 o|`、`1..* |<`、`0..* o<`）；
  - **Yourdon/DeMarco DFD**：圆角编号加工框（含 `P0`/`P1.1` 顶栏编号）、双线外部实体框、上下开口数据存储条（`D1 | 名称`）；
  - **UML 用例图**：标准 Stickman 参与者人形、用例椭圆、虚线系统边界容器；
  - **UML 时序图**：头部生命线盒 + 垂直虚线生命线 + 激活条（Activation）+ 组合片段框（`alt`/`opt`/`loop` 五边形标签与 `[guard]` 虚线分区）+ 水平同步实心箭头/异步开放箭头/虚线返回消息；
  - **UML 状态机图**：实心初始圆 `●`、圆角分格状态盒（含 `entry /`、`do /`、`exit /` 内部行为区）、双环终止圆 `◉`、带 `[guard] / effect` 标签的转换连线。
- **核心画布交互**：
  - **双击浮动 `QuickEdit` 条**：双击画布节点即在图元附近弹出紧凑浮动输入条，首行快速改名，次行内置 DSL 快速追加成员（例如输入 `+ totalPrice: Decimal` 回车直接结构化解析为属性，输入 `cancel(reason: String): void` 解析为带参操作）。
  - **拖拽需求绑定**：支持接收左侧 `00_需求工程` 拖入画布图元的 `RequirementSpec` 载荷，实时建立追溯绑定。
  - **双层删除隔离**：选中图元按 `Delete` 仅删除当前图上的 `NodePresentation` / `EdgePresentation`（保留底层语义元素及其在其他图上的投影）；按 `Ctrl+Delete` 才彻底从 `ProjectDocument` 语义仓库删除元素并级联清理所有图上的投影与关联关系（含 `AcceptanceCriterion` 中的引用）。
  - **连线点击选中与路由**：支持点击连线直接选中并在右侧检查器编辑角色名、多重性、守卫条件或切换直线/正交折线路由。
  - **右下角控制胶囊 & Minimap**：包含 `整理布局`（调用后端 `crates/diagram`）、缩放 `− / 100% / + / 适应`、以及可一键展开/折叠的 Minimap 鹰眼。

### 4.4 右侧全高上下文多态检查器（272px）
右侧检查器根据当前用户选区自动在两种专业上下文模态间切换：
1. **模态 A：`需求检查器`**（当激活 `📄 项目需求` 或选中需求条目 / 原始条款时展示）：
   - **规格定义**：编辑需求分类（FR/BR/NFR/Goal）、优先级、状态（一键拍板转正 `Assumption`/`Question`）、描述、探针缺口说明、量化指标与 `AcceptanceCriterion` 增删改；
   - **动名词拆解**：按 Abbott OOAD 分组展示提取的对象名词（`objects`）、行为方法（`behaviors`）、属性/字段（`attributes`）与约束指标（`metrics`），自动执行**成员级缺口检测**（判断 `member_name` 是否已真实落地到目标类/表的 `attributes`/`operations`/`columns`），缺失项提供一键 **`[+ 补建到类]`**（触发 `ProvisionOoadMember`），并支持**手工追加词条**；
   - **溯源与落点**：展示关联的 `SRC-xx` 原文条款摘录、当前需求已落地的画布设计元素胶囊（点击跳转）及 `AC` 印证连线列表。
2. **模态 B：`模型检查器`**（当选中画布或树中的语义模型元素 / 关系 / 画布空白时展示）：
   - **语义属性**：编辑选中语义元素的结构化字段（名称、逻辑名称、编码 `code`、构造型、包归属、描述、结构化属性列表/方法列表/数据库列 CRUD、状态 `entry/do/exit` 行为，或选中关系的多重性/角色/守卫）；
   - **图元视图**：编辑当前图元或当前画布的视觉配置——节点色板令牌（`default` / `blue` / `emerald` / `amber` / `rose`）、`显示属性`、`显示方法`、**`仅在本图隐藏 private 成员`**、连线风格（`straight` / `orthogonal`）；提供画布级 **`需求覆盖透视染色（Coverage Lens）`** 开关（绿色 `✓ N 项需求` / 琥珀色 `⚠ 含待确认假设` / 虚线灰框 `? 无需求依据`）、**ER 显示模式切换（`逻辑名` / `物理名` / `逻辑+物理双名`）**，以及挂载/跳转到子图的管理入口；
   - **关联需求**：支持勾选/解绑全项目的 `RequirementSpec` 条目（维护 `requirement_ids`），查看关联条目的 `SRC-xx` 原文摘录、探针维度与缺口提示，支持直接编辑/绑定关联的 `AcceptanceCriterion`，并对 `Assumption` / `Question` 执行一键拍板转正。

### 4.5 底部默认收起抽屉 & 26px 状态栏
- **底部抽屉**（默认收起，不挤占画布垂直高度）：
  1. **Agent 变更日志**：按批次展示由 `Agent` 或 `Human` 写入的 `JournalEntry`（时间、摘要、影响图/元素数），每条影响项可点击跳转至对应图表并高亮闪烁目标节点；对最近由 Agent 提交的批次（含三阶建模向导生成批次）提供 **`整批回滚`** 按钮（利用 `before_snapshot` 原子恢复）。
  2. **模型校验**：列出后端静态校验引擎输出的全部问题（涵盖结构规则码 `DFD-BAL-01`、`UML-INT-02`、`ER-FK-03` 与需求全链路规则码 `SRC-UNMAPPED-01`、`REQ-OPEN-01`、`REQ-UNCOV-01`、`REQ-SHALLOW-02`、`REQ-AC-03`、`DES-ORPHAN-01`、`GLS-DRIFT-01`），支持点击问题直接跳转并高亮关联原文、需求卡片或画布图元。
- **状态栏（26px）**：左侧展示 `当前项目名 · 图层级与图种 · 当前选中元素/关系`；右侧展示可点击展开校验抽屉的问题计数按钮及当前缩放百分比。

---

## 5. 双层权威数据模型 Schema（`schema_version: 2`）

所有数据结构由 Rust crate `astahrust-model` 唯一定义，前端 TypeScript 类型从其 Schema 严格映射（不再在前端维护校验与推导逻辑）。

### 5.1 顶层工程、需求基线与命名空间
```rust
pub const SCHEMA_VERSION: u32 = 2;

pub struct ProjectDocument {
    pub schema_version: u32,                               // 固定为 2
    pub id: String,
    pub name: String,
    pub description: String,
    pub next_seq: u64,                                     // 单调递增 ID 计数器，永不因删除回退
    pub source_documents: BTreeMap<String, SourceDocument>,// 原始需求源仓库（一等公民，按 ID 有序）
    pub glossary: BTreeMap<String, GlossaryTerm>,          // 统一术语表（一等公民，按 ID 有序）
    pub requirements: BTreeMap<String, RequirementSpec>,   // 结构化需求规格仓库（一等公民，按 ID 有序）
    pub packages: Vec<PackageNode>,                        // 多级包命名空间
    pub elements: BTreeMap<String, SemanticElement>,       // 语义元素仓库（按 ID 有序）
    pub relations: BTreeMap<String, SemanticRelation>,     // 语义关系仓库（按 ID 有序）
    pub diagrams: BTreeMap<String, DiagramDocument>,       // 图表投影仓库（按 ID 有序）
    pub open_diagram_ids: Vec<String>,
    pub active_diagram_id: Option<String>,
    pub journal: Vec<JournalEntry>,                        // 变更事务与回滚日志
}

pub struct PackageNode {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
}
```

### 5.2 一等公民需求基线与语义层
所有原始需求源、统一术语与结构化需求均作为 `ProjectDocument` 的一等公民独立存储，并由 `SemanticElement.requirement_ids` 建立多对多追溯绑定：

```rust
#[serde(rename_all = "snake_case")]
pub enum SourceFormat { Docx, SrsMarkdown, PlainText }

#[serde(rename_all = "snake_case")]
pub enum ClauseKind { Heading, Paragraph, TableRow, ListItem }

#[serde(rename_all = "snake_case")]
pub enum PosKind { NounObject, VerbBehavior, ConstraintMetric }

pub struct ClauseAnnotation {
    pub pos: PosKind,
    pub phrase: String,
}

pub struct SourceClause {
    pub id: String,
    pub code: String,                    // 稳定条款锚点，如 SRC-01
    pub kind: ClauseKind,
    pub section: String,
    pub text: String,
    pub ignored: bool,                   // 寒暄/封面/目录等无业务含义条款标记
    pub annotations: Vec<ClauseAnnotation>, // 轻量词性下划线标注（蓝=对象名词/紫=行为动词/青=性能规则）
}

pub struct SourceDocument {
    pub id: String,
    pub title: String,
    pub format: SourceFormat,
    pub raw_path: Option<String>,
    pub imported_at: String,
    pub clauses: Vec<SourceClause>,
}

pub struct GlossaryTerm {
    pub id: String,
    pub term_zh: String,
    pub term_en: String,
    pub definition: String,
    pub forbidden_synonyms: Vec<String>, // 禁止在模型命名中漂移使用的同义词
}

// 目录树聚焦三大支柱：Functional (FR), BusinessRule (BR), NonFunctional (NFR)；Goal 为可选高层目标
#[serde(rename_all = "snake_case")]
pub enum RequirementCategory { Functional, BusinessRule, NonFunctional, Goal }

pub enum RequirementPriority { P0, P1, P2 }

#[serde(rename_all = "snake_case")]
pub enum RequirementStatus { Confirmed, Assumption, Question }

pub struct AcceptanceCriterion {
    pub id: String,
    pub code: String,                    // 如 AC-01
    pub description: String,
    pub verified_by_element_ids: Vec<String>,
    pub verified_by_relation_ids: Vec<String>,
}

pub struct OoadObjectRef {
    pub term: String,
    pub target: String,
    pub kind: SemanticKind,
    pub element_id: Option<String>,
}

#[serde(rename_all = "snake_case")]
pub enum OoadMemberKind { Attribute, Method, Column }

pub struct OoadMemberRef {
    pub term: String,
    pub member_dsl: String,
    pub target_element_id: Option<String>,
    pub member_name: String,
    pub kind: OoadMemberKind,
}

pub struct OoadMetric {
    pub label: String,
    pub value: String,
}

pub struct OoadExtraction {
    pub objects: Vec<OoadObjectRef>,
    pub behaviors: Vec<OoadMemberRef>,
    pub attributes: Vec<OoadMemberRef>,
    pub metrics: Vec<OoadMetric>,
}

pub struct RequirementSpec {
    pub id: String,
    pub code: String,                    // 全项目唯一需求编号，如 FR-01, BR-01, NFR-01
    pub category: RequirementCategory,
    pub priority: RequirementPriority,
    pub status: RequirementStatus,
    pub title: String,
    pub description: String,
    pub probe_dimension: Option<String>, // 六维工程缺口探针维度标识
    pub gap_note: Option<String>,        // 假设依据或待澄清缺口说明
    pub source_clause_ids: Vec<String>,  // 溯源指向 SourceClause.id
    pub acceptance_criteria: Vec<AcceptanceCriterion>,
    pub ooad: OoadExtraction,            // Abbott OOAD 动名词五维结构
    pub stakeholder: Option<String>,
}
```

语义元素与成员定义：
```rust
#[serde(rename_all = "snake_case")]
pub enum SemanticKind {
    // 结构与架构
    Class, Interface, AbstractClass, Enum, Service, ValueObject,
    Component, Node, Artifact, Port,
    // 用例
    Actor, UseCase, SystemBoundary,
    // 交互与行为
    Lifeline, CombinedFragment, Action, Decision, ForkJoin, Swimlane,
    InitialNode, FinalNode, ObjectNode,
    // 状态机
    State, InitialState, FinalState, ChoiceState,
    // 数据流与实体关系
    Process, ExternalEntity, DataStore, Table, ErDomain,
    // 需求、脑图与标注
    Requirement, TestCase, MindTopic, Note, Text,
}

#[serde(rename_all = "snake_case")]
pub enum Visibility { Public, Private, Protected, Package }

pub struct AttributeDef {
    pub visibility: Visibility,
    pub name: String,
    pub data_type: String,
    pub multiplicity: Option<String>,
    pub default_value: Option<String>,
}

pub struct ParameterDef {
    pub name: String,
    pub data_type: String,
}

pub struct OperationDef {
    pub visibility: Visibility,
    pub name: String,
    pub params: Vec<ParameterDef>,
    pub return_type: String,
}

pub struct ColumnDef {
    pub name: String,                    // 物理列名
    pub logical_name: Option<String>,    // 逻辑中文名
    pub data_type: String,
    pub pk: bool,
    pub fk: bool,
    pub not_null: bool,
    pub unique: bool,
    pub default_value: Option<String>,
}

pub struct StateBehaviors {
    pub entry: Option<String>,
    pub do_activity: Option<String>,
    pub exit: Option<String>,
}

pub struct SemanticElement {
    pub id: String,
    pub kind: SemanticKind,
    pub name: String,
    pub logical_name: Option<String>,
    pub package_id: Option<String>,
    pub code: Option<String>,
    pub stereotypes: Vec<String>,
    pub description: String,
    pub attributes: Vec<AttributeDef>,
    pub operations: Vec<OperationDef>,
    pub columns: Vec<ColumnDef>,
    pub enum_literals: Vec<String>,
    pub state_behaviors: Option<StateBehaviors>,
    pub requirement_ids: Vec<String>,    // 多对多绑定 RequirementSpec.id
    pub tags: BTreeMap<String, String>,
    pub agent_added: bool,
}
```

关系与端点：
```rust
#[serde(rename_all = "kebab-case")]
pub enum RelationKind {
    Association, Aggregation, Composition, Generalization, Realization, Dependency,
    Include, Extend,
    SyncMessage, AsyncMessage, ReturnMessage,
    Transition, ControlFlow, DataFlow,
    ErIdentifying, ErNonIdentifying,
    Derive, Satisfy, Verify, Trace, NoteLink,
}

#[serde(rename_all = "kebab-case")]
pub enum ErCardinality { One, ZeroOne, OneMany, ZeroMany }

pub struct RelationEnd {
    pub role: Option<String>,
    pub multiplicity: Option<String>,
    pub cardinality: Option<ErCardinality>,
    pub navigable: Option<bool>,
}

pub struct SemanticRelation {
    pub id: String,
    pub kind: RelationKind,
    pub name: String,
    pub source_id: String,
    pub target_id: String,
    pub stereotype: Option<String>,
    pub guard: Option<String>,
    pub effect: Option<String>,
    pub source_end: RelationEnd,
    pub target_end: RelationEnd,
}
```

### 5.3 视图层：`DiagramDocument`、`NodePresentation`、`EdgePresentation`
支持全部 15 种 `DiagramKind`（`label()` 值为：`class`, `use-case`, `sequence`, `communication`, `activity`, `state-machine`, `component`, `deployment`, `composite-structure`, `requirement`, `mind-map`, `data-flow`, `entity-relationship`, `timing`, `matrix`）：

```rust
pub enum DiagramLevel { L0, L1, L2 }

#[serde(rename_all = "snake_case")]
pub enum ErDisplayMode { Logical, Physical, Both }

#[serde(rename_all = "snake_case")]
pub enum EdgeRouteStyle { Straight, Orthogonal }

pub struct Point2D { pub x: f64, pub y: f64 }

pub struct DiagramDocument {
    pub id: String,
    pub kind: DiagramKind,
    pub name: String,
    pub level: DiagramLevel,
    pub owner_package_id: Option<String>,
    pub owner_element_id: Option<String>,     // 挂载父元素（下钻起点）
    pub parent_diagram_id: Option<String>,    // 挂载父图（面包屑回退路径）
    pub er_display_mode: ErDisplayMode,
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
    pub agent_added: bool,
    pub nodes: Vec<NodePresentation>,
    pub edges: Vec<EdgePresentation>,
}

pub struct NodeViewOptions {
    pub show_attributes: bool,
    pub show_operations: bool,
    pub hide_private: bool,
    pub color_token: String,
    pub edge_style: EdgeRouteStyle,
    pub collapsed: bool,
}

pub struct NodePresentation {
    pub id: String,
    pub element_id: Option<String>,           // 指向 SemanticElement.id；纯图形注记等可为 None
    pub custom_title: Option<String>,
    pub custom_guard: Option<String>,         // 供组合片段 alt/opt 使用
    pub custom_else: Option<String>,
    pub node_type: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub pinned: bool,                         // 人类手工拖拽置 true，增量布局保留其坐标
    pub parent_node_id: Option<String>,       // 泳道/边界等嵌套父节点 ID
    pub view: NodeViewOptions,
}

pub struct EdgePresentation {
    pub id: String,
    pub relation_id: Option<String>,          // 指向 SemanticRelation.id
    pub kind: RelationKind,
    pub source_node_id: String,
    pub target_node_id: String,
    pub label: String,
    pub style: EdgeRouteStyle,
    pub waypoints: Vec<Point2D>,
    pub y_offset: Option<f64>,                // 时序图消息 Y 坐标
    pub source_label: Option<String>,
    pub target_label: Option<String>,
}
```

### 5.4 变更事务日志、校验结果与只读追溯诊断模型
```rust
#[serde(rename_all = "snake_case")]
pub enum JournalActor { Agent, Human }

pub struct JournalEntry {
    pub id: String,
    pub timestamp: String,
    pub actor: JournalActor,
    pub summary: String,
    pub ops_count: usize,
    pub affected_diagram_ids: Vec<String>,
    pub affected_element_ids: Vec<String>,
    pub before_snapshot: Option<String>,      // 批提交前紧凑 JSON 快照，支持整批原子回滚
}

#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity { Error, Warning, Info }

pub struct ValidationIssue {
    pub code: String,                         // 如 DFD-BAL-01, UML-INT-02, ER-FK-03, SRC-UNMAPPED-01, REQ-OPEN-01, REQ-UNCOV-01, REQ-SHALLOW-02, REQ-AC-03, DES-ORPHAN-01, GLS-DRIFT-01
    pub severity: ValidationSeverity,
    pub resolved: bool,
    pub message: String,
    pub diagram_id: Option<String>,
    pub element_id: Option<String>,
}
```

以下只读诊断产物由 `crates/project` 实时计算返回给前端工作台与 MCP `query_project(scope="traceability")`，不冗余持久化入 `ProjectDocument`：
```rust
#[serde(rename_all = "snake_case")]
pub enum TraceabilityConclusion { FullLoop, Shallow, Uncovered }

pub struct CoverageMetrics {
    pub total_clauses: usize,
    pub active_clauses: usize,                // ignored == false 的有效原文条款数
    pub mapped_clauses: usize,                // 已被至少一条 RequirementSpec 引用的条款数
    pub clause_decomposition_rate: f64,       // 四级漏斗 L1: 条款拆解率
    pub total_requirements: usize,
    pub confirmed_requirements: usize,
    pub assumption_requirements: usize,
    pub question_requirements: usize,
    pub requirement_confirmation_rate: f64,   // 四级漏斗 L2: 需求确认率
    pub full_loop_requirements: usize,
    pub shallow_requirements: usize,
    pub uncovered_requirements: usize,
    pub deep_coverage_rate: f64,              // 四级漏斗 L3: 架构深层覆盖率
    pub total_acceptance_criteria: usize,
    pub verified_acceptance_criteria: usize,
    pub ac_verification_rate: f64,            // 四级漏斗 L4: 验收标准印证率
}

pub struct TraceElementRef {
    pub element_id: String,
    pub name: String,
    pub kind: SemanticKind,
    pub diagram_ids: Vec<String>,
}

pub struct MissingOoadMember {
    pub kind: OoadMemberKind,
    pub term: String,
    pub member_dsl: String,
    pub member_name: String,
    pub target_element_id: Option<String>,
}

pub struct TraceabilityRow {
    pub requirement_id: String,
    pub code: String,
    pub category: RequirementCategory,
    pub priority: RequirementPriority,
    pub status: RequirementStatus,
    pub title: String,
    pub flow_elements: Vec<TraceElementRef>,      // 列 2「业务与流程设计」：L0 业务入口 + L1 交互/活动流
    pub model_db_elements: Vec<TraceElementRef>,  // 列 3「领域模型与数据表」：L1 领域结构 + L1/L2 状态与物理表
    pub missing_ooad_members: Vec<MissingOoadMember>, // OOAD 成员级落地缺口统计（供一键 [+ 补建]）
    pub ac_total: usize,
    pub ac_verified: usize,
    pub conclusion: TraceabilityConclusion,
}

pub struct TraceabilityReport {
    pub metrics: CoverageMetrics,
    pub rows: Vec<TraceabilityRow>,
}
```

### 5.5 领域引用不变量（Domain Invariants）
以下不变量必须在 `crates/model` 验证通过后才允许落盘：
1. **全局 ID 与编码唯一性**：同一 `ProjectDocument` 中 `source_documents`、所有 `SourceClause.id`、`glossary`、`requirements`、所有 `AcceptanceCriterion.id`、`packages`、`elements`、`relations`、`diagrams`、所有 `NodePresentation.id` 与 `EdgePresentation.id` 均不得重复，且新增 ID 严格由 `next_seq` 递增生成（永不复用已删除 ID）。此外，同文档内 `SourceClause.code` 必须唯一，全项目内 `RequirementSpec.code` 必须唯一且非空。
2. **需求基线与溯源引用完整性**：`RequirementSpec.source_clause_ids` 中的每一个 ID 必须指向 `source_documents` 内真实存在的 `SourceClause.id`；`SemanticElement.requirement_ids` 中的每一个 ID 必须指向 `requirements` 内真实存在的 `RequirementSpec.id`；`AcceptanceCriterion.verified_by_element_ids` 与 `verified_by_relation_ids` 必须分别指向真实存在的 `SemanticElement.id` 与 `SemanticRelation.id`；`OoadObjectRef.element_id` 与 `OoadMemberRef.target_element_id` 若为 `Some(id)` 必须指向真实存在的 `SemanticElement.id`。
3. **语义与父子图引用完整性**：`PackageNode.parent_id` 必须指向存在的包且无环；`SemanticElement.package_id` 必须指向存在的包；`SemanticRelation.source_id`/`target_id` 必须指向存在的 `SemanticElement`；`DiagramDocument.owner_element_id` / `parent_diagram_id` 若非空必须有效且图表层级无环。
4. **视图投影一致性**：`NodePresentation.element_id` 若非空必须指向存在的 `SemanticElement`；`EdgePresentation.relation_id` 若非空必须指向存在的 `SemanticRelation`；`EdgePresentation.source_node_id` 与 `target_node_id` 必须属于同一 `DiagramDocument` 内存在的 `NodePresentation.id`。

---

## 6. Agent 与人类双模态使用规范（四阶全链路闭环）

### 6.1 四阶全链路需求精炼与设计印证闭环
系统以 **「原文切片与词性标注 → Abbott 动名词语法分析法 ➔ 三分法（FR/BR/NFR）+ 六维探针 → 准备闸门 ➔ L0/L1/L2 三阶渐进建模 → 四重客观印证」** 作为 Agent 与人类共同遵循的工程标准闭环：

1. **阶段 ① 原文切片锚定与词性标注**：
   - 无论人类提供无格式 `.docx`、SRS Markdown 还是直接粘贴一段非结构化口头描述，统一通过 `extract_docx`（或纯文本切片函数 `slice_plain_text_clauses`）按标题/段落/列表/表格行切分为带稳定 `SRC-01`, `SRC-02`... 编码的 `SourceClause`，并执行启发式词性标注生成 `annotations: Vec<ClauseAnnotation>`（`PosKind::NounObject` / `VerbBehavior` / `ConstraintMetric`）存入 `SourceDocument`（冗余寒暄或目录标为 `ignored = true`）。
2. **阶段 ② Abbott 动名词语法分析法 ➔ 三分法（FR/BR/NFR）+ 六维工程探针**：
   - Agent 对每份 `SourceDocument` 运用 **Abbott OOAD 动名词语法分析法**，从原话中系统提取候选领域对象（`OoadObjectRef`）、行为方法（`OoadMemberRef` with `OoadMemberKind::Method`）、属性/字段（`OoadMemberRef` with `Attribute` / `Column`）与量化约束（`OoadMetric`）填充至 `RequirementSpec.ooad`（支持 1 段原文 `➔ 1:N` 裂变为多条规格）；
   - 按 **三分法** 精准归类为 **`Functional` (`FR`)**、**`BusinessRule` (`BR`)** 与 **`NonFunctional` (`NFR`)**（可选高层 `Goal`），并同步提炼 **`GlossaryTerm`**（候选领域对象词典，含 `forbidden_synonyms` 禁用同义词）；
   - 强制运行 **六维工程缺口探针**（角色与外部边界、前置与后置条件、逆向与异常边界、状态生命周期闭环、数据口径与留痕规则、非功能与合规约束）：对探针发现的缺口禁止擅自静默臆测，必须生成澄清问题（`RequirementStatus::Question`）或显式标记工程假设（`RequirementStatus::Assumption`，写明 `probe_dimension` 与白话化的 `gap_note`），并在确认后通过 `ConfirmRequirement` 拍板转正为 `Confirmed`；每条 `RequirementSpec` 沉淀结构化 `AcceptanceCriterion`（`AC-xx`）。
3. **阶段 ③ 准备闸门 ➔ `L0 / L1 / L2` 三阶渐进建模**：
   - **准备闸门收口**：建模前必须通过准备闸门检查——拍板或显式跳过未确认 `Assumption`/`Question`、消除未拆解 `SourceClause`、确认候选词典与术语命名无冲突；
   - **三阶渐进建模**：按 **`第1阶 L0 宏观边界（用例图 / 上下文 DFD）➔ 第2阶 L1 领域类与交互时序（消化 AC 为 alt/opt 组合片段）➔ 第3阶 L2 状态机与物理 ER 表（消化 BR/NFR 与索引约束）`** 分层构建，跨图复用同一 `SemanticElement.id` 并绑定 `requirement_ids` 与 `AC` 印证引用；
   - **OOAD 成员级补建闭环**：针对 `ooad.behaviors` / `ooad.attributes` 尚未落地到目标类/表的成员缺口，通过 `apply_batch` 的 **`ProvisionOoadMember`**（桌面端对应 `[+ 补建]` 按钮）按 `member_dsl` 自动解析补齐目标元素的 `attributes`/`operations`/`columns`，并绑定 `requirement_id`。
4. **阶段 ④ 四重客观印证**：
   - **四级覆盖率漏斗**（条款拆解率 → 需求确认率 → 架构深层覆盖率 → 验收标准印证率）；
   - **4 列设计覆盖核对表**（由 `compute_traceability` 实时生成 `TraceabilityReport`，逐行对齐 `专业需求` | `业务与流程设计` (`flow_elements`) | `领域模型与数据表` (`model_db_elements`) | `覆盖状态` (`FullLoop` / `Shallow` / `Uncovered`)，并同步输出 `missing_ooad_members` 成员级缺口清单）；
   - **正反向静态规则码校验**（`validate_project` 必检）：
     - `SRC-UNMAPPED-01`：有效原文条款（`ignored == false`）尚未被任何 `RequirementSpec.source_clause_ids` 覆盖；
     - `REQ-OPEN-01`：存在尚未拍板转正的 `Assumption` 或 `Question` 需求条目；
     - `REQ-UNCOV-01`：存在未被任何 `SemanticElement.requirement_ids` 绑定的需求；
     - `REQ-SHALLOW-02`：需求仅在浅层单图出现、缺乏跨层级结构/交互/状态存储联动（`TraceabilityConclusion::Shallow`）；
     - `REQ-AC-03`：验收标准 `AcceptanceCriterion` 尚未绑定任何设计元素或关系；
     - `DES-ORPHAN-01`：非标注类核心 `SemanticElement` 的 `requirement_ids` 为空（无需求依据的孤儿设计）；
     - `GLS-DRIFT-01`：语义元素名称或描述命中 `GlossaryTerm.forbidden_synonyms` 发生术语漂移；
   - **画布覆盖透视**：右侧 `模型检查器` 开启 `Coverage Lens`，以绿色 / 琥珀色 / 虚线灰框直观呈现闭环健康度。

### 6.2 MCP 工具契约（8 个核心工具）
`crates/mcp` 通过 newline-delimited JSON-RPC 2.0（`2024-11-05`）暴露以下 8 个工具，所有写操作共用 `crates/project` 文件锁与原子写盘：

| 工具名 | 职责 | 关键参数与返回值 |
| :--- | :--- | :--- |
| `extract_docx` | 结构化提取与切片 `.docx` 需求正文 | 输入 `path`；返回保留标题层级、段落、列表与表格的 `markdown`、`sections` 列表以及预切片的 `clauses`（带稳定 `SRC-xx` 编码、`ClauseKind` 与启发式词性标注 `annotations`）。 |
| `create_project` | 初始化空 `schema_version = 2` 项目 | 输入 `path`, `name`, `description?`；原子创建并返回摘要。 |
| `query_project` | 只读查询项目基线、模型或追溯诊断 | 输入 `path`, `scope`（`summary` / `packages` / `elements` / `relations` / `diagram` / `sources` / `glossary` / `requirements` / `traceability`）, `diagram_id?`, `kind?`；其中 `traceability` 直接返回实时计算的 `TraceabilityReport`（`CoverageMetrics` 与 4 列 `TraceabilityRow` 含 `flow_elements`、`model_db_elements`、`missing_ooad_members`）。 |
| `apply_batch` | **唯一推荐的多步原子事务提交入口** | 输入 `path`, `summary`, `ops[]`（支持创建/更新/删除 `SourceDocument`、`GlossaryTerm`、`RequirementSpec`[含 `ooad`]、`ConfirmRequirement` 拍板转正、**`ProvisionOoadMember`**[按 `member_dsl` 解析补齐目标类/表的 `attributes`/`operations`/`columns` 并绑定 `requirement_id`]、`Package`、`Element`、`Relation`、`Diagram`、`NodePresentation`、`EdgePresentation`，内部支持 `$ref` 临时引用符）；校验全量不变量、写入 `JournalEntry`、原子落盘。 |
| `auto_layout` | 对指定图执行分图种真布局 | 输入 `path`, `diagram_id`, `preserve_pinned?`（默认 `true`）；调用 `crates/diagram` 计算坐标（跳过用户手工拖拽过的 `pinned` 节点或全图重排）。 |
| `validate_project` | 运行正反向静态规则校验 | 输入 `path`；返回 `Vec<ValidationIssue>`（覆盖 `DFD-BAL-01`、`UML-INT-02`、`ER-FK-03` 及全链路需求规则码 `SRC-UNMAPPED-01`、`REQ-OPEN-01`、`REQ-UNCOV-01`、`REQ-SHALLOW-02`、`REQ-AC-03`、`DES-ORPHAN-01`、`GLS-DRIFT-01`）。 |
| `rollback_journal` | 回滚指定或最近一次 Agent 事务 | 输入 `path`, `journal_id?`；恢复快照并移除对应日志。 |
| `export_diagram` | 导出当前图表产物 | 输入 `path`, `diagram_id`, `format`（`svg` / `mermaid`）。 |

### 6.3 17 篇 Skills 与参考文档重塑原则
彻底重写 `plugin/*/SKILL.md`（17 篇）及 `plugin/design-patterns/references/gof.md`：
1. **落实四阶全链路工程规范**：全面取代旧单步流程，以 `requirements-engineering`（1:N 拆解 + Abbott OOAD 动名词语法分析法 + FR/BR/NFR 三分法 + 六维探针）、`modeling`（准备闸门 ➔ L0/L1/L2 三阶渐进建模）与 `requirement-tracing` 为核心纽带，强制执行原文切片词性标注、显式 `Assumption`/`Question` 与 `GlossaryTerm` 同源约束，并要求以 `query_project(scope="traceability")` 与 `validate_project` 自证闭环。
2. **彻底清退 `"|"` 字符串协议**：类图属性/方法直接填写结构化 `attributes` / `operations` 数组（或通过 `ProvisionOoadMember` 解析标准成员 DSL 补齐），ER 表直接填写结构化 `columns`（`pk`/`fk`/`not_null`/`logical_name`/`data_type`）。
3. **解除 10 词词汇限制**：全面使用真实的 `SemanticKind`（`interface`, `enum`, `service`, `lifeline`, `decision`, `initial_state`, `final_state`, `process`, `data_store`, `table` 等）与 `RelationKind`。
4. **跨图复用而非重复创建**：通过同一 `SemanticElement.id` 在多张图创建 `NodePresentation` 投影并绑定 `requirement_ids`，禁止新建同名重复语义节点。
5. **单次批量建模 + 解析即布局**：优先通过 1~2 次 `apply_batch` + `auto_layout` + `validate_project` 完成建模，避免零散多次 IO 造成桌面端闪烁；尊重人类 `pinned` 坐标，未经明确指令不得覆写人类手动拖拽结果。

### 6.4 人机协同实时闭环
1. **需求切片与词性拆解**：人类通过桌面端 `+ 粘贴/导入需求` 或在聊天宿主传入 `.docx`/原始需求 → 切片生成带 `SRC-xx` 与词性标注的 `SourceDocument` → Agent 运用 Abbott OOAD 动名词法与六维探针写入 `GlossaryTerm` 与 `RequirementSpec`（含 1:N 拆解、`ooad` 五维结构、显式 `Assumption`/`Question` 与 `AC`）。
2. **准备闸门与三阶渐进建模**：人类在 `📄 项目需求`（或 `需求检查器` / `ScaffoldWizardModal` 准备闸门）审阅拍板 `Assumption`、对齐词典与勾选 L0/L1/L2 阶段 → 桌面端 `generate_scaffold_preview_and_apply` 或 Agent 调用 `apply_batch` 分层创建包、同源命名语义实体（绑定 `requirement_ids` 与 `AC` 印证关系，缺口成员可通过 `ProvisionOoadMember` 一键补建）、L0/L1/L2 图表及投影，并调用 `auto_layout`、`query_project(scope="traceability")` 与 `validate_project`。
3. **实时推送**：桌面端 `notify` 监听到项目 JSON 更新（非自身写入指纹）→ 后端重新加载校验并发出 `project-updated` + `validation-updated` 事件 → React 画布、`📄 项目需求` 拆解/核对视图与多态检查器毫秒级无感刷新，顶栏 `Agent` 胶囊亮起。
4. **人类审校与透视闭环**：人类可在画布开启 `Coverage Lens` 透视覆盖盲区，从左侧 `00_需求工程` 拖拽需求到图元补全追溯、在 `② 需求 ➔ 设计覆盖核对` 过滤未完成项直达对应图元、在 `需求检查器` 动名词标签页一键 `[+ 补建到类]`、自由拖拽（自动置 `pinned = true`）、双击 `QuickEdit` 改名或补成员、或在底部抽屉审查规则码并整批回滚 Agent 变更。人类的保存结果经同一原子写盘通道落盘，Agent 下次 `query_project` 立即读到最新需求确认态与 `pinned` 坐标。

---

## 7. 存量代码逐文件清退与重构矩阵

参照 [Tauri v2 规范对标与存量代码清退审计报告](../../research/tauri2-and-legacy-audit.md) 并落实决策 1（**彻底清退 `ser.rs` 与全部 `.asta` 导入代码**）：

| 文件/目录路径 | 处置状态 | 零兼容重构动作 |
| :--- | :--- | :--- |
| `Cargo.toml` | **升级重构** | 将 `apps/canvas/src-tauri` 纳入 workspace `members`，统一管理共享依赖。 |
| `.env.example`, `scripts/dev.ps1` | **拆解重写** | 清除 `JAVA_HOME`、`ASTAHRUST_UI`、`ASTAHRUST_PROJECT` 逆向/过渡残留。 |
| `crates/project/src/archive.rs` | **彻底删除** | 删除 461 行 JAR/JImage 逆向实验代码。 |
| `crates/project/src/inventory.rs` | **彻底删除** | 删除 81 行扫描本地 `_unpacked/app/plugins` 代码。 |
| `crates/project/src/graph.rs` | **彻底删除** | 删除 529 行 Java 对象图导出代码。 |
| `crates/project/src/ser.rs` | **彻底删除** | 删除 733 行 Java `ObjectOutputStream` 解析代码（落实决策 1）。 |
| `crates/model/src/project_file.rs` | **彻底删除** | 删除 v1 扁平 `ProjectFile` 结构与 `PROJECT_VERSION = 1`。 |
| `crates/model/src/{lib.rs, schema.rs, dsl.rs, validation.rs}` | **拆解重写** | 删除逆向 `Model`/`Figure`/`Fact`；实现 `schema_version = 2` 一等公民需求基线（`SourceDocument`/`GlossaryTerm`/`RequirementSpec`）与双层领域模型、DSL 解析及全量引用不变量校验。 |
| `crates/project/src/{lib.rs, store.rs, batch.rs, docx.rs, rules.rs, traceability.rs}` | **拆解重写** | 删除 `open_asta` 与 `read_plugins`；实现跨进程文件锁、原子 JSON 存储、`apply_batch` 事务（含需求/术语/拍板操作）与回滚、`quick-xml` `.docx` 提取及文本切片、四级追溯计算与正反向规则校验引擎。 |
| `crates/diagram/src/{lib.rs, layout.rs, export_svg.rs, export_mermaid.rs}` | **拆解重写** | 实现分图种布局（Sugiyama 分层 / 时序 / 树形，支持 `preserve_pinned` 增量布局）与 SVG/Mermaid 导出。 |
| `crates/mcp/src/lib.rs` | **拆解重写** | 替换 9 个 v1 单步工具为 8 个批量事务/查询（含 `sources`/`glossary`/`requirements`/`traceability`）/布局/校验/回滚/导出 MCP 工具。 |
| `crates/cli/src/main.rs` | **拆解重写** | 删除逆向命令与手拼 JSON/XML；精简为 `mcp`、`validate`、`layout`、`export`、`docx` 五个子命令。 |
| `apps/canvas/src-tauri/Cargo.lock` | **彻底删除** | 删除重复锁文件，使用根 `Cargo.lock`。 |
| `apps/canvas/src-tauri/{Cargo.toml, tauri.conf.json, capabilities/default.json, src/{lib.rs, state.rs, menu.rs, watcher.rs}}` | **拆解重写** | 移除独立 `[workspace]`、`csp: null`、`apply_env_file` 与 `project_file_stamp`；接入 `tauri::State` 多独立项目会话、`tauri::menu`、`notify` + `app.emit`、需求导入/拍板/追溯查询 Command、严格 CSP 与最小 `capabilities`。 |
| `apps/canvas/vite.config.ts`, `package.json` | **升级重构** | 迁移至 `TAURI_ENV_DEBUG`/`TAURI_ENV_PLATFORM` 与 `base: './'`，引入 `@tauri-apps/plugin-fs` 与标准测试脚本。 |
| `apps/canvas/src/{project.ts, project.test.ts, sample-project.json}` | **彻底删除** | 清除前端重复领域逻辑、4 列假布局、测试与 v1 脏数据样本。 |
| `apps/canvas/src/{App.tsx, files.ts, ModelNode.tsx}` 及新模块 `components/{RequirementsWorkbench, ScaffoldWizardModal, RightInspector, ...}.tsx` | **拆解重写** | 清除 `setInterval` 轮询、9 个并发锁 ref 与 DOM 伪菜单；实现模块化组件、统一工程视图 `📄 项目需求`（1:N 纸面聚光灯 + OOAD 补建 + 4 列核对表）、准备闸门与三阶建模向导、上下文多态检查器、多态节点（含 `Coverage Lens` 透视染色）与事件订阅层。 |
| `plugin/*/SKILL.md` (17 篇) & `plugin/design-patterns/references/gof.md` | **全部重写** | 同步迁移至结构化批量 MCP 协议与四阶全链路需求精炼印证闭环，废除 `"|"` 拼接、10 词限制与重复新建同名节点妥协方案。 |
| `docs/superpowers/specs/2026-11-26-modeling-tool-design.md` & `plans/2026-11-27-modeling-tool.md` | **归档作废** | 顶部标注已作废历史档案警告框。 |
