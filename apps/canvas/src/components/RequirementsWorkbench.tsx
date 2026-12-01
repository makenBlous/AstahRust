/**
 * 中央单一 `📄 项目需求` 工程视图容器：
 * - 顶部 42px 导览条（`① 原文 ➔ 需求拆解` | `② 需求 ➔ 设计覆盖核对`、问题摘要过滤胶囊、
 *   词典浮层、粘贴/导入 `.docx` 或纯文本面板、主推进按钮 `生成建模草图 ➔`）；
 * - `① 原文 ➔ 需求拆解`：左栏连续纸面正文（点击选中轻量浮现词性标注下划线 + `➔ 拆出 N 项规格`）
 *   ➔ 中缝箭头 ➔ 右栏 1:N 聚光灯单行清单（支持手风琴展开、OOAD 四维拆解+`[+ 补建]`、AC 印证与跨图跳转）；
 * - `② 需求 ➔ 设计覆盖核对`：4 列清爽核对表（`专业需求` | `业务与流程设计` | `领域模型与数据表` | `覆盖状态`）。
 */

import { useState, type ReactNode } from "react";
import { buildProvisionOoadMemberOp } from "../store/workbenchHelpers";
import type {
  BatchOp,
  PosKind,
  ProjectDocument,
  RequirementSpec,
  SourceClause,
  TraceabilityReport,
  WorkbenchSelection,
} from "../types/model";
import { Icon, iconNameForSemanticKind } from "./Icon";

export interface RequirementsWorkbenchProps {
  project: ProjectDocument;
  traceability: TraceabilityReport;
  subTab: "split" | "matrix";
  glossaryOpen: boolean;
  selection: WorkbenchSelection;
  busy: boolean;
  onChangeSubTab: (subTab: "split" | "matrix") => void;
  onToggleGlossary: (open: boolean) => void;
  onSelectClause: (sourceDocId: string, clauseId: string) => void;
  onSelectRequirement: (reqId: string) => void;
  onJumpToDiagram: (diagramId: string, elementId?: string | null) => void;
  onCommitBatch: (summary: string, ops: BatchOp[]) => Promise<void>;
  onImportPlainText: (title: string, text: string, autoDraft: boolean) => Promise<void>;
  onImportDocx: () => Promise<void>;
  onOpenScaffoldWizard: () => void;
}

type ReqFilterKey = "all" | "issues" | "assumption" | "undrawn" | "closed";

function posClass(pos: PosKind): string {
  switch (pos) {
    case "noun_object":
      return "pos-obj";
    case "verb_behavior":
      return "pos-act";
    case "constraint_metric":
      return "pos-con";
  }
}

/** 根据后端下发的 ClauseAnnotation[] 在选中条款内渲染轻量词性标注下划线 */
function renderAnnotatedText(clause: SourceClause, showMarks: boolean): ReactNode {
  if (!showMarks || clause.annotations.length === 0) {
    return clause.text;
  }

  const text = clause.text;
  const spans: Array<{ start: number; end: number; pos: PosKind }> = [];
  for (const ann of clause.annotations) {
    if (!ann.phrase) continue;
    let searchFrom = 0;
    while (searchFrom < text.length) {
      const idx = text.indexOf(ann.phrase, searchFrom);
      if (idx === -1) break;
      spans.push({ start: idx, end: idx + ann.phrase.length, pos: ann.pos });
      searchFrom = idx + ann.phrase.length;
    }
  }
  spans.sort((a, b) => a.start - b.start || b.end - b.start - (a.end - a.start));

  const clean: typeof spans = [];
  let cursor = 0;
  for (const s of spans) {
    if (s.start >= cursor) {
      clean.push(s);
      cursor = s.end;
    }
  }
  if (clean.length === 0) return text;

  const nodes: ReactNode[] = [];
  let pos = 0;
  clean.forEach((m, idx) => {
    if (m.start > pos) {
      nodes.push(text.slice(pos, m.start));
    }
    nodes.push(
      <span key={`${m.start}-${idx}`} className={`pos-mark ${posClass(m.pos)}`}>
        {text.slice(m.start, m.end)}
      </span>
    );
    pos = m.end;
  });
  if (pos < text.length) {
    nodes.push(text.slice(pos));
  }
  return nodes;
}

function categoryBadgeClass(cat: RequirementSpec["category"]): string {
  if (cat === "business_rule") return "br";
  if (cat === "non_functional") return "nfr";
  return "";
}

function categoryLabel(cat: RequirementSpec["category"]): string {
  switch (cat) {
    case "functional":
      return "功能";
    case "business_rule":
      return "规则";
    case "non_functional":
      return "性能";
    case "goal":
      return "目标";
  }
}

export function RequirementsWorkbench({
  project,
  traceability,
  subTab,
  glossaryOpen,
  selection,
  busy,
  onChangeSubTab,
  onToggleGlossary,
  onSelectClause,
  onSelectRequirement,
  onJumpToDiagram,
  onCommitBatch,
  onImportPlainText,
  onImportDocx,
  onOpenScaffoldWizard,
}: RequirementsWorkbenchProps) {
  const [reqFilter, setReqFilter] = useState<ReqFilterKey>("all");
  const [matrixFilter, setMatrixFilter] = useState<"all" | "incomplete" | "assumption" | "undrawn" | "closed">("all");
  const [selectedClauseId, setSelectedClauseId] = useState<string | null>(null);
  const [expandedReqId, setExpandedReqId] = useState<string | null>(null);
  const [importOpen, setImportOpen] = useState(false);
  const [importTitle, setImportTitle] = useState("补充业务需求片段");
  const [importText, setImportText] = useState("");

  const sourceDocs = Object.values(project.source_documents);
  const glossaryList = Object.values(project.glossary);
  const rows = traceability.rows;
  const metrics = traceability.metrics;

  const doneCount = metrics.full_loop_requirements;
  const confirmCount =
    metrics.assumption_requirements + metrics.question_requirements;
  const undrawnCount = rows.filter(
    (r) =>
      r.status === "confirmed" &&
      (r.conclusion === "shallow" || r.conclusion === "uncovered")
  ).length;
  const pendingCount = rows.filter((r) => r.conclusion !== "full_loop").length;

  const curSummaryFilter = subTab === "split" ? reqFilter : matrixFilter;
  const toggleSummaryFilter = (
    target: "closed" | "assumption" | "undrawn"
  ) => {
    if (subTab === "split") {
      setReqFilter((prev) => (prev === target ? "all" : target));
    } else {
      setMatrixFilter((prev) => (prev === target ? "all" : target));
    }
  };

  const activeClauseId =
    selection.type === "source" ? selection.clauseId : selectedClauseId;

  const expandedReq: RequirementSpec | null = expandedReqId
    ? (project.requirements[expandedReqId] ?? null)
    : null;

  const mappedClauseIds = new Set<string>();
  const clauseStatusMap = new Map<string, "mapped" | "assumption" | "unmapped">();
  for (const req of Object.values(project.requirements)) {
    for (const cid of req.source_clause_ids) {
      mappedClauseIds.add(cid);
      const prev = clauseStatusMap.get(cid);
      if (req.status !== "confirmed") {
        clauseStatusMap.set(cid, "assumption");
      } else if (!prev) {
        clauseStatusMap.set(cid, "mapped");
      }
    }
  }

  const visibleRows = rows.filter((row) => {
    if (reqFilter === "issues") return row.conclusion !== "full_loop";
    if (reqFilter === "assumption") return row.status !== "confirmed";
    if (reqFilter === "undrawn") {
      return (
        row.status === "confirmed" &&
        (row.conclusion === "shallow" || row.conclusion === "uncovered")
      );
    }
    if (reqFilter === "closed") return row.conclusion === "full_loop";
    return true;
  });

  const filteredMatrixRows = rows.filter((row) => {
    if (matrixFilter === "incomplete") return row.conclusion !== "full_loop";
    if (matrixFilter === "assumption") return row.status !== "confirmed";
    if (matrixFilter === "undrawn") {
      return (
        row.status === "confirmed" &&
        (row.conclusion === "shallow" || row.conclusion === "uncovered")
      );
    }
    if (matrixFilter === "closed") return row.conclusion === "full_loop";
    return true;
  });

  const allSynced = pendingCount === 0 && confirmCount === 0 && rows.length > 0;

  return (
    <div className="req-view-container">
      {/* 42px 顶部极简导览栏 */}
      <div className="req-topbar">
        <div className="req-step-switch">
          <button
            className={`req-step-btn${subTab === "split" ? " active" : ""}`}
            onClick={() => onChangeSubTab("split")}
          >
            ① 原文 ➔ 需求拆解
          </button>
          <button
            className={`req-step-btn${subTab === "matrix" ? " active" : ""}`}
            onClick={() => onChangeSubTab("matrix")}
          >
            ② 需求 ➔ 设计覆盖核对
          </button>
        </div>

        <div className="req-summary-strip">
          <span>共 {rows.length} 条需求：</span>
          <button
            className={`summary-filter-pill ok${curSummaryFilter === "closed" ? " active" : ""}`}
            onClick={() => toggleSummaryFilter("closed")}
          >
            ✓ {doneCount} 已完成
          </button>
          <span>·</span>
          <button
            className={`summary-filter-pill warn${curSummaryFilter === "assumption" ? " active" : ""}`}
            onClick={() => toggleSummaryFilter("assumption")}
          >
            ❓ {confirmCount} 待确认
          </button>
          <span>·</span>
          <button
            className={`summary-filter-pill danger${curSummaryFilter === "undrawn" ? " active" : ""}`}
            onClick={() => toggleSummaryFilter("undrawn")}
          >
            ✗ {undrawnCount} 未画完
          </button>
        </div>

        <div className="req-topbar-actions">
          <button
            className={`req-quiet-btn${glossaryOpen ? " active" : ""}`}
            onClick={() => onToggleGlossary(!glossaryOpen)}
            title="打开候选领域对象与统一术语词典"
          >
            领域词典 ({glossaryList.length})
          </button>
          <button
            className={`req-quiet-btn${importOpen ? " active" : ""}`}
            onClick={() => setImportOpen((v) => !v)}
            title="粘贴需求文本或导入 .docx 需求文档"
          >
            + 导入需求
          </button>
          <button
            className={`req-scaffold-btn${allSynced ? " synced" : ""}`}
            onClick={onOpenScaffoldWizard}
            title="打开 L0 ➔ L1 ➔ L2 三阶渐进建模草图生成向导"
          >
            {allSynced
              ? "✓ 模型已同步"
              : `生成草图 (${pendingCount > 0 ? `${pendingCount} 待落地` : `${confirmCount} 待确认`}) ➔`}
          </button>
        </div>
      </div>

      {/* 空架构图引导横幅 */}
      {Object.keys(project.diagrams).length === 0 && (
        <div className="req-empty-diagram-banner">
          <span>
            当前尚无架构图（覆盖核对 0/{rows.length}），可完成需求确认后点击「生成建模草图」一键生成 L0 ➔ L1 ➔ L2 分层模型。
          </span>
          <button className="qe-btn primary" onClick={onOpenScaffoldWizard}>
            打开生成向导 ➔
          </button>
        </div>
      )}

      {/* 术语词典浮层 */}
      {glossaryOpen && (
        <div className="glossary-popover">
          <div className="glossary-popover-head">
            <span>候选领域对象与统一术语词典 ({glossaryList.length} 项)</span>
            <button
              className="icon-btn"
              style={{ width: 20, height: 20 }}
              onClick={() => onToggleGlossary(false)}
            >
              <Icon name="close" size={12} />
            </button>
          </div>
          <div className="glossary-popover-body">
            {glossaryList.length === 0 ? (
              <div
                style={{
                  padding: 14,
                  color: "var(--text-muted)",
                  fontSize: 11.5,
                }}
              >
                当前项目暂无术语定义。导入需求或由 Agent 生成词典后将在此统一约束。
              </div>
            ) : (
              <table className="glossary-table">
                <thead>
                  <tr>
                    <th>中文术语</th>
                    <th>标准英文名</th>
                    <th>禁用同义词</th>
                    <th>业务定义</th>
                  </tr>
                </thead>
                <tbody>
                  {glossaryList.map((g) => (
                    <tr key={g.id}>
                      <td style={{ fontWeight: 600, whiteSpace: "nowrap" }}>
                        {g.term_zh}
                      </td>
                      <td
                        style={{
                          fontFamily: "var(--font-mono)",
                          color: "var(--accent-text)",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {g.term_en}
                      </td>
                      <td>
                        {g.forbidden_synonyms.map((syn) => (
                          <span key={syn} className="forbidden-chip">
                            {syn}
                          </span>
                        ))}
                      </td>
                      <td style={{ color: "var(--text-secondary)" }}>
                        {g.definition}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </div>
      )}

      {/* 粘贴 / Word 导入需求面板 */}
      {importOpen && (
        <div className="req-import-panel">
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 8,
            }}
          >
            <input
              className="field-input"
              style={{ maxWidth: 280, fontWeight: 600 }}
              value={importTitle}
              onChange={(e) => setImportTitle(e.target.value)}
              placeholder="需求源文档标题..."
            />
            <div style={{ display: "flex", gap: 6 }}>
              <button
                className="qe-btn"
                disabled={busy}
                onClick={() => void onImportDocx()}
              >
                导入 Word (.docx)...
              </button>
              <button
                className="qe-btn"
                onClick={() =>
                  setImportText(
                    "买家签收后如对部分商品不满意，可在 7 天内发起部分退款，退款金额按实付比例扣除满减优惠，超过 500 元需财务人工复核，接口 P99 响应需在 300ms 内。"
                  )
                }
              >
                填入示例文本
              </button>
            </div>
          </div>
          <textarea
            className="req-import-textarea"
            value={importText}
            onChange={(e) => setImportText(e.target.value)}
            placeholder="粘贴 Markdown 需求规格、会议纪要或白话需求描述..."
          />
          <div className="req-import-actions">
            <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
              调用 Rust 后端切片引擎自动识别词性并 1 拆 N 生成 FR / BR / NFR 初稿
            </span>
            <div style={{ display: "flex", gap: 6 }}>
              <button
                className="tx-action-btn"
                onClick={() => setImportOpen(false)}
              >
                取消
              </button>
              <button
                className="tx-action-btn primary"
                disabled={busy || !importText.trim()}
                onClick={async () => {
                  await onImportPlainText(importTitle, importText, true);
                  setImportOpen(false);
                  setImportText("");
                }}
              >
                拆解为专业需求
              </button>
            </div>
          </div>
        </div>
      )}

      {/* 子视图 1：① 原文 ➔ 需求拆解 */}
      {subTab === "split" ? (
        <div className="req-split-columns">
          {/* 左栏：连续纸面原文 */}
          <div className="req-col-pane left-pane">
            <div className="req-pane-header">
              <span style={{ fontWeight: 600, fontSize: 12 }}>
                原始输入（Word 文档 / 口述原话）
              </span>
              <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
                点击段落查看词性标注与 1:N 规格聚光灯
              </span>
            </div>
            <div
              className="req-pane-scroll src-paper-scroll"
              onClick={() => setSelectedClauseId(null)}
            >
              {sourceDocs.length === 0 ? (
                <div
                  className="src-paper-sheet"
                  style={{ color: "var(--text-muted)", textAlign: "center" }}
                >
                  暂无原始需求文档，请点击右上角「+ 粘贴/导入需求」导入文本或 `.docx` 文件。
                </div>
              ) : (
                sourceDocs.map((doc) => (
                  <div className="src-paper-sheet" key={doc.id}>
                    <div className="src-paper-doc-title">{doc.title}</div>
                    {doc.clauses.map((clause) => {
                      const isSel = activeClauseId === clause.id;
                      const isLinkedFromExpanded = !!(
                        expandedReq &&
                        expandedReq.source_clause_ids.includes(clause.id)
                      );
                      const status =
                        clauseStatusMap.get(clause.id) ?? "unmapped";
                      const linkedReqs = Object.values(
                        project.requirements
                      ).filter((r) => r.source_clause_ids.includes(clause.id));

                      return (
                        <div
                          key={clause.id}
                          className={`src-para${isSel ? " active" : ""}${
                            isLinkedFromExpanded ? " linked-src-highlight" : ""
                          }`}
                          data-src-status={status}
                          onClick={(ev) => {
                            ev.stopPropagation();
                            const nextId = isSel ? null : clause.id;
                            setSelectedClauseId(nextId);
                            if (nextId) {
                              onSelectClause(doc.id, clause.id);
                            }
                          }}
                        >
                          {isSel && (
                            <div className="src-para-head">
                              <span className="src-clause-id">
                                {clause.code}{" "}
                                {clause.section ? `· ${clause.section}` : ""}
                              </span>
                              {linkedReqs.length > 0 && (
                                <span className="src-split-hint-pill">
                                  ➔ 拆出 {linkedReqs.length} 项规格
                                </span>
                              )}
                            </div>
                          )}
                          <span>{renderAnnotatedText(clause, isSel)}</span>
                          {isSel && (
                            <div className="pos-legend-bar">
                              <span>下划线图例:</span>
                              <span>
                                <span
                                  className="pos-legend-dot"
                                  style={{ background: "#3B82F6" }}
                                />
                                蓝=对象名词
                              </span>
                              <span>
                                <span
                                  className="pos-legend-dot"
                                  style={{ background: "#8B5CF6" }}
                                />
                                紫=行为动词
                              </span>
                              <span>
                                <span
                                  className="pos-legend-dot"
                                  style={{ background: "#06B6D4" }}
                                />
                                青=性能/规则约束
                              </span>
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                ))
              )}
            </div>
          </div>

          <div
            className="split-gutter-arrow"
            title="左：原始输入 ➔ 右：1:N 拆解专业需求"
          >
            ➔
          </div>

          {/* 右栏：聚光灯单行清单 + 手风琴 */}
          <div className="req-col-pane right-pane">
            <div className="req-pane-header">
              <span style={{ fontWeight: 600, fontSize: 12 }}>
                拆解出的专业需求（共 {rows.length} 条）
              </span>
              <div className="matrix-filter-group">
                <button
                  className={`matrix-filter-btn${reqFilter === "all" ? " active" : ""}`}
                  onClick={() => setReqFilter("all")}
                >
                  全部
                </button>
                <button
                  className={`matrix-filter-btn${reqFilter === "issues" ? " active" : ""}`}
                  onClick={() => setReqFilter("issues")}
                >
                  仅看问题项 ({pendingCount})
                </button>
              </div>
            </div>

            <div className="req-pane-scroll">
              <div className="req-list-wrap">
                {visibleRows.length === 0 ? (
                  <div
                    style={{
                      padding: "28px 12px",
                      textAlign: "center",
                      color: "var(--text-muted)",
                    }}
                  >
                    当前筛选条件下暂无需求项
                  </div>
                ) : (
                  visibleRows.map((row) => {
                    const req = project.requirements[row.requirement_id];
                    if (!req) return null;
                    const isLinkedToSrc = !!(
                      activeClauseId &&
                      req.source_clause_ids.includes(activeClauseId)
                    );
                    const isDimmed = !!(activeClauseId && !isLinkedToSrc);
                    const isExpanded = expandedReqId === req.id;
                    const isPending = req.status !== "confirmed";
                    const missCount = row.missing_ooad_members.length;
                    const firstMetric = req.ooad.metrics[0];
                    const allRefs = [...row.flow_elements, ...row.model_db_elements];
                    const uniqueRefs = Array.from(
                      new Map(allRefs.map((e) => [e.element_id, e])).values()
                    );

                    return (
                      <div
                        key={req.id}
                        className={`req-item-row${isLinkedToSrc ? " linked-highlight" : ""}${
                          isDimmed ? " is-dimmed" : ""
                        }${isExpanded ? " expanded" : ""}`}
                      >
                        <div
                          className="req-item-main"
                          onClick={() => {
                            setExpandedReqId((prev) =>
                              prev === req.id ? null : req.id
                            );
                            onSelectRequirement(req.id);
                          }}
                        >
                          <div className="req-item-left">
                            <span
                              className={`req-cat-tag ${categoryBadgeClass(req.category)}`}
                            >
                              {req.code} {categoryLabel(req.category)}
                            </span>
                            <span className="req-item-title" title={req.title}>
                              {req.title}
                            </span>
                          </div>
                          <div className="req-item-right">
                            {req.category === "non_functional" && firstMetric && (
                              <span className="nfr-metric-pill">
                                {firstMetric.value}
                              </span>
                            )}
                            {missCount > 0 && (
                              <span className="ooad-gap-badge">
                                缺 {missCount} 成员
                              </span>
                            )}
                            {isPending ? (
                              <>
                                <span className="status-pill warn">❓ 待确认</span>
                                <button
                                  className="tx-action-btn primary"
                                  disabled={busy}
                                  style={{
                                    height: 22,
                                    padding: "0 8px",
                                    fontSize: 11,
                                  }}
                                  onClick={(ev) => {
                                    ev.stopPropagation();
                                    void onCommitBatch(`确认需求 ${req.code}`, [
                                      {
                                        op: "confirm_requirement",
                                        id: req.id,
                                        resolved_note: req.gap_note ?? "已人工拍板确认",
                                      },
                                    ]);
                                  }}
                                >
                                  确认采纳
                                </button>
                              </>
                            ) : row.conclusion === "full_loop" ? (
                              <span className="status-pill ok">
                                ✓ 已设计 ({uniqueRefs.length}处)
                              </span>
                            ) : row.conclusion === "shallow" ? (
                              <span className="status-pill warn">
                                ⚠ 浅层覆盖
                              </span>
                            ) : (
                              <span className="status-pill danger">✗ 未画图</span>
                            )}
                          </div>
                        </div>

                        {isPending && (
                          <div className="req-followup-line">
                            💡 {req.gap_note || "该假设/待确认条款需人工拍板确认。"}
                          </div>
                        )}

                        {isExpanded && (
                          <div className="req-item-drawer">
                            <div
                              style={{
                                fontSize: 11.5,
                                color: "var(--text-secondary)",
                                lineHeight: 1.55,
                              }}
                            >
                              {req.description}
                            </div>

                            {/* OOAD 四维动名词拆解 + 一键 [+ 补建] */}
                            {(req.ooad.objects.length > 0 ||
                              req.ooad.behaviors.length > 0 ||
                              req.ooad.attributes.length > 0 ||
                              req.ooad.metrics.length > 0) && (
                              <div className="ooad-drawer-box">
                                {req.ooad.objects.length > 0 && (
                                  <div className="ooad-drawer-row">
                                    <span className="ooad-row-label">🟦 对象</span>
                                    <div className="ooad-chip-group">
                                      {req.ooad.objects.map((obj, idx) => {
                                        const el = obj.element_id
                                          ? project.elements[obj.element_id]
                                          : null;
                                        return (
                                          <span
                                            key={`${obj.term}-${idx}`}
                                            className={`ooad-chip obj${!el ? " missing" : ""}`}
                                          >
                                            <span>
                                              {obj.term} ➔ {obj.target}
                                            </span>
                                          </span>
                                        );
                                      })}
                                    </div>
                                  </div>
                                )}

                                {req.ooad.behaviors.length > 0 && (
                                  <div className="ooad-drawer-row">
                                    <span className="ooad-row-label">🟣 行为</span>
                                    <div className="ooad-chip-group">
                                      {req.ooad.behaviors.map((beh, idx) => {
                                        const missing = row.missing_ooad_members.find(
                                          (m) =>
                                            m.kind === beh.kind &&
                                            m.member_name === beh.member_name
                                        );
                                        const targetId =
                                          missing?.target_element_id ??
                                          beh.target_element_id;
                                        return (
                                          <span
                                            key={`${beh.member_name}-${idx}`}
                                            className={`ooad-chip act${missing ? " missing" : ""}`}
                                          >
                                            <span>
                                              {beh.term} ({beh.member_name})
                                            </span>
                                            {missing && targetId && (
                                              <button
                                                className="ooad-prov-btn"
                                                disabled={busy}
                                                onClick={() =>
                                                  void onCommitBatch(
                                                    `补建行为 ${beh.member_dsl}`,
                                                    [
                                                      buildProvisionOoadMemberOp(
                                                        req.id,
                                                        targetId,
                                                        beh.kind,
                                                        beh.member_dsl
                                                      ),
                                                    ]
                                                  )
                                                }
                                              >
                                                + 补建
                                              </button>
                                            )}
                                          </span>
                                        );
                                      })}
                                    </div>
                                  </div>
                                )}

                                {req.ooad.attributes.length > 0 && (
                                  <div className="ooad-drawer-row">
                                    <span className="ooad-row-label">🟩 属性</span>
                                    <div className="ooad-chip-group">
                                      {req.ooad.attributes.map((attr, idx) => {
                                        const missing = row.missing_ooad_members.find(
                                          (m) =>
                                            m.kind === attr.kind &&
                                            m.member_name === attr.member_name
                                        );
                                        const targetId =
                                          missing?.target_element_id ??
                                          attr.target_element_id;
                                        return (
                                          <span
                                            key={`${attr.member_name}-${idx}`}
                                            className={`ooad-chip attr${missing ? " missing" : ""}`}
                                          >
                                            <span>
                                              {attr.term} ({attr.member_name})
                                            </span>
                                            {missing && targetId && (
                                              <button
                                                className="ooad-prov-btn"
                                                disabled={busy}
                                                onClick={() =>
                                                  void onCommitBatch(
                                                    `补建属性 ${attr.member_dsl}`,
                                                    [
                                                      buildProvisionOoadMemberOp(
                                                        req.id,
                                                        targetId,
                                                        attr.kind,
                                                        attr.member_dsl
                                                      ),
                                                    ]
                                                  )
                                                }
                                              >
                                                + 补建
                                              </button>
                                            )}
                                          </span>
                                        );
                                      })}
                                    </div>
                                  </div>
                                )}

                                {req.ooad.metrics.length > 0 && (
                                  <div className="ooad-drawer-row">
                                    <span className="ooad-row-label">🟧 约束</span>
                                    <div className="ooad-chip-group">
                                      {req.ooad.metrics.map((mt, idx) => (
                                        <span key={idx} className="ooad-chip metric">
                                          {mt.label}：{mt.value}
                                        </span>
                                      ))}
                                    </div>
                                  </div>
                                )}
                              </div>
                            )}

                            {/* 验收标准印证 */}
                            {req.acceptance_criteria.length > 0 && (
                              <div className="req-ac-list">
                                {req.acceptance_criteria.map((ac) => {
                                  const verified =
                                    ac.verified_by_element_ids.length > 0 ||
                                    ac.verified_by_relation_ids.length > 0;
                                  return (
                                    <div key={ac.id} className="req-ac-row">
                                      <span>
                                        <strong style={{ fontFamily: "var(--font-mono)" }}>
                                          {ac.code}
                                        </strong>{" "}
                                        · {ac.description}
                                      </span>
                                      <span
                                        className={`status-pill ${verified ? "ok" : "muted"}`}
                                      >
                                        {verified ? "✓ 已印证" : "○ 待印证"}
                                      </span>
                                    </div>
                                  );
                                })}
                              </div>
                            )}

                            {/* 跨图跳转胶囊 */}
                            <div className="req-capsule-row">
                              {uniqueRefs.length === 0 ? (
                                <span
                                  style={{
                                    fontSize: 11,
                                    color: "var(--status-danger)",
                                  }}
                                >
                                  ✗ 尚未在任何设计图中绘制承接图元
                                </span>
                              ) : (
                                uniqueRefs.map((elRef) => {
                                  const firstDiagId = elRef.diagram_ids[0];
                                  const diag = firstDiagId
                                    ? project.diagrams[firstDiagId]
                                    : null;
                                  return (
                                    <button
                                      key={elRef.element_id}
                                      className="trace-chip"
                                      onClick={() => {
                                        if (firstDiagId) {
                                          onJumpToDiagram(
                                            firstDiagId,
                                            elRef.element_id
                                          );
                                        }
                                      }}
                                    >
                                      <Icon
                                        name={iconNameForSemanticKind(elRef.kind)}
                                        size={11}
                                      />
                                      <span>
                                        {elRef.name}
                                        {diag ? ` · ${diag.name}` : " (未投影)"}
                                      </span>
                                    </button>
                                  );
                                })
                              )}
                            </div>
                          </div>
                        )}
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          </div>
        </div>
      ) : (
        /* 子视图 2：② 需求 ➔ 设计覆盖核对（清爽核对表，双空间时增设代码现状落地列） */
        (() => {
          const showCodeLandingCol = rows.some(
            (r) => r.code_status !== "not_reversed"
          );
          return (
            <>
              <div className="matrix-toolbar">
                <span style={{ fontSize: 11.5, color: "var(--text-secondary)" }}>
                  核对每条专业需求是否已完整落入「业务与流程设计」与「领域模型与数据表」
                  {showCodeLandingCol ? "及「代码现状落地 (As-Is)」" : ""}
                </span>
                <div className="matrix-filter-group">
                  <button
                    className={`matrix-filter-btn${matrixFilter === "all" ? " active" : ""}`}
                    onClick={() => setMatrixFilter("all")}
                  >
                    全部 ({rows.length})
                  </button>
                  <button
                    className={`matrix-filter-btn${matrixFilter === "incomplete" ? " active" : ""}`}
                    onClick={() => setMatrixFilter("incomplete")}
                  >
                    仅看未完成项 ({pendingCount})
                  </button>
                </div>
              </div>

              <div className="matrix-scroll">
                <table className="trace-matrix-table">
                  <thead>
                    <tr>
                      <th>专业需求</th>
                      <th>业务与流程设计</th>
                      <th>领域模型与数据表</th>
                      {showCodeLandingCol && <th>代码现状落地 (As-Is)</th>}
                      <th>覆盖状态</th>
                    </tr>
                  </thead>
                  <tbody>
                    {filteredMatrixRows.length === 0 ? (
                      <tr>
                        <td
                          colSpan={showCodeLandingCol ? 5 : 4}
                          style={{
                            textAlign: "center",
                            padding: 24,
                            color: "var(--text-muted)",
                          }}
                        >
                          当前筛选条件下无匹配需求项
                        </td>
                      </tr>
                    ) : (
                      filteredMatrixRows.map((row) => {
                        const req = project.requirements[row.requirement_id];
                        const isPending = row.status !== "confirmed";
                        return (
                          <tr
                            key={row.requirement_id}
                            onClick={() => onSelectRequirement(row.requirement_id)}
                            style={{ cursor: "pointer" }}
                          >
                            <td style={{ minWidth: 220 }}>
                              <div
                                style={{
                                  display: "flex",
                                  alignItems: "center",
                                  gap: 6,
                                }}
                              >
                                <span
                                  className={`req-code-badge ${categoryBadgeClass(row.category)}`}
                                >
                                  {row.code}
                                </span>
                                <span style={{ fontWeight: 600 }}>{row.title}</span>
                              </div>
                              {isPending && req?.gap_note && (
                                <div
                                  style={{
                                    marginTop: 4,
                                    fontSize: 11,
                                    color: "var(--status-warn)",
                                  }}
                                >
                                  💡 {req.gap_note}
                                </div>
                              )}
                            </td>

                            <td>
                              {row.flow_elements.length === 0 ? (
                                <span style={{ color: "var(--text-muted)" }}>-</span>
                              ) : (
                                <div className="matrix-cell-chips">
                                  {row.flow_elements.map((elRef) => (
                                    <button
                                      key={elRef.element_id}
                                      className="trace-chip"
                                      onClick={(ev) => {
                                        ev.stopPropagation();
                                        if (elRef.diagram_ids[0]) {
                                          onJumpToDiagram(
                                            elRef.diagram_ids[0],
                                            elRef.element_id
                                          );
                                        }
                                      }}
                                    >
                                      <Icon
                                        name={iconNameForSemanticKind(elRef.kind)}
                                        size={11}
                                      />
                                      <span>{elRef.name}</span>
                                    </button>
                                  ))}
                                </div>
                              )}
                            </td>

                            <td>
                              {row.model_db_elements.length === 0 ? (
                                <span style={{ color: "var(--text-muted)" }}>-</span>
                              ) : (
                                <div className="matrix-cell-chips">
                                  {row.model_db_elements.map((elRef) => (
                                    <button
                                      key={elRef.element_id}
                                      className="trace-chip"
                                      onClick={(ev) => {
                                        ev.stopPropagation();
                                        if (elRef.diagram_ids[0]) {
                                          onJumpToDiagram(
                                            elRef.diagram_ids[0],
                                            elRef.element_id
                                          );
                                        }
                                      }}
                                    >
                                      <Icon
                                        name={iconNameForSemanticKind(elRef.kind)}
                                        size={11}
                                      />
                                      <span>{elRef.name}</span>
                                    </button>
                                  ))}
                                </div>
                              )}
                            </td>

                            {showCodeLandingCol && (
                              <td>
                                <div className="matrix-code-landing-cell">
                                  <span
                                    className={`status-pill ${
                                      row.code_status === "landed"
                                        ? "ok"
                                        : row.code_status === "partial"
                                          ? "warn"
                                          : "danger"
                                    }`}
                                  >
                                    {row.code_status === "landed"
                                      ? "✓ 已落地"
                                      : row.code_status === "partial"
                                        ? "◐ 部分落地"
                                        : "○ 待编码"}
                                  </span>
                                  {row.code_elements.length > 0 && (
                                    <div className="matrix-cell-chips">
                                      {row.code_elements.map((elRef) => (
                                        <button
                                          key={elRef.element_id}
                                          type="button"
                                          className="trace-chip"
                                          onClick={(ev) => {
                                            ev.stopPropagation();
                                            if (elRef.diagram_ids[0]) {
                                              onJumpToDiagram(
                                                elRef.diagram_ids[0],
                                                elRef.element_id
                                              );
                                            }
                                          }}
                                        >
                                          <Icon
                                            name={iconNameForSemanticKind(elRef.kind)}
                                            size={11}
                                          />
                                          <span>{elRef.name}</span>
                                        </button>
                                      ))}
                                    </div>
                                  )}
                                </div>
                              </td>
                            )}

                            <td style={{ whiteSpace: "nowrap" }}>
                              {row.conclusion === "full_loop" ? (
                                <span className="status-pill ok">✓ 已完整覆盖</span>
                              ) : isPending ? (
                                <div
                                  style={{
                                    display: "inline-flex",
                                    alignItems: "center",
                                    gap: 6,
                                  }}
                                >
                                  <span className="status-pill warn">
                                    ❓ 待确认细节
                                  </span>
                                  <button
                                    className="qe-btn"
                                    disabled={busy}
                                    onClick={(ev) => {
                                      ev.stopPropagation();
                                      void onCommitBatch(`确认需求 ${row.code}`, [
                                        {
                                          op: "confirm_requirement",
                                          id: row.requirement_id,
                                          resolved_note: "已人工拍板确认",
                                        },
                                      ]);
                                    }}
                                  >
                                    确认
                                  </button>
                                </div>
                              ) : row.conclusion === "shallow" ? (
                                <span className="status-pill warn">
                                  ⚠ 缺模型或成员 ({row.missing_ooad_members.length})
                                </span>
                              ) : (
                                <span className="status-pill danger">✗ 尚未设计</span>
                              )}
                            </td>
                          </tr>
                        );
                      })
                    )}
                  </tbody>
                </table>
              </div>
            </>
          );
        })()
      )}
    </div>
  );
}
