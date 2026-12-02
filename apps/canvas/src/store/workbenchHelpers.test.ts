import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  ALL_DIAGRAM_KINDS,
  BUILTIN_REQ_VIEW_ID,
  buildCreateDiagramOps,
  buildCreatePackageOps,
  buildDesignContractMarkdown,
  buildDiagramBreadcrumbs,
  buildMatrixRowLinksMap,
  buildMindMapBezierGeometry,
  buildNodeGapVisualMap,
  buildProjectExistingElementToDiagramOps,
  buildProvisionOoadMemberOp,
  buildQuickEditAddMemberOp,
  buildQuickEditRenameOps,
  buildRemoveNodePresentationOp,
  buildDeleteElementOp,
  buildRoundedPolylinePath,
  buildToggleRequirementBindingOp,
  computeBrowserArchitectureGap,
  computeBrowserTraceability,
  computeDiagramContentBounds,
  computeEdgeLabelPlacements,
  computeSequenceMessageNumbers,
  findDefaultGapDiagramId,
  formatInlineBilingualName,
  getDiagramKindMeta,
  getToolboxGroups,
  getValidRelationsForConnection,
  isGapViewDiagram,
  isTreeHiddenPseudoElement,
  normalizeInspectorTab,
  resolveDisplayName,
  resolveNodeGapVisualInfo,
  resolveEdgeMainLabel,
  resolveInspectorMode,
  resolveSecondaryName,
  searchCommandPaletteItems,
  snapOrthogonalWaypoints,
  stripLeadingCode,
} from "./workbenchHelpers.ts";
// @ts-expect-error -- 兼容 Node --experimental-strip-types 直接执行 TS 模块
import { getToolboxGroupsForDiagram } from "./astahMetamodel.ts";
import type {
  DiagramDocument,
  NodePresentation,
  ProjectDocument,
  SemanticElement,
  SemanticRelation,
  SessionSnapshot,
  TraceabilityReport,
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
    assert.ok(clsTools.common.some((t) => t.id === "enum"));
    assert.ok(clsTools.advanced.some((t) => t.id === "vo"));

    const erTools = getToolboxGroups("entity-relationship");
    assert.ok(erTools.common.some((t) => t.nodeType === "er-entity"));
    assert.ok(erTools.common.some((t) => t.nodeType === "er-attribute"));
    assert.ok(erTools.common.some((t) => t.nodeType === "er-relationship"));
    assert.ok(erTools.common.some((t) => t.edgeKind === "er-link"));
    assert.ok(erTools.advanced.some((t) => t.nodeType === "er-table-entity"));
    assert.ok(erTools.advanced.some((t) => t.edgeKind === "er-identifying"));

    const dfdTools = getToolboxGroups("data-flow");
    assert.ok(dfdTools.common.some((t) => t.nodeType === "process"));
    assert.ok(dfdTools.common.some((t) => t.nodeType === "data-store"));
    assert.ok(dfdTools.common.some((t) => t.nodeType === "dfd-anchor"));

    const flowTools = getToolboxGroups("flowchart");
    assert.ok(flowTools.common.some((t) => t.nodeType === "action"));
    assert.ok(flowTools.common.some((t) => t.nodeType === "decision"));
    assert.ok(flowTools.common.some((t) => t.nodeType === "object-node" && t.stereotype === "io"));
    assert.ok(flowTools.advanced.some((t) => t.nodeType === "swimlane"));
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
          code_landed_requirements: 0,
          code_partial_requirements: 0,
          code_landing_rate: 0,
        },
        rows: [],
      },
      gap_report: {
        summary: {
          has_reversed_layer: false,
          design_codable_total: 0,
          design_realized_count: 0,
          design_unimplemented_count: 0,
          design_drift_count: 0,
          design_realization_rate: 0,
          reversed_core_total: 0,
          reversed_mapped_count: 0,
          reversed_shadow_count: 0,
          shadow_subdomain_count: 0,
          requirement_code_landed_count: 0,
          requirement_code_landing_rate: 0,
        },
        unimplemented_designs: [],
        shadow_subdomains: [],
        shadow_code_items: [],
        contract_drifts: [],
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

  it("ALL_DIAGRAM_KINDS 与 getToolboxGroups 完整覆盖全部 16 种图表且互不回退丢失", () => {
    assert.equal(ALL_DIAGRAM_KINDS.length, 16);
    const flowchartMeta = getDiagramKindMeta("flowchart");
    assert.equal(flowchartMeta.label, "业务流程图");
    assert.equal(flowchartMeta.shortBadge, "FLOW");
    assert.equal(flowchartMeta.category, "data_flow");
    const seenToolSets = new Map<string, string>();

    for (const meta of ALL_DIAGRAM_KINDS) {
      const resolvedMeta = getDiagramKindMeta(meta.kind);
      assert.equal(resolvedMeta.kind, meta.kind);
      assert.ok(resolvedMeta.label.length > 0);
      assert.ok(resolvedMeta.shortBadge.length > 0);

      const groups = getToolboxGroups(meta.kind);
      assert.ok(groups.common.length > 0, `${meta.kind} common 工具箱不能为空`);
      assert.ok(groups.advanced.length > 0, `${meta.kind} advanced 工具箱不能为空`);

      const sig = [...groups.common, ...groups.advanced]
        .map((item) => item.id)
        .join(",");
      assert.ok(
        !seenToolSets.has(sig),
        `${meta.kind} 工具箱与 ${seenToolSets.get(sig)} 完全相同（存在回退）`
      );
      seenToolSets.set(sig, meta.kind);
    }

    // 用例图 7 种连线全齐 + 包/边界/注释/文本
    const ucGroups = getToolboxGroups("use-case");
    const ucAll = [...ucGroups.common, ...ucGroups.advanced];
    assert.ok(ucAll.some((t) => t.mode === "package" && t.nodeType === "package"));
    assert.ok(ucAll.some((t) => t.semanticKind === "actor"));
    assert.ok(ucAll.some((t) => t.semanticKind === "use_case"));
    assert.ok(ucAll.some((t) => t.semanticKind === "system_boundary"));
    assert.ok(ucAll.some((t) => t.semanticKind === "note"));
    assert.ok(ucAll.some((t) => t.semanticKind === "text"));

    assert.ok(
      ucAll.some(
        (t) =>
          t.mode === "edge" &&
          t.edgeKind === "association" &&
          t.navigableTarget === false
      ),
      "缺少普通关联（无箭头）"
    );
    assert.ok(
      ucAll.some(
        (t) =>
          t.mode === "edge" &&
          t.edgeKind === "association" &&
          t.navigableTarget === true
      ),
      "缺少单向关联（带箭头）"
    );
    assert.ok(ucAll.some((t) => t.edgeKind === "include" && t.stereotype === "include"));
    assert.ok(ucAll.some((t) => t.edgeKind === "extend" && t.stereotype === "extend"));
    assert.ok(ucAll.some((t) => t.edgeKind === "generalization"));
    assert.ok(ucAll.some((t) => t.edgeKind === "dependency"));
    assert.ok(ucAll.some((t) => t.edgeKind === "note-link"));
  });

  it("getValidRelationsForConnection 针对用例图、注释及自环场景返回智能推荐列表", () => {
    const actorEl: SemanticElement = { ...makeOrderElement(), id: "el-actor", kind: "actor", name: "客户" };
    const ucEl1: SemanticElement = { ...makeOrderElement(), id: "el-uc1", kind: "use_case", name: "下单" };
    const ucEl2: SemanticElement = { ...makeOrderElement(), id: "el-uc2", kind: "use_case", name: "校验库存" };
    const noteEl: SemanticElement = { ...makeOrderElement(), id: "el-note", kind: "note", name: "备注" };

    // Actor -> UseCase 首推无箭头普通关联与单向关联
    const actorToUc = getValidRelationsForConnection({
      diagramKind: "use-case",
      sourceElement: actorEl,
      targetElement: ucEl1,
    });
    assert.equal(actorToUc[0].kind, "association");
    assert.equal(actorToUc[0].navigableTarget, false);
    assert.equal(actorToUc[0].recommended, true);
    assert.equal(actorToUc[1].kind, "association");
    assert.equal(actorToUc[1].navigableTarget, true);

    // UseCase -> UseCase 首推 «include» 与 «extend»
    const ucToUc = getValidRelationsForConnection({
      diagramKind: "use-case",
      sourceElement: ucEl1,
      targetElement: ucEl2,
    });
    assert.equal(ucToUc[0].kind, "include");
    assert.equal(ucToUc[1].kind, "extend");

    // 任一端为 Note 首推 note-link
    const toNote = getValidRelationsForConnection({
      diagramKind: "use-case",
      sourceElement: ucEl1,
      targetElement: noteEl,
    });
    assert.equal(toNote[0].kind, "note-link");
    assert.equal(toNote[0].recommended, true);

    // 状态机自环首推 transition 且标记 selfLoop 图标
    const stateNode: NodePresentation = {
      id: "nd-state-1",
      element_id: "el-state-1",
      node_type: "state",
      x: 100,
      y: 100,
      w: 186,
      h: 94,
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
    const stateLoop = getValidRelationsForConnection({
      diagramKind: "state-machine",
      sourceNode: stateNode,
      targetNode: stateNode,
    });
    assert.equal(stateLoop[0].kind, "transition");
    assert.equal(stateLoop[0].icon, "selfLoop");
    assert.equal(stateLoop[0].recommended, true);
  });

  it("buildCreatePackageOps / buildCreateDiagramOps / buildProjectExistingElementToDiagramOps 输出合法 BatchOp", () => {
    const pkgOps = buildCreatePackageOps("domain", "pkg-root");
    assert.equal(pkgOps.length, 1);
    assert.equal(pkgOps[0].op, "upsert_package");
    if (pkgOps[0].op === "upsert_package") {
      assert.equal(pkgOps[0].name, "domain");
      assert.equal(pkgOps[0].parent_id, "pkg-root");
    }

    const { diagramRefId, ops: diagOps } = buildCreateDiagramOps({
      kind: "use-case",
      name: "系统用例图",
      ownerPackageId: "pkg-root",
    });
    assert.ok(diagramRefId.length > 0);
    assert.equal(diagOps.length, 1);
    assert.equal(diagOps[0].op, "create_diagram");
    if (diagOps[0].op === "create_diagram") {
      assert.equal(diagOps[0].ref_id, diagramRefId);
      assert.equal(diagOps[0].kind, "use-case");
      assert.equal(diagOps[0].level, "L0");
    }

    const seqDiag = makeDiagram("diag-seq", "sequence", "下单时序", "L2");
    const orderEl = makeOrderElement();
    const seqProjOps = buildProjectExistingElementToDiagramOps({
      diagram: seqDiag,
      element: orderEl,
      x: 120.4,
      y: 80.6,
    });
    assert.equal(seqProjOps.length, 1);
    assert.equal(seqProjOps[0].op, "add_node_presentation");
    if (seqProjOps[0].op === "add_node_presentation") {
      assert.equal(seqProjOps[0].diagram_id, "diag-seq");
      assert.equal(seqProjOps[0].element_id, "el-order");
      assert.equal(seqProjOps[0].node_type, "lifeline");
      assert.equal(seqProjOps[0].w, 146);
      assert.equal(seqProjOps[0].h, 360);
      assert.equal(seqProjOps[0].x, 120);
      assert.equal(seqProjOps[0].y, 81);
    }

    const ucDiag = makeDiagram("diag-uc", "use-case", "L0 用例", "L0");
    const boundaryEl: SemanticElement = {
      ...orderEl,
      id: "el-boundary",
      kind: "system_boundary",
      name: "订单系统",
    };
    const ucProjOps = buildProjectExistingElementToDiagramOps({
      diagram: ucDiag,
      element: boundaryEl,
      x: 40,
      y: 60,
    });
    assert.equal(ucProjOps[0].op, "add_node_presentation");
    if (ucProjOps[0].op === "add_node_presentation") {
      assert.equal(ucProjOps[0].node_type, "system-boundary");
      assert.equal(ucProjOps[0].w, 360);
      assert.equal(ucProjOps[0].h, 240);
    }

    // ER 概念实体 vs 含 columns 逻辑实体 & DFD 跨图锚点投影
    const erDiag = makeDiagram("diag-er", "entity-relationship", "ER 模型", "L2");
    const erEntityNoCols: SemanticElement = {
      ...orderEl,
      id: "el-er-ent",
      kind: "er_entity",
      name: "客户",
      columns: [],
    };
    const erEntityWithCols: SemanticElement = {
      ...erEntityNoCols,
      id: "el-er-tbl",
      columns: [
        {
          name: "id",
          data_type: "BIGINT",
          pk: true,
          fk: false,
          not_null: true,
          unique: true,
        },
      ],
    };
    const erAttrEl: SemanticElement = { ...orderEl, id: "el-er-attr", kind: "er_attribute", name: "姓名" };
    const erRelEl: SemanticElement = { ...orderEl, id: "el-er-rel", kind: "er_relationship", name: "下单" };
    const dfdAnchorEl: SemanticElement = { ...orderEl, id: "el-dfd-anchor", kind: "dfd_anchor", name: "A1" };

    const p1 = buildProjectExistingElementToDiagramOps({ diagram: erDiag, element: erEntityNoCols, x: 10, y: 10 })[0];
    const p2 = buildProjectExistingElementToDiagramOps({ diagram: erDiag, element: erEntityWithCols, x: 10, y: 10 })[0];
    const p3 = buildProjectExistingElementToDiagramOps({ diagram: erDiag, element: erAttrEl, x: 10, y: 10 })[0];
    const p4 = buildProjectExistingElementToDiagramOps({ diagram: erDiag, element: erRelEl, x: 10, y: 10 })[0];
    const p5 = buildProjectExistingElementToDiagramOps({
      diagram: makeDiagram("diag-dfd", "data-flow", "DFD", "L0"),
      element: dfdAnchorEl,
      x: 10,
      y: 10,
    })[0];

    if (p1.op === "add_node_presentation") {
      assert.equal(p1.node_type, "er-entity");
      assert.equal(p1.w, 132);
      assert.equal(p1.h, 52);
    }
    if (p2.op === "add_node_presentation") {
      assert.equal(p2.node_type, "er-table-entity");
      assert.equal(p2.w, 216);
      assert.equal(p2.h, 132);
    }
    if (p3.op === "add_node_presentation") {
      assert.equal(p3.node_type, "er-attribute");
      assert.equal(p3.w, 112);
      assert.equal(p3.h, 46);
    }
    if (p4.op === "add_node_presentation") {
      assert.equal(p4.node_type, "er-relationship");
      assert.equal(p4.w, 124);
      assert.equal(p4.h, 66);
    }
    if (p5.op === "add_node_presentation") {
      assert.equal(p5.node_type, "dfd-anchor");
      assert.equal(p5.w, 42);
      assert.equal(p5.h, 42);
    }
  });

  it("getValidRelationsForConnection 严格执行 ER 双体系、容器拦截、时序图、用例图与 DFD/流程图连接矩阵", () => {
    const base = makeOrderElement();
    const erEntity1: SemanticElement = { ...base, id: "e1", kind: "er_entity", name: "客户" };
    const erEntity2: SemanticElement = { ...base, id: "e2", kind: "er_entity", name: "订单" };
    const erAttr: SemanticElement = { ...base, id: "a1", kind: "er_attribute", name: "手机号" };
    const erRel: SemanticElement = { ...base, id: "r1", kind: "er_relationship", name: "购买" };

    // ER: 属性连实体仅返回唯一 er-link；属性不能自连
    const attrToEnt = getValidRelationsForConnection({
      diagramKind: "entity-relationship",
      sourceElement: erAttr,
      targetElement: erEntity1,
    });
    assert.equal(attrToEnt.length, 1);
    assert.equal(attrToEnt[0].kind, "er-link");
    assert.deepEqual(
      getValidRelationsForConnection({
        diagramKind: "entity-relationship",
        sourceElement: erAttr,
        targetElement: erAttr,
      }),
      []
    );

    // ER: 联系 <-> 实体 返回 1/N/M/total/无标注
    const relToEnt = getValidRelationsForConnection({
      diagramKind: "entity-relationship",
      sourceElement: erRel,
      targetElement: erEntity1,
    });
    assert.equal(relToEnt[0].kind, "er-link");
    assert.equal(relToEnt[0].defaultLabel, "1");
    assert.ok(relToEnt.some((o) => o.defaultLabel === "N"));
    assert.ok(relToEnt.some((o) => o.defaultLabel === "M"));
    assert.ok(relToEnt.some((o) => o.stereotype === "total"));

    // ER: 实体 <-> 实体 返回识别/非识别/M:N/ISA；自环屏蔽识别与 ISA
    const entToEnt = getValidRelationsForConnection({
      diagramKind: "entity-relationship",
      sourceElement: erEntity1,
      targetElement: erEntity2,
    });
    assert.deepEqual(
      entToEnt.map((o) => o.kind),
      ["er-identifying", "er-non-identifying", "er-many-to-many", "er-subtype"]
    );
    const entLoop = getValidRelationsForConnection({
      diagramKind: "entity-relationship",
      sourceElement: erEntity1,
      targetElement: erEntity1,
    });
    assert.ok(!entLoop.some((o) => o.kind === "er-identifying"));
    assert.ok(!entLoop.some((o) => o.kind === "er-subtype"));

    // 非连接容器拦截 & 时序图禁止 combined_fragment 连消息
    const lifeline1: SemanticElement = { ...base, id: "l1", kind: "lifeline", name: "Controller" };
    const lifeline2: SemanticElement = { ...base, id: "l2", kind: "lifeline", name: "Service" };
    const frag: SemanticElement = { ...base, id: "f1", kind: "combined_fragment", name: "alt" };
    const note: SemanticElement = { ...base, id: "n1", kind: "note", name: "说明" };

    assert.deepEqual(
      getValidRelationsForConnection({
        diagramKind: "sequence",
        sourceElement: lifeline1,
        targetElement: frag,
      }),
      []
    );
    assert.equal(
      getValidRelationsForConnection({
        diagramKind: "sequence",
        sourceElement: frag,
        targetElement: note,
      })[0].kind,
      "note-link"
    );

    const seqCross = getValidRelationsForConnection({
      diagramKind: "sequence",
      sourceElement: lifeline1,
      targetElement: lifeline2,
    });
    assert.ok(seqCross.some((o) => o.stereotype === "create"));
    assert.ok(seqCross.some((o) => o.stereotype === "destroy"));

    const seqSelf = getValidRelationsForConnection({
      diagramKind: "sequence",
      sourceElement: lifeline1,
      targetElement: lifeline1,
    });
    assert.equal(seqSelf.length, 3);
    assert.ok(!seqSelf.some((o) => o.stereotype === "create" || o.stereotype === "destroy"));

    // 用例图：actor -> use_case 严禁 include/extend/generalization
    const actor: SemanticElement = { ...base, id: "ac1", kind: "actor", name: "买家" };
    const actor2: SemanticElement = { ...base, id: "ac2", kind: "actor", name: "VIP买家" };
    const uc: SemanticElement = { ...base, id: "uc1", kind: "use_case", name: "下单" };
    const actorUc = getValidRelationsForConnection({
      diagramKind: "use-case",
      sourceElement: actor,
      targetElement: uc,
    });
    assert.ok(!actorUc.some((o) => o.kind === "include" || o.kind === "extend" || o.kind === "generalization"));

    const actorActor = getValidRelationsForConnection({
      diagramKind: "use-case",
      sourceElement: actor,
      targetElement: actor2,
    });
    assert.ok(!actorActor.some((o) => o.kind === "include" || o.kind === "extend"));
    assert.ok(actorActor.some((o) => o.kind === "generalization"));

    // DFD：严禁自环，非 process 之间禁止数据流
    const proc: SemanticElement = { ...base, id: "p1", kind: "process", name: "核价" };
    const store: SemanticElement = { ...base, id: "s1", kind: "data_store", name: "订单库" };
    const ext: SemanticElement = { ...base, id: "ext1", kind: "external_entity", name: "用户" };
    assert.deepEqual(
      getValidRelationsForConnection({
        diagramKind: "data-flow",
        sourceElement: proc,
        targetElement: proc,
      }),
      []
    );
    assert.deepEqual(
      getValidRelationsForConnection({
        diagramKind: "data-flow",
        sourceElement: ext,
        targetElement: store,
      }),
      []
    );
    assert.equal(
      getValidRelationsForConnection({
        diagramKind: "data-flow",
        sourceElement: ext,
        targetElement: proc,
      }).length,
      3
    );

    // 流程图 / 活动图 / 状态机：终止节点不可为起点、初始节点不可为终点、判断节点禁自环
    const initNode: SemanticElement = { ...base, id: "i1", kind: "initial_node", name: "开始" };
    const finalNode: SemanticElement = { ...base, id: "fn1", kind: "final_node", name: "结束" };
    const decNode: SemanticElement = { ...base, id: "d1", kind: "decision", name: "判断" };
    const actNode: SemanticElement = { ...base, id: "act1", kind: "action", name: "处理" };
    assert.deepEqual(
      getValidRelationsForConnection({
        diagramKind: "flowchart",
        sourceElement: finalNode,
        targetElement: actNode,
      }),
      []
    );
    assert.deepEqual(
      getValidRelationsForConnection({
        diagramKind: "flowchart",
        sourceElement: actNode,
        targetElement: initNode,
      }),
      []
    );
    assert.deepEqual(
      getValidRelationsForConnection({
        diagramKind: "flowchart",
        sourceElement: decNode,
        targetElement: decNode,
      }),
      []
    );
  });

  it("类图核心工具箱暴露聚合(aggEdge)/组合(compEdge)/抽象类/枚举/服务及连接矩阵前排校验，对齐黄金比例尺寸与流终止节点", () => {
    const clsTools = getToolboxGroups("class");
    const requiredCommonIds = [
      "cls",
      "iface",
      "abs_cls",
      "enum",
      "svc",
      "cls_assoc",
      "cls_nav_assoc",
      "agg",
      "comp",
      "gen",
      "real",
      "dep",
    ];
    for (const id of requiredCommonIds) {
      assert.ok(
        clsTools.common.some((t) => t.id === id),
        `类图 common 工具箱缺少一等工具: ${id}`
      );
    }
    const aggTool = clsTools.common.find((t) => t.id === "agg");
    const compTool = clsTools.common.find((t) => t.id === "comp");
    assert.equal(aggTool?.edgeKind, "aggregation");
    assert.equal(aggTool?.icon, "aggEdge");
    assert.equal(compTool?.edgeKind, "composition");
    assert.equal(compTool?.icon, "compEdge");

    for (const advId of ["vo", "cls_pkg", "cls_trace", "cls_note_link", "note", "cls_text"]) {
      assert.ok(
        clsTools.advanced.some((t) => t.id === advId),
        `类图 advanced 工具箱缺少工具: ${advId}`
      );
    }

    const base = makeOrderElement();
    const clsA: SemanticElement = { ...base, id: "c1", kind: "class", name: "Order" };
    const clsB: SemanticElement = { ...base, id: "c2", kind: "class", name: "OrderItem" };
    const clsRels = getValidRelationsForConnection({
      diagramKind: "class",
      sourceElement: clsA,
      targetElement: clsB,
    });
    const aggOptIdx = clsRels.findIndex((r) => r.kind === "aggregation");
    const compOptIdx = clsRels.findIndex((r) => r.kind === "composition");
    assert.ok(aggOptIdx >= 0 && aggOptIdx <= 3, "聚合应在类图核心关系前排");
    assert.ok(compOptIdx >= 0 && compOptIdx <= 3, "组合应在类图核心关系前排");
    assert.equal(clsRels[aggOptIdx].icon, "aggEdge");
    assert.equal(clsRels[compOptIdx].icon, "compEdge");
    assert.ok(clsRels[aggOptIdx].label.includes("起点为整体"));
    assert.ok(clsRels[compOptIdx].label.includes("起点为整体"));

    // 对齐 Astah 原厂黄金比例尺寸与 flowFinal 工具项
    const ucTools = getToolboxGroups("use-case");
    const ucItem = ucTools.common.find((t) => t.id === "uc");
    const actorItem = ucTools.common.find((t) => t.id === "actor");
    assert.equal(ucItem?.defaultW, 156);
    assert.equal(ucItem?.defaultH, 52);
    assert.equal(actorItem?.defaultW, 76);
    assert.equal(actorItem?.defaultH, 96);

    const cmpItem = getToolboxGroups("component").common.find((t) => t.id === "cmp_comp");
    assert.equal(cmpItem?.defaultW, 200);
    assert.equal(cmpItem?.defaultH, 116);

    const storeItem = getToolboxGroups("data-flow").common.find((t) => t.id === "dfd_store");
    assert.equal(storeItem?.defaultW, 172);
    assert.equal(storeItem?.defaultH, 56);

    const actTools = getToolboxGroups("activity");
    const stTools = getToolboxGroups("state-machine");
    const fcTools = getToolboxGroups("flowchart");
    assert.equal(actTools.common.find((t) => t.id === "act_init")?.defaultW, 24);
    assert.equal(actTools.common.find((t) => t.id === "act_init")?.defaultH, 24);
    assert.equal(stTools.common.find((t) => t.id === "st_final")?.defaultW, 24);
    assert.equal(stTools.common.find((t) => t.id === "st_final")?.defaultH, 24);

    for (const tools of [actTools, stTools, fcTools]) {
      const flowFinal = [...tools.common, ...tools.advanced].find(
        (t) => t.icon === "flowFinal"
      );
      assert.ok(flowFinal, "缺少 flowFinal 工具项");
      assert.equal(flowFinal?.semanticKind, "final_node");
      assert.equal(flowFinal?.stereotype, "flow_final");
      assert.equal(flowFinal?.defaultW, 24);
      assert.equal(flowFinal?.defaultH, 24);
    }
  });

  it("computeSequenceMessageNumbers 严格验证 hierarchical / flat / none 模式与 return-message 退栈逻辑", () => {
    const seqDiag = makeDiagram("diag-seq-num", "sequence", "下单时序", "L2");
    const makeLifeline = (id: string, x: number): NodePresentation => ({
      id,
      element_id: `el-${id}`,
      node_type: "lifeline",
      x,
      y: 40,
      w: 146,
      h: 380,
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
    const noteNode: NodePresentation = {
      ...makeLifeline("nd-note", 700),
      node_type: "note",
      w: 180,
      h: 90,
    };

    seqDiag.nodes = [
      makeLifeline("gw", 40),
      makeLifeline("os", 220),
      makeLifeline("inv", 400),
      makeLifeline("ord", 580),
      makeLifeline("pay", 760),
      noteNode,
    ];

    const relations: Record<string, SemanticRelation> = {
      "rel-create": {
        id: "rel-create",
        kind: "sync-message",
        name: "create",
        source_id: "el-os",
        target_id: "el-ord",
        stereotype: "create",
        source_end: {},
        target_end: {},
      },
    };

    seqDiag.edges = [
      {
        id: "e1",
        relation_id: null,
        kind: "sync-message",
        source_node_id: "gw",
        target_node_id: "os",
        label: "placeOrder",
        style: "straight",
        waypoints: [],
        y_offset: 100,
      },
      {
        id: "e2",
        relation_id: null,
        kind: "sync-message",
        source_node_id: "os",
        target_node_id: "inv",
        label: "reserveStock",
        style: "straight",
        waypoints: [],
        y_offset: 140,
      },
      {
        id: "e3",
        relation_id: "rel-create",
        kind: "sync-message",
        source_node_id: "os",
        target_node_id: "ord",
        label: "create",
        style: "straight",
        waypoints: [],
        y_offset: 180,
      },
      {
        id: "e-ret",
        relation_id: null,
        kind: "return-message",
        source_node_id: "os",
        target_node_id: "gw",
        label: "orderNo",
        style: "straight",
        waypoints: [],
        y_offset: 220,
      },
      {
        id: "e-note",
        relation_id: null,
        kind: "note-link",
        source_node_id: "os",
        target_node_id: "nd-note",
        label: "",
        style: "straight",
        waypoints: [],
        y_offset: 150,
      },
      {
        id: "e-note-assoc",
        relation_id: null,
        kind: "association",
        source_node_id: "gw",
        target_node_id: "nd-note",
        label: "说明",
        style: "straight",
        waypoints: [],
        y_offset: 160,
      },
      {
        id: "e4",
        relation_id: null,
        kind: "sync-message",
        source_node_id: "gw",
        target_node_id: "pay",
        label: "pay",
        style: "straight",
        waypoints: [],
        y_offset: 260,
      },
    ];

    const hier = computeSequenceMessageNumbers(seqDiag, relations, "hierarchical");
    assert.deepEqual(hier, {
      e1: "1",
      e2: "1.1",
      e3: "1.2",
      e4: "2",
    });
    assert.equal(hier["e-ret"], undefined);
    assert.equal(hier["e-note"], undefined);
    assert.equal(hier["e-note-assoc"], undefined);

    const flat = computeSequenceMessageNumbers(seqDiag, relations, "flat");
    assert.deepEqual(flat, {
      e1: "1",
      e2: "2",
      e3: "3",
      e4: "4",
    });

    assert.deepEqual(computeSequenceMessageNumbers(seqDiag, relations, "none"), {});
    assert.deepEqual(
      computeSequenceMessageNumbers(makeDiagram("d-cls", "class", "类图", "L1"), relations, "hierarchical"),
      {}
    );

    // 无显式返回消息 + 深层嵌套 + 异步消息不压栈 + 相同 Y 保持原边顺序
    const implicitDiag = makeDiagram("diag-seq-implicit", "sequence", "无显式返回与异步", "L2");
    implicitDiag.nodes = [
      makeLifeline("a", 40),
      makeLifeline("b", 200),
      makeLifeline("c", 360),
      makeLifeline("d", 520),
    ];
    implicitDiag.edges = [
      {
        id: "m1",
        relation_id: null,
        kind: "sync-message",
        source_node_id: "a",
        target_node_id: "b",
        label: "step1()",
        style: "straight",
        waypoints: [],
        y_offset: 100,
      },
      {
        id: "m2",
        relation_id: null,
        kind: "async-message",
        source_node_id: "b",
        target_node_id: "c",
        label: "emit()",
        style: "straight",
        waypoints: [],
        y_offset: 140,
      },
      {
        id: "m3",
        relation_id: null,
        kind: "sync-message",
        source_node_id: "b",
        target_node_id: "c",
        label: "subCall()",
        style: "straight",
        waypoints: [],
        y_offset: 140,
      },
      {
        id: "m4",
        relation_id: null,
        kind: "sync-message",
        source_node_id: "c",
        target_node_id: "d",
        label: "leafCall()",
        style: "straight",
        waypoints: [],
        y_offset: 180,
      },
      {
        id: "m5",
        relation_id: null,
        kind: "sync-message",
        source_node_id: "a",
        target_node_id: "d",
        label: "nextRoot()",
        style: "straight",
        waypoints: [],
        y_offset: 220,
      },
    ];
    assert.deepEqual(
      computeSequenceMessageNumbers(implicitDiag, {}, "hierarchical"),
      {
        m1: "1",
        m2: "1.1",
        m3: "1.2",
        m4: "1.2.1",
        m5: "2",
      }
    );
  });

  it("全 16 种 DiagramKind 前端端到端链路验证：建图 -> 专属工具箱 -> 节点投射 -> 合法连线推荐全通", () => {
    assert.equal(ALL_DIAGRAM_KINDS.length, 16);

    const skippedKinds = new Set([
      "combined_fragment",
      "swimlane",
      "system_boundary",
      "text",
      "initial_node",
      "final_node",
      "initial_state",
      "final_state",
      "decision",
      "choice_state",
      "fork_join",
      "note",
    ]);

    const visitedKinds = new Set<string>();

    for (const [idx, meta] of ALL_DIAGRAM_KINDS.entries()) {
      visitedKinds.add(meta.kind);

      // 1. buildCreateDiagramOps 建图
      const { diagramRefId, ops: createOps } = buildCreateDiagramOps({
        kind: meta.kind,
        name: `E2E_${meta.label}`,
        ownerPackageId: "pkg-e2e",
      });
      assert.equal(diagramRefId, "diag_new");
      assert.equal(createOps.length, 1);
      const createOp = createOps[0];
      assert.equal(createOp.op, "create_diagram");
      if (createOp.op === "create_diagram") {
        assert.equal(createOp.kind, meta.kind);
        assert.equal(createOp.level, meta.defaultLevel);
        assert.equal(createOp.owner_package_id, "pkg-e2e");
      }

      // 2. getToolboxGroupsForDiagram 返回专属有效工具项
      const toolbox = getToolboxGroupsForDiagram(meta.kind);
      assert.ok(toolbox.common.length > 0, `${meta.kind} common 工具箱不能为空`);
      assert.ok(toolbox.advanced.length > 0, `${meta.kind} advanced 工具箱不能为空`);

      const allTools = [...toolbox.common, ...toolbox.advanced];
      const nodeTools = allTools.filter(
        (t) => t.mode === "node" && t.semanticKind && !skippedKinds.has(t.semanticKind)
      );
      const edgeTools = allTools.filter((t) => t.mode === "edge" && t.edgeKind);
      assert.ok(
        nodeTools.length >= 1,
        `${meta.kind} 必须至少包含 1 个可连接特征节点工具`
      );
      assert.ok(
        edgeTools.length >= 1,
        `${meta.kind} 必须至少包含 1 个连线工具`
      );

      // 挑选两个不触发容器/起终态禁连的专属特征节点工具
      const srcTool = nodeTools[0];
      const tgtTool = nodeTools.find((t) => t.id !== srcTool.id) ?? nodeTools[0];

      const diagram = makeDiagram(
        `diag-e2e-${idx}`,
        meta.kind,
        `E2E_${meta.label}`,
        meta.defaultLevel
      );

      const baseEl = makeOrderElement();
      const srcEl: SemanticElement = {
        ...baseEl,
        id: `el-src-${idx}`,
        kind: srcTool.semanticKind!,
        name: `${srcTool.label}_源`,
      };
      const tgtEl: SemanticElement = {
        ...baseEl,
        id: `el-tgt-${idx}`,
        kind: tgtTool.semanticKind!,
        name: `${tgtTool.label}_宿`,
      };

      // 3. buildProjectExistingElementToDiagramOps 投射对应特征节点
      const srcProjOps = buildProjectExistingElementToDiagramOps({
        diagram,
        element: srcEl,
        x: 80,
        y: 120,
      });
      const tgtProjOps = buildProjectExistingElementToDiagramOps({
        diagram,
        element: tgtEl,
        x: 360,
        y: 120,
      });
      assert.equal(srcProjOps.length, 1);
      assert.equal(tgtProjOps.length, 1);
      const srcAdd = srcProjOps[0];
      const tgtAdd = tgtProjOps[0];
      assert.equal(srcAdd.op, "add_node_presentation");
      assert.equal(tgtAdd.op, "add_node_presentation");

      if (
        srcAdd.op !== "add_node_presentation" ||
        tgtAdd.op !== "add_node_presentation"
      ) {
        assert.fail("期望输出 add_node_presentation");
      }

      assert.equal(srcAdd.diagram_id, diagram.id);
      assert.equal(tgtAdd.diagram_id, diagram.id);
      assert.ok((srcAdd.w ?? 0) > 0 && (srcAdd.h ?? 0) > 0);
      assert.ok((tgtAdd.w ?? 0) > 0 && (tgtAdd.h ?? 0) > 0);

      const srcNode: NodePresentation = {
        id: `nd-src-${idx}`,
        element_id: srcEl.id,
        node_type: srcAdd.node_type,
        x: srcAdd.x,
        y: srcAdd.y,
        w: srcAdd.w ?? 160,
        h: srcAdd.h ?? 80,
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
      const tgtNode: NodePresentation = {
        id: `nd-tgt-${idx}`,
        element_id: tgtEl.id,
        node_type: tgtAdd.node_type,
        x: tgtAdd.x,
        y: tgtAdd.y,
        w: tgtAdd.w ?? 160,
        h: tgtAdd.h ?? 80,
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

      // 4. getValidRelationsForConnection 返回合规关系列表
      const validRelations = getValidRelationsForConnection({
        diagramKind: meta.kind,
        sourceElement: srcEl,
        sourceNode: srcNode,
        targetElement: tgtEl,
        targetNode: tgtNode,
      });
      assert.ok(
        validRelations.length >= 1,
        `${meta.kind} (${srcEl.kind} -> ${tgtEl.kind}) 未返回任何合规关系`
      );
      for (const rel of validRelations) {
        assert.ok(rel.kind.length > 0, `${meta.kind} 关系 kind 不能为空`);
        assert.ok(rel.label.length > 0, `${meta.kind} 关系 label 不能为空`);
      }
    }

    assert.equal(visitedKinds.size, 16);
  });

  it("resolveDisplayName / resolveSecondaryName / formatInlineBilingualName 正确执行中英双语切换与空白回退", () => {
    assert.equal(resolveDisplayName("Order", "订单", "logical"), "订单");
    assert.equal(resolveDisplayName("Order", null, "logical"), "Order");
    assert.equal(resolveDisplayName("Order", "   ", "logical"), "Order");

    assert.equal(resolveDisplayName("Order", "订单", "physical"), "Order");
    assert.equal(resolveSecondaryName("Order", "订单", "physical"), "");
    assert.equal(resolveSecondaryName("Order", "订单", "logical"), "");

    assert.equal(resolveDisplayName("Order", "订单", "both"), "订单");
    assert.equal(resolveSecondaryName("Order", "订单", "both"), "Order");
    assert.equal(resolveSecondaryName("订单", "订单", "both"), "");
    assert.equal(resolveSecondaryName("Order", null, "both"), "");
    assert.equal(formatInlineBilingualName("Order", "订单", "both"), "订单 (Order)");
    assert.equal(formatInlineBilingualName("Order", "订单", "physical"), "Order");
    assert.equal(formatInlineBilingualName("Order", "订单", "logical"), "订单");
  });

  it("stripLeadingCode 自动剥离 DFD 重复编号前缀且保留非前缀字符", () => {
    assert.equal(stripLeadingCode("D1 安全与起夜事件日志库", "D1"), "安全与起夜事件日志库");
    assert.equal(stripLeadingCode("P1.2: 订单核价", "P1.2"), "订单核价");
    assert.equal(stripLeadingCode("D1", "D1"), "D1");
    assert.equal(stripLeadingCode("订单主库", "D1"), "订单主库");
  });

  it("buildRoundedPolylinePath 生成带圆角 Q 转角的 SVG 路径、非端头最长段标签与平行槽位错开", () => {
    const pts = [
      { x: 100, y: 50 },
      { x: 100, y: 90 },
      { x: 300, y: 90 },
      { x: 300, y: 130 },
    ];
    const single = buildRoundedPolylinePath(pts, 6);
    assert.ok(single.path.startsWith("M 100 50 "));
    assert.ok(single.path.includes(" Q 100 90 "));
    assert.ok(single.path.includes(" Q 300 90 "));
    assert.ok(single.path.endsWith("L 300 130"));
    // 中间非端头水平段 (100,90)->(300,90) 最长，标签应落于 y=90, x=200
    assert.equal(single.labelY, 90);
    assert.equal(single.labelX, 200);

    // 3 条同走廊平行边在 [0.35, 0.5, 0.65] 区间错开
    const s0 = buildRoundedPolylinePath(pts, 6, { slotIndex: 0, slotCount: 3, edgeId: "e0" });
    const s1 = buildRoundedPolylinePath(pts, 6, { slotIndex: 1, slotCount: 3, edgeId: "e1" });
    const s2 = buildRoundedPolylinePath(pts, 6, { slotIndex: 2, slotCount: 3, edgeId: "e2" });
    assert.equal(s0.labelX, 170);
    assert.equal(s1.labelX, 200);
    assert.equal(s2.labelX, 230);
    assert.equal(s0.labelY, 90);
    assert.equal(s2.labelY, 90);

    // 支持显式 labelRatio 与 labelNormalOffset 微调
    const custom = buildRoundedPolylinePath(pts, 6, {
      labelRatio: 0.25,
      labelNormalOffset: 16,
    });
    assert.equal(custom.labelX, 150);
    assert.equal(custom.labelY, 106);
  });

  it("buildMindMapBezierGeometry 构造平滑三次贝塞尔树枝曲线与水平切向量", () => {
    const root = { x: 100, y: 200, w: 120, h: 40 }; // 右侧中点 (220, 220)
    const childRight = { x: 340, y: 120, w: 100, h: 40 }; // 左侧中点 (340, 140)
    const geoR = buildMindMapBezierGeometry(root, childRight);
    assert.equal(geoR.path, "M 220 220 C 280 220, 280 140, 340 140");
    assert.equal(geoR.labelX, 280);
    assert.equal(geoR.labelY, 180);
    assert.deepEqual(geoR.srcTangent, { x: 1, y: 0 });
    assert.deepEqual(geoR.tgtTangent, { x: 1, y: 0 });

    const childLeft = { x: -80, y: 260, w: 100, h: 40 }; // 右侧中点 (20, 280)，root 左侧中点 (100, 220)
    const geoL = buildMindMapBezierGeometry(root, childLeft, {
      labelRatio: 0.5,
      labelNormalOffset: 16,
    });
    assert.equal(geoL.path, "M 100 220 C 60 220, 60 280, 20 280");
    assert.deepEqual(geoL.srcTangent, { x: -1, y: 0 });
    assert.deepEqual(geoL.tgtTangent, { x: -1, y: 0 });
    assert.notEqual(geoL.labelY, 250);
  });

  it("snapOrthogonalWaypoints 保持多段与双点正交端点吸附不歪斜", () => {
    // 1. >=3 段折线：DOM 实测高度变化导致首尾端点 y/x 夹紧偏移时，同步对齐相邻拐点
    const srcRect = { x: 0, y: 0, w: 100, h: 80 };
    const tgtRect = { x: 260, y: 120, w: 100, h: 80 };
    const rawPoly = [
      { x: 102, y: 2 }, // 距离顶边过近，snapWaypointEndpoint 会夹紧到 y=4
      { x: 180, y: 2 }, // 原首段水平
      { x: 180, y: 198 },
      { x: 258, y: 198 }, // 距离底边过近，snapWaypointEndpoint 会夹紧到 y=196
    ];
    const snappedPoly = snapOrthogonalWaypoints(rawPoly, srcRect, tgtRect);
    assert.equal(snappedPoly[0].x, 100);
    assert.equal(snappedPoly[0].y, 4);
    assert.equal(snappedPoly[1].y, snappedPoly[0].y); // 首段依然 100% 水平
    assert.equal(snappedPoly[3].x, 260);
    assert.equal(snappedPoly[3].y, 196);
    assert.equal(snappedPoly[2].y, snappedPoly[3].y); // 尾段依然 100% 水平

    // 2. 2 点非直线水平线：一端略微偏移时对齐到均值 Y
    const hSrc = { x: 0, y: 0, w: 100, h: 60 };
    const hTgt = { x: 200, y: 10, w: 100, h: 60 };
    const rawTwoHoriz = [
      { x: 100, y: 30 },
      { x: 200, y: 31 },
    ];
    const snappedTwoHoriz = snapOrthogonalWaypoints(rawTwoHoriz, hSrc, hTgt, {
      isStraight: false,
    });
    assert.equal(snappedTwoHoriz[0].y, snappedTwoHoriz[1].y);
    assert.equal(snappedTwoHoriz[0].y, 30.5);

    // 3. 2 点非直线垂直线：对齐到均值 X
    const vSrc = { x: 0, y: 0, w: 100, h: 60 };
    const vTgt = { x: 10, y: 140, w: 100, h: 60 };
    const rawTwoVert = [
      { x: 50, y: 60 },
      { x: 51, y: 140 },
    ];
    const snappedTwoVert = snapOrthogonalWaypoints(rawTwoVert, vSrc, vTgt, {
      isStraight: false,
    });
    assert.equal(snappedTwoVert[0].x, snappedTwoVert[1].x);
    assert.equal(snappedTwoVert[0].x, 50.5);
  });

  it("computeEdgeLabelPlacements 避开非容器节点矩形与已放置标签防重叠", () => {
    const src = { x: 0, y: 100, w: 100, h: 60 };
    const tgt = { x: 320, y: 100, w: 100, h: 60 };
    // 阻挡节点正好挡在连线正中 (160..260, 110..150)
    const blocker = { x: 165, y: 110, w: 90, h: 40 };

    const makeEdge = (id: string, name: string) => ({
      edgeId: id,
      presentation: {
        id,
        relation_id: null,
        kind: "association" as const,
        source_node_id: "n1",
        target_node_id: "n2",
        source_handle: null,
        target_handle: null,
        label: name,
        source_label: null,
        target_label: null,
        style: "straight" as const,
        waypoints: [
          { x: 100, y: 130 },
          { x: 320, y: 130 },
        ],
        y_offset: null,
      },
      relation: null,
      diagramKind: "class" as const,
      namingMode: "logical" as const,
      sourceNodeRect: src,
      targetNodeRect: tgt,
      parallelIndex: 0,
      parallelCount: 2,
      corridorIndex: 0,
      corridorCount: 1,
    });

    const placements = computeEdgeLabelPlacements(
      [
        makeEdge("e1", "关联关系甲"),
        makeEdge("e2", "关联关系乙"),
        makeEdge("e_empty", ""),
      ],
      [src, tgt, blocker]
    );

    const p1 = placements.get("e1");
    const p2 = placements.get("e2");
    assert.ok(p1);
    assert.ok(p2);
    // e1 必须避开正中 blocker，不能留在 (0.5, 0)
    assert.ok(p1.labelRatio !== 0.5 || p1.labelNormalOffset !== 0);
    // e2 必须与 e1 选出不同位置防叠字
    assert.ok(
      p1.labelRatio !== p2.labelRatio ||
        p1.labelNormalOffset !== p2.labelNormalOffset
    );
    // 空标签不分配
    assert.equal(placements.get("e_empty"), undefined);
  });

  it("computeDiagramContentBounds 计算可见节点与非时序边 waypoints 联合包围盒并忽略时序图边", () => {
    const emptyDiag = makeDiagram("diag-empty", "flowchart", "空图", "L1");
    assert.equal(computeDiagramContentBounds(emptyDiag), null);

    const makeNode = (
      id: string,
      x: number,
      y: number,
      w: number,
      h: number
    ): NodePresentation => ({
      id,
      element_id: null,
      node_type: "action",
      x,
      y,
      w,
      h,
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

    // 1. 仅节点无 waypoints 时等价于节点最小外接矩形
    const flowDiag = makeDiagram("diag-5854", "flowchart", "五重门禁", "L1");
    flowDiag.nodes.push(
      makeNode("n1", 100, 80, 160, 60),
      makeNode("n2", 120, 260, 140, 60)
    );
    assert.deepEqual(computeDiagramContentBounds(flowDiag), {
      x: 100,
      y: 80,
      width: 160,
      height: 240,
    });

    // 2. 非时序边包含左右外侧绕行走廊 waypoints 时，联合包围盒完整囊括所有控制点
    flowDiag.edges.push({
      id: "e-bypass-left",
      relation_id: null,
      kind: "control-flow",
      source_node_id: "n2",
      target_node_id: "n1",
      source_handle: null,
      target_handle: null,
      label: "否",
      source_label: null,
      target_label: null,
      style: "orthogonal",
      waypoints: [
        { x: 120, y: 290 },
        { x: -65, y: 290 },
        { x: -65, y: 110 },
        { x: 100, y: 110 },
      ],
      y_offset: null,
    });
    flowDiag.edges.push({
      id: "e-bypass-right",
      relation_id: null,
      kind: "control-flow",
      source_node_id: "n1",
      target_node_id: "n2",
      source_handle: null,
      target_handle: null,
      label: "汇总",
      source_label: null,
      target_label: null,
      style: "orthogonal",
      waypoints: [
        { x: 260, y: 110 },
        { x: 420, y: 110 },
        { x: 420, y: 360 },
        { x: 190, y: 360 },
      ],
      y_offset: null,
    });

    assert.deepEqual(computeDiagramContentBounds(flowDiag), {
      x: -65,
      y: 80,
      width: 485,
      height: 280,
    });

    // 3. liveNodes 实测尺寸/位置更新与隐藏节点过滤生效
    const boundsWithLive = computeDiagramContentBounds(flowDiag, [
      {
        id: "n1",
        position: { x: 100, y: 80 },
        measured: { width: 160, height: 60 },
      },
      {
        id: "n2",
        hidden: true,
        position: { x: 120, y: 260 },
        measured: { width: 140, height: 60 },
      },
    ]);
    // n2 隐藏后，连接 n2 的边亦不再拉大包围盒，仅剩 n1
    assert.deepEqual(boundsWithLive, {
      x: 100,
      y: 80,
      width: 160,
      height: 60,
    });

    // 4. 时序图忽略 edge.waypoints
    const seqDiag = makeDiagram("diag-seq", "sequence", "时序图", "L1");
    seqDiag.nodes.push(makeNode("l1", 50, 40, 120, 260));
    seqDiag.nodes.push(makeNode("l2", 260, 40, 120, 260));
    seqDiag.edges.push({
      ...flowDiag.edges[0],
      id: "e-seq",
      source_node_id: "l1",
      target_node_id: "l2",
      waypoints: [{ x: -200, y: 120 }, { x: 600, y: 120 }],
    });
    assert.deepEqual(computeDiagramContentBounds(seqDiag), {
      x: 50,
      y: 40,
      width: 330,
      height: 260,
    });
  });

  it("buildMatrixRowLinksMap 聚合需求关联的设计元素、图元所属图表与测试用例", () => {
    const clsDiag = makeDiagram("d-cls", "class", "领域类图", "L1");
    clsDiag.nodes.push({
      id: "n-cls",
      element_id: "el-order",
      node_type: "class",
      x: 0,
      y: 0,
      w: 180,
      h: 100,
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
    const reqDiag = makeDiagram("d-req", "requirement", "需求与测试图", "L2");
    reqDiag.nodes.push({
      id: "n-tc",
      element_id: "el-tc-1",
      node_type: "test-case",
      x: 200,
      y: 0,
      w: 180,
      h: 90,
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

    const project: ProjectDocument = {
      schema_version: 2,
      id: "proj-1",
      name: "TestProj",
      logical_name: "测试项目",
      description: "",
      next_seq: 10,
      source_documents: {},
      glossary: {},
      requirements: {
        "req-01": {
          id: "req-01",
          code: "REQ-01",
          category: "functional",
          priority: "P0",
          status: "confirmed",
          title: "订单创建与校验",
          description: "校验下单参数",
          source_clause_ids: [],
          acceptance_criteria: [
            {
              id: "ac-1",
              code: "AC-01",
              description: "非法金额返回错误",
              verified_by_element_ids: ["el-tc-1"],
              verified_by_relation_ids: [],
            },
          ],
          ooad: { objects: [], behaviors: [], attributes: [], metrics: [] },
        },
      },
      packages: [],
      elements: {
        "el-order": makeOrderElement(),
        "el-req-node": {
          ...makeOrderElement(),
          id: "el-req-node",
          kind: "requirement",
          name: "REQ-01",
          requirement_ids: ["req-01"],
        },
        "el-tc-1": {
          ...makeOrderElement(),
          id: "el-tc-1",
          kind: "test_case",
          name: "TC_OrderValidation",
          logical_name: "订单校验用例",
          requirement_ids: [],
        },
      },
      relations: {
        "rel-verify": {
          id: "rel-verify",
          kind: "verify",
          name: "«verify»",
          source_id: "el-tc-1",
          target_id: "el-req-node",
          source_end: {},
          target_end: {},
        },
      },
      diagrams: { "d-cls": clsDiag, "d-req": reqDiag },
      open_diagram_ids: ["d-cls"],
      journal: [],
    };

    const traceability: TraceabilityReport = {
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
        total_acceptance_criteria: 1,
        verified_acceptance_criteria: 1,
        ac_verification_rate: 1,
        code_landed_requirements: 0,
        code_partial_requirements: 0,
        code_landing_rate: 0,
      },
      rows: [
        {
          requirement_id: "req-01",
          code: "REQ-01",
          category: "functional",
          priority: "P0",
          status: "confirmed",
          title: "订单创建与校验",
          flow_elements: [],
          model_db_elements: [
            {
              element_id: "el-order",
              name: "Order",
              kind: "class",
              diagram_ids: ["d-cls"],
            },
          ],
          code_elements: [],
          code_status: "not_reversed",
          missing_ooad_members: [],
          ac_total: 1,
          ac_verified: 1,
          conclusion: "full_loop",
        },
      ],
    };

    const linksMap = buildMatrixRowLinksMap(project, traceability);
    assert.equal(linksMap["req-01"].designElements.length, 1);
    assert.equal(linksMap["req-01"].designElements[0].elementId, "el-order");
    assert.deepEqual(linksMap["req-01"].designElements[0].diagramIds, ["d-cls"]);
    assert.equal(linksMap["req-01"].testCases.length, 1);
    assert.equal(linksMap["req-01"].testCases[0].elementId, "el-tc-1");
    assert.deepEqual(linksMap["req-01"].testCases[0].diagramIds, ["d-req"]);
  });

  it("resolveEdgeMainLabel 对已在名称中的 guard 去重，并在 requirement 图补充构造型", () => {
    const dupLabel = resolveEdgeMainLabel({
      presentation: { label: "[老人应答无恙]", kind: "control-flow" },
      relation: {
        id: "rel-dup",
        kind: "control-flow",
        name: "[老人应答无恙]",
        logical_name: "[老人应答无恙]",
        guard: "老人应答无恙",
        source_id: "a",
        target_id: "b",
        source_end: {},
        target_end: {},
      },
      diagramKind: "activity",
      namingMode: "logical",
    });
    assert.equal(dupLabel, "[老人应答无恙]");

    const sysmlReqLabel = resolveEdgeMainLabel({
      presentation: { label: "", kind: "satisfy" },
      relation: {
        id: "rel-sat",
        kind: "satisfy",
        name: "",
        source_id: "a",
        target_id: "b",
        source_end: {},
        target_end: {},
      },
      diagramKind: "requirement",
      namingMode: "logical",
    });
    assert.equal(sysmlReqLabel, "«satisfy»");
  });

  it("computeBrowserTraceability 与 computeBrowserArchitectureGap 正确识别双空间落地率、未编码缺口、野生代码与契约偏离", () => {
    const doc: ProjectDocument = {
      schema_version: 2,
      id: "proj-dual",
      name: "DualSpace",
      description: "",
      next_seq: 100,
      source_documents: {},
      glossary: {},
      requirements: {
        "req-1": {
          id: "req-1",
          code: "FR-01",
          category: "functional",
          priority: "P0",
          status: "confirmed",
          title: "订单服务",
          description: "创建与取消订单",
          source_clause_ids: [],
          acceptance_criteria: [],
          ooad: { objects: [], behaviors: [], attributes: [], metrics: [] },
        },
        "req-2": {
          id: "req-2",
          code: "FR-02",
          category: "functional",
          priority: "P1",
          status: "confirmed",
          title: "优惠券服务",
          description: "核销优惠券",
          source_clause_ids: [],
          acceptance_criteria: [],
          ooad: { objects: [], behaviors: [], attributes: [], metrics: [] },
        },
      },
      packages: [
        {
          id: "pkg-des",
          name: "01_domain",
          logical_name: "正向设计",
          parent_id: null,
          layer: "design",
        },
        {
          id: "pkg-rev-root",
          name: "90_code_reality",
          logical_name: "代码现状",
          parent_id: null,
          layer: "reversed",
        },
        {
          id: "pkg-rev-order",
          name: "order",
          logical_name: "订单与交易域",
          parent_id: "pkg-rev-root",
          layer: "reversed",
        },
      ],
      elements: {
        "el-des-order": {
          id: "el-des-order",
          kind: "service",
          name: "OrderService",
          logical_name: "订单服务",
          package_id: "pkg-des",
          stereotypes: ["service"],
          description: "订单领域服务",
          attributes: [],
          operations: [
            {
              visibility: "public",
              name: "createOrder",
              params: [],
              return_type: "void",
            },
            {
              visibility: "public",
              name: "cancelOrder",
              params: [],
              return_type: "void",
            },
          ],
          columns: [],
          enum_literals: [],
          state_behaviors: null,
          requirement_ids: ["req-1"],
          origin: "design",
          realized_by_ids: ["el-rev-order"],
          tags: {},
          agent_added: false,
        },
        "el-des-coupon": {
          id: "el-des-coupon",
          kind: "service",
          name: "CouponService",
          logical_name: "优惠券服务",
          package_id: "pkg-des",
          stereotypes: ["service"],
          description: "待编码优惠券服务",
          attributes: [],
          operations: [
            {
              visibility: "public",
              name: "redeem",
              params: [],
              return_type: "void",
            },
          ],
          columns: [],
          enum_literals: [],
          state_behaviors: null,
          requirement_ids: ["req-2"],
          origin: "design",
          realized_by_ids: [],
          tags: {},
          agent_added: false,
        },
        "el-rev-order": {
          id: "el-rev-order",
          kind: "service",
          name: "OrderService",
          logical_name: "订单服务",
          package_id: "pkg-rev-order",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [
            {
              visibility: "public",
              name: "createOrder",
              params: [],
              return_type: "void",
            },
          ],
          columns: [],
          enum_literals: [],
          state_behaviors: null,
          requirement_ids: [],
          source_path: "com/demo/order/OrderService.java",
          origin: "reversed",
          tags: { domain: "order" },
          agent_added: false,
        },
        "el-rev-ctrl": {
          id: "el-rev-ctrl",
          kind: "class",
          name: "OrderController",
          logical_name: "订单控制器",
          package_id: "pkg-rev-order",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [
            {
              visibility: "public",
              name: "submit",
              params: [],
              return_type: "void",
              endpoint: "POST /api/orders/create",
            },
          ],
          columns: [],
          enum_literals: [],
          state_behaviors: null,
          requirement_ids: [],
          source_path: "com/demo/order/OrderController.java",
          origin: "reversed",
          tags: { domain: "order" },
          agent_added: false,
        },
      },
      relations: {},
      diagrams: {
        "diag-des": makeDiagram("diag-des", "class", "正向类图", "L1"),
      },
      open_diagram_ids: ["diag-des"],
      journal: [],
    };

    const trace = computeBrowserTraceability(doc);
    assert.equal(trace.metrics.code_landed_requirements, 1);
    assert.equal(trace.metrics.code_landing_rate, 0.5);
    const fr01 = trace.rows.find((r) => r.code === "FR-01");
    const fr02 = trace.rows.find((r) => r.code === "FR-02");
    assert.equal(fr01?.code_status, "landed");
    assert.deepEqual(
      fr01?.code_elements.map((e) => e.element_id),
      ["el-rev-order"]
    );
    assert.equal(fr02?.code_status, "unimplemented");

    const gap = computeBrowserArchitectureGap(doc);
    assert.equal(gap.summary.has_reversed_layer, true);
    assert.equal(gap.summary.design_codable_total, 2);
    assert.equal(gap.summary.design_realized_count, 1);
    assert.equal(gap.summary.design_unimplemented_count, 1);
    assert.equal(gap.summary.reversed_shadow_count, 1);
    assert.equal(gap.summary.design_drift_count, 1);
    assert.equal(gap.unimplemented_designs[0].design_element_id, "el-des-coupon");
    assert.equal(gap.shadow_code_items[0].reversed_element_id, "el-rev-ctrl");
    assert.deepEqual(gap.contract_drifts[0].missing_in_code, [
      "method:cancelOrder()",
    ]);

    const md = buildDesignContractMarkdown(doc, gap.unimplemented_designs[0]);
    assert.ok(md.includes("CouponService"));
    assert.ok(md.includes("FR-02"));
    assert.ok(md.includes("redeem()"));
  });

  it("buildNodeGapVisualMap 与 80_gap_views 辅助函数能精确识别 aligned/unimplemented/drift/shadow 与 hub 视觉态", () => {
    const doc: ProjectDocument = {
      schema_version: 2,
      id: "proj-gap-visual",
      name: "GapVisualDemo",
      description: "",
      next_seq: 1,
      source_documents: {},
      glossary: {},
      requirements: {},
      packages: [
        { id: "pkg-des", name: "domain", layer: "design" },
        { id: "pkg-gap", name: "80_gap_views", layer: "design" },
        { id: "pkg-rev-root", name: "90_code_reality", layer: "reversed" },
        {
          id: "pkg-rev-order",
          name: "order",
          parent_id: "pkg-rev-root",
          layer: "reversed",
        },
      ],
      elements: {
        "el-des-aligned": {
          id: "el-des-aligned",
          kind: "service",
          name: "PayService",
          package_id: "pkg-des",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [
            { visibility: "public", name: "pay", params: [], return_type: "void" },
          ],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          origin: "design",
          realized_by_ids: ["el-rev-aligned"],
          tags: {},
          agent_added: false,
        },
        "el-rev-aligned": {
          id: "el-rev-aligned",
          kind: "service",
          name: "PayServiceImpl",
          package_id: "pkg-rev-order",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [
            { visibility: "public", name: "pay", params: [], return_type: "void" },
          ],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          origin: "reversed",
          tags: { domain: "order" },
          agent_added: false,
        },
        "el-des-unimpl": {
          id: "el-des-unimpl",
          kind: "class",
          name: "CouponRule",
          package_id: "pkg-des",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          origin: "design",
          tags: {},
          agent_added: false,
        },
        "el-des-drift": {
          id: "el-des-drift",
          kind: "service",
          name: "OrderService",
          package_id: "pkg-des",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [
            { visibility: "public", name: "create", params: [], return_type: "void" },
            { visibility: "public", name: "cancel", params: [], return_type: "void" },
          ],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          origin: "design",
          realized_by_ids: ["el-rev-drift"],
          tags: {},
          agent_added: false,
        },
        "el-rev-drift": {
          id: "el-rev-drift",
          kind: "service",
          name: "OrderServiceImpl",
          package_id: "pkg-rev-order",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [
            { visibility: "public", name: "create", params: [], return_type: "void" },
            { visibility: "public", name: "archive", params: [], return_type: "void" },
          ],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          origin: "reversed",
          tags: { domain: "order" },
          agent_added: false,
        },
        "el-rev-shadow": {
          id: "el-rev-shadow",
          kind: "class",
          name: "OrderShadowHelper",
          package_id: "pkg-rev-order",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          origin: "reversed",
          tags: { domain: "order" },
          agent_added: false,
        },
        "el-hub-unimpl": {
          id: "el-hub-unimpl",
          kind: "note",
          name: "待编码缺口",
          package_id: "pkg-gap",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: { gap_role: "unimplemented_hub" },
          agent_added: false,
        },
        "el-hub-shadow": {
          id: "el-hub-shadow",
          kind: "component",
          name: "order 野生域",
          package_id: "pkg-gap",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: { gap_role: "shadow_hub", subdomain: "order" },
          agent_added: false,
        },
        "el-plain-note": {
          id: "el-plain-note",
          kind: "note",
          name: "普通注释",
          package_id: "pkg-des",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: {},
          agent_added: false,
        },
      },
      relations: {},
      diagrams: {
        "diag-des": {
          ...makeDiagram("diag-des", "class", "正向类图", "L1"),
          owner_package_id: "pkg-des",
          nodes: [
            {
              id: "n-des-1",
              element_id: "el-des-aligned",
              node_type: "service",
              x: 0,
              y: 0,
              w: 180,
              h: 90,
              pinned: false,
              view: {
                show_attributes: true,
                show_operations: true,
                hide_private: false,
                color_token: "",
                edge_style: "orthogonal",
                collapsed: false,
              },
            },
            {
              id: "n-des-2",
              element_id: "el-des-drift",
              node_type: "service",
              x: 220,
              y: 0,
              w: 180,
              h: 90,
              pinned: false,
              view: {
                show_attributes: true,
                show_operations: true,
                hide_private: false,
                color_token: "",
                edge_style: "orthogonal",
                collapsed: false,
              },
            },
          ],
        },
        "diag-rev-order": {
          ...makeDiagram("diag-rev-order", "class", "order 现状图", "L1"),
          owner_package_id: "pkg-rev-order",
          nodes: [
            {
              id: "n-rev-1",
              element_id: "el-rev-aligned",
              node_type: "service",
              x: 0,
              y: 0,
              w: 180,
              h: 90,
              pinned: false,
              view: {
                show_attributes: true,
                show_operations: true,
                hide_private: false,
                color_token: "",
                edge_style: "orthogonal",
                collapsed: false,
              },
            },
            {
              id: "n-rev-2",
              element_id: "el-rev-drift",
              node_type: "service",
              x: 220,
              y: 0,
              w: 180,
              h: 90,
              pinned: false,
              view: {
                show_attributes: true,
                show_operations: true,
                hide_private: false,
                color_token: "",
                edge_style: "orthogonal",
                collapsed: false,
              },
            },
          ],
        },
        "diag-gap-l0": {
          ...makeDiagram("diag-gap-l0", "class", "L0_设计与代码全景对照图", "L0"),
          owner_package_id: "pkg-gap",
        },
        "diag-gap-unimpl": {
          ...makeDiagram("diag-gap-unimpl", "class", "L1_未编码缺口清单", "L1"),
          owner_package_id: "pkg-gap",
        },
      },
      open_diagram_ids: ["diag-des"],
      journal: [],
    };

    assert.equal(isGapViewDiagram(doc, doc.diagrams["diag-gap-l0"]), true);
    assert.equal(isGapViewDiagram(doc, doc.diagrams["diag-des"]), false);
    assert.equal(findDefaultGapDiagramId(doc), "diag-gap-l0");

    const gap = computeBrowserArchitectureGap(doc);
    const map = buildNodeGapVisualMap(doc, gap);

    assert.equal(map["el-des-aligned"]?.status, "aligned");
    assert.equal(map["el-des-aligned"]?.counterpartDiagramId, "diag-rev-order");
    assert.equal(map["el-des-aligned"]?.counterpartElementId, "el-rev-aligned");

    assert.equal(map["el-rev-aligned"]?.status, "aligned");
    assert.equal(map["el-rev-aligned"]?.counterpartDiagramId, "diag-des");
    assert.equal(map["el-rev-aligned"]?.counterpartElementId, "el-des-aligned");

    assert.equal(map["el-des-unimpl"]?.status, "unimplemented");

    assert.equal(map["el-des-drift"]?.status, "drift");
    assert.deepEqual(map["el-des-drift"]?.missingItems, ["method:cancel()"]);
    assert.deepEqual(map["el-des-drift"]?.extraItems, ["method:archive()"]);
    assert.equal(map["el-des-drift"]?.counterpartDiagramId, "diag-rev-order");

    assert.equal(map["el-rev-drift"]?.status, "drift");
    assert.equal(map["el-rev-drift"]?.counterpartDiagramId, "diag-des");

    assert.equal(map["el-rev-shadow"]?.status, "shadow");
    assert.equal(map["el-rev-shadow"]?.subdomain, "order");

    assert.equal(map["el-hub-unimpl"]?.status, "unimplemented_hub");
    assert.equal(map["el-hub-unimpl"]?.counterpartDiagramId, "diag-gap-unimpl");

    assert.equal(map["el-hub-shadow"]?.status, "shadow_hub");
    assert.equal(map["el-hub-shadow"]?.subdomain, "order");
    assert.equal(map["el-hub-shadow"]?.counterpartDiagramId, "diag-rev-order");

    assert.equal(
      resolveNodeGapVisualInfo(doc, gap, doc.elements["el-plain-note"]).status,
      "none"
    );
  });

  it("isTreeHiddenPseudoElement 隐藏纯画布控制/辅助伪节点与差距汇总卡，保留真实建模元素", () => {
    const makeStubEl = (
      kind: SemanticElement["kind"],
      tags: Record<string, string> = {}
    ): SemanticElement => ({
      id: `el-${kind}`,
      kind,
      name: kind,
      stereotypes: [],
      description: "",
      attributes: [],
      operations: [],
      columns: [],
      enum_literals: [],
      requirement_ids: [],
      tags,
      agent_added: false,
    });

    const hiddenKinds: SemanticElement["kind"][] = [
      "initial_state",
      "final_state",
      "initial_node",
      "final_node",
      "fork_join",
      "decision",
      "choice_state",
      "combined_fragment",
      "system_boundary",
      "swimlane",
      "note",
      "text",
    ];
    for (const k of hiddenKinds) {
      assert.equal(isTreeHiddenPseudoElement(makeStubEl(k)), true, `kind=${k}`);
    }

    assert.equal(
      isTreeHiddenPseudoElement(makeStubEl("component", { gap_summary_node: "true" })),
      true
    );
    assert.equal(isTreeHiddenPseudoElement(makeStubEl("class")), false);
    assert.equal(isTreeHiddenPseudoElement(makeStubEl("service")), false);
    assert.equal(isTreeHiddenPseudoElement(makeStubEl("use_case")), false);
    assert.equal(isTreeHiddenPseudoElement(makeStubEl("table")), false);
  });

  it("buildNodeGapVisualMap 支持 aligned_code_pkg / drift_or_partial / aligned 且隔离图例与列头", () => {
    const doc: ProjectDocument = {
      id: "proj-gap-roles",
      name: "GapRoles",
      packages: [
        { id: "pkg-gap", name: "80_gap_views", parent_id: null, layer: "design" },
        { id: "pkg-rev", name: "90_code_reality", parent_id: null, layer: "reversed" },
        { id: "pkg-rev-auth", name: "auth", parent_id: "pkg-rev", layer: "reversed" },
      ],
      requirements: {},
      elements: {
        "el-legend": {
          id: "el-legend",
          kind: "component",
          name: "图例卡",
          package_id: "pkg-gap",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: { gap_summary_node: "true", gap_role: "legend" },
          agent_added: false,
        },
        "el-col-header": {
          id: "el-col-header",
          kind: "component",
          name: "列头",
          package_id: "pkg-gap",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: { gap_summary_node: "true", gap_role: "column_header" },
          agent_added: false,
        },
        "el-plain-text": {
          id: "el-plain-text",
          kind: "text",
          name: "文字标题",
          package_id: "pkg-gap",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: {},
          agent_added: false,
        },
        "el-aligned-pkg": {
          id: "el-aligned-pkg",
          kind: "component",
          name: "auth 代码包",
          package_id: "pkg-gap",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: {
            gap_summary_node: "true",
            gap_role: "aligned_code_pkg",
            subdomain: "auth",
          },
          agent_added: false,
        },
        "el-partial-card": {
          id: "el-partial-card",
          kind: "component",
          name: "订单模块",
          package_id: "pkg-gap",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: {
            gap_summary_node: "true",
            gap_role: "drift_or_partial",
            subdomain: "auth",
          },
          agent_added: false,
        },
        "el-aligned-card": {
          id: "el-aligned-card",
          kind: "component",
          name: "用户服务",
          package_id: "pkg-gap",
          stereotypes: [],
          description: "",
          attributes: [],
          operations: [],
          columns: [],
          enum_literals: [],
          requirement_ids: [],
          tags: {
            gap_summary_node: "true",
            gap_role: "aligned",
          },
          agent_added: false,
        },
      },
      relations: {},
      diagrams: {
        "diag-rev-auth": {
          ...makeDiagram("diag-rev-auth", "class", "auth 现状图", "L1"),
          owner_package_id: "pkg-rev-auth",
        },
      },
      open_diagram_ids: [],
      journal: [],
    };

    const gap = computeBrowserArchitectureGap(doc);
    const map = buildNodeGapVisualMap(doc, gap);

    assert.equal(map["el-legend"], undefined);
    assert.equal(map["el-col-header"], undefined);
    assert.equal(map["el-plain-text"], undefined);
    assert.equal(map["el-aligned-pkg"]?.status, "aligned");
    assert.equal(map["el-aligned-pkg"]?.counterpartDiagramId, "diag-rev-auth");
    assert.equal(map["el-partial-card"]?.status, "drift");
    assert.equal(map["el-aligned-card"]?.status, "aligned");
  });
});
