/**
 * 38px 极简顶栏组件：独立多项目会话切换胶囊（无 shared-kernel）、
 * `Ctrl+K` 命令触发框、左右/底部面板开关、专注模式、Agent 变更胶囊与浅深主题切换。
 */

import { useEffect, useRef, useState } from "react";
import { formatInlineBilingualName } from "../store/workbenchHelpers";
import type { JournalEntry, NamingMode, SessionSummary } from "../types/model";
import { Icon } from "./Icon";

export interface TopBarProps {
  sessions: SessionSummary[];
  activeSessionId: string;
  activeProjectTitle?: string;
  activeDirty: boolean;
  latestJournal: JournalEntry | null;
  journalCount: number;
  leftVisible: boolean;
  rightVisible: boolean;
  bottomVisible: boolean;
  focusMode: boolean;
  theme: "light" | "dark";
  namingMode: NamingMode;
  hasReversedLayer: boolean;
  designRealizationRate: number;
  onChangeNamingMode: (mode: NamingMode) => void;
  onOpenGapDiagram: () => void;
  onOpenCodeSettings: () => void;
  onSwitchSession: (sessionId: string) => void;
  onOpenProject: () => void;
  onCreateProject: () => void;
  onSaveAs: () => void;
  onCloseSession: (sessionId: string) => void;
  onOpenCommandPalette: () => void;
  onToggleLeft: () => void;
  onToggleRight: () => void;
  onToggleBottom: () => void;
  onToggleFocus: () => void;
  onOpenAgentDrawer: () => void;
  onToggleTheme: () => void;
}

export function TopBar({
  sessions,
  activeSessionId,
  activeProjectTitle,
  activeDirty,
  latestJournal,
  journalCount,
  leftVisible,
  rightVisible,
  bottomVisible,
  focusMode,
  theme,
  namingMode,
  hasReversedLayer,
  designRealizationRate,
  onChangeNamingMode,
  onOpenGapDiagram,
  onOpenCodeSettings,
  onSwitchSession,
  onOpenProject,
  onCreateProject,
  onSaveAs,
  onCloseSession,
  onOpenCommandPalette,
  onToggleLeft,
  onToggleRight,
  onToggleBottom,
  onToggleFocus,
  onOpenAgentDrawer,
  onToggleTheme,
}: TopBarProps) {
  const [wsOpen, setWsOpen] = useState(false);
  const popRef = useRef<HTMLDivElement | null>(null);
  const capsuleRef = useRef<HTMLButtonElement | null>(null);

  const activeSession =
    sessions.find((s) => s.session_id === activeSessionId) ?? sessions[0];

  useEffect(() => {
    if (!wsOpen) return;
    const handleOutside = (ev: MouseEvent) => {
      const target = ev.target as Node;
      if (
        popRef.current?.contains(target) ||
        capsuleRef.current?.contains(target)
      ) {
        return;
      }
      setWsOpen(false);
    };
    const handleKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        setWsOpen(false);
      }
    };
    window.addEventListener("mousedown", handleOutside);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("mousedown", handleOutside);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [wsOpen]);

  const capsuleRect = capsuleRef.current?.getBoundingClientRect();
  const agentCountText =
    journalCount > 0
      ? `${latestJournal?.actor === "agent" ? "Agent" : "事务"} · ${journalCount} 批变更`
      : "Agent · 已就绪";

  return (
    <header className="topbar">
      <div className="topbar-left">
        <div className="brand-mark" title="AstahRust — 软件工程建模工作台">
          <Icon name="brand" size={17} />
        </div>

        <button
          ref={capsuleRef}
          className={`project-capsule${wsOpen ? " active" : ""}`}
          onClick={() => setWsOpen((v) => !v)}
          title="切换或打开项目"
        >
          <span className={`project-dot${activeDirty ? " dirty" : ""}`} />
          <span style={{ fontSize: 10.5, color: "var(--text-muted)", fontWeight: 500 }}>
            项目:
          </span>
          <span>{activeProjectTitle || (activeSession ? activeSession.title : "未命名项目")}</span>
          {activeDirty && (
            <span style={{ color: "var(--status-warn)", fontSize: 10 }}>*</span>
          )}
          {activeSession && !activeSession.is_demo && (
            <span className="ws-mini-tag real">实战</span>
          )}
          <span style={{ fontSize: 11, color: "var(--text-secondary)" }}>▾</span>
          <span className="ws-mini-tag">切换 ({sessions.length})</span>
        </button>

        {activeSession?.file_path && (
          <span
            style={{
              fontSize: 10.5,
              color: "var(--text-muted)",
              maxWidth: 220,
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
            title={activeSession.file_path}
          >
            {activeSession.file_path}
          </span>
        )}
      </div>

      <div className="topbar-center">
        <button
          className="cmd-trigger"
          onClick={onOpenCommandPalette}
          title="打开全局命令与搜索面板 (Ctrl+K)"
        >
          <span className="cmd-trigger-left">
            <Icon name="search" size={13} />
            <span>搜索需求、元素、图表、包或命令...</span>
          </span>
          <span className="kbd-hint">Ctrl+K</span>
        </button>
      </div>

      <div className="topbar-right">
        {hasReversedLayer && (
          <button
            type="button"
            className="top-action-btn"
            onClick={onOpenGapDiagram}
            title="打开设计与代码全景差距图"
          >
            ⇄ 差距图 {designRealizationRate}%
          </button>
        )}
        <button
          type="button"
          className="top-action-btn"
          onClick={onOpenCodeSettings}
          title="代码逆向、导出与同步"
        >
          代码与模型
        </button>
        <div
          className="naming-seg"
          role="group"
          aria-label="全局中英双语命名视图切换"
          title="切换中文逻辑名 / 英文物理名（代码中标识符）/ 中英双语"
        >
          {(
            [
              ["logical", "逻辑名"],
              ["physical", "物理名"],
              ["both", "双语"],
            ] as const
          ).map(([mode, label]) => (
            <button
              key={mode}
              type="button"
              className={`naming-seg-btn${namingMode === mode ? " active" : ""}`}
              onClick={() => onChangeNamingMode(mode)}
            >
              {label}
            </button>
          ))}
        </div>
        <button
          className={`icon-btn${!focusMode && leftVisible ? " active" : ""}`}
          onClick={onToggleLeft}
          title="显示/隐藏左侧模型树与图元工具栏"
        >
          <Icon name="panelLeft" size={14} />
        </button>
        <button
          className={`icon-btn${!focusMode && rightVisible ? " active" : ""}`}
          onClick={onToggleRight}
          title="显示/隐藏右侧上下文检查器"
        >
          <Icon name="panelRight" size={14} />
        </button>
        <button
          className={`icon-btn${!focusMode && bottomVisible ? " active" : ""}`}
          onClick={onToggleBottom}
          title="显示/隐藏底部变更日志与校验抽屉"
        >
          <Icon name="panelBottom" size={14} />
        </button>
        <button
          className={`focus-btn${focusMode ? " active" : ""}`}
          onClick={onToggleFocus}
          title="专注模式：一键收起全部侧边与底部面板"
        >
          <Icon name="focus" size={12} />
          <span>专注</span>
        </button>
        <button
          className="agent-pill"
          onClick={onOpenAgentDrawer}
          title="查看事务变更日志与回滚"
        >
          <span className={`agent-dot${journalCount > 0 ? "" : " warn"}`} />
          <span>{agentCountText}</span>
        </button>
        <button
          className="icon-btn"
          onClick={onToggleTheme}
          title={
            theme === "light"
              ? "切换至暗色主题 (StarUML 风格)"
              : "切换至浅色主题 (纸面工程感)"
          }
        >
          <Icon name={theme === "light" ? "moon" : "sun"} size={14} />
        </button>
      </div>

      {wsOpen && (
        <div
          ref={popRef}
          className="ws-popover"
          style={{
            left: capsuleRect ? capsuleRect.left : 42,
            top: capsuleRect ? capsuleRect.bottom + 4 : 42,
          }}
        >
          <div style={{ maxHeight: 320, overflowY: "auto" }}>
            {[
              {
                groupTitle: "本地项目",
                items: sessions.filter((s) => !s.is_demo),
              },
              {
                groupTitle: "内置示例",
                items: sessions.filter((s) => s.is_demo),
              },
            ]
              .filter((g) => g.items.length > 0)
              .map((group) => (
                <div key={group.groupTitle} style={{ marginBottom: 6 }}>
                  <div className="ws-group-label">{group.groupTitle}</div>
                  {group.items.map((s) => {
                    const isCur = s.session_id === activeSessionId;
                    return (
                      <div
                        key={s.session_id}
                        className={`ws-proj-card${isCur ? " active" : ""}`}
                        onClick={() => {
                          onSwitchSession(s.session_id);
                          setWsOpen(false);
                        }}
                      >
                        <div style={{ minWidth: 0, flex: 1 }}>
                          <div
                            style={{
                              fontWeight: 600,
                              display: "flex",
                              alignItems: "center",
                              gap: 5,
                            }}
                          >
                            <span
                              className={`project-dot${s.dirty ? " dirty" : ""}`}
                            />
                            <span
                              style={{
                                overflow: "hidden",
                                textOverflow: "ellipsis",
                                whiteSpace: "nowrap",
                              }}
                            >
                              {formatInlineBilingualName(
                                s.title,
                                s.logical_name,
                                namingMode
                              )}
                            </span>
                            <span
                              className={`ws-mini-tag${s.is_demo ? "" : " real"}`}
                            >
                              {s.is_demo ? "演示" : "实战"}
                            </span>
                            {isCur && <span className="ref-badge sub">当前</span>}
                          </div>
                          <div
                            style={{
                              fontSize: 10.5,
                              color: "var(--text-secondary)",
                              marginTop: 2,
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              whiteSpace: "nowrap",
                            }}
                          >
                            {s.file_path ?? "内存项目"}
                          </div>
                        </div>
                        <div
                          style={{
                            display: "inline-flex",
                            alignItems: "center",
                            gap: 4,
                          }}
                        >
                          <span className="ref-badge">
                            {s.diagram_count} 图 / {s.element_count} 元
                          </span>
                          {sessions.length > 1 && (
                            <button
                              className="tab-close"
                              title="关闭此会话"
                              onClick={(ev) => {
                                ev.stopPropagation();
                                onCloseSession(s.session_id);
                              }}
                            >
                              <Icon name="close" size={11} />
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              ))}
          </div>
          <div className="menu-sep" />
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr", gap: 6 }}>
            <button
              className="tx-action-btn"
              onClick={() => {
                setWsOpen(false);
                onOpenProject();
              }}
            >
              打开 .json...
            </button>
            <button
              className="tx-action-btn"
              onClick={() => {
                setWsOpen(false);
                onCreateProject();
              }}
            >
              + 新建项目
            </button>
            <button
              className="tx-action-btn"
              onClick={() => {
                setWsOpen(false);
                onSaveAs();
              }}
            >
              另存为...
            </button>
          </div>
        </div>
      )}
    </header>
  );
}
