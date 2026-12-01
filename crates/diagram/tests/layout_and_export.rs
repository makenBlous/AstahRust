use astahrust_diagram::{
    auto_layout_diagram, auto_layout_diagrams, estimate_node_size, export_mermaid, export_svg,
};
use astahrust_model::{
    AttributeDef, ColumnDef, DiagramDocument, DiagramKind, DiagramLevel, EdgePresentation,
    EdgeRouteStyle, ErCardinality, ErDisplayMode, NodePresentation, OperationDef, ParameterDef,
    ProjectDocument, RelationEnd, RelationKind, SemanticElement, SemanticKind, SemanticRelation,
    StateBehaviors, Visibility,
};

fn make_edge(
    id: &str,
    kind: RelationKind,
    src: &str,
    tgt: &str,
    label: &str,
) -> EdgePresentation {
    EdgePresentation {
        id: id.to_string(),
        relation_id: None,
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

fn assert_no_node_overlap(nodes: &[NodePresentation]) {
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            let a = &nodes[i];
            let b = &nodes[j];
            let overlap_x = a.x < b.x + b.w && a.x + a.w > b.x;
            let overlap_y = a.y < b.y + b.h && a.y + a.h > b.y;
            assert!(
                !(overlap_x && overlap_y),
                "节点 `{}` ({}, {}, {}, {}) 与 `{}` ({}, {}, {}, {}) 发生重叠",
                a.id,
                a.x,
                a.y,
                a.w,
                a.h,
                b.id,
                b.x,
                b.y,
                b.w,
                b.h
            );
        }
    }
}

#[test]
fn sugiyama_class_layout_no_overlap_and_preserves_pinned() {
    let mut doc = ProjectDocument::new("p1", "ClassLayout", "");

    let mut base = SemanticElement::minimal("e_base", SemanticKind::AbstractClass, "BaseEntity");
    base.attributes.push(AttributeDef {
        visibility: Visibility::Protected,
        name: "id".into(),
        logical_name: None,
        data_type: "UUID".into(),
        multiplicity: None,
        default_value: None,
    });
    let mut child = SemanticElement::minimal("e_child", SemanticKind::Class, "OrderAggregate");
    child.attributes.push(AttributeDef {
        visibility: Visibility::Private,
        name: "totalAmount".into(),
        logical_name: None,
        data_type: "Decimal".into(),
        multiplicity: None,
        default_value: None,
    });
    child.operations.push(OperationDef {
        visibility: Visibility::Public,
        name: "submitOrder".into(),
        logical_name: None,
        params: vec![ParameterDef {
            name: "operatorId".into(),
            data_type: "String".into(),
        }],
        return_type: "Result<OrderReceipt>".into(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    });
    let peer = SemanticElement::minimal("e_peer", SemanticKind::Class, "PaymentRecord & <Audit>");

    doc.elements.insert("e_base".into(), base);
    doc.elements.insert("e_child".into(), child);
    doc.elements.insert("e_peer".into(), peer);

    let mut diag = DiagramDocument::empty("d_class", DiagramKind::Class, "Domain", DiagramLevel::L1);
    let mut n_base = NodePresentation::for_element("n_base", "e_base", "abstract_class", 0.0, 0.0);
    n_base.pinned = true;
    n_base.x = 320.0;
    n_base.y = 60.0;

    let mut n_child = NodePresentation::for_element("n_child", "e_child", "class", 0.0, 0.0);
    // 故意将其初始放到与 n_base 附近，验证布局后既不重叠又能按层下移
    n_child.x = 320.0;
    n_child.y = 60.0;
    let n_peer = NodePresentation::for_element("n_peer", "e_peer", "class", 0.0, 0.0);

    diag.nodes = vec![n_base, n_child, n_peer];
    diag.edges = vec![
        make_edge("edge_inh", RelationKind::Generalization, "n_child", "n_base", ""),
        make_edge("edge_assoc1", RelationKind::Association, "n_child", "n_peer", "pays"),
        make_edge("edge_assoc2", RelationKind::Dependency, "n_child", "n_peer", "audits"),
    ];
    doc.diagrams.insert("d_class".into(), diag);

    auto_layout_diagram(&mut doc, "d_class", true).unwrap();

    let d = &doc.diagrams["d_class"];
    // 锁定节点坐标纹丝不动
    assert_eq!((d.nodes[0].x, d.nodes[0].y), (320.0, 60.0));
    // 子类分层在基类下方
    assert!(d.nodes[1].y > d.nodes[0].y + d.nodes[0].h);
    // 所有节点两两不重叠
    assert_no_node_overlap(&d.nodes);
    // 平行正交边获得独立 waypoints
    assert!(d.edges[1].waypoints.len() >= 2);
    assert!(d.edges[2].waypoints.len() >= 2);
    assert_ne!(d.edges[1].waypoints, d.edges[2].waypoints);

    // 验证 SVG 导出包含属性、方法、标记并正确转义 XML
    let svg = export_svg(&doc, "d_class").unwrap();
    assert!(svg.contains("<svg "));
    assert!(svg.contains("<marker "));
    assert!(svg.contains("</svg>"));
    assert!(svg.contains("totalAmount"));
    assert!(svg.contains("submitOrder(operatorId: String): Result&lt;OrderReceipt&gt;"));
    assert!(svg.contains("PaymentRecord &amp; &lt;Audit&gt;"));
    assert!(!svg.contains("PaymentRecord & <Audit>"));

    // 验证 Mermaid 导出
    let mmd = export_mermaid(&doc, "d_class").unwrap();
    assert!(mmd.starts_with("classDiagram\n"));
    assert!(mmd.contains("BaseEntity"));
    assert!(mmd.contains("<|--"));
}

#[test]
fn pinned_collision_avoidance_pushes_unpinned_away() {
    let mut doc = ProjectDocument::new("p_pin", "PinCollision", "");
    doc.elements
        .insert("e1".into(), SemanticElement::minimal("e1", SemanticKind::Class, "NodeA"));
    doc.elements
        .insert("e2".into(), SemanticElement::minimal("e2", SemanticKind::Class, "NodeB"));
    doc.elements
        .insert("e3".into(), SemanticElement::minimal("e3", SemanticKind::Class, "NodeC"));

    let mut diag = DiagramDocument::empty("d1", DiagramKind::Class, "D1", DiagramLevel::L1);
    let n1 = NodePresentation::for_element("n1", "e1", "class", 0.0, 0.0);
    // 将 n2 精确钉在 Sugiyama 第二层可能落点的区域上
    let mut n2 = NodePresentation::for_element("n2", "e2", "class", 60.0, 220.0);
    n2.pinned = true;
    let n3 = NodePresentation::for_element("n3", "e3", "class", 0.0, 0.0);

    diag.nodes = vec![n1, n2, n3];
    diag.edges = vec![make_edge("e13", RelationKind::Association, "n1", "n3", "")];
    doc.diagrams.insert("d1".into(), diag);

    auto_layout_diagram(&mut doc, "d1", true).unwrap();
    let d = &doc.diagrams["d1"];
    assert_eq!((d.nodes[1].x, d.nodes[1].y), (60.0, 220.0));
    assert_no_node_overlap(&d.nodes);
}

#[test]
fn cyclic_dfd_and_container_bounds_layout_terminates_cleanly() {
    let mut doc = ProjectDocument::new("p_dfd", "DfdTest", "");
    doc.elements.insert(
        "bnd".into(),
        SemanticElement::minimal("bnd", SemanticKind::SystemBoundary, "核心交易域"),
    );
    doc.elements.insert(
        "ext".into(),
        SemanticElement::minimal("ext", SemanticKind::ExternalEntity, "买家"),
    );
    let mut p1 = SemanticElement::minimal("p1", SemanticKind::Process, "创建订单");
    p1.code = Some("P1".into());
    let mut p2 = SemanticElement::minimal("p2", SemanticKind::Process, "库存校验");
    p2.code = Some("P2".into());
    let mut ds = SemanticElement::minimal("ds", SemanticKind::DataStore, "订单库");
    ds.code = Some("D1".into());

    doc.elements.insert("p1".into(), p1);
    doc.elements.insert("p2".into(), p2);
    doc.elements.insert("ds".into(), ds);

    let mut diag = DiagramDocument::empty("d_dfd", DiagramKind::DataFlow, "DFD", DiagramLevel::L1);
    let n_bnd = NodePresentation::for_element("n_bnd", "bnd", "system_boundary", 0.0, 0.0);
    let n_ext = NodePresentation::for_element("n_ext", "ext", "external_entity", 0.0, 0.0);
    let mut n_p1 = NodePresentation::for_element("n_p1", "p1", "process", 0.0, 0.0);
    n_p1.parent_node_id = Some("n_bnd".into());
    let mut n_p2 = NodePresentation::for_element("n_p2", "p2", "process", 0.0, 0.0);
    n_p2.parent_node_id = Some("n_bnd".into());
    let n_ds = NodePresentation::for_element("n_ds", "ds", "data_store", 0.0, 0.0);

    diag.nodes = vec![n_bnd, n_ext, n_p1, n_p2, n_ds];
    // 构造有向环：P1 -> P2 -> P1 及自环
    diag.edges = vec![
        make_edge("f1", RelationKind::DataFlow, "n_ext", "n_p1", "下单请求"),
        make_edge("f2", RelationKind::DataFlow, "n_p1", "n_p2", "扣减请求"),
        make_edge("f3", RelationKind::DataFlow, "n_p2", "n_p1", "回执结果"),
        make_edge("f4", RelationKind::DataFlow, "n_p1", "n_p1", "自检"),
        make_edge("f5", RelationKind::DataFlow, "n_p1", "n_ds", "写入"),
    ];
    doc.diagrams.insert("d_dfd".into(), diag);

    auto_layout_diagram(&mut doc, "d_dfd", false).unwrap();
    let d = &doc.diagrams["d_dfd"];
    // 非容器节点之间无任何重叠
    let ordinary: Vec<NodePresentation> = d.nodes.iter().skip(1).cloned().collect();
    assert_no_node_overlap(&ordinary);

    // 验证容器包裹所有子节点并带规范 padding（上 42 / 左右下 28）
    let bnd = &d.nodes[0];
    let p1_node = &d.nodes[2];
    let p2_node = &d.nodes[3];
    assert!(bnd.x <= p1_node.x.min(p2_node.x) - 27.9);
    assert!(bnd.y <= p1_node.y.min(p2_node.y) - 41.9);
    assert!(bnd.x + bnd.w >= (p1_node.x + p1_node.w).max(p2_node.x + p2_node.w) + 27.9);
    assert!(bnd.y + bnd.h >= (p1_node.y + p1_node.h).max(p2_node.y + p2_node.h) + 27.9);

    let svg = export_svg(&doc, "d_dfd").unwrap();
    assert!(svg.contains("创建订单"));
    assert!(svg.contains("订单库"));
    let mmd = export_mermaid(&doc, "d_dfd").unwrap();
    assert!(mmd.starts_with("flowchart TD\n"));
    assert!(mmd.contains("subgraph "));
}

#[test]
fn sequence_layout_and_export_svg_mermaid() {
    let mut doc = ProjectDocument::new("p_seq", "SeqTest", "");
    doc.elements
        .insert("l1".into(), SemanticElement::minimal("l1", SemanticKind::Lifeline, "Client"));
    doc.elements.insert(
        "l2".into(),
        SemanticElement::minimal("l2", SemanticKind::Lifeline, "OrderGateway"),
    );
    doc.elements.insert(
        "l3".into(),
        SemanticElement::minimal("l3", SemanticKind::Lifeline, "InventorySvc"),
    );
    doc.elements.insert(
        "cf".into(),
        SemanticElement::minimal("cf", SemanticKind::CombinedFragment, "alt"),
    );

    let mut diag = DiagramDocument::empty("d_seq", DiagramKind::Sequence, "Checkout", DiagramLevel::L1);
    let n1 = NodePresentation::for_element("n1", "l1", "lifeline", 0.0, 0.0);
    let n2 = NodePresentation::for_element("n2", "l2", "lifeline", 0.0, 0.0);
    let n3 = NodePresentation::for_element("n3", "l3", "lifeline", 0.0, 0.0);
    let mut n_cf = NodePresentation::for_element("n_cf", "cf", "combined_fragment", 0.0, 0.0);
    n_cf.custom_guard = Some("stock > 0".into());
    n_cf.custom_else = Some("out of stock".into());

    diag.nodes = vec![n1, n2, n3, n_cf];
    diag.edges = vec![
        make_edge("m1", RelationKind::SyncMessage, "n1", "n2", "createOrder()"),
        make_edge("m2", RelationKind::AsyncMessage, "n2", "n3", "reserveStock()"),
        make_edge("m3", RelationKind::ReturnMessage, "n2", "n1", "orderId"),
    ];
    doc.diagrams.insert("d_seq".into(), diag);

    auto_layout_diagram(&mut doc, "d_seq", false).unwrap();

    let d = &doc.diagrams["d_seq"];
    assert_eq!(d.nodes[0].y, 48.0);
    assert_eq!(d.nodes[1].y, 48.0);
    assert_eq!(d.nodes[2].y, 48.0);
    assert!(d.nodes[1].x >= d.nodes[0].x + 200.0);
    assert!(d.nodes[2].x >= d.nodes[1].x + 200.0);

    let y0 = d.edges[0].y_offset.unwrap();
    let y1 = d.edges[1].y_offset.unwrap();
    let y2 = d.edges[2].y_offset.unwrap();
    assert_eq!(y0, 120.0);
    assert!(y1 > y0 && y2 > y1);

    // 组合片段应包裹所有生命线左右边界
    let cf = &d.nodes[3];
    assert!(cf.x < d.nodes[0].x);
    assert!(cf.x + cf.w > d.nodes[2].x + d.nodes[2].w);

    let svg = export_svg(&doc, "d_seq").unwrap();
    assert!(svg.contains("<svg") && svg.contains("stroke-dasharray=\"6,4\""));
    assert!(svg.contains("[stock &gt; 0]"));
    let mmd = export_mermaid(&doc, "d_seq").unwrap();
    assert!(mmd.starts_with("sequenceDiagram\n"));
    assert!(mmd.contains("Client"));
    assert!(mmd.contains("->>"));
    assert!(mmd.contains("-->>"));
}

#[test]
fn er_and_state_machine_size_layout_and_exports() {
    let mut doc = ProjectDocument::new("p_er_sm", "ErAndState", "");

    // ER 图
    let mut orders = SemanticElement::minimal("t_orders", SemanticKind::Table, "orders");
    orders.logical_name = Some("订单表".into());
    orders.columns = vec![
        ColumnDef {
            name: "id".into(),
            logical_name: Some("主键".into()),
            data_type: "BIGINT".into(),
            pk: true,
            fk: false,
            not_null: true,
            unique: true,
            default_value: None,
        },
        ColumnDef {
            name: "user_id".into(),
            logical_name: Some("用户ID".into()),
            data_type: "BIGINT".into(),
            pk: false,
            fk: true,
            not_null: true,
            unique: false,
            default_value: None,
        },
    ];
    let mut users = SemanticElement::minimal("t_users", SemanticKind::Table, "users");
    users.columns.push(ColumnDef {
        name: "id".into(),
        logical_name: None,
        data_type: "BIGINT".into(),
        pk: true,
        fk: false,
        not_null: true,
        unique: true,
        default_value: None,
    });
    doc.elements.insert("t_orders".into(), orders);
    doc.elements.insert("t_users".into(), users);
    doc.relations.insert(
        "r_er".into(),
        SemanticRelation {
            id: "r_er".into(),
            kind: RelationKind::ErNonIdentifying,
            name: "places".into(),
            logical_name: None,
            source_id: "t_users".into(),
            target_id: "t_orders".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd {
                cardinality: Some(ErCardinality::One),
                ..Default::default()
            },
            target_end: RelationEnd {
                cardinality: Some(ErCardinality::ZeroMany),
                ..Default::default()
            },
        },
    );

    let mut d_er = DiagramDocument::empty(
        "d_er",
        DiagramKind::EntityRelationship,
        "ER",
        DiagramLevel::L2,
    );
    d_er.er_display_mode = ErDisplayMode::Both;
    d_er.nodes = vec![
        NodePresentation::for_element("nu", "t_users", "table", 0.0, 0.0),
        NodePresentation::for_element("no", "t_orders", "table", 0.0, 0.0),
    ];
    let mut er_edge = make_edge("e_er", RelationKind::ErNonIdentifying, "nu", "no", "places");
    er_edge.relation_id = Some("r_er".into());
    d_er.edges.push(er_edge);
    doc.diagrams.insert("d_er".into(), d_er);

    // 状态机图
    doc.elements.insert(
        "s0".into(),
        SemanticElement::minimal("s0", SemanticKind::InitialState, ""),
    );
    let mut s_paid = SemanticElement::minimal("s_paid", SemanticKind::State, "Paid");
    s_paid.state_behaviors = Some(StateBehaviors {
        entry: Some("lockInventory()".into()),
        do_activity: Some("awaitShipment()".into()),
        exit: Some("logTransition()".into()),
    });
    doc.elements.insert("s_paid".into(), s_paid);
    doc.elements.insert(
        "s_end".into(),
        SemanticElement::minimal("s_end", SemanticKind::FinalState, ""),
    );

    let mut d_sm =
        DiagramDocument::empty("d_sm", DiagramKind::StateMachine, "OrderState", DiagramLevel::L2);
    d_sm.nodes = vec![
        NodePresentation::for_element("ns0", "s0", "initial_state", 0.0, 0.0),
        NodePresentation::for_element("nsp", "s_paid", "state", 0.0, 0.0),
        NodePresentation::for_element("nse", "s_end", "final_state", 0.0, 0.0),
    ];
    d_sm.edges = vec![
        make_edge("t1", RelationKind::Transition, "ns0", "nsp", "pay"),
        make_edge("t2", RelationKind::Transition, "nsp", "nse", "complete"),
    ];
    doc.diagrams.insert("d_sm".into(), d_sm);

    // 脑图
    doc.elements.insert(
        "m_root".into(),
        SemanticElement::minimal("m_root", SemanticKind::MindTopic, "核心架构"),
    );
    doc.elements.insert(
        "m_c1".into(),
        SemanticElement::minimal("m_c1", SemanticKind::MindTopic, "领域模型"),
    );
    doc.elements.insert(
        "m_c2".into(),
        SemanticElement::minimal("m_c2", SemanticKind::MindTopic, "自动布局"),
    );
    let mut d_mm = DiagramDocument::empty("d_mm", DiagramKind::MindMap, "Mind", DiagramLevel::L0);
    d_mm.nodes = vec![
        NodePresentation::for_element("nm0", "m_root", "mind_topic", 0.0, 0.0),
        NodePresentation::for_element("nm1", "m_c1", "mind_topic", 0.0, 0.0),
        NodePresentation::for_element("nm2", "m_c2", "mind_topic", 0.0, 0.0),
    ];
    d_mm.edges = vec![
        make_edge("me1", RelationKind::Trace, "nm0", "nm1", ""),
        make_edge("me2", RelationKind::Trace, "nm0", "nm2", ""),
    ];
    doc.diagrams.insert("d_mm".into(), d_mm);

    // 验证尺寸估算函数
    let (init_w, init_h) = estimate_node_size(
        doc.elements.get("s0"),
        &doc.diagrams["d_sm"].nodes[0],
        DiagramKind::StateMachine,
    );
    assert_eq!((init_w, init_h), (28.0, 28.0));
    let (_, paid_h) = estimate_node_size(
        doc.elements.get("s_paid"),
        &doc.diagrams["d_sm"].nodes[1],
        DiagramKind::StateMachine,
    );
    assert!(paid_h > 90.0);

    // 批量增量布局
    auto_layout_diagrams(
        &mut doc,
        &["d_er".into(), "d_sm".into(), "d_mm".into()],
        true,
    )
    .unwrap();
    assert_no_node_overlap(&doc.diagrams["d_er"].nodes);
    assert_no_node_overlap(&doc.diagrams["d_sm"].nodes);
    assert_no_node_overlap(&doc.diagrams["d_mm"].nodes);

    // 脑图向右展开
    let mm = &doc.diagrams["d_mm"];
    assert!(mm.nodes[1].x > mm.nodes[0].x + mm.nodes[0].w);
    assert!(mm.nodes[2].y > mm.nodes[1].y + mm.nodes[1].h);

    // ER 导出验证
    let er_svg = export_svg(&doc, "d_er").unwrap();
    assert!(er_svg.contains("orders (订单表)"));
    assert!(er_svg.contains("crows-zero-many"));
    let er_mmd = export_mermaid(&doc, "d_er").unwrap();
    assert!(er_mmd.starts_with("erDiagram\n"));
    assert!(er_mmd.contains("||..o{"));

    // 状态机导出验证
    let sm_svg = export_svg(&doc, "d_sm").unwrap();
    assert!(sm_svg.contains("entry / lockInventory()"));
    assert!(sm_svg.contains("do / awaitShipment()"));
    assert!(sm_svg.contains("exit / logTransition()"));
    let sm_mmd = export_mermaid(&doc, "d_sm").unwrap();
    assert!(sm_mmd.starts_with("stateDiagram-v2\n"));
    assert!(sm_mmd.contains("[*] --> nsp"));
    assert!(sm_mmd.contains("nsp --> [*]"));
}

#[test]
fn self_loop_layout_and_svg_export_with_handles() {
    let mut doc = ProjectDocument::new("p_self", "SelfLoopExport", "");
    doc.elements.insert(
        "s1".into(),
        SemanticElement::minimal("s1", SemanticKind::State, "Processing"),
    );
    doc.elements.insert(
        "s2".into(),
        SemanticElement::minimal("s2", SemanticKind::State, "Done"),
    );

    let mut diag =
        DiagramDocument::empty("d_self", DiagramKind::StateMachine, "SelfLoop", DiagramLevel::L2);
    let mut n1 = NodePresentation::for_element("n1", "s1", "state", 100.0, 120.0);
    n1.w = 160.0;
    n1.h = 80.0;
    let mut n2 = NodePresentation::for_element("n2", "s2", "state", 360.0, 120.0);
    n2.w = 160.0;
    n2.h = 80.0;
    diag.nodes = vec![n1, n2];

    // 1. 无显式句柄的默认右上角自环
    let e_self_default = make_edge("e_self_1", RelationKind::Transition, "n1", "n1", "retry");
    // 2. 即使显式传了同一句柄，也不退化为零长度线条
    let mut e_self_same_handle =
        make_edge("e_self_2", RelationKind::Transition, "n1", "n1", "heartbeat");
    e_self_same_handle.source_handle = Some("right-1".into());
    e_self_same_handle.target_handle = Some("right-1".into());
    // 3. 普通跨节点边指定精确锚点句柄 top-1 -> bottom-3
    let mut e_cross_handles = make_edge("e_cross", RelationKind::Transition, "n1", "n2", "finish");
    e_cross_handles.style = EdgeRouteStyle::Straight;
    e_cross_handles.source_handle = Some("right-2".into());
    e_cross_handles.target_handle = Some("left-2".into());

    diag.edges = vec![e_self_default, e_self_same_handle, e_cross_handles];
    doc.diagrams.insert("d_self".into(), diag);

    // 自动布局不应崩溃，且应保持分层正确（n1 在 n2 上游）与自环 waypoints 清空
    auto_layout_diagram(&mut doc, "d_self", false).unwrap();
    let d = &doc.diagrams["d_self"];
    assert_no_node_overlap(&d.nodes);
    assert!(d.nodes[1].y > d.nodes[0].y + d.nodes[0].h);
    assert!(d.edges[0].waypoints.is_empty());
    assert!(d.edges[1].waypoints.is_empty());

    let svg = export_svg(&doc, "d_self").unwrap();
    // 自环边必须输出合法 <path d="M ... Q ..."> 并带箭头标记与标签
    assert!(svg.contains(r#"data-edge-id="e_self_1""#));
    assert!(svg.contains(r#"data-edge-id="e_self_2""#));
    assert!(svg.contains("<path d=\"M "));
    assert!(svg.contains(" Q "));
    assert!(svg.contains("marker-end=\"url(#arrow-open)\""));
    assert!(svg.contains("retry"));
    assert!(svg.contains("heartbeat"));

    // 验证跨节点边的精确锚点坐标（right-2 -> left-2 位于各自垂直中点 y + h * 0.5）
    let n1_after = &d.nodes[0];
    let n2_after = &d.nodes[1];
    let expected_sx = n1_after.x + n1_after.w;
    let expected_sy = n1_after.y + n1_after.h * 0.5;
    let expected_tx = n2_after.x;
    let expected_ty = n2_after.y + n2_after.h * 0.5;
    let expected_pts = format!(
        "points=\"{expected_sx:.1},{expected_sy:.1} {expected_tx:.1},{expected_ty:.1}\""
    );
    assert!(
        svg.contains(&expected_pts),
        "SVG 中应包含精确句柄锚点连线 {expected_pts}，实际 SVG:\n{svg}"
    );
}

#[test]
fn conceptual_er_chen_layout_and_svg_export() {
    let mut doc = ProjectDocument::new("p_cer", "ConceptualER", "");

    let e_stu = SemanticElement::minimal("el_stu", SemanticKind::ErEntity, "Student");
    let mut e_grd = SemanticElement::minimal("el_grd", SemanticKind::ErEntity, "Guardian");
    e_grd.stereotypes = vec!["weak".into()];

    let mut a_pk = SemanticElement::minimal("el_a_pk", SemanticKind::ErAttribute, "student_id");
    a_pk.stereotypes = vec!["pk".into()];
    let mut a_mv = SemanticElement::minimal("el_a_mv", SemanticKind::ErAttribute, "phones");
    a_mv.stereotypes = vec!["multivalued".into()];
    let mut a_drv = SemanticElement::minimal("el_a_drv", SemanticKind::ErAttribute, "age");
    a_drv.stereotypes = vec!["derived".into()];

    let mut r_dep = SemanticElement::minimal("el_r_dep", SemanticKind::ErRelationship, "DependsOn");
    r_dep.stereotypes = vec!["identifying".into()];

    for el in [e_stu, e_grd, a_pk, a_mv, a_drv, r_dep] {
        doc.elements.insert(el.id.clone(), el);
    }

    let mut rel_total = SemanticRelation {
        id: "rel_total".into(),
        kind: RelationKind::ErLink,
        name: "N".into(),
        logical_name: None,
        source_id: "el_r_dep".into(),
        target_id: "el_grd".into(),
        stereotype: Some("total".into()),
        guard: None,
        effect: None,
        source_end: RelationEnd::default(),
        target_end: RelationEnd::default(),
    };
    rel_total.stereotype = Some("total".into());
    doc.relations.insert(rel_total.id.clone(), rel_total);

    let mut d_cer = DiagramDocument::empty(
        "d_cer",
        DiagramKind::EntityRelationship,
        "ChenER",
        DiagramLevel::L1,
    );
    d_cer.er_display_mode = ErDisplayMode::Conceptual;
    d_cer.nodes = vec![
        NodePresentation::for_element("n_stu", "el_stu", "er_entity", 0.0, 0.0),
        NodePresentation::for_element("n_apk", "el_a_pk", "er_attribute", 0.0, 0.0),
        NodePresentation::for_element("n_amv", "el_a_mv", "er_attribute", 0.0, 0.0),
        NodePresentation::for_element("n_adrv", "el_a_drv", "er_attribute", 0.0, 0.0),
        NodePresentation::for_element("n_rdep", "el_r_dep", "er_relationship", 0.0, 0.0),
        NodePresentation::for_element("n_grd", "el_grd", "er_entity", 0.0, 0.0),
    ];
    let mut e_total = make_edge("ed_tot", RelationKind::ErLink, "n_rdep", "n_grd", "N");
    e_total.relation_id = Some("rel_total".into());
    e_total.style = EdgeRouteStyle::Straight;
    d_cer.edges = vec![
        make_edge("ed_pk", RelationKind::ErLink, "n_stu", "n_apk", ""),
        make_edge("ed_mv", RelationKind::ErLink, "n_stu", "n_amv", ""),
        make_edge("ed_drv", RelationKind::ErLink, "n_stu", "n_adrv", ""),
        make_edge("ed_1", RelationKind::ErLink, "n_stu", "n_rdep", "1"),
        e_total,
    ];
    for e in &mut d_cer.edges {
        e.style = EdgeRouteStyle::Straight;
    }
    doc.diagrams.insert("d_cer".into(), d_cer);

    auto_layout_diagram(&mut doc, "d_cer", false).unwrap();
    assert_no_node_overlap(&doc.diagrams["d_cer"].nodes);

    let svg = export_svg(&doc, "d_cer").unwrap();
    assert!(svg.contains("<ellipse"));
    assert!(svg.contains("text-decoration=\"underline\""));
    assert!(svg.contains("stroke-dasharray=\"5,3\""));
    assert!(svg.contains("<polygon"));
    // 弱实体双线外框与双菱形 + 全参与双实线（stroke-width="4.6"）
    assert!(svg.contains("stroke-width=\"4.6\""));
    assert!(svg.contains("Student"));
    assert!(svg.contains("DependsOn"));

    let mmd = export_mermaid(&doc, "d_cer").unwrap();
    assert!(mmd.starts_with("erDiagram\n"));

    // 验证 Flowchart 图种接入 Sugiyama 布局与 DfdAnchor 圆圈渲染
    doc.elements.insert(
        "anc".into(),
        SemanticElement::minimal("anc", SemanticKind::DfdAnchor, "A1"),
    );
    doc.elements.insert(
        "act".into(),
        SemanticElement::minimal("act", SemanticKind::Action, "CheckStock"),
    );
    let mut d_fc =
        DiagramDocument::empty("d_fc", DiagramKind::Flowchart, "Flow", DiagramLevel::L1);
    d_fc.nodes = vec![
        NodePresentation::for_element("na", "anc", "dfd_anchor", 0.0, 0.0),
        NodePresentation::for_element("nb", "act", "action", 0.0, 0.0),
    ];
    d_fc.edges = vec![make_edge("ef1", RelationKind::ControlFlow, "na", "nb", "go")];
    doc.diagrams.insert("d_fc".into(), d_fc);
    auto_layout_diagram(&mut doc, "d_fc", false).unwrap();
    assert_no_node_overlap(&doc.diagrams["d_fc"].nodes);
    let fc_svg = export_svg(&doc, "d_fc").unwrap();
    assert!(fc_svg.contains("<circle"));
    assert!(fc_svg.contains("CheckStock"));
}

#[test]
fn sequence_activation_bars_horizontal_edges_and_self_loop_svg() {
    let mut doc = ProjectDocument::new("p_seq_act", "SeqActivation", "");
    doc.elements
        .insert("l1".into(), SemanticElement::minimal("l1", SemanticKind::Lifeline, "Gateway"));
    doc.elements
        .insert("l2".into(), SemanticElement::minimal("l2", SemanticKind::Lifeline, "OrderSvc"));
    doc.elements
        .insert("cf".into(), SemanticElement::minimal("cf", SemanticKind::CombinedFragment, "alt"));

    let mut diag = DiagramDocument::empty("d_seq_a", DiagramKind::Sequence, "SeqAct", DiagramLevel::L1);
    // 刻意构造较窄的初始 CombinedFragment，验证 layout_sequence 自动跨越多生命线不悬空窄框
    let mut n_cf = NodePresentation::for_element("n_cf", "cf", "combined_fragment", 60.0, 140.0);
    n_cf.w = 120.0;
    n_cf.h = 100.0;
    n_cf.custom_guard = Some("valid".into());

    diag.nodes = vec![
        NodePresentation::for_element("n1", "l1", "lifeline", 0.0, 0.0),
        NodePresentation::for_element("n2", "l2", "lifeline", 0.0, 0.0),
        n_cf,
    ];
    diag.edges = vec![
        make_edge("m1", RelationKind::SyncMessage, "n1", "n2", "submit()"),
        make_edge("m_self", RelationKind::SyncMessage, "n2", "n2", "validateToken()"),
        make_edge("m2", RelationKind::ReturnMessage, "n2", "n1", "ok"),
    ];
    doc.diagrams.insert("d_seq_a".into(), diag);

    auto_layout_diagram(&mut doc, "d_seq_a", false).unwrap();
    let d = &doc.diagrams["d_seq_a"];
    let ll1 = &d.nodes[0];
    let ll2 = &d.nodes[1];
    let cf = &d.nodes[2];
    assert!(cf.x < ll1.x && cf.x + cf.w > ll2.x + ll2.w);
    assert!(
        ll1.x - cf.x >= 80.0,
        "CombinedFragment 应向最左生命线左侧外扩充足留白避免文字被激活条遮挡，实际左留白={:.1}",
        ll1.x - cf.x
    );

    let svg = export_svg(&doc, "d_seq_a").unwrap();
    // 验证标准 10px 宽 Activation 矩形框
    assert!(svg.contains(r#"class="seq-activation""#));
    assert!(svg.contains(r#"width="10.0""#));
    assert!(svg.contains(r#"data-activation-lifeline="n1""#));
    assert!(svg.contains(r#"data-activation-lifeline="n2""#));

    // 验证 m1 严格水平连接激活条侧边（ll1 中心 + 5 到 ll2 中心 - 5）
    let scx = ll1.x + ll1.w / 2.0;
    let tcx = ll2.x + ll2.w / 2.0;
    let y0 = d.edges[0].y_offset.unwrap();
    let expected_m1 = format!(
        "points=\"{:.1},{:.1} {:.1},{:.1}\"",
        scx + 5.0,
        y0,
        tcx - 5.0,
        y0
    );
    assert!(
        svg.contains(&expected_m1),
        "消息应水平连接 10px 激活条侧边 {expected_m1}，实际 SVG:\n{svg}"
    );

    // 验证自调用折线从激活条右侧边出发且包含向右对齐标签
    let y_self = d.edges[1].y_offset.unwrap();
    let expected_self_start = format!("M {:.1} {:.1}", tcx + 5.0, y_self);
    assert!(
        svg.contains(&expected_self_start),
        "自调用折线应从激活条右侧边 {expected_self_start} 出发"
    );
    assert!(svg.contains("validateToken()"));
    assert!(svg.contains(r#"text-anchor="start""#));
}

#[test]
fn parallel_bidirectional_edges_normal_offset_no_overlap() {
    let mut doc = ProjectDocument::new("p_par", "ParallelEdges", "");
    doc.elements
        .insert("p1".into(), SemanticElement::minimal("p1", SemanticKind::ExternalEntity, "买家端"));
    doc.elements
        .insert("p2".into(), SemanticElement::minimal("p2", SemanticKind::Process, "订单核心"));

    let mut d_dfd = DiagramDocument::empty("d_par", DiagramKind::DataFlow, "BiDFD", DiagramLevel::L0);
    d_dfd.nodes = vec![
        NodePresentation::for_element("n1", "p1", "external_entity", 0.0, 0.0),
        NodePresentation::for_element("n2", "p2", "process", 0.0, 0.0),
    ];
    let mut e_fwd = make_edge("e_fwd", RelationKind::DataFlow, "n1", "n2", "下单请求");
    e_fwd.style = EdgeRouteStyle::Straight;
    let mut e_rev = make_edge("e_rev", RelationKind::DataFlow, "n2", "n1", "订单回执");
    e_rev.style = EdgeRouteStyle::Straight;
    d_dfd.edges = vec![e_fwd, e_rev];
    doc.diagrams.insert("d_par".into(), d_dfd);

    auto_layout_diagram(&mut doc, "d_par", false).unwrap();
    let d = &doc.diagrams["d_par"];
    assert_eq!(d.edges[0].waypoints.len(), 4);
    assert_eq!(d.edges[1].waypoints.len(), 4);
    // 两条双向边的中段控制点必须向法向两侧错开（距离 > 20px）
    let c0 = d.edges[0].waypoints[1];
    let c1 = d.edges[1].waypoints[2];
    let dist = ((c0.x - c1.x).powi(2) + (c0.y - c1.y).powi(2)).sqrt();
    assert!(dist > 20.0, "平行双向边控制点应明显分离，实际距离={dist:.1}");

    let svg = export_svg(&doc, "d_par").unwrap();
    assert!(svg.contains("下单请求"));
    assert!(svg.contains("订单回执"));
    // 提取两条 <polyline points="..."> 并确认路径绝不相同
    let polylines: Vec<&str> = svg
        .lines()
        .filter(|l| l.contains("<polyline points="))
        .collect();
    assert_eq!(polylines.len(), 2);
    assert_ne!(polylines[0], polylines[1]);

    // 提取两个 <text ...> 坐标确认标签绝不重叠
    let label_lines: Vec<&str> = svg
        .lines()
        .filter(|l| l.contains("下单请求") || l.contains("订单回执"))
        .collect();
    assert_eq!(label_lines.len(), 2);
    let extract_xy = |line: &str| -> (f64, f64) {
        let x_start = line.find("x=\"").unwrap() + 3;
        let x_end = line[x_start..].find('"').unwrap() + x_start;
        let y_start = line.find("y=\"").unwrap() + 3;
        let y_end = line[y_start..].find('"').unwrap() + y_start;
        (
            line[x_start..x_end].parse::<f64>().unwrap(),
            line[y_start..y_end].parse::<f64>().unwrap(),
        )
    };
    let (lx0, ly0) = extract_xy(label_lines[0]);
    let (lx1, ly1) = extract_xy(label_lines[1]);
    assert!(
        ((lx0 - lx1).powi(2) + (ly0 - ly1).powi(2)).sqrt() > 16.0,
        "两条平行边文字标签位置不应重叠: ({lx0}, {ly0}) vs ({lx1}, {ly1})"
    );
}

#[test]
fn sequence_message_hierarchical_numbering_and_fragment_transparent_svg() {
    let mut doc = ProjectDocument::new("p_seq_num", "SeqNumbering", "");
    doc.elements
        .insert("l1".into(), SemanticElement::minimal("l1", SemanticKind::Lifeline, "Buyer"));
    doc.elements
        .insert("l2".into(), SemanticElement::minimal("l2", SemanticKind::Lifeline, "OrderSvc"));
    doc.elements
        .insert("l3".into(), SemanticElement::minimal("l3", SemanticKind::Lifeline, "StockSvc"));
    doc.elements
        .insert("cf".into(), SemanticElement::minimal("cf", SemanticKind::CombinedFragment, "alt"));

    let mut diag =
        DiagramDocument::empty("d_seq_num", DiagramKind::Sequence, "CheckoutSeq", DiagramLevel::L2);
    let mut n1 = NodePresentation::for_element("n1", "l1", "lifeline", 40.0, 48.0);
    n1.w = 130.0;
    n1.h = 360.0;
    let mut n2 = NodePresentation::for_element("n2", "l2", "lifeline", 240.0, 48.0);
    n2.w = 130.0;
    n2.h = 360.0;
    let mut n3 = NodePresentation::for_element("n3", "l3", "lifeline", 440.0, 48.0);
    n3.w = 130.0;
    n3.h = 360.0;
    let mut n_cf = NodePresentation::for_element("n_cf", "cf", "combined_fragment", 20.0, 145.0);
    n_cf.w = 570.0;
    n_cf.h = 150.0;
    n_cf.custom_guard = Some("inStock".into());

    let mk_seq_edge = |id: &str, kind: RelationKind, src: &str, tgt: &str, label: &str, y: f64| {
        let mut e = make_edge(id, kind, src, tgt, label);
        e.y_offset = Some(y);
        e
    };

    diag.nodes = vec![n1, n2, n3, n_cf];
    diag.edges = vec![
        mk_seq_edge("m1", RelationKind::SyncMessage, "n1", "n2", "placeOrder(buyerId)", 120.0),
        mk_seq_edge("m2", RelationKind::SyncMessage, "n2", "n3", "reserveStock(items)", 168.0),
        mk_seq_edge("r2", RelationKind::ReturnMessage, "n3", "n2", "reservedOk", 208.0),
        mk_seq_edge("m3", RelationKind::SyncMessage, "n2", "n3", "confirmStock()", 248.0),
        mk_seq_edge("r1", RelationKind::ReturnMessage, "n2", "n1", "orderReceipt", 292.0),
        mk_seq_edge("m4", RelationKind::SyncMessage, "n1", "n2", "2: notifyBuyer()", 338.0),
    ];
    doc.diagrams.insert("d_seq_num".into(), diag);

    let svg = export_svg(&doc, "d_seq_num").unwrap();
    // 非返回消息按层级栈精确编号，返回消息不编号不占号，已带前缀时不重复拼接
    assert!(svg.contains("1: placeOrder(buyerId)"));
    assert!(svg.contains("1.1: reserveStock(items)"));
    assert!(svg.contains("1.2: confirmStock()"));
    assert!(svg.contains("2: notifyBuyer()"));
    assert!(!svg.contains("2: 2: notifyBuyer()"));
    assert!(svg.contains(">reservedOk<"));
    assert!(svg.contains(">orderReceipt<"));
    assert!(!svg.contains("1.3:"));
    assert!(!svg.contains("3:"));

    // CombinedFragment 主矩形必须使用 fill="none" 避免遮挡内部生命线与消息
    let cf_section_start = svg.find(r#"data-node-id="n_cf""#).unwrap();
    let cf_section_end = svg[cf_section_start..].find("</g>").unwrap() + cf_section_start;
    let cf_svg = &svg[cf_section_start..cf_section_end];
    assert!(cf_svg.contains(r#"<rect "#) && cf_svg.contains(r#"fill="none""#));
    assert!(cf_svg.contains(r#"<polygon "#) && cf_svg.contains(r##"fill="#E2E8F0""##));
    // CombinedFragment 应绘制在激活条之后，防止分割线/守卫文字被激活条遮挡
    let act_pos = svg.find(r#"class="seq-activation""#).unwrap();
    assert!(
        cf_section_start > act_pos,
        "CombinedFragment SVG 层叠顺序应高于激活条"
    );
}

#[test]
fn uml2_component_3d_node_open_datastore_and_clip_svg() {
    let mut doc = ProjectDocument::new("p_details", "SvgDetails", "");

    doc.elements.insert(
        "abs".into(),
        SemanticElement::minimal("abs", SemanticKind::AbstractClass, "AbstractOrder"),
    );
    doc.elements.insert(
        "cmp".into(),
        SemanticElement::minimal("cmp", SemanticKind::Component, "OrderEngine"),
    );
    doc.elements.insert(
        "nd".into(),
        SemanticElement::minimal("nd", SemanticKind::Node, "AppClusterNode"),
    );
    let mut ds = SemanticElement::minimal("ds", SemanticKind::DataStore, "OrderLedger");
    ds.code = Some("D1".into());
    doc.elements.insert("ds".into(), ds);
    doc.elements.insert(
        "uc".into(),
        SemanticElement::minimal("uc", SemanticKind::UseCase, "SubmitOrder"),
    );
    doc.elements.insert(
        "rel_node".into(),
        SemanticElement::minimal("rel_node", SemanticKind::ErRelationship, "Owns"),
    );

    let mut diag = DiagramDocument::empty("d_details", DiagramKind::Deployment, "Arch", DiagramLevel::L1);
    let mut n_abs = NodePresentation::for_element("n_abs", "abs", "abstract_class", 40.0, 40.0);
    n_abs.w = 180.0;
    n_abs.h = 84.0;
    let mut n_cmp = NodePresentation::for_element("n_cmp", "cmp", "component", 280.0, 40.0);
    n_cmp.w = 190.0;
    n_cmp.h = 84.0;
    let mut n_nd = NodePresentation::for_element("n_nd", "nd", "node", 530.0, 40.0);
    n_nd.w = 190.0;
    n_nd.h = 84.0;
    let mut n_ds = NodePresentation::for_element("n_ds", "ds", "data_store", 40.0, 200.0);
    n_ds.w = 180.0;
    n_ds.h = 54.0;
    let mut n_uc = NodePresentation::for_element("n_uc", "uc", "use_case", 300.0, 200.0);
    n_uc.w = 160.0;
    n_uc.h = 70.0;
    let mut n_rel = NodePresentation::for_element("n_rel", "rel_node", "er_relationship", 540.0, 200.0);
    n_rel.w = 140.0;
    n_rel.h = 76.0;

    diag.nodes = vec![n_abs, n_cmp, n_nd, n_ds, n_uc, n_rel];

    let mut e_gen = make_edge("e_gen", RelationKind::Generalization, "n_cmp", "n_abs", "");
    e_gen.style = EdgeRouteStyle::Straight;
    let mut e_agg = make_edge("e_agg", RelationKind::Aggregation, "n_nd", "n_cmp", "");
    e_agg.style = EdgeRouteStyle::Straight;
    let mut e_df = make_edge("e_df", RelationKind::DataFlow, "n_ds", "n_uc", "writes");
    e_df.style = EdgeRouteStyle::Straight;
    let mut e_diag = make_edge("e_diag", RelationKind::Association, "n_uc", "n_rel", "");
    e_diag.style = EdgeRouteStyle::Straight;

    diag.edges = vec![e_gen, e_agg, e_df, e_diag];
    doc.diagrams.insert("d_details".into(), diag);

    let svg = export_svg(&doc, "d_details").unwrap();

    // 1. 抽象类类名斜体
    assert!(svg.contains(r#"font-style="italic""#));

    // 2. UML 2.x Component 右上角 16×16 小组件图标（主体宽12 + 两只左侧小耳）
    assert!(svg.contains(r#"class="uml-component-icon""#));
    assert!(svg.contains(r##"width="12.0" height="16.0" fill="#FFFFFF""##));
    assert!(svg.contains(r##"width="8.0" height="4.0" fill="#FFFFFF""##));

    // 3. Node 部署节点右上 45° 斜二测 3D 立方体轮廓
    assert!(svg.contains(r#"class="uml-node-top""#));
    assert!(svg.contains(r#"class="uml-node-side""#));
    assert!(svg.contains(r#"class="uml-node-front""#));

    // 4. DataStore 右开口（M x+w y H x V y+h H x+w，无闭合右边框）
    assert!(svg.contains(r#"class="dfd-datastore-outline" d="M 220.0 200.0 H 40.0 V 254.0 H 220.0""#));
    assert!(svg.contains(">D1<"));

    // 5. 空心三角/空心菱形不透底白底与 DataFlow 开放箭头
    assert!(svg.contains(r##"<marker id="arrow-hollow-triangle" viewBox="0 0 14 14" refX="12.5""##));
    assert!(svg.contains(r##"<marker id="diamond-hollow" viewBox="0 0 16 12" refX="1.5" refY="6" markerWidth="14" markerHeight="10" orient="auto">"##));
    assert!(svg.contains(r##"marker-end="url(#arrow-open)""##));

    // 6. 椭圆/菱形射线裁剪：n_uc (cx=380, cy=235) 与 n_rel (cx=610, cy=238) 连线端点
    // 绝不应该停在外接矩形左右竖边（460.0 或 540.0）外悬空，而应精确落在椭圆/菱形轮廓上
    let diag_edge_start = svg.find(r#"data-edge-id="e_diag""#).unwrap();
    let diag_edge_end = svg[diag_edge_start..].find("</g>").unwrap() + diag_edge_start;
    let diag_edge_svg = &svg[diag_edge_start..diag_edge_end];
    assert!(diag_edge_svg.contains("points=\""));
    let pts_start = diag_edge_svg.find("points=\"").unwrap() + 8;
    let pts_end = diag_edge_svg[pts_start..].find('"').unwrap() + pts_start;
    let coords: Vec<f64> = diag_edge_svg[pts_start..pts_end]
        .split([' ', ','])
        .map(|s| s.parse::<f64>().unwrap())
        .collect();
    let (sx, sy, tx, ty) = (coords[0], coords[1], coords[2], coords[3]);
    // 椭圆方程验证：((sx - 380)/80)^2 + ((sy - 235)/35)^2 ≈ 1.0
    let ellipse_val = ((sx - 380.0) / 80.0).powi(2) + ((sy - 235.0) / 35.0).powi(2);
    assert!(
        (ellipse_val - 1.0).abs() < 0.02,
        "UseCase 椭圆射线裁剪点 ({sx}, {sy}) 未落在椭圆边界上: {ellipse_val}"
    );
    // 菱形方程验证：|tx - 610|/70 + |ty - 238|/38 ≈ 1.0
    let diamond_val = (tx - 610.0).abs() / 70.0 + (ty - 238.0).abs() / 38.0;
    assert!(
        (diamond_val - 1.0).abs() < 0.02,
        "ErRelationship 菱形射线裁剪点 ({tx}, {ty}) 未落在菱形边界上: {diamond_val}"
    );
}

#[test]
fn swimlane_columns_never_overlap_and_usecase_stays_compact_aspect_ratio() {
    // 1. 4 泳道跨道往返活动图：泳道矩形必须左右并排零重叠、等高且子节点全在所属泳道内
    let mut act_doc = ProjectDocument::new("p_act", "SwimlaneTest", "");
    for i in 1..=4 {
        act_doc.elements.insert(
            format!("lane{i}"),
            SemanticElement::minimal(format!("lane{i}"), SemanticKind::Swimlane, format!("泳道{i}")),
        );
    }
    for i in 1..=6 {
        act_doc.elements.insert(
            format!("a{i}"),
            SemanticElement::minimal(format!("a{i}"), SemanticKind::Action, format!("处理步骤{i}")),
        );
    }
    let mut act_diag = DiagramDocument::empty("d_act", DiagramKind::Activity, "跨端流程", DiagramLevel::L1);
    for i in 1..=4 {
        act_diag.nodes.push(NodePresentation::for_element(
            format!("nl{i}"),
            format!("lane{i}"),
            "swimlane",
            0.0,
            0.0,
        ));
    }
    let lane_assign = [1, 2, 1, 3, 4, 2];
    for i in 1..=6 {
        let mut np = NodePresentation::for_element(format!("na{i}"), format!("a{i}"), "action", 0.0, 0.0);
        np.parent_node_id = Some(format!("nl{}", lane_assign[i - 1]));
        act_diag.nodes.push(np);
    }
    for i in 1..6 {
        act_diag.edges.push(make_edge(
            &format!("e{i}"),
            RelationKind::ControlFlow,
            &format!("na{i}"),
            &format!("na{}", i + 1),
            "",
        ));
    }
    act_doc.diagrams.insert("d_act".into(), act_diag);
    auto_layout_diagram(&mut act_doc, "d_act", false).unwrap();

    let d_act = &act_doc.diagrams["d_act"];
    let lanes: Vec<&NodePresentation> = d_act.nodes.iter().filter(|n| n.node_type == "swimlane").collect();
    assert_eq!(lanes.len(), 4);
    for i in 0..4 {
        assert!((lanes[i].y - lanes[0].y).abs() < 1e-6);
        assert!((lanes[i].h - lanes[0].h).abs() < 1e-6);
        if i + 1 < 4 {
            assert!(
                lanes[i].x + lanes[i].w <= lanes[i + 1].x,
                "泳道 {} ({}..{}) 与 {} ({}) 发生重叠",
                i,
                lanes[i].x,
                lanes[i].x + lanes[i].w,
                i + 1,
                lanes[i + 1].x
            );
        }
    }
    for n in d_act.nodes.iter().filter(|n| n.node_type != "swimlane") {
        let p = lanes.iter().find(|l| l.id == n.parent_node_id.as_deref().unwrap()).unwrap();
        assert!(n.x >= p.x && n.x + n.w <= p.x + p.w);
        assert!(n.y >= p.y && n.y + n.h <= p.y + p.h);
    }

    // 2. 16 用例 + 5 Actor 用例图：左右分栏 + 边界内多列，整体宽高比保持紧凑（< 2.5）
    let mut uc_doc = ProjectDocument::new("p_uc", "UseCaseCompact", "");
    uc_doc.elements.insert(
        "bnd".into(),
        SemanticElement::minimal("bnd", SemanticKind::SystemBoundary, "系统边界"),
    );
    let actor_names = ["老人", "家属", "管理员", "智能体硬件Gateway", "外部支付网关"];
    for (i, nm) in actor_names.iter().enumerate() {
        uc_doc.elements.insert(
            format!("act{i}"),
            SemanticElement::minimal(format!("act{i}"), SemanticKind::Actor, *nm),
        );
    }
    for i in 1..=16 {
        uc_doc.elements.insert(
            format!("uc{i}"),
            SemanticElement::minimal(format!("uc{i}"), SemanticKind::UseCase, format!("核心业务用例{i}")),
        );
    }
    let mut uc_diag = DiagramDocument::empty("d_uc", DiagramKind::UseCase, "总览", DiagramLevel::L0);
    uc_diag.nodes.push(NodePresentation::for_element("nbnd", "bnd", "system_boundary", 0.0, 0.0));
    for i in 0..5 {
        uc_diag.nodes.push(NodePresentation::for_element(
            format!("na{i}"),
            format!("act{i}"),
            "actor",
            0.0,
            0.0,
        ));
    }
    for i in 1..=16 {
        let mut ucn = NodePresentation::for_element(format!("nuc{i}"), format!("uc{i}"), "use_case", 0.0, 0.0);
        ucn.parent_node_id = Some("nbnd".into());
        uc_diag.nodes.push(ucn);
        let a_idx = (i - 1) % 5;
        uc_diag.edges.push(make_edge(
            &format!("eu{i}"),
            RelationKind::Association,
            &format!("na{a_idx}"),
            &format!("nuc{i}"),
            "",
        ));
    }
    uc_doc.diagrams.insert("d_uc".into(), uc_diag);
    auto_layout_diagram(&mut uc_doc, "d_uc", false).unwrap();

    let d_uc = &uc_doc.diagrams["d_uc"];
    let min_x = d_uc.nodes.iter().map(|n| n.x).fold(f64::INFINITY, f64::min);
    let max_x = d_uc.nodes.iter().map(|n| n.x + n.w).fold(f64::NEG_INFINITY, f64::max);
    let min_y = d_uc.nodes.iter().map(|n| n.y).fold(f64::INFINITY, f64::min);
    let max_y = d_uc.nodes.iter().map(|n| n.y + n.h).fold(f64::NEG_INFINITY, f64::max);
    let ratio = (max_x - min_x) / (max_y - min_y).max(1.0);
    assert!(ratio < 2.5, "16 用例图宽高比过高: {ratio:.2} ({}x{})", max_x - min_x, max_y - min_y);

    // 3. 25 个独立类自适应网格折行，严禁横向拉成 5000px+ 扁担图
    let mut cls_doc = ProjectDocument::new("p_cls", "GridWrap", "");
    let mut cls_diag = DiagramDocument::empty("d_cls", DiagramKind::Class, "Large", DiagramLevel::L1);
    for i in 1..=25 {
        cls_doc.elements.insert(
            format!("c{i}"),
            SemanticElement::minimal(format!("c{i}"), SemanticKind::Class, format!("DomainEntity{i}")),
        );
        cls_diag.nodes.push(NodePresentation::for_element(
            format!("nc{i}"),
            format!("c{i}"),
            "class",
            0.0,
            0.0,
        ));
    }
    cls_doc.diagrams.insert("d_cls".into(), cls_diag);
    auto_layout_diagram(&mut cls_doc, "d_cls", false).unwrap();
    let d_cls = &cls_doc.diagrams["d_cls"];
    assert_no_node_overlap(&d_cls.nodes);
    let cls_w = d_cls.nodes.iter().map(|n| n.x + n.w).fold(0.0, f64::max);
    assert!(cls_w < 2200.0, "25 类自适应折行后宽度仍过高: {cls_w}");
}

#[test]
fn orthogonal_routing_avoids_multi_obstacles_and_separates_corridor_tracks() {
    let mut doc = ProjectDocument::new("p_ortho", "OrthoCorridor", "");
    for (id, name, logic) in [
        ("ea", "TopAnchor", Some("顶层入口")),
        ("eb", "TopPeer", Some("顶层协作者")),
        ("em1", "MidBlockerOne", Some("中层障碍一")),
        ("em2", "MidBlockerTwo", Some("中层障碍二")),
        ("ec", "BottomTargetOne", Some("底层目标一")),
        ("ed", "BottomTargetTwo", Some("底层目标二")),
    ] {
        let mut el = SemanticElement::minimal(id, SemanticKind::Class, name);
        el.logical_name = logic.map(str::to_string);
        doc.elements.insert(id.into(), el);
    }

    let mut diag = DiagramDocument::empty(
        "d_ortho",
        DiagramKind::Class,
        "CorridorAvoidance",
        DiagramLevel::L1,
    );
    let make_pinned = |id: &str, eid: &str, x: f64, y: f64| {
        let mut n = NodePresentation::for_element(id, eid, "class", x, y);
        n.w = 180.0;
        n.h = 80.0;
        n.pinned = true;
        n
    };
    diag.nodes = vec![
        make_pinned("na", "ea", 120.0, 60.0),
        make_pinned("nb", "eb", 400.0, 60.0),
        // 两个中层障碍横亘在顶层和底层之间，阻断直达廊道
        make_pinned("nm1", "em1", 100.0, 230.0),
        make_pinned("nm2", "em2", 340.0, 230.0),
        make_pinned("nc", "ec", 120.0, 410.0),
        make_pinned("nd", "ed", 400.0, 410.0),
    ];
    diag.edges = vec![
        // 从同一顶层或不同顶层跨障碍连到底层，以及共享同层/跨层走廊的多条边
        make_edge("e_ac", RelationKind::Association, "na", "nc", "路径AC"),
        make_edge("e_ad", RelationKind::Association, "na", "nd", "路径AD"),
        make_edge("e_bc", RelationKind::Dependency, "nb", "nc", "路径BC"),
        make_edge("e_bd", RelationKind::Dependency, "nb", "nd", "路径BD"),
    ];
    doc.diagrams.insert("d_ortho".into(), diag);

    auto_layout_diagram(&mut doc, "d_ortho", true).unwrap();
    let d = &doc.diagrams["d_ortho"];

    // 1. 端口分散校验：从 na 出发的两条边 (e_ac, e_ad) 出口 X 不得重叠
    let sx_ac = d.edges[0].waypoints.first().unwrap().x;
    let sx_ad = d.edges[1].waypoints.first().unwrap().x;
    assert!(
        (sx_ac - sx_ad).abs() > 12.0,
        "同节点多条出边必须均匀分散端口，实际 sx_ac={sx_ac}, sx_ad={sx_ad}"
    );

    // 2. 多障碍物零穿模校验：任何正交折线段绝不穿越任何非源非目标实体矩形
    for edge in &d.edges {
        assert!(edge.waypoints.len() >= 2);
        for seg in edge.waypoints.windows(2) {
            let (p0, p1) = (seg[0], seg[1]);
            for node in &d.nodes {
                if node.id == edge.source_node_id || node.id == edge.target_node_id {
                    continue;
                }
                let rx0 = node.x;
                let ry0 = node.y;
                let rx1 = node.x + node.w;
                let ry1 = node.y + node.h;
                let hits = if (p0.x - p1.x).abs() < 1e-3 {
                    let y_lo = p0.y.min(p1.y);
                    let y_hi = p0.y.max(p1.y);
                    p0.x > rx0 && p0.x < rx1 && y_hi > ry0 && y_lo < ry1
                } else if (p0.y - p1.y).abs() < 1e-3 {
                    let x_lo = p0.x.min(p1.x);
                    let x_hi = p0.x.max(p1.x);
                    p0.y > ry0 && p0.y < ry1 && x_hi > rx0 && x_lo < rx1
                } else {
                    false
                };
                assert!(
                    !hits,
                    "边 `{}` 线段 ({:.1},{:.1})->({:.1},{:.1}) 穿透了障碍节点 `{}` ({:.1},{:.1},{:.1},{:.1})",
                    edge.id, p0.x, p0.y, p1.x, p1.y, node.id, node.x, node.y, node.w, node.h
                );
            }
        }
    }

    // 3. 走廊轨道分离校验：再构造一组在无障碍水平走廊内投影重叠的跨层边，验证 mid_y 互不重合
    let mut doc2 = ProjectDocument::new("p_corr", "CorridorTracks", "");
    for i in 1..=6 {
        doc2.elements.insert(
            format!("c{i}"),
            SemanticElement::minimal(format!("c{i}"), SemanticKind::Class, format!("Cls{i}")),
        );
    }
    let mut d2 = DiagramDocument::empty("d_corr", DiagramKind::Class, "Tracks", DiagramLevel::L1);
    let mk_p = |id: &str, eid: &str, x: f64, y: f64| {
        let mut n = NodePresentation::for_element(id, eid, "class", x, y);
        n.w = 140.0;
        n.h = 60.0;
        n.pinned = true;
        n
    };
    d2.nodes = vec![
        mk_p("t1", "c1", 60.0, 60.0),
        mk_p("t2", "c2", 280.0, 60.0),
        mk_p("t3", "c3", 500.0, 60.0),
        mk_p("b1", "c4", 60.0, 220.0),
        mk_p("b2", "c5", 280.0, 220.0),
        mk_p("b3", "c6", 500.0, 220.0),
    ];
    d2.edges = vec![
        make_edge("e1", RelationKind::Association, "t1", "b3", "L1"),
        make_edge("e2", RelationKind::Association, "t3", "b1", "L2"),
        make_edge("e3", RelationKind::Association, "t2", "b3", "L3"),
    ];
    doc2.diagrams.insert("d_corr".into(), d2);
    auto_layout_diagram(&mut doc2, "d_corr", true).unwrap();
    let d_corr = &doc2.diagrams["d_corr"];
    let mid_ys: Vec<f64> = d_corr
        .edges
        .iter()
        .map(|e| e.waypoints[1].y)
        .collect();
    for i in 0..mid_ys.len() {
        for j in (i + 1)..mid_ys.len() {
            assert!(
                (mid_ys[i] - mid_ys[j]).abs() >= 17.5,
                "同走廊重叠边的水平轨道 mid_y 不应重合，实际 {:?} ",
                mid_ys
            );
        }
    }

    // 4. 验证 DFD 前缀去重、时序图双重编号清理、Note 正文回退与双语标题渲染
    let mut doc3 = ProjectDocument::new("p_exp", "ExportDetails", "");
    let mut ds = SemanticElement::minimal("ds", SemanticKind::DataStore, "D1 日志库");
    ds.code = Some("D1".into());
    ds.logical_name = Some("D1 安全与起夜事件日志库".into());
    let mut note = SemanticElement::minimal("nt", SemanticKind::Note, "FallbackName");
    note.description = "批注正文内容".into();
    doc3.elements.insert("ds".into(), ds);
    doc3.elements.insert("nt".into(), note);
    let mut d_dfd = DiagramDocument::empty("d_dfd", DiagramKind::DataFlow, "DFD", DiagramLevel::L1);
    let mut n_nt = NodePresentation::for_element("n_nt", "nt", "note", 300.0, 60.0);
    n_nt.custom_title = Some("   ".into()); // 空白 custom_title 应回退到 description
    d_dfd.nodes = vec![
        NodePresentation::for_element("n_ds", "ds", "data_store", 40.0, 60.0),
        n_nt,
    ];
    doc3.diagrams.insert("d_dfd".into(), d_dfd);
    let dfd_svg = export_svg(&doc3, "d_dfd").unwrap();
    assert!(dfd_svg.contains(">D1<"));
    assert!(dfd_svg.contains(">安全与起夜事件日志库<"));
    assert!(!dfd_svg.contains(">D1 安全与起夜事件日志库<"));
    assert!(dfd_svg.contains(">批注正文内容<"));

    // 时序图手写编号 4a: 剥离验证
    doc3.elements
        .insert("l1".into(), SemanticElement::minimal("l1", SemanticKind::Lifeline, "A"));
    doc3.elements
        .insert("l2".into(), SemanticElement::minimal("l2", SemanticKind::Lifeline, "B"));
    let mut d_sq = DiagramDocument::empty("d_sq", DiagramKind::Sequence, "Seq", DiagramLevel::L2);
    d_sq.nodes = vec![
        NodePresentation::for_element("nl1", "l1", "lifeline", 40.0, 48.0),
        NodePresentation::for_element("nl2", "l2", "lifeline", 260.0, 48.0),
    ];
    let mut m1 = make_edge("m1", RelationKind::SyncMessage, "nl1", "nl2", "1.1a: auth()");
    m1.y_offset = Some(120.0);
    let mut m2 = make_edge("m2", RelationKind::SyncMessage, "nl1", "nl2", "4a: notify()");
    m2.y_offset = Some(180.0);
    d_sq.edges = vec![m1, m2];
    doc3.diagrams.insert("d_sq".into(), d_sq);
    let sq_svg = export_svg(&doc3, "d_sq").unwrap();
    assert!(sq_svg.contains("1: auth()"));
    assert!(sq_svg.contains("2: notify()"));
    assert!(!sq_svg.contains("4a:"));
}

#[test]
fn sequence_multi_fragment_preserves_ranges_and_wraps_long_labels_within_left_margin() {
    let mut doc = ProjectDocument::new("p_frag_safe", "SeqFragSafe", "");
    doc.elements
        .insert("l1".into(), SemanticElement::minimal("l1", SemanticKind::Lifeline, "User"));
    doc.elements
        .insert("l2".into(), SemanticElement::minimal("l2", SemanticKind::Lifeline, "Service"));
    let mut cf = SemanticElement::minimal("cf", SemanticKind::CombinedFragment, "alt");
    cf.logical_name = Some("条件分支 (alt)".into());
    doc.elements.insert("cf".into(), cf);

    let mut diag =
        DiagramDocument::empty("d_frag", DiagramKind::Sequence, "MultiFrag", DiagramLevel::L1);
    let n1 = NodePresentation::for_element("n1", "l1", "lifeline", 0.0, 0.0);
    let n2 = NodePresentation::for_element("n2", "l2", "lifeline", 0.0, 0.0);
    // 片段仅覆盖第2~4条消息（第1条消息在片段外上方），且带有超长中文守卫与备选条件
    let mut f1 = NodePresentation::for_element("f1", "cf", "combined_fragment", 28.0, 155.0);
    f1.w = 420.0;
    f1.h = 160.0;
    f1.divider_ratio = Some(0.45);
    f1.custom_guard = Some("口头拒绝['别说话'] -> 写入两小时静默锁并停播".into());
    f1.custom_else = Some("沉默未确认或价格版本变更 -> 立即作废令牌并中止代办".into());

    let mut m1 = make_edge("m1", RelationKind::SyncMessage, "n1", "n2", "preCheck()");
    m1.y_offset = Some(120.0);
    let mut m2 = make_edge("m2", RelationKind::SyncMessage, "n1", "n2", "muteLock()");
    m2.y_offset = Some(185.0);
    let mut m3 = make_edge("m3", RelationKind::SyncMessage, "n1", "n2", "startDialog()");
    m3.y_offset = Some(245.0);
    let mut m4 = make_edge("m4", RelationKind::ReturnMessage, "n2", "n1", "proposal()");
    m4.y_offset = Some(295.0);

    diag.nodes = vec![n1, n2, f1];
    diag.edges = vec![m1, m2, m3, m4];
    doc.diagrams.insert("d_frag".into(), diag);

    auto_layout_diagram(&mut doc, "d_frag", false).unwrap();
    let d = &doc.diagrams["d_frag"];
    let ll0_cx = d.nodes[0].x + d.nodes[0].w / 2.0;
    let frag = &d.nodes[2];
    // 第1条消息在片段上方之外，片段不应强行覆盖第1条消息，且左侧至少保留 >=160px 安全留白
    assert!(frag.y > d.edges[0].y_offset.unwrap());
    assert!(frag.y < d.edges[1].y_offset.unwrap());
    assert!(frag.y + frag.h > d.edges[3].y_offset.unwrap());
    assert!(d.nodes[0].x - frag.x >= 160.0);
    assert!(ll0_cx - frag.x >= 220.0);

    let svg = export_svg(&doc, "d_frag").unwrap();
    assert!(svg.contains(">alt<"));
    assert!(!svg.contains("条件分支 (alt)"));
    // 分割线长标签自动折行成多行 <text> 保持在最左生命线左侧安全区内
    let frag_g_start = svg.find(r#"data-node-id="f1""#).unwrap();
    let frag_g_end = svg[frag_g_start..].find("</g>").unwrap() + frag_g_start;
    let frag_svg = &svg[frag_g_start..frag_g_end];
    assert!(frag_svg.matches("<text ").count() >= 5);
}
