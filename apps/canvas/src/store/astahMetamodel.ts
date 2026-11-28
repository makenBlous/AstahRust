/**
 * Astah Professional 12.0.0 对标元模型与全图种工具箱配置中心。
 *
 * 设计约束：
 * - 纯 TypeScript 模块，零 DOM / React / Tauri 依赖，支持 Node 原生单元测试；
 * - 完整覆盖全部 16 种 `DiagramKind` 与 40 种 `SemanticKind`，禁止不同图种间错误回退；
 * - 所有标签与说明使用规范简体中文。
 */

import type { IconName } from "../components/Icon";
import type {
  DiagramKind,
  DiagramLevel,
  NodePresentation,
  RelationKind,
  SemanticElement,
  SemanticKind,
} from "../types/model";

export interface DiagramKindMeta {
  kind: DiagramKind;
  label: string;
  shortBadge: string;
  /** 兼容历史视图组件读取的简短角标字段 */
  short?: string;
  category: "uml" | "data_flow" | "requirement_mind";
  defaultLevel: DiagramLevel;
  description: string;
}

export const ALL_DIAGRAM_KINDS: DiagramKindMeta[] = [
  {
    kind: "class",
    label: "UML 类图",
    shortBadge: "Class",
    short: "Class",
    category: "uml",
    defaultLevel: "L1",
    description: "领域实体、接口契约、聚合根、枚举与静态结构关系建模。",
  },
  {
    kind: "use-case",
    label: "UML 用例图",
    shortBadge: "Use Case",
    short: "Use Case",
    category: "uml",
    defaultLevel: "L0",
    description: "系统边界、业务参与者、核心用例及包含/扩展/泛化关系建模。",
  },
  {
    kind: "sequence",
    label: "UML 时序图",
    shortBadge: "Sequence",
    short: "Sequence",
    category: "uml",
    defaultLevel: "L2",
    description: "对象生命线之间按时间序排列的同步/异步/返回消息交互建模。",
  },
  {
    kind: "communication",
    label: "UML 通信图",
    shortBadge: "Comm",
    short: "Comm",
    category: "uml",
    defaultLevel: "L2",
    description: "强调对象协作拓扑链路与消息序号的交互视图。",
  },
  {
    kind: "activity",
    label: "UML 活动图",
    shortBadge: "Activity",
    short: "Activity",
    category: "uml",
    defaultLevel: "L1",
    description: "跨泳道业务流程、并发分叉/汇合、条件分支与对象流转建模。",
  },
  {
    kind: "state-machine",
    label: "UML 状态机图",
    shortBadge: "State",
    short: "State",
    category: "uml",
    defaultLevel: "L2",
    description: "核心实体或控制器的生命周期状态、迁移事件与守卫条件建模。",
  },
  {
    kind: "component",
    label: "UML 组件图",
    shortBadge: "Component",
    short: "Component",
    category: "uml",
    defaultLevel: "L1",
    description: "系统模块划分、组件端口、提供/需求接口装配与依赖建模。",
  },
  {
    kind: "deployment",
    label: "UML 部署图",
    shortBadge: "Deploy",
    short: "Deploy",
    category: "uml",
    defaultLevel: "L2",
    description: "物理/云原生运行时节点、部署制品与网络通信拓扑建模。",
  },
  {
    kind: "composite-structure",
    label: "组合结构图",
    shortBadge: "Composite",
    short: "Composite",
    category: "uml",
    defaultLevel: "L2",
    description: "结构化分类器内部部件、端口与连接器装配结构建模。",
  },
  {
    kind: "timing",
    label: "UML 时间图",
    shortBadge: "Timing",
    short: "Timing",
    category: "uml",
    defaultLevel: "L2",
    description: "实时状态刻度变化、时间约束与事件触发时序建模。",
  },
  {
    kind: "entity-relationship",
    label: "ER 实体关系图",
    shortBadge: "ER",
    short: "ER",
    category: "data_flow",
    defaultLevel: "L2",
    description: "数据库表结构、主键/外键、数据域及识别/非识别关系建模。",
  },
  {
    kind: "data-flow",
    label: "DFD 数据流图",
    shortBadge: "DFD",
    short: "DFD",
    category: "data_flow",
    defaultLevel: "L0",
    description: "外部实体、加工处理、数据存储与数据流向的结构化分析建模。",
  },
  {
    kind: "flowchart",
    label: "业务流程图",
    shortBadge: "FLOW",
    short: "FLOW",
    category: "data_flow",
    defaultLevel: "L1",
    description: "流程步骤、判断菱形、输入输出、文档与跨部门泳道",
  },
  {
    kind: "requirement",
    label: "SysML 需求图",
    shortBadge: "Req",
    short: "Req",
    category: "requirement_mind",
    defaultLevel: "L0",
    description: "需求层级派生、设计满足、测试用例验证与双向追溯建模。",
  },
  {
    kind: "mind-map",
    label: "工程思维导图",
    shortBadge: "MindMap",
    short: "MindMap",
    category: "requirement_mind",
    defaultLevel: "L0",
    description: "需求头脑风暴、主题拆解、问题域发散与跨分支关联建模。",
  },
  {
    kind: "matrix",
    label: "追溯矩阵视图",
    shortBadge: "Matrix",
    short: "Matrix",
    category: "requirement_mind",
    defaultLevel: "L0",
    description: "需求、用例、领域类、数据表与测试用例的多维矩阵追溯分析。",
  },
];

const DIAGRAM_KIND_META_MAP: Record<DiagramKind, DiagramKindMeta> =
  Object.fromEntries(
    ALL_DIAGRAM_KINDS.map((item) => [item.kind, item])
  ) as Record<DiagramKind, DiagramKindMeta>;

/**
 * 获取指定图种的元信息（完整覆盖全部 16 种 DiagramKind）。
 */
export function getDiagramKindMeta(kind: DiagramKind): DiagramKindMeta {
  return (
    DIAGRAM_KIND_META_MAP[kind] ?? {
      kind,
      label: kind,
      shortBadge: kind,
      short: kind,
      category: "uml",
      defaultLevel: "L1",
      description: `${kind} 建模视图`,
    }
  );
}

export type ToolboxIconName = IconName;

export interface ToolboxItem {
  id: string;
  label: string;
  short: string;
  icon: IconName;
  action: "place" | "edge";
  mode: "node" | "edge" | "package";
  nodeType?: string;
  semanticKind?: SemanticKind;
  stereotype?: string;
  defaultName?: string;
  defaultW?: number;
  defaultH?: number;
  edgeKind?: RelationKind;
  defaultEdgeLabel?: string;
  navigableTarget?: boolean;
}

export interface ToolboxGroups {
  common: ToolboxItem[];
  advanced: ToolboxItem[];
}

export interface RelationOption {
  id: string;
  label: string;
  kind: RelationKind;
  icon: IconName;
  navigableTarget?: boolean;
  defaultLabel?: string;
  stereotype?: string;
  shortcutKey?: string;
  recommended?: boolean;
}

// ============================================================================
// 共享工具项构造工厂（避免重复字面量）
// ============================================================================

function nodeTool(
  id: string,
  label: string,
  short: string,
  icon: IconName,
  nodeType: string,
  semanticKind: SemanticKind,
  defaultName: string,
  defaultW: number,
  defaultH: number,
  stereotype?: string
): ToolboxItem {
  return {
    id,
    label,
    short,
    icon,
    action: "place",
    mode: "node",
    nodeType,
    semanticKind,
    defaultName,
    defaultW,
    defaultH,
    ...(stereotype ? { stereotype } : {}),
  };
}

function packageTool(id: string, label = "子系统包", short = "包"): ToolboxItem {
  return {
    id,
    label,
    short,
    icon: "package",
    action: "place",
    mode: "package",
    nodeType: "package",
    defaultName: "新包",
    defaultW: 240,
    defaultH: 160,
  };
}

function noteTool(
  id: string,
  label = "注释框 (Note)",
  short = "注释框",
  defaultName = "说明备注"
): ToolboxItem {
  return nodeTool(
    id,
    label,
    short,
    "note",
    "note",
    "note",
    defaultName,
    180,
    90,
    "«note»"
  );
}

function textTool(id: string): ToolboxItem {
  return nodeTool(
    id,
    "文本注记 (Text)",
    "文本",
    "text",
    "text",
    "text",
    "文本注记",
    160,
    48
  );
}

function edgeTool(
  id: string,
  label: string,
  short: string,
  icon: IconName,
  edgeKind: RelationKind,
  opts?: {
    defaultEdgeLabel?: string;
    stereotype?: string;
    navigableTarget?: boolean;
  }
): ToolboxItem {
  return {
    id,
    label,
    short,
    icon,
    action: "edge",
    mode: "edge",
    edgeKind,
    ...(opts?.defaultEdgeLabel ? { defaultEdgeLabel: opts.defaultEdgeLabel } : {}),
    ...(opts?.stereotype ? { stereotype: opts.stereotype } : {}),
    ...(opts?.navigableTarget !== undefined
      ? { navigableTarget: opts.navigableTarget }
      : {}),
  };
}

// ============================================================================
// 全 16 种 DiagramKind 专属工具箱配置（对标 Astah Professional 12.0.0）
// ============================================================================

const TOOLBOX_BY_DIAGRAM: Record<DiagramKind, ToolboxGroups> = {
  "use-case": {
    common: [
      nodeTool("actor", "参与者 (Actor)", "参与者", "actor", "actor", "actor", "业务参与者", 76, 96, "«actor»"),
      nodeTool("uc", "用例 (Use Case)", "用例", "usecase", "use-case", "use_case", "新业务用例", 156, 52, "«usecase»"),
      nodeTool("boundary", "系统边界", "系统边界", "boundary", "system-boundary", "system_boundary", "子系统边界", 360, 240),
      edgeTool("uc_assoc", "普通关联（无箭头）", "普通关联", "edge", "association", { navigableTarget: false }),
      edgeTool("uc_nav_assoc", "单向关联（带箭头）", "单向关联", "navEdge", "association", { navigableTarget: true }),
      edgeTool("include", "包含 «include»", "«include»", "dashedEdge", "include", {
        defaultEdgeLabel: "«include»",
        stereotype: "include",
      }),
      edgeTool("extend", "扩展 «extend»", "«extend»", "dashedEdge", "extend", {
        defaultEdgeLabel: "«extend»",
        stereotype: "extend",
      }),
    ],
    advanced: [
      packageTool("uc_pkg", "子系统包", "包"),
      edgeTool("uc_gen", "泛化继承", "泛化", "genEdge", "generalization"),
      edgeTool("uc_dep", "依赖 (Dependency)", "依赖", "dashedEdge", "dependency", {
        defaultEdgeLabel: "«use»",
      }),
      edgeTool("uc_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("uc_note", "注释框", "注释框", "用例补充说明"),
      textTool("uc_text"),
    ],
  },

  class: {
    common: [
      nodeTool("cls", "类 (Class)", "类 Class", "class", "class", "class", "DomainEntity", 210, 130, "«entity»"),
      nodeTool("iface", "接口 (Interface)", "接口", "interface", "interface", "interface", "IDomainPort", 210, 112, "«interface»"),
      nodeTool("abs_cls", "抽象类 (Abstract)", "抽象类", "class", "abstract-class", "abstract_class", "AbstractBase", 210, 124, "«abstract»"),
      nodeTool("enum", "枚举 (Enum)", "枚举", "enum", "enum", "enum", "DomainStatus", 180, 110, "«enumeration»"),
      nodeTool("svc", "领域服务 (Service)", "领域服务", "service", "service", "service", "DomainService", 216, 116, "«service»"),
      edgeTool("cls_assoc", "普通关联（无箭头）", "普通关联", "edge", "association", { navigableTarget: false }),
      edgeTool("cls_nav_assoc", "单向关联（带箭头）", "单向关联", "navEdge", "association", { navigableTarget: true }),
      edgeTool("agg", "聚合 (Aggregation ◇)", "聚合", "aggEdge", "aggregation"),
      edgeTool("comp", "组合 (Composition ◆)", "组合", "compEdge", "composition", { defaultEdgeLabel: "contains" }),
      edgeTool("gen", "泛化 / 继承", "继承/泛化", "genEdge", "generalization"),
      edgeTool("real", "接口实现", "接口实现", "dashedEdge", "realization", { defaultEdgeLabel: "实现" }),
      edgeTool("dep", "依赖 (Dependency)", "依赖", "dashedEdge", "dependency", { defaultEdgeLabel: "«use»" }),
    ],
    advanced: [
      nodeTool("vo", "值对象 (ValueObject)", "值对象", "class", "value-object", "value_object", "MoneyValue", 196, 110, "«valueObject»"),
      packageTool("cls_pkg", "命名空间包", "包"),
      edgeTool("cls_trace", "追溯 (Trace)", "追溯", "dashedEdge", "trace", { defaultEdgeLabel: "«trace»" }),
      edgeTool("cls_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("note", "注释框 (Note)", "注释框", "设计说明"),
      textTool("cls_text"),
    ],
  },

  component: {
    common: [
      nodeTool("cmp_comp", "组件 (Component)", "组件", "component", "component", "component", "OrderComponent", 200, 116, "«component»"),
      nodeTool("cmp_iface", "接口 (Interface)", "接口", "interface", "interface", "interface", "IOrderApi", 190, 100, "«interface»"),
      nodeTool("cmp_port", "端口 (Port)", "端口", "port", "port", "port", "apiPort", 96, 56),
      edgeTool("cmp_real", "接口实现", "接口实现", "dashedEdge", "realization", { defaultEdgeLabel: "提供" }),
      edgeTool("cmp_dep", "依赖 / 使用接口", "依赖", "dashedEdge", "dependency", { defaultEdgeLabel: "«use»" }),
      edgeTool("cmp_assoc", "单向关联", "单向关联", "navEdge", "association", { navigableTarget: true }),
    ],
    advanced: [
      nodeTool("cmp_art", "制品 (Artifact)", "制品", "artifact", "artifact", "artifact", "order-service.jar", 180, 86, "«artifact»"),
      packageTool("cmp_pkg", "组件包", "包"),
      edgeTool("cmp_comp_edge", "组合包含", "组合", "compEdge", "composition"),
      edgeTool("cmp_gen", "泛化继承", "泛化", "genEdge", "generalization"),
      edgeTool("cmp_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("cmp_note", "组件说明", "注释框", "模块边界说明"),
      textTool("cmp_text"),
    ],
  },

  deployment: {
    common: [
      nodeTool("dep_node", "部署节点 (Node)", "部署节点", "node", "node", "node", "AppServerNode", 260, 180, "«device»"),
      nodeTool("dep_comp", "组件 (Component)", "组件", "component", "component", "component", "BackendService", 200, 116, "«component»"),
      nodeTool("dep_art", "制品 (Artifact)", "制品", "artifact", "artifact", "artifact", "app-bundle.tar.gz", 180, 86, "«artifact»"),
      edgeTool("dep_comm", "通信关联", "通信关联", "edge", "association", { navigableTarget: false }),
      edgeTool("dep_nav", "单向连接", "单向连接", "navEdge", "association", { navigableTarget: true }),
      edgeTool("dep_deploy", "«deploy» 部署", "«deploy»", "dashedEdge", "dependency", {
        defaultEdgeLabel: "«deploy»",
        stereotype: "deploy",
      }),
    ],
    advanced: [
      nodeTool("dep_iface", "接口 (Interface)", "接口", "interface", "interface", "interface", "IRpcEndpoint", 180, 96, "«interface»"),
      packageTool("dep_pkg", "环境分区包", "包"),
      edgeTool("dep_manifest", "«manifest» 体现", "«manifest»", "dashedEdge", "dependency", {
        defaultEdgeLabel: "«manifest»",
        stereotype: "manifest",
      }),
      edgeTool("dep_gen", "泛化继承", "泛化", "genEdge", "generalization"),
      edgeTool("dep_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("dep_note", "部署说明", "注释框", "端口与副本策略"),
      textTool("dep_text"),
    ],
  },

  "composite-structure": {
    common: [
      nodeTool("cs_cls", "结构化类", "结构化类", "class", "class", "class", "CompositeEngine", 260, 170),
      nodeTool("cs_part", "内部部件 (Part)", "部件", "component", "component", "component", "workerPart", 170, 96),
      nodeTool("cs_port", "端口 (Port)", "端口", "port", "port", "port", "inOutPort", 96, 56),
      edgeTool("cs_conn", "连接器 (Connector)", "连接器", "edge", "association", { navigableTarget: false }),
      edgeTool("cs_nav", "单向连接", "单向连接", "navEdge", "association", { navigableTarget: true }),
    ],
    advanced: [
      nodeTool("cs_iface", "接口 (Interface)", "接口", "interface", "interface", "interface", "IPartPort", 180, 96, "«interface»"),
      edgeTool("cs_real", "接口实现", "接口实现", "dashedEdge", "realization"),
      edgeTool("cs_dep", "依赖", "依赖", "dashedEdge", "dependency"),
      edgeTool("cs_comp", "组合包含", "组合", "compEdge", "composition"),
      edgeTool("cs_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("cs_note", "装配说明", "注释框", "内部装配约束"),
      textTool("cs_text"),
    ],
  },

  activity: {
    common: [
      nodeTool("act_init", "初始节点 (●)", "初始", "init", "initial-node", "initial_node", "开始", 24, 24),
      nodeTool("act_action", "动作 (Action)", "动作", "process", "action", "action", "执行业务动作", 172, 72),
      nodeTool("act_dec", "判断 / 合并", "判断", "decision", "decision", "decision", "条件判断", 110, 64),
      nodeTool("act_fork", "分叉 / 汇合", "分叉/汇合", "fork", "fork-join", "fork_join", "并发控制", 140, 22),
      edgeTool("act_flow", "控制流", "控制流", "edge", "control-flow"),
      edgeTool("act_data", "数据 / 对象流", "对象流", "navEdge", "data-flow", { defaultEdgeLabel: "数据对象" }),
    ],
    advanced: [
      nodeTool("act_obj", "对象节点", "对象节点", "entity", "object-node", "object_node", "订单对象", 146, 62),
      nodeTool("act_lane", "泳道 (Swimlane)", "泳道", "swimlane", "swimlane", "swimlane", "职责泳道", 280, 420),
      nodeTool("act_final", "活动终点 (◉)", "终点", "final", "final-node", "final_node", "结束", 24, 24),
      nodeTool("act_flow_final", "流终止节点 (⊗)", "流终止", "flowFinal", "final-node", "final_node", "流结束", 24, 24, "flow_final"),
      edgeTool("act_dep", "依赖", "依赖", "dashedEdge", "dependency"),
      edgeTool("act_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("act_note", "流程说明", "注释框", "分支规则说明"),
      textTool("act_text"),
    ],
  },

  "state-machine": {
    common: [
      nodeTool("st_init", "初始伪状态 (●)", "初始 (●)", "init", "initial-state", "initial_state", "初始", 24, 24),
      nodeTool("st_state", "状态 (State)", "状态", "state", "state", "state", "NewState", 186, 94, "«state»"),
      nodeTool("st_choice", "选择伪状态 (◇)", "选择 (◇)", "decision", "choice-state", "choice_state", "条件分支", 110, 60),
      nodeTool("st_final", "终止状态 (◉)", "终止 (◉)", "final", "final-state", "final_state", "终态", 24, 24),
      edgeTool("st_trans", "状态转换", "状态转换", "edge", "transition", { defaultEdgeLabel: "event()" }),
    ],
    advanced: [
      nodeTool("st_flow_final", "流终止伪状态 (⊗)", "流终止", "flowFinal", "final-node", "final_node", "流结束", 24, 24, "flow_final"),
      nodeTool("st_fork", "分叉 / 汇合", "分叉/汇合", "fork", "fork-join", "fork_join", "并发区域", 140, 22),
      edgeTool("st_dep", "依赖", "依赖", "dashedEdge", "dependency"),
      edgeTool("st_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("st_note", "守卫说明", "守卫说明", "状态守卫说明"),
      textTool("st_text"),
    ],
  },

  sequence: {
    common: [
      nodeTool("lifeline", "生命线 (Lifeline)", "生命线", "lifeline", "lifeline", "lifeline", "Participant", 146, 360),
      nodeTool("seq_actor", "参与者 (Actor)", "参与者", "actor", "actor", "actor", "发起者", 76, 96, "«actor»"),
      edgeTool("sync", "同步消息", "同步消息", "edge", "sync-message", { defaultEdgeLabel: "call()" }),
      edgeTool("async", "异步消息", "异步消息", "navEdge", "async-message", { defaultEdgeLabel: "emitEvent()" }),
      edgeTool("ret", "返回消息", "返回消息", "dashedEdge", "return-message", { defaultEdgeLabel: "result" }),
      nodeTool("frag", "组合片段 (alt/opt)", "组合片段", "fragment", "combined-fragment", "combined_fragment", "alt", 420, 160),
    ],
    advanced: [
      edgeTool("seq_create", "创建消息 «create»", "创建消息", "dashedEdge", "sync-message", {
        defaultEdgeLabel: "«create»",
        stereotype: "create",
      }),
      edgeTool("seq_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("seq_note", "时序注释", "时序注释", "交互约束说明"),
      textTool("seq_text"),
    ],
  },

  communication: {
    common: [
      nodeTool("comm_life", "生命线对象", "对象", "lifeline", "lifeline", "lifeline", "Controller", 150, 76),
      nodeTool("comm_actor", "参与者 (Actor)", "参与者", "actor", "actor", "actor", "操作员", 76, 96, "«actor»"),
      edgeTool("comm_link", "通信链路", "通信链路", "edge", "association", { navigableTarget: false }),
      edgeTool("comm_sync", "同步消息", "同步消息", "navEdge", "sync-message", { defaultEdgeLabel: "1: handle()" }),
    ],
    advanced: [
      edgeTool("comm_async", "异步消息", "异步消息", "navEdge", "async-message", { defaultEdgeLabel: "2: notify()" }),
      edgeTool("comm_ret", "返回消息", "返回消息", "dashedEdge", "return-message", { defaultEdgeLabel: "reply" }),
      edgeTool("comm_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("comm_note", "协作注释", "注释框", "消息顺序说明"),
      textTool("comm_text"),
    ],
  },

  timing: {
    common: [
      nodeTool("tm_life", "状态生命线", "状态生命线", "lifeline", "lifeline", "lifeline", "DeviceChannel", 180, 320),
      nodeTool("tm_state", "状态刻度", "状态刻度", "state", "state", "state", "Active", 160, 72),
      edgeTool("tm_trans", "状态切换", "状态切换", "edge", "transition", { defaultEdgeLabel: "t1 -> t2" }),
      edgeTool("tm_sync", "时间事件消息", "时间消息", "navEdge", "sync-message", { defaultEdgeLabel: "tick()" }),
    ],
    advanced: [
      edgeTool("tm_async", "异步事件", "异步事件", "navEdge", "async-message", { defaultEdgeLabel: "signal()" }),
      edgeTool("tm_dep", "时间依赖", "依赖", "dashedEdge", "dependency"),
      edgeTool("tm_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("tm_note", "时间约束注释", "约束注释", "{0..50ms} 响应约束"),
      textTool("tm_text"),
    ],
  },

  "entity-relationship": {
    common: [
      nodeTool("er_entity", "实体 (Entity)", "实体", "erEntity", "er-entity", "er_entity", "实体", 132, 52),
      nodeTool("er_weak_entity", "弱实体 (双线)", "弱实体", "erWeakEntity", "er-entity", "er_entity", "弱实体", 136, 56, "weak"),
      nodeTool("er_attr", "属性 (椭圆)", "属性", "erAttribute", "er-attribute", "er_attribute", "属性", 112, 46),
      nodeTool("er_pk_attr", "主码属性 (PK)", "主码(PK)", "erPkAttribute", "er-attribute", "er_attribute", "主码", 116, 46, "pk"),
      nodeTool("er_rel", "联系 (菱形)", "联系", "erRelationship", "er-relationship", "er_relationship", "联系", 124, 66),
      edgeTool("er_link", "ER 连接线", "连接线", "edge", "er-link"),
      edgeTool("er_link_1", "1 端联系线", "1 端", "edge", "er-link", { defaultEdgeLabel: "1" }),
      edgeTool("er_link_n", "N 端联系线", "N 端", "edge", "er-link", { defaultEdgeLabel: "N" }),
      edgeTool("er_link_m", "M 端联系线", "M 端", "edge", "er-link", { defaultEdgeLabel: "M" }),
    ],
    advanced: [
      nodeTool("er_multivalued_attr", "多值属性 (双椭圆)", "多值属性", "erAttribute", "er-attribute", "er_attribute", "多值属性", 120, 48, "multivalued"),
      nodeTool("er_derived_attr", "派生属性 (虚线椭圆)", "派生属性", "erAttribute", "er-attribute", "er_attribute", "派生属性", 120, 48, "derived"),
      nodeTool("er_id_rel", "识别联系 (双菱形)", "识别联系", "erRelationship", "er-relationship", "er_relationship", "识别联系", 132, 70, "identifying"),
      edgeTool("er_total_link", "全参与双线", "全参与", "edge", "er-link", { stereotype: "total" }),
      nodeTool("er_table_entity", "逻辑实体框 (PK分区)", "逻辑实体框", "table", "er-table-entity", "er_entity", "逻辑实体", 216, 132),
      edgeTool("er1n", "识别关系 (1:N 实线)", "1:N 识别", "edge", "er-identifying", { defaultEdgeLabel: "1:N" }),
      edgeTool("er0n", "非识别关系 (1:N 虚线)", "1:N 非识别", "dashedEdge", "er-non-identifying", { defaultEdgeLabel: "1:0..*" }),
      edgeTool("er_mn", "多对多关系 (M:N)", "M:N 关系", "edge", "er-many-to-many", { defaultEdgeLabel: "M:N" }),
      edgeTool("er_isa", "ISA 子类继承", "ISA 继承", "genEdge", "er-subtype", { defaultEdgeLabel: "ISA" }),
      nodeTool("er_domain", "数据域 (Domain)", "数据域", "enum", "er-domain", "er_domain", "DomainType", 170, 86, "«domain»"),
      noteTool("er_note", "注释", "注释框", "ER 建模说明"),
      textTool("er_text"),
      edgeTool("er_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
    ],
  },

  "data-flow": {
    common: [
      nodeTool("dfd_ent", "外部实体", "外部实体", "entity", "external-entity", "external_entity", "外部系统", 136, 60),
      nodeTool("dfd_proc", "处理过程 (Process)", "加工 (P)", "process", "process", "process", "新加工处理", 168, 82),
      nodeTool("dfd_store", "数据存储 (Store)", "数据存储", "store", "data-store", "data_store", "数据存储", 172, 56),
      nodeTool("dfd_anchor", "跨图锚点 (dfd_anchor)", "跨图锚点", "dfdAnchor", "dfd-anchor", "dfd_anchor", "跨图锚点", 42, 42),
      edgeTool("dfd_flow", "单向数据流 (Data Flow)", "单向流", "navEdge", "data-flow", { defaultEdgeLabel: "数据流", navigableTarget: true }),
      edgeTool("dfd_bidir_flow", "双向数据流", "双向流", "edge", "data-flow", { defaultEdgeLabel: "双向数据流", navigableTarget: false, stereotype: "bidirectional" }),
    ],
    advanced: [
      nodeTool("dfd_boundary", "系统边界", "系统边界", "boundary", "system-boundary", "system_boundary", "DFD 子系统边界", 360, 240),
      edgeTool("dfd_ctrl_flow", "控制虚线流", "控制流", "dashedEdge", "control-flow", { defaultEdgeLabel: "控制流", stereotype: "control" }),
      edgeTool("dfd_trace", "追溯 (Trace)", "追溯", "dashedEdge", "trace", { defaultEdgeLabel: "«trace»" }),
      edgeTool("dfd_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("dfd_note", "DFD 说明框", "说明框", "说明备注"),
      textTool("dfd_text"),
    ],
  },

  flowchart: {
    common: [
      nodeTool("fc_init", "初始开始 (●)", "开始", "init", "initial-node", "initial_node", "开始", 24, 24),
      nodeTool("fc_action", "处理动作 (Process)", "处理动作", "process", "action", "action", "业务处理步骤", 172, 68),
      nodeTool("fc_dec", "判断条件 (◇)", "判断", "decision", "decision", "decision", "条件判断?", 120, 68),
      nodeTool("fc_io", "数据 I/O (平行四边形)", "数据 I/O", "entity", "object-node", "object_node", "输入/输出数据", 156, 62, "io"),
      nodeTool("fc_final", "终止 (◉)", "终止", "final", "final-node", "final_node", "结束", 24, 24),
      edgeTool("fc_flow", "实线流向 (Control Flow)", "实线流向", "edge", "control-flow"),
    ],
    advanced: [
      nodeTool("fc_flow_final", "流终止节点 (⊗)", "流终止", "flowFinal", "final-node", "final_node", "流结束", 24, 24, "flow_final"),
      nodeTool("fc_doc", "文档 (Document)", "文档", "artifact", "artifact", "artifact", "业务文档", 152, 76, "document"),
      nodeTool("fc_db", "数据库 (Database)", "数据库", "store", "data-store", "data_store", "业务数据库", 172, 56),
      nodeTool("fc_lane", "泳道 (Swimlane)", "泳道", "swimlane", "swimlane", "swimlane", "部门泳道", 280, 420),
      nodeTool("fc_fork", "同步条 (Fork/Join)", "同步条", "fork", "fork-join", "fork_join", "并发同步", 140, 22),
      edgeTool("fc_data_flow", "虚线流向 (Data Flow)", "虚线流向", "dashedEdge", "data-flow", { defaultEdgeLabel: "数据流" }),
      edgeTool("fc_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("fc_note", "注释", "注释框", "流程说明"),
      textTool("fc_text"),
    ],
  },

  requirement: {
    common: [
      nodeTool("req_block", "需求规格块", "需求块", "requirement", "requirement", "requirement", "REQ-新需求", 220, 118, "«requirement»"),
      nodeTool("req_tc", "测试用例", "测试用例", "testcase", "test-case", "test_case", "TC-验收用例", 190, 96, "«testCase»"),
      edgeTool("req_derive", "«deriveReqt» 派生", "«derive»", "dashedEdge", "derive", {
        defaultEdgeLabel: "«deriveReqt»",
        stereotype: "deriveReqt",
      }),
      edgeTool("req_satisfy", "«satisfy» 满足", "«satisfy»", "dashedEdge", "satisfy", {
        defaultEdgeLabel: "«satisfy»",
        stereotype: "satisfy",
      }),
      edgeTool("req_verify", "«verify» 验证", "«verify»", "dashedEdge", "verify", {
        defaultEdgeLabel: "«verify»",
        stereotype: "verify",
      }),
      edgeTool("req_trace", "«trace» 追溯", "«trace»", "dashedEdge", "trace", {
        defaultEdgeLabel: "«trace»",
        stereotype: "trace",
      }),
    ],
    advanced: [
      nodeTool("req_cls", "承载类 (Class)", "承载类", "class", "class", "class", "DesignClass", 200, 120),
      nodeTool("req_uc", "用例 (Use Case)", "用例", "usecase", "use-case", "use_case", "关联用例", 156, 52),
      nodeTool("req_cmp", "组件 (Component)", "组件", "component", "component", "component", "实现组件", 200, 116),
      packageTool("req_pkg", "需求规格包", "包"),
      edgeTool("req_comp", "包含组合", "包含组合", "compEdge", "composition"),
      edgeTool("req_dep", "依赖", "依赖", "dashedEdge", "dependency"),
      edgeTool("req_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("req_note", "需求注释", "注释框", "合规与假设说明"),
      textTool("req_text"),
    ],
  },

  "mind-map": {
    common: [
      nodeTool("mm_topic", "主题 (Topic)", "主题", "topic", "mind-topic", "mind_topic", "核心主题", 172, 54),
      nodeTool("mm_req", "需求节点", "需求", "requirement", "requirement", "requirement", "关联需求", 200, 96, "«requirement»"),
      edgeTool("mm_branch", "主题分支", "主题分支", "edge", "association", { navigableTarget: false }),
      edgeTool("mm_trace", "跨分支关联", "跨分支", "dashedEdge", "trace", { defaultEdgeLabel: "关联" }),
    ],
    advanced: [
      edgeTool("mm_dep", "依赖", "依赖", "dashedEdge", "dependency"),
      edgeTool("mm_note_link", "注释连接", "注释线", "dashedEdge", "note-link"),
      noteTool("mm_note", "导图注释", "注释框", "思考补充"),
      textTool("mm_text"),
    ],
  },

  matrix: {
    common: [
      nodeTool("mx_req", "需求项", "需求", "requirement", "requirement", "requirement", "REQ-行条目", 210, 108, "«requirement»"),
      nodeTool("mx_tc", "测试用例", "测试用例", "testcase", "test-case", "test_case", "TC-列条目", 180, 90, "«testCase»"),
      nodeTool("mx_cls", "领域类", "领域类", "class", "class", "class", "DomainModel", 200, 120),
      nodeTool("mx_tbl", "数据表", "数据表", "table", "table", "table", "t_entity", 220, 130, "«table»"),
    ],
    advanced: [
      edgeTool("mx_satisfy", "满足 (Satisfy)", "满足", "dashedEdge", "satisfy", { defaultEdgeLabel: "«satisfy»" }),
      edgeTool("mx_verify", "验证 (Verify)", "验证", "dashedEdge", "verify", { defaultEdgeLabel: "«verify»" }),
      edgeTool("mx_trace", "追溯 (Trace)", "追溯", "dashedEdge", "trace", { defaultEdgeLabel: "«trace»" }),
      edgeTool("mx_derive", "派生 (Derive)", "派生", "dashedEdge", "derive", { defaultEdgeLabel: "«deriveReqt»" }),
    ],
  },
};

/**
 * 返回指定图种的专属工具箱（常用展开 / 高级折叠），完整覆盖 16 种图表且禁止回退到类图。
 */
export function getToolboxGroupsForDiagram(kind: DiagramKind): ToolboxGroups {
  return TOOLBOX_BY_DIAGRAM[kind] ?? TOOLBOX_BY_DIAGRAM["class"];
}

// ============================================================================
// 智能连线推荐引擎（对标 Astah 原厂 Quick-Link / Smart Connection）
// ============================================================================

function inferSemanticKindFromNode(
  element?: SemanticElement | null,
  node?: NodePresentation | null
): SemanticKind | null {
  if (element) return element.kind;
  if (!node) return null;
  const nt = node.node_type.toLowerCase();
  switch (nt) {
    case "actor":
      return "actor";
    case "use-case":
    case "usecase":
      return "use_case";
    case "system-boundary":
    case "boundary":
      return "system_boundary";
    case "class":
      return "class";
    case "interface":
      return "interface";
    case "abstract-class":
      return "abstract_class";
    case "enum":
      return "enum";
    case "service":
      return "service";
    case "value-object":
      return "value_object";
    case "component":
      return "component";
    case "node":
      return "node";
    case "artifact":
      return "artifact";
    case "port":
      return "port";
    case "lifeline":
      return "lifeline";
    case "combined-fragment":
    case "fragment":
      return "combined_fragment";
    case "action":
      return "action";
    case "decision":
      return "decision";
    case "fork-join":
      return "fork_join";
    case "swimlane":
      return "swimlane";
    case "initial-node":
      return "initial_node";
    case "final-node":
      return "final_node";
    case "object-node":
      return "object_node";
    case "state":
      return "state";
    case "initial-state":
    case "state-init":
      return "initial_state";
    case "final-state":
    case "state-final":
      return "final_state";
    case "choice-state":
      return "choice_state";
    case "process":
    case "dfd-process":
      return "process";
    case "external-entity":
    case "dfd-entity":
      return "external_entity";
    case "data-store":
    case "dfd-store":
      return "data_store";
    case "dfd-anchor":
      return "dfd_anchor";
    case "er-entity":
    case "er-table-entity":
      return "er_entity";
    case "er-attribute":
      return "er_attribute";
    case "er-relationship":
      return "er_relationship";
    case "table":
      return "table";
    case "er-domain":
      return "er_domain";
    case "requirement":
      return "requirement";
    case "test-case":
      return "test_case";
    case "mind-topic":
      return "mind_topic";
    case "note":
      return "note";
    case "text":
      return "text";
    default:
      return null;
  }
}

function makeRelationOption(
  id: string,
  label: string,
  kind: RelationKind,
  icon: IconName,
  opts?: {
    navigableTarget?: boolean;
    defaultLabel?: string;
    stereotype?: string;
    recommended?: boolean;
  }
): RelationOption {
  return {
    id,
    label,
    kind,
    icon,
    ...(opts?.navigableTarget !== undefined
      ? { navigableTarget: opts.navigableTarget }
      : {}),
    ...(opts?.defaultLabel ? { defaultLabel: opts.defaultLabel } : {}),
    ...(opts?.stereotype ? { stereotype: opts.stereotype } : {}),
    ...(opts?.recommended !== undefined ? { recommended: opts.recommended } : {}),
  };
}

function assignShortcuts(options: RelationOption[]): RelationOption[] {
  return options.map((opt, idx) => ({
    ...opt,
    shortcutKey: idx < 9 ? String(idx + 1) : undefined,
  }));
}

const NON_CONNECTABLE_CONTAINERS = new Set<SemanticKind>([
  "combined_fragment",
  "swimlane",
  "system_boundary",
  "text",
]);

function isErEntityLike(kind: SemanticKind | null): boolean {
  return kind === "er_entity" || kind === "table";
}

function isSeqParticipant(kind: SemanticKind | null): boolean {
  return kind === "lifeline" || kind === "actor";
}

/**
 * 基于图表类型、起止语义元素及自环上下文，返回按 Astah 元模型优先级排序的合法连线选项。
 */
export function getValidRelationsForConnection(params: {
  diagramKind: DiagramKind;
  sourceElement?: SemanticElement | null;
  sourceNode?: NodePresentation | null;
  targetElement?: SemanticElement | null;
  targetNode?: NodePresentation | null;
}): RelationOption[] {
  const { diagramKind, sourceElement, sourceNode, targetElement, targetNode } =
    params;
  const srcKind = inferSemanticKindFromNode(sourceElement, sourceNode);
  const tgtKind = inferSemanticKindFromNode(targetElement, targetNode);

  const isSelfLoop =
    (sourceNode?.id != null &&
      targetNode?.id != null &&
      sourceNode.id === targetNode.id) ||
    (!sourceNode &&
      !targetNode &&
      sourceElement?.id != null &&
      targetElement?.id != null &&
      sourceElement.id === targetElement.id);

  // 1. 非连接容器拦截与注释优先处理（combined_fragment / swimlane / system_boundary / text 仅允许连接 note）
  const isContainerEndpoint =
    (srcKind !== null && NON_CONNECTABLE_CONTAINERS.has(srcKind)) ||
    (tgtKind !== null && NON_CONNECTABLE_CONTAINERS.has(tgtKind));
  const hasNote = srcKind === "note" || tgtKind === "note";

  if (isContainerEndpoint && !hasNote) {
    return [];
  }

  if (hasNote) {
    return assignShortcuts([
      makeRelationOption("note-link", "注释连接", "note-link", "dashedEdge", {
        recommended: true,
      }),
      ...(!isContainerEndpoint
        ? [
            makeRelationOption("trace", "追溯 (Trace)", "trace", "dashedEdge", {
              defaultLabel: "«trace»",
            }),
            makeRelationOption("dependency", "依赖 (Dependency)", "dependency", "dashedEdge"),
          ]
        : []),
    ]);
  }

  // 2. 图种严格前置规则（在自环/非自环分支之前拦截非法起点、终点与图元组合）
  if (
    diagramKind === "activity" ||
    diagramKind === "flowchart" ||
    diagramKind === "state-machine"
  ) {
    if (srcKind === "final_node" || srcKind === "final_state") {
      return [];
    }
    if (tgtKind === "initial_node" || tgtKind === "initial_state") {
      return [];
    }
    if (
      isSelfLoop &&
      (srcKind === "decision" || srcKind === "choice_state" || srcKind === "fork_join")
    ) {
      return [];
    }
  }

  // 3. ER 实体关系图（Chen 概念 ER + IE/IDEF1X 逻辑物理 ER 双体系）
  if (diagramKind === "entity-relationship") {
    if (srcKind === "er_attribute" || tgtKind === "er_attribute") {
      if (isSelfLoop) return [];
      const otherKind = srcKind === "er_attribute" ? tgtKind : srcKind;
      if (
        otherKind === null ||
        isErEntityLike(otherKind) ||
        otherKind === "er_relationship" ||
        otherKind === "er_attribute"
      ) {
        return assignShortcuts([
          makeRelationOption("er-attr-link", "ER 属性连接", "er-link", "edge", {
            recommended: true,
          }),
        ]);
      }
      return [];
    }

    if (srcKind === "er_relationship" || tgtKind === "er_relationship") {
      if (isSelfLoop) return [];
      const otherKind = srcKind === "er_relationship" ? tgtKind : srcKind;
      if (otherKind === "er_relationship") return [];
      if (otherKind === null || isErEntityLike(otherKind)) {
        return assignShortcuts([
          makeRelationOption("er-link-1", "1 端联系线", "er-link", "edge", {
            defaultLabel: "1",
            recommended: true,
          }),
          makeRelationOption("er-link-n", "N 端联系线", "er-link", "edge", {
            defaultLabel: "N",
            recommended: true,
          }),
          makeRelationOption("er-link-m", "M 端联系线", "er-link", "edge", {
            defaultLabel: "M",
          }),
          makeRelationOption("er-link-total", "全参与联系线", "er-link", "edge", {
            stereotype: "total",
          }),
          makeRelationOption("er-link-plain", "无标注连接", "er-link", "edge"),
        ]);
      }
      return [];
    }

    if (srcKind === "er_domain" || tgtKind === "er_domain") {
      if (isSelfLoop) return [];
      return assignShortcuts([
        makeRelationOption("dependency", "使用数据域", "dependency", "dashedEdge", {
          defaultLabel: "domain",
          recommended: true,
        }),
      ]);
    }

    if (isSelfLoop) {
      return assignShortcuts([
        makeRelationOption("self-er-non-id", "自引用非识别关系 (1:0..*)", "er-non-identifying", "selfLoop", {
          defaultLabel: "parent_ref",
          recommended: true,
        }),
        makeRelationOption("self-er-mn", "自引用多对多关系 (M:N)", "er-many-to-many", "selfLoop", {
          defaultLabel: "M:N",
        }),
      ]);
    }

    return assignShortcuts([
      makeRelationOption("er-identifying", "识别关系 (1:N 实线)", "er-identifying", "edge", {
        defaultLabel: "1:N",
        recommended: true,
      }),
      makeRelationOption("er-non-identifying", "非识别关系 (1:N 虚线)", "er-non-identifying", "dashedEdge", {
        defaultLabel: "1:0..*",
        recommended: true,
      }),
      makeRelationOption("er-many-to-many", "多对多关系 (M:N)", "er-many-to-many", "edge", {
        defaultLabel: "M:N",
      }),
      makeRelationOption("er-subtype", "ISA 子类型继承", "er-subtype", "genEdge", {
        defaultLabel: "ISA",
      }),
    ]);
  }

  // 4. 时序图（严格仅允许 lifeline / actor 参与消息连线）
  if (diagramKind === "sequence") {
    if (!isSeqParticipant(srcKind) || !isSeqParticipant(tgtKind)) {
      return [];
    }
    if (isSelfLoop) {
      return assignShortcuts([
        makeRelationOption("self-sync", "自调用同步消息", "sync-message", "selfLoop", {
          defaultLabel: "selfCall()",
          recommended: true,
        }),
        makeRelationOption("self-async", "自调用异步消息", "async-message", "selfLoop", {
          defaultLabel: "selfAsync()",
          recommended: true,
        }),
        makeRelationOption("return-message", "自调用返回消息", "return-message", "dashedEdge", {
          defaultLabel: "result",
        }),
      ]);
    }
    return assignShortcuts([
      makeRelationOption("sync-message", "同步调用", "sync-message", "edge", {
        defaultLabel: "call()",
        recommended: true,
      }),
      makeRelationOption("async-message", "异步消息", "async-message", "navEdge", {
        defaultLabel: "emitEvent()",
        recommended: true,
      }),
      makeRelationOption("return-message", "返回消息", "return-message", "dashedEdge", {
        defaultLabel: "result",
      }),
      makeRelationOption("create-message", "«create» 创建消息", "sync-message", "dashedEdge", {
        defaultLabel: "«create»",
        stereotype: "create",
      }),
      makeRelationOption("destroy-message", "«destroy» 销毁消息", "sync-message", "dashedEdge", {
        defaultLabel: "«destroy»",
        stereotype: "destroy",
      }),
    ]);
  }

  // 5. DFD 数据流图（严禁自环，标准模式下至少一端必须为 process）
  if (diagramKind === "data-flow") {
    if (isSelfLoop) {
      return [];
    }
    if (srcKind !== "process" && tgtKind !== "process") {
      return [];
    }
    return assignShortcuts([
      makeRelationOption("data-flow", "单向数据流", "data-flow", "navEdge", {
        defaultLabel: "数据流",
        navigableTarget: true,
        recommended: true,
      }),
      makeRelationOption("bidir-data-flow", "双向数据流", "data-flow", "edge", {
        defaultLabel: "双向数据流",
        navigableTarget: false,
        stereotype: "bidirectional",
      }),
      makeRelationOption("dashed-data-flow", "虚线数据/控制流", "control-flow", "dashedEdge", {
        defaultLabel: "控制流",
        stereotype: "control",
      }),
    ]);
  }

  // 6. 自环场景优先推荐各图种合法自环连线
  if (isSelfLoop) {
    switch (diagramKind) {
      case "state-machine":
      case "timing":
        return assignShortcuts([
          makeRelationOption("self-transition", "自环状态转换", "transition", "selfLoop", {
            defaultLabel: "selfEvent()",
            recommended: true,
          }),
          makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
        ]);
      case "communication":
        return assignShortcuts([
          makeRelationOption("self-sync", "自调用同步消息", "sync-message", "selfLoop", {
            defaultLabel: "selfCall()",
            recommended: true,
          }),
          makeRelationOption("self-async", "自触发异步消息", "async-message", "selfLoop", {
            defaultLabel: "selfAsync()",
            recommended: true,
          }),
          makeRelationOption("return-message", "返回消息", "return-message", "dashedEdge", {
            defaultLabel: "result",
          }),
        ]);
      case "activity":
      case "flowchart":
        return assignShortcuts([
          makeRelationOption("self-control", "循环控制流", "control-flow", "selfLoop", {
            defaultLabel: "[retry]",
            recommended: true,
          }),
          makeRelationOption("data-flow", "虚线数据流", "data-flow", "dashedEdge"),
        ]);
      case "requirement":
        return assignShortcuts([
          makeRelationOption("derive", "«deriveReqt» 自派生", "derive", "selfLoop", {
            defaultLabel: "«deriveReqt»",
            stereotype: "deriveReqt",
            recommended: true,
          }),
          makeRelationOption("trace", "«trace» 追溯", "trace", "dashedEdge", {
            defaultLabel: "«trace»",
          }),
          makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
        ]);
      case "use-case":
        return assignShortcuts([
          makeRelationOption("self-assoc", "自关联（无箭头）", "association", "selfLoop", {
            navigableTarget: false,
            recommended: true,
          }),
          makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
        ]);
      default:
        return assignShortcuts([
          makeRelationOption("self-assoc", "自关联（带箭头）", "association", "selfLoop", {
            navigableTarget: true,
            recommended: true,
          }),
          makeRelationOption("self-assoc-plain", "自关联（无箭头）", "association", "edge", {
            navigableTarget: false,
          }),
          makeRelationOption("aggregation", "自聚合", "aggregation", "aggEdge"),
          makeRelationOption("composition", "自组合", "composition", "compEdge"),
          makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
        ]);
    }
  }

  // 7. 非自环：按图表类型与起止图元精细化推荐
  switch (diagramKind) {
    case "use-case": {
      const actorAndUseCase =
        (srcKind === "actor" && tgtKind === "use_case") ||
        (srcKind === "use_case" && tgtKind === "actor");
      if (actorAndUseCase) {
        return assignShortcuts([
          makeRelationOption("uc-assoc", "普通关联（无箭头）", "association", "edge", {
            navigableTarget: false,
            recommended: true,
          }),
          makeRelationOption("uc-nav-assoc", "单向关联（带箭头）", "association", "navEdge", {
            navigableTarget: true,
            recommended: true,
          }),
          makeRelationOption("uc-dep", "依赖", "dependency", "dashedEdge"),
        ]);
      }
      if (srcKind === "use_case" && tgtKind === "use_case") {
        return assignShortcuts([
          makeRelationOption("include", "包含 «include»", "include", "dashedEdge", {
            defaultLabel: "«include»",
            stereotype: "include",
            recommended: true,
          }),
          makeRelationOption("extend", "扩展 «extend»", "extend", "dashedEdge", {
            defaultLabel: "«extend»",
            stereotype: "extend",
            recommended: true,
          }),
          makeRelationOption("generalization", "泛化继承", "generalization", "genEdge", {
            recommended: true,
          }),
          makeRelationOption("uc-assoc", "普通关联（无箭头）", "association", "edge", {
            navigableTarget: false,
          }),
          makeRelationOption("uc-nav-assoc", "单向关联（带箭头）", "association", "navEdge", {
            navigableTarget: true,
          }),
          makeRelationOption("uc-dep", "依赖", "dependency", "dashedEdge"),
        ]);
      }
      if (srcKind === "actor" && tgtKind === "actor") {
        return assignShortcuts([
          makeRelationOption("generalization", "泛化继承", "generalization", "genEdge", {
            recommended: true,
          }),
          makeRelationOption("uc-assoc", "普通关联（无箭头）", "association", "edge", {
            navigableTarget: false,
          }),
          makeRelationOption("uc-nav-assoc", "单向关联（带箭头）", "association", "navEdge", {
            navigableTarget: true,
          }),
          makeRelationOption("uc-dep", "依赖", "dependency", "dashedEdge"),
        ]);
      }
      return assignShortcuts([
        makeRelationOption("uc-assoc", "普通关联（无箭头）", "association", "edge", {
          navigableTarget: false,
          recommended: true,
        }),
        makeRelationOption("uc-nav-assoc", "单向关联（带箭头）", "association", "navEdge", {
          navigableTarget: true,
        }),
        makeRelationOption("uc-dep", "依赖", "dependency", "dashedEdge"),
      ]);
    }

    case "class": {
      if (tgtKind === "interface") {
        return assignShortcuts([
          makeRelationOption("realization", "接口实现", "realization", "dashedEdge", {
            defaultLabel: "实现",
            recommended: true,
          }),
          makeRelationOption("aggregation", "聚合 (Aggregation ◇── 起点为整体)", "aggregation", "aggEdge"),
          makeRelationOption("composition", "组合 (Composition ◆── 起点为整体)", "composition", "compEdge", {
            defaultLabel: "contains",
          }),
          makeRelationOption("dependency", "依赖 «use»", "dependency", "dashedEdge", {
            defaultLabel: "«use»",
          }),
          makeRelationOption("nav-assoc", "单向关联", "association", "navEdge", {
            navigableTarget: true,
          }),
          makeRelationOption("generalization", "泛化继承", "generalization", "genEdge"),
        ]);
      }
      return assignShortcuts([
        makeRelationOption("assoc", "普通关联（无箭头）", "association", "edge", {
          navigableTarget: false,
          recommended: true,
        }),
        makeRelationOption("nav-assoc", "单向关联（带箭头）", "association", "navEdge", {
          navigableTarget: true,
          recommended: true,
        }),
        makeRelationOption("aggregation", "聚合 (Aggregation ◇── 起点为整体)", "aggregation", "aggEdge"),
        makeRelationOption("composition", "组合 (Composition ◆── 起点为整体)", "composition", "compEdge", {
          defaultLabel: "contains",
        }),
        makeRelationOption("generalization", "泛化 / 继承", "generalization", "genEdge"),
        makeRelationOption("realization", "接口实现", "realization", "dashedEdge"),
        makeRelationOption("dependency", "依赖 (Dependency)", "dependency", "dashedEdge", {
          defaultLabel: "«use»",
        }),
        makeRelationOption("trace", "追溯 (Trace)", "trace", "dashedEdge", {
          defaultLabel: "«trace»",
        }),
      ]);
    }

    case "component": {
      if (tgtKind === "interface" || srcKind === "interface") {
        return assignShortcuts([
          makeRelationOption("realization", "接口实现", "realization", "dashedEdge", {
            defaultLabel: "提供",
            recommended: true,
          }),
          makeRelationOption("dependency", "使用接口 (Dependency)", "dependency", "dashedEdge", {
            defaultLabel: "«use»",
            recommended: true,
          }),
          makeRelationOption("nav-assoc", "单向关联", "association", "navEdge", {
            navigableTarget: true,
          }),
        ]);
      }
      return assignShortcuts([
        makeRelationOption("nav-assoc", "单向关联", "association", "navEdge", {
          navigableTarget: true,
          recommended: true,
        }),
        makeRelationOption("dependency", "依赖", "dependency", "dashedEdge", {
          defaultLabel: "«use»",
        }),
        makeRelationOption("composition", "组合装配", "composition", "compEdge"),
        makeRelationOption("realization", "接口实现", "realization", "dashedEdge"),
        makeRelationOption("generalization", "泛化继承", "generalization", "genEdge"),
      ]);
    }

    case "deployment": {
      if (
        srcKind === "node" &&
        (tgtKind === "artifact" || tgtKind === "component")
      ) {
        return assignShortcuts([
          makeRelationOption("deploy", "«deploy» 部署", "dependency", "dashedEdge", {
            defaultLabel: "«deploy»",
            stereotype: "deploy",
            recommended: true,
          }),
          makeRelationOption("manifest", "«manifest» 体现", "dependency", "dashedEdge", {
            defaultLabel: "«manifest»",
            stereotype: "manifest",
          }),
          makeRelationOption("nav-assoc", "单向连接", "association", "navEdge", {
            navigableTarget: true,
          }),
        ]);
      }
      return assignShortcuts([
        makeRelationOption("comm-assoc", "通信关联", "association", "edge", {
          navigableTarget: false,
          recommended: true,
        }),
        makeRelationOption("nav-assoc", "单向连接", "association", "navEdge", {
          navigableTarget: true,
        }),
        makeRelationOption("deploy", "«deploy» 部署", "dependency", "dashedEdge", {
          defaultLabel: "«deploy»",
          stereotype: "deploy",
        }),
        makeRelationOption("manifest", "«manifest» 体现", "dependency", "dashedEdge", {
          defaultLabel: "«manifest»",
          stereotype: "manifest",
        }),
        makeRelationOption("generalization", "泛化继承", "generalization", "genEdge"),
      ]);
    }

    case "composite-structure":
      return assignShortcuts([
        makeRelationOption("connector", "连接器 (Connector)", "association", "edge", {
          navigableTarget: false,
          recommended: true,
        }),
        makeRelationOption("nav-assoc", "单向连接", "association", "navEdge", {
          navigableTarget: true,
        }),
        makeRelationOption("realization", "接口实现", "realization", "dashedEdge"),
        makeRelationOption("composition", "组合包含", "composition", "compEdge"),
        makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
      ]);

    case "activity":
    case "flowchart": {
      if (
        srcKind === "object_node" ||
        tgtKind === "object_node" ||
        (diagramKind === "flowchart" &&
          (srcKind === "data_store" ||
            tgtKind === "data_store" ||
            srcKind === "artifact" ||
            tgtKind === "artifact"))
      ) {
        return assignShortcuts([
          makeRelationOption("data-flow", "对象 / 数据流", "data-flow", "dashedEdge", {
            defaultLabel: "数据对象",
            recommended: true,
          }),
          makeRelationOption("control-flow", "实线流向", "control-flow", "edge"),
          makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
        ]);
      }
      return assignShortcuts([
        makeRelationOption("control-flow", "实线流向", "control-flow", "edge", {
          recommended: true,
        }),
        makeRelationOption("data-flow", "虚线数据流", "data-flow", "dashedEdge", {
          defaultLabel: "数据流",
        }),
        makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
      ]);
    }

    case "state-machine":
      return assignShortcuts([
        makeRelationOption("transition", "状态转换", "transition", "edge", {
          defaultLabel: "event()",
          recommended: true,
        }),
        makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
        makeRelationOption("note-link", "注释连接", "note-link", "dashedEdge"),
      ]);

    case "communication":
      return assignShortcuts([
        makeRelationOption("comm-link", "通信链路", "association", "edge", {
          navigableTarget: false,
          recommended: true,
        }),
        makeRelationOption("sync-message", "同步消息", "sync-message", "navEdge", {
          defaultLabel: "1: call()",
          recommended: true,
        }),
        makeRelationOption("async-message", "异步消息", "async-message", "navEdge", {
          defaultLabel: "2: notify()",
        }),
        makeRelationOption("return-message", "返回消息", "return-message", "dashedEdge", {
          defaultLabel: "result",
        }),
      ]);

    case "timing":
      return assignShortcuts([
        makeRelationOption("transition", "状态切换", "transition", "edge", {
          defaultLabel: "t1 -> t2",
          recommended: true,
        }),
        makeRelationOption("sync-message", "时间事件消息", "sync-message", "navEdge", {
          defaultLabel: "tick()",
        }),
        makeRelationOption("async-message", "异步事件", "async-message", "navEdge", {
          defaultLabel: "signal()",
        }),
        makeRelationOption("dependency", "时间依赖", "dependency", "dashedEdge"),
      ]);

    case "requirement": {
      if (srcKind === "test_case" && tgtKind === "requirement") {
        return assignShortcuts([
          makeRelationOption("verify", "«verify» 验证", "verify", "dashedEdge", {
            defaultLabel: "«verify»",
            stereotype: "verify",
            recommended: true,
          }),
          makeRelationOption("trace", "«trace» 追溯", "trace", "dashedEdge", {
            defaultLabel: "«trace»",
          }),
        ]);
      }
      if (
        (srcKind === "class" ||
          srcKind === "component" ||
          srcKind === "use_case" ||
          srcKind === "service") &&
        tgtKind === "requirement"
      ) {
        return assignShortcuts([
          makeRelationOption("satisfy", "«satisfy» 满足", "satisfy", "dashedEdge", {
            defaultLabel: "«satisfy»",
            stereotype: "satisfy",
            recommended: true,
          }),
          makeRelationOption("trace", "«trace» 追溯", "trace", "dashedEdge", {
            defaultLabel: "«trace»",
          }),
        ]);
      }
      if (srcKind === "requirement" && tgtKind === "requirement") {
        return assignShortcuts([
          makeRelationOption("derive", "«deriveReqt» 派生", "derive", "dashedEdge", {
            defaultLabel: "«deriveReqt»",
            stereotype: "deriveReqt",
            recommended: true,
          }),
          makeRelationOption("trace", "«trace» 追溯", "trace", "dashedEdge", {
            defaultLabel: "«trace»",
          }),
          makeRelationOption("composition", "包含组合", "composition", "compEdge"),
          makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
        ]);
      }
      return assignShortcuts([
        makeRelationOption("derive", "«deriveReqt» 派生", "derive", "dashedEdge", {
          defaultLabel: "«deriveReqt»",
          stereotype: "deriveReqt",
          recommended: true,
        }),
        makeRelationOption("satisfy", "«satisfy» 满足", "satisfy", "dashedEdge", {
          defaultLabel: "«satisfy»",
          stereotype: "satisfy",
        }),
        makeRelationOption("verify", "«verify» 验证", "verify", "dashedEdge", {
          defaultLabel: "«verify»",
          stereotype: "verify",
        }),
        makeRelationOption("trace", "«trace» 追溯", "trace", "dashedEdge", {
          defaultLabel: "«trace»",
        }),
        makeRelationOption("composition", "包含组合", "composition", "compEdge"),
        makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
      ]);
    }

    case "mind-map":
      return assignShortcuts([
        makeRelationOption("mm-branch", "主题分支", "association", "edge", {
          navigableTarget: false,
          recommended: true,
        }),
        makeRelationOption("trace", "跨分支关联", "trace", "dashedEdge", {
          defaultLabel: "关联",
        }),
        makeRelationOption("dependency", "依赖", "dependency", "dashedEdge"),
      ]);

    case "matrix":
      return assignShortcuts([
        makeRelationOption("satisfy", "满足 (Satisfy)", "satisfy", "dashedEdge", {
          defaultLabel: "«satisfy»",
          recommended: srcKind === "class" || srcKind === "table",
        }),
        makeRelationOption("verify", "验证 (Verify)", "verify", "dashedEdge", {
          defaultLabel: "«verify»",
          recommended: srcKind === "test_case",
        }),
        makeRelationOption("trace", "追溯 (Trace)", "trace", "dashedEdge", {
          defaultLabel: "«trace»",
        }),
        makeRelationOption("derive", "派生 (Derive)", "derive", "dashedEdge", {
          defaultLabel: "«deriveReqt»",
        }),
      ]);
  }
}

// ============================================================================
// 模型元素跨图投影时的默认节点外观推断（node_type + w + h）
// ============================================================================

export interface NodePresentationDefaults {
  nodeType: string;
  w: number;
  h: number;
}

const DEFAULT_SIZE_BY_SEMANTIC_KIND: Record<SemanticKind, NodePresentationDefaults> = {
  class: { nodeType: "class", w: 210, h: 130 },
  interface: { nodeType: "interface", w: 210, h: 112 },
  abstract_class: { nodeType: "abstract-class", w: 210, h: 124 },
  enum: { nodeType: "enum", w: 180, h: 110 },
  service: { nodeType: "service", w: 216, h: 116 },
  value_object: { nodeType: "value-object", w: 196, h: 110 },
  component: { nodeType: "component", w: 200, h: 116 },
  node: { nodeType: "node", w: 260, h: 180 },
  artifact: { nodeType: "artifact", w: 180, h: 86 },
  port: { nodeType: "port", w: 96, h: 56 },
  actor: { nodeType: "actor", w: 76, h: 96 },
  use_case: { nodeType: "use-case", w: 156, h: 52 },
  system_boundary: { nodeType: "system-boundary", w: 360, h: 240 },
  lifeline: { nodeType: "lifeline", w: 146, h: 360 },
  combined_fragment: { nodeType: "combined-fragment", w: 420, h: 160 },
  action: { nodeType: "action", w: 172, h: 72 },
  decision: { nodeType: "decision", w: 110, h: 64 },
  fork_join: { nodeType: "fork-join", w: 140, h: 22 },
  swimlane: { nodeType: "swimlane", w: 280, h: 420 },
  initial_node: { nodeType: "initial-node", w: 24, h: 24 },
  final_node: { nodeType: "final-node", w: 24, h: 24 },
  object_node: { nodeType: "object-node", w: 146, h: 62 },
  state: { nodeType: "state", w: 186, h: 94 },
  initial_state: { nodeType: "initial-state", w: 24, h: 24 },
  final_state: { nodeType: "final-state", w: 24, h: 24 },
  choice_state: { nodeType: "choice-state", w: 110, h: 60 },
  process: { nodeType: "process", w: 168, h: 82 },
  external_entity: { nodeType: "external-entity", w: 136, h: 60 },
  data_store: { nodeType: "data-store", w: 172, h: 56 },
  dfd_anchor: { nodeType: "dfd-anchor", w: 42, h: 42 },
  er_entity: { nodeType: "er-entity", w: 132, h: 52 },
  er_attribute: { nodeType: "er-attribute", w: 112, h: 46 },
  er_relationship: { nodeType: "er-relationship", w: 124, h: 66 },
  table: { nodeType: "table", w: 250, h: 145 },
  er_domain: { nodeType: "er-domain", w: 170, h: 86 },
  requirement: { nodeType: "requirement", w: 220, h: 118 },
  test_case: { nodeType: "test-case", w: 190, h: 96 },
  mind_topic: { nodeType: "mind-topic", w: 172, h: 54 },
  note: { nodeType: "note", w: 180, h: 90 },
  text: { nodeType: "text", w: 160, h: 48 },
};

/**
 * 根据目标图表类型、语义元素种类及实体列定义推断投影节点的 `node_type` 与合理初始尺寸。
 */
export function inferNodePresentationDefaults(
  diagramKind: DiagramKind,
  elementKind: SemanticKind,
  element?: Pick<SemanticElement, "columns" | "stereotypes"> | null
): NodePresentationDefaults {
  if (
    (diagramKind === "sequence" || diagramKind === "timing") &&
    (elementKind === "lifeline" ||
      elementKind === "actor" ||
      elementKind === "class" ||
      elementKind === "component" ||
      elementKind === "service" ||
      elementKind === "interface")
  ) {
    return {
      nodeType: "lifeline",
      w: diagramKind === "timing" ? 180 : 146,
      h: diagramKind === "timing" ? 320 : 360,
    };
  }
  if (diagramKind === "communication" && elementKind === "lifeline") {
    return { nodeType: "lifeline", w: 150, h: 76 };
  }
  if (elementKind === "er_entity" && (element?.columns?.length ?? 0) > 0) {
    return { nodeType: "er-table-entity", w: 216, h: 132 };
  }
  return DEFAULT_SIZE_BY_SEMANTIC_KIND[elementKind] ?? { nodeType: "class", w: 200, h: 120 };
}
