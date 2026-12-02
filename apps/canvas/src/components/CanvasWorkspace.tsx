/**
 * `@xyflow/react` 多标签建模画布工作区：
 * - 记忆每张图的独立视口并在切换后无跳变恢复，彻底修复拖动节点视角跳回问题；
 * - 支持 `ConnectionMode.Loose` 12 锚点自由连线、自环连线、连线端点重连 (`onReconnect`) 与边右键/双击编辑；
 * - 未激活特定线工具时拖拽或点击连线自动弹出 `RelationPickerPopup` 智能语义关系选择器；
 * - 支持从左侧模型树拖拽语义元素直接投影至画布、包容器节点创建与节点尺寸调整持久化；
 * - 升级新建图表弹窗以卡片分类网格完整覆盖全部 15 种图表类型并支持选择归属包。
 */

import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type MouseEvent as ReactMouseEvent,
  type MutableRefObject,
} from "react";
import {
  Background,
  BackgroundVariant,
  ConnectionMode,
  MiniMap,
  Position,
  ReactFlow,
  ReactFlowProvider,
  applyNodeChanges,
  getSmoothStepPath,
  getStraightPath,
  useReactFlow,
  type Connection,
  type ConnectionLineComponentProps,
  type EdgeTypes,
  type NodeChange,
  type NodeTypes,
  type OnConnectStart,
  type OnNodeDrag,
  type OnReconnect,
  type Viewport,
} from "@xyflow/react";
import {
  ALL_DIAGRAM_KINDS,
  getDiagramKindMeta,
  getToolboxGroupsForDiagram,
  getValidRelationsForConnection,
  type RelationOption,
  type ToolboxItem,
} from "../store/astahMetamodel";
import {
  BUILTIN_REQ_VIEW_ID,
  buildCreatePackageOps,
  buildDeleteElementOp,
  buildDiagramBreadcrumbs,
  buildElementDiagramIndex,
  buildNodeGapVisualMap,
  buildNodeViewUpdateOp,
  buildProjectExistingElementToDiagramOps,
  buildRemoveNodePresentationOp,
  buildToggleRequirementBindingOp,
  buildUpsertElementOp,
  computeDiagramContentBounds,
  computeEdgeLabelPlacements,
  computeSequenceMessageNumbers,
  distanceToRectBorder,
  findSubdomainDiagramId,
  findUnimplementedDetailDiagramId,
  formatInlineBilingualName,
  getChildDiagramsOfElement,
  isReversedElement,
  resolveDisplayName,
  resolveFallbackEdgeEndpoints,
  resolveHandlePoint,
  type CanvasLensMode,
  type EdgeLabelCollisionInput,
  type NodeRect,
  type SequenceNumberingMode,
  type SimpleEdgeSide,
} from "../store/workbenchHelpers";
import type {
  ArchitectureGapReport,
  BatchOp,
  DiagramDocument,
  DiagramKind,
  DiagramLevel,
  ErDisplayMode,
  NamingMode,
  NodeMoveUpdate,
  NodePresentation,
  Point2D,
  ProjectDocument,
  RelationKind,
  SemanticElement,
  SemanticRelation,
  TraceabilityReport,
  WorkbenchSelection,
} from "../types/model";
import { ModelingEdge, type ModelingFlowEdge } from "./edges/ModelingEdge";
import { Icon } from "./Icon";
import { PolymorphicNode, type ModelingFlowNode } from "./nodes/PolymorphicNode";
import { QuickEditBar } from "./QuickEditBar";
import { RelationPickerPopup } from "./RelationPickerPopup";
import { TraceabilityMatrixView } from "./TraceabilityMatrixView";

const nodeTypes: NodeTypes = {
  polymorphic: PolymorphicNode,
};

const edgeTypes: EdgeTypes = {
  modeling: ModelingEdge,
};

const CONTAINER_NODE_TYPES = new Set([
  "system-boundary",
  "system_boundary",
  "boundary",
  "swimlane",
  "combined-fragment",
  "combined_fragment",
  "fragment",
  "package",
]);

export interface CanvasWorkspaceProps {
  project: ProjectDocument;
  traceability: TraceabilityReport;
  gapReport: ArchitectureGapReport;
  activeDiagram: DiagramDocument;
  selection: WorkbenchSelection;
  activeTool: ToolboxItem | null;
  lensMode: CanvasLensMode;
  namingMode: NamingMode;
  erModeExplicit?: boolean;
  busy: boolean;
  focusNodeRequest: { nodeId: string; nonce: number } | null;
  onSelect: (sel: WorkbenchSelection) => void;
  onActivateDiagram: (diagramId: string, highlightElementId?: string | null) => void;
  onExplicitErDisplayMode?: (diagramId: string) => void;
  onCancelTool: () => void;
  onChangeLensMode: (mode: CanvasLensMode) => void;
  onPromoteShadow?: (reversedElementIds: string[], label?: string) => Promise<void>;
  onCopyContract?: (elementId: string) => Promise<void>;
  onCommitBatch: (summary: string, ops: BatchOp[]) => Promise<void>;
  onMoveNodes: (diagramId: string, updates: NodeMoveUpdate[]) => Promise<void>;
  onRunLayout: (diagramId: string, preservePinned: boolean) => Promise<void>;
  onZoomChange: (zoomPct: number) => void;
  onNotify: (msg: string) => void;
}

interface PendingConnectionPicker {
  x: number;
  y: number;
  sourceNodeId: string;
  targetNodeId: string;
  sourceHandle: string | null;
  targetHandle: string | null;
  sourceTitle: string;
  targetTitle: string;
  options: RelationOption[];
  sequenceY?: number | null;
}

export interface LifelineActivationSlice {
  id: string;
  topOffset: number;
  height: number;
  level: number;
}

/**
 * 依据当前时序图按 y_offset 升序排列的消息，推导各生命线的执行激活区间与销毁偏移。
 */
function computeSequenceLifelineStates(
  diagram: DiagramDocument,
  relations: Record<string, SemanticRelation>
): {
  activationsByNodeId: Record<string, LifelineActivationSlice[]>;
  destroyedAtOffsetByNodeId: Record<string, number | null>;
} {
  if (diagram.kind !== "sequence") {
    return { activationsByNodeId: {}, destroyedAtOffsetByNodeId: {} };
  }

  const nodeById = new Map(diagram.nodes.map((n) => [n.id, n]));
  const destroyedAtOffsetByNodeId: Record<string, number | null> = {};

  interface SeqMsgItem {
    edgeId: string;
    kind: RelationKind;
    srcId: string;
    tgtId: string;
    y: number;
    isSelf: boolean;
    isDestroy: boolean;
    matchedReturnY?: number;
  }

  const msgs: SeqMsgItem[] = diagram.edges
    .map((ep, idx): SeqMsgItem | null => {
      const srcNode = nodeById.get(ep.source_node_id);
      const tgtNode = nodeById.get(ep.target_node_id);
      if (!srcNode || !tgtNode) return null;
      if (ep.kind === "note-link") return null;
      const srcType = srcNode.node_type.toLowerCase();
      const tgtType = tgtNode.node_type.toLowerCase();
      if (
        srcType === "note" ||
        srcType === "text" ||
        tgtType === "note" ||
        tgtType === "text"
      ) {
        return null;
      }

      const rel = ep.relation_id ? (relations[ep.relation_id] ?? null) : null;
      const stereo = (rel?.stereotype ?? "").toLowerCase();
      const labelText = `${ep.label} ${rel?.name ?? ""}`;
      const isDestroy =
        stereo === "destroy" ||
        stereo === "«destroy»" ||
        labelText.includes("«destroy»");

      const resolvedY =
        ep.y_offset != null
          ? ep.y_offset
          : Math.max(srcNode.y, tgtNode.y) + 64 + idx * 42;

      return {
        edgeId: ep.id,
        kind: ep.kind,
        srcId: ep.source_node_id,
        tgtId: ep.target_node_id,
        y: resolvedY,
        isSelf: ep.source_node_id === ep.target_node_id,
        isDestroy,
      } satisfies SeqMsgItem;
    })
    .filter((item): item is SeqMsgItem => item !== null)
    .sort((a, b) => a.y - b.y);

  // 记录销毁消息在目标生命线上的相对偏移
  for (const msg of msgs) {
    if (!msg.isDestroy) continue;
    const tgtNode = nodeById.get(msg.tgtId);
    if (!tgtNode) continue;
    const offset = msg.y - tgtNode.y;
    const prev = destroyedAtOffsetByNodeId[msg.tgtId];
    destroyedAtOffsetByNodeId[msg.tgtId] =
      prev == null ? offset : Math.min(prev, offset);
  }

  // 配对同步调用与对应返回消息（LIFO 就近配对）
  const openSyncStack: number[] = [];
  for (let i = 0; i < msgs.length; i += 1) {
    const cur = msgs[i];
    if (cur.kind === "sync-message") {
      openSyncStack.push(i);
      continue;
    }
    if (cur.kind === "return-message") {
      for (let s = openSyncStack.length - 1; s >= 0; s -= 1) {
        const openIdx = openSyncStack[s];
        const openMsg = msgs[openIdx];
        if (
          openMsg.srcId === cur.tgtId &&
          openMsg.tgtId === cur.srcId &&
          openMsg.y < cur.y
        ) {
          openMsg.matchedReturnY = cur.y;
          openSyncStack.splice(s, 1);
          break;
        }
      }
    }
  }

  // 从后向前计算每条调用的子调用包络结束 Y 坐标
  const computedEndY = new Array<number>(msgs.length).fill(0);
  for (let i = msgs.length - 1; i >= 0; i -= 1) {
    const cur = msgs[i];
    if (cur.kind === "return-message") {
      computedEndY[i] = cur.y;
      continue;
    }
    if (cur.matchedReturnY != null) {
      computedEndY[i] = Math.max(cur.y + 28, cur.matchedReturnY);
      continue;
    }

    let maxChildEnd = 0;
    for (let j = i + 1; j < msgs.length; j += 1) {
      const next = msgs[j];
      // 若原发起方已发出新的后续调用，或目标生命线被新的外部调用切入，停止当前子调用包络扩展
      if (!cur.isSelf && next.srcId === cur.srcId && next.y > cur.y) {
        break;
      }
      if (next.kind === "return-message") continue;
      if (next.srcId === cur.tgtId) {
        maxChildEnd = Math.max(maxChildEnd, computedEndY[j]);
      }
    }
    computedEndY[i] =
      maxChildEnd > cur.y
        ? Math.max(cur.y + 28, maxChildEnd + 10)
        : cur.y + 28;
  }

  const rawIntervalsByNode: Record<
    string,
    Array<{ id: string; startY: number; endY: number }>
  > = {};
  const pushInterval = (nodeId: string, id: string, startY: number, endY: number) => {
    if (!rawIntervalsByNode[nodeId]) rawIntervalsByNode[nodeId] = [];
    rawIntervalsByNode[nodeId].push({ id, startY, endY });
  };

  for (let i = 0; i < msgs.length; i += 1) {
    const msg = msgs[i];
    if (msg.kind === "return-message") continue;
    const startY = msg.y;
    const endY = computedEndY[i];

    if (msg.isSelf) {
      pushInterval(msg.tgtId, `${msg.edgeId}-self`, startY, Math.max(startY + 28, endY));
      continue;
    }

    // 跨生命线同步/异步调用：目标生命线在 msgY 处进入激活区间
    const tgtEnd = msg.isDestroy ? Math.min(endY, startY + 24) : endY;
    pushInterval(msg.tgtId, `${msg.edgeId}-tgt`, startY, Math.max(startY + 24, tgtEnd));

    // 源生命线：若已有覆盖当前 msgY 的外层激活区间则顺延其包络，否则新建激活区间
    const existingSrc = rawIntervalsByNode[msg.srcId]?.find(
      (iv) => iv.startY <= startY && iv.endY >= startY
    );
    if (existingSrc) {
      existingSrc.endY = Math.max(existingSrc.endY, endY);
    } else {
      pushInterval(msg.srcId, `${msg.edgeId}-src`, startY, Math.max(startY + 28, endY));
    }
  }

  // 按嵌套深度分配 level（0 为主干，1+ 为右移阶梯条）并转换为相对生命线顶部的偏移
  const activationsByNodeId: Record<string, LifelineActivationSlice[]> = {};
  for (const node of diagram.nodes) {
    const raw = rawIntervalsByNode[node.id];
    if (!raw || raw.length === 0) continue;

    raw.sort((a, b) => a.startY - b.startY || b.endY - a.endY);
    const activeEnds: number[] = [];
    const destroyOffset = destroyedAtOffsetByNodeId[node.id];
    const slices: LifelineActivationSlice[] = [];

    for (const iv of raw) {
      let level = activeEnds.findIndex((end) => end <= iv.startY + 2);
      if (level < 0) {
        level = activeEnds.length;
      }
      activeEnds[level] = iv.endY;

      const clampedStart = Math.max(node.y + 38, iv.startY);
      const maxAllowedEnd =
        destroyOffset != null ? node.y + destroyOffset : iv.endY;
      const clampedEnd = Math.min(iv.endY, Math.max(clampedStart + 20, maxAllowedEnd));

      slices.push({
        id: iv.id,
        topOffset: Math.round(clampedStart - node.y),
        height: Math.max(20, Math.round(clampedEnd - clampedStart)),
        level,
      });
    }

    activationsByNodeId[node.id] = slices;
  }

  return { activationsByNodeId, destroyedAtOffsetByNodeId };
}

/**
 * 自定义连线拖拽预览：在时序图中始终锁定为 fromY 水平橡皮筋，其余图种沿用正交或直线预览。
 */
function SequenceOrDefaultConnectionLine({
  fromX,
  fromY,
  toX,
  toY,
  fromPosition,
  toPosition,
  diagramKind,
}: ConnectionLineComponentProps<ModelingFlowNode> & {
  diagramKind: DiagramKind;
}) {
  if (diagramKind === "sequence") {
    const horizontalPath = `M ${fromX} ${fromY} L ${toX} ${fromY}`;
    return (
      <g className="sequence-connection-preview">
        <path
          d={horizontalPath}
          fill="none"
          stroke="var(--accent)"
          strokeWidth={1.8}
          strokeDasharray="6 4"
        />
        <circle cx={toX} cy={fromY} r={3.5} fill="var(--accent)" />
      </g>
    );
  }

  const useOrthogonal =
    diagramKind === "class" ||
    diagramKind === "entity-relationship" ||
    diagramKind === "component" ||
    diagramKind === "deployment";

  const [edgePath] = useOrthogonal
    ? getSmoothStepPath({
        sourceX: fromX,
        sourceY: fromY,
        sourcePosition: fromPosition,
        targetX: toX,
        targetY: toY,
        targetPosition: toPosition,
        borderRadius: 6,
      })
    : getStraightPath({
        sourceX: fromX,
        sourceY: fromY,
        targetX: toX,
        targetY: toY,
      });

  return (
    <path
      d={edgePath}
      fill="none"
      stroke="var(--accent)"
      strokeWidth={1.6}
      strokeDasharray="5 4"
      className="react-flow__connection-path"
    />
  );
}

function sideToRfPosition(side: SimpleEdgeSide): Position {
  switch (side) {
    case "right":
      return Position.Right;
    case "left":
      return Position.Left;
    case "bottom":
      return Position.Bottom;
    case "top":
    default:
      return Position.Top;
  }
}

function defaultEdgeLabelForKind(kind: RelationKind): string {
  switch (kind) {
    case "include":
      return "«include»";
    case "extend":
      return "«extend»";
    case "sync-message":
      return "call()";
    case "async-message":
      return "emitEvent()";
    case "return-message":
      return "result";
    case "transition":
      return "event()";
    case "data-flow":
      return "dataFlow";
    default:
      return "";
  }
}

function findLongestNonTerminalMidpoint(
  pts: ReadonlyArray<Point2D>
): { mid: Point2D; isHoriz: boolean } | null {
  if (pts.length < 2) return null;
  const segCount = pts.length - 1;
  let bestIdx = 0;
  let bestLen = -1;
  if (segCount >= 3) {
    for (let i = 1; i < segCount - 1; i += 1) {
      const len = Math.hypot(pts[i + 1].x - pts[i].x, pts[i + 1].y - pts[i].y);
      if (len > bestLen) {
        bestLen = len;
        bestIdx = i;
      }
    }
  }
  if (bestLen < 24) {
    bestLen = -1;
    for (let i = 0; i < segCount; i += 1) {
      const len = Math.hypot(pts[i + 1].x - pts[i].x, pts[i + 1].y - pts[i].y);
      if (len > bestLen) {
        bestLen = len;
        bestIdx = i;
      }
    }
  }
  const a = pts[bestIdx];
  const b = pts[bestIdx + 1];
  return {
    mid: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
    isHoriz: Math.abs(b.x - a.x) >= Math.abs(b.y - a.y),
  };
}

interface CanvasInnerProps extends CanvasWorkspaceProps {
  viewportByDiagramRef: MutableRefObject<Record<string, Viewport>>;
}

function CanvasInner({
  project,
  traceability,
  gapReport,
  activeDiagram,
  selection,
  activeTool,
  lensMode,
  namingMode,
  erModeExplicit = false,
  busy,
  focusNodeRequest,
  onSelect,
  onActivateDiagram,
  onExplicitErDisplayMode,
  onCancelTool,
  onChangeLensMode,
  onPromoteShadow,
  onCopyContract,
  onCommitBatch,
  onMoveNodes,
  onRunLayout,
  onZoomChange,
  onNotify,
  viewportByDiagramRef,
}: CanvasInnerProps) {
  const {
    fitView,
    fitBounds,
    getNodes,
    screenToFlowPosition,
    zoomIn,
    zoomOut,
    setCenter,
    setViewport,
    getZoom,
  } = useReactFlow();

  const viewportRef = useRef<HTMLDivElement | null>(null);
  // 防止节点数组变化导致同一 focusNodeRequest 重复触发 setCenter
  const handledFocusNonceRef = useRef<number | null>(null);
  // 追踪画布指针最新屏幕坐标用于连线关系选择器浮层定位
  const lastPointerPosRef = useRef<{ x: number; y: number }>({ x: 420, y: 280 });
  // 按下连线起点时记录流坐标系 Y 坐标（用于时序图水平消息高度持久化）
  const connectStartYRef = useRef<number | null>(null);
  const briefNoticeTimerRef = useRef<number | null>(null);

  const [flowNodes, setFlowNodes] = useState<ModelingFlowNode[]>([]);
  const [flowEdges, setFlowEdges] = useState<ModelingFlowEdge[]>([]);
  const [seqNumberingMode, setSeqNumberingMode] =
    useState<SequenceNumberingMode>("hierarchical");
  const [minimapOpen, setMinimapOpen] = useState(false);
  const [briefNotice, setBriefNotice] = useState<string | null>(null);
  const [pendingLinkSourceNodeId, setPendingLinkSourceNodeId] = useState<string | null>(
    null
  );
  const [pendingConnectionPicker, setPendingConnectionPicker] =
    useState<PendingConnectionPicker | null>(null);
  const [quickEditNodeId, setQuickEditNodeId] = useState<string | null>(null);
  const [quickEditPos, setQuickEditPos] = useState<{ left: number; top: number }>({
    left: 60,
    top: 60,
  });
  const [edgeLabelEdit, setEdgeLabelEdit] = useState<{
    edgeId: string;
    x: number;
    y: number;
    value: string;
  } | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    nodeId: string;
    x: number;
    y: number;
  } | null>(null);
  const [paneContextMenu, setPaneContextMenu] = useState<{
    x: number;
    y: number;
    flowX: number;
    flowY: number;
  } | null>(null);
  const [edgeContextMenu, setEdgeContextMenu] = useState<{
    edgeId: string;
    x: number;
    y: number;
  } | null>(null);
  const [drillMenu, setDrillMenu] = useState<{
    diagrams: DiagramDocument[];
    x: number;
    y: number;
  } | null>(null);

  const gapVisualMap = useMemo(
    () => buildNodeGapVisualMap(project, gapReport),
    [project, gapReport]
  );

  const traceRowMap = useMemo(
    () =>
      Object.fromEntries(
        traceability.rows.map((r) => [r.requirement_id, r])
      ),
    [traceability.rows]
  );

  const breadcrumbs = useMemo(
    () => buildDiagramBreadcrumbs(project.diagrams, activeDiagram.id),
    [project.diagrams, activeDiagram.id]
  );

  const closeAllFloatingMenus = useCallback(() => {
    setContextMenu(null);
    setPaneContextMenu(null);
    setEdgeContextMenu(null);
    setDrillMenu(null);
  }, []);

  /**
   * 依据「所有可见节点矩形 + 非时序边 waypoints 控制点」的联合包围盒自适应视口，
   * 避免向外绕行的外侧走廊折线在缩放适应后被视口边缘裁切。
   */
  const fitDiagramToContent = useCallback(
    (duration: number) => {
      const unionBounds = computeDiagramContentBounds(activeDiagram, getNodes());
      if (unionBounds) {
        return fitBounds(
          {
            x: unionBounds.x - 16,
            y: unionBounds.y - 44,
            width: unionBounds.width + 32,
            height: unionBounds.height + 60,
          },
          { padding: 0.08, duration }
        );
      }
      if (activeDiagram.nodes.length > 0) {
        return fitView({ padding: 0.16, duration });
      }
      return setViewport({ x: 0, y: 0, zoom: 1 }, { duration: 0 });
    },
    [activeDiagram, fitBounds, fitView, getNodes, setViewport]
  );

  const showBriefNotice = useCallback((msg: string) => {
    setBriefNotice(msg);
    if (briefNoticeTimerRef.current !== null) {
      window.clearTimeout(briefNoticeTimerRef.current);
    }
    briefNoticeTimerRef.current = window.setTimeout(() => {
      setBriefNotice(null);
      briefNoticeTimerRef.current = null;
    }, 2400);
  }, []);

  useEffect(() => {
    return () => {
      if (briefNoticeTimerRef.current !== null) {
        window.clearTimeout(briefNoticeTimerRef.current);
      }
    };
  }, []);

  const handleDrillDown = useCallback(
    (nodeId: string, childDiagrams: DiagramDocument[]) => {
      if (childDiagrams.length === 1) {
        onActivateDiagram(childDiagrams[0].id);
        return;
      }
      const dom = viewportRef.current?.querySelector(
        `[data-id="${nodeId}"]`
      );
      const rect = dom?.getBoundingClientRect();
      setDrillMenu({
        diagrams: childDiagrams,
        x: rect ? rect.right - 140 : 200,
        y: rect ? rect.bottom + 4 : 200,
      });
    },
    [onActivateDiagram]
  );

  const handleDropRequirement = useCallback(
    (elementId: string, reqId: string) => {
      const el = project.elements[elementId];
      const req = project.requirements[reqId];
      if (!el || !req) return;
      if (el.requirement_ids.includes(reqId)) {
        onNotify(`「${el.name}」已关联 ${req.code}`);
        return;
      }
      const op = buildToggleRequirementBindingOp(el, reqId);
      void onCommitBatch(`绑定需求 ${req.code} 至 ${el.name}`, [op]).then(() =>
        onNotify(`已将 ${req.code} 绑定至「${el.name}」`)
      );
    },
    [project.elements, project.requirements, onCommitBatch, onNotify]
  );

  const handleResizeNode = useCallback(
    (nodeId: string, w: number, h: number) => {
      void onCommitBatch("调整节点尺寸", [
        {
          op: "update_node_presentation",
          diagram_id: activeDiagram.id,
          node_id: nodeId,
          w: Math.max(24, Math.round(w)),
          h: Math.max(20, Math.round(h)),
        },
      ]);
    },
    [activeDiagram.id, onCommitBatch]
  );

  const sequenceLifelineStates = useMemo(
    () => computeSequenceLifelineStates(activeDiagram, project.relations),
    [activeDiagram, project.relations]
  );

  // 识别被 «create» 消息指向的生命线（仅此类生命线允许停留在消息创建高度）
  const createdLifelineIds = useMemo(() => {
    const ids = new Set<string>();
    if (activeDiagram.kind !== "sequence") return ids;
    for (const ep of activeDiagram.edges) {
      if (ep.kind === "note-link") continue;
      const rel = ep.relation_id ? (project.relations[ep.relation_id] ?? null) : null;
      const stereo = (rel?.stereotype ?? "").toLowerCase();
      const labelText = `${ep.label} ${rel?.name ?? ""}`.toLowerCase();
      if (stereo.includes("create") || labelText.includes("«create»")) {
        ids.add(ep.target_node_id);
      }
    }
    return ids;
  }, [activeDiagram.edges, activeDiagram.kind, project.relations]);

  // 自动计算时序图消息序号（层级 1.1 / 顺序 1,2 / 无序号）
  const seqNumbers = useMemo(
    () =>
      activeDiagram.kind === "sequence"
        ? computeSequenceMessageNumbers(
            activeDiagram,
            project.relations,
            seqNumberingMode
          )
        : {},
    [activeDiagram, project.relations, seqNumberingMode]
  );

  const handleDragSequenceMessageY = useCallback(
    (edgeId: string, newYOffset: number) => {
      const targetEdge = activeDiagram.edges.find((e) => e.id === edgeId);
      if (!targetEdge) return;
      const srcNode = activeDiagram.nodes.find(
        (n) => n.id === targetEdge.source_node_id
      );
      const tgtNode = activeDiagram.nodes.find(
        (n) => n.id === targetEdge.target_node_id
      );
      const minFloor = Math.max(
        60,
        srcNode ? srcNode.y + 44 : 60,
        tgtNode ? tgtNode.y + 24 : 60
      );
      const nextY = Math.max(minFloor, Math.round(newYOffset));
      const ops: BatchOp[] = [
        {
          op: "update_edge_presentation",
          diagram_id: activeDiagram.id,
          edge_id: edgeId,
          y_offset: nextY,
        },
      ];

      for (const node of [srcNode, tgtNode]) {
        if (!node) continue;
        if (
          sequenceLifelineStates.destroyedAtOffsetByNodeId[node.id] == null &&
          nextY + 72 > node.y + node.h
        ) {
          ops.push({
            op: "update_node_presentation",
            diagram_id: activeDiagram.id,
            node_id: node.id,
            h: Math.round(nextY + 72 - node.y),
          });
        }
      }

      void onCommitBatch("调整时序消息垂直位置", ops);
    },
    [
      activeDiagram.edges,
      activeDiagram.id,
      activeDiagram.nodes,
      onCommitBatch,
      sequenceLifelineStates.destroyedAtOffsetByNodeId,
    ]
  );

  const handleQuickAddMember = useCallback(
    (
      elementId: string,
      kind: "attribute" | "operation" | "pk_column" | "column"
    ) => {
      const el = project.elements[elementId];
      if (!el) return;

      const node = activeDiagram.nodes.find((n) => n.element_id === elementId);
      if (node) {
        onSelect({ type: "node", nodeId: node.id, elementId });
      } else {
        onSelect({ type: "element", elementId });
      }

      if (kind === "attribute") {
        const nextName = `attr${el.attributes.length + 1}`;
        void onCommitBatch(`为 ${el.name} 快捷添加属性`, [
          buildUpsertElementOp(el, {
            attributes: [
              ...el.attributes,
              {
                visibility: "private",
                name: nextName,
                data_type: "String",
                multiplicity: null,
                default_value: null,
              },
            ],
          }),
        ]);
        return;
      }

      if (kind === "operation") {
        const nextName = `method${el.operations.length + 1}`;
        void onCommitBatch(`为 ${el.name} 快捷添加方法`, [
          buildUpsertElementOp(el, {
            operations: [
              ...el.operations,
              {
                visibility: "public",
                name: nextName,
                params: [],
                return_type: "void",
              },
            ],
          }),
        ]);
        return;
      }

      if (kind === "pk_column") {
        const nextName = el.columns.some((c) => c.name === "id")
          ? `pk_${el.columns.length + 1}`
          : "id";
        void onCommitBatch(`为 ${el.name} 添加主键字段`, [
          buildUpsertElementOp(el, {
            columns: [
              ...el.columns,
              {
                name: nextName,
                logical_name: "主键",
                data_type: "BIGINT",
                pk: true,
                fk: false,
                not_null: true,
                unique: true,
                default_value: null,
              },
            ],
          }),
        ]);
        return;
      }

      const nextName = `col_${el.columns.length + 1}`;
      void onCommitBatch(`为 ${el.name} 添加普通字段`, [
        buildUpsertElementOp(el, {
          columns: [
            ...el.columns,
            {
              name: nextName,
              logical_name: "新字段",
              data_type: "VARCHAR(64)",
              pk: false,
              fk: false,
              not_null: false,
              unique: false,
              default_value: null,
            },
          ],
        }),
      ]);
    },
    [activeDiagram.nodes, onCommitBatch, onSelect, project.elements]
  );

  const effectiveErDisplayMode: ErDisplayMode =
    activeDiagram.kind === "entity-relationship" &&
    activeDiagram.er_display_mode !== "conceptual" &&
    !erModeExplicit
      ? namingMode
      : activeDiagram.er_display_mode;

  // 将后端 DiagramDocument 同步为 React Flow 节点与边
  useEffect(() => {
    const selectedNodeId = selection.type === "node" ? selection.nodeId : null;
    const selectedEdgeId = selection.type === "edge" ? selection.edgeId : null;

    const nodeRectById: Record<string, NodeRect> = {};
    const nodeTypeById: Record<string, string> = {};
    for (const np of activeDiagram.nodes) {
      nodeRectById[np.id] = { x: np.x, y: np.y, w: np.w, h: np.h };
      nodeTypeById[np.id] = np.node_type;
    }
    const dynamicParentIds = new Set(
      activeDiagram.nodes
        .map((n) => n.parent_node_id)
        .filter((pid): pid is string => Boolean(pid))
    );
    const nonContainerNodeRects: NodeRect[] = activeDiagram.nodes
      .filter(
        (np) =>
          !CONTAINER_NODE_TYPES.has(np.node_type.toLowerCase()) &&
          !dynamicParentIds.has(np.id)
      )
      .map((np) => ({ x: np.x, y: np.y, w: np.w, h: np.h }));

    // 保留已有节点的 measured / width / height 及拖拽中实时位置，防止 React Flow v12 未触发 ResizeObserver 导致整图空白
    setFlowNodes((prev) => {
      const prevMap = new Map(prev.map((n) => [n.id, n]));
      const minSeqLifelineCenterX =
        activeDiagram.kind === "sequence"
          ? activeDiagram.nodes.reduce((minCx, node) => {
              if (node.node_type.toLowerCase() === "lifeline") {
                return Math.min(minCx, node.x + node.w / 2);
              }
              return minCx;
            }, Infinity)
          : Infinity;
      const mappedNodes: ModelingFlowNode[] = activeDiagram.nodes.map((np) => {
        const prevNode = prevMap.get(np.id);
        const element = np.element_id
          ? (project.elements[np.element_id] ?? null)
          : null;
        const childDiagrams = np.element_id
          ? getChildDiagramsOfElement(project, np.element_id)
          : [];
        const isContainer = CONTAINER_NODE_TYPES.has(np.node_type.toLowerCase());
        const isCombinedFragment =
          np.node_type.toLowerCase() === "combined-fragment" ||
          np.node_type.toLowerCase() === "combined_fragment" ||
          np.node_type.toLowerCase() === "fragment";
        const isDynamicParent = !isContainer && dynamicParentIds.has(np.id);
        const isFrameOnlyContainer = isContainer || isDynamicParent;
        const isLifeline = np.node_type.toLowerCase() === "lifeline";
        const isTimingTrack = isLifeline && activeDiagram.kind === "timing";
        const isSeqLifeline = isLifeline && !isTimingTrack;
        return {
          id: np.id,
          type: "polymorphic",
          position: prevNode?.dragging ? prevNode.position : { x: np.x, y: np.y },
          ...(prevNode?.dragging ? { dragging: true } : {}),
          ...(prevNode?.measured ? { measured: prevNode.measured } : {}),
          ...(prevNode?.width !== undefined ? { width: prevNode.width } : {}),
          ...(prevNode?.height !== undefined ? { height: prevNode.height } : {}),
          ...(isFrameOnlyContainer || isTimingTrack
            ? {
                className: "rf-frame-only-node",
                dragHandle: ".frame-hit-zone",
              }
            : isSeqLifeline
              ? {
                  className: "rf-frame-only-node",
                  dragHandle: ".lifeline-head",
                }
              : {}),
          selected: selectedNodeId === np.id,
          // 组合片段内部腹地 100% 穿透，置于生命线(5)之上确保 alt/guard/else 标签不被激活条遮挡
          zIndex: isCombinedFragment
            ? 6
            : isContainer || isTimingTrack
              ? 0
              : isDynamicParent
                ? 1
                : 5,
          data: {
            presentation: np,
            element,
            diagramKind: activeDiagram.kind,
            erDisplayMode: effectiveErDisplayMode,
            namingMode,
            isFrameOnly: isFrameOnlyContainer,
            childDiagrams,
            lensMode,
            gapInfo: element ? gapVisualMap[element.id] : undefined,
            traceRowMap,
            isLinkSource: pendingLinkSourceNodeId === np.id,
            activations: isLifeline
              ? (sequenceLifelineStates.activationsByNodeId[np.id] ?? [])
              : undefined,
            destroyedAtOffset: isLifeline
              ? (sequenceLifelineStates.destroyedAtOffsetByNodeId[np.id] ?? null)
              : undefined,
            fragmentSafeLabelRightPx:
              isCombinedFragment &&
              Number.isFinite(minSeqLifelineCenterX) &&
              minSeqLifelineCenterX > np.x + 100
                ? Math.max(120, Math.round(minSeqLifelineCenterX - np.x - 14))
                : null,
            onDrillDown: handleDrillDown,
            onDropRequirement: handleDropRequirement,
            onResizeNode: handleResizeNode,
            onQuickAddMember: handleQuickAddMember,
          },
        };
      });

      // 容器型节点排在前面，确保内部业务图元可优先接收指针点击
      mappedNodes.sort((a, b) => (a.zIndex ?? 5) - (b.zIndex ?? 5));
      return mappedNodes;
    });

    const nodeIds = new Set(activeDiagram.nodes.map((n) => n.id));
    const validEdges = activeDiagram.edges.filter(
      (ep) => nodeIds.has(ep.source_node_id) && nodeIds.has(ep.target_node_id)
    );

    // 按无序节点对 {minId, maxId} 分组统计平行多边索引与总数
    const pairBuckets = new Map<string, string[]>();
    for (const ep of validEdges) {
      const pairKey =
        ep.source_node_id <= ep.target_node_id
          ? `${ep.source_node_id}::${ep.target_node_id}`
          : `${ep.target_node_id}::${ep.source_node_id}`;
      const list = pairBuckets.get(pairKey) ?? [];
      list.push(ep.id);
      pairBuckets.set(pairKey, list);
    }

    // 针对多段 waypoints 边按最长中间走廊聚簇，同时纳入直线边中点聚簇，用于标签错位防重叠
    const corridorCandidates: Array<{
      edgeId: string;
      mid: Point2D;
      isHoriz: boolean;
      isStraightEdge: boolean;
    }> = [];
    if (activeDiagram.kind !== "sequence") {
      for (const ep of validEdges) {
        if (ep.source_node_id === ep.target_node_id) {
          continue;
        }
        const pairKey =
          ep.source_node_id <= ep.target_node_id
            ? `${ep.source_node_id}::${ep.target_node_id}`
            : `${ep.target_node_id}::${ep.source_node_id}`;
        if ((pairBuckets.get(pairKey)?.length ?? 1) > 1) continue;
        if (ep.waypoints.length >= 3) {
          const info = findLongestNonTerminalMidpoint(ep.waypoints);
          if (info) {
            corridorCandidates.push({
              edgeId: ep.id,
              mid: info.mid,
              isHoriz: info.isHoriz,
              isStraightEdge: false,
            });
          }
        } else if (ep.style === "straight") {
          const sr = nodeRectById[ep.source_node_id];
          const tr = nodeRectById[ep.target_node_id];
          if (sr && tr) {
            corridorCandidates.push({
              edgeId: ep.id,
              mid: {
                x: (sr.x + sr.w / 2 + tr.x + tr.w / 2) / 2,
                y: (sr.y + sr.h / 2 + tr.y + tr.h / 2) / 2,
              },
              isHoriz: true,
              isStraightEdge: true,
            });
          }
        }
      }
    }
    const corridorSlots = new Map<string, { index: number; count: number }>();
    const visitedCorridor = new Array<boolean>(corridorCandidates.length).fill(false);
    for (let i = 0; i < corridorCandidates.length; i += 1) {
      if (visitedCorridor[i]) continue;
      visitedCorridor[i] = true;
      const base = corridorCandidates[i];
      const group = [base.edgeId];
      for (let j = i + 1; j < corridorCandidates.length; j += 1) {
        if (visitedCorridor[j]) continue;
        const cand = corridorCandidates[j];
        if (base.isStraightEdge !== cand.isStraightEdge) continue;
        const dxLim = base.isStraightEdge ? 140 : 64;
        const dyLim = base.isStraightEdge ? 34 : 42;
        if (
          (base.isStraightEdge || base.isHoriz === cand.isHoriz) &&
          Math.abs(base.mid.x - cand.mid.x) < dxLim &&
          Math.abs(base.mid.y - cand.mid.y) < dyLim
        ) {
          visitedCorridor[j] = true;
          group.push(cand.edgeId);
        }
      }
      if (group.length > 1) {
        group.forEach((eid, idx) => {
          corridorSlots.set(eid, { index: idx, count: group.length });
        });
      }
    }

    const collisionInputs: EdgeLabelCollisionInput[] = validEdges.map((ep) => {
      const pairKey =
        ep.source_node_id <= ep.target_node_id
          ? `${ep.source_node_id}::${ep.target_node_id}`
          : `${ep.target_node_id}::${ep.source_node_id}`;
      const bucket = pairBuckets.get(pairKey) ?? [ep.id];
      const parallelCount = bucket.length;
      const parallelIndex = Math.max(0, bucket.indexOf(ep.id));
      const corridor = corridorSlots.get(ep.id);
      const sourceNodeRect = nodeRectById[ep.source_node_id];
      const targetNodeRect = nodeRectById[ep.target_node_id];
      const sourceNodeType = nodeTypeById[ep.source_node_id] ?? null;
      const targetNodeType = nodeTypeById[ep.target_node_id] ?? null;
      const relation = ep.relation_id
        ? (project.relations[ep.relation_id] ?? null)
        : null;

      let smoothStepBaseLabel: Point2D | undefined;
      if (
        activeDiagram.kind !== "sequence" &&
        activeDiagram.kind !== "mind-map" &&
        ep.source_node_id !== ep.target_node_id &&
        sourceNodeRect &&
        targetNodeRect
      ) {
        const rawWaypoints = ep.waypoints ?? [];
        const canUseBackendWaypoints =
          rawWaypoints.length >= 2 &&
          distanceToRectBorder(rawWaypoints[0], sourceNodeRect) < 40 &&
          distanceToRectBorder(
            rawWaypoints[rawWaypoints.length - 1],
            targetNodeRect
          ) < 40;
        if (!canUseBackendWaypoints) {
          const resolvedSrc = resolveHandlePoint(sourceNodeRect, ep.source_handle);
          const resolvedTgt = resolveHandlePoint(targetNodeRect, ep.target_handle);
          const endpoints = resolveFallbackEdgeEndpoints({
            sourceX:
              resolvedSrc?.x ?? sourceNodeRect.x + sourceNodeRect.w / 2,
            sourceY:
              resolvedSrc?.y ?? sourceNodeRect.y + sourceNodeRect.h / 2,
            targetX:
              resolvedTgt?.x ?? targetNodeRect.x + targetNodeRect.w / 2,
            targetY:
              resolvedTgt?.y ?? targetNodeRect.y + targetNodeRect.h / 2,
            sourcePosition: resolvedSrc?.position ?? "bottom",
            targetPosition: resolvedTgt?.position ?? "top",
            hasExplicitSource: Boolean(resolvedSrc),
            hasExplicitTarget: Boolean(resolvedTgt),
            sourceNodeRect,
            targetNodeRect,
            sourceNodeType,
            targetNodeType,
            diagramKind: activeDiagram.kind,
            parallelIndex,
            parallelCount,
            isStraight: ep.style === "straight",
          });
          if (!endpoints.routeAsStraight) {
            const [, lx, ly] = getSmoothStepPath({
              sourceX: endpoints.effSourceX,
              sourceY: endpoints.effSourceY,
              sourcePosition: sideToRfPosition(endpoints.effSourcePos),
              targetX: endpoints.effTargetX,
              targetY: endpoints.effTargetY,
              targetPosition: sideToRfPosition(endpoints.effTargetPos),
              borderRadius: 6,
            });
            smoothStepBaseLabel = { x: lx, y: ly };
          }
        }
      }

      return {
        edgeId: ep.id,
        presentation: ep,
        relation,
        diagramKind: activeDiagram.kind,
        namingMode,
        sequenceNumber: seqNumbers[ep.id],
        sourceNodeRect,
        targetNodeRect,
        sourceNodeType,
        targetNodeType,
        parallelIndex,
        parallelCount,
        corridorIndex: corridor?.index ?? 0,
        corridorCount: corridor?.count ?? 1,
        smoothStepBaseLabel,
      };
    });

    const labelPlacements = computeEdgeLabelPlacements(
      collisionInputs,
      nonContainerNodeRects
    );

    const mappedEdges: ModelingFlowEdge[] = collisionInputs.map((input) => {
      const ep = input.presentation;
      const placement = labelPlacements.get(ep.id);
      return {
        id: ep.id,
        type: "modeling",
        source: ep.source_node_id,
        target: ep.target_node_id,
        sourceHandle: ep.source_handle ?? undefined,
        targetHandle: ep.target_handle ?? undefined,
        reconnectable: selectedEdgeId === ep.id,
        selected: selectedEdgeId === ep.id,
        data: {
          presentation: ep,
          relation: input.relation,
          diagramKind: activeDiagram.kind,
          namingMode,
          parallelIndex: input.parallelIndex,
          parallelCount: input.parallelCount,
          corridorIndex: input.corridorIndex,
          corridorCount: input.corridorCount,
          sequenceNumber: input.sequenceNumber,
          ...(placement
            ? {
                labelRatio: placement.labelRatio,
                labelNormalOffset: placement.labelNormalOffset,
              }
            : {}),
          sourceNodeRect: input.sourceNodeRect,
          targetNodeRect: input.targetNodeRect,
          onDragSequenceMessageY:
            activeDiagram.kind === "sequence"
              ? handleDragSequenceMessageY
              : undefined,
        },
      };
    });

    setFlowEdges(mappedEdges);
  }, [
    activeDiagram,
    project,
    selection,
    lensMode,
    gapVisualMap,
    namingMode,
    effectiveErDisplayMode,
    traceRowMap,
    pendingLinkSourceNodeId,
    sequenceLifelineStates,
    seqNumbers,
    handleDrillDown,
    handleDropRequirement,
    handleResizeNode,
    handleQuickAddMember,
    handleDragSequenceMessageY,
  ]);

  // 仅在切换图表 ID 时恢复或首次自适应视口，绝不随节点变更重置视角
  useEffect(() => {
    setPendingLinkSourceNodeId(null);
    setPendingConnectionPicker(null);
    setQuickEditNodeId(null);
    setEdgeLabelEdit(null);
    closeAllFloatingMenus();

    const saved = viewportByDiagramRef.current[activeDiagram.id];
    if (
      saved &&
      Number.isFinite(saved.x) &&
      Number.isFinite(saved.y) &&
      Number.isFinite(saved.zoom)
    ) {
      const safeSaved: Viewport = {
        x: saved.x,
        y: saved.y,
        zoom: Math.max(0.1, saved.zoom),
      };
      void setViewport(safeSaved, { duration: 0 });
      onZoomChange(Math.round(safeSaved.zoom * 100));
      return;
    }

    if (
      Number.isFinite(activeDiagram.pan_x) &&
      Number.isFinite(activeDiagram.pan_y) &&
      Number.isFinite(activeDiagram.zoom) &&
      activeDiagram.zoom > 0 &&
      (activeDiagram.pan_x !== 0 || activeDiagram.pan_y !== 0)
    ) {
      const persisted: Viewport = {
        x: activeDiagram.pan_x,
        y: activeDiagram.pan_y,
        zoom: Math.max(0.1, activeDiagram.zoom),
      };
      viewportByDiagramRef.current[activeDiagram.id] = persisted;
      void setViewport(persisted, { duration: 0 });
      onZoomChange(Math.round(persisted.zoom * 100));
      return;
    }

    const timer = setTimeout(() => {
      void fitDiagramToContent(150);
      const curZoom = getZoom();
      onZoomChange(
        Math.round((Number.isFinite(curZoom) ? Math.max(0.1, curZoom) : 1) * 100)
      );
    }, 40);
    return () => clearTimeout(timer);
  }, [activeDiagram.id]); // eslint-disable-line react-hooks/exhaustive-deps

  // 定位并居中聚焦指定节点（每个 focusNodeRequest nonce 仅处理一次）
  useEffect(() => {
    if (!focusNodeRequest) return;
    if (focusNodeRequest.nonce === handledFocusNonceRef.current) return;
    const target = activeDiagram.nodes.find(
      (n) => n.id === focusNodeRequest.nodeId
    );
    if (
      target &&
      Number.isFinite(target.x) &&
      Number.isFinite(target.y) &&
      Number.isFinite(target.w) &&
      Number.isFinite(target.h)
    ) {
      handledFocusNonceRef.current = focusNodeRequest.nonce;
      const curZoom = getZoom();
      const safeZoom = Number.isFinite(curZoom)
        ? Math.max(0.1, Math.max(curZoom, 0.9))
        : 0.9;
      void setCenter(target.x + target.w / 2, target.y + target.h / 2, {
        zoom: safeZoom,
        duration: 240,
      });
    }
  }, [focusNodeRequest, activeDiagram.nodes, setCenter, getZoom]);

  // 取消连线工具时清掉待连线起点
  useEffect(() => {
    if (!activeTool || activeTool.mode !== "edge") {
      setPendingLinkSourceNodeId(null);
    }
  }, [activeTool]);

  const onNodesChange = useCallback(
    (changes: NodeChange<ModelingFlowNode>[]) => {
      setFlowNodes((prev) => {
        if (activeDiagram.kind !== "sequence") {
          return applyNodeChanges(changes, prev);
        }
        const origById = new Map(activeDiagram.nodes.map((n) => [n.id, n]));
        // 时序图普通生命线仅允许水平移动，垂直坐标 Y 锁死在原始高度
        const lockedChanges = changes.map((change) => {
          if (change.type === "position" && change.position) {
            const orig = origById.get(change.id);
            if (
              orig &&
              orig.node_type.toLowerCase() === "lifeline" &&
              !createdLifelineIds.has(orig.id)
            ) {
              return {
                ...change,
                position: {
                  ...change.position,
                  y: orig.y,
                },
              };
            }
          }
          return change;
        });
        return applyNodeChanges(lockedChanges, prev);
      });
    },
    [activeDiagram.kind, activeDiagram.nodes, createdLifelineIds]
  );

  const handleNodeDragStop: OnNodeDrag<ModelingFlowNode> = useCallback(
    (_ev, node, draggedNodes) => {
      const targets =
        draggedNodes && draggedNodes.length > 0 ? draggedNodes : [node];
      const updates: NodeMoveUpdate[] = [];
      for (const item of targets) {
        const orig = activeDiagram.nodes.find((n) => n.id === item.id);
        if (!orig) continue;
        const isLockedLifeline =
          activeDiagram.kind === "sequence" &&
          orig.node_type.toLowerCase() === "lifeline" &&
          !createdLifelineIds.has(orig.id);
        const nx = Math.round(item.position.x);
        const ny = isLockedLifeline ? orig.y : Math.round(item.position.y);
        if (Math.abs(nx - orig.x) < 1 && Math.abs(ny - orig.y) < 1) {
          continue;
        }
        updates.push({ node_id: item.id, x: nx, y: ny });
      }
      if (updates.length > 0) {
        void onMoveNodes(activeDiagram.id, updates);
      }
    },
    [
      activeDiagram.id,
      activeDiagram.kind,
      activeDiagram.nodes,
      createdLifelineIds,
      onMoveNodes,
    ]
  );

  const createEdgeBetweenNodes = useCallback(
    async (params: {
      sourceNodeId: string;
      targetNodeId: string;
      sourceHandle?: string | null;
      targetHandle?: string | null;
      kind: RelationKind;
      label?: string;
      navigableTarget?: boolean;
      stereotype?: string;
      sequenceY?: number | null;
    }) => {
      const {
        sourceNodeId,
        targetNodeId,
        sourceHandle,
        targetHandle,
        kind,
        label: customLabel,
        navigableTarget,
        stereotype,
        sequenceY,
      } = params;
      const srcNode = activeDiagram.nodes.find((n) => n.id === sourceNodeId);
      const tgtNode = activeDiagram.nodes.find((n) => n.id === targetNodeId);
      if (!srcNode || !tgtNode) return;

      const ops: BatchOp[] = [];
      let relRef: string | null = null;
      const label = customLabel ?? defaultEdgeLabelForKind(kind);
      const isSequenceMsg =
        activeDiagram.kind === "sequence" && kind !== "note-link";

      let msgY: number | null = null;
      if (isSequenceMsg) {
        const minHeadFloor = Math.max(srcNode.y, tgtNode.y) + 48;
        const baseY =
          sequenceY != null
            ? Math.round(sequenceY)
            : Math.max(
                140,
                activeDiagram.edges.reduce(
                  (maxY, e) => Math.max(maxY, e.y_offset ?? 0),
                  0
                ) + 42
              );
        msgY = Math.max(baseY, minHeadFloor);
      }

      if (srcNode.element_id && tgtNode.element_id) {
        relRef = "$rel_new";
        const isEr =
          kind === "er-identifying" || kind === "er-non-identifying";
        ops.push({
          op: "upsert_relation",
          ref_id: relRef,
          kind,
          name: label,
          source_id: srcNode.element_id,
          target_id: tgtNode.element_id,
          stereotype: stereotype ?? null,
          source_end: isEr ? { cardinality: "one", multiplicity: "1" } : {},
          target_end: isEr
            ? {
                cardinality:
                  kind === "er-identifying" ? "one-many" : "zero-many",
                multiplicity: kind === "er-identifying" ? "1..*" : "0..*",
                ...(navigableTarget !== undefined
                  ? { navigable: navigableTarget }
                  : {}),
              }
            : navigableTarget !== undefined
              ? { navigable: navigableTarget }
              : {},
        });
      }

      ops.push({
        op: "add_edge_presentation",
        diagram_id: activeDiagram.id,
        relation_id: relRef,
        kind,
        source_node_id: srcNode.id,
        target_node_id: tgtNode.id,
        source_handle: sourceHandle ?? null,
        target_handle: targetHandle ?? null,
        label,
        ...(msgY != null ? { y_offset: msgY } : {}),
        style:
          kind === "er-link"
            ? "straight"
            : activeDiagram.kind === "class" ||
                activeDiagram.kind === "entity-relationship" ||
                activeDiagram.kind === "component" ||
                activeDiagram.kind === "deployment"
              ? "orthogonal"
              : "straight",
      });

      // 时序图消息联动：处理 «create» 头框下移与未销毁生命线自动拉长
      if (isSequenceMsg && msgY != null) {
        const nodePatchMap = new Map<string, { y?: number; h?: number }>();
        const isCreateMsg =
          stereotype === "create" || label.includes("«create»");

        let effectiveTgtY = tgtNode.y;
        if (isCreateMsg && srcNode.id !== tgtNode.id) {
          effectiveTgtY = Math.max(30, msgY - 20);
          nodePatchMap.set(tgtNode.id, { y: effectiveTgtY });
        }

        for (const node of activeDiagram.nodes) {
          if (node.node_type.toLowerCase() !== "lifeline") continue;
          const alreadyDestroyed =
            sequenceLifelineStates.destroyedAtOffsetByNodeId[node.id] != null;
          if (alreadyDestroyed) continue;
          const effY =
            node.id === tgtNode.id && isCreateMsg ? effectiveTgtY : node.y;
          if (msgY + 72 > effY + node.h) {
            const prevPatch = nodePatchMap.get(node.id) ?? {};
            nodePatchMap.set(node.id, {
              ...prevPatch,
              h: Math.round(msgY + 72 - effY),
            });
          }
        }

        for (const [nodeId, patch] of nodePatchMap.entries()) {
          ops.push({
            op: "update_node_presentation",
            diagram_id: activeDiagram.id,
            node_id: nodeId,
            ...patch,
          });
        }
      }

      await onCommitBatch(`创建连线 (${kind})`, ops);
    },
    [
      activeDiagram,
      onCommitBatch,
      sequenceLifelineStates.destroyedAtOffsetByNodeId,
    ]
  );

  const openRelationPickerForNodes = useCallback(
    (params: {
      sourceNodeId: string;
      targetNodeId: string;
      sourceHandle?: string | null;
      targetHandle?: string | null;
      clientX?: number;
      clientY?: number;
      sequenceY?: number | null;
    }) => {
      const sourceNode =
        activeDiagram.nodes.find((n) => n.id === params.sourceNodeId) ?? null;
      const targetNode =
        activeDiagram.nodes.find((n) => n.id === params.targetNodeId) ?? null;
      if (!sourceNode || !targetNode) return;

      const sourceElement = sourceNode.element_id
        ? (project.elements[sourceNode.element_id] ?? null)
        : null;
      const targetElement = targetNode.element_id
        ? (project.elements[targetNode.element_id] ?? null)
        : null;

      const options = getValidRelationsForConnection({
        diagramKind: activeDiagram.kind,
        sourceElement,
        sourceNode,
        targetElement,
        targetNode,
      });
      if (options.length === 0) {
        showBriefNotice("当前图元之间不支持直接建立语义连线");
        return;
      }

      const srcNt = sourceNode.node_type.toLowerCase();
      const tgtNt = targetNode.node_type.toLowerCase();
      const hasNoteOrText =
        sourceElement?.kind === "note" ||
        sourceElement?.kind === "text" ||
        targetElement?.kind === "note" ||
        targetElement?.kind === "text" ||
        srcNt === "note" ||
        srcNt === "text" ||
        tgtNt === "note" ||
        tgtNt === "text";

      const isErAttrEndpoint =
        activeDiagram.kind === "entity-relationship" &&
        !hasNoteOrText &&
        (sourceElement?.kind === "er_attribute" ||
          targetElement?.kind === "er_attribute" ||
          srcNt.includes("er-attribute") ||
          srcNt.includes("er_attribute") ||
          tgtNt.includes("er-attribute") ||
          tgtNt.includes("er_attribute"));

      // ER 图中若有一端为概念属性椭圆（er_attribute），合法关系唯一为 er-link，直接一步建线免弹窗
      if (
        activeDiagram.kind === "entity-relationship" &&
        !hasNoteOrText &&
        (isErAttrEndpoint ||
          (options.length === 1 && options[0].kind === "er-link"))
      ) {
        const erOpt = options.find((o) => o.kind === "er-link");
        void createEdgeBetweenNodes({
          sourceNodeId: params.sourceNodeId,
          targetNodeId: params.targetNodeId,
          sourceHandle: params.sourceHandle,
          targetHandle: params.targetHandle,
          kind: "er-link",
          label: erOpt?.defaultLabel ?? "",
          navigableTarget: erOpt?.navigableTarget,
          stereotype: erOpt?.stereotype,
          sequenceY: params.sequenceY,
        });
        return;
      }

      const rawX = params.clientX ?? lastPointerPosRef.current.x;
      const rawY = params.clientY ?? lastPointerPosRef.current.y;
      const clampedX = Math.max(12, Math.min(window.innerWidth - 280, rawX));
      const clampedY = Math.max(12, Math.min(window.innerHeight - 340, rawY));

      setPendingConnectionPicker({
        x: clampedX,
        y: clampedY,
        sourceNodeId: params.sourceNodeId,
        targetNodeId: params.targetNodeId,
        sourceHandle: params.sourceHandle ?? null,
        targetHandle: params.targetHandle ?? null,
        sourceTitle: sourceElement
          ? resolveDisplayName(sourceElement.name, sourceElement.logical_name, namingMode)
          : (sourceNode.custom_title ?? "源图元"),
        targetTitle: targetElement
          ? resolveDisplayName(targetElement.name, targetElement.logical_name, namingMode)
          : (targetNode.custom_title ?? "目标图元"),
        options,
        sequenceY: params.sequenceY ?? null,
      });
    },
    [
      activeDiagram.kind,
      activeDiagram.nodes,
      createEdgeBetweenNodes,
      namingMode,
      project.elements,
      showBriefNotice,
    ]
  );

  const handleConnectStart: OnConnectStart = useCallback(
    (ev) => {
      const clientX =
        "touches" in ev
          ? (ev.touches[0]?.clientX ?? lastPointerPosRef.current.x)
          : ev.clientX;
      const clientY =
        "touches" in ev
          ? (ev.touches[0]?.clientY ?? lastPointerPosRef.current.y)
          : ev.clientY;
      const flowPos = screenToFlowPosition({ x: clientX, y: clientY });
      connectStartYRef.current = flowPos.y;
    },
    [screenToFlowPosition]
  );

  const handleConnect = useCallback(
    (conn: Connection) => {
      if (!conn.source || !conn.target) return;
      const capturedY = connectStartYRef.current;
      connectStartYRef.current = null;

      if (activeTool?.mode === "edge" && activeTool.edgeKind) {
        if (activeTool.edgeKind !== "note-link") {
          const sourceNode =
            activeDiagram.nodes.find((n) => n.id === conn.source) ?? null;
          const targetNode =
            activeDiagram.nodes.find((n) => n.id === conn.target) ?? null;
          const sourceElement = sourceNode?.element_id
            ? (project.elements[sourceNode.element_id] ?? null)
            : null;
          const targetElement = targetNode?.element_id
            ? (project.elements[targetNode.element_id] ?? null)
            : null;
          const validOpts = getValidRelationsForConnection({
            diagramKind: activeDiagram.kind,
            sourceElement,
            sourceNode,
            targetElement,
            targetNode,
          });
          if (validOpts.length === 0) {
            showBriefNotice("当前图元之间不支持直接建立语义连线");
            return;
          }
        }
        void createEdgeBetweenNodes({
          sourceNodeId: conn.source,
          targetNodeId: conn.target,
          sourceHandle: conn.sourceHandle,
          targetHandle: conn.targetHandle,
          kind: activeTool.edgeKind,
          label: activeTool.defaultEdgeLabel,
          navigableTarget: activeTool.navigableTarget,
          stereotype: activeTool.stereotype,
          sequenceY: capturedY,
        });
        return;
      }

      openRelationPickerForNodes({
        sourceNodeId: conn.source,
        targetNodeId: conn.target,
        sourceHandle: conn.sourceHandle,
        targetHandle: conn.targetHandle,
        sequenceY: capturedY,
      });
    },
    [
      activeDiagram.kind,
      activeDiagram.nodes,
      activeTool,
      createEdgeBetweenNodes,
      openRelationPickerForNodes,
      project.elements,
      showBriefNotice,
    ]
  );

  const handleReconnect: OnReconnect<ModelingFlowEdge> = useCallback(
    (oldEdge, newConn) => {
      if (!newConn.source || !newConn.target) return;
      void onCommitBatch("重连线端点", [
        {
          op: "update_edge_presentation",
          diagram_id: activeDiagram.id,
          edge_id: oldEdge.id,
          source_node_id: newConn.source,
          target_node_id: newConn.target,
          source_handle: newConn.sourceHandle ?? null,
          target_handle: newConn.targetHandle ?? null,
        },
      ]);
    },
    [activeDiagram.id, onCommitBatch]
  );

  const placeToolAtFlowPos = useCallback(
    (tool: ToolboxItem, flowPos: { x: number; y: number }, clearTool: boolean) => {
      const w = tool.defaultW ?? (tool.mode === "package" ? 240 : 180);
      const h = tool.defaultH ?? (tool.mode === "package" ? 160 : 100);
      const x = Math.max(10, Math.round(flowPos.x - w / 2));
      const y = Math.max(10, Math.round(flowPos.y - h / 2));
      const seqHint = project.next_seq;

      if (tool.mode === "package") {
        const pkgName = `${tool.defaultName ?? "新包"}${seqHint}`;
        const ops: BatchOp[] = [
          ...buildCreatePackageOps(
            pkgName,
            activeDiagram.owner_package_id ?? null
          ),
          {
            op: "add_node_presentation",
            diagram_id: activeDiagram.id,
            element_id: null,
            custom_title: pkgName,
            node_type: "package",
            x,
            y,
            w,
            h,
            pinned: true,
          },
        ];
        void onCommitBatch(`新建包容器 ${pkgName}`, ops).then(() => {
          if (clearTool) onCancelTool();
        });
        return;
      }

      if (!tool.nodeType) return;
      const ops: BatchOp[] = [];
      let elRef: string | null = null;

      if (tool.semanticKind) {
        elRef = "$el_new";
        const pkgId =
          activeDiagram.owner_package_id ??
          project.packages[0]?.id ??
          null;
        const baseName =
          tool.semanticKind === "table"
            ? `t_entity_${seqHint}`
            : tool.semanticKind === "er_entity" ||
                tool.semanticKind === "er_attribute" ||
                tool.semanticKind === "er_relationship"
              ? `${tool.defaultName ?? tool.label}${seqHint}`
              : tool.semanticKind === "class" ||
                  tool.semanticKind === "interface" ||
                  tool.semanticKind === "service" ||
                  tool.semanticKind === "enum" ||
                  tool.semanticKind === "component" ||
                  tool.semanticKind === "node"
                ? `${tool.defaultName ?? "Element"}${seqHint}`
                : tool.defaultName ?? tool.label;

        ops.push({
          op: "upsert_element",
          ref_id: elRef,
          kind: tool.semanticKind,
          name: baseName,
          logical_name:
            tool.semanticKind === "table"
              ? "新建数据表"
              : tool.semanticKind === "er_entity"
                ? baseName
                : null,
          package_id: pkgId,
          code:
            tool.semanticKind === "process"
              ? `P${seqHint}`
              : tool.semanticKind === "data_store"
                ? `D${seqHint}`
                : null,
          stereotypes: tool.stereotype ? [tool.stereotype] : [],
          description: "画布交互新建语义元素",
          columns:
            tool.semanticKind === "table"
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
          enum_literals:
            tool.semanticKind === "enum"
              ? ["INIT", "ACTIVE", "CLOSED"]
              : [],
          state_behaviors:
            tool.semanticKind === "state" ? { entry: "onEnter()" } : null,
        });
      }

      ops.push({
        op: "add_node_presentation",
        diagram_id: activeDiagram.id,
        element_id: elRef,
        custom_title: elRef ? null : tool.defaultName ?? tool.label,
        custom_guard:
          tool.nodeType === "combined-fragment" ? "[条件成立]" : null,
        custom_else:
          tool.nodeType === "combined-fragment" ? "[否则]" : null,
        node_type: tool.nodeType,
        x,
        y,
        w,
        h,
        pinned: true,
      });

      void onCommitBatch(`放置图元 ${tool.label}`, ops).then(() => {
        if (clearTool) onCancelTool();
      });
    },
    [
      activeDiagram.id,
      activeDiagram.owner_package_id,
      onCancelTool,
      onCommitBatch,
      project.next_seq,
      project.packages,
    ]
  );

  const handlePaneClick = useCallback(
    (ev: ReactMouseEvent) => {
      closeAllFloatingMenus();
      setQuickEditNodeId(null);
      setEdgeLabelEdit(null);
      setPendingConnectionPicker(null);

      if (
        activeTool &&
        (activeTool.mode === "node" || activeTool.mode === "package")
      ) {
        const flowPos = screenToFlowPosition({ x: ev.clientX, y: ev.clientY });
        placeToolAtFlowPos(activeTool, flowPos, true);
        return;
      }

      onSelect({ type: "none" });
    },
    [
      activeTool,
      closeAllFloatingMenus,
      onSelect,
      placeToolAtFlowPos,
      screenToFlowPosition,
    ]
  );

  const handlePaneContextMenu = useCallback(
    (ev: ReactMouseEvent | MouseEvent) => {
      ev.preventDefault();
      closeAllFloatingMenus();
      setQuickEditNodeId(null);
      setEdgeLabelEdit(null);
      const flowPos = screenToFlowPosition({ x: ev.clientX, y: ev.clientY });
      setPaneContextMenu({
        x: Math.min(window.innerWidth - 230, ev.clientX),
        y: Math.min(window.innerHeight - 260, ev.clientY),
        flowX: flowPos.x,
        flowY: flowPos.y,
      });
    },
    [closeAllFloatingMenus, screenToFlowPosition]
  );

  const handleNodeClick = useCallback(
    (ev: ReactMouseEvent, node: ModelingFlowNode) => {
      closeAllFloatingMenus();
      setEdgeLabelEdit(null);

      if (activeTool?.mode === "edge" && activeTool.edgeKind) {
        if (!pendingLinkSourceNodeId) {
          setPendingLinkSourceNodeId(node.id);
          return;
        }
        const srcId = pendingLinkSourceNodeId;
        setPendingLinkSourceNodeId(null);
        if (activeTool.edgeKind !== "note-link") {
          const sourceNode =
            activeDiagram.nodes.find((n) => n.id === srcId) ?? null;
          const targetNode =
            activeDiagram.nodes.find((n) => n.id === node.id) ?? null;
          const sourceElement = sourceNode?.element_id
            ? (project.elements[sourceNode.element_id] ?? null)
            : null;
          const targetElement = targetNode?.element_id
            ? (project.elements[targetNode.element_id] ?? null)
            : null;
          const validOpts = getValidRelationsForConnection({
            diagramKind: activeDiagram.kind,
            sourceElement,
            sourceNode,
            targetElement,
            targetNode,
          });
          if (validOpts.length === 0) {
            showBriefNotice("当前图元之间不支持直接建立语义连线");
            return;
          }
        }
        void createEdgeBetweenNodes({
          sourceNodeId: srcId,
          targetNodeId: node.id,
          kind: activeTool.edgeKind,
          label: activeTool.defaultEdgeLabel,
          navigableTarget: activeTool.navigableTarget,
          stereotype: activeTool.stereotype,
        }).then(() => onCancelTool());
        return;
      }

      if (pendingLinkSourceNodeId) {
        const srcId = pendingLinkSourceNodeId;
        setPendingLinkSourceNodeId(null);
        openRelationPickerForNodes({
          sourceNodeId: srcId,
          targetNodeId: node.id,
          clientX: ev.clientX,
          clientY: ev.clientY,
        });
        return;
      }

      const pres = node.data.presentation;
      onSelect({
        type: "node",
        nodeId: pres.id,
        elementId: pres.element_id ?? null,
      });
    },
    [
      activeDiagram.kind,
      activeDiagram.nodes,
      activeTool,
      closeAllFloatingMenus,
      createEdgeBetweenNodes,
      onCancelTool,
      onSelect,
      openRelationPickerForNodes,
      pendingLinkSourceNodeId,
      project.elements,
      showBriefNotice,
    ]
  );

  const handleNodeDoubleClick = useCallback(
    (ev: ReactMouseEvent, node: ModelingFlowNode) => {
      ev.stopPropagation();
      if (activeTool) return;
      const vpRect = viewportRef.current?.getBoundingClientRect();
      const left = vpRect
        ? Math.max(12, Math.min(vpRect.width - 350, ev.clientX - vpRect.left - 80))
        : 80;
      const top = vpRect
        ? Math.max(12, Math.min(vpRect.height - 100, ev.clientY - vpRect.top - 50))
        : 80;
      setQuickEditPos({ left, top });
      setQuickEditNodeId(node.id);
    },
    [activeTool]
  );

  const handleNodeContextMenu = useCallback(
    (ev: ReactMouseEvent, node: ModelingFlowNode) => {
      ev.preventDefault();
      ev.stopPropagation();
      closeAllFloatingMenus();
      const pres = node.data.presentation;
      onSelect({
        type: "node",
        nodeId: pres.id,
        elementId: pres.element_id ?? null,
      });
      setContextMenu({
        nodeId: node.id,
        x: Math.min(window.innerWidth - 230, ev.clientX),
        y: Math.min(window.innerHeight - 240, ev.clientY),
      });
    },
    [closeAllFloatingMenus, onSelect]
  );

  const handleEdgeClick = useCallback(
    (_ev: ReactMouseEvent, edge: ModelingFlowEdge) => {
      closeAllFloatingMenus();
      setQuickEditNodeId(null);
      setEdgeLabelEdit(null);
      const pres = edge.data?.presentation;
      onSelect({
        type: "edge",
        edgeId: edge.id,
        relationId: pres?.relation_id ?? null,
      });
    },
    [closeAllFloatingMenus, onSelect]
  );

  const handleEdgeDoubleClick = useCallback(
    (ev: ReactMouseEvent, edge: ModelingFlowEdge) => {
      ev.preventDefault();
      ev.stopPropagation();
      closeAllFloatingMenus();
      const pres = edge.data?.presentation;
      const rel = edge.data?.relation ?? null;
      onSelect({
        type: "edge",
        edgeId: edge.id,
        relationId: pres?.relation_id ?? null,
      });
      setEdgeLabelEdit({
        edgeId: edge.id,
        x: Math.max(12, Math.min(window.innerWidth - 260, ev.clientX - 110)),
        y: Math.max(12, Math.min(window.innerHeight - 90, ev.clientY - 24)),
        value: pres?.label ?? rel?.name ?? "",
      });
    },
    [closeAllFloatingMenus, onSelect]
  );

  const handleEdgeContextMenu = useCallback(
    (ev: ReactMouseEvent, edge: ModelingFlowEdge) => {
      ev.preventDefault();
      ev.stopPropagation();
      closeAllFloatingMenus();
      const pres = edge.data?.presentation;
      onSelect({
        type: "edge",
        edgeId: edge.id,
        relationId: pres?.relation_id ?? null,
      });
      setEdgeContextMenu({
        edgeId: edge.id,
        x: Math.min(window.innerWidth - 230, ev.clientX),
        y: Math.min(window.innerHeight - 230, ev.clientY),
      });
    },
    [closeAllFloatingMenus, onSelect]
  );

  const handleDragOver = useCallback((ev: DragEvent<HTMLDivElement>) => {
    if (ev.dataTransfer.types.includes("application/x-astahrust-element-id")) {
      ev.preventDefault();
      ev.dataTransfer.dropEffect = "copy";
    }
  }, []);

  const handleDrop = useCallback(
    (ev: DragEvent<HTMLDivElement>) => {
      const elementId = ev.dataTransfer.getData(
        "application/x-astahrust-element-id"
      );
      if (!elementId) return;
      ev.preventDefault();
      const element = project.elements[elementId];
      if (!element) return;

      const flowPos = screenToFlowPosition({ x: ev.clientX, y: ev.clientY });
      const ops = buildProjectExistingElementToDiagramOps({
        diagram: activeDiagram,
        element,
        x: Math.max(10, flowPos.x - 90),
        y: Math.max(10, flowPos.y - 50),
      });

      void onCommitBatch(`投影元素 ${element.name} 至当前图`, ops).then(() => {
        onNotify(`已将「${element.name}」投影至当前画布`);
      });
    },
    [
      activeDiagram,
      onCommitBatch,
      onNotify,
      project.elements,
      screenToFlowPosition,
    ]
  );

  const handleCanvasMouseMove = useCallback((ev: ReactMouseEvent<HTMLDivElement>) => {
    lastPointerPosRef.current = { x: ev.clientX, y: ev.clientY };
  }, []);

  const quickEditNode: NodePresentation | null = quickEditNodeId
    ? (activeDiagram.nodes.find((n) => n.id === quickEditNodeId) ?? null)
    : null;
  const quickEditElement = quickEditNode?.element_id
    ? (project.elements[quickEditNode.element_id] ?? null)
    : null;

  const resolveGapActionsForElement = useCallback(
    (el: SemanticElement | null) => {
      if (!el) return [];
      const info = gapVisualMap[el.id];
      if (!info || info.status === "none") return [];

      const actions: Array<{
        key: string;
        label: string;
        primary?: boolean;
        title?: string;
        onClick: () => void;
      }> = [];

      if (el.tags?.gap_role === "aligned_code_pkg") {
        const sub = info.subdomain ?? el.tags?.subdomain ?? "";
        const subDiagId =
          info.counterpartDiagramId ?? findSubdomainDiagramId(project, el, sub);
        if (subDiagId) {
          actions.push({
            key: "open_subdomain",
            label: "↳ 看子域图",
            primary: true,
            title: "打开子域详图",
            onClick: () => onActivateDiagram(subDiagId),
          });
        }
        return actions;
      }

      if (info.status === "unimplemented") {
        if (onCopyContract) {
          actions.push({
            key: "copy_contract",
            label: "复制契约",
            primary: true,
            title: "复制待开发契约 Markdown",
            onClick: () => void onCopyContract(el.id),
          });
        }
      } else if (info.status === "aligned" || info.status === "drift") {
        const isRev = isReversedElement(project, el);
        const targetDiagId = info.counterpartDiagramId;
        const targetElId = info.counterpartElementId ?? null;
        actions.push({
          key: isRev ? "jump_design" : "jump_code",
          label: isRev ? "⇄ 看设计图" : "⇄ 看代码图",
          title: targetDiagId
            ? isRev
              ? "跳转到对侧正向设计图"
              : "跳转到对侧逆向代码图"
            : "对侧元素尚未投影至画布",
          onClick: () => {
            if (targetDiagId) {
              onActivateDiagram(targetDiagId, targetElId);
            } else {
              onNotify(
                isRev
                  ? "对侧正向设计元素尚未投影至画布"
                  : "对侧逆向元素尚未投影至画布"
              );
            }
          },
        });
      } else if (info.status === "shadow") {
        if (onPromoteShadow) {
          actions.push({
            key: "promote_shadow",
            label: "＋ 纳管进设计",
            primary: true,
            title: "纳管进正向设计",
            onClick: () => void onPromoteShadow([el.id], el.name),
          });
        }
      } else if (info.status === "shadow_hub") {
        const sub = info.subdomain ?? el.tags?.subdomain ?? "";
        const domainIds = gapReport.shadow_code_items
          .filter((it) => it.subdomain === sub)
          .map((it) => it.reversed_element_id);
        if (onPromoteShadow && domainIds.length > 0) {
          actions.push({
            key: "promote_domain",
            label: "＋ 整域纳管",
            primary: true,
            title: `纳管 ${sub} 域 (${domainIds.length} 项)`,
            onClick: () =>
              void onPromoteShadow(domainIds, `${sub} 域 (${domainIds.length} 项)`),
          });
        }
        const subDiagId =
          info.counterpartDiagramId ?? findSubdomainDiagramId(project, el, sub);
        if (subDiagId) {
          actions.push({
            key: "open_subdomain",
            label: "↳ 看子域图",
            title: "打开子域详图",
            onClick: () => onActivateDiagram(subDiagId),
          });
        }
      } else if (info.status === "unimplemented_hub") {
        const detailDiagId =
          info.counterpartDiagramId ??
          findUnimplementedDetailDiagramId(project, el, activeDiagram.id);
        if (detailDiagId) {
          actions.push({
            key: "expand_unimpl",
            label: "↳ 展开全部缺口",
            primary: true,
            title: "打开未编码缺口详情图",
            onClick: () => onActivateDiagram(detailDiagId),
          });
        }
      }

      return actions;
    },
    [
      gapVisualMap,
      onCopyContract,
      project,
      onActivateDiagram,
      onNotify,
      onPromoteShadow,
      gapReport.shadow_code_items,
      activeDiagram.id,
    ]
  );

  const selectedSingleCount = flowNodes.filter((n) => n.selected).length;
  const selectedCanvasElement =
    selection.type === "node" && selectedSingleCount <= 1
      ? (() => {
          const nd = activeDiagram.nodes.find((n) => n.id === selection.nodeId);
          return nd?.element_id ? (project.elements[nd.element_id] ?? null) : null;
        })()
      : null;
  const selectedGapActions = useMemo(
    () => resolveGapActionsForElement(selectedCanvasElement),
    [resolveGapActionsForElement, selectedCanvasElement]
  );

  const ctxNode = contextMenu
    ? (activeDiagram.nodes.find((n) => n.id === contextMenu.nodeId) ?? null)
    : null;
  const ctxElement = ctxNode?.element_id
    ? (project.elements[ctxNode.element_id] ?? null)
    : null;
  const ctxChildDiags = ctxNode?.element_id
    ? getChildDiagramsOfElement(project, ctxNode.element_id)
    : [];
  const ctxGapActions = useMemo(
    () => resolveGapActionsForElement(ctxElement),
    [resolveGapActionsForElement, ctxElement]
  );

  const ctxEdge = edgeContextMenu
    ? (activeDiagram.edges.find((e) => e.id === edgeContextMenu.edgeId) ?? null)
    : null;
  const ctxRelation = ctxEdge?.relation_id
    ? (project.relations[ctxEdge.relation_id] ?? null)
    : null;

  const paneCoreTools = useMemo(() => {
    const groups = getToolboxGroupsForDiagram(activeDiagram.kind);
    return groups.common.filter((t) => t.mode === "node").slice(0, 3);
  }, [activeDiagram.kind]);

  const commitEdgeLabelEdit = useCallback(() => {
    if (!edgeLabelEdit) return;
    const targetEdge = activeDiagram.edges.find(
      (e) => e.id === edgeLabelEdit.edgeId
    );
    if (!targetEdge) {
      setEdgeLabelEdit(null);
      return;
    }
    const nextLabel = edgeLabelEdit.value.trim();
    const ops: BatchOp[] = [
      {
        op: "update_edge_presentation",
        diagram_id: activeDiagram.id,
        edge_id: targetEdge.id,
        label: nextLabel,
      },
    ];
    if (targetEdge.relation_id && project.relations[targetEdge.relation_id]) {
      const rel = project.relations[targetEdge.relation_id];
      ops.push({
        op: "upsert_relation",
        id: rel.id,
        kind: rel.kind,
        name: nextLabel,
        source_id: rel.source_id,
        target_id: rel.target_id,
        stereotype: rel.stereotype ?? null,
        guard: rel.guard ?? null,
        effect: rel.effect ?? null,
        source_end: rel.source_end,
        target_end: rel.target_end,
      });
    }
    setEdgeLabelEdit(null);
    void onCommitBatch("修改连线标签", ops);
  }, [activeDiagram.edges, activeDiagram.id, edgeLabelEdit, onCommitBatch, project.relations]);

  const connectionLineComponent = useCallback(
    (props: ConnectionLineComponentProps<ModelingFlowNode>) => (
      <SequenceOrDefaultConnectionLine
        {...props}
        diagramKind={activeDiagram.kind}
      />
    ),
    [activeDiagram.kind]
  );

  return (
    <div
      ref={viewportRef}
      onMouseMove={handleCanvasMouseMove}
      className={`canvas-viewport${
        activeTool && (activeTool.mode === "node" || activeTool.mode === "package")
          ? " mode-place"
          : activeTool?.mode === "edge"
            ? " mode-edge"
            : ""
      }`}
    >
      {/* 挂载全局 UML 与 IE Crow's Foot SVG Marker 定义 */}
      <svg
        style={{
          position: "absolute",
          width: 0,
          height: 0,
          overflow: "hidden",
          pointerEvents: "none",
        }}
      >
        <defs>
          <marker
            id="mk-arrow"
            viewBox="0 0 12 12"
            refX="10"
            refY="6"
            markerWidth="8.5"
            markerHeight="8.5"
            orient="auto-start-reverse"
          >
            <path
              d="M 2 2.2 L 10 6 L 2 9.8"
              fill="none"
              stroke="context-stroke"
              strokeWidth="1.5"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </marker>
          <marker
            id="mk-filled-arrow"
            viewBox="0 0 12 12"
            refX="10"
            refY="6"
            markerWidth="8"
            markerHeight="8"
            orient="auto-start-reverse"
          >
            <path
              d="M 2 2 L 10 6 L 2 10 z"
              fill="context-stroke"
              stroke="context-stroke"
              strokeWidth="1"
            />
          </marker>
          <marker
            id="mk-gen"
            viewBox="0 0 14 14"
            refX="11.2"
            refY="7"
            markerWidth="10"
            markerHeight="10"
            orient="auto-start-reverse"
          >
            <path
              d="M 2 2 L 12 7 L 2 12 z"
              fill="var(--bg-canvas)"
              stroke="context-stroke"
              strokeWidth="1.5"
              strokeLinejoin="round"
            />
          </marker>
          <marker
            id="mk-comp"
            viewBox="0 0 16 12"
            refX="1.8"
            refY="6"
            markerWidth="11"
            markerHeight="8"
            orient="auto"
          >
            <path
              d="M 1.5 6 L 7.5 2 L 14 6 L 7.5 10 z"
              fill="context-stroke"
              stroke="context-stroke"
              strokeWidth="1"
            />
          </marker>
          <marker
            id="mk-agg"
            viewBox="0 0 16 12"
            refX="1.8"
            refY="6"
            markerWidth="11"
            markerHeight="8"
            orient="auto"
          >
            <path
              d="M 1.5 6 L 7.5 2 L 14 6 L 7.5 10 z"
              fill="var(--bg-canvas)"
              stroke="context-stroke"
              strokeWidth="1.4"
            />
          </marker>
          <marker
            id="mk-er-one"
            viewBox="0 0 14 14"
            refX="13"
            refY="7"
            markerWidth="10"
            markerHeight="10"
            orient="auto-start-reverse"
          >
            <path
              d="M 5 2 L 5 12 M 9 2 L 9 12"
              fill="none"
              stroke="context-stroke"
              strokeWidth="1.4"
            />
          </marker>
          <marker
            id="mk-er-zero-one"
            viewBox="0 0 18 14"
            refX="17"
            refY="7"
            markerWidth="12"
            markerHeight="10"
            orient="auto-start-reverse"
          >
            <circle
              cx="5"
              cy="7"
              r="3"
              fill="var(--bg-canvas)"
              stroke="context-stroke"
              strokeWidth="1.4"
            />
            <path
              d="M 12 2 L 12 12"
              fill="none"
              stroke="context-stroke"
              strokeWidth="1.4"
            />
          </marker>
          <marker
            id="mk-er-one-many"
            viewBox="0 0 18 14"
            refX="17"
            refY="7"
            markerWidth="12"
            markerHeight="10"
            orient="auto-start-reverse"
          >
            <path
              d="M 5 2 L 5 12 M 8 7 L 16 2 M 8 7 L 16 7 M 8 7 L 16 12"
              fill="none"
              stroke="context-stroke"
              strokeWidth="1.4"
              strokeLinecap="round"
            />
          </marker>
          <marker
            id="mk-er-zero-many"
            viewBox="0 0 20 14"
            refX="19"
            refY="7"
            markerWidth="13"
            markerHeight="10"
            orient="auto-start-reverse"
          >
            <circle
              cx="5"
              cy="7"
              r="3"
              fill="var(--bg-canvas)"
              stroke="context-stroke"
              strokeWidth="1.4"
            />
            <path
              d="M 10 7 L 18 2 M 10 7 L 18 7 M 10 7 L 18 12"
              fill="none"
              stroke="context-stroke"
              strokeWidth="1.4"
              strokeLinecap="round"
            />
          </marker>
        </defs>
      </svg>

      {/* 顶部画布 HUD：左侧情境子图面包屑 + 右侧快捷动作与模式胶囊（绝不互相遮挡） */}
      {(breadcrumbs.length > 1 ||
        activeDiagram.kind === "entity-relationship" ||
        activeDiagram.kind === "sequence" ||
        selectedGapActions.length > 0) && (
        <div className="canvas-top-hud">
          {breadcrumbs.length > 1 ? (
            <div className="hierarchy-breadcrumb">
              <button
                className="bc-link"
                onClick={() => onActivateDiagram(breadcrumbs[0].diagramId)}
              >
                {resolveDisplayName(project.name, project.logical_name, namingMode)}
              </button>
              {breadcrumbs.map((crumb, idx) => (
                <span
                  key={crumb.diagramId}
                  style={{ display: "inline-flex", alignItems: "center", gap: 4 }}
                >
                  <span style={{ color: "var(--text-muted)" }}>›</span>
                  {idx < breadcrumbs.length - 1 ? (
                    <>
                      <button
                        className="bc-link"
                        onClick={() => onActivateDiagram(crumb.diagramId)}
                      >
                        {resolveDisplayName(crumb.name, crumb.logicalName, namingMode)}
                      </button>
                      {breadcrumbs[idx + 1]?.ownerElementId &&
                        project.elements[breadcrumbs[idx + 1].ownerElementId!] && (
                          <>
                            <span style={{ color: "var(--text-muted)" }}>›</span>
                            <span
                              style={{
                                color: "var(--accent-text)",
                                fontWeight: 500,
                              }}
                            >
                              {resolveDisplayName(
                                project.elements[breadcrumbs[idx + 1].ownerElementId!].name,
                                project.elements[breadcrumbs[idx + 1].ownerElementId!]
                                  .logical_name,
                                namingMode
                              )}
                            </span>
                          </>
                        )}
                    </>
                  ) : (
                    <span className="bc-current">
                      {resolveDisplayName(crumb.name, crumb.logicalName, namingMode)}
                    </span>
                  )}
                </span>
              ))}
              {activeDiagram.parent_diagram_id && (
                <button
                  className="bc-back-btn"
                  onClick={() =>
                    onActivateDiagram(
                      activeDiagram.parent_diagram_id!,
                      activeDiagram.owner_element_id ?? null
                    )
                  }
                >
                  ↑ 返回父图
                </button>
              )}
            </div>
          ) : (
            <div />
          )}

          <div className="canvas-hud-right">
            {selectedGapActions.length > 0 && selectedCanvasElement && (
              <div className="canvas-gap-action-bar">
                <span className="canvas-gap-action-title">
                  {resolveDisplayName(
                    selectedCanvasElement.name,
                    selectedCanvasElement.logical_name,
                    namingMode
                  )}
                </span>
                {selectedGapActions.map((act) => (
                  <button
                    key={act.key}
                    type="button"
                    disabled={busy}
                    className={`qe-btn${act.primary ? " primary" : ""}`}
                    title={act.title}
                    onClick={act.onClick}
                  >
                    {act.label}
                  </button>
                ))}
              </div>
            )}

            {/* 顶部 ER 视图模式切换胶囊（概念 ER / 逻辑 ER / 物理 ER / 双名） */}
            {activeDiagram.kind === "entity-relationship" && (
              <div className="er-mode-capsule" title="切换 ER 图表示法与命名模式">
                {(
                  [
                    ["conceptual", "概念 ER (实体-属性-联系)"],
                    ["logical", "逻辑 ER (IE)"],
                    ["physical", "物理 ER"],
                    ["both", "双名"],
                  ] as Array<[ErDisplayMode, string]>
                ).map(([mode, label]) => (
                  <button
                    key={mode}
                    type="button"
                    disabled={busy}
                    className={`er-mode-btn${
                      effectiveErDisplayMode === mode ? " active" : ""
                    }`}
                    onClick={() => {
                      onExplicitErDisplayMode?.(activeDiagram.id);
                      void onCommitBatch(`切换 ER 显示模式为 ${label}`, [
                        {
                          op: "update_diagram",
                          id: activeDiagram.id,
                          er_display_mode: mode,
                        },
                      ]);
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>
            )}

            {/* 顶部时序图消息序号模式切换胶囊 */}
            {activeDiagram.kind === "sequence" && (
              <div className="er-mode-capsule" title="切换时序图消息序号格式">
                {(
                  [
                    ["hierarchical", "层级序号 (1.1)"],
                    ["flat", "顺序号 (1,2)"],
                    ["none", "无序号"],
                  ] as Array<[SequenceNumberingMode, string]>
                ).map(([mode, label]) => (
                  <button
                    key={mode}
                    type="button"
                    className={`er-mode-btn${
                      seqNumberingMode === mode ? " active" : ""
                    }`}
                    onClick={() => setSeqNumberingMode(mode)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {/* 顶部轻量操作拦截提示栏 */}
      {briefNotice && (
        <div className="place-banner brief-notice">
          <span>{briefNotice}</span>
        </div>
      )}

      {/* 放置 / 连线工具提示条 */}
      {activeTool && (
        <div className="place-banner">
          <span>
            {activeTool.mode === "node" || activeTool.mode === "package"
              ? `在画布空白处单击放置「${activeTool.label}」`
              : pendingLinkSourceNodeId
                ? `请点击目标节点完成「${activeTool.label}」`
                : `请依次点击源节点与目标节点创建「${activeTool.label}」（也可从任意锚点直接拖拽连线）`}
          </span>
          <button className="qe-btn" onClick={onCancelTool}>
            取消 (Esc)
          </button>
        </div>
      )}

      <ReactFlow
        nodes={flowNodes}
        edges={flowEdges}
        nodeTypes={nodeTypes}
        edgeTypes={edgeTypes}
        connectionMode={ConnectionMode.Loose}
        connectionLineComponent={connectionLineComponent}
        edgesReconnectable={false}
        onNodesChange={onNodesChange}
        onNodeDragStop={handleNodeDragStop}
        onConnectStart={handleConnectStart}
        onConnect={handleConnect}
        onReconnect={handleReconnect}
        onPaneClick={handlePaneClick}
        onPaneContextMenu={handlePaneContextMenu}
        onNodeClick={handleNodeClick}
        onNodeDoubleClick={handleNodeDoubleClick}
        onNodeContextMenu={handleNodeContextMenu}
        onEdgeClick={handleEdgeClick}
        onEdgeDoubleClick={handleEdgeDoubleClick}
        onEdgeContextMenu={handleEdgeContextMenu}
        onDragOver={handleDragOver}
        onDrop={handleDrop}
        onMoveEnd={(_ev, viewport) => {
          if (
            !Number.isFinite(viewport.x) ||
            !Number.isFinite(viewport.y) ||
            !Number.isFinite(viewport.zoom)
          ) {
            return;
          }
          const safeViewport: Viewport = {
            x: viewport.x,
            y: viewport.y,
            zoom: Math.max(0.1, viewport.zoom),
          };
          viewportByDiagramRef.current[activeDiagram.id] = safeViewport;
          onZoomChange(Math.round(safeViewport.zoom * 100));
        }}
        deleteKeyCode={null}
        minZoom={0.25}
        maxZoom={2.2}
        proOptions={{ hideAttribution: true }}
      >
        <Background
          variant={BackgroundVariant.Dots}
          gap={18}
          size={1}
          color="var(--grid-dot)"
        />
        {minimapOpen && (
          <MiniMap
            pannable
            zoomable
            style={{ bottom: 48, right: 12, width: 168, height: 112 }}
          />
        )}
      </ReactFlow>

      {/* 未激活特定线工具时拖拽连线松手弹出的智能关系选择器 */}
      {pendingConnectionPicker && (
        <RelationPickerPopup
          x={pendingConnectionPicker.x}
          y={pendingConnectionPicker.y}
          sourceTitle={pendingConnectionPicker.sourceTitle}
          targetTitle={pendingConnectionPicker.targetTitle}
          options={pendingConnectionPicker.options}
          onSelect={(option) => {
            const pending = pendingConnectionPicker;
            setPendingConnectionPicker(null);
            void createEdgeBetweenNodes({
              sourceNodeId: pending.sourceNodeId,
              targetNodeId: pending.targetNodeId,
              sourceHandle: pending.sourceHandle,
              targetHandle: pending.targetHandle,
              kind: option.kind,
              label: option.defaultLabel,
              navigableTarget: option.navigableTarget,
              stereotype: option.stereotype,
              sequenceY: pending.sequenceY,
            });
          }}
          onCancel={() => setPendingConnectionPicker(null)}
        />
      )}

      {/* 双击节点浮动 QuickEdit 条 */}
      <QuickEditBar
        open={quickEditNode !== null}
        diagramId={activeDiagram.id}
        node={quickEditNode}
        element={quickEditElement}
        namingMode={namingMode}
        position={quickEditPos}
        busy={busy}
        onClose={() => setQuickEditNodeId(null)}
        onCommitBatch={onCommitBatch}
        onError={onNotify}
      />

      {/* 双击连线或右键修改标签时的内联编辑浮层 */}
      {edgeLabelEdit && (
        <div
          className="edge-inline-editor"
          style={{
            position: "fixed",
            left: edgeLabelEdit.x,
            top: edgeLabelEdit.y,
            zIndex: 95,
          }}
          onClick={(ev) => ev.stopPropagation()}
        >
          <input
            autoFocus
            className="field-input"
            value={edgeLabelEdit.value}
            placeholder="输入连线标签..."
            onChange={(e) =>
              setEdgeLabelEdit((prev) =>
                prev ? { ...prev, value: e.target.value } : null
              )
            }
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                commitEdgeLabelEdit();
              } else if (e.key === "Escape") {
                e.preventDefault();
                setEdgeLabelEdit(null);
              }
            }}
          />
          <button className="qe-btn primary" onClick={commitEdgeLabelEdit}>
            确定
          </button>
          <button className="qe-btn" onClick={() => setEdgeLabelEdit(null)}>
            取消
          </button>
        </div>
      )}

      {/* 右下角浮动布局、三态透镜与缩放控制条 */}
      <div className="canvas-controls">
        <div className="float-pill">
          <div className="lens-seg" role="group" aria-label="画布视觉透镜">
            {(
              [
                ["off", "标准"],
                ["req", "需求"],
                ...(gapReport.summary.has_reversed_layer
                  ? ([["diff", "代码差距"]] as const)
                  : []),
              ] as Array<[CanvasLensMode, string]>
            ).map(([mode, label]) => (
              <button
                key={mode}
                type="button"
                className={`lens-seg-btn${lensMode === mode ? " active" : ""}`}
                onClick={() => onChangeLensMode(mode)}
              >
                {label}
              </button>
            ))}
          </div>
          <div className="divider-v" style={{ margin: "0 2px" }} />
          <button
            className="float-pill-btn"
            disabled={busy}
            onClick={() => void onRunLayout(activeDiagram.id, true)}
            title="增量自动布局（保留人工拖拽锁定节点）"
          >
            <Icon name="layout" size={12} />
            <span>整理布局</span>
          </button>
          <button
            className="float-pill-btn"
            disabled={busy}
            onClick={() => void onRunLayout(activeDiagram.id, false)}
            title="全图重新自动布局"
          >
            <span>重排</span>
          </button>
          <div className="divider-v" style={{ margin: "0 2px" }} />
          <button
            className="float-pill-btn"
            onClick={() => void zoomOut({ duration: 120 })}
            title="缩小"
          >
            −
          </button>
          <button
            className="float-pill-btn"
            onClick={() => void zoomIn({ duration: 120 })}
            title="放大"
          >
            +
          </button>
          <button
            className="float-pill-btn"
            onClick={() => void fitDiagramToContent(180)}
            title="适应画布内容"
          >
            适应
          </button>
          <div className="divider-v" style={{ margin: "0 2px" }} />
          <button
            className="float-pill-btn"
            onClick={() => setMinimapOpen((v) => !v)}
            title="显示/隐藏缩略图"
          >
            <Icon name="panelBottom" size={12} />
          </button>
        </div>
      </div>

      {/* 节点右键菜单 */}
      {contextMenu && ctxNode && (
        <div
          className="canvas-context-menu"
          style={{ left: contextMenu.x, top: contextMenu.y }}
          onClick={(ev) => ev.stopPropagation()}
        >
          {ctxGapActions.map((act) => (
            <button
              key={act.key}
              className={`qe-btn canvas-menu-item${act.primary ? " primary" : ""}`}
              disabled={busy}
              onClick={() => {
                setContextMenu(null);
                act.onClick();
              }}
            >
              {act.label}
            </button>
          ))}
          {ctxGapActions.length > 0 && <div className="menu-sep" />}
          {ctxChildDiags.map((sd) => (
            <button
              key={sd.id}
              className="qe-btn canvas-menu-item"
              onClick={() => {
                setContextMenu(null);
                onActivateDiagram(sd.id);
              }}
            >
              ↳ 下钻至：{formatInlineBilingualName(sd.name, sd.logical_name, namingMode)}
            </button>
          ))}
          <button
            className="qe-btn canvas-menu-item"
            onClick={() => {
              setContextMenu(null);
              setQuickEditPos({ left: 100, top: 80 });
              setQuickEditNodeId(ctxNode.id);
            }}
          >
            重命名 / QuickEdit
          </button>
          {ctxElement && (
            <button
              className="qe-btn canvas-menu-item"
              onClick={() => {
                setContextMenu(null);
                void onCommitBatch("切换隐藏 private 成员", [
                  buildNodeViewUpdateOp(activeDiagram.id, ctxNode, {
                    hide_private: !ctxNode.view.hide_private,
                  }),
                ]);
              }}
            >
              {ctxNode.view.hide_private
                ? "✓ 显示 private 成员"
                : "本图隐藏 private 成员"}
            </button>
          )}
          <div className="menu-sep" />
          <button
            className="qe-btn canvas-menu-item"
            onClick={() => {
              setContextMenu(null);
              void onCommitBatch("从当前图移除图元", [
                buildRemoveNodePresentationOp(activeDiagram.id, ctxNode.id),
              ]);
            }}
          >
            从当前图移除 (Delete)
          </button>
          {ctxElement && (
            <button
              className="qe-btn canvas-menu-item danger"
              onClick={() => {
                setContextMenu(null);
                void onCommitBatch(`彻底删除元素 ${ctxElement.name}`, [
                  buildDeleteElementOp(ctxElement.id),
                ]);
              }}
            >
              从模型库彻底删除 (Ctrl+Delete)
            </button>
          )}
        </div>
      )}

      {/* 画布空白处右键菜单 */}
      {paneContextMenu && (
        <div
          className="canvas-context-menu"
          style={{ left: paneContextMenu.x, top: paneContextMenu.y }}
          onClick={(ev) => ev.stopPropagation()}
        >
          {paneCoreTools.map((tool) => (
            <button
              key={tool.id}
              className="qe-btn canvas-menu-item"
              onClick={() => {
                const pos = { x: paneContextMenu.flowX, y: paneContextMenu.flowY };
                setPaneContextMenu(null);
                placeToolAtFlowPos(tool, pos, false);
              }}
            >
              + 新建 {tool.short}
            </button>
          ))}
          <button
            className="qe-btn canvas-menu-item"
            onClick={() => {
              const pos = { x: paneContextMenu.flowX, y: paneContextMenu.flowY };
              setPaneContextMenu(null);
              placeToolAtFlowPos(
                {
                  id: "ctx_pkg",
                  label: "子系统包",
                  short: "包",
                  icon: "package",
                  action: "place",
                  mode: "package",
                  nodeType: "package",
                  defaultName: "新包",
                  defaultW: 240,
                  defaultH: 160,
                },
                pos,
                false
              );
            }}
          >
            + 添加包容器 (Package)
          </button>
          <button
            className="qe-btn canvas-menu-item"
            onClick={() => {
              const pos = { x: paneContextMenu.flowX, y: paneContextMenu.flowY };
              setPaneContextMenu(null);
              placeToolAtFlowPos(
                {
                  id: "ctx_note",
                  label: "注释框",
                  short: "注释框",
                  icon: "note",
                  action: "place",
                  mode: "node",
                  nodeType: "note",
                  semanticKind: "note",
                  stereotype: "«note»",
                  defaultName: "说明备注",
                  defaultW: 180,
                  defaultH: 90,
                },
                pos,
                false
              );
            }}
          >
            + 添加注释 (Note)
          </button>
          <div className="menu-sep" />
          <button
            className="qe-btn canvas-menu-item"
            onClick={() => {
              setPaneContextMenu(null);
              void fitDiagramToContent(180);
            }}
          >
            自适应视口 (Fit View)
          </button>
          <button
            className="qe-btn canvas-menu-item"
            disabled={busy}
            onClick={() => {
              setPaneContextMenu(null);
              void onRunLayout(activeDiagram.id, true);
            }}
          >
            自动整理布局
          </button>
        </div>
      )}

      {/* 连线右键菜单 */}
      {edgeContextMenu && ctxEdge && (
        <div
          className="canvas-context-menu"
          style={{ left: edgeContextMenu.x, top: edgeContextMenu.y }}
          onClick={(ev) => ev.stopPropagation()}
        >
          <button
            className="qe-btn canvas-menu-item"
            onClick={() => {
              const pos = { x: edgeContextMenu.x, y: edgeContextMenu.y };
              setEdgeContextMenu(null);
              setEdgeLabelEdit({
                edgeId: ctxEdge.id,
                x: Math.max(12, Math.min(window.innerWidth - 260, pos.x)),
                y: Math.max(12, Math.min(window.innerHeight - 90, pos.y)),
                value: ctxEdge.label || ctxRelation?.name || "",
              });
            }}
          >
            修改连线标签
          </button>
          {ctxRelation && (
            <button
              className="qe-btn canvas-menu-item"
              onClick={() => {
                setEdgeContextMenu(null);
                const curNav =
                  ctxRelation.target_end.navigable ??
                  ctxEdge.kind !== "association";
                void onCommitBatch("切换目标端导航箭头", [
                  {
                    op: "upsert_relation",
                    id: ctxRelation.id,
                    kind: ctxRelation.kind,
                    name: ctxRelation.name,
                    source_id: ctxRelation.source_id,
                    target_id: ctxRelation.target_id,
                    stereotype: ctxRelation.stereotype ?? null,
                    guard: ctxRelation.guard ?? null,
                    effect: ctxRelation.effect ?? null,
                    source_end: ctxRelation.source_end,
                    target_end: {
                      ...ctxRelation.target_end,
                      navigable: !curNav,
                    },
                  },
                ]);
              }}
            >
              {(ctxRelation.target_end.navigable ??
              ctxEdge.kind !== "association")
                ? "切换目标端箭头：设为无箭头"
                : "切换目标端箭头：设为单向导航"}
            </button>
          )}
          <button
            className="qe-btn canvas-menu-item"
            onClick={() => {
              setEdgeContextMenu(null);
              const ops: BatchOp[] = [
                {
                  op: "update_edge_presentation",
                  diagram_id: activeDiagram.id,
                  edge_id: ctxEdge.id,
                  source_node_id: ctxEdge.target_node_id,
                  target_node_id: ctxEdge.source_node_id,
                  source_handle: ctxEdge.target_handle ?? null,
                  target_handle: ctxEdge.source_handle ?? null,
                  source_label: ctxEdge.target_label ?? null,
                  target_label: ctxEdge.source_label ?? null,
                },
              ];
              if (ctxRelation) {
                ops.push({
                  op: "upsert_relation",
                  id: ctxRelation.id,
                  kind: ctxRelation.kind,
                  name: ctxRelation.name,
                  source_id: ctxRelation.target_id,
                  target_id: ctxRelation.source_id,
                  stereotype: ctxRelation.stereotype ?? null,
                  guard: ctxRelation.guard ?? null,
                  effect: ctxRelation.effect ?? null,
                  source_end: ctxRelation.target_end,
                  target_end: ctxRelation.source_end,
                });
              }
              void onCommitBatch("反转连线方向", ops);
            }}
          >
            反转连线方向
          </button>
          <button
            className="qe-btn canvas-menu-item"
            onClick={() => {
              setEdgeContextMenu(null);
              void onCommitBatch("切换连线路由样式", [
                {
                  op: "update_edge_presentation",
                  diagram_id: activeDiagram.id,
                  edge_id: ctxEdge.id,
                  style:
                    ctxEdge.style === "straight" ? "orthogonal" : "straight",
                },
              ]);
            }}
          >
            {ctxEdge.style === "straight"
              ? "切换为正交折线路由"
              : "切换为直线路由"}
          </button>
          <div className="menu-sep" />
          <button
            className="qe-btn canvas-menu-item danger"
            onClick={() => {
              setEdgeContextMenu(null);
              void onCommitBatch("移除当前连线", [
                {
                  op: "remove_edge_presentation",
                  diagram_id: activeDiagram.id,
                  edge_id: ctxEdge.id,
                },
              ]);
            }}
          >
            删除连线 (Delete)
          </button>
        </div>
      )}

      {/* 多个子图快速选择浮层 */}
      {drillMenu && (
        <div
          className="canvas-context-menu"
          style={{ left: drillMenu.x, top: drillMenu.y, padding: 6 }}
        >
          <div
            style={{
              fontSize: 10.5,
              fontWeight: 600,
              color: "var(--text-muted)",
              marginBottom: 4,
            }}
          >
            选择下钻子图 ({drillMenu.diagrams.length})
          </div>
          {drillMenu.diagrams.map((sd) => (
            <button
              key={sd.id}
              className="qe-btn"
              style={{
                width: "100%",
                textAlign: "left",
                display: "flex",
                justifyContent: "space-between",
                marginBottom: 3,
              }}
              onClick={() => {
                setDrillMenu(null);
                onActivateDiagram(sd.id);
              }}
            >
              <span>{formatInlineBilingualName(sd.name, sd.logical_name, namingMode)}</span>
              <span className="kbd-hint">
                {getDiagramKindMeta(sd.kind).shortBadge}
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export interface DiagramTabsBarProps {
  project: ProjectDocument;
  openTabIds: string[];
  activeTabId: string;
  namingMode: NamingMode;
  busy: boolean;
  createDiagramModalRequest?: {
    nonce: number;
    ownerPackageId?: string | null;
    kind?: DiagramKind;
  } | null;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onCreateDiagram: (
    kind: DiagramKind,
    name: string,
    level: DiagramLevel,
    ownerPackageId?: string | null
  ) => Promise<void>;
}

type DiagramCategoryFilter =
  | "all"
  | "uml"
  | "data_flow"
  | "requirement_mind";

const CATEGORY_TABS: Array<{ key: DiagramCategoryFilter; label: string }> = [
  { key: "all", label: `全部 ${ALL_DIAGRAM_KINDS.length} 种` },
  {
    key: "uml",
    label: `UML 建模 (${ALL_DIAGRAM_KINDS.filter((k) => k.category === "uml").length})`,
  },
  {
    key: "data_flow",
    label: `ER / DFD (${ALL_DIAGRAM_KINDS.filter((k) => k.category === "data_flow").length})`,
  },
  {
    key: "requirement_mind",
    label: `需求 / 导图 / 矩阵 (${ALL_DIAGRAM_KINDS.filter((k) => k.category === "requirement_mind").length})`,
  },
];

export function DiagramTabsBar({
  project,
  openTabIds,
  activeTabId,
  namingMode,
  busy,
  createDiagramModalRequest,
  onSelectTab,
  onCloseTab,
  onCreateDiagram,
}: DiagramTabsBarProps) {
  const [newOpen, setNewOpen] = useState(false);
  const [categoryFilter, setCategoryFilter] =
    useState<DiagramCategoryFilter>("all");
  const [newKind, setNewKind] = useState<DiagramKind>("class");
  const [newLevel, setNewLevel] = useState<DiagramLevel>("L1");
  const [newName, setNewName] = useState("");
  const [newOwnerPackageId, setNewOwnerPackageId] = useState<string>("");

  const unusedRefs = Object.keys(buildElementDiagramIndex(project)).length;
  void unusedRefs;

  const makeSuggestedName = useCallback(
    (kind: DiagramKind, level: DiagramLevel) => {
      const seq = Object.keys(project.diagrams).length + 1;
      return `${level} · ${getDiagramKindMeta(kind).label} ${seq}`;
    },
    [project.diagrams]
  );

  // 响应来自模型树等外部入口的预设新建图表请求
  useEffect(() => {
    if (!createDiagramModalRequest) return;
    const targetKind = createDiagramModalRequest.kind ?? "class";
    const meta = getDiagramKindMeta(targetKind);
    setCategoryFilter("all");
    setNewKind(targetKind);
    setNewLevel(meta.defaultLevel);
    setNewOwnerPackageId(createDiagramModalRequest.ownerPackageId ?? "");
    setNewName(makeSuggestedName(targetKind, meta.defaultLevel));
    setNewOpen(true);
  }, [createDiagramModalRequest?.nonce]); // eslint-disable-line react-hooks/exhaustive-deps

  const filteredKinds = useMemo(() => {
    if (categoryFilter === "all") return ALL_DIAGRAM_KINDS;
    return ALL_DIAGRAM_KINDS.filter((k) => k.category === categoryFilter);
  }, [categoryFilter]);

  return (
    <div className="diagram-tabs-bar">
      {openTabIds.map((tabId) => {
        const isBuiltin = tabId === BUILTIN_REQ_VIEW_ID;
        const diag = isBuiltin ? null : project.diagrams[tabId];
        if (!isBuiltin && !diag) return null;

        const active = tabId === activeTabId;
        const title = isBuiltin
          ? "📄 项目需求"
          : formatInlineBilingualName(diag!.name, diag!.logical_name, namingMode);
        const tag = isBuiltin
          ? "需求"
          : getDiagramKindMeta(diag!.kind).shortBadge;

        return (
          <div
            key={tabId}
            className={`diagram-tab${active ? " active" : ""}`}
            onClick={() => onSelectTab(tabId)}
          >
            <span>{title}</span>
            <span className="tab-type-tag">{tag}</span>
            {!isBuiltin && openTabIds.length > 1 && (
              <button
                className="tab-close"
                title="关闭此标签页"
                onClick={(ev) => {
                  ev.stopPropagation();
                  onCloseTab(tabId);
                }}
              >
                <Icon name="close" size={11} />
              </button>
            )}
          </div>
        );
      })}

      <button
        className="add-tab-btn"
        title="新建建模图表"
        onClick={() => {
          const meta = getDiagramKindMeta(newKind);
          setNewName(makeSuggestedName(newKind, meta.defaultLevel));
          setNewLevel(meta.defaultLevel);
          setNewOpen(true);
        }}
      >
        <Icon name="plus" size={13} />
      </button>

      {newOpen && (
        <div className="modal-backdrop" onClick={() => setNewOpen(false)}>
          <div
            className="new-diagram-modal"
            onClick={(ev) => ev.stopPropagation()}
          >
            <div className="modal-head">
              <span>{`新建建模图表（全 ${ALL_DIAGRAM_KINDS.length} 种专业视图）`}</span>
              <button
                className="icon-btn"
                onClick={() => setNewOpen(false)}
              >
                <Icon name="close" size={14} />
              </button>
            </div>

            <div className="new-diagram-modal-body">
              <div className="diagram-kind-tabs">
                {CATEGORY_TABS.map((tab) => (
                  <button
                    key={tab.key}
                    className={`diagram-kind-tab${
                      categoryFilter === tab.key ? " active" : ""
                    }`}
                    onClick={() => setCategoryFilter(tab.key)}
                  >
                    {tab.label}
                  </button>
                ))}
              </div>

              <div className="diagram-kind-grid">
                {filteredKinds.map((meta) => {
                  const selected = meta.kind === newKind;
                  return (
                    <button
                      key={meta.kind}
                      type="button"
                      className={`diagram-kind-card${selected ? " active" : ""}`}
                      onClick={() => {
                        setNewKind(meta.kind);
                        setNewLevel(meta.defaultLevel);
                        setNewName(
                          makeSuggestedName(meta.kind, meta.defaultLevel)
                        );
                      }}
                    >
                      <div className="diagram-kind-card-head">
                        <span className="diagram-kind-title">{meta.label}</span>
                        <span className="diagram-kind-badge">
                          {meta.shortBadge}
                        </span>
                      </div>
                      <div className="diagram-kind-desc">{meta.description}</div>
                    </button>
                  );
                })}
              </div>

              <div className="field-group" style={{ marginTop: 10 }}>
                <label className="field-label">图表名称</label>
                <input
                  className="field-input"
                  value={newName}
                  onChange={(e) => setNewName(e.target.value)}
                  placeholder="请输入新建图表名称"
                />
              </div>

              <div className="field-row-2" style={{ marginBottom: 0 }}>
                <div>
                  <label className="field-label">架构层级</label>
                  <select
                    className="field-select"
                    value={newLevel}
                    onChange={(e) => setNewLevel(e.target.value as DiagramLevel)}
                  >
                    <option value="L0">L0 宏观边界</option>
                    <option value="L1">L1 领域与交互</option>
                    <option value="L2">L2 状态与物理表</option>
                  </select>
                </div>
                <div>
                  <label className="field-label">归属包（可选）</label>
                  <select
                    className="field-select"
                    value={newOwnerPackageId}
                    onChange={(e) => setNewOwnerPackageId(e.target.value)}
                  >
                    <option value="">（项目根层级 / 无归属包）</option>
                    {project.packages.map((pkg) => (
                      <option key={pkg.id} value={pkg.id}>
                        {formatInlineBilingualName(pkg.name, pkg.logical_name, namingMode)}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            </div>

            <div className="new-diagram-modal-footer">
              <button className="qe-btn" onClick={() => setNewOpen(false)}>
                取消
              </button>
              <button
                className="tx-action-btn primary"
                disabled={busy || !newName.trim()}
                onClick={async () => {
                  await onCreateDiagram(
                    newKind,
                    newName.trim(),
                    newLevel,
                    newOwnerPackageId || null
                  );
                  setNewOpen(false);
                }}
              >
                创建并打开图表
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export function CanvasWorkspace(props: CanvasWorkspaceProps) {
  // 持久化记忆每张图表当前的平移与缩放状态，切至 matrix 视图再切回时不丢失
  const viewportByDiagramRef = useRef<Record<string, Viewport>>({});

  if (props.activeDiagram.kind === "matrix") {
    return (
      <TraceabilityMatrixView
        project={props.project}
        traceability={props.traceability}
        activeDiagram={props.activeDiagram}
        selection={props.selection}
        namingMode={props.namingMode}
        onSelect={props.onSelect}
        onActivateDiagram={props.onActivateDiagram}
      />
    );
  }

  return (
    <ReactFlowProvider>
      <CanvasInner {...props} viewportByDiagramRef={viewportByDiagramRef} />
    </ReactFlowProvider>
  );
}
