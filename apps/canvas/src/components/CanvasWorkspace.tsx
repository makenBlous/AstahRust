/**
 * `@xyflow/react` 多标签建模画布工作区：
 * - 管理 `📄 项目需求` 与打开的图表标签页、新建图表弹窗；
 * - 左上情境父子图面包屑（L0 ➔ L1 ➔ L2 + `↑ 返回父图`）；
 * - 挂载全局 SVG `<defs>`（UML / IE Crow's Foot 端点标记）；
 * - 支持图元放置模式、两步或拖拽连线模式、双击浮动 `QuickEditBar`、右键菜单、
 *   从模型树拖拽需求到节点建立绑定、`Delete`（仅移除视图投影）与 `Ctrl+Delete`（级联删库）；
 * - 右下角集成 `整理布局`（调用 `run_session_layout`）、缩放、Minimap 与 `Coverage Lens` 开关。
 */

import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
} from "react";
import {
  Background,
  BackgroundVariant,
  MiniMap,
  ReactFlow,
  ReactFlowProvider,
  applyNodeChanges,
  useReactFlow,
  type Connection,
  type EdgeTypes,
  type NodeChange,
  type NodeTypes,
  type OnNodeDrag,
} from "@xyflow/react";
import {
  BUILTIN_REQ_VIEW_ID,
  buildDeleteElementOp,
  buildDiagramBreadcrumbs,
  buildElementDiagramIndex,
  buildNodeViewUpdateOp,
  buildRemoveNodePresentationOp,
  buildToggleRequirementBindingOp,
  getChildDiagramsOfElement,
  getDiagramKindMeta,
  type ToolboxItem,
} from "../store/workbenchHelpers";
import type {
  BatchOp,
  DiagramDocument,
  DiagramKind,
  DiagramLevel,
  NodeMoveUpdate,
  NodePresentation,
  ProjectDocument,
  RelationKind,
  TraceabilityReport,
  WorkbenchSelection,
} from "../types/model";
import { ModelingEdge, type ModelingFlowEdge } from "./edges/ModelingEdge";
import { Icon } from "./Icon";
import { PolymorphicNode, type ModelingFlowNode } from "./nodes/PolymorphicNode";
import { QuickEditBar } from "./QuickEditBar";

const nodeTypes: NodeTypes = {
  polymorphic: PolymorphicNode,
};

const edgeTypes: EdgeTypes = {
  modeling: ModelingEdge,
};

export interface CanvasWorkspaceProps {
  project: ProjectDocument;
  traceability: TraceabilityReport;
  activeDiagram: DiagramDocument;
  selection: WorkbenchSelection;
  activeTool: ToolboxItem | null;
  coverageLens: boolean;
  busy: boolean;
  focusNodeRequest: { nodeId: string; nonce: number } | null;
  onSelect: (sel: WorkbenchSelection) => void;
  onActivateDiagram: (diagramId: string, highlightElementId?: string | null) => void;
  onCancelTool: () => void;
  onToggleCoverageLens: () => void;
  onCommitBatch: (summary: string, ops: BatchOp[]) => Promise<void>;
  onMoveNodes: (diagramId: string, updates: NodeMoveUpdate[]) => Promise<void>;
  onRunLayout: (diagramId: string, preservePinned: boolean) => Promise<void>;
  onZoomChange: (zoomPct: number) => void;
  onNotify: (msg: string) => void;
}

function defaultEdgeLabelForKind(kind: RelationKind): string {
  switch (kind) {
    case "include":
      return "«include»";
    case "extend":
      return "«extend»";
    case "sync-message":
      return "call()";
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

function CanvasInner({
  project,
  traceability,
  activeDiagram,
  selection,
  activeTool,
  coverageLens,
  busy,
  focusNodeRequest,
  onSelect,
  onActivateDiagram,
  onCancelTool,
  onToggleCoverageLens,
  onCommitBatch,
  onMoveNodes,
  onRunLayout,
  onZoomChange,
  onNotify,
}: CanvasWorkspaceProps) {
  const { fitView, screenToFlowPosition, zoomIn, zoomOut, setCenter, getZoom } =
    useReactFlow();

  const viewportRef = useRef<HTMLDivElement | null>(null);
  const [flowNodes, setFlowNodes] = useState<ModelingFlowNode[]>([]);
  const [flowEdges, setFlowEdges] = useState<ModelingFlowEdge[]>([]);
  const [minimapOpen, setMinimapOpen] = useState(false);
  const [pendingLinkSourceNodeId, setPendingLinkSourceNodeId] = useState<string | null>(
    null
  );
  const [quickEditNodeId, setQuickEditNodeId] = useState<string | null>(null);
  const [quickEditPos, setQuickEditPos] = useState<{ left: number; top: number }>({
    left: 60,
    top: 60,
  });
  const [contextMenu, setContextMenu] = useState<{
    nodeId: string;
    x: number;
    y: number;
  } | null>(null);
  const [drillMenu, setDrillMenu] = useState<{
    diagrams: DiagramDocument[];
    x: number;
    y: number;
  } | null>(null);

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

  // 将后端 DiagramDocument 同步为 React Flow 节点与边
  useEffect(() => {
    const selectedNodeId = selection.type === "node" ? selection.nodeId : null;
    const selectedEdgeId = selection.type === "edge" ? selection.edgeId : null;

    const mappedNodes: ModelingFlowNode[] = activeDiagram.nodes.map((np) => {
      const element = np.element_id
        ? (project.elements[np.element_id] ?? null)
        : null;
      const childDiagrams = np.element_id
        ? getChildDiagramsOfElement(project, np.element_id)
        : [];
      const isBoundaryOrFrag =
        np.node_type === "system-boundary" ||
        np.node_type === "boundary" ||
        np.node_type === "combined-fragment" ||
        np.node_type === "fragment";
      return {
        id: np.id,
        type: "polymorphic",
        position: { x: np.x, y: np.y },
        selected: selectedNodeId === np.id,
        zIndex: isBoundaryOrFrag ? 0 : 5,
        data: {
          presentation: np,
          element,
          diagramKind: activeDiagram.kind,
          erDisplayMode: activeDiagram.er_display_mode,
          childDiagrams,
          coverageLens,
          traceRowMap,
          isLinkSource: pendingLinkSourceNodeId === np.id,
          onDrillDown: handleDrillDown,
          onDropRequirement: handleDropRequirement,
        },
      };
    });

    const nodeIds = new Set(activeDiagram.nodes.map((n) => n.id));
    const mappedEdges: ModelingFlowEdge[] = activeDiagram.edges
      .filter((ep) => nodeIds.has(ep.source_node_id) && nodeIds.has(ep.target_node_id))
      .map((ep) => ({
        id: ep.id,
        type: "modeling",
        source: ep.source_node_id,
        target: ep.target_node_id,
        selected: selectedEdgeId === ep.id,
        data: {
          presentation: ep,
          relation: ep.relation_id
            ? (project.relations[ep.relation_id] ?? null)
            : null,
        },
      }));

    setFlowNodes(mappedNodes);
    setFlowEdges(mappedEdges);
  }, [
    activeDiagram,
    project,
    selection,
    coverageLens,
    traceRowMap,
    pendingLinkSourceNodeId,
    handleDrillDown,
    handleDropRequirement,
  ]);

  // 切换到新图表时适应视口 & 清空工具临时连线态
  useEffect(() => {
    setPendingLinkSourceNodeId(null);
    setQuickEditNodeId(null);
    setContextMenu(null);
    setDrillMenu(null);
    const timer = setTimeout(() => {
      if (activeDiagram.nodes.length > 0) {
        void fitView({ padding: 0.16, duration: 180 });
      }
      onZoomChange(Math.round(getZoom() * 100));
    }, 40);
    return () => clearTimeout(timer);
  }, [activeDiagram.id]); // eslint-disable-line react-hooks/exhaustive-deps

  // 定位并居中聚焦指定节点
  useEffect(() => {
    if (!focusNodeRequest) return;
    const target = activeDiagram.nodes.find(
      (n) => n.id === focusNodeRequest.nodeId
    );
    if (target) {
      void setCenter(target.x + target.w / 2, target.y + target.h / 2, {
        zoom: Math.max(getZoom(), 0.9),
        duration: 240,
      });
    }
  }, [focusNodeRequest, activeDiagram.nodes, setCenter, getZoom]);

  // 取消工具时清掉待连线起点
  useEffect(() => {
    if (!activeTool || activeTool.action !== "edge") {
      setPendingLinkSourceNodeId(null);
    }
  }, [activeTool]);

  const onNodesChange = useCallback((changes: NodeChange<ModelingFlowNode>[]) => {
    setFlowNodes((prev) => applyNodeChanges(changes, prev));
  }, []);

  const handleNodeDragStop: OnNodeDrag<ModelingFlowNode> = useCallback(
    (_ev, node) => {
      const orig = activeDiagram.nodes.find((n) => n.id === node.id);
      if (!orig) return;
      const nx = Math.round(node.position.x);
      const ny = Math.round(node.position.y);
      if (Math.abs(nx - orig.x) < 1 && Math.abs(ny - orig.y) < 1) {
        return;
      }
      void onMoveNodes(activeDiagram.id, [{ node_id: node.id, x: nx, y: ny }]);
    },
    [activeDiagram.id, activeDiagram.nodes, onMoveNodes]
  );

  const createEdgeBetweenNodes = useCallback(
    async (
      sourceNodeId: string,
      targetNodeId: string,
      kind: RelationKind,
      defaultLabel?: string
    ) => {
      if (sourceNodeId === targetNodeId) {
        onNotify("请选择不同的目标节点创建关系");
        return;
      }
      const srcNode = activeDiagram.nodes.find((n) => n.id === sourceNodeId);
      const tgtNode = activeDiagram.nodes.find((n) => n.id === targetNodeId);
      if (!srcNode || !tgtNode) return;

      const ops: BatchOp[] = [];
      let relRef: string | null = null;
      const label = defaultLabel ?? defaultEdgeLabelForKind(kind);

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
          source_end: isEr ? { cardinality: "one", multiplicity: "1" } : {},
          target_end: isEr
            ? {
                cardinality:
                  kind === "er-identifying" ? "one-many" : "zero-many",
                multiplicity: kind === "er-identifying" ? "1..*" : "0..*",
              }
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
        label,
        style:
          activeDiagram.kind === "class" ||
          activeDiagram.kind === "entity-relationship"
            ? "orthogonal"
            : "straight",
      });

      await onCommitBatch(`创建连线 (${kind})`, ops);
    },
    [activeDiagram, onCommitBatch, onNotify]
  );

  const handleConnect = useCallback(
    (conn: Connection) => {
      if (!conn.source || !conn.target) return;
      const defaultKind: RelationKind =
        activeTool?.action === "edge" && activeTool.edgeKind
          ? activeTool.edgeKind
          : activeDiagram.kind === "data-flow"
            ? "data-flow"
            : activeDiagram.kind === "state-machine"
              ? "transition"
              : activeDiagram.kind === "sequence"
                ? "sync-message"
                : activeDiagram.kind === "entity-relationship"
                  ? "er-non-identifying"
                  : "association";
      void createEdgeBetweenNodes(
        conn.source,
        conn.target,
        defaultKind,
        activeTool?.defaultEdgeLabel
      );
    },
    [activeDiagram.kind, activeTool, createEdgeBetweenNodes]
  );

  const handlePaneClick = useCallback(
    (ev: ReactMouseEvent) => {
      setContextMenu(null);
      setDrillMenu(null);
      setQuickEditNodeId(null);

      if (activeTool?.action === "place" && activeTool.nodeType) {
        const flowPos = screenToFlowPosition({ x: ev.clientX, y: ev.clientY });
        const w = activeTool.defaultW ?? 180;
        const h = activeTool.defaultH ?? 100;
        const x = Math.max(10, Math.round(flowPos.x - w / 2));
        const y = Math.max(10, Math.round(flowPos.y - h / 2));

        const ops: BatchOp[] = [];
        let elRef: string | null = null;

        if (activeTool.semanticKind) {
          elRef = "$el_new";
          const pkgId =
            activeDiagram.owner_package_id ??
            project.packages[0]?.id ??
            null;
          const seqHint = project.next_seq;
          const baseName =
            activeTool.semanticKind === "table"
              ? `t_entity_${seqHint}`
              : activeTool.semanticKind === "class" ||
                  activeTool.semanticKind === "interface" ||
                  activeTool.semanticKind === "service" ||
                  activeTool.semanticKind === "enum"
                ? `${activeTool.defaultName ?? "Element"}${seqHint}`
                : activeTool.defaultName ?? activeTool.label;

          ops.push({
            op: "upsert_element",
            ref_id: elRef,
            kind: activeTool.semanticKind,
            name: baseName,
            logical_name:
              activeTool.semanticKind === "table" ? "新建数据表" : null,
            package_id: pkgId,
            code:
              activeTool.semanticKind === "process"
                ? `P${seqHint}`
                : activeTool.semanticKind === "data_store"
                  ? `D${seqHint}`
                  : null,
            stereotypes: activeTool.stereotype ? [activeTool.stereotype] : [],
            description: "画布交互新建语义元素",
            columns:
              activeTool.semanticKind === "table"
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
              activeTool.semanticKind === "enum"
                ? ["INIT", "ACTIVE", "CLOSED"]
                : [],
            state_behaviors:
              activeTool.semanticKind === "state"
                ? { entry: "onEnter()" }
                : null,
          });
        }

        ops.push({
          op: "add_node_presentation",
          diagram_id: activeDiagram.id,
          element_id: elRef,
          custom_title: elRef ? null : activeTool.defaultName ?? activeTool.label,
          custom_guard:
            activeTool.nodeType === "combined-fragment" ? "[条件成立]" : null,
          custom_else:
            activeTool.nodeType === "combined-fragment" ? "[否则]" : null,
          node_type: activeTool.nodeType,
          x,
          y,
          w,
          h,
          pinned: true,
        });

        void onCommitBatch(`放置图元 ${activeTool.label}`, ops).then(() => {
          onCancelTool();
        });
        return;
      }

      onSelect({ type: "none" });
    },
    [
      activeTool,
      activeDiagram.id,
      activeDiagram.owner_package_id,
      project.packages,
      project.next_seq,
      screenToFlowPosition,
      onCommitBatch,
      onCancelTool,
      onSelect,
    ]
  );

  const handleNodeClick = useCallback(
    (_ev: ReactMouseEvent, node: ModelingFlowNode) => {
      setContextMenu(null);
      setDrillMenu(null);

      if (activeTool?.action === "edge" && activeTool.edgeKind) {
        if (!pendingLinkSourceNodeId) {
          setPendingLinkSourceNodeId(node.id);
          return;
        }
        const srcId = pendingLinkSourceNodeId;
        setPendingLinkSourceNodeId(null);
        void createEdgeBetweenNodes(
          srcId,
          node.id,
          activeTool.edgeKind,
          activeTool.defaultEdgeLabel
        ).then(() => onCancelTool());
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
      activeTool,
      pendingLinkSourceNodeId,
      createEdgeBetweenNodes,
      onCancelTool,
      onSelect,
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
      const pres = node.data.presentation;
      onSelect({
        type: "node",
        nodeId: pres.id,
        elementId: pres.element_id ?? null,
      });
      setContextMenu({
        nodeId: node.id,
        x: Math.min(window.innerWidth - 230, ev.clientX),
        y: Math.min(window.innerHeight - 230, ev.clientY),
      });
    },
    [onSelect]
  );

  const handleEdgeClick = useCallback(
    (_ev: ReactMouseEvent, edge: ModelingFlowEdge) => {
      setContextMenu(null);
      setQuickEditNodeId(null);
      const pres = edge.data?.presentation;
      onSelect({
        type: "edge",
        edgeId: edge.id,
        relationId: pres?.relation_id ?? null,
      });
    },
    [onSelect]
  );

  const quickEditNode: NodePresentation | null = quickEditNodeId
    ? (activeDiagram.nodes.find((n) => n.id === quickEditNodeId) ?? null)
    : null;
  const quickEditElement = quickEditNode?.element_id
    ? (project.elements[quickEditNode.element_id] ?? null)
    : null;

  const ctxNode = contextMenu
    ? (activeDiagram.nodes.find((n) => n.id === contextMenu.nodeId) ?? null)
    : null;
  const ctxElement = ctxNode?.element_id
    ? (project.elements[ctxNode.element_id] ?? null)
    : null;
  const ctxChildDiags = ctxNode?.element_id
    ? getChildDiagramsOfElement(project, ctxNode.element_id)
    : [];

  return (
    <div
      ref={viewportRef}
      className={`canvas-viewport${
        activeTool?.action === "place"
          ? " mode-place"
          : activeTool?.action === "edge"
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
            markerWidth="8"
            markerHeight="8"
            orient="auto-start-reverse"
          >
            <path
              d="M 2 2 L 10 6 L 2 10"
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
            refX="12"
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
            refX="2"
            refY="6"
            markerWidth="11"
            markerHeight="8"
            orient="auto"
          >
            <path
              d="M 2 6 L 8 2 L 14 6 L 8 10 z"
              fill="context-stroke"
              stroke="context-stroke"
              strokeWidth="1"
            />
          </marker>
          <marker
            id="mk-agg"
            viewBox="0 0 16 12"
            refX="2"
            refY="6"
            markerWidth="11"
            markerHeight="8"
            orient="auto"
          >
            <path
              d="M 2 6 L 8 2 L 14 6 L 8 10 z"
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

      {/* 左上情境子图面包屑 */}
      {breadcrumbs.length > 1 && (
        <div className="hierarchy-breadcrumb">
          <button
            className="bc-link"
            onClick={() => onActivateDiagram(breadcrumbs[0].diagramId)}
          >
            {project.name}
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
                    {crumb.name}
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
                          {
                            project.elements[
                              breadcrumbs[idx + 1].ownerElementId!
                            ].name
                          }
                        </span>
                      </>
                    )}
                </>
              ) : (
                <span className="bc-current">{crumb.name}</span>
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
      )}

      {/* 放置 / 连线工具提示条 */}
      {activeTool && (
        <div className="place-banner">
          <span>
            {activeTool.action === "place"
              ? `在画布空白处单击放置「${activeTool.label}」`
              : pendingLinkSourceNodeId
                ? `请点击目标节点完成「${activeTool.label}」`
                : `请依次点击源节点与目标节点创建「${activeTool.label}」（也可直接拖拽端口连线）`}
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
        onNodesChange={onNodesChange}
        onNodeDragStop={handleNodeDragStop}
        onConnect={handleConnect}
        onPaneClick={handlePaneClick}
        onNodeClick={handleNodeClick}
        onNodeDoubleClick={handleNodeDoubleClick}
        onNodeContextMenu={handleNodeContextMenu}
        onEdgeClick={handleEdgeClick}
        onMoveEnd={(_ev, viewport) =>
          onZoomChange(Math.round(viewport.zoom * 100))
        }
        deleteKeyCode={null}
        minZoom={0.25}
        maxZoom={2.2}
        fitView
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

      {/* 双击节点浮动 QuickEdit 条 */}
      <QuickEditBar
        open={quickEditNode !== null}
        diagramId={activeDiagram.id}
        node={quickEditNode}
        element={quickEditElement}
        position={quickEditPos}
        busy={busy}
        onClose={() => setQuickEditNodeId(null)}
        onCommitBatch={onCommitBatch}
        onError={onNotify}
      />

      {/* 右下角浮动布局、Coverage Lens 与缩放控制条 */}
      <div className="canvas-controls">
        <div className="float-pill">
          <button
            className={`float-pill-btn${coverageLens ? " active" : ""}`}
            style={
              coverageLens
                ? {
                    background: "var(--accent-soft)",
                    color: "var(--accent-text)",
                    fontWeight: 600,
                  }
                : undefined
            }
            onClick={onToggleCoverageLens}
            title="开启/关闭需求覆盖透视镜 (Coverage Lens)"
          >
            <span>覆盖透视</span>
          </button>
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
            onClick={() => void fitView({ padding: 0.16, duration: 180 })}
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

      {/* 右键菜单 */}
      {contextMenu && ctxNode && (
        <div
          style={{
            position: "fixed",
            left: contextMenu.x,
            top: contextMenu.y,
            minWidth: 215,
            padding: 4,
            background: "var(--popover-bg)",
            border: "1px solid var(--border-default)",
            borderRadius: 6,
            boxShadow: "var(--popover-shadow)",
            zIndex: 90,
          }}
          onClick={(ev) => ev.stopPropagation()}
        >
          {ctxChildDiags.map((sd) => (
            <button
              key={sd.id}
              className="qe-btn"
              style={{ width: "100%", textAlign: "left", marginBottom: 2 }}
              onClick={() => {
                setContextMenu(null);
                onActivateDiagram(sd.id);
              }}
            >
              ↳ 下钻至：{sd.name}
            </button>
          ))}
          <button
            className="qe-btn"
            style={{ width: "100%", textAlign: "left", marginBottom: 2 }}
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
              className="qe-btn"
              style={{ width: "100%", textAlign: "left", marginBottom: 2 }}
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
            className="qe-btn"
            style={{ width: "100%", textAlign: "left", marginBottom: 2 }}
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
              className="qe-btn"
              style={{
                width: "100%",
                textAlign: "left",
                color: "var(--status-danger)",
              }}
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

      {/* 多个子图快速选择浮层 */}
      {drillMenu && (
        <div
          style={{
            position: "fixed",
            left: drillMenu.x,
            top: drillMenu.y,
            minWidth: 210,
            padding: 6,
            background: "var(--popover-bg)",
            border: "1px solid var(--border-default)",
            borderRadius: 6,
            boxShadow: "var(--popover-shadow)",
            zIndex: 90,
          }}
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
              <span>{sd.name}</span>
              <span className="kbd-hint">{getDiagramKindMeta(sd.kind).short}</span>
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
  busy: boolean;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onCreateDiagram: (
    kind: DiagramKind,
    level: DiagramLevel,
    name: string
  ) => Promise<void>;
}

const CREATABLE_DIAGRAM_KINDS: Array<{ kind: DiagramKind; label: string }> = [
  { kind: "class", label: "UML 类图 (Class)" },
  { kind: "use-case", label: "UML 用例图 (Use Case)" },
  { kind: "sequence", label: "UML 时序图 (Sequence)" },
  { kind: "state-machine", label: "UML 状态机图 (State)" },
  { kind: "data-flow", label: "DFD 数据流图 (Data Flow)" },
  { kind: "entity-relationship", label: "ER 实体关系图" },
  { kind: "activity", label: "UML 活动图 (Activity)" },
  { kind: "component", label: "UML 组件图 (Component)" },
];

export function DiagramTabsBar({
  project,
  openTabIds,
  activeTabId,
  busy,
  onSelectTab,
  onCloseTab,
  onCreateDiagram,
}: DiagramTabsBarProps) {
  const [newOpen, setNewOpen] = useState(false);
  const [newKind, setNewKind] = useState<DiagramKind>("class");
  const [newLevel, setNewLevel] = useState<DiagramLevel>("L1");
  const [newName, setNewName] = useState("");

  const unusedRefs = Object.keys(buildElementDiagramIndex(project)).length;
  void unusedRefs;

  return (
    <div className="diagram-tabs-bar">
      {openTabIds.map((tabId) => {
        const isBuiltin = tabId === BUILTIN_REQ_VIEW_ID;
        const diag = isBuiltin ? null : project.diagrams[tabId];
        if (!isBuiltin && !diag) return null;

        const active = tabId === activeTabId;
        const title = isBuiltin ? "📄 项目需求" : diag!.name;
        const tag = isBuiltin
          ? "需求"
          : getDiagramKindMeta(diag!.kind).short;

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
          setNewName(
            `${newLevel} · ${getDiagramKindMeta(newKind).label} ${Object.keys(project.diagrams).length + 1}`
          );
          setNewOpen((v) => !v);
        }}
      >
        <Icon name="plus" size={13} />
      </button>

      {newOpen && (
        <div
          style={{
            position: "fixed",
            top: 72,
            left: 270,
            width: 300,
            padding: 10,
            background: "var(--popover-bg)",
            border: "1px solid var(--border-default)",
            borderRadius: 6,
            boxShadow: "var(--popover-shadow)",
            zIndex: 80,
          }}
        >
          <div
            style={{
              fontWeight: 600,
              fontSize: 12,
              marginBottom: 8,
              display: "flex",
              justifyContent: "space-between",
            }}
          >
            <span>新建建模图表</span>
            <button
              className="tab-close"
              onClick={() => setNewOpen(false)}
            >
              <Icon name="close" size={12} />
            </button>
          </div>
          <div className="field-group">
            <label className="field-label">图表名称</label>
            <input
              className="field-input"
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
            />
          </div>
          <div className="field-row-2">
            <div>
              <label className="field-label">图种</label>
              <select
                className="field-select"
                value={newKind}
                onChange={(e) => setNewKind(e.target.value as DiagramKind)}
              >
                {CREATABLE_DIAGRAM_KINDS.map((k) => (
                  <option key={k.kind} value={k.kind}>
                    {k.label}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="field-label">层级</label>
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
          </div>
          <button
            className="tx-action-btn primary"
            style={{ width: "100%" }}
            disabled={busy || !newName.trim()}
            onClick={async () => {
              await onCreateDiagram(newKind, newLevel, newName.trim());
              setNewOpen(false);
            }}
          >
            创建并打开图表
          </button>
        </div>
      )}
    </div>
  );
}

export function CanvasWorkspace(props: CanvasWorkspaceProps) {
  return (
    <ReactFlowProvider>
      <CanvasInner {...props} />
    </ReactFlowProvider>
  );
}
