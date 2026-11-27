# Tauri v2 规范对标与存量老旧/兼容/妥协代码清退审计报告

**审计基线**：依据 Tauri v2 官方文档（`tauri.app`）及「零兼容代码、彻底按最新设计重构」原则，对仓库 `Cargo.toml`、`crates/*`、`apps/canvas/*`、`plugin/*`、`scripts/*`、`.env.example` 与 `docs/superpowers/*` 进行全面逐文件审计。

---

## 1. Tauri v2 官方规范对照清单

| 规范维度 | Tauri v2 官方规范与最佳实践 | 当前仓库现状 | 差距与清退/重构要求 |
| :--- | :--- | :--- | :--- |
| **工程目录与 Cargo Workspace** | 多包项目由仓库顶层 `Cargo.toml` 统一管理 `[workspace]`，`src-tauri` 与核心共享 crate（`crates/*`）作为同一 workspace 的 `members`（`resolver = "2"`）；`tauri dev` 自动监听全部 workspace member 变更；`src-tauri` 保留 `src/lib.rs`（`#[cfg_attr(mobile, tauri::mobile_entry_point)]`）与极简 `src/main.rs`。 | 根目录 [Cargo.toml](file:///d:/make/write/work/AstahRust/Cargo.toml#L1-L8) 仅包含 `crates/*`，未包含 `apps/canvas/src-tauri`；[apps/canvas/src-tauri/Cargo.toml](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/Cargo.toml#L8) 定义了空 `[workspace]` 表并维护独立 [apps/canvas/src-tauri/Cargo.lock](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/Cargo.lock)。 | **割裂严重**。必须移除 `src-tauri/Cargo.toml` 的独立 `[workspace]` 与独立 `Cargo.lock`，将其并入根 `Cargo.toml` workspace，统一依赖解析与构建产物目录。 |
| **安全策略（CSP）** | 在 `tauri.conf.json` 的 `app.security.csp` 配置严格 CSP（如 `default-src 'self' asset: http://asset.localhost; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost`），Tauri 编译期自动为打包资源注入 cryptographic nonce/hash。 | [apps/canvas/src-tauri/tauri.conf.json](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/tauri.conf.json#L22-L24) 将 `"csp"` 设为 `null`，完全关闭了 WebView 内容安全策略。 | **高危妥协**。必须移除 `"csp": null`，启用严格的 Tauri v2 CSP 策略。 |
| **Capabilities 最小权限模型** | `src-tauri/capabilities/*.json` 需声明 `"$schema": "../gen/schemas/desktop-schema.json"`，通过 `windows` 和细粒度 `permissions`（含 `fs:scope` 允许路径白名单）约束前端能力。 | [apps/canvas/src-tauri/capabilities/default.json](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/capabilities/default.json#L1-L10) 缺少 `$schema`，仅列出 `core:default`、`dialog:allow-open`、`dialog:allow-save`；同时前端可通过 Rust 命令直接传入任意 `path: String` 读写主机文件系统，完全绕过作用域校验。 | **权限边界形同虚设**。需补充 `$schema`，启用 `tauri-plugin-fs` 权限与作用域约束，并在 Rust 后端对会话打开路径做严格授权校验。 |
| **Rust ↔ Frontend 通信与状态管理** | 使用 `app.manage(AppState)` + `tauri::State<'_, AppState>`（内部 `Mutex`/`RwLock`）持有权威领域状态；Command 使用强类型返回值与结构化错误；前后端通过类型生成或统一 Schema 对齐契约。 | [apps/canvas/src-tauri/src/lib.rs](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/src/lib.rs#L35-L84) 无任何 `tauri::State`，仅暴露 4 个无状态同步文件透传命令（`read_project_file`、`write_project_file`、`project_file_stamp`、`default_project_path`）；[apps/canvas/src/project.ts](file:///d:/make/write/work/AstahRust/apps/canvas/src/project.ts) 又手写了一套重复的 TS 类型、解析器、ID 生成与布局函数。 | **无状态透传 + 逻辑双写**。移除无状态整文件读写透传与前端重复领域逻辑，改为 Rust `AppState` 权威持有模型，Command 执行细粒度语义/视图变更与结构化校验。 |
| **事件推送 vs 轮询** | 通过 `tauri::AppHandle` + `Emitter::emit` 将后台或文件监听事件实时推送至前端，前端使用 `@tauri-apps/api/event` 的 `listen` 订阅；文件变化使用 `tauri-plugin-fs`（`watch` 特性）或后端 `notify`。 | [apps/canvas/src/App.tsx](file:///d:/make/write/work/AstahRust/apps/canvas/src/App.tsx#L409-L414) 使用 `window.setInterval(..., 1500)` 每 1.5 秒轮询 `project_file_stamp`，并辅以 9 个 `useRef` 锁与版本号（`writingRef`、`writesPendingRef`、`stampRef`、`generationRef` 等）防止自写触发重载。 | **典型临时补丁**。彻底移除 `project_file_stamp` 与 `setInterval` 轮询机制，改由 Rust 后端文件监听 + `app.emit` 事件驱动刷新。 |
| **原生菜单与系统插件** | 桌面应用通过 `tauri::menu`（`MenuBuilder`/`MenuItemBuilder`、`app.set_menu`、`on_menu_event`）构建原生菜单栏；文件对话框与文件系统通过 `tauri-plugin-dialog` / `tauri-plugin-fs` 集成。 | 仅集成了 `tauri-plugin-dialog`，未引入 `tauri-plugin-fs`；[apps/canvas/src/App.tsx](file:///d:/make/write/work/AstahRust/apps/canvas/src/App.tsx#L585-L606) 使用 HTML `<header className="menu-bar">` 自建伪菜单栏与下拉弹出层。 | **未用原生菜单能力**。改用 `tauri::menu` 构建原生菜单栏并通过菜单事件驱动前端/状态动作，剥离 DOM 伪菜单栏。 |
| **前端构建、环境变量与打包** | `vite.config.ts` 使用 Tauri v2 标准环境变量 `TAURI_ENV_DEBUG`、`TAURI_ENV_PLATFORM` 配置 `target`/`sourcemap`/`minify` 及 `base: './'`；应用配置不得在运行时硬编码源码树路径。 | [apps/canvas/vite.config.ts](file:///d:/make/write/work/AstahRust/apps/canvas/vite.config.ts#L24-L27) 使用旧环境变量 `TAURI_DEBUG`，缺失 `base: './'` 与平台区分 target；[apps/canvas/src-tauri/src/lib.rs](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/src/lib.rs#L9-L28) 在运行时用 `env!("CARGO_MANIFEST_DIR")` 拼接 `../../.env` 并调用 `std::env::set_var` 读取默认项目路径，发布打包后必然失效。 | **开发期路径硬编码**。更新 `vite.config.ts` 为 Tauri v2 环境变量规范；移除 `apply_env_file()` 与 `default_project_path`，改用 CLI 启动参数、Tauri `app_data_dir` 持久化最近打开文件或文件对话框。 |

---

## 2. 当前架构核心缺陷清单

1. **语义模型层与视图表示层完全未分离**：
   - 当前 [crates/model/src/project_file.rs](file:///d:/make/write/work/AstahRust/crates/model/src/project_file.rs#L7-L38) 仅由扁平的 `ProjectFile -> DiagramFile -> NodeFile / EdgeFile` 组成，没有独立的「语义元素仓库（Model/Element/Relation）」，图元 `NodeFile` 直接内嵌 `name` 与 `semantic`。
   - 后果：同一实体（如 `Customer` 类或用例）无法跨多张图共享与同步改名；[plugin/requirement-tracing/SKILL.md](file:///d:/make/write/work/AstahRust/plugin/requirement-tracing/SKILL.md#L24) 甚至被迫要求 AI「在本图再 `add_node` 一次同名节点」，从根本上破坏了模型一致性。
2. **新旧两套模型并存割裂（`Model` vs `ProjectFile`）**：
   - [crates/model/src/lib.rs](file:///d:/make/write/work/AstahRust/crates/model/src/lib.rs#L8-L225) 维护着为早期 `.asta` 逆向设计的一套复杂 `Model`/`Package`/`Class`/`Element`/`Figure`/`Fact` 结构，而 [crates/model/src/project_file.rs](file:///d:/make/write/work/AstahRust/crates/model/src/project_file.rs) 维护另一套极简扁平结构。两者之间没有任何转换或共用关系，导致 `crates/diagram`、`crates/cli` 只服务旧 `Model`，而 `crates/mcp`、`apps/canvas` 只服务扁平 `ProjectFile`。
3. **致命的 ID 冲突缺陷（已产生真实脏数据）**：
   - [crates/project/src/store.rs](file:///d:/make/write/work/AstahRust/crates/project/src/store.rs#L189-L191) 使用 `next_id(prefix, len)`（即 `len + 1`）生成 ID。一旦删除任意节点后再新增，就会产生重复 ID。
   - 在 [apps/canvas/sample-project.json](file:///d:/make/write/work/AstahRust/apps/canvas/sample-project.json#L46-L58) 中已真实出现两个 `"id": "node-7"`（分别为 `"实体"` 和 `"参与者"`），导致前端 React Flow 节点 key 冲突及状态错乱。
4. **前后端类型、校验与词汇表双写且已发生漂移**：
   - 前端 [apps/canvas/src/project.ts](file:///d:/make/write/work/AstahRust/apps/canvas/src/project.ts) 手工重写了整套 `Project` 类型、`parseProject` 校验、`layoutDiagram` 和 `nextNumberedId`（前端用 `max + 1`，后端用 `len + 1`，连 ID 生成规则都不一致）。
   - 更严重的是**语义词汇表分裂**：[apps/canvas/src/App.tsx](file:///d:/make/write/work/AstahRust/apps/canvas/src/App.tsx#L59-L111) 的工具栏使用了 `boundary`、`lifeline`、`action`、`decision`、`relationship` 等 `semantic` 值；而全套 `plugin/*/SKILL.md`（如 [plugin/sequence-diagram-design/SKILL.md](file:///d:/make/write/work/AstahRust/plugin/sequence-diagram-design/SKILL.md#L25)）却明令禁止使用 `lifeline`、`decision`、`initial` 等词，强制限制在 10 个词汇内；且 [apps/canvas/sample-project.json](file:///d:/make/write/work/AstahRust/apps/canvas/sample-project.json#L153-L200) 的 `sequence` 图中甚至混杂了 `lifeline`/`state`/`requirement`/`component`/`datastore`/`entity`。
5. **用字符串拼接黑魔法替代结构化领域字段**：
   - 节点无 `attributes`、`operations`、`stereotypes`、`columns`、`pk`/`fk`、`multiplicity` 等结构化字段，导致 [apps/canvas/src/project.ts](file:///d:/make/write/work/AstahRust/apps/canvas/src/project.ts#L308-L320)、[apps/canvas/src/ModelNode.tsx](file:///d:/make/write/work/AstahRust/apps/canvas/src/ModelNode.tsx#L16-L39) 和多个 skill 被迫约定 `"类型名 | 属性1; 属性2 | 操作1()"` 或 `"table 表名 | PK id; FK user_id"` 的脆弱字符串协议。
6. **4 列网格假布局与无差异节点渲染**：
   - [crates/project/src/store.rs](file:///d:/make/write/work/AstahRust/crates/project/src/store.rs#L174-L181) 与 [apps/canvas/src/project.ts](file:///d:/make/write/work/AstahRust/apps/canvas/src/project.ts#L135-L144) 的 `layout_diagram` 仅做 `(index % 4) * 220, (index / 4) * 140` 网格堆放，完全忽略边连接拓扑、层次方向、节点大小与图种特性（类图继承层级、时序图生命线、活动图泳道/分支等）。
   - [apps/canvas/src/ModelNode.tsx](file:///d:/make/write/work/AstahRust/apps/canvas/src/ModelNode.tsx) 仅渲染单一矩形卡片加右下角文字标签，未体现 UML/ER/DFD 图形符号语义。
7. **`.docx` 提取破坏文档结构与解码残缺**：
   - [crates/project/src/docx.rs](file:///d:/make/write/work/AstahRust/crates/project/src/docx.rs#L23-L39) 仅扫描 `<w:t>` 并用空格拼接后再 `split_whitespace().join(" ")`，彻底抹平了段落换行（`</w:p>`）、标题样式、列表和表格（`<w:tbl>`），导致复杂需求文档结构信息丢失；且 `decode_xml` 漏掉了 `&apos;` 与数值字符实体（`&#...;` / `&#x...;`）。
8. **MCP 服务粒度过粗、无事务性且直连裸文件**：
   - [crates/mcp/src/lib.rs](file:///d:/make/write/work/AstahRust/crates/mcp/src/lib.rs#L70-L179) 每次工具调用都从磁盘全量反序列化 `load_project` -> 单步修改 -> 全量序列化 `save_project`，无批量/事务接口、无语义查询接口、无写入原子性保障，且无跨进程并发文件锁。

---

## 3. 存量代码逐文件清退与重构清单

> 处置状态说明：**完全移除**（彻底删除或淘汰）、**拆解重写**（推翻当前实现，按新架构重写）、**抽取升级**（保留基础骨架，移除妥协配置并升级到规范）。

### 3.1 仓库根配置与脚本

| 文件路径 | 处置状态 | 现存问题与老旧/妥协代码实证 | 零兼容重构目标 |
| :--- | :--- | :--- | :--- |
| [Cargo.toml](file:///d:/make/write/work/AstahRust/Cargo.toml) | **抽取升级** | 仅包含 `crates/*`，把 Tauri 桌面端排除在外。 | 纳入 `apps/canvas/src-tauri` 到 `members`，并在 `[workspace.dependencies]` 统一管理共享依赖。 |
| [.env.example](file:///d:/make/write/work/AstahRust/.env.example) | **拆解重写** | 存在早期逆向残留 `JAVA_HOME=...\jre`、过渡开关 `ASTAHRUST_UI=tauri`（放弃 egui 后的遗留变量）以及耦合前端测试样本的 `ASTAHRUST_PROJECT=...\sample-project.json`。 | 仅保留本地工具链环境变量（如需），移除 `JAVA_HOME`、`ASTAHRUST_UI` 与 `ASTAHRUST_PROJECT`。 |
| [scripts/dev.ps1](file:///d:/make/write/work/AstahRust/scripts/dev.ps1) | **抽取升级** | 注入已不再需要的 `JAVA_HOME\bin` 到 `PATH`（L17）。 | 移除 `JAVA_HOME` 逻辑，按统一 workspace 结构启动前端与 Tauri 窗口。 |

### 3.2 桌面与前端应用（`apps/canvas`）

| 文件路径 | 处置状态 | 现存问题与老旧/妥协代码实证 | 零兼容重构目标 |
| :--- | :--- | :--- | :--- |
| [apps/canvas/src-tauri/Cargo.toml](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/Cargo.toml) | **拆解重写** | L8 存在空 `[workspace]` 导致与根 workspace 割裂；未声明 `tauri-plugin-fs` 与文件监听/菜单所需依赖。 | 删除 `[workspace]`，并入根 workspace；按新后端职责精简并补充官方插件依赖。 |
| `apps/canvas/src-tauri/Cargo.lock` | **完全移除** | 因独立 `[workspace]` 产生的重复锁文件。 | 删除该文件，统一使用根目录 `Cargo.lock`。 |
| [apps/canvas/src-tauri/tauri.conf.json](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/tauri.conf.json) | **抽取升级** | L23 `"csp": null` 禁用安全策略；窗口配置与状态同步缺失。 | 配置严格的 Tauri v2 CSP（含 `ipc:`/`asset:` 与编译期自动 nonce 兼容策略）。 |
| [apps/canvas/src-tauri/capabilities/default.json](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/capabilities/default.json) | **抽取升级** | 缺少 `$schema` 校验声明；无 `fs` 监听及目录作用域限制。 | 添加 `"$schema": "../gen/schemas/desktop-schema.json"`，配置 `fs`、`dialog`、`event` 最小权限与 `fs:scope`。 |
| [apps/canvas/src-tauri/src/lib.rs](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/src/lib.rs) | **拆解重写** | `apply_env_file()` 硬编码读取 `CARGO_MANIFEST_DIR/../../.env` 并调用 `std::env::set_var`；`project_file_stamp()` 服务于 1500ms 轮询；`read_project_file`/`write_project_file` 为无状态整文件透传；无 `tauri::State`、`Emitter` 和 `tauri::menu`。 | 用 `tauri::State` 管理权威项目会话与路径授权；用 `tauri::menu` 构建原生菜单；接入文件监听 + `app.emit` 推送变更；暴露细粒度语义/视图命令。 |
| [apps/canvas/src-tauri/src/main.rs](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/src/main.rs) | **抽取升级** | 标准桌面入口委托给 `astahrust_app::run()`（结构符合规范）。 | 保留精简入口，随 `lib.rs` 同步调整即可。 |
| [apps/canvas/src-tauri/build.rs](file:///d:/make/write/work/AstahRust/apps/canvas/src-tauri/build.rs) | **抽取升级** | 仅调用 `tauri_build::build()`（符合规范）。 | 保持标准 `tauri_build::build()`。 |
| [apps/canvas/vite.config.ts](file:///d:/make/write/work/AstahRust/apps/canvas/vite.config.ts) | **抽取升级** | L26 使用旧版环境变量 `TAURI_DEBUG`；未配置 `base: './'` 与平台区分 target。 | 迁移至 `TAURI_ENV_DEBUG`、`TAURI_ENV_PLATFORM` 及 `base: './'`。 |
| [apps/canvas/package.json](file:///d:/make/write/work/AstahRust/apps/canvas/package.json) | **抽取升级** | 缺少 `@tauri-apps/plugin-fs`；前端单元测试使用 `node --test` 运行单文件 TS 测试而未纳入标准脚本。 | 添加所需官方插件依赖，补充 `test` 脚本与类型生成工具链。 |
| [apps/canvas/src/App.tsx](file:///d:/make/write/work/AstahRust/apps/canvas/src/App.tsx) | **拆解重写** | **760 行巨石组件**：内含 `setInterval(..., 1500)` 轮询（L409-L414）、9 个并发锁/版本号 ref（L182-L194）、DOM 伪菜单栏（L585-L606）、画布、结构树、右键菜单、属性表单；`TOOLS` 与 skill 词汇冲突。 | 拆分为独立模块/组件（状态 Store / Tauri 事件订阅、模型浏览器、多标签画布、结构化属性检查器、上下文菜单）；移除轮询、并发锁 ref 与 DOM 伪菜单栏。 |
| [apps/canvas/src/project.ts](file:///d:/make/write/work/AstahRust/apps/canvas/src/project.ts) | **完全移除**（领域逻辑） | 在前端重复实现了 TS 校验（`parseProject`）、4 列假布局（`layoutDiagram`）、ID 生成（`nextNumberedId`）与 `" | "` 字符串解析（`splitNodeLabel`）。 | **移除所有前端领域逻辑**；前端只保留从 Rust 权威类型生成的 TypeScript 定义及纯视图辅助映射。 |
| [apps/canvas/src/project.test.ts](file:///d:/make/write/work/AstahRust/apps/canvas/src/project.test.ts) | **完全移除** | 验证上述重复逻辑（甚至专门断言 4 列网格与仅支持 `version 1`）。 | 随 `project.ts` 清退，改由 Rust 核心单元测试与新的前端交互测试替代。 |
| [apps/canvas/src/files.ts](file:///d:/make/write/work/AstahRust/apps/canvas/src/files.ts) | **拆解重写** | 封装了过渡命令 `projectFileStamp`、`defaultProjectPath` 及整包 `writeProjectFile`。 | 重写为调用细粒度后端 Command 与订阅 `listen` 事件的 API 客户端层。 |
| [apps/canvas/src/ModelNode.tsx](file:///d:/make/write/work/AstahRust/apps/canvas/src/ModelNode.tsx) | **拆解重写** | 依赖 `splitNodeLabel` 解析竖线字符串，所有图元共用同一框体+纯文本语义标签。 | 重写为按图元类型/语义分派的多态图形组件（类图分格、用例椭圆、参与者人形、DFD 存储/加工、时序生命线、ER 实体等），直接绑定结构化数据。 |
| [apps/canvas/sample-project.json](file:///d:/make/write/work/AstahRust/apps/canvas/sample-project.json) | **完全移除** | 扁平 v1 脏数据实证：含两个重复 `"id": "node-7"`（L46、L53）及错乱放置的图元。 | 彻底删除旧格式样本；新格式确立后如需要再生成干净测试夹具。 |

### 3.3 Rust 核心 Crates（`crates/*`）

| 文件路径 | 处置状态 | 现存问题与老旧/妥协代码实证 | 零兼容重构目标 |
| :--- | :--- | :--- | :--- |
| [crates/model/src/lib.rs](file:///d:/make/write/work/AstahRust/crates/model/src/lib.rs) | **拆解重写** | 早期逆向拼接结构体 `Model`（同时堆砌 `packages`/`classes`、裸字符串数组 `entities`/`use_cases`/`data_flow_nodes`、`elements`、`figures`、`facts`）；L264-L334 手拼 JSON 字符串 `extract_json` 且转义不全（未转义 `\t` 与控制字符）。 | 重写为**语义层（Model/Package/Classifier/Actor/UseCase/Entity/Process/State/Relation 等）与视图层（Diagram/NodePresentation/EdgePresentation）严格分离**的权威领域模型，全量使用 `serde`。 |
| [crates/model/src/project_file.rs](file:///d:/make/write/work/AstahRust/crates/model/src/project_file.rs) | **完全移除** | 妥协版扁平 v1 模型（`ProjectFile`/`DiagramFile`/`NodeFile`/`EdgeFile`），无语义实体与视图分离，无结构化属性字段。 | **彻底移除**，不保留 `PROJECT_VERSION = 1` 兼容结构。 |
| [crates/project/src/archive.rs](file:///d:/make/write/work/AstahRust/crates/project/src/archive.rs) | **完全移除** | 461 行早期逆向 Astah 安装目录、JAR 与 JImage 字节码的实验代码，与建模软件功能无关。 | **彻底移除**。 |
| [crates/project/src/inventory.rs](file:///d:/make/write/work/AstahRust/crates/project/src/inventory.rs) | **完全移除** | 81 行扫描 `_unpacked/app/plugins` JAR 目录的实验代码（测试硬编码本地解包目录）。 | **彻底移除**。 |
| [crates/project/src/ser.rs](file:///d:/make/write/work/AstahRust/crates/project/src/ser.rs) | **拆解重写 / 独立隔离** | 733 行 Java 序列化流解析器，仅服务于单向读取 `.asta` 的 `EntityStore`。 | 不应留在核心项目读写 crate `crates/project` 中；若保留单向 `.asta` 导入，剥离至独立 `crates/import-asta`，否则整块移除。 |
| [crates/project/src/graph.rs](file:///d:/make/write/work/AstahRust/crates/project/src/graph.rs) | **完全移除** | 529 行将 Java 对象图倾倒为 `ExtractedGraph` 的逆向调试模块（供 `cli graph` 与 `cli save` 导出原始对象图）。 | **彻底移除**；即使保留 `.asta` 导入，也无需保留通用调试对象图导出。 |
| [crates/project/src/lib.rs](file:///d:/make/write/work/AstahRust/crates/project/src/lib.rs) | **拆解重写** | 1168 行混杂 OSGi `MANIFEST.MF` 解析（`read_plugins`）、逆向 re-export（`archive`/`inventory`/`graph`）及大量耦合 `UModelImp` 等 Java 类名的 `open_asta` 逻辑。 | 清退全部逆向与 JAR 扫描导出，专注新项目加载/原子保存、语义-视图引用完整性校验及项目操作服务。 |
| [crates/project/src/store.rs](file:///d:/make/write/work/AstahRust/crates/project/src/store.rs) | **完全移除并重写** | L189 `next_id` 用 `len + 1` 导致 ID 重复；L174 4 列网格假布局；直接操作扁平 `ProjectFile` v1；`fs::write` 非原子写盘。 | 移除全部 v1 `store` 逻辑；重写为唯一 ID 生成器（UUID 或单调自增+去重校验）、原子写盘（临时文件+rename）及基于语义-视图模型的事务操作集。 |
| [crates/project/src/docx.rs](file:///d:/make/write/work/AstahRust/crates/project/src/docx.rs) | **拆解重写** | `word_text` 将所有 `<w:t>` 暴力拼接为单行空格分隔文本，丢失段落/标题/列表/表格结构；`decode_xml` 遗漏 `&apos;` 与数值实体。 | 基于流式 XML 解析器（如 `quick-xml`）重写，完整保留章节层级、段落换行、列表与表格结构（输出结构化片段或 Markdown）。 |
| [crates/diagram/src/lib.rs](file:///d:/make/write/work/AstahRust/crates/diagram/src/lib.rs) | **拆解重写** | 仅对旧 `Model` 做简易文本倾倒（`class_diagram_text`、`engineering_diagram_text`）及无连线仅矩形偏移的 `figures_svg`；重复实现 `escape_xml`。 | 重写为面向新模型视图层的**多图种自动布局引擎**（分层/DAG、时序水平排布、正交路由等）与规范 SVG/文档导出模块。 |
| [crates/cli/src/main.rs](file:///d:/make/write/work/AstahRust/crates/cli/src/main.rs) | **拆解重写** | 653 行包含 `open\|xml\|diagrams\|layout\|elements\|svg\|graph\|save\|plugins\|files` 等大量逆向验证子命令；内含第二套手拼 JSON（L375-L469）与手拼 XML（L227-L317）。 | 清除全部逆向调试命令与手拼 JSON/XML 代码，重构为聚焦 `mcp`、项目校验、布局、导出及（可选）`import-asta` 的精简 CLI。 |
| [crates/mcp/src/lib.rs](file:///d:/make/write/work/AstahRust/crates/mcp/src/lib.rs) | **拆解重写** | 仅支持旧扁平 `ProjectFile` 的 9 个单步全文件读-改-写工具；无批量/事务提交、无语义实体查询与结构化成员编辑；与桌面端无文件锁/通知协同。 | 重写为支持语义层与视图层查询/批量事务提交的 MCP 工具集（含结构化类/表/关系原语与跨图引用），并支持通知桌面端刷新。 |

### 3.4 AI 插件与设计文档（`plugin/*` & `docs/superpowers/*`）

| 文件范围 | 处置状态 | 现存问题与老旧/妥协代码实证 | 零兼容重构目标 |
| :--- | :--- | :--- | :--- |
| [plugin/modeling/SKILL.md](file:///d:/make/write/work/AstahRust/plugin/modeling/SKILL.md) 及全部其余 16 个 `plugin/*/SKILL.md` + [gof.md](file:///d:/make/write/work/AstahRust/plugin/design-patterns/references/gof.md) | **全部重写** | 经全量检索，全部 18 个文档均深度耦合扁平 v1 工具（`create_project`/`add_diagram`/`add_node`/`add_edge`/`set_label`/`delete_element`/`layout_diagram`）：<br>1. 强行规定 `"类名 \| 属性 \| 操作"`（`class-diagram-design`）与 `"table 表名 \| PK ...; FK ..."`（`database-design`）文字列绕过无结构化字段问题；<br>2. 受限 10 个固定 `semantic`，被迫在 `sequence-diagram-design` 禁用 `lifeline`、`activity-diagram-design` 禁用 `decision`/`start`/`end`、`state-machine-design` 禁用 `initial`/`final`、`class-diagram-design` 将接口降级为 `class`；<br>3. `requirement-tracing` 被迫在目标图重复新建同名节点；<br>4. 强制禁止使用修改端点的语义操作（只能先删边再加边）及单次逐行 stdio JSON-RPC 2.0 报文细节。 | 对齐重构后的**语义-视图分离模型**与**结构化批量 MCP 工具集**：移除所有字符串分格黑魔法、解除 10 词汇妥协限制、引入跨图语义引用与批量事务建模工作流。 |
| [docs/superpowers/specs/2026-11-26-modeling-tool-design.md](file:///d:/make/write/work/AstahRust/docs/superpowers/specs/2026-11-26-modeling-tool-design.md) & [docs/superpowers/plans/2026-11-27-modeling-tool.md](file:///d:/make/write/work/AstahRust/docs/superpowers/plans/2026-11-27-modeling-tool.md) | **标记作废（历史基线）** | 记录了初代 v1 扁平 JSON、`x`/`y` 直接混入元素、单步全文件 MCP 工具及「轮询也可接受」等妥协决策，与最新零兼容重构方向直接冲突。 | 归档标明为「v1 MVP 历史档案」，由新版《语义-视图分离架构与 Tauri v2 重构设计》取代。 |

---

## 4. 推荐重构实施顺序（零兼容路径）

1. **Workspace 与安全底座收敛**：将 `apps/canvas/src-tauri` 并入根 `Cargo.toml` workspace，删除重复 `Cargo.lock`；启用 `tauri.conf.json` 严格 CSP 与 `capabilities` 作用域约束；修复 `vite.config.ts` 环境变量。
2. **清理逆向遗产**：移除 `crates/project` 中的 `archive.rs`、`inventory.rs`、`graph.rs`（以及将 `.asta` 解析剥离或清退）、清理 `crates/cli` 逆向调试命令及 `crates/model` 旧 `Model` 与 `project_file.rs`。
3. **重塑领域核心（`crates/model` + `crates/project` + `crates/diagram`）**：建立语义层与视图层分离的唯一权威模型、基于 `quick-xml` 的结构化 `.docx` 提取器、唯一 ID 与原子持久化存储、按图种分派的真布局引擎。
4. **重写服务端与前端交互（`crates/mcp` + `src-tauri` + `apps/canvas`）**：升级批量事务化 MCP 工具；Rust `AppState` + `tauri::menu` + 文件监听 `app.emit` 事件驱动；拆分 `App.tsx` 为模块化组件并下线 `project.ts` 重复逻辑与轮询代码。
5. **同步升级 `plugin/*`**：按新版结构化 MCP 接口重写 17 个 `SKILL.md` 及 `gof.md`。
