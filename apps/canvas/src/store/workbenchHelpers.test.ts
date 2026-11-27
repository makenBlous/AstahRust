import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  BUILTIN_REQ_VIEW_ID,
  buildDiagramBreadcrumbs,
  buildProvisionOoadMemberOp,
  buildQuickEditAddMemberOp,
  buildQuickEditRenameOps,
  buildRemoveNodePresentationOp,
  buildDeleteElementOp,
  buildToggleRequirementBindingOp,
  getToolboxGroups,
  normalizeInspectorTab,
  resolveInspectorMode,
  searchCommandPaletteItems,
} from "./workbenchHelpers.ts";
import type {
  DiagramDocument,
  NodePresentation,
  SemanticElement,
  SessionSnapshot,
} from "../types/model.ts";

function makeDiagram(
  id: string,
  kind: DiagramDocument["kind"],
  name: string,
  level: DiagramDocument["level"],
  parentDiagramId: string | null = null,
  ownerElementId: string | null = null
): DiagramDocument {
  return {
    id,
    kind,
    name,
    level,
    owner_package_id: null,
    owner_element_id: ownerElementId,
    parent_diagram_id: parentDiagramId,
    er_display_mode: "both",
    pan_x: 0,
    pan_y: 0,
    zoom: 1,
    agent_added: false,
    nodes: [],
    edges: [],
  };
}

function makeOrderElement(): SemanticElement {
  return {
    id: "el-order",
    kind: "class",
    name: "Order",
    logical_name: null,
    package_id: "pkg-domain",
    code: null,
    stereotypes: ["«entity»"],
    description: "订单聚合根",
    attributes: [],
    operations: [],
    columns: [],
    enum_literals: [],
    state_behaviors: null,
    requirement_ids: ["req-01"],
    tags: {},
    agent_added: false,
  };
}

describe("workbenchHelpers", () => {
  it("resolveInspectorMode 根据激活标签与选中态正确区分需求模式与模型模式", () => {
    const reqMode = resolveInspectorMode(BUILTIN_REQ_VIEW_ID, { type: "none" });
    assert.equal(reqMode.mode, "requirement");
    assert.deepEqual(
      reqMode.tabs.map((t) => t.key),
      ["spec", "ooad", "trace"]
    );

    const modelModeOnReqTab = resolveInspectorMode(BUILTIN_REQ_VIEW_ID, {
      type: "element",
      elementId: "el-order",
    });
    assert.equal(modelModeOnReqTab.mode, "model");
    assert.deepEqual(
      modelModeOnReqTab.tabs.map((t) => t.key),
      ["properties", "view", "requirements"]
    );

    const reqSelectionOnCanvas = resolveInspectorMode("diag-cls", {
      type: "requirement",
      requirementId: "req-01",
    });
    assert.equal(reqSelectionOnCanvas.mode, "requirement");
    assert.equal(normalizeInspectorTab("requirement", "requirements"), "trace");
    assert.equal(normalizeInspectorTab("model", "trace"), "requirements");
  });

  it("buildDiagramBreadcrumbs 构建 L0 ➔ L1 ➔ L2 父子链并防止环引用死循环", () => {
    const diagrams: Record<string, DiagramDocument> = {
      d0: makeDiagram("d0", "use-case", "L0 用例", "L0", null),
      d1: makeDiagram("d1", "class", "L1 类图", "L1", "d0", "el-uc-1"),
      d2: makeDiagram("d2", "state-machine", "L2 状态机", "L2", "d1", "el-order"),
    };

    const crumbs = buildDiagramBreadcrumbs(diagrams, "d2");
    assert.equal(crumbs.length, 3);
    assert.deepEqual(
      crumbs.map((c) => c.diagramId),
      ["d0", "d1", "d2"]
    );

    // 构造循环父图引用验证防死循环
    diagrams.d0.parent_diagram_id = "d2";
    const cyclicCrumbs = buildDiagramBreadcrumbs(diagrams, "d2");
    assert.equal(cyclicCrumbs.length, 3);
  });

  it("getToolboxGroups 按图种返回常用与高级分组工具", () => {
    const clsTools = getToolboxGroups("class");
    assert.ok(clsTools.common.some((t) => t.id === "cls"));
    assert.ok(clsTools.advanced.some((t) => t.id === "enum"));

    const erTools = getToolboxGroups("entity-relationship");
    assert.ok(erTools.common.some((t) => t.nodeType === "table"));
    assert.ok(erTools.common.some((t) => t.edgeKind === "er-identifying"));

    const dfdTools = getToolboxGroups("data-flow");
    assert.ok(dfdTools.common.some((t) => t.nodeType === "process"));
    assert.ok(dfdTools.common.some((t) => t.nodeType === "data-store"));
  });

  it("searchCommandPaletteItems 支持检索指令、图表、需求、元素与包", () => {
    const orderEl = makeOrderElement();
    const clsDiag = makeDiagram("diag-cls", "class", "L1 订单领域类图", "L1");
    clsDiag.nodes.push({
      id: "nd-1",
      element_id: "el-order",
      node_type: "class",
      x: 100,
      y: 100,
      w: 200,
      h: 120,
      pinned: false,
      view: {
        show_attributes: true,
        show_operations: true,
        hide_private: false,
        color_token: "",
        edge_style: "orthogonal",
        collapsed: false,
      },
    });

    const snapshot: SessionSnapshot = {
      session_id: "s1",
      file_path: null,
      is_demo: true,
      dirty: false,
      external_update: false,
      issues: [],
      traceability: {
        metrics: {
          total_clauses: 0,
          active_clauses: 0,
          mapped_clauses: 0,
          clause_decomposition_rate: 1,
          total_requirements: 1,
          confirmed_requirements: 1,
          assumption_requirements: 0,
          question_requirements: 0,
          requirement_confirmation_rate: 1,
          full_loop_requirements: 1,
          shallow_requirements: 0,
          uncovered_requirements: 0,
          deep_coverage_rate: 1,
          total_acceptance_criteria: 0,
          verified_acceptance_criteria: 0,
          ac_verification_rate: 1,
        },
        rows: [],
      },
      project: {
        schema_version: 2,
        id: "p1",
        name: "测试工程",
        description: "",
        next_seq: 10,
        source_documents: {},
        glossary: {},
        requirements: {
          "req-01": {
            id: "req-01",
            code: "FR-01",
            category: "functional",
            priority: "P0",
            status: "confirmed",
            title: "订单提交",
            description: "提交Order并校验库存",
            source_clause_ids: [],
            acceptance_criteria: [],
            ooad: { objects: [], behaviors: [], attributes: [], metrics: [] },
          },
        },
        packages: [{ id: "pkg-domain", name: "domain", parent_id: null }],
        elements: { "el-order": orderEl },
        relations: {},
        diagrams: { "diag-cls": clsDiag },
        open_diagram_ids: ["diag-cls"],
        active_diagram_id: "diag-cls",
        journal: [],
      },
    };

    const hits = searchCommandPaletteItems("Order", snapshot, [
      { id: "layout", label: "整理当前图布局", detail: "运行自动布局" },
    ]);
    assert.ok(hits.some((h) => h.category === "element" && h.targetId === "el-order"));
    assert.ok(hits.some((h) => h.category === "requirement" && h.targetId === "req-01"));

    const cmdHits = searchCommandPaletteItems("布局", snapshot, [
      { id: "layout", label: "整理当前图布局", detail: "运行自动布局" },
    ]);
    assert.equal(cmdHits[0].category, "command");
    assert.equal(cmdHits[0].targetId, "layout");
  });

  it("BatchOp 构建器严格区分 Delete 视图移除与 Ctrl+Delete 级联删库，以及 QuickEdit / OOAD 补建", () => {
    const rmNode = buildRemoveNodePresentationOp("diag-1", "nd-1");
    assert.equal(rmNode.op, "remove_node_presentation");

    const delEl = buildDeleteElementOp("el-order");
    assert.equal(delEl.op, "delete_element");

    const orderEl = makeOrderElement();
    const node: NodePresentation = {
      id: "nd-1",
      element_id: "el-order",
      node_type: "class",
      x: 10,
      y: 20,
      w: 200,
      h: 120,
      pinned: false,
      view: {
        show_attributes: true,
        show_operations: true,
        hide_private: false,
        color_token: "",
        edge_style: "orthogonal",
        collapsed: false,
      },
    };

    const renameOps = buildQuickEditRenameOps(orderEl, node, "diag-1", "SalesOrder");
    assert.equal(renameOps.length, 1);
    assert.equal(renameOps[0].op, "upsert_element");
    if (renameOps[0].op === "upsert_element") {
      assert.equal(renameOps[0].name, "SalesOrder");
    }

    const addAttrOp = buildQuickEditAddMemberOp(orderEl, {
      Attribute: {
        visibility: "private",
        name: "discountAmount",
        data_type: "Decimal",
      },
    });
    assert.equal(addAttrOp.op, "upsert_element");
    if (addAttrOp.op === "upsert_element") {
      assert.equal(addAttrOp.attributes?.length, 1);
      assert.equal(addAttrOp.attributes?.[0].name, "discountAmount");
    }

    const ooadOp = buildProvisionOoadMemberOp(
      "req-04",
      "el-order",
      "method",
      "+apportionDiscount(couponAmount: Decimal): Decimal"
    );
    assert.equal(ooadOp.op, "provision_ooad_member");

    const toggleBind = buildToggleRequirementBindingOp(orderEl, "req-01");
    assert.equal(toggleBind.op, "upsert_element");
    if (toggleBind.op === "upsert_element") {
      assert.deepEqual(toggleBind.requirement_ids, []);
    }
  });
});
