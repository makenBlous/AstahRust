/**
 * `@xyflow/react` 多态工程图元节点组件。
 *
 * 精确渲染：
 * - UML 类/接口/抽象类/服务/值对象/枚举（三隔间，支持单图 `hide_private`）
 * - IE ER 实体表（支持画布 `er_display_mode` 逻辑/物理/双名切换与 `PK`/`FK`/`NN`/`UQ` 徽标）
 * - Yourdon DFD 加工/外部实体/数据存储
 * - UseCase 参与者 Stickman / 椭圆用例 / 虚线系统边界
 * - Sequence 生命线（生命线头 + 虚线生命线）与 `alt`/`opt` 组合片段
 * - StateMachine 初始圆 `●` / 行为状态盒 / 双环终态 `◉`
 * - 右下角 `⊞` 子图下钻角标与右上角 `Coverage Lens` 需求覆盖透视角标
 */

import { useState, type DragEvent } from "react";
import { Handle, Position, type Node, type NodeProps } from "@xyflow/react";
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
  if (nt === "state-init" || nt === "initial-state" || nt === "initial-node")
    return "initial-state";
  if (nt === "state-final" || nt === "final-state" || nt === "final-node")
    return "final-state";
  if (nt === "table") return "table";
  if (nt === "actor") return "actor";
  if (nt === "lifeline") return "lifeline";
  if (nt === "state") return "state";
  if (element?.kind === "table") return "table";
  if (element?.kind === "actor") return "actor";
  if (element?.kind === "use_case") return "use-case";
  if (element?.kind === "system_boundary") return "system-boundary";
  if (element?.kind === "process") return "process";
  if (element?.kind === "external_entity") return "external-entity";
  if (element?.kind === "data_store") return "data-store";
  if (element?.kind === "state") return "state";
  if (element?.kind === "initial_state" || element?.kind === "initial_node")
    return "initial-state";
  if (element?.kind === "final_state" || element?.kind === "final_node")
    return "final-state";
  if (element?.kind === "lifeline") return "lifeline";
  if (element?.kind === "combined_fragment") return "combined-fragment";
  return nt || "class";
}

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
  } = data;

  const [dragOverReq, setDragOverReq] = useState(false);

  const kind = normalizeNodeType(presentation.node_type, element);
  const tint = presentation.view.color_token || "default";
  const isOrphanWithLens =
    coverageLens && element !== null && element.requirement_ids.length === 0;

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

  const isAutoHeight = kind === "class" || kind === "interface" || kind === "service" || kind === "enum" || kind === "abstract-class" || kind === "value-object" || kind === "table" || kind === "state";

  const boxStyle: React.CSSProperties = {
    width: presentation.w,
    ...(isAutoHeight
      ? { minHeight: presentation.h }
      : { height: presentation.h }),
    ...(dragOverReq
      ? {
          outline: "2px solid var(--accent)",
          outlineOffset: 3,
        }
      : {}),
  };

  const renderCoverageBadge = () => {
    if (!coverageLens || !element) return null;
    if (
      element.kind === "note" ||
      element.kind === "text" ||
      element.kind === "system_boundary" ||
      element.kind === "combined_fragment" ||
      element.kind === "initial_state" ||
      element.kind === "final_state"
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

    // 默认 UML Class / Interface / AbstractClass / Service / ValueObject / Enum / Note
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
      <Handle type="target" position={Position.Top} id="t-top" />
      <Handle type="target" position={Position.Left} id="t-left" />
      <Handle type="source" position={Position.Bottom} id="s-bottom" />
      <Handle type="source" position={Position.Right} id="s-right" />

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
