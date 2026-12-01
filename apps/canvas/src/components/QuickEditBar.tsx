/**
 * StarUML 风格画布节点双击浮动 QuickEdit 编辑条。
 *
 * 严格遵循零前端重复解析铁律：
 * 新增成员时先调用后端 `parseMemberDsl` 解析为 `ParsedMember`，再通过 `applySessionBatch` 原子提交！
 */

import { useEffect, useRef, useState } from "react";
import { parseMemberDsl } from "../api/tauriClient";
import {
  buildQuickEditAddMemberOp,
  buildQuickEditRenameOps,
  resolveDisplayName,
} from "../store/workbenchHelpers";
import type {
  BatchOp,
  NamingMode,
  NodePresentation,
  SemanticElement,
} from "../types/model";

export interface QuickEditBarProps {
  open: boolean;
  diagramId: string;
  node: NodePresentation | null;
  element: SemanticElement | null;
  namingMode?: NamingMode;
  position: { left: number; top: number };
  busy: boolean;
  onClose: () => void;
  onCommitBatch: (summary: string, ops: BatchOp[]) => Promise<void>;
  onError: (msg: string) => void;
}

export function QuickEditBar({
  open,
  diagramId,
  node,
  element,
  namingMode = "logical",
  position,
  busy,
  onClose,
  onCommitBatch,
  onError,
}: QuickEditBarProps) {
  const [nameInput, setNameInput] = useState("");
  const [memberInput, setMemberInput] = useState("");
  const nameRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open && node) {
      setNameInput(
        element
          ? resolveDisplayName(element.name, element.logical_name, namingMode)
          : (node.custom_title ?? "")
      );
      setMemberInput("");
      setTimeout(() => {
        nameRef.current?.focus();
        nameRef.current?.select();
      }, 0);
    }
  }, [open, node, element, namingMode]);

  if (!open || !node) return null;

  const supportsMembers =
    element !== null &&
    (element.kind === "class" ||
      element.kind === "interface" ||
      element.kind === "abstract_class" ||
      element.kind === "service" ||
      element.kind === "value_object" ||
      element.kind === "table");

  const handleRename = async () => {
    const ops = buildQuickEditRenameOps(
      element,
      node,
      diagramId,
      nameInput,
      namingMode
    );
    if (ops.length > 0) {
      await onCommitBatch(`重命名为 ${nameInput.trim()}`, ops);
    }
    onClose();
  };

  const handleAddMember = async (fallbackDsl: string) => {
    if (!element) return;
    const raw = memberInput.trim() || fallbackDsl;
    try {
      const parsed = await parseMemberDsl(raw);
      const op = buildQuickEditAddMemberOp(element, parsed);
      await onCommitBatch(`为 ${element.name} 添加成员`, [op]);
      setMemberInput("");
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div
      className="quick-edit-bar"
      style={{ left: position.left, top: position.top }}
      onClick={(ev) => ev.stopPropagation()}
    >
      <div className="quick-edit-row">
        <input
          ref={nameRef}
          className="quick-edit-input"
          value={nameInput}
          onChange={(e) => setNameInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              void handleRename();
            } else if (e.key === "Escape") {
              onClose();
            }
          }}
          placeholder="元素名称..."
        />
        <button
          className="qe-btn primary"
          disabled={busy}
          onClick={() => void handleRename()}
        >
          确定
        </button>
      </div>

      {supportsMembers && (
        <div className="quick-edit-row">
          <input
            className="quick-edit-input"
            value={memberInput}
            onChange={(e) => setMemberInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                void handleAddMember("+ remark: String");
              } else if (e.key === "Escape") {
                onClose();
              }
            }}
            placeholder={
              element?.kind === "table"
                ? "列定义: remark: VARCHAR(128)"
                : "+ remark: String 或 + verify(): boolean"
            }
          />
          <button
            className="qe-btn"
            disabled={busy}
            onClick={() => void handleAddMember("+ remark: String")}
          >
            +属性
          </button>
          {element?.kind !== "table" && (
            <button
              className="qe-btn"
              disabled={busy}
              onClick={() => void handleAddMember("+ execute(): void")}
            >
              +方法
            </button>
          )}
          <button className="qe-btn" onClick={onClose}>
            关闭
          </button>
        </div>
      )}
    </div>
  );
}
