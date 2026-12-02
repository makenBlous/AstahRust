//! `AppState` 与 3 套内置演示项目集成测试。
//!
//! 覆盖：
//! - 3 套独立演示项目初始化、`validate_invariants()` 100% 校验及特征状态断言；
//! - 独立多项目会话路径隔离与切换；
//! - 自写 SHA-256 指纹屏蔽与外部 MCP 进程改写后的 `poll_external_changes` 检出；
//! - `move_nodes` 置 `pinned = true` 并落盘，`run_layout(..., true)` 保留其坐标；
//! - `after-sales` 0 图工程调用 `preview_scaffold` & `apply_scaffold` 长出 5+ 张分层图并可 `rollback_journal` 原子回滚回 0 图。

use std::collections::BTreeSet;

use astahrust_app::demo::build_demo_projects;
use astahrust_app::state::{AppState, NodeMoveUpdate};
use astahrust_model::{
    CodeLandingStatus, DiagramKind, DiagramLevel, JournalActor, ModelLayer, OperationDef,
    ParameterDef, RequirementCategory, RequirementPriority, RequirementStatus, SemanticKind,
    TraceabilityConclusion, ValidationSeverity, Visibility,
};
use astahrust_project::{
    apply_batch, is_reversed_element, is_reversed_package, BatchOp, JavaCodeOptions,
    ScaffoldSelection,
};
use tempfile::tempdir;

#[test]
fn demos_pass_invariants_and_expose_expected_scenarios() {
    let demos = build_demo_projects();
    assert_eq!(demos.len(), 3);
    for doc in &demos {
        assert!(
            doc.validate_invariants().is_ok(),
            "演示项目 `{}` 未通过领域引用不变量校验: {:?}",
            doc.id,
            doc.validate_invariants().err()
        );
    }

    let state = AppState::with_demos();
    let wb = state.bootstrap_workbench().expect("bootstrap 失败");
    assert_eq!(wb.sessions.len(), 3);
    assert_eq!(wb.active_session_id, "order-center");

    // 1. 电商订单系统：6 张图、5 段原文、9 条需求，存在孤儿与缺失 OOAD 成员
    assert_eq!(wb.active.project.diagrams.len(), 6);
    assert_eq!(wb.active.project.requirements.len(), 9);
    let src_clauses: usize = wb
        .active
        .project
        .source_documents
        .values()
        .map(|s| s.clauses.len())
        .sum();
    assert_eq!(src_clauses, 5);
    assert!(
        wb.active
            .issues
            .iter()
            .any(|i| i.code == "DES-ORPHAN-01" && i.element_id.as_deref() == Some("el-oc-uc-coupon")),
        "order-center 应包含孤儿用例触发 DES-ORPHAN-01"
    );
    assert!(
        wb.active
            .issues
            .iter()
            .any(|i| i.code == "REQ-OPEN-01"),
        "order-center 应包含待拍板 Assumption 触发 REQ-OPEN-01"
    );
    assert!(
        wb.active
            .issues
            .iter()
            .any(|i| i.code == "SRC-UNMAPPED-01"),
        "order-center 应包含未拆解原文触发 SRC-UNMAPPED-01"
    );
    let fr02_row = wb
        .active
        .traceability
        .rows
        .iter()
        .find(|r| r.code == "FR-02")
        .expect("应包含 FR-02");
    assert_eq!(
        fr02_row.missing_ooad_members.len(),
        2,
        "Order 类应缺 discountAmount 与 apportionDiscount 共 2 项成员"
    );
    assert!(
        wb.active
            .traceability
            .rows
            .iter()
            .any(|r| r.code == "FR-03" && r.conclusion == TraceabilityConclusion::Shallow),
        "FR-03 应为浅层覆盖 Shallow"
    );
    assert!(
        wb.active
            .traceability
            .rows
            .iter()
            .any(|r| r.code == "FR-04" && r.conclusion == TraceabilityConclusion::Uncovered),
        "FR-04 应为未覆盖 Uncovered"
    );

    // 2. 智慧教务系统：3 张图独立切换
    let wb_sa = state.switch_session("smart-academic").expect("切换智慧教务失败");
    assert_eq!(wb_sa.active_session_id, "smart-academic");
    assert_eq!(wb_sa.active.project.diagrams.len(), 3);

    // 3. 售后服务系统：初始 0 图 0 元素，4 原文 + 4 术语 + 6 需求
    let wb_as = state.switch_session("after-sales").expect("切换售后服务失败");
    assert_eq!(wb_as.active.project.diagrams.len(), 0);
    assert_eq!(wb_as.active.project.elements.len(), 0);
    assert_eq!(wb_as.active.project.glossary.len(), 4);
    assert_eq!(wb_as.active.project.requirements.len(), 6);
}

#[test]
fn self_write_is_suppressed_and_external_write_is_detected() {
    let dir = tempdir().expect("创建临时目录失败");
    let proj_a = dir.path().join("alpha.json");
    let proj_b = dir.path().join("beta.json");

    let state = AppState::with_demos();
    let wb_a = state
        .create_project_file(&proj_a.to_string_lossy(), "项目甲", "测试文件监听")
        .expect("创建项目甲失败");
    let sid_a = wb_a.active_session_id.clone();

    let wb_b = state
        .create_project_file(&proj_b.to_string_lossy(), "项目乙", "路径隔离验证")
        .expect("创建项目乙失败");
    let sid_b = wb_b.active_session_id.clone();
    assert_ne!(sid_a, sid_b);

    // 本进程调用 apply_batch 写入项目甲
    let snap_after_self = state
        .apply_batch(
            &sid_a,
            JournalActor::Human,
            "自写创建类",
            vec![BatchOp::UpsertElement {
                ref_id: None,
                id: Some("el-self-1".to_string()),
                kind: astahrust_model::SemanticKind::Class,
                name: "SelfOrder".to_string(),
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
                agent_added: false,
            }],
        )
        .expect("自写 apply_batch 失败");
    assert_eq!(snap_after_self.project.elements.len(), 1);
    assert!(!snap_after_self.external_update);

    // 自写指纹屏蔽：poll_external_changes 不得误报为外部变更
    let self_poll = state.poll_external_changes();
    assert!(
        self_poll.is_empty(),
        "本进程自写后 poll_external_changes 必须返回空，实际: {:?}",
        self_poll.iter().map(|s| &s.session_id).collect::<Vec<_>>()
    );

    // 模拟外部 MCP 进程直接改写 proj_a 文件（为避免同毫秒 mtime 分辨率问题，长度也会明显变化）
    apply_batch(
        &proj_a,
        JournalActor::Agent,
        "MCP 外部新增服务类",
        vec![BatchOp::UpsertElement {
            ref_id: None,
            id: Some("el-ext-2".to_string()),
            kind: astahrust_model::SemanticKind::Service,
            name: "ExternalAgentService".to_string(),
            logical_name: Some("外部服务".to_string()),
            package_id: None,
            code: None,
            stereotypes: vec![],
            description: "由外部 MCP 写入的语义元素".to_string(),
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
        }],
    )
    .expect("外部 apply_batch 失败");

    let ext_updates = state.poll_external_changes();
    assert_eq!(ext_updates.len(), 1, "应准确检出 1 个外部变更会话");
    assert_eq!(ext_updates[0].session_id, sid_a);
    assert!(ext_updates[0].external_update);
    assert!(ext_updates[0].project.elements.contains_key("el-ext-2"));

    // 项目乙必须完全隔离，不受项目甲外部修改影响
    let wb_b_check = state.switch_session(&sid_b).expect("切换乙失败");
    assert!(wb_b_check.active.project.elements.is_empty());

    // 再次轮询不应重复触发
    assert!(state.poll_external_changes().is_empty());
}

#[test]
fn move_nodes_pins_and_survives_preserve_pinned_layout() {
    let dir = tempdir().expect("创建临时目录失败");
    let proj_path = dir.path().join("pin_test.json");

    let state = AppState::with_demos();
    let wb = state
        .save_session_as("order-center", &proj_path.to_string_lossy())
        .expect("另存为失败");
    let sid = wb.active_session_id;

    let snap = state
        .move_nodes(
            &sid,
            "diag-oc-cls-l1",
            vec![NodeMoveUpdate {
                node_id: "nd-oc-cls-ord".to_string(),
                x: 777.0,
                y: 444.0,
            }],
        )
        .expect("move_nodes 失败");

    let moved_node = snap
        .project
        .diagrams
        .get("diag-oc-cls-l1")
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.id == "nd-oc-cls-ord")
        .unwrap();
    assert!(moved_node.pinned);
    assert!((moved_node.x - 777.0).abs() < f64::EPSILON);
    assert!((moved_node.y - 444.0).abs() < f64::EPSILON);

    // 运行 preserve_pinned = true 自动布局后，人工坐标仍应保留
    let after_layout = state
        .run_layout(&sid, "diag-oc-cls-l1", true)
        .expect("run_layout 失败");
    let persisted_node = after_layout
        .project
        .diagrams
        .get("diag-oc-cls-l1")
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.id == "nd-oc-cls-ord")
        .unwrap();
    assert!(persisted_node.pinned);
    assert!((persisted_node.x - 777.0).abs() < f64::EPSILON);
    assert!((persisted_node.y - 444.0).abs() < f64::EPSILON);

    // 验证磁盘确实持久化了该坐标
    let reloaded = astahrust_project::load_project(&proj_path).expect("从磁盘重载失败");
    let disk_node = reloaded
        .diagrams
        .get("diag-oc-cls-l1")
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.id == "nd-oc-cls-ord")
        .unwrap();
    assert!(disk_node.pinned);
    assert!((disk_node.x - 777.0).abs() < f64::EPSILON);
}

#[test]
fn after_sales_scaffold_generates_layered_diagrams_and_rollbacks_atomically() {
    let state = AppState::with_demos();
    let sel = ScaffoldSelection::all();

    // 确认未拍板规则 BR-002 触发准备闸门提示
    let preview = state
        .preview_scaffold("after-sales", sel.clone())
        .expect("preview_scaffold 失败");
    assert!(!preview.gate.ready);
    assert_eq!(preview.gate.open_requirements, 1);

    // 拍板确认 BR-002 后再次预览，准备闸门应绿灯通过
    let confirmed_snap = state
        .apply_batch(
            "after-sales",
            JournalActor::Human,
            "确认 BR-002 运费规则",
            vec![BatchOp::ConfirmRequirement {
                id: "req-as-05".to_string(),
                resolved_note: Some("非质量问题由买家承担运费，运费险自动赔付".to_string()),
            }],
        )
        .expect("ConfirmRequirement 失败");
    assert_eq!(
        confirmed_snap.project.requirements.get("req-as-05").unwrap().status,
        RequirementStatus::Confirmed
    );

    let ready_preview = state
        .preview_scaffold("after-sales", sel.clone())
        .expect("ready preview_scaffold 失败");
    assert!(ready_preview.gate.ready);

    // 执行三阶脚手架生成
    let scaffolded = state
        .apply_scaffold("after-sales", sel)
        .expect("apply_scaffold 失败");
    assert!(
        scaffolded.project.validate_invariants().is_ok(),
        "生成脚手架后应通过全量不变量校验"
    );
    assert!(
        scaffolded.project.diagrams.len() >= 5,
        "应至少生成 5 张关联分层图，实际为 {}",
        scaffolded.project.diagrams.len()
    );

    let levels: BTreeSet<DiagramLevel> = scaffolded
        .project
        .diagrams
        .values()
        .map(|d| d.level)
        .collect();
    assert!(levels.contains(&DiagramLevel::L0));
    assert!(levels.contains(&DiagramLevel::L1));
    assert!(levels.contains(&DiagramLevel::L2));

    // 验证导出的 SVG 与 Mermaid 可正常生成
    let first_diag_id = scaffolded.project.diagrams.keys().next().unwrap().clone();
    let svg = state
        .export_diagram("after-sales", &first_diag_id, "svg")
        .expect("导出 SVG 失败");
    assert!(svg.contains("<svg"));
    let mermaid = state
        .export_diagram("after-sales", &first_diag_id, "mermaid")
        .expect("导出 Mermaid 失败");
    assert!(!mermaid.trim().is_empty());

    // 原子回滚最近一条脚手架事务，应精准回到 0 张图
    let rolled_back = state
        .rollback_journal("after-sales", None)
        .expect("rollback_journal 失败");
    assert_eq!(rolled_back.project.diagrams.len(), 0);
    assert_eq!(rolled_back.project.elements.len(), 0);
}

#[test]
fn plain_text_import_with_auto_draft_updates_session_cleanly() {
    let state = AppState::with_demos();
    let text = "\
# 1. 在线审批\n\
- 员工提交请假申请后，部门经理在 24 小时内完成审批并更新考勤台账。\n\
- 超过 3 天的年假申请必须由总监二次复核。\n";

    let snap = state
        .import_plain_text_as_source("after-sales", "补充审批需求", text, true)
        .expect("导入纯文本需求失败");

    assert_eq!(snap.project.source_documents.len(), 2);
    assert!(snap.project.requirements.len() > 6);
    assert!(snap.project.validate_invariants().is_ok());
}

fn verify_session_exports_and_java_sync(
    state: &AppState,
    sid: &str,
    strict_validation: bool,
    min_diagrams: usize,
) {
    let wb = state
        .switch_session(sid)
        .unwrap_or_else(|e| panic!("切换至会话 `{sid}` 失败: {e}"));
    wb.active
        .project
        .validate_invariants()
        .unwrap_or_else(|e| panic!("会话 `{sid}` 不变量校验失败: {e:?}"));

    if strict_validation {
        let error_issues: Vec<_> = wb
            .active
            .issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Error)
            .collect();
        assert!(
            error_issues.is_empty(),
            "会话 `{sid}` 应零 Error 校验问题，实际: {:?}",
            error_issues
        );

        let design_issues: Vec<_> = wb
            .active
            .issues
            .iter()
            .filter(|i| {
                if i.severity == ValidationSeverity::Info {
                    return false;
                }
                if let Some(did) = i.diagram_id.as_deref() {
                    if let Some(diag) = wb.active.project.diagrams.get(did) {
                        if let Some(pid) = diag.owner_package_id.as_deref() {
                            if let Some(pkg) = wb.active.project.packages.iter().find(|p| p.id == pid) {
                                if is_reversed_package(&wb.active.project, pkg) {
                                    return false;
                                }
                            }
                        }
                    }
                }
                if let Some(eid) = i.element_id.as_deref() {
                    if let Some(el) = wb.active.project.elements.get(eid) {
                        if is_reversed_element(&wb.active.project, el) {
                            return false;
                        }
                    }
                }
                true
            })
            .collect();
        assert!(
            design_issues.is_empty(),
            "会话 `{sid}` 正向设计部分应零 Error/Warning 校验问题，实际: {:?}",
            design_issues
        );
    }

    assert!(
        wb.active.project.diagrams.len() >= min_diagrams,
        "会话 `{sid}` 应至少包含 {min_diagrams} 张图表，实际: {}",
        wb.active.project.diagrams.len()
    );

    for (did, diag) in &wb.active.project.diagrams {
        let is_rev_diag = diag
            .owner_package_id
            .as_deref()
            .and_then(|pid| wb.active.project.packages.iter().find(|p| p.id == pid))
            .is_some_and(|pkg| is_reversed_package(&wb.active.project, pkg));
        let svg = state
            .export_diagram(sid, did, "svg")
            .unwrap_or_else(|e| panic!("导出 `{}` SVG 失败: {e}", diag.name));
        assert!(svg.contains("<svg"), "{} SVG 缺少根标签", diag.name);
        let mmd = state
            .export_diagram(sid, did, "mermaid")
            .unwrap_or_else(|e| panic!("导出 `{}` Mermaid 失败: {e}", diag.name));
        assert!(!mmd.trim().is_empty(), "{} Mermaid 为空", diag.name);
        if !is_rev_diag && diag.kind == DiagramKind::Sequence {
            assert!(
                mmd.contains("->>") || mmd.contains("-->>") || mmd.contains("-)"),
                "时序图 `{}` Mermaid 应包含完整消息流，实际:\n{mmd}",
                diag.name
            );
        }
    }

    // 正向导出纯净 Java 代码并用 inspect_code_drift 验证零漂移闭环
    let java_out = tempdir().expect("创建 Java 导出临时目录失败");
    let design_pkg_ids: Vec<String> = wb
        .active
        .project
        .packages
        .iter()
        .filter(|pkg| !is_reversed_package(&wb.active.project, pkg))
        .map(|pkg| pkg.id.clone())
        .collect();
    let java_opts = JavaCodeOptions {
        base_package: Some("com.example.care".to_string()),
        package_ids: design_pkg_ids,
        include_er_entities: false,
        target_diagram_id: None,
    };
    let exported = state
        .export_code(sid, &java_out.path().to_string_lossy(), java_opts.clone())
        .expect("export_code 失败");
    assert!(
        !exported.files.is_empty(),
        "会话 `{sid}` 正向导出 Java 模块应至少生成 1 个 .java 文件"
    );
    let drift = state
        .inspect_code_drift(sid, &java_out.path().to_string_lossy(), java_opts)
        .expect("inspect_code_drift 失败");
    assert!(
        drift.in_sync,
        "会话 `{sid}` 模型与正向导出 Java 模块应处于完全同步状态，实际漂移: added={:?}, missing={:?}, mismatch={:?}",
        drift.added_in_code,
        drift.missing_in_code,
        drift.signature_mismatches
    );
}

#[test]
fn real_project_example_or_demo_exports_and_checks_java_sync() {
    // 无本地实战工程时（如开源克隆态），基于内置 order-center 演示项目完整验证图表导出与 Java 零漂移闭环。
    let demo_state = AppState::with_demos();
    verify_session_exports_and_java_sync(&demo_state, "order-center", false, 6);

    // 若本地存在 examples/ 实战工程，同步验证其正向零告警、全量图表导出与 Java 零漂移闭环。
    let state = AppState::with_demos_and_examples();
    let wb_init = state.bootstrap_workbench().expect("bootstrap 失败");
    if let Some(example_summary) = wb_init.sessions.iter().find(|s| !s.is_demo) {
        verify_session_exports_and_java_sync(&state, &example_summary.session_id, true, 1);
    }
}

#[test]
fn with_demos_and_examples_mounts_demos_and_optional_examples() {
    let state = AppState::with_demos_and_examples();
    let wb = state.bootstrap_workbench().expect("bootstrap 失败");
    let has_local_examples = wb.sessions.iter().any(|s| !s.is_demo);

    if has_local_examples {
        assert!(
            wb.sessions.len() >= 4,
            "存在本地实战工程时应至少包含磁盘工程 + 3 套内置演示项目，实际: {}",
            wb.sessions.len()
        );
        let first = &wb.sessions[0];
        assert!(!first.is_demo, "首项应为磁盘本地实战工程");
        assert!(first.diagram_count > 0, "首项本地实战工程应包含图表");
        assert_eq!(wb.active_session_id, first.session_id, "默认应优先激活首项本地实战工程");

        let wb_example = state
            .switch_session(&first.session_id)
            .expect("切换至本地实战工程失败");
        assert_eq!(wb_example.active.project.diagrams.len(), first.diagram_count);

        // 切换回内置演示项目依然正常隔离
        let wb_demo = state.switch_session("order-center").expect("切换至内置演示失败");
        assert_eq!(wb_demo.active_session_id, "order-center");
        assert!(wb_demo.active.is_demo);
    } else {
        assert_eq!(
            wb.sessions.len(),
            3,
            "开源克隆态无磁盘示例时应挂载 3 套内置演示项目，实际: {}",
            wb.sessions.len()
        );
        assert!(wb.sessions.iter().all(|s| s.is_demo));
        assert_eq!(wb.active_session_id, "order-center", "无磁盘示例时默认激活 order-center");

        let wb_academic = state
            .switch_session("smart-academic")
            .expect("切换至 smart-academic 失败");
        assert_eq!(wb_academic.active_session_id, "smart-academic");
        assert!(wb_academic.active.is_demo);
    }
}

#[test]
fn reverse_session_codebase_merges_idempotently_and_computes_gap_and_promotion() {
    let dir = tempdir().expect("创建临时目录失败");
    let proj_path = dir.path().join("dual-space-demo.json");
    let java_dir = dir.path().join("src/main/java/com/demo/order");
    let sql_dir = dir.path().join("src/main/resources/db/migration");
    std::fs::create_dir_all(&java_dir).expect("创建 Java 目录失败");
    std::fs::create_dir_all(&sql_dir).expect("创建 SQL 目录失败");

    std::fs::write(
        sql_dir.join("V1__init_orders.sql"),
        "CREATE TABLE t_orders (\n  id BIGINT PRIMARY KEY,\n  order_no VARCHAR(64) NOT NULL,\n  total_amount DECIMAL(12,2) NOT NULL\n);\n",
    )
    .expect("写入 SQL 失败");

    std::fs::write(
        java_dir.join("OrderEntity.java"),
        "package com.demo.order;\nimport com.baomidou.mybatisplus.annotation.TableName;\n/** 订单主实体 */\n@TableName(\"t_orders\")\npublic class OrderEntity {\n  private Long id;\n  private String orderNo;\n  private java.math.BigDecimal totalAmount;\n}\n",
    )
    .expect("写入 OrderEntity.java 失败");

    std::fs::write(
        java_dir.join("OrderService.java"),
        "package com.demo.order;\n/** 订单应用服务 */\npublic class OrderService {\n  private final OrderEntity sample = null;\n  public OrderEntity createOrder(String orderNo) { return null; }\n}\n",
    )
    .expect("写入 OrderService.java 失败");

    std::fs::write(
        java_dir.join("OrderController.java"),
        "package com.demo.order;\n/** 订单入口控制器 */\n@RestController\n@RequestMapping(\"/api/orders\")\npublic class OrderController {\n  private final OrderService orderService;\n  @PostMapping(\"/create\")\n  public OrderEntity submit(String orderNo) { return orderService.createOrder(orderNo); }\n}\n",
    )
    .expect("写入 OrderController.java 失败");

    let state = AppState::with_demos();
    let wb_init = state
        .create_project_file(&proj_path.to_string_lossy(), "DualSpaceOrder", "双空间验证工程")
        .expect("创建初始项目失败");
    let sid = wb_init.active_session_id.clone();
    let initial_session_count = wb_init.sessions.len();

    // 预置正向设计空间：2 条需求 + 2 个设计服务（OrderService 已实现但缺方法 cancelOrder；CouponService 未编码）+ 1 张正向类图
    let design_snap = state
        .apply_batch(
            &sid,
            JournalActor::Human,
            "预置正向设计模型",
            vec![
                BatchOp::UpsertPackage {
                    ref_id: Some("$pkg_des".to_string()),
                    id: Some("pkg-design-order".to_string()),
                    name: "01_domain".to_string(),
                    logical_name: Some("订单领域正向设计".to_string()),
                    parent_id: None,
                    language: Some("java".to_string()),
                    module_root: None,
                    layer: Some(ModelLayer::Design),
                },
                BatchOp::UpsertRequirement {
                    ref_id: None,
                    id: Some("req-fr-01".to_string()),
                    code: "FR-01".to_string(),
                    category: RequirementCategory::Functional,
                    priority: RequirementPriority::P0,
                    status: RequirementStatus::Confirmed,
                    title: "订单创建与取消".to_string(),
                    description: "支持创建并取消订单".to_string(),
                    probe_dimension: None,
                    gap_note: None,
                    source_clause_ids: vec![],
                    acceptance_criteria: vec![],
                    ooad: Default::default(),
                    stakeholder: None,
                },
                BatchOp::UpsertRequirement {
                    ref_id: None,
                    id: Some("req-fr-02".to_string()),
                    code: "FR-02".to_string(),
                    category: RequirementCategory::Functional,
                    priority: RequirementPriority::P1,
                    status: RequirementStatus::Confirmed,
                    title: "优惠券核销".to_string(),
                    description: "核销下单优惠券".to_string(),
                    probe_dimension: None,
                    gap_note: None,
                    source_clause_ids: vec![],
                    acceptance_criteria: vec![],
                    ooad: Default::default(),
                    stakeholder: None,
                },
                BatchOp::UpsertElement {
                    ref_id: None,
                    id: Some("el-design-order-svc".to_string()),
                    kind: SemanticKind::Service,
                    name: "OrderService".to_string(),
                    logical_name: Some("订单服务".to_string()),
                    package_id: Some("pkg-design-order".to_string()),
                    code: None,
                    stereotypes: vec!["service".to_string()],
                    description: "正向设计的订单服务契约".to_string(),
                    attributes: vec![],
                    operations: vec![
                        OperationDef {
                            visibility: Visibility::Public,
                            name: "createOrder".to_string(),
                            logical_name: Some("创建订单".to_string()),
                            params: vec![ParameterDef {
                                name: "orderNo".to_string(),
                                data_type: "String".to_string(),
                            }],
                            return_type: "OrderEntity".to_string(),
                            endpoint: None,
                            preconditions: vec![],
                            postconditions: vec![],
                            requirement_ids: vec!["req-fr-01".to_string()],
                        },
                        OperationDef {
                            visibility: Visibility::Public,
                            name: "cancelOrder".to_string(),
                            logical_name: Some("取消订单".to_string()),
                            params: vec![],
                            return_type: "void".to_string(),
                            endpoint: None,
                            preconditions: vec![],
                            postconditions: vec![],
                            requirement_ids: vec!["req-fr-01".to_string()],
                        },
                    ],
                    columns: vec![],
                    enum_literals: vec![],
                    state_behaviors: None,
                    requirement_ids: vec!["req-fr-01".to_string()],
                    source_path: None,
                    mapped_table_id: None,
                    origin: Some(ModelLayer::Design),
                    realized_by_ids: None,
                    agent_added: false,
                },
                BatchOp::UpsertElement {
                    ref_id: None,
                    id: Some("el-design-coupon-svc".to_string()),
                    kind: SemanticKind::Service,
                    name: "CouponService".to_string(),
                    logical_name: Some("优惠券服务".to_string()),
                    package_id: Some("pkg-design-order".to_string()),
                    code: None,
                    stereotypes: vec!["service".to_string()],
                    description: "尚未编码实现的优惠券服务".to_string(),
                    attributes: vec![],
                    operations: vec![OperationDef {
                        visibility: Visibility::Public,
                        name: "redeemCoupon".to_string(),
                        logical_name: Some("核销优惠券".to_string()),
                        params: vec![],
                        return_type: "void".to_string(),
                        endpoint: None,
                        preconditions: vec![],
                        postconditions: vec![],
                        requirement_ids: vec!["req-fr-02".to_string()],
                    }],
                    columns: vec![],
                    enum_literals: vec![],
                    state_behaviors: None,
                    requirement_ids: vec!["req-fr-02".to_string()],
                    source_path: None,
                    mapped_table_id: None,
                    origin: Some(ModelLayer::Design),
                    realized_by_ids: None,
                    agent_added: false,
                },
                BatchOp::CreateDiagram {
                    ref_id: None,
                    id: Some("diag-design-cls".to_string()),
                    kind: DiagramKind::Class,
                    name: "L1_OrderDesign".to_string(),
                    logical_name: Some("订单正向设计类图".to_string()),
                    level: DiagramLevel::L1,
                    owner_package_id: Some("pkg-design-order".to_string()),
                    owner_element_id: None,
                    parent_diagram_id: None,
                    agent_added: false,
                },
                BatchOp::AddNodePresentation {
                    ref_id: None,
                    id: Some("nd-design-order".to_string()),
                    diagram_id: "diag-design-cls".to_string(),
                    element_id: Some("el-design-order-svc".to_string()),
                    custom_title: None,
                    custom_guard: None,
                    custom_else: None,
                    node_type: "class".to_string(),
                    x: 100.0,
                    y: 100.0,
                    w: Some(220.0),
                    h: Some(120.0),
                    pinned: true,
                    parent_node_id: None,
                    view: None,
                },
            ],
        )
        .expect("预置正向设计失败");
    assert!(!design_snap.gap_report.summary.has_reversed_layer);

    let src_root = dir.path().join("src/main/java");

    // 1. 首次逆向合入当前会话（不新建分裂项目）
    let (snap1, report1) = state
        .reverse_session_codebase(&sid, &src_root, Some(&sql_dir), None, true)
        .expect("reverse_session_codebase 首次合入失败");

    assert_eq!(snap1.session_id, sid, "应合入当前会话而不创建新会话");
    assert!(!snap1.dirty, "磁盘项目合入后应自动落盘");
    assert_eq!(
        state.list_sessions().unwrap().len(),
        initial_session_count,
        "工作台会话数量不应增加"
    );
    assert!(
        snap1.project.diagrams.contains_key("diag-design-cls"),
        "原有正向设计图必须完整保留"
    );
    assert!(
        snap1.project.elements.contains_key("el-design-order-svc")
            && snap1.project.elements.contains_key("el-design-coupon-svc"),
        "原有正向设计元素必须完整保留"
    );
    assert_eq!(report1.scanned_java_files, 3);
    assert_eq!(report1.scanned_sql_files, 1);
    assert!(report1.bridged_design_count >= 1, "应自动桥接 OrderService");
    assert!(snap1.project.validate_invariants().is_ok());

    // 验证四维差距分析结果
    assert!(snap1.gap_report.summary.has_reversed_layer);
    assert_eq!(snap1.gap_report.summary.design_codable_total, 2);
    assert_eq!(snap1.gap_report.summary.design_realized_count, 1);
    assert_eq!(snap1.gap_report.summary.design_unimplemented_count, 1);
    assert!(
        snap1
            .gap_report
            .unimplemented_designs
            .iter()
            .any(|g| g.design_element_id == "el-design-coupon-svc"),
        "CouponService 应被识别为设计未编码缺口"
    );
    assert!(
        snap1.gap_report.contract_drifts.iter().any(|d| {
            d.design_element_id == "el-design-order-svc"
                && d.missing_in_code.iter().any(|m| m.contains("cancelOrder"))
        }),
        "OrderService 应检出 cancelOrder 契约偏离"
    );
    let ctrl_shadow_1 = snap1
        .gap_report
        .shadow_code_items
        .iter()
        .find(|s| s.name == "OrderController")
        .expect("OrderController 应被识别为野生代码");
    assert_eq!(ctrl_shadow_1.name, "OrderController");

    // 验证双空间追溯状态
    let fr01_row = snap1
        .traceability
        .rows
        .iter()
        .find(|r| r.code == "FR-01")
        .unwrap();
    assert_eq!(fr01_row.code_status, CodeLandingStatus::Landed);
    let fr02_row = snap1
        .traceability
        .rows
        .iter()
        .find(|r| r.code == "FR-02")
        .unwrap();
    assert_eq!(fr02_row.code_status, CodeLandingStatus::Unimplemented);

    // 2. 幂等重扫：图表数量、元素数量与桥接关系保持稳定
    let (snap2, _report2) = state
        .reverse_session_codebase(&sid, &src_root, Some(&sql_dir), None, true)
        .expect("reverse_session_codebase 二次幂等重扫失败");
    assert_eq!(snap2.project.diagrams.len(), snap1.project.diagrams.len());
    assert_eq!(snap2.project.elements.len(), snap1.project.elements.len());
    let rev1_names: Vec<&str> = snap1.project.elements["el-design-order-svc"]
        .realized_by_ids
        .iter()
        .map(|id| snap1.project.elements[id].name.as_str())
        .collect();
    let rev2_names: Vec<&str> = snap2.project.elements["el-design-order-svc"]
        .realized_by_ids
        .iter()
        .map(|id| snap2.project.elements[id].name.as_str())
        .collect();
    assert_eq!(rev2_names, rev1_names, "幂等重扫后桥接目标名称与数量应保持一致");

    let ctrl_shadow = snap2
        .gap_report
        .shadow_code_items
        .iter()
        .find(|s| s.name == "OrderController")
        .expect("幂等重扫后 OrderController 仍应位于野生代码列表")
        .clone();

    // 3. 一键纳管野生元素 OrderController 进正向设计，并生成基线需求 REQ-ASIS-001
    let promoted = state
        .promote_session_shadow_to_design(
            &sid,
            vec![ctrl_shadow.reversed_element_id.clone()],
            None,
            true,
        )
        .expect("promote_session_shadow_to_design 失败");
    assert!(
        !promoted
            .gap_report
            .shadow_code_items
            .iter()
            .any(|s| s.reversed_element_id == ctrl_shadow.reversed_element_id),
        "纳管后 OrderController 不应再出现在野生代码列表"
    );
    assert!(
        promoted.project.elements.values().any(|el| {
            el.origin == Some(ModelLayer::Design)
                && el.name == "OrderController"
                && el.realized_by_ids.contains(&ctrl_shadow.reversed_element_id)
        }),
        "正向设计层应出现纳管后的 OrderController 且桥接至原逆向元素"
    );
    assert!(
        promoted
            .project
            .requirements
            .values()
            .any(|r| r.code == "REQ-ASIS-001"),
        "应自动生成 REQ-ASIS-001 需求基线"
    );

    // 4. rollback_journal 整批回滚纳管操作
    let rolled_back = state
        .rollback_journal(&sid, None)
        .expect("rollback_journal 回滚纳管失败");
    assert!(
        rolled_back
            .gap_report
            .shadow_code_items
            .iter()
            .any(|s| s.reversed_element_id == ctrl_shadow.reversed_element_id),
        "回滚后 OrderController 应恢复为野生代码"
    );
    assert!(
        !rolled_back
            .project
            .requirements
            .values()
            .any(|r| r.code == "REQ-ASIS-001"),
        "回滚后 REQ-ASIS-001 应被撤销"
    );

    // 5. 内存演示会话合入逆向层时置 dirty = true
    let (mem_snap, mem_report) = state
        .reverse_session_codebase("order-center", &src_root, None, None, true)
        .expect("内存演示会话合入逆向层失败");
    assert!(mem_snap.dirty);
    assert!(mem_snap.file_path.is_none());
    assert_eq!(mem_report.scanned_java_files, 3);
    assert!(mem_snap.gap_report.summary.has_reversed_layer);
}
