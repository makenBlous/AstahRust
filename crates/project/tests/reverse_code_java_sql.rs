//! Java + SQL 四阶金字塔黑盒逆向引擎集成测试（含双空间合并、自动桥接、纳管回滚与几何审计）。

use std::fs;

use astahrust_diagram::audit_diagram_geometry;
use astahrust_model::{
    CodeLandingStatus, DiagramDocument, DiagramKind, DiagramLevel, ModelLayer, NodePresentation,
    OperationDef, PackageNode, ProjectDocument, RelationKind, RequirementCategory,
    RequirementPriority, RequirementSpec, RequirementStatus, SemanticElement, SemanticKind,
    Visibility,
};
use astahrust_project::{
    auto_bridge_design_and_reversed, compute_architecture_gap, compute_traceability,
    promote_shadow_elements_to_design, rebuild_gap_visual_diagrams, reverse_java_sql_into_project,
    reverse_java_sql_to_new_project, rollback_journal_in_memory, validate_rules,
    ReverseCodeOptions,
};
use tempfile::tempdir;

#[test]
fn deterministic_java_sql_pyramid_reverse_and_geometry_audit() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let src_dir = root.join("src/main/java");
    let sql_dir = root.join("src/main/resources/db/migration");
    fs::create_dir_all(src_dir.join("demo/app/config")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/controller/alert")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/service/alert")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/entity/alert")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/mapper/alert")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/controller/order")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/service/order")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/entity/order")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/mapper/order")).unwrap();
    fs::create_dir_all(&sql_dir).unwrap();

    // V1: 创建基础表（故意与 V2、V10 验证自然数字版本排序 V1 < V2 < V10）
    fs::write(
        sql_dir.join("V1__init.sql"),
        r#"
-- 告警事件主表
CREATE TABLE risk_event (
  id CHAR(36) NOT NULL,
  subject_id CHAR(36) NOT NULL,
  state VARCHAR(16) NOT NULL,
  created_at DATETIME(3) NOT NULL,
  PRIMARY KEY (id)
);

CREATE TABLE trade_order (
  order_id CHAR(36) NOT NULL,
  subject_id CHAR(36) NOT NULL,
  amount_cent BIGINT NOT NULL,
  PRIMARY KEY (order_id)
);
"#,
    )
    .unwrap();

    // V2: 增加表并建立显式外键
    fs::write(
        sql_dir.join("V2__handling.sql"),
        r#"
CREATE TABLE risk_handling (
  id CHAR(36) NOT NULL,
  risk_id CHAR(36) NOT NULL,
  action VARCHAR(32) NOT NULL,
  PRIMARY KEY (id),
  CONSTRAINT fk_handling_risk FOREIGN KEY (risk_id) REFERENCES risk_event (id)
);
"#,
    )
    .unwrap();

    // V10: 单条 ALTER TABLE 逗号分隔多 ADD COLUMN（若字典序排在 V2 前就会丢失或错序）
    fs::write(
        sql_dir.join("V10__alter_risk.sql"),
        r#"
ALTER TABLE risk_event
  ADD COLUMN severity_level VARCHAR(16) NOT NULL DEFAULT 'HIGH',
  ADD COLUMN ai_summary VARCHAR(255) NULL,
  ADD COLUMN order_id CHAR(36) NULL;

CREATE TABLE orphan_audit_log (
  id CHAR(36) NOT NULL,
  payload TEXT NULL,
  PRIMARY KEY (id)
);
"#,
    )
    .unwrap();

    // Infra 配置胶水类（应被折叠出核心画布）
    fs::write(
        src_dir.join("demo/app/config/AccessGate.java"),
        r#"
package demo.app.config;
public class AccessGate {
    public static void require(String id, String scope) {}
}
"#,
    )
    .unwrap();

    // Alert Entity（带 @TableName 与样板 getter/setter）
    fs::write(
        src_dir.join("demo/app/entity/alert/RiskEventEntity.java"),
        r#"
package demo.app.entity.alert;
import com.baomidou.mybatisplus.annotation.TableName;

/** 风险事件持久化实体。 */
@TableName("risk_event")
public class RiskEventEntity {
    private String id;
    private String state;
    private String severityLevel;

    public String getId() { return id; }
    public void setId(String id) { this.id = id; }
    public String getState() { return state; }
    public void setState(String state) { this.state = state; }
    public String getSeverityLevel() { return severityLevel; }
    public void setSeverityLevel(String severityLevel) { this.severityLevel = severityLevel; }
}
"#,
    )
    .unwrap();

    fs::write(
        src_dir.join("demo/app/mapper/alert/RiskEventMapper.java"),
        r#"
package demo.app.mapper.alert;
import com.baomidou.mybatisplus.core.mapper.BaseMapper;
import demo.app.entity.alert.RiskEventEntity;
import org.apache.ibatis.annotations.Mapper;

@Mapper
public interface RiskEventMapper extends BaseMapper<RiskEventEntity> {
}
"#,
    )
    .unwrap();

    // Order Entity / Mapper / Service（测试跨域调用与隐式循环检测）
    fs::write(
        src_dir.join("demo/app/entity/order/TradeOrderEntity.java"),
        r#"
package demo.app.entity.order;
import com.baomidou.mybatisplus.annotation.TableName;

@TableName("trade_order")
public class TradeOrderEntity {
    private String orderId;
    public String getOrderId() { return orderId; }
    public void setOrderId(String orderId) { this.orderId = orderId; }
}
"#,
    )
    .unwrap();

    fs::write(
        src_dir.join("demo/app/mapper/order/TradeOrderMapper.java"),
        r#"
package demo.app.mapper.order;
import demo.app.entity.order.TradeOrderEntity;
import org.apache.ibatis.annotations.Mapper;

@Mapper
public interface TradeOrderMapper {
}
"#,
    )
    .unwrap();

    fs::write(
        src_dir.join("demo/app/service/order/OrderService.java"),
        r#"
package demo.app.service.order;
import demo.app.mapper.order.TradeOrderMapper;
import demo.app.service.alert.AlertService;
import org.springframework.stereotype.Service;

/** 订单履约核心服务。 */
@Service
public class OrderService {
    private final TradeOrderMapper mapper;
    private final AlertService alerts;

    public OrderService(TradeOrderMapper mapper, AlertService alerts) {
        this.mapper = mapper;
        this.alerts = alerts;
    }

    public void notifyOrderAnomaly(String riskId) {
        alerts.closeRisk(riskId);
    }
}
"#,
    )
    .unwrap();

    // Alert Service（含状态枚举 State + 调用 mapper + 调用 OrderService）
    fs::write(
        src_dir.join("demo/app/service/alert/AlertService.java"),
        r#"
package demo.app.service.alert;
import demo.app.mapper.alert.RiskEventMapper;
import demo.app.service.order.OrderService;
import org.springframework.stereotype.Service;

/** 紧急求助与风险处置服务。 */
@Service
public class AlertService {
    public enum RiskState {
        OPEN, SEEN, HANDLING, CLOSED
    }

    private final RiskEventMapper riskMapper;
    private final OrderService orderService;

    public AlertService(RiskEventMapper riskMapper, OrderService orderService) {
        this.riskMapper = riskMapper;
        this.orderService = orderService;
    }

    public String raiseSos(String subjectId, String source) {
        riskMapper.selectById(subjectId);
        orderService.notifyOrderAnomaly(subjectId);
        return "OPEN";
    }

    public void closeRisk(String riskId) {
        riskMapper.selectById(riskId);
    }
}
"#,
    )
    .unwrap();

    // Alert Controller（含 @RequestMapping + @PostMapping + 前置断言 + 直接注入 Mapper 触发架构异味验证）
    fs::write(
        src_dir.join("demo/app/controller/alert/RiskController.java"),
        r#"
package demo.app.controller.alert;
import demo.app.config.AccessGate;
import demo.app.mapper.alert.RiskEventMapper;
import demo.app.service.alert.AlertService;
import org.springframework.web.bind.annotation.*;

/** 紧急告警入口控制器。 */
@RestController
@RequestMapping("/api/v1")
public class RiskController {
    private final AlertService alerts;
    private final RiskEventMapper directMapper;

    public RiskController(AlertService alerts, RiskEventMapper directMapper) {
        this.alerts = alerts;
        this.directMapper = directMapper;
    }

    public record SosRequest(String subjectId, String source) {}

    @PostMapping("/sos-events")
    public String sos(SosRequest body) {
        requireCaller();
        AccessGate.require(body.subjectId(), "ALERT");
        return alerts.raiseSos(body.subjectId(), body.source());
    }

    private void requireCaller() {}
}
"#,
    )
    .unwrap();

    let opts = ReverseCodeOptions {
        sql_dir: None, // 自动探测 ../resources/db/migration
        base_package: None,
        project_name: Some("DemoCareApp".to_string()),
        max_nodes_per_diagram: Some(10),
        auto_bridge: true,
    };

    let (doc, report) = reverse_java_sql_to_new_project(&src_dir, &opts).unwrap();
    doc.validate_invariants().unwrap();

    assert_eq!(report.project_name, "DemoCareApp");
    assert_eq!(report.scanned_java_files, 8);
    assert_eq!(report.scanned_sql_files, 3);
    assert_eq!(report.table_count, 4);
    assert!(report.folded_noise_count >= 4); // AccessGate + 2 Mapper + 嵌套 SosRequest
    assert!(!report.l0_diagram_ids.is_empty());
    assert!(!report.l1_diagram_ids.is_empty());
    assert!(!report.l2_diagram_ids.is_empty());

    // 1. 验证 V10 ALTER TABLE 逗号多列合并到 risk_event
    let risk_tbl = doc
        .elements
        .values()
        .find(|e| e.kind == SemanticKind::Table && e.name == "risk_event")
        .expect("应解析出 risk_event 表");
    let col_names: Vec<&str> = risk_tbl.columns.iter().map(|c| c.name.as_str()).collect();
    assert!(col_names.contains(&"severity_level"));
    assert!(col_names.contains(&"ai_summary"));
    assert!(col_names.contains(&"order_id"));
    assert!(
        risk_tbl
            .columns
            .iter()
            .find(|c| c.name == "order_id")
            .unwrap()
            .fk,
        "V10 新增的 order_id 应被谨慎推断为指向 trade_order 的外键"
    );

    // 2. 验证 @TableName 映射与 getter/setter 剥离
    let risk_entity = doc
        .elements
        .values()
        .find(|e| e.name == "RiskEventEntity")
        .expect("应存在 RiskEventEntity");
    assert_eq!(risk_entity.mapped_table_id.as_deref(), Some(risk_tbl.id.as_str()));
    assert_eq!(risk_entity.logical_name.as_deref(), Some("风险事件持久化实体"));
    assert_eq!(
        risk_entity.tags.get("semantic_source").map(String::as_str),
        Some("docstring")
    );
    assert!(
        risk_entity.operations.is_empty(),
        "与字段同名的 getter/setter 应被剥离"
    );

    // 3. 验证 HTTP endpoint 与前置断言提取
    let risk_ctrl = doc
        .elements
        .values()
        .find(|e| e.name == "RiskController")
        .expect("应存在 RiskController");
    let sos_op = risk_ctrl
        .operations
        .iter()
        .find(|o| o.name == "sos")
        .expect("应存在 sos 方法");
    assert_eq!(sos_op.endpoint.as_deref(), Some("POST /api/v1/sos-events"));
    assert!(!sos_op.preconditions.is_empty());

    // 4. 验证架构异味检出（cyclic_domain, direct_controller_mapper, orphan_table）
    assert!(report
        .architecture_smells
        .iter()
        .any(|s| s.kind == "cyclic_domain"));
    assert!(report
        .architecture_smells
        .iter()
        .any(|s| s.kind == "direct_controller_mapper"));
    assert!(report
        .architecture_smells
        .iter()
        .any(|s| s.kind == "orphan_table" && s.target == "orphan_audit_log"));

    // 5. 验证 DFD 规则无 DFD-BAL-01 警告 & 所有图表几何审计零重叠零穿模
    let rule_issues = validate_rules(&doc);
    assert!(
        !rule_issues.iter().any(|i| i.code == "DFD-BAL-01"),
        "L0 DFD 不应出现出入流不平衡警告: {rule_issues:?}"
    );
    assert!(
        !rule_issues.iter().any(|i| i.code == "ER-FK-03"),
        "SQL 外键列应全部有有效 ER 关系: {rule_issues:?}"
    );

    for diag_id in &report.generated_diagrams {
        let diag = &doc.diagrams[diag_id];
        let audit = audit_diagram_geometry(diag, &doc.elements);
        assert_eq!(
            audit.node_overlaps, 0,
            "图表 {} 存在节点重叠: {audit:?}",
            diag.name
        );
        if !matches!(diag.kind, DiagramKind::Sequence) {
            assert_eq!(
                audit.edge_node_pierces, 0,
                "图表 {} 存在边穿模: {audit:?}",
                diag.name
            );
        }
    }

    // 6. 验证 L2 时序图与状态机图均已生成且父图指针有效
    assert!(doc
        .diagrams
        .values()
        .any(|d| d.level == DiagramLevel::L2 && d.kind == DiagramKind::Sequence));
    assert!(doc
        .diagrams
        .values()
        .any(|d| d.level == DiagramLevel::L2 && d.kind == DiagramKind::StateMachine));
    assert!(doc
        .relations
        .values()
        .any(|r| r.kind == RelationKind::ErNonIdentifying));
}

#[test]
fn dual_space_merge_idempotent_refresh_auto_bridge_and_promote_rollback() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let src_dir = root.join("src/main/java");
    let sql_dir = root.join("src/main/resources/db/migration");
    fs::create_dir_all(src_dir.join("demo/app/service/alert")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/service/order")).unwrap();
    fs::create_dir_all(src_dir.join("demo/app/controller/device")).unwrap();
    fs::create_dir_all(&sql_dir).unwrap();

    fs::write(
        sql_dir.join("V1__init.sql"),
        r#"
CREATE TABLE risk_event (
  id CHAR(36) NOT NULL,
  state VARCHAR(16) NOT NULL,
  PRIMARY KEY (id)
);
CREATE TABLE device_info (
  id CHAR(36) NOT NULL,
  sn VARCHAR(64) NOT NULL,
  PRIMARY KEY (id)
);
"#,
    )
    .unwrap();

    fs::write(
        src_dir.join("demo/app/service/alert/AlertService.java"),
        r#"
package demo.app.service.alert;
import org.springframework.stereotype.Service;

/** 紧急求助与风险告警处置服务。 */
@Service
public class AlertService {
    public String raiseSos(String subjectId) { return "OPEN"; }
    public void closeRisk(String riskId) {}
}
"#,
    )
    .unwrap();

    fs::write(
        src_dir.join("demo/app/service/order/OrderService.java"),
        r#"
package demo.app.service.order;
import org.springframework.stereotype.Service;

/** 订单服务。 */
@Service
public class OrderService {
    public void createOrder(String itemId) {}
}
"#,
    )
    .unwrap();

    // 野生子域模块：device
    fs::write(
        src_dir.join("demo/app/controller/device/DeviceController.java"),
        r#"
package demo.app.controller.device;
import org.springframework.web.bind.annotation.*;

@RestController
@RequestMapping("/api/devices")
public class DeviceController {
    @GetMapping("/list")
    public String listDevices() { return "[]"; }
}
"#,
    )
    .unwrap();

    // 构建一个已有正向设计项目（含需求、包、设计类/表与已打开聚焦图表）
    let mut doc = ProjectDocument::new("proj-dual", "SmartCareDesign", "正向设计项目");
    doc.logical_name = Some("智慧照护设计".into());
    doc.packages.push(PackageNode {
        id: "pkg_design_domain".into(),
        name: "03_domain".into(),
        logical_name: Some("核心领域设计".into()),
        parent_id: None,
        language: Some("java".into()),
        module_root: Some("src/main/java".into()),
        layer: Some(ModelLayer::Design),
    });

    doc.requirements.insert(
        "req_sos".into(),
        RequirementSpec {
            id: "req_sos".into(),
            code: "FR-01".into(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: "跌倒告警处置".into(),
            description: "".into(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: vec![],
            acceptance_criteria: vec![],
            ooad: Default::default(),
            stakeholder: None,
        },
    );
    doc.requirements.insert(
        "req_future".into(),
        RequirementSpec {
            id: "req_future".into(),
            code: "FR-02".into(),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P1,
            status: RequirementStatus::Confirmed,
            title: "未来计费引擎".into(),
            description: "".into(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: vec![],
            acceptance_criteria: vec![],
            ooad: Default::default(),
            stakeholder: None,
        },
    );

    // 设计元素 1：中文同主题异名类 -> 应自动桥接到 AlertService（异名承载不误报为严重偏离）
    let mut fall_svc = SemanticElement::minimal(
        "el_des_fall",
        SemanticKind::Service,
        "FallRiskMonitorService",
    );
    fall_svc.logical_name = Some("跌倒风险告警监控服务".into());
    fall_svc.package_id = Some("pkg_design_domain".into());
    fall_svc.origin = Some(ModelLayer::Design);
    fall_svc.requirement_ids.push("req_sos".into());
    fall_svc.operations.push(OperationDef {
        visibility: Visibility::Public,
        name: "monitorFall".into(),
        logical_name: Some("监测跌倒".into()),
        params: vec![],
        return_type: "void".into(),
        endpoint: None,
        preconditions: vec![],
        postconditions: vec![],
        requirement_ids: vec![],
    });
    doc.elements.insert(fall_svc.id.clone(), fall_svc);

    // 设计元素 2：同词根接口 -> 应自动桥接到 OrderService，且因 missingMethod 检出契约偏离
    let mut order_port =
        SemanticElement::minimal("el_des_order", SemanticKind::Interface, "IOrderPort");
    order_port.logical_name = Some("订单端口".into());
    order_port.package_id = Some("pkg_design_domain".into());
    order_port.origin = Some(ModelLayer::Design);
    order_port.operations.push(OperationDef {
        visibility: Visibility::Public,
        name: "createOrder".into(),
        logical_name: None,
        params: vec![],
        return_type: "void".into(),
        endpoint: None,
        preconditions: vec![],
        postconditions: vec![],
        requirement_ids: vec![],
    });
    order_port.operations.push(OperationDef {
        visibility: Visibility::Public,
        name: "missingMethod".into(),
        logical_name: None,
        params: vec![],
        return_type: "void".into(),
        endpoint: None,
        preconditions: vec![],
        postconditions: vec![],
        requirement_ids: vec![],
    });
    doc.elements.insert(order_port.id.clone(), order_port);

    // 设计元素 3：去 t_ 前缀匹配的表 -> 应自动桥接到 risk_event
    let mut risk_tbl_des =
        SemanticElement::minimal("el_des_tbl", SemanticKind::Table, "t_risk_event");
    risk_tbl_des.package_id = Some("pkg_design_domain".into());
    risk_tbl_des.origin = Some(ModelLayer::Design);
    risk_tbl_des.requirement_ids.push("req_sos".into());
    doc.elements.insert(risk_tbl_des.id.clone(), risk_tbl_des);

    // 设计元素 4：未编码设计类 -> 应落入 unimplemented_designs
    let mut future_cls =
        SemanticElement::minimal("el_des_future", SemanticKind::Class, "FutureBillingEngine");
    future_cls.logical_name = Some("未来计费引擎".into());
    future_cls.package_id = Some("pkg_design_domain".into());
    future_cls.origin = Some(ModelLayer::Design);
    future_cls.requirement_ids.push("req_future".into());
    doc.elements.insert(future_cls.id.clone(), future_cls);

    // 正向设计图表（验证不被抢占焦点和标签页）
    let mut design_diag = DiagramDocument::empty(
        "diag_design_main",
        DiagramKind::Class,
        "L1_核心设计类图",
        DiagramLevel::L1,
    );
    design_diag.owner_package_id = Some("pkg_design_domain".into());
    design_diag.nodes.push(NodePresentation::for_element(
        "n_des_1",
        "el_des_fall",
        "service",
        100.0,
        100.0,
    ));
    doc.diagrams.insert(design_diag.id.clone(), design_diag);
    doc.open_diagram_ids = vec!["diag_design_main".into()];
    doc.active_diagram_id = Some("diag_design_main".into());

    // 1. 首次合并逆向进已有 Design 项目
    let opts = ReverseCodeOptions {
        sql_dir: None,
        base_package: None,
        project_name: Some("IgnoredNewName".into()),
        max_nodes_per_diagram: None, // 默认调优为 8
        auto_bridge: true,
    };
    let report1 = reverse_java_sql_into_project(&mut doc, &src_dir, &opts).unwrap();
    doc.validate_invariants().unwrap();

    // 焦点图表、名称与标签页未被逆向抢占
    assert_eq!(doc.name, "SmartCareDesign");
    assert_eq!(doc.logical_name.as_deref(), Some("智慧照护设计"));
    assert_eq!(doc.open_diagram_ids, vec!["diag_design_main"]);
    assert_eq!(doc.active_diagram_id.as_deref(), Some("diag_design_main"));
    assert!(report1.bridged_design_count >= 3);

    // 检查 90_code_reality 根包和 Reversed 标记，以及 80_gap_views 包排序和几何体检
    let rev_root = doc
        .packages
        .iter()
        .find(|p| p.name == "90_code_reality")
        .expect("应生成 90_code_reality 根包");
    assert_eq!(rev_root.layer, Some(ModelLayer::Reversed));

    let gap_pkg_idx = doc
        .packages
        .iter()
        .position(|p| p.name == "80_gap_views")
        .expect("双空间合并后应生成 80_gap_views 包");
    let rev_pkg_idx = doc
        .packages
        .iter()
        .position(|p| p.name == "90_code_reality")
        .unwrap();
    let design_pkg_idx = doc
        .packages
        .iter()
        .position(|p| p.id == "pkg_design_domain")
        .unwrap();
    assert!(design_pkg_idx < gap_pkg_idx && gap_pkg_idx < rev_pkg_idx);

    let gap_pkg_id = doc.packages[gap_pkg_idx].id.clone();
    let gap_diags: Vec<&DiagramDocument> = doc
        .diagrams
        .values()
        .filter(|d| d.owner_package_id.as_deref() == Some(gap_pkg_id.as_str()))
        .collect();
    assert!(gap_diags
        .iter()
        .any(|d| d.name == "L0_设计与代码全景对照图" && d.level == DiagramLevel::L0));
    assert!(gap_diags
        .iter()
        .any(|d| d.name.contains("设计代码对照图") && d.level == DiagramLevel::L1));
    assert!(gap_diags
        .iter()
        .any(|d| d.name.starts_with("L1_全部待开发设计缺口清单图") && d.level == DiagramLevel::L1));
    assert!(gap_diags.iter().all(|d| !d.agent_added));
    assert!(!doc
        .elements
        .values()
        .any(|e| e.package_id.is_none()));
    assert!(!doc
        .diagrams
        .values()
        .filter(|d| d.owner_package_id.as_deref() == Some(rev_root.id.as_str())
            || doc.packages.iter().any(|p| p.id == d.owner_package_id.as_deref().unwrap_or("") && p.layer == Some(ModelLayer::Reversed)))
        .any(|d| d.agent_added));

    for diag in &gap_diags {
        let audit = audit_diagram_geometry(diag, &doc.elements);
        assert_eq!(audit.node_overlaps, 0, "差距图 {} 重叠", diag.name);
        assert_eq!(audit.edge_node_pierces, 0, "差距图 {} 穿模", diag.name);
        assert!(audit.edge_crossings <= 2, "差距图 {} 交叉 > 2: {audit:?}", diag.name);
    }

    // 验证汇总导航节点被静态规则豁免，不报 DES-ORPHAN-01 / UML-INT-02 / DFD-BAL-01
    let dual_issues = validate_rules(&doc);
    let summary_ids: std::collections::HashSet<&str> = doc
        .elements
        .values()
        .filter(|e| e.tags.get("gap_summary_node").is_some_and(|v| v == "true"))
        .map(|e| e.id.as_str())
        .collect();
    assert!(!summary_ids.is_empty());
    assert!(!dual_issues.iter().any(|i| {
        i.element_id
            .as_deref()
            .is_some_and(|eid| summary_ids.contains(eid))
            && matches!(
                i.code.as_str(),
                "DES-ORPHAN-01" | "UML-INT-02" | "DFD-BAL-01"
            )
    }));

    // 再次调用 auto_bridge 应幂等返回 0
    assert_eq!(auto_bridge_design_and_reversed(&mut doc), 0);

    // 验证架构差距分析
    let gap1 = compute_architecture_gap(&doc);
    assert!(gap1.summary.has_reversed_layer);
    assert_eq!(gap1.summary.design_codable_total, 4);
    assert_eq!(gap1.summary.design_realized_count, 3);
    assert_eq!(gap1.summary.design_unimplemented_count, 1);
    assert_eq!(gap1.unimplemented_designs[0].name, "FutureBillingEngine");
    assert_eq!(gap1.contract_drifts.len(), 1);
    assert_eq!(gap1.contract_drifts[0].design_name, "IOrderPort");
    assert!(gap1.contract_drifts[0]
        .missing_in_code
        .contains(&"method:missingMethod()".to_string()));
    assert!(gap1
        .shadow_subdomains
        .iter()
        .any(|s| s.subdomain == "device"));
    assert!(gap1
        .shadow_code_items
        .iter()
        .any(|s| s.name == "DeviceController"));

    // 验证追溯穿透：FR-01 Landed, FR-02 Unimplemented
    let trace = compute_traceability(&doc);
    let fr01 = trace.rows.iter().find(|r| r.code == "FR-01").unwrap();
    let fr02 = trace.rows.iter().find(|r| r.code == "FR-02").unwrap();
    assert_eq!(fr01.code_status, CodeLandingStatus::Landed);
    assert!(!fr01.code_elements.is_empty());
    assert!(fr01
        .model_db_elements
        .iter()
        .all(|e| e.element_id.starts_with("el_des_")));
    assert_eq!(fr02.code_status, CodeLandingStatus::Unimplemented);
    assert_eq!(trace.metrics.code_landed_requirements, 1);

    // 2. 人工富化逆向元素 & 幂等刷新保留测试
    let device_ctrl_id = doc
        .elements
        .values()
        .find(|e| e.name == "DeviceController")
        .unwrap()
        .id
        .clone();
    {
        let dev = doc.elements.get_mut(&device_ctrl_id).unwrap();
        dev.logical_name = Some("自定义设备接入控制器".into());
        dev.tags.insert("semantic_source".into(), "enriched".into());
        dev.requirement_ids.push("req_sos".into());
    }
    let alert_svc_id = doc
        .elements
        .values()
        .find(|e| e.name == "AlertService")
        .unwrap()
        .id
        .clone();
    doc.elements
        .get_mut("el_des_future")
        .unwrap()
        .realized_by_ids
        .push(alert_svc_id.clone());

    let _report2 = reverse_java_sql_into_project(&mut doc, &src_dir, &opts).unwrap();
    doc.validate_invariants().unwrap();
    let refreshed_dev = doc
        .elements
        .values()
        .find(|e| e.name == "DeviceController")
        .unwrap();
    assert_eq!(
        refreshed_dev.logical_name.as_deref(),
        Some("自定义设备接入控制器")
    );
    assert_eq!(
        refreshed_dev.tags.get("semantic_source").map(String::as_str),
        Some("enriched")
    );
    assert_eq!(refreshed_dev.requirement_ids, vec!["req_sos".to_string()]);
    assert!(!doc.elements["el_des_future"].realized_by_ids.is_empty());

    // 3. 测试野生代码一键纳管与原子回滚
    let dev_tbl_id = doc
        .elements
        .values()
        .find(|e| e.kind == SemanticKind::Table && e.name == "device_info")
        .unwrap()
        .id
        .clone();
    let before_shadow_count = compute_architecture_gap(&doc).summary.reversed_shadow_count;
    let (promoted_cnt, jrn_id) =
        promote_shadow_elements_to_design(&mut doc, &[dev_tbl_id.clone()], None, true).unwrap();
    assert_eq!(promoted_cnt, 1);
    let jrn = jrn_id.expect("纳管应产生回滚日志");
    assert!(doc
        .packages
        .iter()
        .any(|p| p.name == "08_promoted_design" && p.layer == Some(ModelLayer::Design)));
    assert!(doc.requirements.values().any(|r| r.code == "REQ-ASIS-001"));
    assert_eq!(
        compute_architecture_gap(&doc).summary.reversed_shadow_count,
        before_shadow_count - 1
    );

    rollback_journal_in_memory(&mut doc, Some(&jrn)).unwrap();
    doc.validate_invariants().unwrap();
    assert!(!doc.requirements.values().any(|r| r.code == "REQ-ASIS-001"));
    assert_eq!(
        compute_architecture_gap(&doc).summary.reversed_shadow_count,
        before_shadow_count
    );
}

#[test]
fn gap_visual_diagrams_sharding_idempotency_and_cleanup() {
    let mut doc = ProjectDocument::new("proj-gv", "GapVisualTest", "差距图分片与清理测试");
    doc.packages.push(PackageNode {
        id: "pkg_des".into(),
        name: "domain_model".into(),
        logical_name: Some("领域模型".into()),
        parent_id: None,
        language: Some("java".into()),
        module_root: None,
        layer: Some(ModelLayer::Design),
    });
    doc.packages.push(PackageNode {
        id: "pkg_rev".into(),
        name: "90_code_reality".into(),
        logical_name: Some("90_代码现状逆向".into()),
        parent_id: None,
        language: Some("java".into()),
        module_root: None,
        layer: Some(ModelLayer::Reversed),
    });
    doc.packages.push(PackageNode {
        id: "pkg_rev_alert".into(),
        name: "alert".into(),
        logical_name: Some("风险告警域".into()),
        parent_id: Some("pkg_rev".into()),
        language: Some("java".into()),
        module_root: None,
        layer: Some(ModelLayer::Reversed),
    });

    // 无逆向元素时仅包标记也触发重建，先验证有逆向元素时的多分片（6 个桥接元素 + 10 个未编码元素）
    let mut rev_ids = Vec::new();
    for i in 0..6 {
        let rid = format!("el_rev_{i}");
        let mut rel = SemanticElement::minimal(&rid, SemanticKind::Service, format!("AlertSvc{i}"));
        rel.package_id = Some("pkg_rev_alert".into());
        rel.origin = Some(ModelLayer::Reversed);
        rel.tags.insert("domain".into(), "alert".into());
        doc.elements.insert(rid.clone(), rel);
        rev_ids.push(rid);
    }
    for i in 0..6 {
        let did = format!("el_des_ok_{i}");
        let mut del = SemanticElement::minimal(&did, SemanticKind::Service, format!("CareAlert{i}"));
        del.logical_name = Some(format!("照护告警服务{i}"));
        del.package_id = Some("pkg_des".into());
        del.origin = Some(ModelLayer::Design);
        del.realized_by_ids.push(rev_ids[i].clone());
        // 让第 1 个设计元素额外跨连第 2 个逆向元素，验证共享与扇出路由
        if i == 0 {
            del.realized_by_ids.push(rev_ids[1].clone());
        }
        doc.elements.insert(did, del);
    }
    for i in 0..10 {
        let uid = format!("el_des_gap_{i}");
        let mut uel = SemanticElement::minimal(&uid, SemanticKind::Class, format!("FutureGap{i}"));
        uel.logical_name = Some(format!("待落地模块{i}"));
        uel.package_id = Some("pkg_des".into());
        uel.origin = Some(ModelLayer::Design);
        doc.elements.insert(uid, uel);
    }

    // 额外注入一个挂载在图表上的无 package_id 孤儿伪状态，验证自动补齐归属
    let mut state_diag = DiagramDocument::empty(
        "diag_rev_sm_test",
        DiagramKind::StateMachine,
        "L2_alert_AlertState_状态机图",
        DiagramLevel::L2,
    );
    state_diag.owner_package_id = Some("pkg_rev_alert".into());
    let mut orphan_init = SemanticElement::minimal("el_orphan_init", SemanticKind::InitialState, "Start");
    orphan_init.origin = Some(ModelLayer::Reversed);
    doc.elements.insert("el_orphan_init".into(), orphan_init);
    state_diag.nodes.push(NodePresentation::for_element(
        "node_orphan_init",
        "el_orphan_init",
        "initial_state",
        40.0,
        40.0,
    ));
    doc.diagrams.insert(state_diag.id.clone(), state_diag);

    let ids1 = rebuild_gap_visual_diagrams(&mut doc);
    doc.validate_invariants().unwrap();
    assert_eq!(
        doc.elements["el_orphan_init"].package_id.as_deref(),
        Some("pkg_rev_alert")
    );
    assert!(!doc.elements.values().any(|e| e.package_id.is_none()));
    // L0(1) + 安全感知板块对照图(2: 4+2) + 领域模型未实现分片(2: 6+4) + 全部待开发缺口清单图(2: 8+2) = 7 张图
    assert_eq!(ids1.len(), 7);
    assert!(doc
        .diagrams
        .values()
        .any(|d| d.name == "L1_安全感知与风险告警_设计代码对照图 (分片1)"));
    assert!(doc
        .diagrams
        .values()
        .any(|d| d.name == "L1_安全感知与风险告警_设计代码对照图 (分片2)"));
    assert!(doc
        .diagrams
        .values()
        .any(|d| d.name == "L1_领域模型_设计代码对照图 (分片1)"));
    assert!(doc
        .diagrams
        .values()
        .any(|d| d.name == "L1_领域模型_设计代码对照图 (分片2)"));
    assert!(doc
        .diagrams
        .values()
        .any(|d| d.name == "L1_全部待开发设计缺口清单图 (分片1)"));
    assert!(doc
        .diagrams
        .values()
        .any(|d| d.name == "L1_全部待开发设计缺口清单图 (分片2)"));

    let l0_diag = doc
        .diagrams
        .values()
        .find(|d| d.name == "L0_设计与代码全景对照图")
        .unwrap();
    assert!(!l0_diag.agent_added);
    assert_eq!(
        audit_diagram_geometry(l0_diag, &doc.elements).edge_crossings,
        0,
        "L0 全景图必须 0 交叉"
    );

    for id in &ids1 {
        let diag = &doc.diagrams[id];
        assert!(!diag.agent_added);
        let audit = audit_diagram_geometry(diag, &doc.elements);
        assert_eq!(audit.node_overlaps, 0);
        assert_eq!(audit.edge_node_pierces, 0);
        assert!(audit.edge_crossings <= 2);
    }

    // 把一张差距图加入 open_diagram_ids 和 active_diagram_id，验证二次重建能幂等清理
    doc.open_diagram_ids.push(ids1[0].clone());
    doc.active_diagram_id = Some(ids1[0].clone());
    let ids2 = rebuild_gap_visual_diagrams(&mut doc);
    doc.validate_invariants().unwrap();
    assert_eq!(ids2.len(), 7);
    assert!(!doc.diagrams.contains_key(&ids1[0]));
    assert!(!doc.open_diagram_ids.contains(&ids1[0]));
    assert!(doc.active_diagram_id.is_none());

    // 移除全部逆向层后调用 rebuild_gap_visual_diagrams 应彻底清理返回空列表
    doc.diagrams.remove("diag_rev_sm_test");
    doc.packages.retain(|p| p.layer != Some(ModelLayer::Reversed));
    doc.elements.retain(|_, e| e.origin != Some(ModelLayer::Reversed));
    for el in doc.elements.values_mut() {
        el.realized_by_ids.clear();
    }
    let ids3 = rebuild_gap_visual_diagrams(&mut doc);
    doc.validate_invariants().unwrap();
    assert!(ids3.is_empty());
    assert!(!doc.packages.iter().any(|p| p.name == "80_gap_views"));
    assert!(!doc
        .elements
        .values()
        .any(|e| e.tags.get("gap_summary_node").is_some_and(|v| v == "true")));
}
