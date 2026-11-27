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
        data_type: "UUID".into(),
        multiplicity: None,
        default_value: None,
    });
    let mut child = SemanticElement::minimal("e_child", SemanticKind::Class, "OrderAggregate");
    child.attributes.push(AttributeDef {
        visibility: Visibility::Private,
        name: "totalAmount".into(),
        data_type: "Decimal".into(),
        multiplicity: None,
        default_value: None,
    });
    child.operations.push(OperationDef {
        visibility: Visibility::Public,
        name: "submitOrder".into(),
        params: vec![ParameterDef {
            name: "operatorId".into(),
            data_type: "String".into(),
        }],
        return_type: "Result<OrderReceipt>".into(),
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
