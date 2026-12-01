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
  NamingMode,
  NodePresentation,
  NodeViewOptions,
  ParsedMember,
  Point2D,
  ProjectDocument,
  RelationKind,
  RequirementSpec,
  SemanticElement,
  SemanticRelation,
  SessionSnapshot,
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
 * - 若同节点对或同走廊存在多条边（`slotCount > 1`），沿该线段在 `[0.35, 0.5, 0.65]` 区间错开落点。
 */
export function buildRoundedPolylinePath(
  rawPts: ReadonlyArray<Point2D>,
  radius = 6,
  options?: {
    slotIndex?: number;
    slotCount?: number;
    edgeId?: string;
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
  if (slotCount > 1) {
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
  const labelX = segA.x + (segB.x - segA.x) * labelT;
  const labelY = segA.y + (segB.y - segA.y) * labelT;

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
