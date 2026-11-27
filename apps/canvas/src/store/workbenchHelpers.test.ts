import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  ALL_DIAGRAM_KINDS,
  BUILTIN_REQ_VIEW_ID,
  buildCreateDiagramOps,
  buildCreatePackageOps,
  buildDiagramBreadcrumbs,
  buildProjectExistingElementToDiagramOps,
  buildProvisionOoadMemberOp,
  buildQuickEditAddMemberOp,
  buildQuickEditRenameOps,
  buildRemoveNodePresentationOp,
  buildDeleteElementOp,
  buildToggleRequirementBindingOp,
  getDiagramKindMeta,
  getToolboxGroups,
  getValidRelationsForConnection,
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
});
