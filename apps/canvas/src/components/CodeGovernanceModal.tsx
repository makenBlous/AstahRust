/**
 * 代码把控与双空间治理三页签弹窗：
 * - Tab 1（gap）：设计与现状差距分析（设计真实落地率、未编码缺口、野生代码/子域纳管、已映射契约偏离）；
 * - Tab 2（reverse）：挂载/刷新代码现状至当前激活项目（90_code_reality），支持自动桥接正向设计元素；
 * - Tab 3（export）：导出纯净 Java 21 模块 & 局部 Java 结构漂移审查同步。
 */

import { useEffect, useMemo, useState } from "react";
import { formatRpcError, pickDirectory } from "../api/tauriClient";
import { buildDesignContractMarkdown } from "../store/workbenchHelpers";
import type {
  ArchitectureGapReport,
  CodeDriftReport,
  CodeSyncSessionResponse,
  DriftItem,
  JavaCodeOptions,
  JavaExportReport,
  ProjectDocument,
  ReverseCodeSessionResponse,
  SessionSnapshot,
} from "../types/model";
import { Icon } from "./Icon";

export type CodeGovernanceTab = "gap" | "reverse" | "export";
type GapSubTab = "unimplemented" | "shadow" | "drift";
type ExportSubTab = "export" | "drift_sync";

export interface CodeGovernanceModalProps {
  open: boolean;
  initialTab: CodeGovernanceTab;
  project: ProjectDocument;
  gapReport: ArchitectureGapReport;
  busy: boolean;
  onClose: () => void;
  onReverseSessionCodebase: (
    srcDir: string,
    sqlDir?: string | null,
    basePackage?: string | null,
    autoBridge?: boolean
  ) => Promise<ReverseCodeSessionResponse>;
  onPromoteShadow: (
    reversedElementIds: string[],
    targetPackageId?: string | null,
    createRequirement?: boolean
  ) => Promise<SessionSnapshot>;
  onOpenDiagram: (diagramId: string, highlightElementId?: string | null) => void;
  onExportCode: (
    outDir: string,
    options: JavaCodeOptions
  ) => Promise<JavaExportReport>;
  onInspectDrift: (
    srcDir: string,
    options: JavaCodeOptions
  ) => Promise<CodeDriftReport>;
  onSyncCodeToModel: (
    srcDir: string,
    options: JavaCodeOptions,
    autoLayout: boolean
  ) => Promise<CodeSyncSessionResponse>;
  onNotify: (message: string) => void;
}

const DRIFT_CATEGORY_LABELS: Record<string, string> = {
  added_type: "新增类型",
  added_field: "新增字段",
  added_method: "新增方法",
  added_relation: "新增关系",
  missing_type: "模型有但代码缺失类型",
  missing_method: "模型有但代码缺失方法",
  signature_mismatch: "签名不一致",
};

function renderDriftGroup(
  title: string,
  badgeClass: "added" | "missing" | "mismatch",
  items: DriftItem[],
  emptyHint: string
) {
  return (
    <div className="code-gov-drift-group">
      <div className="code-gov-drift-group-head">
        <span className="code-gov-drift-group-title">{title}</span>
        <span className={`code-gov-badge ${badgeClass}`}>{items.length}</span>
      </div>
      {items.length === 0 ? (
        <div className="code-gov-empty-hint">{emptyHint}</div>
      ) : (
        <div className="code-gov-drift-list">
          {items.map((item, idx) => (
            <div
              key={`${item.category}-${item.target}-${idx}`}
              className={`code-gov-drift-card ${badgeClass}`}
            >
              <div className="code-gov-drift-card-top">
                <span className="code-gov-cat-tag">
                  {DRIFT_CATEGORY_LABELS[item.category] ?? item.category}
                </span>
                <span className="code-gov-target">{item.target}</span>
              </div>
              <div className="code-gov-detail">{item.detail}</div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function CodeGovernanceModal({
  open,
  initialTab,
  project,
  gapReport,
  busy,
  onClose,
  onReverseSessionCodebase,
  onPromoteShadow,
  onOpenDiagram,
  onExportCode,
  onInspectDrift,
  onSyncCodeToModel,
  onNotify,
}: CodeGovernanceModalProps) {
  const [activeTab, setActiveTab] = useState<CodeGovernanceTab>(initialTab);
  const [gapSubTab, setGapSubTab] = useState<GapSubTab>("unimplemented");
  const [exportSubTab, setExportSubTab] = useState<ExportSubTab>("export");
  const [createReqOnPromote, setCreateReqOnPromote] = useState(true);

  // Tab 2 状态：挂载/刷新代码现状至当前项目
  const [revSrcDir, setRevSrcDir] = useState("");
  const [revSqlDir, setRevSqlDir] = useState("");
  const [revBasePackage, setRevBasePackage] = useState("");
  const [autoBridge, setAutoBridge] = useState(true);
  const [reverseResult, setReverseResult] =
    useState<ReverseCodeSessionResponse | null>(null);

  // Tab 3 状态：导出纯净 Java 模块 & 局部结构漂移同步
  const [outDir, setOutDir] = useState("");
  const [exportBasePackage, setExportBasePackage] =
    useState("com.company.domain");
  const [includeErEntities, setIncludeErEntities] = useState(false);
  const [exportReport, setExportReport] = useState<JavaExportReport | null>(
    null
  );

  const [srcDir, setSrcDir] = useState("");
  const [syncBasePackage, setSyncBasePackage] = useState("");
  const [targetDiagramId, setTargetDiagramId] = useState("");
  const [autoLayout, setAutoLayout] = useState(true);
  const [driftReport, setDriftReport] = useState<CodeDriftReport | null>(null);
  const [lastSyncOpsCount, setLastSyncOpsCount] = useState<number | null>(null);

  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (open) {
      setActiveTab(initialTab);
      setError(null);
    }
  }, [open, initialTab]);

  const classDiagrams = useMemo(
    () => Object.values(project.diagrams).filter((diag) => diag.kind === "class"),
    [project.diagrams]
  );

  if (!open) return null;

  const isDisabled = busy || submitting;
  const summary = gapReport.summary;
  const realizationPct = Math.round(summary.design_realization_rate * 100);
  const reqLandingPct = Math.round(summary.requirement_code_landing_rate * 100);

  const handlePickDirectory = async (
    title: string,
    setter: (val: string) => void
  ) => {
    try {
      const picked = await pickDirectory(title);
      if (picked) {
        setter(picked);
        setError(null);
      }
    } catch (err) {
      const msg = formatRpcError(err);
      setError(msg);
      onNotify(`选择目录失败: ${msg}`);
    }
  };

  const handleRunReverse = async () => {
    const trimmedSrc = revSrcDir.trim();
    if (!trimmedSrc) {
      setError("请先选择或填写 Java 源码根目录");
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      const res = await onReverseSessionCodebase(
        trimmedSrc,
        revSqlDir.trim() || null,
        revBasePackage.trim() || null,
        autoBridge
      );
      setReverseResult(res);
    } catch (err) {
      setError(formatRpcError(err));
    } finally {
      setSubmitting(false);
    }
  };

  const handlePromoteIds = async (ids: string[], label: string) => {
    if (ids.length === 0) return;
    setSubmitting(true);
    setError(null);
    try {
      await onPromoteShadow(ids, null, createReqOnPromote);
      onNotify(
        `已纳管 ${label}（${ids.length} 个元素）进正向设计，支持 Ctrl+Z 回滚`
      );
    } catch (err) {
      setError(formatRpcError(err));
    } finally {
      setSubmitting(false);
    }
  };

  const handleCopyContract = async (
    gap: ArchitectureGapReport["unimplemented_designs"][number]
  ) => {
    const md = buildDesignContractMarkdown(project, gap);
    try {
      if (navigator.clipboard) {
        await navigator.clipboard.writeText(md);
        onNotify(`已复制「${gap.name}」待开发契约包 Markdown`);
      } else {
        onNotify("当前环境不支持剪贴板写入");
      }
    } catch (err) {
      onNotify(`复制失败: ${formatRpcError(err)}`);
    }
  };

  const handleRunExport = async () => {
    const trimmedDir = outDir.trim();
    if (!trimmedDir) {
      setError("请先选择或填写 Java 代码模块导出目录");
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      const trimmedPkg = exportBasePackage.trim();
      const report = await onExportCode(trimmedDir, {
        base_package: trimmedPkg.length > 0 ? trimmedPkg : null,
        package_ids: [],
        include_er_entities: includeErEntities,
        target_diagram_id: null,
      });
      setExportReport(report);
      onNotify(`已成功导出 ${report.files.length} 个纯净 Java 源码文件`);
    } catch (err) {
      setError(formatRpcError(err));
    } finally {
      setSubmitting(false);
    }
  };

  const buildSyncOptions = (): JavaCodeOptions => {
    const trimmedPkg = syncBasePackage.trim();
    return {
      base_package: trimmedPkg.length > 0 ? trimmedPkg : null,
      package_ids: [],
      include_er_entities: false,
      target_diagram_id: targetDiagramId || null,
    };
  };

  const handleInspect = async () => {
    const trimmedDir = srcDir.trim();
    if (!trimmedDir) {
      setError("请先选择或填写待审查的 Java 源码目录");
      return;
    }
    setSubmitting(true);
    setError(null);
    setLastSyncOpsCount(null);
    try {
      const report = await onInspectDrift(trimmedDir, buildSyncOptions());
      setDriftReport(report);
    } catch (err) {
      setError(formatRpcError(err));
    } finally {
      setSubmitting(false);
    }
  };

  const handleSyncToModel = async () => {
    const trimmedDir = srcDir.trim();
    if (!trimmedDir) {
      setError("请先选择或填写待同步的 Java 源码目录");
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      const response = await onSyncCodeToModel(
        trimmedDir,
        buildSyncOptions(),
        autoLayout
      );
      setDriftReport(response.result.drift);
      setLastSyncOpsCount(response.result.applied_ops_count);
      if (response.result.applied_ops_count > 0 && response.result.diagram_id) {
        onClose();
      }
    } catch (err) {
      setError(formatRpcError(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="code-gov-modal-card"
        onClick={(ev) => ev.stopPropagation()}
      >
        <div className="modal-head">
          <div className="code-gov-head-title">
            <Icon name="class" size={15} />
            <span>反黑盒代码治理 · 双空间差距分析 · 现状逆向与代码导出</span>
          </div>
          <button className="icon-btn" onClick={onClose} title="关闭 (Esc)">
            <Icon name="close" size={14} />
          </button>
        </div>

        {/* 三页签工作台栏 */}
        <div className="code-gov-tabs">
          <button
            type="button"
            className={`code-gov-tab${activeTab === "gap" ? " active" : ""}`}
            onClick={() => {
              setActiveTab("gap");
              setError(null);
            }}
          >
            设计与现状差距分析
            {summary.has_reversed_layer && (
              <span className="code-gov-tab-badge">
                {realizationPct}%
              </span>
            )}
          </button>
          <button
            type="button"
            className={`code-gov-tab${activeTab === "reverse" ? " active" : ""}`}
            onClick={() => {
              setActiveTab("reverse");
              setError(null);
            }}
          >
            挂载/刷新代码现状逆向
          </button>
          <button
            type="button"
            className={`code-gov-tab${activeTab === "export" ? " active" : ""}`}
            onClick={() => {
              setActiveTab("export");
              setError(null);
            }}
          >
            导出 Java 模块与漂移同步
          </button>
        </div>

        <div className="code-gov-modal-body">
          {error && (
            <div className="code-gov-alert danger">
              <span>操作失败：{error}</span>
            </div>
          )}

          {activeTab === "gap" && (
            <>
              {!summary.has_reversed_layer ? (
                <div className="code-gov-section">
                  <div className="code-gov-section-desc">
                    当前项目「{project.name}」尚未挂载代码现状逆向层（<code>90_code_reality</code>）。
                    挂载 Java + SQL 源码仓后，工作台将自动与正向设计建立语义桥接，并实时揭示：
                    ① 设计未编码缺口、② 野生未纳管代码、③ 已映射契约偏离。
                  </div>
                  <div className="code-gov-actions-row">
                    <button
                      type="button"
                      className="req-scaffold-btn"
                      onClick={() => setActiveTab("reverse")}
                    >
                      前往挂载代码现状逆向 ➔
                    </button>
                  </div>
                </div>
              ) : (
                <>
                  {/* 顶部 4 张核心指标卡 */}
                  <div className="code-gov-gap-kpi-grid">
                    <div className="code-gov-kpi-card accent">
                      <span className="code-gov-kpi-label">设计真实落地率</span>
                      <span className="code-gov-kpi-value">{realizationPct}%</span>
                      <span className="code-gov-kpi-sub">
                        已实现 {summary.design_realized_count}/{summary.design_codable_total} · 需求落地 {reqLandingPct}%
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`code-gov-kpi-card clickable${gapSubTab === "unimplemented" ? " active" : ""}`}
                      onClick={() => setGapSubTab("unimplemented")}
                    >
                      <span className="code-gov-kpi-label">① 设计未编码缺口</span>
                      <span className="code-gov-kpi-value warn">
                        {summary.design_unimplemented_count}
                      </span>
                      <span className="code-gov-kpi-sub">
                        尚未映射到任何逆向实现类/表
                      </span>
                    </button>
                    <button
                      type="button"
                      className={`code-gov-kpi-card clickable${gapSubTab === "shadow" ? " active" : ""}`}
                      onClick={() => setGapSubTab("shadow")}
                    >
                      <span className="code-gov-kpi-label">② 野生/未纳管代码</span>
                      <span className="code-gov-kpi-value danger">
                        {summary.reversed_shadow_count}
                      </span>
                      <span className="code-gov-kpi-sub">
                        分布于 {summary.shadow_subdomain_count} 个业务子域
                      </span>
                    </button>
                    <button
                      type="button"
                      className={`code-gov-kpi-card clickable${gapSubTab === "drift" ? " active" : ""}`}
                      onClick={() => setGapSubTab("drift")}
                    >
                      <span className="code-gov-kpi-label">③ 已映射契约偏离</span>
                      <span className="code-gov-kpi-value">
                        {summary.design_drift_count}
                      </span>
                      <span className="code-gov-kpi-sub">
                        方法/表字段/枚举存在缺口
                      </span>
                    </button>
                  </div>

                  {/* 3 个明细切换标签 */}
                  <div className="code-gov-subtabs-bar">
                    <div className="code-gov-subtabs">
                      <button
                        type="button"
                        className={`code-gov-subtab${gapSubTab === "unimplemented" ? " active" : ""}`}
                        onClick={() => setGapSubTab("unimplemented")}
                      >
                        设计未编码缺口 ({gapReport.unimplemented_designs.length})
                      </button>
                      <button
                        type="button"
                        className={`code-gov-subtab${gapSubTab === "shadow" ? " active" : ""}`}
                        onClick={() => setGapSubTab("shadow")}
                      >
                        野生代码与未纳管子域 ({gapReport.shadow_code_items.length})
                      </button>
                      <button
                        type="button"
                        className={`code-gov-subtab${gapSubTab === "drift" ? " active" : ""}`}
                        onClick={() => setGapSubTab("drift")}
                      >
                        已映射契约偏离 ({gapReport.contract_drifts.length})
                      </button>
                    </div>
                    {gapSubTab === "shadow" && (
                      <label className="code-gov-checkbox" style={{ fontSize: 11 }}>
                        <input
                          type="checkbox"
                          checked={createReqOnPromote}
                          onChange={(e) => setCreateReqOnPromote(e.target.checked)}
                        />
                        <span>纳管时自动补建 REQ-ASIS 需求</span>
                      </label>
                    )}
                  </div>

                  {gapSubTab === "unimplemented" && (
                    <div className="code-gov-section">
                      {gapReport.unimplemented_designs.length === 0 ? (
                        <div className="code-gov-empty-hint">
                          ✓ 全部正向可编码设计元素均已映射到代码现状实现。
                        </div>
                      ) : (
                        <div className="code-gov-gap-list">
                          {gapReport.unimplemented_designs.map((gap) => (
                            <div
                              key={gap.design_element_id}
                              className="code-gov-gap-card"
                            >
                              <div className="code-gov-gap-card-main">
                                <div className="code-gov-gap-card-title-row">
                                  <span className="code-gov-kind-badge">
                                    {gap.kind}
                                  </span>
                                  <strong className="code-gov-gap-name">
                                    {gap.logical_name
                                      ? `${gap.logical_name} (${gap.name})`
                                      : gap.name}
                                  </strong>
                                  <span className="code-gov-mono-muted">
                                    {gap.package_name}
                                  </span>
                                </div>
                                <div className="code-gov-gap-meta-row">
                                  <span>
                                    预期 {gap.expected_operation_count} 方法 /{" "}
                                    {gap.expected_column_count} 列
                                  </span>
                                  {gap.requirement_codes.length > 0 ? (
                                    <span className="code-gov-req-chips">
                                      {gap.requirement_codes.map((code) => (
                                        <span key={code} className="req-code-badge">
                                          {code}
                                        </span>
                                      ))}
                                    </span>
                                  ) : (
                                    <span className="code-gov-mono-muted">
                                      未绑定需求
                                    </span>
                                  )}
                                </div>
                              </div>
                              <div className="code-gov-gap-card-actions">
                                <button
                                  type="button"
                                  className="qe-btn"
                                  disabled={gap.diagram_ids.length === 0}
                                  title={
                                    gap.diagram_ids.length > 0
                                      ? "跳转到所属设计图并选中该元素"
                                      : "该设计元素尚未投影到画布"
                                  }
                                  onClick={() => {
                                    if (gap.diagram_ids[0]) {
                                      onOpenDiagram(
                                        gap.diagram_ids[0],
                                        gap.design_element_id
                                      );
                                      onClose();
                                    }
                                  }}
                                >
                                  定位设计图
                                </button>
                                <button
                                  type="button"
                                  className="qe-btn primary"
                                  onClick={() => void handleCopyContract(gap)}
                                >
                                  复制待开发契约包
                                </button>
                              </div>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}

                  {gapSubTab === "shadow" && (
                    <>
                      {gapReport.shadow_subdomains.length > 0 && (
                        <div className="code-gov-section">
                          <div className="code-gov-drift-group-head">
                            <span className="code-gov-drift-group-title">
                              未纳管业务子域汇总（按野生元素数量排序）
                            </span>
                            <span className="code-gov-badge added">
                              {gapReport.shadow_subdomains.length} 域
                            </span>
                          </div>
                          <div className="code-gov-subdomain-grid">
                            {gapReport.shadow_subdomains.map((sub) => {
                              const domainItemIds = gapReport.shadow_code_items
                                .filter((it) => it.subdomain === sub.subdomain)
                                .map((it) => it.reversed_element_id);
                              return (
                                <div
                                  key={sub.subdomain}
                                  className="code-gov-subdomain-card"
                                >
                                  <div className="code-gov-subdomain-head">
                                    <div>
                                      <strong style={{ fontSize: 12 }}>
                                        {sub.logical_name}
                                      </strong>
                                      <span
                                        className="code-gov-mono-muted"
                                        style={{ marginLeft: 6 }}
                                      >
                                        {sub.subdomain}
                                      </span>
                                    </div>
                                    <span className="code-gov-badge missing">
                                      野生 {sub.shadow_count}/{sub.total_core_count}
                                    </span>
                                  </div>
                                  {sub.sample_elements.length > 0 && (
                                    <div className="code-gov-detail">
                                      示例：{sub.sample_elements.join(" · ")}
                                    </div>
                                  )}
                                  <div className="code-gov-actions-row">
                                    <button
                                      type="button"
                                      className="qe-btn primary"
                                      disabled={
                                        isDisabled || domainItemIds.length === 0
                                      }
                                      onClick={() =>
                                        void handlePromoteIds(
                                          domainItemIds,
                                          `子域「${sub.logical_name}」`
                                        )
                                      }
                                    >
                                      整域纳管进设计 ({domainItemIds.length})
                                    </button>
                                  </div>
                                </div>
                              );
                            })}
                          </div>
                        </div>
                      )}

                      <div className="code-gov-section">
                        <div className="code-gov-drift-group-head">
                          <span className="code-gov-drift-group-title">
                            野生代码元素明细
                          </span>
                          <span className="code-gov-badge missing">
                            {gapReport.shadow_code_items.length}
                          </span>
                        </div>
                        {gapReport.shadow_code_items.length === 0 ? (
                          <div className="code-gov-empty-hint">
                            ✓ 全部逆向核心代码与表实体均已纳管或回绑正向设计。
                          </div>
                        ) : (
                          <div className="code-gov-gap-list">
                            {gapReport.shadow_code_items.map((item) => (
                              <div
                                key={item.reversed_element_id}
                                className="code-gov-gap-card"
                              >
                                <div className="code-gov-gap-card-main">
                                  <div className="code-gov-gap-card-title-row">
                                    <span className="code-gov-kind-badge">
                                      {item.kind}
                                    </span>
                                    <strong className="code-gov-gap-name">
                                      {item.logical_name
                                        ? `${item.logical_name} (${item.name})`
                                        : item.name}
                                    </strong>
                                    <span className="code-gov-cat-tag">
                                      {item.subdomain_logical_name}
                                    </span>
                                  </div>
                                  <div className="code-gov-gap-meta-row">
                                    {item.source_path && (
                                      <span className="code-gov-mono-muted">
                                        {item.source_path}
                                      </span>
                                    )}
                                    <span>
                                      {item.operation_count} 方法 /{" "}
                                      {item.column_count} 列
                                    </span>
                                  </div>
                                  {item.endpoints.length > 0 && (
                                    <div className="code-gov-req-chips">
                                      {item.endpoints.slice(0, 4).map((ep, idx) => (
                                        <span
                                          key={`${ep}-${idx}`}
                                          className="inspector-contract-badge"
                                        >
                                          {ep}
                                        </span>
                                      ))}
                                      {item.endpoints.length > 4 && (
                                        <span className="code-gov-mono-muted">
                                          +{item.endpoints.length - 4} 端点
                                        </span>
                                      )}
                                    </div>
                                  )}
                                </div>
                                <div className="code-gov-gap-card-actions">
                                  <button
                                    type="button"
                                    className="qe-btn"
                                    disabled={item.diagram_ids.length === 0}
                                    onClick={() => {
                                      if (item.diagram_ids[0]) {
                                        onOpenDiagram(
                                          item.diagram_ids[0],
                                          item.reversed_element_id
                                        );
                                        onClose();
                                      }
                                    }}
                                  >
                                    定位现状图
                                  </button>
                                  <button
                                    type="button"
                                    className="qe-btn primary"
                                    disabled={isDisabled}
                                    onClick={() =>
                                      void handlePromoteIds(
                                        [item.reversed_element_id],
                                        item.name
                                      )
                                    }
                                  >
                                    纳管进设计
                                  </button>
                                </div>
                              </div>
                            ))}
                          </div>
                        )}
                      </div>
                    </>
                  )}

                  {gapSubTab === "drift" && (
                    <div className="code-gov-section">
                      {gapReport.contract_drifts.length === 0 ? (
                        <div className="code-gov-empty-hint">
                          ✓ 所有已映射的设计元素与其代码实现均契约一致，未检出缺失方法或字段偏离。
                        </div>
                      ) : (
                        <div className="code-gov-gap-list">
                          {gapReport.contract_drifts.map((drift) => (
                            <div
                              key={drift.design_element_id}
                              className="code-gov-drift-card mismatch"
                              style={{ gap: 6, padding: "9px 11px" }}
                            >
                              <div className="code-gov-gap-card">
                                <div className="code-gov-gap-card-main">
                                  <div className="code-gov-gap-card-title-row">
                                    <span className="code-gov-kind-badge">
                                      {drift.design_kind}
                                    </span>
                                    <strong className="code-gov-gap-name">
                                      {drift.design_logical_name
                                        ? `${drift.design_logical_name} (${drift.design_name})`
                                        : drift.design_name}
                                    </strong>
                                    <span style={{ color: "var(--text-muted)" }}>
                                      ↔
                                    </span>
                                    <span className="code-gov-target">
                                      {drift.reversed_names.join(", ")}
                                    </span>
                                  </div>
                                </div>
                                <div className="code-gov-gap-card-actions">
                                  <button
                                    type="button"
                                    className="qe-btn"
                                    disabled={
                                      drift.design_diagram_ids.length === 0
                                    }
                                    onClick={() => {
                                      if (drift.design_diagram_ids[0]) {
                                        onOpenDiagram(
                                          drift.design_diagram_ids[0],
                                          drift.design_element_id
                                        );
                                        onClose();
                                      }
                                    }}
                                  >
                                    定位设计图
                                  </button>
                                  <button
                                    type="button"
                                    className="qe-btn"
                                    disabled={
                                      drift.reversed_diagram_ids.length === 0
                                    }
                                    onClick={() => {
                                      if (drift.reversed_diagram_ids[0]) {
                                        onOpenDiagram(
                                          drift.reversed_diagram_ids[0],
                                          drift.reversed_element_ids[0] ?? null
                                        );
                                        onClose();
                                      }
                                    }}
                                  >
                                    定位现状图
                                  </button>
                                </div>
                              </div>

                              {drift.missing_in_code.length > 0 && (
                                <div className="code-gov-req-chips">
                                  <span className="code-gov-cat-tag">
                                    代码侧缺失
                                  </span>
                                  {drift.missing_in_code.map((m, idx) => (
                                    <span key={`${m}-${idx}`} className="code-gov-badge missing">
                                      {m}
                                    </span>
                                  ))}
                                </div>
                              )}
                              {drift.extra_in_code.length > 0 && (
                                <div className="code-gov-req-chips">
                                  <span className="code-gov-cat-tag">
                                    代码侧额外扩展
                                  </span>
                                  {drift.extra_in_code.slice(0, 6).map((ex, idx) => (
                                    <span key={`${ex}-${idx}`} className="code-gov-badge added">
                                      {ex}
                                    </span>
                                  ))}
                                  {drift.extra_in_code.length > 6 && (
                                    <span className="code-gov-mono-muted">
                                      +{drift.extra_in_code.length - 6} 项
                                    </span>
                                  )}
                                </div>
                              )}
                              {drift.mismatch_notes.map((note, idx) => (
                                <div key={idx} className="code-gov-detail">
                                  • {note}
                                </div>
                              ))}
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </>
              )}
            </>
          )}

          {activeTab === "reverse" && (
            <>
              <div className="code-gov-section">
                <div className="code-gov-section-desc">
                  针对 Spring Boot / MyBatis-Plus Java 源码与 Flyway SQL
                  迁移脚本执行四阶金字塔逆向建模，并
                  <strong>幂等合入当前项目「{project.name}」的</strong>{" "}
                  <code>90_code_reality</code>{" "}
                  空间：完整保留原有正向需求、设计与图表，绝不新建分裂项目。
                </div>

                <div className="code-gov-field">
                  <label className="code-gov-label">Java 源码根目录（必填）</label>
                  <div className="code-gov-input-row">
                    <input
                      className="code-gov-input"
                      type="text"
                      value={revSrcDir}
                      onChange={(e) => setRevSrcDir(e.target.value)}
                      placeholder="例如 D:\workspace\service-app\src\main\java"
                    />
                    <button
                      type="button"
                      className="qe-btn"
                      onClick={() =>
                        void handlePickDirectory(
                          "选择 Java 源码根目录",
                          setRevSrcDir
                        )
                      }
                      disabled={isDisabled}
                    >
                      选择目录
                    </button>
                  </div>
                </div>

                <div className="code-gov-field">
                  <label className="code-gov-label">
                    SQL 迁移目录（可选，留空自动探测 db/migration）
                  </label>
                  <div className="code-gov-input-row">
                    <input
                      className="code-gov-input"
                      type="text"
                      value={revSqlDir}
                      onChange={(e) => setRevSqlDir(e.target.value)}
                      placeholder="例如 D:\workspace\service-app\src\main\resources\db\migration"
                    />
                    <button
                      type="button"
                      className="qe-btn"
                      onClick={() =>
                        void handlePickDirectory(
                          "选择 SQL 迁移目录（可选）",
                          setRevSqlDir
                        )
                      }
                      disabled={isDisabled}
                    >
                      选择目录
                    </button>
                  </div>
                </div>

                <div className="code-gov-field-grid">
                  <div className="code-gov-field">
                    <label className="code-gov-label">
                      根包名过滤 Base Package（可选）
                    </label>
                    <input
                      className="code-gov-input"
                      type="text"
                      value={revBasePackage}
                      onChange={(e) => setRevBasePackage(e.target.value)}
                      placeholder="例如 com.anban.care（留空自动探测）"
                    />
                  </div>
                  <div
                    className="code-gov-field"
                    style={{ justifyContent: "flex-end" }}
                  >
                    <label className="code-gov-checkbox">
                      <input
                        type="checkbox"
                        checked={autoBridge}
                        onChange={(e) => setAutoBridge(e.target.checked)}
                      />
                      <span>自动桥接正向设计元素（Design ↔ Reversed）</span>
                    </label>
                  </div>
                </div>

                <div className="code-gov-actions-row">
                  <button
                    type="button"
                    className="req-scaffold-btn"
                    onClick={() => void handleRunReverse()}
                    disabled={isDisabled || !revSrcDir.trim()}
                  >
                    {submitting
                      ? "正在逆向扫描并合入当前项目..."
                      : summary.has_reversed_layer
                        ? "幂等刷新代码现状层 (90_code_reality)"
                        : "挂载代码现状逆向层至当前项目"}
                  </button>
                </div>
              </div>

              {reverseResult && (
                <div className="code-gov-section">
                  <div
                    className="code-gov-alert ok"
                    style={{
                      flexDirection: "row",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 10,
                    }}
                  >
                    <span>
                      ✓ 已将「{reverseResult.report.project_name}」代码现状刷新至{" "}
                      <code>90_code_reality</code>（桥接{" "}
                      {reverseResult.report.bridged_design_count} 个设计元素）
                    </span>
                    <div style={{ display: "inline-flex", gap: 6 }}>
                      <button
                        type="button"
                        className="req-scaffold-btn"
                        style={{ height: 26, padding: "0 10px", fontSize: 11 }}
                        onClick={() => setActiveTab("gap")}
                      >
                        查看差距分析 ➔
                      </button>
                      {(() => {
                        const targetL0Id =
                          reverseResult.report.l0_diagram_ids[0] ??
                          reverseResult.report.generated_diagrams[0] ??
                          null;
                        return targetL0Id ? (
                          <button
                            type="button"
                            className="qe-btn"
                            onClick={() => {
                              onOpenDiagram(targetL0Id);
                              onClose();
                            }}
                          >
                            打开 L0 现状图
                          </button>
                        ) : null;
                      })()}
                    </div>
                  </div>

                  <div className="code-gov-rev-grid">
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.scanned_java_files}
                      </span>
                      <span className="code-gov-rev-lbl">扫描 Java 文件</span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.scanned_sql_files} /{" "}
                        {reverseResult.report.table_count}
                      </span>
                      <span className="code-gov-rev-lbl">
                        SQL 脚本 / 物理表
                      </span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.bridged_design_count}
                      </span>
                      <span className="code-gov-rev-lbl">已桥接设计元素</span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.core_element_count} /{" "}
                        {reverseResult.report.folded_noise_count}
                      </span>
                      <span className="code-gov-rev-lbl">
                        核心元素 / 折叠胶水噪音
                      </span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.l0_diagram_ids.length} /{" "}
                        {reverseResult.report.l1_diagram_ids.length} /{" "}
                        {reverseResult.report.l2_diagram_ids.length}
                      </span>
                      <span className="code-gov-rev-lbl">
                        L0 / L1 / L2 图表 (共{" "}
                        {reverseResult.report.generated_diagrams.length})
                      </span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.business_domain_count}
                      </span>
                      <span className="code-gov-rev-lbl">业务子域聚类</span>
                    </div>
                  </div>

                  <div className="code-gov-drift-group">
                    <div className="code-gov-drift-group-head">
                      <span className="code-gov-drift-group-title">
                        检出架构异味与技术债线索
                      </span>
                      <span
                        className={`code-gov-badge ${
                          reverseResult.report.architecture_smells.length > 0
                            ? "added"
                            : "mismatch"
                        }`}
                      >
                        {reverseResult.report.architecture_smells.length}
                      </span>
                    </div>
                    {reverseResult.report.architecture_smells.length === 0 ? (
                      <div className="code-gov-empty-hint">
                        未检出循环依赖、上帝类、孤立物理表或 Controller
                        直连 Mapper 等高风险架构异味。
                      </div>
                    ) : (
                      <div className="code-gov-drift-list">
                        {reverseResult.report.architecture_smells.map(
                          (smell, idx) => (
                            <div
                              key={`${smell.kind}-${smell.target}-${idx}`}
                              className={`code-gov-drift-card ${
                                smell.severity === "error" ||
                                smell.severity === "high"
                                  ? "missing"
                                  : "added"
                              }`}
                            >
                              <div className="code-gov-drift-card-top">
                                <span className="code-gov-cat-tag">
                                  {smell.severity.toUpperCase()}
                                </span>
                                <span className="code-gov-cat-tag">
                                  {smell.kind}
                                </span>
                                <span className="code-gov-target">
                                  {smell.target}
                                </span>
                              </div>
                              <div className="code-gov-detail">
                                {smell.message}
                              </div>
                            </div>
                          )
                        )}
                      </div>
                    )}
                  </div>
                </div>
              )}
            </>
          )}

          {activeTab === "export" && (
            <>
              <div className="code-gov-subtabs">
                <button
                  type="button"
                  className={`code-gov-subtab${exportSubTab === "export" ? " active" : ""}`}
                  onClick={() => {
                    setExportSubTab("export");
                    setError(null);
                  }}
                >
                  导出纯净 Java 21 模块
                </button>
                <button
                  type="button"
                  className={`code-gov-subtab${exportSubTab === "drift_sync" ? " active" : ""}`}
                  onClick={() => {
                    setExportSubTab("drift_sync");
                    setError(null);
                  }}
                >
                  局部结构漂移审查与同步
                </button>
              </div>

              {exportSubTab === "export" ? (
                <>
                  <div className="code-gov-section">
                    <div className="code-gov-section-desc">
                      仅从<strong>正向设计空间</strong>与类图生成纯净的 Java
                      21 包目录与 <code>.java</code> 源码（自动隔离{" "}
                      <code>90_code_reality</code>），绝不生成{" "}
                      <code>pom.xml</code>、<code>build.gradle</code>{" "}
                      或任何框架配置文件。
                    </div>

                    <div className="code-gov-field">
                      <label className="code-gov-label">输出目录路径</label>
                      <div className="code-gov-input-row">
                        <input
                          className="code-gov-input"
                          type="text"
                          value={outDir}
                          onChange={(e) => setOutDir(e.target.value)}
                          placeholder="例如 D:\workspace\service-domain\src\main\java"
                        />
                        <button
                          type="button"
                          className="qe-btn"
                          onClick={() =>
                            void handlePickDirectory(
                              "选择 Java 代码模块导出目录",
                              setOutDir
                            )
                          }
                          disabled={isDisabled}
                        >
                          选择输出目录
                        </button>
                      </div>
                    </div>

                    <div className="code-gov-field-grid">
                      <div className="code-gov-field">
                        <label className="code-gov-label">
                          根包名 Base Package（可选）
                        </label>
                        <input
                          className="code-gov-input"
                          type="text"
                          value={exportBasePackage}
                          onChange={(e) => setExportBasePackage(e.target.value)}
                          placeholder="例如 com.company.domain"
                        />
                      </div>
                      <div
                        className="code-gov-field"
                        style={{ justifyContent: "flex-end" }}
                      >
                        <label className="code-gov-checkbox">
                          <input
                            type="checkbox"
                            checked={includeErEntities}
                            onChange={(e) =>
                              setIncludeErEntities(e.target.checked)
                            }
                          />
                          <span>包含 ER 实体表 / 数据模型生成持久化类</span>
                        </label>
                      </div>
                    </div>

                    <div className="code-gov-actions-row">
                      <button
                        type="button"
                        className="req-scaffold-btn"
                        onClick={() => void handleRunExport()}
                        disabled={isDisabled || !outDir.trim()}
                      >
                        {submitting ? "正在生成 Java 代码..." : "导出代码模块"}
                      </button>
                    </div>
                  </div>

                  {exportReport && (
                    <div className="code-gov-section">
                      <div className="code-gov-alert ok">
                        <span>
                          ✓ 零构建配置污染 · 已导出 {exportReport.files.length}{" "}
                          个纯 <code>.java</code> 源码文件，可直接用于项目开发
                        </span>
                        <span className="code-gov-mono-muted">
                          {exportReport.out_dir}
                        </span>
                      </div>

                      {exportReport.files.length === 0 ? (
                        <div className="code-gov-empty-hint">
                          当前模型中没有可导出的正向类、接口、枚举或服务元素。
                        </div>
                      ) : (
                        <div className="code-gov-file-list">
                          {exportReport.files.map((file) => (
                            <div
                              key={`${file.element_id}-${file.relative_path}`}
                              className="code-gov-file-row"
                            >
                              <div className="code-gov-file-main">
                                <span className="code-gov-kind-badge">
                                  {file.kind}
                                </span>
                                <span className="code-gov-file-type">
                                  {file.type_name}
                                </span>
                                <span className="code-gov-mono-muted">
                                  {file.java_package || "(默认包)"}
                                </span>
                              </div>
                              <span className="code-gov-file-path">
                                {file.relative_path}
                              </span>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </>
              ) : (
                <>
                  <div className="code-gov-section">
                    <div className="code-gov-section-desc">
                      扫描本地 Java 源码目录并对照当前正向模型核验结构漂移；支持将增量变更一键同步至架构类图并支持{" "}
                      <code>Ctrl+Z</code> 整批回滚。
                    </div>

                    <div className="code-gov-field">
                      <label className="code-gov-label">Java 源码目录</label>
                      <div className="code-gov-input-row">
                        <input
                          className="code-gov-input"
                          type="text"
                          value={srcDir}
                          onChange={(e) => setSrcDir(e.target.value)}
                          placeholder="例如 D:\workspace\service-domain\src\main\java"
                        />
                        <button
                          type="button"
                          className="qe-btn"
                          onClick={() =>
                            void handlePickDirectory(
                              "选择待审查的 Java 源码目录",
                              setSrcDir
                            )
                          }
                          disabled={isDisabled}
                        >
                          选择 Java 源码目录
                        </button>
                      </div>
                    </div>

                    <div className="code-gov-field-grid">
                      <div className="code-gov-field">
                        <label className="code-gov-label">
                          包前缀过滤 Base Package（可选）
                        </label>
                        <input
                          className="code-gov-input"
                          type="text"
                          value={syncBasePackage}
                          onChange={(e) => setSyncBasePackage(e.target.value)}
                          placeholder="留空则按源码包名自动对齐"
                        />
                      </div>
                      <div className="code-gov-field">
                        <label className="code-gov-label">
                          目标投影类图（可选）
                        </label>
                        <select
                          className="code-gov-select"
                          value={targetDiagramId}
                          onChange={(e) => setTargetDiagramId(e.target.value)}
                        >
                          <option value="">
                            自动匹配现有类图或创建「代码现状反向架构图」
                          </option>
                          {classDiagrams.map((diag) => (
                            <option key={diag.id} value={diag.id}>
                              {diag.name} ({diag.level})
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>

                    <label className="code-gov-checkbox">
                      <input
                        type="checkbox"
                        checked={autoLayout}
                        onChange={(e) => setAutoLayout(e.target.checked)}
                      />
                      <span>
                        同步后执行分图种自动排版（保留人工已锁定节点坐标）
                      </span>
                    </label>

                    <div className="code-gov-actions-row">
                      <button
                        type="button"
                        className="qe-btn"
                        onClick={() => void handleInspect()}
                        disabled={isDisabled || !srcDir.trim()}
                      >
                        {submitting ? "正在扫描分析..." : "检测代码与模型偏离"}
                      </button>
                      <button
                        type="button"
                        className="req-scaffold-btn"
                        onClick={() => void handleSyncToModel()}
                        disabled={isDisabled || !srcDir.trim()}
                      >
                        {submitting
                          ? "正在同步并成图..."
                          : "同步现状并呈现到架构图"}
                      </button>
                    </div>
                  </div>

                  {driftReport && (
                    <div className="code-gov-section">
                      <div className="code-gov-stats-bar">
                        <span
                          className={`code-gov-sync-pill ${driftReport.in_sync ? "ok" : "warn"}`}
                        >
                          {driftReport.in_sync
                            ? "✓ 模型与源码结构完全一致"
                            : "⚠ 存在模型与代码结构偏离"}
                        </span>
                        <span className="code-gov-stat-chip">
                          扫描文件：<strong>{driftReport.scanned_files}</strong>
                        </span>
                        <span className="code-gov-stat-chip added">
                          代码新增 (黑盒扩展)：
                          <strong>{driftReport.added_in_code.length}</strong>
                        </span>
                        <span className="code-gov-stat-chip missing">
                          代码缺失：
                          <strong>{driftReport.missing_in_code.length}</strong>
                        </span>
                        <span className="code-gov-stat-chip mismatch">
                          签名不一致：
                          <strong>
                            {driftReport.signature_mismatches.length}
                          </strong>
                        </span>
                      </div>

                      {lastSyncOpsCount !== null && lastSyncOpsCount === 0 && (
                        <div className="code-gov-alert ok">
                          <span>
                            当前源码与语义模型已对齐，未产生需要写入模型库的增量变更。
                          </span>
                        </div>
                      )}

                      <div className="code-gov-drift-groups">
                        {renderDriftGroup(
                          "代码新增 (黑盒扩展)",
                          "added",
                          driftReport.added_in_code,
                          "未检测到代码侧私自新增的类、字段、方法或关系。"
                        )}
                        {renderDriftGroup(
                          "代码缺失",
                          "missing",
                          driftReport.missing_in_code,
                          "模型中已设计的结构均已在源码中落位。"
                        )}
                        {renderDriftGroup(
                          "签名不一致",
                          "mismatch",
                          driftReport.signature_mismatches,
                          "方法参数列表及返回类型签名与模型一致。"
                        )}
                      </div>
                    </div>
                  )}
                </>
              )}
            </>
          )}
        </div>

        <div className="code-gov-modal-footer">
          <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
            提示：纳管进设计与同步变更均写入事务日志，可随时按{" "}
            <code>Ctrl+Z</code> 一键整批回滚。
          </span>
          <button type="button" className="qe-btn" onClick={onClose}>
            关闭
          </button>
        </div>
      </div>
    </div>
  );
}
