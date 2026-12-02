/**
 * 右侧全高上下文多态检查器（272px）：
 * - 需求模式：`[规格定义 | 动名词拆解 | 溯源与落点]`
 * - 模型模式：`[语义属性 | 图元视图 | 关联需求]`
 *
 * 所有编辑操作均通过 `applySessionBatch` 原子提交至 Rust 后端，支持跨图实时同步与事务回滚。
 */

import { useEffect, useState } from "react";
import { parseMemberDsl } from "../api/tauriClient";
import {
  BUILTIN_REQ_VIEW_ID,
  buildElementDiagramIndex,
  buildNodeViewUpdateOp,
  buildProvisionOoadMemberOp,
  buildQuickEditAddMemberOp,
  buildToggleRequirementBindingOp,
  buildUpsertElementOp,
  buildUpsertRequirementOp,
  formatInlineBilingualName,
  hasReversedLayer,
  isReversedCoreKind,
  isReversedElement,
  normalizeInspectorTab,
  resolveInspectorMode,
  type CanvasLensMode,
  type InspectorTabKey,
} from "../store/workbenchHelpers";
import type {
  ArchitectureGapReport,
  BatchOp,
  DiagramDocument,
  EdgeRouteStyle,
  ErCardinality,
  ErDisplayMode,
  NamingMode,
  NodePresentation,
  PackageNode,
  ProjectDocument,
  RelationEnd,
  RelationKind,
  RequirementCategory,
  RequirementPriority,
  RequirementSpec,
  SemanticElement,
  TraceabilityReport,
  WorkbenchSelection,
} from "../types/model";
import { Icon } from "./Icon";

export interface RightInspectorProps {
  hidden: boolean;
  project: ProjectDocument;
  traceability: TraceabilityReport;
  gapReport: ArchitectureGapReport;
  activeTabId: string;
  activeDiagram: DiagramDocument | null;
  selection: WorkbenchSelection;
  lensMode: CanvasLensMode;
  namingMode: NamingMode;
  busy: boolean;
  onChangeLensMode: (mode: CanvasLensMode) => void;
  onExplicitErDisplayMode?: (diagramId: string) => void;
  onSelectRequirement: (reqId: string) => void;
  onJumpToDiagram: (diagramId: string, elementId?: string | null) => void;
  onJumpToReqClause: (clauseId: string) => void;
  onCommitBatch: (summary: string, ops: BatchOp[]) => Promise<void>;
  onPromoteShadow?: (reversedElementIds: string[]) => Promise<void>;
  onNotify: (msg: string) => void;
}

const COLOR_SWATCHES = [
  { key: "", label: "默认", bg: "var(--node-bg)", border: "var(--node-border)" },
  { key: "blue", label: "蓝", bg: "var(--tint-blue-bg)", border: "var(--tint-blue-border)" },
  { key: "emerald", label: "绿", bg: "var(--tint-emerald-bg)", border: "var(--tint-emerald-border)" },
  { key: "amber", label: "琥珀", bg: "var(--tint-amber-bg)", border: "var(--tint-amber-border)" },
  { key: "violet", label: "紫", bg: "var(--tint-violet-bg)", border: "var(--tint-violet-border)" },
];

/** 保留并透传灰盒契约与双空间桥接字段的元素更新事务构造器 */
function buildElementUpsertWithContracts(
  element: SemanticElement,
  patch: Partial<Omit<SemanticElement, "id" | "tags">>
): BatchOp {
  return buildUpsertElementOp(element, patch);
}

export function RightInspector({
  hidden,
  project,
  traceability,
  gapReport,
  activeTabId,
  activeDiagram,
  selection,
  lensMode,
  namingMode,
  busy,
  onChangeLensMode,
  onExplicitErDisplayMode,
  onSelectRequirement,
  onJumpToDiagram,
  onJumpToReqClause,
  onCommitBatch,
  onPromoteShadow,
  onNotify,
}: RightInspectorProps) {
  const [collapsed, setCollapsed] = useState(false);
  const [rawTab, setRawTab] = useState<InspectorTabKey>("spec");

  const modeInfo = resolveInspectorMode(activeTabId, selection);
  const activeTab = normalizeInspectorTab(modeInfo.mode, rawTab);

  // 本地受控表单草稿（在失焦/点击提交时原子推送至后端）
  const [reqTitle, setReqTitle] = useState("");
  const [reqDesc, setReqDesc] = useState("");
  const [ooadTerm, setOoadTerm] = useState("");
  const [ooadDsl, setOoadDsl] = useState("");
  const [ooadKind, setOoadKind] = useState<"method" | "attribute">("method");
  const [ooadTargetElId, setOoadTargetElId] = useState("");

  const [elName, setElName] = useState("");
  const [elLogicalName, setElLogicalName] = useState("");
  const [elCode, setElCode] = useState("");
  const [elStereo, setElStereo] = useState("");
  const [elDesc, setElDesc] = useState("");
  const [elSourcePath, setElSourcePath] = useState("");
  const [memberDslInput, setMemberDslInput] = useState("");

  const [edgeLabel, setEdgeLabel] = useState("");
  const [edgeLogicalName, setEdgeLogicalName] = useState("");
  const [edgeStereotype, setEdgeStereotype] = useState("");
  const [edgeSrcRole, setEdgeSrcRole] = useState("");
  const [edgeSrcMult, setEdgeSrcMult] = useState("");
  const [edgeTgtRole, setEdgeTgtRole] = useState("");
  const [edgeTgtMult, setEdgeTgtMult] = useState("");
  const [seqYOffsetInput, setSeqYOffsetInput] = useState("140");

  const elemDiagIndex = buildElementDiagramIndex(project);
  const traceRowMap = new Map(
    traceability.rows.map((r) => [r.requirement_id, r] as const)
  );

  // 解析当前选中的需求 / 原始条款 / 节点 / 元素 / 边
  const selectedReq: RequirementSpec | null =
    selection.type === "requirement"
      ? (project.requirements[selection.requirementId] ?? null)
      : modeInfo.mode === "requirement" && selection.type !== "source"
        ? (Object.values(project.requirements)[0] ?? null)
        : null;

  const selectedClause =
    selection.type === "source"
      ? (project.source_documents[selection.sourceDocId]?.clauses.find(
          (c) => c.id === selection.clauseId
        ) ?? null)
      : null;

  const selectedNode: NodePresentation | null =
    selection.type === "node" && activeDiagram
      ? (activeDiagram.nodes.find((n) => n.id === selection.nodeId) ?? null)
      : null;

  const selectedEdge =
    selection.type === "edge" && activeDiagram
      ? (activeDiagram.edges.find((e) => e.id === selection.edgeId) ?? null)
      : null;

  const selectedRelation =
    selectedEdge?.relation_id
      ? (project.relations[selectedEdge.relation_id] ?? null)
      : null;

  const selectedElementId =
    selection.type === "node"
      ? selection.elementId
      : selection.type === "element"
        ? selection.elementId
        : null;

  const selectedElement: SemanticElement | null = selectedElementId
    ? (project.elements[selectedElementId] ?? null)
    : null;

  const selectedPackage: PackageNode | null =
    selection.type === "package"
      ? (project.packages.find((p) => p.id === selection.packageId) ?? null)
      : null;

  const activeDiagramOwnerPackage: PackageNode | null =
    activeDiagram?.owner_package_id
      ? (project.packages.find((p) => p.id === activeDiagram.owner_package_id) ?? null)
      : null;
  const targetableElements = Object.values(project.elements).filter(
    (e) =>
      e.kind === "class" ||
      e.kind === "service" ||
      e.kind === "interface" ||
      e.kind === "table" ||
      e.kind === "er_entity"
  );

  useEffect(() => {
    if (selectedReq) {
      setReqTitle(selectedReq.title);
      setReqDesc(selectedReq.description);
    }
  }, [selectedReq?.id, selectedReq?.title, selectedReq?.description]);

  useEffect(() => {
    if (!ooadTargetElId && targetableElements[0]) {
      setOoadTargetElId(targetableElements[0].id);
    }
  }, [targetableElements, ooadTargetElId]);

  const elStereoJoined = selectedElement?.stereotypes.join(", ") ?? "";
  useEffect(() => {
    if (selectedElement) {
      setElName(selectedElement.name);
      setElLogicalName(selectedElement.logical_name ?? "");
      setElCode(selectedElement.code ?? "");
      setElStereo(selectedElement.stereotypes.join(", "));
      setElDesc(selectedElement.description);
      setElSourcePath(selectedElement.source_path ?? "");
      setMemberDslInput("");
    }
  }, [
    selectedElement?.id,
    selectedElement?.name,
    selectedElement?.logical_name,
    selectedElement?.code,
    elStereoJoined,
    selectedElement?.description,
    selectedElement?.source_path,
  ]);

  useEffect(() => {
    if (selectedEdge) {
      setEdgeLabel(selectedRelation?.name ?? selectedEdge.label);
      setEdgeLogicalName(selectedRelation?.logical_name ?? "");
      setEdgeStereotype(selectedRelation?.stereotype ?? "");
      setEdgeSrcRole(selectedRelation?.source_end.role ?? "");
      setEdgeSrcMult(selectedRelation?.source_end.multiplicity ?? "");
      setEdgeTgtRole(selectedRelation?.target_end.role ?? "");
      setEdgeTgtMult(selectedRelation?.target_end.multiplicity ?? "");
      setSeqYOffsetInput(String(selectedEdge.y_offset ?? 140));
    }
  }, [
    selectedEdge?.id,
    selectedEdge?.label,
    selectedEdge?.y_offset,
    selectedRelation?.id,
    selectedRelation?.name,
    selectedRelation?.logical_name,
    selectedRelation?.stereotype,
    selectedRelation?.source_end.role,
    selectedRelation?.source_end.multiplicity,
    selectedRelation?.target_end.role,
    selectedRelation?.target_end.multiplicity,
  ]);

  const renderRequirementInspector = () => {
    if (!selectedReq && selectedClause) {
      const splitReqs = Object.values(project.requirements).filter((r) =>
        r.source_clause_ids.includes(selectedClause.id)
      );
      return (
        <>
          <div className="req-card">
            <div className="req-doc-meta">
              {selectedClause.code}{" "}
              {selectedClause.section ? `· ${selectedClause.section}` : ""}
            </div>
            <div className="req-quote">{selectedClause.text}</div>
            <div
              style={{
                fontSize: 11,
                color: "var(--text-secondary)",
                marginTop: 6,
              }}
            >
              {splitReqs.length > 0
                ? `已拆解出 ${splitReqs.length} 项专业需求，点击下方卡片进入编辑：`
                : "该原话尚未拆解为专业需求。"}
            </div>
          </div>
          {splitReqs.map((r) => (
            <div
              key={r.id}
              className="req-check-item"
              onClick={() => onSelectRequirement(r.id)}
            >
              <div style={{ minWidth: 0, flex: 1 }}>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                  }}
                >
                  <span className="req-code-badge">{r.code}</span>
                  <span
                    className={`status-pill ${r.status === "confirmed" ? "ok" : "warn"}`}
                  >
                    {r.status === "confirmed" ? "✓ 已确认" : "❓ 待确认"}
                  </span>
                </div>
                <div style={{ fontWeight: 600, marginTop: 3 }}>{r.title}</div>
              </div>
            </div>
          ))}
        </>
      );
    }

    if (!selectedReq) {
      return (
        <div style={{ color: "var(--text-muted)", padding: "12px 2px" }}>
          当前项目暂无需求条目，请在「📄 项目需求」导入或拆解需求。
        </div>
      );
    }

    const row = traceRowMap.get(selectedReq.id);

    if (activeTab === "spec") {
      return (
        <>
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              marginBottom: 8,
            }}
          >
            <span className="req-code-badge">{selectedReq.code}</span>
            <span
              className={`status-pill ${selectedReq.status === "confirmed" ? "ok" : "warn"}`}
            >
              {selectedReq.status === "confirmed" ? "✓ 已确认" : "❓ 待确认细节"}
            </span>
          </div>

          <div className="field-group">
            <label className="field-label">需求标题</label>
            <input
              className="field-input"
              value={reqTitle}
              onChange={(e) => setReqTitle(e.target.value)}
              onBlur={() => {
                if (reqTitle.trim() && reqTitle !== selectedReq.title) {
                  void onCommitBatch(`更新需求 ${selectedReq.code} 标题`, [
                    buildUpsertRequirementOp(selectedReq, {
                      title: reqTitle.trim(),
                    }),
                  ]);
                }
              }}
            />
          </div>

          <div className="field-row-2">
            <div>
              <label className="field-label">需求类型</label>
              <select
                className="field-select"
                value={selectedReq.category}
                onChange={(e) =>
                  void onCommitBatch(`更新需求 ${selectedReq.code} 类型`, [
                    buildUpsertRequirementOp(selectedReq, {
                      category: e.target.value as RequirementCategory,
                    }),
                  ])
                }
              >
                <option value="functional">FR 功能需求</option>
                <option value="business_rule">BR 业务规则</option>
                <option value="non_functional">NFR 性能质量</option>
                <option value="goal">Goal 业务目标</option>
              </select>
            </div>
            <div>
              <label className="field-label">优先级</label>
              <select
                className="field-select"
                value={selectedReq.priority}
                onChange={(e) =>
                  void onCommitBatch(`更新需求 ${selectedReq.code} 优先级`, [
                    buildUpsertRequirementOp(selectedReq, {
                      priority: e.target.value as RequirementPriority,
                    }),
                  ])
                }
              >
                <option value="P0">P0 (核心)</option>
                <option value="P1">P1 (重要)</option>
                <option value="P2">P2 (一般)</option>
              </select>
            </div>
          </div>

          <div className="field-group">
            <label className="field-label">规格描述</label>
            <textarea
              className="field-textarea"
              value={reqDesc}
              onChange={(e) => setReqDesc(e.target.value)}
              onBlur={() => {
                if (reqDesc !== selectedReq.description) {
                  void onCommitBatch(`更新需求 ${selectedReq.code} 描述`, [
                    buildUpsertRequirementOp(selectedReq, {
                      description: reqDesc,
                    }),
                  ]);
                }
              }}
            />
          </div>

          {selectedReq.status !== "confirmed" && (
            <div
              className="req-card"
              style={{
                borderColor: "var(--tint-amber-border)",
                background: "var(--tint-amber-bg)",
              }}
            >
              <div
                style={{
                  fontSize: 11,
                  fontWeight: 600,
                  color: "var(--status-warn)",
                  marginBottom: 4,
                }}
              >
                💡 待确认细节
              </div>
              <div
                style={{
                  fontSize: 11,
                  color: "var(--text-secondary)",
                  marginBottom: 8,
                }}
              >
                {selectedReq.gap_note || "需业务方拍板确认后正式纳入基线"}
              </div>
              <button
                className="tx-action-btn primary"
                disabled={busy}
                style={{ width: "100%" }}
                onClick={() =>
                  void onCommitBatch(`确认采纳 ${selectedReq.code}`, [
                    {
                      op: "confirm_requirement",
                      id: selectedReq.id,
                      resolved_note: selectedReq.gap_note ?? "已确认采纳",
                    },
                  ])
                }
              >
                ✓ 确认采纳此规则
              </button>
            </div>
          )}

          {selectedReq.acceptance_criteria.length > 0 && (
            <>
              <div className="field-label" style={{ marginTop: 8 }}>
                验收标准 ({row?.ac_verified ?? 0}/{row?.ac_total ?? selectedReq.acceptance_criteria.length})
              </div>
              {selectedReq.acceptance_criteria.map((ac) => {
                const verified =
                  ac.verified_by_element_ids.length > 0 ||
                  ac.verified_by_relation_ids.length > 0;
                return (
                  <div
                    key={ac.id}
                    className="req-card"
                    style={{ padding: "6px 8px", marginBottom: 5 }}
                  >
                    <div
                      style={{
                        display: "flex",
                        alignItems: "center",
                        justifyContent: "space-between",
                        marginBottom: 2,
                      }}
                    >
                      <strong
                        style={{ fontFamily: "var(--font-mono)", fontSize: 10 }}
                      >
                        {ac.code}
                      </strong>
                      <span
                        className={`status-pill ${verified ? "ok" : "muted"}`}
                      >
                        {verified ? "✓ 已印证" : "○ 待印证"}
                      </span>
                    </div>
                    <div style={{ fontSize: 11, color: "var(--text-secondary)" }}>
                      {ac.description}
                    </div>
                  </div>
                );
              })}
            </>
          )}
        </>
      );
    }

    if (activeTab === "ooad") {
      const ooad = selectedReq.ooad;
      const missingList = row?.missing_ooad_members ?? [];

      return (
        <>
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              marginBottom: 7,
            }}
          >
            <span className="req-code-badge">{selectedReq.code}</span>
            <span style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
              OOAD 动名词五维拆解
            </span>
          </div>

          <div className="ooad-group-card">
            <div className="ooad-group-head">
              <span>🟦 对象 (名词 ➔ 类/表)</span>
              <span className="ref-badge">{ooad.objects.length}</span>
            </div>
            {ooad.objects.length === 0 ? (
              <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                暂无识别对象
              </div>
            ) : (
              ooad.objects.map((obj, idx) => {
                const el = obj.element_id
                  ? project.elements[obj.element_id]
                  : null;
                const refs = el ? (elemDiagIndex[el.id] ?? []) : [];
                return (
                  <div key={idx} className="ooad-ins-item">
                    <div className="ooad-ins-top">
                      <strong>
                        {obj.term} ➔ {obj.target}
                      </strong>
                      <span className={`status-pill ${el ? "ok" : "warn"}`}>
                        {el ? "✓ 已建" : "未建"}
                      </span>
                    </div>
                    <div
                      style={{
                        display: "flex",
                        justifyContent: "space-between",
                        alignItems: "center",
                      }}
                    >
                      <span className="ooad-dsl-code">{obj.kind}</span>
                      {el && refs[0] && (
                        <button
                          className="qe-btn"
                          onClick={() => onJumpToDiagram(refs[0], el.id)}
                        >
                          定位画布
                        </button>
                      )}
                    </div>
                  </div>
                );
              })
            )}
          </div>

          <div className="ooad-group-card">
            <div className="ooad-group-head">
              <span>🟣 行为 (动词 ➔ 方法)</span>
              <span className="ref-badge">{ooad.behaviors.length}</span>
            </div>
            {ooad.behaviors.length === 0 ? (
              <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                暂无识别行为
              </div>
            ) : (
              ooad.behaviors.map((beh, idx) => {
                const missing = missingList.find(
                  (m) => m.kind === beh.kind && m.member_name === beh.member_name
                );
                const targetId =
                  missing?.target_element_id ?? beh.target_element_id;
                return (
                  <div key={idx} className="ooad-ins-item">
                    <div className="ooad-ins-top">
                      <strong>{beh.term}</strong>
                      <span
                        className={`status-pill ${missing ? "warn" : "ok"}`}
                      >
                        {missing ? "缺成员" : "✓ 已落地"}
                      </span>
                    </div>
                    <div className="ooad-dsl-code">{beh.member_dsl}</div>
                    {missing && targetId && (
                      <div style={{ display: "flex", justifyContent: "flex-end" }}>
                        <button
                          className="ooad-prov-btn"
                          disabled={busy}
                          onClick={() =>
                            void onCommitBatch(`补建行为 ${beh.member_dsl}`, [
                              buildProvisionOoadMemberOp(
                                selectedReq.id,
                                targetId,
                                beh.kind,
                                beh.member_dsl
                              ),
                            ])
                          }
                        >
                          + 补建到类
                        </button>
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>

          <div className="ooad-group-card">
            <div className="ooad-group-head">
              <span>🟩 属性 (数据项 ➔ 属性/字段)</span>
              <span className="ref-badge">{ooad.attributes.length}</span>
            </div>
            {ooad.attributes.length === 0 ? (
              <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                暂无识别属性
              </div>
            ) : (
              ooad.attributes.map((attr, idx) => {
                const missing = missingList.find(
                  (m) =>
                    m.kind === attr.kind && m.member_name === attr.member_name
                );
                const targetId =
                  missing?.target_element_id ?? attr.target_element_id;
                return (
                  <div key={idx} className="ooad-ins-item">
                    <div className="ooad-ins-top">
                      <strong>{attr.term}</strong>
                      <span
                        className={`status-pill ${missing ? "warn" : "ok"}`}
                      >
                        {missing ? "缺成员" : "✓ 已落地"}
                      </span>
                    </div>
                    <div className="ooad-dsl-code">{attr.member_dsl}</div>
                    {missing && targetId && (
                      <div style={{ display: "flex", justifyContent: "flex-end" }}>
                        <button
                          className="ooad-prov-btn"
                          disabled={busy}
                          onClick={() =>
                            void onCommitBatch(`补建属性 ${attr.member_dsl}`, [
                              buildProvisionOoadMemberOp(
                                selectedReq.id,
                                targetId,
                                attr.kind,
                                attr.member_dsl
                              ),
                            ])
                          }
                        >
                          + 补建到类
                        </button>
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>

          {/* 快捷调用 ProvisionOoadMember */}
          {targetableElements.length > 0 && (
            <div
              className="ooad-group-card"
              style={{ borderStyle: "dashed" }}
            >
              <div className="field-label">+ 补建并绑定 OOAD 成员</div>
              <div className="field-group">
                <select
                  className="field-select"
                  value={ooadKind}
                  onChange={(e) =>
                    setOoadKind(e.target.value as "method" | "attribute")
                  }
                >
                  <option value="method">行为 ➔ 类方法 (+ fn(): Type)</option>
                  <option value="attribute">属性 ➔ 类属性 (- field: Type)</option>
                </select>
              </div>
              <div className="field-group">
                <input
                  className="field-input"
                  value={ooadTerm}
                  onChange={(e) => setOoadTerm(e.target.value)}
                  placeholder="中文词条（如：核销优惠券）"
                />
              </div>
              <div className="field-group">
                <input
                  className="field-input"
                  value={ooadDsl}
                  onChange={(e) => setOoadDsl(e.target.value)}
                  placeholder={
                    ooadKind === "method"
                      ? "+ redeemCoupon(code: String): boolean"
                      : "- couponCode: String"
                  }
                />
              </div>
              <div className="field-group">
                <select
                  className="field-select"
                  value={ooadTargetElId}
                  onChange={(e) => setOoadTargetElId(e.target.value)}
                >
                  {targetableElements.map((te) => (
                    <option key={te.id} value={te.id}>
                      载体: {formatInlineBilingualName(te.name, te.logical_name, namingMode)}
                    </option>
                  ))}
                </select>
              </div>
              <button
                className="tx-action-btn primary"
                style={{ width: "100%" }}
                disabled={busy || !ooadDsl.trim() || !ooadTargetElId}
                onClick={async () => {
                  await onCommitBatch(
                    `补建 OOAD 成员 ${ooadTerm || ooadDsl}`,
                    [
                      buildProvisionOoadMemberOp(
                        selectedReq.id,
                        ooadTargetElId,
                        ooadKind,
                        ooadDsl.trim()
                      ),
                    ]
                  );
                  setOoadTerm("");
                  setOoadDsl("");
                }}
              >
                + 补建并绑定需求
              </button>
            </div>
          )}
        </>
      );
    }

    // Tab 3: trace 溯源与落点
    const allClauses = Object.values(project.source_documents).flatMap((doc) =>
      doc.clauses.map((c) => ({ docTitle: doc.title, clause: c }))
    );
    const linkedClauses = allClauses.filter((item) =>
      selectedReq.source_clause_ids.includes(item.clause.id)
    );
    const candidateElems = Object.values(project.elements)
      .filter(
        (e) =>
          e.kind !== "note" &&
          e.kind !== "system_boundary" &&
          e.kind !== "combined_fragment"
      )
      .sort((a, b) => {
        const aIn = a.requirement_ids.includes(selectedReq.id) ? 0 : 1;
        const bIn = b.requirement_ids.includes(selectedReq.id) ? 0 : 1;
        return aIn - bIn;
      });

    return (
      <>
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            marginBottom: 6,
          }}
        >
          <span className="req-code-badge">{selectedReq.code}</span>
          <button
            className="qe-btn"
            onClick={() => {
              if (selectedReq.source_clause_ids[0]) {
                onJumpToReqClause(selectedReq.source_clause_ids[0]);
              }
            }}
          >
            前往需求原文视图
          </button>
        </div>

        <div className="field-label">
          关联原始条款 ({linkedClauses.length})
        </div>
        {linkedClauses.length === 0 ? (
          <div
            style={{
              fontSize: 11,
              color: "var(--text-muted)",
              marginBottom: 8,
            }}
          >
            暂无关联原文条款
          </div>
        ) : (
          linkedClauses.map(({ docTitle, clause }) => (
            <div
              key={clause.id}
              className="req-card"
              style={{ cursor: "pointer" }}
              onClick={() => onJumpToReqClause(clause.id)}
            >
              <div className="req-doc-meta">
                {clause.code} · {docTitle}
              </div>
              <div className="req-quote">{clause.text}</div>
            </div>
          ))
        )}

        <div className="field-label" style={{ marginTop: 8 }}>
          设计落点元素（勾选建立/解除绑定）
        </div>
        {candidateElems.map((elem) => {
          const checked = elem.requirement_ids.includes(selectedReq.id);
          const refs = elemDiagIndex[elem.id] ?? [];
          return (
            <label
              key={elem.id}
              className={`req-check-item${checked ? " checked" : ""}`}
            >
              <input
                type="checkbox"
                checked={checked}
                onChange={() =>
                  void onCommitBatch(
                    `${checked ? "解绑" : "绑定"} ${selectedReq.code} 与 ${elem.name}`,
                    [buildToggleRequirementBindingOp(elem, selectedReq.id)]
                  )
                }
                style={{ marginTop: 2 }}
              />
              <div style={{ minWidth: 0, flex: 1 }}>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 4,
                  }}
                >
                  <span
                    style={{
                      fontSize: 11,
                      fontWeight: 600,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {formatInlineBilingualName(
                      elem.name,
                      elem.logical_name,
                      namingMode
                    )}
                  </span>
                  {refs.length > 0 ? (
                    <button
                      className="qe-btn"
                      style={{ height: 17, padding: "0 5px", fontSize: 9.5 }}
                      onClick={(ev) => {
                        ev.preventDefault();
                        onJumpToDiagram(refs[0], elem.id);
                      }}
                    >
                      定位
                    </button>
                  ) : (
                    <span className="ref-badge zero">×0</span>
                  )}
                </div>
                <div style={{ fontSize: 10, color: "var(--text-muted)" }}>
                  {elem.stereotypes[0] || elem.kind}
                </div>
              </div>
            </label>
          );
        })}
      </>
    );
  };

  const renderModelInspector = () => {
    if (activeTab === "properties") {
      // 1) 连线属性编辑
      if (selectedEdge && activeDiagram) {
        const relKinds: RelationKind[] =
          activeDiagram.kind === "entity-relationship"
            ? [
                "er-link",
                "er-identifying",
                "er-non-identifying",
                "er-many-to-many",
                "er-subtype",
                "note-link",
              ]
            : activeDiagram.kind === "state-machine"
              ? ["transition", "note-link"]
              : activeDiagram.kind === "data-flow"
                ? ["data-flow", "control-flow", "note-link"]
                : activeDiagram.kind === "activity" ||
                    activeDiagram.kind === "flowchart"
                  ? ["control-flow", "data-flow", "note-link"]
                  : activeDiagram.kind === "requirement"
                    ? ["derive", "satisfy", "verify", "trace", "dependency", "note-link"]
                    : activeDiagram.kind === "sequence" ||
                        activeDiagram.kind === "communication" ||
                        activeDiagram.kind === "timing"
                      ? ["sync-message", "async-message", "return-message", "note-link"]
                      : [
                          "association",
                          "generalization",
                          "realization",
                          "composition",
                          "aggregation",
                          "dependency",
                          "include",
                          "extend",
                          "trace",
                          "note-link",
                        ];

        const commitRelationPatch = (
          summary: string,
          patch: Partial<{
            kind: RelationKind;
            name: string;
            logical_name: string | null;
            stereotype: string | null;
            source_end: RelationEnd;
            target_end: RelationEnd;
          }>
        ) => {
          if (!selectedRelation) return;
          void onCommitBatch(summary, [
            {
              op: "upsert_relation",
              id: selectedRelation.id,
              kind: patch.kind ?? selectedRelation.kind,
              name: patch.name ?? selectedRelation.name,
              logical_name:
                patch.logical_name !== undefined
                  ? patch.logical_name
                  : (selectedRelation.logical_name ?? null),
              source_id: selectedRelation.source_id,
              target_id: selectedRelation.target_id,
              stereotype:
                patch.stereotype !== undefined
                  ? patch.stereotype
                  : (selectedRelation.stereotype ?? null),
              guard: selectedRelation.guard ?? null,
              effect: selectedRelation.effect ?? null,
              source_end: patch.source_end ?? selectedRelation.source_end,
              target_end: patch.target_end ?? selectedRelation.target_end,
            },
          ]);
        };

        const isTargetNavigable =
          selectedRelation?.target_end.navigable ??
          selectedEdge.kind !== "association";

        return (
          <>
            <div
              className="field-label"
              style={{ color: "var(--accent-text)", marginBottom: 8 }}
            >
              关系与连线属性检查器
            </div>
            <div className="field-group">
              <label className="field-label">
                {selectedRelation ? "物理名称 (英文)" : "连线标签"}
              </label>
              <input
                className="field-input"
                value={edgeLabel}
                onChange={(e) => setEdgeLabel(e.target.value)}
                onBlur={() => {
                  const baseTarget = selectedRelation
                    ? selectedRelation.name
                    : selectedEdge.label;
                  if (edgeLabel !== baseTarget) {
                    const ops: BatchOp[] = [
                      {
                        op: "update_edge_presentation",
                        diagram_id: activeDiagram.id,
                        edge_id: selectedEdge.id,
                        label: edgeLabel,
                      },
                    ];
                    if (selectedRelation) {
                      ops.push({
                        op: "upsert_relation",
                        id: selectedRelation.id,
                        kind: selectedRelation.kind,
                        name: edgeLabel,
                        logical_name: selectedRelation.logical_name ?? null,
                        source_id: selectedRelation.source_id,
                        target_id: selectedRelation.target_id,
                        stereotype: selectedRelation.stereotype ?? null,
                        guard: selectedRelation.guard ?? null,
                        effect: selectedRelation.effect ?? null,
                        source_end: selectedRelation.source_end,
                        target_end: selectedRelation.target_end,
                      });
                    }
                    void onCommitBatch("更新连线物理名称", ops);
                  }
                }}
              />
            </div>

            {selectedRelation && (
              <div className="field-group">
                <label className="field-label">逻辑名称 (中文)</label>
                <input
                  className="field-input"
                  value={edgeLogicalName}
                  onChange={(e) => setEdgeLogicalName(e.target.value)}
                  placeholder="输入中文逻辑关系名..."
                  onBlur={() => {
                    const nextLog = edgeLogicalName.trim() || null;
                    if (nextLog !== (selectedRelation.logical_name ?? null)) {
                      commitRelationPatch("更新关系逻辑名称", {
                        logical_name: nextLog,
                      });
                    }
                  }}
                />
              </div>
            )}

            <div className="field-row-2">
              <div>
                <label className="field-label">关系类型</label>
                <select
                  className="field-select"
                  value={selectedEdge.kind}
                  onChange={(e) => {
                    const nextKind = e.target.value as RelationKind;
                    void onCommitBatch(`修改关系类型为 ${nextKind}`, [
                      {
                        op: "update_edge_presentation",
                        diagram_id: activeDiagram.id,
                        edge_id: selectedEdge.id,
                        kind: nextKind,
                      },
                    ]);
                  }}
                >
                  {!relKinds.includes(selectedEdge.kind) && (
                    <option value={selectedEdge.kind}>{selectedEdge.kind}</option>
                  )}
                  {relKinds.map((k) => (
                    <option key={k} value={k}>
                      {k}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="field-label">路由线型</label>
                <select
                  className="field-select"
                  value={selectedEdge.style}
                  onChange={(e) =>
                    void onCommitBatch("修改连线路由样式", [
                      {
                        op: "update_edge_presentation",
                        diagram_id: activeDiagram.id,
                        edge_id: selectedEdge.id,
                        style: e.target.value as EdgeRouteStyle,
                      },
                    ])
                  }
                >
                  <option value="orthogonal">正交折线</option>
                  <option value="straight">直线</option>
                </select>
              </div>
            </div>

            {selectedRelation && (
              <>
                <div className="field-group">
                  <label className="field-label">构造型 (Stereotype)</label>
                  <input
                    className="field-input"
                    value={edgeStereotype}
                    onChange={(e) => setEdgeStereotype(e.target.value)}
                    placeholder="如 «use», «bind», «include»"
                    onBlur={() => {
                      const nextStereo = edgeStereotype.trim() || null;
                      if (nextStereo !== (selectedRelation.stereotype ?? null)) {
                        commitRelationPatch("更新关系构造型", {
                          stereotype: nextStereo,
                        });
                      }
                    }}
                  />
                </div>

                <label
                  className="toggle-row"
                  style={{ cursor: "pointer", marginBottom: 8 }}
                >
                  <span>目标端导航箭头 (Navigable)</span>
                  <input
                    type="checkbox"
                    checked={isTargetNavigable}
                    onChange={(e) =>
                      commitRelationPatch("切换目标端导航箭头", {
                        target_end: {
                          ...selectedRelation.target_end,
                          navigable: e.target.checked,
                        },
                      })
                    }
                  />
                </label>

                <div className="field-row-2">
                  <div>
                    <label className="field-label">源端角色名 (Role)</label>
                    <input
                      className="field-input"
                      value={edgeSrcRole}
                      onChange={(e) => setEdgeSrcRole(e.target.value)}
                      placeholder="如 owner"
                      onBlur={() => {
                        const nextRole = edgeSrcRole.trim() || null;
                        if (nextRole !== (selectedRelation.source_end.role ?? null)) {
                          commitRelationPatch("更新源端角色名", {
                            source_end: {
                              ...selectedRelation.source_end,
                              role: nextRole,
                            },
                          });
                        }
                      }}
                    />
                  </div>
                  <div>
                    <label className="field-label">源端多重性</label>
                    <input
                      className="field-input"
                      value={edgeSrcMult}
                      onChange={(e) => setEdgeSrcMult(e.target.value)}
                      placeholder="1 / 0..1 / *"
                      onBlur={() => {
                        const nextMult = edgeSrcMult.trim() || null;
                        if (
                          nextMult !==
                          (selectedRelation.source_end.multiplicity ?? null)
                        ) {
                          commitRelationPatch("更新源端多重性", {
                            source_end: {
                              ...selectedRelation.source_end,
                              multiplicity: nextMult,
                            },
                          });
                        }
                      }}
                    />
                  </div>
                </div>

                <div className="field-row-2">
                  <div>
                    <label className="field-label">目标端角色名 (Role)</label>
                    <input
                      className="field-input"
                      value={edgeTgtRole}
                      onChange={(e) => setEdgeTgtRole(e.target.value)}
                      placeholder="如 items"
                      onBlur={() => {
                        const nextRole = edgeTgtRole.trim() || null;
                        if (nextRole !== (selectedRelation.target_end.role ?? null)) {
                          commitRelationPatch("更新目标端角色名", {
                            target_end: {
                              ...selectedRelation.target_end,
                              role: nextRole,
                            },
                          });
                        }
                      }}
                    />
                  </div>
                  <div>
                    <label className="field-label">目标端多重性</label>
                    <input
                      className="field-input"
                      value={edgeTgtMult}
                      onChange={(e) => setEdgeTgtMult(e.target.value)}
                      placeholder="0..* / 1..*"
                      onBlur={() => {
                        const nextMult = edgeTgtMult.trim() || null;
                        if (
                          nextMult !==
                          (selectedRelation.target_end.multiplicity ?? null)
                        ) {
                          commitRelationPatch("更新目标端多重性", {
                            target_end: {
                              ...selectedRelation.target_end,
                              multiplicity: nextMult,
                            },
                          });
                        }
                      }}
                    />
                  </div>
                </div>
              </>
            )}

            {activeDiagram.kind === "sequence" &&
              selectedEdge.kind !== "note-link" && (() => {
                const curY = selectedEdge.y_offset ?? 140;
                const stereoLower = (
                  selectedRelation?.stereotype ?? ""
                ).toLowerCase();
                const isCreate =
                  stereoLower === "create" ||
                  stereoLower === "«create»" ||
                  selectedEdge.label.includes("«create»");
                const isDestroy =
                  stereoLower === "destroy" ||
                  stereoLower === "«destroy»" ||
                  selectedEdge.label.includes("«destroy»");
                const activeSeqMode = isCreate
                  ? "create"
                  : isDestroy
                    ? "destroy"
                    : selectedEdge.kind;

                const commitSeqY = (nextVal: number) => {
                  const clamped = Math.max(60, Math.round(nextVal));
                  setSeqYOffsetInput(String(clamped));
                  const ops: BatchOp[] = [
                    {
                      op: "update_edge_presentation",
                      diagram_id: activeDiagram.id,
                      edge_id: selectedEdge.id,
                      y_offset: clamped,
                    },
                  ];
                  for (const nid of [
                    selectedEdge.source_node_id,
                    selectedEdge.target_node_id,
                  ]) {
                    const node = activeDiagram.nodes.find((n) => n.id === nid);
                    if (node && clamped + 72 > node.y + node.h) {
                      ops.push({
                        op: "update_node_presentation",
                        diagram_id: activeDiagram.id,
                        node_id: node.id,
                        h: Math.round(clamped + 72 - node.y),
                      });
                    }
                  }
                  void onCommitBatch("微调时序消息垂直位置", ops);
                };

                const switchSeqMsgMode = (
                  mode:
                    | "sync-message"
                    | "async-message"
                    | "return-message"
                    | "create"
                    | "destroy"
                ) => {
                  const targetKind: RelationKind =
                    mode === "async-message"
                      ? "async-message"
                      : mode === "return-message"
                        ? "return-message"
                        : "sync-message";
                  const targetStereo =
                    mode === "create"
                      ? "create"
                      : mode === "destroy"
                        ? "destroy"
                        : null;
                  const defaultLbl =
                    mode === "create"
                      ? "«create»"
                      : mode === "destroy"
                        ? "«destroy»"
                        : mode === "return-message"
                          ? "result"
                          : mode === "async-message"
                            ? "emitEvent()"
                            : "call()";
                  const isDefaultOrEmpty =
                    !selectedEdge.label ||
                    selectedEdge.label === "call()" ||
                    selectedEdge.label === "emitEvent()" ||
                    selectedEdge.label === "result" ||
                    selectedEdge.label === "«create»" ||
                    selectedEdge.label === "«destroy»";
                  const nextLabel = isDefaultOrEmpty
                    ? defaultLbl
                    : selectedEdge.label;

                  const ops: BatchOp[] = [
                    {
                      op: "update_edge_presentation",
                      diagram_id: activeDiagram.id,
                      edge_id: selectedEdge.id,
                      kind: targetKind,
                      label: nextLabel,
                    },
                  ];
                  if (selectedRelation) {
                    ops.push({
                      op: "upsert_relation",
                      id: selectedRelation.id,
                      kind: targetKind,
                      name: nextLabel,
                      source_id: selectedRelation.source_id,
                      target_id: selectedRelation.target_id,
                      stereotype: targetStereo,
                      guard: selectedRelation.guard ?? null,
                      effect: selectedRelation.effect ?? null,
                      source_end: selectedRelation.source_end,
                      target_end: selectedRelation.target_end,
                    });
                  }
                  if (
                    mode === "create" &&
                    selectedEdge.source_node_id !== selectedEdge.target_node_id
                  ) {
                    ops.push({
                      op: "update_node_presentation",
                      diagram_id: activeDiagram.id,
                      node_id: selectedEdge.target_node_id,
                      y: Math.max(30, curY - 20),
                    });
                  }
                  setEdgeLabel(nextLabel);
                  setEdgeStereotype(targetStereo ?? "");
                  void onCommitBatch(`切换时序消息为 ${mode}`, ops);
                };

                return (
                  <div className="er-panel-section">
                    <div className="er-panel-banner">时序消息编排</div>
                    <div className="field-group">
                      <label className="field-label">
                        垂直高度 y_offset (px)
                      </label>
                      <div style={{ display: "flex", gap: 4 }}>
                        <input
                          type="number"
                          min={60}
                          step={4}
                          className="field-input"
                          value={seqYOffsetInput}
                          onChange={(e) => setSeqYOffsetInput(e.target.value)}
                          onBlur={() => {
                            const parsed = Number(seqYOffsetInput);
                            if (Number.isFinite(parsed) && parsed !== curY) {
                              commitSeqY(parsed);
                            }
                          }}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") {
                              const parsed = Number(seqYOffsetInput);
                              if (Number.isFinite(parsed)) {
                                commitSeqY(parsed);
                              }
                            }
                          }}
                        />
                        <button
                          type="button"
                          className="qe-btn"
                          onClick={() => commitSeqY(curY - 12)}
                          title="上移 12px"
                        >
                          ↑12
                        </button>
                        <button
                          type="button"
                          className="qe-btn"
                          onClick={() => commitSeqY(curY + 12)}
                          title="下移 12px"
                        >
                          ↓12
                        </button>
                      </div>
                    </div>
                    <div className="field-group" style={{ marginBottom: 4 }}>
                      <label className="field-label">消息类型快捷切换</label>
                      <div className="inspector-pill-group">
                        {(
                          [
                            ["sync-message", "同步"],
                            ["async-message", "异步"],
                            ["return-message", "返回"],
                            ["create", "«create»"],
                            ["destroy", "«destroy»"],
                          ] as const
                        ).map(([mode, text]) => (
                          <button
                            key={mode}
                            type="button"
                            className={`inspector-pill-btn${
                              activeSeqMode === mode ? " active" : ""
                            }`}
                            onClick={() => switchSeqMsgMode(mode)}
                          >
                            {text}
                          </button>
                        ))}
                      </div>
                    </div>
                  </div>
                );
              })()}

            {activeDiagram.kind === "entity-relationship" &&
              selectedEdge.kind === "er-link" && (() => {
                const curCard = (selectedEdge.label || "").trim();
                const isTotal =
                  (selectedRelation?.stereotype ?? "").toLowerCase() ===
                  "total";

                const applyLinkCard = (card: string) => {
                  const nextVal = curCard === card ? "" : card;
                  setEdgeLabel(nextVal);
                  const ops: BatchOp[] = [
                    {
                      op: "update_edge_presentation",
                      diagram_id: activeDiagram.id,
                      edge_id: selectedEdge.id,
                      label: nextVal,
                    },
                  ];
                  if (selectedRelation) {
                    ops.push({
                      op: "upsert_relation",
                      id: selectedRelation.id,
                      kind: selectedRelation.kind,
                      name: nextVal,
                      source_id: selectedRelation.source_id,
                      target_id: selectedRelation.target_id,
                      stereotype: selectedRelation.stereotype ?? null,
                      guard: selectedRelation.guard ?? null,
                      effect: selectedRelation.effect ?? null,
                      source_end: selectedRelation.source_end,
                      target_end: selectedRelation.target_end,
                    });
                  }
                  void onCommitBatch(
                    nextVal ? `设置 ER 基数标签 ${nextVal}` : "清除 ER 基数标签",
                    ops
                  );
                };

                return (
                  <div className="er-panel-section">
                    <div className="er-panel-banner">ER 概念联系连线</div>
                    <div className="field-group">
                      <label className="field-label">基数标签快捷切换</label>
                      <div className="inspector-pill-group">
                        {["1", "N", "M", "1..N", "0..N"].map((tag) => (
                          <button
                            key={tag}
                            type="button"
                            className={`inspector-pill-btn${
                              curCard === tag ? " active" : ""
                            }`}
                            onClick={() => applyLinkCard(tag)}
                          >
                            {tag}
                          </button>
                        ))}
                      </div>
                    </div>
                    <div className="toggle-row" style={{ borderBottom: "none", paddingBottom: 2 }}>
                      <span>全参与（双线 total）</span>
                      <button
                        type="button"
                        disabled={!selectedRelation}
                        title={
                          selectedRelation
                            ? "切换全参与双线约束"
                            : "无关联语义关系，暂不可切换"
                        }
                        className={`switch-pill${isTotal ? " on" : ""}`}
                        onClick={() => {
                          if (!selectedRelation) return;
                          const nextStereo = isTotal ? null : "total";
                          setEdgeStereotype(nextStereo ?? "");
                          commitRelationPatch("切换 ER 全参与 (total)", {
                            stereotype: nextStereo,
                          });
                        }}
                      />
                    </div>
                  </div>
                );
              })()}

            {activeDiagram.kind === "entity-relationship" &&
              selectedRelation &&
              selectedEdge.kind !== "er-link" && (
                <div className="field-row-2">
                  <div>
                    <label className="field-label">源端基数</label>
                    <select
                      className="field-select"
                      value={selectedRelation.source_end.cardinality ?? "one"}
                      onChange={(e) =>
                        commitRelationPatch("更新 ER 源端基数", {
                          source_end: {
                            ...selectedRelation.source_end,
                            cardinality: e.target.value as ErCardinality,
                          },
                        })
                      }
                    >
                      <option value="one">1 (||)</option>
                      <option value="zero-one">0..1 (o|)</option>
                      <option value="one-many">1..* (|&lt;)</option>
                      <option value="zero-many">0..* (o&lt;)</option>
                    </select>
                  </div>
                  <div>
                    <label className="field-label">目标端基数</label>
                    <select
                      className="field-select"
                      value={
                        selectedRelation.target_end.cardinality ?? "one-many"
                      }
                      onChange={(e) =>
                        commitRelationPatch("更新 ER 目标端基数", {
                          target_end: {
                            ...selectedRelation.target_end,
                            cardinality: e.target.value as ErCardinality,
                          },
                        })
                      }
                    >
                      <option value="one">1 (||)</option>
                      <option value="zero-one">0..1 (o|)</option>
                      <option value="one-many">1..* (|&lt;)</option>
                      <option value="zero-many">0..* (o&lt;)</option>
                    </select>
                  </div>
                </div>
              )}

            <button
              className="tx-action-btn"
              style={{
                width: "100%",
                marginTop: 8,
                color: "var(--status-danger)",
              }}
              onClick={() =>
                void onCommitBatch("移除当前连线投影", [
                  {
                    op: "remove_edge_presentation",
                    diagram_id: activeDiagram.id,
                    edge_id: selectedEdge.id,
                  },
                ])
              }
            >
              从当前图移除连线
            </button>
            {selectedRelation && (
              <button
                className="tx-action-btn"
                style={{
                  width: "100%",
                  marginTop: 6,
                  color: "var(--status-danger)",
                }}
                onClick={() =>
                  void onCommitBatch("从模型库彻底删除关系", [
                    {
                      op: "delete_relation",
                      id: selectedRelation.id,
                    },
                  ])
                }
              >
                从模型库彻底删除关系
              </button>
            )}
          </>
        );
      }

      // 2) 纯图形节点（如组合片段 / 系统边界）
      if (selectedNode && !selectedElement && activeDiagram) {
        return (
          <>
            <div className="field-group">
              <label className="field-label">图形标题 / 操作符</label>
              <input
                className="field-input"
                defaultValue={selectedNode.custom_title ?? ""}
                onBlur={(e) =>
                  void onCommitBatch("更新图形标题", [
                    {
                      op: "update_node_presentation",
                      diagram_id: activeDiagram.id,
                      node_id: selectedNode.id,
                      custom_title: e.target.value,
                    },
                  ])
                }
              />
            </div>
            {selectedNode.node_type.includes("fragment") && (
              <>
                <div className="field-group">
                  <label className="field-label">条件守卫 (Guard)</label>
                  <input
                    className="field-input"
                    defaultValue={selectedNode.custom_guard ?? ""}
                    onBlur={(e) =>
                      void onCommitBatch("更新片段条件守卫", [
                        {
                          op: "update_node_presentation",
                          diagram_id: activeDiagram.id,
                          node_id: selectedNode.id,
                          custom_guard: e.target.value,
                        },
                      ])
                    }
                  />
                </div>
                <div className="field-group">
                  <label className="field-label">Else 分支说明</label>
                  <input
                    className="field-input"
                    defaultValue={selectedNode.custom_else ?? ""}
                    onBlur={(e) =>
                      void onCommitBatch("更新片段 Else 分支", [
                        {
                          op: "update_node_presentation",
                          diagram_id: activeDiagram.id,
                          node_id: selectedNode.id,
                          custom_else: e.target.value,
                        },
                      ])
                    }
                  />
                </div>
              </>
            )}
          </>
        );
      }

      // 2.5) 选中包（PackageNode）编辑视图
      if (selectedPackage) {
        return (
          <div className="er-panel-section">
            <div className="er-panel-banner">包命名空间与源码映射</div>
            <div className="field-group">
              <label className="field-label">物理名称 (英文)</label>
              <input
                key={`pkg-name-${selectedPackage.id}-${selectedPackage.name}`}
                className="field-input"
                defaultValue={selectedPackage.name}
                onBlur={(e) => {
                  const trimmed = e.target.value.trim();
                  if (trimmed && trimmed !== selectedPackage.name) {
                    void onCommitBatch(`更新包物理名 ${trimmed}`, [
                      {
                        op: "upsert_package",
                        id: selectedPackage.id,
                        name: trimmed,
                        logical_name: selectedPackage.logical_name ?? null,
                        parent_id: selectedPackage.parent_id ?? null,
                        language: selectedPackage.language ?? null,
                        module_root: selectedPackage.module_root ?? null,
                      },
                    ]);
                  }
                }}
              />
            </div>
            <div className="field-group">
              <label className="field-label">逻辑名称 (中文)</label>
              <input
                key={`pkg-log-${selectedPackage.id}-${selectedPackage.logical_name ?? ""}`}
                className="field-input"
                defaultValue={selectedPackage.logical_name ?? ""}
                placeholder="输入中文逻辑名称..."
                onBlur={(e) => {
                  const nextLog = e.target.value.trim() || null;
                  if (nextLog !== (selectedPackage.logical_name ?? null)) {
                    void onCommitBatch(`更新包逻辑名`, [
                      {
                        op: "upsert_package",
                        id: selectedPackage.id,
                        name: selectedPackage.name,
                        logical_name: nextLog,
                        parent_id: selectedPackage.parent_id ?? null,
                        language: selectedPackage.language ?? null,
                        module_root: selectedPackage.module_root ?? null,
                      },
                    ]);
                  }
                }}
              />
            </div>
            <div className="field-group">
              <label className="field-label">语言栈 (language)</label>
              <input
                key={`pkg-lang-${selectedPackage.id}-${selectedPackage.language ?? ""}`}
                className="field-input"
                defaultValue={selectedPackage.language ?? ""}
                placeholder="如 java / rust / typescript"
                onBlur={(e) => {
                  const nextLang = e.target.value.trim() || null;
                  if (nextLang !== (selectedPackage.language ?? null)) {
                    void onCommitBatch(`更新包语言栈`, [
                      {
                        op: "upsert_package",
                        id: selectedPackage.id,
                        name: selectedPackage.name,
                        logical_name: selectedPackage.logical_name ?? null,
                        parent_id: selectedPackage.parent_id ?? null,
                        language: nextLang,
                        module_root: selectedPackage.module_root ?? null,
                      },
                    ]);
                  }
                }}
              />
            </div>
            <div className="field-group" style={{ marginBottom: 2 }}>
              <label className="field-label">模块根路径 (module_root)</label>
              <input
                key={`pkg-root-${selectedPackage.id}-${selectedPackage.module_root ?? ""}`}
                className="field-input"
                style={{ fontFamily: "var(--font-mono)", fontSize: 10.5 }}
                defaultValue={selectedPackage.module_root ?? ""}
                placeholder="如 src/main/java/com/acme/order"
                onBlur={(e) => {
                  const nextRoot = e.target.value.trim() || null;
                  if (nextRoot !== (selectedPackage.module_root ?? null)) {
                    void onCommitBatch(`更新包模块根路径`, [
                      {
                        op: "upsert_package",
                        id: selectedPackage.id,
                        name: selectedPackage.name,
                        logical_name: selectedPackage.logical_name ?? null,
                        parent_id: selectedPackage.parent_id ?? null,
                        language: selectedPackage.language ?? null,
                        module_root: nextRoot,
                      },
                    ]);
                  }
                }}
              />
            </div>
          </div>
        );
      }

      // 3) 语义元素属性编辑
      if (!selectedElement) {
        return (
          <>
            {activeDiagram && (
              <div className="er-panel-section">
                <div className="er-panel-banner">当前图表命名</div>
                <div className="field-group">
                  <label className="field-label">物理名称 (英文)</label>
                  <input
                    key={`diag-name-${activeDiagram.id}-${activeDiagram.name}`}
                    className="field-input"
                    defaultValue={activeDiagram.name}
                    onBlur={(e) => {
                      const trimmed = e.target.value.trim();
                      if (trimmed && trimmed !== activeDiagram.name) {
                        void onCommitBatch(`更新图表物理名 ${trimmed}`, [
                          {
                            op: "update_diagram",
                            id: activeDiagram.id,
                            name: trimmed,
                          },
                        ]);
                      }
                    }}
                  />
                </div>
                <div className="field-group" style={{ marginBottom: 2 }}>
                  <label className="field-label">逻辑名称 (中文)</label>
                  <input
                    key={`diag-log-${activeDiagram.id}-${activeDiagram.logical_name ?? ""}`}
                    className="field-input"
                    defaultValue={activeDiagram.logical_name ?? ""}
                    placeholder="输入图表中文逻辑名称..."
                    onBlur={(e) => {
                      const nextLog = e.target.value.trim() || null;
                      if (nextLog !== (activeDiagram.logical_name ?? null)) {
                        void onCommitBatch(`更新图表逻辑名`, [
                          {
                            op: "update_diagram",
                            id: activeDiagram.id,
                            logical_name: nextLog,
                          },
                        ]);
                      }
                    }}
                  />
                </div>
              </div>
            )}

            {activeDiagramOwnerPackage && (
              <div className="er-panel-section">
                <div className="er-panel-banner">所属包命名</div>
                <div className="field-group">
                  <label className="field-label">物理名称 (英文)</label>
                  <input
                    key={`ownpkg-name-${activeDiagramOwnerPackage.id}-${activeDiagramOwnerPackage.name}`}
                    className="field-input"
                    defaultValue={activeDiagramOwnerPackage.name}
                    onBlur={(e) => {
                      const trimmed = e.target.value.trim();
                      if (trimmed && trimmed !== activeDiagramOwnerPackage.name) {
                        void onCommitBatch(`更新包物理名 ${trimmed}`, [
                          {
                            op: "upsert_package",
                            id: activeDiagramOwnerPackage.id,
                            name: trimmed,
                            logical_name:
                              activeDiagramOwnerPackage.logical_name ?? null,
                            parent_id:
                              activeDiagramOwnerPackage.parent_id ?? null,
                          },
                        ]);
                      }
                    }}
                  />
                </div>
                <div className="field-group" style={{ marginBottom: 2 }}>
                  <label className="field-label">逻辑名称 (中文)</label>
                  <input
                    key={`ownpkg-log-${activeDiagramOwnerPackage.id}-${activeDiagramOwnerPackage.logical_name ?? ""}`}
                    className="field-input"
                    defaultValue={activeDiagramOwnerPackage.logical_name ?? ""}
                    placeholder="输入包中文逻辑名称..."
                    onBlur={(e) => {
                      const nextLog = e.target.value.trim() || null;
                      if (
                        nextLog !==
                        (activeDiagramOwnerPackage.logical_name ?? null)
                      ) {
                        void onCommitBatch(`更新包逻辑名`, [
                          {
                            op: "upsert_package",
                            id: activeDiagramOwnerPackage.id,
                            name: activeDiagramOwnerPackage.name,
                            logical_name: nextLog,
                            parent_id:
                              activeDiagramOwnerPackage.parent_id ?? null,
                          },
                        ]);
                      }
                    }}
                  />
                </div>
              </div>
            )}

            <div style={{ color: "var(--text-muted)", padding: "8px 2px" }}>
              选中画布节点、连线或模型树元素/包以编辑其语义属性与图元视图。
            </div>
          </>
        );
      }

      const isErEntity =
        selectedElement.kind === "er_entity" ||
        (activeDiagram?.kind === "entity-relationship" &&
          selectedElement.kind === "table");
      const isErAttribute = selectedElement.kind === "er_attribute";
      const isErRelationship = selectedElement.kind === "er_relationship";
      const isTableOrErEntity =
        selectedElement.kind === "table" || selectedElement.kind === "er_entity";

      const hasStereo = (key: string) =>
        selectedElement.stereotypes.some(
          (s) => s.toLowerCase() === key || s.toLowerCase() === `«${key}»`
        );

      const toggleElementStereo = (key: string, label: string) => {
        const exists = hasStereo(key);
        const nextStereos = exists
          ? selectedElement.stereotypes.filter(
              (s) =>
                s.toLowerCase() !== key && s.toLowerCase() !== `«${key}»`
            )
          : [...selectedElement.stereotypes, key];
        void onCommitBatch(`${exists ? "取消" : "设为"}${label}`, [
          buildUpsertElementOp(selectedElement, { stereotypes: nextStereos }),
        ]);
      };

      const supportsMembers =
        selectedElement.kind === "class" ||
        selectedElement.kind === "interface" ||
        selectedElement.kind === "abstract_class" ||
        selectedElement.kind === "service" ||
        selectedElement.kind === "value_object" ||
        selectedElement.kind === "table" ||
        selectedElement.kind === "er_entity";

      const supportsGreyBoxContract =
        supportsMembers ||
        selectedElement.kind === "enum" ||
        selectedElement.kind === "component";

      const candidateTables = Object.values(project.elements).filter(
        (el) =>
          el.id !== selectedElement.id &&
          (el.kind === "table" || el.kind === "er_entity")
      );
      const isRevEl = isReversedElement(project, selectedElement);
      const hasReversed = hasReversedLayer(project);
      const realizedIds = selectedElement.realized_by_ids ?? [];
      const reversedCoreCandidates =
        !isRevEl && hasReversed
          ? Object.values(project.elements)
              .filter(
                (el) =>
                  el.id !== selectedElement.id &&
                  isReversedElement(project, el) &&
                  isReversedCoreKind(el.kind) &&
                  el.tags?.folded_noise !== "true" &&
                  !realizedIds.includes(el.id)
              )
              .sort((a, b) => a.name.localeCompare(b.name))
          : [];
      const bridgedDesignElements = isRevEl
        ? Object.values(project.elements).filter(
            (el) =>
              !isReversedElement(project, el) &&
              (el.realized_by_ids ?? []).includes(selectedElement.id)
          )
        : [];
      const isShadowCodeEl =
        isRevEl &&
        bridgedDesignElements.length === 0 &&
        selectedElement.requirement_ids.length === 0 &&
        !selectedElement.operations.some(
          (op) => (op.requirement_ids?.length ?? 0) > 0
        );
      const selectedDrift = gapReport.contract_drifts.find(
        (d) =>
          d.design_element_id === selectedElement.id ||
          d.reversed_element_ids.includes(selectedElement.id)
      );

      return (
        <>
          {selectedDrift && (
            <div className="inspector-drift-card">
              <div className="inspector-drift-head">契约差异</div>
              {selectedDrift.missing_in_code.map((item, idx) => (
                <div key={`m-${idx}`} className="inspector-drift-line missing">
                  - {item}
                </div>
              ))}
              {selectedDrift.extra_in_code.map((item, idx) => (
                <div key={`e-${idx}`} className="inspector-drift-line extra">
                  + {item}
                </div>
              ))}
            </div>
          )}
          {isRevEl && (
            <div className="inspector-contract-card" style={{ marginBottom: 8 }}>
              <div
                className="er-panel-banner"
                style={{ marginBottom: 6, justifyContent: "space-between" }}
              >
                <span className="asis-pill">代码现状</span>
                {selectedElement.source_path && (
                  <span
                    className="inspector-mono-muted"
                    title={selectedElement.source_path}
                    style={{
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                      maxWidth: 145,
                    }}
                  >
                    {selectedElement.source_path}
                  </span>
                )}
              </div>

              <div className="field-label" style={{ marginBottom: 4 }}>
                归属设计 ({bridgedDesignElements.length})
              </div>
              {bridgedDesignElements.length > 0 ? (
                <div className="bridge-chip-list">
                  {bridgedDesignElements.map((desEl) => {
                    const desDiags = elemDiagIndex[desEl.id] ?? [];
                    return (
                      <button
                        key={desEl.id}
                        type="button"
                        className="trace-chip"
                        title={
                          desDiags[0]
                            ? `跳转至「${project.diagrams[desDiags[0]]?.name ?? desDiags[0]}」`
                            : "尚未投影到画布"
                        }
                        onClick={() => {
                          if (desDiags[0]) {
                            onJumpToDiagram(desDiags[0], desEl.id);
                          } else {
                            onNotify("该元素尚未投影至画布");
                          }
                        }}
                      >
                        <span>
                          {formatInlineBilingualName(
                            desEl.name,
                            desEl.logical_name,
                            namingMode
                          )}
                        </span>
                        <span className="ref-badge">{desEl.kind}</span>
                      </button>
                    );
                  })}
                </div>
              ) : isShadowCodeEl ? (
                <div
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: 6,
                    marginTop: 2,
                  }}
                >
                  <span className="status-pill warn">未纳管代码</span>
                  {onPromoteShadow && (
                    <button
                      type="button"
                      className="tx-action-btn primary"
                      disabled={busy}
                      onClick={() => void onPromoteShadow([selectedElement.id])}
                    >
                      纳管进设计
                    </button>
                  )}
                </div>
              ) : (
                <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                  已关联 {selectedElement.requirement_ids.length} 条需求
                </div>
              )}
            </div>
          )}
          {isErEntity && (
            <div className="er-panel-section">
              <div className="er-panel-banner">
                <span>ER 实体</span>
                {hasStereo("weak") && (
                  <span className="er-badge er-nn">弱实体</span>
                )}
              </div>
              <div className="toggle-row">
                <span>弱实体（双线矩形）</span>
                <button
                  type="button"
                  className={`switch-pill${hasStereo("weak") ? " on" : ""}`}
                  onClick={() => toggleElementStereo("weak", "弱实体")}
                />
              </div>
              {activeDiagram?.kind === "entity-relationship" && (
                <div className="field-group" style={{ marginTop: 8, marginBottom: 2 }}>
                  <label className="field-label">当前图显示模式</label>
                  <div className="seg-4">
                    {(
                      [
                        ["conceptual", "概念"],
                        ["logical", "逻辑"],
                        ["physical", "物理"],
                        ["both", "双名"],
                      ] as Array<[ErDisplayMode, string]>
                    ).map(([mode, lbl]) => (
                      <button
                        key={mode}
                        type="button"
                        className={`qe-btn${
                          activeDiagram.er_display_mode === mode ? " primary" : ""
                        }`}
                        onClick={() => {
                          onExplicitErDisplayMode?.(activeDiagram.id);
                          void onCommitBatch(`切换 ER 显示模式为 ${lbl}`, [
                            {
                              op: "update_diagram",
                              id: activeDiagram.id,
                              er_display_mode: mode,
                            },
                          ]);
                        }}
                      >
                        {lbl}
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>
          )}

          {isErAttribute && (
            <div className="er-panel-section">
              <div className="er-panel-banner">
                <span>ER 概念属性</span>
              </div>
              <div className="toggle-row">
                <span>主码 pk（下划线）</span>
                <button
                  type="button"
                  className={`switch-pill${hasStereo("pk") ? " on" : ""}`}
                  onClick={() => toggleElementStereo("pk", "主码 pk")}
                />
              </div>
              <div className="toggle-row">
                <span>多值 multivalued（双线椭圆）</span>
                <button
                  type="button"
                  className={`switch-pill${hasStereo("multivalued") ? " on" : ""}`}
                  onClick={() =>
                    toggleElementStereo("multivalued", "多值属性")
                  }
                />
              </div>
              <div className="toggle-row" style={{ borderBottom: "none" }}>
                <span>派生 derived（虚线椭圆）</span>
                <button
                  type="button"
                  className={`switch-pill${hasStereo("derived") ? " on" : ""}`}
                  onClick={() => toggleElementStereo("derived", "派生属性")}
                />
              </div>
              <div className="field-group" style={{ marginTop: 6, marginBottom: 2 }}>
                <label className="field-label">数据类型标注</label>
                <input
                  className="field-input"
                  value={elCode}
                  onChange={(e) => setElCode(e.target.value)}
                  placeholder="如 VARCHAR(64) / BIGINT / DECIMAL"
                  onBlur={() => {
                    const nextCode = elCode.trim() || null;
                    if (nextCode !== (selectedElement.code ?? null)) {
                      void onCommitBatch("更新 ER 属性数据类型", [
                        buildUpsertElementOp(selectedElement, {
                          code: nextCode,
                        }),
                      ]);
                    }
                  }}
                />
              </div>
            </div>
          )}

          {isErRelationship && (
            <div className="er-panel-section">
              <div className="er-panel-banner">
                <span>ER 概念联系</span>
                {hasStereo("identifying") && (
                  <span className="er-badge er-pk">识别联系</span>
                )}
              </div>
              <div className="toggle-row" style={{ borderBottom: "none" }}>
                <span>弱实体识别联系（双线菱形）</span>
                <button
                  type="button"
                  className={`switch-pill${hasStereo("identifying") ? " on" : ""}`}
                  onClick={() =>
                    toggleElementStereo("identifying", "弱实体识别联系")
                  }
                />
              </div>
            </div>
          )}

          <div className="field-group">
            <label className="field-label">物理名称 (英文)</label>
            <input
              className="field-input"
              value={elName}
              onChange={(e) => setElName(e.target.value)}
              onBlur={() => {
                const trimmed = elName.trim();
                if (trimmed && trimmed !== selectedElement.name) {
                  void onCommitBatch(`更新元素物理名 ${selectedElement.name}`, [
                    buildUpsertElementOp(selectedElement, {
                      name: trimmed,
                    }),
                  ]);
                }
              }}
            />
          </div>

          <div className="field-group">
            <label className="field-label">逻辑名称 (中文)</label>
            <input
              className="field-input"
              value={elLogicalName}
              onChange={(e) => setElLogicalName(e.target.value)}
              placeholder="输入中文逻辑名称..."
              onBlur={() => {
                const nextLog = elLogicalName.trim() || null;
                if (nextLog !== (selectedElement.logical_name ?? null)) {
                  void onCommitBatch(`更新元素逻辑名`, [
                    buildUpsertElementOp(selectedElement, {
                      logical_name: nextLog,
                    }),
                  ]);
                }
              }}
            />
          </div>

          {!isTableOrErEntity && (
            <div className="field-group">
              <label className="field-label">构造型 (Stereotype)</label>
              <input
                className="field-input"
                value={elStereo}
                onChange={(e) => setElStereo(e.target.value)}
                placeholder="如 «entity», «service»"
                onBlur={() => {
                  const next = elStereo
                    .split(",")
                    .map((s) => s.trim())
                    .filter(Boolean);
                  if (
                    next.join(",") !== selectedElement.stereotypes.join(",")
                  ) {
                    void onCommitBatch(`更新构造型`, [
                      buildUpsertElementOp(selectedElement, {
                        stereotypes: next,
                      }),
                    ]);
                  }
                }}
              />
            </div>
          )}

          <div className="field-group">
            <label className="field-label">工程语义描述</label>
            <textarea
              className="field-textarea"
              value={elDesc}
              onChange={(e) => setElDesc(e.target.value)}
              onBlur={() => {
                if (elDesc !== selectedElement.description) {
                  void onCommitBatch(`更新 ${selectedElement.name} 描述`, [
                    buildElementUpsertWithContracts(selectedElement, {
                      description: elDesc,
                    }),
                  ]);
                }
              }}
            />
          </div>

          {!isRevEl && (hasReversed || realizedIds.length > 0) && (
            <div className="inspector-contract-card">
              <div className="er-panel-banner" style={{ marginBottom: 6 }}>
                <span>关联代码实现</span>
                <span className="ref-badge">{realizedIds.length}</span>
              </div>

              {realizedIds.length === 0 ? (
                <div
                  style={{
                    fontSize: 11,
                    color: "var(--text-muted)",
                    marginBottom: 6,
                  }}
                >
                  未关联代码实现
                </div>
              ) : (
                <div className="bridge-chip-list" style={{ marginBottom: 6 }}>
                  {realizedIds.map((rid) => {
                    const revEl = project.elements[rid];
                    const revDiags = elemDiagIndex[rid] ?? [];
                    return (
                      <div key={rid} className="bridge-chip-item">
                        <button
                          type="button"
                          className="trace-chip"
                          style={{ flex: 1, justifyContent: "space-between" }}
                          title={
                            revDiags[0]
                              ? `跳转至现状图「${project.diagrams[revDiags[0]]?.name ?? revDiags[0]}」`
                              : "该逆向元素尚未投影到画布"
                          }
                          onClick={() => {
                            if (revDiags[0]) {
                              onJumpToDiagram(revDiags[0], rid);
                            } else {
                              onNotify("该逆向元素尚未投影至画布");
                            }
                          }}
                        >
                          <span
                            style={{
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              whiteSpace: "nowrap",
                            }}
                          >
                            {revEl
                              ? formatInlineBilingualName(
                                  revEl.name,
                                  revEl.logical_name,
                                  namingMode
                                )
                              : rid}
                          </span>
                          <span className="asis-pill">As-Is</span>
                        </button>
                        <button
                          type="button"
                          className="tab-close"
                          disabled={busy}
                          title="解除代码实现桥接"
                          onClick={() => {
                            const nextIds = realizedIds.filter(
                              (id) => id !== rid
                            );
                            void onCommitBatch(
                              `解除 ${selectedElement.name} 的代码实现桥接`,
                              [
                                buildElementUpsertWithContracts(
                                  selectedElement,
                                  { realized_by_ids: nextIds }
                                ),
                              ]
                            );
                          }}
                        >
                          <Icon name="close" size={11} />
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}

              {reversedCoreCandidates.length > 0 && (
                <select
                  className="field-select"
                  value=""
                  disabled={busy}
                  onChange={(e) => {
                    const nextRid = e.target.value;
                    if (!nextRid) return;
                    const nextIds = Array.from(
                      new Set([...realizedIds, nextRid])
                    );
                    void onCommitBatch(
                      `桥接 ${selectedElement.name} 到逆向代码元素`,
                      [
                        buildElementUpsertWithContracts(selectedElement, {
                          realized_by_ids: nextIds,
                        }),
                      ]
                    );
                  }}
                >
                  <option value="">+ 下拉绑定逆向层核心元素...</option>
                  {reversedCoreCandidates.map((cand) => (
                    <option key={cand.id} value={cand.id}>
                      {formatInlineBilingualName(
                        cand.name,
                        cand.logical_name,
                        namingMode
                      )}{" "}
                      [{cand.kind}]
                    </option>
                  ))}
                </select>
              )}
            </div>
          )}

          {supportsGreyBoxContract && (
            <div className="inspector-contract-card">
              <div className="er-panel-banner" style={{ marginBottom: 6 }}>
                <span>代码映射</span>
                {selectedElement.mapped_table_id && (
                  <span className="inspector-contract-badge">
                    表: {project.elements[selectedElement.mapped_table_id]?.name ?? selectedElement.mapped_table_id}
                  </span>
                )}
              </div>
              <div className="field-group" style={{ marginBottom: 6 }}>
                <label className="field-label">源码路径</label>
                <input
                  className="field-input"
                  style={{ fontFamily: "var(--font-mono)", fontSize: 10.5 }}
                  value={elSourcePath}
                  onChange={(e) => setElSourcePath(e.target.value)}
                  placeholder="com/acme/order/OrderService.java"
                  onBlur={() => {
                    const nextPath = elSourcePath.trim() || null;
                    if (nextPath !== (selectedElement.source_path ?? null)) {
                      void onCommitBatch(`更新 ${selectedElement.name} 源码路径`, [
                        buildElementUpsertWithContracts(selectedElement, {
                          source_path: nextPath,
                        }),
                      ]);
                    }
                  }}
                />
              </div>
              {!isTableOrErEntity && (
                <div className="field-group" style={{ marginBottom: 0 }}>
                  <label className="field-label">关联物理表</label>
                  <select
                    className="field-select"
                    value={selectedElement.mapped_table_id ?? ""}
                    onChange={(e) => {
                      const nextTableId = e.target.value || null;
                      if (nextTableId !== (selectedElement.mapped_table_id ?? null)) {
                        void onCommitBatch(`关联物理表`, [
                          buildElementUpsertWithContracts(selectedElement, {
                            mapped_table_id: nextTableId,
                          }),
                        ]);
                      }
                    }}
                  >
                    <option value="">（未绑定物理表）</option>
                    {selectedElement.mapped_table_id &&
                      !candidateTables.some(
                        (t) => t.id === selectedElement.mapped_table_id
                      ) && (
                        <option value={selectedElement.mapped_table_id}>
                          {selectedElement.mapped_table_id}
                        </option>
                      )}
                    {candidateTables.map((tbl) => (
                      <option key={tbl.id} value={tbl.id}>
                        {formatInlineBilingualName(tbl.name, tbl.logical_name, namingMode)} ({tbl.id})
                      </option>
                    ))}
                  </select>
                </div>
              )}
            </div>
          )}

          {/* 成员列表 + DSL 快捷添加 */}
          {supportsMembers && (
            <>
              <div className="struct-header">
                <span className="field-label" style={{ margin: 0 }}>
                  {isTableOrErEntity
                    ? `主键与字段 (${selectedElement.columns.length})`
                    : `属性与方法 (${
                        selectedElement.attributes.length +
                        selectedElement.operations.length
                      })`}
                </span>
                {isTableOrErEntity && (
                  <div style={{ display: "inline-flex", gap: 4 }}>
                    <button
                      type="button"
                      className="mini-add-btn"
                      disabled={busy}
                      onClick={() => {
                        const pkName = selectedElement.columns.some(
                          (c) => c.name === "id"
                        )
                          ? `pk_${selectedElement.columns.length + 1}`
                          : "id";
                        void onCommitBatch(`添加主键 ${pkName}`, [
                          buildElementUpsertWithContracts(selectedElement, {
                            columns: [
                              ...selectedElement.columns,
                              {
                                name: pkName,
                                logical_name: "主键",
                                data_type: "BIGINT",
                                pk: true,
                                fk: false,
                                not_null: true,
                                unique: true,
                                default_value: null,
                              },
                            ],
                          }),
                        ]);
                      }}
                    >
                      + 主键
                    </button>
                    <button
                      type="button"
                      className="mini-add-btn"
                      disabled={busy}
                      onClick={() => {
                        const colName = `col_${selectedElement.columns.length + 1}`;
                        void onCommitBatch(`添加字段 ${colName}`, [
                          buildElementUpsertWithContracts(selectedElement, {
                            columns: [
                              ...selectedElement.columns,
                              {
                                name: colName,
                                logical_name: "新字段",
                                data_type: "VARCHAR(64)",
                                pk: false,
                                fk: false,
                                not_null: false,
                                unique: false,
                                default_value: null,
                              },
                            ],
                          }),
                        ]);
                      }}
                    >
                      + 列
                    </button>
                  </div>
                )}
              </div>

              <div style={{ display: "flex", gap: 4, marginBottom: 6 }}>
                <input
                  className="field-input"
                  value={memberDslInput}
                  onChange={(e) => setMemberDslInput(e.target.value)}
                  placeholder={
                    isTableOrErEntity
                      ? "字段: status: VARCHAR(16)"
                      : "+ fn(): void 或 - field: Type"
                  }
                  onKeyDown={async (e) => {
                    if (e.key === "Enter" && memberDslInput.trim()) {
                      e.preventDefault();
                      try {
                        const parsed = await parseMemberDsl(
                          memberDslInput.trim()
                        );
                        const op =
                          selectedElement.kind === "er_entity" &&
                          "Attribute" in parsed
                            ? buildElementUpsertWithContracts(selectedElement, {
                                columns: [
                                  ...selectedElement.columns,
                                  {
                                    name: parsed.Attribute.name,
                                    logical_name: null,
                                    data_type: parsed.Attribute.data_type,
                                    pk: false,
                                    fk: false,
                                    not_null: false,
                                    unique: false,
                                    default_value:
                                      parsed.Attribute.default_value ?? null,
                                  },
                                ],
                              })
                            : buildQuickEditAddMemberOp(selectedElement, parsed);
                        await onCommitBatch(
                          `为 ${selectedElement.name} 添加成员`,
                          [op]
                        );
                        setMemberDslInput("");
                      } catch (err) {
                        onNotify(String(err));
                      }
                    }
                  }}
                />
                <button
                  className="mini-add-btn"
                  disabled={busy || !memberDslInput.trim()}
                  onClick={async () => {
                    try {
                      const parsed = await parseMemberDsl(
                        memberDslInput.trim()
                      );
                      const op =
                        selectedElement.kind === "er_entity" &&
                        "Attribute" in parsed
                          ? buildElementUpsertWithContracts(selectedElement, {
                              columns: [
                                ...selectedElement.columns,
                                {
                                  name: parsed.Attribute.name,
                                  logical_name: null,
                                  data_type: parsed.Attribute.data_type,
                                  pk: false,
                                  fk: false,
                                  not_null: false,
                                  unique: false,
                                  default_value:
                                    parsed.Attribute.default_value ?? null,
                                },
                              ],
                            })
                          : buildQuickEditAddMemberOp(selectedElement, parsed);
                      await onCommitBatch(
                        `为 ${selectedElement.name} 添加成员`,
                        [op]
                      );
                      setMemberDslInput("");
                    } catch (err) {
                      onNotify(String(err));
                    }
                  }}
                >
                  + 添加
                </button>
              </div>

              {isTableOrErEntity ? (
                selectedElement.columns.map((col, idx) => (
                  <div
                    key={`${col.name}-${col.logical_name ?? ""}-${idx}`}
                    className="member-row-card"
                    style={{ flexDirection: "column", alignItems: "stretch", gap: 4 }}
                  >
                    <div
                      style={{
                        display: "flex",
                        alignItems: "center",
                        justifyContent: "space-between",
                        gap: 4,
                      }}
                    >
                      <span
                        style={{
                          fontSize: 10,
                          color: "var(--text-muted)",
                          fontFamily: "var(--font-mono)",
                        }}
                      >
                        {col.pk ? "[PK] " : col.fk ? "[FK] " : ""}
                        {col.data_type}
                      </span>
                      <div
                        style={{
                          display: "inline-flex",
                          alignItems: "center",
                          gap: 3,
                          flexShrink: 0,
                        }}
                      >
                        <button
                          type="button"
                          className={`er-badge ${col.pk ? "er-pk" : "er-nn"}`}
                          style={{ border: "none", cursor: "pointer" }}
                          title="切换主键 (PK)"
                          onClick={() =>
                            void onCommitBatch(`切换字段 ${col.name} 主键`, [
                              buildElementUpsertWithContracts(selectedElement, {
                                columns: selectedElement.columns.map((c, i) =>
                                  i === idx
                                    ? {
                                        ...c,
                                        pk: !c.pk,
                                        not_null: !c.pk ? true : c.not_null,
                                      }
                                    : c
                                ),
                              }),
                            ])
                          }
                        >
                          PK
                        </button>
                        <button
                          className="tab-close"
                          title="删除字段"
                          onClick={() =>
                            void onCommitBatch(`删除字段 ${col.name}`, [
                              buildElementUpsertWithContracts(selectedElement, {
                                columns: selectedElement.columns.filter(
                                  (_, i) => i !== idx
                                ),
                              }),
                            ])
                          }
                        >
                          <Icon name="close" size={11} />
                        </button>
                      </div>
                    </div>
                    <div className="field-row-2" style={{ marginBottom: 0 }}>
                      <input
                        className="field-input"
                        style={{ height: 22, fontSize: 11 }}
                        defaultValue={col.name}
                        placeholder="物理名 (英文)"
                        title="物理名称 (英文)"
                        onBlur={(e) => {
                          const trimmed = e.target.value.trim();
                          if (trimmed && trimmed !== col.name) {
                            void onCommitBatch(`更新字段物理名 ${trimmed}`, [
                              buildElementUpsertWithContracts(selectedElement, {
                                columns: selectedElement.columns.map((c, i) =>
                                  i === idx ? { ...c, name: trimmed } : c
                                ),
                              }),
                            ]);
                          }
                        }}
                      />
                      <input
                        className="field-input"
                        style={{ height: 22, fontSize: 11 }}
                        defaultValue={col.logical_name ?? ""}
                        placeholder="逻辑名 (中文)"
                        title="逻辑名称 (中文)"
                        onBlur={(e) => {
                          const nextLog = e.target.value.trim() || null;
                          if (nextLog !== (col.logical_name ?? null)) {
                            void onCommitBatch(`更新字段逻辑名`, [
                              buildElementUpsertWithContracts(selectedElement, {
                                columns: selectedElement.columns.map((c, i) =>
                                  i === idx ? { ...c, logical_name: nextLog } : c
                                ),
                              }),
                            ]);
                          }
                        }}
                      />
                    </div>
                  </div>
                ))
              ) : (
                <>
                  {selectedElement.attributes.map((attr, idx) => (
                    <div
                      key={`attr-${attr.name}-${attr.logical_name ?? ""}-${idx}`}
                      className="member-row-card"
                      style={{ flexDirection: "column", alignItems: "stretch", gap: 4 }}
                    >
                      <div
                        style={{
                          display: "flex",
                          alignItems: "center",
                          justifyContent: "space-between",
                          gap: 4,
                        }}
                      >
                        <span
                          style={{
                            fontSize: 10,
                            color: "var(--text-muted)",
                            fontFamily: "var(--font-mono)",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          属性 · {attr.data_type}
                        </span>
                        <button
                          className="tab-close"
                          title="删除属性"
                          onClick={() =>
                            void onCommitBatch(`删除属性 ${attr.name}`, [
                              buildElementUpsertWithContracts(selectedElement, {
                                attributes: selectedElement.attributes.filter(
                                  (_, i) => i !== idx
                                ),
                              }),
                            ])
                          }
                        >
                          <Icon name="close" size={11} />
                        </button>
                      </div>
                      <div className="field-row-2" style={{ marginBottom: 0 }}>
                        <input
                          className="field-input"
                          style={{ height: 22, fontSize: 11 }}
                          defaultValue={attr.name}
                          placeholder="物理名 (英文)"
                          title="属性物理名称 (英文)"
                          onBlur={(e) => {
                            const trimmed = e.target.value.trim();
                            if (trimmed && trimmed !== attr.name) {
                              void onCommitBatch(`更新属性物理名 ${trimmed}`, [
                                buildElementUpsertWithContracts(selectedElement, {
                                  attributes: selectedElement.attributes.map(
                                    (a, i) =>
                                      i === idx ? { ...a, name: trimmed } : a
                                  ),
                                }),
                              ]);
                            }
                          }}
                        />
                        <input
                          className="field-input"
                          style={{ height: 22, fontSize: 11 }}
                          defaultValue={attr.logical_name ?? ""}
                          placeholder="逻辑名 (中文)"
                          title="属性逻辑名称 (中文)"
                          onBlur={(e) => {
                            const nextLog = e.target.value.trim() || null;
                            if (nextLog !== (attr.logical_name ?? null)) {
                              void onCommitBatch(`更新属性逻辑名`, [
                                buildElementUpsertWithContracts(selectedElement, {
                                  attributes: selectedElement.attributes.map(
                                    (a, i) =>
                                      i === idx
                                        ? { ...a, logical_name: nextLog }
                                        : a
                                  ),
                                }),
                              ]);
                            }
                          }}
                        />
                      </div>
                    </div>
                  ))}
                  {selectedElement.operations.map((op, idx) => {
                    const preCount = op.preconditions?.length ?? 0;
                    const postCount = op.postconditions?.length ?? 0;
                    const reqCount = op.requirement_ids?.length ?? 0;
                    return (
                      <div
                        key={`op-${op.name}-${op.logical_name ?? ""}-${idx}`}
                        className="member-row-card"
                        style={{ flexDirection: "column", alignItems: "stretch", gap: 4 }}
                      >
                        <div
                          style={{
                            display: "flex",
                            alignItems: "center",
                            justifyContent: "space-between",
                            gap: 4,
                          }}
                        >
                          <span
                            style={{
                              fontSize: 10,
                              color: "var(--text-muted)",
                              fontFamily: "var(--font-mono)",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              whiteSpace: "nowrap",
                            }}
                          >
                            方法 · (): {op.return_type}
                          </span>
                          <button
                            className="tab-close"
                            title="删除方法"
                            onClick={() =>
                              void onCommitBatch(`删除方法 ${op.name}`, [
                                buildElementUpsertWithContracts(selectedElement, {
                                  operations: selectedElement.operations.filter(
                                    (_, i) => i !== idx
                                  ),
                                }),
                              ])
                            }
                          >
                            <Icon name="close" size={11} />
                          </button>
                        </div>
                        {(op.endpoint || preCount > 0 || postCount > 0 || reqCount > 0) && (
                          <div
                            style={{
                              display: "flex",
                              flexWrap: "wrap",
                              alignItems: "center",
                              gap: 4,
                            }}
                          >
                            {op.endpoint && (
                              <span className="inspector-contract-badge" title={`对外端点: ${op.endpoint}`}>
                                {op.endpoint}
                              </span>
                            )}
                            {reqCount > 0 && (
                              <span
                                className="ref-badge sub"
                                style={{ fontSize: 9.5 }}
                                title={op.requirement_ids?.join(", ")}
                              >
                                需求 {reqCount}
                              </span>
                            )}
                            {preCount > 0 && (
                              <span
                                className="inspector-contract-meta"
                                title={op.preconditions?.join("；")}
                              >
                                前置 {preCount}: {op.preconditions?.[0]}
                              </span>
                            )}
                            {postCount > 0 && (
                              <span
                                className="inspector-contract-meta"
                                title={op.postconditions?.join("；")}
                              >
                                后置 {postCount}: {op.postconditions?.[0]}
                              </span>
                            )}
                          </div>
                        )}
                        <div className="field-row-2" style={{ marginBottom: 0 }}>
                          <input
                            className="field-input"
                            style={{ height: 22, fontSize: 11 }}
                            defaultValue={op.name}
                            placeholder="物理名 (英文)"
                            title="方法物理名称 (英文)"
                            onBlur={(e) => {
                              const trimmed = e.target.value.trim();
                              if (trimmed && trimmed !== op.name) {
                                void onCommitBatch(`更新方法物理名 ${trimmed}`, [
                                  buildElementUpsertWithContracts(selectedElement, {
                                    operations: selectedElement.operations.map(
                                      (o, i) =>
                                        i === idx ? { ...o, name: trimmed } : o
                                    ),
                                  }),
                                ]);
                              }
                            }}
                          />
                          <input
                            className="field-input"
                            style={{ height: 22, fontSize: 11 }}
                            defaultValue={op.logical_name ?? ""}
                            placeholder="逻辑名 (中文)"
                            title="方法逻辑名称 (中文)"
                            onBlur={(e) => {
                              const nextLog = e.target.value.trim() || null;
                              if (nextLog !== (op.logical_name ?? null)) {
                                void onCommitBatch(`更新方法逻辑名`, [
                                  buildElementUpsertWithContracts(selectedElement, {
                                    operations: selectedElement.operations.map(
                                      (o, i) =>
                                        i === idx
                                          ? { ...o, logical_name: nextLog }
                                          : o
                                    ),
                                  }),
                                ]);
                              }
                            }}
                          />
                        </div>
                      </div>
                    );
                  })}
                </>
              )}
            </>
          )}
        </>
      );
    }

    if (activeTab === "view") {
      return (
        <>
          {activeDiagram && (
            <div className="er-panel-section" style={{ marginBottom: 10 }}>
              <div className="er-panel-banner">当前图表命名</div>
              <div className="field-group">
                <label className="field-label">物理名称 (英文)</label>
                <input
                  key={`vdiag-name-${activeDiagram.id}-${activeDiagram.name}`}
                  className="field-input"
                  defaultValue={activeDiagram.name}
                  onBlur={(e) => {
                    const trimmed = e.target.value.trim();
                    if (trimmed && trimmed !== activeDiagram.name) {
                      void onCommitBatch(`更新图表物理名 ${trimmed}`, [
                        {
                          op: "update_diagram",
                          id: activeDiagram.id,
                          name: trimmed,
                        },
                      ]);
                    }
                  }}
                />
              </div>
              <div className="field-group" style={{ marginBottom: 2 }}>
                <label className="field-label">逻辑名称 (中文)</label>
                <input
                  key={`vdiag-log-${activeDiagram.id}-${activeDiagram.logical_name ?? ""}`}
                  className="field-input"
                  defaultValue={activeDiagram.logical_name ?? ""}
                  placeholder="输入图表中文逻辑名称..."
                  onBlur={(e) => {
                    const nextLog = e.target.value.trim() || null;
                    if (nextLog !== (activeDiagram.logical_name ?? null)) {
                      void onCommitBatch(`更新图表逻辑名`, [
                        {
                          op: "update_diagram",
                          id: activeDiagram.id,
                          logical_name: nextLog,
                        },
                      ]);
                    }
                  }}
                />
              </div>
            </div>
          )}

          <div className="field-group" style={{ marginBottom: 6 }}>
            <label className="field-label">画布透镜</label>
            <div className="lens-seg inspector">
              {(
                [
                  ["off", "标准"],
                  ["req", "需求"],
                  ...(gapReport.summary.has_reversed_layer
                    ? ([["diff", "代码差距"]] as const)
                    : []),
                ] as Array<[CanvasLensMode, string]>
              ).map(([mode, lbl]) => (
                <button
                  key={mode}
                  type="button"
                  className={`lens-seg-btn${lensMode === mode ? " active" : ""}`}
                  onClick={() => onChangeLensMode(mode)}
                >
                  {lbl}
                </button>
              ))}
            </div>
          </div>

          {activeDiagram?.kind === "entity-relationship" && (
            <div className="field-group" style={{ marginTop: 10 }}>
              <label className="field-label">ER 图显示模式</label>
              <div className="seg-4">
                {(
                  [
                    ["conceptual", "概念"],
                    ["logical", "逻辑"],
                    ["physical", "物理"],
                    ["both", "双名"],
                  ] as Array<[ErDisplayMode, string]>
                ).map(([mode, lbl]) => (
                  <button
                    key={mode}
                    className={`qe-btn${activeDiagram.er_display_mode === mode ? " primary" : ""}`}
                    onClick={() => {
                      onExplicitErDisplayMode?.(activeDiagram.id);
                      void onCommitBatch(`切换 ER 显示模式为 ${lbl}`, [
                        {
                          op: "update_diagram",
                          id: activeDiagram.id,
                          er_display_mode: mode,
                        },
                      ]);
                    }}
                  >
                    {lbl}
                  </button>
                ))}
              </div>
            </div>
          )}

          {selectedNode && activeDiagram ? (
            <div style={{ marginTop: 10 }}>
              <div className="field-label">当前图元节点样式（仅影响本图）</div>
              <div className="toggle-row">
                <span>显示属性 / 字段隔间</span>
                <button
                  className={`switch-pill${selectedNode.view.show_attributes ? " on" : ""}`}
                  onClick={() =>
                    void onCommitBatch("切换显示属性隔间", [
                      buildNodeViewUpdateOp(activeDiagram.id, selectedNode, {
                        show_attributes: !selectedNode.view.show_attributes,
                      }),
                    ])
                  }
                />
              </div>
              <div className="toggle-row">
                <span>显示操作 / 方法隔间</span>
                <button
                  className={`switch-pill${selectedNode.view.show_operations ? " on" : ""}`}
                  onClick={() =>
                    void onCommitBatch("切换显示方法隔间", [
                      buildNodeViewUpdateOp(activeDiagram.id, selectedNode, {
                        show_operations: !selectedNode.view.show_operations,
                      }),
                    ])
                  }
                />
              </div>
              <div className="toggle-row">
                <span>隐藏 private (-) 成员</span>
                <button
                  className={`switch-pill${selectedNode.view.hide_private ? " on" : ""}`}
                  onClick={() =>
                    void onCommitBatch("切换隐藏 private 成员", [
                      buildNodeViewUpdateOp(activeDiagram.id, selectedNode, {
                        hide_private: !selectedNode.view.hide_private,
                      }),
                    ])
                  }
                />
              </div>
              <div className="toggle-row">
                <span>位置锁定 (pinned)</span>
                <button
                  className={`switch-pill${selectedNode.pinned ? " on" : ""}`}
                  onClick={() =>
                    void onCommitBatch("切换节点坐标锁定", [
                      {
                        op: "update_node_presentation",
                        diagram_id: activeDiagram.id,
                        node_id: selectedNode.id,
                        pinned: !selectedNode.pinned,
                      },
                    ])
                  }
                />
              </div>

              <div className="field-group" style={{ marginTop: 10 }}>
                <label className="field-label">节点强调着色</label>
                <div className="tint-swatches">
                  {COLOR_SWATCHES.map((sw) => (
                    <button
                      key={sw.key || "default"}
                      title={sw.label}
                      className={`swatch-btn${
                        (selectedNode.view.color_token || "") === sw.key
                          ? " active"
                          : ""
                      }`}
                      style={{
                        background: sw.bg,
                        borderColor:
                          (selectedNode.view.color_token || "") === sw.key
                            ? "var(--accent)"
                            : sw.border,
                      }}
                      onClick={() =>
                        void onCommitBatch(`设置节点着色为 ${sw.label}`, [
                          buildNodeViewUpdateOp(
                            activeDiagram.id,
                            selectedNode,
                            { color_token: sw.key }
                          ),
                        ])
                      }
                    />
                  ))}
                </div>
              </div>
            </div>
          ) : (
            <div
              style={{
                color: "var(--text-muted)",
                fontSize: 11,
                marginTop: 12,
              }}
            >
              在画布上选中节点可单独控制其隐藏 private 成员、隔间显示与着色。
            </div>
          )}
        </>
      );
    }

    // Tab 3: requirements 关联需求
    if (!selectedElement) {
      return (
        <div style={{ color: "var(--text-muted)", padding: "12px 2px" }}>
          请先选中一个语义元素，再管理其需求追溯绑定。
        </div>
      );
    }

    const reqList = Object.values(project.requirements);
    return (
      <>
        <div className="field-label">
          「{formatInlineBilingualName(selectedElement.name, selectedElement.logical_name, namingMode)}」绑定需求 ({selectedElement.requirement_ids.length}
          )
        </div>
        {reqList.length === 0 ? (
          <div style={{ color: "var(--text-muted)", fontSize: 11 }}>
            当前项目尚无需求条目
          </div>
        ) : (
          reqList.map((req) => {
            const checked = selectedElement.requirement_ids.includes(req.id);
            return (
              <label
                key={req.id}
                className={`req-check-item${checked ? " checked" : ""}`}
              >
                <input
                  type="checkbox"
                  checked={checked}
                  onChange={() =>
                    void onCommitBatch(
                      `${checked ? "解绑" : "绑定"} ${req.code}`,
                      [buildToggleRequirementBindingOp(selectedElement, req.id)]
                    )
                  }
                  style={{ marginTop: 2 }}
                />
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                    }}
                  >
                    <span className="req-code-badge">{req.code}</span>
                    <button
                      className="qe-btn"
                      style={{ height: 17, padding: "0 5px", fontSize: 9.5 }}
                      onClick={(ev) => {
                        ev.preventDefault();
                        onSelectRequirement(req.id);
                      }}
                    >
                      查看
                    </button>
                  </div>
                  <div
                    style={{
                      fontSize: 11,
                      fontWeight: 600,
                      marginTop: 3,
                    }}
                  >
                    {req.title}
                  </div>
                </div>
              </label>
            );
          })
        )}
      </>
    );
  };

  return (
    <aside className={`right-dock${hidden ? " hidden" : ""}`}>
      <div
        className={`dock-section inspector-section${collapsed ? " collapsed" : ""}`}
      >
        <div
          className="dock-section-header"
          onClick={() => setCollapsed((v) => !v)}
          title="点击折叠/展开上下文检查器"
        >
          <span className="dock-section-title">
            <Icon name="class" size={13} />
            <span>{modeInfo.title}</span>
          </span>
          <span
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: 5,
            }}
          >
            <span className="ins-mode-pill">{modeInfo.modePill}</span>
            <Icon
              name={collapsed ? "chevronRight" : "chevronDown"}
              size={13}
            />
          </span>
        </div>

        <div className="dock-section-body">
          <div className="seg-tabs">
            {modeInfo.tabs.map((tab) => (
              <button
                key={tab.key}
                className={`seg-tab${activeTab === tab.key ? " active" : ""}`}
                onClick={() => setRawTab(tab.key)}
              >
                {tab.label}
              </button>
            ))}
          </div>
          <div className="dock-scroll">
            {modeInfo.mode === "requirement"
              ? renderRequirementInspector()
              : renderModelInspector()}
          </div>
        </div>
      </div>
    </aside>
  );
}

void BUILTIN_REQ_VIEW_ID;
