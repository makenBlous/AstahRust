use astahrust_model::{
    parse_member_dsl, AcceptanceCriterion, AttributeDef, ClauseKind, DiagramDocument, DiagramKind,
    DiagramLevel, EdgePresentation, EdgeRouteStyle, ErDisplayMode, NodePresentation,
    OoadExtraction, OoadMemberKind, OoadMemberRef, OoadObjectRef, OperationDef, PackageNode,
    ParameterDef, ParsedMember, ProjectDocument, RelationEnd, RelationKind, RequirementCategory,
    RequirementPriority, RequirementSpec, RequirementStatus, SemanticElement, SemanticKind,
    SemanticRelation, SourceClause, SourceDocument, SourceFormat, Visibility, SCHEMA_VERSION,
};

#[test]
fn diagram_kind_all_label_parse_and_serde_roundtrip() {
    assert_eq!(DiagramKind::ALL.len(), 16);
    let expected_labels = [
        "class",
        "use-case",
        "sequence",
        "communication",
        "activity",
        "state-machine",
        "component",
        "deployment",
        "composite-structure",
        "requirement",
        "mind-map",
        "data-flow",
        "entity-relationship",
        "timing",
        "matrix",
        "flowchart",
    ];
    for (kind, expected) in DiagramKind::ALL.iter().zip(expected_labels.iter()) {
        assert_eq!(kind.label(), *expected);
        assert_eq!(DiagramKind::parse(expected), Some(*kind));
        assert_eq!(DiagramKind::parse(&expected.replace('-', "_")), Some(*kind));
        let json = serde_json::to_string(kind).expect("serialize DiagramKind");
        assert_eq!(json, format!("\"{expected}\""));
        let decoded: DiagramKind = serde_json::from_str(&json).expect("deserialize DiagramKind");
        assert_eq!(decoded, *kind);
    }
    assert_eq!(DiagramKind::parse("er"), Some(DiagramKind::EntityRelationship));
    assert_eq!(DiagramKind::parse("flow_chart"), Some(DiagramKind::Flowchart));
    assert_eq!(DiagramKind::parse("flow-chart"), Some(DiagramKind::Flowchart));
    assert_eq!(DiagramKind::parse("unknown-kind"), None);
}

#[test]
fn allocate_id_never_reuses_deleted_ids_and_skips_collisions() {
    let mut doc = ProjectDocument::new("proj-1", "Demo", "desc");
    assert_eq!(doc.schema_version, SCHEMA_VERSION);
    assert_eq!(SCHEMA_VERSION, 2);

    let id1 = doc.allocate_id("el");
    let id2 = doc.allocate_id("el");
    assert_ne!(id1, id2);

    let mut el = SemanticElement::minimal(id1.clone(), SemanticKind::Class, "Order");
    el.agent_added = true;
    doc.elements.insert(id1.clone(), el);

    // 预占位下一个 seq，验证 allocate_id 自动跳过冲突
    let next_candidate = format!("el-{}", doc.next_seq + 1);
    doc.elements.insert(
        next_candidate.clone(),
        SemanticElement::minimal(next_candidate.clone(), SemanticKind::Class, "Item"),
    );
    let id3 = doc.allocate_id("el");
    assert_ne!(id3, next_candidate);

    // 删除 id1 后再分配，绝不复用 id1
    assert!(doc.delete_element_cascade(&id1));
    let id4 = doc.allocate_id("el");
    assert_ne!(id4, id1);
    assert_ne!(id4, id2);
    assert_ne!(id4, id3);
}

#[test]
fn remove_node_from_diagram_preserves_semantic_element_and_other_diagrams() {
    let mut doc = build_sample_project();
    assert!(doc.validate_invariants().is_ok());

    // 从 d1 移出 n1（同时清理连接到它的边 e1）
    assert!(doc.remove_node_from_diagram("d1", "n1"));
    assert!(!doc.remove_node_from_diagram("d1", "n1"));

    // 语义实体 el1 依然存在，d2 上的投影 n3 依然存在
    assert!(doc.elements.contains_key("el1"));
    assert!(doc.relations.contains_key("rel1"));
    assert!(doc.diagrams["d1"].nodes.iter().all(|n| n.id != "n1"));
    assert!(doc.diagrams["d1"].edges.is_empty());
    assert_eq!(doc.diagrams["d2"].nodes.len(), 1);
    assert!(doc.validate_invariants().is_ok());
}

#[test]
fn delete_element_cascade_cleans_all_diagrams_relations_and_traceability() {
    let mut doc = build_sample_project();
    assert!(doc.validate_invariants().is_ok());

    assert!(doc.delete_element_cascade("el1"));
    assert!(!doc.delete_element_cascade("el1"));

    // 语义元素与关联关系全部清理
    assert!(!doc.elements.contains_key("el1"));
    assert!(!doc.relations.contains_key("rel1"));

    // 两张图上的节点与边均被级联清理，owner_element_id 置空
    assert!(doc.diagrams["d1"].nodes.iter().all(|n| n.id != "n1"));
    assert!(doc.diagrams["d1"].edges.is_empty());
    assert!(doc.diagrams["d2"].nodes.is_empty());
    assert_eq!(doc.diagrams["d2"].owner_element_id, None);

    // 验收标准与 OOAD 指针也被清理，且整库仍满足不变量
    let req = &doc.requirements["req1"];
    assert!(req.acceptance_criteria[0].verified_by_element_ids.is_empty());
    assert!(req.acceptance_criteria[0].verified_by_relation_ids.is_empty());
    assert_eq!(req.ooad.objects[0].element_id, None);
    assert_eq!(req.ooad.behaviors[0].target_element_id, None);
    assert_eq!(req.ooad.attributes[0].target_element_id, None);

    assert!(doc.validate_invariants().is_ok());
}

#[test]
fn validation_rejects_package_cycles_and_diagram_cycles() {
    let mut doc = ProjectDocument::new("proj-1", "CycleTest", "");
    doc.packages.push(PackageNode {
        id: "pkg-a".into(),
        name: "A".into(),
        logical_name: None,
        parent_id: Some("pkg-b".into()),
        language: None,
        module_root: None,
        layer: None,
    });
    doc.packages.push(PackageNode {
        id: "pkg-b".into(),
        name: "B".into(),
        logical_name: None,
        parent_id: Some("pkg-a".into()),
        language: None,
        module_root: None,
        layer: None,
    });

    let mut d1 = DiagramDocument::empty("d1", DiagramKind::Class, "D1", DiagramLevel::L1);
    d1.parent_diagram_id = Some("d2".into());
    let mut d2 = DiagramDocument::empty("d2", DiagramKind::Sequence, "D2", DiagramLevel::L1);
    d2.parent_diagram_id = Some("d1".into());
    doc.diagrams.insert("d1".into(), d1);
    doc.diagrams.insert("d2".into(), d2);

    let errs = doc.validate_invariants().expect_err("cycles must fail");
    assert!(errs.iter().any(|e| e.contains("包层级")));
    assert!(errs.iter().any(|e| e.contains("图表父子层级")));
}

#[test]
fn validation_rejects_dangling_refs_and_duplicate_req_codes() {
    let mut doc = build_sample_project();

    // 悬空 source_clause_ids、ooad.element_id、requirement_ids 与重复 RequirementSpec.code
    doc.requirements
        .get_mut("req1")
        .unwrap()
        .source_clause_ids
        .push("missing-clause".into());
    doc.requirements.get_mut("req1").unwrap().ooad.objects.push(OoadObjectRef {
        term: "Ghost".into(),
        target: "Ghost".into(),
        kind: SemanticKind::Class,
        element_id: Some("missing-el".into()),
    });
    doc.elements
        .get_mut("el1")
        .unwrap()
        .requirement_ids
        .push("missing-req".into());
    doc.requirements.insert(
        "req2".into(),
        RequirementSpec {
            id: "req2".into(),
            code: "FR-01".into(), // 与 req1 重复
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Assumption,
            title: "Dup".into(),
            description: String::new(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: vec![],
            acceptance_criteria: vec![],
            ooad: OoadExtraction::default(),
            stakeholder: None,
        },
    );

    let errs = doc.validate_invariants().expect_err("dangling & dup code must fail");
    assert!(errs.iter().any(|e| e.contains("missing-clause")));
    assert!(errs.iter().any(|e| e.contains("missing-el")));
    assert!(errs.iter().any(|e| e.contains("missing-req")));
    assert!(errs.iter().any(|e| e.contains("FR-01")));
}

#[test]
fn parse_member_dsl_handles_attributes_operations_and_errors() {
    assert_eq!(
        parse_member_dsl("-status: OrderStatus[1] = Pending").unwrap(),
        ParsedMember::Attribute(AttributeDef {
            visibility: Visibility::Private,
            name: "status".into(),
            logical_name: None,
            data_type: "OrderStatus".into(),
            multiplicity: Some("1".into()),
            default_value: Some("Pending".into()),
        })
    );

    assert_eq!(
        parse_member_dsl("#items: List<Item>[0..*]").unwrap(),
        ParsedMember::Attribute(AttributeDef {
            visibility: Visibility::Protected,
            name: "items".into(),
            logical_name: None,
            data_type: "List<Item>".into(),
            multiplicity: Some("0..*".into()),
            default_value: None,
        })
    );

    assert_eq!(
        parse_member_dsl("~title").unwrap(),
        ParsedMember::Attribute(AttributeDef {
            visibility: Visibility::Package,
            name: "title".into(),
            logical_name: None,
            data_type: "String".into(),
            multiplicity: None,
            default_value: None,
        })
    );

    assert_eq!(
        parse_member_dsl("+placeOrder(userId: String, meta: Map<String, Int>): Order").unwrap(),
        ParsedMember::Operation(OperationDef {
            visibility: Visibility::Public,
            name: "placeOrder".into(),
            logical_name: None,
            params: vec![
                ParameterDef {
                    name: "userId".into(),
                    data_type: "String".into(),
                },
                ParameterDef {
                    name: "meta".into(),
                    data_type: "Map<String, Int>".into(),
                },
            ],
            return_type: "Order".into(),
            endpoint: None,
            preconditions: vec![],
            postconditions: vec![],
            requirement_ids: vec![],
        })
    );

    assert_eq!(
        parse_member_dsl("reset()").unwrap(),
        ParsedMember::Operation(OperationDef {
            visibility: Visibility::Public,
            name: "reset".into(),
            logical_name: None,
            params: vec![],
            return_type: "void".into(),
            endpoint: None,
            preconditions: vec![],
            postconditions: vec![],
            requirement_ids: vec![],
        })
    );

    assert!(parse_member_dsl("   ").is_err());
    assert!(parse_member_dsl("+()").is_err());
    assert!(parse_member_dsl("+foo(a: ): Int").is_err());
    assert!(parse_member_dsl("-age: Int[").is_err());
}

#[test]
fn validation_allows_self_loop_relations_and_edges() {
    let mut doc = ProjectDocument::new("proj-self", "SelfLoopValidation", "");
    doc.elements.insert(
        "s1".into(),
        SemanticElement::minimal("s1", SemanticKind::State, "Idle"),
    );
    doc.elements.insert(
        "c1".into(),
        SemanticElement::minimal("c1", SemanticKind::Class, "Worker"),
    );

    let allowed_kinds = [
        RelationKind::Transition,
        RelationKind::SyncMessage,
        RelationKind::AsyncMessage,
        RelationKind::ReturnMessage,
        RelationKind::Association,
        RelationKind::Dependency,
        RelationKind::ControlFlow,
        RelationKind::DataFlow,
    ];

    let mut diag =
        DiagramDocument::empty("d_sm", DiagramKind::StateMachine, "SelfLoops", DiagramLevel::L2);
    diag.nodes.push(NodePresentation::for_element(
        "ns1", "s1", "state", 40.0, 40.0,
    ));
    diag.nodes.push(NodePresentation::for_element(
        "nc1", "c1", "class", 260.0, 40.0,
    ));

    for (idx, kind) in allowed_kinds.iter().enumerate() {
        let rid = format!("rel_self_{idx}");
        let target_el = if matches!(kind, RelationKind::Transition) {
            "s1"
        } else {
            "c1"
        };
        let target_node = if matches!(kind, RelationKind::Transition) {
            "ns1"
        } else {
            "nc1"
        };
        doc.relations.insert(
            rid.clone(),
            SemanticRelation {
                id: rid.clone(),
                kind: *kind,
                name: format!("self_{idx}"),
                logical_name: None,
                source_id: target_el.into(),
                target_id: target_el.into(),
                stereotype: None,
                guard: None,
                effect: None,
                source_end: RelationEnd::default(),
                target_end: RelationEnd::default(),
            },
        );
        diag.edges.push(EdgePresentation {
            id: format!("edge_self_{idx}"),
            relation_id: Some(rid),
            kind: *kind,
            source_node_id: target_node.into(),
            target_node_id: target_node.into(),
            label: format!("self_{idx}"),
            style: EdgeRouteStyle::Orthogonal,
            waypoints: vec![],
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: Some("top-3".into()),
            target_handle: Some("right-1".into()),
        });
    }

    doc.diagrams.insert("d_sm".into(), diag);
    assert!(doc.validate_invariants().is_ok());
}

#[test]
fn er_conceptual_kinds_and_self_loop_validation_rules() {
    let mut doc = ProjectDocument::new("proj-er", "ErValidation", "");
    doc.elements.insert(
        "ent1".into(),
        SemanticElement::minimal("ent1", SemanticKind::ErEntity, "Order"),
    );
    doc.elements.insert(
        "ent2".into(),
        SemanticElement::minimal("ent2", SemanticKind::ErEntity, "ExpressOrder"),
    );
    doc.elements.insert(
        "attr1".into(),
        SemanticElement::minimal("attr1", SemanticKind::ErAttribute, "orderNo"),
    );
    doc.elements.insert(
        "rel_node".into(),
        SemanticElement::minimal("rel_node", SemanticKind::ErRelationship, "Places"),
    );
    doc.elements.insert(
        "anc1".into(),
        SemanticElement::minimal("anc1", SemanticKind::DfdAnchor, "P1"),
    );

    // 合法的 ER 概念连线、子类型继承与多对多自环（如递归联系）应全部放行
    for (rid, kind, src, tgt) in [
        ("r_link", RelationKind::ErLink, "ent1", "attr1"),
        ("r_rel", RelationKind::ErLink, "ent1", "rel_node"),
        ("r_sub", RelationKind::ErSubtype, "ent2", "ent1"),
        ("r_m2m_self", RelationKind::ErManyToMany, "ent1", "ent1"),
    ] {
        doc.relations.insert(
            rid.into(),
            SemanticRelation {
                id: rid.into(),
                kind,
                name: rid.into(),
                logical_name: None,
                source_id: src.into(),
                target_id: tgt.into(),
                stereotype: None,
                guard: None,
                effect: None,
                source_end: RelationEnd::default(),
                target_end: RelationEnd::default(),
            },
        );
    }

    let mut diag = DiagramDocument::empty(
        "d_er_c",
        DiagramKind::EntityRelationship,
        "ConceptualER",
        DiagramLevel::L1,
    );
    diag.er_display_mode = ErDisplayMode::Conceptual;
    diag.nodes = vec![
        NodePresentation::for_element("n_ent1", "ent1", "er_entity", 40.0, 40.0),
        NodePresentation::for_element("n_ent2", "ent2", "er_entity", 40.0, 200.0),
        NodePresentation::for_element("n_attr1", "attr1", "er_attribute", 240.0, 40.0),
    ];
    diag.edges = vec![
        EdgePresentation {
            id: "e_m2m_self".into(),
            relation_id: Some("r_m2m_self".into()),
            kind: RelationKind::ErManyToMany,
            source_node_id: "n_ent1".into(),
            target_node_id: "n_ent1".into(),
            label: "parentOf".into(),
            style: EdgeRouteStyle::Orthogonal,
            waypoints: vec![],
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: None,
            target_handle: None,
        },
        EdgePresentation {
            id: "e_sub".into(),
            relation_id: Some("r_sub".into()),
            kind: RelationKind::ErSubtype,
            source_node_id: "n_ent2".into(),
            target_node_id: "n_ent1".into(),
            label: "ISA".into(),
            style: EdgeRouteStyle::Straight,
            waypoints: vec![],
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: None,
            target_handle: None,
        },
    ];
    doc.diagrams.insert("d_er_c".into(), diag);
    assert!(doc.validate_invariants().is_ok());

    // 禁止 ErSubtype 自环与 ErLink 自连
    doc.relations.insert(
        "r_bad_sub".into(),
        SemanticRelation {
            id: "r_bad_sub".into(),
            kind: RelationKind::ErSubtype,
            name: "bad".into(),
            logical_name: None,
            source_id: "ent1".into(),
            target_id: "ent1".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );
    doc.relations.insert(
        "r_bad_link".into(),
        SemanticRelation {
            id: "r_bad_link".into(),
            kind: RelationKind::ErLink,
            name: "bad_link".into(),
            logical_name: None,
            source_id: "ent1".into(),
            target_id: "ent1".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );
    let errs = doc.validate_invariants().expect_err("invalid ER self-loops must fail");
    assert!(errs.iter().any(|e| e.contains("er-subtype")));
    assert!(errs.iter().any(|e| e.contains("er-link")));
}

fn build_sample_project() -> ProjectDocument {
    let mut doc = ProjectDocument::new("proj-1", "OrderSystem", "V2 Test");
    doc.packages.push(PackageNode {
        id: "pkg-domain".into(),
        name: "domain".into(),
        logical_name: None,
        parent_id: None,
        language: None,
        module_root: None,
        layer: None,
    });
    doc.source_documents.insert(
        "src1".into(),
        SourceDocument {
            id: "src1".into(),
            title: "SRS".into(),
            format: SourceFormat::SrsMarkdown,
            raw_path: None,
            imported_at: "2026-11-27T00:00:00Z".into(),
            clauses: vec![SourceClause {
                id: "cl1".into(),
                code: "SRC-01".into(),
                kind: ClauseKind::Paragraph,
                section: "1.1".into(),
                text: "用户下单创建订单".into(),
                ignored: false,
                annotations: vec![],
            }],
        },
    );
    doc.requirements.insert(
        "req1".into(),
        RequirementSpec {
            id: "req1".into(),
            code: "FR-01".into(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "创建订单".into(),
            description: "用户可提交订单".into(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: vec!["cl1".into()],
            acceptance_criteria: vec![AcceptanceCriterion {
                id: "ac1".into(),
                code: "AC-01".into(),
                description: "订单落库成功".into(),
                verified_by_element_ids: vec!["el1".into()],
                verified_by_relation_ids: vec!["rel1".into()],
            }],
            ooad: OoadExtraction {
                objects: vec![OoadObjectRef {
                    term: "订单".into(),
                    target: "Order".into(),
                    kind: SemanticKind::Class,
                    element_id: Some("el1".into()),
                }],
                behaviors: vec![OoadMemberRef {
                    term: "下单".into(),
                    member_dsl: "+placeOrder(): Order".into(),
                    target_element_id: Some("el1".into()),
                    member_name: "placeOrder".into(),
                    kind: OoadMemberKind::Method,
                }],
                attributes: vec![OoadMemberRef {
                    term: "状态".into(),
                    member_dsl: "-status: String".into(),
                    target_element_id: Some("el1".into()),
                    member_name: "status".into(),
                    kind: OoadMemberKind::Attribute,
                }],
                metrics: vec![],
            },
            stakeholder: None,
        },
    );

    let mut el1 = SemanticElement::minimal("el1", SemanticKind::Class, "Order");
    el1.package_id = Some("pkg-domain".into());
    el1.requirement_ids.push("req1".into());
    let mut el2 = SemanticElement::minimal("el2", SemanticKind::Class, "OrderItem");
    el2.package_id = Some("pkg-domain".into());
    doc.elements.insert("el1".into(), el1);
    doc.elements.insert("el2".into(), el2);

    doc.relations.insert(
        "rel1".into(),
        SemanticRelation {
            id: "rel1".into(),
            kind: RelationKind::Composition,
            name: "items".into(),
            logical_name: None,
            source_id: "el1".into(),
            target_id: "el2".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );

    let mut d1 = DiagramDocument::empty("d1", DiagramKind::Class, "Domain", DiagramLevel::L1);
    d1.nodes.push(NodePresentation::for_element(
        "n1",
        "el1",
        "class",
        10.0,
        20.0,
    ));
    d1.nodes.push(NodePresentation::for_element(
        "n2",
        "el2",
        "class",
        260.0,
        20.0,
    ));
    d1.edges.push(EdgePresentation {
        id: "e1".into(),
        relation_id: Some("rel1".into()),
        kind: RelationKind::Composition,
        source_node_id: "n1".into(),
        target_node_id: "n2".into(),
        label: "items".into(),
        style: EdgeRouteStyle::Orthogonal,
        waypoints: vec![],
        y_offset: None,
        source_label: None,
        target_label: None,
        source_handle: None,
        target_handle: None,
    });

    let mut d2 = DiagramDocument::empty("d2", DiagramKind::StateMachine, "OrderState", DiagramLevel::L2);
    d2.owner_element_id = Some("el1".into());
    d2.parent_diagram_id = Some("d1".into());
    d2.nodes.push(NodePresentation::for_element(
        "n3",
        "el1",
        "class",
        40.0,
        40.0,
    ));

    doc.diagrams.insert("d1".into(), d1);
    doc.diagrams.insert("d2".into(), d2);
    doc
}

#[test]
fn v2_legacy_json_deserializes_with_default_contract_fields_and_validates() {
    let legacy_json = r#"{
        "schema_version": 2,
        "id": "proj-legacy",
        "name": "LegacyV2",
        "next_seq": 10,
        "packages": [
            {
                "id": "pkg-1",
                "name": "domain"
            }
        ],
        "elements": {
            "el-1": {
                "id": "el-1",
                "kind": "class",
                "name": "Order",
                "package_id": "pkg-1",
                "operations": [
                    {
                        "visibility": "public",
                        "name": "submit",
                        "return_type": "void"
                    }
                ]
            }
        }
    }"#;

    let doc: ProjectDocument =
        serde_json::from_str(legacy_json).expect("legacy V2 JSON must deserialize cleanly");
    assert_eq!(doc.packages[0].language, None);
    assert_eq!(doc.packages[0].module_root, None);
    let el = &doc.elements["el-1"];
    assert_eq!(el.source_path, None);
    assert_eq!(el.mapped_table_id, None);
    let op = &el.operations[0];
    assert_eq!(op.endpoint, None);
    assert!(op.preconditions.is_empty());
    assert!(op.postconditions.is_empty());
    assert!(op.requirement_ids.is_empty());

    assert!(doc.validate_invariants().is_ok());

    // skip_serializing_if 确保空契约字段不污染旧结构 JSON 输出
    let encoded = serde_json::to_string(&doc).expect("serialize doc");
    assert!(!encoded.contains("language"));
    assert!(!encoded.contains("module_root"));
    assert!(!encoded.contains("endpoint"));
    assert!(!encoded.contains("preconditions"));
    assert!(!encoded.contains("postconditions"));
    assert!(!encoded.contains("source_path"));
    assert!(!encoded.contains("mapped_table_id"));
}

#[test]
fn validation_checks_mapped_table_id_and_operation_requirement_ids() {
    let mut doc = build_sample_project();
    doc.packages[0].language = Some("rust".into());
    doc.packages[0].module_root = Some("crates/order".into());

    let tbl = SemanticElement::minimal("tbl-order", SemanticKind::Table, "t_order");
    doc.elements.insert("tbl-order".into(), tbl);

    let el1 = doc.elements.get_mut("el1").unwrap();
    el1.source_path = Some("crates/order/src/order.rs".into());
    el1.mapped_table_id = Some("tbl-order".into());
    el1.operations.push(OperationDef {
        visibility: Visibility::Public,
        name: "placeOrder".into(),
        logical_name: Some("下单".into()),
        params: vec![],
        return_type: "Result<OrderId>".into(),
        endpoint: Some("POST /api/orders".into()),
        preconditions: vec!["cart.items.len() > 0".into()],
        postconditions: vec!["order.status == Created".into()],
        requirement_ids: vec!["req1".into()],
    });

    assert!(doc.validate_invariants().is_ok());

    // JSON roundtrip 验证契约字段完整保留
    let raw = serde_json::to_string(&doc).unwrap();
    let roundtrip: ProjectDocument = serde_json::from_str(&raw).unwrap();
    assert_eq!(roundtrip.packages[0].language.as_deref(), Some("rust"));
    assert_eq!(
        roundtrip.packages[0].module_root.as_deref(),
        Some("crates/order")
    );
    assert_eq!(
        roundtrip.elements["el1"].mapped_table_id.as_deref(),
        Some("tbl-order")
    );
    assert_eq!(
        roundtrip.elements["el1"].operations[0].endpoint.as_deref(),
        Some("POST /api/orders")
    );

    // 悬空 mapped_table_id 与悬空 op.requirement_ids 必须报错
    let mut broken = doc.clone();
    broken.elements.get_mut("el1").unwrap().mapped_table_id = Some("missing-tbl".into());
    broken.elements.get_mut("el1").unwrap().operations[0]
        .requirement_ids
        .push("missing-op-req".into());

    let errs = broken
        .validate_invariants()
        .expect_err("dangling mapped_table_id and op.requirement_ids must fail");
    assert!(errs.iter().any(|e| e.contains("missing-tbl")));
    assert!(errs.iter().any(|e| e.contains("missing-op-req")));
}
