/**
 * IDEA / PyCharm 风格「代码与模型」设置对话框：
 * 左侧树形导航（代码逆向 / Java 导出 / 结构同步），右侧双列表单与紧凑结果反馈。
 */

import { useEffect, useMemo, useState } from "react";
import { formatRpcError, pickDirectory } from "../api/tauriClient";
import { findDefaultGapDiagramId } from "../store/workbenchHelpers";
import type {
  CodeDriftReport,
  CodeSyncSessionResponse,
  JavaCodeOptions,
  JavaExportReport,
  ProjectDocument,
  ReverseCodeSessionResponse,
} from "../types/model";
import { Icon } from "./Icon";

export type CodeGovernanceTab = "reverse" | "export" | "sync";

export interface CodeGovernanceModalProps {
  open: boolean;
  initialTab: CodeGovernanceTab;
  project: ProjectDocument;
  busy: boolean;
  onClose: () => void;
  onReverseSessionCodebase: (
    srcDir: string,
    sqlDir?: string | null,
    basePackage?: string | null,
    autoBridge?: boolean
  ) => Promise<ReverseCodeSessionResponse>;
  onOpenGapDiagram: () => void;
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

const NAV_ITEMS: Array<{
  key: CodeGovernanceTab;
  label: string;
  keywords: string;
}> = [
  { key: "reverse", label: "代码逆向", keywords: "reverse java sql 逆向 扫描" },
  { key: "export", label: "Java 导出", keywords: "export java 生成 导出" },
  { key: "sync", label: "结构同步", keywords: "sync drift 同步 差异 漂移" },
];

interface PathFieldInputProps {
  value: string;
  placeholder: string;
  disabled: boolean;
  onChange: (val: string) => void;
  onBrowse: () => void;
}

function PathFieldInput({
  value,
  placeholder,
  disabled,
  onChange,
  onBrowse,
}: PathFieldInputProps) {
  return (
    <div className="idea-path-input-wrap">
      <input
        className="idea-input has-browse"
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
      />
      <button
        type="button"
        className="idea-browse-btn"
        title="浏览目录"
        disabled={disabled}
        onClick={onBrowse}
      >
        <Icon name="folder" size={13} />
      </button>
    </div>
  );
}

export function CodeGovernanceModal({
  open,
  initialTab,
  project,
  busy,
  onClose,
  onReverseSessionCodebase,
  onOpenGapDiagram,
  onOpenDiagram,
  onExportCode,
  onInspectDrift,
  onSyncCodeToModel,
  onNotify,
}: CodeGovernanceModalProps) {
  const [activeTab, setActiveTab] = useState<CodeGovernanceTab>(initialTab);
  const [navSearch, setNavSearch] = useState("");
  const [groupExpanded, setGroupExpanded] = useState(true);

  // 代码逆向表单状态
  const [revSrcDir, setRevSrcDir] = useState("");
  const [revSqlDir, setRevSqlDir] = useState("");
  const [revBasePackage, setRevBasePackage] = useState("");
  const [autoBridge, setAutoBridge] = useState(true);
  const [reverseResult, setReverseResult] =
    useState<ReverseCodeSessionResponse | null>(null);

  // Java 导出表单状态
  const [outDir, setOutDir] = useState("");
  const [exportBasePackage, setExportBasePackage] =
    useState("com.company.domain");
  const [includeErEntities, setIncludeErEntities] = useState(false);
  const [exportReport, setExportReport] = useState<JavaExportReport | null>(
    null
  );
  const [exportFilesExpanded, setExportFilesExpanded] = useState(false);

  // 结构同步表单状态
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

  const filteredNavItems = useMemo(() => {
    const q = navSearch.trim().toLowerCase();
    if (!q) return NAV_ITEMS;
    return NAV_ITEMS.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        item.keywords.toLowerCase().includes(q)
    );
  }, [navSearch]);

  if (!open) return null;

  const isDisabled = busy || submitting;
  const currentTitle =
    NAV_ITEMS.find((item) => item.key === activeTab)?.label ?? "代码逆向";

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
      setError("请填写 Java 源码路径");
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

  const handleRunExport = async () => {
    const trimmedDir = outDir.trim();
    if (!trimmedDir) {
      setError("请填写输出目录");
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
      setExportFilesExpanded(false);
      onNotify(`已生成 ${report.files.length} 个 .java 文件`);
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
      setError("请填写源码目录");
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
      setError("请填写源码目录");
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

  const handlePrimaryAction = () => {
    if (activeTab === "reverse") {
      void handleRunReverse();
    } else if (activeTab === "export") {
      void handleRunExport();
    } else {
      void handleSyncToModel();
    }
  };

  const primaryDisabled =
    isDisabled ||
    (activeTab === "reverse"
      ? !revSrcDir.trim()
      : activeTab === "export"
        ? !outDir.trim()
        : !srcDir.trim());

  const primaryLabel =
    activeTab === "reverse"
      ? submitting
        ? "逆向中..."
        : "执行逆向"
      : activeTab === "export"
        ? submitting
          ? "导出中..."
          : "导出"
        : submitting
          ? "同步中..."
          : "同步到模型";

  const handleOpenGapOrL0 = () => {
    const latestDoc = reverseResult?.snapshot.project ?? project;
    const gapId = findDefaultGapDiagramId(latestDoc);
    if (gapId) {
      onOpenGapDiagram();
      onClose();
      return;
    }
    const fallbackL0 =
      reverseResult?.report.l0_diagram_ids[0] ??
      reverseResult?.report.generated_diagrams[0];
    if (fallbackL0) {
      onOpenDiagram(fallbackL0);
    } else {
      onOpenGapDiagram();
    }
    onClose();
  };

  const compactDiffRows = driftReport
    ? [
        ...driftReport.added_in_code.map((item) => ({
          tone: "added" as const,
          badge: `+ ${item.category}`,
          target: item.target,
          detail: item.detail,
        })),
        ...driftReport.signature_mismatches.map((item) => ({
          tone: "added" as const,
          badge: `≠ ${item.category}`,
          target: item.target,
          detail: item.detail,
        })),
        ...driftReport.missing_in_code.map((item) => ({
          tone: "missing" as const,
          badge: `- ${item.category}`,
          target: item.target,
          detail: item.detail,
        })),
      ]
    : [];

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="idea-settings-modal"
        onClick={(ev) => ev.stopPropagation()}
      >
        <div className="idea-modal-header">
          <span className="idea-modal-title">代码与模型</span>
          <button className="icon-btn" onClick={onClose} title="关闭 (Esc)">
            <Icon name="close" size={14} />
          </button>
        </div>

        <div className="idea-settings-body">
          {/* 左侧 176px 树形导航 */}
          <aside className="idea-settings-sidebar">
            <div className="idea-nav-search-wrap">
              <Icon name="search" size={12} />
              <input
                type="text"
                className="idea-nav-search"
                value={navSearch}
                onChange={(e) => setNavSearch(e.target.value)}
                placeholder="搜索..."
              />
            </div>

            <div className="idea-nav-tree">
              <button
                type="button"
                className="idea-nav-group-btn"
                onClick={() => setGroupExpanded((v) => !v)}
              >
                <span>{groupExpanded ? "▾" : "▸"} 代码与模型</span>
              </button>
              {groupExpanded && (
                <div className="idea-nav-children">
                  {filteredNavItems.length === 0 ? (
                    <div className="idea-nav-empty">无匹配项</div>
                  ) : (
                    filteredNavItems.map((item) => (
                      <button
                        key={item.key}
                        type="button"
                        className={`idea-nav-item${activeTab === item.key ? " active" : ""}`}
                        onClick={() => {
                          setActiveTab(item.key);
                          setError(null);
                        }}
                      >
                        {item.label}
                      </button>
                    ))
                  )}
                </div>
              )}
            </div>
          </aside>

          {/* 右侧表单内容区 */}
          <div className="idea-settings-content">
            <div className="idea-breadcrumb">
              <span>代码与模型</span>
              <span className="idea-bc-sep">›</span>
              <strong>{currentTitle}</strong>
            </div>

            <div className="idea-form-scroll">
              {error && <div className="idea-error-line">{error}</div>}

              {activeTab === "reverse" && (
                <div className="idea-form-rows">
                  <div className="idea-form-row">
                    <label className="idea-form-label">Java 源码路径:</label>
                    <div className="idea-form-control">
                      <PathFieldInput
                        value={revSrcDir}
                        placeholder="D:\workspace\app\src\main\java"
                        disabled={isDisabled}
                        onChange={setRevSrcDir}
                        onBrowse={() =>
                          void handlePickDirectory("选择 Java 源码路径", setRevSrcDir)
                        }
                      />
                      <div className="idea-form-hint">Java / Spring Boot 源码目录</div>
                    </div>
                  </div>

                  <div className="idea-form-row">
                    <label className="idea-form-label">SQL 迁移路径:</label>
                    <div className="idea-form-control">
                      <PathFieldInput
                        value={revSqlDir}
                        placeholder="可选"
                        disabled={isDisabled}
                        onChange={setRevSqlDir}
                        onBrowse={() =>
                          void handlePickDirectory("选择 SQL 迁移路径", setRevSqlDir)
                        }
                      />
                      <div className="idea-form-hint">留空自动探测 db/migration</div>
                    </div>
                  </div>

                  <div className="idea-form-row">
                    <label className="idea-form-label">基础包名:</label>
                    <div className="idea-form-control">
                      <input
                        className="idea-input"
                        type="text"
                        value={revBasePackage}
                        onChange={(e) => setRevBasePackage(e.target.value)}
                        placeholder="例如 com.acme.app"
                      />
                      <div className="idea-form-hint">留空自动识别公共包前缀</div>
                    </div>
                  </div>

                  <div className="idea-form-row">
                    <span className="idea-form-label" />
                    <div className="idea-form-control">
                      <label className="idea-checkbox">
                        <input
                          type="checkbox"
                          checked={autoBridge}
                          onChange={(e) => setAutoBridge(e.target.checked)}
                        />
                        <span>自动关联已有设计元素</span>
                      </label>
                    </div>
                  </div>

                  {reverseResult && (
                    <div className="idea-result-bar">
                      <span>
                        已解析 {reverseResult.report.scanned_java_files} Java /{" "}
                        {reverseResult.report.scanned_sql_files} SQL，关联{" "}
                        {reverseResult.report.bridged_design_count} 项设计
                      </span>
                      <button
                        type="button"
                        className="qe-btn primary"
                        onClick={handleOpenGapOrL0}
                      >
                        打开差距图
                      </button>
                    </div>
                  )}
                </div>
              )}

              {activeTab === "export" && (
                <div className="idea-form-rows">
                  <div className="idea-form-row">
                    <label className="idea-form-label">输出目录:</label>
                    <div className="idea-form-control">
                      <PathFieldInput
                        value={outDir}
                        placeholder="D:\workspace\domain\src\main\java"
                        disabled={isDisabled}
                        onChange={setOutDir}
                        onBrowse={() =>
                          void handlePickDirectory("选择输出目录", setOutDir)
                        }
                      />
                      <div className="idea-form-hint">仅导出正向设计包 .java 文件</div>
                    </div>
                  </div>

                  <div className="idea-form-row">
                    <label className="idea-form-label">基础包名:</label>
                    <div className="idea-form-control">
                      <input
                        className="idea-input"
                        type="text"
                        value={exportBasePackage}
                        onChange={(e) => setExportBasePackage(e.target.value)}
                        placeholder="com.company.domain"
                      />
                    </div>
                  </div>

                  <div className="idea-form-row">
                    <span className="idea-form-label" />
                    <div className="idea-form-control">
                      <label className="idea-checkbox">
                        <input
                          type="checkbox"
                          checked={includeErEntities}
                          onChange={(e) => setIncludeErEntities(e.target.checked)}
                        />
                        <span>包含物理表持久化类</span>
                      </label>
                    </div>
                  </div>

                  {exportReport && (
                    <div className="idea-export-result">
                      <div className="idea-result-bar">
                        <span>已生成 {exportReport.files.length} 个文件</span>
                        {exportReport.files.length > 0 && (
                          <button
                            type="button"
                            className="qe-btn"
                            onClick={() => setExportFilesExpanded((v) => !v)}
                          >
                            {exportFilesExpanded ? "收起清单" : "文件清单"}
                          </button>
                        )}
                      </div>
                      {exportFilesExpanded && exportReport.files.length > 0 && (
                        <div className="idea-compact-list">
                          {exportReport.files.map((file) => (
                            <div
                              key={`${file.element_id}-${file.relative_path}`}
                              className="idea-compact-file-row"
                            >
                              <span className="idea-diff-badge added">{file.type_name}</span>
                              <span className="idea-compact-path">
                                {file.relative_path}
                              </span>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}

              {activeTab === "sync" && (
                <div className="idea-form-rows">
                  <div className="idea-form-row">
                    <label className="idea-form-label">源码目录:</label>
                    <div className="idea-form-control">
                      <PathFieldInput
                        value={srcDir}
                        placeholder="D:\workspace\domain\src\main\java"
                        disabled={isDisabled}
                        onChange={setSrcDir}
                        onBrowse={() =>
                          void handlePickDirectory("选择源码目录", setSrcDir)
                        }
                      />
                    </div>
                  </div>

                  <div className="idea-form-row">
                    <label className="idea-form-label">基础包名:</label>
                    <div className="idea-form-control">
                      <input
                        className="idea-input"
                        type="text"
                        value={syncBasePackage}
                        onChange={(e) => setSyncBasePackage(e.target.value)}
                        placeholder="留空自动识别"
                      />
                    </div>
                  </div>

                  <div className="idea-form-row">
                    <label className="idea-form-label">目标类图:</label>
                    <div className="idea-form-control">
                      <select
                        className="idea-select"
                        value={targetDiagramId}
                        onChange={(e) => setTargetDiagramId(e.target.value)}
                      >
                        <option value="">自动匹配或新建类图</option>
                        {classDiagrams.map((diag) => (
                          <option key={diag.id} value={diag.id}>
                            {diag.name} ({diag.level})
                          </option>
                        ))}
                      </select>
                    </div>
                  </div>

                  <div className="idea-form-row">
                    <span className="idea-form-label" />
                    <div className="idea-form-control">
                      <label className="idea-checkbox">
                        <input
                          type="checkbox"
                          checked={autoLayout}
                          onChange={(e) => setAutoLayout(e.target.checked)}
                        />
                        <span>同步后自动整理布局</span>
                      </label>
                    </div>
                  </div>

                  {driftReport && (
                    <div className="idea-sync-result">
                      <div className="idea-result-bar">
                        <span>
                          {driftReport.in_sync
                            ? `✓ 结构一致（${driftReport.scanned_files} 文件）`
                            : lastSyncOpsCount === 0
                              ? `已对齐（${driftReport.scanned_files} 文件）`
                              : `新增 ${driftReport.added_in_code.length} · 缺失 ${driftReport.missing_in_code.length} · 签名 ${driftReport.signature_mismatches.length}`}
                        </span>
                      </div>
                      {compactDiffRows.length > 0 && (
                        <div className="idea-compact-list">
                          {compactDiffRows.map((row, idx) => (
                            <div
                              key={`${row.badge}-${row.target}-${idx}`}
                              className="idea-compact-diff-row"
                            >
                              <span className={`idea-diff-badge ${row.tone}`}>
                                {row.badge}
                              </span>
                              <span className="idea-compact-target">{row.target}</span>
                              <span className="idea-compact-detail">{row.detail}</span>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        </div>

        <div className="idea-settings-footer">
          <div className="idea-footer-actions">
            {activeTab === "sync" && (
              <button
                type="button"
                className="qe-btn"
                disabled={isDisabled || !srcDir.trim()}
                onClick={() => void handleInspect()}
              >
                检查差异
              </button>
            )}
            <button
              type="button"
              className="qe-btn primary"
              disabled={primaryDisabled}
              onClick={handlePrimaryAction}
            >
              {primaryLabel}
            </button>
            <button type="button" className="qe-btn" onClick={onClose}>
              关闭
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
