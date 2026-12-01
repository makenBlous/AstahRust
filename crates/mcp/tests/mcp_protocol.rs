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

/// 构造仅包含 `word/document.xml`（Stored 无压缩）的最小合法 `.docx` 文件。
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
    out.extend_from_slice(&0u16.to_le_bytes()); // stored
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
fn tools_list_exposes_exact_ten_v2_tools_without_legacy_tools() {
    let init_raw = dispatch_line(
        r#"{"jsonrpc":"2.0","id":"init-1","method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
    )
    .unwrap();
    let init: Value = serde_json::from_str(&init_raw).unwrap();
    assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(init["result"]["capabilities"], json!({ "tools": {} }));
    assert_eq!(init["result"]["serverInfo"]["name"], "astahrust");
    assert_eq!(init["result"]["serverInfo"]["version"], "0.1.0");

    assert!(dispatch_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());

    let resp: Value = serde_json::from_str(
        &dispatch_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap(),
    )
    .unwrap();
    let tools = resp["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "extract_docx",
            "create_project",
            "query_project",
            "apply_batch",
            "auto_layout",
            "validate_project",
            "rollback_journal",
            "export_diagram",
            "export_code",
            "sync_code"
        ]
    );

    let query_tool = tools
        .iter()
        .find(|t| t["name"] == "query_project")
        .unwrap();
    let scopes: Vec<&str> = query_tool["inputSchema"]["properties"]["scope"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(scopes.contains(&"architecture_overview"));
    assert!(scopes.contains(&"context_pack"));
    assert!(scopes.contains(&"enrichment_todo"));
    assert!(scopes.contains(&"gap_analysis"));

    let sync_tool = tools.iter().find(|t| t["name"] == "sync_code").unwrap();
    let sync_modes: Vec<&str> = sync_tool["inputSchema"]["properties"]["mode"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(sync_modes, vec!["check", "apply", "reverse"]);

    for legacy in [
        "add_node",
        "add_edge",
        "set_label",
        "delete_element",
        "open_project",
        "layout_diagram",
        "add_diagram",
    ] {
        assert!(!names.contains(&legacy), "不应再暴露旧工具 {legacy}");
    }
}

#[test]
fn extract_docx_returns_markdown_sections_and_clauses() {
    let dir = tempfile::tempdir().unwrap();
    let docx_path = dir.path().join("spec.docx");
    write_minimal_docx(
        &docx_path,
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>账号管理</w:t></w:r></w:p>
            <w:p><w:r><w:t>系统支持用户账号停用，响应时间 &lt;200ms。</w:t></w:r></w:p>
        </w:body></w:document>"#
            .as_bytes(),
    );

    let extracted = call_tool(
        "extract_docx",
        &json!({ "path": docx_path.to_str().unwrap() }),
    )
    .unwrap();
    assert!(extracted["markdown"]
        .as_str()
        .unwrap()
        .contains("# 账号管理"));
    assert_eq!(extracted["sections"].as_array().unwrap().len(), 1);
    let clauses = extracted["clauses"].as_array().unwrap();
    assert!(clauses.len() >= 2);
    assert_eq!(clauses[0]["code"], "SRC-01");
}

#[test]
fn full_v2_workflow_validation_ooad_provision_layout_export_and_rollback() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("app.json");
    let p = proj.to_str().unwrap();

    // 1. 通过 dispatch_line 创建项目并验证 structuredContent 返回
    let create_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "create_project",
            "arguments": { "path": p, "name": "App", "description": "V2 Test" }
        }
    });
    let create_resp: Value =
        serde_json::from_str(&dispatch_line(&create_req.to_string()).unwrap()).unwrap();
    assert_eq!(create_resp["result"]["isError"], false);
    assert_eq!(create_resp["result"]["structuredContent"]["name"], "App");

    // 2. 写入 SourceDocument（带 ClauseAnnotation）、GlossaryTerm 与 Assumption 需求（未建设计元素）
    let baseline = call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "导入原文、术语表与待拍板需求",
            "ops": [
                {
                    "op": "upsert_source_document",
                    "ref_id": "$src1",
                    "title": "需求原文",
                    "format": "plain_text",
                    "imported_at": "2026-11-27T00:00:00Z",
                    "clauses": [
                        {
                            "id": "cl-1",
                            "code": "SRC-01",
                            "kind": "paragraph",
                            "section": "1",
                            "text": "系统维护用户账号并支持停用",
                            "ignored": false,
                            "annotations": [
                                { "pos": "noun_object", "phrase": "用户账号" },
                                { "pos": "verb_behavior", "phrase": "停用" }
                            ]
                        }
                    ]
                },
                {
                    "op": "upsert_glossary_term",
                    "ref_id": "$g1",
                    "term_zh": "用户",
                    "term_en": "User",
                    "definition": "已注册账号主体",
                    "forbidden_synonyms": ["会员账号"]
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$req1",
                    "code": "FR-01",
                    "category": "functional",
                    "priority": "P0",
                    "status": "assumption",
                    "title": "用户主数据",
                    "description": "维护基础账号",
                    "probe_dimension": "数据口径与留痕规则",
                    "gap_note": "假设采用逻辑删标记",
                    "source_clause_ids": ["cl-1"],
                    "acceptance_criteria": [],
                    "ooad": {
                        "objects": [{ "term": "用户", "target": "User", "kind": "class" }],
                        "behaviors": [{
                            "term": "停用",
                            "member_dsl": "+ disable(): void",
                            "member_name": "disable",
                            "kind": "method"
                        }],
                        "attributes": [],
                        "metrics": []
                    }
                }
            ]
        }),
    )
    .unwrap();
    let req_id = baseline["created_ids"]["$req1"].as_str().unwrap().to_string();

    // 校验此时应命中 REQ-OPEN-01 与 REQ-UNCOV-01
    let val_initial = call_tool("validate_project", &json!({ "path": p })).unwrap();
    let issue_codes: Vec<&str> = val_initial["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["code"].as_str().unwrap())
        .collect();
    assert!(issue_codes.contains(&"REQ-OPEN-01"), "{issue_codes:?}");
    assert!(issue_codes.contains(&"REQ-UNCOV-01"), "{issue_codes:?}");

    // 3. 拍板确认 + 建类/用例/关系/图/投影（验证 flow_elements 与 model_db_elements）
    let model_batch = call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "确认需求并构建流程与领域模型",
            "ops": [
                { "op": "confirm_requirement", "id": req_id },
                { "op": "upsert_package", "ref_id": "$pkg1", "name": "core" },
                {
                    "op": "upsert_element",
                    "ref_id": "$uc1",
                    "kind": "use_case",
                    "name": "停用账号",
                    "package_id": "$pkg1",
                    "requirement_ids": [req_id]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$c1",
                    "kind": "class",
                    "name": "User",
                    "package_id": "$pkg1",
                    "requirement_ids": [req_id],
                    "attributes": [{ "visibility": "private", "name": "id", "data_type": "Long" }]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$c2",
                    "kind": "class",
                    "name": "AuditLog",
                    "package_id": "$pkg1",
                    "requirement_ids": [req_id]
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel1",
                    "kind": "dependency",
                    "name": "logs",
                    "source_id": "$c1",
                    "target_id": "$c2"
                },
                { "op": "create_diagram", "ref_id": "$d1", "kind": "class", "name": "Domain", "level": "L1" },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n1",
                    "diagram_id": "$d1",
                    "element_id": "$c1",
                    "node_type": "class",
                    "x": 320.0,
                    "y": 140.0,
                    "pinned": true
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$n2",
                    "diagram_id": "$d1",
                    "element_id": "$c2",
                    "node_type": "class",
                    "x": 0.0,
                    "y": 0.0,
                    "pinned": false
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$d1",
                    "relation_id": "$rel1",
                    "kind": "dependency",
                    "source_node_id": "$n1",
                    "target_node_id": "$n2",
                    "label": "logs"
                }
            ]
        }),
    )
    .unwrap();
    let diagram_id = model_batch["created_ids"]["$d1"]
        .as_str()
        .unwrap()
        .to_string();
    let cls_id = model_batch["created_ids"]["$c1"]
        .as_str()
        .unwrap()
        .to_string();
    let model_journal_id = model_batch["journal_id"].as_str().unwrap().to_string();

    // 验证 requirements / sources / glossary / packages / elements / relations / diagram 查询
    let reqs = call_tool("query_project", &json!({ "path": p, "scope": "requirements" })).unwrap();
    assert_eq!(reqs["requirements"][0]["status"], "confirmed");
    assert_eq!(
        call_tool("query_project", &json!({ "path": p, "scope": "sources" })).unwrap()["sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        call_tool("query_project", &json!({ "path": p, "scope": "glossary" })).unwrap()["glossary"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        call_tool("query_project", &json!({ "path": p, "scope": "packages" })).unwrap()["packages"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        call_tool(
            "query_project",
            &json!({ "path": p, "scope": "elements", "kind": "class" })
        )
        .unwrap()["elements"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        call_tool("query_project", &json!({ "path": p, "scope": "relations" })).unwrap()
            ["relations"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // 验证补建前的 traceability 4 列及 missing_ooad_members
    let trace_before =
        call_tool("query_project", &json!({ "path": p, "scope": "traceability" })).unwrap();
    assert_eq!(trace_before["metrics"]["confirmed_requirements"], 1);
    assert_eq!(trace_before["rows"][0]["code"], "FR-01");
    assert_eq!(
        trace_before["rows"][0]["flow_elements"][0]["name"],
        "停用账号"
    );
    let model_db_names: Vec<&str> = trace_before["rows"][0]["model_db_elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert!(model_db_names.contains(&"User"));
    assert!(model_db_names.contains(&"AuditLog"));
    assert_eq!(
        trace_before["rows"][0]["missing_ooad_members"][0]["member_name"],
        "disable"
    );

    // 4. 调用 provision_ooad_member 补建成员并验证缺口清零
    call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "补建 User.disable() 方法",
            "ops": [{
                "op": "provision_ooad_member",
                "target_element_id": cls_id,
                "requirement_id": req_id,
                "kind": "method",
                "member_dsl": "+ disable(): void"
            }]
        }),
    )
    .unwrap();

    let trace_after =
        call_tool("query_project", &json!({ "path": p, "scope": "traceability" })).unwrap();
    assert!(trace_after["rows"][0]["missing_ooad_members"]
        .as_array()
        .unwrap()
        .is_empty());

    let summary = call_tool("query_project", &json!({ "path": p, "scope": "summary" })).unwrap();
    assert_eq!(summary["element_count"], 3);

    // 验证 architecture_overview 全局架构概览返回包树、核心类型、关系与指标
    let overview = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "architecture_overview" }),
    )
    .unwrap();
    assert_eq!(overview["packages"].as_array().unwrap().len(), 1);
    assert_eq!(overview["packages"][0]["qualified_path"], "core");
    let types = overview["types"].as_array().unwrap();
    assert_eq!(types.len(), 2);
    let user_type = types.iter().find(|t| t["name"] == "User").unwrap();
    assert_eq!(user_type["kind"], "class");
    assert_eq!(user_type["agent_added"], false);
    assert_eq!(user_type["requirement_codes"], json!(["FR-01"]));
    assert!(user_type["methods"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m.as_str().unwrap().contains("disable")));
    assert!(user_type["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a.as_str().unwrap().contains("id: Long")));
    assert_eq!(overview["relations"].as_array().unwrap().len(), 1);
    assert_eq!(overview["metrics"]["confirmed_requirements"], 1);

    // 5. 自动布局（preserve_pinned = true 必须严格保留 pinned 节点坐标）
    call_tool(
        "auto_layout",
        &json!({ "path": p, "diagram_id": diagram_id, "preserve_pinned": true }),
    )
    .unwrap();
    let diag_after_pinned = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "diagram", "diagram_id": diagram_id }),
    )
    .unwrap();
    let pinned_node = diag_after_pinned["diagram"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["pinned"] == true)
        .unwrap();
    assert_eq!(pinned_node["x"], 320.0);
    assert_eq!(pinned_node["y"], 140.0);

    // preserve_pinned = false 时允许重排所有节点
    call_tool(
        "auto_layout",
        &json!({ "path": p, "diagram_id": diagram_id, "preserve_pinned": false }),
    )
    .unwrap();

    // 6. 导出 SVG 与 Mermaid
    let svg = call_tool(
        "export_diagram",
        &json!({ "path": p, "diagram_id": diagram_id, "format": "svg" }),
    )
    .unwrap();
    assert!(svg["content"].as_str().unwrap().contains("<svg"));
    assert!(svg["content"].as_str().unwrap().contains("User"));

    let mermaid = call_tool(
        "export_diagram",
        &json!({ "path": p, "diagram_id": diagram_id, "format": "mermaid" }),
    )
    .unwrap();
    assert!(mermaid["content"].as_str().unwrap().contains("class User"));
    assert!(mermaid["content"].as_str().unwrap().contains("disable()"));

    // 7. 回滚到 model_batch 执行前快照，确认后续建模变更已撤销且需求恢复 assumption
    call_tool(
        "rollback_journal",
        &json!({ "path": p, "journal_id": model_journal_id }),
    )
    .unwrap();
    let summary_after_rb =
        call_tool("query_project", &json!({ "path": p, "scope": "summary" })).unwrap();
    assert_eq!(summary_after_rb["element_count"], 0);
    assert_eq!(summary_after_rb["diagram_count"], 0);
    let reqs_after_rb =
        call_tool("query_project", &json!({ "path": p, "scope": "requirements" })).unwrap();
    assert_eq!(reqs_after_rb["requirements"][0]["status"], "assumption");
}

#[test]
fn extract_docx_toc_section_and_unmapped_summary_work() {
    let dir = tempfile::tempdir().unwrap();
    let docx_path = dir.path().join("chinese_styles.docx");
    let doc_xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
        <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>1 主动语音关怀</w:t></w:r></w:p>
        <w:p><w:r><w:t>22:00-06:00 免打扰窗口内禁止主动发起闲聊。</w:t></w:r></w:p>
        <w:p><w:r><w:t>跌倒检测触发后必须在 5 秒内发起确认询问。</w:t></w:r></w:p>
    </w:body></w:document>"#
        .as_bytes();
    write_minimal_docx(&docx_path, doc_xml);

    let toc = call_tool(
        "extract_docx",
        &json!({ "path": docx_path.to_string_lossy(), "mode": "toc", "code_prefix": "TST" }),
    )
    .unwrap();
    assert_eq!(toc["mode"], "toc");
    assert_eq!(toc["section_count"], 1);
    assert_eq!(toc["sections"][0]["start_code"], "TST-01");
    assert_eq!(toc["sections"][0]["end_code"], "TST-03");

    let sec = call_tool(
        "extract_docx",
        &json!({ "path": docx_path.to_string_lossy(), "mode": "section", "section_query": "主动语音", "code_prefix": "TST" }),
    )
    .unwrap();
    assert_eq!(sec["returned"], 3);

    let proj_path = dir.path().join("unmapped.json");
    let p = proj_path.to_string_lossy().to_string();
    call_tool("create_project", &json!({ "path": p, "name": "UnmappedCheck" })).unwrap();
    call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "导入测试文档与部分需求",
            "ops": [
                {
                    "op": "import_docx_source",
                    "ref_id": "$src",
                    "docx_path": docx_path.to_string_lossy(),
                    "title": "测试规格",
                    "code_prefix": "TST"
                },
                {
                    "op": "upsert_requirement",
                    "code": "BR-01",
                    "category": "business_rule",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "夜间免打扰拦截",
                    "description": "在免打扰窗口内系统应当禁止闲聊",
                    "source_clause_ids": ["TST-01", "TST-02"],
                    "acceptance_criteria": [],
                    "ooad": { "objects": [], "behaviors": [], "attributes": [], "metrics": [] }
                }
            ]
        }),
    )
    .unwrap();

    let summary = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "sources", "query": "unmapped_summary" }),
    )
    .unwrap();
    let doc_sum = &summary["sources_summary"][0];
    assert_eq!(doc_sum["unmapped_active_count"], 1);
    assert_eq!(doc_sum["unmapped_ranges"], json!(["TST-03"]));
}

#[test]
fn context_pack_and_enrichment_todo_aggregate_contracts_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("contracts.json");
    let p = proj.to_str().unwrap();

    call_tool(
        "create_project",
        &json!({ "path": p, "name": "ContractPackDemo", "description": "灰盒契约包测试" }),
    )
    .unwrap();

    let batch = call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "构建含方法契约、物理表、时序与状态机的契约工程",
            "ops": [
                {
                    "op": "upsert_package",
                    "ref_id": "$pkg_order",
                    "name": "order",
                    "logical_name": "订单模块",
                    "language": "java",
                    "module_root": "src/main/java/com/demo/order"
                },
                {
                    "op": "upsert_package",
                    "ref_id": "$pkg_unlabeled",
                    "name": "billing",
                    "language": "java",
                    "module_root": "src/main/java/com/demo/billing"
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$req1",
                    "code": "FR-10",
                    "category": "functional",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "创建订单",
                    "description": "用户提交购物车商品生成订单并落库",
                    "stakeholder": "买家",
                    "acceptance_criteria": [{
                        "id": "ac-10",
                        "code": "AC-10",
                        "description": "订单写入 t_order 表并触发 Created 状态",
                        "verified_by_element_ids": ["$svc"],
                        "verified_by_relation_ids": []
                    }],
                    "ooad": { "objects": [], "behaviors": [], "attributes": [], "metrics": [] }
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$tbl",
                    "kind": "table",
                    "name": "t_order",
                    "logical_name": "订单表",
                    "package_id": "$pkg_order",
                    "columns": [
                        { "name": "id", "logical_name": "主键", "data_type": "BIGINT", "pk": true, "fk": false, "not_null": true, "unique": true },
                        { "name": "status", "logical_name": "状态", "data_type": "VARCHAR(32)", "pk": false, "fk": false, "not_null": true, "unique": false }
                    ],
                    "requirement_ids": ["$req1"]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$repo",
                    "kind": "interface",
                    "name": "OrderRepository",
                    "package_id": "$pkg_order",
                    "source_path": "src/main/java/com/demo/order/OrderRepository.java",
                    "mapped_table_id": "$tbl",
                    "tags": { "semantic_source": "inferred" }
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$svc",
                    "kind": "service",
                    "name": "OrderController",
                    "logical_name": "订单控制器",
                    "package_id": "$pkg_order",
                    "source_path": "src/main/java/com/demo/order/OrderController.java",
                    "mapped_table_id": "$tbl",
                    "requirement_ids": ["$req1"],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "createOrder",
                            "logical_name": "创建订单",
                            "params": [{ "name": "cmd", "data_type": "CreateOrderCmd" }],
                            "return_type": "OrderDto",
                            "endpoint": "POST /api/orders",
                            "preconditions": ["cmd.items.size() > 0"],
                            "postconditions": ["order.status == CREATED"],
                            "requirement_ids": ["$req1"]
                        }
                    ]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$untraced_ctrl",
                    "kind": "service",
                    "name": "BillingController",
                    "package_id": "$pkg_unlabeled",
                    "source_path": "src/main/java/com/demo/billing/BillingController.java",
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "invoice",
                            "params": [],
                            "return_type": "void",
                            "endpoint": "POST /api/billing/invoice"
                        }
                    ]
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_dep",
                    "kind": "dependency",
                    "name": "persists",
                    "source_id": "$svc",
                    "target_id": "$repo"
                },
                {
                    "op": "create_diagram",
                    "ref_id": "$seq_d",
                    "kind": "sequence",
                    "name": "L2_CreateOrderSeq",
                    "level": "L2",
                    "owner_element_id": "$svc"
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$sn1",
                    "diagram_id": "$seq_d",
                    "element_id": "$svc",
                    "node_type": "lifeline",
                    "x": 100.0,
                    "y": 40.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$sn2",
                    "diagram_id": "$seq_d",
                    "element_id": "$repo",
                    "node_type": "lifeline",
                    "x": 360.0,
                    "y": 40.0
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$seq_d",
                    "kind": "sync-message",
                    "source_node_id": "$sn1",
                    "target_node_id": "$sn2",
                    "label": "save(order)",
                    "y_offset": 140.0
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$st1",
                    "kind": "state",
                    "name": "Created",
                    "requirement_ids": ["$req1"]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$st2",
                    "kind": "state",
                    "name": "Paid",
                    "requirement_ids": ["$req1"]
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_tr",
                    "kind": "transition",
                    "name": "pay",
                    "guard": "amount > 0",
                    "effect": "markPaid()",
                    "source_id": "$st1",
                    "target_id": "$st2"
                },
                {
                    "op": "create_diagram",
                    "ref_id": "$sm_d",
                    "kind": "state-machine",
                    "name": "L2_OrderStateMachine",
                    "level": "L2",
                    "owner_element_id": "$svc"
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$smn1",
                    "diagram_id": "$sm_d",
                    "element_id": "$st1",
                    "node_type": "state",
                    "x": 80.0,
                    "y": 80.0
                },
                {
                    "op": "add_node_presentation",
                    "ref_id": "$smn2",
                    "diagram_id": "$sm_d",
                    "element_id": "$st2",
                    "node_type": "state",
                    "x": 300.0,
                    "y": 80.0
                },
                {
                    "op": "add_edge_presentation",
                    "diagram_id": "$sm_d",
                    "relation_id": "$rel_tr",
                    "kind": "transition",
                    "source_node_id": "$smn1",
                    "target_node_id": "$smn2",
                    "label": "pay"
                }
            ]
        }),
    )
    .unwrap();
    let svc_id = batch["created_ids"]["$svc"].as_str().unwrap().to_string();

    // 1. 按 requirement_id (FR-10) 查询灰盒契约包
    let pack_by_req = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "context_pack", "requirement_id": "FR-10" }),
    )
    .unwrap();
    assert_eq!(pack_by_req["requirement"]["code"], "FR-10");
    assert_eq!(pack_by_req["requirement"]["stakeholder"], "买家");
    let els = pack_by_req["elements"].as_array().unwrap();
    let svc_el = els.iter().find(|e| e["name"] == "OrderController").unwrap();
    assert_eq!(svc_el["language"], "java");
    assert_eq!(svc_el["module_root"], "src/main/java/com/demo/order");
    assert_eq!(
        svc_el["operations"][0]["endpoint"],
        "POST /api/orders"
    );
    assert_eq!(
        svc_el["operations"][0]["preconditions"],
        json!(["cmd.items.size() > 0"])
    );
    assert_eq!(
        pack_by_req["mapped_tables"][0]["name"],
        "t_order"
    );
    assert_eq!(
        pack_by_req["sequence_chains"][0]["messages"][0]["label"],
        "save(order)"
    );
    assert_eq!(
        pack_by_req["state_machines"][0]["transitions"][0]["guard"],
        "amount > 0"
    );

    // 2. 按 element_id / query 查询模块契约包
    let pack_by_el = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "context_pack", "element_id": svc_id }),
    )
    .unwrap();
    assert!(pack_by_el["elements"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["name"] == "OrderRepository"));
    assert_eq!(pack_by_el["related_requirements"][0]["code"], "FR-10");

    let pack_by_q = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "context_pack", "query": "billing" }),
    )
    .unwrap();
    assert!(pack_by_q["elements"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["name"] == "BillingController"));

    // 3. 查询待语义富化清单 enrichment_todo
    let todo = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "enrichment_todo" }),
    )
    .unwrap();
    let inferred_names: Vec<&str> = todo["inferred_elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert!(inferred_names.contains(&"OrderRepository"));
    assert!(inferred_names.contains(&"BillingController"));
    let untraced_ops: Vec<&str> = todo["untraced_entrypoints"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["operation_name"].as_str())
        .collect();
    assert!(untraced_ops.contains(&"invoice"));
    assert!(!untraced_ops.contains(&"createOrder"));
    assert!(todo["packages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|pkg| pkg["name"] == "billing"));
}

#[test]
fn sync_code_reverse_builds_new_and_updates_existing_project() {
    let dir = tempfile::tempdir().unwrap();
    let java_dir = dir.path().join("src/main/java/com/demo/order");
    let sql_dir = dir.path().join("sql");
    std::fs::create_dir_all(&java_dir).unwrap();
    std::fs::create_dir_all(&sql_dir).unwrap();

    std::fs::write(
        java_dir.join("OrderController.java"),
        "package com.demo.order;\n\
        public class OrderController {\n\
            private OrderService orderService;\n\
            public String createOrder(String req) { return \"ok\"; }\n\
        }\n",
    )
    .unwrap();
    std::fs::write(
        java_dir.join("OrderService.java"),
        "package com.demo.order;\n\
        public class OrderService {\n\
            public void submit() {}\n\
        }\n",
    )
    .unwrap();
    std::fs::write(
        sql_dir.join("schema.sql"),
        "CREATE TABLE t_order (\n\
            id BIGINT PRIMARY KEY,\n\
            order_no VARCHAR(64) NOT NULL\n\
        );\n",
    )
    .unwrap();

    let proj = dir.path().join("reversed.json");
    let p = proj.to_str().unwrap();

    // 1. 新建逆向工程模型
    let rev_new = call_tool(
        "sync_code",
        &json!({
            "path": p,
            "src_dir": dir.path().join("src/main/java").to_str().unwrap(),
            "sql_dir": sql_dir.to_str().unwrap(),
            "mode": "reverse",
            "base_package": "com.demo",
            "project_name": "ReversedDemo",
            "max_nodes_per_diagram": 20
        }),
    )
    .unwrap();
    assert_eq!(rev_new["mode"], "reverse");
    assert!(rev_new["report"].is_object());
    assert!(rev_new["gap_summary"].is_object());
    assert_eq!(rev_new["gap_summary"]["has_reversed_layer"], true);
    assert!(rev_new["issues_summary"]["issue_count"].as_u64().is_some());
    assert!(proj.exists());

    // 2. 已有项目增量逆向更新
    let rev_update = call_tool(
        "sync_code",
        &json!({
            "path": p,
            "src_dir": dir.path().join("src/main/java").to_str().unwrap(),
            "sql_dir": sql_dir.to_str().unwrap(),
            "mode": "reverse",
            "base_package": "com.demo"
        }),
    )
    .unwrap();
    assert_eq!(rev_update["mode"], "reverse");
    assert!(rev_update["report"].is_object());
    assert!(rev_update["gap_summary"].is_object());
}

#[test]
fn gap_analysis_and_context_pack_reversed_implementations_via_mcp() {
    let dir = tempfile::tempdir().unwrap();
    let java_dir = dir.path().join("src/main/java/com/demo/order");
    std::fs::create_dir_all(&java_dir).unwrap();
    std::fs::write(
        java_dir.join("OrderService.java"),
        "package com.demo.order;\n\
        import org.springframework.web.bind.annotation.*;\n\
        /** 订单核心服务。 */\n\
        @RestController\n\
        @RequestMapping(\"/api/orders\")\n\
        public class OrderService {\n\
            @PostMapping(\"/create\")\n\
            public String createOrder(String req) { return \"ok\"; }\n\
        }\n",
    )
    .unwrap();

    let proj = dir.path().join("dual_mcp.json");
    let p = proj.to_str().unwrap();
    call_tool(
        "create_project",
        &json!({ "path": p, "name": "DualMcpProj" }),
    )
    .unwrap();
    call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "seed design layer",
            "ops": [
                {
                    "op": "upsert_package",
                    "ref_id": "$pkg",
                    "name": "03_domain",
                    "layer": "design"
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$req",
                    "code": "FR-01",
                    "category": "functional",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "下单创建订单"
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$des_order",
                    "kind": "service",
                    "name": "OrderService",
                    "logical_name": "订单服务",
                    "package_id": "$pkg",
                    "origin": "design",
                    "requirement_ids": ["$req"],
                    "operations": [{
                        "visibility": "public",
                        "name": "createOrder",
                        "params": [{ "name": "req", "data_type": "String" }],
                        "return_type": "String"
                    }]
                }
            ]
        }),
    )
    .unwrap();

    let rev = call_tool(
        "sync_code",
        &json!({
            "path": p,
            "src_dir": dir.path().join("src/main/java").to_str().unwrap(),
            "mode": "reverse",
            "base_package": "com.demo"
        }),
    )
    .unwrap();
    assert_eq!(rev["gap_summary"]["has_reversed_layer"], true);
    assert_eq!(rev["gap_summary"]["design_realized_count"], 1);

    let gap = call_tool("query_project", &json!({ "path": p, "scope": "gap_analysis" })).unwrap();
    assert_eq!(gap["summary"]["design_unimplemented_count"], 0);
    assert_eq!(gap["summary"]["reversed_shadow_count"], 0);

    let pack = call_tool(
        "query_project",
        &json!({
            "path": p,
            "scope": "context_pack",
            "requirement_id": "FR-01"
        }),
    )
    .unwrap();
    let els = pack["elements"].as_array().unwrap();
    let des_el = els.iter().find(|e| e["name"] == "OrderService").unwrap();
    let rev_impls = des_el["reversed_implementations"].as_array().unwrap();
    assert_eq!(rev_impls.len(), 1);
    assert!(rev_impls[0]["source_path"]
        .as_str()
        .unwrap()
        .contains("OrderService.java"));
    assert_eq!(
        rev_impls[0]["endpoints"][0]["endpoint"],
        "POST /api/orders/create"
    );
}
