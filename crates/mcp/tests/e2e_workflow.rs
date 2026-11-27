#![recursion_limit = "512"]

use astahrust_mcp::{call_tool, dispatch_line};
use serde_json::{json, Value};

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// 在内存中构造仅包含 `word/document.xml`（Stored 无压缩）的合法 `.docx` 文件。
fn write_minimal_docx(path: &std::path::Path, xml: &[u8]) {
    let name = b"word/document.xml";
    let crc = crc32(xml);
    let size = xml.len() as u32;
    let name_len = name.len() as u16;

    let mut out = Vec::new();
    // Local file header
    out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&name_len.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(xml);

    let cd_offset = out.len() as u32;
    // Central directory header
    out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&name_len.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(name);

    let cd_size = (out.len() as u32) - cd_offset;
    // End of central directory
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    std::fs::write(path, out).unwrap();
}

#[test]
fn e2e_outpatient_appointment_four_stage_loop_and_rollback() {
    let dir = tempfile::tempdir().unwrap();
    let docx_path = dir.path().join("outpatient-appointment.docx");
    let project_path = dir.path().join("outpatient-appointment.json");
    let p = project_path.to_str().unwrap();

    // ------------------------------------------------------------------------
    // 1. 生成动态领域 .docx（医院门诊智能预约挂号与候诊叫号系统）并调用 extract_docx
    // ------------------------------------------------------------------------
    let docx_xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
        <w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>医院门诊智能预约挂号与候诊叫号系统</w:t></w:r></w:p>
            <w:p><w:r><w:t>患者通过门诊终端选择科室排班提交预约挂号，系统锁定号源并支持患者取消预约；若号源不足则返回候补提示。</w:t></w:r></w:p>
            <w:p><w:pPr><w:numPr/></w:pPr><w:r><w:t>退号规则：就诊前两小时内禁止在线退号，需由导诊台人工核验。</w:t></w:r></w:p>
            <w:tbl>
                <w:tr>
                    <w:tc><w:p><w:r><w:t>约束项</w:t></w:r></w:p></w:tc>
                    <w:tc><w:p><w:r><w:t>指标要求</w:t></w:r></w:p></w:tc>
                </w:tr>
                <w:tr>
                    <w:tc><w:p><w:r><w:t>挂号幂等与响应</w:t></w:r></w:p></w:tc>
                    <w:tc><w:p><w:r><w:t>同一患者同日同排班唯一约束，锁号响应时间 &lt; 150ms。</w:t></w:r></w:p></w:tc>
                </w:tr>
            </w:tbl>
        </w:body>
    </w:document>"#;
    write_minimal_docx(&docx_path, docx_xml.as_bytes());

    let extracted = call_tool(
        "extract_docx",
        &json!({ "path": docx_path.to_str().unwrap() }),
    )
    .unwrap();
    let markdown = extracted["markdown"].as_str().unwrap();
    assert!(markdown.contains("# 医院门诊智能预约挂号与候诊叫号系统"));
    assert!(markdown.contains("| 约束项 | 指标要求 |"));
    let sections = extracted["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 1);
    let raw_clauses = extracted["clauses"].as_array().unwrap();
    assert!(raw_clauses.len() >= 5, "应提取标题、段落、列表与表格行");
    assert_eq!(raw_clauses[0]["code"], "SRC-01");

    // 构造存入 SourceDocument 的条款：标题与表头标为 ignored = true，三条有效条款标为 ignored = false
    let mut stored_clauses = Vec::new();
    let mut active_clause_ids = Vec::new();
    for (idx, c) in raw_clauses.iter().enumerate() {
        let cid = format!("cl-{}", idx + 1);
        let kind = c["kind"].as_str().unwrap();
        let text = c["text"].as_str().unwrap();
        let is_header = kind == "heading" || (kind == "table_row" && text.contains("约束项"));
        if !is_header {
            active_clause_ids.push(cid.clone());
        }
        stored_clauses.push(json!({
            "id": cid,
            "code": c["code"],
            "kind": kind,
            "section": c["section"],
            "text": text,
            "ignored": is_header,
            "annotations": c["annotations"],
        }));
    }
    assert_eq!(active_clause_ids.len(), 3);

    // ------------------------------------------------------------------------
    // 2. 通过 dispatch_line 调用 create_project 初始化 V2 工程
    // ------------------------------------------------------------------------
    let create_req = json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": {
            "name": "create_project",
            "arguments": {
                "path": p,
                "name": "医院门诊智能预约挂号与候诊叫号系统",
                "description": "E2E 全链路验收项目"
            }
        }
    });
    let create_resp: Value =
        serde_json::from_str(&dispatch_line(&create_req.to_string()).unwrap()).unwrap();
    assert_eq!(create_resp["result"]["isError"], false);
    assert_eq!(
        create_resp["result"]["structuredContent"]["schema_version"],
        2
    );

    // ------------------------------------------------------------------------
    // 3. 写入 SourceDocument、GlossaryTerm（含禁用同义词）与 1:N 拆解 FR / BR(Assumption) / NFR
    // ------------------------------------------------------------------------
    let baseline = call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "录入原文切片、领域术语与 1:N 结构化需求",
            "ops": [
                {
                    "op": "upsert_source_document",
                    "ref_id": "$src",
                    "title": "门诊需求说明书",
                    "format": "docx",
                    "raw_path": docx_path.to_str().unwrap(),
                    "imported_at": "2026-11-27T18:00:00Z",
                    "clauses": stored_clauses
                },
                {
                    "op": "upsert_glossary_term",
                    "ref_id": "$gls_patient",
                    "term_zh": "患者",
                    "term_en": "Patient",
                    "definition": "在门诊系统实名建档的就诊人",
                    "forbidden_synonyms": ["抢号用户", "顾客"]
                },
                {
                    "op": "upsert_glossary_term",
                    "ref_id": "$gls_appt",
                    "term_zh": "预约单",
                    "term_en": "Appointment",
                    "definition": "锁定指定科室排班号源的就诊凭证",
                    "forbidden_synonyms": ["抢号单", "排队票据"]
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$req_fr",
                    "code": "FR-01",
                    "category": "functional",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "在线预约挂号与退号",
                    "description": "患者选择科室排班锁号生成预约单，并可取消预约释放号源。",
                    "source_clause_ids": [active_clause_ids[0]],
                    "acceptance_criteria": [
                        {
                            "id": "$ac_fr1",
                            "code": "AC-01",
                            "description": "号源充足时锁号生成待就诊预约单，无号时返回候补提示",
                            "verified_by_element_ids": [],
                            "verified_by_relation_ids": []
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "患者", "target": "Patient", "kind": "actor" },
                            { "term": "预约单", "target": "Appointment", "kind": "class" },
                            { "term": "科室排班", "target": "ClinicSchedule", "kind": "class" }
                        ],
                        "behaviors": [
                            {
                                "term": "取消预约",
                                "member_dsl": "+ cancelSlot(reason: String): void",
                                "member_name": "cancelSlot",
                                "kind": "method"
                            }
                        ],
                        "attributes": [
                            {
                                "term": "预约状态",
                                "member_dsl": "- status: AppointmentStatus",
                                "member_name": "status",
                                "kind": "attribute"
                            }
                        ],
                        "metrics": []
                    },
                    "stakeholder": "门诊患者"
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$req_br",
                    "code": "BR-01",
                    "category": "business_rule",
                    "priority": "P0",
                    "status": "assumption",
                    "title": "就诊前两小时退号冻结守卫",
                    "description": "距就诊时段不足两小时禁止在线取消预约，需导诊台人工核验。",
                    "probe_dimension": "状态生命周期闭环",
                    "gap_note": "假设超时退号冻结由预约单状态守卫拦截并记录核验原因",
                    "source_clause_ids": [active_clause_ids[1]],
                    "acceptance_criteria": [
                        {
                            "id": "$ac_br1",
                            "code": "AC-02",
                            "description": "待就诊状态满足距就诊>=2小时守卫方可执行取消转移",
                            "verified_by_element_ids": [],
                            "verified_by_relation_ids": []
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "预约单", "target": "Appointment", "kind": "class" }
                        ],
                        "behaviors": [],
                        "attributes": [],
                        "metrics": []
                    }
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$req_nfr",
                    "code": "NFR-01",
                    "category": "non_functional",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "挂号并发幂等与锁号性能",
                    "description": "同一患者同日同排班唯一约束，锁号响应 < 150ms。",
                    "source_clause_ids": [active_clause_ids[2]],
                    "acceptance_criteria": [
                        {
                            "id": "$ac_nfr1",
                            "code": "AC-03",
                            "description": "物理预约表建立唯一幂等键防止重复挂号",
                            "verified_by_element_ids": [],
                            "verified_by_relation_ids": []
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "预约物理表", "target": "appointments", "kind": "table" }
                        ],
                        "behaviors": [],
                        "attributes": [],
                        "metrics": [
                            { "label": "锁号响应时间", "value": "< 150ms" }
                        ]
                    }
                }
            ]
        }),
    )
    .unwrap();

    let fr_id = baseline["created_ids"]["$req_fr"].as_str().unwrap().to_string();
    let br_id = baseline["created_ids"]["$req_br"].as_str().unwrap().to_string();
    let nfr_id = baseline["created_ids"]["$req_nfr"].as_str().unwrap().to_string();
    let ac_fr1 = baseline["created_ids"]["$ac_fr1"].as_str().unwrap().to_string();
    let ac_br1 = baseline["created_ids"]["$ac_br1"].as_str().unwrap().to_string();
    let ac_nfr1 = baseline["created_ids"]["$ac_nfr1"].as_str().unwrap().to_string();

    // ------------------------------------------------------------------------
    // 4. 校验基线阶段必定命中 REQ-OPEN-01 与 REQ-UNCOV-01
    // ------------------------------------------------------------------------
    let val_initial = call_tool("validate_project", &json!({ "path": p })).unwrap();
    let initial_codes: Vec<&str> = val_initial["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["code"].as_str().unwrap())
        .collect();
    assert!(initial_codes.contains(&"REQ-OPEN-01"), "{initial_codes:?}");
    assert!(initial_codes.contains(&"REQ-UNCOV-01"), "{initial_codes:?}");
    assert!(initial_codes.contains(&"REQ-AC-03"), "{initial_codes:?}");

    // ------------------------------------------------------------------------
    // 5. 拍板转正 BR-01，并按 L0 -> L1 -> L2 三阶渐进建模
    //    故意先不在 Appointment 上写 cancelSlot()，随后用 provision_ooad_member 补齐
    // ------------------------------------------------------------------------
    let model_res = call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "拍板确认 BR-01 并构建 L0 用例、L1 类图与时序、L2 状态机与物理 ER",
            "ops": [
                {
                    "op": "confirm_requirement",
                    "id": br_id,
                    "resolved_note": "已确认：就诊前2小时由 Appointment 状态守卫校验拦截"
                },
                // 多级包命名空间
                { "op": "upsert_package", "ref_id": "$pkg_root", "name": "outpatient" },
                { "op": "upsert_package", "ref_id": "$pkg_l0", "name": "usecases", "parent_id": "$pkg_root" },
                { "op": "upsert_package", "ref_id": "$pkg_l1", "name": "domain", "parent_id": "$pkg_root" },
                { "op": "upsert_package", "ref_id": "$pkg_l2", "name": "persistence", "parent_id": "$pkg_root" },

                // -------- 第 1 阶 L0：用例图边界 --------
                {
                    "op": "upsert_element",
                    "ref_id": "$el_actor",
                    "kind": "actor",
                    "name": "患者",
                    "package_id": "$pkg_l0",
                    "requirement_ids": [fr_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_uc_book",
                    "kind": "use_case",
                    "name": "在线预约挂号",
                    "package_id": "$pkg_l0",
                    "requirement_ids": [fr_id, br_id]
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_actor_uc",
                    "kind": "association",
                    "name": "发起",
                    "source_id": "$el_actor",
                    "target_id": "$el_uc_book"
                },
                {
                    "op": "create_diagram",
                    "ref_id": "$diag_l0_uc",
                    "kind": "use-case",
                    "name": "L0_门诊预约用例视图",
                    "level": "L0",
                    "owner_package_id": "$pkg_l0"
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_l0_actor",
                    "diagram_id": "$diag_l0_uc",
                    "element_id": "$el_actor",
                    "node_type": "actor",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_l0_uc",
                    "diagram_id": "$diag_l0_uc",
                    "element_id": "$el_uc_book",
                    "node_type": "use_case",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l0_uc",
                    "relation_id": "$rel_actor_uc",
                    "kind": "association",
                    "source_node_id": "$n_l0_actor",
                    "target_node_id": "$n_l0_uc",
                    "label": "发起"
                },

                // -------- 第 2 阶 L1：领域类图（含结构化属性/接口实现）--------
                {
                    "op": "upsert_element",
                    "ref_id": "$el_iface_notifier",
                    "kind": "interface",
                    "name": "INotificationGateway",
                    "package_id": "$pkg_l1",
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "notifyPatient",
                            "params": [{ "name": "appointmentId", "data_type": "String" }],
                            "return_type": "void"
                        }
                    ],
                    "requirement_ids": [fr_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_sms_notifier",
                    "kind": "service",
                    "name": "SmsNotificationService",
                    "package_id": "$pkg_l1",
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "notifyPatient",
                            "params": [{ "name": "appointmentId", "data_type": "String" }],
                            "return_type": "void"
                        }
                    ],
                    "requirement_ids": [fr_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_cls_appt",
                    "kind": "class",
                    "name": "Appointment",
                    "logical_name": "预约单",
                    "package_id": "$pkg_l1",
                    "attributes": [
                        { "visibility": "private", "name": "id", "data_type": "Long" },
                        { "visibility": "private", "name": "status", "data_type": "AppointmentStatus" }
                    ],
                    // 故意留空 cancelSlot()，后续由 provision_ooad_member 补建
                    "operations": [],
                    "requirement_ids": [fr_id, br_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_cls_sched",
                    "kind": "class",
                    "name": "ClinicSchedule",
                    "logical_name": "科室排班",
                    "package_id": "$pkg_l1",
                    "attributes": [
                        { "visibility": "private", "name": "remainingQuota", "data_type": "Int" }
                    ],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "lockQuota",
                            "params": [{ "name": "patientId", "data_type": "Long" }],
                            "return_type": "Boolean"
                        }
                    ],
                    "requirement_ids": [fr_id, nfr_id]
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_realize_notifier",
                    "kind": "realization",
                    "name": "implements",
                    "source_id": "$el_sms_notifier",
                    "target_id": "$el_iface_notifier"
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_appt_sched",
                    "kind": "association",
                    "name": "占用号源",
                    "source_id": "$el_cls_appt",
                    "target_id": "$el_cls_sched",
                    "source_end": { "multiplicity": "0..*" },
                    "target_end": { "multiplicity": "1" }
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_appt_notify",
                    "kind": "dependency",
                    "name": "触发通知",
                    "source_id": "$el_cls_appt",
                    "target_id": "$el_iface_notifier"
                },
                {
                    "op": "create_diagram",
                    "ref_id": "$diag_l1_cls",
                    "kind": "class",
                    "name": "L1_门诊核心领域类图",
                    "level": "L1",
                    "owner_package_id": "$pkg_l1",
                    "parent_diagram_id": "$diag_l0_uc"
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_l1_iface",
                    "diagram_id": "$diag_l1_cls",
                    "element_id": "$el_iface_notifier",
                    "node_type": "interface",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_l1_sms",
                    "diagram_id": "$diag_l1_cls",
                    "element_id": "$el_sms_notifier",
                    "node_type": "service",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_l1_appt",
                    "diagram_id": "$diag_l1_cls",
                    "element_id": "$el_cls_appt",
                    "node_type": "class",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_l1_sched",
                    "diagram_id": "$diag_l1_cls",
                    "element_id": "$el_cls_sched",
                    "node_type": "class",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l1_cls",
                    "relation_id": "$rel_realize_notifier",
                    "kind": "realization",
                    "source_node_id": "$n_l1_sms",
                    "target_node_id": "$n_l1_iface",
                    "label": "implements"
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l1_cls",
                    "relation_id": "$rel_appt_sched",
                    "kind": "association",
                    "source_node_id": "$n_l1_appt",
                    "target_node_id": "$n_l1_sched",
                    "label": "占用号源",
                    "source_label": "0..*",
                    "target_label": "1"
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l1_cls",
                    "relation_id": "$rel_appt_notify",
                    "kind": "dependency",
                    "source_node_id": "$n_l1_appt",
                    "target_node_id": "$n_l1_iface",
                    "label": "触发通知"
                },

                // -------- 第 2 阶 L1：挂载在用例下的时序子图（含 alt 组合片段）--------
                {
                    "op": "upsert_element",
                    "ref_id": "$el_ll_booking",
                    "kind": "lifeline",
                    "name": "挂号服务: BookingService",
                    "package_id": "$pkg_l1",
                    "requirement_ids": [fr_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_ll_sched",
                    "kind": "lifeline",
                    "name": "排班引擎: ClinicSchedule",
                    "package_id": "$pkg_l1",
                    "requirement_ids": [fr_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_cf_alt",
                    "kind": "combined_fragment",
                    "name": "alt",
                    "package_id": "$pkg_l1",
                    "requirement_ids": [fr_id]
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_seq_submit",
                    "kind": "sync-message",
                    "name": "submitBooking(scheduleId)",
                    "source_id": "$el_actor",
                    "target_id": "$el_ll_booking"
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_seq_lock",
                    "kind": "sync-message",
                    "name": "lockQuota(patientId)",
                    "source_id": "$el_ll_booking",
                    "target_id": "$el_ll_sched"
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_seq_ret",
                    "kind": "return-message",
                    "name": "appointmentReceipt",
                    "source_id": "$el_ll_booking",
                    "target_id": "$el_actor"
                },
                {
                    "op": "create_diagram",
                    "ref_id": "$diag_l1_seq",
                    "kind": "sequence",
                    "name": "L1_在线预约挂号时序图",
                    "level": "L1",
                    "owner_package_id": "$pkg_l1",
                    "owner_element_id": "$el_uc_book",
                    "parent_diagram_id": "$diag_l0_uc"
                },
                // 跨图复用同一 SemanticElement.id（患者 Actor 在 L0 用例与 L1 时序图共享）
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_seq_actor",
                    "diagram_id": "$diag_l1_seq",
                    "element_id": "$el_actor",
                    "node_type": "actor",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_seq_appt",
                    "diagram_id": "$diag_l1_seq",
                    "element_id": "$el_ll_booking",
                    "node_type": "lifeline",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_seq_sched",
                    "diagram_id": "$diag_l1_seq",
                    "element_id": "$el_ll_sched",
                    "node_type": "lifeline",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_seq_alt",
                    "diagram_id": "$diag_l1_seq",
                    "element_id": "$el_cf_alt",
                    "node_type": "combined_fragment",
                    "custom_guard": "号源充足",
                    "custom_else": "无号返回候补提示",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l1_seq",
                    "relation_id": "$rel_seq_submit",
                    "kind": "sync-message",
                    "source_node_id": "$n_seq_actor",
                    "target_node_id": "$n_seq_appt",
                    "label": "submitBooking(scheduleId)"
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l1_seq",
                    "relation_id": "$rel_seq_lock",
                    "kind": "sync-message",
                    "source_node_id": "$n_seq_appt",
                    "target_node_id": "$n_seq_sched",
                    "label": "lockQuota(patientId)"
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l1_seq",
                    "relation_id": "$rel_seq_ret",
                    "kind": "return-message",
                    "source_node_id": "$n_seq_appt",
                    "target_node_id": "$n_seq_actor",
                    "label": "appointmentReceipt"
                },

                // -------- 第 3 阶 L2：挂载在 Appointment 下的状态机子图 --------
                {
                    "op": "upsert_element",
                    "ref_id": "$el_st_init",
                    "kind": "initial_state",
                    "name": "初始",
                    "package_id": "$pkg_l2"
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_st_waiting",
                    "kind": "state",
                    "name": "待就诊",
                    "package_id": "$pkg_l2",
                    "state_behaviors": { "entry": "锁定排班号源" },
                    "requirement_ids": [fr_id, br_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_st_called",
                    "kind": "state",
                    "name": "已叫号",
                    "package_id": "$pkg_l2",
                    "requirement_ids": [fr_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_st_cancelled",
                    "kind": "state",
                    "name": "已取消",
                    "package_id": "$pkg_l2",
                    "state_behaviors": { "entry": "释放号源并记录退号日志" },
                    "requirement_ids": [br_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_st_final",
                    "kind": "final_state",
                    "name": "结束",
                    "package_id": "$pkg_l2"
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_tr_init",
                    "kind": "transition",
                    "name": "锁号成功",
                    "source_id": "$el_st_init",
                    "target_id": "$el_st_waiting"
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_tr_call",
                    "kind": "transition",
                    "name": "叫号签到",
                    "source_id": "$el_st_waiting",
                    "target_id": "$el_st_called"
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_tr_cancel",
                    "kind": "transition",
                    "name": "取消预约",
                    "guard": "距就诊时间 >= 2h",
                    "effect": "releaseQuota()",
                    "source_id": "$el_st_waiting",
                    "target_id": "$el_st_cancelled"
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_tr_done",
                    "kind": "transition",
                    "name": "就诊结束",
                    "source_id": "$el_st_called",
                    "target_id": "$el_st_final"
                },
                {
                    "op": "create_diagram",
                    "ref_id": "$diag_l2_sm",
                    "kind": "state-machine",
                    "name": "L2_Appointment生命周期状态机",
                    "level": "L2",
                    "owner_package_id": "$pkg_l2",
                    "owner_element_id": "$el_cls_appt",
                    "parent_diagram_id": "$diag_l1_cls"
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_sm_init",
                    "diagram_id": "$diag_l2_sm",
                    "element_id": "$el_st_init",
                    "node_type": "initial_state",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_sm_wait",
                    "diagram_id": "$diag_l2_sm",
                    "element_id": "$el_st_waiting",
                    "node_type": "state",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_sm_call",
                    "diagram_id": "$diag_l2_sm",
                    "element_id": "$el_st_called",
                    "node_type": "state",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_sm_cancel",
                    "diagram_id": "$diag_l2_sm",
                    "element_id": "$el_st_cancelled",
                    "node_type": "state",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_sm_final",
                    "diagram_id": "$diag_l2_sm",
                    "element_id": "$el_st_final",
                    "node_type": "final_state",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l2_sm",
                    "relation_id": "$rel_tr_init",
                    "kind": "transition",
                    "source_node_id": "$n_sm_init",
                    "target_node_id": "$n_sm_wait",
                    "label": "锁号成功"
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l2_sm",
                    "relation_id": "$rel_tr_call",
                    "kind": "transition",
                    "source_node_id": "$n_sm_wait",
                    "target_node_id": "$n_sm_call",
                    "label": "叫号签到"
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l2_sm",
                    "relation_id": "$rel_tr_cancel",
                    "kind": "transition",
                    "source_node_id": "$n_sm_wait",
                    "target_node_id": "$n_sm_cancel",
                    "label": "取消预约 [距就诊时间 >= 2h]"
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l2_sm",
                    "relation_id": "$rel_tr_done",
                    "kind": "transition",
                    "source_node_id": "$n_sm_call",
                    "target_node_id": "$n_sm_final",
                    "label": "就诊结束"
                },

                // -------- 第 3 阶 L2：物理 ER 表（带 PK / FK / UQ）--------
                {
                    "op": "upsert_element",
                    "ref_id": "$el_tbl_sched",
                    "kind": "table",
                    "name": "clinic_schedules",
                    "logical_name": "科室排班表",
                    "package_id": "$pkg_l2",
                    "columns": [
                        {
                            "name": "id",
                            "logical_name": "排班主键",
                            "data_type": "BIGINT",
                            "pk": true,
                            "fk": false,
                            "not_null": true,
                            "unique": true
                        },
                        {
                            "name": "remaining_quota",
                            "logical_name": "剩余号源",
                            "data_type": "INT",
                            "pk": false,
                            "fk": false,
                            "not_null": true,
                            "unique": false
                        }
                    ],
                    "requirement_ids": [fr_id, nfr_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_tbl_appt",
                    "kind": "table",
                    "name": "appointments",
                    "logical_name": "预约单物理表",
                    "package_id": "$pkg_l2",
                    "columns": [
                        {
                            "name": "id",
                            "logical_name": "预约主键",
                            "data_type": "BIGINT",
                            "pk": true,
                            "fk": false,
                            "not_null": true,
                            "unique": true
                        },
                        {
                            "name": "schedule_id",
                            "logical_name": "排班外键",
                            "data_type": "BIGINT",
                            "pk": false,
                            "fk": true,
                            "not_null": true,
                            "unique": false
                        },
                        {
                            "name": "idempotency_key",
                            "logical_name": "患者排班幂等键",
                            "data_type": "VARCHAR(64)",
                            "pk": false,
                            "fk": false,
                            "not_null": true,
                            "unique": true
                        }
                    ],
                    "requirement_ids": [fr_id, br_id, nfr_id]
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_er_fk",
                    "kind": "er-non-identifying",
                    "name": "关联排班",
                    "source_id": "$el_tbl_appt",
                    "target_id": "$el_tbl_sched",
                    "source_end": { "cardinality": "zero-many" },
                    "target_end": { "cardinality": "one" }
                },
                {
                    "op": "create_diagram",
                    "ref_id": "$diag_l2_er",
                    "kind": "entity-relationship",
                    "name": "L2_门诊预约物理ER图",
                    "level": "L2",
                    "owner_package_id": "$pkg_l2",
                    "parent_diagram_id": "$diag_l1_cls"
                },
                {
                    "op": "update_diagram",
                    "id": "$diag_l2_er",
                    "er_display_mode": "physical"
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_er_sched",
                    "diagram_id": "$diag_l2_er",
                    "element_id": "$el_tbl_sched",
                    "node_type": "table",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n_er_appt",
                    "diagram_id": "$diag_l2_er",
                    "element_id": "$el_tbl_appt",
                    "node_type": "table",
                    "x": 0.0,
                    "y": 0.0
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$diag_l2_er",
                    "relation_id": "$rel_er_fk",
                    "kind": "er-non-identifying",
                    "source_node_id": "$n_er_appt",
                    "target_node_id": "$n_er_sched",
                    "label": "关联排班"
                },

                // 更新三条需求的 AC 印证绑定关系
                {
                    "op": "upsert_requirement",
                    "id": fr_id,
                    "code": "FR-01",
                    "category": "functional",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "在线预约挂号与退号",
                    "description": "患者选择科室排班锁号生成预约单，并可取消预约释放号源。",
                    "source_clause_ids": [active_clause_ids[0]],
                    "acceptance_criteria": [
                        {
                            "id": ac_fr1,
                            "code": "AC-01",
                            "description": "号源充足时锁号生成待就诊预约单，无号时返回候补提示",
                            "verified_by_element_ids": ["$el_cf_alt", "$el_cls_appt"],
                            "verified_by_relation_ids": ["$rel_seq_lock"]
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "患者", "target": "Patient", "kind": "actor", "element_id": "$el_actor" },
                            { "term": "预约单", "target": "Appointment", "kind": "class", "element_id": "$el_cls_appt" },
                            { "term": "科室排班", "target": "ClinicSchedule", "kind": "class", "element_id": "$el_cls_sched" }
                        ],
                        "behaviors": [
                            {
                                "term": "取消预约",
                                "member_dsl": "+ cancelSlot(reason: String): void",
                                "target_element_id": "$el_cls_appt",
                                "member_name": "cancelSlot",
                                "kind": "method"
                            }
                        ],
                        "attributes": [
                            {
                                "term": "预约状态",
                                "member_dsl": "- status: AppointmentStatus",
                                "target_element_id": "$el_cls_appt",
                                "member_name": "status",
                                "kind": "attribute"
                            }
                        ],
                        "metrics": []
                    },
                    "stakeholder": "门诊患者"
                },
                {
                    "op": "upsert_requirement",
                    "id": br_id,
                    "code": "BR-01",
                    "category": "business_rule",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "就诊前两小时退号冻结守卫",
                    "description": "距就诊时段不足两小时禁止在线取消预约，需导诊台人工核验。",
                    "probe_dimension": "状态生命周期闭环",
                    "gap_note": "已确认：就诊前2小时由 Appointment 状态守卫校验拦截",
                    "source_clause_ids": [active_clause_ids[1]],
                    "acceptance_criteria": [
                        {
                            "id": ac_br1,
                            "code": "AC-02",
                            "description": "待就诊状态满足距就诊>=2小时守卫方可执行取消转移",
                            "verified_by_element_ids": ["$el_st_waiting"],
                            "verified_by_relation_ids": ["$rel_tr_cancel"]
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "预约单", "target": "Appointment", "kind": "class", "element_id": "$el_cls_appt" }
                        ],
                        "behaviors": [],
                        "attributes": [],
                        "metrics": []
                    }
                },
                {
                    "op": "upsert_requirement",
                    "id": nfr_id,
                    "code": "NFR-01",
                    "category": "non_functional",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "挂号并发幂等与锁号性能",
                    "description": "同一患者同日同排班唯一约束，锁号响应 < 150ms。",
                    "source_clause_ids": [active_clause_ids[2]],
                    "acceptance_criteria": [
                        {
                            "id": ac_nfr1,
                            "code": "AC-03",
                            "description": "物理预约表建立唯一幂等键防止重复挂号",
                            "verified_by_element_ids": ["$el_tbl_appt"],
                            "verified_by_relation_ids": ["$rel_er_fk"]
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "预约物理表", "target": "appointments", "kind": "table", "element_id": "$el_tbl_appt" }
                        ],
                        "behaviors": [],
                        "attributes": [],
                        "metrics": [
                            { "label": "锁号响应时间", "value": "< 150ms" }
                        ]
                    }
                }
            ]
        }),
    )
    .unwrap();

    let appt_id = model_res["created_ids"]["$el_cls_appt"]
        .as_str()
        .unwrap()
        .to_string();
    let diag_l0 = model_res["created_ids"]["$diag_l0_uc"]
        .as_str()
        .unwrap()
        .to_string();
    let diag_l1_cls = model_res["created_ids"]["$diag_l1_cls"]
        .as_str()
        .unwrap()
        .to_string();
    let diag_l1_seq = model_res["created_ids"]["$diag_l1_seq"]
        .as_str()
        .unwrap()
        .to_string();
    let diag_l2_sm = model_res["created_ids"]["$diag_l2_sm"]
        .as_str()
        .unwrap()
        .to_string();
    let diag_l2_er = model_res["created_ids"]["$diag_l2_er"]
        .as_str()
        .unwrap()
        .to_string();
    let n_l1_appt = model_res["created_ids"]["$n_l1_appt"]
        .as_str()
        .unwrap()
        .to_string();

    // 检查补建前 FR-01 的 missing_ooad_members 应精确包含 cancelSlot
    let trace_before =
        call_tool("query_project", &json!({ "path": p, "scope": "traceability" })).unwrap();
    let fr_row_before = trace_before["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["code"] == "FR-01")
        .unwrap();
    assert_eq!(fr_row_before["conclusion"], "shallow");
    assert_eq!(
        fr_row_before["missing_ooad_members"][0]["member_name"],
        "cancelSlot"
    );

    // 单独执行 provision_ooad_member 补齐 Appointment.cancelSlot()
    call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "使用 provision_ooad_member 补齐 Appointment.cancelSlot 方法",
            "ops": [
                {
                    "op": "provision_ooad_member",
                    "requirement_id": fr_id,
                    "target_element_id": appt_id,
                    "kind": "method",
                    "member_dsl": "+ cancelSlot(reason: String): void"
                }
            ]
        }),
    )
    .unwrap();

    // ------------------------------------------------------------------------
    // 6. 自动布局 + pinned 坐标保护验证
    // ------------------------------------------------------------------------
    for diag_id in [&diag_l0, &diag_l1_cls, &diag_l1_seq, &diag_l2_sm, &diag_l2_er] {
        call_tool(
            "auto_layout",
            &json!({ "path": p, "diagram_id": diag_id, "preserve_pinned": true }),
        )
        .unwrap();
    }

    // 模拟人类拖拽：显式置 pinned = true 并设置坐标，记录该事务日志 ID 供后续回滚验证
    let pin_res = call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "人工调整 Appointment 节点坐标并锁定 pinned",
            "ops": [
                {
                    "op": "update_node_presentation",
                    "diagram_id": diag_l1_cls,
                    "node_id": n_l1_appt,
                    "x": 420.0,
                    "y": 210.0,
                    "pinned": true
                }
            ]
        }),
    )
    .unwrap();
    let pin_journal_id = pin_res["journal_id"].as_str().unwrap().to_string();

    call_tool(
        "auto_layout",
        &json!({ "path": p, "diagram_id": diag_l1_cls, "preserve_pinned": true }),
    )
    .unwrap();

    let cls_diag_after_layout = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "diagram", "diagram_id": diag_l1_cls }),
    )
    .unwrap();
    let pinned_node = cls_diag_after_layout["diagram"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == n_l1_appt)
        .unwrap();
    assert_eq!(pinned_node["pinned"], true);
    assert_eq!(pinned_node["x"], 420.0);
    assert_eq!(pinned_node["y"], 210.0);

    // ------------------------------------------------------------------------
    // 7. 终验四重闭环：query_project(scope="traceability") 与 validate_project
    // ------------------------------------------------------------------------
    let trace_final =
        call_tool("query_project", &json!({ "path": p, "scope": "traceability" })).unwrap();
    let metrics = &trace_final["metrics"];
    assert_eq!(metrics["clause_decomposition_rate"], 1.0);
    assert_eq!(metrics["requirement_confirmation_rate"], 1.0);
    assert_eq!(metrics["deep_coverage_rate"], 1.0);
    assert_eq!(metrics["ac_verification_rate"], 1.0);

    let rows = trace_final["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert_eq!(row["conclusion"], "full_loop", "row: {row:?}");
        assert!(
            row["missing_ooad_members"].as_array().unwrap().is_empty(),
            "不应再有缺口成员: {row:?}"
        );
    }

    let val_final = call_tool("validate_project", &json!({ "path": p })).unwrap();
    assert_eq!(val_final["error_count"], 0, "issues: {val_final:?}");
    assert_eq!(val_final["issue_count"], 0, "全部 10 类规则码必须归零: {val_final:?}");

    // ------------------------------------------------------------------------
    // 8. 验证 export_diagram（svg 与 mermaid 输出有效）
    // ------------------------------------------------------------------------
    for (diag_id, expected_mmd_prefix, expected_keyword) in [
        (&diag_l1_cls, "classDiagram", "cancelSlot"),
        (&diag_l1_seq, "sequenceDiagram", "submitBooking"),
        (&diag_l2_sm, "stateDiagram-v2", "待就诊"),
        (&diag_l2_er, "erDiagram", "appointments"),
    ] {
        let svg = call_tool(
            "export_diagram",
            &json!({ "path": p, "diagram_id": diag_id, "format": "svg" }),
        )
        .unwrap();
        let svg_text = svg["content"].as_str().unwrap();
        assert!(svg_text.contains("<svg") && svg_text.contains("</svg>"));

        let mmd = call_tool(
            "export_diagram",
            &json!({ "path": p, "diagram_id": diag_id, "format": "mermaid" }),
        )
        .unwrap();
        let mmd_text = mmd["content"].as_str().unwrap();
        assert!(
            mmd_text.starts_with(expected_mmd_prefix),
            "expected {expected_mmd_prefix}, got:\n{mmd_text}"
        );
        assert!(
            mmd_text.contains(expected_keyword),
            "expected {expected_keyword} in:\n{mmd_text}"
        );
    }

    // ------------------------------------------------------------------------
    // 9. 验证 rollback_journal 回滚坐标修改事务并精准恢复
    // ------------------------------------------------------------------------
    let rb = call_tool(
        "rollback_journal",
        &json!({ "path": p, "journal_id": pin_journal_id }),
    )
    .unwrap();
    assert_eq!(rb["diagram_count"], 5);

    let cls_diag_after_rb = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "diagram", "diagram_id": diag_l1_cls }),
    )
    .unwrap();
    let unpinned_node = cls_diag_after_rb["diagram"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == n_l1_appt)
        .unwrap();
    assert_eq!(unpinned_node["pinned"], false);
}
