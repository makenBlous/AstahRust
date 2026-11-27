/**
 * 左侧边栏（256px）：
 * - 上区（模型导航器：`模型树 | 图层级 | 追溯`）：
 *   置顶 `00_需求工程` 6 项专业分层树、多级 `PackageNode`（含 `×N` 投影计数与 `⊞M` 子图角标）、
 *   支持从左树拖拽需求到画布节点快速绑定；
 * - 下区（可折叠 2 列图元工具栏）：
 *   在需求视图自动收敛提示，在画布视图按 `DiagramKind` 动态渲染常用（展开）/高级（折叠）工具按钮。
 */

import { useState, type ReactNode } from "react";
import {
  BUILTIN_REQ_VIEW_ID,
  buildElementDiagramIndex,
  getChildDiagramsOfElement,
  getDiagramKindMeta,
  getToolboxGroups,
  type ToolboxItem,
} from "../store/workbenchHelpers";
import type {
  DiagramDocument,
  PackageNode,
  ProjectDocument,
  RequirementSpec,
  SemanticElement,
  TraceabilityReport,
  WorkbenchSelection,
} from "../types/model";
import { Icon, iconNameForSemanticKind } from "./Icon";

export type NavTabKey = "tree" | "hierarchy" | "trace";
export type ReqSubTabKey = "split" | "matrix";

export interface LeftSidebarProps {
  hidden: boolean;
  project: ProjectDocument;
  traceability: TraceabilityReport;
  activeTabId: string | null;
  activeDiagram: DiagramDocument | null;
  reqSubTab: ReqSubTabKey;
  glossaryOpen: boolean;
  selection: WorkbenchSelection;
  activeTool: ToolboxItem | null;
  onSelectReqView: (subTab: ReqSubTabKey, openGlossary?: boolean) => void;
  onSelectRequirement: (reqId: string) => void;
  onSelectElement: (elementId: string, jumpDiagramId?: string) => void;
  onActivateDiagram: (diagramId: string, highlightElementId?: string | null) => void;
  onSelectTool: (tool: ToolboxItem | null) => void;
}

function visibilitySymbol(v: string): string {
  switch (v) {
    case "private":
      return "-";
    case "protected":
      return "#";
    case "package":
      return "~";
    default:
      return "+";
  }
}

export { visibilitySymbol };

export function LeftSidebar({
  hidden,
  project,
  traceability,
  activeTabId,
  activeDiagram,
  reqSubTab,
  glossaryOpen,
  selection,
  activeTool,
  onSelectReqView,
  onSelectRequirement,
  onSelectElement,
  onActivateDiagram,
  onSelectTool,
}: LeftSidebarProps) {
  const [navTab, setNavTab] = useState<NavTabKey>("tree");
  const [navCollapsed, setNavCollapsed] = useState(false);
  const [toolboxCollapsed, setToolboxCollapsed] = useState(false);
  const [advancedExpanded, setAdvancedExpanded] = useState(false);
  const [commonExpanded, setCommonExpanded] = useState(true);
  const [collapsedPkgs, setCollapsedPkgs] = useState<Record<string, boolean>>({
    __pkg_req_fr__: true,
    __pkg_req_br__: true,
    __pkg_req_nfr__: true,
  });

  const togglePkg = (key: string) => {
    setCollapsedPkgs((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const elemDiagIndex = buildElementDiagramIndex(project);
  const allElements = Object.values(project.elements);
  const allDiagrams = Object.values(project.diagrams);
  const allReqs = Object.values(project.requirements);
  const rowMap = new Map(
    traceability.rows.map((r) => [r.requirement_id, r] as const)
  );

  const selectedElementId =
    selection.type === "node"
      ? selection.elementId
      : selection.type === "element"
        ? selection.elementId
        : null;
  const selectedElement: SemanticElement | null = selectedElementId
    ? (project.elements[selectedElementId] ?? null)
    : null;
  const selectedReqId =
    selection.type === "requirement" ? selection.requirementId : null;

  const isReqTab = activeTabId === BUILTIN_REQ_VIEW_ID;

  // 渲染 00_需求工程 分类子目录
  const renderReqCategoryFolder = (
    pkgKey: string,
    title: string,
    list: RequirementSpec[]
  ) => {
    const collapsed = collapsedPkgs[pkgKey] ?? true;
    return (
      <div className="pkg-node" key={pkgKey} style={{ marginBottom: 1 }}>
        <div className="tree-subpkg-row" onClick={() => togglePkg(pkgKey)}>
          <span className="tree-subpkg-left">
            <Icon name={collapsed ? "chevronRight" : "chevronDown"} size={11} />
            <Icon name="folder" size={12} />
            <span className="tree-item-name">{title}</span>
          </span>
          <span className="ref-badge">{list.length}</span>
        </div>
        {!collapsed && (
          <div className="tree-children">
            {list.length === 0 ? (
              <div
                style={{
                  fontSize: 10.5,
                  color: "var(--text-muted)",
                  padding: "2px 6px",
                }}
              >
                暂无条目
              </div>
            ) : (
              list.map((req) => {
                const row = rowMap.get(req.id);
                const dotCls =
                  req.status !== "confirmed"
                    ? "warn"
                    : row?.conclusion === "full_loop"
                      ? "ok"
                      : row?.conclusion === "uncovered"
                        ? "danger"
                        : "warn";
                const isActive = selectedReqId === req.id;
                return (
                  <div
                    key={req.id}
                    className={`tree-item${isActive ? " active" : ""}`}
                    draggable
                    onDragStart={(ev) => {
                      ev.dataTransfer.setData(
                        "application/astahrust-req",
                        req.id
                      );
                      ev.dataTransfer.effectAllowed = "link";
                    }}
                    onClick={() => onSelectRequirement(req.id)}
                    title={`${req.code} ${req.title}（可拖拽至画布节点建立绑定）`}
                  >
                    <span className="tree-item-left">
                      <span className={`req-status-dot ${dotCls}`} />
                      <span className="tree-item-name">
                        {req.code} {req.title}
                      </span>
                    </span>
                    {req.status !== "confirmed" && (
                      <span style={{ fontSize: 10.5 }} title="待拍板确认">
                        ❓
                      </span>
                    )}
                  </div>
                );
              })
            )}
          </div>
        )}
      </div>
    );
  };

  // 递归渲染多级 PackageNode
  const renderPackageTree = (parentId: string | null): ReactNode => {
    const pkgs: PackageNode[] = project.packages.filter(
      (pk) => (pk.parent_id ?? null) === parentId
    );
    return pkgs.map((pkg) => {
      const collapsed = !!collapsedPkgs[pkg.id];
      const elems = allElements.filter((el) => el.package_id === pkg.id);
      return (
        <div className="pkg-node" key={pkg.id}>
          <div className="pkg-row" onClick={() => togglePkg(pkg.id)}>
            <Icon name={collapsed ? "chevronRight" : "chevronDown"} size={12} />
            <Icon name="folder" size={13} />
            <span className="tree-item-name">{pkg.name}</span>
          </div>
          {!collapsed && (
            <div className="tree-children">
              {renderPackageTree(pkg.id)}
              {elems.map((el) => {
                const refs = elemDiagIndex[el.id] ?? [];
                const childDiags = getChildDiagramsOfElement(project, el.id);
                const isActive = selectedElementId === el.id;
                return (
                  <div key={el.id}>
                    <div
                      className={`tree-item${isActive ? " active" : ""}`}
                      onClick={() => onSelectElement(el.id, refs[0])}
                      title={
                        refs.length > 0
                          ? `点击定位至图表（共 ${refs.length} 处投影）`
                          : "尚未投影到画布 (×0)"
                      }
                    >
                      <span className="tree-item-left">
                        <Icon name={iconNameForSemanticKind(el.kind)} size={12} />
                        <span className="tree-item-name">
                          {el.code ? `${el.code} ` : ""}
                          {el.name}
                        </span>
                      </span>
                      <span
                        style={{
                          display: "inline-flex",
                          alignItems: "center",
                          gap: 3,
                        }}
                      >
                        {childDiags.length > 0 && (
                          <span
                            className="ref-badge sub"
                            title="下挂子图数量"
                          >
                            ⊞{childDiags.length}
                          </span>
                        )}
                        <span
                          className={`ref-badge${refs.length === 0 ? " zero" : ""}`}
                          title="跨图投影计数"
                        >
                          ×{refs.length}
                        </span>
                      </span>
                    </div>
                    {childDiags.map((cd) => (
                      <div
                        key={cd.id}
                        className={`tree-item${activeTabId === cd.id ? " active" : ""}`}
                        style={{ paddingLeft: 18, fontSize: 11 }}
                        onClick={() => onActivateDiagram(cd.id)}
                      >
                        <span className="tree-item-left">
                          <span style={{ color: "var(--text-muted)" }}>↳</span>
                          <Icon name="diagram" size={11} />
                          <span className="tree-item-name">{cd.name}</span>
                        </span>
                        <span className="ref-badge">{cd.level}</span>
                      </div>
                    ))}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      );
    });
  };

  // 递归渲染 L0 -> L1 -> L2 图层级树
  const renderDiagramHierarchy = (
    parentDiagId: string | null,
    depth: number
  ): ReactNode => {
    const children = allDiagrams.filter(
      (d) => (d.parent_diagram_id ?? null) === parentDiagId
    );
    return children.map((d) => {
      const meta = getDiagramKindMeta(d.kind);
      const ownerName =
        d.owner_element_id && project.elements[d.owner_element_id]
          ? project.elements[d.owner_element_id].name
          : "";
      return (
        <div key={d.id}>
          <div
            className={`tree-item${activeTabId === d.id ? " active" : ""}`}
            style={{ paddingLeft: 6 + depth * 14 }}
            onClick={() => onActivateDiagram(d.id)}
          >
            <span className="tree-item-left">
              {depth > 0 && (
                <span style={{ color: "var(--text-muted)" }}>└</span>
              )}
              <Icon name="diagram" size={12} />
              <span className="tree-item-name" title={d.name}>
                {d.name}
              </span>
            </span>
            <span className="ref-badge">
              {ownerName ? `${ownerName} · ` : ""}
              {meta.short}
            </span>
          </div>
          {renderDiagramHierarchy(d.id, depth + 1)}
        </div>
      );
    });
  };

  const clauseCount = Object.values(project.source_documents).reduce(
    (sum, doc) => sum + doc.clauses.length,
    0
  );
  const frList = allReqs.filter((r) => r.category === "functional");
  const brList = allReqs.filter((r) => r.category === "business_rule");
  const nfrList = allReqs.filter((r) => r.category === "non_functional");
  const glossaryCount = Object.keys(project.glossary).length;
  const metrics = traceability.metrics;
  const openCount =
    metrics.assumption_requirements + metrics.question_requirements;
  const confirmPct = Math.round(metrics.requirement_confirmation_rate * 100);
  const deepPct = Math.round(metrics.deep_coverage_rate * 100);

  const toolboxGroups = activeDiagram
    ? getToolboxGroups(activeDiagram.kind)
    : null;

  return (
    <aside className={`left-sidebar${hidden ? " hidden" : ""}`}>
      {/* 上区：模型导航器 */}
      <div className={`dock-section nav-section${navCollapsed ? " collapsed" : ""}`}>
        <div
          className="dock-section-header"
          onClick={() => setNavCollapsed((v) => !v)}
          title="点击折叠/展开项目目录与层级"
        >
          <span className="dock-section-title">
            <Icon name="diagram" size={13} />
            <span>项目目录与层级</span>
          </span>
          <Icon
            name={navCollapsed ? "chevronRight" : "chevronDown"}
            size={13}
          />
        </div>

        <div className="dock-section-body">
          <div className="seg-tabs">
            <button
              className={`seg-tab${navTab === "tree" ? " active" : ""}`}
              onClick={() => setNavTab("tree")}
            >
              模型树
            </button>
            <button
              className={`seg-tab${navTab === "hierarchy" ? " active" : ""}`}
              onClick={() => setNavTab("hierarchy")}
            >
              图层级
            </button>
            <button
              className={`seg-tab${navTab === "trace" ? " active" : ""}`}
              onClick={() => setNavTab("trace")}
            >
              追溯
            </button>
          </div>

          <div className="dock-scroll">
            {navTab === "tree" && (
              <>
                <div className="tree-group-label">
                  <span>{project.name}</span>
                  <span className="ref-badge">{allElements.length} 元素</span>
                </div>

                {/* 00_需求工程 6 项分层树 */}
                <div className="pkg-node">
                  <div
                    className="pkg-row"
                    onClick={() => togglePkg("__pkg_req__")}
                  >
                    <Icon
                      name={
                        collapsedPkgs.__pkg_req__
                          ? "chevronRight"
                          : "chevronDown"
                      }
                      size={12}
                    />
                    <Icon name="folder" size={13} />
                    <span style={{ color: "var(--accent-text)", fontWeight: 600 }}>
                      00_需求工程
                    </span>
                  </div>
                  {!collapsedPkgs.__pkg_req__ && (
                    <div className="tree-children">
                      <div
                        className={`tree-item${isReqTab && reqSubTab === "split" && !glossaryOpen ? " active" : ""}`}
                        onClick={() => onSelectReqView("split", false)}
                      >
                        <span className="tree-item-left">
                          <span className="tree-item-name">
                            📄 原始需求文档 ({clauseCount}条)
                          </span>
                        </span>
                        {openCount > 0 && (
                          <span className="ref-badge warn-pill">
                            {openCount} ❓
                          </span>
                        )}
                      </div>

                      <div
                        className={`tree-item${isReqTab && reqSubTab === "matrix" ? " active" : ""}`}
                        onClick={() => onSelectReqView("matrix", false)}
                      >
                        <span className="tree-item-left">
                          <span className="tree-item-name">
                            📊 设计覆盖核对 ({metrics.full_loop_requirements}/
                            {metrics.total_requirements})
                          </span>
                        </span>
                        <span
                          className={`ref-badge${deepPct < 60 ? " zero" : " sub"}`}
                        >
                          {deepPct}%
                        </span>
                      </div>

                      {renderReqCategoryFolder(
                        "__pkg_req_fr__",
                        `功能性需求 FR (${frList.length})`,
                        frList
                      )}
                      {renderReqCategoryFolder(
                        "__pkg_req_br__",
                        `业务与状态规则 BR (${brList.length})`,
                        brList
                      )}
                      {renderReqCategoryFolder(
                        "__pkg_req_nfr__",
                        `性能与质量要求 NFR (${nfrList.length})`,
                        nfrList
                      )}

                      <div
                        className={`tree-item${isReqTab && glossaryOpen ? " active" : ""}`}
                        onClick={() => onSelectReqView("split", true)}
                      >
                        <span className="tree-item-left">
                          <span className="tree-item-name">
                            🔤 候选领域对象词典 ({glossaryCount})
                          </span>
                        </span>
                      </div>
                    </div>
                  )}
                </div>

                {/* 多级 PackageNode 树 */}
                {renderPackageTree(null)}

                {/* 无包归属游离元素 */}
                {allElements.filter((el) => !el.package_id).length > 0 && (
                  <div className="pkg-node" style={{ marginTop: 4 }}>
                    <div className="tree-group-label">
                      <span>未归类模型元素</span>
                    </div>
                    {allElements
                      .filter((el) => !el.package_id)
                      .map((el) => {
                        const refs = elemDiagIndex[el.id] ?? [];
                        return (
                          <div
                            key={el.id}
                            className={`tree-item${selectedElementId === el.id ? " active" : ""}`}
                            onClick={() => onSelectElement(el.id, refs[0])}
                          >
                            <span className="tree-item-left">
                              <Icon
                                name={iconNameForSemanticKind(el.kind)}
                                size={12}
                              />
                              <span className="tree-item-name">{el.name}</span>
                            </span>
                            <span
                              className={`ref-badge${refs.length === 0 ? " zero" : ""}`}
                            >
                              ×{refs.length}
                            </span>
                          </div>
                        );
                      })}
                  </div>
                )}
              </>
            )}

            {navTab === "hierarchy" && (
              <>
                <div className="tree-group-label">
                  <span>L0 ➔ L1 ➔ L2 图层级树</span>
                  <span>{allDiagrams.length} 图</span>
                </div>
                {allDiagrams.length === 0 ? (
                  <div
                    style={{
                      padding: "12px 6px",
                      fontSize: 11,
                      color: "var(--text-muted)",
                      lineHeight: 1.5,
                    }}
                  >
                    当前项目尚无架构图，可在「📄 项目需求」点击「生成建模草图」一键生成。
                  </div>
                ) : (
                  renderDiagramHierarchy(null, 0)
                )}
              </>
            )}

            {navTab === "trace" && (
              <>
                <div className="req-card" style={{ padding: "8px 9px" }}>
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      marginBottom: 6,
                    }}
                  >
                    <span style={{ fontSize: 11, fontWeight: 600 }}>
                      需求与设计漏斗
                    </span>
                    <span className="ref-badge sub">
                      {metrics.full_loop_requirements}/{metrics.total_requirements}{" "}
                      闭环
                    </span>
                  </div>
                  <div
                    style={{
                      display: "flex",
                      flexDirection: "column",
                      gap: 5,
                      fontSize: 10.5,
                    }}
                  >
                    <div>
                      <div
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                        }}
                      >
                        <span>需求拍板率</span>
                        <strong>
                          {metrics.confirmed_requirements}/
                          {metrics.total_requirements}
                        </strong>
                      </div>
                      <div className="funnel-bar-track">
                        <div
                          className={`funnel-bar-fill ${confirmPct === 100 ? "ok" : "warn"}`}
                          style={{ width: `${confirmPct}%` }}
                        />
                      </div>
                    </div>
                    <div>
                      <div
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                        }}
                      >
                        <span>深层架构覆盖</span>
                        <strong>
                          {metrics.full_loop_requirements}/
                          {metrics.total_requirements}
                        </strong>
                      </div>
                      <div className="funnel-bar-track">
                        <div
                          className="funnel-bar-fill ok"
                          style={{ width: `${deepPct}%` }}
                        />
                      </div>
                    </div>
                  </div>
                  <div
                    style={{
                      display: "grid",
                      gridTemplateColumns: "1fr 1fr",
                      gap: 5,
                      marginTop: 8,
                    }}
                  >
                    <button
                      className="qe-btn"
                      onClick={() => onSelectReqView("split")}
                    >
                      📄 原文拆解
                    </button>
                    <button
                      className="qe-btn"
                      onClick={() => onSelectReqView("matrix")}
                    >
                      📊 覆盖核对
                    </button>
                  </div>
                </div>

                {!selectedElement ? (
                  <>
                    <div className="field-label">
                      需求追溯索引 ({allReqs.length})
                    </div>
                    {allReqs.map((r) => {
                      const row = rowMap.get(r.id);
                      const dotCls =
                        r.status !== "confirmed"
                          ? "warn"
                          : row?.conclusion === "full_loop"
                            ? "ok"
                            : row?.conclusion === "uncovered"
                              ? "danger"
                              : "warn";
                      const linkCount =
                        (row?.flow_elements.length ?? 0) +
                        (row?.model_db_elements.length ?? 0);
                      return (
                        <div
                          key={r.id}
                          className="tree-item"
                          onClick={() => onSelectRequirement(r.id)}
                        >
                          <span className="tree-item-left">
                            <span className={`req-status-dot ${dotCls}`} />
                            <span className="tree-item-name">
                              {r.code} {r.title}
                            </span>
                          </span>
                          <span className="ref-badge">{linkCount} 处</span>
                        </div>
                      );
                    })}
                  </>
                ) : (
                  <>
                    <div className="field-label">
                      「{selectedElement.name}」关联需求 (
                      {selectedElement.requirement_ids.length})
                    </div>
                    {selectedElement.requirement_ids.length === 0 ? (
                      <div
                        style={{
                          color: "var(--status-warn)",
                          fontSize: 11,
                          marginBottom: 6,
                        }}
                      >
                        ⚠ 无需求来源依据 (DES-ORPHAN-01)
                      </div>
                    ) : (
                      selectedElement.requirement_ids.map((rid) => {
                        const req = project.requirements[rid];
                        if (!req) return null;
                        return (
                          <div
                            key={rid}
                            className="tree-item"
                            onClick={() => onSelectRequirement(rid)}
                          >
                            <span className="tree-item-left">
                              <span
                                className={`req-code-badge ${
                                  req.category === "business_rule"
                                    ? "br"
                                    : req.category === "non_functional"
                                      ? "nfr"
                                      : ""
                                }`}
                              >
                                {req.code}
                              </span>
                              <span className="tree-item-name">{req.title}</span>
                            </span>
                            <span className="ref-badge">定位</span>
                          </div>
                        );
                      })
                    )}

                    <div className="field-label" style={{ marginTop: 8 }}>
                      跨图投影 ({(elemDiagIndex[selectedElement.id] ?? []).length})
                    </div>
                    {(elemDiagIndex[selectedElement.id] ?? []).map((did) => {
                      const d = project.diagrams[did];
                      if (!d) return null;
                      return (
                        <div
                          key={did}
                          className="tree-item"
                          onClick={() =>
                            onActivateDiagram(did, selectedElement.id)
                          }
                        >
                          <span className="tree-item-left">
                            <Icon name="diagram" size={12} />
                            <span className="tree-item-name">{d.name}</span>
                          </span>
                          <span className="ref-badge">跳转</span>
                        </div>
                      );
                    })}
                  </>
                )}
              </>
            )}
          </div>
        </div>
      </div>

      {/* 下区：可折叠 2 列图元工具栏 */}
      <div
        className={`toolbox-section${toolboxCollapsed ? " collapsed" : ""}`}
      >
        <div
          className="dock-section-header"
          onClick={() => setToolboxCollapsed((v) => !v)}
          title="点击展开/收起图元工具栏"
        >
          <span className="dock-section-title">
            <Icon name="class" size={13} />
            <span>
              图元工具 ·{" "}
              {isReqTab
                ? "需求工程"
                : activeDiagram
                  ? getDiagramKindMeta(activeDiagram.kind).label
                  : "未选图"}
            </span>
          </span>
          <Icon
            name={toolboxCollapsed ? "chevronRight" : "chevronDown"}
            size={13}
          />
        </div>

        <div className="toolbox-body">
          {isReqTab || !toolboxGroups ? (
            <div className="toolbox-empty-hint">
              {isReqTab
                ? "当前为需求工程视图\n切换至图表标签即可放置图元与连线"
                : "当前项目尚无打开的画布\n可在项目需求中一键生成建模草图"}
            </div>
          ) : (
            <div className="toolbox-scroll">
              <button
                className="tool-group-header"
                onClick={() => setCommonExpanded((v) => !v)}
              >
                <span>常用</span>
                <Icon
                  name={commonExpanded ? "chevronDown" : "chevronRight"}
                  size={12}
                />
              </button>
              {commonExpanded && (
                <div className="tool-group-items">
                  {toolboxGroups.common.map((item) => (
                    <button
                      key={item.id}
                      className={`tool-item${activeTool?.id === item.id ? " active" : ""}`}
                      onClick={() =>
                        onSelectTool(
                          activeTool?.id === item.id ? null : item
                        )
                      }
                      title={item.label}
                    >
                      <Icon name={item.icon} size={13} />
                      <span>{item.short}</span>
                    </button>
                  ))}
                </div>
              )}

              <button
                className="tool-group-header"
                onClick={() => setAdvancedExpanded((v) => !v)}
              >
                <span>高级</span>
                <Icon
                  name={advancedExpanded ? "chevronDown" : "chevronRight"}
                  size={12}
                />
              </button>
              {advancedExpanded && (
                <div className="tool-group-items">
                  {toolboxGroups.advanced.map((item) => (
                    <button
                      key={item.id}
                      className={`tool-item${activeTool?.id === item.id ? " active" : ""}`}
                      onClick={() =>
                        onSelectTool(
                          activeTool?.id === item.id ? null : item
                        )
                      }
                      title={item.label}
                    >
                      <Icon name={item.icon} size={13} />
                      <span>{item.short}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </aside>
  );
}
