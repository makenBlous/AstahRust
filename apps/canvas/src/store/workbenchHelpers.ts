/**
 * AstahRust 工作台纯 TypeScript 视图辅助与 BatchOp 构建函数。
 *
 * 设计约束：
 * - 不依赖 DOM / React / Tauri 运行时，可在 `node --experimental-strip-types --test` 下直接单元测试；
 * - 不在前端重复实现模型校验、ID 分配或自动布局算法，所有写操作统一输出后端 `BatchOp`。
 */

import type {
  BatchOp,
  DiagramDocument,
  DiagramKind,
  DiagramLevel,
  EdgePresentation,
  NamingMode,
  NodePresentation,
  NodeViewOptions,
  ParsedMember,
  Point2D,
  ProjectDocument,
  RelationKind,
  RequirementSpec,
  SemanticElement,
  SemanticKind,
  SemanticRelation,
  SessionSnapshot,
  TraceabilityReport,
  WorkbenchSelection,
  OoadMemberKind,
} from "../types/model";
import {
  ALL_DIAGRAM_KINDS,
  getDiagramKindMeta,
  getToolboxGroupsForDiagram,
  getValidRelationsForConnection,
  inferNodePresentationDefaults,
  type DiagramKindMeta,
  type RelationOption,
  type ToolboxGroups,
  type ToolboxIconName,
  type ToolboxItem,
// @ts-expect-error -- 兼容 Node --experimental-strip-types 直接执行 TS 模块
} from "./astahMetamodel.ts";

export {
  ALL_DIAGRAM_KINDS,
  getDiagramKindMeta,
  getValidRelationsForConnection,
  type DiagramKindMeta,
  type RelationOption,
  type ToolboxGroups,
  type ToolboxIconName,
  type ToolboxItem,
};

/** 内置「项目需求」视图虚拟标签页 ID */
export const BUILTIN_REQ_VIEW_ID = "__project_req__";

export type InspectorMode = "requirement" | "model";

export type RequirementInspectorTab = "spec" | "ooad" | "trace";
export type ModelInspectorTab = "properties" | "view" | "requirements";
export type InspectorTabKey = RequirementInspectorTab | ModelInspectorTab;

export interface InspectorTabMeta {
  key: InspectorTabKey;
  label: string;
}

export interface InspectorModeResult {
  mode: InspectorMode;
  title: string;
  modePill: string;
  tabs: InspectorTabMeta[];
}

const REQUIREMENT_TABS: InspectorTabMeta[] = [
  { key: "spec", label: "规格定义" },
  { key: "ooad", label: "动名词拆解" },
  { key: "trace", label: "溯源与落点" },
];

const MODEL_TABS: InspectorTabMeta[] = [
  { key: "properties", label: "语义属性" },
  { key: "view", label: "图元视图" },
  { key: "requirements", label: "关联需求" },
];

/**
 * 根据全局命名视图模式解析主展示名称：
 * - `"logical"`：存在非空 `logical_name` 时返回 `logical_name`，否则回退 `name`；
 * - `"physical"`：始终返回英文物理标识 `name`；
 * - `"both"`：主标题返回 `logical_name || name`。
 */
export function resolveDisplayName(
  name: string,
  logicalName: string | null | undefined,
  mode: NamingMode
): string {
  const trimmedLogical = logicalName?.trim();
  if (mode === "physical") return name;
  return trimmedLogical || name;
}

/**
 * 在 `"both"` 中英双语模式下解析副标签（英文物理名），仅当 `logical_name` 存在且与 `name` 不同时返回 `name`。
 */
export function resolveSecondaryName(
  name: string,
  logicalName: string | null | undefined,
  mode: NamingMode
): string {
  if (mode !== "both") return "";
  const trimmedLogical = logicalName?.trim();
  return trimmedLogical && trimmedLogical !== name ? name : "";
}

/**
 * 将主名与副名格式化为紧凑单行文本（用于树节点、标签页与连线标签等单行位置）。
 */
export function formatInlineBilingualName(
  name: string,
  logicalName: string | null | undefined,
  mode: NamingMode
): string {
  const primary = resolveDisplayName(name, logicalName, mode);
  const secondary = resolveSecondaryName(name, logicalName, mode);
  return secondary ? `${primary} (${secondary})` : primary;
}

/**
 * 剥离 DFD DataStore / Process 名称开头与左侧徽标重复的编号前缀（如 `"D1 "`）。
 */
export function stripLeadingCode(
  title: string,
  code: string | null | undefined
): string {
  const trimmedCode = code?.trim();
  if (!trimmedCode) return title;
  const escaped = trimmedCode.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const stripped = title
    .replace(new RegExp(`^${escaped}(?:\\s+|[|·:：\\-]\\s*)`, "i"), "")
    .trim();
  return stripped || title;
}

export interface NodeRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type SimpleEdgeSide = "top" | "right" | "bottom" | "left";

export interface RoundedPolylineGeometry {
  path: string;
  labelX: number;
  labelY: number;
  srcTagX: number;
  srcTagY: number;
  tgtTagX: number;
  tgtTagY: number;
  srcTangent: Point2D;
  tgtTangent: Point2D;
}

export interface MindMapBezierGeometry {
  path: string;
  labelX: number;
  labelY: number;
  srcTagX: number;
  srcTagY: number;
  tgtTagX: number;
  tgtTagY: number;
  srcTangent: Point2D;
  tgtTangent: Point2D;
}

export function clampNum(v: number, min: number, max: number): number {
  return min > max ? (min + max) / 2 : Math.max(min, Math.min(max, v));
}

export function getNodeShapeKind(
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
  if (
    nt === "er-attribute" ||
    nt === "er_attribute" ||
    nt === "er-relationship" ||
    nt === "er_relationship"
  ) {
    return {
      rx: Math.max(8, rect.w / 2 - 2),
      ry: Math.max(6, rect.h / 2 - 2),
    };
  }
  if (
    nt === "decision" ||
    nt === "choice" ||
    nt === "choice-state" ||
    nt === "choice_state"
  ) {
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
export function clipPointToNonRectShape(
  otherX: number,
  otherY: number,
  curX: number,
  curY: number,
  rect: NodeRect,
  shape: "ellipse" | "diamond",
  nodeType?: string | null
): Point2D {
  const cx = rect.x + rect.w / 2;
  const cy = rect.y + rect.h / 2;
  const { rx, ry } = getShapeSemiAxes(rect, nodeType);

  if (Math.abs(otherX - curX) < 0.75 && Math.abs(curX - cx) < rx - 0.5) {
    const dxNorm = (curX - cx) / rx;
    const ySpan =
      shape === "ellipse"
        ? ry * Math.sqrt(Math.max(0, 1 - dxNorm * dxNorm))
        : ry * Math.max(0, 1 - Math.abs(dxNorm));
    const signY = otherY >= cy ? 1 : -1;
    return { x: curX, y: cy + signY * ySpan };
  }

  if (Math.abs(otherY - curY) < 0.75 && Math.abs(curY - cy) < ry - 0.5) {
    const dyNorm = (curY - cy) / ry;
    const xSpan =
      shape === "ellipse"
        ? rx * Math.sqrt(Math.max(0, 1 - dyNorm * dyNorm))
        : rx * Math.max(0, 1 - Math.abs(dyNorm));
    const signX = otherX >= cx ? 1 : -1;
    return { x: cx + signX * xSpan, y: curY };
  }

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
export function distanceToRectBorder(pt: Point2D, rect: NodeRect): number {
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
export function clipRayToRectBorder(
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
export function snapWaypointEndpoint(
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

/**
 * 对后端正交 waypoints 进行贴边吸附并保真同步相邻拐点坐标，
 * 彻底杜绝因 DOM 实测尺寸微差把正交水平/垂直段拉斜。
 */
export function snapOrthogonalWaypoints(
  rawWaypoints: ReadonlyArray<Point2D>,
  sourceNodeRect: NodeRect,
  targetNodeRect: NodeRect,
  options?: {
    sourceNodeType?: string | null;
    targetNodeType?: string | null;
    isStraight?: boolean;
  }
): Point2D[] {
  if (rawWaypoints.length < 2) {
    return rawWaypoints.map((p) => ({ x: p.x, y: p.y }));
  }

  const rawLastIdx = rawWaypoints.length - 1;
  const firstHoriz = Math.abs(rawWaypoints[1].y - rawWaypoints[0].y) < 1.5;
  const firstVert =
    !firstHoriz && Math.abs(rawWaypoints[1].x - rawWaypoints[0].x) < 1.5;
  const lastHoriz =
    Math.abs(rawWaypoints[rawLastIdx].y - rawWaypoints[rawLastIdx - 1].y) < 1.5;
  const lastVert =
    !lastHoriz &&
    Math.abs(rawWaypoints[rawLastIdx].x - rawWaypoints[rawLastIdx - 1].x) < 1.5;

  const snappedPts = rawWaypoints.map((p) => ({ x: p.x, y: p.y }));
  snappedPts[0] = snapWaypointEndpoint(
    snappedPts[0],
    snappedPts[1],
    sourceNodeRect,
    options?.sourceNodeType
  );
  const lastIdx = snappedPts.length - 1;
  snappedPts[lastIdx] = snapWaypointEndpoint(
    snappedPts[lastIdx],
    snappedPts[lastIdx - 1],
    targetNodeRect,
    options?.targetNodeType
  );

  if (snappedPts.length >= 3) {
    if (
      snappedPts.length === 3 &&
      ((firstHoriz && lastHoriz) || (firstVert && lastVert))
    ) {
      if (firstHoriz) {
        const overlapTop = Math.max(sourceNodeRect.y + 4, targetNodeRect.y + 4);
        const overlapBottom = Math.min(
          sourceNodeRect.y + sourceNodeRect.h - 4,
          targetNodeRect.y + targetNodeRect.h - 4
        );
        if (
          overlapTop <= overlapBottom &&
          snappedPts[0].y >= overlapTop &&
          snappedPts[0].y <= overlapBottom &&
          snappedPts[2].y >= overlapTop &&
          snappedPts[2].y <= overlapBottom
        ) {
          const alignedY = (snappedPts[0].y + snappedPts[2].y) / 2;
          snappedPts[0].y = alignedY;
          snappedPts[1].y = alignedY;
          snappedPts[2].y = alignedY;
        } else {
          snappedPts[1].y = snappedPts[0].y;
        }
      } else if (firstVert) {
        const overlapLeft = Math.max(sourceNodeRect.x + 4, targetNodeRect.x + 4);
        const overlapRight = Math.min(
          sourceNodeRect.x + sourceNodeRect.w - 4,
          targetNodeRect.x + targetNodeRect.w - 4
        );
        if (
          overlapLeft <= overlapRight &&
          snappedPts[0].x >= overlapLeft &&
          snappedPts[0].x <= overlapRight &&
          snappedPts[2].x >= overlapLeft &&
          snappedPts[2].x <= overlapRight
        ) {
          const alignedX = (snappedPts[0].x + snappedPts[2].x) / 2;
          snappedPts[0].x = alignedX;
          snappedPts[1].x = alignedX;
          snappedPts[2].x = alignedX;
        } else {
          snappedPts[1].x = snappedPts[0].x;
        }
      }
    } else {
      if (firstHoriz) {
        snappedPts[1].y = snappedPts[0].y;
      } else if (firstVert) {
        snappedPts[1].x = snappedPts[0].x;
      }
      if (lastHoriz) {
        snappedPts[lastIdx - 1].y = snappedPts[lastIdx].y;
      } else if (lastVert) {
        snappedPts[lastIdx - 1].x = snappedPts[lastIdx].x;
      }
    }
  } else if (snappedPts.length === 2 && !options?.isStraight) {
    if (firstHoriz) {
      const overlapTop = Math.max(sourceNodeRect.y + 4, targetNodeRect.y + 4);
      const overlapBottom = Math.min(
        sourceNodeRect.y + sourceNodeRect.h - 4,
        targetNodeRect.y + targetNodeRect.h - 4
      );
      if (
        overlapTop <= overlapBottom &&
        snappedPts[0].y >= overlapTop &&
        snappedPts[0].y <= overlapBottom &&
        snappedPts[1].y >= overlapTop &&
        snappedPts[1].y <= overlapBottom
      ) {
        const alignedY = (snappedPts[0].y + snappedPts[1].y) / 2;
        snappedPts[0].y = alignedY;
        snappedPts[1].y = alignedY;
      }
    } else if (firstVert) {
      const overlapLeft = Math.max(sourceNodeRect.x + 4, targetNodeRect.x + 4);
      const overlapRight = Math.min(
        sourceNodeRect.x + sourceNodeRect.w - 4,
        targetNodeRect.x + targetNodeRect.w - 4
      );
      if (
        overlapLeft <= overlapRight &&
        snappedPts[0].x >= overlapLeft &&
        snappedPts[0].x <= overlapRight &&
        snappedPts[1].x >= overlapLeft &&
        snappedPts[1].x <= overlapRight
      ) {
        const alignedX = (snappedPts[0].x + snappedPts[1].x) / 2;
        snappedPts[0].x = alignedX;
        snappedPts[1].x = alignedX;
      }
    }
  }

  return snappedPts;
}

/**
 * 构造脑图平滑三次贝塞尔树枝曲线与标签锚点。
 */
export function buildMindMapBezierGeometry(
  sourceRect: NodeRect,
  targetRect: NodeRect,
  options?: {
    labelRatio?: number;
    labelNormalOffset?: number;
  }
): MindMapBezierGeometry {
  const srcCx = sourceRect.x + sourceRect.w / 2;
  const srcCy = sourceRect.y + sourceRect.h / 2;
  const tgtCx = targetRect.x + targetRect.w / 2;
  const tgtCy = targetRect.y + targetRect.h / 2;
  const goingRight = tgtCx >= srcCx;

  const sx = goingRight ? sourceRect.x + sourceRect.w : sourceRect.x;
  const sy = srcCy;
  const tx = goingRight ? targetRect.x : targetRect.x + targetRect.w;
  const ty = tgtCy;
  const mx = (sx + tx) / 2;

  const path = `M ${sx} ${sy} C ${mx} ${sy}, ${mx} ${ty}, ${tx} ${ty}`;
  const dirX = goingRight ? 1 : -1;
  const srcTangent: Point2D = { x: dirX, y: 0 };
  const tgtTangent: Point2D = { x: dirX, y: 0 };

  const span = Math.abs(tx - sx);
  const tagDist = Math.min(26, Math.max(14, span * 0.18));
  const srcTagX = sx + srcTangent.x * tagDist;
  const srcTagY = sy;
  const tgtTagX = tx - tgtTangent.x * tagDist;
  const tgtTagY = ty;

  const t =
    options?.labelRatio !== undefined && Number.isFinite(options.labelRatio)
      ? clampNum(options.labelRatio, 0.08, 0.92)
      : 0.5;
  const u = 1 - t;
  const bx =
    u * u * u * sx +
    3 * u * u * t * mx +
    3 * u * t * t * mx +
    t * t * t * tx;
  const by =
    u * u * u * sy +
    3 * u * u * t * sy +
    3 * u * t * t * ty +
    t * t * t * ty;

  const dxdt = 3 * u * u * (mx - sx) + 3 * t * t * (tx - mx);
  const dydt = 6 * u * t * (ty - sy);
  const dLen = Math.hypot(dxdt, dydt);
  const ux = dLen > 1e-6 ? dxdt / dLen : dirX;
  const uy = dLen > 1e-6 ? dydt / dLen : 0;
  const nx = -uy;
  const ny = ux;
  const normalOffset =
    options?.labelNormalOffset !== undefined &&
    Number.isFinite(options.labelNormalOffset)
      ? options.labelNormalOffset
      : 0;

  return {
    path,
    labelX: bx + nx * normalOffset,
    labelY: by + ny * normalOffset,
    srcTagX,
    srcTagY,
    tgtTagX,
    tgtTagY,
    srcTangent,
    tgtTangent,
  };
}

function stableHashIndex(key: string): number {
  let h = 2166136261;
  for (let i = 0; i < key.length; i += 1) {
    h ^= key.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

/**
 * 将多段折线点集转换为带平滑 `Q` 圆角转角的 SVG Path，并计算防碰撞主标签坐标与两端端点标签锚点。
 *
 * 标签排布策略：
 * - 在 `>= 3` 段折线中优先选择最长的中间非端头贴边线段作为标签主承载体；
 * - 若显式传入 `labelRatio` / `labelNormalOffset`，优先按指定比例与法向偏移定位；
 * - 否则若同节点对或同走廊存在多条边（`slotCount > 1`），沿该线段在 `[0.35, 0.5, 0.65]` 区间错开落点。
 */
export function buildRoundedPolylinePath(
  rawPts: ReadonlyArray<Point2D>,
  radius = 6,
  options?: {
    slotIndex?: number;
    slotCount?: number;
    edgeId?: string;
    labelRatio?: number;
    labelNormalOffset?: number;
  }
): RoundedPolylineGeometry {
  if (rawPts.length === 0) {
    return {
      path: "",
      labelX: 0,
      labelY: 0,
      srcTagX: 0,
      srcTagY: 0,
      tgtTagX: 0,
      tgtTagY: 0,
      srcTangent: { x: 1, y: 0 },
      tgtTangent: { x: 1, y: 0 },
    };
  }
  if (rawPts.length === 1) {
    const p = rawPts[0];
    return {
      path: `M ${p.x} ${p.y}`,
      labelX: p.x,
      labelY: p.y,
      srcTagX: p.x,
      srcTagY: p.y,
      tgtTagX: p.x,
      tgtTagY: p.y,
      srcTangent: { x: 1, y: 0 },
      tgtTangent: { x: 1, y: 0 },
    };
  }

  // 合并连续重合点（保留首尾语义）
  const pts: Point2D[] = [rawPts[0]];
  for (let i = 1; i < rawPts.length - 1; i += 1) {
    const prev = pts[pts.length - 1];
    if (Math.hypot(rawPts[i].x - prev.x, rawPts[i].y - prev.y) >= 0.5) {
      pts.push(rawPts[i]);
    }
  }
  const lastRaw = rawPts[rawPts.length - 1];
  const lastKept = pts[pts.length - 1];
  if (pts.length === 1 || Math.hypot(lastRaw.x - lastKept.x, lastRaw.y - lastKept.y) >= 0.5) {
    pts.push(lastRaw);
  }

  const cmds: string[] = [`M ${pts[0].x} ${pts[0].y}`];
  if (pts.length === 2) {
    cmds.push(`L ${pts[1].x} ${pts[1].y}`);
  } else {
    for (let i = 1; i < pts.length - 1; i += 1) {
      const a = pts[i - 1];
      const b = pts[i];
      const c = pts[i + 1];
      const inDx = b.x - a.x;
      const inDy = b.y - a.y;
      const outDx = c.x - b.x;
      const outDy = c.y - b.y;
      const lenIn = Math.hypot(inDx, inDy);
      const lenOut = Math.hypot(outDx, outDy);

      if (lenIn < 1 || lenOut < 1 || radius <= 0) {
        cmds.push(`L ${b.x} ${b.y}`);
        continue;
      }

      const uxIn = inDx / lenIn;
      const uyIn = inDy / lenIn;
      const uxOut = outDx / lenOut;
      const uyOut = outDy / lenOut;
      const cross = Math.abs(uxIn * uyOut - uyIn * uxOut);
      if (cross < 1e-3) {
        // 共线点直接连直线，不生成冗余圆弧
        cmds.push(`L ${b.x} ${b.y}`);
        continue;
      }

      const r = Math.min(radius, lenIn * 0.4, lenOut * 0.4);
      const entryX = b.x - uxIn * r;
      const entryY = b.y - uyIn * r;
      const exitX = b.x + uxOut * r;
      const exitY = b.y + uyOut * r;
      cmds.push(`L ${entryX} ${entryY} Q ${b.x} ${b.y} ${exitX} ${exitY}`);
    }
    const last = pts[pts.length - 1];
    cmds.push(`L ${last.x} ${last.y}`);
  }

  // 选择主标签放置线段：优先从中间非端头线段选最长段
  const segCount = pts.length - 1;
  let bestSegIdx = 0;
  let bestSegLen = -1;
  if (segCount >= 3) {
    for (let i = 1; i < segCount - 1; i += 1) {
      const len = Math.hypot(pts[i + 1].x - pts[i].x, pts[i + 1].y - pts[i].y);
      if (len > bestSegLen) {
        bestSegLen = len;
        bestSegIdx = i;
      }
    }
  }
  if (bestSegLen < 24) {
    bestSegLen = -1;
    for (let i = 0; i < segCount; i += 1) {
      const len = Math.hypot(pts[i + 1].x - pts[i].x, pts[i + 1].y - pts[i].y);
      if (len > bestSegLen) {
        bestSegLen = len;
        bestSegIdx = i;
      }
    }
  }

  const slotCount = Math.max(1, options?.slotCount ?? 1);
  const slotIndex = Math.max(0, options?.slotIndex ?? 0);
  const STAGGER_TS = [0.35, 0.5, 0.65] as const;
  let labelT = 0.5;
  if (
    options?.labelRatio !== undefined &&
    Number.isFinite(options.labelRatio)
  ) {
    labelT = clampNum(options.labelRatio, 0.08, 0.92);
  } else if (slotCount > 1) {
    if (slotCount === 2) {
      labelT = slotIndex % 2 === 0 ? 0.35 : 0.65;
    } else if (slotCount === 3) {
      labelT = STAGGER_TS[slotIndex % 3];
    } else {
      const base = 0.26 + ((slotIndex % slotCount) / (slotCount - 1)) * 0.48;
      const hashJitter = options?.edgeId
        ? ((stableHashIndex(options.edgeId) % 3) - 1) * 0.02
        : 0;
      labelT = Math.max(0.24, Math.min(0.76, base + hashJitter));
    }
  }

  const segA = pts[bestSegIdx];
  const segB = pts[bestSegIdx + 1];
  const segDx = segB.x - segA.x;
  const segDy = segB.y - segA.y;
  const segLen = Math.hypot(segDx, segDy);
  const segUx = segLen > 1e-6 ? segDx / segLen : 1;
  const segUy = segLen > 1e-6 ? segDy / segLen : 0;
  const normalOffset =
    options?.labelNormalOffset !== undefined &&
    Number.isFinite(options.labelNormalOffset)
      ? options.labelNormalOffset
      : 0;
  const labelX = segA.x + segDx * labelT + -segUy * normalOffset;
  const labelY = segA.y + segDy * labelT + segUx * normalOffset;

  const firstDx = pts[1].x - pts[0].x;
  const firstDy = pts[1].y - pts[0].y;
  const firstLen = Math.hypot(firstDx, firstDy) || 1;
  const srcTangent: Point2D = { x: firstDx / firstLen, y: firstDy / firstLen };

  const n = pts.length;
  const lastDx = pts[n - 1].x - pts[n - 2].x;
  const lastDy = pts[n - 1].y - pts[n - 2].y;
  const lastLen = Math.hypot(lastDx, lastDy) || 1;
  const tgtTangent: Point2D = { x: lastDx / lastLen, y: lastDy / lastLen };

  const srcTagDist = Math.min(26, Math.max(14, firstLen * 0.25));
  const tgtTagDist = Math.min(26, Math.max(14, lastLen * 0.25));

  return {
    path: cmds.join(" "),
    labelX,
    labelY,
    srcTagX: pts[0].x + srcTangent.x * srcTagDist,
    srcTagY: pts[0].y + srcTangent.y * srcTagDist,
    tgtTagX: pts[n - 1].x - tgtTangent.x * tgtTagDist,
    tgtTagY: pts[n - 1].y - tgtTangent.y * tgtTagDist,
    srcTangent,
    tgtTangent,
  };
}

const EXPLICIT_HANDLE_PATTERN = /^(top|right|bottom|left)-([123])$/;

/** 根据矩形与标准 12 锚点名称解析绝对端口坐标与朝向 */
export function resolveHandlePoint(
  rect: NodeRect,
  handleId?: string | null
): { x: number; y: number; position: SimpleEdgeSide } | null {
  const m = (handleId ?? "").trim().match(EXPLICIT_HANDLE_PATTERN);
  if (!m) return null;
  const side = m[1] as SimpleEdgeSide;
  const idx = Number(m[2]) - 1;
  const ratio = [0.25, 0.5, 0.75][idx] ?? 0.5;
  switch (side) {
    case "top":
      return { x: rect.x + rect.w * ratio, y: rect.y, position: "top" };
    case "bottom":
      return {
        x: rect.x + rect.w * ratio,
        y: rect.y + rect.h,
        position: "bottom",
      };
    case "left":
      return { x: rect.x, y: rect.y + rect.h * ratio, position: "left" };
    case "right":
      return {
        x: rect.x + rect.w,
        y: rect.y + rect.h * ratio,
        position: "right",
      };
  }
}

export interface FallbackEdgeEndpointResult {
  effSourceX: number;
  effSourceY: number;
  effTargetX: number;
  effTargetY: number;
  effSourcePos: SimpleEdgeSide;
  effTargetPos: SimpleEdgeSide;
  routeAsStraight: boolean;
}

/**
 * 解析无后端 waypoints 时的前端兜底连线端点、端口朝向与直线/正交判断。
 * 供 `ModelingEdge` 与画布标签防碰撞共同调用，确保几何 100% 对齐。
 */
export function resolveFallbackEdgeEndpoints(params: {
  sourceX: number;
  sourceY: number;
  targetX: number;
  targetY: number;
  sourcePosition: SimpleEdgeSide;
  targetPosition: SimpleEdgeSide;
  hasExplicitSource: boolean;
  hasExplicitTarget: boolean;
  sourceNodeRect?: NodeRect;
  targetNodeRect?: NodeRect;
  sourceNodeType?: string | null;
  targetNodeType?: string | null;
  diagramKind?: DiagramKind;
  parallelIndex: number;
  parallelCount: number;
  isStraight: boolean;
}): FallbackEdgeEndpointResult {
  const {
    sourceX,
    sourceY,
    targetX,
    targetY,
    sourcePosition,
    targetPosition,
    hasExplicitSource,
    hasExplicitTarget,
    sourceNodeRect,
    targetNodeRect,
    sourceNodeType,
    targetNodeType,
    diagramKind,
    parallelIndex,
    parallelCount,
    isStraight,
  } = params;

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
      effSourcePos = srcAbove ? "bottom" : "top";
      effTargetPos = srcAbove ? "top" : "bottom";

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
        const srcStep = Math.min(
          22,
          Math.max(0, srcMax - srcMin) / parallelCount
        );
        effSourceX = clampNum(scx + idxOffset * srcStep, srcMin, srcMax);

        const tgtMin = Math.min(tgt.x + 14, tcx);
        const tgtMax = Math.max(tgt.x + tgt.w - 14, tcx);
        const tgtStep = Math.min(
          22,
          Math.max(0, tgtMax - tgtMin) / parallelCount
        );
        effTargetX = clampNum(tcx + idxOffset * tgtStep, tgtMin, tgtMax);
        routeAsStraight = false;
      }
    } else {
      const srcLeft = scx <= tcx;
      effSourceX = srcLeft ? src.x + src.w : src.x;
      effTargetX = srcLeft ? tgt.x : tgt.x + tgt.w;
      effSourcePos = srcLeft ? "right" : "left";
      effTargetPos = srcLeft ? "left" : "right";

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
        const srcStep = Math.min(
          22,
          Math.max(0, srcMax - srcMin) / parallelCount
        );
        effSourceY = clampNum(scy + idxOffset * srcStep, srcMin, srcMax);

        const tgtMin = Math.min(tgt.y + 12, tcy);
        const tgtMax = Math.max(tgt.y + tgt.h - 12, tcy);
        const tgtStep = Math.min(
          22,
          Math.max(0, tgtMax - tgtMin) / parallelCount
        );
        effTargetY = clampNum(tcy + idxOffset * tgtStep, tgtMin, tgtMax);
        routeAsStraight = false;
      }
    }
  } else if (sourceNodeRect && targetNodeRect) {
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
        effSourcePos = srcAbove ? "bottom" : "top";
        effTargetX = tcx;
        effTargetY = srcAbove ? tgt.y : tgt.y + tgt.h;
        effTargetPos = srcAbove ? "top" : "bottom";
      } else {
        const srcLeft = scx <= tcx;
        effSourceX = srcLeft ? src.x + src.w : src.x;
        effSourceY = scy;
        effSourcePos = srcLeft ? "right" : "left";
        effTargetX = srcLeft ? tgt.x : tgt.x + tgt.w;
        effTargetY = tcy;
        effTargetPos = srcLeft ? "left" : "right";
      }
    } else if (!hasExplicitSource && hasExplicitTarget) {
      const dx = effTargetX - scx;
      const dy = effTargetY - scy;
      if (Math.abs(dy) >= Math.abs(dx)) {
        effSourceX = scx;
        effSourceY = dy >= 0 ? src.y + src.h : src.y;
        effSourcePos = dy >= 0 ? "bottom" : "top";
      } else {
        effSourceX = dx >= 0 ? src.x + src.w : src.x;
        effSourceY = scy;
        effSourcePos = dx >= 0 ? "right" : "left";
      }
    } else if (hasExplicitSource && !hasExplicitTarget) {
      const dx = tcx - effSourceX;
      const dy = tcy - effSourceY;
      if (Math.abs(dy) >= Math.abs(dx)) {
        effTargetX = tcx;
        effTargetY = dy >= 0 ? tgt.y : tgt.y + tgt.h;
        effTargetPos = dy >= 0 ? "top" : "bottom";
      } else {
        effTargetX = dx >= 0 ? tgt.x : tgt.x + tgt.w;
        effTargetY = tcy;
        effTargetPos = dx >= 0 ? "left" : "right";
      }
    }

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

  return {
    effSourceX,
    effSourceY,
    effTargetX,
    effTargetY,
    effSourcePos,
    effTargetPos,
    routeAsStraight,
  };
}

/** 统一计算连线主显示标签文本（含构造型、双语名称、卫语句及时序编号） */
export function resolveEdgeMainLabel(params: {
  presentation?: Pick<EdgePresentation, "label"> & { kind?: RelationKind } | null;
  relation?: SemanticRelation | null;
  diagramKind?: DiagramKind;
  namingMode: NamingMode;
  sequenceNumber?: string | null;
}): string {
  const { presentation, relation, diagramKind, namingMode, sequenceNumber } =
    params;
  const baseRelTitle = relation
    ? relation.name || presentation?.label || ""
    : presentation?.label || "";
  const relLabel = relation
    ? baseRelTitle || relation.logical_name?.trim()
      ? formatInlineBilingualName(baseRelTitle, relation.logical_name, namingMode)
      : ""
    : baseRelTitle;
  const reqDefaultStereo = (() => {
    if (diagramKind !== "requirement") return "";
    switch (presentation?.kind) {
      case "derive":
        return "«deriveReqt»";
      case "satisfy":
        return "«satisfy»";
      case "verify":
        return "«verify»";
      case "trace":
        return "«trace»";
      default:
        return "";
    }
  })();
  const stereo = relation?.stereotype?.trim() || reqDefaultStereo;
  const normStereo = stereo.replace(/[«»<>]/g, "").toLowerCase();
  const normRel = relLabel.replace(/[«»<>]/g, "").toLowerCase();
  const skipStereo =
    diagramKind === "mind-map" ||
    !stereo ||
    stereo === relLabel ||
    (normStereo.length > 0 && normRel.includes(normStereo));
  const cleanGuard = (relation?.guard ?? "")
    .trim()
    .replace(/^\[+|\]+$/g, "")
    .trim();
  const normRelPlain = relLabel.replace(/[\[\]]/g, "").trim().toLowerCase();
  const skipGuard =
    !cleanGuard ||
    (normRelPlain.length > 0 && normRelPlain.includes(cleanGuard.toLowerCase()));
  const rawMainLabel = [
    !skipStereo ? stereo : "",
    relLabel,
    !skipGuard ? `[${cleanGuard}]` : "",
  ]
    .filter(Boolean)
    .join(" ");

  const seqNumber = sequenceNumber?.trim();
  const cleanMainLabel = rawMainLabel.replace(/^\d+(?:\.\d+)*[a-z]?:\s*/i, "");
  return diagramKind === "sequence" && seqNumber
    ? cleanMainLabel
      ? `${seqNumber}: ${cleanMainLabel}`
      : `${seqNumber}:`
    : rawMainLabel;
}

/** 估算画布连线主标签胶囊 `.edge-label-pill` 的像素宽高 */
export function estimateEdgeLabelSize(text: string): { w: number; h: number } {
  let width = 18;
  for (let i = 0; i < text.length; i += 1) {
    width += text.charCodeAt(i) > 255 ? 11 : 6.4;
  }
  return {
    w: Math.max(28, Math.ceil(width)),
    h: 22,
  };
}

/** 根据切向量与跨度对任意基准标签坐标应用 `labelRatio` 与 `labelNormalOffset` 微调 */
export function adjustEdgeLabelByTangent(
  baseX: number,
  baseY: number,
  tangent: Point2D,
  span: number,
  labelRatio?: number,
  labelNormalOffset?: number
): Point2D {
  const len = Math.hypot(tangent.x, tangent.y);
  const ux = len > 1e-6 ? tangent.x / len : 1;
  const uy = len > 1e-6 ? tangent.y / len : 0;
  const nx = -uy;
  const ny = ux;
  const ratioShift =
    labelRatio !== undefined && Number.isFinite(labelRatio)
      ? (clampNum(labelRatio, 0.08, 0.92) - 0.5) * Math.max(24, span)
      : 0;
  const normalShift =
    labelNormalOffset !== undefined && Number.isFinite(labelNormalOffset)
      ? labelNormalOffset
      : 0;
  return {
    x: baseX + ux * ratioShift + nx * normalShift,
    y: baseY + uy * ratioShift + ny * normalShift,
  };
}

/** 为 SmoothStep 正交路由推算中间走廊段切向量与有效滑动跨度 */
export function resolveSmoothStepLabelAxis(
  effSourceX: number,
  effSourceY: number,
  effTargetX: number,
  effTargetY: number,
  effSourcePos: SimpleEdgeSide,
  effTargetPos: SimpleEdgeSide
): { tangent: Point2D; span: number } {
  const dx = effTargetX - effSourceX;
  const dy = effTargetY - effSourceY;
  const srcHoriz = effSourcePos === "left" || effSourcePos === "right";
  const tgtHoriz = effTargetPos === "left" || effTargetPos === "right";

  if (srcHoriz && tgtHoriz) {
    if (Math.abs(dy) >= 24) {
      return { tangent: { x: 0, y: dy >= 0 ? 1 : -1 }, span: Math.abs(dy) };
    }
    return { tangent: { x: dx >= 0 ? 1 : -1, y: 0 }, span: Math.abs(dx) };
  }
  if (!srcHoriz && !tgtHoriz) {
    if (Math.abs(dx) >= 24) {
      return { tangent: { x: dx >= 0 ? 1 : -1, y: 0 }, span: Math.abs(dx) };
    }
    return { tangent: { x: 0, y: dy >= 0 ? 1 : -1 }, span: Math.abs(dy) };
  }
  const dist = Math.hypot(dx, dy);
  if (dist < 1e-6) {
    return { tangent: { x: 1, y: 0 }, span: 40 };
  }
  return { tangent: { x: dx / dist, y: dy / dist }, span: dist * 0.65 };
}

function rectOverlapArea(a: NodeRect, b: NodeRect, margin = 0): number {
  const ax0 = a.x - margin;
  const ay0 = a.y - margin;
  const ax1 = a.x + a.w + margin;
  const ay1 = a.y + a.h + margin;
  const ox = Math.max(0, Math.min(ax1, b.x + b.w) - Math.max(ax0, b.x));
  if (ox <= 0) return 0;
  const oy = Math.max(0, Math.min(ay1, b.y + b.h) - Math.max(ay0, b.y));
  return ox * oy;
}

export interface EdgeLabelCollisionInput {
  edgeId: string;
  presentation: EdgePresentation;
  relation: SemanticRelation | null;
  diagramKind: DiagramKind;
  namingMode: NamingMode;
  sequenceNumber?: string;
  sourceNodeRect?: NodeRect;
  targetNodeRect?: NodeRect;
  sourceNodeType?: string | null;
  targetNodeType?: string | null;
  parallelIndex: number;
  parallelCount: number;
  corridorIndex: number;
  corridorCount: number;
  smoothStepBaseLabel?: Point2D;
}

export interface EdgeLabelPlacement {
  labelRatio: number;
  labelNormalOffset: number;
}

const LABEL_COLLISION_CANDIDATES: ReadonlyArray<EdgeLabelPlacement> = [
  { labelRatio: 0.5, labelNormalOffset: 0 },
  { labelRatio: 0.36, labelNormalOffset: 0 },
  { labelRatio: 0.64, labelNormalOffset: 0 },
  { labelRatio: 0.24, labelNormalOffset: 0 },
  { labelRatio: 0.76, labelNormalOffset: 0 },
  { labelRatio: 0.5, labelNormalOffset: 16 },
  { labelRatio: 0.5, labelNormalOffset: -16 },
  { labelRatio: 0.36, labelNormalOffset: 16 },
  { labelRatio: 0.64, labelNormalOffset: -16 },
  { labelRatio: 0.36, labelNormalOffset: -16 },
  { labelRatio: 0.64, labelNormalOffset: 16 },
  { labelRatio: 0.5, labelNormalOffset: 28 },
  { labelRatio: 0.5, labelNormalOffset: -28 },
  { labelRatio: 0.24, labelNormalOffset: 16 },
  { labelRatio: 0.76, labelNormalOffset: -16 },
  { labelRatio: 0.24, labelNormalOffset: -16 },
  { labelRatio: 0.76, labelNormalOffset: 16 },
  { labelRatio: 0.36, labelNormalOffset: 28 },
  { labelRatio: 0.64, labelNormalOffset: -28 },
  { labelRatio: 0.36, labelNormalOffset: -28 },
  { labelRatio: 0.64, labelNormalOffset: 28 },
  { labelRatio: 0.24, labelNormalOffset: 28 },
  { labelRatio: 0.76, labelNormalOffset: -28 },
  { labelRatio: 0.24, labelNormalOffset: -28 },
  { labelRatio: 0.76, labelNormalOffset: 28 },
];

function evaluateEdgeLabelCenter(
  item: EdgeLabelCollisionInput,
  candidate: EdgeLabelPlacement
): Point2D | null {
  const {
    edgeId,
    presentation,
    relation,
    diagramKind,
    sourceNodeRect,
    targetNodeRect,
    sourceNodeType,
    targetNodeType,
    parallelIndex,
    parallelCount,
    corridorIndex,
    corridorCount,
    smoothStepBaseLabel,
  } = item;

  if (!sourceNodeRect || !targetNodeRect) return null;
  const isSelfLoop =
    presentation.source_node_id === presentation.target_node_id;
  const isStraight = presentation.style === "straight";

  if (diagramKind === "sequence") {
    const srcCenterX = sourceNodeRect.x + sourceNodeRect.w / 2;
    const tgtCenterX = targetNodeRect.x + targetNodeRect.w / 2;
    const seqMinY = Math.max(sourceNodeRect.y, targetNodeRect.y) + 46;
    const msgY = Math.max(
      presentation.y_offset ?? sourceNodeRect.y + 136,
      seqMinY
    );
    if (isSelfLoop) {
      return adjustEdgeLabelByTangent(
        srcCenterX + 74,
        msgY + 13,
        { x: 0, y: 1 },
        26,
        candidate.labelRatio,
        candidate.labelNormalOffset
      );
    }
    const isCreateMsg =
      (relation?.stereotype ?? "").toLowerCase().includes("create") ||
      (presentation.label ?? "").toLowerCase().includes("«create»");
    const goingRight = tgtCenterX >= srcCenterX;
    const startX = srcCenterX + (goingRight ? 5 : -5);
    const endX = isCreateMsg
      ? goingRight
        ? targetNodeRect.x
        : targetNodeRect.x + targetNodeRect.w
      : tgtCenterX + (goingRight ? -5 : 5);
    const y = isCreateMsg ? targetNodeRect.y + 20 : msgY;
    return adjustEdgeLabelByTangent(
      (startX + endX) / 2,
      y - 12,
      { x: goingRight ? 1 : -1, y: 0 },
      Math.abs(endX - startX),
      candidate.labelRatio,
      candidate.labelNormalOffset
    );
  }

  if (isSelfLoop) {
    const baseX = sourceNodeRect.x + sourceNodeRect.w + 56;
    const baseY = sourceNodeRect.y + sourceNodeRect.h * 0.5;
    return adjustEdgeLabelByTangent(
      baseX,
      baseY,
      { x: 0, y: 1 },
      42,
      candidate.labelRatio,
      candidate.labelNormalOffset
    );
  }

  if (diagramKind === "mind-map") {
    const geo = buildMindMapBezierGeometry(sourceNodeRect, targetNodeRect, {
      labelRatio: candidate.labelRatio,
      labelNormalOffset: candidate.labelNormalOffset,
    });
    return { x: geo.labelX, y: geo.labelY };
  }

  const labelSlotCount = parallelCount > 1 ? parallelCount : corridorCount;
  const labelSlotIndex = parallelCount > 1 ? parallelIndex : corridorIndex;
  const rawWaypoints = presentation.waypoints ?? [];
  const canUseBackendWaypoints =
    rawWaypoints.length >= 2 &&
    distanceToRectBorder(rawWaypoints[0], sourceNodeRect) < 40 &&
    distanceToRectBorder(
      rawWaypoints[rawWaypoints.length - 1],
      targetNodeRect
    ) < 40;

  if (canUseBackendWaypoints) {
    const snappedPts = snapOrthogonalWaypoints(
      rawWaypoints,
      sourceNodeRect,
      targetNodeRect,
      { sourceNodeType, targetNodeType, isStraight }
    );
    const poly = buildRoundedPolylinePath(snappedPts, 6, {
      slotIndex: labelSlotIndex,
      slotCount: labelSlotCount,
      edgeId,
      labelRatio: candidate.labelRatio,
      labelNormalOffset: candidate.labelNormalOffset,
    });
    return { x: poly.labelX, y: poly.labelY };
  }

  const resolvedSrcHandle = resolveHandlePoint(
    sourceNodeRect,
    presentation.source_handle
  );
  const resolvedTgtHandle = resolveHandlePoint(
    targetNodeRect,
    presentation.target_handle
  );
  const endpoints = resolveFallbackEdgeEndpoints({
    sourceX:
      resolvedSrcHandle?.x ?? sourceNodeRect.x + sourceNodeRect.w / 2,
    sourceY:
      resolvedSrcHandle?.y ?? sourceNodeRect.y + sourceNodeRect.h / 2,
    targetX:
      resolvedTgtHandle?.x ?? targetNodeRect.x + targetNodeRect.w / 2,
    targetY:
      resolvedTgtHandle?.y ?? targetNodeRect.y + targetNodeRect.h / 2,
    sourcePosition: resolvedSrcHandle?.position ?? "bottom",
    targetPosition: resolvedTgtHandle?.position ?? "top",
    hasExplicitSource: Boolean(resolvedSrcHandle),
    hasExplicitTarget: Boolean(resolvedTgtHandle),
    sourceNodeRect,
    targetNodeRect,
    sourceNodeType,
    targetNodeType,
    diagramKind,
    parallelIndex,
    parallelCount,
    isStraight,
  });

  if (endpoints.routeAsStraight) {
    const poly = buildRoundedPolylinePath(
      [
        { x: endpoints.effSourceX, y: endpoints.effSourceY },
        { x: endpoints.effTargetX, y: endpoints.effTargetY },
      ],
      6,
      {
        slotIndex: labelSlotIndex,
        slotCount: labelSlotCount,
        edgeId,
        labelRatio: candidate.labelRatio,
        labelNormalOffset: candidate.labelNormalOffset,
      }
    );
    return { x: poly.labelX, y: poly.labelY };
  }

  const baseCenter = smoothStepBaseLabel ?? {
    x: (endpoints.effSourceX + endpoints.effTargetX) / 2,
    y: (endpoints.effSourceY + endpoints.effTargetY) / 2,
  };
  const axis = resolveSmoothStepLabelAxis(
    endpoints.effSourceX,
    endpoints.effSourceY,
    endpoints.effTargetX,
    endpoints.effTargetY,
    endpoints.effSourcePos,
    endpoints.effTargetPos
  );
  return adjustEdgeLabelByTangent(
    baseCenter.x,
    baseCenter.y,
    axis.tangent,
    axis.span,
    candidate.labelRatio,
    candidate.labelNormalOffset
  );
}

/**
 * 画布全局连线标签防碰撞分配器：
 * 以所有非容器节点矩形为禁用碰撞盒，依次为每条带文字连线尝试 `(labelRatio, labelNormalOffset)` 候选，
 * 优先选择无碰撞或总重叠面积最小的位置，并将已放置标签盒写入 `placedLabelBoxes` 避免叠字。
 */
export function computeEdgeLabelPlacements(
  edges: ReadonlyArray<EdgeLabelCollisionInput>,
  obstacleNodeRects: ReadonlyArray<NodeRect>
): Map<string, EdgeLabelPlacement> {
  const result = new Map<string, EdgeLabelPlacement>();
  const placedLabelBoxes: NodeRect[] = [];

  for (const item of edges) {
    const mainLabel = resolveEdgeMainLabel({
      presentation: item.presentation,
      relation: item.relation,
      diagramKind: item.diagramKind,
      namingMode: item.namingMode,
      sequenceNumber: item.sequenceNumber,
    });
    if (!mainLabel.trim()) continue;

    const size = estimateEdgeLabelSize(mainLabel);
    let bestPlacement: EdgeLabelPlacement = LABEL_COLLISION_CANDIDATES[0];
    let bestBox: NodeRect | null = null;
    let bestPenalty = Number.POSITIVE_INFINITY;

    for (const candidate of LABEL_COLLISION_CANDIDATES) {
      const center = evaluateEdgeLabelCenter(item, candidate);
      if (!center) break;

      const box: NodeRect = {
        x: center.x - size.w / 2,
        y: center.y - size.h / 2,
        w: size.w,
        h: size.h,
      };

      let nodeOverlap = 0;
      for (const nodeRect of obstacleNodeRects) {
        nodeOverlap += rectOverlapArea(box, nodeRect, 1);
      }
      let labelOverlap = 0;
      for (const placed of placedLabelBoxes) {
        labelOverlap += rectOverlapArea(box, placed, 2);
      }

      const penalty = nodeOverlap * 2 + labelOverlap;
      if (penalty === 0) {
        bestPlacement = candidate;
        bestBox = box;
        bestPenalty = 0;
        break;
      }
      if (penalty < bestPenalty) {
        bestPenalty = penalty;
        bestPlacement = candidate;
        bestBox = box;
      }
    }

    result.set(item.edgeId, bestPlacement);
    if (bestBox) {
      placedLabelBoxes.push(bestBox);
    }
  }

  return result;
}

/**
 * 判断右侧上下文多态检查器处于「需求模式」还是「模型模式」，并返回允许切换的 Tab 列表。
 */
export function resolveInspectorMode(
  activeTabId: string | null | undefined,
  selection: WorkbenchSelection
): InspectorModeResult {
  const isReqSelection =
    selection.type === "requirement" || selection.type === "source";
  const isModelSelection =
    selection.type === "node" ||
    selection.type === "edge" ||
    selection.type === "element" ||
    selection.type === "package";

  const mode: InspectorMode = isReqSelection
    ? "requirement"
    : !isModelSelection && activeTabId === BUILTIN_REQ_VIEW_ID
      ? "requirement"
      : "model";

  if (mode === "requirement") {
    return {
      mode: "requirement",
      title: "需求检查器",
      modePill: "需求模式",
      tabs: REQUIREMENT_TABS,
    };
  }
  return {
    mode: "model",
    title: "模型检查器",
    modePill: "模型模式",
    tabs: MODEL_TABS,
  };
}

/**
 * 当切换上下文模式时，将当前 Tab 对齐到目标模式的有效 Tab。
 */
export function normalizeInspectorTab(
  mode: InspectorMode,
  currentTab: InspectorTabKey
): InspectorTabKey {
  if (mode === "requirement") {
    if (currentTab === "spec" || currentTab === "ooad" || currentTab === "trace") {
      return currentTab;
    }
    if (currentTab === "requirements") return "trace";
    return "spec";
  }
  if (
    currentTab === "properties" ||
    currentTab === "view" ||
    currentTab === "requirements"
  ) {
    return currentTab;
  }
  if (currentTab === "trace") return "requirements";
  return "properties";
}

export interface DiagramBreadcrumbItem {
  diagramId: string;
  name: string;
  logicalName?: string | null;
  level: string;
  ownerElementId: string | null;
}

/**
 * 根据 `parent_diagram_id` 自底向上构建 L0 ➔ L1 ➔ L2 情境子图面包屑路径，
 * 并通过 visited 集合严格防御循环引用死循环。
 */
export function buildDiagramBreadcrumbs(
  diagrams: Record<string, DiagramDocument>,
  activeDiagramId: string | null | undefined
): DiagramBreadcrumbItem[] {
  if (!activeDiagramId) return [];
  const current = diagrams[activeDiagramId];
  if (!current) return [];

  const chain: DiagramBreadcrumbItem[] = [];
  const visited = new Set<string>();
  let cursor: DiagramDocument | undefined = current;

  while (cursor && !visited.has(cursor.id)) {
    visited.add(cursor.id);
    chain.unshift({
      diagramId: cursor.id,
      name: cursor.name,
      logicalName: cursor.logical_name ?? null,
      level: cursor.level,
      ownerElementId: cursor.owner_element_id ?? null,
    });
    cursor = cursor.parent_diagram_id
      ? diagrams[cursor.parent_diagram_id]
      : undefined;
  }

  return chain;
}

/**
 * 根据 `DiagramKind` 返回动态图元工具箱分类分组（常用展开 / 高级折叠）。
 * 完整接入 astahMetamodel.ts 中的 16 种图表配置。
 */
export function getToolboxGroups(kind: DiagramKind): ToolboxGroups {
  return getToolboxGroupsForDiagram(kind);
}

export type PaletteCategory =
  | "command"
  | "requirement"
  | "diagram"
  | "element"
  | "package";

export interface PaletteActionDef {
  id: string;
  label: string;
  detail: string;
  shortcut?: string;
}

export interface PaletteItem {
  id: string;
  category: PaletteCategory;
  categoryLabel: string;
  title: string;
  subtitle: string;
  shortcut?: string;
  targetId?: string;
  diagramId?: string;
  score: number;
}

function fuzzyMatchScore(query: string, text: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 1;
  const target = text.toLowerCase();
  if (target === q) return 120;
  if (target.startsWith(q)) return 90;
  const idx = target.indexOf(q);
  if (idx >= 0) return 70 - Math.min(idx, 30);

  // 有序字符子序列模糊匹配
  let qi = 0;
  for (let i = 0; i < target.length && qi < q.length; i += 1) {
    if (target[i] === q[qi]) qi += 1;
  }
  return qi === q.length ? 30 : 0;
}

/**
 * `Ctrl+K` 命令面板模糊检索（覆盖需求、元素、图表、包与快捷指令）。
 */
export function searchCommandPaletteItems(
  query: string,
  snapshot: SessionSnapshot | null,
  actions: PaletteActionDef[]
): PaletteItem[] {
  const results: PaletteItem[] = [];

  for (const act of actions) {
    const s = Math.max(
      fuzzyMatchScore(query, act.label),
      fuzzyMatchScore(query, act.detail)
    );
    if (s > 0) {
      results.push({
        id: `cmd:${act.id}`,
        category: "command",
        categoryLabel: "指令",
        title: act.label,
        subtitle: act.detail,
        shortcut: act.shortcut,
        targetId: act.id,
        score: s + 10,
      });
    }
  }

  if (!snapshot) {
    return results.sort((a, b) => b.score - a.score);
  }

  const proj = snapshot.project;

  // 图表检索
  for (const diag of Object.values(proj.diagrams)) {
    const meta = getDiagramKindMeta(diag.kind);
    const s = Math.max(
      fuzzyMatchScore(query, diag.name),
      fuzzyMatchScore(query, diag.logical_name ?? ""),
      fuzzyMatchScore(query, `${diag.level} ${meta.label}`)
    );
    if (s > 0) {
      results.push({
        id: `diag:${diag.id}`,
        category: "diagram",
        categoryLabel: "图表",
        title: diag.logical_name && diag.logical_name !== diag.name
          ? `${diag.logical_name} (${diag.name})`
          : diag.name,
        subtitle: `${diag.level} · ${meta.label} · ${diag.nodes.length} 节点`,
        diagramId: diag.id,
        targetId: diag.id,
        score: s + 6,
      });
    }
  }

  // 需求检索
  for (const req of Object.values(proj.requirements)) {
    const s = Math.max(
      fuzzyMatchScore(query, `${req.code} ${req.title}`),
      fuzzyMatchScore(query, req.description)
    );
    if (s > 0) {
      results.push({
        id: `req:${req.id}`,
        category: "requirement",
        categoryLabel: "需求",
        title: `${req.code} · ${req.title}`,
        subtitle: `${req.priority} · ${req.status === "confirmed" ? "已确认" : "待确认"}`,
        targetId: req.id,
        score: s + 5,
      });
    }
  }

  // 语义元素检索
  const refsIndex = buildElementDiagramIndex(proj);
  for (const el of Object.values(proj.elements)) {
    const refs = refsIndex[el.id] ?? [];
    const s = Math.max(
      fuzzyMatchScore(query, el.name),
      fuzzyMatchScore(query, el.logical_name ?? ""),
      fuzzyMatchScore(query, el.code ?? "")
    );
    if (s > 0) {
      results.push({
        id: `el:${el.id}`,
        category: "element",
        categoryLabel: "元素",
        title: el.logical_name ? `${el.name} (${el.logical_name})` : el.name,
        subtitle: `${el.kind} · 投影 ${refs.length} 处`,
        targetId: el.id,
        diagramId: refs[0],
        score: s + 3,
      });
    }
  }

  // 包检索
  for (const pkg of proj.packages) {
    const s = Math.max(
      fuzzyMatchScore(query, pkg.name),
      fuzzyMatchScore(query, pkg.logical_name ?? "")
    );
    if (s > 0) {
      results.push({
        id: `pkg:${pkg.id}`,
        category: "package",
        categoryLabel: "命名空间",
        title: pkg.logical_name && pkg.logical_name !== pkg.name
          ? `${pkg.logical_name} (${pkg.name})`
          : pkg.name,
        subtitle: `包 ID: ${pkg.id}`,
        targetId: pkg.id,
        score: s,
      });
    }
  }

  return results.sort((a, b) => b.score - a.score).slice(0, 60);
}

/** 索引每个语义元素被投影到的图表 ID 列表 */
export function buildElementDiagramIndex(
  project: ProjectDocument
): Record<string, string[]> {
  const index: Record<string, string[]> = {};
  for (const diag of Object.values(project.diagrams)) {
    for (const node of diag.nodes) {
      if (!node.element_id) continue;
      if (!index[node.element_id]) {
        index[node.element_id] = [];
      }
      if (!index[node.element_id].includes(diag.id)) {
        index[node.element_id].push(diag.id);
      }
    }
  }
  return index;
}

/** 获取某个语义元素下辖的子图列表 */
export function getChildDiagramsOfElement(
  project: ProjectDocument,
  elementId: string
): DiagramDocument[] {
  return Object.values(project.diagrams).filter(
    (d) => d.owner_element_id === elementId
  );
}

// ============================================================================
// BatchOp 构建辅助函数（纯函数，直接对接后端 apply_session_batch）
// ============================================================================

/** 从当前图移除视图投影（Delete 键语义，保留语义元素） */
export function buildRemoveNodePresentationOp(
  diagramId: string,
  nodeId: string
): BatchOp {
  return {
    op: "remove_node_presentation",
    diagram_id: diagramId,
    node_id: nodeId,
  };
}

/** 从模型库级联永久删除语义元素（Ctrl+Delete 键语义） */
export function buildDeleteElementOp(elementId: string): BatchOp {
  return {
    op: "delete_element",
    id: elementId,
  };
}

/** 构建完整 UpsertElement 载荷（保留未修改字段） */
export function buildUpsertElementOp(
  element: SemanticElement,
  patch: Partial<Omit<SemanticElement, "id" | "tags">>
): BatchOp {
  return {
    op: "upsert_element",
    id: element.id,
    kind: patch.kind ?? element.kind,
    name: patch.name ?? element.name,
    logical_name:
      patch.logical_name !== undefined
        ? patch.logical_name
        : (element.logical_name ?? null),
    package_id:
      patch.package_id !== undefined
        ? patch.package_id
        : (element.package_id ?? null),
    code: patch.code !== undefined ? patch.code : (element.code ?? null),
    stereotypes: patch.stereotypes ?? element.stereotypes,
    description: patch.description ?? element.description,
    attributes: patch.attributes ?? element.attributes,
    operations: patch.operations ?? element.operations,
    columns: patch.columns ?? element.columns,
    enum_literals: patch.enum_literals ?? element.enum_literals,
    state_behaviors:
      patch.state_behaviors !== undefined
        ? patch.state_behaviors
        : (element.state_behaviors ?? null),
    requirement_ids: patch.requirement_ids ?? element.requirement_ids,
    agent_added: patch.agent_added ?? element.agent_added,
  };
}

/** 构建完整 UpsertRequirement 载荷（保留未修改字段） */
export function buildUpsertRequirementOp(
  req: RequirementSpec,
  patch: Partial<Omit<RequirementSpec, "id">>
): BatchOp {
  return {
    op: "upsert_requirement",
    id: req.id,
    code: patch.code ?? req.code,
    category: patch.category ?? req.category,
    priority: patch.priority ?? req.priority,
    status: patch.status ?? req.status,
    title: patch.title ?? req.title,
    description: patch.description ?? req.description,
    probe_dimension:
      patch.probe_dimension !== undefined
        ? patch.probe_dimension
        : (req.probe_dimension ?? null),
    gap_note:
      patch.gap_note !== undefined ? patch.gap_note : (req.gap_note ?? null),
    source_clause_ids: patch.source_clause_ids ?? req.source_clause_ids,
    acceptance_criteria: patch.acceptance_criteria ?? req.acceptance_criteria,
    ooad: patch.ooad ?? req.ooad,
    stakeholder:
      patch.stakeholder !== undefined
        ? patch.stakeholder
        : (req.stakeholder ?? null),
  };
}

/** QuickEdit 重命名提交指令（语义元素跨图同步，支持按命名模式更新物理名或逻辑名，纯图形注记更新 custom_title） */
export function buildQuickEditRenameOps(
  element: SemanticElement | null,
  node: NodePresentation,
  diagramId: string,
  newName: string,
  namingMode: NamingMode = "physical"
): BatchOp[] {
  const trimmed = newName.trim();
  if (!trimmed) return [];
  if (element) {
    if (namingMode === "logical" && element.logical_name?.trim()) {
      return [buildUpsertElementOp(element, { logical_name: trimmed })];
    }
    return [buildUpsertElementOp(element, { name: trimmed })];
  }
  return [
    {
      op: "update_node_presentation",
      diagram_id: diagramId,
      node_id: node.id,
      custom_title: trimmed,
    },
  ];
}

/** QuickEdit 成员 DSL 解析后追加到语义元素（支持属性/方法/ER 表字段） */
export function buildQuickEditAddMemberOp(
  element: SemanticElement,
  parsed: ParsedMember
): BatchOp {
  if ("Attribute" in parsed) {
    const attr = parsed.Attribute;
    if (element.kind === "table" || element.kind === "er_entity") {
      return buildUpsertElementOp(element, {
        columns: [
          ...element.columns,
          {
            name: attr.name,
            logical_name: null,
            data_type: attr.data_type,
            pk: false,
            fk: false,
            not_null: false,
            unique: false,
            default_value: attr.default_value ?? null,
          },
        ],
      });
    }
    return buildUpsertElementOp(element, {
      attributes: [...element.attributes, attr],
    });
  }

  return buildUpsertElementOp(element, {
    operations: [...element.operations, parsed.Operation],
  });
}

/** 构建 OOAD 缺失成员一键补建 BatchOp */
export function buildProvisionOoadMemberOp(
  requirementId: string | null,
  targetElementId: string,
  kind: OoadMemberKind,
  memberDsl: string
): BatchOp {
  return {
    op: "provision_ooad_member",
    requirement_id: requirementId,
    target_element_id: targetElementId,
    kind,
    member_dsl: memberDsl,
  };
}

/** 切换语义元素与需求之间的绑定关系 */
export function buildToggleRequirementBindingOp(
  element: SemanticElement,
  requirementId: string
): BatchOp {
  const exists = element.requirement_ids.includes(requirementId);
  const nextIds = exists
    ? element.requirement_ids.filter((id) => id !== requirementId)
    : [...element.requirement_ids, requirementId];
  return buildUpsertElementOp(element, { requirement_ids: nextIds });
}

/** 更新节点视图选项（如单图 hide_private / color_token / show_attributes 等） */
export function buildNodeViewUpdateOp(
  diagramId: string,
  node: NodePresentation,
  patch: Partial<NodeViewOptions>
): BatchOp {
  return {
    op: "update_node_presentation",
    diagram_id: diagramId,
    node_id: node.id,
    view: {
      ...node.view,
      ...patch,
    },
  };
}

/** 创建或更新包节点 BatchOp */
export function buildCreatePackageOps(
  name: string,
  parentId?: string | null
): BatchOp[] {
  const trimmed = name.trim();
  if (!trimmed) return [];
  return [
    {
      op: "upsert_package",
      ref_id: "pkg_new",
      name: trimmed,
      parent_id: parentId ?? null,
    },
  ];
}

/** 创建新图表 BatchOp（自动回填图种默认分层 level） */
export function buildCreateDiagramOps(params: {
  kind: DiagramKind;
  name: string;
  level?: DiagramLevel;
  ownerPackageId?: string | null;
  ownerElementId?: string | null;
  parentDiagramId?: string | null;
}): { diagramRefId: string; ops: BatchOp[] } {
  const meta = getDiagramKindMeta(params.kind);
  const diagramRefId = "diag_new";
  const resolvedName = params.name.trim() || meta.label;
  return {
    diagramRefId,
    ops: [
      {
        op: "create_diagram",
        ref_id: diagramRefId,
        kind: params.kind,
        name: resolvedName,
        level: params.level ?? meta.defaultLevel,
        owner_package_id: params.ownerPackageId ?? null,
        owner_element_id: params.ownerElementId ?? null,
        parent_diagram_id: params.parentDiagramId ?? null,
        agent_added: false,
      },
    ],
  };
}

/** 将模型库已有语义元素投影到目标画布（按图种与元素类型自动推断 node_type 与默认尺寸） */
export function buildProjectExistingElementToDiagramOps(params: {
  diagram: DiagramDocument;
  element: SemanticElement;
  x: number;
  y: number;
}): BatchOp[] {
  const { diagram, element, x, y } = params;
  const spec = inferNodePresentationDefaults(diagram.kind, element.kind, element);
  return [
    {
      op: "add_node_presentation",
      diagram_id: diagram.id,
      element_id: element.id,
      node_type: spec.nodeType,
      x: Math.round(x),
      y: Math.round(y),
      w: spec.w,
      h: spec.h,
      pinned: false,
      parent_node_id: null,
      view: {
        show_attributes: true,
        show_operations: true,
        hide_private: false,
        color_token: "",
        edge_style: "orthogonal",
        collapsed: false,
      },
    },
  ];
}

/** 时序图消息编号模式：层级嵌套（1 -> 1.1 -> 1.2 -> 2）、扁平递增（1 -> 2 -> 3）或关闭 */
export type SequenceNumberingMode = "hierarchical" | "flat" | "none";

/**
 * 依据 Astah `SequenceDiagramHelper` / `k.java` 算法为时序图消息计算调用序号。
 *
 * 规则摘要：
 * - 仅在 `diagram.kind === "sequence"` 且 `mode !== "none"` 时计算，否则返回 `{}`；
 * - 自动过滤 `note-link` 及两端包含 `note`/`text` 的注释连线；
 * - 提取每条消息有效纵坐标 `ep.y_offset ?? (src.y + 64 + idx * 42)` 并按 `y` 升序排列（同 Y 保持原边顺序）；
 * - `return-message` 不参与编号与计数，仅作为同步调用帧的退出边界；
 * - 层级模式下结合 LIFO 返回消息配对与未显式返回调用的包络 `endY`，维护调用帧栈动态生成 `1 / 1.1 / 1.2 / 2` 序号。
 */
export function computeSequenceMessageNumbers(
  diagram: DiagramDocument,
  relations: Record<string, SemanticRelation>,
  mode: SequenceNumberingMode = "hierarchical"
): Record<string, string> {
  if (diagram.kind !== "sequence" || mode === "none") {
    return {};
  }

  const nodeById = new Map(diagram.nodes.map((n) => [n.id, n]));

  interface SeqMsgItem {
    edgeId: string;
    order: number;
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
      if (ep.kind === "note-link") return null;
      const srcNode = nodeById.get(ep.source_node_id);
      const tgtNode = nodeById.get(ep.target_node_id);
      if (!srcNode || !tgtNode) return null;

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
      const labelText = `${ep.label} ${rel?.name ?? ""}`.toLowerCase();
      const isDestroy =
        stereo === "destroy" ||
        stereo === "«destroy»" ||
        labelText.includes("«destroy»");

      const y = ep.y_offset ?? srcNode.y + 64 + idx * 42;
      return {
        edgeId: ep.id,
        order: idx,
        kind: ep.kind,
        srcId: ep.source_node_id,
        tgtId: ep.target_node_id,
        y,
        isSelf: ep.source_node_id === ep.target_node_id,
        isDestroy,
      };
    })
    .filter((item): item is SeqMsgItem => item !== null)
    .sort((a, b) => a.y - b.y || a.order - b.order);

  const result: Record<string, string> = {};

  if (mode === "flat") {
    let flatSeq = 0;
    for (const msg of msgs) {
      if (msg.kind === "return-message") continue;
      flatSeq += 1;
      result[msg.edgeId] = String(flatSeq);
    }
    return result;
  }

  // 1. LIFO 配对同步调用与显式返回消息（open.srcId === ret.tgtId && open.tgtId === ret.srcId）
  const openSyncStack: number[] = [];
  for (let i = 0; i < msgs.length; i += 1) {
    const cur = msgs[i];
    if (cur.kind === "sync-message") {
      openSyncStack.push(i);
      continue;
    }
    if (cur.kind === "return-message") {
      for (let s = openSyncStack.length - 1; s >= 0; s -= 1) {
        const openMsg = msgs[openSyncStack[s]];
        if (openMsg.srcId === cur.tgtId && openMsg.tgtId === cur.srcId) {
          openMsg.matchedReturnY = cur.y;
          openSyncStack.length = s;
          break;
        }
      }
    }
  }

  // 2. 自底向上推导每条调用的预期退出边界 endY（显式返回优先，否则由子调用包络或发起方后续新调用截断）
  const endYList = new Array<number>(msgs.length).fill(0);
  for (let i = msgs.length - 1; i >= 0; i -= 1) {
    const cur = msgs[i];
    if (cur.kind === "return-message") {
      endYList[i] = cur.y;
      continue;
    }
    if (cur.kind === "async-message" || cur.isDestroy) {
      endYList[i] = cur.y;
      continue;
    }
    if (cur.matchedReturnY != null) {
      endYList[i] = cur.matchedReturnY;
      continue;
    }

    let maxChildEnd = cur.y;
    for (let j = i + 1; j < msgs.length; j += 1) {
      const next = msgs[j];
      if (next.kind === "return-message") {
        // 若当前调用的被调用方已向下层更外层返回，或发起方自身返回，停止向后扩展
        if (next.srcId === cur.srcId) {
          break;
        }
        continue;
      }
      // 若原发起方（非自调用）发出了新的后续调用，说明当前子调用包络在此前已结束
      if (!cur.isSelf && next.srcId === cur.srcId) {
        break;
      }
      if (next.srcId === cur.tgtId) {
        maxChildEnd = Math.max(maxChildEnd, endYList[j]);
      }
    }
    endYList[i] = maxChildEnd;
  }

  // 3. 顺序遍历消息并维护调用帧栈分配层级序号
  const frames: Array<{
    callerId: string;
    calleeId: string;
    prefix: string;
    childCount: number;
    endY: number;
  }> = [];
  let rootCounter = 0;

  for (let i = 0; i < msgs.length; i += 1) {
    const msg = msgs[i];
    const endY = endYList[i];

    // 返回消息不参与编号与计数，仅触发匹配的调用帧（及其未闭合内层子帧）退出
    if (msg.kind === "return-message") {
      for (let s = frames.length - 1; s >= 0; s -= 1) {
        if (frames[s].callerId === msg.tgtId && frames[s].calleeId === msg.srcId) {
          frames.length = s;
          break;
        }
      }
      continue;
    }

    // 弹出已超过预期退出边界的过期帧
    while (frames.length > 0 && msg.y > frames[frames.length - 1].endY) {
      frames.pop();
    }

    // 从栈顶向下定位当前正在执行子调用的激活父帧（calleeId === msg.srcId），
    // 若外层调用者已绕过浅层未显式返回的子帧直接发起新调用，则将浅层过期帧一并弹出。
    let parentIdx = -1;
    let bypassedCallerIdx = -1;
    for (let s = frames.length - 1; s >= 0; s -= 1) {
      if (frames[s].calleeId === msg.srcId) {
        parentIdx = s;
        break;
      }
      if (frames[s].callerId === msg.srcId && bypassedCallerIdx < 0) {
        bypassedCallerIdx = s;
      }
    }

    let num: string;
    if (parentIdx >= 0) {
      frames.length = parentIdx + 1;
      const parentFrame = frames[parentIdx];
      parentFrame.childCount += 1;
      num = `${parentFrame.prefix}.${parentFrame.childCount}`;
    } else {
      if (bypassedCallerIdx >= 0) {
        frames.length = bypassedCallerIdx;
      }
      rootCounter += 1;
      num = String(rootCounter);
    }

    result[msg.edgeId] = num;

    // 非异步/非销毁的同步调用（含 «create»）压入调用帧栈以承接后续嵌套子调用
    if (msg.kind === "sync-message" && !msg.isDestroy) {
      frames.push({
        callerId: msg.srcId,
        calleeId: msg.tgtId,
        prefix: num,
        childCount: 0,
        endY,
      });
    }
  }

  return result;
}

export interface DiagramBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface LiveNodeBoundsInput {
  id: string;
  hidden?: boolean;
  position: Point2D;
  width?: number;
  height?: number;
  measured?: {
    width?: number;
    height?: number;
  };
}

/**
 * 计算当前画布所有可见节点矩形与非时序边 `waypoints` 控制点的联合包围盒。
 * - 若不存在任何可见节点（且无有效几何），返回 `null`；
 * - 若无任何 waypoints（或当前为时序图 `sequence`），结果等价于纯可见节点的最小外接矩形。
 */
export function computeDiagramContentBounds(
  diagram: Pick<DiagramDocument, "kind" | "nodes" | "edges">,
  liveNodes?: ReadonlyArray<LiveNodeBoundsInput>
): DiagramBounds | null {
  const liveById = new Map<string, LiveNodeBoundsInput>();
  if (liveNodes) {
    for (const ln of liveNodes) {
      liveById.set(ln.id, ln);
    }
  }

  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  const visibleNodeIds = new Set<string>();

  for (const np of diagram.nodes) {
    const live = liveById.get(np.id);
    if (live?.hidden) continue;

    const x =
      live && Number.isFinite(live.position.x) ? live.position.x : np.x;
    const y =
      live && Number.isFinite(live.position.y) ? live.position.y : np.y;
    const rawW = live?.measured?.width ?? live?.width ?? np.w;
    const rawH = live?.measured?.height ?? live?.height ?? np.h;
    if (
      !Number.isFinite(x) ||
      !Number.isFinite(y) ||
      !Number.isFinite(rawW) ||
      !Number.isFinite(rawH)
    ) {
      continue;
    }

    const w = Math.max(1, rawW);
    const h = Math.max(1, rawH);
    visibleNodeIds.add(np.id);
    if (x < minX) minX = x;
    if (y < minY) minY = y;
    if (x + w > maxX) maxX = x + w;
    if (y + h > maxY) maxY = y + h;
  }

  if (visibleNodeIds.size === 0) {
    return null;
  }

  // 非时序图中存在向外绕行的走廊折线控制点，必须纳入联合包围盒避免自适应视口裁切外侧折线
  if (diagram.kind !== "sequence") {
    for (const edge of diagram.edges) {
      if (
        !visibleNodeIds.has(edge.source_node_id) ||
        !visibleNodeIds.has(edge.target_node_id)
      ) {
        continue;
      }
      if (!edge.waypoints || edge.waypoints.length === 0) continue;
      for (const pt of edge.waypoints) {
        if (!Number.isFinite(pt.x) || !Number.isFinite(pt.y)) continue;
        if (pt.x < minX) minX = pt.x;
        if (pt.y < minY) minY = pt.y;
        if (pt.x > maxX) maxX = pt.x;
        if (pt.y > maxY) maxY = pt.y;
      }
    }
  }

  if (
    !Number.isFinite(minX) ||
    !Number.isFinite(minY) ||
    !Number.isFinite(maxX) ||
    !Number.isFinite(maxY)
  ) {
    return null;
  }

  return {
    x: minX,
    y: minY,
    width: Math.max(1, maxX - minX),
    height: Math.max(1, maxY - minY),
  };
}

export interface MatrixLinkedElementRef {
  elementId: string;
  name: string;
  logicalName?: string | null;
  kind: SemanticKind;
  diagramIds: string[];
  role: "flow" | "model" | "other" | "test_case";
}

export interface MatrixRowLinks {
  designElements: MatrixLinkedElementRef[];
  testCases: MatrixLinkedElementRef[];
}

/**
 * 为双向追溯矩阵汇总每条需求关联的「设计元素」与「测试用例」列表（含所属图表索引）。
 */
export function buildMatrixRowLinksMap(
  project: ProjectDocument,
  traceability: TraceabilityReport
): Record<string, MatrixRowLinks> {
  const diagramIndex = buildElementDiagramIndex(project);
  const result: Record<string, MatrixRowLinks> = {};

  // 先建立 verify 关系索引：被验证需求元素 ID -> 发起验证的测试用例元素集合
  const reqElementToTestCaseIds = new Map<string, Set<string>>();
  for (const rel of Object.values(project.relations)) {
    if (rel.kind !== "verify") continue;
    const src = project.elements[rel.source_id];
    const tgt = project.elements[rel.target_id];
    if (src?.kind === "test_case" && tgt) {
      const set = reqElementToTestCaseIds.get(tgt.id) ?? new Set<string>();
      set.add(src.id);
      reqElementToTestCaseIds.set(tgt.id, set);
    } else if (tgt?.kind === "test_case" && src) {
      const set = reqElementToTestCaseIds.get(src.id) ?? new Set<string>();
      set.add(tgt.id);
      reqElementToTestCaseIds.set(src.id, set);
    }
  }

  const allElements = Object.values(project.elements);

  const buildRef = (
    elementId: string,
    fallbackName: string,
    fallbackKind: SemanticKind,
    fallbackDiagramIds: string[],
    role: MatrixLinkedElementRef["role"]
  ): MatrixLinkedElementRef => {
    const el = project.elements[elementId];
    return {
      elementId,
      name: el?.name ?? fallbackName,
      logicalName: el?.logical_name ?? null,
      kind: el?.kind ?? fallbackKind,
      diagramIds: diagramIndex[elementId] ?? fallbackDiagramIds,
      role,
    };
  };

  for (const row of traceability.rows) {
    const designMap = new Map<string, MatrixLinkedElementRef>();
    const testCaseMap = new Map<string, MatrixLinkedElementRef>();

    for (const ref of row.flow_elements) {
      if (ref.kind === "test_case") {
        testCaseMap.set(
          ref.element_id,
          buildRef(ref.element_id, ref.name, ref.kind, ref.diagram_ids, "test_case")
        );
      } else {
        designMap.set(
          ref.element_id,
          buildRef(ref.element_id, ref.name, ref.kind, ref.diagram_ids, "flow")
        );
      }
    }

    for (const ref of row.model_db_elements) {
      if (ref.kind === "test_case") {
        testCaseMap.set(
          ref.element_id,
          buildRef(ref.element_id, ref.name, ref.kind, ref.diagram_ids, "test_case")
        );
      } else if (!designMap.has(ref.element_id)) {
        designMap.set(
          ref.element_id,
          buildRef(ref.element_id, ref.name, ref.kind, ref.diagram_ids, "model")
        );
      }
    }

    // 补充直接绑定了 requirement_id 的其余设计元素与测试用例
    const boundReqNodeElementIds: string[] = [];
    for (const el of allElements) {
      if (!el.requirement_ids.includes(row.requirement_id)) continue;
      if (el.kind === "test_case") {
        if (!testCaseMap.has(el.id)) {
          testCaseMap.set(
            el.id,
            buildRef(el.id, el.name, el.kind, [], "test_case")
          );
        }
      } else if (el.kind === "requirement") {
        boundReqNodeElementIds.push(el.id);
      } else if (!designMap.has(el.id)) {
        designMap.set(el.id, buildRef(el.id, el.name, el.kind, [], "other"));
      }
    }

    // 通过 verify 关系查找关联至此需求元素的 test_case
    for (const reqElId of boundReqNodeElementIds) {
      const tcIds = reqElementToTestCaseIds.get(reqElId);
      if (!tcIds) continue;
      for (const tcId of tcIds) {
        const tc = project.elements[tcId];
        if (tc && !testCaseMap.has(tc.id)) {
          testCaseMap.set(
            tc.id,
            buildRef(tc.id, tc.name, tc.kind, [], "test_case")
          );
        }
      }
    }

    // 通过 AC verified_by_element_ids 补充验证类元素 / 测试用例
    const reqSpec = project.requirements[row.requirement_id];
    if (reqSpec) {
      for (const ac of reqSpec.acceptance_criteria) {
        for (const elId of ac.verified_by_element_ids) {
          const el = project.elements[elId];
          if (!el) continue;
          if (el.kind === "test_case") {
            if (!testCaseMap.has(el.id)) {
              testCaseMap.set(
                el.id,
                buildRef(el.id, el.name, el.kind, [], "test_case")
              );
            }
          } else if (el.kind !== "requirement" && !designMap.has(el.id)) {
            designMap.set(
              el.id,
              buildRef(el.id, el.name, el.kind, [], "other")
            );
          }
        }
      }
    }

    result[row.requirement_id] = {
      designElements: Array.from(designMap.values()),
      testCases: Array.from(testCaseMap.values()),
    };
  }

  return result;
}
