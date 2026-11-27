/**
 * 连线松手上下文选线器浮层组件：
 * 在画布拖拽连线松手时于光标位置弹出，展示当前节点对允许建立的合法关系类型，
 * 支持数字键 `1-9` 秒选、`ArrowUp`/`ArrowDown` 移动高亮、`Enter` 确认、`Escape` 取消。
 * 当两个图元间无合法连线时给出 Astah 规范提示并支持点击或按键优雅关闭。
 */

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { RelationOption } from "../store/astahMetamodel";
import { Icon } from "./Icon";

export interface RelationPickerPopupProps {
  x: number;
  y: number;
  sourceTitle: string;
  targetTitle: string;
  options: RelationOption[];
  onSelect: (option: RelationOption) => void;
  onCancel: () => void;
}

export function RelationPickerPopup({
  x,
  y,
  sourceTitle,
  targetTitle,
  options,
  onSelect,
  onCancel,
}: RelationPickerPopupProps): JSX.Element {
  const popupRef = useRef<HTMLDivElement | null>(null);
  const [activeIndex, setActiveIndex] = useState(0);
  const [pos, setPos] = useState<{ left: number; top: number }>(() => {
    const estWidth = 288;
    const estHeight = Math.min(400, 78 + Math.max(1, options.length) * 34);
    return {
      left: Math.max(8, Math.min(window.innerWidth - estWidth - 8, x + 8)),
      top: Math.max(8, Math.min(window.innerHeight - estHeight - 8, y + 8)),
    };
  });

  // 选项变化或打开位置变化时重置高亮到首项（优先定位到推荐项）
  useEffect(() => {
    const recIdx = options.findIndex((opt) => opt.recommended);
    setActiveIndex(recIdx >= 0 ? recIdx : 0);
  }, [options, x, y]);

  // 根据真实渲染尺寸做一次精确视口贴边防溢出
  useLayoutEffect(() => {
    const el = popupRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const clampedLeft = Math.max(
      8,
      Math.min(window.innerWidth - rect.width - 8, x + 8)
    );
    const clampedTop = Math.max(
      8,
      Math.min(window.innerHeight - rect.height - 8, y + 8)
    );
    setPos((prev) =>
      prev.left === clampedLeft && prev.top === clampedTop
        ? prev
        : { left: clampedLeft, top: clampedTop }
    );
  }, [x, y, options.length]);

  // 键盘导航与数字快捷键 1-9 秒选；空选项时按 Esc/Enter/Space 优雅关闭
  useEffect(() => {
    const handleKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        ev.preventDefault();
        ev.stopPropagation();
        onCancel();
        return;
      }
      if (options.length === 0) {
        if (ev.key === "Enter" || ev.key === " ") {
          ev.preventDefault();
          ev.stopPropagation();
          onCancel();
        }
        return;
      }

      if (ev.key === "ArrowDown") {
        ev.preventDefault();
        ev.stopPropagation();
        setActiveIndex((prev) => (prev + 1) % options.length);
        return;
      }
      if (ev.key === "ArrowUp") {
        ev.preventDefault();
        ev.stopPropagation();
        setActiveIndex((prev) => (prev - 1 + options.length) % options.length);
        return;
      }
      if (ev.key === "Enter") {
        const chosen = options[activeIndex];
        if (chosen) {
          ev.preventDefault();
          ev.stopPropagation();
          onSelect(chosen);
        }
        return;
      }

      if (/^[1-9]$/.test(ev.key)) {
        const byKey = options.find((opt) => opt.shortcutKey === ev.key);
        const byIndex = options[Number(ev.key) - 1];
        const chosen = byKey ?? byIndex;
        if (chosen) {
          ev.preventDefault();
          ev.stopPropagation();
          onSelect(chosen);
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [options, activeIndex, onSelect, onCancel]);

  return (
    <div
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 140,
        background: "transparent",
      }}
      onMouseDown={() => onCancel()}
      onClick={() => onCancel()}
      onContextMenu={(ev) => {
        ev.preventDefault();
        onCancel();
      }}
    >
      <div
        ref={popupRef}
        role="listbox"
        aria-label="选择连线类型"
        style={{
          position: "fixed",
          left: pos.left,
          top: pos.top,
          width: 288,
          maxWidth: "calc(100vw - 16px)",
          maxHeight: "min(420px, calc(100vh - 16px))",
          display: "flex",
          flexDirection: "column",
          background: "var(--popover-bg)",
          border: "1px solid var(--border-default)",
          borderRadius: 8,
          boxShadow: "var(--popover-shadow)",
          overflow: "hidden",
        }}
        onMouseDown={(ev) => ev.stopPropagation()}
        onClick={(ev) => {
          ev.stopPropagation();
          if (options.length === 0) {
            onCancel();
          }
        }}
      >
        {/* 头部：源节点 → 目标节点 与按键提示 */}
        <div
          style={{
            padding: "8px 10px 7px",
            borderBottom: "1px solid var(--border-subtle)",
            background: "var(--bg-panel-alt)",
          }}
        >
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 6,
            }}
          >
            <div
              style={{
                fontSize: 11.5,
                fontWeight: 600,
                color: "var(--text-primary)",
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
              title={`${sourceTitle} → ${targetTitle}`}
            >
              {sourceTitle} → {targetTitle}
            </div>
            <button
              type="button"
              className="tab-close"
              title="取消连线 (Esc)"
              onClick={onCancel}
            >
              <Icon name="close" size={12} />
            </button>
          </div>
          <div
            style={{
              marginTop: 2,
              fontSize: 10,
              color: "var(--text-muted)",
            }}
          >
            {options.length === 0
              ? "不可直接连线（点击此处或按 Esc 关闭）"
              : "选择连线类型（数字键 1-9 / 回车 / Esc）"}
          </div>
        </div>

        {/* 合法关系候选列表 */}
        <div
          style={{
            overflowY: "auto",
            padding: 5,
            display: "flex",
            flexDirection: "column",
            gap: 2,
          }}
        >
          {options.length === 0 ? (
            <button
              type="button"
              onClick={onCancel}
              style={{
                width: "100%",
                border: "none",
                background: "transparent",
                padding: "12px 10px",
                textAlign: "center",
                fontSize: 11,
                lineHeight: 1.5,
                color: "var(--text-muted)",
                cursor: "pointer",
              }}
            >
              当前两个图元之间在 Astah 规范下不可直接建立连线
            </button>
          ) : (
            options.map((opt, idx) => {
              const isSelected = idx === activeIndex;
              const shortcut =
                opt.shortcutKey ?? (idx < 9 ? String(idx + 1) : "");
              return (
                <button
                  key={opt.id}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  onMouseEnter={() => setActiveIndex(idx)}
                  onClick={() => onSelect(opt)}
                  style={{
                    width: "100%",
                    border: "1px solid transparent",
                    borderColor: isSelected
                      ? "rgba(37, 99, 235, 0.28)"
                      : "transparent",
                    borderRadius: 5,
                    padding: "6px 8px",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 8,
                    cursor: "pointer",
                    textAlign: "left",
                    background: isSelected ? "var(--bg-active)" : "transparent",
                    color: isSelected
                      ? "var(--accent-text)"
                      : "var(--text-primary)",
                  }}
                >
                  <span
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 7,
                      minWidth: 0,
                    }}
                  >
                    <span
                      className="kbd-hint"
                      style={{
                        minWidth: 17,
                        textAlign: "center",
                        opacity: shortcut ? 1 : 0.35,
                      }}
                    >
                      {shortcut || "·"}
                    </span>
                    <Icon name={opt.icon} size={14} />
                    <span
                      style={{
                        fontSize: 11.5,
                        fontWeight: opt.recommended ? 600 : 500,
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {opt.label}
                    </span>
                  </span>

                  <span
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 4,
                      flexShrink: 0,
                    }}
                  >
                    {(opt.stereotype || opt.defaultLabel) && (
                      <span
                        style={{
                          fontFamily: "var(--font-mono)",
                          fontSize: 9.5,
                          color: "var(--text-muted)",
                        }}
                      >
                        {opt.stereotype || opt.defaultLabel}
                      </span>
                    )}
                    {opt.recommended && (
                      <span
                        style={{
                          fontSize: 9.5,
                          fontWeight: 600,
                          padding: "0 5px",
                          borderRadius: 999,
                          background: "var(--accent-soft)",
                          color: "var(--accent-text)",
                        }}
                      >
                        推荐
                      </span>
                    )}
                  </span>
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
