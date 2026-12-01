/**
 * AstahRust Tauri v2 后端命令与事件订阅统一客户端。
 *
 * 注意：
 * - 所有 `invoke` 参数键名严格使用 `camelCase`（对齐 Tauri v2 默认命令参数反序列化规则）；
 * - 所有返回值与 `BatchOp` 字段严格遵循 Rust `serde` 的 `snake_case`；
 * - 提供 `isTauriRuntime()` 探测，在纯浏览器开发预览模式下给出安全最小内存兜底避免白屏崩溃。
 */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  BatchOp,
  CodeDriftReport,
  CodeSyncSessionResponse,
  JavaCodeOptions,
  JavaExportReport,
  JournalActor,
  NodeMoveUpdate,
  ParsedMember,
  ProjectDocument,
  ReverseCodeSessionResponse,
  ScaffoldPreview,
  ScaffoldSelection,
  SemanticElement,
  SessionSnapshot,
  SessionSummary,
  TraceabilityReport,
  TraceabilityRow,
  TraceElementRef,
  ValidationIssue,
  WorkbenchSnapshot,
} from "../types/model";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

/** 探测当前是否运行在 Tauri v2 桌面容器环境内 */
export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.__TAURI_INTERNALS__ !== "undefined"
  );
}

/** 将未知异常转换为可读中文错误消息 */
export function formatRpcError(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

/** 浏览器预览模式下依据项目 JSON 计算基础四级追溯视图，确保只读预览可完整查看需求与覆盖矩阵 */
function buildPreviewTraceability(doc: ProjectDocument): TraceabilityReport {
  const activeClauseIds = new Set<string>();
  let totalClauses = 0;
  for (const src of Object.values(doc.source_documents ?? {})) {
    for (const c of src.clauses ?? []) {
      totalClauses += 1;
      if (!c.ignored) activeClauseIds.add(c.id);
    }
  }

  // 构建 element -> diagram_ids 反查表以及 requirement_id -> elements 索引
  const diagramsByElement = new Map<string, string[]>();
  for (const diag of Object.values(doc.diagrams ?? {})) {
    for (const n of diag.nodes ?? []) {
      if (!n.element_id) continue;
      const list = diagramsByElement.get(n.element_id) ?? [];
      if (!list.includes(diag.id)) list.push(diag.id);
      diagramsByElement.set(n.element_id, list);
    }
  }
  const elementsByReq = new Map<string, SemanticElement[]>();
  for (const el of Object.values(doc.elements ?? {})) {
    const reqSet = new Set<string>(el.requirement_ids ?? []);
    for (const op of el.operations ?? []) {
      for (const rid of op.requirement_ids ?? []) {
        reqSet.add(rid);
      }
    }
    for (const rid of reqSet) {
      const list = elementsByReq.get(rid) ?? [];
      list.push(el);
      elementsByReq.set(rid, list);
    }
  }

  const FLOW_KINDS = new Set([
    "use_case",
    "action",
    "decision",
    "process",
    "state",
    "lifeline",
    "object_node",
  ]);
  const MODEL_DB_KINDS = new Set([
    "class",
    "interface",
    "abstract_class",
    "service",
    "value_object",
    "enum",
    "table",
    "er_entity",
    "component",
    "node",
  ]);

  const mappedClauses = new Set<string>();
  const rows: TraceabilityRow[] = [];
  let confirmed = 0;
  let assumption = 0;
  let question = 0;
  let fullLoop = 0;
  let shallow = 0;
  let uncovered = 0;
  let totalAc = 0;
  let verifiedAc = 0;

  for (const req of Object.values(doc.requirements ?? {})) {
    for (const cid of req.source_clause_ids ?? []) {
      if (activeClauseIds.has(cid)) mappedClauses.add(cid);
    }
    if (req.status === "confirmed") confirmed += 1;
    else if (req.status === "assumption") assumption += 1;
    else question += 1;

    const acs = req.acceptance_criteria ?? [];
    totalAc += acs.length;
    let rowAcVerified = 0;
    for (const ac of acs) {
      if (
        (ac.verified_by_element_ids?.length ?? 0) > 0 ||
        (ac.verified_by_relation_ids?.length ?? 0) > 0
      ) {
        verifiedAc += 1;
        rowAcVerified += 1;
      }
    }

    const tracedEls = elementsByReq.get(req.id) ?? [];
    const toRef = (el: SemanticElement): TraceElementRef => ({
      element_id: el.id,
      name: el.name,
      kind: el.kind,
      diagram_ids: diagramsByElement.get(el.id) ?? [],
    });
    const flowRefs = tracedEls
      .filter((el) => FLOW_KINDS.has(el.kind))
      .map(toRef);
    const modelDbRefs = tracedEls
      .filter((el) => MODEL_DB_KINDS.has(el.kind))
      .map(toRef);
    const anyCovered = tracedEls.length > 0;
    const isFull =
      req.category === "functional"
        ? flowRefs.length > 0 && modelDbRefs.length > 0
        : anyCovered;
    if (isFull) fullLoop += 1;
    else if (anyCovered) shallow += 1;
    else uncovered += 1;

    rows.push({
      requirement_id: req.id,
      code: req.code,
      category: req.category,
      priority: req.priority,
      status: req.status,
      title: req.title,
      flow_elements: flowRefs,
      model_db_elements: modelDbRefs,
      missing_ooad_members: [],
      ac_total: acs.length,
      ac_verified: rowAcVerified,
      conclusion: isFull ? "full_loop" : anyCovered ? "shallow" : "uncovered",
    });
  }

  const totalReqs = rows.length;
  const activeCount = activeClauseIds.size;
  return {
    metrics: {
      total_clauses: totalClauses,
      active_clauses: activeCount,
      mapped_clauses: mappedClauses.size,
      clause_decomposition_rate: activeCount > 0 ? mappedClauses.size / activeCount : 1,
      total_requirements: totalReqs,
      confirmed_requirements: confirmed,
      assumption_requirements: assumption,
      question_requirements: question,
      requirement_confirmation_rate: totalReqs > 0 ? confirmed / totalReqs : 1,
      full_loop_requirements: fullLoop,
      shallow_requirements: shallow,
      uncovered_requirements: uncovered,
      deep_coverage_rate: totalReqs > 0 ? fullLoop / totalReqs : 1,
      total_acceptance_criteria: totalAc,
      verified_acceptance_criteria: verifiedAc,
      ac_verification_rate: totalAc > 0 ? verifiedAc / totalAc : 1,
    },
    rows,
  };
}

const browserPreviewSessions = new Map<string, SessionSnapshot>();
const browserPreviewOrder: string[] = [];
let browserActiveSessionId = "";
let browserInitPromise: Promise<WorkbenchSnapshot> | null = null;

/** 构建纯浏览器预览时的最小安全内存兜底快照 */
function buildBrowserEmptyDemoSnapshot(): SessionSnapshot {
  const emptyDoc: ProjectDocument = {
    schema_version: 2,
    id: "browser-preview",
    name: "浏览器预览空白示例（未连接 Tauri 写盘引擎）",
    description:
      "当前处于纯浏览器 Vite 预览环境；可直接在左上角切换查看已自动挂载的实战测试项目，或使用 `cargo tauri dev` 启动桌面端以启用完整编辑与代码治理能力。",
    next_seq: 1,
    source_documents: {},
    glossary: {},
    requirements: {},
    packages: [{ id: "pkg-preview", name: "01_领域模型", parent_id: null }],
    elements: {},
    relations: {},
    diagrams: {},
    open_diagram_ids: [],
    active_diagram_id: null,
    journal: [],
  };
  return {
    session_id: "browser-preview",
    file_path: null,
    is_demo: true,
    dirty: false,
    project: emptyDoc,
    traceability: buildPreviewTraceability(emptyDoc),
    issues: [],
    external_update: false,
  };
}

function buildBrowserWorkbenchSnapshot(): WorkbenchSnapshot {
  const summaries: SessionSummary[] = [];
  for (const sid of browserPreviewOrder) {
    const snap = browserPreviewSessions.get(sid);
    if (!snap) continue;
    summaries.push({
      session_id: snap.session_id,
      title: snap.project.name,
      logical_name: snap.project.logical_name ?? null,
      file_path: snap.file_path,
      is_demo: snap.is_demo,
      dirty: snap.dirty,
      element_count: Object.keys(snap.project.elements ?? {}).length,
      diagram_count: Object.keys(snap.project.diagrams ?? {}).length,
      last_sha256: "",
    });
  }
  const active =
    browserPreviewSessions.get(browserActiveSessionId) ??
    browserPreviewSessions.get(browserPreviewOrder[0]) ??
    buildBrowserEmptyDemoSnapshot();
  return {
    sessions: summaries,
    active_session_id: active.session_id,
    active,
  };
}

async function initBrowserPreviewStore(): Promise<WorkbenchSnapshot> {
  if (browserPreviewOrder.length > 0) {
    return buildBrowserWorkbenchSnapshot();
  }
  if (!browserInitPromise) {
    browserInitPromise = (async () => {
      try {
        const resp = await fetch("/__examples/projects.json");
        if (resp.ok) {
          const items = (await resp.json()) as Array<{
            filePath: string | null;
            isDemo?: boolean;
            project: ProjectDocument;
          }>;
          for (const item of items) {
            if (!item?.project) continue;
            const isDemo = Boolean(item.isDemo ?? !item.filePath);
            const baseSid = isDemo
              ? item.project.id || `demo-${browserPreviewOrder.length + 1}`
              : `example-${item.project.id || browserPreviewOrder.length + 1}`;
            let sid = baseSid;
            let suffix = 2;
            while (browserPreviewSessions.has(sid)) {
              sid = `${baseSid}-${suffix}`;
              suffix += 1;
            }
            browserPreviewSessions.set(sid, {
              session_id: sid,
              file_path: item.filePath ?? null,
              is_demo: isDemo,
              dirty: false,
              project: item.project,
              traceability: buildPreviewTraceability(item.project),
              issues: [],
              external_update: false,
            });
            browserPreviewOrder.push(sid);
          }
        }
      } catch {
        // 忽略网络不可用（如 Vitest 无服务上下文）
      }
      if (browserPreviewOrder.length === 0) {
        const demo = buildBrowserEmptyDemoSnapshot();
        browserPreviewSessions.set(demo.session_id, demo);
        browserPreviewOrder.push(demo.session_id);
      }
      if (!browserActiveSessionId) {
        browserActiveSessionId = browserPreviewOrder[0];
      }
      return buildBrowserWorkbenchSnapshot();
    })();
  }
  return browserInitPromise;
}

function assertTauriForMutation(actionName: string): void {
  if (!isTauriRuntime()) {
    throw new Error(
      `当前在纯浏览器预览模式下运行，无法执行「${actionName}」，请使用 Tauri 桌面端启动。`
    );
  }
}

// ============================================================================
// 17 个 Rust 后端命令封装（camelCase 参数键）
// ============================================================================

export async function bootstrapWorkbench(): Promise<WorkbenchSnapshot> {
  if (!isTauriRuntime()) {
    return initBrowserPreviewStore();
  }
  return invoke<WorkbenchSnapshot>("bootstrap_workbench");
}

export async function listSessions(): Promise<SessionSummary[]> {
  if (!isTauriRuntime()) {
    const wb = await initBrowserPreviewStore();
    return wb.sessions;
  }
  return invoke<SessionSummary[]>("list_sessions");
}

export async function switchSession(
  sessionId: string
): Promise<WorkbenchSnapshot> {
  if (!isTauriRuntime()) {
    await initBrowserPreviewStore();
    if (!browserPreviewSessions.has(sessionId)) {
      throw new Error(`预览会话 ${sessionId} 不存在`);
    }
    browserActiveSessionId = sessionId;
    return buildBrowserWorkbenchSnapshot();
  }
  return invoke<WorkbenchSnapshot>("switch_session", { sessionId });
}

export async function openProjectFile(
  path: string
): Promise<WorkbenchSnapshot> {
  assertTauriForMutation("打开项目文件");
  return invoke<WorkbenchSnapshot>("open_project_file", { path });
}

export async function createProjectFile(
  path: string,
  name: string,
  description?: string
): Promise<WorkbenchSnapshot> {
  assertTauriForMutation("新建项目文件");
  return invoke<WorkbenchSnapshot>("create_project_file", {
    path,
    name,
    description: description ?? null,
  });
}

export async function saveSessionAs(
  sessionId: string,
  path: string
): Promise<WorkbenchSnapshot> {
  assertTauriForMutation("另存为项目");
  return invoke<WorkbenchSnapshot>("save_session_as", { sessionId, path });
}

export async function closeSession(
  sessionId: string
): Promise<WorkbenchSnapshot> {
  assertTauriForMutation("关闭项目会话");
  return invoke<WorkbenchSnapshot>("close_session", { sessionId });
}

export async function applySessionBatch(
  sessionId: string,
  summary: string,
  ops: BatchOp[],
  actor: JournalActor = "human"
): Promise<SessionSnapshot> {
  assertTauriForMutation(summary);
  return invoke<SessionSnapshot>("apply_session_batch", {
    sessionId,
    actor,
    summary,
    ops,
  });
}

export async function moveDiagramNodes(
  sessionId: string,
  diagramId: string,
  updates: NodeMoveUpdate[]
): Promise<SessionSnapshot> {
  assertTauriForMutation("移动画布节点");
  return invoke<SessionSnapshot>("move_diagram_nodes", {
    sessionId,
    diagramId,
    updates,
  });
}

export async function runSessionLayout(
  sessionId: string,
  diagramId: string,
  preservePinned = true
): Promise<SessionSnapshot> {
  assertTauriForMutation("自动布局");
  return invoke<SessionSnapshot>("run_session_layout", {
    sessionId,
    diagramId,
    preservePinned,
  });
}

export async function parseMemberDsl(dsl: string): Promise<ParsedMember> {
  assertTauriForMutation("解析类成员 DSL");
  return invoke<ParsedMember>("parse_member_dsl_cmd", { dsl });
}

export async function importDocxFile(
  sessionId: string,
  docxPath: string,
  autoDraft = true
): Promise<SessionSnapshot> {
  assertTauriForMutation("导入 Word 文档");
  return invoke<SessionSnapshot>("import_docx_file", {
    sessionId,
    docxPath,
    autoDraft,
  });
}

export async function importPlainRequirementText(
  sessionId: string,
  title: string,
  text: string,
  autoDraft = true
): Promise<SessionSnapshot> {
  assertTauriForMutation("导入需求文本");
  return invoke<SessionSnapshot>("import_plain_requirement_text", {
    sessionId,
    title,
    text,
    autoDraft,
  });
}

export async function previewScaffold(
  sessionId: string,
  selection: ScaffoldSelection
): Promise<ScaffoldPreview> {
  assertTauriForMutation("预览三阶建模脚手架");
  return invoke<ScaffoldPreview>("preview_scaffold", {
    sessionId,
    selection,
  });
}

export async function applyScaffold(
  sessionId: string,
  selection: ScaffoldSelection
): Promise<SessionSnapshot> {
  assertTauriForMutation("执行三阶建模脚手架");
  return invoke<SessionSnapshot>("apply_scaffold", {
    sessionId,
    selection,
  });
}

export async function rollbackSessionJournal(
  sessionId: string,
  journalId?: string | null
): Promise<SessionSnapshot> {
  assertTauriForMutation("回滚事务日志");
  return invoke<SessionSnapshot>("rollback_session_journal", {
    sessionId,
    journalId: journalId ?? null,
  });
}

export async function exportSessionDiagram(
  sessionId: string,
  diagramId: string,
  format: "svg" | "mermaid"
): Promise<string> {
  assertTauriForMutation("导出图表");
  return invoke<string>("export_session_diagram", {
    sessionId,
    diagramId,
    format,
  });
}

/** 导出当前项目会话的纯净 Java 21 代码模块目录 */
export async function exportSessionCode(
  sessionId: string,
  outDir: string,
  options: JavaCodeOptions = {}
): Promise<JavaExportReport> {
  assertTauriForMutation("导出 Java 代码模块");
  return invoke<JavaExportReport>("export_session_code", {
    sessionId,
    outDir,
    options,
  });
}

/** 扫描本地 Java 源码目录并检查代码与模型之间的结构偏离 */
export async function inspectSessionCodeDrift(
  sessionId: string,
  srcDir: string,
  options: JavaCodeOptions = {}
): Promise<CodeDriftReport> {
  assertTauriForMutation("检测代码与模型偏离");
  return invoke<CodeDriftReport>("inspect_session_code_drift", {
    sessionId,
    srcDir,
    options,
  });
}

/** 将 Java 源码目录的现状反向同步回语义模型并呈现在架构类图上 */
export async function syncSessionCodeToModel(
  sessionId: string,
  srcDir: string,
  options: JavaCodeOptions = {},
  autoLayout = true
): Promise<CodeSyncSessionResponse> {
  assertTauriForMutation("代码现状反向同步上图");
  return invoke<CodeSyncSessionResponse>("sync_session_code_to_model", {
    sessionId,
    srcDir,
    options,
    autoLayout,
  });
}

/** 扫描本地 Java + SQL 源码目录执行四阶金字塔黑盒逆向建模并激活新会话 */
export async function reverseCodebaseToSession(
  srcDir: string,
  sqlDir?: string | null,
  projectName?: string | null,
  savePath?: string | null
): Promise<ReverseCodeSessionResponse> {
  assertTauriForMutation("黑盒代码逆向建模");
  return invoke<ReverseCodeSessionResponse>("reverse_codebase_to_session", {
    srcDir,
    sqlDir: sqlDir?.trim() ? sqlDir.trim() : null,
    projectName: projectName?.trim() ? projectName.trim() : null,
    savePath: savePath?.trim() ? savePath.trim() : null,
  });
}

// ============================================================================
// 系统文件对话框（仅使用 @tauri-apps/plugin-dialog）
// ============================================================================

/** 打开系统目录选择对话框（用于代码导出目标目录或源码审查目录） */
export async function pickDirectory(title?: string): Promise<string | null> {
  assertTauriForMutation("选择本地目录");
  const picked = await open({
    directory: true,
    multiple: false,
    title: title || "选择本地目录",
  });
  return typeof picked === "string" ? picked : null;
}

export async function pickOpenProjectJson(): Promise<string | null> {
  assertTauriForMutation("选择项目文件");
  const picked = await open({
    multiple: false,
    title: "打开 AstahRust V2 项目文件",
    filters: [{ name: "AstahRust 项目", extensions: ["json"] }],
  });
  return typeof picked === "string" ? picked : null;
}

export async function pickSaveProjectJson(
  defaultFileName?: string
): Promise<string | null> {
  assertTauriForMutation("选择保存路径");
  const picked = await save({
    title: "保存 AstahRust V2 项目文件",
    defaultPath: defaultFileName || "astahrust-project.json",
    filters: [{ name: "AstahRust 项目", extensions: ["json"] }],
  });
  return typeof picked === "string" ? picked : null;
}

export async function pickDocxFile(): Promise<string | null> {
  assertTauriForMutation("选择 Word 需求文档");
  const picked = await open({
    multiple: false,
    title: "导入 Word 需求规格文档 (.docx)",
    filters: [{ name: "Word 文档", extensions: ["docx"] }],
  });
  return typeof picked === "string" ? picked : null;
}

export async function pickSaveExportFile(
  defaultFileName: string,
  ext: "svg" | "mmd"
): Promise<string | null> {
  assertTauriForMutation("导出图表路径");
  const picked = await save({
    title: ext === "svg" ? "导出矢量 SVG" : "导出 Mermaid 文本",
    defaultPath: defaultFileName,
    filters: [
      {
        name: ext === "svg" ? "SVG 矢量图" : "Mermaid 图表",
        extensions: [ext],
      },
    ],
  });
  return typeof picked === "string" ? picked : null;
}

// ============================================================================
// 后端推送事件监听（零前端轮询）
// ============================================================================

export interface WorkbenchEventHandlers {
  onProjectUpdated: (snapshot: SessionSnapshot) => void;
  onValidationUpdated: (issues: ValidationIssue[]) => void;
  onMenuAction: (actionId: string) => void;
  onSessionSwitched?: (sessionId: string) => void;
  onSessionsUpdated?: (sessions: SessionSummary[]) => void;
}

export async function subscribeWorkbenchEvents(
  handlers: WorkbenchEventHandlers
): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }

  const unlisteners: UnlistenFn[] = await Promise.all([
    listen<SessionSnapshot>("project-updated", (event) => {
      handlers.onProjectUpdated(event.payload);
    }),
    listen<ValidationIssue[]>("validation-updated", (event) => {
      handlers.onValidationUpdated(event.payload);
    }),
    listen<string>("menu-action", (event) => {
      handlers.onMenuAction(event.payload);
    }),
    listen<string>("session-switched", (event) => {
      handlers.onSessionSwitched?.(event.payload);
    }),
    listen<SessionSummary[]>("sessions-updated", (event) => {
      handlers.onSessionsUpdated?.(event.payload);
    }),
  ]);

  return () => {
    for (const unlisten of unlisteners) {
      unlisten();
    }
  };
}
