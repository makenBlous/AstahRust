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
