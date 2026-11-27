/**
 * `Ctrl+K` / `Ctrl+P` 全局模糊命令与快速跳转面板。
 * 支持键盘上下方向键、Enter 执行与 Esc 关闭。
 */

import { useEffect, useMemo, useRef, useState } from "react";
import {
  searchCommandPaletteItems,
  type PaletteActionDef,
  type PaletteItem,
} from "../store/workbenchHelpers";
import type { SessionSnapshot } from "../types/model";
import { Icon } from "./Icon";

export interface CommandPaletteProps {
  open: boolean;
  snapshot: SessionSnapshot | null;
  actions: PaletteActionDef[];
  onClose: () => void;
  onSelect: (item: PaletteItem) => void;
}

export function CommandPalette({
  open,
  snapshot,
  actions,
  onClose,
  onSelect,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const items = useMemo(
    () => searchCommandPaletteItems(query, snapshot, actions),
    [query, snapshot, actions]
  );

  useEffect(() => {
    if (open) {
      setQuery("");
      setSelectedIdx(0);
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  useEffect(() => {
    if (selectedIdx >= items.length) {
      setSelectedIdx(0);
    }
  }, [items.length, selectedIdx]);

  if (!open) return null;

  const handleKeyDown = (ev: React.KeyboardEvent<HTMLInputElement>) => {
    if (ev.key === "Escape") {
      ev.preventDefault();
      onClose();
      return;
    }
    if (ev.key === "ArrowDown") {
      ev.preventDefault();
      setSelectedIdx((i) => (items.length > 0 ? (i + 1) % items.length : 0));
      return;
    }
    if (ev.key === "ArrowUp") {
      ev.preventDefault();
      setSelectedIdx((i) =>
        items.length > 0 ? (i - 1 + items.length) % items.length : 0
      );
      return;
    }
    if (ev.key === "Enter" && items[selectedIdx]) {
      ev.preventDefault();
      onSelect(items[selectedIdx]);
      onClose();
    }
  };

  return (
    <div className="palette-backdrop" onClick={onClose}>
      <div className="palette-dialog" onClick={(ev) => ev.stopPropagation()}>
        <div className="palette-input-wrap">
          <Icon name="search" size={15} />
          <input
            ref={inputRef}
            className="palette-input"
            value={query}
            onChange={(ev) => {
              setQuery(ev.target.value);
              setSelectedIdx(0);
            }}
            onKeyDown={handleKeyDown}
            placeholder="输入需求编号、元素名、图表名、包名或指令..."
          />
          <span className="kbd-hint">Esc</span>
        </div>
        <div className="palette-list">
          {items.length === 0 ? (
            <div
              style={{
                padding: "20px 12px",
                textAlign: "center",
                color: "var(--text-muted)",
              }}
            >
              未找到匹配「{query}」的工程对象或指令
            </div>
          ) : (
            items.map((item, idx) => (
              <div
                key={item.id}
                className={`palette-item${idx === selectedIdx ? " selected" : ""}`}
                onMouseEnter={() => setSelectedIdx(idx)}
                onClick={() => {
                  onSelect(item);
                  onClose();
                }}
              >
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div
                    style={{
                      fontWeight: 600,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {item.title}
                  </div>
                  <div
                    style={{
                      fontSize: 10.5,
                      color: "var(--text-secondary)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {item.subtitle}
                  </div>
                </div>
                <div style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                  {item.shortcut && (
                    <span className="kbd-hint">{item.shortcut}</span>
                  )}
                  <span className="palette-cat">{item.categoryLabel}</span>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
