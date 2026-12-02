/**
 * `@xyflow/react` 多态工程图元节点组件。
 *
 * 特性：
 * - 纯净外框壳（`overflow: visible`）+ 内部 `.diagram-node-surface` 圆角裁剪容器，
 *   确保 `<NodeResizer>`、边框连接锚点与 `subdiag-badge` 绝不被切边；
 * - Astah 原厂级边框悬停连接点：常规矩形节点渲染四边各 3 个（25%/50%/75%）精确骑线锚点，
 *   椭圆/菱形/小圆点图元渲染四向主切点（`top-2`/`right-2`/`bottom-2`/`left-2`），
 *   零尺寸隐身兼容锚点统一挂载 `.compat-hidden-handle`，容器图元不渲染任何 `<Handle>`；
 * - 时序图 `lifeline`：固定头框 + 中心虚线干线 + `destroyedAtOffset` 销毁符 `×` +
 *   精确对齐消息线的 `activations` 嵌套执行激活条 + 干线整条透明交互带 `#lifeline-stem`；
 * - ER 概念模型与逻辑/物理双体系、Astah Pro 原厂几何（UML 2.x 组件小图标、45° 立体部署节点、
 *   Gane-Sarson 开口数据存储、状态行为分割线、黄金比例参与者、全透明组合片段与斜体/下划线修饰符）。
 */

import { useState, type CSSProperties, type DragEvent } from "react";
import { Handle, NodeResizer, Position, type Node, type NodeProps } from "@xyflow/react";
import {
  formatInlineBilingualName,
  resolveDisplayName,
  resolveSecondaryName,
  stripLeadingCode,
  type CanvasLensMode,
  type NodeGapVisualInfo,
} from "../../store/workbenchHelpers";
import type {
  DiagramDocument,
  DiagramKind,
  ErDisplayMode,
  NamingMode,
  NodePresentation,
  SemanticElement,
  TraceabilityRow,
} from "../../types/model";
import { visibilitySymbol } from "../LeftSidebar";

export interface LifelineActivationSlice {
  id: string;
  topOffset: number; // 距离生命线节点顶部的垂直像素偏移
  height: number; // 激活条高度 (px)
  level: number; // 嵌套层级（0 为主激活条，1+ 为自调用向右阶梯偏移）
}

export interface PolymorphicNodeData extends Record<string, unknown> {
  presentation: NodePresentation;
  element: SemanticElement | null;
  diagramKind?: DiagramKind;
  erDisplayMode?: ErDisplayMode;
  namingMode?: NamingMode;
  isFrameOnly?: boolean;
  childDiagrams: DiagramDocument[];
  lensMode: CanvasLensMode;
  gapInfo?: NodeGapVisualInfo;
  traceRowMap: Record<string, TraceabilityRow>;
  isLinkSource: boolean;
  activations?: LifelineActivationSlice[];
  destroyedAtOffset?: number | null;
  fragmentSafeLabelRightPx?: number | null;
  onDrillDown: (nodeId: string, childDiagrams: DiagramDocument[]) => void;
  onDropRequirement: (elementId: string, reqId: string) => void;
  onResizeNode?: (nodeId: string, w: number, h: number) => void;
  onQuickAddMember?: (
    elementId: string,
    kind: "attribute" | "operation" | "pk_column" | "column"
  ) => void;
}

export type ModelingFlowNode = Node<PolymorphicNodeData, "polymorphic">;

function normalizeNodeType(
  nodeType: string,
  element: SemanticElement | null
): string {
  const nt = nodeType.toLowerCase();
  if (nt === "dfd-process" || nt === "process") return "process";
  if (nt === "dfd-entity" || nt === "external-entity" || nt === "external")
    return "external-entity";
  if (nt === "dfd-store" || nt === "data-store" || nt === "datastore")
    return "data-store";
  if (nt === "dfd-anchor" || nt === "dfd_anchor") return "dfd-anchor";
  if (nt === "er-entity" || nt === "er_entity") return "er-entity";
  if (nt === "er-table-entity" || nt === "er_table_entity")
    return "er-table-entity";
  if (nt === "er-attribute" || nt === "er_attribute") return "er-attribute";
  if (nt === "er-relationship" || nt === "er_relationship")
    return "er-relationship";
  if (nt === "usecase" || nt === "use-case") return "use-case";
  if (nt === "boundary" || nt === "system-boundary") return "system-boundary";
  if (nt === "fragment" || nt === "combined-fragment")
    return "combined-fragment";
  if (
    nt === "state-init" ||
    nt === "initial-state" ||
    nt === "initial-node" ||
    nt === "initial_node" ||
    nt === "initial_state"
  )
    return "initial-state";
  if (
    nt === "state-final" ||
    nt === "final-state" ||
    nt === "final-node" ||
    nt === "final_node" ||
    nt === "final_state"
  )
    return "final-state";
  if (
    nt === "decision" ||
    nt === "choice" ||
    nt === "choice-state" ||
    nt === "choice_state"
  )
    return "decision";
  if (nt === "fork" || nt === "join" || nt === "fork-join" || nt === "fork_join")
    return "fork-join";
  if (nt === "object" || nt === "object-node" || nt === "object_node")
    return "object-node";
  if (nt === "test-case" || nt === "test_case" || nt === "testcase")
    return "test-case";
  if (nt === "mind-topic" || nt === "mind_topic" || nt === "topic")
    return "mind-topic";
  if (nt === "er-domain" || nt === "er_domain") return "er-domain";
  if (nt === "abstract-class" || nt === "abstract_class")
    return "abstract-class";
  if (nt === "value-object" || nt === "value_object") return "value-object";
  if (
    nt === "component" ||
    nt === "node" ||
    nt === "device" ||
    nt === "artifact" ||
    nt === "port" ||
    nt === "package" ||
    nt === "action" ||
    nt === "swimlane" ||
    nt === "requirement" ||
    nt === "text" ||
    nt === "note" ||
    nt === "table" ||
    nt === "actor" ||
    nt === "lifeline" ||
    nt === "state" ||
    nt === "class" ||
    nt === "interface" ||
    nt === "service" ||
    nt === "enum"
  ) {
    return nt === "device" ? "node" : nt;
  }

  switch (element?.kind) {
    case "er_entity":
      return "er-entity";
    case "er_attribute":
      return "er-attribute";
    case "er_relationship":
      return "er-relationship";
    case "table":
      return "table";
    case "actor":
      return "actor";
    case "use_case":
      return "use-case";
    case "system_boundary":
      return "system-boundary";
    case "process":
      return "process";
    case "external_entity":
      return "external-entity";
    case "data_store":
      return "data-store";
    case "dfd_anchor":
      return "dfd-anchor";
    case "state":
      return "state";
    case "initial_state":
    case "initial_node":
      return "initial-state";
    case "final_state":
    case "final_node":
      return "final-state";
    case "choice_state":
    case "decision":
      return "decision";
    case "fork_join":
      return "fork-join";
    case "swimlane":
      return "swimlane";
    case "action":
      return "action";
    case "object_node":
      return "object-node";
    case "lifeline":
      return "lifeline";
    case "combined_fragment":
      return "combined-fragment";
    case "component":
      return "component";
    case "node":
      return "node";
    case "artifact":
      return "artifact";
    case "port":
      return "port";
    case "requirement":
      return "requirement";
    case "test_case":
      return "test-case";
    case "mind_topic":
      return "mind-topic";
    case "er_domain":
      return "er-domain";
    case "note":
      return "note";
    case "text":
      return "text";
    default:
      return nt || "class";
  }
}

const COMPACT_PSEUDO_KINDS = new Set([
  "initial-state",
  "final-state",
  "decision",
  "port",
  "fork-join",
  "dfd-anchor",
]);

const NON_CONNECTABLE_CONTAINER_KINDS = new Set([
  "combined-fragment",
  "swimlane",
  "system-boundary",
  "text",
]);

const FOUR_HANDLE_SHAPE_KINDS = new Set([
  "use-case",
  "er-attribute",
  "mind-topic",
  "decision",
  "er-relationship",
  "initial-state",
  "final-state",
  "dfd-anchor",
  "port",
]);

const BORDER_HANDLE_PERCENTS = [25, 50, 75] as const;

const INVISIBLE_COMPAT_STYLE: CSSProperties = {
  opacity: 0,
  pointerEvents: "none",
  width: 1,
  height: 1,
  border: "none",
  background: "transparent",
};

/** 解析成员名称开头的 `static ` / `abstract ` 修饰符并剥离前缀 */
function parseMemberModifiers(rawName: string): {
  displayName: string;
  isStatic: boolean;
  isAbstract: boolean;
} {
  let name = rawName.trimStart();
  let isStatic = false;
  let isAbstract = false;
  let matched = true;
  while (matched) {
    matched = false;
    if (/^static\s+/i.test(name)) {
      isStatic = true;
      name = name.replace(/^static\s+/i, "");
      matched = true;
    } else if (/^abstract\s+/i.test(name)) {
      isAbstract = true;
      name = name.replace(/^abstract\s+/i, "");
      matched = true;
    }
  }
  return { displayName: name || rawName, isStatic, isAbstract };
}

export function PolymorphicNode({ data, selected }: NodeProps<ModelingFlowNode>) {
  const {
    presentation,
    element,
    diagramKind,
    erDisplayMode: rawErDisplayMode,
    namingMode: rawNamingMode,
    isFrameOnly,
    childDiagrams,
    lensMode,
    gapInfo,
    traceRowMap,
    isLinkSource,
    activations,
    destroyedAtOffset,
    fragmentSafeLabelRightPx,
    onDrillDown,
    onDropRequirement,
    onResizeNode,
  } = data;

  const erDisplayMode: ErDisplayMode = rawErDisplayMode ?? "both";
  const namingMode: NamingMode = rawNamingMode ?? "logical";
  const [dragOverReq, setDragOverReq] = useState(false);
  const [resizingSize, setResizingSize] = useState<{ w: number; h: number } | null>(
    null
  );

  const kind = normalizeNodeType(presentation.node_type, element);
  const isTimingTrack = kind === "lifeline" && diagramKind === "timing";
  const isFrameOnlyContainer =
    Boolean(isFrameOnly) ||
    isTimingTrack ||
    kind === "combined-fragment" ||
    kind === "system-boundary" ||
    kind === "swimlane" ||
    kind === "package";

  const resolveTitle = (fallback: string): string =>
    element
      ? resolveDisplayName(element.name, element.logical_name, namingMode)
      : presentation.custom_title?.trim() || fallback;

  const resolveSubTitle = (): string =>
    element
      ? resolveSecondaryName(element.name, element.logical_name, namingMode)
      : "";
  const hideAgentPill =
    lensMode === "diff" ||
    element?.origin === "reversed" ||
    element?.tags?.gap_summary_node === "true";
  const showAgentAdded = Boolean(element?.agent_added && !hideAgentPill);
  const tint = presentation.view.color_token || "default";
  const isOrphanWithLens =
    lensMode === "req" && element !== null && element.requirement_ids.length === 0;
  const diffGapStatus =
    lensMode === "diff" && gapInfo && gapInfo.status !== "none"
      ? gapInfo.status
      : null;
  const diffGapClass =
    diffGapStatus === "aligned"
      ? " gap-aligned"
      : diffGapStatus === "unimplemented" || diffGapStatus === "unimplemented_hub"
        ? " gap-unimplemented"
        : diffGapStatus === "drift"
          ? " gap-drift"
          : diffGapStatus === "shadow" || diffGapStatus === "shadow_hub"
            ? " gap-shadow"
            : "";

  const nodeW = resizingSize?.w ?? presentation.w;
  const nodeH = resizingSize?.h ?? presentation.h;
  const isCompactPseudo = COMPACT_PSEUDO_KINDS.has(kind);
  const isNonConnectableContainer = NON_CONNECTABLE_CONTAINER_KINDS.has(kind);

  const isIoParallelogram =
    kind === "object-node" && Boolean(element?.stereotypes.includes("io"));
  const isDocumentShape =
    kind === "artifact" && Boolean(element?.stereotypes.includes("document"));

  const cols = element?.columns ?? [];
  const isExplicitTableEntity =
    presentation.node_type.toLowerCase() === "er-table-entity" ||
    kind === "er-table-entity" ||
    kind === "table";
  const isConceptualEr =
    (kind === "er-entity" || kind === "er-table-entity" || kind === "table") &&
    (erDisplayMode === "conceptual" ||
      (!isExplicitTableEntity && cols.length === 0));
  const isErCompartmentEntity =
    (kind === "er-entity" || kind === "er-table-entity" || kind === "table") &&
    !isConceptualEr;

  const handleDragOver = (ev: DragEvent) => {
    if (!element) return;
    if (ev.dataTransfer.types.includes("application/astahrust-req")) {
      ev.preventDefault();
      ev.dataTransfer.dropEffect = "link";
      setDragOverReq(true);
    }
  };

  const handleDragLeave = () => {
    if (dragOverReq) setDragOverReq(false);
  };

  const handleDrop = (ev: DragEvent) => {
    setDragOverReq(false);
    if (!element) return;
    const reqId = ev.dataTransfer.getData("application/astahrust-req");
    if (reqId) {
      ev.preventDefault();
      ev.stopPropagation();
      onDropRequirement(element.id, reqId);
    }
  };

  let extraClass = "";
  if (kind === "use-case") extraClass = "node-usecase";
  else if (kind === "actor") extraClass = "node-actor";
  else if (kind === "system-boundary") extraClass = "node-boundary";
  else if (kind === "lifeline") extraClass = "node-lifeline";
  else if (kind === "combined-fragment") extraClass = "node-fragment";
  else if (kind === "process") extraClass = "node-dfd-process";
  else if (kind === "external-entity") extraClass = "node-dfd-entity";
  else if (kind === "data-store") extraClass = "node-dfd-store";
  else if (kind === "state") extraClass = "node-state";
  else if (kind === "initial-state") extraClass = "node-state-init";
  else if (kind === "final-state") extraClass = "node-state-final";

  const isAutoHeight =
    kind === "class" ||
    kind === "interface" ||
    kind === "service" ||
    kind === "enum" ||
    kind === "abstract-class" ||
    kind === "value-object" ||
    kind === "er-domain" ||
    isErCompartmentEntity ||
    kind === "state" ||
    kind === "requirement" ||
    kind === "test-case";

  const isTransparentShell =
    kind === "decision" ||
    kind === "fork-join" ||
    kind === "package" ||
    kind === "actor" ||
    kind === "lifeline" ||
    kind === "text" ||
    kind === "node" ||
    kind === "er-attribute" ||
    kind === "er-relationship" ||
    kind === "dfd-anchor" ||
    isIoParallelogram ||
    isDocumentShape;

  const surfaceRadius = (() => {
    switch (kind) {
      case "process":
        return 8;
      case "state":
        return 10;
      case "use-case":
      case "mind-topic":
        return 999;
      case "action":
        return 12;
      case "initial-state":
      case "final-state":
      case "dfd-anchor":
        return 999;
      case "data-store":
        return 0;
      default:
        return 2;
    }
  })();

  const surfaceLayoutStyle: CSSProperties = (() => {
    switch (kind) {
      case "decision":
      case "fork-join":
      case "er-attribute":
      case "er-relationship":
      case "dfd-anchor":
        return {
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        };
      case "package":
        return {
          display: "flex",
          flexDirection: "column",
        };
      case "swimlane":
        return {
          background: "var(--fragment-bg)",
          borderStyle: "solid",
          borderWidth: 1.2,
          borderColor: "var(--border-strong)",
          display: "flex",
          flexDirection: "column",
        };
      case "text":
        return {
          padding: "4px 6px",
        };
      case "mind-topic":
      case "use-case":
        return {
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          padding: "6px 14px",
          textAlign: "center",
        };
      case "action":
        return {
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: "6px 12px",
          textAlign: "center",
        };
      case "port":
        return {
          borderWidth: 1.5,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          background: "var(--node-header)",
        };
      case "actor":
        return {
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          gap: 3,
        };
      case "lifeline":
        return {
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
        };
      case "process":
      case "external-entity":
        return {
          display: "flex",
          flexDirection: "column",
          ...(kind === "external-entity"
            ? { alignItems: "center", justifyContent: "center", padding: "6px 10px", textAlign: "center" }
            : {}),
        };
      case "data-store":
        return {
          display: "flex",
          flexDirection: "row",
          alignItems: "stretch",
        };
      case "combined-fragment":
        return {
          display: "flex",
          flexDirection: "column",
          position: "relative",
          background: "transparent",
          pointerEvents: "none",
        };
      case "final-state":
        return {
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        };
      default:
        return {};
    }
  })();

  // 最外层壳保持 overflow: visible，确保连接锚点、Resize 手柄与角标不被切边
  const outerBoxStyle: CSSProperties = {
    width: nodeW,
    ...(isAutoHeight ? { minHeight: nodeH } : { height: nodeH }),
    position: "relative",
    overflow: "visible",
    borderRadius: surfaceRadius,
    ...(isTransparentShell
      ? {
          background: "transparent",
          borderColor:
            kind === "text" && selected ? "var(--accent)" : "transparent",
          borderStyle: kind === "text" && selected ? "dashed" : "solid",
          boxShadow: "none",
        }
      : {}),
    ...(kind === "data-store"
      ? {
          ...(tint === "default" ? { background: "var(--node-bg)" } : {}),
          borderTop: `1.8px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
          borderBottom: `1.8px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
          borderLeft: `1.8px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
          borderRight: "none",
          boxShadow: "none",
        }
      : {}),
    ...(kind === "combined-fragment"
      ? {
          background: "transparent",
          borderColor: selected ? "var(--accent)" : "var(--border-strong)",
          boxShadow: "none",
          pointerEvents: "none",
        }
      : {}),
    ...(kind === "swimlane"
      ? {
          background: "transparent",
          borderColor: "transparent",
          boxShadow: "none",
        }
      : {}),
    ...(isFrameOnlyContainer || kind === "lifeline" ? { pointerEvents: "none" } : {}),
    ...(isFrameOnlyContainer &&
    kind !== "combined-fragment" &&
    kind !== "swimlane" &&
    kind !== "system-boundary" &&
    !isTimingTrack
      ? { background: "rgba(128, 128, 128, 0.02)" }
      : {}),
    ...(dragOverReq
      ? {
          outline: "2px solid var(--accent)",
          outlineOffset: 3,
        }
      : {}),
  };

  // 内部表面层负责圆角/形状与内容裁剪
  const surfaceStyle: CSSProperties = {
    width: "100%",
    ...(isAutoHeight ? { minHeight: nodeH } : { height: "100%" }),
    position: "relative",
    borderRadius: surfaceRadius,
    overflow:
      kind === "node" ||
      kind === "port" ||
      kind === "decision" ||
      kind === "actor" ||
      kind === "lifeline"
        ? "visible"
        : "hidden",
    ...surfaceLayoutStyle,
    ...(isFrameOnlyContainer || kind === "lifeline" ? { pointerEvents: "none" } : {}),
  };

  /** 渲染标准化边框连接点：容器禁用；生命线头框+干线；椭圆菱形4切点；常规矩形四边12锚点 */
  const renderHandles = () => {
    if (isNonConnectableContainer) {
      return null;
    }

    const compatHandles = (
      <>
        <Handle
          type="target"
          position={Position.Top}
          id="t-top"
          className="compat-hidden-handle"
          style={INVISIBLE_COMPAT_STYLE}
        />
        <Handle
          type="target"
          position={Position.Left}
          id="t-left"
          className="compat-hidden-handle"
          style={INVISIBLE_COMPAT_STYLE}
        />
        <Handle
          type="source"
          position={Position.Bottom}
          id="s-bottom"
          className="compat-hidden-handle"
          style={INVISIBLE_COMPAT_STYLE}
        />
        <Handle
          type="source"
          position={Position.Right}
          id="s-right"
          className="compat-hidden-handle"
          style={INVISIBLE_COMPAT_STYLE}
        />
      </>
    );

    if (kind === "lifeline") {
      if (isTimingTrack) {
        return (
          <>
            {compatHandles}
            <Handle type="source" position={Position.Top} id="top-2" />
            <Handle type="source" position={Position.Right} id="right-2" />
            <Handle type="source" position={Position.Bottom} id="bottom-2" />
            <Handle type="source" position={Position.Left} id="left-2" />
          </>
        );
      }
      return (
        <>
          {compatHandles}
          <Handle type="source" position={Position.Top} id="top-2" />
          <Handle
            type="source"
            position={Position.Right}
            id="right-2"
            style={{ top: 19 }}
          />
          <Handle type="source" position={Position.Bottom} id="bottom-2" />
          <Handle
            type="source"
            position={Position.Left}
            id="left-2"
            style={{ top: 19 }}
          />
          <Handle
            type="source"
            position={Position.Right}
            id="lifeline-stem"
            className="lifeline-stem-handle"
            style={{
              position: "absolute",
              left: "50%",
              right: "auto",
              top: 38,
              bottom: 0,
              width: 8,
              height: "calc(100% - 38px)",
              transform: "translateX(-50%)",
              border: "none",
              borderRadius: 0,
              cursor: "crosshair",
            }}
          />
        </>
      );
    }

    if (FOUR_HANDLE_SHAPE_KINDS.has(kind)) {
      return (
        <>
          {compatHandles}
          <Handle type="source" position={Position.Top} id="top-2" />
          <Handle type="source" position={Position.Right} id="right-2" />
          <Handle type="source" position={Position.Bottom} id="bottom-2" />
          <Handle type="source" position={Position.Left} id="left-2" />
        </>
      );
    }

    // 常规矩形图元：四边各 3 个精确骑在边框线上的可连接点 (25% / 50% / 75%)
    const edgeSides: Array<{
      prefix: string;
      position: Position;
      axis: "left" | "top";
    }> = [
      { prefix: "top", position: Position.Top, axis: "left" },
      { prefix: "right", position: Position.Right, axis: "top" },
      { prefix: "bottom", position: Position.Bottom, axis: "left" },
      { prefix: "left", position: Position.Left, axis: "top" },
    ];

    return (
      <>
        {compatHandles}
        {edgeSides.flatMap((side) =>
          BORDER_HANDLE_PERCENTS.map((pct, idx) => (
            <Handle
              key={`${side.prefix}-${idx + 1}`}
              type="source"
              position={side.position}
              id={`${side.prefix}-${idx + 1}`}
              style={{ [side.axis]: `${pct}%` }}
            />
          ))
        )}
      </>
    );
  };

  const renderCoverageBadge = () => {
    if (!element) return null;
    if (lensMode === "diff" && gapInfo && diffGapStatus) {
      if (diffGapStatus === "aligned") {
        return (
          <span className="gap-pill aligned" title="设计与代码已关联">
            ✓
          </span>
        );
      }
      if (diffGapStatus === "unimplemented" || diffGapStatus === "unimplemented_hub") {
        return (
          <span className="gap-pill unimplemented" title="设计尚未在代码侧实现">
            待开发
          </span>
        );
      }
      if (diffGapStatus === "drift") {
        const isPartialHub =
          element.tags?.gap_role === "drift_or_partial" ||
          (gapInfo.missingItems.length === 0 && gapInfo.extraItems.length === 0);
        return (
          <span
            className="gap-pill drift"
            title={
              isPartialHub
                ? "部分已实现，仍含待开发或差异项"
                : `契约差异：缺失 ${gapInfo.missingItems.length} / 新增 ${gapInfo.extraItems.length}`
            }
          >
            {isPartialHub
              ? "含待开发"
              : `≠ -${gapInfo.missingItems.length}/+${gapInfo.extraItems.length}`}
          </span>
        );
      }
      if (diffGapStatus === "shadow" || diffGapStatus === "shadow_hub") {
        return (
          <span className="gap-pill shadow" title="尚未纳管进正向设计">
            未纳管
          </span>
        );
      }
      return null;
    }
    if (lensMode !== "req") return null;
    if (
      element.kind === "note" ||
      element.kind === "text" ||
      element.kind === "system_boundary" ||
      element.kind === "combined_fragment" ||
      element.kind === "initial_state" ||
      element.kind === "final_state" ||
      element.kind === "initial_node" ||
      element.kind === "final_node" ||
      element.kind === "decision" ||
      element.kind === "choice_state" ||
      element.kind === "fork_join" ||
      element.kind === "port"
    ) {
      return null;
    }
    const reqIds = element.requirement_ids;
    if (reqIds.length === 0) {
      return (
        <span
          className="coverage-pill orphan"
          title="触发 DES-ORPHAN-01：无需求来源依据"
        >
          ? 无需求依据
        </span>
      );
    }
    const hasOpenOrShallow = reqIds.some((rid) => {
      const row = traceRowMap[rid];
      return (
        !row || row.status !== "confirmed" || row.conclusion !== "full_loop"
      );
    });
    if (hasOpenOrShallow) {
      return (
        <span
          className="coverage-pill warn"
          title="关联需求包含待确认假设或尚未全链路闭环"
        >
          ⚠ 含待确认
        </span>
      );
    }
    return (
      <span
        className="coverage-pill ok"
        title="关联需求已全部确认且设计闭环"
      >
        ✓ {reqIds.length} 项需求
      </span>
    );
  };

  /** 渲染 ER 属性列单行（支持主键/外键/非空/唯一徽标与逻辑/物理/双名切换） */
  const renderErColumnRow = (
    c: NonNullable<SemanticElement["columns"]>[number],
    idx: number
  ) => {
    const colDisplay =
      erDisplayMode === "logical"
        ? c.logical_name || c.name
        : erDisplayMode === "physical"
          ? c.name
          : c.logical_name
            ? `${c.logical_name} / ${c.name}`
            : c.name;
    return (
      <div key={`${c.name}-${idx}`} className="er-row">
        <span className="er-row-left">
          <span className="er-badges">
            {c.pk && <span className="er-badge er-pk">PK</span>}
            {c.fk && <span className="er-badge er-fk">FK</span>}
            {c.not_null && <span className="er-badge er-nn">NN</span>}
            {c.unique && <span className="er-badge er-uq">UQ</span>}
          </span>
          <span className="er-col-name" title={colDisplay}>
            {colDisplay}
          </span>
        </span>
        <span className="er-col-type">{c.data_type}</span>
      </div>
    );
  };

  const renderBody = () => {
    if (kind === "initial-state") {
      return null;
    }
    if (kind === "final-state") {
      return (
        <div
          className="state-final-inner"
          style={{
            width: "66%",
            height: "66%",
            borderRadius: "50%",
            background: selected ? "var(--accent)" : "var(--text-primary)",
          }}
        />
      );
    }
    if (kind === "port") {
      const portLabel = element
        ? formatInlineBilingualName(element.name, element.logical_name, namingMode)
        : (presentation.custom_title?.trim() ?? "");
      return (
        <div
          title={portLabel || "端口"}
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
          }}
        >
          {portLabel && (
            <div
              style={{
                position: "absolute",
                top: "100%",
                left: "50%",
                transform: "translateX(-50%)",
                marginTop: 3,
                fontSize: 10,
                color: "var(--text-secondary)",
                whiteSpace: "nowrap",
                pointerEvents: "none",
              }}
            >
              {portLabel}
            </div>
          )}
        </div>
      );
    }
    if (kind === "decision") {
      const label =
        presentation.custom_title?.trim() ||
        (element?.name && element.name !== "判断" && element.name !== "分支"
          ? formatInlineBilingualName(element.name, element.logical_name, namingMode)
          : "");
      const isLargeDecision = nodeW >= 96 && nodeH >= 48;
      return (
        <>
          <svg
            style={{
              ...(isLargeDecision
                ? { position: "absolute", inset: 0, pointerEvents: "none" }
                : {}),
              width: "100%",
              height: "100%",
              overflow: "visible",
            }}
            viewBox="0 0 40 40"
            preserveAspectRatio="none"
          >
            <polygon
              points="20,1 39,20 20,39 1,20"
              fill="var(--node-bg)"
              stroke={selected ? "var(--accent)" : "var(--node-border)"}
              strokeWidth="1.8"
              vectorEffect="non-scaling-stroke"
            />
          </svg>
          {label &&
            (isLargeDecision ? (
              <div
                style={{
                  position: "relative",
                  zIndex: 1,
                  padding: "8px 28px",
                  fontSize: 11,
                  fontWeight: 600,
                  lineHeight: 1.25,
                  color: "var(--text-primary)",
                  textAlign: "center",
                  whiteSpace: "normal",
                  wordBreak: "break-word",
                  overflowWrap: "anywhere",
                  maxWidth: "100%",
                  pointerEvents: "none",
                }}
              >
                {label}
              </div>
            ) : (
              <div
                style={{
                  position: "absolute",
                  top: "100%",
                  left: "50%",
                  transform: "translateX(-50%)",
                  marginTop: 3,
                  maxWidth: Math.max(96, nodeW + 44),
                  fontSize: 10,
                  lineHeight: 1.2,
                  color: "var(--text-secondary)",
                  textAlign: "center",
                  whiteSpace: "normal",
                  wordBreak: "break-word",
                  pointerEvents: "none",
                }}
              >
                {label}
              </div>
            ))}
        </>
      );
    }
    if (kind === "fork-join") {
      const isHorizontal = nodeW >= nodeH;
      return (
        <div
          style={{
            width: isHorizontal ? "100%" : Math.min(8, Math.max(6, nodeW)),
            height: isHorizontal ? Math.min(8, Math.max(6, nodeH)) : "100%",
            borderRadius: 2,
            background: selected ? "var(--accent)" : "var(--text-primary)",
          }}
        />
      );
    }
    if (kind === "dfd-anchor") {
      const code =
        element?.code ||
        presentation.custom_title ||
        element?.name ||
        "A1";
      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            borderRadius: "50%",
            background: "var(--node-bg)",
            border: `1.8px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
            boxShadow: selected ? "var(--node-shadow-sel)" : "var(--node-shadow)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            position: "relative",
          }}
          title={element?.name || code}
        >
          <div
            style={{
              position: "absolute",
              inset: 3,
              borderRadius: "50%",
              border: `1px solid ${selected ? "var(--accent)" : "var(--border-strong)"}`,
              pointerEvents: "none",
            }}
          />
          <span
            style={{
              fontFamily: "var(--font-mono)",
              fontSize: 10.5,
              fontWeight: 700,
              color: "var(--text-primary)",
            }}
          >
            {code}
          </span>
        </div>
      );
    }
    if (kind === "er-attribute") {
      const title = resolveTitle("属性");
      const subTitle = resolveSubTitle();
      const isPk = element?.stereotypes.includes("pk") ?? false;
      const isMultivalued = element?.stereotypes.includes("multivalued") ?? false;
      const isDerived = element?.stereotypes.includes("derived") ?? false;
      const w = Math.max(40, nodeW);
      const h = Math.max(24, nodeH);
      const cx = w / 2;
      const cy = h / 2;
      const rx = Math.max(8, w / 2 - 1);
      const ry = Math.max(6, h / 2 - 1);
      const strokeColor = selected ? "var(--accent)" : "var(--node-border)";

      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            padding: "4px 12px",
            textAlign: "center",
          }}
        >
          <svg
            viewBox={`0 0 ${w} ${h}`}
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              pointerEvents: "none",
            }}
          >
            <ellipse
              cx={cx}
              cy={cy}
              rx={rx}
              ry={ry}
              fill="var(--node-bg)"
              stroke={strokeColor}
              strokeWidth="1.5"
              strokeDasharray={isDerived ? "5 3" : undefined}
            />
            {isMultivalued && (
              <ellipse
                cx={cx}
                cy={cy}
                rx={Math.max(4, rx - 4)}
                ry={Math.max(3, ry - 4)}
                fill="none"
                stroke={strokeColor}
                strokeWidth="1.2"
              />
            )}
          </svg>
          <span
            style={{
              position: "relative",
              zIndex: 1,
              fontSize: 11.5,
              fontWeight: isPk ? 700 : 500,
              textDecoration: isPk ? "underline" : "none",
              color: "var(--text-primary)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
              maxWidth: "100%",
            }}
          >
            {title}
          </span>
          {subTitle && (
            <span
              className="uml-sub-label"
              style={{
                position: "relative",
                zIndex: 1,
                fontSize: 9.5,
                maxWidth: "100%",
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {subTitle}
            </span>
          )}
        </div>
      );
    }
    if (kind === "er-relationship") {
      const title = resolveTitle("联系");
      const subTitle = resolveSubTitle();
      const isIdentifying = element?.stereotypes.includes("identifying") ?? false;
      const w = Math.max(48, nodeW);
      const h = Math.max(32, nodeH);
      const cx = w / 2;
      const cy = h / 2;
      const strokeColor = selected ? "var(--accent)" : "var(--node-border)";

      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            padding: "4px 18px",
            textAlign: "center",
          }}
        >
          <svg
            viewBox={`0 0 ${w} ${h}`}
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              pointerEvents: "none",
            }}
          >
            <polygon
              points={`${cx},1 ${w - 1},${cy} ${cx},${h - 1} 1,${cy}`}
              fill="var(--node-bg)"
              stroke={strokeColor}
              strokeWidth="1.5"
            />
            {isIdentifying && (
              <polygon
                points={`${cx},7 ${w - 9},${cy} ${cx},${h - 7} 9,${cy}`}
                fill="none"
                stroke={strokeColor}
                strokeWidth="1.2"
              />
            )}
          </svg>
          <span
            style={{
              position: "relative",
              zIndex: 1,
              fontSize: 11.5,
              fontWeight: 600,
              color: "var(--text-primary)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
              maxWidth: "100%",
            }}
          >
            {title}
          </span>
          {subTitle && (
            <span
              className="uml-sub-label"
              style={{
                position: "relative",
                zIndex: 1,
                fontSize: 9.5,
                maxWidth: "100%",
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {subTitle}
            </span>
          )}
        </div>
      );
    }
    if (isConceptualEr) {
      const title = resolveTitle("实体");
      const subTitle = resolveSubTitle();
      const isWeak = element?.stereotypes.includes("weak") ?? false;
      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            padding: "8px 14px",
            textAlign: "center",
          }}
        >
          {isWeak && (
            <div
              style={{
                position: "absolute",
                inset: 3,
                border: `1.3px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
                borderRadius: 1,
                pointerEvents: "none",
              }}
            />
          )}
          <span
            style={{
              position: "relative",
              zIndex: 1,
              fontSize: 12.5,
              fontWeight: 600,
              color: "var(--text-primary)",
              wordBreak: "break-word",
            }}
          >
            {title}
          </span>
          {subTitle && (
            <span className="uml-sub-label" style={{ position: "relative", zIndex: 1 }}>
              {subTitle}
            </span>
          )}
        </div>
      );
    }
    if (isErCompartmentEntity) {
      const physName = element?.name ?? presentation.custom_title ?? "Entity";
      const logName = element?.logical_name || physName;
      const headerTitle = erDisplayMode === "logical" ? logName : physName;
      const headerSub =
        erDisplayMode === "both" && logName !== physName ? logName : "";
      const stereo = element?.stereotypes.includes("view")
        ? "«view»"
        : "«entity»";
      const pkCols = cols.filter((c) => c.pk);
      const nonPkCols = cols.filter((c) => !c.pk);

      return (
        <>
          <div className="uml-box-header">
            <div className="uml-stereotype">{stereo}</div>
            <div className="uml-name">{headerTitle}</div>
            {headerSub && <div className="uml-sub-label">{headerSub}</div>}
          </div>
          {presentation.view.show_attributes && (
            <>
              <div className="uml-compartment">
                {pkCols.length === 0 ? (
                  <div className="uml-member-empty">(无主键)</div>
                ) : (
                  pkCols.map((c, idx) => renderErColumnRow(c, idx))
                )}
              </div>
              <div className="uml-compartment">
                {nonPkCols.length === 0 ? (
                  <div className="uml-member-empty">(无普通属性)</div>
                ) : (
                  nonPkCols.map((c, idx) => renderErColumnRow(c, idx))
                )}
              </div>
            </>
          )}
        </>
      );
    }
    if (kind === "package") {
      const pkgTitle = element
        ? formatInlineBilingualName(element.name, element.logical_name, namingMode)
        : (presentation.custom_title?.trim() || "Package");
      return (
        <>
          <div
            className="frame-hit-zone"
            style={{
              alignSelf: "flex-start",
              minWidth: 72,
              maxWidth: "68%",
              height: 21,
              padding: "0 10px",
              display: "flex",
              alignItems: "center",
              background: "var(--node-header)",
              border: `1.2px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
              borderBottom: "none",
              borderRadius: "3px 3px 0 0",
              fontSize: 11,
              fontWeight: 600,
              color: "var(--text-primary)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
              pointerEvents: "auto",
            }}
          >
            {pkgTitle}
          </div>
          <div
            style={{
              flex: 1,
              background: "var(--boundary-bg)",
              border: `1.2px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
              borderRadius: "0 3px 3px 3px",
              pointerEvents: "none",
            }}
          />
        </>
      );
    }
    if (kind === "swimlane") {
      const laneTitle = element
        ? formatInlineBilingualName(element.name, element.logical_name, namingMode)
        : (presentation.custom_title?.trim() || "泳道");
      return (
        <>
          <div
            className="frame-hit-zone"
            style={{
              height: 28,
              padding: "0 10px",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              borderBottom: "1px solid var(--border-strong)",
              background: "var(--node-header)",
              fontSize: 11.5,
              fontWeight: 600,
              color: "var(--text-primary)",
              pointerEvents: "auto",
            }}
          >
            {laneTitle}
          </div>
          <div style={{ flex: 1, pointerEvents: "none" }} />
        </>
      );
    }
    if (kind === "component") {
      const title = resolveTitle("Component");
      const subTitle = resolveSubTitle();
      const stereo = element?.stereotypes[0] || "«component»";
      return (
        <div
          style={{
            height: "100%",
            display: "flex",
            flexDirection: "column",
            position: "relative",
          }}
        >
          {/* UML 2.x 标准右上角 16×16 小组件图标（左侧两耳块填充底色遮断主体左竖线） */}
          <svg
            width="16"
            height="16"
            viewBox="0 0 16 16"
            style={{
              position: "absolute",
              top: 6,
              right: 6,
              color: "var(--text-secondary)",
              pointerEvents: "none",
            }}
          >
            <rect
              x="4"
              y="1"
              width="11"
              height="14"
              fill="var(--node-bg)"
              stroke="currentColor"
              strokeWidth="1.2"
            />
            <rect
              x="1"
              y="4"
              width="6"
              height="3"
              fill="var(--node-bg)"
              stroke="currentColor"
              strokeWidth="1.2"
            />
            <rect
              x="1"
              y="9"
              width="6"
              height="3"
              fill="var(--node-bg)"
              stroke="currentColor"
              strokeWidth="1.2"
            />
          </svg>
          <div
            className={isFrameOnlyContainer ? "frame-hit-zone" : undefined}
            style={{
              flex: isFrameOnlyContainer ? undefined : 1,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: isFrameOnlyContainer ? "flex-start" : "center",
              padding: "10px 26px 10px 12px",
              textAlign: "center",
              pointerEvents: isFrameOnlyContainer ? "auto" : undefined,
            }}
          >
            <div className="uml-stereotype">{stereo}</div>
            <div className="uml-name">{title}</div>
            {subTitle && <div className="uml-sub-label">{subTitle}</div>}
          </div>
        </div>
      );
    }
    if (kind === "node") {
      const title = resolveTitle("Node");
      const subTitle = resolveSubTitle();
      const stereo = element?.stereotypes[0] || "«device»";
      const w = Math.max(80, nodeW);
      const h = Math.max(44, nodeH);
      const d = 5;
      const strokeColor = selected ? "var(--accent)" : "var(--node-border)";
      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
          }}
        >
          {/* 右上 45° 斜二测 3D 立方体立体外框（5px 顶面 + 5px 侧面） */}
          <svg
            viewBox={`0 0 ${w} ${h}`}
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              pointerEvents: "none",
            }}
          >
            <polygon
              points={`0.8,${d + 0.5} ${d + 0.8},0.8 ${w - 0.8},0.8 ${w - d - 0.8},${d + 0.5}`}
              fill="var(--node-header)"
              stroke={strokeColor}
              strokeWidth="1.2"
              strokeLinejoin="round"
            />
            <polygon
              points={`${w - d - 0.8},${d + 0.5} ${w - 0.8},0.8 ${w - 0.8},${h - d - 0.8} ${w - d - 0.8},${h - 0.8}`}
              fill="var(--bg-panel-alt)"
              stroke={strokeColor}
              strokeWidth="1.2"
              strokeLinejoin="round"
            />
            <rect
              x={0.8}
              y={d + 0.5}
              width={w - d - 1.6}
              height={h - d - 1.3}
              fill="var(--node-bg)"
              stroke={strokeColor}
              strokeWidth="1.2"
            />
          </svg>
          <div
            style={{
              position: "absolute",
              top: d,
              left: 0,
              right: d,
              bottom: 0,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: isFrameOnlyContainer ? "flex-start" : "center",
              padding: "6px 10px",
              textAlign: "center",
              pointerEvents: isFrameOnlyContainer ? "none" : undefined,
            }}
          >
            <div
              className={isFrameOnlyContainer ? "frame-hit-zone" : undefined}
              style={
                isFrameOnlyContainer
                  ? { pointerEvents: "auto", padding: "2px 8px" }
                  : undefined
              }
            >
              <div className="uml-stereotype">{stereo}</div>
              <div className="uml-name">{title}</div>
              {subTitle && <div className="uml-sub-label">{subTitle}</div>}
            </div>
          </div>
        </div>
      );
    }
    if (isDocumentShape) {
      const title = resolveTitle("文档");
      const subTitle = resolveSubTitle();
      const w = Math.max(60, nodeW);
      const h = Math.max(40, nodeH);
      const wavePath = `M 1 1 H ${w - 1} V ${h - 10} Q ${w * 0.75} ${h - 19}, ${w * 0.5} ${h - 9} T 1 ${h - 7} Z`;
      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            padding: "6px 12px 14px",
            textAlign: "center",
          }}
        >
          <svg
            viewBox={`0 0 ${w} ${h}`}
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              pointerEvents: "none",
            }}
          >
            <path
              d={wavePath}
              fill="var(--node-bg)"
              stroke={selected ? "var(--accent)" : "var(--node-border)"}
              strokeWidth="1.4"
            />
          </svg>
          <div className="uml-stereotype" style={{ position: "relative", zIndex: 1 }}>
            «document»
          </div>
          <div className="uml-name" style={{ position: "relative", zIndex: 1 }}>
            {title}
          </div>
          {subTitle && (
            <div className="uml-sub-label" style={{ position: "relative", zIndex: 1 }}>
              {subTitle}
            </div>
          )}
        </div>
      );
    }
    if (kind === "artifact") {
      const title = resolveTitle("Artifact");
      const subTitle = resolveSubTitle();
      const stereo = element?.stereotypes[0] || "«artifact»";
      return (
        <div
          style={{
            height: "100%",
            position: "relative",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            padding: "8px 26px 8px 12px",
            textAlign: "center",
          }}
        >
          {/* 右上角折角文档徽记 */}
          <svg
            width="15"
            height="18"
            viewBox="0 0 16 20"
            style={{
              position: "absolute",
              top: 6,
              right: 7,
              color: "var(--text-secondary)",
              pointerEvents: "none",
            }}
          >
            <path
              d="M2 1 H10 L14 5 V19 H2 Z"
              fill="var(--node-bg)"
              stroke="currentColor"
              strokeWidth="1.2"
            />
            <path
              d="M10 1 V5 H14"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.2"
            />
          </svg>
          <div className="uml-stereotype">{stereo}</div>
          <div className="uml-name">{title}</div>
          {subTitle && <div className="uml-sub-label">{subTitle}</div>}
        </div>
      );
    }
    if (isIoParallelogram) {
      const title = resolveTitle("输入 / 输出");
      const subTitle = resolveSubTitle();
      const w = Math.max(60, nodeW);
      const h = Math.max(36, nodeH);
      const skew = Math.min(18, Math.round(w * 0.14));
      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            padding: `6px ${skew + 8}px`,
            textAlign: "center",
          }}
        >
          <svg
            viewBox={`0 0 ${w} ${h}`}
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              pointerEvents: "none",
            }}
          >
            <polygon
              points={`${skew},1 ${w - 1},1 ${w - 1 - skew},${h - 1} 1,${h - 1}`}
              fill="var(--node-bg)"
              stroke={selected ? "var(--accent)" : "var(--node-border)"}
              strokeWidth="1.4"
            />
          </svg>
          <div
            style={{
              position: "relative",
              zIndex: 1,
              fontSize: 12,
              fontWeight: 600,
              color: "var(--text-primary)",
            }}
          >
            {title}
          </div>
          {subTitle && (
            <div className="uml-sub-label" style={{ position: "relative", zIndex: 1 }}>
              {subTitle}
            </div>
          )}
        </div>
      );
    }
    if (kind === "object-node") {
      const title = resolveTitle("Object");
      const subTitle = resolveSubTitle();
      const attrSummary =
        element && element.attributes.length > 0
          ? element.attributes
              .slice(0, 2)
              .map(
                (a) =>
                  `${resolveDisplayName(a.name, a.logical_name, namingMode)}: ${a.data_type}`
              )
              .join(", ")
          : element?.description || "";
      return (
        <div
          style={{
            height: "100%",
            display: "flex",
            flexDirection: "column",
            justifyContent: "center",
          }}
        >
          <div
            style={{
              padding: "6px 10px",
              textAlign: "center",
              fontSize: 12,
              fontWeight: 600,
              textDecoration: "underline",
              color: "var(--text-primary)",
            }}
          >
            {title}
            {subTitle && <div className="uml-sub-label">{subTitle}</div>}
          </div>
          {attrSummary && (
            <div
              style={{
                borderTop: "1px solid var(--border-subtle)",
                padding: "4px 8px",
                textAlign: "center",
                fontFamily: "var(--font-mono)",
                fontSize: 10,
                color: "var(--text-secondary)",
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {attrSummary}
            </div>
          )}
        </div>
      );
    }
    if (kind === "action") {
      const title = resolveTitle("动作");
      const subTitle = resolveSubTitle();
      return (
        <div
          style={{
            fontSize: 12,
            fontWeight: 500,
            color: "var(--text-primary)",
          }}
        >
          <div>{title}</div>
          {subTitle && <div className="uml-sub-label">{subTitle}</div>}
        </div>
      );
    }
    if (kind === "requirement" || kind === "test-case") {
      const isTestCase = kind === "test-case";
      const badge = isTestCase ? "«testCase»" : "«requirement»";
      const title = resolveTitle(isTestCase ? "测试用例" : "系统需求");
      const subTitle = resolveSubTitle();
      const code = element?.code ?? "";
      const desc = element?.description ?? "";
      return (
        <>
          <div className="uml-box-header">
            <div
              className="uml-stereotype"
              style={{
                color: isTestCase ? "var(--status-ok)" : "var(--accent-text)",
              }}
            >
              {badge}
            </div>
            <div className="uml-name">
              {code ? `${code} ` : ""}
              {title}
            </div>
            {subTitle && <div className="uml-sub-label">{subTitle}</div>}
          </div>
          <div className="uml-compartment">
            <div
              style={{
                fontSize: 10.5,
                color: "var(--text-secondary)",
                lineHeight: 1.45,
                whiteSpace: "pre-wrap",
                wordBreak: "break-word",
              }}
            >
              {desc || "（暂无描述文本）"}
            </div>
          </div>
        </>
      );
    }
    if (kind === "mind-topic") {
      const title = resolveTitle("主题节点");
      const subTitle = resolveSubTitle();
      return (
        <div
          style={{
            fontSize: 12,
            fontWeight: 600,
            color: "var(--text-primary)",
          }}
        >
          <div>{title}</div>
          {subTitle && <div className="uml-sub-label">{subTitle}</div>}
        </div>
      );
    }
    if (kind === "text") {
      const content =
        presentation.custom_title?.trim() ||
        element?.description?.trim() ||
        (element
          ? resolveDisplayName(element.name, element.logical_name, namingMode).trim()
          : "") ||
        "文本注释";
      return (
        <div
          style={{
            fontSize: 11.5,
            lineHeight: 1.5,
            color: "var(--text-secondary)",
            whiteSpace: "pre-wrap",
            wordBreak: "break-word",
          }}
        >
          {content}
        </div>
      );
    }
    if (kind === "note") {
      const content =
        presentation.custom_title?.trim() ||
        element?.description?.trim() ||
        (element
          ? resolveDisplayName(element.name, element.logical_name, namingMode).trim()
          : "") ||
        "注解";
      return (
        <div
          style={{
            padding: "7px 10px",
            fontSize: 11,
            lineHeight: 1.45,
            color: "var(--text-secondary)",
            whiteSpace: "pre-wrap",
            wordBreak: "break-word",
          }}
        >
          <div
            className="uml-stereotype"
            style={{ marginBottom: 3, textAlign: "left" }}
          >
            «note»
          </div>
          {content}
        </div>
      );
    }
    if (kind === "state") {
      const title = resolveTitle("State");
      const subTitle = resolveSubTitle();
      const sb = element?.state_behaviors;
      const lines: string[] = [];
      if (sb?.entry) lines.push(`entry / ${sb.entry}`);
      if (sb?.do_activity) lines.push(`do / ${sb.do_activity}`);
      if (sb?.exit) lines.push(`exit / ${sb.exit}`);
      const showBehaviors =
        presentation.view.show_attributes !== false && lines.length > 0;
      return (
        <>
          <div
            className="state-header"
            style={
              showBehaviors
                ? { borderBottom: "1px solid var(--node-border)" }
                : {
                    borderBottom: "none",
                    flex: 1,
                    display: "flex",
                    flexDirection: "column",
                    alignItems: "center",
                    justifyContent: "center",
                  }
            }
          >
            <div>{title}</div>
            {subTitle && <div className="uml-sub-label">{subTitle}</div>}
          </div>
          {showBehaviors && (
            <div className="state-behaviors" style={{ textAlign: "left" }}>
              {lines.map((line, i) => (
                <div key={i}>{line}</div>
              ))}
            </div>
          )}
        </>
      );
    }
    if (kind === "process") {
      const rawProcTitle = resolveTitle("加工");
      const procTitle = stripLeadingCode(rawProcTitle, element?.code);
      const subTitle = resolveSubTitle();
      return (
        <>
          <div
            className="dfd-proc-id"
            style={{
              justifyContent: "center",
              borderBottom: "1px solid var(--node-border)",
            }}
          >
            <span>{element?.code || "P0"}</span>
          </div>
          <div className="dfd-proc-body" style={{ flexDirection: "column" }}>
            <span>{procTitle}</span>
            {subTitle && <span className="uml-sub-label">{subTitle}</span>}
          </div>
        </>
      );
    }
    if (kind === "external-entity") {
      const title = resolveTitle("外部实体");
      const subTitle = resolveSubTitle();
      return (
        <>
          <div style={{ fontSize: 10, color: "var(--text-muted)" }}>
            «外部实体»
          </div>
          <div style={{ fontSize: 12, fontWeight: 600, marginTop: 1 }}>
            {title}
          </div>
          {subTitle && <div className="uml-sub-label">{subTitle}</div>}
        </>
      );
    }
    if (kind === "data-store") {
      const rawStoreTitle = resolveTitle("数据存储");
      const storeTitle = stripLeadingCode(rawStoreTitle, element?.code);
      const subTitle = resolveSubTitle();
      return (
        <>
          <div
            className="dfd-store-id"
            style={{
              borderRight: `1.5px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
              flexShrink: 0,
            }}
          >
            {element?.code || "D?"}
          </div>
          <div
            className="dfd-store-name"
            style={{ flexDirection: "column", justifyContent: "center", alignItems: "flex-start" }}
          >
            <span>{storeTitle}</span>
            {subTitle && <span className="uml-sub-label">{subTitle}</span>}
          </div>
        </>
      );
    }
    if (kind === "system-boundary") {
      const boundaryTitle = element
        ? formatInlineBilingualName(element.name, element.logical_name, namingMode)
        : (presentation.custom_title?.trim() || "系统边界");
      return (
        <div
          className="frame-hit-zone"
          style={{
            display: "inline-block",
            fontSize: 11.5,
            fontWeight: 600,
            color: "var(--text-secondary)",
            pointerEvents: "auto",
            padding: "2px 6px",
          }}
        >
          {boundaryTitle}
        </div>
      );
    }
    if (kind === "actor") {
      const actorTitle = resolveTitle("参与者");
      const subTitle = resolveSubTitle();
      const actorSvg = (
        <svg
          className="svg-icon"
          style={{
            width: diagramKind === "sequence" ? 24 : 36,
            height: diagramKind === "sequence" ? 30 : 48,
            color: "var(--text-primary)",
            flexShrink: 0,
          }}
          viewBox="0 0 36 48"
        >
          <circle
            cx="18"
            cy="9"
            r="7.5"
            fill="var(--node-bg)"
            stroke="currentColor"
            strokeWidth="1.6"
          />
          <path
            d="M18 16.5V31.5M3 21.75H33M18 31.5L6 46.5M18 31.5L30 46.5"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
      if (diagramKind === "sequence") {
        return (
          <div
            style={{
              position: "relative",
              width: "100%",
              height: "100%",
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              pointerEvents: "none",
            }}
          >
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                gap: 2,
                padding: "2px 6px",
                background: "var(--bg-canvas)",
                flexShrink: 0,
                pointerEvents: "auto",
                cursor: "move",
              }}
            >
              {actorSvg}
              <div
                style={{
                  fontSize: 11,
                  fontWeight: 600,
                  textAlign: "center",
                  color: "var(--text-primary)",
                  whiteSpace: "nowrap",
                }}
              >
                <div>:{actorTitle}</div>
                {subTitle && <div className="uml-sub-label">{subTitle}</div>}
              </div>
            </div>
            <div className="lifeline-stem" />
          </div>
        );
      }
      return (
        <>
          {/* Astah 黄金比例小人：头直径 1/3 高度，双臂位于 45% 高度、展宽 2/3，双腿从 2/3 高度分叉 */}
          {actorSvg}
          <div
            style={{
              fontSize: 11.5,
              fontWeight: 500,
              textAlign: "center",
              color: "var(--text-primary)",
            }}
          >
            <div>{actorTitle}</div>
            {subTitle && <div className="uml-sub-label">{subTitle}</div>}
          </div>
        </>
      );
    }
    if (kind === "use-case") {
      const ucTitle = resolveTitle("用例");
      const subTitle = resolveSubTitle();
      return (
        <div style={{ fontSize: 12, fontWeight: 500 }}>
          <div>{ucTitle}</div>
          {subTitle && <div className="uml-sub-label">{subTitle}</div>}
        </div>
      );
    }
    if (kind === "lifeline") {
      if (isTimingTrack) {
        const trackTitle = element
          ? resolveDisplayName(element.name, element.logical_name, namingMode)
          : (presentation.custom_title?.trim() || "Track");
        const trackSub = element
          ? resolveSecondaryName(element.name, element.logical_name, namingMode)
          : "";
        return (
          <div
            className="timing-track-shell"
            style={{
              position: "relative",
              width: "100%",
              height: "100%",
              display: "flex",
              alignItems: "stretch",
              border: `1.2px solid ${selected ? "var(--accent)" : "var(--border-strong)"}`,
              borderRadius: 4,
              background: "var(--fragment-bg)",
              pointerEvents: "none",
            }}
          >
            <div
              className="frame-hit-zone timing-track-label"
              style={{
                width: 160,
                flexShrink: 0,
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                padding: "6px 10px",
                borderRight: "1.2px solid var(--border-strong)",
                background: "var(--node-header)",
                textAlign: "center",
                pointerEvents: "auto",
              }}
            >
              <div className="uml-name" style={{ fontSize: 11.5 }}>{trackTitle}</div>
              {trackSub && <div className="uml-sub-label">{trackSub}</div>}
            </div>
            <div
              style={{
                flex: 1,
                position: "relative",
                pointerEvents: "none",
              }}
            >
              <div
                style={{
                  position: "absolute",
                  left: 10,
                  right: 10,
                  top: "50%",
                  borderTop: "1px dashed var(--border-default)",
                  pointerEvents: "none",
                }}
              />
            </div>
          </div>
        );
      }

      const stereo = element?.stereotypes[0] ?? "";
      const isActorLifeline =
        element?.stereotypes.includes("actor") ||
        stereo.toLowerCase().includes("actor");
      const lifelineName = element
        ? formatInlineBilingualName(element.name, element.logical_name, namingMode)
        : (presentation.custom_title?.trim() || "Object");
      const stemHeight =
        destroyedAtOffset != null ? Math.max(0, destroyedAtOffset - 38) : undefined;

      return (
        <div
          style={{
            position: "relative",
            width: "100%",
            height: "100%",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            pointerEvents: "none",
          }}
        >
          <div
            className="lifeline-head"
            style={{
              height: 38,
              flexShrink: 0,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              padding: "3px 8px",
              pointerEvents: "auto",
              cursor: "move",
            }}
          >
            {isActorLifeline ? (
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 5,
                  maxWidth: "100%",
                }}
              >
                <svg
                  className="svg-icon"
                  style={{ width: 18, height: 22, color: "var(--text-primary)", flexShrink: 0 }}
                  viewBox="0 0 24 30"
                >
                  <circle cx="12" cy="6" r="3.5" />
                  <path d="M12 9.5v9M5 13h14M12 18.5l-5 8M12 18.5l5 8" />
                </svg>
                <div
                  className="uml-name"
                  style={{
                    marginTop: 0,
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  :{lifelineName}
                </div>
              </div>
            ) : (
              <>
                {stereo && <div className="uml-stereotype">{stereo}</div>}
                <div
                  className="uml-name"
                  style={{
                    maxWidth: "100%",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  :{lifelineName}
                </div>
              </>
            )}
          </div>

          <div
            className="lifeline-stem"
            style={{
              position: "absolute",
              left: "50%",
              top: 38,
              ...(stemHeight != null ? { height: stemHeight } : { bottom: 0 }),
              transform: "translateX(-50%)",
              width: 0,
              borderLeft: "1.5px dashed var(--border-strong)",
              pointerEvents: "none",
            }}
          />

          {(activations ?? []).map((slice) => (
            <div
              key={slice.id}
              className="lifeline-activation"
              style={{
                position: "absolute",
                left: `calc(50% - 5px + ${slice.level * 7}px)`,
                top: slice.topOffset,
                width: 10,
                height: slice.height,
                transform: "none",
                background: "var(--node-bg)",
                border: "1.3px solid var(--node-border)",
                borderRadius: 1,
                boxSizing: "border-box",
                zIndex: 2 + slice.level,
                pointerEvents: "none",
              }}
            />
          ))}

          {destroyedAtOffset != null && (
            <div
              className="lifeline-destroy-x"
              title="对象销毁 (Destroy)"
              style={{
                position: "absolute",
                left: "50%",
                top: destroyedAtOffset,
                transform: "translate(-50%, -50%)",
                width: 16,
                height: 16,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                pointerEvents: "none",
                zIndex: 5,
              }}
            >
              <svg width="14" height="14" viewBox="0 0 14 14">
                <path
                  d="M2 2 L12 12 M12 2 L2 12"
                  stroke="var(--text-primary)"
                  strokeWidth="2"
                  strokeLinecap="round"
                />
              </svg>
            </div>
          )}
        </div>
      );
    }
    if (kind === "combined-fragment") {
      const formatCond = (raw: string | null | undefined, fallback: string): string => {
        const trimmed = (raw ?? "").trim();
        if (!trimmed) return fallback;
        if (trimmed.startsWith("[") && trimmed.endsWith("]") && trimmed.length >= 2) {
          return trimmed;
        }
        return `[${trimmed}]`;
      };
      const safeRight = fragmentSafeLabelRightPx ?? null;
      const guardMaxW = safeRight !== null ? Math.max(84, safeRight - 52) : undefined;
      const elseMaxW = safeRight !== null ? Math.max(110, safeRight - 20) : undefined;
      const dividerRatio = Math.min(0.85, Math.max(0.15, presentation.divider_ratio ?? 0.52));
      return (
        <>
          <div
            className="frame-hit-zone"
            style={{
              pointerEvents: "auto",
              alignSelf: "flex-start",
              display: "inline-flex",
              alignItems: "flex-start",
              flexWrap: "nowrap",
              maxWidth: safeRight !== null ? `${safeRight}px` : "calc(100% - 8px)",
            }}
          >
            <span className="fragment-pentagon">
              {presentation.custom_title?.trim() || element?.name || "alt"}
            </span>
            <span
              className="fragment-guard"
              style={guardMaxW !== undefined ? { maxWidth: `${guardMaxW}px` } : undefined}
            >
              {formatCond(presentation.custom_guard, "[条件]")}
            </span>
          </div>
          {presentation.custom_else && (
            <div
              className="fragment-divider"
              style={{ pointerEvents: "none", top: `${(dividerRatio * 100).toFixed(2)}%` }}
            >
              <span
                className="fragment-divider-label"
                style={elseMaxW !== undefined ? { maxWidth: `${elseMaxW}px` } : undefined}
              >
                {formatCond(presentation.custom_else, "")}
              </span>
            </div>
          )}
        </>
      );
    }

    // 默认 UML Class / Interface / AbstractClass / Service / ValueObject / Enum / ER Domain
    const title = resolveTitle("Class");
    const subTitle = resolveSubTitle();
    const isAbstract =
      kind === "abstract-class" ||
      element?.kind === "abstract_class" ||
      (element?.stereotypes.some(
        (s) => s.toLowerCase().replace(/[«»\s]/g, "") === "abstract"
      ) ??
        false);
    const stereo =
      element?.stereotypes[0] ??
      (element?.kind === "interface"
        ? "«interface»"
        : element?.kind === "service"
          ? "«service»"
          : element?.kind === "enum"
            ? "«enumeration»"
            : isAbstract
              ? "«abstract»"
              : element?.kind === "value_object"
                ? "«valueObject»"
                : element?.kind === "er_domain"
                  ? "«domain»"
                  : "");
    const hidePrivate = presentation.view.hide_private;
    const attrs = element?.attributes ?? [];
    const ops = element?.operations ?? [];
    const literals = element?.enum_literals ?? [];

    const visibleAttrs = hidePrivate
      ? attrs.filter((a) => a.visibility !== "private")
      : attrs;
    const visibleOps = hidePrivate
      ? ops.filter((o) => o.visibility !== "private")
      : ops;

    return (
      <>
        <div
          className={`uml-box-header${isFrameOnlyContainer ? " frame-hit-zone" : ""}`}
          style={isFrameOnlyContainer ? { pointerEvents: "auto" } : undefined}
        >
          {stereo && <div className="uml-stereotype">{stereo}</div>}
          <div
            className={`uml-name${isAbstract ? " abstract" : ""}`}
            style={isAbstract ? { fontStyle: "italic" } : undefined}
          >
            {title}
          </div>
          {subTitle && <div className="uml-sub-label">{subTitle}</div>}
        </div>

        {element?.kind === "enum" ? (
          <div className="uml-compartment">
            {literals.length === 0 ? (
              <div className="uml-member-empty">(无枚举值)</div>
            ) : (
              literals.map((lit, i) => (
                <div key={i} className="uml-member">
                  {lit}
                </div>
              ))
            )}
          </div>
        ) : (
          <>
            {presentation.view.show_attributes && (
              <div className="uml-compartment">
                {visibleAttrs.length === 0 ? (
                  <div className="uml-member-empty">
                    {attrs.length > 0 && hidePrivate
                      ? "(已隐藏 private)"
                      : "(无属性)"}
                  </div>
                ) : (
                  visibleAttrs.map((a, idx) => {
                    const mod = parseMemberModifiers(a.name);
                    const attrDisplay = formatInlineBilingualName(
                      mod.displayName,
                      a.logical_name,
                      namingMode
                    );
                    return (
                      <div
                        key={`${a.name}-${idx}`}
                        className="uml-member"
                        style={{
                          textDecoration: mod.isStatic ? "underline" : undefined,
                          fontStyle: mod.isAbstract ? "italic" : undefined,
                        }}
                      >
                        {visibilitySymbol(a.visibility)} {attrDisplay}: {a.data_type}
                        {a.multiplicity ? `[${a.multiplicity}]` : ""}
                        {a.default_value ? ` = ${a.default_value}` : ""}
                      </div>
                    );
                  })
                )}
              </div>
            )}
            {presentation.view.show_operations && (
              <div className="uml-compartment">
                {visibleOps.length === 0 ? (
                  <div className="uml-member-empty">
                    {ops.length > 0 && hidePrivate
                      ? "(已隐藏 private)"
                      : "(无方法)"}
                  </div>
                ) : (
                  visibleOps.map((op, idx) => {
                    const mod = parseMemberModifiers(op.name);
                    const opDisplay = formatInlineBilingualName(
                      mod.displayName,
                      op.logical_name,
                      namingMode
                    );
                    const paramsStr = op.params
                      .map((p) => `${p.name}: ${p.data_type}`)
                      .join(", ");
                    return (
                      <div
                        key={`${op.name}-${idx}`}
                        className="uml-member"
                        style={{
                          textDecoration: mod.isStatic ? "underline" : undefined,
                          fontStyle: mod.isAbstract ? "italic" : undefined,
                        }}
                      >
                        {visibilitySymbol(op.visibility)} {opDisplay}({paramsStr}
                        ): {op.return_type}
                      </div>
                    );
                  })
                )}
              </div>
            )}
          </>
        )}
      </>
    );
  };

  const renderDriftPopover = () => {
    if (diffGapStatus !== "drift" || !gapInfo) return null;
    const missPreview = gapInfo.missingItems.slice(0, 4);
    const extraPreview = gapInfo.extraItems.slice(0, 4);
    if (missPreview.length === 0 && extraPreview.length === 0) return null;
    return (
      <div className="gap-drift-popover" aria-hidden="true">
        {missPreview.map((item, idx) => (
          <div key={`m-${idx}`} className="gap-drift-line missing">
            - {item}
          </div>
        ))}
        {gapInfo.missingItems.length > 4 && (
          <div className="gap-drift-more">
            +{gapInfo.missingItems.length - 4} 项缺失
          </div>
        )}
        {extraPreview.map((item, idx) => (
          <div key={`e-${idx}`} className="gap-drift-line extra">
            + {item}
          </div>
        ))}
        {gapInfo.extraItems.length > 4 && (
          <div className="gap-drift-more">
            +{gapInfo.extraItems.length - 4} 项新增
          </div>
        )}
      </div>
    );
  };

  return (
    <div
      className={`diagram-node ${extraClass}${selected ? " selected" : ""}${
        isLinkSource ? " link-source" : ""
      }${isOrphanWithLens ? " coverage-orphan" : ""}${diffGapClass}${
        showAgentAdded ? " agent-added" : ""
      }`}
      data-tint={tint}
      style={outerBoxStyle}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      <NodeResizer
        isVisible={Boolean(selected && !presentation.pinned)}
        minWidth={isCompactPseudo ? 20 : 80}
        minHeight={isCompactPseudo ? 20 : 44}
        color="var(--accent)"
        lineStyle={{ borderWidth: 1 }}
        handleStyle={{ width: 7, height: 7, borderRadius: 2 }}
        onResize={(_ev, params) => {
          setResizingSize({
            w: Math.round(params.width),
            h: Math.round(params.height),
          });
        }}
        onResizeEnd={(_ev, params) => {
          setResizingSize(null);
          onResizeNode?.(
            presentation.id,
            Math.round(params.width),
            Math.round(params.height)
          );
        }}
      />

      <div className="diagram-node-surface" style={surfaceStyle}>
        {renderBody()}
      </div>

      {isFrameOnlyContainer && (
        <>
          <div
            className="frame-hit-zone"
            style={{
              position: "absolute",
              top: -4,
              left: 0,
              right: 0,
              height: 8,
              zIndex: 4,
              pointerEvents: "auto",
            }}
          />
          <div
            className="frame-hit-zone"
            style={{
              position: "absolute",
              bottom: -4,
              left: 0,
              right: 0,
              height: 8,
              zIndex: 4,
              pointerEvents: "auto",
            }}
          />
          <div
            className="frame-hit-zone"
            style={{
              position: "absolute",
              top: 0,
              bottom: 0,
              left: -4,
              width: 8,
              zIndex: 4,
              pointerEvents: "auto",
            }}
          />
          <div
            className="frame-hit-zone"
            style={{
              position: "absolute",
              top: 0,
              bottom: 0,
              right: -4,
              width: 8,
              zIndex: 4,
              pointerEvents: "auto",
            }}
          />
        </>
      )}

      {renderHandles()}
      {showAgentAdded && (
        <span
          className="agent-added-pill"
          title="由正向结构同步新增（支持审查后决定保留或 Ctrl+Z 回滚）"
        >
          ⚡ Agent 新增
        </span>
      )}
      {renderCoverageBadge()}
      {renderDriftPopover()}

      {childDiagrams.length > 0 && (
        <button
          className="subdiag-badge nodrag"
          title={`下钻子图 (${childDiagrams.length})`}
          onClick={(ev) => {
            ev.stopPropagation();
            onDrillDown(presentation.id, childDiagrams);
          }}
        >
          ⊞ {childDiagrams.length}
        </button>
      )}
    </div>
  );
}
