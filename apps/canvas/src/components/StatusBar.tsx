/**
 * 26px 底部状态栏组件：展示当前项目、图表层级/图种、选中对象与静态规则校验计数。
 */

import {
  getDiagramKindMeta,
  BUILTIN_REQ_VIEW_ID,
  resolveDisplayName,
} from "../store/workbenchHelpers";
import type {
  DiagramDocument,
  NamingMode,
  ProjectDocument,
  ValidationIssue,
  WorkbenchSelection,
} from "../types/model";
import { Icon } from "./Icon";

export interface StatusBarProps {
  project: ProjectDocument | null;
  activeTabId: string | null;
  activeDiagram: DiagramDocument | null;
  selection: WorkbenchSelection;
  issues: ValidationIssue[];
  zoomPercent: number;
  namingMode?: NamingMode;
  onOpenValidationDrawer: () => void;
}

export function StatusBar({
  project,
  activeTabId,
  activeDiagram,
  selection,
  issues,
  zoomPercent,
  namingMode = "logical",
  onOpenValidationDrawer,
}: StatusBarProps) {
  const unresolvedCount = issues.filter((i) => !i.resolved).length;

  let viewLabel = "就绪";
  if (activeTabId === BUILTIN_REQ_VIEW_ID) {
    viewLabel = "项目需求 · 拆解与设计覆盖核对";
  } else if (activeDiagram) {
    viewLabel = `${activeDiagram.level} · ${getDiagramKindMeta(activeDiagram.kind).label}`;
  }

  let selectionLabel = "未选中对象";
  if (project) {
    if (selection.type === "node") {
      const el = selection.elementId
        ? project.elements[selection.elementId]
        : null;
      selectionLabel = el
        ? `图元: ${resolveDisplayName(el.name, el.logical_name, namingMode)} (${el.kind})`
        : `节点: ${selection.nodeId}`;
    } else if (selection.type === "edge") {
      selectionLabel = `连线: ${selection.edgeId}`;
    } else if (selection.type === "element") {
      const el = project.elements[selection.elementId];
      selectionLabel = el
        ? `元素: ${resolveDisplayName(el.name, el.logical_name, namingMode)}`
        : selection.elementId;
    } else if (selection.type === "package") {
      const pkg = project.packages.find((p) => p.id === selection.packageId);
      selectionLabel = pkg
        ? `包: ${resolveDisplayName(pkg.name, pkg.logical_name, namingMode)}`
        : selection.packageId;
    } else if (selection.type === "requirement") {
      const req = project.requirements[selection.requirementId];
      selectionLabel = req ? `需求: ${req.code} ${req.title}` : selection.requirementId;
    } else if (selection.type === "source") {
      selectionLabel = `原文条款: ${selection.clauseId}`;
    }
  }

  return (
    <footer className="statusbar">
      <div className="status-group">
        <span style={{ fontWeight: 500 }}>
          {project
            ? resolveDisplayName(project.name, project.logical_name, namingMode)
            : "未打开项目"}
        </span>
        <span>·</span>
        <span>{viewLabel}</span>
        <span>·</span>
        <span
          style={{
            maxWidth: 320,
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
        >
          {selectionLabel}
        </span>
      </div>
      <div className="status-group">
        <button
          className={`status-btn${unresolvedCount === 0 ? " ok" : ""}`}
          onClick={onOpenValidationDrawer}
          title="点击展开底部模型校验抽屉"
        >
          <Icon name="warn" size={12} />
          <span>
            {unresolvedCount === 0
              ? "模型校验全部通过"
              : `${unresolvedCount} 条校验建议`}
          </span>
        </button>
        <span>·</span>
        <span style={{ fontFamily: "var(--font-mono)" }}>
          {activeTabId === BUILTIN_REQ_VIEW_ID ? "100%" : `${zoomPercent}%`}
        </span>
      </div>
    </footer>
  );
}
