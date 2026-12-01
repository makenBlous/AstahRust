use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use astahrust_model::{
    AttributeDef, ColumnDef, DiagramDocument, DiagramKind, DiagramLevel, NodePresentation,
    OperationDef, PackageNode, ParameterDef, ProjectDocument, RelationEnd, RelationKind,
    RequirementCategory, RequirementPriority, RequirementSpec, RequirementStatus, SemanticElement,
    SemanticKind, SemanticRelation, StateBehaviors, Visibility,
};
use astahrust_project::{
    export_java_modules, inspect_java_drift, rollback_journal_in_memory, sync_java_to_model,
    JavaCodeOptions,
};

fn collect_all_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                out.extend(collect_all_files(&p));
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn find_javac() -> PathBuf {
    let preferred = PathBuf::from(r"D:\make\tools\jdk-21.0.3\bin\javac.exe");
    if preferred.exists() {
        preferred
    } else {
        PathBuf::from("javac")
    }
}

fn build_multi_package_sample_project() -> ProjectDocument {
    let mut doc = ProjectDocument::new("proj-java", "冷链仓储系统", "Java 正反向引擎测试工程");

    // 包结构：验证前置编号剥离、英文小写提取、中文架构映射及嵌套父包拼接
    let pkg_domain = PackageNode {
        id: "pkg-domain".into(),
        name: "03_domain".into(),
        logical_name: None,
        parent_id: None,
        language: None,
        module_root: None,
        layer: None,
    };
    let pkg_order = PackageNode {
        id: "pkg-order".into(),
        name: "订单".into(),
        logical_name: None,
        parent_id: Some("pkg-domain".into()),
        language: None,
        module_root: None,
        layer: None,
    };
    let pkg_app = PackageNode {
        id: "pkg-app".into(),
        name: "04_application".into(),
        logical_name: None,
        parent_id: None,
        language: None,
        module_root: None,
        layer: None,
    };
    let pkg_port = PackageNode {
        id: "pkg-port".into(),
        name: "接口".into(),
        logical_name: None,
        parent_id: Some("pkg-app".into()),
        language: None,
        module_root: None,
        layer: None,
    };
    let pkg_wms = PackageNode {
        id: "pkg-wms".into(),
        name: "仓储".into(),
        logical_name: None,
        parent_id: None,
        language: None,
        module_root: None,
        layer: None,
    };
    let pkg_custom_zh = PackageNode {
        id: "pkg-custom-zh".into(),
        name: "温控告警策略".into(),
        logical_name: None,
        parent_id: None,
        language: None,
        module_root: None,
        layer: None,
    };
    doc.packages.extend([
        pkg_domain,
        pkg_order,
        pkg_app,
        pkg_port,
        pkg_wms,
        pkg_custom_zh,
    ]);

    // 需求与状态机绑定
    doc.requirements.insert(
        "req-1".into(),
        RequirementSpec {
            id: "req-1".into(),
            code: "FR-01".into(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "冷链订单创建与风控策略校验".into(),
            description: String::new(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: Vec::new(),
            acceptance_criteria: Vec::new(),
            ooad: Default::default(),
            stakeholder: None,
        },
    );

    // 1. Enum: OrderStatus (位于 domain.order)
    let mut el_status =
        SemanticElement::minimal("el-status", SemanticKind::Enum, "OrderStatus");
    el_status.package_id = Some("pkg-order".into());
    el_status.enum_literals = vec!["Created".into(), "In Transit".into(), "Delivered".into()];
    doc.elements.insert(el_status.id.clone(), el_status);

    // 2. ValueObject: Money (位于 domain，导出为 Java 21 record)
    let mut el_money = SemanticElement::minimal("el-money", SemanticKind::ValueObject, "Money");
    el_money.package_id = Some("pkg-domain".into());
    el_money.attributes = vec![
        AttributeDef {
            visibility: Visibility::Private,
            name: "amount".into(),
            logical_name: None,
            data_type: "Decimal".into(),
            multiplicity: None,
            default_value: None,
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "currency".into(),
            logical_name: None,
            data_type: "String".into(),
            multiplicity: None,
            default_value: None,
        },
    ];
    doc.elements.insert(el_money.id.clone(), el_money);

    // 3. Interface: PolicyPort (位于 application.port)
    let mut el_port =
        SemanticElement::minimal("el-port", SemanticKind::Interface, "PolicyPort");
    el_port.package_id = Some("pkg-port".into());
    el_port.operations = vec![
        OperationDef {
            visibility: Visibility::Public,
            name: "evaluate".into(),
            logical_name: None,
            params: vec![
                ParameterDef {
                    name: "orderId".into(),
                    data_type: "UUID".into(),
                },
                ParameterDef {
                    name: "threshold".into(),
                    data_type: "Decimal".into(),
                },
            ],
            return_type: "Bool".into(),
            endpoint: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            requirement_ids: Vec::new(),
        },
        OperationDef {
            visibility: Visibility::Public,
            name: "policyName".into(),
            logical_name: None,
            params: Vec::new(),
            return_type: "String".into(),
            endpoint: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            requirement_ids: Vec::new(),
        },
    ];
    doc.elements.insert(el_port.id.clone(), el_port);

    // 4. Class: OrderItem (位于 domain.order)
    let mut el_item = SemanticElement::minimal("el-item", SemanticKind::Class, "OrderItem");
    el_item.package_id = Some("pkg-order".into());
    el_item.attributes = vec![
        AttributeDef {
            visibility: Visibility::Private,
            name: "skuCode".into(),
            logical_name: None,
            data_type: "String".into(),
            multiplicity: None,
            default_value: None,
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "unitPrice".into(),
            logical_name: None,
            data_type: "Money".into(), // 跨包引用 domain.Money
            multiplicity: None,
            default_value: None,
        },
    ];
    doc.elements.insert(el_item.id.clone(), el_item);

    // 5. Class: Order (位于 domain.order，绑定需求与状态行为)
    let mut el_order = SemanticElement::minimal("el-order", SemanticKind::Class, "Order");
    el_order.package_id = Some("pkg-order".into());
    el_order.requirement_ids = vec!["req-1".into()];
    el_order.state_behaviors = Some(StateBehaviors {
        entry: Some("initOrder".into()),
        do_activity: Some("monitorTemp".into()),
        exit: None,
    });
    el_order.attributes = vec![
        AttributeDef {
            visibility: Visibility::Private,
            name: "orderId".into(),
            logical_name: None,
            data_type: "UUID".into(),
            multiplicity: None,
            default_value: None,
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "status".into(),
            logical_name: None,
            data_type: "OrderStatus".into(),
            multiplicity: None,
            default_value: None,
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "createdAt".into(),
            logical_name: None,
            data_type: "DateTime".into(),
            multiplicity: None,
            default_value: None,
        },
        AttributeDef {
            visibility: Visibility::Private,
            name: "deliveryDate".into(),
            logical_name: None,
            data_type: "Date".into(),
            multiplicity: Some("0..1".into()),
            default_value: None,
        },
    ];
    el_order.operations = vec![OperationDef {
        visibility: Visibility::Public,
        name: "calculateTotal".into(),
        logical_name: None,
        params: vec![ParameterDef {
            name: "discount".into(),
            data_type: "Decimal".into(),
        }],
        return_type: "Money".into(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    }];
    doc.elements.insert(el_order.id.clone(), el_order);

    // 6. AbstractClass: AbstractHandler (位于 wms，实现 PolicyPort)
    let mut el_abs =
        SemanticElement::minimal("el-abs", SemanticKind::AbstractClass, "AbstractHandler");
    el_abs.package_id = Some("pkg-wms".into());
    el_abs.operations = vec![OperationDef {
        visibility: Visibility::Public,
        name: "policyName".into(),
        logical_name: None,
        params: Vec::new(),
        return_type: "String".into(),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    }];
    doc.elements.insert(el_abs.id.clone(), el_abs);

    // 7. Class: ConcreteHandler (位于 wms，继承 AbstractHandler，自动补全 PolicyPort.evaluate!)
    let mut el_conc =
        SemanticElement::minimal("el-conc", SemanticKind::Class, "ConcreteHandler");
    el_conc.package_id = Some("pkg-wms".into());
    doc.elements.insert(el_conc.id.clone(), el_conc);

    // 8. Service: OrderService (位于 application，实现 PolicyPort，仅声明其中 1 个方法，另 1 个自动补全 @Override)
    let mut el_svc =
        SemanticElement::minimal("el-svc", SemanticKind::Service, "OrderService");
    el_svc.package_id = Some("pkg-app".into());
    el_svc.requirement_ids = vec!["req-1".into()];
    el_svc.operations = vec![
        OperationDef {
            visibility: Visibility::Public,
            name: "policyName".into(),
            logical_name: None,
            params: Vec::new(),
            return_type: "String".into(),
            endpoint: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            requirement_ids: Vec::new(),
        },
        OperationDef {
            visibility: Visibility::Public,
            name: "placeOrder".into(),
            logical_name: None,
            params: vec![ParameterDef {
                name: "order".into(),
                data_type: "Order".into(),
            }],
            return_type: "Void".into(),
            endpoint: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            requirement_ids: Vec::new(),
        },
    ];
    doc.elements.insert(el_svc.id.clone(), el_svc);

    // 9. 中文纯非 ASCII 包中的类，验证 hash 包段生成仍可通过 javac 编译
    let mut el_zh_pkg_cls =
        SemanticElement::minimal("el-zh", SemanticKind::Class, "AlertRule");
    el_zh_pkg_cls.package_id = Some("pkg-custom-zh".into());
    doc.elements.insert(el_zh_pkg_cls.id.clone(), el_zh_pkg_cls);

    // 10. ErEntity: t_order (验证 include_er_entities 开关控制)
    let mut el_er = SemanticElement::minimal("el-er", SemanticKind::ErEntity, "OrderTable");
    el_er.package_id = Some("pkg-domain".into());
    el_er.columns = vec![ColumnDef {
        name: "id".into(),
        logical_name: None,
        data_type: "Long".into(),
        pk: true,
        fk: false,
        not_null: true,
        unique: true,
        default_value: None,
    }];
    doc.elements.insert(el_er.id.clone(), el_er);

    // 关系：Composition (Order -> OrderItem[*])
    doc.relations.insert(
        "rel-1".into(),
        SemanticRelation {
            id: "rel-1".into(),
            kind: RelationKind::Composition,
            name: "items".into(),
            logical_name: None,
            source_id: "el-order".into(),
            target_id: "el-item".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd {
                role: Some("items".into()),
                multiplicity: Some("1..*".into()),
                cardinality: None,
                navigable: Some(true),
            },
        },
    );

    // 关系：Realization (OrderService -> PolicyPort)
    doc.relations.insert(
        "rel-2".into(),
        SemanticRelation {
            id: "rel-2".into(),
            kind: RelationKind::Realization,
            name: String::new(),
            logical_name: None,
            source_id: "el-svc".into(),
            target_id: "el-port".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );

    // 关系：Realization (AbstractHandler -> PolicyPort) & Generalization (ConcreteHandler -> AbstractHandler)
    doc.relations.insert(
        "rel-3".into(),
        SemanticRelation {
            id: "rel-3".into(),
            kind: RelationKind::Realization,
            name: String::new(),
            logical_name: None,
            source_id: "el-abs".into(),
            target_id: "el-port".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );
    doc.relations.insert(
        "rel-4".into(),
        SemanticRelation {
            id: "rel-4".into(),
            kind: RelationKind::Generalization,
            name: String::new(),
            logical_name: None,
            source_id: "el-conc".into(),
            target_id: "el-abs".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );

    // 关系：单向 Association (OrderService -> Order)
    doc.relations.insert(
        "rel-5".into(),
        SemanticRelation {
            id: "rel-5".into(),
            kind: RelationKind::Association,
            name: String::new(),
            logical_name: None,
            source_id: "el-svc".into(),
            target_id: "el-order".into(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd {
                role: Some("activeOrder".into()),
                multiplicity: Some("0..1".into()),
                cardinality: None,
                navigable: Some(true),
            },
        },
    );

    // 现有 L1 类图（预先投影 PolicyPort 与 OrderService）
    let mut cls_diag = DiagramDocument::empty("diag-l1", DiagramKind::Class, "核心领域类图", DiagramLevel::L1);
    cls_diag.nodes.push(NodePresentation::for_element(
        "node-port",
        "el-port",
        "interface",
        100.0,
        100.0,
    ));
    cls_diag.nodes.push(NodePresentation::for_element(
        "node-svc",
        "el-svc",
        "service",
        400.0,
        100.0,
    ));
    doc.diagrams.insert(cls_diag.id.clone(), cls_diag);
    doc.active_diagram_id = Some("diag-l1".into());
    doc.open_diagram_ids = vec!["diag-l1".into()];
    doc.next_seq = 100;

    doc
}

#[test]
fn export_compiles_with_real_javac_and_has_no_build_config_files() {
    let doc = build_multi_package_sample_project();
    doc.validate_invariants().unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let out_dir = tmp.path().join("java_src");
    let opts = JavaCodeOptions {
        base_package: Some("com.acme".into()),
        package_ids: Vec::new(),
        include_er_entities: false,
        target_diagram_id: None,
    };

    let report = export_java_modules(&doc, &out_dir, &opts).unwrap();
    // 9 个结构元素（不包含未开启 include_er_entities 的 OrderTable）
    assert_eq!(report.files.len(), 9);

    let all_files = collect_all_files(&out_dir);
    assert_eq!(all_files.len(), 9);
    for f in &all_files {
        assert_eq!(
            f.extension().and_then(|e| e.to_str()),
            Some("java"),
            "绝不能生成非 .java 构建/配置文件: {}",
            f.display()
        );
        let name = f.file_name().unwrap().to_str().unwrap();
        assert_ne!(name, "pom.xml");
        assert_ne!(name, "build.gradle");
    }

    // 验证包路径映射
    let order_file = report
        .files
        .iter()
        .find(|f| f.type_name == "Order")
        .unwrap();
    assert_eq!(order_file.java_package, "com.acme.domain.order");
    let order_src = fs::read_to_string(out_dir.join(&order_file.relative_path)).unwrap();
    assert!(order_src.contains("@modelElement el-order"));
    assert!(order_src.contains("@requirements FR-01"));
    assert!(order_src.contains("@states entry=initOrder; do=monitorTemp"));
    assert!(order_src.contains("private List<OrderItem> items;"));
    assert!(order_src.contains("private Optional<LocalDate> deliveryDate;"));

    // 验证 ValueObject -> Java 21 record
    let money_file = report
        .files
        .iter()
        .find(|f| f.type_name == "Money")
        .unwrap();
    let money_src = fs::read_to_string(out_dir.join(&money_file.relative_path)).unwrap();
    assert!(money_src.contains("public record Money(BigDecimal amount, String currency)"));

    // 验证接口方法自动补全 (@Override) 与跨包 import
    let svc_file = report
        .files
        .iter()
        .find(|f| f.type_name == "OrderService")
        .unwrap();
    let svc_src = fs::read_to_string(out_dir.join(&svc_file.relative_path)).unwrap();
    assert!(svc_src.contains("import com.acme.application.port.PolicyPort;"));
    assert!(svc_src.contains("import com.acme.domain.order.Order;"));
    assert!(svc_src.contains("implements PolicyPort"));
    assert!(svc_src.contains("@Override\n    public boolean evaluate(UUID orderId, BigDecimal threshold)"));
    assert!(svc_src.contains("throw new UnsupportedOperationException(\"TODO: implement per model\");"));

    // 验证 ConcreteHandler 通过 AbstractHandler 间接实现 PolicyPort 也自动补全 evaluate
    let conc_file = report
        .files
        .iter()
        .find(|f| f.type_name == "ConcreteHandler")
        .unwrap();
    let conc_src = fs::read_to_string(out_dir.join(&conc_file.relative_path)).unwrap();
    assert!(conc_src.contains("extends AbstractHandler"));
    assert!(conc_src.contains("public boolean evaluate("));

    // 使用真实 JDK 21 javac 编译全部导出的 .java 文件
    let classes_dir = tmp.path().join("classes");
    fs::create_dir_all(&classes_dir).unwrap();
    let javac = find_javac();
    let mut cmd = Command::new(&javac);
    cmd.arg("-encoding").arg("UTF-8").arg("-d").arg(&classes_dir);
    for f in &all_files {
        cmd.arg(f);
    }
    let output = cmd.output().expect("应能调用本机 JDK 21 javac");
    assert!(
        output.status.success(),
        "javac 编译导出源码失败!\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    // 导出后零修改立即检查漂移：应 100% 同步
    let clean_drift = inspect_java_drift(&doc, &out_dir, &opts).unwrap();
    assert!(
        clean_drift.in_sync,
        "刚导出的代码应零漂移，实际: {:?}",
        clean_drift
    );
    assert_eq!(clean_drift.scanned_files, 9);
}

#[test]
fn drift_detection_and_atomic_sync_with_diagram_and_rollback() {
    let mut doc = build_multi_package_sample_project();
    let tmp = tempfile::tempdir().unwrap();
    let src_dir = tmp.path().join("java_src");
    let opts = JavaCodeOptions {
        base_package: Some("com.acme".into()),
        package_ids: Vec::new(),
        include_er_entities: false,
        target_diagram_id: Some("diag-l1".into()),
    };

    export_java_modules(&doc, &src_dir, &opts).unwrap();

    // 1. 模拟 Agent 新增异常类 TemperatureBreachException（含文本块与注释干扰）
    let exc_dir = src_dir.join("com/acme/application/exception");
    fs::create_dir_all(&exc_dir).unwrap();
    fs::write(
        exc_dir.join("TemperatureBreachException.java"),
        r#"package com.acme.application.exception;

/**
 * 冷链温控越限异常。
 */
public class TemperatureBreachException extends RuntimeException {
    private double actualTemp;
    private String sensorId;

    // 构造器不应被误认为普通业务方法
    public TemperatureBreachException(String msg) {
        super(msg);
    }

    public String formatAlert() {
        String tpl = """
            class FakeNested {
                void ignored() {}
            }
            """;
        return tpl + sensorId;
    }
}
"#,
    )
    .unwrap();

    // 2. 模拟 Agent 新增策略实现 FallbackPolicy implements PolicyPort
    let policy_dir = src_dir.join("com/acme/application");
    fs::write(
        policy_dir.join("FallbackPolicy.java"),
        r#"package com.acme.application;

import com.acme.application.port.PolicyPort;
import java.math.BigDecimal;
import java.util.UUID;

public class FallbackPolicy implements PolicyPort {
    private int retryLimit;

    @Override
    public boolean evaluate(UUID orderId, BigDecimal threshold) {
        return false;
    }

    @Override
    public String policyName() {
        return "fallback";
    }
}
"#,
    )
    .unwrap();

    // 3. 模拟 Agent 修改已有类 OrderService：新增字段、新增方法、修改已有方法签名
    let svc_path = src_dir.join("com/acme/application/OrderService.java");
    fs::write(
        &svc_path,
        r#"package com.acme.application;

import com.acme.application.port.PolicyPort;
import com.acme.domain.order.Order;
import java.math.BigDecimal;
import java.util.Optional;
import java.util.UUID;

/**
 * @modelElement el-svc
 */
public class OrderService implements PolicyPort {
    private Optional<Order> activeOrder;
    private int maxRetries;

    @Override
    public String policyName() {
        throw new UnsupportedOperationException("TODO: implement per model");
    }

    // 修改签名：参数从 (Order) 改为 (UUID, boolean)
    public boolean placeOrder(UUID orderId, boolean urgent) {
        throw new UnsupportedOperationException("TODO: implement per model");
    }

    // 新增方法
    public void cancelOrder(String reason) {
        throw new UnsupportedOperationException("TODO: implement per model");
    }

    @Override
    public boolean evaluate(UUID orderId, BigDecimal threshold) {
        throw new UnsupportedOperationException("TODO: implement per model");
    }
}
"#,
    )
    .unwrap();

    // 4. 运行漂移检查
    let drift = inspect_java_drift(&doc, &src_dir, &opts).unwrap();
    assert!(!drift.in_sync);
    assert_eq!(drift.scanned_files, 11);
    assert!(drift.added_in_code.iter().any(|d| {
        d.category == "added_type"
            && d.target == "com.acme.application.exception.TemperatureBreachException"
    }));
    assert!(drift.added_in_code.iter().any(|d| {
        d.category == "added_type" && d.target == "com.acme.application.FallbackPolicy"
    }));
    assert!(drift.added_in_code.iter().any(|d| {
        d.category == "added_relation" && d.target == "FallbackPolicy implements PolicyPort"
    }));
    assert!(drift.added_in_code.iter().any(|d| {
        d.category == "added_field" && d.target == "OrderService.maxRetries"
    }));
    assert!(drift.added_in_code.iter().any(|d| {
        d.category == "added_method" && d.target.contains("OrderService.cancelOrder")
    }));
    assert!(drift.signature_mismatches.iter().any(|d| {
        d.category == "signature_mismatch" && d.target == "OrderService.placeOrder"
    }));

    // 5. 运行原子反向同步上图
    let before_element_count = doc.elements.len();
    let sync_res = sync_java_to_model(&mut doc, &src_dir, &opts).unwrap();
    assert!(sync_res.applied_ops_count > 0);
    assert_eq!(sync_res.diagram_id.as_deref(), Some("diag-l1"));
    let journal_id = sync_res.journal_id.clone().expect("应生成 journal_id");

    // 校验领域引用不变量
    doc.validate_invariants().unwrap();
    assert_eq!(doc.elements.len(), before_element_count + 2);

    // 校验 TemperatureBreachException：agent_added = true 且带有 «exception» stereotype
    let exc_el = doc
        .elements
        .values()
        .find(|e| e.name == "TemperatureBreachException")
        .expect("应同步生成 TemperatureBreachException");
    assert!(exc_el.agent_added);
    assert!(exc_el.stereotypes.contains(&"exception".to_string()));
    assert!(exc_el.attributes.iter().any(|a| a.name == "actualTemp"));
    assert!(exc_el.operations.iter().any(|o| o.name == "formatAlert"));
    // 构造器及文本块内的伪方法不应混入
    assert!(!exc_el
        .operations
        .iter()
        .any(|o| o.name == "TemperatureBreachException" || o.name == "ignored"));

    // 校验 FallbackPolicy -> PolicyPort 的 Realization 关系及类图边投影
    let fallback_el = doc
        .elements
        .values()
        .find(|e| e.name == "FallbackPolicy")
        .expect("应同步生成 FallbackPolicy");
    assert!(fallback_el.agent_added);
    let fallback_rel = doc
        .relations
        .values()
        .find(|r| {
            r.kind == RelationKind::Realization
                && r.source_id == fallback_el.id
                && r.target_id == "el-port"
        })
        .expect("应生成 FallbackPolicy -> PolicyPort 的 Realization 关系");

    let diag = doc.diagrams.get("diag-l1").unwrap();
    assert!(diag
        .nodes
        .iter()
        .any(|n| n.element_id.as_deref() == Some(exc_el.id.as_str())));
    assert!(diag
        .nodes
        .iter()
        .any(|n| n.element_id.as_deref() == Some(fallback_el.id.as_str())));
    assert!(diag
        .edges
        .iter()
        .any(|e| e.relation_id.as_deref() == Some(fallback_rel.id.as_str())));

    // 校验 OrderService 的新增字段、新增方法与更新签名
    let svc_el = doc.elements.get("el-svc").unwrap();
    assert!(svc_el.attributes.iter().any(|a| a.name == "maxRetries"));
    assert!(svc_el.operations.iter().any(|o| o.name == "cancelOrder"));
    let place_op = svc_el
        .operations
        .iter()
        .find(|o| o.name == "placeOrder")
        .unwrap();
    assert_eq!(place_op.return_type, "boolean");
    assert_eq!(place_op.params.len(), 2);

    // 6. 校验同步后再次检查应趋于同步（无新增类型/字段/方法漂移，唯一需要注意 OrderService.activeOrder 等保留）
    // 再运行一次 sync 不应重复添加节点或边
    let diag_nodes_before = diag.nodes.len();
    let diag_edges_before = diag.edges.len();
    let second_sync = sync_java_to_model(&mut doc, &src_dir, &opts).unwrap();
    assert_eq!(second_sync.applied_ops_count, 0);
    let diag_after = doc.diagrams.get("diag-l1").unwrap();
    assert_eq!(diag_after.nodes.len(), diag_nodes_before);
    assert_eq!(diag_after.edges.len(), diag_edges_before);

    // 7. 通过 rollback_journal_in_memory 整批回滚同步变更
    rollback_journal_in_memory(&mut doc, Some(&journal_id)).unwrap();
    doc.validate_invariants().unwrap();
    assert_eq!(doc.elements.len(), before_element_count);
    assert!(!doc
        .elements
        .values()
        .any(|e| e.name == "TemperatureBreachException" || e.name == "FallbackPolicy"));
    let svc_restored = doc.elements.get("el-svc").unwrap();
    assert!(!svc_restored.attributes.iter().any(|a| a.name == "maxRetries"));
    assert!(!svc_restored.operations.iter().any(|o| o.name == "cancelOrder"));
}

#[test]
fn package_filter_and_er_entity_option_work_properly() {
    let doc = build_multi_package_sample_project();
    let tmp = tempfile::tempdir().unwrap();
    let out_dir = tmp.path().join("filtered_java");

    // 仅导出 pkg-domain（含子包 pkg-order）且包含 ErEntity
    let opts = JavaCodeOptions {
        base_package: None,
        package_ids: vec!["pkg-domain".into()],
        include_er_entities: true,
        target_diagram_id: None,
    };

    let report = export_java_modules(&doc, &out_dir, &opts).unwrap();
    let exported_names: Vec<&str> = report.files.iter().map(|f| f.type_name.as_str()).collect();
    assert!(exported_names.contains(&"Order"));
    assert!(exported_names.contains(&"OrderItem"));
    assert!(exported_names.contains(&"OrderStatus"));
    assert!(exported_names.contains(&"Money"));
    assert!(exported_names.contains(&"OrderTable"));
    assert!(!exported_names.contains(&"OrderService"));
    assert!(!exported_names.contains(&"PolicyPort"));
    assert_eq!(report.files.len(), 5);

    // 缺省 base_package 时，pkg-domain (03_domain) + pkg-order (订单) -> domain.order
    let order_file = report.files.iter().find(|f| f.type_name == "Order").unwrap();
    assert_eq!(order_file.java_package, "domain.order");
}
