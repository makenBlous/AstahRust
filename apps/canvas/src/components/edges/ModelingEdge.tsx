/**
 * `@xyflow/react` 工程建模定制连线组件（UML / DFD / ER Crow's Foot / 时序消息）。
 *
 * 复用挂载在画布容器的全局 SVG `<defs>` 端点标记：
 * `#mk-arrow`, `#mk-filled-arrow`, `#mk-gen`, `#mk-comp`, `#mk-agg`,
 * `#mk-er-one`, `#mk-er-zero-one`, `#mk-er-one-many`, `#mk-er-zero-many`。
 */

import {
  BaseEdge,
  EdgeLabelRenderer,
  getSmoothStepPath,
  getStraightPath,
  type Edge,
  type EdgeProps,
} from "@xyflow/react";
import type {
  EdgePresentation,
  ErCardinality,
  RelationKind,
  SemanticRelation,
} from "../../types/model";

export interface ModelingEdgeData extends Record<string, unknown> {
  presentation: EdgePresentation;
  relation: SemanticRelation | null;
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

function resolveMarkers(
  kind: RelationKind,
  relation: SemanticRelation | null
): { markerStart?: string; markerEnd?: string } {
  switch (kind) {
    case "generalization":
    case "realization":
      return { markerEnd: "url(#mk-gen)" };
    case "composition":
      return { markerStart: "url(#mk-comp)", markerEnd: "url(#mk-arrow)" };
    case "aggregation":
      return { markerStart: "url(#mk-agg)", markerEnd: "url(#mk-arrow)" };
    case "dependency":
    case "include":
    case "extend":
    case "return-message":
    case "async-message":
    case "control-flow":
    case "association":
      return { markerEnd: "url(#mk-arrow)" };
    case "sync-message":
    case "transition":
    case "data-flow":
      return { markerEnd: "url(#mk-filled-arrow)" };
    case "er-identifying":
    case "er-non-identifying":
      return {
        markerStart: cardinalityToMarker(relation?.source_end.cardinality ?? "one"),
        markerEnd: cardinalityToMarker(
          relation?.target_end.cardinality ??
            (kind === "er-identifying" ? "one-many" : "zero-many")
        ),
      };
    default:
      return { markerEnd: "url(#mk-arrow)" };
  }
}

export function ModelingEdge({
  id,
  sourceX,
  sourceY,
  targetX,
  targetY,
  sourcePosition,
  targetPosition,
  data,
  selected,
}: EdgeProps<ModelingFlowEdge>) {
  const presentation = data?.presentation;
  const relation = data?.relation ?? null;
  const kind: RelationKind = presentation?.kind ?? "association";
  const isStraight = presentation?.style === "straight";

  const [edgePath, labelX, labelY] = isStraight
    ? getStraightPath({ sourceX, sourceY, targetX, targetY })
    : getSmoothStepPath({
        sourceX,
        sourceY,
        sourcePosition,
        targetX,
        targetY,
        targetPosition,
        borderRadius: 6,
      });

  const dashed = isDashedRelation(kind);
  const { markerStart, markerEnd } = resolveMarkers(kind, relation);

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
          strokeWidth: selected ? 2.2 : 1.5,
          strokeDasharray: dashed ? "5 4" : undefined,
        }}
      />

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
              transform: `translate(-50%, -50%) translate(${
                sourceX + (targetX - sourceX) * 0.14
              }px,${sourceY + (targetY - sourceY) * 0.14}px)`,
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
              transform: `translate(-50%, -50%) translate(${
                targetX - (targetX - sourceX) * 0.14
              }px,${targetY - (targetY - sourceY) * 0.14}px)`,
            }}
          >
            {tgtTag}
          </div>
        )}
      </EdgeLabelRenderer>
    </>
  );
}
