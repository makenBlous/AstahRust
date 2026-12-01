/**
 * 代码治理（黑盒代码逆向建模 · 代码偏离审查与同步 · 导出纯净 Java 模块）三页签工作台弹窗。
 *
 * 职责：
 * - Tab 1（reverse）：扫描 Java + SQL 源码目录，四阶金字塔自动逆向为 L0➔L1➔L2 灰盒工程并高亮架构异味；
 * - Tab 2（sync）：扫描本地 Java 源码目录，显式揭示 Agent 黑盒新增/缺失/签名漂移，并支持一键同步呈现至架构类图（支持 Ctrl+Z 整批回滚）；
 * - Tab 3（export）：从语义模型正向导出零构建配置污染的纯 `.java` 包结构与源码清单。
 */

import { useEffect, useMemo, useState } from "react";
import {
  formatRpcError,
  pickDirectory,
  pickSaveProjectJson,
} from "../api/tauriClient";
import type {
  CodeDriftReport,
  CodeSyncSessionResponse,
  DriftItem,
  JavaCodeOptions,
  JavaExportReport,
  ProjectDocument,
  ReverseCodeSessionResponse,
} from "../types/model";
import { Icon } from "./Icon";

export type CodeGovernanceTab = "reverse" | "sync" | "export";

export interface CodeGovernanceModalProps {
  open: boolean;
  initialTab: CodeGovernanceTab;
  project: ProjectDocument;
  busy: boolean;
  onClose: () => void;
  onReverseCodebase: (
    srcDir: string,
    sqlDir?: string | null,
    projectName?: string | null,
    savePath?: string | null
  ) => Promise<ReverseCodeSessionResponse>;
  onOpenDiagram: (diagramId: string) => void;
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
            <div key={`${item.category}-${item.target}-${idx}`} className={`code-gov-drift-card ${badgeClass}`}>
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
  busy,
  onClose,
  onReverseCodebase,
  onOpenDiagram,
  onExportCode,
  onInspectDrift,
  onSyncCodeToModel,
  onNotify,
}: CodeGovernanceModalProps) {
  const [activeTab, setActiveTab] = useState<CodeGovernanceTab>(initialTab);

  // Tab 1 状态：黑盒代码逆向建模
  const [revSrcDir, setRevSrcDir] = useState("");
  const [revSqlDir, setRevSqlDir] = useState("");
  const [revProjectName, setRevProjectName] = useState("");
  const [revSavePath, setRevSavePath] = useState("");
  const [reverseResult, setReverseResult] =
    useState<ReverseCodeSessionResponse | null>(null);

  // Tab 2 状态：代码现状审查与反向同步上图
  const [srcDir, setSrcDir] = useState("");
  const [syncBasePackage, setSyncBasePackage] = useState("");
  const [targetDiagramId, setTargetDiagramId] = useState("");
  const [autoLayout, setAutoLayout] = useState(true);
  const [driftReport, setDriftReport] = useState<CodeDriftReport | null>(null);
  const [lastSyncOpsCount, setLastSyncOpsCount] = useState<number | null>(null);

  // Tab 3 状态：导出纯净 Java 代码模块
  const [outDir, setOutDir] = useState("");
  const [exportBasePackage, setExportBasePackage] = useState("com.company.domain");
  const [includeErEntities, setIncludeErEntities] = useState(false);
  const [exportReport, setExportReport] = useState<JavaExportReport | null>(null);

  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (open) {
      setActiveTab(initialTab);
      setError(null);
    }
  }, [open, initialTab]);

  const classDiagrams = useMemo(
    () =>
      Object.values(project.diagrams).filter((diag) => diag.kind === "class"),
    [project.diagrams]
  );

  if (!open) return null;

  const isDisabled = busy || submitting;

  const handlePickOutDir = async () => {
    try {
      const picked = await pickDirectory("选择 Java 代码模块导出目录");
      if (picked) {
        setOutDir(picked);
        setError(null);
      }
    } catch (err) {
      const msg = formatRpcError(err);
      setError(msg);
      onNotify(`选择输出目录失败: ${msg}`);
    }
  };

  const handlePickSrcDir = async () => {
    try {
      const picked = await pickDirectory("选择待审查的 Java 源码目录");
      if (picked) {
        setSrcDir(picked);
        setError(null);
      }
    } catch (err) {
      const msg = formatRpcError(err);
      setError(msg);
      onNotify(`选择源码目录失败: ${msg}`);
    }
  };

  const handlePickRevSrcDir = async () => {
    try {
      const picked = await pickDirectory("选择 Java 源码根目录");
      if (picked) {
        setRevSrcDir(picked);
        setError(null);
      }
    } catch (err) {
      const msg = formatRpcError(err);
      setError(msg);
      onNotify(`选择 Java 源码根目录失败: ${msg}`);
    }
  };

  const handlePickRevSqlDir = async () => {
    try {
      const picked = await pickDirectory("选择 SQL 迁移目录（可选）");
      if (picked) {
        setRevSqlDir(picked);
        setError(null);
      }
    } catch (err) {
      const msg = formatRpcError(err);
      setError(msg);
      onNotify(`选择 SQL 目录失败: ${msg}`);
    }
  };

  const handlePickRevSavePath = async () => {
    try {
      const defaultName = revProjectName.trim()
        ? `${revProjectName.trim()}.json`
        : "reverse-model.json";
      const picked = await pickSaveProjectJson(defaultName);
      if (picked) {
        setRevSavePath(picked);
        setError(null);
      }
    } catch (err) {
      const msg = formatRpcError(err);
      setError(msg);
      onNotify(`选择保存路径失败: ${msg}`);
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
      const res = await onReverseCodebase(
        trimmedSrc,
        revSqlDir.trim() || null,
        revProjectName.trim() || null,
        revSavePath.trim() || null
      );
      setReverseResult(res);
    } catch (err) {
      setError(formatRpcError(err));
    } finally {
      setSubmitting(false);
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
            <span>代码把控 · 黑盒逆向 · 漂移审查与纯净模块导出</span>
          </div>
          <button className="icon-btn" onClick={onClose} title="关闭 (Esc)">
            <Icon name="close" size={14} />
          </button>
        </div>

        {/* 三页签工作台栏 */}
        <div className="code-gov-tabs">
          <button
            type="button"
            className={`code-gov-tab${activeTab === "reverse" ? " active" : ""}`}
            onClick={() => {
              setActiveTab("reverse");
              setError(null);
            }}
          >
            黑盒代码逆向建模
          </button>
          <button
            type="button"
            className={`code-gov-tab${activeTab === "sync" ? " active" : ""}`}
            onClick={() => {
              setActiveTab("sync");
              setError(null);
            }}
          >
            代码偏离审查与同步
          </button>
          <button
            type="button"
            className={`code-gov-tab${activeTab === "export" ? " active" : ""}`}
            onClick={() => {
              setActiveTab("export");
              setError(null);
            }}
          >
            导出纯净 Java 模块
          </button>
        </div>

        <div className="code-gov-modal-body">
          {error && (
            <div className="code-gov-alert danger">
              <span>操作失败：{error}</span>
            </div>
          )}

          {activeTab === "reverse" ? (
            <>
              <div className="code-gov-section">
                <div className="code-gov-section-desc">
                  针对 Spring Boot / MyBatis-Plus Java 源码与 Flyway SQL 迁移脚本执行四阶金字塔逆向建模：自动合并 DDL 演进、折叠 <code>Mapper</code>/胶水噪音、提取 HTTP 端点与前置鉴权契约，并生成零交叉 <code>L0 ➔ L1 ➔ L2</code> 灰盒视图。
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
                      onClick={() => void handlePickRevSrcDir()}
                      disabled={isDisabled}
                    >
                      选择目录
                    </button>
                  </div>
                </div>

                <div className="code-gov-field">
                  <label className="code-gov-label">SQL 迁移目录（可选，留空自动探测 db/migration）</label>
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
                      onClick={() => void handlePickRevSqlDir()}
                      disabled={isDisabled}
                    >
                      选择目录
                    </button>
                  </div>
                </div>

                <div className="code-gov-field-grid">
                  <div className="code-gov-field">
                    <label className="code-gov-label">逆向项目名称（可选）</label>
                    <input
                      className="code-gov-input"
                      type="text"
                      value={revProjectName}
                      onChange={(e) => setRevProjectName(e.target.value)}
                      placeholder="留空则按源码仓目录名推导"
                    />
                  </div>
                  <div className="code-gov-field">
                    <label className="code-gov-label">保存项目路径 .json（可选）</label>
                    <div className="code-gov-input-row">
                      <input
                        className="code-gov-input"
                        type="text"
                        value={revSavePath}
                        onChange={(e) => setRevSavePath(e.target.value)}
                        placeholder="留空则创建未落盘工作台会话"
                      />
                      <button
                        type="button"
                        className="qe-btn"
                        onClick={() => void handlePickRevSavePath()}
                        disabled={isDisabled}
                      >
                        浏览
                      </button>
                    </div>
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
                      ? "正在逆向分析 Java + SQL..."
                      : "一键逆向为 L0➔L1➔L2 灰盒模型"}
                  </button>
                </div>
              </div>

              {reverseResult && (
                <div className="code-gov-section">
                  <div className="code-gov-alert ok" style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
                    <span>
                      ✓ 已生成灰盒模型「{reverseResult.report.project_name}」并激活为当前会话
                    </span>
                    {(() => {
                      const targetL0Id =
                        reverseResult.report.l0_diagram_ids[0] ??
                        reverseResult.report.generated_diagrams[0] ??
                        reverseResult.snapshot.project.active_diagram_id ??
                        null;
                      return targetL0Id ? (
                        <button
                          type="button"
                          className="req-scaffold-btn"
                          style={{ height: 26, padding: "0 10px", fontSize: 11 }}
                          onClick={() => {
                            onOpenDiagram(targetL0Id);
                            onClose();
                          }}
                        >
                          打开 L0 全景图
                        </button>
                      ) : null;
                    })()}
                  </div>

                  <div className="code-gov-rev-grid">
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">{reverseResult.report.scanned_java_files}</span>
                      <span className="code-gov-rev-lbl">扫描 Java 文件</span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.scanned_sql_files} / {reverseResult.report.table_count}
                      </span>
                      <span className="code-gov-rev-lbl">SQL 脚本 / 物理表</span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">{reverseResult.report.business_domain_count}</span>
                      <span className="code-gov-rev-lbl">业务子域聚类</span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.core_element_count} / {reverseResult.report.folded_noise_count}
                      </span>
                      <span className="code-gov-rev-lbl">核心元素 / 折叠胶水噪音</span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">
                        {reverseResult.report.l0_diagram_ids.length} / {reverseResult.report.l1_diagram_ids.length} / {reverseResult.report.l2_diagram_ids.length}
                      </span>
                      <span className="code-gov-rev-lbl">
                        L0 / L1 / L2 图表 (共 {reverseResult.report.generated_diagrams.length})
                      </span>
                    </div>
                    <div className="code-gov-rev-card">
                      <span className="code-gov-rev-num">{reverseResult.report.pending_enrichment_count}</span>
                      <span className="code-gov-rev-lbl">待补全语义元素</span>
                    </div>
                  </div>

                  <div className="code-gov-drift-group">
                    <div className="code-gov-drift-group-head">
                      <span className="code-gov-drift-group-title">检出架构异味与技术债线索</span>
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
                        未检出循环依赖、上帝类、孤立物理表或 Controller 直连 Mapper 等高风险架构异味。
                      </div>
                    ) : (
                      <div className="code-gov-drift-list">
                        {reverseResult.report.architecture_smells.map((smell, idx) => (
                          <div
                            key={`${smell.kind}-${smell.target}-${idx}`}
                            className={`code-gov-drift-card ${
                              smell.severity === "error" || smell.severity === "high"
                                ? "missing"
                                : "added"
                            }`}
                          >
                            <div className="code-gov-drift-card-top">
                              <span className="code-gov-cat-tag">{smell.severity.toUpperCase()}</span>
                              <span className="code-gov-cat-tag">{smell.kind}</span>
                              <span className="code-gov-target">{smell.target}</span>
                            </div>
                            <div className="code-gov-detail">{smell.message}</div>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                </div>
              )}
            </>
          ) : activeTab === "export" ? (
            <>
              <div className="code-gov-section">
                <div className="code-gov-section-desc">
                  从当前领域模型与类图生成纯净的 Java 21 包目录与 <code>.java</code> 源码，绝不生成{" "}
                  <code>pom.xml</code>、<code>build.gradle</code> 或任何框架配置文件，可直接纳入开发工程。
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
                      onClick={() => void handlePickOutDir()}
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
                  <div className="code-gov-field" style={{ justifyContent: "flex-end" }}>
                    <label className="code-gov-checkbox">
                      <input
                        type="checkbox"
                        checked={includeErEntities}
                        onChange={(e) => setIncludeErEntities(e.target.checked)}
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
                      ✓ 零构建配置污染 · 已导出 {exportReport.files.length} 个纯{" "}
                      <code>.java</code> 源码文件，可直接用于项目开发
                    </span>
                    <span className="code-gov-mono-muted">
                      {exportReport.out_dir}
                    </span>
                  </div>

                  {exportReport.files.length === 0 ? (
                    <div className="code-gov-empty-hint">
                      当前模型中没有可导出的类、接口、枚举或服务元素。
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
                  扫描本地 Java 源码目录并对照当前模型核验结构漂移，消除 Agent 编写代码带来的黑盒扩展；支持将代码现状一键还原至架构类图并支持{" "}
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
                      onClick={() => void handlePickSrcDir()}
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
                  <span>同步后执行分图种自动排版（保留人工已锁定节点坐标）</span>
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
                      <strong>{driftReport.signature_mismatches.length}</strong>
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
        </div>

        <div className="code-gov-modal-footer">
          <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
            提示：反向同步变更均写入事务日志并标注 Agent 新增徽章，可随时按{" "}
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
