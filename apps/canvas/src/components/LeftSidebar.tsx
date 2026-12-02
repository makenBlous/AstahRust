/**
 * 左侧边栏（256px）：
 * - 上区（模型导航器：`模型树 | 图层级 | 追溯`）：
 *   置顶 `00_需求工程` 6 项专业分层树、多级 `PackageNode`（含包直属图表、跨图投影计数 `×N`、
 *   下挂子图角标 `⊞M`、元素拖拽入画布）、完整 Astah 风格右键上下文菜单与轻量内联命名弹层；
 * - 下区（可折叠 2 列图元工具栏）：
 *   在需求视图自动收敛提示，在画布视图按 `DiagramKind` 将工具合并平铺为「图元元素」与「关系与连线」两个默认展开区域。
 */

import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
} from "react";
import { ALL_DIAGRAM_KINDS } from "../store/astahMetamodel";
import {
  BUILTIN_REQ_VIEW_ID,
  buildCreateDiagramOps,
  buildCreatePackageOps,
  buildDeleteElementOp,
  buildElementDiagramIndex,
  buildProjectExistingElementToDiagramOps,
  buildUpsertElementOp,
  formatInlineBilingualName,
  getChildDiagramsOfElement,
  getDiagramKindMeta,
  getToolboxGroups,
  hasReversedLayer,
  isGapViewDiagram,
  isGapViewPackage,
  isReversedDiagram,
  isReversedPackage,
  isTreeHiddenPseudoElement,
  resolveDisplayName,
  type ToolboxItem,
} from "../store/workbenchHelpers";
import type {
  BatchOp,
  DiagramDocument,
  DiagramKind,
  DiagramLevel,
  NamingMode,
  PackageNode,
  ProjectDocument,
  RequirementSpec,
  SemanticElement,
  SemanticKind,
  TraceabilityReport,
  WorkbenchSelection,
} from "../types/model";
import { Icon, iconNameForSemanticKind, type IconName } from "./Icon";

export type NavTabKey = "tree" | "hierarchy" | "trace";
export type ReqSubTabKey = "split" | "matrix";

export interface LeftSidebarProps {
  hidden: boolean;
  project: ProjectDocument;
  traceability: TraceabilityReport;
  activeTabId: string | null;
  activeDiagram: DiagramDocument | null;
  reqSubTab: ReqSubTabKey;
  glossaryOpen: boolean;
  selection: WorkbenchSelection;
  activeTool: ToolboxItem | null;
  namingMode: NamingMode;
  onSelectReqView: (subTab: ReqSubTabKey, openGlossary?: boolean) => void;
  onSelectRequirement: (reqId: string) => void;
  onSelectElement: (elementId: string, jumpDiagramId?: string) => void;
  onSelectPackage?: (packageId: string) => void;
  onActivateDiagram: (diagramId: string, highlightElementId?: string | null) => void;
  onSelectTool: (tool: ToolboxItem | null) => void;
  onCommitBatch?: (summary: string, ops: BatchOp[]) => Promise<ProjectDocument | null>;
  onRequestCreateDiagram?: (
    presetOwnerPackageId?: string | null,
    presetKind?: DiagramKind
  ) => void;
}

export function visibilitySymbol(v: string): string {
  switch (v) {
    case "private":
      return "-";
    case "protected":
      return "#";
    case "package":
      return "~";
    default:
      return "+";
  }
}

type TreeContextMenuTarget =
  | { kind: "root" }
  | { kind: "package"; pkg: PackageNode }
  | { kind: "element"; element: SemanticElement }
  | { kind: "diagram"; diagram: DiagramDocument };

type TreeContextMenuState = TreeContextMenuTarget & { x: number; y: number };

type SubmenuKind = "create-diagram" | "create-element" | null;

type InlinePromptState =
  | {
      mode: "create-package";
      title: string;
      defaultValue: string;
      parentId: string | null;
    }
  | {
      mode: "rename-package";
      title: string;
      defaultValue: string;
      pkg: PackageNode;
    }
  | {
      mode: "create-diagram";
      title: string;
      defaultValue: string;
      diagramKind: DiagramKind;
      level: DiagramLevel;
      ownerPackageId: string | null;
      ownerElementId: string | null;
      parentDiagramId: string | null;
    }
  | {
      mode: "rename-diagram";
      title: string;
      defaultValue: string;
      diagram: DiagramDocument;
    }
  | {
      mode: "create-element";
      title: string;
      defaultValue: string;
      semanticKind: SemanticKind;
      packageId: string | null;
    }
  | {
      mode: "rename-element";
      title: string;
      defaultValue: string;
      element: SemanticElement;
    };

type InlineConfirmState =
  | {
      kind: "delete-package";
      title: string;
      message: string;
      pkg: PackageNode;
    }
  | {
      kind: "delete-element";
      title: string;
      message: string;
      element: SemanticElement;
    }
  | {
      kind: "delete-diagram";
      title: string;
      message: string;
      diagram: DiagramDocument;
    };

const DIAGRAM_CATEGORIES: Array<{
  category: "uml" | "data_flow" | "requirement_mind";
  label: string;
}> = [
  { category: "uml", label: "UML 架构与行为图" },
  { category: "data_flow", label: "数据流与 ER 建模" },
  { category: "requirement_mind", label: "需求、导图与矩阵" },
];

function getErSemanticKindLabel(
  el: SemanticElement,
  diagIds: string[],
  diagrams: Record<string, DiagramDocument>
): string | null {
  if (el.kind === "er_entity") return "实体";
  if (el.kind === "er_attribute") return "属性";
  if (el.kind === "er_relationship") return "联系";
  if (
    el.kind === "table" &&
    diagIds.some((did) => diagrams[did]?.kind === "entity-relationship")
  ) {
    return "实体";
  }
  return null;
}

const QUICK_ELEMENT_TEMPLATES: Array<{
  kind: SemanticKind;
  label: string;
  defaultName: string;
  icon: IconName;
}> = [
  { kind: "class", label: "UML 类 (Class)", defaultName: "NewClass", icon: "class" },
  { kind: "interface", label: "接口 (Interface)", defaultName: "INewInterface", icon: "interface" },
  { kind: "service", label: "领域服务 (Service)", defaultName: "NewService", icon: "service" },
  { kind: "actor", label: "参与者 (Actor)", defaultName: "新参与者", icon: "actor" },
  { kind: "use_case", label: "用例 (UseCase)", defaultName: "新用例", icon: "usecase" },
  { kind: "component", label: "组件 (Component)", defaultName: "NewComponent", icon: "component" },
  { kind: "node", label: "部署节点 (Node)", defaultName: "AppServer", icon: "node" },
  { kind: "er_entity", label: "实体 (概念 ER)", defaultName: "新实体", icon: "erEntity" },
  { kind: "er_attribute", label: "属性 (ER)", defaultName: "新属性", icon: "erAttribute" },
  { kind: "er_relationship", label: "联系 (ER)", defaultName: "新联系", icon: "erRelationship" },
  { kind: "table", label: "实体 (逻辑/物理 ER)", defaultName: "t_entity", icon: "table" },
  { kind: "process", label: "DFD 加工 (Process)", defaultName: "新加工处理", icon: "process" },
  { kind: "external_entity", label: "外部实体", defaultName: "外部系统", icon: "entity" },
  { kind: "data_store", label: "数据存储", defaultName: "数据存储", icon: "store" },
];

const TOOLBOX_HEIGHT_STORAGE_KEY = "astahrust.toolboxHeight";
const DEFAULT_TOOLBOX_HEIGHT = 250;

export function LeftSidebar({
  hidden,
  project,
  traceability,
  activeTabId,
  activeDiagram,
  reqSubTab,
  glossaryOpen,
  selection,
  activeTool,
  namingMode,
  onSelectReqView,
  onSelectRequirement,
  onSelectElement,
  onSelectPackage,
  onActivateDiagram,
  onSelectTool,
  onCommitBatch,
  onRequestCreateDiagram,
}: LeftSidebarProps) {
  const sidebarRef = useRef<HTMLElement | null>(null);
  const [navTab, setNavTab] = useState<NavTabKey>("tree");
  const [navCollapsed, setNavCollapsed] = useState(false);
  const [toolboxCollapsed, setToolboxCollapsed] = useState(false);
  const [toolboxHeight, setToolboxHeight] = useState<number>(() => {
    try {
      const raw = window.localStorage.getItem(TOOLBOX_HEIGHT_STORAGE_KEY);
      const parsed = raw ? Number(raw) : NaN;
      if (Number.isFinite(parsed)) {
        return Math.max(110, Math.min(560, Math.round(parsed)));
      }
    } catch {
      // 忽略 localStorage 不可用场景
    }
    return DEFAULT_TOOLBOX_HEIGHT;
  });
  const [isResizingToolbox, setIsResizingToolbox] = useState(false);
  const [nodesExpanded, setNodesExpanded] = useState(true);
  const [edgesExpanded, setEdgesExpanded] = useState(true);
  const [collapsedPkgs, setCollapsedPkgs] = useState<Record<string, boolean>>({
    __pkg_req_fr__: true,
    __pkg_req_br__: true,
    __pkg_req_nfr__: true,
  });

  // 右键上下文菜单 & 轻量内联弹层状态
  const [ctxMenu, setCtxMenu] = useState<TreeContextMenuState | null>(null);
  const [openSubmenu, setOpenSubmenu] = useState<SubmenuKind>(null);
  const [inlinePrompt, setInlinePrompt] = useState<InlinePromptState | null>(null);
  const [promptInput, setPromptInput] = useState("");
  const [promptLevel, setPromptLevel] = useState<DiagramLevel>("L1");
  const [promptDiagramKind, setPromptDiagramKind] = useState<DiagramKind>("class");
  const [inlineConfirm, setInlineConfirm] = useState<InlineConfirmState | null>(null);
  const [pendingCommit, setPendingCommit] = useState(false);

  const togglePkg = (key: string, defaultCollapsed = false) => {
    setCollapsedPkgs((prev) => ({
      ...prev,
      [key]: !(prev[key] ?? defaultCollapsed),
    }));
  };

  const updateToolboxHeight = (nextH: number, persist = true) => {
    const clamped = Math.round(Math.max(96, Math.min(560, nextH)));
    setToolboxHeight(clamped);
    if (persist) {
      try {
        window.localStorage.setItem(TOOLBOX_HEIGHT_STORAGE_KEY, String(clamped));
      } catch {
        // 忽略 localStorage 异常
      }
    }
  };

  const handleToolboxResizeStart = (ev: ReactMouseEvent<HTMLDivElement>) => {
    ev.preventDefault();
    ev.stopPropagation();
    setIsResizingToolbox(true);
    let latestHeight = toolboxHeight;

    const computeNextHeight = (clientY: number) => {
      const sidebarRect = sidebarRef.current?.getBoundingClientRect();
      const maxH = Math.max(96, (sidebarRect?.height || 700) - 140);
      const bottom = sidebarRect?.bottom ?? window.innerHeight;
      return Math.round(Math.max(96, Math.min(maxH, bottom - clientY)));
    };

    const onMouseMove = (moveEv: MouseEvent) => {
      latestHeight = computeNextHeight(moveEv.clientY);
      setToolboxHeight(latestHeight);
    };

    const onMouseUp = () => {
      setIsResizingToolbox(false);
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
      try {
        window.localStorage.setItem(
          TOOLBOX_HEIGHT_STORAGE_KEY,
          String(latestHeight)
        );
      } catch {
        // 忽略 localStorage 异常
      }
    };

    document.body.style.cursor = "ns-resize";
    document.body.style.userSelect = "none";
    window.addEventListener("mousemove", onMouseMove);
    window.addEventListener("mouseup", onMouseUp);
  };

  // 切换项目时将逆向空间包与需求分类默认保持折叠，保持首屏目录清爽
  useEffect(() => {
    setCollapsedPkgs((prev) => {
      const next: Record<string, boolean> = {
        ...prev,
        __pkg_req_fr__: true,
        __pkg_req_br__: true,
        __pkg_req_nfr__: true,
        __hier_asis__: true,
      };
      for (const pkg of project.packages) {
        if (pkg.layer === "reversed" || pkg.name === "90_code_reality") {
          next[pkg.id] = true;
        }
      }
      return next;
    });
  }, [project.id]);

  // 点击外部或按 Escape 自动关闭右键菜单与轻量弹层
  useEffect(() => {
    if (!ctxMenu && !inlinePrompt && !inlineConfirm) return;
    const handleKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        setCtxMenu(null);
        setOpenSubmenu(null);
        setInlinePrompt(null);
        setInlineConfirm(null);
      }
    };
    const handleMouseDown = () => {
      if (ctxMenu) {
        setCtxMenu(null);
        setOpenSubmenu(null);
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("mousedown", handleMouseDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("mousedown", handleMouseDown);
    };
  }, [ctxMenu, inlinePrompt, inlineConfirm]);

  const openContextMenuAt = (
    ev: ReactMouseEvent,
    state: TreeContextMenuTarget
  ) => {
    ev.preventDefault();
    ev.stopPropagation();
    const menuWidth = 228;
    const menuHeight = 290;
    const x = Math.max(8, Math.min(window.innerWidth - menuWidth - 8, ev.clientX));
    const y = Math.max(8, Math.min(window.innerHeight - menuHeight - 8, ev.clientY));
    setOpenSubmenu(null);
    setCtxMenu({ ...state, x, y });
  };

  const commitAndMaybeOpenDiagram = async (
    summary: string,
    ops: BatchOp[],
    openCreatedDiagram: boolean
  ) => {
    if (!onCommitBatch || ops.length === 0) return;
    const prevDiagramIds = new Set(Object.keys(project.diagrams));
    setPendingCommit(true);
    try {
      const nextProject = await onCommitBatch(summary, ops);
      if (openCreatedDiagram && nextProject) {
        const createdDiag = Object.values(nextProject.diagrams).find(
          (d) => !prevDiagramIds.has(d.id)
        );
        if (createdDiag) {
          onActivateDiagram(createdDiag.id);
        }
      }
    } finally {
      setPendingCommit(false);
    }
  };

  const elemDiagIndex = useMemo(
    () => buildElementDiagramIndex(project),
    [project]
  );
  const allElements = Object.values(project.elements);
  const allDiagrams = Object.values(project.diagrams);
  const allReqs = Object.values(project.requirements);
  const unownedDiagrams = allDiagrams.filter((d) => !d.owner_package_id);
  const rowMap = new Map(
    traceability.rows.map((r) => [r.requirement_id, r] as const)
  );

  const selectedElementId =
    selection.type === "node"
      ? selection.elementId
      : selection.type === "element"
        ? selection.elementId
        : null;
  const selectedElement: SemanticElement | null = selectedElementId
    ? (project.elements[selectedElementId] ?? null)
    : null;
  const selectedReqId =
    selection.type === "requirement" ? selection.requirementId : null;

  const isReqTab = activeTabId === BUILTIN_REQ_VIEW_ID;

  // 默认建议包名（如 05_系统架构）
  const suggestDefaultPackageName = (): string => {
    const existingNames = new Set(project.packages.map((p) => p.name));
    if (!existingNames.has("05_系统架构")) return "05_系统架构";
    const nextIdx = String(project.packages.length + 1).padStart(2, "0");
    return `${nextIdx}_领域模块`;
  };

  const openCreatePackagePrompt = (parentId: string | null) => {
    setCtxMenu(null);
    setOpenSubmenu(null);
    const suggested = parentId ? "子模块" : suggestDefaultPackageName();
    setPromptInput(suggested);
    setInlinePrompt({
      mode: "create-package",
      title: parentId ? "新建子包" : "新建顶层包",
      defaultValue: suggested,
      parentId,
    });
  };

  const openCreateDiagramPrompt = (params: {
    kind: DiagramKind;
    ownerPackageId: string | null;
    ownerElementId: string | null;
    parentDiagramId: string | null;
    titlePrefix?: string;
  }) => {
    setCtxMenu(null);
    setOpenSubmenu(null);
    if (!onCommitBatch && onRequestCreateDiagram) {
      onRequestCreateDiagram(params.ownerPackageId, params.kind);
      return;
    }
    const meta = ALL_DIAGRAM_KINDS.find((k) => k.kind === params.kind);
    const level: DiagramLevel =
      params.ownerElementId || params.parentDiagramId
        ? "L2"
        : meta?.defaultLevel ?? "L1";
    const suggested = `${level} · ${meta?.label ?? getDiagramKindMeta(params.kind).label} ${allDiagrams.length + 1}`;
    setPromptDiagramKind(params.kind);
    setPromptLevel(level);
    setPromptInput(suggested);
    setInlinePrompt({
      mode: "create-diagram",
      title: params.titlePrefix ?? `新建${meta?.label ?? "图表"}`,
      defaultValue: suggested,
      diagramKind: params.kind,
      level,
      ownerPackageId: params.ownerPackageId,
      ownerElementId: params.ownerElementId,
      parentDiagramId: params.parentDiagramId,
    });
  };

  const openCreateElementPrompt = (
    semanticKind: SemanticKind,
    packageId: string | null
  ) => {
    setCtxMenu(null);
    setOpenSubmenu(null);
    const tpl = QUICK_ELEMENT_TEMPLATES.find((t) => t.kind === semanticKind);
    const seq = project.next_seq;
    const suggested =
      semanticKind === "table"
        ? `t_entity_${seq}`
        : `${tpl?.defaultName ?? "Element"}${seq}`;
    setPromptInput(suggested);
    setInlinePrompt({
      mode: "create-element",
      title: `新建${tpl?.label ?? semanticKind}`,
      defaultValue: suggested,
      semanticKind,
      packageId,
    });
  };

  const handleConfirmPrompt = async () => {
    if (!inlinePrompt) return;
    const trimmed = promptInput.trim();
    if (!trimmed) return;

    if (inlinePrompt.mode === "create-package") {
      if (inlinePrompt.parentId) {
        setCollapsedPkgs((prev) => ({
          ...prev,
          [inlinePrompt.parentId!]: false,
        }));
      }
      const ops = buildCreatePackageOps(trimmed, inlinePrompt.parentId);
      setInlinePrompt(null);
      await commitAndMaybeOpenDiagram(`新建包 ${trimmed}`, ops, false);
      return;
    }

    if (inlinePrompt.mode === "rename-package") {
      const { pkg } = inlinePrompt;
      setInlinePrompt(null);
      await commitAndMaybeOpenDiagram(
        `重命名包 ${pkg.name} -> ${trimmed}`,
        [
          {
            op: "upsert_package",
            id: pkg.id,
            name: trimmed,
            parent_id: pkg.parent_id ?? null,
          },
        ],
        false
      );
      return;
    }

    if (inlinePrompt.mode === "create-diagram") {
      const kind = promptDiagramKind;
      if (inlinePrompt.ownerPackageId) {
        setCollapsedPkgs((prev) => ({
          ...prev,
          [inlinePrompt.ownerPackageId!]: false,
        }));
      }
      const { ops } = buildCreateDiagramOps({
        kind,
        name: trimmed,
        level: promptLevel,
        ownerPackageId: inlinePrompt.ownerPackageId,
        ownerElementId: inlinePrompt.ownerElementId,
        parentDiagramId: inlinePrompt.parentDiagramId,
      });
      setInlinePrompt(null);
      await commitAndMaybeOpenDiagram(`新建图表 ${trimmed}`, ops, true);
      return;
    }

    if (inlinePrompt.mode === "rename-diagram") {
      const { diagram } = inlinePrompt;
      setInlinePrompt(null);
      await commitAndMaybeOpenDiagram(
        `重命名图表 ${diagram.name} -> ${trimmed}`,
        [{ op: "update_diagram", id: diagram.id, name: trimmed }],
        false
      );
      return;
    }

    if (inlinePrompt.mode === "create-element") {
      const { semanticKind, packageId } = inlinePrompt;
      if (packageId) {
        setCollapsedPkgs((prev) => ({ ...prev, [packageId]: false }));
      }
      const seq = project.next_seq;
      const op: BatchOp = {
        op: "upsert_element",
        ref_id: "$el_tree_new",
        kind: semanticKind,
        name: trimmed,
        logical_name:
          semanticKind === "table"
            ? "新建实体"
            : semanticKind === "er_entity" ||
                semanticKind === "er_attribute" ||
                semanticKind === "er_relationship"
              ? trimmed
              : null,
        package_id: packageId,
        code:
          semanticKind === "process"
            ? `P${seq}`
            : semanticKind === "data_store"
              ? `D${seq}`
              : null,
        stereotypes: [],
        description: "目录树新建模型元素",
        columns:
          semanticKind === "table"
            ? [
                {
                  name: "id",
                  logical_name: "主键",
                  data_type: "BIGINT",
                  pk: true,
                  fk: false,
                  not_null: true,
                  unique: true,
                  default_value: null,
                },
              ]
            : [],
      };
      setInlinePrompt(null);
      await commitAndMaybeOpenDiagram(`新建模型元素 ${trimmed}`, [op], false);
      return;
    }

    if (inlinePrompt.mode === "rename-element") {
      const { element } = inlinePrompt;
      setInlinePrompt(null);
      await commitAndMaybeOpenDiagram(
        `重命名元素 ${element.name} -> ${trimmed}`,
        [buildUpsertElementOp(element, { name: trimmed })],
        false
      );
    }
  };

  const handleConfirmDelete = async () => {
    if (!inlineConfirm) return;
    const target = inlineConfirm;
    setInlineConfirm(null);

    if (target.kind === "delete-package") {
      await commitAndMaybeOpenDiagram(
        `删除包 ${target.pkg.name}`,
        [{ op: "delete_package", id: target.pkg.id }],
        false
      );
      return;
    }
    if (target.kind === "delete-element") {
      await commitAndMaybeOpenDiagram(
        `删除元素 ${target.element.name}`,
        [buildDeleteElementOp(target.element.id)],
        false
      );
      return;
    }
    if (target.kind === "delete-diagram") {
      await commitAndMaybeOpenDiagram(
        `删除图表 ${target.diagram.name}`,
        [{ op: "delete_diagram", id: target.diagram.id }],
        false
      );
    }
  };

  // 渲染 00_需求工程 分类子目录
  const renderReqCategoryFolder = (
    pkgKey: string,
    title: string,
    list: RequirementSpec[]
  ) => {
    const collapsed = collapsedPkgs[pkgKey] ?? true;
    return (
      <div className="pkg-node" key={pkgKey} style={{ marginBottom: 1 }}>
        <div className="tree-subpkg-row" onClick={() => togglePkg(pkgKey)}>
          <span className="tree-subpkg-left">
            <Icon name={collapsed ? "chevronRight" : "chevronDown"} size={11} />
            <Icon name="folder" size={12} />
            <span className="tree-item-name">{title}</span>
          </span>
          <span className="ref-badge">{list.length}</span>
        </div>
        {!collapsed && (
          <div className="tree-children">
            {list.length === 0 ? (
              <div
                style={{
                  fontSize: 10.5,
                  color: "var(--text-muted)",
                  padding: "2px 6px",
                }}
              >
                暂无条目
              </div>
            ) : (
              list.map((req) => {
                const row = rowMap.get(req.id);
                const dotCls =
                  req.status !== "confirmed"
                    ? "warn"
                    : row?.conclusion === "full_loop"
                      ? "ok"
                      : row?.conclusion === "uncovered"
                        ? "danger"
                        : "warn";
                const isActive = selectedReqId === req.id;
                return (
                  <div
                    key={req.id}
                    className={`tree-item${isActive ? " active" : ""}`}
                    draggable
                    onDragStart={(ev) => {
                      ev.dataTransfer.setData(
                        "application/astahrust-req",
                        req.id
                      );
                      ev.dataTransfer.effectAllowed = "link";
                    }}
                    onClick={() => onSelectRequirement(req.id)}
                    title={`${req.code} ${req.title}（可拖拽至画布节点建立绑定）`}
                  >
                    <span className="tree-item-left">
                      <span className={`req-status-dot ${dotCls}`} />
                      <span className="tree-item-name">
                        {req.code} {req.title}
                      </span>
                    </span>
                    {req.status !== "confirmed" && (
                      <span style={{ fontSize: 10.5 }} title="待拍板确认">
                        ❓
                      </span>
                    )}
                  </div>
                );
              })
            )}
          </div>
        )}
      </div>
    );
  };

  // 渲染单个图表树节点（支持同包内 L0 -> L1 -> L2 嵌套子图展开）
  const renderDiagramTreeItem = (
    diag: DiagramDocument,
    indentPx = 0,
    pkgDiagramMap?: Map<string, DiagramDocument[]>
  ): ReactNode => {
    const meta = getDiagramKindMeta(diag.kind);
    const diagLabel = formatInlineBilingualName(
      diag.name,
      diag.logical_name,
      namingMode
    );
    const subDiags = pkgDiagramMap?.get(diag.id) ?? [];
    const subKey = `__diag_children__:${diag.id}`;
    const subCollapsed = collapsedPkgs[subKey] ?? true;
    return (
      <div key={diag.id}>
        <div
          className={`tree-item${activeTabId === diag.id ? " active" : ""}`}
          style={indentPx > 0 ? { paddingLeft: indentPx } : undefined}
          onClick={() => onActivateDiagram(diag.id)}
          onContextMenu={(ev) =>
            openContextMenuAt(ev, { kind: "diagram", diagram: diag })
          }
          title={`${diagLabel}（${meta.label} · ${diag.level}，右键可新建下钻子图或管理）`}
        >
          <span className="tree-item-left">
            {subDiags.length > 0 && (
              <button
                type="button"
                className="icon-btn"
                style={{ width: 14, height: 14, padding: 0, flexShrink: 0 }}
                onClick={(ev) => {
                  ev.stopPropagation();
                  togglePkg(subKey);
                }}
                title={`展开/收起 ${subDiags.length} 张下钻子图`}
              >
                <Icon
                  name={subCollapsed ? "chevronRight" : "chevronDown"}
                  size={10}
                />
              </button>
            )}
            <Icon name="diagram" size={12} />
            <span className="tree-item-name">{diagLabel}</span>
          </span>
          <span style={{ display: "inline-flex", alignItems: "center", gap: 3 }}>
            {subDiags.length > 0 && (
              <span className="ref-badge sub" title="包含下钻子图">
                +{subDiags.length}
              </span>
            )}
            <span className="ref-badge">{meta.short}</span>
          </span>
        </div>
        {subDiags.length > 0 && !subCollapsed && (
          <div>
            {subDiags.map((cd) =>
              renderDiagramTreeItem(cd, indentPx + 14, pkgDiagramMap)
            )}
          </div>
        )}
      </div>
    );
  };

  // 递归渲染多级 PackageNode（子包 + 分层包直属图表 + 折叠模型元素目录）
  const renderPackageTree = (parentId: string | null): ReactNode => {
    const pkgs: PackageNode[] = project.packages.filter(
      (pk) => (pk.parent_id ?? null) === parentId
    );
    return pkgs.map((pkg) => {
      const isRevPkg =
        pkg.layer === "reversed" || isReversedPackage(project, pkg);
      const collapsed = collapsedPkgs[pkg.id] ?? isRevPkg;
      const pkgDiagrams = allDiagrams.filter(
        (d) => d.owner_package_id === pkg.id
      );
      const pkgDiagIdSet = new Set(pkgDiagrams.map((d) => d.id));
      const pkgDiagChildMap = new Map<string, DiagramDocument[]>();
      const rootPkgDiagrams: DiagramDocument[] = [];
      for (const d of pkgDiagrams) {
        if (d.parent_diagram_id && pkgDiagIdSet.has(d.parent_diagram_id)) {
          const list = pkgDiagChildMap.get(d.parent_diagram_id) ?? [];
          list.push(d);
          pkgDiagChildMap.set(d.parent_diagram_id, list);
        } else {
          rootPkgDiagrams.push(d);
        }
      }
      const isGapPkg = pkg.name === "80_gap_views" || isGapViewPackage(project, pkg);
      const elems = isGapPkg
        ? []
        : allElements.filter(
            (el) => el.package_id === pkg.id && !isTreeHiddenPseudoElement(el)
          );
      const elemFolderKey = `__pkg_elems__:${pkg.id}`;
      const elemsCollapsed = collapsedPkgs[elemFolderKey] ?? true;
      const pkgDisplay = formatInlineBilingualName(
        pkg.name,
        pkg.logical_name,
        namingMode
      );
      return (
        <div className="pkg-node" key={pkg.id}>
          <div
            className="pkg-row"
            onClick={() => {
              togglePkg(pkg.id, isRevPkg);
              onSelectPackage?.(pkg.id);
            }}
            onContextMenu={(ev) =>
              openContextMenuAt(ev, { kind: "package", pkg })
            }
            title={`${pkgDisplay}（右键可建子包、各类图表或模型元素）`}
          >
            <Icon name={collapsed ? "chevronRight" : "chevronDown"} size={12} />
            <Icon name="folder" size={13} />
            <span className="tree-item-name" style={{ flex: 1 }}>
              {pkgDisplay}
            </span>
            {pkg.layer === "reversed" && (
              <span className="asis-pill" title="代码现状逆向空间 (As-Is)">
                As-Is
              </span>
            )}
            {(pkgDiagrams.length > 0 || elems.length > 0) && (
              <span className="ref-badge">
                {pkgDiagrams.length}图
              </span>
            )}
          </div>
          {!collapsed && (
            <div className="tree-children">
              {renderPackageTree(pkg.id)}
              {rootPkgDiagrams.map((diag) =>
                renderDiagramTreeItem(diag, 0, pkgDiagChildMap)
              )}
              {elems.length > 0 && (
                <div className="pkg-node" style={{ marginTop: 1 }}>
                  <div
                    className="tree-subpkg-row"
                    onClick={() => togglePkg(elemFolderKey)}
                    title="展开/收起包内语义模型元素（可拖拽投射至画布）"
                  >
                    <span className="tree-subpkg-left">
                      <Icon
                        name={elemsCollapsed ? "chevronRight" : "chevronDown"}
                        size={11}
                      />
                      <Icon name="class" size={11} />
                      <span className="tree-item-name">模型元素</span>
                    </span>
                    <span className="ref-badge">{elems.length}</span>
                  </div>
                  {!elemsCollapsed && (
                    <div className="tree-children">
                      {elems.map((el) => {
                        const refs = elemDiagIndex[el.id] ?? [];
                        const childDiags = getChildDiagramsOfElement(project, el.id);
                        const isActive = selectedElementId === el.id;
                        const erKindLabel = getErSemanticKindLabel(
                          el,
                          refs,
                          project.diagrams
                        );
                        const elDisplay = formatInlineBilingualName(
                          el.name,
                          el.logical_name,
                          namingMode
                        );
                        return (
                          <div
                            key={el.id}
                            className={`tree-item${isActive ? " active" : ""}`}
                            draggable
                            onDragStart={(ev) => {
                              ev.dataTransfer.setData(
                                "application/x-astahrust-element-id",
                                el.id
                              );
                              ev.dataTransfer.effectAllowed = "copy";
                            }}
                            onClick={() => onSelectElement(el.id, refs[0])}
                            onContextMenu={(ev) =>
                              openContextMenuAt(ev, { kind: "element", element: el })
                            }
                            title={
                              refs.length > 0
                                ? `${erKindLabel ? `[${erKindLabel}] ` : ""}点击定位至图表（共 ${refs.length} 处投影，可拖入当前画布）`
                                : `${erKindLabel ? `[${erKindLabel}] ` : ""}尚未投影到画布 (×0)，可拖入画布或右键投射`
                            }
                          >
                            <span className="tree-item-left">
                              <Icon
                                name={iconNameForSemanticKind(el.kind)}
                                size={12}
                              />
                              <span className="tree-item-name">
                                {el.code ? `${el.code} ` : ""}
                                {elDisplay}
                              </span>
                            </span>
                            <span
                              style={{
                                display: "inline-flex",
                                alignItems: "center",
                                gap: 3,
                              }}
                            >
                              {erKindLabel && (
                                <span
                                  className="ref-badge"
                                  title={`模型类型：${erKindLabel}`}
                                >
                                  {erKindLabel}
                                </span>
                              )}
                              {childDiags.length > 0 && (
                                <span
                                  className="ref-badge sub"
                                  title="下挂子图数量"
                                >
                                  ⊞{childDiags.length}
                                </span>
                              )}
                              <span
                                className={`ref-badge${refs.length === 0 ? " zero" : ""}`}
                                title="跨图投影计数"
                              >
                                ×{refs.length}
                              </span>
                            </span>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              )}
            </div>
          )}
        </div>
      );
    });
  };

  // 递归渲染 L0 -> L1 -> L2 图层级树（支持父级独立折叠与防标题挤压）
  const renderDiagramHierarchy = (
    parentDiagId: string | null,
    depth: number,
    scopedDiagrams: DiagramDocument[] = allDiagrams,
    visited: Set<string> = new Set()
  ): ReactNode => {
    const scopedIdSet = new Set(scopedDiagrams.map((d) => d.id));
    const children = scopedDiagrams.filter((d) =>
      parentDiagId === null
        ? !d.parent_diagram_id || !scopedIdSet.has(d.parent_diagram_id)
        : d.parent_diagram_id === parentDiagId
    );
    return children.map((d) => {
      if (visited.has(d.id)) return null;
      const nextVisited = new Set(visited);
      nextVisited.add(d.id);

      const meta = getDiagramKindMeta(d.kind);
      const ownerEl =
        d.owner_element_id && project.elements[d.owner_element_id]
          ? project.elements[d.owner_element_id]
          : null;
      const ownerName = ownerEl
        ? resolveDisplayName(ownerEl.name, ownerEl.logical_name, namingMode)
        : "";
      const diagDisplay = formatInlineBilingualName(
        d.name,
        d.logical_name,
        namingMode
      );
      const subDiags = scopedDiagrams.filter(
        (child) => child.parent_diagram_id === d.id && !nextVisited.has(child.id)
      );
      const defaultNodeCollapsed = subDiags.length > 3;
      const hierKey = "__hier_node__:" + d.id;
      const nodeCollapsed = collapsedPkgs[hierKey] ?? defaultNodeCollapsed;
      const rowTitle = ownerName
        ? `${diagDisplay}（所属：${ownerName} · ${meta.label}）`
        : `${diagDisplay}（${meta.label}）`;

      return (
        <div key={d.id}>
          <div
            className={`tree-item${activeTabId === d.id ? " active" : ""}`}
            style={{ paddingLeft: 6 + depth * 12 }}
            onClick={() => onActivateDiagram(d.id)}
            onContextMenu={(ev) =>
              openContextMenuAt(ev, { kind: "diagram", diagram: d })
            }
            title={rowTitle}
          >
            <span className="tree-item-left" style={{ flex: 1 }}>
              {subDiags.length > 0 ? (
                <button
                  type="button"
                  className="icon-btn"
                  style={{ width: 14, height: 14, padding: 0, flexShrink: 0 }}
                  onClick={(ev) => {
                    ev.stopPropagation();
                    togglePkg(hierKey, defaultNodeCollapsed);
                  }}
                  title={nodeCollapsed ? "展开子图" : "收起子图"}
                >
                  <Icon
                    name={nodeCollapsed ? "chevronRight" : "chevronDown"}
                    size={10}
                  />
                </button>
              ) : (
                <span
                  style={{
                    width: 14,
                    height: 14,
                    flexShrink: 0,
                    display: "inline-flex",
                    alignItems: "center",
                    justifyContent: "center",
                    color: "var(--text-muted)",
                    fontSize: 10,
                  }}
                >
                  {depth > 0 ? "└" : null}
                </span>
              )}
              <Icon name="diagram" size={12} />
              <span className="tree-item-name">{diagDisplay}</span>
            </span>
            <span
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 3,
                flexShrink: 0,
              }}
            >
              {subDiags.length > 0 && (
                <span className="ref-badge sub">+{subDiags.length}</span>
              )}
              <span className="ref-badge">{meta.short}</span>
            </span>
          </div>
          {subDiags.length > 0 &&
            !nodeCollapsed &&
            renderDiagramHierarchy(d.id, depth + 1, scopedDiagrams, nextVisited)}
        </div>
      );
    });
  };

  // 渲染分类的 15 种图表子菜单列表
  const renderDiagramSubmenu = (opts: {
    ownerPackageId: string | null;
    ownerElementId: string | null;
    parentDiagramId: string | null;
    titlePrefix: string;
  }) => {
    if (!ctxMenu) return null;
    const openLeft = ctxMenu.x + 224 + 246 > window.innerWidth;
    return (
      <div
        style={{
          position: "absolute",
          top: 0,
          ...(openLeft ? { right: "100%", marginRight: 4 } : { left: "100%", marginLeft: 4 }),
          width: 242,
          maxHeight: "min(440px, 75vh)",
          overflowY: "auto",
          padding: 5,
          background: "var(--popover-bg)",
          border: "1px solid var(--border-default)",
          borderRadius: 6,
          boxShadow: "var(--popover-shadow)",
          zIndex: 135,
        }}
        onMouseDown={(ev) => ev.stopPropagation()}
        onClick={(ev) => ev.stopPropagation()}
      >
        {DIAGRAM_CATEGORIES.map((cat, cIdx) => {
          const items = ALL_DIAGRAM_KINDS.filter(
            (k) => k.category === cat.category
          );
          if (items.length === 0) return null;
          return (
            <div key={cat.category}>
              {cIdx > 0 && <div className="menu-sep" />}
              <div
                style={{
                  fontSize: 10,
                  fontWeight: 600,
                  color: "var(--text-muted)",
                  padding: "3px 6px 2px",
                }}
              >
                {cat.label}
              </div>
              {items.map((item) => (
                <button
                  key={item.kind}
                  type="button"
                  className="qe-btn"
                  style={{
                    width: "100%",
                    textAlign: "left",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 6,
                    marginBottom: 2,
                    borderColor: "transparent",
                    background: "transparent",
                  }}
                  title={item.description}
                  onClick={() =>
                    openCreateDiagramPrompt({
                      kind: item.kind,
                      ownerPackageId: opts.ownerPackageId,
                      ownerElementId: opts.ownerElementId,
                      parentDiagramId: opts.parentDiagramId,
                      titlePrefix: `${opts.titlePrefix} · ${item.label}`,
                    })
                  }
                >
                  <span>{item.label}</span>
                  <span className="kbd-hint">{item.shortBadge}</span>
                </button>
              ))}
            </div>
          );
        })}
      </div>
    );
  };

  // 渲染包内快速创建模型元素子菜单
  const renderElementSubmenu = (packageId: string | null) => {
    if (!ctxMenu) return null;
    const openLeft = ctxMenu.x + 224 + 216 > window.innerWidth;
    return (
      <div
        style={{
          position: "absolute",
          top: 0,
          ...(openLeft ? { right: "100%", marginRight: 4 } : { left: "100%", marginLeft: 4 }),
          width: 212,
          maxHeight: "min(380px, 70vh)",
          overflowY: "auto",
          padding: 5,
          background: "var(--popover-bg)",
          border: "1px solid var(--border-default)",
          borderRadius: 6,
          boxShadow: "var(--popover-shadow)",
          zIndex: 135,
        }}
        onMouseDown={(ev) => ev.stopPropagation()}
        onClick={(ev) => ev.stopPropagation()}
      >
        {QUICK_ELEMENT_TEMPLATES.map((tpl) => (
          <button
            key={tpl.kind}
            type="button"
            className="qe-btn"
            style={{
              width: "100%",
              textAlign: "left",
              display: "flex",
              alignItems: "center",
              gap: 6,
              marginBottom: 2,
              borderColor: "transparent",
              background: "transparent",
            }}
            onClick={() => openCreateElementPrompt(tpl.kind, packageId)}
          >
            <Icon name={tpl.icon} size={12} />
            <span>{tpl.label}</span>
          </button>
        ))}
      </div>
    );
  };

  const renderContextMenu = () => {
    if (!ctxMenu) return null;
    const menuBtnStyle: React.CSSProperties = {
      width: "100%",
      textAlign: "left",
      display: "flex",
      alignItems: "center",
      justifyContent: "space-between",
      gap: 6,
      marginBottom: 2,
      borderColor: "transparent",
      background: "transparent",
    };

    return (
      <div
        style={{
          position: "fixed",
          left: ctxMenu.x,
          top: ctxMenu.y,
          width: 224,
          padding: 4,
          background: "var(--popover-bg)",
          border: "1px solid var(--border-default)",
          borderRadius: 6,
          boxShadow: "var(--popover-shadow)",
          zIndex: 130,
        }}
        onMouseDown={(ev) => ev.stopPropagation()}
        onClick={(ev) => ev.stopPropagation()}
      >
        {ctxMenu.kind === "root" && (
          <>
            <button
              type="button"
              className="qe-btn"
              style={menuBtnStyle}
              onClick={() => openCreatePackagePrompt(null)}
            >
              <span>新建顶层包</span>
              <span className="kbd-hint">+包</span>
            </button>
            <div style={{ position: "relative" }}>
              <button
                type="button"
                className="qe-btn"
                style={menuBtnStyle}
                onMouseEnter={() => setOpenSubmenu("create-diagram")}
                onClick={() =>
                  setOpenSubmenu((prev) =>
                    prev === "create-diagram" ? null : "create-diagram"
                  )
                }
              >
                <span>新建图表（全图种）</span>
                <span>▸</span>
              </button>
              {openSubmenu === "create-diagram" &&
                renderDiagramSubmenu({
                  ownerPackageId: null,
                  ownerElementId: null,
                  parentDiagramId: null,
                  titlePrefix: "新建顶层图表",
                })}
            </div>
          </>
        )}

        {ctxMenu.kind === "package" && (
          <>
            <button
              type="button"
              className="qe-btn"
              style={menuBtnStyle}
              onClick={() => openCreatePackagePrompt(ctxMenu.pkg.id)}
            >
              <span>新建子包</span>
            </button>
            <button
              type="button"
              className="qe-btn"
              style={menuBtnStyle}
              onClick={() =>
                openCreatePackagePrompt(ctxMenu.pkg.parent_id ?? null)
              }
            >
              <span>新建同级包</span>
            </button>
            <div className="menu-sep" />
            <div style={{ position: "relative" }}>
              <button
                type="button"
                className="qe-btn"
                style={menuBtnStyle}
                onMouseEnter={() => setOpenSubmenu("create-diagram")}
                onClick={() =>
                  setOpenSubmenu((prev) =>
                    prev === "create-diagram" ? null : "create-diagram"
                  )
                }
              >
                <span>在此包下新建图表</span>
                <span>▸</span>
              </button>
              {openSubmenu === "create-diagram" &&
                renderDiagramSubmenu({
                  ownerPackageId: ctxMenu.pkg.id,
                  ownerElementId: null,
                  parentDiagramId: null,
                  titlePrefix: `${ctxMenu.pkg.name}`,
                })}
            </div>
            <div style={{ position: "relative" }}>
              <button
                type="button"
                className="qe-btn"
                style={menuBtnStyle}
                onMouseEnter={() => setOpenSubmenu("create-element")}
                onClick={() =>
                  setOpenSubmenu((prev) =>
                    prev === "create-element" ? null : "create-element"
                  )
                }
              >
                <span>在此包下新建模型元素</span>
                <span>▸</span>
              </button>
              {openSubmenu === "create-element" &&
                renderElementSubmenu(ctxMenu.pkg.id)}
            </div>
            <div className="menu-sep" />
            <button
              type="button"
              className="qe-btn"
              style={menuBtnStyle}
              onClick={() => {
                const pkg = ctxMenu.pkg;
                setCtxMenu(null);
                setPromptInput(pkg.name);
                setInlinePrompt({
                  mode: "rename-package",
                  title: "重命名包",
                  defaultValue: pkg.name,
                  pkg,
                });
              }}
            >
              <span>重命名包</span>
            </button>
            <button
              type="button"
              className="qe-btn"
              style={{ ...menuBtnStyle, color: "var(--status-danger)" }}
              onClick={() => {
                const pkg = ctxMenu.pkg;
                setCtxMenu(null);
                const subPkgCount = project.packages.filter(
                  (p) => p.parent_id === pkg.id
                ).length;
                const elCount = allElements.filter(
                  (e) => e.package_id === pkg.id
                ).length;
                const diagCount = allDiagrams.filter(
                  (d) => d.owner_package_id === pkg.id
                ).length;
                const hasRefs = subPkgCount + elCount + diagCount > 0;
                setInlineConfirm({
                  kind: "delete-package",
                  title: `删除包「${pkg.name}」`,
                  message: hasRefs
                    ? `当前包下包含 ${subPkgCount} 个子包、${elCount} 个模型元素、${diagCount} 张图表。删除后将同步移除或解除关联，确认删除吗？`
                    : `确认删除空包「${pkg.name}」吗？`,
                  pkg,
                });
              }}
            >
              <span>删除包</span>
            </button>
          </>
        )}

        {ctxMenu.kind === "element" && (
          <>
            <button
              type="button"
              className="qe-btn"
              style={menuBtnStyle}
              disabled={!activeDiagram || activeDiagram.kind === "matrix"}
              title={
                !activeDiagram || activeDiagram.kind === "matrix"
                  ? "请先打开非矩阵视图画布"
                  : `投射到当前画布「${activeDiagram.name}」`
              }
              onClick={() => {
                const el = ctxMenu.element;
                setCtxMenu(null);
                if (!activeDiagram || activeDiagram.kind === "matrix") return;
                const offset = activeDiagram.nodes.length;
                const ops = buildProjectExistingElementToDiagramOps({
                  diagram: activeDiagram,
                  element: el,
                  x: 140 + (offset % 4) * 56,
                  y: 100 + Math.floor(offset / 4) * 48,
                });
                void commitAndMaybeOpenDiagram(
                  `投射 ${el.name} 至 ${activeDiagram.name}`,
                  ops,
                  false
                ).then(() => onSelectElement(el.id, activeDiagram.id));
              }}
            >
              <span>投射到当前画布</span>
              <span className="kbd-hint">
                {activeDiagram && activeDiagram.kind !== "matrix"
                  ? "投射"
                  : "不可用"}
              </span>
            </button>
            <div style={{ position: "relative" }}>
              <button
                type="button"
                className="qe-btn"
                style={menuBtnStyle}
                onMouseEnter={() => setOpenSubmenu("create-diagram")}
                onClick={() =>
                  setOpenSubmenu((prev) =>
                    prev === "create-diagram" ? null : "create-diagram"
                  )
                }
              >
                <span>新建下钻子图</span>
                <span>▸</span>
              </button>
              {openSubmenu === "create-diagram" &&
                renderDiagramSubmenu({
                  ownerPackageId: ctxMenu.element.package_id ?? null,
                  ownerElementId: ctxMenu.element.id,
                  parentDiagramId: activeDiagram?.id ?? null,
                  titlePrefix: `${ctxMenu.element.name} 下钻子图`,
                })}
            </div>
            <div className="menu-sep" />
            <button
              type="button"
              className="qe-btn"
              style={menuBtnStyle}
              onClick={() => {
                const el = ctxMenu.element;
                setCtxMenu(null);
                setPromptInput(el.name);
                setInlinePrompt({
                  mode: "rename-element",
                  title: "重命名模型元素",
                  defaultValue: el.name,
                  element: el,
                });
              }}
            >
              <span>重命名元素</span>
            </button>
            <button
              type="button"
              className="qe-btn"
              style={{ ...menuBtnStyle, color: "var(--status-danger)" }}
              onClick={() => {
                const el = ctxMenu.element;
                setCtxMenu(null);
                const refCount = (elemDiagIndex[el.id] ?? []).length;
                setInlineConfirm({
                  kind: "delete-element",
                  title: `删除模型元素「${el.name}」`,
                  message:
                    refCount > 0
                      ? `该元素当前已在 ${refCount} 张画布中投影，删除后将从模型库及所有画布同步移除。确认继续？`
                      : `确认从模型库中删除元素「${el.name}」吗？`,
                  element: el,
                });
              }}
            >
              <span>删除元素</span>
            </button>
          </>
        )}

        {ctxMenu.kind === "diagram" && (
          <>
            <button
              type="button"
              className="qe-btn"
              style={menuBtnStyle}
              onClick={() => {
                const diag = ctxMenu.diagram;
                setCtxMenu(null);
                onActivateDiagram(diag.id);
              }}
            >
              <span>打开图表</span>
            </button>
            <div style={{ position: "relative" }}>
              <button
                type="button"
                className="qe-btn"
                style={menuBtnStyle}
                onMouseEnter={() => setOpenSubmenu("create-diagram")}
                onClick={() =>
                  setOpenSubmenu((prev) =>
                    prev === "create-diagram" ? null : "create-diagram"
                  )
                }
              >
                <span>新建下钻子图</span>
                <span>▸</span>
              </button>
              {openSubmenu === "create-diagram" &&
                renderDiagramSubmenu({
                  ownerPackageId: ctxMenu.diagram.owner_package_id ?? null,
                  ownerElementId: ctxMenu.diagram.owner_element_id ?? null,
                  parentDiagramId: ctxMenu.diagram.id,
                  titlePrefix: `${ctxMenu.diagram.name} 子图`,
                })}
            </div>
            <div className="menu-sep" />
            <button
              type="button"
              className="qe-btn"
              style={menuBtnStyle}
              onClick={() => {
                const diag = ctxMenu.diagram;
                setCtxMenu(null);
                setPromptInput(diag.name);
                setInlinePrompt({
                  mode: "rename-diagram",
                  title: "重命名图表",
                  defaultValue: diag.name,
                  diagram: diag,
                });
              }}
            >
              <span>重命名图表</span>
            </button>
            <button
              type="button"
              className="qe-btn"
              style={{ ...menuBtnStyle, color: "var(--status-danger)" }}
              onClick={() => {
                const diag = ctxMenu.diagram;
                setCtxMenu(null);
                setInlineConfirm({
                  kind: "delete-diagram",
                  title: `删除图表「${diag.name}」`,
                  message: `该图表包含 ${diag.nodes.length} 个图元和 ${diag.edges.length} 条连线（语义模型库元素会保留）。确认删除该图表？`,
                  diagram: diag,
                });
              }}
            >
              <span>删除图表</span>
            </button>
          </>
        )}
      </div>
    );
  };

  const clauseCount = Object.values(project.source_documents).reduce(
    (sum, doc) => sum + doc.clauses.length,
    0
  );
  const frList = allReqs.filter((r) => r.category === "functional");
  const brList = allReqs.filter((r) => r.category === "business_rule");
  const nfrList = allReqs.filter((r) => r.category === "non_functional");
  const glossaryCount = Object.keys(project.glossary).length;
  const metrics = traceability.metrics;
  const openCount =
    metrics.assumption_requirements + metrics.question_requirements;
  const confirmPct = Math.round(metrics.requirement_confirmation_rate * 100);
  const deepPct = Math.round(metrics.deep_coverage_rate * 100);

  const toolboxGroups = activeDiagram
    ? getToolboxGroups(activeDiagram.kind)
    : null;

  const { nodeTools, edgeTools } = useMemo(() => {
    if (!toolboxGroups) {
      return { nodeTools: [] as ToolboxItem[], edgeTools: [] as ToolboxItem[] };
    }
    const merged: ToolboxItem[] = [];
    const seen = new Set<string>();
    for (const item of [...toolboxGroups.common, ...toolboxGroups.advanced]) {
      if (seen.has(item.id)) continue;
      seen.add(item.id);
      merged.push(item);
    }
    return {
      nodeTools: merged.filter((item) => item.action === "place"),
      edgeTools: merged.filter((item) => item.action === "edge"),
    };
  }, [toolboxGroups]);

  const renderToolButton = (item: ToolboxItem) => (
    <button
      key={item.id}
      className={`tool-item${activeTool?.id === item.id ? " active" : ""}`}
      onClick={() => onSelectTool(activeTool?.id === item.id ? null : item)}
      title={item.label}
    >
      <Icon name={item.icon} size={13} />
      <span>{item.short}</span>
    </button>
  );

  return (
    <aside ref={sidebarRef} className={`left-sidebar${hidden ? " hidden" : ""}`}>
      {/* 上区：模型导航器 */}
      <div className={`dock-section nav-section${navCollapsed ? " collapsed" : ""}`}>
        <div
          className="dock-section-header"
          onClick={() => setNavCollapsed((v) => !v)}
          title="点击折叠/展开项目目录与层级"
        >
          <span className="dock-section-title">
            <Icon name="diagram" size={13} />
            <span>项目目录与层级</span>
          </span>
          <Icon
            name={navCollapsed ? "chevronRight" : "chevronDown"}
            size={13}
          />
        </div>

        <div className="dock-section-body">
          <div className="seg-tabs">
            <button
              className={`seg-tab${navTab === "tree" ? " active" : ""}`}
              onClick={() => setNavTab("tree")}
            >
              模型树
            </button>
            <button
              className={`seg-tab${navTab === "hierarchy" ? " active" : ""}`}
              onClick={() => setNavTab("hierarchy")}
            >
              图层级
            </button>
            <button
              className={`seg-tab${navTab === "trace" ? " active" : ""}`}
              onClick={() => setNavTab("trace")}
            >
              追溯
            </button>
          </div>

          <div
            className="dock-scroll"
            onContextMenu={(ev) => {
              if (navTab === "tree") {
                openContextMenuAt(ev, { kind: "root" });
              }
            }}
          >
            {navTab === "tree" && (
              <>
                <div
                  className="tree-group-label"
                  onContextMenu={(ev) => openContextMenuAt(ev, { kind: "root" })}
                >
                  <span
                    style={{
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {formatInlineBilingualName(
                      project.name,
                      project.logical_name,
                      namingMode
                    )}
                  </span>
                  <span
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 4,
                      flexShrink: 0,
                    }}
                  >
                    <button
                      type="button"
                      className="mini-add-btn"
                      title="新建模型包"
                      onClick={() => openCreatePackagePrompt(null)}
                    >
                      + 新建包
                    </button>
                    <button
                      type="button"
                      className="mini-add-btn"
                      title="新建建模图表"
                      onClick={() =>
                        openCreateDiagramPrompt({
                          kind: "class",
                          ownerPackageId: null,
                          ownerElementId: null,
                          parentDiagramId: null,
                          titlePrefix: "新建建模图表",
                        })
                      }
                    >
                      + 新建图
                    </button>
                  </span>
                </div>

                {/* 00_需求工程 6 项分层树 */}
                <div className="pkg-node">
                  <div
                    className="pkg-row"
                    onClick={() => togglePkg("__pkg_req__")}
                  >
                    <Icon
                      name={
                        collapsedPkgs.__pkg_req__
                          ? "chevronRight"
                          : "chevronDown"
                      }
                      size={12}
                    />
                    <Icon name="folder" size={13} />
                    <span style={{ color: "var(--accent-text)", fontWeight: 600 }}>
                      00_需求工程
                    </span>
                  </div>
                  {!collapsedPkgs.__pkg_req__ && (
                    <div className="tree-children">
                      <div
                        className={`tree-item${isReqTab && reqSubTab === "split" && !glossaryOpen ? " active" : ""}`}
                        onClick={() => onSelectReqView("split", false)}
                      >
                        <span className="tree-item-left">
                          <span className="tree-item-name">
                            📄 原始需求文档 ({clauseCount}条)
                          </span>
                        </span>
                        {openCount > 0 && (
                          <span className="ref-badge warn-pill">
                            {openCount} ❓
                          </span>
                        )}
                      </div>

                      <div
                        className={`tree-item${isReqTab && reqSubTab === "matrix" ? " active" : ""}`}
                        onClick={() => onSelectReqView("matrix", false)}
                      >
                        <span className="tree-item-left">
                          <span className="tree-item-name">
                            📊 设计覆盖核对 ({metrics.full_loop_requirements}/
                            {metrics.total_requirements})
                          </span>
                        </span>
                        <span
                          className={`ref-badge${deepPct < 60 ? " zero" : " sub"}`}
                        >
                          {deepPct}%
                        </span>
                      </div>

                      {renderReqCategoryFolder(
                        "__pkg_req_fr__",
                        `功能性需求 FR (${frList.length})`,
                        frList
                      )}
                      {renderReqCategoryFolder(
                        "__pkg_req_br__",
                        `业务与状态规则 BR (${brList.length})`,
                        brList
                      )}
                      {renderReqCategoryFolder(
                        "__pkg_req_nfr__",
                        `性能与质量要求 NFR (${nfrList.length})`,
                        nfrList
                      )}

                      <div
                        className={`tree-item${isReqTab && glossaryOpen ? " active" : ""}`}
                        onClick={() => onSelectReqView("split", true)}
                      >
                        <span className="tree-item-left">
                          <span className="tree-item-name">
                            🔤 候选领域对象词典 ({glossaryCount})
                          </span>
                        </span>
                      </div>
                    </div>
                  )}
                </div>

                {/* 多级 PackageNode 树（含子包、直属图表与可拖拽元素） */}
                {renderPackageTree(null)}

                {/* 顶层未归属包图表（确保既有图表清晰可见） */}
                {unownedDiagrams.length > 0 && (
                  <div className="pkg-node" style={{ marginTop: 4 }}>
                    <div
                      className="pkg-row"
                      onClick={() => togglePkg("__pkg_root_diags__")}
                    >
                      <Icon
                        name={
                          collapsedPkgs.__pkg_root_diags__
                            ? "chevronRight"
                            : "chevronDown"
                        }
                        size={12}
                      />
                      <Icon name="diagram" size={12} />
                      <span className="tree-item-name">顶层建模图表</span>
                      <span className="ref-badge">{unownedDiagrams.length}</span>
                    </div>
                    {!collapsedPkgs.__pkg_root_diags__ && (
                      <div className="tree-children">
                        {unownedDiagrams.map((d) => renderDiagramTreeItem(d))}
                      </div>
                    )}
                  </div>
                )}

                {/* 无包归属游离元素 */}
                {(() => {
                  const unownedElements = allElements.filter(
                    (el) => !el.package_id && !isTreeHiddenPseudoElement(el)
                  );
                  if (unownedElements.length === 0) return null;
                  return (
                    <div className="pkg-node" style={{ marginTop: 4 }}>
                      <div className="tree-group-label">
                        <span>未归类模型元素</span>
                      </div>
                      {unownedElements.map((el) => {
                        const refs = elemDiagIndex[el.id] ?? [];
                        const erKindLabel = getErSemanticKindLabel(
                          el,
                          refs,
                          project.diagrams
                        );
                        return (
                          <div
                            key={el.id}
                            className={`tree-item${selectedElementId === el.id ? " active" : ""}`}
                            draggable
                            onDragStart={(ev) => {
                              ev.dataTransfer.setData(
                                "application/x-astahrust-element-id",
                                el.id
                              );
                              ev.dataTransfer.effectAllowed = "copy";
                            }}
                            onClick={() => onSelectElement(el.id, refs[0])}
                            onContextMenu={(ev) =>
                              openContextMenuAt(ev, {
                                kind: "element",
                                element: el,
                              })
                            }
                          >
                            <span className="tree-item-left">
                              <Icon
                                name={iconNameForSemanticKind(el.kind)}
                                size={12}
                              />
                              <span className="tree-item-name">
                                {formatInlineBilingualName(
                                  el.name,
                                  el.logical_name,
                                  namingMode
                                )}
                              </span>
                            </span>
                            <span
                              style={{
                                display: "inline-flex",
                                alignItems: "center",
                                gap: 3,
                              }}
                            >
                              {erKindLabel && (
                                <span
                                  className="ref-badge"
                                  title={`模型类型：${erKindLabel}`}
                                >
                                  {erKindLabel}
                                </span>
                              )}
                              <span
                                className={`ref-badge${refs.length === 0 ? " zero" : ""}`}
                              >
                                ×{refs.length}
                              </span>
                            </span>
                          </div>
                        );
                      })}
                    </div>
                  );
                })()}
              </>
            )}

            {navTab === "hierarchy" && (() => {
              const gapDiagrams = allDiagrams.filter((d) =>
                isGapViewDiagram(project, d)
              );
              const reversedDiagrams = allDiagrams.filter(
                (d) => !isGapViewDiagram(project, d) && isReversedDiagram(project, d)
              );
              const designDiagrams = allDiagrams.filter(
                (d) => !isGapViewDiagram(project, d) && !isReversedDiagram(project, d)
              );
              const toBeCollapsed = collapsedPkgs.__hier_tobe__ ?? false;
              const diffCollapsed = collapsedPkgs.__hier_diff__ ?? false;
              const asIsCollapsed = collapsedPkgs.__hier_asis__ ?? true;

              const setAllHierarchyNodesCollapsed = (collapsed: boolean) => {
                const parentIds = new Set<string>();
                for (const d of allDiagrams) {
                  if (d.parent_diagram_id && project.diagrams[d.parent_diagram_id]) {
                    parentIds.add(d.parent_diagram_id);
                  }
                }
                setCollapsedPkgs((prev) => {
                  const next = { ...prev };
                  for (const pid of parentIds) {
                    next[`__hier_node__:${pid}`] = collapsed;
                  }
                  return next;
                });
              };

              return (
                <>
                  <div className="tree-group-label">
                    <span>L0 ➔ L1 ➔ L2 图层级树</span>
                    <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                      <button
                        type="button"
                        className="hier-batch-btn"
                        onClick={() => setAllHierarchyNodesCollapsed(false)}
                        title="展开所有含子图的层级节点"
                      >
                        展开
                      </button>
                      <button
                        type="button"
                        className="hier-batch-btn"
                        onClick={() => setAllHierarchyNodesCollapsed(true)}
                        title="收起所有含子图的层级节点"
                      >
                        收起
                      </button>
                      <span>{allDiagrams.length} 图</span>
                    </span>
                  </div>
                  {allDiagrams.length === 0 ? (
                    <div
                      style={{
                        padding: "12px 6px",
                        fontSize: 11,
                        color: "var(--text-muted)",
                        lineHeight: 1.5,
                      }}
                    >
                      当前项目尚无架构图，可在「📄 项目需求」点击「生成建模草图」或右键模型树新建图表。
                    </div>
                  ) : (
                    <>
                      <div className="pkg-node">
                        <div
                          className="pkg-row"
                          onClick={() => togglePkg("__hier_tobe__", false)}
                        >
                          <Icon
                            name={toBeCollapsed ? "chevronRight" : "chevronDown"}
                            size={12}
                          />
                          <Icon name="folder" size={12} />
                          <span className="tree-item-name" style={{ flex: 1 }}>
                            正向设计图表 (To-Be)
                          </span>
                          <span className="ref-badge">{designDiagrams.length}</span>
                        </div>
                        {!toBeCollapsed && (
                          <div className="tree-children">
                            {designDiagrams.length === 0 ? (
                              <div
                                style={{
                                  fontSize: 10.5,
                                  color: "var(--text-muted)",
                                  padding: "3px 6px",
                                }}
                              >
                                暂无正向设计图表
                              </div>
                            ) : (
                              renderDiagramHierarchy(null, 0, designDiagrams)
                            )}
                          </div>
                        )}
                      </div>

                      {gapDiagrams.length > 0 && (
                        <div className="pkg-node" style={{ marginTop: 4 }}>
                          <div
                            className="pkg-row"
                            onClick={() => togglePkg("__hier_diff__", false)}
                          >
                            <Icon
                              name={diffCollapsed ? "chevronRight" : "chevronDown"}
                              size={12}
                            />
                            <Icon name="folder" size={12} />
                            <span className="tree-item-name" style={{ flex: 1 }}>
                              设计与代码差距图 (Diff)
                            </span>
                            <span className="ref-badge sub">{gapDiagrams.length}</span>
                          </div>
                          {!diffCollapsed && (
                            <div className="tree-children">
                              {renderDiagramHierarchy(null, 0, gapDiagrams)}
                            </div>
                          )}
                        </div>
                      )}

                      {reversedDiagrams.length > 0 && (
                        <div className="pkg-node" style={{ marginTop: 4 }}>
                          <div
                            className="pkg-row"
                            onClick={() => togglePkg("__hier_asis__", true)}
                          >
                            <Icon
                              name={asIsCollapsed ? "chevronRight" : "chevronDown"}
                              size={12}
                            />
                            <Icon name="folder" size={12} />
                            <span className="tree-item-name" style={{ flex: 1 }}>
                              代码现状逆向图 (As-Is)
                            </span>
                            <span className="asis-pill">As-Is</span>
                            <span className="ref-badge">
                              {reversedDiagrams.length}
                            </span>
                          </div>
                          {!asIsCollapsed && (
                            <div className="tree-children">
                              {renderDiagramHierarchy(null, 0, reversedDiagrams)}
                            </div>
                          )}
                        </div>
                      )}
                    </>
                  )}
                </>
              );
            })()}

            {navTab === "trace" && (
              <>
                <div className="req-card" style={{ padding: "8px 9px" }}>
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      marginBottom: 6,
                    }}
                  >
                    <span style={{ fontSize: 11, fontWeight: 600 }}>
                      需求与设计漏斗
                    </span>
                    <span className="ref-badge sub">
                      {metrics.full_loop_requirements}/{metrics.total_requirements}{" "}
                      闭环
                    </span>
                  </div>
                  <div
                    style={{
                      display: "flex",
                      flexDirection: "column",
                      gap: 5,
                      fontSize: 10.5,
                    }}
                  >
                    <div>
                      <div
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                        }}
                      >
                        <span>需求拍板率</span>
                        <strong>
                          {metrics.confirmed_requirements}/
                          {metrics.total_requirements}
                        </strong>
                      </div>
                      <div className="funnel-bar-track">
                        <div
                          className={`funnel-bar-fill ${confirmPct === 100 ? "ok" : "warn"}`}
                          style={{ width: `${confirmPct}%` }}
                        />
                      </div>
                    </div>
                    <div>
                      <div
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                        }}
                      >
                        <span>深层架构覆盖</span>
                        <strong>
                          {metrics.full_loop_requirements}/
                          {metrics.total_requirements}
                        </strong>
                      </div>
                      <div className="funnel-bar-track">
                        <div
                          className="funnel-bar-fill ok"
                          style={{ width: `${deepPct}%` }}
                        />
                      </div>
                    </div>
                    {hasReversedLayer(project) && (
                      <div>
                        <div
                          style={{
                            display: "flex",
                            justifyContent: "space-between",
                          }}
                        >
                          <span>代码真实落地率</span>
                          <strong>
                            {metrics.code_landed_requirements}/
                            {metrics.total_requirements} (
                            {Math.round((metrics.code_landing_rate ?? 0) * 100)}%)
                          </strong>
                        </div>
                        <div className="funnel-bar-track">
                          <div
                            className={`funnel-bar-fill ${
                              (metrics.code_landing_rate ?? 0) >= 0.8
                                ? "ok"
                                : "warn"
                            }`}
                            style={{
                              width: `${Math.round(
                                (metrics.code_landing_rate ?? 0) * 100
                              )}%`,
                            }}
                          />
                        </div>
                      </div>
                    )}
                  </div>
                  <div
                    style={{
                      display: "grid",
                      gridTemplateColumns: "1fr 1fr",
                      gap: 5,
                      marginTop: 8,
                    }}
                  >
                    <button
                      className="qe-btn"
                      onClick={() => onSelectReqView("split")}
                    >
                      📄 原文拆解
                    </button>
                    <button
                      className="qe-btn"
                      onClick={() => onSelectReqView("matrix")}
                    >
                      📊 覆盖核对
                    </button>
                  </div>
                </div>

                {!selectedElement ? (
                  <>
                    <div className="field-label">
                      需求追溯索引 ({allReqs.length})
                    </div>
                    {allReqs.map((r) => {
                      const row = rowMap.get(r.id);
                      const dotCls =
                        r.status !== "confirmed"
                          ? "warn"
                          : row?.conclusion === "full_loop"
                            ? "ok"
                            : row?.conclusion === "uncovered"
                              ? "danger"
                              : "warn";
                      const linkCount =
                        (row?.flow_elements.length ?? 0) +
                        (row?.model_db_elements.length ?? 0);
                      return (
                        <div
                          key={r.id}
                          className="tree-item"
                          onClick={() => onSelectRequirement(r.id)}
                        >
                          <span className="tree-item-left">
                            <span className={`req-status-dot ${dotCls}`} />
                            <span className="tree-item-name">
                              {r.code} {r.title}
                            </span>
                          </span>
                          <span className="ref-badge">{linkCount} 处</span>
                        </div>
                      );
                    })}
                  </>
                ) : (
                  <>
                    <div className="field-label">
                      「
                      {formatInlineBilingualName(
                        selectedElement.name,
                        selectedElement.logical_name,
                        namingMode
                      )}
                      」关联需求 ({selectedElement.requirement_ids.length})
                    </div>
                    {selectedElement.requirement_ids.length === 0 ? (
                      <div
                        style={{
                          color: "var(--status-warn)",
                          fontSize: 11,
                          marginBottom: 6,
                        }}
                      >
                        ⚠ 无需求来源依据 (DES-ORPHAN-01)
                      </div>
                    ) : (
                      selectedElement.requirement_ids.map((rid) => {
                        const req = project.requirements[rid];
                        if (!req) return null;
                        return (
                          <div
                            key={rid}
                            className="tree-item"
                            onClick={() => onSelectRequirement(rid)}
                          >
                            <span className="tree-item-left">
                              <span
                                className={`req-code-badge ${
                                  req.category === "business_rule"
                                    ? "br"
                                    : req.category === "non_functional"
                                      ? "nfr"
                                      : ""
                                }`}
                              >
                                {req.code}
                              </span>
                              <span className="tree-item-name">{req.title}</span>
                            </span>
                            <span className="ref-badge">定位</span>
                          </div>
                        );
                      })
                    )}

                    <div className="field-label" style={{ marginTop: 8 }}>
                      跨图投影 ({(elemDiagIndex[selectedElement.id] ?? []).length})
                    </div>
                    {(elemDiagIndex[selectedElement.id] ?? []).map((did) => {
                      const d = project.diagrams[did];
                      if (!d) return null;
                      return (
                        <div
                          key={did}
                          className="tree-item"
                          onClick={() =>
                            onActivateDiagram(did, selectedElement.id)
                          }
                        >
                          <span className="tree-item-left">
                            <Icon name="diagram" size={12} />
                            <span className="tree-item-name">
                              {formatInlineBilingualName(
                                d.name,
                                d.logical_name,
                                namingMode
                              )}
                            </span>
                          </span>
                          <span className="ref-badge">跳转</span>
                        </div>
                      );
                    })}
                  </>
                )}
              </>
            )}
          </div>
        </div>
      </div>

      {!navCollapsed && !toolboxCollapsed && (
        <div
          className={`sidebar-sash-h${isResizingToolbox ? " dragging" : ""}`}
          onMouseDown={handleToolboxResizeStart}
          onDoubleClick={() => updateToolboxHeight(DEFAULT_TOOLBOX_HEIGHT)}
          title="上下拖拽调整图元工具栏高度（双击恢复默认）"
        />
      )}

      {/* 下区：可折叠 2 列图元工具栏 */}
      <div
        className={`toolbox-section${toolboxCollapsed ? " collapsed" : ""}`}
        style={
          !navCollapsed && !toolboxCollapsed
            ? { height: toolboxHeight, maxHeight: "none", flex: "0 0 auto" }
            : undefined
        }
      >
        <div
          className="dock-section-header"
          onClick={() => setToolboxCollapsed((v) => !v)}
          title="点击展开/收起图元工具栏"
        >
          <span className="dock-section-title">
            <Icon name="class" size={13} />
            <span>
              图元工具 ·{" "}
              {isReqTab
                ? "需求工程"
                : activeDiagram
                  ? getDiagramKindMeta(activeDiagram.kind).label
                  : "未选图"}
            </span>
          </span>
          <Icon
            name={toolboxCollapsed ? "chevronRight" : "chevronDown"}
            size={13}
          />
        </div>

        <div className="toolbox-body">
          {isReqTab || !toolboxGroups ? (
            <div className="toolbox-empty-hint">
              {isReqTab
                ? "当前为需求工程视图\n切换至图表标签即可放置图元与连线"
                : "当前项目尚无打开的画布\n可在项目需求中一键生成建模草图"}
            </div>
          ) : (
            <div className="toolbox-scroll">
              {nodeTools.length > 0 && (
                <>
                  <button
                    className="tool-group-header"
                    onClick={() => setNodesExpanded((v) => !v)}
                  >
                    <span>图元元素</span>
                    <Icon
                      name={nodesExpanded ? "chevronDown" : "chevronRight"}
                      size={12}
                    />
                  </button>
                  {nodesExpanded && (
                    <div className="tool-group-items">
                      {nodeTools.map(renderToolButton)}
                    </div>
                  )}
                </>
              )}

              {edgeTools.length > 0 && (
                <>
                  <button
                    className="tool-group-header"
                    onClick={() => setEdgesExpanded((v) => !v)}
                  >
                    <span>关系与连线</span>
                    <Icon
                      name={edgesExpanded ? "chevronDown" : "chevronRight"}
                      size={12}
                    />
                  </button>
                  {edgesExpanded && (
                    <div className="tool-group-items">
                      {edgeTools.map(renderToolButton)}
                    </div>
                  )}
                </>
              )}
            </div>
          )}
        </div>
      </div>

      {/* Astah 风格右键上下文菜单 */}
      {renderContextMenu()}

      {/* 轻量名称输入弹层（替代 window.prompt） */}
      {inlinePrompt && (
        <div
          className="modal-backdrop"
          style={{ zIndex: 150 }}
          onClick={() => setInlinePrompt(null)}
        >
          <div
            className="modal-card"
            style={{ width: 340, padding: 12 }}
            onClick={(ev) => ev.stopPropagation()}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                fontWeight: 600,
                fontSize: 12.5,
                marginBottom: 10,
              }}
            >
              <span>{inlinePrompt.title}</span>
              <button
                type="button"
                className="tab-close"
                onClick={() => setInlinePrompt(null)}
              >
                <Icon name="close" size={12} />
              </button>
            </div>

            {inlinePrompt.mode === "create-diagram" && (
              <div className="field-row-2">
                <div>
                  <label className="field-label">图种</label>
                  <select
                    className="field-select"
                    value={promptDiagramKind}
                    onChange={(e) => {
                      const nextKind = e.target.value as DiagramKind;
                      setPromptDiagramKind(nextKind);
                      const nextMeta = ALL_DIAGRAM_KINDS.find(
                        (k) => k.kind === nextKind
                      );
                      if (nextMeta) {
                        setPromptLevel(nextMeta.defaultLevel);
                        setPromptInput(
                          `${nextMeta.defaultLevel} · ${nextMeta.label} ${allDiagrams.length + 1}`
                        );
                      }
                    }}
                  >
                    {ALL_DIAGRAM_KINDS.map((k) => (
                      <option key={k.kind} value={k.kind}>
                        {k.label}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="field-label">架构层级</label>
                  <select
                    className="field-select"
                    value={promptLevel}
                    onChange={(e) =>
                      setPromptLevel(e.target.value as DiagramLevel)
                    }
                  >
                    <option value="L0">L0 宏观边界</option>
                    <option value="L1">L1 领域与交互</option>
                    <option value="L2">L2 状态与物理表</option>
                  </select>
                </div>
              </div>
            )}

            <div className="field-group">
              <label className="field-label">名称</label>
              <input
                autoFocus
                className="field-input"
                value={promptInput}
                onChange={(e) => setPromptInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void handleConfirmPrompt();
                  }
                }}
              />
            </div>

            {!onCommitBatch && (
              <div
                style={{
                  fontSize: 11,
                  color: "var(--status-warn)",
                  marginBottom: 8,
                }}
              >
                当前上下文未传入写操作回调，请从画布或主工作区执行创建。
              </div>
            )}

            <div
              style={{
                display: "flex",
                justifyContent: "flex-end",
                gap: 6,
                marginTop: 4,
              }}
            >
              <button
                type="button"
                className="tx-action-btn"
                onClick={() => setInlinePrompt(null)}
              >
                取消
              </button>
              <button
                type="button"
                className="tx-action-btn primary"
                disabled={pendingCommit || !promptInput.trim() || !onCommitBatch}
                onClick={() => void handleConfirmPrompt()}
              >
                {pendingCommit ? "提交中..." : "确定"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* 删除内联确认弹层 */}
      {inlineConfirm && (
        <div
          className="modal-backdrop"
          style={{ zIndex: 150 }}
          onClick={() => setInlineConfirm(null)}
        >
          <div
            className="modal-card"
            style={{ width: 350, padding: 12 }}
            onClick={(ev) => ev.stopPropagation()}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 6,
                fontWeight: 600,
                fontSize: 12.5,
                color: "var(--status-danger)",
                marginBottom: 8,
              }}
            >
              <Icon name="warn" size={14} />
              <span>{inlineConfirm.title}</span>
            </div>
            <div
              style={{
                fontSize: 11.5,
                color: "var(--text-secondary)",
                lineHeight: 1.55,
                marginBottom: 12,
              }}
            >
              {inlineConfirm.message}
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 6 }}>
              <button
                type="button"
                className="tx-action-btn"
                onClick={() => setInlineConfirm(null)}
              >
                取消
              </button>
              <button
                type="button"
                className="tx-action-btn"
                style={{
                  background: "var(--status-danger)",
                  borderColor: "var(--status-danger)",
                  color: "#FFFFFF",
                }}
                disabled={pendingCommit || !onCommitBatch}
                onClick={() => void handleConfirmDelete()}
              >
                确认删除
              </button>
            </div>
          </div>
        </div>
      )}
    </aside>
  );
}
