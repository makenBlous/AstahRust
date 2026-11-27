/**
 * `@xyflow/react` 多态工程图元节点组件。
 *
 * 支持：
 * - `<NodeResizer>` 交互式四角/四边尺寸缩放（非锁定且选中时显示）；
 * - 12 锚点全向双向自由连线系统（配合 `ConnectionMode.Loose`，全部可见锚点设为 `type="source"`）
 *   以及时序图生命线竖直 6 锚点 + 4 个零尺寸隐身兼容 Handle；
 * - UML 类/接口/抽象类/服务/值对象/枚举、组件/部署节点/制品/端口/包容器；
 * - 活动图/状态机（动作、判断菱形、同步条、泳道、对象流、起止伪状态）；
 * - SysML 需求/测试用例、思维导图主题、纯文本注释、IE ER 实体表、DFD、用例与时序生命线；
 * - 右下角 `⊞` 子图下钻角标与右上角 `Coverage Lens` 需求覆盖透视角标。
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

export interface PolymorphicNodeData extends Record<string, unknown> {
  presentation: NodePresentation;
  element: SemanticElement | null;
  diagramKind: DiagramKind;
  erDisplayMode: ErDisplayMode;
  childDiagrams: DiagramDocument[];
  coverageLens: boolean;
  traceRowMap: Record<string, TraceabilityRow>;
  isLinkSource: boolean;
  onDrillDown: (nodeId: string, childDiagrams: DiagramDocument[]) => void;
  onDropRequirement: (elementId: string, reqId: string) => void;
  onResizeNode?: (nodeId: string, w: number, h: number) => void;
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
  if (nt === "usecase" || nt === "use-case") return "use-case";
  if (nt === "boundary" || nt === "system-boundary") return "system-boundary";
  if (nt === "fragment" || nt === "combined-fragment")
    return "combined-fragment";
  if (nt === "state-init" || nt === "initial-state" || nt === "initial-node" || nt === "initial_node" || nt === "initial_state")
    return "initial-state";
  if (nt === "state-final" || nt === "final-state" || nt === "final-node" || nt === "final_node" || nt === "final_state")
    return "final-state";
  if (nt === "decision" || nt === "choice" || nt === "choice-state" || nt === "choice_state")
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
    nt === "state"
  ) {
    return nt === "device" ? "node" : nt;
  }

  switch (element?.kind) {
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
]);

const INVISIBLE_COMPAT_STYLE: CSSProperties = {
  opacity: 0,
  pointerEvents: "none",
  width: 1,
  height: 1,
  border: "none",
  background: "transparent",
};

const LIFELINE_STEM_PERCENTS = ["22%", "35%", "48%", "61%", "74%", "87%"];

export function PolymorphicNode({ data, selected }: NodeProps<ModelingFlowNode>) {
  const {
    presentation,
    element,
    erDisplayMode,
    childDiagrams,
    coverageLens,
    traceRowMap,
    isLinkSource,
    onDrillDown,
    onDropRequirement,
    onResizeNode,
  } = data;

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
    kind === "table" ||
    kind === "state" ||
    kind === "requirement" ||
    kind === "test-case";

  const specialSurfaceStyle: CSSProperties = (() => {
    switch (kind) {
      case "decision":
        return {
          background: "transparent",
          borderColor: "transparent",
          boxShadow: "none",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        };
      case "fork-join":
        return {
          background: "transparent",
          borderColor: "transparent",
          boxShadow: "none",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        };
      case "package":
        return {
          background: "transparent",
          borderColor: "transparent",
          boxShadow: "none",
          display: "flex",
          flexDirection: "column",
        };
      case "swimlane":
        return {
          background: "var(--fragment-bg)",
          borderStyle: "solid",
          borderWidth: 1.2,
          borderColor: "var(--border-strong)",
          boxShadow: "none",
          display: "flex",
          flexDirection: "column",
        };
      case "text":
        return {
          background: "transparent",
          borderColor: selected ? "var(--accent)" : "transparent",
          borderStyle: selected ? "dashed" : "solid",
          boxShadow: "none",
          padding: "4px 6px",
        };
      case "mind-topic":
        return {
          borderRadius: 999,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: "6px 14px",
          textAlign: "center",
        };
      case "action":
        return {
          borderRadius: 12,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: "6px 12px",
          textAlign: "center",
        };
      case "port":
        return {
          borderRadius: 2,
          borderWidth: 1.5,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          background: "var(--node-header)",
        };
      default:
        return {};
    }
  })();

  const boxStyle: React.CSSProperties = {
    width: nodeW,
    ...(isAutoHeight ? { minHeight: nodeH } : { height: nodeH }),
    ...specialSurfaceStyle,
    ...(dragOverReq
      ? {
          outline: "2px solid var(--accent)",
          outlineOffset: 3,
        }
      : {}),
  };

  /** 渲染 12 锚点（常规节点）、生命线锚点或伪状态 4 锚点 + 4 个零尺寸隐身兼容锚点 */
  const renderHandles = () => {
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
            style={{ top: 20 }}
          />
          <Handle type="source" position={Position.Bottom} id="bottom-2" />
          <Handle
            type="source"
            position={Position.Left}
            id="left-2"
            style={{ top: 20 }}
          />
          {LIFELINE_STEM_PERCENTS.map((pct, idx) => (
            <Handle
              key={`life-${idx + 1}`}
              type="source"
              position={Position.Right}
              id={`life-${idx + 1}`}
              style={{
                left: "50%",
                right: "auto",
                top: pct,
                transform: "translate(-50%, -50%)",
              }}
            />
          ))}
        </>
      );
    }

    if (isCompactPseudo) {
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

    // 常规节点四边各 3 个等分双向锚点（共 12 锚点）
    return (
      <>
        {compatHandles}
        <Handle
          type="source"
          position={Position.Top}
          id="top-1"
          style={{ left: "25%" }}
        />
        <Handle
          type="source"
          position={Position.Top}
          id="top-2"
          style={{ left: "50%" }}
        />
        <Handle
          type="source"
          position={Position.Top}
          id="top-3"
          style={{ left: "75%" }}
        />

        <Handle
          type="source"
          position={Position.Right}
          id="right-1"
          style={{ top: "25%" }}
        />
        <Handle
          type="source"
          position={Position.Right}
          id="right-2"
          style={{ top: "50%" }}
        />
        <Handle
          type="source"
          position={Position.Right}
          id="right-3"
          style={{ top: "75%" }}
        />

        <Handle
          type="source"
          position={Position.Bottom}
          id="bottom-1"
          style={{ left: "25%" }}
        />
        <Handle
          type="source"
          position={Position.Bottom}
          id="bottom-2"
          style={{ left: "50%" }}
        />
        <Handle
          type="source"
          position={Position.Bottom}
          id="bottom-3"
          style={{ left: "75%" }}
        />

        <Handle
          type="source"
          position={Position.Left}
          id="left-1"
          style={{ top: "25%" }}
        />
        <Handle
          type="source"
          position={Position.Left}
          id="left-2"
          style={{ top: "50%" }}
        />
        <Handle
          type="source"
          position={Position.Left}
          id="left-3"
          style={{ top: "75%" }}
        />
      </>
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
      return (
        <>
          <div className="lifeline-head">
            {stereo && <div className="uml-stereotype">{stereo}</div>}
            <div className="uml-name">
              :{element?.name ?? presentation.custom_title ?? "Object"}
            </div>
          </div>
          <div className="lifeline-stem" />
        </>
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
    if (kind === "table") {
      const physName = element?.name ?? presentation.custom_title ?? "table";
      const logName = element?.logical_name || physName;
      const headerTitle = erDisplayMode === "logical" ? logName : physName;
      const headerSub =
        erDisplayMode === "both" && logName !== physName ? logName : "";
      const cols = element?.columns ?? [];
      return (
        <>
          <div className="uml-box-header">
            <div className="uml-stereotype">«table»</div>
            <div className="uml-name">{headerTitle}</div>
            {headerSub && <div className="uml-sub-label">{headerSub}</div>}
          </div>
          {presentation.view.show_attributes && (
            <div className="uml-compartment">
              {cols.length === 0 ? (
                <div className="uml-member-empty">(无字段)</div>
              ) : (
                cols.map((c, idx) => {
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
                          {c.not_null && (
                            <span className="er-badge er-nn">NN</span>
                          )}
                          {c.unique && (
                            <span className="er-badge er-uq">UQ</span>
                          )}
                        </span>
                        <span className="er-col-name" title={colDisplay}>
                          {colDisplay}
                        </span>
                      </span>
                      <span className="er-col-type">{c.data_type}</span>
                    </div>
                  );
                })
              )}
            </div>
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
      style={boxStyle}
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
      {renderBody()}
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
