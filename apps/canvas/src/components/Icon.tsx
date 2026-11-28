/**
 * 内联 Lucide 风格 1.5px SVG 工程图标组件（零外部图标库依赖）。
 */

import type { SemanticKind } from "../types/model";

export type IconName =
  | "brand"
  | "search"
  | "panelLeft"
  | "panelRight"
  | "panelBottom"
  | "focus"
  | "sun"
  | "moon"
  | "close"
  | "plus"
  | "chevronRight"
  | "chevronDown"
  | "folder"
  | "diagram"
  | "subdiag"
  | "warn"
  | "layout"
  | "class"
  | "interface"
  | "service"
  | "enum"
  | "actor"
  | "usecase"
  | "boundary"
  | "lifeline"
  | "fragment"
  | "table"
  | "process"
  | "entity"
  | "store"
  | "state"
  | "init"
  | "final"
  | "edge"
  | "dashedEdge"
  | "genEdge"
  | "compEdge"
  | "aggEdge"
  | "nestEdge"
  | "flowFinal"
  | "note"
  | "trash"
  | "package"
  | "component"
  | "node"
  | "artifact"
  | "port"
  | "decision"
  | "fork"
  | "swimlane"
  | "requirement"
  | "testcase"
  | "topic"
  | "text"
  | "navEdge"
  | "selfLoop"
  | "erEntity"
  | "erWeakEntity"
  | "erAttribute"
  | "erPkAttribute"
  | "erRelationship"
  | "flowchart"
  | "dfdAnchor";

const ICON_PATHS: Record<IconName, string> = {
  brand:
    '<rect x="3" y="3" width="8" height="8" rx="1.5"></rect><rect x="13" y="13" width="8" height="8" rx="1.5"></rect><path d="M11 7h5a1 1 0 0 1 1 1v5"></path>',
  search:
    '<circle cx="11" cy="11" r="7"></circle><path d="m20 20-3.5-3.5"></path>',
  panelLeft:
    '<rect x="3" y="4" width="18" height="16" rx="2"></rect><path d="M9 4v16"></path>',
  panelRight:
    '<rect x="3" y="4" width="18" height="16" rx="2"></rect><path d="M15 4v16"></path>',
  panelBottom:
    '<rect x="3" y="4" width="18" height="16" rx="2"></rect><path d="M3 15h18"></path>',
  focus:
    '<path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"></path>',
  sun: '<circle cx="12" cy="12" r="4"></circle><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"></path>',
  moon: '<path d="M21 12.8A9 9 0 1 1 11.2 3 7 7 0 0 0 21 12.8z"></path>',
  close: '<path d="M18 6 6 18M6 6l12 12"></path>',
  plus: '<path d="M12 5v14M5 12h14"></path>',
  chevronRight: '<path d="m9 18 6-6-6-6"></path>',
  chevronDown: '<path d="m6 9 6 6 6-6"></path>',
  folder:
    '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"></path>',
  diagram:
    '<rect x="3" y="4" width="7" height="6" rx="1"></rect><rect x="14" y="14" width="7" height="6" rx="1"></rect><path d="M10 7h7v7"></path>',
  subdiag:
    '<rect x="3" y="3" width="18" height="18" rx="2"></rect><path d="M8 12h8M12 8v8"></path>',
  warn: '<path d="M12 9v4M12 17h.01"></path><path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"></path>',
  layout:
    '<rect x="3" y="3" width="7" height="7" rx="1"></rect><rect x="14" y="3" width="7" height="7" rx="1"></rect><rect x="8.5" y="14" width="7" height="7" rx="1"></rect><path d="M6.5 10v2.5h11V10M12 12.5V14"></path>',
  class:
    '<rect x="3" y="4" width="18" height="16" rx="1.5"></rect><path d="M3 10h18M3 15h18"></path>',
  interface:
    '<circle cx="12" cy="12" r="7"></circle><path d="M12 9v6M9 12h6"></path>',
  service:
    '<rect x="4" y="4" width="16" height="16" rx="3"></rect><path d="M8 12h8M12 8v8"></path>',
  enum: '<rect x="4" y="4" width="16" height="16" rx="1.5"></rect><path d="M8 9h8M8 13h8M8 17h5"></path>',
  actor:
    '<circle cx="12" cy="6" r="2.5"></circle><path d="M12 8.5v6M7 11.5h10M12 14.5l-3.5 6M12 14.5l3.5 6"></path>',
  usecase: '<ellipse cx="12" cy="12" rx="9" ry="5.5"></ellipse>',
  boundary:
    '<rect x="3" y="4" width="18" height="16" rx="1.5" stroke-dasharray="3 2"></rect>',
  lifeline:
    '<rect x="6" y="3" width="12" height="6" rx="1"></rect><path d="M12 9v12" stroke-dasharray="3 2"></path>',
  fragment:
    '<rect x="3" y="4" width="18" height="16" rx="1"></rect><path d="M3 9h7l2-2V4"></path>',
  table:
    '<rect x="3" y="4" width="18" height="16" rx="1.5"></rect><path d="M3 9h18M9 9v11"></path>',
  process:
    '<rect x="3" y="5" width="18" height="14" rx="4"></rect><path d="M3 10h18"></path>',
  entity:
    '<rect x="3" y="5" width="18" height="14" rx="1"></rect><path d="M6 12h12"></path>',
  store: '<path d="M4 6h16M4 18h16M4 6v12M9 6v12"></path>',
  state:
    '<rect x="3" y="6" width="18" height="12" rx="5"></rect><path d="M3 11h18"></path>',
  init: '<circle cx="12" cy="12" r="6" fill="currentColor"></circle>',
  final:
    '<circle cx="12" cy="12" r="8"></circle><circle cx="12" cy="12" r="4" fill="currentColor"></circle>',
  edge: '<path d="M5 19L19 5M13 5h6v6"></path>',
  dashedEdge:
    '<path d="M5 19L19 5" stroke-dasharray="3 3"></path><path d="M13 5h6v6"></path>',
  genEdge: '<path d="M4 19L15 8"></path><path d="M12 5l7 0 0 7z"></path>',
  compEdge:
    '<path d="M4 12h16M15 8l5 4-5 4"></path><path d="M4 12l3-2.5 3 2.5-3 2.5z" fill="currentColor"></path>',
  aggEdge:
    '<polygon points="3,12 7,9 11,12 7,15" fill="none"></polygon><path d="M11 12h10"></path>',
  nestEdge:
    '<circle cx="7" cy="12" r="4"></circle><path d="M7 9v6M4 12h6M11 12h10"></path>',
  flowFinal:
    '<circle cx="12" cy="12" r="7"></circle><path d="M8.5 8.5l7 7M15.5 8.5l-7 7"></path>',
  note: '<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"></path><path d="M14 3v6h6"></path>',
  trash:
    '<path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14"></path>',
  package:
    '<path d="M3 7a1.5 1.5 0 0 1 1.5-1.5H10l1.5 2H19.5A1.5 1.5 0 0 1 21 9v10a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 19z"></path><path d="M3 8.5h18"></path>',
  component:
    '<rect x="6" y="4" width="15" height="16" rx="1.5"></rect><rect x="3" y="7" width="6" height="3.5" rx="0.5"></rect><rect x="3" y="13.5" width="6" height="3.5" rx="0.5"></rect>',
  node: '<path d="M4 8l4-4h12v12l-4 4H4z"></path><path d="M4 8h12v12M16 8l4-4"></path>',
  artifact:
    '<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"></path><path d="M14 3v6h6M8 13h8M8 17h5"></path>',
  port: '<rect x="5" y="5" width="14" height="14" rx="1.5"></rect><rect x="2" y="9.5" width="5" height="5" rx="0.5" fill="currentColor"></rect>',
  decision: '<path d="M12 3l9 9-9 9-9-9z"></path>',
  fork: '<path d="M4 12h16" stroke-width="3" stroke-linecap="round"></path><path d="M12 4v8M8 12v8M16 12v8"></path>',
  swimlane:
    '<rect x="3" y="4" width="18" height="16" rx="1.5"></rect><path d="M12 4v16M3 8.5h18"></path>',
  requirement:
    '<rect x="3" y="4" width="18" height="16" rx="1.5"></rect><path d="M3 10h18M7 14h10M7 17h6"></path>',
  testcase:
    '<rect x="3" y="4" width="18" height="16" rx="1.5"></rect><path d="m8 12 2.5 2.5L16 9"></path>',
  topic:
    '<rect x="3" y="7" width="12" height="10" rx="5"></rect><path d="M15 12h6M18 8l3 4-3 4"></path>',
  text: '<path d="M5 6h14M12 6v13M9 19h6"></path>',
  navEdge: '<path d="M4 12h15M14 7l5 5-5 5"></path>',
  selfLoop:
    '<path d="M8 17H6a3 3 0 0 1-3-3V8a3 3 0 0 1 3-3h9a3 3 0 0 1 3 3v4"></path><path d="m15 9 3 3 3-3"></path>',
  erEntity:
    '<rect x="3" y="6" width="18" height="12" rx="1"></rect>',
  erWeakEntity:
    '<rect x="2.5" y="5.5" width="19" height="13" rx="1"></rect><rect x="5.5" y="8.5" width="13" height="7" rx="0.5"></rect>',
  erAttribute:
    '<ellipse cx="12" cy="12" rx="9" ry="5.5"></ellipse>',
  erPkAttribute:
    '<ellipse cx="12" cy="12" rx="9" ry="5.5"></ellipse><path d="M8 13.5h8"></path>',
  erRelationship:
    '<path d="M12 4l9 8-9 8-9-8z"></path>',
  flowchart:
    '<rect x="3" y="3" width="8" height="6" rx="1"></rect><path d="M12 12l5 4.5-5 4.5-5-4.5z"></path><path d="M7 9v2h5v1"></path><path d="M17 16.5h4"></path>',
  dfdAnchor:
    '<circle cx="12" cy="12" r="7"></circle><circle cx="12" cy="12" r="2.5" fill="currentColor"></circle><path d="M12 2v3M12 19v3M2 12h3M19 12h3"></path>',
};

/**
 * 完整覆盖全部 40 种 SemanticKind 的图标映射函数。
 */
export function iconNameForSemanticKind(kind: SemanticKind): IconName {
  switch (kind) {
    case "class":
    case "abstract_class":
    case "value_object":
      return "class";
    case "interface":
      return "interface";
    case "enum":
    case "er_domain":
      return "enum";
    case "service":
      return "service";
    case "component":
      return "component";
    case "node":
      return "node";
    case "artifact":
      return "artifact";
    case "port":
      return "port";
    case "actor":
      return "actor";
    case "use_case":
      return "usecase";
    case "system_boundary":
      return "boundary";
    case "lifeline":
      return "lifeline";
    case "combined_fragment":
      return "fragment";
    case "action":
    case "process":
      return "process";
    case "decision":
    case "choice_state":
      return "decision";
    case "fork_join":
      return "fork";
    case "swimlane":
      return "swimlane";
    case "initial_node":
    case "initial_state":
      return "init";
    case "final_node":
    case "final_state":
      return "final";
    case "object_node":
    case "external_entity":
      return "entity";
    case "state":
      return "state";
    case "data_store":
      return "store";
    case "dfd_anchor":
      return "dfdAnchor";
    case "er_entity":
      return "erEntity";
    case "er_attribute":
      return "erAttribute";
    case "er_relationship":
      return "erRelationship";
    case "table":
      return "table";
    case "requirement":
      return "requirement";
    case "test_case":
      return "testcase";
    case "mind_topic":
      return "topic";
    case "note":
      return "note";
    case "text":
      return "text";
  }
}

/**
 * 语义元素图标别名（等价于 iconNameForSemanticKind）。
 */
export function iconForElementKind(kind: SemanticKind): IconName {
  return iconNameForSemanticKind(kind);
}

export interface IconProps {
  name: IconName;
  size?: number;
  className?: string;
}

export function Icon({ name, size = 14, className = "" }: IconProps) {
  return (
    <svg
      className={`svg-icon ${className}`.trim()}
      style={{ width: size, height: size }}
      viewBox="0 0 24 24"
      dangerouslySetInnerHTML={{ __html: ICON_PATHS[name] ?? ICON_PATHS.class }}
    />
  );
}
