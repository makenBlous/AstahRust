/**
 * 默认收起的可折叠底部抽屉组件：
 * - `agent` Tab：展示事务变更日志列表，支持点击定位影响图表/元素与整批回滚（`rollback_session_journal`）；
 * - `validation` Tab：展示全量 10 类静态规则校验结果，支持点击直达定位。
 */

import type {
  JournalEntry,
  ProjectDocument,
  ValidationIssue,
} from "../types/model";
import { Icon } from "./Icon";

export type DrawerTab = "agent" | "validation";

export interface BottomDrawerProps {
  open: boolean;
  activeTab: DrawerTab;
  project: ProjectDocument;
  issues: ValidationIssue[];
  busy: boolean;
  onChangeTab: (tab: DrawerTab) => void;
  onClose: () => void;
  onRollbackJournal: (journalId?: string) => void;
  onJumpToTarget: (diagramId?: string | null, elementId?: string | null, code?: string) => void;
}

export function BottomDrawer({
  open,
  activeTab,
  project,
  issues,
  busy,
  onChangeTab,
  onClose,
  onRollbackJournal,
  onJumpToTarget,
}: BottomDrawerProps) {
  const journals: JournalEntry[] = [...project.journal].reverse();
  const unresolvedCount = issues.filter((i) => !i.resolved).length;

  return (
    <section className={`bottom-drawer${open ? " open" : ""}`}>
      <div className="drawer-header">
        <div className="drawer-tabs">
          <button
            className={`drawer-tab${activeTab === "agent" ? " active" : ""}`}
            onClick={() => onChangeTab("agent")}
          >
            <span className={`agent-dot${journals.length === 0 ? " warn" : ""}`} />
            <span>事务与 Agent 变更日志 ({journals.length})</span>
          </button>
          <button
            className={`drawer-tab${activeTab === "validation" ? " active" : ""}`}
            onClick={() => onChangeTab("validation")}
          >
            <Icon name="warn" size={13} />
            <span>模型校验 ({unresolvedCount} 待处理)</span>
          </button>
        </div>
        <button className="icon-btn" onClick={onClose} title="收起底部抽屉">
          <Icon name="chevronDown" size={14} />
        </button>
      </div>

      <div className="drawer-body">
        {activeTab === "agent" ? (
          <>
            <div className="tx-banner">
              <div style={{ minWidth: 0 }}>
                <div style={{ fontWeight: 600, fontSize: 12 }}>
                  {journals[0]
                    ? `最近事务：${journals[0].summary}`
                    : "当前会话尚无已提交的事务日志"}
                </div>
                <div
                  style={{
                    fontSize: 11,
                    color: "var(--text-secondary)",
                    marginTop: 2,
                  }}
                >
                  所有人类编辑、AI MCP 批量写入与三阶脚手架均留存前置快照，支持整批原子回滚。
                </div>
              </div>
              <button
                className="tx-action-btn primary"
                disabled={busy || journals.length === 0}
                onClick={() => onRollbackJournal(journals[0]?.id)}
              >
                回滚最近一批
              </button>
            </div>

            {journals.length === 0 ? (
              <div
                style={{
                  color: "var(--text-muted)",
                  fontSize: 11.5,
                  padding: "8px 2px",
                }}
              >
                暂无变更记录。尝试编辑模型属性、拖拽节点或执行三阶脚手架。
              </div>
            ) : (
              <div className="log-list">
                {journals.map((entry) => (
                  <div
                    key={entry.id}
                    className="log-item"
                    onClick={() =>
                      onJumpToTarget(
                        entry.affected_diagram_ids[0] ?? null,
                        entry.affected_element_ids[0] ?? null
                      )
                    }
                    title="点击定位本批事务影响的图表/元素"
                  >
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <div
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: 6,
                          marginBottom: 2,
                        }}
                      >
                        <span
                          className={`rule-code ${entry.actor === "agent" ? "ok" : "warn"}`}
                        >
                          {entry.actor === "agent" ? "AGENT" : "HUMAN"}
                        </span>
                        <span
                          style={{
                            fontWeight: 600,
                            fontSize: 11.5,
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {entry.summary}
                        </span>
                      </div>
                      <div
                        style={{
                          fontSize: 10.5,
                          color: "var(--text-muted)",
                          fontFamily: "var(--font-mono)",
                        }}
                      >
                        {entry.ops_count} ops · {entry.timestamp}
                      </div>
                    </div>
                    <button
                      className="qe-btn"
                      disabled={busy}
                      onClick={(ev) => {
                        ev.stopPropagation();
                        onRollbackJournal(entry.id);
                      }}
                    >
                      回滚至此
                    </button>
                  </div>
                ))}
              </div>
            )}
          </>
        ) : issues.length === 0 ? (
          <div
            style={{
              padding: "16px 6px",
              color: "var(--status-ok)",
              fontWeight: 600,
            }}
          >
            ✓ 全量 10 类正反向需求追溯与模型工程规则校验全部通过！
          </div>
        ) : (
          issues.map((issue, idx) => (
            <div
              key={`${issue.code}-${idx}`}
              className="val-item"
              onClick={() =>
                onJumpToTarget(issue.diagram_id, issue.element_id, issue.code)
              }
            >
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 8,
                  minWidth: 0,
                  flex: 1,
                }}
              >
                <span
                  className={`rule-code ${
                    issue.resolved
                      ? "ok"
                      : issue.severity === "error"
                        ? "error"
                        : "warn"
                  }`}
                >
                  {issue.code}
                </span>
                <span
                  style={{
                    fontSize: 11.5,
                    color: "var(--text-primary)",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {issue.message}
                </span>
              </div>
              <span className="ref-badge">定位 ➔</span>
            </div>
          ))
        )}
      </div>
    </section>
  );
}
