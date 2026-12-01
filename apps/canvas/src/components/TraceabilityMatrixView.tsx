/**
 * 独立 `matrix` 图表渲染视图：双向需求与架构设计追溯矩阵。
 *
 * 解决在项目树或标签栏打开 `kind === "matrix"` 图表时因 `nodes = []` 导致画布空白的问题，
 * 提供需求覆盖统计概览、需求类型/状态与关键词检索、以及 4 列双向追溯表格与跨图跳转能力。
 */

import { useMemo, useState } from "react";
import {
  buildDiagramBreadcrumbs,
  buildElementDiagramIndex,
  buildMatrixRowLinksMap,
  formatInlineBilingualName,
  resolveDisplayName,
} from "../store/workbenchHelpers";
import type {
  DiagramDocument,
  NamingMode,
  ProjectDocument,
  RequirementCategory,
  TraceabilityReport,
  WorkbenchSelection,
} from "../types/model";
import { Icon, iconNameForSemanticKind } from "./Icon";

export interface TraceabilityMatrixViewProps {
  project: ProjectDocument;
  traceability: TraceabilityReport;
  activeDiagram: DiagramDocument;
  selection: WorkbenchSelection;
  namingMode: NamingMode;
  onSelect: (sel: WorkbenchSelection) => void;
  onActivateDiagram: (diagramId: string, highlightElementId?: string | null) => void;
}

type CategoryFilter = "all" | RequirementCategory;
type StatusFilter = "all" | "full_loop" | "shallow" | "uncovered" | "pending";

function categoryLabel(cat: RequirementCategory): string {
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

function categoryBadgeClass(cat: RequirementCategory): string {
  if (cat === "business_rule") return "br";
  if (cat === "non_functional") return "nfr";
  return "";
}

export function TraceabilityMatrixView({
  project,
  traceability,
  activeDiagram,
  selection,
  namingMode,
  onSelect,
  onActivateDiagram,
}: TraceabilityMatrixViewProps) {
  const [categoryFilter, setCategoryFilter] = useState<CategoryFilter>("all");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [keyword, setKeyword] = useState("");

  const breadcrumbs = useMemo(
    () => buildDiagramBreadcrumbs(project.diagrams, activeDiagram.id),
    [project.diagrams, activeDiagram.id]
  );

  const rowLinksMap = useMemo(
    () => buildMatrixRowLinksMap(project, traceability),
    [project, traceability]
  );

  const elementDiagramIndex = useMemo(
    () => buildElementDiagramIndex(project),
    [project]
  );

  const rows = traceability.rows;
  const metrics = traceability.metrics;

  const totalReqs = metrics.total_requirements || rows.length;
  const coveragePct =
    totalReqs > 0 ? Math.round(metrics.deep_coverage_rate * 100) : 0;
  const acPct =
    metrics.total_acceptance_criteria > 0
      ? Math.round(metrics.ac_verification_rate * 100)
      : 0;
  const uncoveredCount = metrics.uncovered_requirements;
  const pendingCount =
    metrics.assumption_requirements + metrics.question_requirements;

  const categoryCounts = useMemo(() => {
    const counts: Record<RequirementCategory, number> = {
      functional: 0,
      business_rule: 0,
      non_functional: 0,
      goal: 0,
    };
    for (const r of rows) {
      counts[r.category] = (counts[r.category] ?? 0) + 1;
    }
    return counts;
  }, [rows]);

  const filteredRows = useMemo(() => {
    const q = keyword.trim().toLowerCase();
    return rows.filter((row) => {
      if (categoryFilter !== "all" && row.category !== categoryFilter) {
        return false;
      }
      if (statusFilter === "full_loop" && row.conclusion !== "full_loop") {
        return false;
      }
      if (statusFilter === "shallow" && row.conclusion !== "shallow") {
        return false;
      }
      if (statusFilter === "uncovered" && row.conclusion !== "uncovered") {
        return false;
      }
      if (statusFilter === "pending" && row.status === "confirmed") {
        return false;
      }
      if (!q) return true;

      const req = project.requirements[row.requirement_id];
      const links = rowLinksMap[row.requirement_id];
      const haystack: string[] = [
        row.code,
        row.title,
        req?.description ?? "",
        ...(req?.acceptance_criteria.flatMap((ac) => [ac.code, ac.description]) ??
          []),
        ...(links?.designElements.flatMap((el) => [
          el.name,
          el.logicalName ?? "",
          ...el.diagramIds.map((did) => project.diagrams[did]?.name ?? ""),
        ]) ?? []),
        ...(links?.testCases.flatMap((tc) => [
          tc.name,
          tc.logicalName ?? "",
          ...tc.diagramIds.map((did) => project.diagrams[did]?.name ?? ""),
        ]) ?? []),
      ];
      return haystack.some((text) => text.toLowerCase().includes(q));
    });
  }, [
    rows,
    categoryFilter,
    statusFilter,
    keyword,
    project.requirements,
    project.diagrams,
    rowLinksMap,
  ]);

  const toggleStatusFilter = (target: StatusFilter) => {
    setStatusFilter((prev) => (prev === target ? "all" : target));
  };

  const selectedReqId =
    selection.type === "requirement" ? selection.requirementId : null;
  const showCodeLandingCol = rows.some(
    (r) => r.code_status !== "not_reversed"
  );

  return (
    <div className="matrix-view-shell">
      {/* 顶部标题与面包屑导览 */}
      <div className="matrix-view-header">
        <div className="matrix-view-title-group">
          {breadcrumbs.length > 1 && (
            <div className="hierarchy-breadcrumb" style={{ boxShadow: "none", padding: "2px 8px" }}>
              <button
                className="bc-link"
                onClick={() => onActivateDiagram(breadcrumbs[0].diagramId)}
              >
                {resolveDisplayName(project.name, project.logical_name, namingMode)}
              </button>
              {breadcrumbs.map((crumb, idx) => (
                <span
                  key={crumb.diagramId}
                  style={{ display: "inline-flex", alignItems: "center", gap: 4 }}
                >
                  <span style={{ color: "var(--text-muted)" }}>›</span>
                  {idx < breadcrumbs.length - 1 ? (
                    <button
                      className="bc-link"
                      onClick={() => onActivateDiagram(crumb.diagramId)}
                    >
                      {resolveDisplayName(crumb.name, crumb.logicalName, namingMode)}
                    </button>
                  ) : (
                    <span className="bc-current">
                      {resolveDisplayName(crumb.name, crumb.logicalName, namingMode)}
                    </span>
                  )}
                </span>
              ))}
              {activeDiagram.parent_diagram_id && (
                <button
                  className="bc-back-btn"
                  onClick={() =>
                    onActivateDiagram(
                      activeDiagram.parent_diagram_id!,
                      activeDiagram.owner_element_id ?? null
                    )
                  }
                >
                  ↑ 返回父图
                </button>
              )}
            </div>
          )}

          <div className="matrix-title-line">
            <span className="matrix-level-badge">{activeDiagram.level}</span>
            <h2 className="matrix-view-title">
              {formatInlineBilingualName(
                activeDiagram.name,
                activeDiagram.logical_name,
                namingMode
              )}
            </h2>
            <span className="matrix-view-subtitle">
              双向需求与架构设计追溯矩阵 · 点击设计元素、图元标签或测试用例可直达对应视图
            </span>
          </div>
        </div>
      </div>

      {/* 统计概览条：需求总数 / 覆盖率 / 验收率 / 无覆盖缺口数 */}
      <div className="matrix-overview-strip">
        <button
          type="button"
          className={`matrix-metric-card${statusFilter === "all" ? " active" : ""}`}
          onClick={() => setStatusFilter("all")}
        >
          <span className="matrix-metric-label">需求总数</span>
          <span className="matrix-metric-value">{totalReqs}</span>
          <span className="matrix-metric-sub">
            已确认 {metrics.confirmed_requirements} · 待确认 {pendingCount}
          </span>
        </button>

        <button
          type="button"
          className={`matrix-metric-card ok${statusFilter === "full_loop" ? " active" : ""}`}
          onClick={() => toggleStatusFilter("full_loop")}
        >
          <span className="matrix-metric-label">设计覆盖率</span>
          <span className="matrix-metric-value">{coveragePct}%</span>
          <span className="matrix-metric-sub">
            闭环 {metrics.full_loop_requirements} / {totalReqs}（浅覆盖{" "}
            {metrics.shallow_requirements}）
          </span>
        </button>

        <div className="matrix-metric-card accent">
          <span className="matrix-metric-label">AC 验收率</span>
          <span className="matrix-metric-value">{acPct}%</span>
          <span className="matrix-metric-sub">
            已印证 {metrics.verified_acceptance_criteria} /{" "}
            {metrics.total_acceptance_criteria}
          </span>
        </div>

        <button
          type="button"
          className={`matrix-metric-card${
            uncoveredCount > 0 ? " danger" : " ok"
          }${statusFilter === "uncovered" ? " active" : ""}`}
          onClick={() => toggleStatusFilter("uncovered")}
        >
          <span className="matrix-metric-label">无覆盖缺口数</span>
          <span className="matrix-metric-value">{uncoveredCount}</span>
          <span className="matrix-metric-sub">
            {uncoveredCount > 0
              ? "点击筛选未落地设计的需求缺口"
              : "全部需求均已建立设计映射"}
          </span>
        </button>
      </div>

      {/* 筛选工具条：需求类型 + 状态快速胶囊 + 关键词筛选框 */}
      <div className="matrix-toolbar">
        <div className="matrix-filter-group">
          {(
            [
              ["all", `全部 (${rows.length})`],
              ["functional", `功能 (${categoryCounts.functional})`],
              ["business_rule", `规则 (${categoryCounts.business_rule})`],
              ["non_functional", `性能 (${categoryCounts.non_functional})`],
              ["goal", `目标 (${categoryCounts.goal})`],
            ] as Array<[CategoryFilter, string]>
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              className={`matrix-filter-btn${categoryFilter === key ? " active" : ""}`}
              onClick={() => setCategoryFilter(key)}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="matrix-toolbar-right">
          <div className="matrix-filter-group">
            <button
              type="button"
              className={`matrix-filter-btn${statusFilter === "shallow" ? " active" : ""}`}
              onClick={() => toggleStatusFilter("shallow")}
            >
              浅覆盖 ({metrics.shallow_requirements})
            </button>
            <button
              type="button"
              className={`matrix-filter-btn${statusFilter === "pending" ? " active" : ""}`}
              onClick={() => toggleStatusFilter("pending")}
            >
              待确认 ({pendingCount})
            </button>
          </div>

          <div className="matrix-search-wrap">
            <Icon name="search" size={13} />
            <input
              type="search"
              className="matrix-search-input"
              value={keyword}
              onChange={(ev) => setKeyword(ev.target.value)}
              placeholder="按需求编号、标题、设计元素或 AC 搜索..."
            />
            {keyword && (
              <button
                type="button"
                className="matrix-search-clear"
                title="清空搜索"
                onClick={() => setKeyword("")}
              >
                <Icon name="close" size={11} />
              </button>
            )}
          </div>
        </div>
      </div>

      {/* 4 列双向追溯矩阵表格 */}
      <div className="matrix-scroll">
        <table className="trace-matrix-table">
          <thead>
            <tr>
              <th>需求编号与双语标题</th>
              <th>关联设计元素与图元标签</th>
              <th>关联测试用例与 AC</th>
              {showCodeLandingCol && <th>代码现状落地 (As-Is)</th>}
              <th>覆盖状态</th>
            </tr>
          </thead>
          <tbody>
            {filteredRows.length === 0 ? (
              <tr>
                <td
                  colSpan={showCodeLandingCol ? 5 : 4}
                  style={{
                    textAlign: "center",
                    padding: 32,
                    color: "var(--text-muted)",
                  }}
                >
                  {rows.length === 0
                    ? "当前项目尚未导入或拆解需求条目"
                    : "当前筛选条件下无匹配需求项"}
                </td>
              </tr>
            ) : (
              filteredRows.map((row) => {
                const req = project.requirements[row.requirement_id];
                const links = rowLinksMap[row.requirement_id] ?? {
                  designElements: [],
                  testCases: [],
                };
                const acList = req?.acceptance_criteria ?? [];
                const isSelected = selectedReqId === row.requirement_id;
                const isPending = row.status !== "confirmed";

                return (
                  <tr
                    key={row.requirement_id}
                    className={isSelected ? "matrix-row-selected" : undefined}
                    onClick={() =>
                      onSelect({
                        type: "requirement",
                        requirementId: row.requirement_id,
                      })
                    }
                    style={{ cursor: "pointer" }}
                  >
                    {/* 列 1：需求编号与双语标题 */}
                    <td style={{ minWidth: 240, maxWidth: 340 }}>
                      <div className="matrix-req-head">
                        <span
                          className={`req-code-badge ${categoryBadgeClass(row.category)}`}
                        >
                          {row.code}
                        </span>
                        <span className="matrix-cat-pill">
                          {categoryLabel(row.category)}
                        </span>
                        <span className="matrix-prio-pill">{row.priority}</span>
                      </div>
                      <div className="matrix-req-title">{row.title}</div>
                      {req?.description && req.description.trim() !== row.title.trim() && (
                        <div className="matrix-req-desc">{req.description}</div>
                      )}
                      {isPending && req?.gap_note && (
                        <div className="matrix-req-gap">💡 {req.gap_note}</div>
                      )}
                    </td>

                    {/* 列 2：关联设计元素与图元标签 */}
                    <td style={{ minWidth: 250 }}>
                      {links.designElements.length === 0 ? (
                        <span className="matrix-empty-cell">
                          暂无关联设计元素
                        </span>
                      ) : (
                        <div className="matrix-cell-chips">
                          {links.designElements.map((elRef) => {
                            const displayName = formatInlineBilingualName(
                              elRef.name,
                              elRef.logicalName,
                              namingMode
                            );
                            const primaryDiagId = elRef.diagramIds[0];
                            return (
                              <div
                                key={elRef.elementId}
                                className="matrix-element-chip-group"
                              >
                                <button
                                  type="button"
                                  className="trace-chip"
                                  title={
                                    primaryDiagId
                                      ? `点击跳转至「${
                                          project.diagrams[primaryDiagId]?.name ??
                                          primaryDiagId
                                        }」并聚焦 ${displayName}`
                                      : `选中元素 ${displayName}`
                                  }
                                  onClick={(ev) => {
                                    ev.stopPropagation();
                                    if (primaryDiagId) {
                                      onActivateDiagram(
                                        primaryDiagId,
                                        elRef.elementId
                                      );
                                    } else {
                                      onSelect({
                                        type: "element",
                                        elementId: elRef.elementId,
                                      });
                                    }
                                  }}
                                >
                                  <Icon
                                    name={iconNameForSemanticKind(elRef.kind)}
                                    size={11}
                                  />
                                  <span>{displayName}</span>
                                </button>

                                {elRef.diagramIds.length > 0 ? (
                                  elRef.diagramIds.map((diagId) => {
                                    const diag = project.diagrams[diagId];
                                    const diagLabel = diag
                                      ? resolveDisplayName(
                                          diag.name,
                                          diag.logical_name,
                                          namingMode
                                        )
                                      : diagId;
                                    return (
                                      <button
                                        key={`${elRef.elementId}-${diagId}`}
                                        type="button"
                                        className="matrix-diag-tag"
                                        title={`跳转图表：${diagLabel}`}
                                        onClick={(ev) => {
                                          ev.stopPropagation();
                                          onActivateDiagram(
                                            diagId,
                                            elRef.elementId
                                          );
                                        }}
                                      >
                                        <Icon name="diagram" size={10} />
                                        <span>{diagLabel}</span>
                                      </button>
                                    );
                                  })
                                ) : (
                                  <span className="matrix-unprojected-tag">
                                    未投影
                                  </span>
                                )}
                              </div>
                            );
                          })}
                        </div>
                      )}
                    </td>

                    {/* 列 3：关联测试用例与 AC */}
                    <td style={{ minWidth: 250 }}>
                      {links.testCases.length === 0 && acList.length === 0 ? (
                        <span className="matrix-empty-cell">
                          暂无测试用例 / AC
                        </span>
                      ) : (
                        <div className="matrix-tc-ac-col">
                          {links.testCases.length > 0 && (
                            <div className="matrix-cell-chips">
                              {links.testCases.map((tc) => {
                                const tcTitle = formatInlineBilingualName(
                                  tc.name,
                                  tc.logicalName,
                                  namingMode
                                );
                                const firstDiagId = tc.diagramIds[0];
                                const diag = firstDiagId
                                  ? project.diagrams[firstDiagId]
                                  : null;
                                return (
                                  <button
                                    key={tc.elementId}
                                    type="button"
                                    className="trace-chip matrix-tc-chip"
                                    title={
                                      diag
                                        ? `点击打开「${diag.name}」定位测试用例 ${tcTitle}`
                                        : `选中测试用例 ${tcTitle}`
                                    }
                                    onClick={(ev) => {
                                      ev.stopPropagation();
                                      if (firstDiagId) {
                                        onActivateDiagram(
                                          firstDiagId,
                                          tc.elementId
                                        );
                                      } else {
                                        onSelect({
                                          type: "element",
                                          elementId: tc.elementId,
                                        });
                                      }
                                    }}
                                  >
                                    <Icon name="testcase" size={11} />
                                    <span>{tcTitle}</span>
                                    {diag && (
                                      <span className="matrix-tc-diag">
                                        · {diag.name}
                                      </span>
                                    )}
                                  </button>
                                );
                              })}
                            </div>
                          )}

                          {acList.length > 0 && (
                            <div className="matrix-ac-list">
                              {acList.map((ac) => {
                                const verified =
                                  ac.verified_by_element_ids.length > 0 ||
                                  ac.verified_by_relation_ids.length > 0;
                                return (
                                  <div key={ac.id} className="matrix-ac-item">
                                    <div className="matrix-ac-main">
                                      <span className="matrix-ac-code">
                                        {ac.code}
                                      </span>
                                      <span className="matrix-ac-desc">
                                        {ac.description}
                                      </span>
                                      <span
                                        className={`status-pill ${
                                          verified ? "ok" : "muted"
                                        }`}
                                      >
                                        {verified ? "✓ 已印证" : "○ 待印证"}
                                      </span>
                                    </div>
                                    {ac.verified_by_element_ids.length > 0 && (
                                      <div className="matrix-ac-verifiers">
                                        {ac.verified_by_element_ids.map((elId) => {
                                          const el = project.elements[elId];
                                          if (!el) return null;
                                          const targetDiagId =
                                            elementDiagramIndex[elId]?.[0];
                                          return (
                                            <button
                                              key={`${ac.id}-${elId}`}
                                              type="button"
                                              className="matrix-diag-tag"
                                              onClick={(ev) => {
                                                ev.stopPropagation();
                                                if (targetDiagId) {
                                                  onActivateDiagram(
                                                    targetDiagId,
                                                    elId
                                                  );
                                                } else {
                                                  onSelect({
                                                    type: "element",
                                                    elementId: elId,
                                                  });
                                                }
                                              }}
                                            >
                                              <Icon
                                                name={iconNameForSemanticKind(el.kind)}
                                                size={10}
                                              />
                                              <span>
                                                {formatInlineBilingualName(
                                                  el.name,
                                                  el.logical_name,
                                                  namingMode
                                                )}
                                              </span>
                                            </button>
                                          );
                                        })}
                                      </div>
                                    )}
                                  </div>
                                );
                              })}
                            </div>
                          )}
                        </div>
                      )}
                    </td>

                    {/* 列 4（可选）：代码现状落地 (As-Is) */}
                    {showCodeLandingCol && (
                      <td style={{ minWidth: 180 }}>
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
                              {row.code_elements.map((elRef) => {
                                const codeEl = project.elements[elRef.element_id];
                                const codeDisplay = formatInlineBilingualName(
                                  elRef.name,
                                  codeEl?.logical_name,
                                  namingMode
                                );
                                const firstDiagId = elRef.diagram_ids[0];
                                return (
                                  <button
                                    key={elRef.element_id}
                                    type="button"
                                    className="trace-chip"
                                    title={
                                      firstDiagId
                                        ? `点击打开逆向图「${project.diagrams[firstDiagId]?.name ?? firstDiagId}」并定位 ${codeDisplay}`
                                        : `选中逆向元素 ${codeDisplay}`
                                    }
                                    onClick={(ev) => {
                                      ev.stopPropagation();
                                      if (firstDiagId) {
                                        onActivateDiagram(
                                          firstDiagId,
                                          elRef.element_id
                                        );
                                      } else {
                                        onSelect({
                                          type: "element",
                                          elementId: elRef.element_id,
                                        });
                                      }
                                    }}
                                  >
                                    <Icon
                                      name={iconNameForSemanticKind(elRef.kind)}
                                      size={11}
                                    />
                                    <span>{codeDisplay}</span>
                                  </button>
                                );
                              })}
                            </div>
                          )}
                        </div>
                      </td>
                    )}

                    {/* 列 5：覆盖状态 */}
                    <td style={{ whiteSpace: "nowrap" }}>
                      <div className="matrix-status-cell">
                        {row.conclusion === "full_loop" ? (
                          <span className="status-pill ok">✓ 已闭环覆盖</span>
                        ) : isPending ? (
                          <span className="status-pill warn">❓ 待确认细节</span>
                        ) : row.conclusion === "shallow" ? (
                          <span className="status-pill warn">
                            ⚠ 浅覆盖
                            {row.missing_ooad_members.length > 0
                              ? ` (缺 ${row.missing_ooad_members.length} 成员)`
                              : ""}
                          </span>
                        ) : (
                          <span className="status-pill danger">✗ 无覆盖缺口</span>
                        )}

                        {row.ac_total > 0 && (
                          <span className="matrix-ac-progress">
                            AC {row.ac_verified}/{row.ac_total} 已印证
                          </span>
                        )}
                      </div>
                    </td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}
