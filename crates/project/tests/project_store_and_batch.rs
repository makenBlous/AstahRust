use std::io::Write;

use astahrust_model::{
    AcceptanceCriterion, ColumnDef, DiagramKind, DiagramLevel, EdgeRouteStyle, JournalActor,
    OoadExtraction, OoadMemberKind, OoadMemberRef, OoadObjectRef, OperationDef, PosKind,
    ProjectDocument, RelationEnd, RelationKind, RequirementCategory, RequirementPriority,
    RequirementStatus, SemanticElement, SemanticKind, SourceFormat, TraceabilityConclusion,
    Visibility,
};
use astahrust_project::{
    apply_batch, apply_batch_in_memory, apply_three_stage_scaffold, compute_traceability,
    create_project, draft_requirements_from_clauses, extract_docx, load_project,
    preview_three_stage_scaffold, rollback_journal, save_project_atomic, slice_plain_text_clauses,
    validate_rules, BatchOp, ProjectError, ScaffoldSelection,
};

#[test]
fn store_rejects_invalid_schema_and_invariants() {
    let dir = tempfile::tempdir().unwrap();
    let v1_path = dir.path().join("legacy_v1.json");
    std::fs::write(&v1_path, r#"{"schema_version": 1, "name": "old"}"#).unwrap();
    assert!(matches!(
        load_project(&v1_path),
        Err(ProjectError::InvalidSchema(1))
    ));

    let proj_path = dir.path().join("valid.json");
    let mut doc = create_project(&proj_path, "Demo", "desc").unwrap();
    let loaded = load_project(&proj_path).unwrap();
    assert_eq!(loaded.name, "Demo");
    assert_eq!(loaded.schema_version, 2);

    // 破坏不变量：元素指向不存在的包
    let eid = doc.allocate_id("el");
    let mut broken_el = SemanticElement::minimal(eid.clone(), SemanticKind::Class, "Broken");
    broken_el.package_id = Some("pkg-missing".to_string());
    doc.elements.insert(eid, broken_el);

    let err = save_project_atomic(&proj_path, &doc).unwrap_err();
    assert!(matches!(err, ProjectError::InvariantViolation(_)));
}

#[test]
fn docx_extracts_headings_lists_tables_and_1_to_n_drafting() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.docx");
    {
        let f = std::fs::File::create(&bad).unwrap();
        let mut w = zip::ZipWriter::new(f);
        w.start_file("other.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"<root/>").unwrap();
        w.finish().unwrap();
    }
    assert!(matches!(extract_docx(&bad), Err(ProjectError::DocxError(_))));

    let good = dir.path().join("req.docx");
    {
        let f = std::fs::File::create(&good).unwrap();
        let mut w = zip::ZipWriter::new(f);
        w.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        w.write_all(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
                <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Order &amp; Pay&#x3A; Flow&apos;s</w:t></w:r></w:p>
                <w:p><w:pPr><w:numPr/></w:pPr><w:r><w:t>用户可在发货前提交退款申请，响应时间 &lt;200ms。</w:t></w:r></w:p>
                <w:tbl>
                    <w:tr><w:tc><w:p><w:r><w:t>Field</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Type</w:t></w:r></w:p></w:tc></w:tr>
                    <w:tr><w:tc><w:p><w:r><w:t>refund_id</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>BIGINT</w:t></w:r></w:p></w:tc></w:tr>
                </w:tbl>
            </w:body></w:document>"#
                .as_bytes(),
        )
        .unwrap();
        w.finish().unwrap();
    }

    let extracted = extract_docx(&good).unwrap();
    assert!(extracted.markdown.contains("# Order & Pay: Flow's"));
    assert!(extracted.markdown.contains("- 用户可在发货前提交退款申请"));
    assert!(extracted.markdown.contains("| Field | Type |"));
    assert!(extracted.markdown.contains("| refund_id | BIGINT |"));
    assert_eq!(extracted.sections.len(), 1);
    assert!(extracted.clauses.len() >= 4);
    assert_eq!(extracted.clauses[0].code, "SRC-01");

    let plain = slice_plain_text_clauses(
        "# 1. 退单管理\n\n用户可在发货前发起退款申请，响应时间 <200ms。",
        1,
    );
    assert_eq!(plain.len(), 2);
    assert_eq!(plain[0].code, "SRC-01");
    assert_eq!(plain[1].code, "SRC-02");
    assert!(plain[1]
        .annotations
        .iter()
        .any(|a| a.pos == PosKind::NounObject));
    assert!(plain[1]
        .annotations
        .iter()
        .any(|a| a.pos == PosKind::VerbBehavior));
    assert!(plain[1]
        .annotations
        .iter()
        .any(|a| a.pos == PosKind::ConstraintMetric));

    // 验证 1:N 拆解：FR + BR(待确认) + NFR
    let mut doc = ProjectDocument::new("proj-1", "DraftTest", "");
    let clause_ids: Vec<String> = plain.iter().map(|c| c.id.clone()).collect();
    doc.source_documents.insert(
        "src-1".to_string(),
        astahrust_model::SourceDocument {
            id: "src-1".to_string(),
            title: "退单需求".to_string(),
            format: SourceFormat::PlainText,
            raw_path: None,
            imported_at: "2026-11-27T00:00:00Z".to_string(),
            clauses: plain,
        },
    );

    let created = draft_requirements_from_clauses(&mut doc, &clause_ids);
    assert!(created.len() >= 3);
    assert!(doc
        .requirements
        .values()
        .any(|r| r.category == RequirementCategory::Functional));
    assert!(doc
        .requirements
        .values()
        .any(|r| r.category == RequirementCategory::BusinessRule && r.status == RequirementStatus::Question));
    assert!(doc
        .requirements
        .values()
        .any(|r| r.category == RequirementCategory::NonFunctional));
    assert!(!doc.glossary.is_empty());
    doc.validate_invariants().unwrap();
}

#[test]
fn apply_batch_ref_transaction_is_atomic_and_supports_rollback() {
    let dir = tempfile::tempdir().unwrap();
    let proj_path = dir.path().join("demo.json");
    create_project(&proj_path, "Demo", "").unwrap();
    let initial_bytes = std::fs::read(&proj_path).unwrap();

    // 包含无效 $ref 的批次必须整体失败且字节级零改动
    let bad_ops = vec![
        BatchOp::UpsertElement {
            ref_id: Some("$order".into()),
            id: None,
            kind: SemanticKind::Class,
            name: "Order".into(),
            logical_name: None,
            package_id: None,
            code: None,
            stereotypes: vec![],
            description: "".into(),
            attributes: vec![],
            operations: vec![],
            columns: vec![],
            enum_literals: vec![],
            state_behaviors: None,
            requirement_ids: vec![],
            source_path: None,
            mapped_table_id: None,
            origin: None,
            realized_by_ids: None,
            agent_added: true,
        },
        BatchOp::CreateDiagram {
            ref_id: Some("$d1".into()),
            id: None,
            kind: DiagramKind::Class,
            name: "Main".into(),
            logical_name: None,
            level: DiagramLevel::L1,
            owner_package_id: None,
            owner_element_id: Some("$nonexistent".into()),
            parent_diagram_id: None,
            agent_added: true,
        },
    ];
    assert!(apply_batch(&proj_path, JournalActor::Agent, "bad", bad_ops).is_err());
    assert_eq!(std::fs::read(&proj_path).unwrap(), initial_bytes);

    // 合法多步 $ref 事务：创建包、元素、关系、图、投影
    let good_ops = vec![
        BatchOp::UpsertPackage {
            ref_id: Some("$pkg".into()),
            id: None,
            name: "orders".into(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        },
        BatchOp::UpsertElement {
            ref_id: Some("$svc".into()),
            id: None,
            kind: SemanticKind::Service,
            name: "InventoryService".into(),
            logical_name: None,
            package_id: Some("$pkg".into()),
            code: None,
            stereotypes: vec!["«service»".into()],
            description: "".into(),
            attributes: vec![],
            operations: vec![],
            columns: vec![],
            enum_literals: vec![],
            state_behaviors: None,
            requirement_ids: vec![],
            source_path: None,
            mapped_table_id: None,
            origin: None,
            realized_by_ids: None,
            agent_added: true,
        },
        BatchOp::UpsertElement {
            ref_id: Some("$iface".into()),
            id: None,
            kind: SemanticKind::Interface,
            name: "IInventory".into(),
            logical_name: None,
            package_id: Some("$pkg".into()),
            code: None,
            stereotypes: vec![],
            description: "".into(),
            attributes: vec![],
            operations: vec![],
            columns: vec![],
            enum_literals: vec![],
            state_behaviors: None,
            requirement_ids: vec![],
            source_path: None,
            mapped_table_id: None,
            origin: None,
            realized_by_ids: None,
            agent_added: true,
        },
        BatchOp::CreateDiagram {
            ref_id: Some("$diag".into()),
            id: None,
            kind: DiagramKind::Class,
            name: "OrderClass".into(),
            logical_name: None,
            level: DiagramLevel::L1,
            owner_package_id: Some("$pkg".into()),
            owner_element_id: None,
            parent_diagram_id: None,
            agent_added: true,
        },
        BatchOp::AddNodePresentation {
            ref_id: Some("$n1".into()),
            id: None,
            diagram_id: "$diag".into(),
            element_id: Some("$svc".into()),
            custom_title: None,
            custom_guard: None,
            custom_else: None,
            node_type: "service".into(),
            x: 100.0,
            y: 100.0,
            w: None,
            h: None,
            pinned: false,
            parent_node_id: None,
            view: None,
        },
    ];
    let res = apply_batch(&proj_path, JournalActor::Agent, "add service", good_ops).unwrap();
    assert_eq!(res.applied_ops, 5);
    assert!(res.created_ids.contains_key("$svc"));

    let loaded = load_project(&proj_path).unwrap();
    let issues = validate_rules(&loaded);
    // $iface 未被 Realization 实现 -> UML-INT-02；$svc/$iface 无需求 -> DES-ORPHAN-01
    assert!(issues.iter().any(|i| i.code == "UML-INT-02" && !i.resolved));
    assert!(issues.iter().any(|i| i.code == "DES-ORPHAN-01" && !i.resolved));

    let rolled = rollback_journal(&proj_path, Some(&res.journal_id)).unwrap();
    assert!(rolled.elements.is_empty());
    assert!(rolled.diagrams.is_empty());
    assert!(rolled.packages.is_empty());
    assert!(rolled.journal.is_empty());

    // 验证日志上限 30 条截断
    let mut cap_doc = ProjectDocument::new("p-cap", "Cap", "");
    for i in 0..35 {
        apply_batch_in_memory(
            &mut cap_doc,
            JournalActor::Human,
            &format!("step-{i}"),
            vec![],
        )
        .unwrap();
    }
    assert_eq!(cap_doc.journal.len(), 30);
}

#[test]
fn traceability_rules_provision_ooad_and_three_stage_scaffold() {
    let dir = tempfile::tempdir().unwrap();
    let proj_path = dir.path().join("trace.json");
    create_project(&proj_path, "Trace", "").unwrap();

    let clauses = slice_plain_text_clauses("用户可提交退款申请。\n支付成功后系统自动扣减库存。", 1);
    let c1_id = clauses[0].id.clone();

    apply_batch(
        &proj_path,
        JournalActor::Agent,
        "seed baseline and shallow model",
        vec![
            BatchOp::UpsertSourceDocument {
                ref_id: Some("$src".into()),
                id: None,
                title: "核心交易需求".into(),
                format: SourceFormat::PlainText,
                raw_path: None,
                imported_at: "2026-11-27T00:00:00Z".into(),
                clauses,
            },
            BatchOp::UpsertGlossaryTerm {
                ref_id: Some("$gls".into()),
                id: None,
                term_zh: "退款单".into(),
                term_en: "RefundOrder".into(),
                definition: "用户发起的资金原路退回凭据".into(),
                forbidden_synonyms: vec!["退货单".into()],
            },
            BatchOp::UpsertRequirement {
                ref_id: Some("$fr1".into()),
                id: None,
                code: "FR-01".into(),
                category: RequirementCategory::Functional,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Confirmed,
                title: "提交退款申请".into(),
                description: "允许用户发起退款".into(),
                probe_dimension: None,
                gap_note: None,
                source_clause_ids: vec![c1_id],
                acceptance_criteria: vec![AcceptanceCriterion {
                    id: "ac-1".into(),
                    code: "AC-01".into(),
                    description: "生成待审退款记录".into(),
                    verified_by_element_ids: vec![],
                    verified_by_relation_ids: vec![],
                }],
                ooad: OoadExtraction {
                    objects: vec![OoadObjectRef {
                        term: "退款单".into(),
                        target: "RefundOrder".into(),
                        kind: SemanticKind::Class,
                        element_id: Some("$cls1".into()),
                    }],
                    behaviors: vec![OoadMemberRef {
                        term: "提交退款".into(),
                        member_dsl: "+ submitRefund(): void".into(),
                        target_element_id: Some("$cls1".into()),
                        member_name: "submitRefund".into(),
                        kind: OoadMemberKind::Method,
                    }],
                    attributes: vec![],
                    metrics: vec![],
                },
                stakeholder: Some("买家".into()),
            },
            BatchOp::UpsertRequirement {
                ref_id: Some("$br1".into()),
                id: None,
                code: "BR-01".into(),
                category: RequirementCategory::BusinessRule,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Assumption,
                title: "超时自动审核".into(),
                description: "假设 48h 未处理自动同意".into(),
                probe_dimension: Some("逆向与异常边界".into()),
                gap_note: Some("原文未说明审核超时规则".into()),
                source_clause_ids: vec![],
                acceptance_criteria: vec![],
                ooad: OoadExtraction::default(),
                stakeholder: None,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$uc1".into()),
                id: None,
                kind: SemanticKind::UseCase,
                name: "提交退款".into(),
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$fr1".into()],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$cls1".into()),
                id: None,
                kind: SemanticKind::Class,
                name: "RefundOrder".into(),
                logical_name: Some("退款单".into()),
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$orphan".into()),
                id: None,
                kind: SemanticKind::Class,
                name: "退货单".into(), // 命中禁用同义词、无 requirement_ids、未投影
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$ds1".into()),
                id: None,
                kind: SemanticKind::DataStore,
                name: "D1 退款库".into(), // 孤立 DataStore，触发 DFD-BAL-01
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$fr1".into()],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$tbl1".into()),
                id: None,
                kind: SemanticKind::Table,
                name: "t_refund".into(),
                logical_name: Some("退款表".into()),
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![ColumnDef {
                    name: "order_id".into(),
                    logical_name: Some("订单ID".into()),
                    data_type: "BIGINT".into(),
                    pk: false,
                    fk: true,
                    not_null: true,
                    unique: false,
                    default_value: None,
                }], // fk == true 且无出向 ER 关系 -> ER-FK-03
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$fr1".into()],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
        ],
    )
    .unwrap();

    let mut doc1 = load_project(&proj_path).unwrap();
    let report1 = compute_traceability(&doc1);
    assert_eq!(report1.metrics.active_clauses, 2);
    assert_eq!(report1.metrics.mapped_clauses, 1);
    assert!((report1.metrics.clause_decomposition_rate - 0.5).abs() < 1e-6);
    assert_eq!(report1.metrics.shallow_requirements, 1);
    assert_eq!(report1.metrics.uncovered_requirements, 1);
    assert_eq!(report1.rows[0].conclusion, TraceabilityConclusion::Shallow);
    assert!(!report1.rows[0].flow_elements.is_empty());
    assert!(!report1.rows[0].model_db_elements.is_empty());
    assert_eq!(report1.rows[0].missing_ooad_members.len(), 1);
    assert_eq!(report1.rows[0].missing_ooad_members[0].member_name, "submitRefund");
    assert_eq!(report1.rows[1].conclusion, TraceabilityConclusion::Uncovered);

    // 校验全部 10 类静态规则码均精准命中
    let issues1 = validate_rules(&doc1);
    let codes1: Vec<&str> = issues1.iter().map(|i| i.code.as_str()).collect();
    for expected in [
        "DFD-BAL-01",
        "UML-INT-02",
        "ER-FK-03",
        "SRC-UNMAPPED-01",
        "REQ-OPEN-01",
        "REQ-UNCOV-01",
        "REQ-SHALLOW-02",
        "REQ-AC-03",
        "DES-ORPHAN-01",
        "GLS-DRIFT-01",
    ] {
        assert!(
            codes1.contains(&expected),
            "缺少规则码 {expected}，实际捕获: {codes1:?}"
        );
    }

    // ConfirmRequirement 拍板 + ProvisionOoadMember 自动补建方法与绑定 requirement_id
    let cls_id = report1.rows[0].missing_ooad_members[0]
        .target_element_id
        .clone()
        .unwrap();
    let fr1_id = report1.rows[0].requirement_id.clone();
    let br1_id = report1.rows[1].requirement_id.clone();

    apply_batch_in_memory(
        &mut doc1,
        JournalActor::Human,
        "confirm BR and provision ooad member",
        vec![
            BatchOp::ConfirmRequirement {
                id: br1_id.clone(),
                resolved_note: Some("产品经理确认 48h 自动同意".into()),
            },
            BatchOp::ProvisionOoadMember {
                requirement_id: Some(fr1_id.clone()),
                target_element_id: cls_id.clone(),
                kind: OoadMemberKind::Method,
                member_dsl: "+ submitRefund(): void".into(),
            },
        ],
    )
    .unwrap();

    assert_eq!(doc1.requirements[&br1_id].status, RequirementStatus::Confirmed);
    assert!(doc1.elements[&cls_id].requirement_ids.contains(&fr1_id));
    assert!(doc1.elements[&cls_id]
        .operations
        .iter()
        .any(|op| op.name == "submitRefund"));

    let report2 = compute_traceability(&doc1);
    assert!(report2.rows[0].missing_ooad_members.is_empty());

    // 预览与执行三阶建模脚手架（在已有需求的基础上自动补齐 L0/L1/L2 与带 alt 分支的时序图）
    let sel = ScaffoldSelection::all();
    let preview = preview_three_stage_scaffold(&doc1, &sel);
    assert_eq!(preview.stages.len(), 3);
    assert!(!preview.gate.ready); // 还有 c2_id 未映射
    assert!(!preview.items.is_empty());

    apply_three_stage_scaffold(&mut doc1, &sel, JournalActor::Agent).unwrap();
    assert!(doc1
        .diagrams
        .values()
        .any(|d| d.kind == DiagramKind::Sequence
            && d.nodes.iter().any(|n| n.node_type == "combined-fragment" && n.custom_title.as_deref() == Some("alt"))));
    assert!(doc1
        .diagrams
        .values()
        .any(|d| d.kind == DiagramKind::EntityRelationship));
    assert!(doc1
        .diagrams
        .values()
        .any(|d| d.kind == DiagramKind::StateMachine));

    // 空项目也可以执行三阶脚手架
    let mut blank = ProjectDocument::new("p-scaf", "ScaffoldDemo", "");
    let blank_preview = preview_three_stage_scaffold(&blank, &sel);
    assert_eq!(blank_preview.stages.len(), 3);
    assert!(blank_preview.gate.ready);
    apply_three_stage_scaffold(&mut blank, &sel, JournalActor::Agent).unwrap();
    assert!(!blank.diagrams.is_empty());
    blank.validate_invariants().unwrap();
}

#[test]
fn edge_handles_persistence_reconnect_null_clear_and_relation_sync() {
    let dir = tempfile::tempdir().unwrap();
    let proj_path = dir.path().join("edge_edit.json");
    create_project(&proj_path, "EdgeEdit", "").unwrap();

    // 1. 创建元素、关系、图与节点，并使用 AddEdgePresentation 持久化 source_handle/target_handle
    let seed_ops = vec![
        BatchOp::UpsertElement {
            ref_id: Some("$el_a".into()),
            id: None,
            kind: SemanticKind::Class,
            name: "Alpha".into(),
            logical_name: None,
            package_id: None,
            code: None,
            stereotypes: vec![],
            description: String::new(),
            attributes: vec![],
            operations: vec![],
            columns: vec![],
            enum_literals: vec![],
            state_behaviors: None,
            requirement_ids: vec![],
            source_path: None,
            mapped_table_id: None,
            origin: None,
            realized_by_ids: None,
            agent_added: true,
        },
        BatchOp::UpsertElement {
            ref_id: Some("$el_b".into()),
            id: None,
            kind: SemanticKind::Class,
            name: "Beta".into(),
            logical_name: None,
            package_id: None,
            code: None,
            stereotypes: vec![],
            description: String::new(),
            attributes: vec![],
            operations: vec![],
            columns: vec![],
            enum_literals: vec![],
            state_behaviors: None,
            requirement_ids: vec![],
            source_path: None,
            mapped_table_id: None,
            origin: None,
            realized_by_ids: None,
            agent_added: true,
        },
        BatchOp::UpsertElement {
            ref_id: Some("$el_c".into()),
            id: None,
            kind: SemanticKind::Class,
            name: "Gamma".into(),
            logical_name: None,
            package_id: None,
            code: None,
            stereotypes: vec![],
            description: String::new(),
            attributes: vec![],
            operations: vec![],
            columns: vec![],
            enum_literals: vec![],
            state_behaviors: None,
            requirement_ids: vec![],
            source_path: None,
            mapped_table_id: None,
            origin: None,
            realized_by_ids: None,
            agent_added: true,
        },
        BatchOp::UpsertRelation {
            ref_id: Some("$rel".into()),
            id: None,
            kind: RelationKind::Association,
            name: "links".into(),
            logical_name: None,
            source_id: "$el_a".into(),
            target_id: "$el_b".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
        BatchOp::CreateDiagram {
            ref_id: Some("$diag".into()),
            id: None,
            kind: DiagramKind::Class,
            name: "Main".into(),
            logical_name: None,
            level: DiagramLevel::L1,
            owner_package_id: None,
            owner_element_id: None,
            parent_diagram_id: None,
            agent_added: true,
        },
        BatchOp::AddNodePresentation {
            ref_id: Some("$na".into()),
            id: None,
            diagram_id: "$diag".into(),
            element_id: Some("$el_a".into()),
            custom_title: None,
            custom_guard: None,
            custom_else: None,
            node_type: "class".into(),
            x: 40.0,
            y: 40.0,
            w: None,
            h: None,
            pinned: false,
            parent_node_id: None,
            view: None,
        },
        BatchOp::AddNodePresentation {
            ref_id: Some("$nb".into()),
            id: None,
            diagram_id: "$diag".into(),
            element_id: Some("$el_b".into()),
            custom_title: None,
            custom_guard: None,
            custom_else: None,
            node_type: "class".into(),
            x: 300.0,
            y: 40.0,
            w: None,
            h: None,
            pinned: false,
            parent_node_id: None,
            view: None,
        },
        BatchOp::AddNodePresentation {
            ref_id: Some("$nc".into()),
            id: None,
            diagram_id: "$diag".into(),
            element_id: Some("$el_c".into()),
            custom_title: None,
            custom_guard: None,
            custom_else: None,
            node_type: "class".into(),
            x: 300.0,
            y: 220.0,
            w: None,
            h: None,
            pinned: false,
            parent_node_id: None,
            view: None,
        },
        BatchOp::AddEdgePresentation {
            ref_id: Some("$edge".into()),
            id: None,
            diagram_id: "$diag".into(),
            relation_id: Some("$rel".into()),
            kind: RelationKind::Association,
            source_node_id: "$na".into(),
            target_node_id: "$nb".into(),
            label: "links".into(),
            style: EdgeRouteStyle::Orthogonal,
            waypoints: vec![],
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: Some("right-1".into()),
            target_handle: Some("left-2".into()),
        },
    ];
    let res1 = apply_batch(&proj_path, JournalActor::Human, "add edge with handles", seed_ops)
        .unwrap();
    let diag_id = res1.created_ids["$diag"].clone();
    let edge_id = res1.created_ids["$edge"].clone();
    let rel_id = res1.created_ids["$rel"].clone();
    let el_a_id = res1.created_ids["$el_a"].clone();
    let el_c_id = res1.created_ids["$el_c"].clone();
    let na_id = res1.created_ids["$na"].clone();
    let nc_id = res1.created_ids["$nc"].clone();

    let loaded1 = load_project(&proj_path).unwrap();
    let e1 = &loaded1.diagrams[&diag_id].edges[0];
    assert_eq!(e1.source_handle.as_deref(), Some("right-1"));
    assert_eq!(e1.target_handle.as_deref(), Some("left-2"));

    // 2. 通过 JSON 反序列化校验 double-option：
    //    - 未传 target_handle 时保留 "left-2"
    //    - 显式传入 "source_handle": null 清空为 None
    //    - 同时重连 target_node_id -> nc_id 并切换 kind -> Dependency
    let op_clear_and_reconnect: BatchOp = serde_json::from_value(serde_json::json!({
        "op": "update_edge_presentation",
        "diagram_id": diag_id,
        "edge_id": edge_id,
        "kind": "dependency",
        "target_node_id": nc_id,
        "source_handle": null
    }))
    .unwrap();
    apply_batch(
        &proj_path,
        JournalActor::Human,
        "clear source handle & reconnect target",
        vec![op_clear_and_reconnect],
    )
    .unwrap();

    let loaded2 = load_project(&proj_path).unwrap();
    loaded2.validate_invariants().unwrap();
    let e2 = &loaded2.diagrams[&diag_id].edges[0];
    assert_eq!(e2.kind, RelationKind::Dependency);
    assert_eq!(e2.source_node_id, na_id);
    assert_eq!(e2.target_node_id, nc_id);
    assert_eq!(e2.source_handle, None);
    assert_eq!(e2.target_handle.as_deref(), Some("left-2"));
    // 关联的 SemanticRelation 同步更新
    let rel2 = &loaded2.relations[&rel_id];
    assert_eq!(rel2.kind, RelationKind::Dependency);
    assert_eq!(rel2.source_id, el_a_id);
    assert_eq!(rel2.target_id, el_c_id);

    // 3. 再次重连为自环（source_node_id = nc_id）并重新绑定两个句柄
    let op_self_loop: BatchOp = serde_json::from_value(serde_json::json!({
        "op": "update_edge_presentation",
        "diagram_id": diag_id,
        "edge_id": edge_id,
        "source_node_id": nc_id,
        "source_handle": "top-3",
        "target_handle": "right-1"
    }))
    .unwrap();
    apply_batch(
        &proj_path,
        JournalActor::Human,
        "reconnect edge as self-loop with handles",
        vec![op_self_loop],
    )
    .unwrap();

    let loaded3 = load_project(&proj_path).unwrap();
    loaded3.validate_invariants().unwrap();
    let e3 = &loaded3.diagrams[&diag_id].edges[0];
    assert_eq!(e3.source_node_id, nc_id);
    assert_eq!(e3.target_node_id, nc_id);
    assert_eq!(e3.source_handle.as_deref(), Some("top-3"));
    assert_eq!(e3.target_handle.as_deref(), Some("right-1"));
    let rel3 = &loaded3.relations[&rel_id];
    assert_eq!(rel3.source_id, el_c_id);
    assert_eq!(rel3.target_id, el_c_id);
}

#[test]
fn conceptual_er_traceability_and_scaffold_sequence_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let proj_path = dir.path().join("cer_trace.json");
    create_project(&proj_path, "ConceptualTrace", "").unwrap();

    apply_batch(
        &proj_path,
        JournalActor::Agent,
        "bind conceptual ER elements to confirmed requirement",
        vec![
            BatchOp::UpsertRequirement {
                ref_id: Some("$r1".into()),
                id: None,
                code: "FR-ER-01".into(),
                category: RequirementCategory::Functional,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Confirmed,
                title: "订单实体建模".into(),
                description: "完成订单概念实体建模".into(),
                probe_dimension: None,
                gap_note: None,
                source_clause_ids: vec![],
                acceptance_criteria: vec![],
                ooad: OoadExtraction::default(),
                stakeholder: None,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$uc".into()),
                id: None,
                kind: SemanticKind::UseCase,
                name: "订单管理".into(),
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$r1".into()],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$er_ent".into()),
                id: None,
                kind: SemanticKind::ErEntity,
                name: "OrderEntity".into(),
                logical_name: Some("订单".into()),
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$r1".into()],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$er_attr".into()),
                id: None,
                kind: SemanticKind::ErAttribute,
                name: "order_no".into(),
                logical_name: Some("订单号".into()),
                package_id: None,
                code: None,
                stereotypes: vec!["pk".into()],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$r1".into()],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$er_rel".into()),
                id: None,
                kind: SemanticKind::ErRelationship,
                name: "Places".into(),
                logical_name: Some("下单".into()),
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec!["$r1".into()],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::CreateDiagram {
                ref_id: Some("$d_er".into()),
                id: None,
                kind: DiagramKind::EntityRelationship,
                name: "ER 概念模型".into(),
                logical_name: None,
                level: DiagramLevel::L1,
                owner_package_id: None,
                owner_element_id: None,
                parent_diagram_id: None,
                agent_added: true,
            },
            BatchOp::AddNodePresentation {
                ref_id: None,
                id: None,
                diagram_id: "$d_er".into(),
                element_id: Some("$er_ent".into()),
                custom_title: None,
                custom_guard: None,
                custom_else: None,
                node_type: "er_entity".into(),
                x: 80.0,
                y: 80.0,
                w: None,
                h: None,
                pinned: false,
                parent_node_id: None,
                view: None,
            },
        ],
    )
    .unwrap();

    let mut doc = load_project(&proj_path).unwrap();
    let report = compute_traceability(&doc);
    assert_eq!(report.rows[0].model_db_elements.len(), 3);
    assert_eq!(report.rows[0].conclusion, TraceabilityConclusion::FullLoop);

    // 验证脚手架生成的 L1 时序图 CombinedFragment 包裹两根生命线且 L2 使用 ErEntity 与正名
    let sel = ScaffoldSelection::all();
    apply_three_stage_scaffold(&mut doc, &sel, JournalActor::Agent).unwrap();
    let seq_diag = doc
        .diagrams
        .values()
        .find(|d| d.kind == DiagramKind::Sequence)
        .expect("should create sequence diagram");
    let cf = seq_diag
        .nodes
        .iter()
        .find(|n| n.node_type == "combined-fragment")
        .expect("should have CombinedFragment");
    assert_eq!(cf.x, 92.0);
    assert_eq!(cf.w, 460.0);

    let mut blank = ProjectDocument::new("p_er_scaf", "ErScaf", "");
    apply_three_stage_scaffold(&mut blank, &sel, JournalActor::Agent).unwrap();
    let er_diag = blank
        .diagrams
        .values()
        .find(|d| d.kind == DiagramKind::EntityRelationship)
        .expect("should create ER diagram");
    assert_eq!(er_diag.name, "L2 ER 实体关系模型");
    assert!(blank
        .elements
        .values()
        .any(|e| e.kind == SemanticKind::ErEntity));
}

#[test]
fn import_docx_emmx_and_clause_range_resolution_work_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let emmx = dir.path().join("mind.emmx");
    {
        let f = std::fs::File::create(&emmx).unwrap();
        let mut w = zip::ZipWriter::new(f);
        w.start_file("page/page.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(
            r#"<?xml version="1.0" encoding="UTF-8"?><Page><Shape ID="1"><TextBlock><Text><pp><tp>智慧管家APP</tp></pp><pp><tp>3.1 模块化堆叠架构设计</tp></pp></Text></TextBlock></Shape></Page>"#
                .as_bytes(),
        )
        .unwrap();
        w.finish().unwrap();
    }

    let proj_path = dir.path().join("smart_app.json");
    create_project(&proj_path, "SmartApp", "test").unwrap();
    apply_batch(
        &proj_path,
        JournalActor::Agent,
        "导入 EMMX 并按区间编码绑定需求",
        vec![
            BatchOp::ImportDocxSource {
                ref_id: Some("$src_emmx".into()),
                id: None,
                docx_path: emmx.to_string_lossy().to_string(),
                title: "智慧管家APP脑图".into(),
                code_prefix: Some("EMMX".into()),
            },
            BatchOp::UpsertRequirement {
                ref_id: Some("$req_1".into()),
                id: None,
                code: "NFR-01".into(),
                category: RequirementCategory::NonFunctional,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Confirmed,
                title: "模块化低耦合架构".into(),
                description: "系统应当采用模块化低耦合架构".into(),
                probe_dimension: None,
                gap_note: None,
                source_clause_ids: vec!["EMMX-01..EMMX-02".into()],
                acceptance_criteria: vec![],
                ooad: OoadExtraction::default(),
                stakeholder: None,
            },
        ],
    )
    .unwrap();

    let doc = load_project(&proj_path).unwrap();
    let src = doc.source_documents.values().next().unwrap();
    assert_eq!(src.format, SourceFormat::Emmx);
    assert_eq!(src.clauses.len(), 2);
    let req = doc.requirements.values().next().unwrap();
    assert_eq!(req.source_clause_ids.len(), 2);
}

#[test]
fn batch_contract_fields_ref_resolution_and_cascade_cleanup() {
    let mut doc = ProjectDocument::new("proj-contract", "ContractBatch", "");

    // 1. 创建包、两个需求、表元素与绑定了 mapped_table_id ($ref) 及方法级 requirement_ids ($ref) 的领域类
    let res = apply_batch_in_memory(
        &mut doc,
        JournalActor::Agent,
        "create contract elements",
        vec![
            BatchOp::UpsertPackage {
                ref_id: Some("$pkg".into()),
                id: None,
                name: "order".into(),
                logical_name: Some("订单域".into()),
                parent_id: None,
                language: Some("rust".into()),
                module_root: Some("crates/order".into()),
                layer: None,
            },
            BatchOp::UpsertRequirement {
                ref_id: Some("$req1".into()),
                id: None,
                code: "FR-01".into(),
                category: RequirementCategory::Functional,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Confirmed,
                title: "提交订单".into(),
                description: "".into(),
                probe_dimension: None,
                gap_note: None,
                source_clause_ids: vec![],
                acceptance_criteria: vec![],
                ooad: OoadExtraction::default(),
                stakeholder: None,
            },
            BatchOp::UpsertRequirement {
                ref_id: Some("$req2".into()),
                id: None,
                code: "BR-01".into(),
                category: RequirementCategory::BusinessRule,
                priority: RequirementPriority::P1,
                status: RequirementStatus::Confirmed,
                title: "库存校验".into(),
                description: "".into(),
                probe_dimension: None,
                gap_note: None,
                source_clause_ids: vec![],
                acceptance_criteria: vec![],
                ooad: OoadExtraction::default(),
                stakeholder: None,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$tbl".into()),
                id: None,
                kind: SemanticKind::Table,
                name: "t_order".into(),
                logical_name: Some("订单表".into()),
                package_id: Some("$pkg".into()),
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$cls".into()),
                id: None,
                kind: SemanticKind::Class,
                name: "Order".into(),
                logical_name: Some("订单".into()),
                package_id: Some("$pkg".into()),
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![OperationDef {
                    visibility: Visibility::Public,
                    name: "submit".into(),
                    logical_name: Some("提交".into()),
                    params: vec![],
                    return_type: "Result<OrderId>".into(),
                    endpoint: Some("POST /api/orders".into()),
                    preconditions: vec!["items.len() > 0".into()],
                    postconditions: vec!["status == Created".into()],
                    requirement_ids: vec!["$req1".into(), "$req2".into()],
                }],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                source_path: Some("crates/order/src/order.rs".into()),
                mapped_table_id: Some("$tbl".into()),
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
        ],
    )
    .unwrap();

    let pkg_id = res.created_ids["$pkg"].clone();
    let req1_id = res.created_ids["$req1"].clone();
    let req2_id = res.created_ids["$req2"].clone();
    let tbl_id = res.created_ids["$tbl"].clone();
    let cls_id = res.created_ids["$cls"].clone();

    assert_eq!(doc.packages[0].language.as_deref(), Some("rust"));
    assert_eq!(
        doc.packages[0].module_root.as_deref(),
        Some("crates/order")
    );
    assert_eq!(
        doc.elements[&cls_id].source_path.as_deref(),
        Some("crates/order/src/order.rs")
    );
    assert_eq!(
        doc.elements[&cls_id].mapped_table_id.as_deref(),
        Some(tbl_id.as_str())
    );
    assert_eq!(
        doc.elements[&cls_id].operations[0].requirement_ids,
        vec![req1_id.clone(), req2_id.clone()]
    );

    // 2. 更新包但不传 language / module_root 时保留原有值
    apply_batch_in_memory(
        &mut doc,
        JournalActor::Human,
        "rename pkg keep metadata",
        vec![BatchOp::UpsertPackage {
            ref_id: None,
            id: Some(pkg_id.clone()),
            name: "order_core".into(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        }],
    )
    .unwrap();
    assert_eq!(doc.packages[0].name, "order_core");
    assert_eq!(doc.packages[0].language.as_deref(), Some("rust"));
    assert_eq!(
        doc.packages[0].module_root.as_deref(),
        Some("crates/order")
    );

    // 3. DeleteRequirement 同步级联清理 OperationDef.requirement_ids
    apply_batch_in_memory(
        &mut doc,
        JournalActor::Human,
        "delete req1",
        vec![BatchOp::DeleteRequirement { id: req1_id }],
    )
    .unwrap();
    assert_eq!(
        doc.elements[&cls_id].operations[0].requirement_ids,
        vec![req2_id]
    );
    doc.validate_invariants().unwrap();

    // 4. DeleteElement 删除表元素时同步清空指向它的 mapped_table_id
    apply_batch_in_memory(
        &mut doc,
        JournalActor::Human,
        "delete mapped table",
        vec![BatchOp::DeleteElement { id: tbl_id }],
    )
    .unwrap();
    assert_eq!(doc.elements[&cls_id].mapped_table_id, None);
    doc.validate_invariants().unwrap();
}

#[test]
fn traceability_counts_operation_level_requirement_ids() {
    let mut doc = ProjectDocument::new("proj-op-trace", "OpTrace", "");

    apply_batch_in_memory(
        &mut doc,
        JournalActor::Agent,
        "link requirement via operation requirement_ids",
        vec![
            BatchOp::UpsertRequirement {
                ref_id: Some("$req".into()),
                id: None,
                code: "FR-OP-01".into(),
                category: RequirementCategory::Functional,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Confirmed,
                title: "方法级需求追溯".into(),
                description: "".into(),
                probe_dimension: None,
                gap_note: None,
                source_clause_ids: vec![],
                acceptance_criteria: vec![],
                ooad: OoadExtraction {
                    objects: vec![],
                    behaviors: vec![OoadMemberRef {
                        term: "执行".into(),
                        member_dsl: "+execute(): void".into(),
                        target_element_id: None,
                        member_name: "execute".into(),
                        kind: OoadMemberKind::Method,
                    }],
                    attributes: vec![],
                    metrics: vec![],
                },
                stakeholder: None,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$uc".into()),
                id: None,
                kind: SemanticKind::UseCase,
                name: "TriggerFlow".into(),
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![OperationDef {
                    visibility: Visibility::Public,
                    name: "dispatch".into(),
                    logical_name: None,
                    params: vec![],
                    return_type: "void".into(),
                    endpoint: None,
                    preconditions: vec![],
                    postconditions: vec![],
                    requirement_ids: vec!["$req".into()],
                }],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![], // 仅通过 op.requirement_ids 关联
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$svc".into()),
                id: None,
                kind: SemanticKind::Service,
                name: "OrderAppService".into(),
                logical_name: None,
                package_id: None,
                code: None,
                stereotypes: vec![],
                description: "".into(),
                attributes: vec![],
                operations: vec![OperationDef {
                    visibility: Visibility::Public,
                    name: "execute".into(),
                    logical_name: None,
                    params: vec![],
                    return_type: "void".into(),
                    endpoint: Some("cmd:execute".into()),
                    preconditions: vec![],
                    postconditions: vec![],
                    requirement_ids: vec!["$req".into()],
                }],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![], // 仅通过 op.requirement_ids 关联
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
            BatchOp::CreateDiagram {
                ref_id: Some("$diag".into()),
                id: None,
                kind: DiagramKind::Class,
                name: "ServiceDiagram".into(),
                logical_name: None,
                level: DiagramLevel::L1,
                owner_package_id: None,
                owner_element_id: None,
                parent_diagram_id: None,
                agent_added: true,
            },
            BatchOp::AddNodePresentation {
                ref_id: None,
                id: None,
                diagram_id: "$diag".into(),
                element_id: Some("$svc".into()),
                custom_title: None,
                custom_guard: None,
                custom_else: None,
                node_type: "service".into(),
                x: 80.0,
                y: 80.0,
                w: None,
                h: None,
                pinned: false,
                parent_node_id: None,
                view: None,
            },
        ],
    )
    .unwrap();

    let report = compute_traceability(&doc);
    assert_eq!(report.rows.len(), 1);
    let row = &report.rows[0];
    assert_eq!(row.flow_elements.len(), 1);
    assert_eq!(row.flow_elements[0].name, "TriggerFlow");
    assert_eq!(row.model_db_elements.len(), 1);
    assert_eq!(row.model_db_elements[0].name, "OrderAppService");
    assert!(row.missing_ooad_members.is_empty());
    assert_eq!(row.conclusion, TraceabilityConclusion::FullLoop);
}

#[test]
fn batch_dual_space_layer_origin_realized_by_preservation_and_delete_cascade() {
    let mut doc = ProjectDocument::new("proj-dual-batch", "DualBatch", "");

    let res = apply_batch_in_memory(
        &mut doc,
        JournalActor::Agent,
        "create design and reversed elements with $ref realized_by_ids",
        vec![
            BatchOp::UpsertPackage {
                ref_id: Some("$pkg_des".into()),
                id: None,
                name: "03_domain".into(),
                logical_name: Some("设计域".into()),
                parent_id: None,
                language: None,
                module_root: None,
                layer: Some(astahrust_model::ModelLayer::Design),
            },
            BatchOp::UpsertPackage {
                ref_id: Some("$pkg_rev".into()),
                id: None,
                name: "90_code_reality".into(),
                logical_name: Some("代码现状".into()),
                parent_id: None,
                language: Some("java".into()),
                module_root: None,
                layer: Some(astahrust_model::ModelLayer::Reversed),
            },
            BatchOp::UpsertElement {
                ref_id: Some("$el_rev".into()),
                id: None,
                kind: SemanticKind::Service,
                name: "RealOrderService".into(),
                logical_name: None,
                package_id: Some("$pkg_rev".into()),
                code: None,
                stereotypes: vec![],
                description: String::new(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                source_path: Some("src/main/java/RealOrderService.java".into()),
                mapped_table_id: None,
                origin: Some(astahrust_model::ModelLayer::Reversed),
                realized_by_ids: None,
                agent_added: false,
            },
            BatchOp::UpsertElement {
                ref_id: Some("$el_des".into()),
                id: None,
                kind: SemanticKind::Service,
                name: "OrderService".into(),
                logical_name: Some("订单服务".into()),
                package_id: Some("$pkg_des".into()),
                code: None,
                stereotypes: vec![],
                description: String::new(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                source_path: None,
                mapped_table_id: None,
                origin: Some(astahrust_model::ModelLayer::Design),
                realized_by_ids: Some(vec!["$el_rev".into()]),
                agent_added: true,
            },
        ],
    )
    .unwrap();

    let pkg_des_id = res.created_ids["$pkg_des"].clone();
    let el_des_id = res.created_ids["$el_des"].clone();
    let el_rev_id = res.created_ids["$el_rev"].clone();

    assert_eq!(doc.packages[0].layer, Some(astahrust_model::ModelLayer::Design));
    assert_eq!(doc.packages[1].layer, Some(astahrust_model::ModelLayer::Reversed));
    assert_eq!(
        doc.elements[&el_des_id].realized_by_ids,
        vec![el_rev_id.clone()]
    );

    // 再次更新不传 layer / origin / realized_by_ids (None) 时保留原值
    apply_batch_in_memory(
        &mut doc,
        JournalActor::Human,
        "update without layer/origin/realized_by_ids preserves them",
        vec![
            BatchOp::UpsertPackage {
                ref_id: None,
                id: Some(pkg_des_id.clone()),
                name: "03_domain_v2".into(),
                logical_name: None,
                parent_id: None,
                language: None,
                module_root: None,
                layer: None,
            },
            BatchOp::UpsertElement {
                ref_id: None,
                id: Some(el_des_id.clone()),
                kind: SemanticKind::Service,
                name: "OrderServiceV2".into(),
                logical_name: None,
                package_id: Some(pkg_des_id),
                code: None,
                stereotypes: vec![],
                description: String::new(),
                attributes: vec![],
                operations: vec![],
                columns: vec![],
                enum_literals: vec![],
                state_behaviors: None,
                requirement_ids: vec![],
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            },
        ],
    )
    .unwrap();
    assert_eq!(doc.packages[0].layer, Some(astahrust_model::ModelLayer::Design));
    assert_eq!(
        doc.elements[&el_des_id].origin,
        Some(astahrust_model::ModelLayer::Design)
    );
    assert_eq!(
        doc.elements[&el_des_id].realized_by_ids,
        vec![el_rev_id.clone()]
    );

    // DeleteElement 级联清理其他元素的 realized_by_ids
    apply_batch_in_memory(
        &mut doc,
        JournalActor::Human,
        "delete reversed element cascades realized_by_ids",
        vec![BatchOp::DeleteElement { id: el_rev_id }],
    )
    .unwrap();
    assert!(doc.elements[&el_des_id].realized_by_ids.is_empty());
    doc.validate_invariants().unwrap();
}
