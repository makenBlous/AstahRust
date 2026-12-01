//! 全 16 种 `DiagramKind` 端到端建模、自动布局、SVG 导出与 Mermaid 导出集成测试矩阵。
//!
//! 构建一个覆盖 `DiagramKind::ALL` 全部 16 种图表的单一工程文档 [`ProjectDocument`]，
//! 依次验证：
//! 1. 模型覆盖全部 16 种图种且 `validate_invariants()` 100% 通过；
//! 2. 全图 `auto_layout_diagram` 成功且普通非容器/非生命线节点两两不相交；
//! 3. 全图 `export_svg` 成功且包含对应图种特征矢量标识与 XML 转义安全；
//! 4. 全图 `export_mermaid` 成功且输出合法 Mermaid 头部关键字与核心语法元素。

use astahrust_diagram::{auto_layout_diagram, export_mermaid, export_svg};
use astahrust_model::{
    AcceptanceCriterion, AttributeDef, ColumnDef, DiagramDocument, DiagramKind, DiagramLevel,
    EdgePresentation, EdgeRouteStyle, ErCardinality, ErDisplayMode, NodePresentation,
    OperationDef, PackageNode, ParameterDef, ProjectDocument, RelationEnd, RelationKind,
    RequirementCategory, RequirementPriority, RequirementSpec, RequirementStatus,
    SemanticElement, SemanticKind, SemanticRelation, StateBehaviors, Visibility,
};
use std::collections::BTreeSet;

/// 构造无语义绑定或带可选语义关系的边投影。
fn make_edge(
    id: &str,
    rel_id: Option<&str>,
    kind: RelationKind,
    src: &str,
    tgt: &str,
    label: &str,
) -> EdgePresentation {
    EdgePresentation {
        id: id.to_string(),
        relation_id: rel_id.map(str::to_string),
        kind,
        source_node_id: src.to_string(),
        target_node_id: tgt.to_string(),
        label: label.to_string(),
        style: EdgeRouteStyle::Orthogonal,
        waypoints: Vec::new(),
        y_offset: None,
        source_label: None,
        target_label: None,
        source_handle: None,
        target_handle: None,
    }
}

/// 构造语义关系并写入项目仓库。
fn add_rel(
    doc: &mut ProjectDocument,
    id: &str,
    kind: RelationKind,
    name: &str,
    src: &str,
    tgt: &str,
    stereotype: Option<&str>,
) {
    doc.relations.insert(
        id.to_string(),
        SemanticRelation {
            id: id.to_string(),
            kind,
            name: name.to_string(),
            logical_name: None,
            source_id: src.to_string(),
            target_id: tgt.to_string(),
            stereotype: stereotype.map(str::to_string),
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );
}

/// 判断节点在布局重叠检查中是否属于可包裹子节点的容器或生命线轨道。
fn is_container_or_lifeline(
    doc: &ProjectDocument,
    diag: &DiagramDocument,
    node: &NodePresentation,
    parent_ids: &BTreeSet<&str>,
) -> bool {
    let kind = node
        .element_id
        .as_deref()
        .and_then(|eid| doc.elements.get(eid))
        .map(|el| el.kind);
    matches!(
        kind,
        Some(
            SemanticKind::SystemBoundary
                | SemanticKind::Swimlane
                | SemanticKind::CombinedFragment
                | SemanticKind::Lifeline
        )
    ) || (diag.kind == DiagramKind::Sequence && kind == Some(SemanticKind::Actor))
        || parent_ids.contains(node.id.as_str())
}

/// 断言传入节点列表两两矩形不相交。
fn assert_pairwise_disjoint(diagram_id: &str, nodes: &[&NodePresentation]) {
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            let a = nodes[i];
            let b = nodes[j];
            let overlap_x = a.x < b.x + b.w && a.x + a.w > b.x;
            let overlap_y = a.y < b.y + b.h && a.y + a.h > b.y;
            assert!(
                !(overlap_x && overlap_y),
                "图表 `{diagram_id}` 节点 `{}` ({:.1},{:.1},{:.1},{:.1}) 与 `{}` ({:.1},{:.1},{:.1},{:.1}) 发生重叠",
                a.id, a.x, a.y, a.w, a.h, b.id, b.x, b.y, b.w, b.h
            );
        }
    }
}

/// 构建覆盖全部 16 种 `DiagramKind` 的完整电商订单系统测试工程。
fn build_full_sixteen_project() -> ProjectDocument {
    let mut doc = ProjectDocument::new(
        "proj_all16",
        "全16图种端到端验证工程",
        "覆盖 UML、SysML、DFD、ER、Flowchart、MindMap、Timing 与 Traceability Matrix",
    );

    // =========================================================================
    // 包与一等公民需求基线
    // =========================================================================
    doc.packages.push(PackageNode {
        id: "pkg_core".into(),
        name: "order-domain".into(),
        logical_name: None,
        parent_id: None,
        language: None,
        module_root: None,
        layer: None,
    });
    doc.packages.push(PackageNode {
        id: "pkg_infra".into(),
        name: "order-infra".into(),
        logical_name: None,
        parent_id: Some("pkg_core".into()),
        language: None,
        module_root: None,
        layer: None,
    });

    doc.requirements.insert(
        "req_order_submit".into(),
        RequirementSpec {
            id: "req_order_submit".into(),
            code: "FR-01".into(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "订单提交与库存扣减".into(),
            description: "用户下单时校验库存并生成持久化订单记录".into(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: Vec::new(),
            acceptance_criteria: vec![AcceptanceCriterion {
                id: "ac_01".into(),
                code: "AC-01".into(),
                description: "订单提交成功后扣减库存并写入订单表".into(),
                verified_by_element_ids: vec!["el_tc_submit".into()],
                verified_by_relation_ids: Vec::new(),
            }],
            ooad: Default::default(),
            stakeholder: Some("买家".into()),
        },
    );
    doc.requirements.insert(
        "req_pay_timeout".into(),
        RequirementSpec {
            id: "req_pay_timeout".into(),
            code: "BR-01".into(),
            category: RequirementCategory::BusinessRule,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "超时未支付自动关闭".into(),
            description: "订单超过 15 分钟未完成支付自动关闭并释放库存".into(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: Vec::new(),
            acceptance_criteria: Vec::new(),
            ooad: Default::default(),
            stakeholder: Some("风控运营".into()),
        },
    );

    // =========================================================================
    // 1. Class Diagram（类、接口、抽象类、枚举、包 + 泛化、实现、聚合、组合、单向关联）
    // =========================================================================
    let mut el_base = SemanticElement::minimal("el_cls_base", SemanticKind::AbstractClass, "AbstractEntity");
    el_base.package_id = Some("pkg_core".into());
    el_base.attributes.push(AttributeDef {
        visibility: Visibility::Protected,
        name: "id".into(),
        logical_name: None,
        data_type: "UUID".into(),
        multiplicity: None,
        default_value: None,
    });

    let mut el_iface = SemanticElement::minimal("el_cls_repo", SemanticKind::Interface, "OrderRepository");
    el_iface.package_id = Some("pkg_core".into());
    el_iface.operations.push(OperationDef {
        visibility: Visibility::Public,
        name: "save".into(),
        logical_name: None,
        params: vec![ParameterDef {
            name: "order".into(),
            data_type: "Order".into(),
        }],
        return_type: "Result<()>".into(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    });

    let mut el_order = SemanticElement::minimal("el_cls_order", SemanticKind::Class, "Order");
    el_order.package_id = Some("pkg_core".into());
    el_order.requirement_ids.push("req_order_submit".into());
    el_order.attributes.push(AttributeDef {
        visibility: Visibility::Private,
        name: "status".into(),
        logical_name: None,
        data_type: "OrderStatus".into(),
        multiplicity: None,
        default_value: None,
    });
    el_order.operations.push(OperationDef {
        visibility: Visibility::Public,
        name: "place".into(),
        logical_name: None,
        params: Vec::new(),
        return_type: "bool".into(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    });

    let el_item = SemanticElement::minimal("el_cls_item", SemanticKind::Class, "OrderLineItem");
    let el_catalog = SemanticElement::minimal("el_cls_catalog", SemanticKind::Class, "ProductCatalog");
    let mut el_status = SemanticElement::minimal("el_cls_status", SemanticKind::Enum, "OrderStatus");
    el_status.enum_literals = vec!["Created".into(), "Paid".into(), "Closed".into()];
    let el_pkg_box = SemanticElement::minimal("el_cls_pkg", SemanticKind::SystemBoundary, "«package» order-domain");

    for el in [el_base, el_iface, el_order, el_item, el_catalog, el_status, el_pkg_box] {
        doc.elements.insert(el.id.clone(), el);
    }
    add_rel(&mut doc, "rel_cls_gen", RelationKind::Generalization, "", "el_cls_order", "el_cls_base", None);
    add_rel(&mut doc, "rel_cls_real", RelationKind::Realization, "", "el_cls_order", "el_cls_repo", None);
    add_rel(&mut doc, "rel_cls_comp", RelationKind::Composition, "contains", "el_cls_order", "el_cls_item", None);
    add_rel(&mut doc, "rel_cls_agg", RelationKind::Aggregation, "refs", "el_cls_catalog", "el_cls_item", None);
    add_rel(&mut doc, "rel_cls_assoc", RelationKind::Association, "usesStatus", "el_cls_order", "el_cls_status", None);

    let mut d_class = DiagramDocument::empty("diag_01_class", DiagramKind::Class, "领域类图", DiagramLevel::L1);
    d_class.owner_package_id = Some("pkg_core".into());
    let mut nc_order = NodePresentation::for_element("nc_order", "el_cls_order", "class", 0.0, 0.0);
    nc_order.parent_node_id = Some("nc_pkg".into());
    let mut nc_item = NodePresentation::for_element("nc_item", "el_cls_item", "class", 0.0, 0.0);
    nc_item.parent_node_id = Some("nc_pkg".into());
    d_class.nodes = vec![
        NodePresentation::for_element("nc_pkg", "el_cls_pkg", "system_boundary", 0.0, 0.0),
        NodePresentation::for_element("nc_base", "el_cls_base", "abstract_class", 0.0, 0.0),
        NodePresentation::for_element("nc_repo", "el_cls_repo", "interface", 0.0, 0.0),
        nc_order,
        nc_item,
        NodePresentation::for_element("nc_cat", "el_cls_catalog", "class", 0.0, 0.0),
        NodePresentation::for_element("nc_stat", "el_cls_status", "enum", 0.0, 0.0),
    ];
    d_class.edges = vec![
        make_edge("ec_gen", Some("rel_cls_gen"), RelationKind::Generalization, "nc_order", "nc_base", ""),
        make_edge("ec_real", Some("rel_cls_real"), RelationKind::Realization, "nc_order", "nc_repo", ""),
        make_edge("ec_comp", Some("rel_cls_comp"), RelationKind::Composition, "nc_order", "nc_item", "1..*"),
        make_edge("ec_agg", Some("rel_cls_agg"), RelationKind::Aggregation, "nc_cat", "nc_item", "0..*"),
        make_edge("ec_assoc", Some("rel_cls_assoc"), RelationKind::Association, "nc_order", "nc_stat", "status"),
    ];
    doc.diagrams.insert(d_class.id.clone(), d_class);

    // =========================================================================
    // 2. UseCase Diagram（参与者、系统边界、多用例 + 关联、include、extend、泛化）
    // =========================================================================
    for (id, kind, name) in [
        ("el_uc_actor", SemanticKind::Actor, "普通买家"),
        ("el_uc_vip", SemanticKind::Actor, "VIP会员"),
        ("el_uc_bnd", SemanticKind::SystemBoundary, "在线订单系统"),
        ("el_uc_place", SemanticKind::UseCase, "提交订单"),
        ("el_uc_auth", SemanticKind::UseCase, "校验登录态"),
        ("el_uc_coupon", SemanticKind::UseCase, "核销优惠券"),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    add_rel(&mut doc, "rel_uc_gen", RelationKind::Generalization, "", "el_uc_vip", "el_uc_actor", None);
    add_rel(&mut doc, "rel_uc_assoc", RelationKind::Association, "", "el_uc_actor", "el_uc_place", None);
    add_rel(&mut doc, "rel_uc_inc", RelationKind::Include, "", "el_uc_place", "el_uc_auth", None);
    add_rel(&mut doc, "rel_uc_ext", RelationKind::Extend, "", "el_uc_coupon", "el_uc_place", None);

    let mut d_uc = DiagramDocument::empty("diag_02_uc", DiagramKind::UseCase, "用例图", DiagramLevel::L0);
    let mut nu_place = NodePresentation::for_element("nu_place", "el_uc_place", "use_case", 0.0, 0.0);
    nu_place.parent_node_id = Some("nu_bnd".into());
    let mut nu_auth = NodePresentation::for_element("nu_auth", "el_uc_auth", "use_case", 0.0, 0.0);
    nu_auth.parent_node_id = Some("nu_bnd".into());
    let mut nu_coupon = NodePresentation::for_element("nu_coupon", "el_uc_coupon", "use_case", 0.0, 0.0);
    nu_coupon.parent_node_id = Some("nu_bnd".into());
    d_uc.nodes = vec![
        NodePresentation::for_element("nu_bnd", "el_uc_bnd", "system_boundary", 0.0, 0.0),
        NodePresentation::for_element("nu_act", "el_uc_actor", "actor", 0.0, 0.0),
        NodePresentation::for_element("nu_vip", "el_uc_vip", "actor", 0.0, 0.0),
        nu_place,
        nu_auth,
        nu_coupon,
    ];
    d_uc.edges = vec![
        make_edge("eu_gen", Some("rel_uc_gen"), RelationKind::Generalization, "nu_vip", "nu_act", ""),
        make_edge("eu_assoc", Some("rel_uc_assoc"), RelationKind::Association, "nu_act", "nu_place", ""),
        make_edge("eu_inc", Some("rel_uc_inc"), RelationKind::Include, "nu_place", "nu_auth", ""),
        make_edge("eu_ext", Some("rel_uc_ext"), RelationKind::Extend, "nu_coupon", "nu_place", ""),
    ];
    doc.diagrams.insert(d_uc.id.clone(), d_uc);

    // =========================================================================
    // 3. Sequence Diagram（多生命线、CombinedFragment + 同步/自调用/嵌套/返回/创建/销毁）
    // =========================================================================
    for (id, kind, name) in [
        ("el_seq_cli", SemanticKind::Lifeline, "WebClient"),
        ("el_seq_gw", SemanticKind::Lifeline, "OrderGateway"),
        ("el_seq_svc", SemanticKind::Lifeline, "OrderService"),
        ("el_seq_tmp", SemanticKind::Lifeline, "TempSession"),
        ("el_seq_cf", SemanticKind::CombinedFragment, "alt"),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    add_rel(&mut doc, "rel_seq_create", RelationKind::AsyncMessage, "newSession()", "el_seq_gw", "el_seq_tmp", Some("create"));
    add_rel(&mut doc, "rel_seq_destroy", RelationKind::AsyncMessage, "close()", "el_seq_gw", "el_seq_tmp", Some("destroy"));

    let mut d_seq = DiagramDocument::empty("diag_03_seq", DiagramKind::Sequence, "下单时序图", DiagramLevel::L1);
    let mut ns_cf = NodePresentation::for_element("ns_cf", "el_seq_cf", "combined_fragment", 0.0, 0.0);
    ns_cf.custom_guard = Some("validOrder".into());
    ns_cf.custom_else = Some("rejected".into());
    d_seq.nodes = vec![
        NodePresentation::for_element("ns_cli", "el_seq_cli", "lifeline", 0.0, 0.0),
        NodePresentation::for_element("ns_gw", "el_seq_gw", "lifeline", 0.0, 0.0),
        NodePresentation::for_element("ns_svc", "el_seq_svc", "lifeline", 0.0, 0.0),
        NodePresentation::for_element("ns_tmp", "el_seq_tmp", "lifeline", 0.0, 0.0),
        ns_cf,
    ];
    d_seq.edges = vec![
        make_edge("es_1", None, RelationKind::SyncMessage, "ns_cli", "ns_gw", "submitOrder()"),
        make_edge("es_2", None, RelationKind::SyncMessage, "ns_gw", "ns_gw", "verifyCsrf()"),
        make_edge("es_3", Some("rel_seq_create"), RelationKind::AsyncMessage, "ns_gw", "ns_tmp", "newSession()"),
        make_edge("es_4", None, RelationKind::SyncMessage, "ns_gw", "ns_svc", "createOrder()"),
        make_edge("es_5", None, RelationKind::ReturnMessage, "ns_svc", "ns_gw", "orderId"),
        make_edge("es_6", Some("rel_seq_destroy"), RelationKind::AsyncMessage, "ns_gw", "ns_tmp", "close()"),
        make_edge("es_7", None, RelationKind::ReturnMessage, "ns_gw", "ns_cli", "receipt"),
    ];
    doc.diagrams.insert(d_seq.id.clone(), d_seq);

    // =========================================================================
    // 4. Communication Diagram（协作对象生命线/参与者 + 双向消息链）
    // =========================================================================
    for (id, kind, name) in [
        ("el_com_actor", SemanticKind::Actor, "Buyer"),
        ("el_com_ctrl", SemanticKind::Lifeline, ":OrderController"),
        ("el_com_inv", SemanticKind::Lifeline, ":InventoryService"),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    let mut d_com = DiagramDocument::empty("diag_04_comm", DiagramKind::Communication, "下单通信图", DiagramLevel::L1);
    d_com.nodes = vec![
        NodePresentation::for_element("ncm_act", "el_com_actor", "actor", 0.0, 0.0),
        NodePresentation::for_element("ncm_ctrl", "el_com_ctrl", "lifeline", 0.0, 0.0),
        NodePresentation::for_element("ncm_inv", "el_com_inv", "lifeline", 0.0, 0.0),
    ];
    d_com.edges = vec![
        make_edge("ecm_1", None, RelationKind::SyncMessage, "ncm_act", "ncm_ctrl", "1: placeOrder"),
        make_edge("ecm_2", None, RelationKind::SyncMessage, "ncm_ctrl", "ncm_inv", "1.1: lockStock"),
        make_edge("ecm_3", None, RelationKind::ReturnMessage, "ncm_inv", "ncm_ctrl", "1.2: locked"),
    ];
    doc.diagrams.insert(d_com.id.clone(), d_com);

    // =========================================================================
    // 5. Activity Diagram（泳道、InitialNode、Action、Decision、ForkJoin、ObjectNode、FinalNode）
    // =========================================================================
    for (id, kind, name) in [
        ("el_act_lane", SemanticKind::Swimlane, "订单履约泳道"),
        ("el_act_init", SemanticKind::InitialNode, ""),
        ("el_act_check", SemanticKind::Action, "校验库存"),
        ("el_act_dec", SemanticKind::Decision, "库存充足?"),
        ("el_act_fork", SemanticKind::ForkJoin, ""),
        ("el_act_obj", SemanticKind::ObjectNode, "OrderDTO"),
        ("el_act_end", SemanticKind::FinalNode, ""),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    let mut d_act = DiagramDocument::empty("diag_05_act", DiagramKind::Activity, "履约活动图", DiagramLevel::L1);
    let mut na_init = NodePresentation::for_element("na_init", "el_act_init", "initial_node", 0.0, 0.0);
    na_init.parent_node_id = Some("na_lane".into());
    let mut na_chk = NodePresentation::for_element("na_chk", "el_act_check", "action", 0.0, 0.0);
    na_chk.parent_node_id = Some("na_lane".into());
    let mut na_dec = NodePresentation::for_element("na_dec", "el_act_dec", "decision", 0.0, 0.0);
    na_dec.parent_node_id = Some("na_lane".into());
    let mut na_fork = NodePresentation::for_element("na_fork", "el_act_fork", "fork_join", 0.0, 0.0);
    na_fork.parent_node_id = Some("na_lane".into());
    let mut na_obj = NodePresentation::for_element("na_obj", "el_act_obj", "object_node", 0.0, 0.0);
    na_obj.parent_node_id = Some("na_lane".into());
    let mut na_end = NodePresentation::for_element("na_end", "el_act_end", "final_node", 0.0, 0.0);
    na_end.parent_node_id = Some("na_lane".into());
    d_act.nodes = vec![
        NodePresentation::for_element("na_lane", "el_act_lane", "swimlane", 0.0, 0.0),
        na_init,
        na_chk,
        na_dec,
        na_fork,
        na_obj,
        na_end,
    ];
    d_act.edges = vec![
        make_edge("ea_1", None, RelationKind::ControlFlow, "na_init", "na_chk", ""),
        make_edge("ea_2", None, RelationKind::ControlFlow, "na_chk", "na_dec", ""),
        make_edge("ea_3", None, RelationKind::ControlFlow, "na_dec", "na_fork", "[是]"),
        make_edge("ea_4", None, RelationKind::DataFlow, "na_chk", "na_obj", "输出DTO"),
        make_edge("ea_5", None, RelationKind::ControlFlow, "na_fork", "na_end", ""),
        make_edge("ea_6", None, RelationKind::ControlFlow, "na_dec", "na_end", "[否]"),
    ];
    doc.diagrams.insert(d_act.id.clone(), d_act);

    // =========================================================================
    // 6. Flowchart Diagram（开始、处理动作、判断菱形、I/O、文档、终止 + 实线/虚线）
    // =========================================================================
    for (id, kind, name) in [
        ("el_fc_start", SemanticKind::InitialNode, "开始"),
        ("el_fc_io", SemanticKind::ExternalEntity, "输入订单参数"),
        ("el_fc_proc", SemanticKind::Action, "计算优惠与税费"),
        ("el_fc_dec", SemanticKind::Decision, "金额有效?"),
        ("el_fc_doc", SemanticKind::Note, "生成电子凭据文档"),
        ("el_fc_end", SemanticKind::FinalNode, "结束"),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    let mut d_fc = DiagramDocument::empty("diag_06_fc", DiagramKind::Flowchart, "计价流程图", DiagramLevel::L1);
    d_fc.nodes = vec![
        NodePresentation::for_element("nf_start", "el_fc_start", "initial_node", 0.0, 0.0),
        NodePresentation::for_element("nf_io", "el_fc_io", "external_entity", 0.0, 0.0),
        NodePresentation::for_element("nf_proc", "el_fc_proc", "action", 0.0, 0.0),
        NodePresentation::for_element("nf_dec", "el_fc_dec", "decision", 0.0, 0.0),
        NodePresentation::for_element("nf_doc", "el_fc_doc", "note", 0.0, 0.0),
        NodePresentation::for_element("nf_end", "el_fc_end", "final_node", 0.0, 0.0),
    ];
    d_fc.edges = vec![
        make_edge("ef_1", None, RelationKind::ControlFlow, "nf_start", "nf_io", ""),
        make_edge("ef_2", None, RelationKind::ControlFlow, "nf_io", "nf_proc", ""),
        make_edge("ef_3", None, RelationKind::ControlFlow, "nf_proc", "nf_dec", ""),
        make_edge("ef_4", None, RelationKind::NoteLink, "nf_proc", "nf_doc", "归档"),
        make_edge("ef_5", None, RelationKind::ControlFlow, "nf_dec", "nf_end", "是"),
    ];
    doc.diagrams.insert(d_fc.id.clone(), d_fc);

    // =========================================================================
    // 7. StateMachine Diagram（InitialState、State含entry/do/exit、ChoiceState、FinalState + 转换与自环）
    // =========================================================================
    let mut el_sm_pending = SemanticElement::minimal("el_sm_pend", SemanticKind::State, "PendingPay");
    el_sm_pending.state_behaviors = Some(StateBehaviors {
        entry: Some("startTimer()".into()),
        do_activity: Some("waitPayment()".into()),
        exit: Some("stopTimer()".into()),
    });
    let mut el_sm_paid = SemanticElement::minimal("el_sm_paid", SemanticKind::State, "Paid");
    el_sm_paid.state_behaviors = Some(StateBehaviors {
        entry: Some("emitPaidEvent()".into()),
        do_activity: None,
        exit: None,
    });
    for (id, kind, name) in [
        ("el_sm_init", SemanticKind::InitialState, ""),
        ("el_sm_choice", SemanticKind::ChoiceState, ""),
        ("el_sm_end", SemanticKind::FinalState, ""),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    doc.elements.insert(el_sm_pending.id.clone(), el_sm_pending);
    doc.elements.insert(el_sm_paid.id.clone(), el_sm_paid);

    doc.relations.insert(
        "rel_sm_guard".into(),
        SemanticRelation {
            id: "rel_sm_guard".into(),
            kind: RelationKind::Transition,
            name: "payCallback".into(),
            logical_name: None,
            source_id: "el_sm_choice".into(),
            target_id: "el_sm_paid".into(),
            stereotype: None,
            guard: Some("amountOk".into()),
            effect: Some("confirmOrder()".into()),
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );

    let mut d_sm = DiagramDocument::empty("diag_07_sm", DiagramKind::StateMachine, "订单状态机", DiagramLevel::L2);
    d_sm.nodes = vec![
        NodePresentation::for_element("nsm_init", "el_sm_init", "initial_state", 0.0, 0.0),
        NodePresentation::for_element("nsm_pend", "el_sm_pend", "state", 0.0, 0.0),
        NodePresentation::for_element("nsm_chk", "el_sm_choice", "choice_state", 0.0, 0.0),
        NodePresentation::for_element("nsm_paid", "el_sm_paid", "state", 0.0, 0.0),
        NodePresentation::for_element("nsm_end", "el_sm_end", "final_state", 0.0, 0.0),
    ];
    d_sm.edges = vec![
        make_edge("esm_1", None, RelationKind::Transition, "nsm_init", "nsm_pend", "create"),
        make_edge("esm_self", None, RelationKind::Transition, "nsm_pend", "nsm_pend", "refreshToken"),
        make_edge("esm_2", None, RelationKind::Transition, "nsm_pend", "nsm_chk", "notify"),
        make_edge("esm_3", Some("rel_sm_guard"), RelationKind::Transition, "nsm_chk", "nsm_paid", ""),
        make_edge("esm_4", None, RelationKind::Transition, "nsm_paid", "nsm_end", "finish"),
    ];
    doc.diagrams.insert(d_sm.id.clone(), d_sm);

    // =========================================================================
    // 8. Component Diagram（组件、接口、端口、制品 + 实现与依赖）
    // =========================================================================
    let mut el_cmp_order = SemanticElement::minimal("el_cmp_order", SemanticKind::Component, "OrderEngine");
    el_cmp_order.requirement_ids.push("req_order_submit".into());
    for (id, kind, name) in [
        ("el_cmp_iface", SemanticKind::Interface, "IOrderApi"),
        ("el_cmp_port", SemanticKind::Port, "HttpPort"),
        ("el_cmp_art", SemanticKind::Artifact, "order-engine.jar"),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    doc.elements.insert(el_cmp_order.id.clone(), el_cmp_order);

    let mut d_cmp = DiagramDocument::empty("diag_08_cmp", DiagramKind::Component, "组件架构图", DiagramLevel::L1);
    d_cmp.nodes = vec![
        NodePresentation::for_element("ncmp_ord", "el_cmp_order", "component", 0.0, 0.0),
        NodePresentation::for_element("ncmp_ifc", "el_cmp_iface", "interface", 0.0, 0.0),
        NodePresentation::for_element("ncmp_prt", "el_cmp_port", "port", 0.0, 0.0),
        NodePresentation::for_element("ncmp_art", "el_cmp_art", "artifact", 0.0, 0.0),
    ];
    d_cmp.edges = vec![
        make_edge("ecmp_1", None, RelationKind::Realization, "provides", "ncmp_ord", "ncmp_ifc"),
        make_edge("ecmp_2", None, RelationKind::Association, "exposes", "ncmp_ord", "ncmp_prt"),
        make_edge("ecmp_3", None, RelationKind::Dependency, "packagedIn", "ncmp_ord", "ncmp_art"),
    ];
    // 修正 label 参数位置
    d_cmp.edges[0].source_node_id = "ncmp_ord".into();
    d_cmp.edges[0].target_node_id = "ncmp_ifc".into();
    d_cmp.edges[0].label = "provides".into();
    d_cmp.edges[1].source_node_id = "ncmp_ord".into();
    d_cmp.edges[1].target_node_id = "ncmp_prt".into();
    d_cmp.edges[1].label = "exposes".into();
    d_cmp.edges[2].source_node_id = "ncmp_ord".into();
    d_cmp.edges[2].target_node_id = "ncmp_art".into();
    d_cmp.edges[2].label = "packagedIn".into();
    doc.diagrams.insert(d_cmp.id.clone(), d_cmp);

    // =========================================================================
    // 9. Deployment Diagram（3D部署节点包含组件与制品 + 通信路径与 «deploy» 依赖）
    // =========================================================================
    let mut el_dep_app = SemanticElement::minimal("el_dep_app", SemanticKind::Node, "AppClusterNode");
    el_dep_app.stereotypes = vec!["executionEnvironment".into()];
    let mut el_dep_db = SemanticElement::minimal("el_dep_db", SemanticKind::Node, "PostgresPrimary");
    el_dep_db.stereotypes = vec!["device".into()];
    let el_dep_cmp = SemanticElement::minimal("el_dep_cmp", SemanticKind::Component, "OrderWorker");
    let el_dep_art = SemanticElement::minimal("el_dep_art", SemanticKind::Artifact, "order-worker.bin");
    for el in [el_dep_app, el_dep_db, el_dep_cmp, el_dep_art] {
        doc.elements.insert(el.id.clone(), el);
    }
    add_rel(&mut doc, "rel_dep_deploy", RelationKind::Dependency, "", "el_dep_art", "el_dep_app", Some("deploy"));

    let mut d_dep = DiagramDocument::empty("diag_09_dep", DiagramKind::Deployment, "部署拓扑图", DiagramLevel::L2);
    let mut nd_cmp = NodePresentation::for_element("nd_cmp", "el_dep_cmp", "component", 0.0, 0.0);
    nd_cmp.parent_node_id = Some("nd_app".into());
    let mut nd_art = NodePresentation::for_element("nd_art", "el_dep_art", "artifact", 0.0, 0.0);
    nd_art.parent_node_id = Some("nd_app".into());
    d_dep.nodes = vec![
        NodePresentation::for_element("nd_app", "el_dep_app", "node", 0.0, 0.0),
        nd_cmp,
        nd_art,
        NodePresentation::for_element("nd_db", "el_dep_db", "node", 0.0, 0.0),
    ];
    d_dep.edges = vec![
        make_edge("edp_1", Some("rel_dep_deploy"), RelationKind::Dependency, "nd_art", "nd_cmp", ""),
        make_edge("edp_2", None, RelationKind::Association, "nd_cmp", "nd_db", "TCP/5432"),
    ];
    doc.diagrams.insert(d_dep.id.clone(), d_dep);

    // =========================================================================
    // 10. CompositeStructure Diagram（结构化类、内部部件、端口 + 连接器与依赖）
    // =========================================================================
    for (id, kind, name) in [
        ("el_cs_whole", SemanticKind::Class, "OrderProcessor"),
        ("el_cs_part1", SemanticKind::ValueObject, "validator: RuleValidator"),
        ("el_cs_part2", SemanticKind::Service, "pricer: PricingEngine"),
        ("el_cs_port", SemanticKind::Port, "inPort"),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    let mut d_cs = DiagramDocument::empty("diag_10_cs", DiagramKind::CompositeStructure, "复合结构图", DiagramLevel::L1);
    let mut ncs_p1 = NodePresentation::for_element("ncs_p1", "el_cs_part1", "value_object", 0.0, 0.0);
    ncs_p1.parent_node_id = Some("ncs_whole".into());
    let mut ncs_p2 = NodePresentation::for_element("ncs_p2", "el_cs_part2", "service", 0.0, 0.0);
    ncs_p2.parent_node_id = Some("ncs_whole".into());
    let mut ncs_port = NodePresentation::for_element("ncs_port", "el_cs_port", "port", 0.0, 0.0);
    ncs_port.parent_node_id = Some("ncs_whole".into());
    d_cs.nodes = vec![
        NodePresentation::for_element("ncs_whole", "el_cs_whole", "class", 0.0, 0.0),
        ncs_port,
        ncs_p1,
        ncs_p2,
    ];
    d_cs.edges = vec![
        make_edge("ecs_1", None, RelationKind::Association, "ncs_port", "ncs_p1", "delegate"),
        make_edge("ecs_2", None, RelationKind::Dependency, "ncs_p1", "ncs_p2", "quote"),
    ];
    doc.diagrams.insert(d_cs.id.clone(), d_cs);

    // =========================================================================
    // 11. Requirement Diagram（需求块、测试用例、领域类 + derive/satisfy/verify/trace）
    // =========================================================================
    let mut el_rq_main = SemanticElement::minimal("el_rq_main", SemanticKind::Requirement, "订单提交与库存扣减");
    el_rq_main.code = Some("FR-01".into());
    el_rq_main.requirement_ids.push("req_order_submit".into());
    let mut el_rq_sub = SemanticElement::minimal("el_rq_sub", SemanticKind::Requirement, "超时未支付自动关闭");
    el_rq_sub.code = Some("BR-01".into());
    el_rq_sub.requirement_ids.push("req_pay_timeout".into());
    let mut el_tc_submit = SemanticElement::minimal("el_tc_submit", SemanticKind::TestCase, "test_submit_order_ok");
    el_tc_submit.code = Some("TC-01".into());
    el_tc_submit.requirement_ids.push("req_order_submit".into());
    for el in [el_rq_main, el_rq_sub, el_tc_submit] {
        doc.elements.insert(el.id.clone(), el);
    }
    add_rel(&mut doc, "rel_rq_drv", RelationKind::Derive, "", "el_rq_sub", "el_rq_main", None);
    add_rel(&mut doc, "rel_rq_sat", RelationKind::Satisfy, "", "el_cls_order", "el_rq_main", None);
    add_rel(&mut doc, "rel_rq_ver", RelationKind::Verify, "", "el_tc_submit", "el_rq_main", None);
    add_rel(&mut doc, "rel_rq_trc", RelationKind::Trace, "", "el_cmp_order", "el_rq_sub", None);

    let mut d_rq = DiagramDocument::empty("diag_11_req", DiagramKind::Requirement, "需求追溯图", DiagramLevel::L0);
    d_rq.nodes = vec![
        NodePresentation::for_element("nrq_m", "el_rq_main", "requirement", 0.0, 0.0),
        NodePresentation::for_element("nrq_s", "el_rq_sub", "requirement", 0.0, 0.0),
        NodePresentation::for_element("nrq_cls", "el_cls_order", "class", 0.0, 0.0),
        NodePresentation::for_element("nrq_tc", "el_tc_submit", "test_case", 0.0, 0.0),
        NodePresentation::for_element("nrq_cmp", "el_cmp_order", "component", 0.0, 0.0),
    ];
    d_rq.edges = vec![
        make_edge("erq_1", Some("rel_rq_drv"), RelationKind::Derive, "nrq_s", "nrq_m", ""),
        make_edge("erq_2", Some("rel_rq_sat"), RelationKind::Satisfy, "nrq_cls", "nrq_m", ""),
        make_edge("erq_3", Some("rel_rq_ver"), RelationKind::Verify, "nrq_tc", "nrq_m", ""),
        make_edge("erq_4", Some("rel_rq_trc"), RelationKind::Trace, "nrq_cmp", "nrq_s", ""),
    ];
    doc.diagrams.insert(d_rq.id.clone(), d_rq);

    // =========================================================================
    // 12. MindMap Diagram（中心主题、多层子主题 + 跨分支追溯线）
    // =========================================================================
    for (id, name) in [
        ("el_mm_root", "订单域总体架构"),
        ("el_mm_b1", "交易下单"),
        ("el_mm_b2", "履约风控"),
        ("el_mm_leaf1", "幂等校验"),
        ("el_mm_leaf2", "超时关单"),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, SemanticKind::MindTopic, name));
    }
    let mut d_mm = DiagramDocument::empty("diag_12_mm", DiagramKind::MindMap, "架构脑图", DiagramLevel::L0);
    d_mm.nodes = vec![
        NodePresentation::for_element("nmm_r", "el_mm_root", "mind_topic", 0.0, 0.0),
        NodePresentation::for_element("nmm_b1", "el_mm_b1", "mind_topic", 0.0, 0.0),
        NodePresentation::for_element("nmm_b2", "el_mm_b2", "mind_topic", 0.0, 0.0),
        NodePresentation::for_element("nmm_l1", "el_mm_leaf1", "mind_topic", 0.0, 0.0),
        NodePresentation::for_element("nmm_l2", "el_mm_leaf2", "mind_topic", 0.0, 0.0),
    ];
    d_mm.edges = vec![
        make_edge("emm_1", None, RelationKind::Association, "nmm_r", "nmm_b1", ""),
        make_edge("emm_2", None, RelationKind::Association, "nmm_r", "nmm_b2", ""),
        make_edge("emm_3", None, RelationKind::Association, "nmm_b1", "nmm_l1", ""),
        make_edge("emm_4", None, RelationKind::Association, "nmm_b2", "nmm_l2", ""),
        make_edge("emm_cross", None, RelationKind::Trace, "nmm_l1", "nmm_l2", "协同"),
    ];
    doc.diagrams.insert(d_mm.id.clone(), d_mm);

    // =========================================================================
    // 13. DataFlow Diagram（外部实体、多加工、数据存储、DfdAnchor + 双向平行数据流）
    // =========================================================================
    let mut el_dfd_p1 = SemanticElement::minimal("el_dfd_p1", SemanticKind::Process, "订单受理");
    el_dfd_p1.code = Some("P1".into());
    let mut el_dfd_p2 = SemanticElement::minimal("el_dfd_p2", SemanticKind::Process, "库存锁扣");
    el_dfd_p2.code = Some("P2".into());
    let mut el_dfd_ds = SemanticElement::minimal("el_dfd_ds", SemanticKind::DataStore, "订单主表");
    el_dfd_ds.code = Some("D1".into());
    let el_dfd_ext = SemanticElement::minimal("el_dfd_ext", SemanticKind::ExternalEntity, "买家终端");
    let el_dfd_anc = SemanticElement::minimal("el_dfd_anc", SemanticKind::DfdAnchor, "A1");
    for el in [el_dfd_p1, el_dfd_p2, el_dfd_ds, el_dfd_ext, el_dfd_anc] {
        doc.elements.insert(el.id.clone(), el);
    }

    let mut d_dfd = DiagramDocument::empty("diag_13_dfd", DiagramKind::DataFlow, "订单数据流图", DiagramLevel::L1);
    d_dfd.nodes = vec![
        NodePresentation::for_element("ndf_ext", "el_dfd_ext", "external_entity", 0.0, 0.0),
        NodePresentation::for_element("ndf_p1", "el_dfd_p1", "process", 0.0, 0.0),
        NodePresentation::for_element("ndf_p2", "el_dfd_p2", "process", 0.0, 0.0),
        NodePresentation::for_element("ndf_ds", "el_dfd_ds", "data_store", 0.0, 0.0),
        NodePresentation::for_element("ndf_anc", "el_dfd_anc", "dfd_anchor", 0.0, 0.0),
    ];
    d_dfd.edges = vec![
        make_edge("edf_1", None, RelationKind::DataFlow, "ndf_ext", "ndf_p1", "下单报文"),
        make_edge("edf_2", None, RelationKind::DataFlow, "ndf_p1", "ndf_ext", "订单确认"),
        make_edge("edf_3", None, RelationKind::DataFlow, "ndf_p1", "ndf_p2", "扣减指令"),
        make_edge("edf_4", None, RelationKind::DataFlow, "ndf_p1", "ndf_ds", "写入订单"),
        make_edge("edf_5", None, RelationKind::DataFlow, "ndf_p2", "ndf_anc", "异步事件"),
    ];
    doc.diagrams.insert(d_dfd.id.clone(), d_dfd);

    // =========================================================================
    // 14. EntityRelationship Diagram（同时包含概念 ER 强/弱实体/属性/菱形 + 逻辑实体与关系）
    // =========================================================================
    let el_er_cust = SemanticElement::minimal("el_er_cust", SemanticKind::ErEntity, "Customer");
    let mut el_er_addr = SemanticElement::minimal("el_er_addr", SemanticKind::ErEntity, "ShippingAddress");
    el_er_addr.stereotypes = vec!["weak".into()];
    let mut el_er_pk = SemanticElement::minimal("el_er_pk", SemanticKind::ErAttribute, "cust_id");
    el_er_pk.stereotypes = vec!["pk".into()];
    let el_er_name = SemanticElement::minimal("el_er_name", SemanticKind::ErAttribute, "full_name");
    let mut el_er_drv = SemanticElement::minimal("el_er_drv", SemanticKind::ErAttribute, "order_count");
    el_er_drv.stereotypes = vec!["derived".into()];
    let mut el_er_rel = SemanticElement::minimal("el_er_rel", SemanticKind::ErRelationship, "Owns");
    el_er_rel.stereotypes = vec!["identifying".into()];

    let mut el_tbl_order = SemanticElement::minimal("el_tbl_order", SemanticKind::Table, "t_order");
    el_tbl_order.logical_name = Some("订单主表".into());
    el_tbl_order.requirement_ids.push("req_order_submit".into());
    el_tbl_order.columns = vec![ColumnDef {
        name: "id".into(),
        logical_name: Some("订单ID".into()),
        data_type: "BIGINT".into(),
        pk: true,
        fk: false,
        not_null: true,
        unique: true,
        default_value: None,
    }];
    let mut el_tbl_tag = SemanticElement::minimal("el_tbl_tag", SemanticKind::Table, "t_tag");
    el_tbl_tag.columns = vec![ColumnDef {
        name: "id".into(),
        logical_name: None,
        data_type: "BIGINT".into(),
        pk: true,
        fk: false,
        not_null: true,
        unique: true,
        default_value: None,
    }];
    let mut el_tbl_sub = SemanticElement::minimal("el_tbl_sub", SemanticKind::Table, "t_vip_order");
    el_tbl_sub.columns = vec![ColumnDef {
        name: "order_id".into(),
        logical_name: None,
        data_type: "BIGINT".into(),
        pk: true,
        fk: true,
        not_null: true,
        unique: true,
        default_value: None,
    }];

    for el in [
        el_er_cust,
        el_er_addr,
        el_er_pk,
        el_er_name,
        el_er_drv,
        el_er_rel,
        el_tbl_order,
        el_tbl_tag,
        el_tbl_sub,
    ] {
        doc.elements.insert(el.id.clone(), el);
    }

    doc.relations.insert(
        "rel_er_link_total".into(),
        SemanticRelation {
            id: "rel_er_link_total".into(),
            kind: RelationKind::ErLink,
            name: "N".into(),
            logical_name: None,
            source_id: "el_er_rel".into(),
            target_id: "el_er_addr".into(),
            stereotype: Some("total".into()),
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );
    doc.relations.insert(
        "rel_er_id".into(),
        SemanticRelation {
            id: "rel_er_id".into(),
            kind: RelationKind::ErIdentifying,
            name: "places".into(),
            logical_name: None,
            source_id: "el_er_cust".into(),
            target_id: "el_tbl_order".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd {
                cardinality: Some(ErCardinality::One),
                ..Default::default()
            },
            target_end: RelationEnd {
                cardinality: Some(ErCardinality::OneMany),
                ..Default::default()
            },
        },
    );
    add_rel(&mut doc, "rel_er_m2m", RelationKind::ErManyToMany, "tagged", "el_tbl_order", "el_tbl_tag", None);
    add_rel(&mut doc, "rel_er_sub", RelationKind::ErSubtype, "isA", "el_tbl_sub", "el_tbl_order", None);

    let mut d_er = DiagramDocument::empty(
        "diag_14_er",
        DiagramKind::EntityRelationship,
        "概念与逻辑混合ER图",
        DiagramLevel::L2,
    );
    d_er.er_display_mode = ErDisplayMode::Both;
    d_er.nodes = vec![
        NodePresentation::for_element("ner_cust", "el_er_cust", "er_entity", 0.0, 0.0),
        NodePresentation::for_element("ner_addr", "el_er_addr", "er_entity", 0.0, 0.0),
        NodePresentation::for_element("ner_pk", "el_er_pk", "er_attribute", 0.0, 0.0),
        NodePresentation::for_element("ner_nm", "el_er_name", "er_attribute", 0.0, 0.0),
        NodePresentation::for_element("ner_drv", "el_er_drv", "er_attribute", 0.0, 0.0),
        NodePresentation::for_element("ner_rel", "el_er_rel", "er_relationship", 0.0, 0.0),
        NodePresentation::for_element("ner_ord", "el_tbl_order", "table", 0.0, 0.0),
        NodePresentation::for_element("ner_tag", "el_tbl_tag", "table", 0.0, 0.0),
        NodePresentation::for_element("ner_sub", "el_tbl_sub", "table", 0.0, 0.0),
    ];
    d_er.edges = vec![
        make_edge("eer_1", None, RelationKind::ErLink, "ner_cust", "ner_pk", ""),
        make_edge("eer_2", None, RelationKind::ErLink, "ner_cust", "ner_nm", ""),
        make_edge("eer_3", None, RelationKind::ErLink, "ner_cust", "ner_drv", ""),
        make_edge("eer_4", None, RelationKind::ErLink, "ner_cust", "ner_rel", "1"),
        make_edge("eer_5", Some("rel_er_link_total"), RelationKind::ErLink, "ner_rel", "ner_addr", "N"),
        make_edge("eer_6", Some("rel_er_id"), RelationKind::ErIdentifying, "ner_cust", "ner_ord", "places"),
        make_edge("eer_7", Some("rel_er_m2m"), RelationKind::ErManyToMany, "ner_ord", "ner_tag", "tagged"),
        make_edge("eer_8", Some("rel_er_sub"), RelationKind::ErSubtype, "ner_sub", "ner_ord", "subtype"),
    ];
    doc.diagrams.insert(d_er.id.clone(), d_er);

    // =========================================================================
    // 15. Timing Diagram（多轨道生命线 + 状态节点 + 时间事件消息）
    // =========================================================================
    for (id, kind, name) in [
        ("el_tm_ll1", SemanticKind::Lifeline, "OrderFSM"),
        ("el_tm_ll2", SemanticKind::Lifeline, "PaymentGateway"),
        ("el_tm_s1", SemanticKind::State, "Draft"),
        ("el_tm_s2", SemanticKind::State, "AwaitingPay"),
        ("el_tm_s3", SemanticKind::State, "Confirmed"),
        ("el_tm_p1", SemanticKind::State, "Idle"),
        ("el_tm_p2", SemanticKind::State, "Authorizing"),
    ] {
        doc.elements.insert(id.into(), SemanticElement::minimal(id, kind, name));
    }
    let mut d_tm = DiagramDocument::empty("diag_15_timing", DiagramKind::Timing, "支付超时时间图", DiagramLevel::L2);
    let mut ntm_s1 = NodePresentation::for_element("ntm_s1", "el_tm_s1", "state", 0.0, 0.0);
    ntm_s1.parent_node_id = Some("ntm_ll1".into());
    let mut ntm_s2 = NodePresentation::for_element("ntm_s2", "el_tm_s2", "state", 0.0, 0.0);
    ntm_s2.parent_node_id = Some("ntm_ll1".into());
    let mut ntm_s3 = NodePresentation::for_element("ntm_s3", "el_tm_s3", "state", 0.0, 0.0);
    ntm_s3.parent_node_id = Some("ntm_ll1".into());
    let mut ntm_p1 = NodePresentation::for_element("ntm_p1", "el_tm_p1", "state", 0.0, 0.0);
    ntm_p1.parent_node_id = Some("ntm_ll2".into());
    let mut ntm_p2 = NodePresentation::for_element("ntm_p2", "el_tm_p2", "state", 0.0, 0.0);
    ntm_p2.parent_node_id = Some("ntm_ll2".into());
    d_tm.nodes = vec![
        NodePresentation::for_element("ntm_ll1", "el_tm_ll1", "lifeline", 0.0, 0.0),
        ntm_s1,
        ntm_s2,
        ntm_s3,
        NodePresentation::for_element("ntm_ll2", "el_tm_ll2", "lifeline", 0.0, 0.0),
        ntm_p1,
        ntm_p2,
    ];
    d_tm.edges = vec![
        make_edge("etm_1", None, RelationKind::Transition, "ntm_s1", "ntm_s2", "submit"),
        make_edge("etm_2", None, RelationKind::Transition, "ntm_s2", "ntm_s3", "paid < 15m"),
        make_edge("etm_3", None, RelationKind::Transition, "ntm_p1", "ntm_p2", "charge"),
        make_edge("etm_4", None, RelationKind::AsyncMessage, "ntm_s2", "ntm_p2", "payReq"),
    ];
    doc.diagrams.insert(d_tm.id.clone(), d_tm);

    // =========================================================================
    // 16. Matrix Diagram（追溯矩阵：画布 nodes 故意留空，验证全局动态渲染）
    // =========================================================================
    let d_mat = DiagramDocument::empty("diag_16_matrix", DiagramKind::Matrix, "需求追溯与CRUD矩阵", DiagramLevel::L0);
    doc.diagrams.insert(d_mat.id.clone(), d_mat);

    doc
}

#[test]
fn all_sixteen_diagram_kinds_layout_svg_and_mermaid_end_to_end() {
    let mut doc = build_full_sixteen_project();

    // 1) 断言工程覆盖了 DiagramKind::ALL 的全部 16 个变体，无一遗漏
    assert_eq!(DiagramKind::ALL.len(), 16);
    let present_kinds: BTreeSet<DiagramKind> = doc.diagrams.values().map(|d| d.kind).collect();
    for kind in DiagramKind::ALL {
        assert!(
            present_kinds.contains(&kind),
            "工程文档缺少图种: {:?}",
            kind
        );
    }

    // 2) 全量模型领域不变量校验 100% 通过
    if let Err(errs) = doc.validate_invariants() {
        panic!("validate_invariants 失败:\n{}", errs.join("\n"));
    }

    // 3) 对全部 16 张图执行 auto_layout_diagram(&mut doc, &id, false) 并校验无重叠
    let diag_ids: Vec<String> = doc.diagrams.keys().cloned().collect();
    assert_eq!(diag_ids.len(), 16);

    for diag_id in &diag_ids {
        auto_layout_diagram(&mut doc, diag_id, false)
            .unwrap_or_else(|e| panic!("auto_layout_diagram `{diag_id}` 失败: {e}"));

        let diag = &doc.diagrams[diag_id];
        let parent_ids: BTreeSet<&str> = diag
            .nodes
            .iter()
            .filter_map(|n| n.parent_node_id.as_deref())
            .collect();
        let ordinary: Vec<&NodePresentation> = diag
            .nodes
            .iter()
            .filter(|n| !is_container_or_lifeline(&doc, diag, n, &parent_ids))
            .collect();
        assert_pairwise_disjoint(diag_id, &ordinary);

        // 对包含生命线/轨道的时序图与时间图，亦验证生命线彼此不重叠
        let lifelines: Vec<&NodePresentation> = diag
            .nodes
            .iter()
            .filter(|n| {
                n.element_id
                    .as_deref()
                    .and_then(|eid| doc.elements.get(eid))
                    .is_some_and(|el| el.kind == SemanticKind::Lifeline)
            })
            .collect();
        if lifelines.len() > 1 {
            assert_pairwise_disjoint(diag_id, &lifelines);
        }
    }

    // 时间图专门校验：生命线轨道最小宽度 >= 520.0，状态节点横向有序分布
    let timing = &doc.diagrams["diag_15_timing"];
    assert!(timing.nodes[0].w >= 520.0);
    assert!(timing.nodes[4].w >= 520.0);
    assert!(timing.nodes[4].y > timing.nodes[0].y + timing.nodes[0].h);
    assert!(timing.nodes[2].x > timing.nodes[1].x + timing.nodes[1].w);
    assert!(timing.nodes[3].x > timing.nodes[2].x + timing.nodes[2].w);

    // 4) 对全部 16 张图逐一导出 SVG 并检查根元素及各图种特征矢量标识
    for diag_id in &diag_ids {
        let diag = &doc.diagrams[diag_id];
        let svg = export_svg(&doc, diag_id)
            .unwrap_or_else(|e| panic!("export_svg `{diag_id}` 失败: {e}"));
        assert!(svg.starts_with("<svg "), "`{diag_id}` 缺少 <svg 根标签");
        assert!(svg.ends_with("</svg>\n"), "`{diag_id}` 缺少 </svg> 闭合");

        match diag.kind {
            DiagramKind::Class => {
                assert!(svg.contains("font-style=\"italic\""));
                assert!(svg.contains("OrderRepository"));
                assert!(svg.contains("arrow-hollow-triangle"));
                assert!(svg.contains("diamond-filled"));
            }
            DiagramKind::UseCase => {
                assert!(svg.contains("<ellipse"));
                assert!(svg.contains("&lt;&lt;include&gt;&gt;"));
                assert!(svg.contains("&lt;&lt;extend&gt;&gt;"));
            }
            DiagramKind::Sequence => {
                assert!(svg.contains("class=\"seq-activation\""));
                assert!(svg.contains("1: submitOrder()"));
                assert!(svg.contains("1.1: verifyCsrf()"));
                assert!(svg.contains("1.2: &lt;&lt;create&gt;&gt; newSession()"));
                assert!(svg.contains("[validOrder]"));
            }
            DiagramKind::Communication => {
                assert!(svg.contains("OrderController"));
                assert!(svg.contains("1.1: lockStock"));
            }
            DiagramKind::Activity => {
                assert!(svg.contains("订单履约泳道"));
                assert!(svg.contains("<polygon"));
                assert!(svg.contains("OrderDTO"));
            }
            DiagramKind::Flowchart => {
                assert!(svg.contains("计算优惠与税费"));
                assert!(svg.contains("金额有效?"));
                assert!(svg.contains("stroke-dasharray=\"6,4\""));
            }
            DiagramKind::StateMachine => {
                assert!(svg.contains("entry / startTimer()"));
                assert!(svg.contains("do / waitPayment()"));
                assert!(svg.contains("exit / stopTimer()"));
                assert!(svg.contains("[amountOk]"));
            }
            DiagramKind::Component => {
                assert!(svg.contains("uml-component-icon"));
                assert!(svg.contains("&lt;&lt;artifact&gt;&gt;"));
            }
            DiagramKind::Deployment => {
                assert!(svg.contains("uml-node-top"));
                assert!(svg.contains("uml-node-front"));
                assert!(svg.contains("uml-component-icon"));
                assert!(svg.contains("&lt;&lt;deploy&gt;&gt;"));
            }
            DiagramKind::CompositeStructure => {
                assert!(svg.contains("OrderProcessor"));
                assert!(svg.contains("inPort"));
                assert!(svg.contains("delegate"));
            }
            DiagramKind::Requirement => {
                assert!(svg.contains("&lt;&lt;requirement&gt;&gt;"));
                assert!(svg.contains("&lt;&lt;testCase&gt;&gt;"));
                assert!(svg.contains("&lt;&lt;satisfy&gt;&gt;"));
                assert!(svg.contains("&lt;&lt;verify&gt;&gt;"));
            }
            DiagramKind::MindMap => {
                assert!(svg.contains("订单域总体架构"));
                assert!(svg.contains("&lt;&lt;trace&gt;&gt;"));
            }
            DiagramKind::DataFlow => {
                assert!(svg.contains("dfd-datastore-outline"));
                assert!(svg.contains("<circle"));
                assert!(svg.contains("下单报文"));
                assert!(svg.contains("订单确认"));
            }
            DiagramKind::EntityRelationship => {
                assert!(svg.contains("<ellipse"));
                assert!(svg.contains("<polygon"));
                assert!(svg.contains("text-decoration=\"underline\""));
                assert!(svg.contains("crows-one-many"));
                assert!(svg.contains("stroke-width=\"4.6\""));
            }
            DiagramKind::Timing => {
                assert!(svg.contains("class=\"timing-track\""));
                assert!(svg.contains("class=\"timing-state-band\""));
                assert!(svg.contains("class=\"timing-ruler\""));
                assert!(svg.contains(">t0<"));
                assert!(svg.contains(">t1<"));
                assert!(svg.contains(">t2<"));
            }
            DiagramKind::Matrix => {
                assert!(svg.contains("class=\"trace-matrix-table\""));
                assert!(svg.contains("FR-01 订单提交与库存扣减"));
                assert!(svg.contains("✓ Satisfy"));
                assert!(svg.contains("✓ Verify"));
                assert!(svg.contains("• Trace"));
                assert!(svg.contains("R·W"));
            }
        }
    }

    // 5) 对全部 16 张图逐一导出 Mermaid 并验证合法头部关键字
    for diag_id in &diag_ids {
        let diag = &doc.diagrams[diag_id];
        let mmd = export_mermaid(&doc, diag_id)
            .unwrap_or_else(|e| panic!("export_mermaid `{diag_id}` 失败: {e}"));
        assert!(!mmd.trim().is_empty(), "`{diag_id}` Mermaid 输出为空");

        match diag.kind {
            DiagramKind::Class => assert!(mmd.starts_with("classDiagram\n")),
            DiagramKind::Sequence => assert!(mmd.starts_with("sequenceDiagram\n")),
            DiagramKind::StateMachine => assert!(mmd.starts_with("stateDiagram-v2\n")),
            DiagramKind::EntityRelationship => assert!(mmd.starts_with("erDiagram\n")),
            DiagramKind::Timing => {
                assert!(mmd.starts_with("gantt\n"));
                assert!(mmd.contains("section OrderFSM"));
                assert!(mmd.contains("Draft"));
            }
            DiagramKind::Matrix => {
                assert!(mmd.starts_with("flowchart LR\n"));
                assert!(mmd.contains("✓ Satisfy"));
                assert!(mmd.contains("✓ Verify"));
                assert!(mmd.contains("R·W"));
            }
            _ => assert!(
                mmd.starts_with("flowchart TD\n"),
                "`{diag_id}` ({:?}) 应以 flowchart TD 开头，实际:\n{mmd}",
                diag.kind
            ),
        }
    }
}

#[test]
fn preserve_pinned_respected_in_timing_and_deployment_layouts() {
    let mut doc = build_full_sixteen_project();

    // 锁定时间图第一条轨道与首个状态节点
    {
        let tm = doc.diagrams.get_mut("diag_15_timing").unwrap();
        tm.nodes[0].pinned = true;
        tm.nodes[0].x = 120.0;
        tm.nodes[0].y = 80.0;
        tm.nodes[1].pinned = true;
        tm.nodes[1].x = 320.0;
        tm.nodes[1].y = 100.0;
    }
    auto_layout_diagram(&mut doc, "diag_15_timing", true).unwrap();
    let tm = &doc.diagrams["diag_15_timing"];
    assert_eq!((tm.nodes[0].x, tm.nodes[0].y), (120.0, 80.0));
    assert_eq!((tm.nodes[1].x, tm.nodes[1].y), (320.0, 100.0));
    assert!(tm.nodes[2].x >= tm.nodes[1].x + tm.nodes[1].w);

    // 锁定部署图外部 DB 节点，验证容器布局时仍严格保留锁定坐标
    {
        let dep = doc.diagrams.get_mut("diag_09_dep").unwrap();
        dep.nodes[3].pinned = true;
        dep.nodes[3].x = 680.0;
        dep.nodes[3].y = 90.0;
    }
    auto_layout_diagram(&mut doc, "diag_09_dep", true).unwrap();
    let dep = &doc.diagrams["diag_09_dep"];
    assert_eq!((dep.nodes[3].x, dep.nodes[3].y), (680.0, 90.0));
}
