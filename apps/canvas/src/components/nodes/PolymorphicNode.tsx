/**
 * `@xyflow/react` 多态工程图元节点组件。
 *
 * 特性：
 * - 纯净外框壳（`overflow: visible`）+ 内部 `.diagram-node-surface` 圆角裁剪容器，
 *   确保 `<NodeResizer>`、隐身/高亮锚点、`subdiag-badge` 与 `.node-suggest-bar` 绝不被切边；
 * - Astah 无常驻连接点设计：平时仅保留 4 个透明居中边锚点 + 4 个零尺寸兼容锚点，
 *   并在节点右侧悬浮 `.node-suggest-bar` 提供按住拖拽连线手柄与成员快捷 `+属`/`+方`/`+PK`；
 * - 容器节点（`combined-fragment` / `swimlane` / `system-boundary` / `text`）不渲染任何 `<Handle>`；
 * - 时序图 `lifeline`：固定头框 + 中心虚线干线 + `destroyedAtOffset` 销毁符 `×` +
 *   `activations` 嵌套执行激活条 + 干线整条透明交互带 `#lifeline-stem`；
 * - ER 概念模型与逻辑/物理双体系：`er-entity`（含弱实体双边框）、`er-table-entity`/`table`
 *   （PK/非键上下双隔间）、`er-attribute`（主键下划线/多值双椭圆/派生虚线）、`er-relationship`（菱形/标识双菱形）；
 * - 完整覆盖 UML、SysML 需求、活动图/状态机、DFD（含 `dfd-anchor`）、I/O 平行四边形、波浪底文档与思维导图。
 */

import { useState, type CSSProperties, type DragEvent } from "react";
import { Handle, NodeResizer, Position, type Node, type NodeProps } from "@xyflow/react";
import type {
  DiagramDocument,
  DiagramKind,
  ErDisplayMode,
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
  childDiagrams: DiagramDocument[];
  coverageLens: boolean;
  traceRowMap: Record<string, TraceabilityRow>;
  isLinkSource: boolean;
  activations?: LifelineActivationSlice[];
  destroyedAtOffset?: number | null;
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

const CLASSIFIER_MEMBER_KINDS = new Set([
  "class",
  "interface",
  "abstract-class",
  "service",
]);

const INVISIBLE_COMPAT_STYLE: CSSProperties = {
  opacity: 0,
  pointerEvents: "none",
  width: 1,
  height: 1,
  border: "none",
  background: "transparent",
};

export function PolymorphicNode({ data, selected }: NodeProps<ModelingFlowNode>) {
  const {
    presentation,
    element,
    erDisplayMode: rawErDisplayMode,
    childDiagrams,
    coverageLens,
    traceRowMap,
    isLinkSource,
    activations,
    destroyedAtOffset,
    onDrillDown,
    onDropRequirement,
    onResizeNode,
    onQuickAddMember,
  } = data;

  const erDisplayMode: ErDisplayMode = rawErDisplayMode ?? "both";
  const [dragOverReq, setDragOverReq] = useState(false);
  const [resizingSize, setResizingSize] = useState<{ w: number; h: number } | null>(
    null
  );

  const kind = normalizeNodeType(presentation.node_type, element);
  const tint = presentation.view.color_token || "default";
  const isOrphanWithLens =
    coverageLens && element !== null && element.requirement_ids.length === 0;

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
          alignItems: "stretch",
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

  // 最外层壳保持 overflow: visible，防止外部把手/锚点/Suggest/角标被切边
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
    ...(kind === "swimlane"
      ? {
          background: "transparent",
          borderColor: "transparent",
          boxShadow: "none",
        }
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
  };

  /** 渲染连接锚点：容器禁用；生命线仅保留头框居中锚点 + 整条透明干线交互带；常规节点保留 4 居中隐身锚点 + 4 兼容锚点 */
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
          style={INVISIBLE_COMPAT_STYLE}
        />
        <Handle
          type="target"
          position={Position.Left}
          id="t-left"
          style={INVISIBLE_COMPAT_STYLE}
        />
        <Handle
          type="source"
          position={Position.Bottom}
          id="s-bottom"
          style={INVISIBLE_COMPAT_STYLE}
        />
        <Handle
          type="source"
          position={Position.Right}
          id="s-right"
          style={INVISIBLE_COMPAT_STYLE}
        />
      </>
    );

    if (kind === "lifeline") {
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
              width: 16,
              height: "calc(100% - 38px)",
              transform: "translateX(-50%)",
              opacity: 0,
              background: "transparent",
              border: "none",
              borderRadius: 0,
              cursor: "crosshair",
            }}
          />
        </>
      );
    }

    // 普通可连接节点（含紧凑伪状态）：4 个轻量居中边锚点 + 4 个隐身兼容 Handle
    return (
      <>
        {compatHandles}
        <Handle type="source" position={Position.Top} id="top-2" />
        <Handle type="source" position={Position.Right} id="right-2" />
        <Handle type="source" position={Position.Bottom} id="bottom-2" />
        <Handle type="source" position={Position.Left} id="left-2" />
      </>
    );
  };

  /** 渲染节点右侧 Astah Suggest 悬浮快捷栏 */
  const renderSuggestBar = () => {
    if (isNonConnectableContainer || kind === "lifeline") {
      return null;
    }

    const showClassifierQuickAdd =
      Boolean(element) &&
      (CLASSIFIER_MEMBER_KINDS.has(kind) ||
        element?.kind === "class" ||
        element?.kind === "interface" ||
        element?.kind === "abstract_class" ||
        element?.kind === "service");

    const showErColumnQuickAdd =
      Boolean(element) && isErCompartmentEntity;

    return (
      <div className="node-suggest-bar nodrag nopan">
        <div
          className="suggest-connect-btn nodrag nopan"
          title="按住向外拖拽连线"
          style={{ position: "relative" }}
        >
          <svg
            width="13"
            height="13"
            viewBox="0 0 16 16"
            fill="none"
            style={{ pointerEvents: "none", display: "block" }}
          >
            <path
              d="M3 13L13 3M7 3h6v6"
              stroke="currentColor"
              strokeWidth="1.7"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
          <Handle
            type="source"
            position={Position.Right}
            id="suggest-right"
            className="suggest-connect-handle nodrag"
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              transform: "none",
              borderRadius: "inherit",
              opacity: 0,
              border: "none",
              background: "transparent",
              cursor: "crosshair",
            }}
          />
        </div>

        {showClassifierQuickAdd && element && (
          <>
            <button
              type="button"
              className="suggest-action-btn nodrag nopan"
              title="快速新增属性"
              onClick={(ev) => {
                ev.stopPropagation();
                onQuickAddMember?.(element.id, "attribute");
              }}
            >
              +属
            </button>
            <button
              type="button"
              className="suggest-action-btn nodrag nopan"
              title="快速新增方法"
              onClick={(ev) => {
                ev.stopPropagation();
                onQuickAddMember?.(element.id, "operation");
              }}
            >
              +方
            </button>
          </>
        )}

        {showErColumnQuickAdd && element && (
          <>
            <button
              type="button"
              className="suggest-action-btn nodrag nopan"
              title="快速新增主键列 (PK)"
              onClick={(ev) => {
                ev.stopPropagation();
                onQuickAddMember?.(element.id, "pk_column");
              }}
            >
              +PK
            </button>
            <button
              type="button"
              className="suggest-action-btn nodrag nopan"
              title="快速新增普通属性列"
              onClick={(ev) => {
                ev.stopPropagation();
                onQuickAddMember?.(element.id, "column");
              }}
            >
              +属
            </button>
          </>
        )}
      </div>
    );
  };

  const renderCoverageBadge = () => {
    if (!coverageLens || !element) return null;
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
      return <div className="state-final-inner" />;
    }
    if (kind === "port") {
      const portLabel = element?.name ?? presentation.custom_title ?? "";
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
        presentation.custom_title ??
        (element?.name && element.name !== "判断" && element.name !== "分支"
          ? element.name
          : "");
      return (
        <>
          <svg
            style={{ width: "100%", height: "100%", overflow: "visible" }}
            viewBox="0 0 40 40"
            preserveAspectRatio="none"
          >
            <polygon
              points="20,2 38,20 20,38 2,20"
              fill="var(--node-bg)"
              stroke={selected ? "var(--accent)" : "var(--node-border)"}
              strokeWidth="1.8"
              vectorEffect="non-scaling-stroke"
            />
          </svg>
          {label && (
            <div
              style={{
                position: "absolute",
                top: "100%",
                left: "50%",
                transform: "translateX(-50%)",
                marginTop: 3,
                fontSize: 10.5,
                color: "var(--text-secondary)",
                whiteSpace: "nowrap",
                pointerEvents: "none",
              }}
            >
              {label}
            </div>
          )}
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
      const title =
        element?.logical_name ||
        element?.name ||
        presentation.custom_title ||
        "属性";
      const isPk = element?.stereotypes.includes("pk") ?? false;
      const isMultivalued = element?.stereotypes.includes("multivalued") ?? false;
      const isDerived = element?.stereotypes.includes("derived") ?? false;
      const w = Math.max(40, nodeW);
      const h = Math.max(24, nodeH);
      const cx = w / 2;
      const cy = h / 2;
      const rx = Math.max(8, w / 2 - 2);
      const ry = Math.max(6, h / 2 - 2);
      const strokeColor = selected ? "var(--accent)" : "var(--node-border)";

      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
            display: "flex",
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
        </div>
      );
    }
    if (kind === "er-relationship") {
      const title =
        element?.logical_name ||
        element?.name ||
        presentation.custom_title ||
        "联系";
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
              points={`${cx},2 ${w - 2},${cy} ${cx},${h - 2} 2,${cy}`}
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
        </div>
      );
    }
    if (isConceptualEr) {
      const title =
        element?.logical_name ||
        element?.name ||
        presentation.custom_title ||
        "实体";
      const isWeak = element?.stereotypes.includes("weak") ?? false;
      return (
        <div
          style={{
            width: "100%",
            height: "100%",
            position: "relative",
            display: "flex",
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
      const pkgTitle = presentation.custom_title ?? element?.name ?? "Package";
      return (
        <>
          <div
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
            }}
          />
        </>
      );
    }
    if (kind === "swimlane") {
      const laneTitle = presentation.custom_title ?? element?.name ?? "泳道";
      return (
        <>
          <div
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
            }}
          >
            {laneTitle}
          </div>
          <div style={{ flex: 1 }} />
        </>
      );
    }
    if (kind === "component") {
      const title = element?.name ?? presentation.custom_title ?? "Component";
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
          {/* 右上角经典 UML 双突矩形组件图标 */}
          <svg
            width="18"
            height="16"
            viewBox="0 0 18 16"
            style={{
              position: "absolute",
              top: 6,
              right: 7,
              color: "var(--text-secondary)",
              pointerEvents: "none",
            }}
          >
            <rect
              x="4"
              y="1"
              width="13"
              height="14"
              rx="1"
              fill="var(--node-bg)"
              stroke="currentColor"
              strokeWidth="1.2"
            />
            <rect
              x="1"
              y="3.5"
              width="6"
              height="3.2"
              fill="var(--node-bg)"
              stroke="currentColor"
              strokeWidth="1.2"
            />
            <rect
              x="1"
              y="9.3"
              width="6"
              height="3.2"
              fill="var(--node-bg)"
              stroke="currentColor"
              strokeWidth="1.2"
            />
          </svg>
          <div
            style={{
              flex: 1,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              padding: "10px 26px 10px 14px",
              textAlign: "center",
            }}
          >
            <div className="uml-stereotype">{stereo}</div>
            <div className="uml-name">{title}</div>
          </div>
        </div>
      );
    }
    if (kind === "node") {
      const title = element?.name ?? presentation.custom_title ?? "Node";
      const stereo = element?.stereotypes[0] || "«device»";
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
            padding: "12px 14px 8px 10px",
            textAlign: "center",
            background: "var(--node-bg)",
            border: `1px solid ${selected ? "var(--accent)" : "var(--node-border)"}`,
          }}
        >
          {/* 3D 立方体顶部与右侧斜棱边框 */}
          <svg
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              overflow: "visible",
              pointerEvents: "none",
            }}
          >
            <polygon
              points={`0,0 8,-8 ${nodeW + 8},-8 ${nodeW},0`}
              fill="var(--node-header)"
              stroke={selected ? "var(--accent)" : "var(--node-border)"}
              strokeWidth="1.1"
            />
            <polygon
              points={`${nodeW},0 ${nodeW + 8},-8 ${nodeW + 8},${nodeH - 8} ${nodeW},${nodeH}`}
              fill="var(--bg-panel-alt)"
              stroke={selected ? "var(--accent)" : "var(--node-border)"}
              strokeWidth="1.1"
            />
          </svg>
          <div className="uml-stereotype">{stereo}</div>
          <div className="uml-name">{title}</div>
        </div>
      );
    }
    if (isDocumentShape) {
      const title = element?.name ?? presentation.custom_title ?? "文档";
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
        </div>
      );
    }
    if (kind === "artifact") {
      const title = element?.name ?? presentation.custom_title ?? "Artifact";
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
        </div>
      );
    }
    if (isIoParallelogram) {
      const title = element?.name ?? presentation.custom_title ?? "输入 / 输出";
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
        </div>
      );
    }
    if (kind === "object-node") {
      const title = element?.name ?? presentation.custom_title ?? "Object";
      const attrSummary =
        element && element.attributes.length > 0
          ? element.attributes
              .slice(0, 2)
              .map((a) => `${a.name}: ${a.data_type}`)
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
      const title = element?.name ?? presentation.custom_title ?? "动作";
      return (
        <div
          style={{
            fontSize: 12,
            fontWeight: 500,
            color: "var(--text-primary)",
          }}
        >
          {title}
        </div>
      );
    }
    if (kind === "requirement" || kind === "test-case") {
      const isTestCase = kind === "test-case";
      const badge = isTestCase ? "«testCase»" : "«requirement»";
      const title =
        element?.name ??
        presentation.custom_title ??
        (isTestCase ? "测试用例" : "系统需求");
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
      const title = element?.name ?? presentation.custom_title ?? "主题节点";
      return (
        <div
          style={{
            fontSize: 12,
            fontWeight: 600,
            color: "var(--text-primary)",
          }}
        >
          {title}
        </div>
      );
    }
    if (kind === "text") {
      const content =
        presentation.custom_title ??
        element?.description ??
        element?.name ??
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
        presentation.custom_title ??
        element?.description ??
        element?.name ??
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
      const title = element?.name ?? presentation.custom_title ?? "State";
      const sb = element?.state_behaviors;
      const lines: string[] = [];
      if (sb?.entry) lines.push(`entry / ${sb.entry}`);
      if (sb?.do_activity) lines.push(`do / ${sb.do_activity}`);
      if (sb?.exit) lines.push(`exit / ${sb.exit}`);
      return (
        <>
          <div className="state-header">{title}</div>
          {presentation.view.show_attributes && lines.length > 0 && (
            <div className="state-behaviors">
              {lines.map((line, i) => (
                <div key={i}>{line}</div>
              ))}
            </div>
          )}
        </>
      );
    }
    if (kind === "process") {
      return (
        <>
          <div className="dfd-proc-id">
            <span>{element?.code || "P?"}</span>
            <span>DFD</span>
          </div>
          <div className="dfd-proc-body">
            {element?.name ?? presentation.custom_title ?? "加工"}
          </div>
        </>
      );
    }
    if (kind === "external-entity") {
      return (
        <>
          <div style={{ fontSize: 10, color: "var(--text-muted)" }}>
            «外部实体»
          </div>
          <div style={{ fontSize: 12, fontWeight: 600, marginTop: 1 }}>
            {element?.name ?? presentation.custom_title ?? "外部实体"}
          </div>
        </>
      );
    }
    if (kind === "data-store") {
      return (
        <>
          <div className="dfd-store-id">{element?.code || "D?"}</div>
          <div className="dfd-store-name">
            {element?.name ?? presentation.custom_title ?? "数据存储"}
          </div>
        </>
      );
    }
    if (kind === "system-boundary") {
      return (
        <div
          style={{
            fontSize: 11.5,
            fontWeight: 600,
            color: "var(--text-secondary)",
          }}
        >
          {presentation.custom_title ?? element?.name ?? "系统边界"}
        </div>
      );
    }
    if (kind === "actor") {
      return (
        <>
          <svg
            className="svg-icon"
            style={{ width: 38, height: 48, color: "var(--text-primary)" }}
            viewBox="0 0 40 50"
          >
            <circle cx="20" cy="10" r="6" />
            <path d="M20 16v15M8 22h24M20 31l-9 14M20 31l9 14" />
          </svg>
          <div style={{ fontSize: 11.5, fontWeight: 500 }}>
            {element?.name ?? presentation.custom_title ?? "参与者"}
          </div>
        </>
      );
    }
    if (kind === "use-case") {
      return (
        <div style={{ fontSize: 12, fontWeight: 500 }}>
          {element?.name ?? presentation.custom_title ?? "用例"}
        </div>
      );
    }
    if (kind === "lifeline") {
      const stereo = element?.stereotypes[0] ?? "";
      const isActorLifeline =
        element?.stereotypes.includes("actor") ||
        stereo.toLowerCase().includes("actor");
      const lifelineName = element?.name ?? presentation.custom_title ?? "Object";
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
            }}
          >
            {isActorLifeline ? (
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 5,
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
                <div className="uml-name" style={{ marginTop: 0 }}>
                  :{lifelineName}
                </div>
              </div>
            ) : (
              <>
                {stereo && <div className="uml-stereotype">{stereo}</div>}
                <div className="uml-name">:{lifelineName}</div>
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
      return (
        <>
          <div>
            <span className="fragment-pentagon">
              {presentation.custom_title ?? element?.name ?? "alt"}
            </span>
            <span className="fragment-guard">
              {presentation.custom_guard ?? "[条件]"}
            </span>
          </div>
          {presentation.custom_else && (
            <div className="fragment-divider">{presentation.custom_else}</div>
          )}
        </>
      );
    }

    // 默认 UML Class / Interface / AbstractClass / Service / ValueObject / Enum / ER Domain
    const title = element?.name ?? presentation.custom_title ?? "Class";
    const stereo =
      element?.stereotypes[0] ??
      (element?.kind === "interface"
        ? "«interface»"
        : element?.kind === "service"
          ? "«service»"
          : element?.kind === "enum"
            ? "«enumeration»"
            : element?.kind === "abstract_class"
              ? "«abstract»"
              : element?.kind === "value_object"
                ? "«valueObject»"
                : element?.kind === "er_domain"
                  ? "«domain»"
                  : "");
    const isAbstract = element?.kind === "abstract_class";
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
        <div className="uml-box-header">
          {stereo && <div className="uml-stereotype">{stereo}</div>}
          <div className={`uml-name${isAbstract ? " abstract" : ""}`}>
            {title}
          </div>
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
                  visibleAttrs.map((a, idx) => (
                    <div key={`${a.name}-${idx}`} className="uml-member">
                      {visibilitySymbol(a.visibility)} {a.name}: {a.data_type}
                      {a.multiplicity ? `[${a.multiplicity}]` : ""}
                      {a.default_value ? ` = ${a.default_value}` : ""}
                    </div>
                  ))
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
                    const paramsStr = op.params
                      .map((p) => `${p.name}: ${p.data_type}`)
                      .join(", ");
                    return (
                      <div key={`${op.name}-${idx}`} className="uml-member">
                        {visibilitySymbol(op.visibility)} {op.name}({paramsStr}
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

  return (
    <div
      className={`diagram-node ${extraClass}${selected ? " selected" : ""}${
        isLinkSource ? " link-source" : ""
      }${isOrphanWithLens ? " coverage-orphan" : ""}`}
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

      {renderHandles()}

      <div className="diagram-node-surface" style={surfaceStyle}>
        {renderBody()}
      </div>

      {renderSuggestBar()}
      {renderCoverageBadge()}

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
