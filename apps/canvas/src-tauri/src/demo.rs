//! 内置中文演示项目构建器。
//!
//! 提供 3 套相互独立的 `schema_version = 2` 开箱演示项目：
//! 1. `order-center`（电商订单系统）：包含 6 张分层图表（含升级后的 Chen 概念 ER 图）、5 段复合原文、9 条需求（含 `Assumption` 规则与 OOAD 缺口）、孤儿用例，用于全功能闭环演示；
//! 2. `smart-academic`（智慧教务系统）：包含 3 张核心图（用例 / 选课类 / 时序）、4 段原文与词典，展示独立多项目切换；
//! 3. `after-sales`（售后服务系统）：初始 0 张图与 0 元素，含 4 段原文与 6 条已拆解需求，用于演示「从 0 一键生成 L0➔L1➔L2 建模草图」。

use std::collections::BTreeMap;

use astahrust_diagram::auto_layout_diagram;
use astahrust_model::{
    AcceptanceCriterion, AttributeDef, ClauseKind, ColumnDef, DiagramDocument, DiagramKind,
    DiagramLevel, EdgePresentation, EdgeRouteStyle, ErCardinality, ErDisplayMode, GlossaryTerm,
    NodePresentation, OoadExtraction, OoadMemberKind, OoadMemberRef, OoadMetric, OoadObjectRef,
    OperationDef, PackageNode, ParameterDef, ProjectDocument, RelationEnd, RelationKind,
    RequirementCategory, RequirementPriority, RequirementSpec, RequirementStatus, SemanticElement,
    SemanticKind, SemanticRelation, SourceClause, SourceDocument, SourceFormat, Visibility,
};
use astahrust_project::annotate_clause_pos;

/// 构建桌面端首次启动自带的 3 套独立演示项目。
pub fn build_demo_projects() -> Vec<ProjectDocument> {
    vec![
        build_order_center_demo(),
        build_smart_academic_demo(),
        build_after_sales_demo(),
    ]
}

fn make_clause(id: &str, code: &str, kind: ClauseKind, section: &str, text: &str) -> SourceClause {
    SourceClause {
        id: id.to_string(),
        code: code.to_string(),
        kind,
        section: section.to_string(),
        text: text.to_string(),
        ignored: false,
        annotations: annotate_clause_pos(text),
    }
}

fn make_glossary(
    id: &str,
    term_zh: &str,
    term_en: &str,
    definition: &str,
    forbidden: &[&str],
) -> GlossaryTerm {
    GlossaryTerm {
        id: id.to_string(),
        term_zh: term_zh.to_string(),
        term_en: term_en.to_string(),
        definition: definition.to_string(),
        forbidden_synonyms: forbidden.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn make_ac(
    id: &str,
    code: &str,
    description: &str,
    el_ids: &[&str],
    rel_ids: &[&str],
) -> AcceptanceCriterion {
    AcceptanceCriterion {
        id: id.to_string(),
        code: code.to_string(),
        description: description.to_string(),
        verified_by_element_ids: el_ids.iter().map(|s| (*s).to_string()).collect(),
        verified_by_relation_ids: rel_ids.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn make_rel(
    id: &str,
    kind: RelationKind,
    name: &str,
    source_id: &str,
    target_id: &str,
) -> SemanticRelation {
    SemanticRelation {
        id: id.to_string(),
        kind,
        name: name.to_string(),
        logical_name: None,
        source_id: source_id.to_string(),
        target_id: target_id.to_string(),
        stereotype: None,
        guard: None,
        effect: None,
        source_end: RelationEnd::default(),
        target_end: RelationEnd::default(),
    }
}

fn make_edge(
    id: &str,
    relation_id: Option<&str>,
    kind: RelationKind,
    source_node_id: &str,
    target_node_id: &str,
    label: &str,
) -> EdgePresentation {
    EdgePresentation {
        id: id.to_string(),
        relation_id: relation_id.map(str::to_string),
        kind,
        source_node_id: source_node_id.to_string(),
        target_node_id: target_node_id.to_string(),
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

// ============================================================================
// 1. 电商订单系统（order-center）
// ============================================================================

fn build_order_center_demo() -> ProjectDocument {
    let mut doc = ProjectDocument::new(
        "order-center",
        "电商订单系统",
        "覆盖下单、优惠券分摊、库存扣减、售后退款与对账结算的全链路软件工程示例项目",
    );
    doc.next_seq = 200;

    // 1. 多级包结构
    doc.packages = vec![
        PackageNode {
            id: "pkg-oc-01".to_string(),
            name: "01_业务上下文".to_string(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        },
        PackageNode {
            id: "pkg-oc-02".to_string(),
            name: "02_用例模型".to_string(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        },
        PackageNode {
            id: "pkg-oc-03".to_string(),
            name: "03_领域模型".to_string(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        },
        PackageNode {
            id: "pkg-oc-03-domain".to_string(),
            name: "domain".to_string(),
            logical_name: Some("领域模型".to_string()),
            parent_id: Some("pkg-oc-03".to_string()),
            language: None,
            module_root: None,
            layer: None,
        },
        PackageNode {
            id: "pkg-oc-03-lifecycle".to_string(),
            name: "lifecycle".to_string(),
            logical_name: Some("生命周期".to_string()),
            parent_id: Some("pkg-oc-03".to_string()),
            language: None,
            module_root: None,
            layer: None,
        },
        PackageNode {
            id: "pkg-oc-04".to_string(),
            name: "04_数据存储".to_string(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        },
        PackageNode {
            id: "pkg-oc-04-persistence".to_string(),
            name: "persistence".to_string(),
            logical_name: Some("持久化层".to_string()),
            parent_id: Some("pkg-oc-04".to_string()),
            language: None,
            module_root: None,
            layer: None,
        },
    ];

    // 2. 原始需求文档（5 段复合原文）
    let src_doc = SourceDocument {
        id: "src-oc-01".to_string(),
        title: "电商订单与优惠结算需求说明书.md".to_string(),
        format: SourceFormat::SrsMarkdown,
        raw_path: None,
        imported_at: "2026-11-27T09:00:00Z".to_string(),
        clauses: vec![
            make_clause(
                "cl-oc-01",
                "SRC-01",
                ClauseKind::Paragraph,
                "1.1 下单与库存扣减",
                "买家提交订单时，系统校验商品库存并扣减可用数量，计算订单应付金额并在 500ms 内生成待支付订单。",
            ),
            make_clause(
                "cl-oc-02",
                "SRC-02",
                ClauseKind::Paragraph,
                "1.2 优惠抵扣与超时关单",
                "买家可在订单支付前使用优惠券按比例分摊抵扣订单金额，超时 30 分钟未支付系统自动取消订单并释放库存。",
            ),
            make_clause(
                "cl-oc-03",
                "SRC-03",
                ClauseKind::Paragraph,
                "1.3 售后退款审核",
                "商家审核售后退款申请后，系统原路退回实付金额并记录退款流水。",
            ),
            make_clause(
                "cl-oc-04",
                "SRC-04",
                ClauseKind::ListItem,
                "1.4 财务日终对账",
                "系统应在每日凌晨自动对账并生成结算汇总报表供财务导出。",
            ),
            make_clause(
                "cl-oc-05",
                "SRC-05",
                ClauseKind::ListItem,
                "1.5 物流状态同步",
                "当订单发生部分发货时，物流子系统需实时同步快递单号与签收状态至订单中心。",
            ),
        ],
    };
    doc.source_documents.insert(src_doc.id.clone(), src_doc);

    // 3. 统一术语词典
    for term in [
        make_glossary(
            "gls-oc-01",
            "订单",
            "Order",
            "买家购买商品生成的交易主聚合实体",
            &["OrderInfo", "Bill", "购物单"],
        ),
        make_glossary(
            "gls-oc-02",
            "订单项",
            "OrderItem",
            "订单中单一 SKU 的购买明细行",
            &["OrderDetail", "LineData"],
        ),
        make_glossary(
            "gls-oc-03",
            "优惠券",
            "Coupon",
            "用于抵扣订单实付金额的营销凭证",
            &["PromoTicket", "VoucherCode"],
        ),
        make_glossary(
            "gls-oc-04",
            "商品库存",
            "Inventory",
            "可售商品的实时可用数量账本",
            &["StockInfo", "WarehouseCount"],
        ),
    ] {
        doc.glossary.insert(term.id.clone(), term);
    }

    // 4. 语义元素构建
    // L0 用例 & 外部参与者
    let mut el_actor_buyer = SemanticElement::minimal("el-oc-actor-buyer", SemanticKind::Actor, "买家");
    el_actor_buyer.package_id = Some("pkg-oc-02".to_string());
    el_actor_buyer.requirement_ids = vec!["req-oc-01".to_string(), "req-oc-04".to_string()];

    let mut el_actor_seller = SemanticElement::minimal("el-oc-actor-seller", SemanticKind::Actor, "商家");
    el_actor_seller.package_id = Some("pkg-oc-02".to_string());
    el_actor_seller.requirement_ids = vec!["req-oc-07".to_string()];

    let mut el_actor_timer =
        SemanticElement::minimal("el-oc-actor-timer", SemanticKind::Actor, "定时调度器");
    el_actor_timer.package_id = Some("pkg-oc-02".to_string());
    el_actor_timer.requirement_ids = vec!["req-oc-06".to_string()];

    let mut el_uc_boundary = SemanticElement::minimal(
        "el-oc-uc-boundary",
        SemanticKind::SystemBoundary,
        "电商订单中心边界",
    );
    el_uc_boundary.package_id = Some("pkg-oc-02".to_string());
    el_uc_boundary.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_uc_submit = SemanticElement::minimal("el-oc-uc-submit", SemanticKind::UseCase, "提交订单");
    el_uc_submit.package_id = Some("pkg-oc-02".to_string());
    el_uc_submit.requirement_ids = vec![
        "req-oc-01".to_string(),
        "req-oc-02".to_string(),
        "req-oc-03".to_string(),
    ];

    let mut el_uc_pay = SemanticElement::minimal("el-oc-uc-pay", SemanticKind::UseCase, "支付与关单");
    el_uc_pay.package_id = Some("pkg-oc-02".to_string());
    el_uc_pay.requirement_ids = vec![
        "req-oc-04".to_string(),
        "req-oc-06".to_string(),
        "req-oc-09".to_string(),
    ];

    let mut el_uc_refund =
        SemanticElement::minimal("el-oc-uc-refund", SemanticKind::UseCase, "审核售后退款");
    el_uc_refund.package_id = Some("pkg-oc-02".to_string());
    el_uc_refund.requirement_ids = vec!["req-oc-07".to_string()];

    // 故意不绑定任何 requirement_ids 的孤儿用例（触发 DES-ORPHAN-01）
    let mut el_uc_coupon =
        SemanticElement::minimal("el-oc-uc-coupon", SemanticKind::UseCase, "使用优惠券");
    el_uc_coupon.package_id = Some("pkg-oc-02".to_string());
    el_uc_coupon.description = "待补充需求依据关联的独立用例".to_string();

    // DFD 元素
    let mut el_dfd_buyer =
        SemanticElement::minimal("el-oc-dfd-buyer", SemanticKind::ExternalEntity, "买家端");
    el_dfd_buyer.package_id = Some("pkg-oc-01".to_string());
    el_dfd_buyer.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_dfd_paygw =
        SemanticElement::minimal("el-oc-dfd-paygw", SemanticKind::ExternalEntity, "支付网关");
    el_dfd_paygw.package_id = Some("pkg-oc-01".to_string());
    el_dfd_paygw.requirement_ids = vec!["req-oc-06".to_string()];

    let mut el_dfd_sys =
        SemanticElement::minimal("el-oc-dfd-sys", SemanticKind::Process, "电商订单核心处理");
    el_dfd_sys.package_id = Some("pkg-oc-01".to_string());
    el_dfd_sys.code = Some("P0".to_string());
    el_dfd_sys.requirement_ids = vec!["req-oc-01".to_string(), "req-oc-04".to_string()];

    let mut el_dfd_p1 =
        SemanticElement::minimal("el-oc-dfd-p1", SemanticKind::Process, "创建并校验订单");
    el_dfd_p1.package_id = Some("pkg-oc-01".to_string());
    el_dfd_p1.code = Some("1.1".to_string());
    el_dfd_p1.requirement_ids = vec!["req-oc-01".to_string(), "req-oc-02".to_string()];

    let mut el_dfd_p2 =
        SemanticElement::minimal("el-oc-dfd-p2", SemanticKind::Process, "计算优惠分摊");
    el_dfd_p2.package_id = Some("pkg-oc-01".to_string());
    el_dfd_p2.code = Some("1.2".to_string());
    el_dfd_p2.requirement_ids = vec!["req-oc-04".to_string(), "req-oc-05".to_string()];

    let mut el_dfd_ds_order =
        SemanticElement::minimal("el-oc-dfd-ds-order", SemanticKind::DataStore, "D1 订单主库");
    el_dfd_ds_order.package_id = Some("pkg-oc-01".to_string());
    el_dfd_ds_order.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_dfd_ds_inv =
        SemanticElement::minimal("el-oc-dfd-ds-inv", SemanticKind::DataStore, "D2 库存台账");
    el_dfd_ds_inv.package_id = Some("pkg-oc-01".to_string());
    el_dfd_ds_inv.requirement_ids = vec!["req-oc-02".to_string()];

    // L1 领域类图元素
    let mut el_cls_policy_iface =
        SemanticElement::minimal("el-oc-cls-policy", SemanticKind::Interface, "DiscountPolicy");
    el_cls_policy_iface.logical_name = Some("优惠策略接口".to_string());
    el_cls_policy_iface.package_id = Some("pkg-oc-03-domain".to_string());
    el_cls_policy_iface.stereotypes = vec!["«interface»".to_string()];
    el_cls_policy_iface.requirement_ids = vec!["req-oc-04".to_string(), "req-oc-05".to_string()];
    el_cls_policy_iface.operations = vec![OperationDef {
        visibility: Visibility::Public,
        name: "calculateDiscount".to_string(),
        logical_name: None,
        params: vec![ParameterDef {
            name: "orderAmount".to_string(),
            data_type: "Decimal".to_string(),
        }],
        return_type: "Decimal".to_string(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    }];

    let mut el_cls_policy_impl =
        SemanticElement::minimal("el-oc-cls-fixed-policy", SemanticKind::Class, "CouponDiscountPolicy");
    el_cls_policy_impl.logical_name = Some("优惠券按比例分摊策略".to_string());
    el_cls_policy_impl.package_id = Some("pkg-oc-03-domain".to_string());
    el_cls_policy_impl.requirement_ids = vec!["req-oc-04".to_string()];
    el_cls_policy_impl.operations = vec![OperationDef {
        visibility: Visibility::Public,
        name: "calculateDiscount".to_string(),
        logical_name: None,
        params: vec![ParameterDef {
            name: "orderAmount".to_string(),
            data_type: "Decimal".to_string(),
        }],
        return_type: "Decimal".to_string(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    }];

    // Order 类故意缺 discountAmount 属性和 apportionDiscount 方法，供演示 [+ 补建到类]
    let mut el_cls_order = SemanticElement::minimal("el-oc-cls-order", SemanticKind::Class, "Order");
    el_cls_order.logical_name = Some("订单".to_string());
    el_cls_order.package_id = Some("pkg-oc-03-domain".to_string());
    el_cls_order.stereotypes = vec!["«aggregate»".to_string()];
    el_cls_order.requirement_ids = vec![
        "req-oc-01".to_string(),
        "req-oc-02".to_string(),
        "req-oc-04".to_string(),
        "req-oc-06".to_string(),
    ];
    el_cls_order.attributes = vec![
        AttributeDef {
            visibility: Visibility::Private,
            name: "orderId".to_string(),
            logical_name: None,
            data_type: "String".to_string(),
            multiplicity: None,
            default_value: None,
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "status".to_string(),
            logical_name: None,
            data_type: "OrderStatus".to_string(),
            multiplicity: None,
            default_value: Some("Pending".to_string()),
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "totalAmount".to_string(),
            logical_name: None,
            data_type: "Decimal".to_string(),
            multiplicity: None,
            default_value: Some("0.00".to_string()),
        },
    ];
    el_cls_order.operations = vec![
        OperationDef {
            visibility: Visibility::Public,
            name: "submit".to_string(),
            logical_name: None,
            params: vec![],
            return_type: "void".to_string(),
            endpoint: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            requirement_ids: Vec::new(),
        },
        OperationDef {
            visibility: Visibility::Public,
            name: "cancel".to_string(),
            logical_name: None,
            params: vec![ParameterDef {
                name: "reason".to_string(),
                data_type: "String".to_string(),
            }],
            return_type: "void".to_string(),
            endpoint: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            requirement_ids: Vec::new(),
        },
    ];

    let mut el_cls_item =
        SemanticElement::minimal("el-oc-cls-item", SemanticKind::Class, "OrderItem");
    el_cls_item.logical_name = Some("订单项".to_string());
    el_cls_item.package_id = Some("pkg-oc-03-domain".to_string());
    el_cls_item.requirement_ids = vec!["req-oc-01".to_string(), "req-oc-04".to_string()];
    el_cls_item.attributes = vec![
        AttributeDef {
            visibility: Visibility::Private,
            name: "skuId".to_string(),
            logical_name: None,
            data_type: "String".to_string(),
            multiplicity: None,
            default_value: None,
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "quantity".to_string(),
            logical_name: None,
            data_type: "Int".to_string(),
            multiplicity: None,
            default_value: None,
        },
    ];

    let mut el_cls_coupon =
        SemanticElement::minimal("el-oc-cls-coupon", SemanticKind::Class, "Coupon");
    el_cls_coupon.logical_name = Some("优惠券".to_string());
    el_cls_coupon.package_id = Some("pkg-oc-03-domain".to_string());
    el_cls_coupon.requirement_ids = vec!["req-oc-04".to_string(), "req-oc-05".to_string()];
    el_cls_coupon.attributes = vec![AttributeDef {
        visibility: Visibility::Private,
        name: "couponCode".to_string(),
        logical_name: None,
        data_type: "String".to_string(),
        multiplicity: None,
        default_value: None,
    }];

    let mut el_cls_service =
        SemanticElement::minimal("el-oc-cls-service", SemanticKind::Service, "OrderService");
    el_cls_service.logical_name = Some("订单应用服务".to_string());
    el_cls_service.package_id = Some("pkg-oc-03-domain".to_string());
    el_cls_service.stereotypes = vec!["«service»".to_string()];
    el_cls_service.requirement_ids = vec![
        "req-oc-01".to_string(),
        "req-oc-02".to_string(),
        "req-oc-03".to_string(),
        "req-oc-06".to_string(),
        "req-oc-09".to_string(),
    ];
    el_cls_service.operations = vec![
        OperationDef {
            visibility: Visibility::Public,
            name: "placeOrder".to_string(),
            logical_name: None,
            params: vec![ParameterDef {
                name: "buyerId".to_string(),
                data_type: "String".to_string(),
            }],
            return_type: "Order".to_string(),
            endpoint: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            requirement_ids: Vec::new(),
        },
        OperationDef {
            visibility: Visibility::Public,
            name: "closeExpiredOrders".to_string(),
            logical_name: None,
            params: vec![],
            return_type: "Int".to_string(),
            endpoint: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            requirement_ids: Vec::new(),
        },
    ];

    let mut el_enum_status =
        SemanticElement::minimal("el-oc-enum-status", SemanticKind::Enum, "OrderStatus");
    el_enum_status.logical_name = Some("订单状态".to_string());
    el_enum_status.package_id = Some("pkg-oc-03-lifecycle".to_string());
    el_enum_status.stereotypes = vec!["«enumeration»".to_string()];
    el_enum_status.enum_literals = vec![
        "Pending".to_string(),
        "Paid".to_string(),
        "Shipped".to_string(),
        "Cancelled".to_string(),
        "Refunded".to_string(),
    ];
    el_enum_status.requirement_ids = vec!["req-oc-06".to_string()];

    // L1 时序图生命线与组合片段
    let mut el_seq_gateway =
        SemanticElement::minimal("el-oc-seq-gw", SemanticKind::Lifeline, "OrderGateway");
    el_seq_gateway.logical_name = Some("网关入口".to_string());
    el_seq_gateway.package_id = Some("pkg-oc-03-domain".to_string());
    el_seq_gateway.requirement_ids = vec!["req-oc-01".to_string(), "req-oc-03".to_string()];

    let mut el_seq_inv =
        SemanticElement::minimal("el-oc-seq-inv", SemanticKind::Lifeline, "InventoryService");
    el_seq_inv.logical_name = Some("库存服务".to_string());
    el_seq_inv.package_id = Some("pkg-oc-03-domain".to_string());
    el_seq_inv.requirement_ids = vec!["req-oc-02".to_string(), "req-oc-06".to_string()];

    let mut el_seq_alt =
        SemanticElement::minimal("el-oc-seq-alt", SemanticKind::CombinedFragment, "alt");
    el_seq_alt.package_id = Some("pkg-oc-03-domain".to_string());
    el_seq_alt.requirement_ids = vec!["req-oc-02".to_string()];

    // L1 物理 ER 表
    let mut el_tbl_order = SemanticElement::minimal("el-oc-tbl-order", SemanticKind::Table, "t_order");
    el_tbl_order.logical_name = Some("订单主表".to_string());
    el_tbl_order.package_id = Some("pkg-oc-04-persistence".to_string());
    el_tbl_order.requirement_ids = vec![
        "req-oc-01".to_string(),
        "req-oc-03".to_string(),
        "req-oc-06".to_string(),
    ];
    el_tbl_order.columns = vec![
        ColumnDef {
            name: "id".to_string(),
            logical_name: Some("订单主键".to_string()),
            data_type: "BIGINT".to_string(),
            pk: true,
            fk: false,
            not_null: true,
            unique: true,
            default_value: None,
        },
        ColumnDef {
            name: "order_no".to_string(),
            logical_name: Some("订单编号".to_string()),
            data_type: "VARCHAR(32)".to_string(),
            pk: false,
            fk: false,
            not_null: true,
            unique: true,
            default_value: None,
        },
        ColumnDef {
            name: "total_amount".to_string(),
            logical_name: Some("应付金额".to_string()),
            data_type: "DECIMAL(12,2)".to_string(),
            pk: false,
            fk: false,
            not_null: true,
            unique: false,
            default_value: Some("0.00".to_string()),
        },
        ColumnDef {
            name: "status".to_string(),
            logical_name: Some("状态".to_string()),
            data_type: "VARCHAR(20)".to_string(),
            pk: false,
            fk: false,
            not_null: true,
            unique: false,
            default_value: Some("'Pending'".to_string()),
        },
    ];

    let mut el_tbl_item =
        SemanticElement::minimal("el-oc-tbl-item", SemanticKind::Table, "t_order_item");
    el_tbl_item.logical_name = Some("订单明细表".to_string());
    el_tbl_item.package_id = Some("pkg-oc-04-persistence".to_string());
    el_tbl_item.requirement_ids = vec!["req-oc-01".to_string()];
    el_tbl_item.columns = vec![
        ColumnDef {
            name: "id".to_string(),
            logical_name: Some("明细主键".to_string()),
            data_type: "BIGINT".to_string(),
            pk: true,
            fk: false,
            not_null: true,
            unique: true,
            default_value: None,
        },
        ColumnDef {
            name: "order_id".to_string(),
            logical_name: Some("订单外键".to_string()),
            data_type: "BIGINT".to_string(),
            pk: false,
            fk: true,
            not_null: true,
            unique: false,
            default_value: None,
        },
        ColumnDef {
            name: "sku_id".to_string(),
            logical_name: Some("商品SKU".to_string()),
            data_type: "VARCHAR(32)".to_string(),
            pk: false,
            fk: false,
            not_null: true,
            unique: false,
            default_value: None,
        },
    ];

    let mut el_tbl_coupon_usage = SemanticElement::minimal(
        "el-oc-tbl-coupon-usage",
        SemanticKind::Table,
        "t_coupon_usage",
    );
    el_tbl_coupon_usage.logical_name = Some("用券分摊流水表".to_string());
    el_tbl_coupon_usage.package_id = Some("pkg-oc-04-persistence".to_string());
    el_tbl_coupon_usage.requirement_ids = vec!["req-oc-04".to_string(), "req-oc-09".to_string()];
    el_tbl_coupon_usage.columns = vec![
        ColumnDef {
            name: "id".to_string(),
            logical_name: Some("流水主键".to_string()),
            data_type: "BIGINT".to_string(),
            pk: true,
            fk: false,
            not_null: true,
            unique: true,
            default_value: None,
        },
        ColumnDef {
            name: "order_id".to_string(),
            logical_name: Some("关联订单".to_string()),
            data_type: "BIGINT".to_string(),
            pk: false,
            fk: true,
            not_null: true,
            unique: false,
            default_value: None,
        },
        ColumnDef {
            name: "deduct_amount".to_string(),
            logical_name: Some("分摊抵扣额".to_string()),
            data_type: "DECIMAL(12,2)".to_string(),
            pk: false,
            fk: false,
            not_null: true,
            unique: false,
            default_value: None,
        },
    ];

    // L1 Chen 氏概念 ER 模型元素（实体 - 属性 - 联系）
    let mut el_cer_buyer = SemanticElement::minimal("el-oc-cer-buyer", SemanticKind::ErEntity, "Buyer");
    el_cer_buyer.logical_name = Some("买家".to_string());
    el_cer_buyer.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_buyer.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_order = SemanticElement::minimal("el-oc-cer-order", SemanticKind::ErEntity, "OrderEntity");
    el_cer_order.logical_name = Some("订单".to_string());
    el_cer_order.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_order.requirement_ids = vec!["req-oc-01".to_string(), "req-oc-06".to_string()];

    let mut el_cer_item = SemanticElement::minimal("el-oc-cer-item", SemanticKind::ErEntity, "OrderItemEntity");
    el_cer_item.logical_name = Some("订单明细".to_string());
    el_cer_item.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_item.stereotypes = vec!["weak".to_string()];
    el_cer_item.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_coupon = SemanticElement::minimal("el-oc-cer-coupon", SemanticKind::ErEntity, "CouponEntity");
    el_cer_coupon.logical_name = Some("优惠券".to_string());
    el_cer_coupon.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_coupon.requirement_ids = vec!["req-oc-04".to_string()];

    let mut el_cer_attr_uid = SemanticElement::minimal("el-oc-cer-attr-uid", SemanticKind::ErAttribute, "buyer_id");
    el_cer_attr_uid.logical_name = Some("买家ID".to_string());
    el_cer_attr_uid.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_attr_uid.stereotypes = vec!["pk".to_string()];
    el_cer_attr_uid.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_attr_uname = SemanticElement::minimal("el-oc-cer-attr-uname", SemanticKind::ErAttribute, "nickname");
    el_cer_attr_uname.logical_name = Some("买家昵称".to_string());
    el_cer_attr_uname.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_attr_uname.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_attr_ono = SemanticElement::minimal("el-oc-cer-attr-ono", SemanticKind::ErAttribute, "order_no");
    el_cer_attr_ono.logical_name = Some("订单号".to_string());
    el_cer_attr_ono.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_attr_ono.stereotypes = vec!["pk".to_string()];
    el_cer_attr_ono.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_attr_amt = SemanticElement::minimal("el-oc-cer-attr-amt", SemanticKind::ErAttribute, "payable_amount");
    el_cer_attr_amt.logical_name = Some("实付总额".to_string());
    el_cer_attr_amt.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_attr_amt.stereotypes = vec!["derived".to_string()];
    el_cer_attr_amt.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_attr_time = SemanticElement::minimal("el-oc-cer-attr-time", SemanticKind::ErAttribute, "created_at");
    el_cer_attr_time.logical_name = Some("下单时间".to_string());
    el_cer_attr_time.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_attr_time.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_attr_ino = SemanticElement::minimal("el-oc-cer-attr-ino", SemanticKind::ErAttribute, "line_no");
    el_cer_attr_ino.logical_name = Some("明细序号".to_string());
    el_cer_attr_ino.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_attr_ino.stereotypes = vec!["pk".to_string()];
    el_cer_attr_ino.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_attr_qty = SemanticElement::minimal("el-oc-cer-attr-qty", SemanticKind::ErAttribute, "quantity");
    el_cer_attr_qty.logical_name = Some("购买数量".to_string());
    el_cer_attr_qty.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_attr_qty.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_attr_cno = SemanticElement::minimal("el-oc-cer-attr-cno", SemanticKind::ErAttribute, "coupon_code");
    el_cer_attr_cno.logical_name = Some("优惠券码".to_string());
    el_cer_attr_cno.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_attr_cno.stereotypes = vec!["pk".to_string()];
    el_cer_attr_cno.requirement_ids = vec!["req-oc-04".to_string()];

    let mut el_cer_rel_places = SemanticElement::minimal("el-oc-cer-rel-places", SemanticKind::ErRelationship, "Places");
    el_cer_rel_places.logical_name = Some("下单".to_string());
    el_cer_rel_places.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_rel_places.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_rel_contains = SemanticElement::minimal("el-oc-cer-rel-contains", SemanticKind::ErRelationship, "Contains");
    el_cer_rel_contains.logical_name = Some("包含".to_string());
    el_cer_rel_contains.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_rel_contains.stereotypes = vec!["identifying".to_string()];
    el_cer_rel_contains.requirement_ids = vec!["req-oc-01".to_string()];

    let mut el_cer_rel_uses = SemanticElement::minimal("el-oc-cer-rel-uses", SemanticKind::ErRelationship, "Uses");
    el_cer_rel_uses.logical_name = Some("核销".to_string());
    el_cer_rel_uses.package_id = Some("pkg-oc-04-persistence".to_string());
    el_cer_rel_uses.requirement_ids = vec!["req-oc-04".to_string()];

    for el in [
        el_actor_buyer,
        el_actor_seller,
        el_actor_timer,
        el_uc_boundary,
        el_uc_submit,
        el_uc_pay,
        el_uc_refund,
        el_uc_coupon,
        el_dfd_buyer,
        el_dfd_paygw,
        el_dfd_sys,
        el_dfd_p1,
        el_dfd_p2,
        el_dfd_ds_order,
        el_dfd_ds_inv,
        el_cls_policy_iface,
        el_cls_policy_impl,
        el_cls_order,
        el_cls_item,
        el_cls_coupon,
        el_cls_service,
        el_enum_status,
        el_seq_gateway,
        el_seq_inv,
        el_seq_alt,
        el_tbl_order,
        el_tbl_item,
        el_tbl_coupon_usage,
        el_cer_buyer,
        el_cer_order,
        el_cer_item,
        el_cer_coupon,
        el_cer_attr_uid,
        el_cer_attr_uname,
        el_cer_attr_ono,
        el_cer_attr_amt,
        el_cer_attr_time,
        el_cer_attr_ino,
        el_cer_attr_qty,
        el_cer_attr_cno,
        el_cer_rel_places,
        el_cer_rel_contains,
        el_cer_rel_uses,
    ] {
        doc.elements.insert(el.id.clone(), el);
    }

    // 5. 语义关系
    let mut rel_er_item = make_rel(
        "rel-oc-er-item",
        RelationKind::ErIdentifying,
        "1:N 包含明细",
        "el-oc-tbl-item",
        "el-oc-tbl-order",
    );
    rel_er_item.source_end.cardinality = Some(ErCardinality::OneMany);
    rel_er_item.target_end.cardinality = Some(ErCardinality::One);

    let mut rel_er_coupon = make_rel(
        "rel-oc-er-coupon",
        RelationKind::ErNonIdentifying,
        "抵扣关联",
        "el-oc-tbl-coupon-usage",
        "el-oc-tbl-order",
    );
    rel_er_coupon.source_end.cardinality = Some(ErCardinality::ZeroMany);
    rel_er_coupon.target_end.cardinality = Some(ErCardinality::One);

    let mut rel_cls_comp = make_rel(
        "rel-oc-cls-comp",
        RelationKind::Composition,
        "明细组合",
        "el-oc-cls-order",
        "el-oc-cls-item",
    );
    rel_cls_comp.source_end.multiplicity = Some("1".to_string());
    rel_cls_comp.target_end.multiplicity = Some("1..*".to_string());

    for rel in [
        // DFD L0
        make_rel("rel-oc-dfd0-1", RelationKind::DataFlow, "下单请求", "el-oc-dfd-buyer", "el-oc-dfd-sys"),
        make_rel("rel-oc-dfd0-2", RelationKind::DataFlow, "支付回调", "el-oc-dfd-paygw", "el-oc-dfd-sys"),
        make_rel("rel-oc-dfd0-3", RelationKind::DataFlow, "支付凭证", "el-oc-dfd-sys", "el-oc-dfd-paygw"),
        // DFD L1
        make_rel("rel-oc-dfd1-1", RelationKind::DataFlow, "扣减库存", "el-oc-dfd-p1", "el-oc-dfd-ds-inv"),
        make_rel("rel-oc-dfd1-2", RelationKind::DataFlow, "库存余量", "el-oc-dfd-ds-inv", "el-oc-dfd-p1"),
        make_rel("rel-oc-dfd1-3", RelationKind::DataFlow, "待算订单", "el-oc-dfd-p1", "el-oc-dfd-p2"),
        make_rel("rel-oc-dfd1-4", RelationKind::DataFlow, "写入订单", "el-oc-dfd-p2", "el-oc-dfd-ds-order"),
        make_rel("rel-oc-dfd1-5", RelationKind::DataFlow, "订单状态回查", "el-oc-dfd-ds-order", "el-oc-dfd-p1"),
        // 用例关联
        make_rel("rel-oc-uc-1", RelationKind::Association, "", "el-oc-actor-buyer", "el-oc-uc-submit"),
        make_rel("rel-oc-uc-2", RelationKind::Association, "", "el-oc-actor-buyer", "el-oc-uc-pay"),
        make_rel("rel-oc-uc-3", RelationKind::Association, "", "el-oc-actor-seller", "el-oc-uc-refund"),
        make_rel("rel-oc-uc-4", RelationKind::Association, "", "el-oc-actor-timer", "el-oc-uc-pay"),
        make_rel("rel-oc-uc-5", RelationKind::Extend, "«extend»", "el-oc-uc-coupon", "el-oc-uc-submit"),
        // 类图关系
        rel_cls_comp,
        make_rel("rel-oc-cls-real", RelationKind::Realization, "实现", "el-oc-cls-fixed-policy", "el-oc-cls-policy"),
        make_rel("rel-oc-cls-dep-order", RelationKind::Dependency, "编排", "el-oc-cls-service", "el-oc-cls-order"),
        make_rel("rel-oc-cls-dep-policy", RelationKind::Dependency, "计算", "el-oc-cls-service", "el-oc-cls-policy"),
        make_rel("rel-oc-cls-assoc-coupon", RelationKind::Association, "核销", "el-oc-cls-order", "el-oc-cls-coupon"),
        make_rel("rel-oc-cls-dep-status", RelationKind::Dependency, "状态枚举", "el-oc-cls-order", "el-oc-enum-status"),
        // 时序消息
        make_rel("rel-oc-seq-1", RelationKind::SyncMessage, "placeOrder(buyerId)", "el-oc-seq-gw", "el-oc-cls-service"),
        make_rel("rel-oc-seq-2", RelationKind::SyncMessage, "reserveStock(items)", "el-oc-cls-service", "el-oc-seq-inv"),
        make_rel("rel-oc-seq-3", RelationKind::SyncMessage, "submit()", "el-oc-cls-service", "el-oc-cls-order"),
        make_rel("rel-oc-seq-4", RelationKind::ReturnMessage, "orderNo", "el-oc-cls-service", "el-oc-seq-gw"),
        // ER 关系
        rel_er_item,
        rel_er_coupon,
        // Chen 概念 ER 连线
        make_rel("rel-oc-cer-1", RelationKind::ErLink, "", "el-oc-cer-buyer", "el-oc-cer-attr-uid"),
        make_rel("rel-oc-cer-2", RelationKind::ErLink, "", "el-oc-cer-buyer", "el-oc-cer-attr-uname"),
        make_rel("rel-oc-cer-3", RelationKind::ErLink, "", "el-oc-cer-order", "el-oc-cer-attr-ono"),
        make_rel("rel-oc-cer-4", RelationKind::ErLink, "", "el-oc-cer-order", "el-oc-cer-attr-amt"),
        make_rel("rel-oc-cer-5", RelationKind::ErLink, "", "el-oc-cer-order", "el-oc-cer-attr-time"),
        make_rel("rel-oc-cer-6", RelationKind::ErLink, "", "el-oc-cer-item", "el-oc-cer-attr-ino"),
        make_rel("rel-oc-cer-7", RelationKind::ErLink, "", "el-oc-cer-item", "el-oc-cer-attr-qty"),
        make_rel("rel-oc-cer-8", RelationKind::ErLink, "", "el-oc-cer-coupon", "el-oc-cer-attr-cno"),
        make_rel("rel-oc-cer-9", RelationKind::ErLink, "1", "el-oc-cer-buyer", "el-oc-cer-rel-places"),
        make_rel("rel-oc-cer-10", RelationKind::ErLink, "N", "el-oc-cer-rel-places", "el-oc-cer-order"),
        make_rel("rel-oc-cer-11", RelationKind::ErLink, "1", "el-oc-cer-order", "el-oc-cer-rel-contains"),
        {
            let mut r = make_rel("rel-oc-cer-12", RelationKind::ErLink, "N", "el-oc-cer-rel-contains", "el-oc-cer-item");
            r.stereotype = Some("total".to_string());
            r
        },
        make_rel("rel-oc-cer-13", RelationKind::ErLink, "M", "el-oc-cer-order", "el-oc-cer-rel-uses"),
        make_rel("rel-oc-cer-14", RelationKind::ErLink, "N", "el-oc-cer-rel-uses", "el-oc-cer-coupon"),
    ] {
        doc.relations.insert(rel.id.clone(), rel);
    }

    // 6. 完整 9 条需求（含 OoadExtraction，且 FR-02 指向 el-oc-cls-order 缺成员）
    for req in [
        RequirementSpec {
            id: "req-oc-01".to_string(),
            code: "FR-01".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "提交订单并持久化明细".to_string(),
            description: "买家提交订单后校验商品并写入订单主表与明细表。".to_string(),
            probe_dimension: Some("主流程与数据持久化".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-oc-01".to_string()],
            acceptance_criteria: vec![
                make_ac(
                    "ac-oc-01",
                    "AC-01",
                    "OrderService.placeOrder 成功创建 Order 并保存至 t_order",
                    &["el-oc-cls-order", "el-oc-tbl-order"],
                    &["rel-oc-cls-comp"],
                ),
            ],
            ooad: OoadExtraction {
                objects: vec![
                    OoadObjectRef {
                        term: "订单".to_string(),
                        target: "Order".to_string(),
                        kind: SemanticKind::Class,
                        element_id: Some("el-oc-cls-order".to_string()),
                    },
                    OoadObjectRef {
                        term: "订单项".to_string(),
                        target: "OrderItem".to_string(),
                        kind: SemanticKind::Class,
                        element_id: Some("el-oc-cls-item".to_string()),
                    },
                ],
                behaviors: vec![OoadMemberRef {
                    term: "提交订单".to_string(),
                    member_dsl: "+submit(): void".to_string(),
                    target_element_id: Some("el-oc-cls-order".to_string()),
                    member_name: "submit".to_string(),
                    kind: OoadMemberKind::Method,
                }],
                attributes: vec![OoadMemberRef {
                    term: "应付金额".to_string(),
                    member_dsl: "-totalAmount: Decimal = 0.00".to_string(),
                    target_element_id: Some("el-oc-cls-order".to_string()),
                    member_name: "totalAmount".to_string(),
                    kind: OoadMemberKind::Attribute,
                }],
                metrics: vec![],
            },
            stakeholder: Some("买家 / 交易产品经理".to_string()),
        },
        RequirementSpec {
            id: "req-oc-02".to_string(),
            code: "BR-01".to_string(),
            category: RequirementCategory::BusinessRule,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "库存不足禁止生成订单".to_string(),
            description: "下单时必须原子扣减可用库存，不足时中断下单并返回明确提示。".to_string(),
            probe_dimension: Some("异常与并发边界".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-oc-01".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-oc-02",
                "AC-02",
                "InventoryService 库存校验分支通过时序 alt 片段阻断超卖",
                &["el-oc-seq-alt", "el-oc-seq-inv"],
                &["rel-oc-seq-2"],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("仓储团队".to_string()),
        },
        RequirementSpec {
            id: "req-oc-03".to_string(),
            code: "NFR-01".to_string(),
            category: RequirementCategory::NonFunctional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "下单核心接口 P99 <= 500ms".to_string(),
            description: "在常规并发流量下下单接口 99% 请求应在 500ms 内完成落库响应。".to_string(),
            probe_dimension: Some("性能与SLA指标".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-oc-01".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-oc-03",
                "AC-03",
                "OrderGateway ➔ OrderService ➔ t_order 关键路径控制在 500ms 内",
                &["el-oc-cls-service", "el-oc-tbl-order"],
                &[],
            )],
            ooad: OoadExtraction {
                metrics: vec![OoadMetric {
                    label: "下单响应上限".to_string(),
                    value: "500ms".to_string(),
                }],
                ..OoadExtraction::default()
            },
            stakeholder: Some("架构师".to_string()),
        },
        RequirementSpec {
            id: "req-oc-04".to_string(),
            code: "FR-02".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "优惠券按比例分摊抵扣订单金额".to_string(),
            description: "支付前核销优惠券，按各商品金额占比计算分摊抵扣额并落库流水。".to_string(),
            probe_dimension: Some("金额分摊精度".to_string()),
            gap_note: Some("Order 类尚缺 discountAmount 与 apportionDiscount 成员，可一键补建".to_string()),
            source_clause_ids: vec!["cl-oc-02".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-oc-04",
                "AC-04",
                "Order 与 t_coupon_usage 正确记录分摊抵扣金额",
                &["el-oc-cls-order", "el-oc-tbl-coupon-usage"],
                &["rel-oc-er-coupon"],
            )],
            ooad: OoadExtraction {
                objects: vec![
                    OoadObjectRef {
                        term: "订单".to_string(),
                        target: "Order".to_string(),
                        kind: SemanticKind::Class,
                        element_id: Some("el-oc-cls-order".to_string()),
                    },
                    OoadObjectRef {
                        term: "优惠券".to_string(),
                        target: "Coupon".to_string(),
                        kind: SemanticKind::Class,
                        element_id: Some("el-oc-cls-coupon".to_string()),
                    },
                ],
                behaviors: vec![OoadMemberRef {
                    term: "分摊抵扣".to_string(),
                    member_dsl: "+apportionDiscount(couponAmount: Decimal): Decimal".to_string(),
                    target_element_id: Some("el-oc-cls-order".to_string()),
                    member_name: "apportionDiscount".to_string(),
                    kind: OoadMemberKind::Method,
                }],
                attributes: vec![OoadMemberRef {
                    term: "优惠抵扣额".to_string(),
                    member_dsl: "-discountAmount: Decimal = 0.00".to_string(),
                    target_element_id: Some("el-oc-cls-order".to_string()),
                    member_name: "discountAmount".to_string(),
                    kind: OoadMemberKind::Attribute,
                }],
                metrics: vec![],
            },
            stakeholder: Some("营销产品经理".to_string()),
        },
        RequirementSpec {
            id: "req-oc-05".to_string(),
            code: "BR-02".to_string(),
            category: RequirementCategory::BusinessRule,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Assumption,
            title: "多张优惠券叠加与分摊取整优先级假设".to_string(),
            description: "当单笔订单使用优惠券出现除不尽尾差时，尾差默认计入最后一件商品。".to_string(),
            probe_dimension: Some("多券叠加与边界假设".to_string()),
            gap_note: Some("暂假设单笔订单仅限 1 张平台券且尾差归最后一项，需业务方最终拍板".to_string()),
            source_clause_ids: vec!["cl-oc-02".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-oc-05",
                "AC-05",
                "CouponDiscountPolicy 实现 DiscountPolicy 的尾差归集逻辑",
                &["el-oc-cls-policy", "el-oc-cls-fixed-policy"],
                &["rel-oc-cls-real"],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("营销运营".to_string()),
        },
        RequirementSpec {
            id: "req-oc-06".to_string(),
            code: "BR-03".to_string(),
            category: RequirementCategory::BusinessRule,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "超时 30 分钟未支付自动关单并释放库存".to_string(),
            description: "待支付订单超过 30 分钟后由定时调度器触发 cancel 并回补库存台账。".to_string(),
            probe_dimension: Some("生命周期状态机".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-oc-02".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-oc-06",
                "AC-06",
                "OrderStatus 由 Pending 流转至 Cancelled 并通过 OrderService.closeExpiredOrders 执行",
                &["el-oc-cls-service", "el-oc-enum-status"],
                &[],
            )],
            ooad: OoadExtraction {
                metrics: vec![OoadMetric {
                    label: "未支付关单超时".to_string(),
                    value: "30min".to_string(),
                }],
                ..OoadExtraction::default()
            },
            stakeholder: Some("交易平台".to_string()),
        },
        RequirementSpec {
            id: "req-oc-07".to_string(),
            code: "FR-03".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "商家审核售后退款并原路退回实付金额".to_string(),
            description: "商家审核通过后发起原路退款，当前仅完成用例入口尚缺领域模型与表设计（浅层覆盖示例）。".to_string(),
            probe_dimension: Some("逆向资金流水".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-oc-03".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-oc-07",
                "AC-07",
                "售后退款审核完成后需记录退款流水并原路退回",
                &[],
                &[],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("客服与商家".to_string()),
        },
        RequirementSpec {
            id: "req-oc-08".to_string(),
            code: "FR-04".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P2,
            status: RequirementStatus::Confirmed,
            title: "每日凌晨自动对账并导出结算汇总报表".to_string(),
            description: "尚未开始建模的需求条目（Uncovered 演示）。".to_string(),
            probe_dimension: Some("定时报表导出".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-oc-04".to_string()],
            acceptance_criteria: vec![],
            ooad: OoadExtraction::default(),
            stakeholder: Some("财务部".to_string()),
        },
        RequirementSpec {
            id: "req-oc-09".to_string(),
            code: "NFR-02".to_string(),
            category: RequirementCategory::NonFunctional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "关单释放与用券核销幂等性保障".to_string(),
            description: "重复调度关单或重复支付回调不得重复释放库存或重复扣券。".to_string(),
            probe_dimension: Some("幂等与并发控制".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-oc-02".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-oc-08",
                "AC-08",
                "t_coupon_usage 与 OrderService.closeExpiredOrders 具备状态机幂等校验",
                &["el-oc-cls-service", "el-oc-tbl-coupon-usage"],
                &[],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("架构师".to_string()),
        },
    ] {
        doc.requirements.insert(req.id.clone(), req);
    }

    // 7. 完整 6 张架构图
    // 7.1 L0 上下文 DFD
    let mut diag_dfd_l0 = DiagramDocument::empty(
        "diag-oc-dfd-l0",
        DiagramKind::DataFlow,
        "L0 电商订单上下文 DFD",
        DiagramLevel::L0,
    );
    diag_dfd_l0.owner_package_id = Some("pkg-oc-01".to_string());
    diag_dfd_l0.nodes = vec![
        NodePresentation::for_element("nd-oc-dfd0-buyer", "el-oc-dfd-buyer", "external-entity", 60.0, 140.0),
        NodePresentation::for_element("nd-oc-dfd0-sys", "el-oc-dfd-sys", "process", 320.0, 140.0),
        NodePresentation::for_element("nd-oc-dfd0-pay", "el-oc-dfd-paygw", "external-entity", 600.0, 140.0),
    ];
    diag_dfd_l0.edges = vec![
        make_edge("ed-oc-dfd0-1", Some("rel-oc-dfd0-1"), RelationKind::DataFlow, "nd-oc-dfd0-buyer", "nd-oc-dfd0-sys", "下单请求"),
        make_edge("ed-oc-dfd0-2", Some("rel-oc-dfd0-2"), RelationKind::DataFlow, "nd-oc-dfd0-pay", "nd-oc-dfd0-sys", "支付回调"),
        make_edge("ed-oc-dfd0-3", Some("rel-oc-dfd0-3"), RelationKind::DataFlow, "nd-oc-dfd0-sys", "nd-oc-dfd0-pay", "支付凭证"),
    ];

    // 7.2 L1 订单处理 DFD
    let mut diag_dfd_l1 = DiagramDocument::empty(
        "diag-oc-dfd-l1",
        DiagramKind::DataFlow,
        "L1 订单核心处理 DFD",
        DiagramLevel::L1,
    );
    diag_dfd_l1.owner_package_id = Some("pkg-oc-01".to_string());
    diag_dfd_l1.owner_element_id = Some("el-oc-dfd-sys".to_string());
    diag_dfd_l1.parent_diagram_id = Some("diag-oc-dfd-l0".to_string());
    diag_dfd_l1.nodes = vec![
        NodePresentation::for_element("nd-oc-dfd1-p1", "el-oc-dfd-p1", "process", 100.0, 120.0),
        NodePresentation::for_element("nd-oc-dfd1-inv", "el-oc-dfd-ds-inv", "data-store", 100.0, 320.0),
        NodePresentation::for_element("nd-oc-dfd1-p2", "el-oc-dfd-p2", "process", 400.0, 120.0),
        NodePresentation::for_element("nd-oc-dfd1-ord", "el-oc-dfd-ds-order", "data-store", 400.0, 320.0),
    ];
    diag_dfd_l1.edges = vec![
        make_edge("ed-oc-dfd1-1", Some("rel-oc-dfd1-1"), RelationKind::DataFlow, "nd-oc-dfd1-p1", "nd-oc-dfd1-inv", "扣减库存"),
        make_edge("ed-oc-dfd1-2", Some("rel-oc-dfd1-2"), RelationKind::DataFlow, "nd-oc-dfd1-inv", "nd-oc-dfd1-p1", "库存余量"),
        make_edge("ed-oc-dfd1-3", Some("rel-oc-dfd1-3"), RelationKind::DataFlow, "nd-oc-dfd1-p1", "nd-oc-dfd1-p2", "待算订单"),
        make_edge("ed-oc-dfd1-4", Some("rel-oc-dfd1-4"), RelationKind::DataFlow, "nd-oc-dfd1-p2", "nd-oc-dfd1-ord", "写入订单"),
        make_edge("ed-oc-dfd1-5", Some("rel-oc-dfd1-5"), RelationKind::DataFlow, "nd-oc-dfd1-ord", "nd-oc-dfd1-p1", "状态回查"),
    ];

    // 7.3 L0 用例总览图（含孤儿用例 使用优惠券）
    let mut diag_uc_l0 = DiagramDocument::empty(
        "diag-oc-uc-l0",
        DiagramKind::UseCase,
        "L0 电商订单用例总览",
        DiagramLevel::L0,
    );
    diag_uc_l0.owner_package_id = Some("pkg-oc-02".to_string());
    let mut nd_uc_submit =
        NodePresentation::for_element("nd-oc-uc-submit", "el-oc-uc-submit", "use-case", 320.0, 80.0);
    nd_uc_submit.parent_node_id = Some("nd-oc-uc-bnd".to_string());
    let mut nd_uc_pay =
        NodePresentation::for_element("nd-oc-uc-pay", "el-oc-uc-pay", "use-case", 320.0, 190.0);
    nd_uc_pay.parent_node_id = Some("nd-oc-uc-bnd".to_string());
    let mut nd_uc_refund =
        NodePresentation::for_element("nd-oc-uc-refund", "el-oc-uc-refund", "use-case", 320.0, 300.0);
    nd_uc_refund.parent_node_id = Some("nd-oc-uc-bnd".to_string());
    let mut nd_uc_coupon =
        NodePresentation::for_element("nd-oc-uc-coupon", "el-oc-uc-coupon", "use-case", 540.0, 80.0);
    nd_uc_coupon.parent_node_id = Some("nd-oc-uc-bnd".to_string());
    diag_uc_l0.nodes = vec![
        NodePresentation::for_element("nd-oc-uc-bnd", "el-oc-uc-boundary", "system-boundary", 260.0, 40.0),
        NodePresentation::for_element("nd-oc-uc-buyer", "el-oc-actor-buyer", "actor", 60.0, 100.0),
        NodePresentation::for_element("nd-oc-uc-seller", "el-oc-actor-seller", "actor", 60.0, 300.0),
        NodePresentation::for_element("nd-oc-uc-timer", "el-oc-actor-timer", "actor", 60.0, 200.0),
        nd_uc_submit,
        nd_uc_pay,
        nd_uc_refund,
        nd_uc_coupon,
    ];
    diag_uc_l0.edges = vec![
        make_edge("ed-oc-uc-1", Some("rel-oc-uc-1"), RelationKind::Association, "nd-oc-uc-buyer", "nd-oc-uc-submit", ""),
        make_edge("ed-oc-uc-2", Some("rel-oc-uc-2"), RelationKind::Association, "nd-oc-uc-buyer", "nd-oc-uc-pay", ""),
        make_edge("ed-oc-uc-3", Some("rel-oc-uc-3"), RelationKind::Association, "nd-oc-uc-seller", "nd-oc-uc-refund", ""),
        make_edge("ed-oc-uc-4", Some("rel-oc-uc-4"), RelationKind::Association, "nd-oc-uc-timer", "nd-oc-uc-pay", ""),
        make_edge("ed-oc-uc-5", Some("rel-oc-uc-5"), RelationKind::Extend, "nd-oc-uc-coupon", "nd-oc-uc-submit", "«extend»"),
    ];

    // 7.4 L1 提交订单交互时序图
    let mut diag_seq_l1 = DiagramDocument::empty(
        "diag-oc-seq-l1",
        DiagramKind::Sequence,
        "L1 提交订单交互时序",
        DiagramLevel::L1,
    );
    diag_seq_l1.owner_package_id = Some("pkg-oc-03-domain".to_string());
    diag_seq_l1.owner_element_id = Some("el-oc-uc-submit".to_string());
    diag_seq_l1.parent_diagram_id = Some("diag-oc-uc-l0".to_string());
    let mut nd_seq_alt =
        NodePresentation::for_element("nd-oc-seq-alt", "el-oc-seq-alt", "combined-fragment", 56.0, 152.0);
    nd_seq_alt.w = 790.0;
    nd_seq_alt.h = 170.0;
    nd_seq_alt.custom_title = Some("alt".to_string());
    nd_seq_alt.custom_guard = Some("[库存充足]".to_string());
    nd_seq_alt.custom_else = Some("[库存不足抛出异常]".to_string());
    diag_seq_l1.nodes = vec![
        NodePresentation::for_element("nd-oc-seq-gw", "el-oc-seq-gw", "lifeline", 80.0, 48.0),
        NodePresentation::for_element("nd-oc-seq-svc", "el-oc-cls-service", "lifeline", 280.0, 48.0),
        NodePresentation::for_element("nd-oc-seq-inv", "el-oc-seq-inv", "lifeline", 480.0, 48.0),
        NodePresentation::for_element("nd-oc-seq-ord", "el-oc-cls-order", "lifeline", 680.0, 48.0),
        nd_seq_alt,
    ];
    let mut ed_seq_1 = make_edge("ed-oc-seq-1", Some("rel-oc-seq-1"), RelationKind::SyncMessage, "nd-oc-seq-gw", "nd-oc-seq-svc", "placeOrder(buyerId)");
    ed_seq_1.y_offset = Some(120.0);
    let mut ed_seq_2 = make_edge("ed-oc-seq-2", Some("rel-oc-seq-2"), RelationKind::SyncMessage, "nd-oc-seq-svc", "nd-oc-seq-inv", "reserveStock(items)");
    ed_seq_2.y_offset = Some(180.0);
    let mut ed_seq_3 = make_edge("ed-oc-seq-3", Some("rel-oc-seq-3"), RelationKind::SyncMessage, "nd-oc-seq-svc", "nd-oc-seq-ord", "submit()");
    ed_seq_3.y_offset = Some(240.0);
    let mut ed_seq_4 = make_edge("ed-oc-seq-4", Some("rel-oc-seq-4"), RelationKind::ReturnMessage, "nd-oc-seq-svc", "nd-oc-seq-gw", "orderNo");
    ed_seq_4.y_offset = Some(300.0);
    diag_seq_l1.edges = vec![ed_seq_1, ed_seq_2, ed_seq_3, ed_seq_4];

    // 7.5 L1 核心领域类图
    let mut diag_cls_l1 = DiagramDocument::empty(
        "diag-oc-cls-l1",
        DiagramKind::Class,
        "L1 订单核心领域类图",
        DiagramLevel::L1,
    );
    diag_cls_l1.owner_package_id = Some("pkg-oc-03-domain".to_string());
    diag_cls_l1.nodes = vec![
        NodePresentation::for_element("nd-oc-cls-svc", "el-oc-cls-service", "service", 80.0, 80.0),
        NodePresentation::for_element("nd-oc-cls-ord", "el-oc-cls-order", "class", 340.0, 80.0),
        NodePresentation::for_element("nd-oc-cls-itm", "el-oc-cls-item", "class", 340.0, 320.0),
        NodePresentation::for_element("nd-oc-cls-cpn", "el-oc-cls-coupon", "class", 620.0, 80.0),
        NodePresentation::for_element("nd-oc-cls-pol", "el-oc-cls-policy", "interface", 80.0, 300.0),
        NodePresentation::for_element("nd-oc-cls-fpol", "el-oc-cls-fixed-policy", "class", 80.0, 460.0),
        NodePresentation::for_element("nd-oc-cls-sts", "el-oc-enum-status", "enum", 620.0, 300.0),
    ];
    diag_cls_l1.edges = vec![
        make_edge("ed-oc-cls-1", Some("rel-oc-cls-dep-order"), RelationKind::Dependency, "nd-oc-cls-svc", "nd-oc-cls-ord", "编排"),
        make_edge("ed-oc-cls-2", Some("rel-oc-cls-dep-policy"), RelationKind::Dependency, "nd-oc-cls-svc", "nd-oc-cls-pol", "计算"),
        make_edge("ed-oc-cls-3", Some("rel-oc-cls-real"), RelationKind::Realization, "nd-oc-cls-fpol", "nd-oc-cls-pol", "实现"),
        make_edge("ed-oc-cls-4", Some("rel-oc-cls-comp"), RelationKind::Composition, "nd-oc-cls-ord", "nd-oc-cls-itm", "1..*"),
        make_edge("ed-oc-cls-5", Some("rel-oc-cls-assoc-coupon"), RelationKind::Association, "nd-oc-cls-ord", "nd-oc-cls-cpn", "核销"),
        make_edge("ed-oc-cls-6", Some("rel-oc-cls-dep-status"), RelationKind::Dependency, "nd-oc-cls-ord", "nd-oc-cls-sts", "状态"),
    ];

    // 7.6 L1 Chen 氏概念 ER 实体关系模型（用户打开即可直观看到“实体—属性—联系”，同时语义库保留 t_order 等逻辑/物理表）
    let mut diag_er_l1 = DiagramDocument::empty(
        "diag-oc-er-l1",
        DiagramKind::EntityRelationship,
        "L1 订单实体关系模型 (概念 ER)",
        DiagramLevel::L1,
    );
    diag_er_l1.owner_package_id = Some("pkg-oc-04-persistence".to_string());
    diag_er_l1.er_display_mode = ErDisplayMode::Conceptual;
    diag_er_l1.nodes = vec![
        NodePresentation::for_element("nd-oc-cer-buyer", "el-oc-cer-buyer", "er_entity", 80.0, 80.0),
        NodePresentation::for_element("nd-oc-cer-a-uid", "el-oc-cer-attr-uid", "er_attribute", 60.0, 180.0),
        NodePresentation::for_element("nd-oc-cer-a-unm", "el-oc-cer-attr-uname", "er_attribute", 200.0, 180.0),
        NodePresentation::for_element("nd-oc-cer-r-plc", "el-oc-cer-rel-places", "er_relationship", 340.0, 180.0),
        NodePresentation::for_element("nd-oc-cer-order", "el-oc-cer-order", "er_entity", 280.0, 300.0),
        NodePresentation::for_element("nd-oc-cer-a-ono", "el-oc-cer-attr-ono", "er_attribute", 80.0, 410.0),
        NodePresentation::for_element("nd-oc-cer-a-amt", "el-oc-cer-attr-amt", "er_attribute", 220.0, 410.0),
        NodePresentation::for_element("nd-oc-cer-a-tim", "el-oc-cer-attr-time", "er_attribute", 360.0, 410.0),
        NodePresentation::for_element("nd-oc-cer-r-cnt", "el-oc-cer-rel-contains", "er_relationship", 520.0, 410.0),
        NodePresentation::for_element("nd-oc-cer-r-use", "el-oc-cer-rel-uses", "er_relationship", 700.0, 410.0),
        NodePresentation::for_element("nd-oc-cer-item", "el-oc-cer-item", "er_entity", 520.0, 540.0),
        NodePresentation::for_element("nd-oc-cer-coupon", "el-oc-cer-coupon", "er_entity", 720.0, 540.0),
        NodePresentation::for_element("nd-oc-cer-a-ino", "el-oc-cer-attr-ino", "er_attribute", 440.0, 650.0),
        NodePresentation::for_element("nd-oc-cer-a-qty", "el-oc-cer-attr-qty", "er_attribute", 580.0, 650.0),
        NodePresentation::for_element("nd-oc-cer-a-cno", "el-oc-cer-attr-cno", "er_attribute", 720.0, 650.0),
    ];
    diag_er_l1.edges = vec![
        make_edge("ed-oc-cer-1", Some("rel-oc-cer-1"), RelationKind::ErLink, "nd-oc-cer-buyer", "nd-oc-cer-a-uid", ""),
        make_edge("ed-oc-cer-2", Some("rel-oc-cer-2"), RelationKind::ErLink, "nd-oc-cer-buyer", "nd-oc-cer-a-unm", ""),
        make_edge("ed-oc-cer-3", Some("rel-oc-cer-3"), RelationKind::ErLink, "nd-oc-cer-order", "nd-oc-cer-a-ono", ""),
        make_edge("ed-oc-cer-4", Some("rel-oc-cer-4"), RelationKind::ErLink, "nd-oc-cer-order", "nd-oc-cer-a-amt", ""),
        make_edge("ed-oc-cer-5", Some("rel-oc-cer-5"), RelationKind::ErLink, "nd-oc-cer-order", "nd-oc-cer-a-tim", ""),
        make_edge("ed-oc-cer-6", Some("rel-oc-cer-6"), RelationKind::ErLink, "nd-oc-cer-item", "nd-oc-cer-a-ino", ""),
        make_edge("ed-oc-cer-7", Some("rel-oc-cer-7"), RelationKind::ErLink, "nd-oc-cer-item", "nd-oc-cer-a-qty", ""),
        make_edge("ed-oc-cer-8", Some("rel-oc-cer-8"), RelationKind::ErLink, "nd-oc-cer-coupon", "nd-oc-cer-a-cno", ""),
        make_edge("ed-oc-cer-9", Some("rel-oc-cer-9"), RelationKind::ErLink, "nd-oc-cer-buyer", "nd-oc-cer-r-plc", "1"),
        make_edge("ed-oc-cer-10", Some("rel-oc-cer-10"), RelationKind::ErLink, "nd-oc-cer-r-plc", "nd-oc-cer-order", "N"),
        make_edge("ed-oc-cer-11", Some("rel-oc-cer-11"), RelationKind::ErLink, "nd-oc-cer-order", "nd-oc-cer-r-cnt", "1"),
        make_edge("ed-oc-cer-12", Some("rel-oc-cer-12"), RelationKind::ErLink, "nd-oc-cer-r-cnt", "nd-oc-cer-item", "N"),
        make_edge("ed-oc-cer-13", Some("rel-oc-cer-13"), RelationKind::ErLink, "nd-oc-cer-order", "nd-oc-cer-r-use", "M"),
        make_edge("ed-oc-cer-14", Some("rel-oc-cer-14"), RelationKind::ErLink, "nd-oc-cer-r-use", "nd-oc-cer-coupon", "N"),
    ];
    for e in &mut diag_er_l1.edges {
        e.style = EdgeRouteStyle::Straight;
    }

    let diag_ids = vec![
        diag_dfd_l0.id.clone(),
        diag_dfd_l1.id.clone(),
        diag_uc_l0.id.clone(),
        diag_seq_l1.id.clone(),
        diag_cls_l1.id.clone(),
        diag_er_l1.id.clone(),
    ];
    for diag in [
        diag_dfd_l0,
        diag_dfd_l1,
        diag_uc_l0,
        diag_seq_l1,
        diag_cls_l1,
        diag_er_l1,
    ] {
        doc.diagrams.insert(diag.id.clone(), diag);
    }

    for did in &diag_ids {
        let _ = auto_layout_diagram(&mut doc, did, false);
    }

    doc.open_diagram_ids = vec![
        "diag-oc-uc-l0".to_string(),
        "diag-oc-cls-l1".to_string(),
        "diag-oc-seq-l1".to_string(),
        "diag-oc-er-l1".to_string(),
    ];
    doc.active_diagram_id = Some("diag-oc-cls-l1".to_string());
    doc
}

// ============================================================================
// 2. 智慧教务系统（smart-academic）
// ============================================================================

fn build_smart_academic_demo() -> ProjectDocument {
    let mut doc = ProjectDocument::new(
        "smart-academic",
        "智慧教务系统",
        "高校在线选课、学分校验与教室排课示例工程（独立项目会话演示）",
    );
    doc.next_seq = 200;

    doc.packages = vec![
        PackageNode {
            id: "pkg-sa-01".to_string(),
            name: "01_选课用例".to_string(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        },
        PackageNode {
            id: "pkg-sa-02".to_string(),
            name: "02_教务领域".to_string(),
            logical_name: None,
            parent_id: None,
            language: None,
            module_root: None,
            layer: None,
        },
    ];

    let src_doc = SourceDocument {
        id: "src-sa-01".to_string(),
        title: "智慧教务选课核心需求.md".to_string(),
        format: SourceFormat::SrsMarkdown,
        raw_path: None,
        imported_at: "2026-11-27T09:10:00Z".to_string(),
        clauses: vec![
            make_clause(
                "cl-sa-01",
                "SRC-01",
                ClauseKind::Paragraph,
                "1.1 学生选课",
                "学生可在选课开放窗口期浏览课程目录并提交选课申请，系统校验先修课与教室剩余容量。",
            ),
            make_clause(
                "cl-sa-02",
                "SRC-02",
                ClauseKind::Paragraph,
                "1.2 选课冲突规则",
                "同一学生同一上课时间段不得选修多门课程，且每学期学分上限不超过 30 学分。",
            ),
            make_clause(
                "cl-sa-03",
                "SRC-03",
                ClauseKind::ListItem,
                "1.3 退课处理",
                "开课前一周内学生可自主退课，系统同步释放名额并更新选课记录状态。",
            ),
            make_clause(
                "cl-sa-04",
                "SRC-04",
                ClauseKind::ListItem,
                "1.4 排课通知",
                "教务管理员确认排课发布后，系统向授课教师与选课学生推送课表变更通知。",
            ),
        ],
    };
    doc.source_documents.insert(src_doc.id.clone(), src_doc);

    for term in [
        make_glossary("gls-sa-01", "学生", "Student", "注册选课的在籍学生主体", &["Learner"]),
        make_glossary("gls-sa-02", "课程", "Course", "教务学期开设的教学课程实体", &["Lesson"]),
        make_glossary(
            "gls-sa-03",
            "选课记录",
            "Enrollment",
            "学生与课程开课班之间的选修契约",
            &["SelectLog"],
        ),
    ] {
        doc.glossary.insert(term.id.clone(), term);
    }

    let mut el_actor_stu =
        SemanticElement::minimal("el-sa-actor-stu", SemanticKind::Actor, "学生");
    el_actor_stu.package_id = Some("pkg-sa-01".to_string());
    el_actor_stu.requirement_ids = vec!["req-sa-01".to_string(), "req-sa-03".to_string()];

    let mut el_uc_enroll =
        SemanticElement::minimal("el-sa-uc-enroll", SemanticKind::UseCase, "提交选课申请");
    el_uc_enroll.package_id = Some("pkg-sa-01".to_string());
    el_uc_enroll.requirement_ids = vec!["req-sa-01".to_string(), "req-sa-02".to_string()];

    let mut el_uc_drop =
        SemanticElement::minimal("el-sa-uc-drop", SemanticKind::UseCase, "退选课程");
    el_uc_drop.package_id = Some("pkg-sa-01".to_string());
    el_uc_drop.requirement_ids = vec!["req-sa-03".to_string()];

    let mut el_cls_stu = SemanticElement::minimal("el-sa-cls-stu", SemanticKind::Class, "Student");
    el_cls_stu.logical_name = Some("学生".to_string());
    el_cls_stu.package_id = Some("pkg-sa-02".to_string());
    el_cls_stu.requirement_ids = vec!["req-sa-01".to_string(), "req-sa-02".to_string()];
    el_cls_stu.attributes = vec![AttributeDef {
        visibility: Visibility::Private,
        name: "studentNo".to_string(),
        logical_name: None,
        data_type: "String".to_string(),
        multiplicity: None,
        default_value: None,
    }];

    let mut el_cls_course =
        SemanticElement::minimal("el-sa-cls-course", SemanticKind::Class, "Course");
    el_cls_course.logical_name = Some("课程".to_string());
    el_cls_course.package_id = Some("pkg-sa-02".to_string());
    el_cls_course.requirement_ids = vec!["req-sa-01".to_string(), "req-sa-04".to_string()];
    el_cls_course.attributes = vec![
        AttributeDef {
            visibility: Visibility::Private,
            name: "courseCode".to_string(),
            logical_name: None,
            data_type: "String".to_string(),
            multiplicity: None,
            default_value: None,
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "capacity".to_string(),
            logical_name: None,
            data_type: "Int".to_string(),
            multiplicity: None,
            default_value: None,
        },
    ];
    el_cls_course.operations = vec![OperationDef {
        visibility: Visibility::Public,
        name: "reserveSeat".to_string(),
        logical_name: None,
        params: vec![],
        return_type: "bool".to_string(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    }];

    let mut el_cls_enroll =
        SemanticElement::minimal("el-sa-cls-enroll", SemanticKind::Class, "Enrollment");
    el_cls_enroll.logical_name = Some("选课记录".to_string());
    el_cls_enroll.package_id = Some("pkg-sa-02".to_string());
    el_cls_enroll.requirement_ids = vec![
        "req-sa-01".to_string(),
        "req-sa-02".to_string(),
        "req-sa-03".to_string(),
    ];
    el_cls_enroll.operations = vec![OperationDef {
        visibility: Visibility::Public,
        name: "withdraw".to_string(),
        logical_name: None,
        params: vec![],
        return_type: "void".to_string(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    }];

    let mut el_svc_enroll =
        SemanticElement::minimal("el-sa-svc-enroll", SemanticKind::Service, "EnrollmentService");
    el_svc_enroll.logical_name = Some("选课调度服务".to_string());
    el_svc_enroll.package_id = Some("pkg-sa-02".to_string());
    el_svc_enroll.requirement_ids = vec![
        "req-sa-01".to_string(),
        "req-sa-02".to_string(),
        "req-sa-03".to_string(),
        "req-sa-04".to_string(),
    ];
    el_svc_enroll.operations = vec![OperationDef {
        visibility: Visibility::Public,
        name: "enroll".to_string(),
        logical_name: None,
        params: vec![
            ParameterDef {
                name: "studentId".to_string(),
                data_type: "String".to_string(),
            },
            ParameterDef {
                name: "courseId".to_string(),
                data_type: "String".to_string(),
            },
        ],
        return_type: "Enrollment".to_string(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    }];

    for el in [
        el_actor_stu,
        el_uc_enroll,
        el_uc_drop,
        el_cls_stu,
        el_cls_course,
        el_cls_enroll,
        el_svc_enroll,
    ] {
        doc.elements.insert(el.id.clone(), el);
    }

    for rel in [
        make_rel("rel-sa-uc-1", RelationKind::Association, "", "el-sa-actor-stu", "el-sa-uc-enroll"),
        make_rel("rel-sa-uc-2", RelationKind::Association, "", "el-sa-actor-stu", "el-sa-uc-drop"),
        make_rel("rel-sa-cls-1", RelationKind::Association, "选修", "el-sa-cls-stu", "el-sa-cls-enroll"),
        make_rel("rel-sa-cls-2", RelationKind::Association, "对应课程", "el-sa-cls-enroll", "el-sa-cls-course"),
        make_rel("rel-sa-cls-3", RelationKind::Dependency, "编排", "el-sa-svc-enroll", "el-sa-cls-enroll"),
        make_rel("rel-sa-seq-1", RelationKind::SyncMessage, "enroll(studentId, courseId)", "el-sa-cls-stu", "el-sa-svc-enroll"),
        make_rel("rel-sa-seq-2", RelationKind::SyncMessage, "reserveSeat()", "el-sa-svc-enroll", "el-sa-cls-course"),
    ] {
        doc.relations.insert(rel.id.clone(), rel);
    }

    for req in [
        RequirementSpec {
            id: "req-sa-01".to_string(),
            code: "FR-01".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "学生在线提交选课申请并校验余量".to_string(),
            description: "校验课程余量并创建选课记录。".to_string(),
            probe_dimension: Some("容量并发".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-sa-01".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-sa-01",
                "AC-01",
                "EnrollmentService.enroll 扣减余量并生成 Enrollment",
                &["el-sa-svc-enroll", "el-sa-cls-enroll"],
                &["rel-sa-seq-2"],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("学生 / 教务处".to_string()),
        },
        RequirementSpec {
            id: "req-sa-02".to_string(),
            code: "BR-01".to_string(),
            category: RequirementCategory::BusinessRule,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "时间冲突检测与 30 学分上限校验".to_string(),
            description: "同一时段禁止冲突选课，每学期上限 30 学分。".to_string(),
            probe_dimension: Some("排课约束".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-sa-02".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-sa-02",
                "AC-02",
                "选课前校验冲突时段与累计学分",
                &["el-sa-svc-enroll"],
                &[],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("教务处".to_string()),
        },
        RequirementSpec {
            id: "req-sa-03".to_string(),
            code: "FR-02".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "支持学生退选课程并释放名额".to_string(),
            description: "退课后释放 Course 容量名额。".to_string(),
            probe_dimension: Some("逆向释放".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-sa-03".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-sa-03",
                "AC-03",
                "Enrollment.withdraw 更新状态并释放席位",
                &["el-sa-cls-enroll"],
                &[],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("学生".to_string()),
        },
        RequirementSpec {
            id: "req-sa-04".to_string(),
            code: "FR-03".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P2,
            status: RequirementStatus::Confirmed,
            title: "排课发布后推送课表变更通知".to_string(),
            description: "排课变更同步触达教师与学生。".to_string(),
            probe_dimension: Some("消息通知".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-sa-04".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-sa-04",
                "AC-04",
                "Course 与 EnrollmentService 协同推送变更通知",
                &["el-sa-cls-course", "el-sa-svc-enroll"],
                &[],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("教务管理员".to_string()),
        },
    ] {
        doc.requirements.insert(req.id.clone(), req);
    }

    let mut diag_uc = DiagramDocument::empty(
        "diag-sa-uc-l0",
        DiagramKind::UseCase,
        "L0 教务选课用例图",
        DiagramLevel::L0,
    );
    diag_uc.owner_package_id = Some("pkg-sa-01".to_string());
    diag_uc.nodes = vec![
        NodePresentation::for_element("nd-sa-uc-stu", "el-sa-actor-stu", "actor", 80.0, 140.0),
        NodePresentation::for_element("nd-sa-uc-enr", "el-sa-uc-enroll", "use-case", 320.0, 100.0),
        NodePresentation::for_element("nd-sa-uc-drp", "el-sa-uc-drop", "use-case", 320.0, 220.0),
    ];
    diag_uc.edges = vec![
        make_edge("ed-sa-uc-1", Some("rel-sa-uc-1"), RelationKind::Association, "nd-sa-uc-stu", "nd-sa-uc-enr", ""),
        make_edge("ed-sa-uc-2", Some("rel-sa-uc-2"), RelationKind::Association, "nd-sa-uc-stu", "nd-sa-uc-drp", ""),
    ];

    let mut diag_cls = DiagramDocument::empty(
        "diag-sa-cls-l1",
        DiagramKind::Class,
        "L1 选课领域类图",
        DiagramLevel::L1,
    );
    diag_cls.owner_package_id = Some("pkg-sa-02".to_string());
    diag_cls.nodes = vec![
        NodePresentation::for_element("nd-sa-cls-stu", "el-sa-cls-stu", "class", 80.0, 100.0),
        NodePresentation::for_element("nd-sa-cls-enr", "el-sa-cls-enroll", "class", 340.0, 100.0),
        NodePresentation::for_element("nd-sa-cls-crs", "el-sa-cls-course", "class", 600.0, 100.0),
        NodePresentation::for_element("nd-sa-cls-svc", "el-sa-svc-enroll", "service", 340.0, 320.0),
    ];
    diag_cls.edges = vec![
        make_edge("ed-sa-cls-1", Some("rel-sa-cls-1"), RelationKind::Association, "nd-sa-cls-stu", "nd-sa-cls-enr", "1..*"),
        make_edge("ed-sa-cls-2", Some("rel-sa-cls-2"), RelationKind::Association, "nd-sa-cls-enr", "nd-sa-cls-crs", "1"),
        make_edge("ed-sa-cls-3", Some("rel-sa-cls-3"), RelationKind::Dependency, "nd-sa-cls-svc", "nd-sa-cls-enr", "编排"),
    ];

    let mut diag_seq = DiagramDocument::empty(
        "diag-sa-seq-l1",
        DiagramKind::Sequence,
        "L1 在线选课交互时序",
        DiagramLevel::L1,
    );
    diag_seq.owner_package_id = Some("pkg-sa-02".to_string());
    diag_seq.owner_element_id = Some("el-sa-uc-enroll".to_string());
    diag_seq.parent_diagram_id = Some("diag-sa-uc-l0".to_string());
    diag_seq.nodes = vec![
        NodePresentation::for_element("nd-sa-seq-stu", "el-sa-cls-stu", "lifeline", 100.0, 48.0),
        NodePresentation::for_element("nd-sa-seq-svc", "el-sa-svc-enroll", "lifeline", 320.0, 48.0),
        NodePresentation::for_element("nd-sa-seq-crs", "el-sa-cls-course", "lifeline", 540.0, 48.0),
    ];
    let mut ed_sa_s1 = make_edge("ed-sa-seq-1", Some("rel-sa-seq-1"), RelationKind::SyncMessage, "nd-sa-seq-stu", "nd-sa-seq-svc", "enroll(studentId, courseId)");
    ed_sa_s1.y_offset = Some(120.0);
    let mut ed_sa_s2 = make_edge("ed-sa-seq-2", Some("rel-sa-seq-2"), RelationKind::SyncMessage, "nd-sa-seq-svc", "nd-sa-seq-crs", "reserveSeat()");
    ed_sa_s2.y_offset = Some(180.0);
    diag_seq.edges = vec![ed_sa_s1, ed_sa_s2];

    for diag in [diag_uc, diag_cls, diag_seq] {
        doc.diagrams.insert(diag.id.clone(), diag);
    }
    let diag_ids: Vec<String> = doc.diagrams.keys().cloned().collect();
    for did in diag_ids {
        let _ = auto_layout_diagram(&mut doc, &did, false);
    }
    doc.open_diagram_ids = vec![
        "diag-sa-uc-l0".to_string(),
        "diag-sa-cls-l1".to_string(),
        "diag-sa-seq-l1".to_string(),
    ];
    doc.active_diagram_id = Some("diag-sa-cls-l1".to_string());
    doc
}

// ============================================================================
// 3. 售后服务系统（after-sales）—— 0 图 0 元素，含 4 原文 + 4 术语 + 6 需求
// ============================================================================

fn build_after_sales_demo() -> ProjectDocument {
    let mut doc = ProjectDocument::new(
        "after-sales",
        "售后服务系统",
        "初始 0 图待建模工程：已导入 4 段原文、4 项领域术语与 6 条需求，用于演示一键生成 L0➔L1➔L2 架构草图",
    );
    doc.next_seq = 200;

    let src_doc = SourceDocument {
        id: "src-as-01".to_string(),
        title: "售后服务与退货退款需求说明书.md".to_string(),
        format: SourceFormat::SrsMarkdown,
        raw_path: None,
        imported_at: "2026-11-27T09:20:00Z".to_string(),
        clauses: vec![
            make_clause(
                "cl-as-01",
                "SRC-01",
                ClauseKind::Paragraph,
                "1.1 发起退货退款",
                "买家可在签收后发起退货退款申请，填写退货原因并生成售后工单与退货物流单号。",
            ),
            make_clause(
                "cl-as-02",
                "SRC-02",
                ClauseKind::Paragraph,
                "1.2 质检与金额校验",
                "仓库收到退回包裹后登记质检结果，系统校验退款金额不得超过原订单实付金额。",
            ),
            make_clause(
                "cl-as-03",
                "SRC-03",
                ClauseKind::ListItem,
                "1.3 运费承担规则",
                "七天无理由退货场景下需明确运费承担方与逆向物流赔付规则。",
            ),
            make_clause(
                "cl-as-04",
                "SRC-04",
                ClauseKind::ListItem,
                "1.4 退款幂等与状态同步",
                "审核通过后触发原路退款并回滚库存，支付渠道回调必须在 3 秒内幂等完成状态更新。",
            ),
        ],
    };
    doc.source_documents.insert(src_doc.id.clone(), src_doc);

    for term in [
        make_glossary("gls-as-01", "退款单", "RefundOrder", "资金原路退回的核心结算单据", &["PaybackLog"]),
        make_glossary(
            "gls-as-02",
            "售后工单",
            "AfterSalesTicket",
            "承载买家退换货申请与客服流转的聚合根",
            &["ServiceCase"],
        ),
        make_glossary(
            "gls-as-03",
            "退货物流",
            "ReturnLogistics",
            "买家寄回商品的运单与签收节点记录",
            &["BackExpress"],
        ),
        make_glossary(
            "gls-as-04",
            "质检结果",
            "InspectionResult",
            "仓库验货后出具的完好/破损判定结论",
            &["CheckReport"],
        ),
    ] {
        doc.glossary.insert(term.id.clone(), term);
    }

    let reqs = [
        RequirementSpec {
            id: "req-as-01".to_string(),
            code: "FR-001".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "提交售后退货退款申请".to_string(),
            description: "买家针对已签收订单提交退货退款申请，生成 AfterSalesTicket。".to_string(),
            probe_dimension: Some("主流程入口".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-as-01".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-as-01",
                "AC-01",
                "成功生成唯一编号的 AfterSalesTicket 并进入待寄回状态",
                &[],
                &[],
            )],
            ooad: OoadExtraction {
                objects: vec![OoadObjectRef {
                    term: "售后工单".to_string(),
                    target: "AfterSalesTicket".to_string(),
                    kind: SemanticKind::Class,
                    element_id: None,
                }],
                behaviors: vec![OoadMemberRef {
                    term: "提交申请".to_string(),
                    member_dsl: "+applyRefund(orderId: String, reason: String): AfterSalesTicket".to_string(),
                    target_element_id: None,
                    member_name: "applyRefund".to_string(),
                    kind: OoadMemberKind::Method,
                }],
                attributes: vec![OoadMemberRef {
                    term: "退货原因".to_string(),
                    member_dsl: "-refundReason: String".to_string(),
                    target_element_id: None,
                    member_name: "refundReason".to_string(),
                    kind: OoadMemberKind::Attribute,
                }],
                metrics: vec![],
            },
            stakeholder: Some("买家".to_string()),
        },
        RequirementSpec {
            id: "req-as-02".to_string(),
            code: "FR-002".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "仓库登记退货质检结果".to_string(),
            description: "仓库收货后登记 InspectionResult 并流转工单至待退款。".to_string(),
            probe_dimension: Some("仓储协同".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-as-02".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-as-02",
                "AC-02",
                "质检合格后自动流转工单状态为待打款",
                &[],
                &[],
            )],
            ooad: OoadExtraction {
                objects: vec![OoadObjectRef {
                    term: "质检结果".to_string(),
                    target: "InspectionResult".to_string(),
                    kind: SemanticKind::Class,
                    element_id: None,
                }],
                behaviors: vec![OoadMemberRef {
                    term: "登记质检".to_string(),
                    member_dsl: "+recordInspection(passed: bool, remark: String): void".to_string(),
                    target_element_id: None,
                    member_name: "recordInspection".to_string(),
                    kind: OoadMemberKind::Method,
                }],
                attributes: vec![],
                metrics: vec![],
            },
            stakeholder: Some("仓库质检员".to_string()),
        },
        RequirementSpec {
            id: "req-as-03".to_string(),
            code: "FR-003".to_string(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "执行原路退款与库存回滚".to_string(),
            description: "生成 RefundOrder 调用支付原路退回并通知库存服务加回可用库存。".to_string(),
            probe_dimension: Some("资金与库存一致性".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-as-04".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-as-03",
                "AC-03",
                "RefundOrder 结算完成后库存与账务一致",
                &[],
                &[],
            )],
            ooad: OoadExtraction {
                objects: vec![OoadObjectRef {
                    term: "退款单".to_string(),
                    target: "RefundOrder".to_string(),
                    kind: SemanticKind::Class,
                    element_id: None,
                }],
                behaviors: vec![OoadMemberRef {
                    term: "原路退款".to_string(),
                    member_dsl: "+executeRefund(amount: Decimal): bool".to_string(),
                    target_element_id: None,
                    member_name: "executeRefund".to_string(),
                    kind: OoadMemberKind::Method,
                }],
                attributes: vec![],
                metrics: vec![],
            },
            stakeholder: Some("财务与商家".to_string()),
        },
        RequirementSpec {
            id: "req-as-04".to_string(),
            code: "BR-001".to_string(),
            category: RequirementCategory::BusinessRule,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "退款金额不得超过原订单实付金额".to_string(),
            description: "累计已退金额与本次申请金额之和不得突破实付上限。".to_string(),
            probe_dimension: Some("资损风控边界".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-as-02".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-as-04",
                "AC-04",
                "超额退款请求被业务规则拦截并拒绝",
                &[],
                &[],
            )],
            ooad: OoadExtraction::default(),
            stakeholder: Some("财务风控".to_string()),
        },
        RequirementSpec {
            id: "req-as-05".to_string(),
            code: "BR-002".to_string(),
            category: RequirementCategory::BusinessRule,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Assumption,
            title: "七天无理由退货运费承担方规则".to_string(),
            description: "暂假设非质量问题退货由买家承担寄回运费，若有运费险则自动触发理赔。".to_string(),
            probe_dimension: Some("责任边界假设".to_string()),
            gap_note: Some("需客服与法务拍板：生鲜/定制品类是否豁免七天无理由".to_string()),
            source_clause_ids: vec!["cl-as-03".to_string()],
            acceptance_criteria: vec![],
            ooad: OoadExtraction::default(),
            stakeholder: Some("客服运营".to_string()),
        },
        RequirementSpec {
            id: "req-as-06".to_string(),
            code: "NFR-001".to_string(),
            category: RequirementCategory::NonFunctional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "退款回调幂等性与 3 秒内状态同步".to_string(),
            description: "重复回调幂等返回成功，状态同步延迟控制在 3 秒以内。".to_string(),
            probe_dimension: Some("异步回调幂等".to_string()),
            gap_note: None,
            source_clause_ids: vec!["cl-as-04".to_string()],
            acceptance_criteria: vec![make_ac(
                "ac-as-05",
                "AC-05",
                "同一退款流水号重复回调不产生重复记账",
                &[],
                &[],
            )],
            ooad: OoadExtraction {
                metrics: vec![OoadMetric {
                    label: "回调状态同步上限".to_string(),
                    value: "3s".to_string(),
                }],
                ..OoadExtraction::default()
            },
            stakeholder: Some("平台架构师".to_string()),
        },
    ];

    let mut req_map = BTreeMap::new();
    for req in reqs {
        req_map.insert(req.id.clone(), req);
    }
    doc.requirements = req_map;
    doc
}
