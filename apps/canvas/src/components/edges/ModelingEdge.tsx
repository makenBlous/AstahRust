/**
 * `@xyflow/react` 工程建模定制连线组件（UML / DFD / ER Crow's Foot & 概念 ER / 时序水平消息 / 平行避让 / 自环）。
 *
 * 复用挂载在画布容器的全局 SVG `<defs>` 端点标记：
 * `#mk-arrow`, `#mk-filled-arrow`, `#mk-gen`, `#mk-comp`, `#mk-agg`,
 * `#mk-er-one`, `#mk-er-zero-one`, `#mk-er-one-many`, `#mk-er-zero-many`。
 */

import { useState, type MouseEvent as ReactMouseEvent } from "react";
import {
  BaseEdge,
  EdgeLabelRenderer,
  Position,
  getSmoothStepPath,
  useInternalNode,
  useReactFlow,
  type Edge,
  type EdgeProps,
} from "@xyflow/react";
import {
  buildRoundedPolylinePath,
  formatInlineBilingualName,
} from "../../store/workbenchHelpers";
import type {
  DiagramKind,
  EdgePresentation,
  ErCardinality,
  NamingMode,
  Point2D,
  RelationKind,
  SemanticRelation,
} from "../../types/model";
import type { ModelingFlowNode } from "../nodes/PolymorphicNode";

export interface ModelingEdgeData extends Record<string, unknown> {
  presentation: EdgePresentation;
  relation: SemanticRelation | null;
  diagramKind?: DiagramKind;
  namingMode?: NamingMode;
  parallelIndex?: number;
  parallelCount?: number;
  corridorIndex?: number;
  corridorCount?: number;
  sequenceNumber?: string;
  sourceNodeRect?: { x: number; y: number; w: number; h: number };
  targetNodeRect?: { x: number; y: number; w: number; h: number };
  onDragSequenceMessageY?: (edgeId: string, newYOffset: number) => void;
}

export type ModelingFlowEdge = Edge<ModelingEdgeData, "modeling">;

interface NodeRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

const EXPLICIT_HANDLE_RE = /^(top|right|bottom|left)-[123]$/;

function clampNum(v: number, min: number, max: number): number {
  return min > max ? (min + max) / 2 : Math.max(min, Math.min(max, v));
}

function getNodeShapeKind(
  nodeType?: string | null
): "ellipse" | "diamond" | "rect" {
  const nt = (nodeType ?? "").toLowerCase();
  if (
    nt === "use-case" ||
    nt === "use_case" ||
    nt === "usecase" ||
    nt === "er-attribute" ||
    nt === "er_attribute" ||
    nt === "mind-topic" ||
    nt === "mind_topic" ||
    nt === "topic"
  ) {
    return "ellipse";
  }
  if (
    nt === "decision" ||
    nt === "choice" ||
    nt === "choice-state" ||
    nt === "choice_state" ||
    nt === "er-relationship" ||
    nt === "er_relationship"
  ) {
    return "diamond";
  }
  return "rect";
}

function getShapeSemiAxes(
  rect: NodeRect,
  nodeType?: string | null
): { rx: number; ry: number } {
  const nt = (nodeType ?? "").toLowerCase();
  if (nt === "er-attribute" || nt === "er_attribute" || nt === "er-relationship" || nt === "er_relationship") {
    return {
      rx: Math.max(8, rect.w / 2 - 2),
      ry: Math.max(6, rect.h / 2 - 2),
    };
  }
  if (nt === "decision" || nt === "choice" || nt === "choice-state" || nt === "choice_state") {
    return {
      rx: Math.max(6, rect.w * 0.45),
      ry: Math.max(6, rect.h * 0.45),
    };
  }
  return {
    rx: Math.max(8, rect.w / 2),
    ry: Math.max(6, rect.h / 2),
  };
}

/**
 * 将靠近椭圆或菱形图元的直线端点精准裁剪到其解析轮廓边界上，防止斜线或平行通道在矩形角部悬空。
 */
function clipPointToNonRectShape(
  otherX: number,
  otherY: number,
  curX: number,
  curY: number,
  rect: NodeRect,
  shape: "ellipse" | "diamond",
  nodeType?: string | null
): { x: number; y: number } {
  const cx = rect.x + rect.w / 2;
  const cy = rect.y + rect.h / 2;
  const { rx, ry } = getShapeSemiAxes(rect, nodeType);

  // 若线段为纯垂直线且落在横向有效半轴内，直接解出对应轮廓 Y，保持 100% 垂直不偏斜
  if (Math.abs(otherX - curX) < 0.75 && Math.abs(curX - cx) < rx - 0.5) {
    const dxNorm = (curX - cx) / rx;
    const ySpan =
      shape === "ellipse"
        ? ry * Math.sqrt(Math.max(0, 1 - dxNorm * dxNorm))
        : ry * Math.max(0, 1 - Math.abs(dxNorm));
    const signY = otherY >= cy ? 1 : -1;
    return { x: curX, y: cy + signY * ySpan };
  }

  // 若线段为纯水平线且落在纵向有效半轴内，直接解出对应轮廓 X，保持 100% 水平不偏斜
  if (Math.abs(otherY - curY) < 0.75 && Math.abs(curY - cy) < ry - 0.5) {
    const dyNorm = (curY - cy) / ry;
    const xSpan =
      shape === "ellipse"
        ? rx * Math.sqrt(Math.max(0, 1 - dyNorm * dyNorm))
        : rx * Math.max(0, 1 - Math.abs(dyNorm));
    const signX = otherX >= cx ? 1 : -1;
    return { x: cx + signX * xSpan, y: curY };
  }

  // 斜向连线：从另一端点向节点中心发射射线，求与椭圆或菱形四边的精确交点
  const dx = otherX - cx;
  const dy = otherY - cy;
  if (Math.hypot(dx, dy) < 1e-3) {
    return { x: curX, y: curY };
  }
  const t =
    shape === "ellipse"
      ? 1 / Math.sqrt((dx * dx) / (rx * rx) + (dy * dy) / (ry * ry))
      : 1 / (Math.abs(dx) / rx + Math.abs(dy) / ry);

  if (!Number.isFinite(t) || t >= 1) {
    return { x: otherX, y: otherY };
  }
  return { x: cx + t * dx, y: cy + t * dy };
}

/** 计算二维点到节点矩形边界的最短欧氏距离（内部点也计算到最近边的距离） */
function distanceToRectBorder(pt: Point2D, rect: NodeRect): number {
  const x0 = rect.x;
  const x1 = rect.x + rect.w;
  const y0 = rect.y;
  const y1 = rect.y + rect.h;
  if (pt.x >= x0 && pt.x <= x1 && pt.y >= y0 && pt.y <= y1) {
    return Math.min(pt.x - x0, x1 - pt.x, pt.y - y0, y1 - pt.y);
  }
  const dx = Math.max(x0 - pt.x, 0, pt.x - x1);
  const dy = Math.max(y0 - pt.y, 0, pt.y - y1);
  return Math.hypot(dx, dy);
}

/** 将直线或射线裁剪到矩形外框边界上 */
function clipRayToRectBorder(
  cx: number,
  cy: number,
  targetX: number,
  targetY: number,
  rect: NodeRect
): Point2D {
  const dx = targetX - cx;
  const dy = targetY - cy;
  if (Math.hypot(dx, dy) < 1e-3) {
    return { x: cx, y: cy };
  }
  const hw = Math.max(1, rect.w / 2);
  const hh = Math.max(1, rect.h / 2);
  const sx = Math.abs(dx) > 1e-6 ? hw / Math.abs(dx) : Number.POSITIVE_INFINITY;
  const sy = Math.abs(dy) > 1e-6 ? hh / Math.abs(dy) : Number.POSITIVE_INFINITY;
  const t = Math.min(sx, sy);
  return { x: cx + dx * t, y: cy + dy * t };
}

/** 微调后端 waypoints 的首尾点，使其严丝合缝贴合前端实时节点矩形或椭圆/菱形轮廓 */
function snapWaypointEndpoint(
  pt: Point2D,
  neighbor: Point2D,
  rect: NodeRect,
  nodeType?: string | null
): Point2D {
  const shape = getNodeShapeKind(nodeType);
  if (shape !== "rect") {
    return clipPointToNonRectShape(
      neighbor.x,
      neighbor.y,
      pt.x,
      pt.y,
      rect,
      shape,
      nodeType
    );
  }

  const cx = rect.x + rect.w / 2;
  const cy = rect.y + rect.h / 2;
  if (Math.abs(pt.y - neighbor.y) < 1.5) {
    const snapX = pt.x <= cx ? rect.x : rect.x + rect.w;
    const snapY = clampNum(pt.y, rect.y + 4, rect.y + rect.h - 4);
    return { x: snapX, y: snapY };
  }
  if (Math.abs(pt.x - neighbor.x) < 1.5) {
    const snapY = pt.y <= cy ? rect.y : rect.y + rect.h;
    const snapX = clampNum(pt.x, rect.x + 4, rect.x + rect.w - 4);
    return { x: snapX, y: snapY };
  }
  return clipRayToRectBorder(cx, cy, neighbor.x, neighbor.y, rect);
}

function positionToOutwardVector(pos: Position): { x: number; y: number } {
  switch (pos) {
    case Position.Right:
      return { x: 1, y: 0 };
    case Position.Left:
      return { x: -1, y: 0 };
    case Position.Bottom:
      return { x: 0, y: 1 };
    case Position.Top:
    default:
      return { x: 0, y: -1 };
  }
}

function isDashedRelation(kind: RelationKind): boolean {
  return (
    kind === "realization" ||
    kind === "dependency" ||
    kind === "include" ||
    kind === "extend" ||
    kind === "return-message" ||
    kind === "er-non-identifying" ||
    kind === "derive" ||
    kind === "satisfy" ||
    kind === "verify" ||
    kind === "trace" ||
    kind === "note-link"
  );
}

function cardinalityToMarker(card: ErCardinality | null | undefined): string {
  switch (card) {
    case "zero-one":
      return "url(#mk-er-zero-one)";
    case "one-many":
      return "url(#mk-er-one-many)";
    case "zero-many":
      return "url(#mk-er-zero-many)";
    default:
      return "url(#mk-er-one)";
  }
}

/**
 * 解析语义关系在两端展示的 UML / ER SVG Marker：
 * - `association` 默认无箭头，仅当某端显式开启 `navigable === true` 时显示导航箭头；
 * - `aggregation` / `composition` 默认只在源端展示空/实心菱形，若目标端可导航则附加箭头；
 * - `er-link` 无箭头实线；`er-many-to-many` 双端鸟足；`er-subtype` 空心三角继承箭头。
 */
function resolveMarkers(
  kind: RelationKind,
  relation: SemanticRelation | null
): { markerStart?: string; markerEnd?: string } {
  switch (kind) {
    case "association": {
      const markers: { markerStart?: string; markerEnd?: string } = {};
      if (relation?.source_end?.navigable === true) {
        markers.markerStart = "url(#mk-arrow)";
      }
      if (relation?.target_end?.navigable === true) {
        markers.markerEnd = "url(#mk-arrow)";
      }
      return markers;
    }
    case "composition":
      return relation?.target_end?.navigable === true
        ? { markerStart: "url(#mk-comp)", markerEnd: "url(#mk-arrow)" }
        : { markerStart: "url(#mk-comp)" };
    case "aggregation":
      return relation?.target_end?.navigable === true
        ? { markerStart: "url(#mk-agg)", markerEnd: "url(#mk-arrow)" }
        : { markerStart: "url(#mk-agg)" };
    case "generalization":
    case "realization":
    case "er-subtype":
      return { markerEnd: "url(#mk-gen)" };
    case "dependency":
    case "include":
    case "extend":
    case "return-message":
    case "async-message":
    case "control-flow":
    case "data-flow":
    case "derive":
    case "satisfy":
    case "verify":
    case "trace":
      return { markerEnd: "url(#mk-arrow)" };
    case "sync-message":
    case "transition":
      return { markerEnd: "url(#mk-filled-arrow)" };
    case "note-link":
    case "er-link":
      return {};
    case "er-many-to-many":
      return {
        markerStart: "url(#mk-er-one-many)",
        markerEnd: "url(#mk-er-one-many)",
      };
    case "er-identifying":
    case "er-non-identifying":
      return {
        markerStart: cardinalityToMarker(
          relation?.source_end.cardinality ?? "one"
        ),
        markerEnd: cardinalityToMarker(
          relation?.target_end.cardinality ??
            (kind === "er-identifying" ? "one-many" : "zero-many")
        ),
      };
    default:
      return { markerEnd: "url(#mk-arrow)" };
  }
}

interface SelfLoopGeometry {
  path: string;
  labelX: number;
  labelY: number;
  srcTagX: number;
  srcTagY: number;
  tgtTagX: number;
  tgtTagY: number;
}

/**
 * 构造圆角矩形外扩自环 SVG Path，确保当源/目标锚点靠近甚至重合时仍能清晰展示回路与标签。
 */
function buildSelfLoopGeometry(
  sourceX: number,
  sourceY: number,
  targetX: number,
  targetY: number,
  sourcePosition: Position,
  targetPosition: Position
): SelfLoopGeometry {
  const extend = 42;
  const r = 8;

  // 若两端位于不同边且间距明显，利用外扩包络构造正交圆角自环
  const dist = Math.hypot(targetX - sourceX, targetY - sourceY);
  if (dist >= 18 && sourcePosition === targetPosition) {
    if (sourcePosition === Position.Right) {
      const outerX = Math.max(sourceX, targetX) + extend;
      const dy = targetY > sourceY ? 1 : -1;
      const path = [
        `M ${sourceX} ${sourceY}`,
        `L ${outerX - r} ${sourceY}`,
        `Q ${outerX} ${sourceY} ${outerX} ${sourceY + dy * r}`,
        `L ${outerX} ${targetY - dy * r}`,
        `Q ${outerX} ${targetY} ${outerX - r} ${targetY}`,
        `L ${targetX} ${targetY}`,
      ].join(" ");
      return {
        path,
        labelX: outerX + 12,
        labelY: (sourceY + targetY) / 2,
        srcTagX: sourceX + extend * 0.45,
        srcTagY: sourceY - 10,
        tgtTagX: targetX + extend * 0.45,
        tgtTagY: targetY + 12,
      };
    }
    if (sourcePosition === Position.Left) {
      const outerX = Math.min(sourceX, targetX) - extend;
      const dy = targetY > sourceY ? 1 : -1;
      const path = [
        `M ${sourceX} ${sourceY}`,
        `L ${outerX + r} ${sourceY}`,
        `Q ${outerX} ${sourceY} ${outerX} ${sourceY + dy * r}`,
        `L ${outerX} ${targetY - dy * r}`,
        `Q ${outerX} ${targetY} ${outerX + r} ${targetY}`,
        `L ${targetX} ${targetY}`,
      ].join(" ");
      return {
        path,
        labelX: outerX - 12,
        labelY: (sourceY + targetY) / 2,
        srcTagX: sourceX - extend * 0.45,
        srcTagY: sourceY - 10,
        tgtTagX: targetX - extend * 0.45,
        tgtTagY: targetY + 12,
      };
    }
    if (sourcePosition === Position.Top) {
      const outerY = Math.min(sourceY, targetY) - extend;
      const dx = targetX > sourceX ? 1 : -1;
      const path = [
        `M ${sourceX} ${sourceY}`,
        `L ${sourceX} ${outerY + r}`,
        `Q ${sourceX} ${outerY} ${sourceX + dx * r} ${outerY}`,
        `L ${targetX - dx * r} ${outerY}`,
        `Q ${targetX} ${outerY} ${targetX} ${outerY + r}`,
        `L ${targetX} ${targetY}`,
      ].join(" ");
      return {
        path,
        labelX: (sourceX + targetX) / 2,
        labelY: outerY - 12,
        srcTagX: sourceX - 12,
        srcTagY: sourceY - extend * 0.45,
        tgtTagX: targetX + 12,
        tgtTagY: targetY - extend * 0.45,
      };
    }
    if (sourcePosition === Position.Bottom) {
      const outerY = Math.max(sourceY, targetY) + extend;
      const dx = targetX > sourceX ? 1 : -1;
      const path = [
        `M ${sourceX} ${sourceY}`,
        `L ${sourceX} ${outerY - r}`,
        `Q ${sourceX} ${outerY} ${sourceX + dx * r} ${outerY}`,
        `L ${targetX - dx * r} ${outerY}`,
        `Q ${targetX} ${outerY} ${targetX} ${outerY - r}`,
        `L ${targetX} ${targetY}`,
      ].join(" ");
      return {
        path,
        labelX: (sourceX + targetX) / 2,
        labelY: outerY + 14,
        srcTagX: sourceX - 12,
        srcTagY: sourceY + extend * 0.45,
        tgtTagX: targetX + 12,
        tgtTagY: targetY + extend * 0.45,
      };
    }
  }

  // 通用安全自环（包括同一点或相邻边）：向右上（或依方向外扩）构造 42px 圆角矩形回路
  const goLeft =
    sourcePosition === Position.Left && targetPosition === Position.Left;
  const goDown =
    sourcePosition === Position.Bottom && targetPosition === Position.Bottom;
  const dirX = goLeft ? -1 : 1;
  const dirY = goDown ? 1 : -1;

  const loopW = extend;
  const loopH = extend;
  const farX =
    (goLeft ? Math.min(sourceX, targetX) : Math.max(sourceX, targetX)) +
    dirX * loopW;
  const farY =
    (goDown ? Math.max(sourceY, targetY) : Math.min(sourceY, targetY)) +
    dirY * loopH;
  const returnX = targetX + dirX * 14;

  // 保证端点靠近时起止臂不重叠，最后水平折回 targetX, targetY
  const startArmY = sourceY;
  const endApproachY =
    Math.abs(targetY - sourceY) < 6 ? targetY + dirY * 10 : targetY;

  const path = [
    `M ${sourceX} ${startArmY}`,
    `L ${farX - dirX * r} ${startArmY}`,
    `Q ${farX} ${startArmY} ${farX} ${startArmY + dirY * r}`,
    `L ${farX} ${farY - dirY * r}`,
    `Q ${farX} ${farY} ${farX - dirX * r} ${farY}`,
    `L ${returnX + dirX * r} ${farY}`,
    `Q ${returnX} ${farY} ${returnX} ${farY - dirY * r}`,
    `L ${returnX} ${endApproachY - dirY * 4}`,
    `Q ${returnX} ${targetY} ${returnX - dirX * 4} ${targetY}`,
    `L ${targetX} ${targetY}`,
  ].join(" ");

  return {
    path,
    labelX: farX + dirX * 14,
    labelY: (startArmY + farY) / 2,
    srcTagX: sourceX + dirX * (loopW * 0.52),
    srcTagY: startArmY - dirY * 11,
    tgtTagX: returnX + dirX * 12,
    tgtTagY: targetY - dirY * 12,
  };
}

export function ModelingEdge({
  id,
  source,
  target,
  sourceX,
  sourceY,
  targetX,
  targetY,
  sourcePosition,
  targetPosition,
  sourceHandleId,
  targetHandleId,
  data,
  selected,
}: EdgeProps<ModelingFlowEdge>) {
  const { getZoom } = useReactFlow();
  const [dragPreviewY, setDragPreviewY] = useState<number | null>(null);

  // 实时订阅源/目标内部节点坐标与实测尺寸，确保拖拽节点时线条与裁剪 0 误差跟随
  const internalSource = useInternalNode<ModelingFlowNode>(source);
  const internalTarget = useInternalNode<ModelingFlowNode>(target);

  const presentation = data?.presentation;
  const relation = data?.relation ?? null;
  const kind: RelationKind = presentation?.kind ?? "association";
  const diagramKind = data?.diagramKind;
  const namingMode: NamingMode = data?.namingMode ?? "logical";
  const isStraight = presentation?.style === "straight";
  const isSelfLoop = source === target;

  const resolveLiveRect = (
    internalNode: typeof internalSource,
    fallback?: NodeRect
  ): NodeRect | undefined => {
    if (!internalNode) return fallback;
    const absPos = internalNode.internals.positionAbsolute;
    const x = Number.isFinite(absPos.x) ? absPos.x : (fallback?.x ?? 0);
    const y = Number.isFinite(absPos.y) ? absPos.y : (fallback?.y ?? 0);
    const w =
      internalNode.measured?.width ??
      internalNode.width ??
      fallback?.w ??
      140;
    const h =
      internalNode.measured?.height ??
      internalNode.height ??
      fallback?.h ??
      60;
    return { x, y, w, h };
  };

  const sourceNodeRect = resolveLiveRect(internalSource, data?.sourceNodeRect);
  const targetNodeRect = resolveLiveRect(internalTarget, data?.targetNodeRect);
  const sourceNodeType = internalSource?.data?.presentation?.node_type ?? null;
  const targetNodeType = internalTarget?.data?.presentation?.node_type ?? null;

  const isSequenceHorizontal =
    diagramKind === "sequence" &&
    Boolean(sourceNodeRect) &&
    Boolean(targetNodeRect);

  let edgePath: string;
  let labelX: number;
  let labelY: number;
  let srcTagX: number;
  let srcTagY: number;
  let tgtTagX: number;
  let tgtTagY: number;
  let srcTangent = { x: 1, y: 0 };
  let tgtTangent = { x: -1, y: 0 };
  let seqMinY = 46;
  let seqEffectiveY = sourceY;
  let seqPreviewBounds: { minX: number; maxX: number } | null = null;

  if (isSequenceHorizontal && sourceNodeRect && targetNodeRect) {
    const srcCenterX = sourceNodeRect.x + sourceNodeRect.w / 2;
    const tgtCenterX = targetNodeRect.x + targetNodeRect.w / 2;
    seqMinY = Math.max(sourceNodeRect.y, targetNodeRect.y) + 46;
    const baseMsgY = Math.max(
      presentation?.y_offset ?? sourceY ?? 136,
      seqMinY
    );
    const msgY = dragPreviewY ?? baseMsgY;
    seqEffectiveY = msgY;

    const isCreateMsg =
      (relation?.stereotype ?? "").toLowerCase().includes("create") ||
      (presentation?.label ?? "").toLowerCase().includes("«create»");

    if (isSelfLoop) {
      edgePath = `M ${srcCenterX + 5} ${msgY} L ${srcCenterX + 64} ${msgY} L ${
        srcCenterX + 64
      } ${msgY + 26} L ${srcCenterX + 12} ${msgY + 26}`;
      labelX = srcCenterX + 74;
      labelY = msgY + 13;
      srcTagX = srcCenterX + 26;
      srcTagY = msgY - 10;
      tgtTagX = srcCenterX + 28;
      tgtTagY = msgY + 38;
      srcTangent = { x: 1, y: 0 };
      tgtTangent = { x: -1, y: 0 };
      seqPreviewBounds = { minX: srcCenterX - 8, maxX: srcCenterX + 72 };
    } else if (isCreateMsg) {
      const goingRight = tgtCenterX >= srcCenterX;
      const startX = srcCenterX + (goingRight ? 5 : -5);
      const tgtXEdge = goingRight
        ? targetNodeRect.x
        : targetNodeRect.x + targetNodeRect.w;
      const createY = dragPreviewY ?? targetNodeRect.y + 20;
      seqEffectiveY = createY;
      edgePath = `M ${startX} ${createY} L ${tgtXEdge} ${createY}`;
      labelX = (startX + tgtXEdge) / 2;
      labelY = createY - 12;
      srcTagX = startX + (tgtXEdge - startX) * 0.14;
      srcTagY = createY - 10;
      tgtTagX = tgtXEdge - (tgtXEdge - startX) * 0.14;
      tgtTagY = createY - 10;
      srcTangent = { x: goingRight ? 1 : -1, y: 0 };
      tgtTangent = { x: goingRight ? 1 : -1, y: 0 };
      seqPreviewBounds = {
        minX: Math.min(startX, tgtXEdge) - 12,
        maxX: Math.max(startX, tgtXEdge) + 12,
      };
    } else {
      const goingRight = tgtCenterX >= srcCenterX;
      const startX = srcCenterX + (goingRight ? 5 : -5);
      const endX = tgtCenterX + (goingRight ? -5 : 5);
      edgePath = `M ${startX} ${msgY} L ${endX} ${msgY}`;
      labelX = (startX + endX) / 2;
      labelY = msgY - 12;
      srcTagX = startX + (endX - startX) * 0.14;
      srcTagY = msgY - 10;
      tgtTagX = endX - (endX - startX) * 0.14;
      tgtTagY = msgY - 10;
      srcTangent = { x: goingRight ? 1 : -1, y: 0 };
      tgtTangent = { x: goingRight ? 1 : -1, y: 0 };
      seqPreviewBounds = {
        minX: Math.min(startX, endX) - 12,
        maxX: Math.max(startX, endX) + 12,
      };
    }
  } else if (isSelfLoop) {
    const loop = buildSelfLoopGeometry(
      sourceX,
      sourceY,
      targetX,
      targetY,
      sourcePosition,
      targetPosition
    );
    edgePath = loop.path;
    labelX = loop.labelX;
    labelY = loop.labelY;
    srcTagX = loop.srcTagX;
    srcTagY = loop.srcTagY;
    tgtTagX = loop.tgtTagX;
    tgtTagY = loop.tgtTagY;
    srcTangent = positionToOutwardVector(sourcePosition);
    const tgtOut = positionToOutwardVector(targetPosition);
    tgtTangent = { x: -tgtOut.x, y: -tgtOut.y };
  } else {
    const srcHandleStr = (sourceHandleId ?? presentation?.source_handle ?? "").trim();
    const tgtHandleStr = (targetHandleId ?? presentation?.target_handle ?? "").trim();
    const hasExplicitSource = EXPLICIT_HANDLE_RE.test(srcHandleStr);
    const hasExplicitTarget = EXPLICIT_HANDLE_RE.test(tgtHandleStr);
    const parallelCount = data?.parallelCount ?? 1;
    const parallelIndex = data?.parallelIndex ?? 0;
    const corridorCount = data?.corridorCount ?? 1;
    const corridorIndex = data?.corridorIndex ?? 0;
    const labelSlotCount = parallelCount > 1 ? parallelCount : corridorCount;
    const labelSlotIndex = parallelCount > 1 ? parallelIndex : corridorIndex;

    const rawWaypoints = presentation?.waypoints ?? [];
    const canUseBackendWaypoints =
      diagramKind !== "sequence" &&
      rawWaypoints.length >= 2 &&
      Boolean(sourceNodeRect) &&
      Boolean(targetNodeRect) &&
      distanceToRectBorder(rawWaypoints[0], sourceNodeRect!) < 40 &&
      distanceToRectBorder(
        rawWaypoints[rawWaypoints.length - 1],
        targetNodeRect!
      ) < 40;

    if (canUseBackendWaypoints && sourceNodeRect && targetNodeRect) {
      const snappedPts = rawWaypoints.map((p) => ({ x: p.x, y: p.y }));
      snappedPts[0] = snapWaypointEndpoint(
        snappedPts[0],
        snappedPts[1],
        sourceNodeRect,
        sourceNodeType
      );
      const lastIdx = snappedPts.length - 1;
      snappedPts[lastIdx] = snapWaypointEndpoint(
        snappedPts[lastIdx],
        snappedPts[lastIdx - 1],
        targetNodeRect,
        targetNodeType
      );
      const poly = buildRoundedPolylinePath(snappedPts, 6, {
        slotIndex: labelSlotIndex,
        slotCount: labelSlotCount,
        edgeId: id,
      });
      edgePath = poly.path;
      labelX = poly.labelX;
      labelY = poly.labelY;
      srcTagX = poly.srcTagX;
      srcTagY = poly.srcTagY;
      tgtTagX = poly.tgtTagX;
      tgtTagY = poly.tgtTagY;
      srcTangent = poly.srcTangent;
      tgtTangent = poly.tgtTangent;
    } else {
      let effSourceX = sourceX;
      let effSourceY = sourceY;
      let effTargetX = targetX;
      let effTargetY = targetY;
      let effSourcePos = sourcePosition;
      let effTargetPos = targetPosition;
      let routeAsStraight = isStraight;

      if (
        diagramKind !== "sequence" &&
        parallelCount > 1 &&
        !hasExplicitSource &&
        !hasExplicitTarget &&
        sourceNodeRect &&
        targetNodeRect
      ) {
        // A. 平行多边且无明确槽位 Handle：分配安全重叠通道，绝不把端点推到图元外框之外
        const src = sourceNodeRect;
        const tgt = targetNodeRect;
        const scx = src.x + src.w / 2;
        const scy = src.y + src.h / 2;
        const tcx = tgt.x + tgt.w / 2;
        const tcy = tgt.y + tgt.h / 2;
        const idxOffset = parallelIndex - (parallelCount - 1) / 2;

        if (Math.abs(tcy - scy) >= Math.abs(tcx - scx)) {
          const srcAbove = scy <= tcy;
          effSourceY = srcAbove ? src.y + src.h : src.y;
          effTargetY = srcAbove ? tgt.y : tgt.y + tgt.h;
          effSourcePos = srcAbove ? Position.Bottom : Position.Top;
          effTargetPos = srcAbove ? Position.Top : Position.Bottom;

          const overlapL = Math.max(src.x + 16, tgt.x + 16);
          const overlapR = Math.min(src.x + src.w - 16, tgt.x + tgt.w - 16);
          if (overlapR - overlapL >= 20) {
            const midX = (overlapL + overlapR) / 2;
            const step = Math.min(26, (overlapR - overlapL) / parallelCount);
            const laneX = clampNum(midX + idxOffset * step, overlapL, overlapR);
            effSourceX = laneX;
            effTargetX = laneX;
            routeAsStraight = true;
          } else {
            const srcMin = Math.min(src.x + 14, scx);
            const srcMax = Math.max(src.x + src.w - 14, scx);
            const srcStep = Math.min(22, Math.max(0, srcMax - srcMin) / parallelCount);
            effSourceX = clampNum(scx + idxOffset * srcStep, srcMin, srcMax);

            const tgtMin = Math.min(tgt.x + 14, tcx);
            const tgtMax = Math.max(tgt.x + tgt.w - 14, tcx);
            const tgtStep = Math.min(22, Math.max(0, tgtMax - tgtMin) / parallelCount);
            effTargetX = clampNum(tcx + idxOffset * tgtStep, tgtMin, tgtMax);
            routeAsStraight = false;
          }
        } else {
          const srcLeft = scx <= tcx;
          effSourceX = srcLeft ? src.x + src.w : src.x;
          effTargetX = srcLeft ? tgt.x : tgt.x + tgt.w;
          effSourcePos = srcLeft ? Position.Right : Position.Left;
          effTargetPos = srcLeft ? Position.Left : Position.Right;

          const overlapT = Math.max(src.y + 12, tgt.y + 12);
          const overlapB = Math.min(src.y + src.h - 12, tgt.y + tgt.h - 12);
          if (overlapB - overlapT >= 20) {
            const midY = (overlapT + overlapB) / 2;
            const step = Math.min(26, (overlapB - overlapT) / parallelCount);
            const laneY = clampNum(midY + idxOffset * step, overlapT, overlapB);
            effSourceY = laneY;
            effTargetY = laneY;
            routeAsStraight = true;
          } else {
            const srcMin = Math.min(src.y + 12, scy);
            const srcMax = Math.max(src.y + src.h - 12, scy);
            const srcStep = Math.min(22, Math.max(0, srcMax - srcMin) / parallelCount);
            effSourceY = clampNum(scy + idxOffset * srcStep, srcMin, srcMax);

            const tgtMin = Math.min(tgt.y + 12, tcy);
            const tgtMax = Math.max(tgt.y + tgt.h - 12, tcy);
            const tgtStep = Math.min(22, Math.max(0, tgtMax - tgtMin) / parallelCount);
            effTargetY = clampNum(tcy + idxOffset * tgtStep, tgtMin, tgtMax);
            routeAsStraight = false;
          }
        }
      } else if (sourceNodeRect && targetNodeRect) {
        // B. 单边或已明确指定 Handle：绝不偏移明确 Handle；仅对未具体绑定端择优朝向与自动拉直微差
        const src = sourceNodeRect;
        const tgt = targetNodeRect;
        const scx = src.x + src.w / 2;
        const scy = src.y + src.h / 2;
        const tcx = tgt.x + tgt.w / 2;
        const tcy = tgt.y + tgt.h / 2;

        if (!hasExplicitSource && !hasExplicitTarget) {
          if (Math.abs(tcy - scy) >= Math.abs(tcx - scx)) {
            const srcAbove = scy <= tcy;
            effSourceX = scx;
            effSourceY = srcAbove ? src.y + src.h : src.y;
            effSourcePos = srcAbove ? Position.Bottom : Position.Top;
            effTargetX = tcx;
            effTargetY = srcAbove ? tgt.y : tgt.y + tgt.h;
            effTargetPos = srcAbove ? Position.Top : Position.Bottom;
          } else {
            const srcLeft = scx <= tcx;
            effSourceX = srcLeft ? src.x + src.w : src.x;
            effSourceY = scy;
            effSourcePos = srcLeft ? Position.Right : Position.Left;
            effTargetX = srcLeft ? tgt.x : tgt.x + tgt.w;
            effTargetY = tcy;
            effTargetPos = srcLeft ? Position.Left : Position.Right;
          }
        } else if (!hasExplicitSource && hasExplicitTarget) {
          const dx = effTargetX - scx;
          const dy = effTargetY - scy;
          if (Math.abs(dy) >= Math.abs(dx)) {
            effSourceX = scx;
            effSourceY = dy >= 0 ? src.y + src.h : src.y;
            effSourcePos = dy >= 0 ? Position.Bottom : Position.Top;
          } else {
            effSourceX = dx >= 0 ? src.x + src.w : src.x;
            effSourceY = scy;
            effSourcePos = dx >= 0 ? Position.Right : Position.Left;
          }
        } else if (hasExplicitSource && !hasExplicitTarget) {
          const dx = tcx - effSourceX;
          const dy = tcy - effSourceY;
          if (Math.abs(dy) >= Math.abs(dx)) {
            effTargetX = tcx;
            effTargetY = dy >= 0 ? tgt.y : tgt.y + tgt.h;
            effTargetPos = dy >= 0 ? Position.Top : Position.Bottom;
          } else {
            effTargetX = dx >= 0 ? tgt.x : tgt.x + tgt.w;
            effTargetY = tcy;
            effTargetPos = dx >= 0 ? Position.Left : Position.Right;
          }
        }

        // 直线微差自动拉直对齐（明确指定的 Handle 保持原地不动）
        if (routeAsStraight) {
          if (
            Math.abs(effSourceX - effTargetX) <= 26 &&
            Math.abs(tcy - scy) >= Math.abs(tcx - scx) * 0.5
          ) {
            if (!hasExplicitSource && !hasExplicitTarget) {
              const midX = (effSourceX + effTargetX) / 2;
              if (
                midX >= src.x + 8 &&
                midX <= src.x + src.w - 8 &&
                midX >= tgt.x + 8 &&
                midX <= tgt.x + tgt.w - 8
              ) {
                effSourceX = midX;
                effTargetX = midX;
              }
            } else if (
              hasExplicitSource &&
              !hasExplicitTarget &&
              effSourceX >= tgt.x + 8 &&
              effSourceX <= tgt.x + tgt.w - 8
            ) {
              effTargetX = effSourceX;
            } else if (
              !hasExplicitSource &&
              hasExplicitTarget &&
              effTargetX >= src.x + 8 &&
              effTargetX <= src.x + src.w - 8
            ) {
              effSourceX = effTargetX;
            }
          } else if (
            Math.abs(effSourceY - effTargetY) <= 20 &&
            Math.abs(tcx - scx) >= Math.abs(tcy - scy) * 0.5
          ) {
            if (!hasExplicitSource && !hasExplicitTarget) {
              const midY = (effSourceY + effTargetY) / 2;
              if (
                midY >= src.y + 6 &&
                midY <= src.y + src.h - 6 &&
                midY >= tgt.y + 6 &&
                midY <= tgt.y + tgt.h - 6
              ) {
                effSourceY = midY;
                effTargetY = midY;
              }
            } else if (
              hasExplicitSource &&
              !hasExplicitTarget &&
              effSourceY >= tgt.y + 6 &&
              effSourceY <= tgt.y + tgt.h - 6
            ) {
              effTargetY = effSourceY;
            } else if (
              !hasExplicitSource &&
              hasExplicitTarget &&
              effTargetY >= src.y + 6 &&
              effTargetY <= src.y + src.h - 6
            ) {
              effSourceY = effTargetY;
            }
          }
        }
      }

      // C. 直线路由下对椭圆（use-case / er-attribute / mind-topic）与菱形（decision / choice_state / er-relationship）做轮廓解析裁剪
      if (routeAsStraight && sourceNodeRect && targetNodeRect) {
        const srcShape = getNodeShapeKind(sourceNodeType);
        const tgtShape = getNodeShapeKind(targetNodeType);
        const prevSrcX = effSourceX;
        const prevSrcY = effSourceY;
        const prevTgtX = effTargetX;
        const prevTgtY = effTargetY;

        if (srcShape !== "rect" && !hasExplicitSource) {
          const clippedSrc = clipPointToNonRectShape(
            prevTgtX,
            prevTgtY,
            prevSrcX,
            prevSrcY,
            sourceNodeRect,
            srcShape,
            sourceNodeType
          );
          effSourceX = clippedSrc.x;
          effSourceY = clippedSrc.y;
        }
        if (tgtShape !== "rect" && !hasExplicitTarget) {
          const clippedTgt = clipPointToNonRectShape(
            effSourceX,
            effSourceY,
            prevTgtX,
            prevTgtY,
            targetNodeRect,
            tgtShape,
            targetNodeType
          );
          effTargetX = clippedTgt.x;
          effTargetY = clippedTgt.y;
        }
      }

      if (routeAsStraight) {
        const poly = buildRoundedPolylinePath(
          [
            { x: effSourceX, y: effSourceY },
            { x: effTargetX, y: effTargetY },
          ],
          6,
          { slotIndex: labelSlotIndex, slotCount: labelSlotCount, edgeId: id }
        );
        edgePath = poly.path;
        labelX = poly.labelX;
        labelY = poly.labelY;
        srcTagX = poly.srcTagX;
        srcTagY = poly.srcTagY;
        tgtTagX = poly.tgtTagX;
        tgtTagY = poly.tgtTagY;
        srcTangent = poly.srcTangent;
        tgtTangent = poly.tgtTangent;
      } else {
        const [path, lx, ly] = getSmoothStepPath({
          sourceX: effSourceX,
          sourceY: effSourceY,
          sourcePosition: effSourcePos,
          targetX: effTargetX,
          targetY: effTargetY,
          targetPosition: effTargetPos,
          borderRadius: 6,
        });
        edgePath = path;
        labelX = lx;
        labelY = ly;

        const segDx = effTargetX - effSourceX;
        const segDy = effTargetY - effSourceY;
        const segLen = Math.hypot(segDx, segDy) || 1;
        srcTangent = positionToOutwardVector(effSourcePos);
        const tgtOut = positionToOutwardVector(effTargetPos);
        tgtTangent = { x: -tgtOut.x, y: -tgtOut.y };
        const tagDist = Math.min(26, Math.max(16, segLen * 0.14));
        srcTagX = effSourceX + srcTangent.x * tagDist;
        srcTagY = effSourceY + srcTangent.y * tagDist;
        tgtTagX = effTargetX - tgtTangent.x * tagDist;
        tgtTagY = effTargetY - tgtTangent.y * tagDist;
      }
    }
  }

  const handleSeqDragMouseDown = (ev: ReactMouseEvent<SVGPathElement>) => {
    if (!isSequenceHorizontal || !data?.onDragSequenceMessageY) return;
    ev.stopPropagation();
    ev.preventDefault();
    const startClientY = ev.clientY;
    const startMsgY = seqEffectiveY;
    const zoom = getZoom() || 1;
    const minY = seqMinY;

    const handleMove = (moveEv: MouseEvent) => {
      const deltaY = (moveEv.clientY - startClientY) / zoom;
      setDragPreviewY(Math.max(minY, startMsgY + deltaY));
    };

    const handleUp = (upEv: MouseEvent) => {
      window.removeEventListener("mousemove", handleMove);
      window.removeEventListener("mouseup", handleUp);
      const deltaY = (upEv.clientY - startClientY) / zoom;
      const finalY = Math.max(minY, startMsgY + deltaY);
      setDragPreviewY(null);
      data.onDragSequenceMessageY?.(id, Math.round(finalY));
    };

    window.addEventListener("mousemove", handleMove);
    window.addEventListener("mouseup", handleUp);
  };

  const dashed = isDashedRelation(kind);
  const { markerStart, markerEnd } = resolveMarkers(kind, relation);
  const isTotalParticipation =
    kind === "er-link" &&
    (relation?.stereotype ?? "").toLowerCase().includes("total");

  const baseRelTitle = relation
    ? relation.name || presentation?.label || ""
    : presentation?.label || "";
  const relLabel = relation
    ? baseRelTitle || relation.logical_name?.trim()
      ? formatInlineBilingualName(baseRelTitle, relation.logical_name, namingMode)
      : ""
    : baseRelTitle;
  const stereo = relation?.stereotype?.trim() ?? "";
  const normStereo = stereo.replace(/[«»<>]/g, "").toLowerCase();
  const normRel = relLabel.replace(/[«»<>]/g, "").toLowerCase();
  const skipStereo =
    !stereo ||
    stereo === relLabel ||
    (normStereo.length > 0 && normRel.includes(normStereo));
  const rawMainLabel = [
    !skipStereo ? stereo : "",
    relLabel,
    relation?.guard ? `[${relation.guard}]` : "",
  ]
    .filter(Boolean)
    .join(" ");

  const seqNumber = data?.sequenceNumber?.trim();
  const cleanMainLabel = rawMainLabel.replace(/^\d+(?:\.\d+)*[a-z]?:\s*/i, "");
  const mainLabel =
    diagramKind === "sequence" && seqNumber
      ? cleanMainLabel
        ? `${seqNumber}: ${cleanMainLabel}`
        : `${seqNumber}:`
      : rawMainLabel;

  const srcOverride = presentation?.source_label?.trim() ?? "";
  const srcRole = relation?.source_end.role?.trim() ?? "";
  const srcMult = relation?.source_end.multiplicity?.trim() ?? "";
  const srcSplitBoth = !srcOverride && Boolean(srcRole) && Boolean(srcMult);
  const srcSingleTag = srcOverride || [srcRole, srcMult].filter(Boolean).join(" ");

  const tgtOverride = presentation?.target_label?.trim() ?? "";
  const tgtRole = relation?.target_end.role?.trim() ?? "";
  const tgtMult = relation?.target_end.multiplicity?.trim() ?? "";
  const tgtSplitBoth = !tgtOverride && Boolean(tgtRole) && Boolean(tgtMult);
  const tgtSingleTag = tgtOverride || [tgtRole, tgtMult].filter(Boolean).join(" ");

  // 端线段单位法向量（垂直于切向量），用于在同时存在 role 与 multiplicity 时分侧排布避免挤压
  const srcNormal = { x: -srcTangent.y, y: srcTangent.x };
  const tgtNormal = { x: -tgtTangent.y, y: tgtTangent.x };
  const sideOffset = 13;

  return (
    <>
      <BaseEdge
        id={id}
        path={edgePath}
        markerStart={markerStart}
        markerEnd={markerEnd}
        className={`modeling-edge-path${dashed ? " dashed" : ""}${
          selected ? " selected" : ""
        }`}
        style={{
          stroke: selected ? "var(--accent)" : "var(--edge-stroke)",
          strokeWidth: isTotalParticipation
            ? selected
              ? 5.2
              : 4.5
            : selected
              ? 2.2
              : 1.5,
          strokeDasharray: dashed ? "5 4" : undefined,
        }}
      />

      {/* 概念 ER 全参与双实线内芯遮罩 */}
      {isTotalParticipation && (
        <path
          d={edgePath}
          fill="none"
          stroke="var(--bg-canvas)"
          strokeWidth={1.8}
          style={{ pointerEvents: "none" }}
        />
      )}

      {/* 时序图水平消息上下拖拽热区与实时水平偏移预览线 */}
      {isSequenceHorizontal && (
        <>
          <path
            d={edgePath}
            fill="none"
            stroke="transparent"
            strokeWidth={14}
            className="nodrag nopan"
            style={{ cursor: "ns-resize", pointerEvents: "stroke" }}
            onMouseDown={handleSeqDragMouseDown}
          />
          {dragPreviewY !== null && seqPreviewBounds && (
            <line
              x1={seqPreviewBounds.minX}
              y1={dragPreviewY}
              x2={seqPreviewBounds.maxX}
              y2={dragPreviewY}
              stroke="var(--accent)"
              strokeWidth={1.2}
              strokeDasharray="4 3"
              style={{ pointerEvents: "none" }}
            />
          )}
        </>
      )}

      <EdgeLabelRenderer>
        {mainLabel && (
          <div
            className={`edge-label-pill nodrag nopan${selected ? " selected" : ""}`}
            style={{
              position: "absolute",
              transform: `translate(-50%, -50%) translate(${labelX}px,${labelY}px)`,
              pointerEvents: "all",
            }}
          >
            {mainLabel}
          </div>
        )}
        {srcSplitBoth ? (
          <>
            <div
              className="edge-end-tag nodrag nopan"
              style={{
                position: "absolute",
                transform: `translate(-50%, -50%) translate(${srcTagX + srcNormal.x * sideOffset}px,${srcTagY + srcNormal.y * sideOffset}px)`,
              }}
            >
              {srcRole}
            </div>
            <div
              className="edge-end-tag nodrag nopan"
              style={{
                position: "absolute",
                transform: `translate(-50%, -50%) translate(${srcTagX - srcNormal.x * sideOffset}px,${srcTagY - srcNormal.y * sideOffset}px)`,
              }}
            >
              {srcMult}
            </div>
          </>
        ) : (
          srcSingleTag && (
            <div
              className="edge-end-tag nodrag nopan"
              style={{
                position: "absolute",
                transform: `translate(-50%, -50%) translate(${srcTagX}px,${srcTagY}px)`,
              }}
            >
              {srcSingleTag}
            </div>
          )
        )}
        {tgtSplitBoth ? (
          <>
            <div
              className="edge-end-tag nodrag nopan"
              style={{
                position: "absolute",
                transform: `translate(-50%, -50%) translate(${tgtTagX + tgtNormal.x * sideOffset}px,${tgtTagY + tgtNormal.y * sideOffset}px)`,
              }}
            >
              {tgtRole}
            </div>
            <div
              className="edge-end-tag nodrag nopan"
              style={{
                position: "absolute",
                transform: `translate(-50%, -50%) translate(${tgtTagX - tgtNormal.x * sideOffset}px,${tgtTagY - tgtNormal.y * sideOffset}px)`,
              }}
            >
              {tgtMult}
            </div>
          </>
        ) : (
          tgtSingleTag && (
            <div
              className="edge-end-tag nodrag nopan"
              style={{
                position: "absolute",
                transform: `translate(-50%, -50%) translate(${tgtTagX}px,${tgtTagY}px)`,
              }}
            >
              {tgtSingleTag}
            </div>
          )
        )}
      </EdgeLabelRenderer>
    </>
  );
}
