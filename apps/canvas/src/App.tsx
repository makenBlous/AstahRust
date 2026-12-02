/**
 * AstahRust 工作台顶层状态编排与事件驱动协调器。
 *
 * 严格遵循：
 * - 零前端轮询（通过 `subscribeWorkbenchEvents` 订阅后端 `project-updated` / `validation-updated` / `menu-action`）；
 * - 零前端模型校验/ID生成/伪布局逻辑，全部写操作走 `apply_session_batch` / `move_diagram_nodes` / `run_session_layout` / `apply_scaffold` / `rollback_session_journal`。
 */

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  applyScaffold,
  applySessionBatch,
  bootstrapWorkbench,
  closeSession,
  createProjectFile,
  exportSessionCode,
  exportSessionDiagram,
  formatRpcError,
  importDocxFile,
  importPlainRequirementText,
  inspectSessionCodeDrift,
  listSessions,
  moveDiagramNodes,
  openProjectFile,
  pickDocxFile,
  pickOpenProjectJson,
  pickSaveProjectJson,
  previewScaffold,
  promoteShadowToDesign,
  reverseSessionCodebase,
  rollbackSessionJournal,
  runSessionLayout,
  saveSessionAs,
  subscribeWorkbenchEvents,
  switchSession,
  syncSessionCodeToModel,
} from "./api/tauriClient";
import { BottomDrawer, type DrawerTab } from "./components/BottomDrawer";
import {
  CanvasWorkspace,
  DiagramTabsBar,
} from "./components/CanvasWorkspace";
import {
  CodeGovernanceModal,
  type CodeGovernanceTab,
} from "./components/CodeGovernanceModal";
import { CommandPalette } from "./components/CommandPalette";
import { Icon } from "./components/Icon";
import { LeftSidebar, type ReqSubTabKey } from "./components/LeftSidebar";
import { RequirementsWorkbench } from "./components/RequirementsWorkbench";
import { RightInspector } from "./components/RightInspector";
import { ScaffoldWizardModal } from "./components/ScaffoldWizardModal";
import { StatusBar } from "./components/StatusBar";
import { TopBar } from "./components/TopBar";
import {
  BUILTIN_REQ_VIEW_ID,
  buildDeleteElementOp,
  buildDesignContractMarkdown,
  buildRemoveNodePresentationOp,
  findDefaultGapDiagramId,
  isGapViewDiagram,
  resolveDisplayName,
  type CanvasLensMode,
  type PaletteActionDef,
  type PaletteItem,
  type ToolboxItem,
} from "./store/workbenchHelpers";
import type {
  BatchOp,
  CodeDriftReport,
  CodeSyncSessionResponse,
  DiagramKind,
  DiagramLevel,
  JavaCodeOptions,
  JavaExportReport,
  NamingMode,
  NodeMoveUpdate,
  ProjectDocument,
  ReverseCodeSessionResponse,
  ScaffoldSelection,
  SessionSnapshot,
  SessionSummary,
  WorkbenchSelection,
  WorkbenchSnapshot,
} from "./types/model";

function pickFeaturedDiagramIds(snapshot: SessionSnapshot): string[] {
  const priorityKinds: DiagramKind[] = [
    "use-case",
    "data-flow",
    "class",
    "sequence",
    "activity",
    "entity-relationship",
    "component",
  ];
  const all = Object.values(snapshot.project.diagrams);
  const picked: string[] = [];
  for (const kind of priorityKinds) {
    const match =
      all.find(
        (d) => d.kind === kind && d.level === "L0" && !picked.includes(d.id)
      ) ?? all.find((d) => d.kind === kind && !picked.includes(d.id));
    if (match) picked.push(match.id);
    if (picked.length >= 4) break;
  }
  for (const d of all) {
    if (picked.length >= 4) break;
    if (!picked.includes(d.id)) picked.push(d.id);
  }
  return picked;
}

function deriveOpenTabs(
  snapshot: SessionSnapshot,
  prevTabs?: string[]
): string[] {
  const validIds = new Set(Object.keys(snapshot.project.diagrams));
  const base = prevTabs
    ? prevTabs.filter((id) => id === BUILTIN_REQ_VIEW_ID || validIds.has(id))
    : [BUILTIN_REQ_VIEW_ID];
  if (!base.includes(BUILTIN_REQ_VIEW_ID)) {
    base.unshift(BUILTIN_REQ_VIEW_ID);
  }
  let initialSeeds: string[] = [];
  if (!prevTabs) {
    const rawOpen = snapshot.project.open_diagram_ids.filter((id) =>
      validIds.has(id)
    );
    initialSeeds =
      rawOpen.length > 0 && rawOpen.length <= 5
        ? rawOpen
        : pickFeaturedDiagramIds(snapshot);
  } else if (
    snapshot.project.active_diagram_id &&
    validIds.has(snapshot.project.active_diagram_id) &&
    !base.includes(snapshot.project.active_diagram_id)
  ) {
    initialSeeds = [snapshot.project.active_diagram_id];
  }
  for (const did of initialSeeds) {
    if (validIds.has(did) && !base.includes(did)) {
      base.push(did);
    }
  }
  return base;
}

export function App() {
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [activeSessionId, setActiveSessionId] = useState("");
  const [snapshot, setSnapshot] = useState<SessionSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);

  const [tabsBySession, setTabsBySession] = useState<Record<string, string[]>>(
    {}
  );
  const [activeTabBySession, setActiveTabBySession] = useState<
    Record<string, string>
  >({});

  const [theme, setTheme] = useState<"light" | "dark">("light");
  const [namingMode, setNamingMode] = useState<NamingMode>("logical");
  const [explicitErDiagrams, setExplicitErDiagrams] = useState<
    Record<string, boolean>
  >({});
  const [leftVisible, setLeftVisible] = useState(true);
  const [rightVisible, setRightVisible] = useState(true);
  const [bottomVisible, setBottomVisible] = useState(false);
  const [bottomTab, setBottomTab] = useState<DrawerTab>("agent");
  const [focusMode, setFocusMode] = useState(false);
  const [lensMode, setLensMode] = useState<CanvasLensMode>("off");

  const [reqSubTab, setReqSubTab] = useState<ReqSubTabKey>("split");
  const [glossaryOpen, setGlossaryOpen] = useState(false);

  const [selection, setSelection] = useState<WorkbenchSelection>({
    type: "none",
  });
  const [activeTool, setActiveTool] = useState<ToolboxItem | null>(null);
  const [zoomPercent, setZoomPercent] = useState(100);
  const [focusNodeRequest, setFocusNodeRequest] = useState<{
    nodeId: string;
    nonce: number;
  } | null>(null);

  const [paletteOpen, setPaletteOpen] = useState(false);
  const [scaffoldOpen, setScaffoldOpen] = useState(false);
  const [codeGovernanceOpen, setCodeGovernanceOpen] = useState(false);
  const [codeGovernanceTab, setCodeGovernanceTab] =
    useState<CodeGovernanceTab>("reverse");
  const [createDiagramModalRequest, setCreateDiagramModalRequest] = useState<{
    nonce: number;
    ownerPackageId?: string | null;
    kind?: DiagramKind;
  } | null>(null);
  const [exportModal, setExportModal] = useState<{
    title: string;
    content: string;
  } | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  const showToast = useCallback((message: string) => {
    setToast(message);
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
      toastTimerRef.current = null;
    }, 2600);
  }, []);

  // 应用浅/深双主题属性
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  const applyWorkbenchSnapshot = useCallback((wb: WorkbenchSnapshot) => {
    setSessions(wb.sessions);
    setActiveSessionId(wb.active_session_id);
    setSnapshot(wb.active);
    setTabsBySession((prev) => ({
      ...prev,
      [wb.active_session_id]: deriveOpenTabs(
        wb.active,
        prev[wb.active_session_id]
      ),
    }));
    setActiveTabBySession((prev) => {
      if (prev[wb.active_session_id]) return prev;
      return {
        ...prev,
        [wb.active_session_id]: BUILTIN_REQ_VIEW_ID,
      };
    });
    setSelection({ type: "none" });
    setActiveTool(null);
    setLensMode("off");
  }, []);

  const applySessionUpdate = useCallback(
    (nextSnap: SessionSnapshot, preferDiagramId?: string | null) => {
      setSnapshot(nextSnap);
      setTabsBySession((prev) => ({
        ...prev,
        [nextSnap.session_id]: deriveOpenTabs(
          nextSnap,
          prev[nextSnap.session_id]
        ),
      }));
      if (preferDiagramId && nextSnap.project.diagrams[preferDiagramId]) {
        setActiveTabBySession((prev) => ({
          ...prev,
          [nextSnap.session_id]: preferDiagramId,
        }));
      }
      void listSessions()
        .then(setSessions)
        .catch(() => {});
    },
    []
  );

  // 初始化引导工作台
  useEffect(() => {
    bootstrapWorkbench()
      .then((wb) => {
        applyWorkbenchSnapshot(wb);
      })
      .catch((err) => {
        showToast(`初始化失败: ${formatRpcError(err)}`);
      })
      .finally(() => setLoading(false));
  }, [applyWorkbenchSnapshot, showToast]);

  const activeTabId =
    activeTabBySession[activeSessionId] ?? BUILTIN_REQ_VIEW_ID;
  const openTabIds = useMemo(() => {
    if (!snapshot) return [BUILTIN_REQ_VIEW_ID];
    return tabsBySession[activeSessionId] ?? deriveOpenTabs(snapshot);
  }, [snapshot, tabsBySession, activeSessionId]);

  const activeDiagram =
    snapshot && activeTabId !== BUILTIN_REQ_VIEW_ID
      ? (snapshot.project.diagrams[activeTabId] ?? null)
      : null;

  const activateTab = useCallback(
    (tabId: string, highlightElementId?: string | null) => {
      if (!snapshot) return;
      if (tabId !== BUILTIN_REQ_VIEW_ID && !snapshot.project.diagrams[tabId]) {
        return;
      }
      setTabsBySession((prev) => {
        const cur = prev[activeSessionId] ?? deriveOpenTabs(snapshot);
        if (cur.includes(tabId)) return prev;
        return { ...prev, [activeSessionId]: [...cur, tabId] };
      });
      setActiveTabBySession((prev) => ({ ...prev, [activeSessionId]: tabId }));
      setActiveTool(null);

      if (tabId !== BUILTIN_REQ_VIEW_ID) {
        const diag = snapshot.project.diagrams[tabId];
        if (isGapViewDiagram(snapshot.project, diag)) {
          setLensMode("diff");
        }
        if (highlightElementId) {
          const node = diag?.nodes.find((n) => n.element_id === highlightElementId);
          if (node) {
            setSelection({
              type: "node",
              nodeId: node.id,
              elementId: highlightElementId,
            });
            setFocusNodeRequest({ nodeId: node.id, nonce: Date.now() });
            return;
          }
        }
        setSelection({ type: "none" });
      }
    },
    [snapshot, activeSessionId]
  );

  const handleCloseTab = useCallback(
    (tabId: string) => {
      if (tabId === BUILTIN_REQ_VIEW_ID) return;
      setTabsBySession((prev) => {
        const cur = prev[activeSessionId] ?? [BUILTIN_REQ_VIEW_ID];
        const next = cur.filter((id) => id !== tabId);
        return {
          ...prev,
          [activeSessionId]: next.length > 0 ? next : [BUILTIN_REQ_VIEW_ID],
        };
      });
      if (activeTabId === tabId) {
        setActiveTabBySession((prev) => ({
          ...prev,
          [activeSessionId]: BUILTIN_REQ_VIEW_ID,
        }));
      }
    },
    [activeSessionId, activeTabId]
  );

  // 通用事务提交封装（返回最新 ProjectDocument 以供左侧树等调用方链式使用）
  const handleCommitBatch = useCallback(
    async (summary: string, ops: BatchOp[]): Promise<ProjectDocument | null> => {
      if (!snapshot || ops.length === 0) return null;
      setBusy(true);
      try {
        const nextSnap = await applySessionBatch(
          snapshot.session_id,
          summary,
          ops
        );
        applySessionUpdate(nextSnap);
        return nextSnap.project;
      } catch (err) {
        showToast(`操作失败: ${formatRpcError(err)}`);
        return null;
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handleCommitBatchVoid = useCallback(
    async (summary: string, ops: BatchOp[]): Promise<void> => {
      await handleCommitBatch(summary, ops);
    },
    [handleCommitBatch]
  );

  // 新建建模图表（支持指定归属包）
  const handleCreateDiagram = useCallback(
    async (
      kind: DiagramKind,
      name: string,
      level: DiagramLevel,
      ownerPackageId?: string | null
    ) => {
      if (!snapshot) return;
      setBusy(true);
      try {
        const nextSnap = await applySessionBatch(
          snapshot.session_id,
          `新建图表 ${name}`,
          [
            {
              op: "create_diagram",
              ref_id: "$diag_new",
              kind,
              level,
              name,
              owner_package_id: ownerPackageId ?? null,
            },
          ]
        );
        const existingIds = new Set(Object.keys(snapshot.project.diagrams));
        const createdId = Object.keys(nextSnap.project.diagrams).find(
          (id) => !existingIds.has(id)
        );
        applySessionUpdate(nextSnap, createdId ?? null);
      } catch (err) {
        showToast(`新建图表失败: ${formatRpcError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handleMoveNodes = useCallback(
    async (diagramId: string, updates: NodeMoveUpdate[]) => {
      if (!snapshot || updates.length === 0) return;
      try {
        const nextSnap = await moveDiagramNodes(
          snapshot.session_id,
          diagramId,
          updates
        );
        applySessionUpdate(nextSnap);
      } catch (err) {
        showToast(`移动节点失败: ${formatRpcError(err)}`);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handleRunLayout = useCallback(
    async (diagramId: string, preservePinned: boolean) => {
      if (!snapshot) return;
      setBusy(true);
      try {
        const nextSnap = await runSessionLayout(
          snapshot.session_id,
          diagramId,
          preservePinned
        );
        applySessionUpdate(nextSnap);
        showToast(preservePinned ? "已执行增量自动布局" : "已执行全图重新布局");
      } catch (err) {
        showToast(`布局失败: ${formatRpcError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handleRollback = useCallback(
    async (journalId?: string) => {
      if (!snapshot) return;
      setBusy(true);
      try {
        const nextSnap = await rollbackSessionJournal(
          snapshot.session_id,
          journalId ?? null
        );
        applySessionUpdate(nextSnap);
        showToast("已整批回滚至事务执行前状态");
      } catch (err) {
        showToast(`回滚失败: ${formatRpcError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  // 会话管理操作
  const handleSwitchSession = useCallback(
    async (sessionId: string) => {
      if (sessionId === activeSessionId) return;
      setBusy(true);
      try {
        const wb = await switchSession(sessionId);
        applyWorkbenchSnapshot(wb);
        showToast(`已切换项目：${wb.active.project.name}`);
      } catch (err) {
        showToast(`切换失败: ${formatRpcError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [activeSessionId, applyWorkbenchSnapshot, showToast]
  );

  const handleOpenProject = useCallback(async () => {
    try {
      const path = await pickOpenProjectJson();
      if (!path) return;
      setBusy(true);
      const wb = await openProjectFile(path);
      applyWorkbenchSnapshot(wb);
      showToast(`已打开项目：${wb.active.project.name}`);
    } catch (err) {
      showToast(`打开失败: ${formatRpcError(err)}`);
    } finally {
      setBusy(false);
    }
  }, [applyWorkbenchSnapshot, showToast]);

  const handleCreateProject = useCallback(async () => {
    try {
      const path = await pickSaveProjectJson("new-project.json");
      if (!path) return;
      const baseName =
        path
          .split(/[\\/]/)
          .pop()
          ?.replace(/\.json$/i, "") || "新建建模项目";
      setBusy(true);
      const wb = await createProjectFile(path, baseName, "");
      applyWorkbenchSnapshot(wb);
      showToast(`已创建新项目：${wb.active.project.name}`);
    } catch (err) {
      showToast(`新建失败: ${formatRpcError(err)}`);
    } finally {
      setBusy(false);
    }
  }, [applyWorkbenchSnapshot, showToast]);

  const handleSaveAs = useCallback(async () => {
    if (!snapshot) return;
    try {
      const path = await pickSaveProjectJson(`${snapshot.project.id}.json`);
      if (!path) return;
      setBusy(true);
      const wb = await saveSessionAs(snapshot.session_id, path);
      applyWorkbenchSnapshot(wb);
      showToast(`已保存至：${path}`);
    } catch (err) {
      showToast(`另存为失败: ${formatRpcError(err)}`);
    } finally {
      setBusy(false);
    }
  }, [snapshot, applyWorkbenchSnapshot, showToast]);

  const handleCloseSession = useCallback(
    async (sessionId: string) => {
      try {
        setBusy(true);
        const wb = await closeSession(sessionId);
        applyWorkbenchSnapshot(wb);
        showToast("已关闭项目会话");
      } catch (err) {
        showToast(`关闭失败: ${formatRpcError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [applyWorkbenchSnapshot, showToast]
  );

  const handleImportDocx = useCallback(async () => {
    if (!snapshot) return;
    try {
      const path = await pickDocxFile();
      if (!path) return;
      setBusy(true);
      const nextSnap = await importDocxFile(snapshot.session_id, path, true);
      applySessionUpdate(nextSnap);
      activateTab(BUILTIN_REQ_VIEW_ID);
      showToast("已导入 Word 需求文档并生成拆解初稿");
    } catch (err) {
      showToast(`导入 DOCX 失败: ${formatRpcError(err)}`);
    } finally {
      setBusy(false);
    }
  }, [snapshot, applySessionUpdate, activateTab, showToast]);

  const handleImportPlainText = useCallback(
    async (title: string, text: string, autoDraft: boolean) => {
      if (!snapshot) return;
      setBusy(true);
      try {
        const nextSnap = await importPlainRequirementText(
          snapshot.session_id,
          title,
          text,
          autoDraft
        );
        applySessionUpdate(nextSnap);
        showToast("已拆解导入结构化需求规格");
      } catch (err) {
        showToast(`导入需求失败: ${formatRpcError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handleFetchScaffoldPreview = useCallback(
    async (sel: ScaffoldSelection) => {
      if (!snapshot) {
        throw new Error("当前没有激活项目会话");
      }
      return previewScaffold(snapshot.session_id, sel);
    },
    [snapshot]
  );

  const handleApplyScaffold = useCallback(
    async (sel: ScaffoldSelection) => {
      if (!snapshot) return;
      setBusy(true);
      try {
        const nextSnap = await applyScaffold(snapshot.session_id, sel);
        applySessionUpdate(
          nextSnap,
          nextSnap.project.active_diagram_id ?? undefined
        );
        showToast("三阶渐进建模脚手架已生成并完成自动排版");
      } catch (err) {
        showToast(`脚手架生成失败: ${formatRpcError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handleExportDiagram = useCallback(
    async (format: "svg" | "mermaid", copyToClipboard = false) => {
      if (!snapshot || !activeDiagram) {
        showToast("请先切换到一个架构图表标签页");
        return;
      }
      try {
        const content = await exportSessionDiagram(
          snapshot.session_id,
          activeDiagram.id,
          format
        );
        if (copyToClipboard && navigator.clipboard) {
          await navigator.clipboard.writeText(content);
          showToast(`已复制「${activeDiagram.name}」的 Mermaid 文本`);
        } else {
          setExportModal({
            title: `${activeDiagram.name} · ${format.toUpperCase()} 导出预览`,
            content,
          });
        }
      } catch (err) {
        showToast(`导出失败: ${formatRpcError(err)}`);
      }
    },
    [snapshot, activeDiagram, showToast]
  );

  const handleExportCode = useCallback(
    async (
      outDir: string,
      options: JavaCodeOptions
    ): Promise<JavaExportReport> => {
      if (!snapshot) {
        throw new Error("当前没有激活项目会话");
      }
      return exportSessionCode(snapshot.session_id, outDir, options);
    },
    [snapshot]
  );

  const handleInspectCodeDrift = useCallback(
    async (
      srcDir: string,
      options: JavaCodeOptions
    ): Promise<CodeDriftReport> => {
      if (!snapshot) {
        throw new Error("当前没有激活项目会话");
      }
      return inspectSessionCodeDrift(snapshot.session_id, srcDir, options);
    },
    [snapshot]
  );

  const handleSyncCodeToModel = useCallback(
    async (
      srcDir: string,
      options: JavaCodeOptions,
      autoLayout: boolean
    ): Promise<CodeSyncSessionResponse> => {
      if (!snapshot) {
        throw new Error("当前没有激活项目会话");
      }
      setBusy(true);
      try {
        const prevElementIds = new Set(Object.keys(snapshot.project.elements));
        const res = await syncSessionCodeToModel(
          snapshot.session_id,
          srcDir,
          options,
          autoLayout
        );
        const targetDiagramId =
          res.result.diagram_id ??
          res.snapshot.project.active_diagram_id ??
          null;
        applySessionUpdate(res.snapshot, targetDiagramId);

        if (
          targetDiagramId &&
          res.snapshot.project.diagrams[targetDiagramId]
        ) {
          const diag = res.snapshot.project.diagrams[targetDiagramId];
          const addedAgentElId =
            Object.values(res.snapshot.project.elements).find(
              (el) => !prevElementIds.has(el.id) && el.agent_added
            )?.id ??
            Object.values(res.snapshot.project.elements).find(
              (el) => !prevElementIds.has(el.id)
            )?.id ??
            null;
          const targetNode = addedAgentElId
            ? diag.nodes.find((n) => n.element_id === addedAgentElId)
            : diag.nodes.find((n) => {
                const el = n.element_id
                  ? res.snapshot.project.elements[n.element_id]
                  : null;
                return Boolean(el?.agent_added);
              });
          if (targetNode) {
            setSelection({
              type: "node",
              nodeId: targetNode.id,
              elementId: targetNode.element_id ?? null,
            });
            setFocusNodeRequest({ nodeId: targetNode.id, nonce: Date.now() });
          } else {
            setSelection({ type: "none" });
          }
        }

        if (res.result.applied_ops_count > 0) {
          showToast(
            `已同步 ${res.result.applied_ops_count} 项代码结构至架构图（Agent 新增已标注，支持 Ctrl+Z 一键回滚）`
          );
        } else {
          showToast("当前源码与语义模型已对齐，无新增偏离");
        }
        return res;
      } catch (err) {
        showToast(`代码反向同步失败: ${formatRpcError(err)}`);
        throw err;
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handleReverseSessionCodebase = useCallback(
    async (
      srcDir: string,
      sqlDir?: string | null,
      basePackage?: string | null,
      autoBridge = true
    ): Promise<ReverseCodeSessionResponse> => {
      if (!snapshot) {
        throw new Error("当前没有激活项目会话");
      }
      setBusy(true);
      try {
        const res = await reverseSessionCodebase(
          snapshot.session_id,
          srcDir,
          sqlDir,
          basePackage,
          autoBridge
        );
        applySessionUpdate(res.snapshot);
        showToast(
          `已刷新「${res.report.project_name}」代码现状层（自动桥接 ${res.report.bridged_design_count} 个设计元素 · ${res.report.generated_diagrams.length} 张逆向图）`
        );
        return res;
      } catch (err) {
        showToast(`代码现状逆向失败: ${formatRpcError(err)}`);
        throw err;
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handlePromoteShadowToDesign = useCallback(
    async (
      reversedElementIds: string[],
      targetPackageId?: string | null,
      createRequirement = true
    ): Promise<SessionSnapshot> => {
      if (!snapshot) {
        throw new Error("当前没有激活项目会话");
      }
      setBusy(true);
      try {
        const nextSnap = await promoteShadowToDesign(
          snapshot.session_id,
          reversedElementIds,
          targetPackageId,
          createRequirement
        );
        applySessionUpdate(nextSnap);
        return nextSnap;
      } catch (err) {
        showToast(`纳管野生代码失败: ${formatRpcError(err)}`);
        throw err;
      } finally {
        setBusy(false);
      }
    },
    [snapshot, applySessionUpdate, showToast]
  );

  const handleOpenGapDiagram = useCallback(() => {
    if (!snapshot) return;
    const gapDiagId = findDefaultGapDiagramId(snapshot.project);
    if (gapDiagId) {
      activateTab(gapDiagId);
      setLensMode("diff");
    } else {
      setLensMode("diff");
      showToast("已切换至代码差距透视视图");
    }
  }, [snapshot, activateTab, showToast]);

  const handlePromoteShadowFromCanvas = useCallback(
    async (reversedElementIds: string[], label?: string) => {
      if (reversedElementIds.length === 0) return;
      await handlePromoteShadowToDesign(reversedElementIds, null, true);
      showToast(
        label
          ? `已纳管 ${label} 进正向设计`
          : `已纳管 ${reversedElementIds.length} 项进正向设计`
      );
    },
    [handlePromoteShadowToDesign, showToast]
  );

  const handleCopyContractFromCanvas = useCallback(
    async (elementId: string) => {
      if (!snapshot) return;
      const el = snapshot.project.elements[elementId];
      if (!el) return;
      const existingGap = snapshot.gap_report.unimplemented_designs.find(
        (g) => g.design_element_id === elementId
      );
      const pkg = el.package_id
        ? snapshot.project.packages.find((p) => p.id === el.package_id)
        : undefined;
      const reqCodes = el.requirement_ids
        .map((rid) => snapshot.project.requirements[rid]?.code)
        .filter((c): c is string => Boolean(c));
      const fallbackGap = {
        design_element_id: el.id,
        name: el.name,
        logical_name: el.logical_name ?? null,
        kind: el.kind,
        package_name: pkg ? pkg.logical_name || pkg.name : "(未分包)",
        requirement_ids: [...el.requirement_ids],
        requirement_codes: reqCodes,
        expected_operation_count: el.operations.length,
        expected_column_count: el.columns.length,
        diagram_ids: [],
      };
      const md = buildDesignContractMarkdown(
        snapshot.project,
        existingGap ?? fallbackGap
      );
      try {
        if (navigator.clipboard) {
          await navigator.clipboard.writeText(md);
          showToast(`已复制「${el.name}」契约 Markdown`);
        } else {
          showToast("当前环境不支持剪贴板写入");
        }
      } catch (err) {
        showToast(`复制失败: ${formatRpcError(err)}`);
      }
    },
    [snapshot, showToast]
  );

  // 订阅后端事件推送（外部 MCP 修改、校验刷新、原生桌面菜单）
  const menuHandlerRef = useRef<(actionId: string) => void>(() => {});
  menuHandlerRef.current = (actionId: string) => {
    switch (actionId) {
      case "file:new":
        void handleCreateProject();
        break;
      case "file:open":
        void handleOpenProject();
        break;
      case "file:save_as":
        void handleSaveAs();
        break;
      case "file:import_docx":
        void handleImportDocx();
        break;
      case "file:import_text":
        activateTab(BUILTIN_REQ_VIEW_ID);
        setReqSubTab("split");
        break;
      case "file:export_svg":
        void handleExportDiagram("svg");
        break;
      case "file:export_mermaid":
        void handleExportDiagram("mermaid");
        break;
      case "file:export_code":
        setCodeGovernanceTab("export");
        setCodeGovernanceOpen(true);
        break;
      case "file:close_session":
        if (activeSessionId) void handleCloseSession(activeSessionId);
        break;
      case "edit:undo":
        void handleRollback();
        break;
      case "edit:command_palette":
        setPaletteOpen(true);
        break;
      case "edit:copy_mermaid":
        void handleExportDiagram("mermaid", true);
        break;
      case "model:requirements":
        activateTab(BUILTIN_REQ_VIEW_ID);
        setReqSubTab("split");
        break;
      case "model:traceability":
        activateTab(BUILTIN_REQ_VIEW_ID);
        setReqSubTab("matrix");
        break;
      case "model:scaffold":
        setScaffoldOpen(true);
        break;
      case "model:validate":
        setFocusMode(false);
        setBottomVisible(true);
        setBottomTab("validation");
        break;
      case "view:toggle_left":
        setFocusMode(false);
        setLeftVisible((v) => !v);
        break;
      case "view:toggle_right":
        setFocusMode(false);
        setRightVisible((v) => !v);
        break;
      case "view:toggle_bottom":
        setFocusMode(false);
        setBottomVisible((v) => !v);
        break;
      case "view:toggle_coverage_lens":
        setLensMode((m) => (m === "req" ? "off" : "req"));
        break;
      case "view:toggle_theme":
        setTheme((t) => (t === "light" ? "dark" : "light"));
        break;
      case "layout:auto_preserve":
        if (activeDiagram) void handleRunLayout(activeDiagram.id, true);
        break;
      case "layout:auto_reset":
        if (activeDiagram) void handleRunLayout(activeDiagram.id, false);
        break;
      case "agent:sync_code":
        setCodeGovernanceTab("sync");
        setCodeGovernanceOpen(true);
        break;
      case "agent:open_mcp_info":
        setFocusMode(false);
        setBottomVisible(true);
        setBottomTab("agent");
        break;
      case "agent:reload_disk":
        if (snapshot?.file_path) {
          void openProjectFile(snapshot.file_path).then((wb) => {
            applyWorkbenchSnapshot(wb);
            showToast("已从磁盘重新加载最新项目状态");
          });
        } else {
          showToast("当前为内存演示会话，另存为本地文件后可启用外部同步");
        }
        break;
    }
  };

  useEffect(() => {
    let cleanup: (() => void) | null = null;
    void subscribeWorkbenchEvents({
      onProjectUpdated: (updatedSnap) => {
        if (updatedSnap.session_id === activeSessionId) {
          applySessionUpdate(updatedSnap);
          showToast("检测到外部进程更新，已实时同步最新模型");
        } else {
          void listSessions()
            .then(setSessions)
            .catch(() => {});
        }
      },
      onValidationUpdated: (issues) => {
        setSnapshot((prev) => (prev ? { ...prev, issues } : prev));
      },
      onMenuAction: (actionId) => {
        menuHandlerRef.current(actionId);
      },
      onSessionsUpdated: (nextSessions) => {
        setSessions(nextSessions);
      },
    }).then((unsub) => {
      cleanup = unsub;
    });
    return () => {
      cleanup?.();
    };
  }, [activeSessionId, applySessionUpdate, showToast]);

  // 全局快捷键：Ctrl+K / Ctrl+P / Esc / Delete / Ctrl+Delete / Ctrl+Z
  useEffect(() => {
    const onKeyDown = (ev: KeyboardEvent) => {
      const activeEl = document.activeElement;
      const isEditing =
        activeEl instanceof HTMLInputElement ||
        activeEl instanceof HTMLTextAreaElement ||
        activeEl instanceof HTMLSelectElement;

      if ((ev.ctrlKey || ev.metaKey) && (ev.key === "k" || ev.key === "p")) {
        ev.preventDefault();
        setPaletteOpen((v) => !v);
        return;
      }

      if (ev.key === "Escape") {
        if (paletteOpen) {
          setPaletteOpen(false);
          return;
        }
        if (scaffoldOpen) {
          setScaffoldOpen(false);
          return;
        }
        if (codeGovernanceOpen) {
          setCodeGovernanceOpen(false);
          return;
        }
        if (exportModal) {
          setExportModal(null);
          return;
        }
        if (activeTool) {
          setActiveTool(null);
          return;
        }
      }

      if (isEditing) return;

      if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "z") {
        ev.preventDefault();
        void handleRollback();
        return;
      }

      if (ev.key === "Delete" || ev.key === "Backspace") {
        if (!snapshot || !activeDiagram) return;
        if (selection.type === "node") {
          ev.preventDefault();
          if ((ev.ctrlKey || ev.metaKey) && selection.elementId) {
            void handleCommitBatch("级联删除模型元素", [
              buildDeleteElementOp(selection.elementId),
            ]);
          } else {
            void handleCommitBatch("从当前图移除图元投影", [
              buildRemoveNodePresentationOp(activeDiagram.id, selection.nodeId),
            ]);
          }
          setSelection({ type: "none" });
        } else if (selection.type === "edge") {
          ev.preventDefault();
          void handleCommitBatch("移除当前连线投影", [
            {
              op: "remove_edge_presentation",
              diagram_id: activeDiagram.id,
              edge_id: selection.edgeId,
            },
          ]);
          setSelection({ type: "none" });
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    paletteOpen,
    scaffoldOpen,
    codeGovernanceOpen,
    exportModal,
    activeTool,
    snapshot,
    activeDiagram,
    selection,
    handleCommitBatch,
    handleRollback,
  ]);

  const paletteActions: PaletteActionDef[] = useMemo(
    () => [
      {
        id: "req_split",
        label: "前往项目需求 · 原文拆解视图",
        detail: "查看原文条款标注与 1:N 规格清单",
      },
      {
        id: "req_matrix",
        label: "前往项目需求 · 4 列覆盖核对表",
        detail: "检查业务流程与领域模型/ER 覆盖闭环",
      },
      {
        id: "scaffold",
        label: "打开 L0 ➔ L1 ➔ L2 三阶建模向导",
        detail: "运行收口闸门检查并一键生成分层模型",
      },
      {
        id: "layout",
        label: "整理当前图表布局（保留锁定节点）",
        detail: "调用后端确定性分图种布局引擎",
        shortcut: "Ctrl+L",
      },
      {
        id: "toggle_lens",
        label: "切换需求覆盖透视镜 (Coverage Lens)",
        detail: "在画布节点高亮需求覆盖闭环与孤儿告警",
      },
      {
        id: "toggle_theme",
        label: "切换浅色 / 深色主题",
        detail: "工程纸面浅色 ↔ StarUML 风格暗色",
      },
      {
        id: "toggle_naming_mode",
        label: "切换命名视图：逻辑名 ↔ 物理名 ↔ 双语",
        detail: "全局切换中文逻辑名 / 英文物理标识符 / 中英双语展示",
      },
      {
        id: "open_val",
        label: "查看全量模型校验问题",
        detail: "展开底部抽屉检查 10 类正反向规则",
      },
      {
        id: "export_mermaid",
        label: "导出当前图表为 Mermaid 文本",
        detail: "由后端生成标准 Mermaid 源码",
      },
      {
        id: "export_svg",
        label: "导出当前图表为工程矢量 SVG",
        detail: "由后端生成自包含矢量 SVG",
      },
      {
        id: "open_gap_diagram",
        label: "打开设计与代码全景差距图",
        detail: "跳转 80_gap_views 差距图并开启代码差距透镜",
      },
      {
        id: "code_reverse",
        label: "代码与模型：代码逆向...",
        detail: "扫描本地 Java + SQL 目录并合入 90_code_reality",
      },
      {
        id: "code_export",
        label: "代码与模型：Java 导出...",
        detail: "从正向设计导出 .java 源码文件",
      },
      {
        id: "code_sync",
        label: "代码与模型：结构同步...",
        detail: "检查源码与模型的结构差异并同步到类图",
      },
      {
        id: "rollback",
        label: "回滚最近一批事务变更",
        detail: "恢复最近一条 JournalEntry 执行前快照",
        shortcut: "Ctrl+Z",
      },
      ...sessions.map((s) => ({
        id: `switch_session:${s.session_id}`,
        label: `切换项目：${s.title}`,
        detail: `${s.is_demo ? "演示" : "实战"} · ${s.diagram_count} 图 / ${s.element_count} 元${s.file_path ? ` · ${s.file_path}` : ""}`,
      })),
    ],
    [sessions]
  );

  const handlePaletteSelect = (item: PaletteItem) => {
    if (item.category === "command") {
      switch (item.targetId) {
        case "req_split":
          activateTab(BUILTIN_REQ_VIEW_ID);
          setReqSubTab("split");
          break;
        case "req_matrix":
          activateTab(BUILTIN_REQ_VIEW_ID);
          setReqSubTab("matrix");
          break;
        case "scaffold":
          setScaffoldOpen(true);
          break;
        case "layout":
          if (activeDiagram) void handleRunLayout(activeDiagram.id, true);
          break;
        case "toggle_lens":
          setLensMode((m) => (m === "req" ? "off" : "req"));
          break;
        case "toggle_theme":
          setTheme((t) => (t === "light" ? "dark" : "light"));
          break;
        case "toggle_naming_mode":
          setExplicitErDiagrams({});
          setNamingMode((prev) =>
            prev === "logical"
              ? "physical"
              : prev === "physical"
                ? "both"
                : "logical"
          );
          break;
        case "open_val":
          setFocusMode(false);
          setBottomVisible(true);
          setBottomTab("validation");
          break;
        case "export_mermaid":
          void handleExportDiagram("mermaid");
          break;
        case "export_svg":
          void handleExportDiagram("svg");
          break;
        case "open_gap_diagram":
          handleOpenGapDiagram();
          break;
        case "code_reverse":
          setCodeGovernanceTab("reverse");
          setCodeGovernanceOpen(true);
          break;
        case "code_export":
          setCodeGovernanceTab("export");
          setCodeGovernanceOpen(true);
          break;
        case "code_sync":
          setCodeGovernanceTab("sync");
          setCodeGovernanceOpen(true);
          break;
        case "rollback":
          void handleRollback();
          break;
        default:
          if (item.targetId?.startsWith("switch_session:")) {
            const sid = item.targetId.slice("switch_session:".length);
            if (sid) void handleSwitchSession(sid);
          }
          break;
      }
      return;
    }

    if (item.category === "diagram" && item.diagramId) {
      activateTab(item.diagramId);
      return;
    }

    if (item.category === "requirement" && item.targetId) {
      activateTab(BUILTIN_REQ_VIEW_ID);
      setReqSubTab("split");
      setSelection({ type: "requirement", requirementId: item.targetId });
      return;
    }

    if (item.category === "element" && item.targetId) {
      if (item.diagramId) {
        activateTab(item.diagramId, item.targetId);
      } else {
        setSelection({ type: "element", elementId: item.targetId });
        showToast("该元素尚未投影至画布 (×0)，已在右侧检查器选中");
      }
    }
  };

  if (loading || !snapshot) {
    return (
      <div
        className="app-shell"
        style={{
          alignItems: "center",
          justifyContent: "center",
          color: "var(--text-secondary)",
        }}
      >
        正在初始化 AstahRust 建模工作台...
      </div>
    );
  }

  const project = snapshot.project;
  const latestJournal =
    project.journal.length > 0
      ? project.journal[project.journal.length - 1]
      : null;

  return (
    <div className="app-shell">
      <TopBar
        sessions={sessions}
        activeSessionId={activeSessionId}
        activeProjectTitle={resolveDisplayName(
          project.name,
          project.logical_name,
          namingMode
        )}
        activeDirty={snapshot.dirty}
        latestJournal={latestJournal}
        journalCount={project.journal.length}
        leftVisible={leftVisible}
        rightVisible={rightVisible}
        bottomVisible={bottomVisible}
        focusMode={focusMode}
        theme={theme}
        namingMode={namingMode}
        hasReversedLayer={snapshot.gap_report.summary.has_reversed_layer}
        designRealizationRate={Math.round(
          snapshot.gap_report.summary.design_realization_rate * 100
        )}
        onChangeNamingMode={(mode) => {
          setExplicitErDiagrams({});
          setNamingMode(mode);
        }}
        onOpenGapDiagram={handleOpenGapDiagram}
        onOpenCodeSettings={() => {
          setCodeGovernanceTab("reverse");
          setCodeGovernanceOpen(true);
        }}
        onSwitchSession={(sid) => void handleSwitchSession(sid)}
        onOpenProject={() => void handleOpenProject()}
        onCreateProject={() => void handleCreateProject()}
        onSaveAs={() => void handleSaveAs()}
        onCloseSession={(sid) => void handleCloseSession(sid)}
        onOpenCommandPalette={() => setPaletteOpen(true)}
        onToggleLeft={() => {
          setFocusMode(false);
          setLeftVisible((v) => !v);
        }}
        onToggleRight={() => {
          setFocusMode(false);
          setRightVisible((v) => !v);
        }}
        onToggleBottom={() => {
          setFocusMode(false);
          setBottomVisible((v) => !v);
        }}
        onToggleFocus={() => setFocusMode((v) => !v)}
        onOpenAgentDrawer={() => {
          setFocusMode(false);
          setBottomVisible(true);
          setBottomTab("agent");
        }}
        onToggleTheme={() =>
          setTheme((t) => (t === "light" ? "dark" : "light"))
        }
      />

      <main className="workspace-body">
        <LeftSidebar
          hidden={focusMode || !leftVisible}
          project={project}
          traceability={snapshot.traceability}
          activeTabId={activeTabId}
          activeDiagram={activeDiagram}
          reqSubTab={reqSubTab}
          glossaryOpen={glossaryOpen}
          selection={selection}
          activeTool={activeTool}
          namingMode={namingMode}
          onSelectReqView={(subTab, openGls) => {
            activateTab(BUILTIN_REQ_VIEW_ID);
            setReqSubTab(subTab);
            if (openGls !== undefined) {
              setGlossaryOpen(openGls);
            }
          }}
          onSelectRequirement={(reqId) => {
            activateTab(BUILTIN_REQ_VIEW_ID);
            setReqSubTab("split");
            setSelection({ type: "requirement", requirementId: reqId });
          }}
          onSelectElement={(elementId, jumpDiagramId) => {
            if (jumpDiagramId) {
              activateTab(jumpDiagramId, elementId);
            } else {
              setSelection({ type: "element", elementId });
              showToast("该语义元素尚未投影至任何画布 (×0)");
            }
          }}
          onSelectPackage={(packageId) =>
            setSelection({ type: "package", packageId })
          }
          onActivateDiagram={(diagId, highlightElId) =>
            activateTab(diagId, highlightElId)
          }
          onSelectTool={setActiveTool}
          onCommitBatch={handleCommitBatch}
          onRequestCreateDiagram={(ownerPackageId, kind) =>
            setCreateDiagramModalRequest({
              nonce: Date.now(),
              ownerPackageId: ownerPackageId ?? null,
              kind,
            })
          }
        />

        <section className="center-column">
          <DiagramTabsBar
            project={project}
            openTabIds={openTabIds}
            activeTabId={activeTabId}
            namingMode={namingMode}
            busy={busy}
            createDiagramModalRequest={createDiagramModalRequest}
            onSelectTab={(tid) => activateTab(tid)}
            onCloseTab={handleCloseTab}
            onCreateDiagram={handleCreateDiagram}
          />

          {activeTabId === BUILTIN_REQ_VIEW_ID || !activeDiagram ? (
            <RequirementsWorkbench
              project={project}
              traceability={snapshot.traceability}
              subTab={reqSubTab}
              glossaryOpen={glossaryOpen}
              selection={selection}
              busy={busy}
              onChangeSubTab={setReqSubTab}
              onToggleGlossary={setGlossaryOpen}
              onSelectClause={(sourceDocId, clauseId) =>
                setSelection({ type: "source", sourceDocId, clauseId })
              }
              onSelectRequirement={(reqId) =>
                setSelection({ type: "requirement", requirementId: reqId })
              }
              onJumpToDiagram={(diagId, elId) => activateTab(diagId, elId)}
              onCommitBatch={handleCommitBatchVoid}
              onImportPlainText={handleImportPlainText}
              onImportDocx={handleImportDocx}
              onOpenScaffoldWizard={() => setScaffoldOpen(true)}
            />
          ) : (
            <CanvasWorkspace
              project={project}
              traceability={snapshot.traceability}
              gapReport={snapshot.gap_report}
              activeDiagram={activeDiagram}
              selection={selection}
              activeTool={activeTool}
              lensMode={lensMode}
              namingMode={namingMode}
              erModeExplicit={Boolean(explicitErDiagrams[activeDiagram.id])}
              busy={busy}
              focusNodeRequest={focusNodeRequest}
              onSelect={setSelection}
              onActivateDiagram={(diagId, elId) => activateTab(diagId, elId)}
              onExplicitErDisplayMode={(diagId) =>
                setExplicitErDiagrams((prev) => ({ ...prev, [diagId]: true }))
              }
              onCancelTool={() => setActiveTool(null)}
              onChangeLensMode={setLensMode}
              onPromoteShadow={handlePromoteShadowFromCanvas}
              onCopyContract={handleCopyContractFromCanvas}
              onCommitBatch={handleCommitBatchVoid}
              onMoveNodes={handleMoveNodes}
              onRunLayout={handleRunLayout}
              onZoomChange={setZoomPercent}
              onNotify={showToast}
            />
          )}

          <BottomDrawer
            open={!focusMode && bottomVisible}
            activeTab={bottomTab}
            project={project}
            issues={snapshot.issues}
            busy={busy}
            onChangeTab={setBottomTab}
            onClose={() => setBottomVisible(false)}
            onRollbackJournal={(jid) => void handleRollback(jid)}
            onJumpToTarget={(diagId, elId, code) => {
              if (diagId && project.diagrams[diagId]) {
                activateTab(diagId, elId);
              } else if (code?.startsWith("SRC-") || code?.startsWith("REQ-")) {
                activateTab(BUILTIN_REQ_VIEW_ID);
                setReqSubTab(code === "REQ-UNCOV-01" || code === "REQ-SHALLOW-02" ? "matrix" : "split");
              } else if (elId && project.elements[elId]) {
                setSelection({ type: "element", elementId: elId });
              }
            }}
          />
        </section>

        <RightInspector
          hidden={focusMode || !rightVisible}
          project={project}
          traceability={snapshot.traceability}
          gapReport={snapshot.gap_report}
          activeTabId={activeTabId}
          activeDiagram={activeDiagram}
          selection={selection}
          lensMode={lensMode}
          namingMode={namingMode}
          busy={busy}
          onChangeLensMode={setLensMode}
          onExplicitErDisplayMode={(diagId) =>
            setExplicitErDiagrams((prev) => ({ ...prev, [diagId]: true }))
          }
          onSelectRequirement={(reqId) => {
            activateTab(BUILTIN_REQ_VIEW_ID);
            setReqSubTab("split");
            setSelection({ type: "requirement", requirementId: reqId });
          }}
          onJumpToDiagram={(diagId, elId) => activateTab(diagId, elId)}
          onJumpToReqClause={(clauseId) => {
            activateTab(BUILTIN_REQ_VIEW_ID);
            setReqSubTab("split");
            const doc = Object.values(project.source_documents).find((d) =>
              d.clauses.some((c) => c.id === clauseId)
            );
            if (doc) {
              setSelection({
                type: "source",
                sourceDocId: doc.id,
                clauseId,
              });
            }
          }}
          onCommitBatch={handleCommitBatchVoid}
          onPromoteShadow={async (ids) => {
            await handlePromoteShadowToDesign(ids, null, true);
            showToast(`已纳管 ${ids.length} 项进正向设计`);
          }}
          onNotify={showToast}
        />
      </main>

      <StatusBar
        project={project}
        activeTabId={activeTabId}
        activeDiagram={activeDiagram}
        selection={selection}
        issues={snapshot.issues}
        zoomPercent={zoomPercent}
        namingMode={namingMode}
        onOpenValidationDrawer={() => {
          setFocusMode(false);
          setBottomVisible(true);
          setBottomTab("validation");
        }}
      />

      <CommandPalette
        open={paletteOpen}
        snapshot={snapshot}
        actions={paletteActions}
        onClose={() => setPaletteOpen(false)}
        onSelect={handlePaletteSelect}
      />

      <ScaffoldWizardModal
        open={scaffoldOpen}
        busy={busy}
        onClose={() => setScaffoldOpen(false)}
        onFetchPreview={handleFetchScaffoldPreview}
        onApplyScaffold={handleApplyScaffold}
      />

      <CodeGovernanceModal
        open={codeGovernanceOpen}
        initialTab={codeGovernanceTab}
        project={project}
        busy={busy}
        onClose={() => setCodeGovernanceOpen(false)}
        onReverseSessionCodebase={handleReverseSessionCodebase}
        onOpenGapDiagram={handleOpenGapDiagram}
        onOpenDiagram={(diagramId, highlightElementId) =>
          activateTab(diagramId, highlightElementId)
        }
        onExportCode={handleExportCode}
        onInspectDrift={handleInspectCodeDrift}
        onSyncCodeToModel={handleSyncCodeToModel}
        onNotify={showToast}
      />

      {exportModal && (
        <div className="modal-backdrop" onClick={() => setExportModal(null)}>
          <div className="modal-card" onClick={(ev) => ev.stopPropagation()}>
            <div className="modal-head">
              <span>{exportModal.title}</span>
              <div style={{ display: "inline-flex", gap: 6 }}>
                <button
                  className="qe-btn"
                  onClick={() => {
                    void navigator.clipboard?.writeText(exportModal.content);
                    showToast("已复制到剪贴板");
                  }}
                >
                  复制内容
                </button>
                <button
                  className="icon-btn"
                  onClick={() => setExportModal(null)}
                >
                  <Icon name="close" size={14} />
                </button>
              </div>
            </div>
            <pre
              style={{
                margin: 0,
                padding: "12px 14px",
                maxHeight: 360,
                overflow: "auto",
                fontFamily: "var(--font-mono)",
                fontSize: 11,
                background: "var(--bg-panel-alt)",
                color: "var(--text-secondary)",
                userSelect: "text",
              }}
            >
              {exportModal.content}
            </pre>
          </div>
        </div>
      )}

      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
