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
  NodePresentation,
  NodeViewOptions,
  ParsedMember,
  ProjectDocument,
  RequirementSpec,
  SemanticElement,
  SemanticKind,
  SessionSnapshot,
  WorkbenchSelection,
  OoadMemberKind,
  RelationKind,
} from "../types/model";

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
    selection.type === "element";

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
      level: cursor.level,
      ownerElementId: cursor.owner_element_id ?? null,
    });
    cursor = cursor.parent_diagram_id
      ? diagrams[cursor.parent_diagram_id]
      : undefined;
  }

  return chain;
}

export interface DiagramKindMeta {
  label: string;
  short: string;
}

const DIAGRAM_KIND_META_MAP: Record<DiagramKind, DiagramKindMeta> = {
  class: { label: "UML 类图", short: "Class" },
  "use-case": { label: "UML 用例图", short: "Use Case" },
  sequence: { label: "UML 时序图", short: "Sequence" },
  communication: { label: "UML 通信图", short: "Comm" },
  activity: { label: "UML 活动图", short: "Activity" },
  "state-machine": { label: "UML 状态机图", short: "State" },
  component: { label: "UML 组件图", short: "Component" },
  deployment: { label: "UML 部署图", short: "Deploy" },
  "composite-structure": { label: "组合结构图", short: "Composite" },
  requirement: { label: "SysML 需求图", short: "Req" },
  "mind-map": { label: "工程思维导图", short: "MindMap" },
  "data-flow": { label: "DFD 数据流图", short: "DFD" },
  "entity-relationship": { label: "ER 实体关系图", short: "ER" },
  timing: { label: "UML 时序时间图", short: "Timing" },
  matrix: { label: "关系矩阵视图", short: "Matrix" },
};

export function getDiagramKindMeta(kind: DiagramKind): DiagramKindMeta {
  return DIAGRAM_KIND_META_MAP[kind] ?? { label: kind, short: kind };
}

export type ToolboxIconName =
  | "class"
  | "interface"
  | "service"
  | "enum"
  | "actor"
  | "usecase"
  | "boundary"
  | "lifeline"
  | "fragment"
  | "table"
  | "process"
  | "entity"
  | "store"
  | "state"
  | "init"
  | "final"
  | "edge"
  | "dashedEdge"
  | "genEdge"
  | "compEdge"
  | "note";

export interface ToolboxItem {
  id: string;
  label: string;
  short: string;
  icon: ToolboxIconName;
  action: "place" | "edge";
  nodeType?: string;
  semanticKind?: SemanticKind;
  stereotype?: string;
  defaultName?: string;
  defaultW?: number;
  defaultH?: number;
  edgeKind?: RelationKind;
  defaultEdgeLabel?: string;
}

export interface ToolboxGroups {
  common: ToolboxItem[];
  advanced: ToolboxItem[];
}

const TOOLBOX_MAP: Partial<Record<DiagramKind, ToolboxGroups>> = {
  "data-flow": {
    common: [
      {
        id: "dfd_proc",
        label: "加工 (Process)",
        short: "加工 (P)",
        icon: "process",
        action: "place",
        nodeType: "process",
        semanticKind: "process",
        defaultName: "新加工处理",
        defaultW: 168,
        defaultH: 82,
      },
      {
        id: "dfd_ent",
        label: "外部实体",
        short: "外部实体",
        icon: "entity",
        action: "place",
        nodeType: "external-entity",
        semanticKind: "external_entity",
        defaultName: "外部系统",
        defaultW: 136,
        defaultH: 60,
      },
      {
        id: "dfd_store",
        label: "数据存储 (Store)",
        short: "数据存储",
        icon: "store",
        action: "place",
        nodeType: "data-store",
        semanticKind: "data_store",
        defaultName: "数据存储",
        defaultW: 176,
        defaultH: 52,
      },
      {
        id: "dfd_flow",
        label: "数据流 (Data Flow)",
        short: "数据流",
        icon: "edge",
        action: "edge",
        edgeKind: "data-flow",
        defaultEdgeLabel: "数据流",
      },
    ],
    advanced: [
      {
        id: "dfd_note",
        label: "DFD 说明框",
        short: "说明框",
        icon: "note",
        action: "place",
        nodeType: "note",
        semanticKind: "note",
        stereotype: "«note»",
        defaultName: "说明备注",
        defaultW: 180,
        defaultH: 90,
      },
    ],
  },
  class: {
    common: [
      {
        id: "cls",
        label: "类 (Class)",
        short: "类 Class",
        icon: "class",
        action: "place",
        nodeType: "class",
        semanticKind: "class",
        stereotype: "«entity»",
        defaultName: "DomainEntity",
        defaultW: 210,
        defaultH: 130,
      },
      {
        id: "iface",
        label: "接口 (Interface)",
        short: "接口",
        icon: "interface",
        action: "place",
        nodeType: "interface",
        semanticKind: "interface",
        stereotype: "«interface»",
        defaultName: "IDomainPort",
        defaultW: 210,
        defaultH: 112,
      },
      {
        id: "gen",
        label: "泛化 / 继承",
        short: "继承/泛化",
        icon: "genEdge",
        action: "edge",
        edgeKind: "generalization",
      },
      {
        id: "real",
        label: "接口实现",
        short: "接口实现",
        icon: "dashedEdge",
        action: "edge",
        edgeKind: "realization",
        defaultEdgeLabel: "实现",
      },
      {
        id: "comp",
        label: "组合 (Composition)",
        short: "组合",
        icon: "compEdge",
        action: "edge",
        edgeKind: "composition",
        defaultEdgeLabel: "contains",
      },
      {
        id: "assoc",
        label: "关联 (Association)",
        short: "关联",
        icon: "edge",
        action: "edge",
        edgeKind: "association",
      },
      {
        id: "dep",
        label: "依赖 (Dependency)",
        short: "依赖",
        icon: "dashedEdge",
        action: "edge",
        edgeKind: "dependency",
        defaultEdgeLabel: "«use»",
      },
    ],
    advanced: [
      {
        id: "svc",
        label: "领域服务 (Service)",
        short: "领域服务",
        icon: "service",
        action: "place",
        nodeType: "service",
        semanticKind: "service",
        stereotype: "«service»",
        defaultName: "DomainService",
        defaultW: 216,
        defaultH: 116,
      },
      {
        id: "enum",
        label: "枚举 (Enum)",
        short: "枚举",
        icon: "enum",
        action: "place",
        nodeType: "enum",
        semanticKind: "enum",
        stereotype: "«enumeration»",
        defaultName: "DomainStatus",
        defaultW: 180,
        defaultH: 110,
      },
      {
        id: "agg",
        label: "聚合 (Aggregation)",
        short: "聚合",
        icon: "compEdge",
        action: "edge",
        edgeKind: "aggregation",
      },
      {
        id: "note",
        label: "注释框 (Note)",
        short: "注释框",
        icon: "note",
        action: "place",
        nodeType: "note",
        semanticKind: "note",
        stereotype: "«note»",
        defaultName: "设计说明",
        defaultW: 180,
        defaultH: 90,
      },
    ],
  },
  "state-machine": {
    common: [
      {
        id: "st_init",
        label: "初始状态 (●)",
        short: "初始 (●)",
        icon: "init",
        action: "place",
        nodeType: "initial-state",
        semanticKind: "initial_state",
        defaultName: "初始",
        defaultW: 26,
        defaultH: 26,
      },
      {
        id: "st_state",
        label: "状态 (State)",
        short: "状态",
        icon: "state",
        action: "place",
        nodeType: "state",
        semanticKind: "state",
        stereotype: "«state»",
        defaultName: "NewState",
        defaultW: 186,
        defaultH: 94,
      },
      {
        id: "st_final",
        label: "终止状态 (◉)",
        short: "终止 (◉)",
        icon: "final",
        action: "place",
        nodeType: "final-state",
        semanticKind: "final_state",
        defaultName: "终态",
        defaultW: 30,
        defaultH: 30,
      },
      {
        id: "st_trans",
        label: "状态转换",
        short: "状态转换",
        icon: "edge",
        action: "edge",
        edgeKind: "transition",
        defaultEdgeLabel: "event()",
      },
    ],
    advanced: [
      {
        id: "st_note",
        label: "守卫说明",
        short: "守卫说明",
        icon: "note",
        action: "place",
        nodeType: "note",
        semanticKind: "note",
        stereotype: "«note»",
        defaultName: "状态守卫说明",
        defaultW: 180,
        defaultH: 90,
      },
    ],
  },
  "use-case": {
    common: [
      {
        id: "actor",
        label: "参与者 (Actor)",
        short: "参与者",
        icon: "actor",
        action: "place",
        nodeType: "actor",
        semanticKind: "actor",
        stereotype: "«actor»",
        defaultName: "业务参与者",
        defaultW: 88,
        defaultH: 100,
      },
      {
        id: "uc",
        label: "用例 (Use Case)",
        short: "用例",
        icon: "usecase",
        action: "place",
        nodeType: "use-case",
        semanticKind: "use_case",
        stereotype: "«usecase»",
        defaultName: "新业务用例",
        defaultW: 170,
        defaultH: 72,
      },
      {
        id: "boundary",
        label: "系统边界",
        short: "系统边界",
        icon: "boundary",
        action: "place",
        nodeType: "system-boundary",
        semanticKind: "system_boundary",
        defaultName: "子系统边界",
        defaultW: 360,
        defaultH: 240,
      },
      {
        id: "uc_assoc",
        label: "关联线",
        short: "关联线",
        icon: "edge",
        action: "edge",
        edgeKind: "association",
      },
      {
        id: "include",
        label: "包含 «include»",
        short: "«include»",
        icon: "dashedEdge",
        action: "edge",
        edgeKind: "include",
        defaultEdgeLabel: "«include»",
      },
    ],
    advanced: [
      {
        id: "extend",
        label: "扩展 «extend»",
        short: "«extend»",
        icon: "dashedEdge",
        action: "edge",
        edgeKind: "extend",
        defaultEdgeLabel: "«extend»",
      },
      {
        id: "uc_note",
        label: "注释框",
        short: "注释框",
        icon: "note",
        action: "place",
        nodeType: "note",
        semanticKind: "note",
        stereotype: "«note»",
        defaultName: "用例补充说明",
        defaultW: 180,
        defaultH: 90,
      },
    ],
  },
  sequence: {
    common: [
      {
        id: "lifeline",
        label: "生命线 (Lifeline)",
        short: "生命线",
        icon: "lifeline",
        action: "place",
        nodeType: "lifeline",
        semanticKind: "lifeline",
        defaultName: "Participant",
        defaultW: 146,
        defaultH: 360,
      },
      {
        id: "sync",
        label: "同步消息",
        short: "同步消息",
        icon: "edge",
        action: "edge",
        edgeKind: "sync-message",
        defaultEdgeLabel: "call()",
      },
      {
        id: "ret",
        label: "返回消息",
        short: "返回消息",
        icon: "dashedEdge",
        action: "edge",
        edgeKind: "return-message",
        defaultEdgeLabel: "result",
      },
      {
        id: "frag",
        label: "组合片段 (alt/opt)",
        short: "组合片段",
        icon: "fragment",
        action: "place",
        nodeType: "combined-fragment",
        semanticKind: "combined_fragment",
        defaultName: "alt",
        defaultW: 420,
        defaultH: 160,
      },
    ],
    advanced: [
      {
        id: "async",
        label: "异步消息",
        short: "异步消息",
        icon: "edge",
        action: "edge",
        edgeKind: "async-message",
        defaultEdgeLabel: "emitEvent()",
      },
      {
        id: "seq_note",
        label: "时序注释",
        short: "时序注释",
        icon: "note",
        action: "place",
        nodeType: "note",
        semanticKind: "note",
        stereotype: "«note»",
        defaultName: "交互约束说明",
        defaultW: 180,
        defaultH: 90,
      },
    ],
  },
  "entity-relationship": {
    common: [
      {
        id: "table",
        label: "数据表 (Table)",
        short: "数据表",
        icon: "table",
        action: "place",
        nodeType: "table",
        semanticKind: "table",
        stereotype: "«table»",
        defaultName: "t_new_table",
        defaultW: 250,
        defaultH: 145,
      },
      {
        id: "er1n",
        label: "1 : 1..* 识别关系",
        short: "1:1..* 识别",
        icon: "edge",
        action: "edge",
        edgeKind: "er-identifying",
        defaultEdgeLabel: "contains",
      },
      {
        id: "er0n",
        label: "1 : 0..* 非识别",
        short: "1:0..* 非识别",
        icon: "dashedEdge",
        action: "edge",
        edgeKind: "er-non-identifying",
        defaultEdgeLabel: "ref",
      },
    ],
    advanced: [
      {
        id: "er_note",
        label: "表注释",
        short: "表注释",
        icon: "note",
        action: "place",
        nodeType: "note",
        semanticKind: "note",
        stereotype: "«note»",
        defaultName: "索引/分库说明",
        defaultW: 180,
        defaultH: 90,
      },
    ],
  },
};

/**
 * 根据 `DiagramKind` 返回动态图元工具箱分类分组（常用展开 / 高级折叠）。
 */
export function getToolboxGroups(kind: DiagramKind): ToolboxGroups {
  if (TOOLBOX_MAP[kind]) {
    return TOOLBOX_MAP[kind]!;
  }
  if (kind === "activity") {
    return {
      common: [
        {
          id: "act_init",
          label: "开始节点",
          short: "开始",
          icon: "init",
          action: "place",
          nodeType: "initial-node",
          semanticKind: "initial_node",
          defaultName: "开始",
          defaultW: 26,
          defaultH: 26,
        },
        {
          id: "act_action",
          label: "动作 (Action)",
          short: "动作",
          icon: "state",
          action: "place",
          nodeType: "action",
          semanticKind: "action",
          defaultName: "执行动作",
          defaultW: 168,
          defaultH: 72,
        },
        {
          id: "act_dec",
          label: "分支判断",
          short: "判断",
          icon: "service",
          action: "place",
          nodeType: "decision",
          semanticKind: "decision",
          defaultName: "条件判断",
          defaultW: 110,
          defaultH: 60,
        },
        {
          id: "act_flow",
          label: "控制流",
          short: "控制流",
          icon: "edge",
          action: "edge",
          edgeKind: "control-flow",
        },
      ],
      advanced: [
        {
          id: "act_final",
          label: "结束节点",
          short: "结束",
          icon: "final",
          action: "place",
          nodeType: "final-node",
          semanticKind: "final_node",
          defaultName: "结束",
          defaultW: 30,
          defaultH: 30,
        },
      ],
    };
  }
  return TOOLBOX_MAP["class"]!;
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
      fuzzyMatchScore(query, `${diag.level} ${meta.label}`)
    );
    if (s > 0) {
      results.push({
        id: `diag:${diag.id}`,
        category: "diagram",
        categoryLabel: "图表",
        title: diag.name,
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
    const s = fuzzyMatchScore(query, pkg.name);
    if (s > 0) {
      results.push({
        id: `pkg:${pkg.id}`,
        category: "package",
        categoryLabel: "命名空间",
        title: pkg.name,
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

/** QuickEdit 重命名提交指令（语义元素跨图同步，纯图形注记更新 custom_title） */
export function buildQuickEditRenameOps(
  element: SemanticElement | null,
  node: NodePresentation,
  diagramId: string,
  newName: string
): BatchOp[] {
  const trimmed = newName.trim();
  if (!trimmed) return [];
  if (element) {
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
    if (element.kind === "table") {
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
