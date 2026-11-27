/**
 * 两段式建模收口闸门 + `L0 ➔ L1 ➔ L2` 三阶渐进建模向导模态框。
 *
 * 所有闸门检查结论与待生成清单 100% 由后端 `preview_scaffold` 与 `apply_scaffold` 驱动。
 */

import { useEffect, useState } from "react";
import type { ScaffoldPreview, ScaffoldSelection } from "../types/model";
import { Icon } from "./Icon";

export interface ScaffoldWizardModalProps {
  open: boolean;
  busy: boolean;
  onClose: () => void;
  onFetchPreview: (selection: ScaffoldSelection) => Promise<ScaffoldPreview>;
  onApplyScaffold: (selection: ScaffoldSelection) => Promise<void>;
}

export function ScaffoldWizardModal({
  open,
  busy,
  onClose,
  onFetchPreview,
  onApplyScaffold,
}: ScaffoldWizardModalProps) {
  const [selection, setSelection] = useState<ScaffoldSelection>({
    l0: true,
    l1: true,
    l2: true,
    skip_unconfirmed: true,
  });
  const [preview, setPreview] = useState<ScaffoldPreview | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    let active = true;
    setError(null);
    onFetchPreview(selection)
      .then((res) => {
        if (active) setPreview(res);
      })
      .catch((err) => {
        if (active) setError(String(err));
      });
    return () => {
      active = false;
    };
  }, [open, selection, onFetchPreview]);

  if (!open) return null;

  const gate = preview?.gate;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="scaffold-modal-card"
        onClick={(ev) => ev.stopPropagation()}
      >
        <div className="modal-head">
          <span>建模收口闸门 &amp; L0 ➔ L1 ➔ L2 三阶渐进建模向导</span>
          <button className="icon-btn" onClick={onClose} title="关闭">
            <Icon name="close" size={14} />
          </button>
        </div>

        <div className="scaffold-modal-body">
          {error && (
            <div className="gate-item-card warn">
              <div style={{ color: "var(--status-danger)", fontWeight: 600 }}>
                预览失败：{error}
              </div>
            </div>
          )}

          {/* 第一部分：准备闸门检查 */}
          <div className="scaffold-section">
            <div className="scaffold-section-head">
              <span className="scaffold-section-title">
                ① 准备闸门 · 需求基线收口检查
              </span>
              <span className={`ref-badge ${gate?.ready ? "sub" : "zero"}`}>
                {gate?.ready ? "✓ 基线已就绪" : "存在待收口提示"}
              </span>
            </div>

            {gate ? (
              <div
                className={`gate-item-card ${gate.ready ? "ok" : "warn"}`}
              >
                <div className="gate-row">
                  <span style={{ fontWeight: 600, fontSize: 11.5 }}>
                    {gate.ready
                      ? "✓ 原文拆解、需求拍板与术语对齐检查均已通过"
                      : `待处理项：未拆解条款 ${gate.unmapped_clauses} · 待确认需求 ${gate.open_requirements} · 缺口 OOAD 成员 ${gate.missing_ooad_members}`}
                  </span>
                </div>
                {gate.blocking_reasons.map((reason, idx) => (
                  <div
                    key={idx}
                    style={{
                      fontSize: 11,
                      color: "var(--text-secondary)",
                    }}
                  >
                    • {reason}
                  </div>
                ))}
                <label
                  style={{
                    display: "inline-flex",
                    alignItems: "center",
                    gap: 6,
                    fontSize: 11,
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    checked={selection.skip_unconfirmed}
                    onChange={(e) =>
                      setSelection((s) => ({
                        ...s,
                        skip_unconfirmed: e.target.checked,
                      }))
                    }
                  />
                  <span>
                    暂跳过未拍板需求（Assumption/Question），仅对已确认需求生成架构图
                  </span>
                </label>
              </div>
            ) : (
              <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                正在计算准备闸门状态...
              </div>
            )}
          </div>

          {/* 第二部分：L0 -> L1 -> L2 三阶预览清单 */}
          <div className="scaffold-section">
            <div className="scaffold-section-head">
              <span className="scaffold-section-title">
                ② L0 ➔ L1 ➔ L2 三阶渐进建模预览清单
              </span>
              <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
                执行后自动排版并写入事务日志，支持整批原子回滚
              </span>
            </div>

            <div className="stage-toggle-bar">
              <label
                className={`stage-check-card${selection.l0 ? " checked" : ""}`}
              >
                <input
                  type="checkbox"
                  checked={selection.l0}
                  onChange={(e) =>
                    setSelection((s) => ({ ...s, l0: e.target.checked }))
                  }
                />
                <span>第1阶 L0 宏观边界</span>
              </label>
              <label
                className={`stage-check-card${selection.l1 ? " checked" : ""}`}
              >
                <input
                  type="checkbox"
                  checked={selection.l1}
                  onChange={(e) =>
                    setSelection((s) => ({ ...s, l1: e.target.checked }))
                  }
                />
                <span>第2阶 L1 类与下钻时序</span>
              </label>
              <label
                className={`stage-check-card${selection.l2 ? " checked" : ""}`}
              >
                <input
                  type="checkbox"
                  checked={selection.l2}
                  onChange={(e) =>
                    setSelection((s) => ({ ...s, l2: e.target.checked }))
                  }
                />
                <span>第3阶 L2 状态机与物理 ER</span>
              </label>
            </div>

            {preview?.stages.map((stage) => {
              const enabled =
                stage.stage === "L0"
                  ? selection.l0
                  : stage.stage === "L1"
                    ? selection.l1
                    : selection.l2;
              return (
                <div
                  key={stage.stage}
                  className={`stage-preview-group${enabled ? "" : " disabled"}`}
                >
                  <div className="stage-preview-head">
                    <span>{stage.title}</span>
                    <span className="ref-badge">
                      {enabled ? `${stage.items.length} 项` : "已跳过"}
                    </span>
                  </div>
                  {stage.items.length === 0 ? (
                    <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                      该阶段暂无新增缺口待生成。
                    </div>
                  ) : (
                    stage.items.map((item, idx) => (
                      <div key={idx} className="stage-preview-item">
                        <div style={{ minWidth: 0, flex: 1 }}>
                          <div style={{ fontWeight: 600 }}>{item.target}</div>
                          <div
                            style={{
                              fontSize: 10.5,
                              color: "var(--text-secondary)",
                            }}
                          >
                            {item.detail}
                          </div>
                        </div>
                        <span className="ref-badge">{item.action}</span>
                      </div>
                    ))
                  )}
                </div>
              );
            })}
          </div>
        </div>

        <div className="scaffold-modal-footer">
          <span style={{ fontSize: 11, color: "var(--text-secondary)" }}>
            预计执行 {preview?.items.length ?? 0} 项脚手架生成动作
          </span>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="tx-action-btn" onClick={onClose}>
              取消
            </button>
            <button
              className="tx-action-btn primary"
              disabled={
                busy || (!selection.l0 && !selection.l1 && !selection.l2)
              }
              onClick={async () => {
                await onApplyScaffold(selection);
                onClose();
              }}
            >
              {busy ? "正在生成..." : "立即生成分层模型 ➔"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
