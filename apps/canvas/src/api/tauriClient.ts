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
  ScaffoldPreview,
  ScaffoldSelection,
  SessionSnapshot,
  SessionSummary,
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

/** 构建纯浏览器预览时的最小安全内存兜底快照 */
function buildBrowserPreviewFallback(): WorkbenchSnapshot {
  const emptyDoc: ProjectDocument = {
    schema_version: 2,
    id: "browser-preview",
    name: "浏览器预览模式（未连接桌面后端）",
    description:
      "当前处于纯浏览器 Vite 预览环境，请通过 `cargo tauri dev` 启动桌面端以连接完整 Rust 后端。",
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
  const session: SessionSnapshot = {
    session_id: "browser-preview",
    file_path: null,
    is_demo: true,
    dirty: false,
    project: emptyDoc,
    traceability: {
      metrics: {
        total_clauses: 0,
        active_clauses: 0,
        mapped_clauses: 0,
        clause_decomposition_rate: 1,
        total_requirements: 0,
        confirmed_requirements: 0,
        assumption_requirements: 0,
        question_requirements: 0,
        requirement_confirmation_rate: 1,
        full_loop_requirements: 0,
        shallow_requirements: 0,
        uncovered_requirements: 0,
        deep_coverage_rate: 1,
        total_acceptance_criteria: 0,
        verified_acceptance_criteria: 0,
        ac_verification_rate: 1,
      },
      rows: [],
    },
    issues: [],
    external_update: false,
  };
  return {
    sessions: [
      {
        session_id: "browser-preview",
        title: emptyDoc.name,
        file_path: null,
        is_demo: true,
        dirty: false,
        element_count: 0,
        diagram_count: 0,
        last_sha256: "",
      },
    ],
    active_session_id: "browser-preview",
    active: session,
  };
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
    return buildBrowserPreviewFallback();
  }
  return invoke<WorkbenchSnapshot>("bootstrap_workbench");
}

export async function listSessions(): Promise<SessionSummary[]> {
  if (!isTauriRuntime()) {
    return buildBrowserPreviewFallback().sessions;
  }
  return invoke<SessionSummary[]>("list_sessions");
}

export async function switchSession(
  sessionId: string
): Promise<WorkbenchSnapshot> {
  assertTauriForMutation("切换项目会话");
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
  ]);

  return () => {
    for (const unlisten of unlisteners) {
      unlisten();
    }
  };
}
