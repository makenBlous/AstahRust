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
  getStraightPath,
  useReactFlow,
  type Edge,
  type EdgeProps,
} from "@xyflow/react";
import type {
  DiagramKind,
  EdgePresentation,
  ErCardinality,
  RelationKind,
  SemanticRelation,
} from "../../types/model";

export interface ModelingEdgeData extends Record<string, unknown> {
  presentation: EdgePresentation;
  relation: SemanticRelation | null;
  diagramKind?: DiagramKind;
  parallelIndex?: number;
  parallelCount?: number;
  sourceNodeRect?: { x: number; y: number; w: number; h: number };
  targetNodeRect?: { x: number; y: number; w: number; h: number };
  onDragSequenceMessageY?: (edgeId: string, newYOffset: number) => void;
}

export type ModelingFlowEdge = Edge<ModelingEdgeData, "modeling">;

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
    case "derive":
    case "satisfy":
    case "verify":
    case "trace":
      return { markerEnd: "url(#mk-arrow)" };
    case "sync-message":
    case "transition":
    case "data-flow":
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
  data,
  selected,
}: EdgeProps<ModelingFlowEdge>) {
  const { getZoom } = useReactFlow();
  const [dragPreviewY, setDragPreviewY] = useState<number | null>(null);

  const presentation = data?.presentation;
  const relation = data?.relation ?? null;
  const kind: RelationKind = presentation?.kind ?? "association";
  const diagramKind = data?.diagramKind;
  const isStraight = presentation?.style === "straight";
  const isSelfLoop = source === target;

  const sourceNodeRect = data?.sourceNodeRect;
  const targetNodeRect = data?.targetNodeRect;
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
  } else {
    // 非时序图平行多边自动法向避让，避免往返双线及标签相互重叠
    let effSourceX = sourceX;
    let effSourceY = sourceY;
    let effTargetX = targetX;
    let effTargetY = targetY;

    const parallelCount = data?.parallelCount ?? 1;
    if (diagramKind !== "sequence" && parallelCount > 1) {
      const canonicalFlip = source <= target ? 1 : -1;
      const dx = (targetX - sourceX) * canonicalFlip;
      const dy = (targetY - sourceY) * canonicalFlip;
      const len = Math.hypot(dx, dy) || 1;
      const nx = -dy / len;
      const ny = dx / len;
      const offset =
        ((data?.parallelIndex ?? 0) - (parallelCount - 1) / 2) * 26;
      effSourceX += nx * offset;
      effSourceY += ny * offset;
      effTargetX += nx * offset;
      effTargetY += ny * offset;
    }

    const [path, lx, ly] = isStraight
      ? getStraightPath({
          sourceX: effSourceX,
          sourceY: effSourceY,
          targetX: effTargetX,
          targetY: effTargetY,
        })
      : getSmoothStepPath({
          sourceX: effSourceX,
          sourceY: effSourceY,
          sourcePosition,
          targetX: effTargetX,
          targetY: effTargetY,
          targetPosition,
          borderRadius: 6,
        });
    edgePath = path;
    labelX = lx;
    labelY = ly;
    srcTagX = effSourceX + (effTargetX - effSourceX) * 0.14;
    srcTagY = effSourceY + (effTargetY - effSourceY) * 0.14;
    tgtTagX = effTargetX - (effTargetX - effSourceX) * 0.14;
    tgtTagY = effTargetY - (effTargetY - effSourceY) * 0.14;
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

  const mainLabel = [
    relation?.stereotype ?? "",
    presentation?.label || relation?.name || "",
    relation?.guard ? `[${relation.guard}]` : "",
  ]
    .filter(Boolean)
    .join(" ");

  const srcTag =
    presentation?.source_label ||
    [relation?.source_end.role ?? "", relation?.source_end.multiplicity ?? ""]
      .filter(Boolean)
      .join(" ");
  const tgtTag =
    presentation?.target_label ||
    [relation?.target_end.role ?? "", relation?.target_end.multiplicity ?? ""]
      .filter(Boolean)
      .join(" ");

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
        {srcTag && (
          <div
            className="edge-end-tag nodrag nopan"
            style={{
              position: "absolute",
              transform: `translate(-50%, -50%) translate(${srcTagX}px,${srcTagY}px)`,
            }}
          >
            {srcTag}
          </div>
        )}
        {tgtTag && (
          <div
            className="edge-end-tag nodrag nopan"
            style={{
              position: "absolute",
              transform: `translate(-50%, -50%) translate(${tgtTagX}px,${tgtTagY}px)`,
            }}
          >
            {tgtTag}
          </div>
        )}
      </EdgeLabelRenderer>
    </>
  );
}
