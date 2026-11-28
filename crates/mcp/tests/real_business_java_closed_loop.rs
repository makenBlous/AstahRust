#![recursion_limit = "512"]

//! 真实工业级场景全流程闭环 E2E 实战测试：
//! 「智能冷链仓储波次履约系统 (Cold-Chain WMS)」
//!
//! 覆盖 5 个完整阶段：
//! 1. 需求工程：生成多章节 `.docx` -> `extract_docx` -> 录入原文/术语表/1:N 需求/OOAD/AC -> `confirm_requirement`；
//! 2. 系统与架构设计建模：多级包树 + 用例图/DFD/领域类图/时序图/状态机图/ER 图 -> `auto_layout` + `validate_project`；
//! 3. 导出纯 Java 模块与本机 JDK 21 `javac.exe` 实测编译（零构建配置污染）；
//! 4. 模拟 Agent 依据设计填写真实业务逻辑 + 针对冷链超温异常扩展架构 + `javac`/`java` 实测运行验证；
//! 5. 反黑盒漂移检测（`sync_code(mode="check")`）-> 原子反向同步上图（`sync_code(mode="apply")`）-> SVG 渲染与合规校验 -> `rollback_journal` 人类专家回滚把控。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use astahrust_mcp::call_tool;
use serde_json::json;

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
fn write_minimal_docx(path: &Path, xml: &[u8]) {
    let name = b"word/document.xml";
    let crc = crc32(xml);
    let size = xml.len() as u32;
    let name_len = name.len() as u16;

    let mut out = Vec::new();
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
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    fs::write(path, out).unwrap();
}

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

fn find_jdk_tool(exe_name: &str) -> PathBuf {
    let preferred = PathBuf::from(r"D:\make\tools\jdk-21.0.3\bin").join(exe_name);
    if preferred.exists() {
        preferred
    } else {
        PathBuf::from(exe_name.trim_end_matches(".exe"))
    }
}

#[test]
fn cold_chain_wms_full_closed_loop_with_real_jdk21() {
    let dir = tempfile::tempdir().unwrap();
    let docx_path = dir.path().join("cold-chain-wms-srs.docx");
    let project_path = dir.path().join("cold-chain-wms.json");
    let p = project_path.to_str().unwrap();

    // ========================================================================
    // 阶段 1：需求工程（多章节 .docx -> extract_docx -> 术语/需求/OOAD/AC -> 拍板确认）
    // ========================================================================
    let docx_xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
        <w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>1. 智能冷链仓储波次履约业务流程</w:t></w:r></w:p>
            <w:p><w:r><w:t>仓库调度员创建波次计划后，系统按照分配策略为波次锁定冷链库位库存，并推进波次进入拣选执行。</w:t></w:r></w:p>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>2. 冷链温控超限异常规则与降级</w:t></w:r></w:p>
            <w:p><w:pPr><w:numPr/></w:pPr><w:r><w:t>温控异常规则：若冷链库位实时温度超出目标温区范围，禁止锁库并触发超温异常告警与备用温区降级改派。</w:t></w:r></w:p>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>3. 非功能响应与验收指标</w:t></w:r></w:p>
            <w:tbl>
                <w:tr>
                    <w:tc><w:p><w:r><w:t>约束维度</w:t></w:r></w:p></w:tc>
                    <w:tc><w:p><w:r><w:t>指标标准</w:t></w:r></w:p></w:tc>
                </w:tr>
                <w:tr>
                    <w:tc><w:p><w:r><w:t>波次锁库响应</w:t></w:r></w:p></w:tc>
                    <w:tc><w:p><w:r><w:t>单波次分配策略校验与锁库响应时间 &lt; 100ms，降级策略接口可热切换。</w:t></w:r></w:p></w:tc>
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
    assert_eq!(extracted["sections"].as_array().unwrap().len(), 3);
    let raw_clauses = extracted["clauses"].as_array().unwrap();
    assert!(raw_clauses.len() >= 6);

    let mut stored_clauses = Vec::new();
    let mut active_clause_ids = Vec::new();
    for (idx, c) in raw_clauses.iter().enumerate() {
        let cid = format!("cl-{}", idx + 1);
        let kind = c["kind"].as_str().unwrap();
        let text = c["text"].as_str().unwrap();
        let is_header = kind == "heading" || (kind == "table_row" && text.contains("约束维度"));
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

    call_tool(
        "create_project",
        &json!({
            "path": p,
            "name": "智能冷链仓储波次履约系统",
            "description": "Cold-Chain WMS 需求-架构-Java代码双向闭环实战"
        }),
    )
    .unwrap();

    // 录入原文、统一术语表与 1:N 拆解 FR / BR / NFR（其中 BR-01 先标为 assumption 再确认）
    let req_batch = call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "录入冷链 WMS 原文切片、领域术语表与 1:N 结构化需求",
            "ops": [
                {
                    "op": "upsert_source_document",
                    "ref_id": "$src",
                    "title": "冷链仓储波次履约需求规格说明书",
                    "format": "docx",
                    "raw_path": docx_path.to_str().unwrap(),
                    "imported_at": "2026-11-28T09:00:00Z",
                    "clauses": stored_clauses
                },
                {
                    "op": "upsert_glossary_term",
                    "ref_id": "$g_wave",
                    "term_zh": "波次计划",
                    "term_en": "WavePlan",
                    "definition": "按冷链温区与发运时段聚合的拣选履约任务单元",
                    "forbidden_synonyms": ["大货批次", "散单清单"]
                },
                {
                    "op": "upsert_glossary_term",
                    "ref_id": "$g_bin",
                    "term_zh": "冷链库位",
                    "term_en": "StorageBin",
                    "definition": "具备实时温度监控与锁库状态的冷藏货位",
                    "forbidden_synonyms": ["普通货架", "临时堆位"]
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$fr_wave",
                    "code": "FR-01",
                    "category": "functional",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "波次拣选分配与库位锁库",
                    "description": "调度员下发波次计划后，协调器调用分配策略完成冷链库位锁库。",
                    "source_clause_ids": [active_clause_ids[0]],
                    "acceptance_criteria": [
                        {
                            "id": "ac-01",
                            "code": "AC-01",
                            "description": "正常温区内波次可成功锁定冷链库位并切换至 LOCKED 状态"
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "波次计划", "target": "WavePlan", "kind": "class" },
                            { "term": "冷链库位", "target": "StorageBin", "kind": "class" }
                        ],
                        "behaviors": [
                            {
                                "term": "锁定波次",
                                "member_dsl": "+ lockWave(): void",
                                "member_name": "lockWave",
                                "kind": "method"
                            }
                        ],
                        "attributes": [
                            {
                                "term": "波次编号",
                                "member_dsl": "- waveId: String",
                                "member_name": "waveId",
                                "kind": "attribute"
                            }
                        ],
                        "metrics": []
                    }
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$br_temp",
                    "code": "BR-01",
                    "category": "business_rule",
                    "priority": "P0",
                    "status": "assumption",
                    "title": "冷链温控超限禁止锁库规则",
                    "description": "库位实时温度超出波次目标温区时必须中断锁库并允许降级改派。",
                    "probe_dimension": "异常边界与安全阈值",
                    "gap_note": "待冷链质量专家拍板超温阻断阈值口径",
                    "source_clause_ids": [active_clause_ids[1]],
                    "acceptance_criteria": [
                        {
                            "id": "ac-02",
                            "code": "AC-02",
                            "description": "温区校验方法可精确识别超限温度并拒绝锁库"
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "温区范围", "target": "TempRange", "kind": "value_object" }
                        ],
                        "behaviors": [],
                        "attributes": [],
                        "metrics": []
                    }
                },
                {
                    "op": "upsert_requirement",
                    "ref_id": "$nfr_perf",
                    "code": "NFR-01",
                    "category": "non_functional",
                    "priority": "P1",
                    "status": "confirmed",
                    "title": "策略热插拔与低延迟响应约束",
                    "description": "分配策略需通过端口接口解耦，锁库校验延迟 < 100ms。",
                    "source_clause_ids": [active_clause_ids[2]],
                    "acceptance_criteria": [
                        {
                            "id": "ac-03",
                            "code": "AC-03",
                            "description": "通过 AllocationPolicy 接口解耦具体策略并支持降级扩展"
                        }
                    ],
                    "ooad": {
                        "objects": [
                            { "term": "分配策略接口", "target": "AllocationPolicy", "kind": "interface" }
                        ],
                        "behaviors": [],
                        "attributes": [],
                        "metrics": [{ "label": "锁库响应耗时", "value": "< 100ms" }]
                    }
                }
            ]
        }),
    )
    .unwrap();

    let fr_id = req_batch["created_ids"]["$fr_wave"].as_str().unwrap().to_string();
    let br_id = req_batch["created_ids"]["$br_temp"].as_str().unwrap().to_string();
    let nfr_id = req_batch["created_ids"]["$nfr_perf"].as_str().unwrap().to_string();

    // 确认 BR-01 拍板转正
    call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "质量专家拍板确认 BR-01 冷链温控阻断规则",
            "ops": [{
                "op": "confirm_requirement",
                "id": br_id,
                "resolved_note": "已拍板：库位温度偏离闭区间即判定超限阻断"
            }]
        }),
    )
    .unwrap();

    // ========================================================================
    // 阶段 2：系统与架构设计建模（4 包 + 6 种图 + 全链路闭环 + 自动布局 + 规则校验）
    // ========================================================================
    let model_batch = call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "构建冷链 WMS 多级包树与 6 类全量架构设计模型",
            "ops": [
                // 2.1 多级包树：domain / application / application.port / infrastructure
                { "op": "upsert_package", "ref_id": "$pkg_domain", "name": "domain" },
                { "op": "upsert_package", "ref_id": "$pkg_app", "name": "application" },
                { "op": "upsert_package", "ref_id": "$pkg_port", "name": "port", "parent_id": "$pkg_app" },
                { "op": "upsert_package", "ref_id": "$pkg_infra", "name": "infrastructure" },

                // 2.2 用例图元素
                { "op": "upsert_element", "ref_id": "$actor_disp", "kind": "actor", "name": "仓库调度员", "package_id": "$pkg_app", "requirement_ids": [fr_id] },
                { "op": "upsert_element", "ref_id": "$uc_lock", "kind": "use_case", "name": "波次拣选锁库", "package_id": "$pkg_app", "requirement_ids": [fr_id] },
                { "op": "upsert_element", "ref_id": "$uc_breach", "kind": "use_case", "name": "超温异常告警与降级", "package_id": "$pkg_app", "requirement_ids": [br_id, nfr_id] },
                { "op": "upsert_relation", "ref_id": "$rel_uc_assoc", "kind": "association", "name": "发起", "source_id": "$actor_disp", "target_id": "$uc_lock" },
                { "op": "upsert_relation", "ref_id": "$rel_uc_ext", "kind": "extend", "name": "超温触发", "source_id": "$uc_breach", "target_id": "$uc_lock" },

                // 2.3 DFD 数据流图元素（满足 DFD-BAL-01 进出流平衡）
                { "op": "upsert_element", "ref_id": "$dfd_ext", "kind": "external_entity", "name": "WMS订单中心", "package_id": "$pkg_app", "requirement_ids": [fr_id] },
                { "op": "upsert_element", "ref_id": "$dfd_proc", "kind": "process", "name": "波次校验与锁库加工", "package_id": "$pkg_app", "requirement_ids": [fr_id, br_id] },
                { "op": "upsert_element", "ref_id": "$dfd_store", "kind": "data_store", "name": "冷链库位台账", "package_id": "$pkg_infra", "requirement_ids": [fr_id, br_id] },
                { "op": "upsert_relation", "ref_id": "$rel_dfd_1", "kind": "data-flow", "name": "波次下发指令", "source_id": "$dfd_ext", "target_id": "$dfd_proc" },
                { "op": "upsert_relation", "ref_id": "$rel_dfd_2", "kind": "data-flow", "name": "锁库状态写入", "source_id": "$dfd_proc", "target_id": "$dfd_store" },
                { "op": "upsert_relation", "ref_id": "$rel_dfd_3", "kind": "data-flow", "name": "温控状态反馈", "source_id": "$dfd_store", "target_id": "$dfd_proc" },
                { "op": "upsert_relation", "ref_id": "$rel_dfd_4", "kind": "data-flow", "name": "履约回执", "source_id": "$dfd_proc", "target_id": "$dfd_ext" },

                // 2.4 领域类图核心类型（接口/抽象类/实体/枚举/值对象/服务/仓储）
                {
                    "op": "upsert_element",
                    "ref_id": "$el_policy",
                    "kind": "interface",
                    "name": "AllocationPolicy",
                    "package_id": "$pkg_port",
                    "requirement_ids": [nfr_id, fr_id],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "allocate",
                            "params": [
                                { "name": "waveId", "data_type": "String" },
                                { "name": "binCode", "data_type": "String" }
                            ],
                            "return_type": "boolean"
                        },
                        {
                            "visibility": "public",
                            "name": "strategyName",
                            "params": [],
                            "return_type": "String"
                        }
                    ]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_base_strategy",
                    "kind": "abstract_class",
                    "name": "BaseStrategy",
                    "package_id": "$pkg_domain",
                    "requirement_ids": [nfr_id],
                    "attributes": [
                        { "visibility": "protected", "name": "strategyCode", "data_type": "String", "default_value": "\"BASE\"" }
                    ],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "strategyName",
                            "params": [],
                            "return_type": "String"
                        }
                    ]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_fefo",
                    "kind": "class",
                    "name": "DefaultFefoStrategy",
                    "package_id": "$pkg_domain",
                    "requirement_ids": [fr_id, nfr_id],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "allocate",
                            "params": [
                                { "name": "waveId", "data_type": "String" },
                                { "name": "binCode", "data_type": "String" }
                            ],
                            "return_type": "boolean"
                        }
                    ]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_temp_range",
                    "kind": "value_object",
                    "name": "TempRange",
                    "package_id": "$pkg_domain",
                    "requirement_ids": [br_id],
                    "attributes": [
                        { "visibility": "private", "name": "minCelsius", "data_type": "double" },
                        { "visibility": "private", "name": "maxCelsius", "data_type": "double" }
                    ],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "contains",
                            "params": [{ "name": "tempCelsius", "data_type": "double" }],
                            "return_type": "boolean"
                        }
                    ]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_wave_status",
                    "kind": "enum",
                    "name": "WaveStatus",
                    "package_id": "$pkg_domain",
                    "requirement_ids": [fr_id],
                    "enum_literals": ["PENDING", "LOCKED", "PICKING", "COMPLETED", "REROUTED"]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_bin",
                    "kind": "class",
                    "name": "StorageBin",
                    "package_id": "$pkg_domain",
                    "requirement_ids": [fr_id, br_id],
                    "attributes": [
                        { "visibility": "private", "name": "binCode", "data_type": "String" },
                        { "visibility": "private", "name": "currentTempCelsius", "data_type": "double" },
                        { "visibility": "private", "name": "locked", "data_type": "boolean", "default_value": "false" }
                    ],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "lockBin",
                            "params": [],
                            "return_type": "boolean"
                        },
                        {
                            "visibility": "public",
                            "name": "isWithinTemp",
                            "params": [{ "name": "range", "data_type": "TempRange" }],
                            "return_type": "boolean"
                        }
                    ]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_wave_plan",
                    "kind": "class",
                    "name": "WavePlan",
                    "package_id": "$pkg_domain",
                    "requirement_ids": [fr_id, br_id],
                    "attributes": [
                        { "visibility": "private", "name": "waveId", "data_type": "String" },
                        { "visibility": "private", "name": "status", "data_type": "WaveStatus" },
                        { "visibility": "private", "name": "targetTemp", "data_type": "TempRange" }
                    ]
                    // 注意：lockWave() 留待后续通过 provision_ooad_member 补建，演示 OOAD 缺口闭环！
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_repo",
                    "kind": "class",
                    "name": "WaveAuditRepository",
                    "package_id": "$pkg_infra",
                    "requirement_ids": [fr_id],
                    "attributes": [
                        { "visibility": "private", "name": "auditCount", "data_type": "int", "default_value": "0" }
                    ],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "recordLock",
                            "params": [
                                { "name": "waveId", "data_type": "String" },
                                { "name": "binCode", "data_type": "String" }
                            ],
                            "return_type": "void"
                        }
                    ]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$el_coordinator",
                    "kind": "service",
                    "name": "WaveCoordinator",
                    "package_id": "$pkg_app",
                    "requirement_ids": [fr_id, br_id, nfr_id],
                    "operations": [
                        {
                            "visibility": "public",
                            "name": "dispatchWave",
                            "params": [
                                { "name": "wave", "data_type": "WavePlan" },
                                { "name": "bin", "data_type": "StorageBin" }
                            ],
                            "return_type": "boolean"
                        }
                    ]
                },
                // 类间关系（实现 / 泛化 / 组合 / 聚合 / 关联 / 依赖）
                { "op": "upsert_relation", "ref_id": "$rel_base_impl", "kind": "realization", "name": "implements", "source_id": "$el_base_strategy", "target_id": "$el_policy" },
                { "op": "upsert_relation", "ref_id": "$rel_fefo_ext", "kind": "generalization", "name": "extends", "source_id": "$el_fefo", "target_id": "$el_base_strategy" },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_wave_comp_bin",
                    "kind": "composition",
                    "name": "allocates",
                    "source_id": "$el_wave_plan",
                    "target_id": "$el_bin",
                    "target_end": { "role": "assignedBins", "multiplicity": "0..*", "navigable": true }
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_coord_agg_policy",
                    "kind": "aggregation",
                    "name": "usesPolicy",
                    "source_id": "$el_coordinator",
                    "target_id": "$el_policy",
                    "target_end": { "role": "allocationPolicy", "multiplicity": "1", "navigable": true }
                },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_coord_assoc_repo",
                    "kind": "association",
                    "name": "auditsTo",
                    "source_id": "$el_coordinator",
                    "target_id": "$el_repo",
                    "target_end": { "role": "auditRepository", "multiplicity": "1", "navigable": true }
                },
                { "op": "upsert_relation", "ref_id": "$rel_bin_dep_temp", "kind": "dependency", "name": "checks", "source_id": "$el_bin", "target_id": "$el_temp_range" },

                // 2.5 时序图元素
                { "op": "upsert_element", "ref_id": "$seq_coord", "kind": "lifeline", "name": "coordinator: WaveCoordinator", "package_id": "$pkg_app", "requirement_ids": [fr_id] },
                { "op": "upsert_element", "ref_id": "$seq_bin", "kind": "lifeline", "name": "bin: StorageBin", "package_id": "$pkg_domain", "requirement_ids": [br_id] },
                { "op": "upsert_element", "ref_id": "$seq_pol", "kind": "lifeline", "name": "policy: AllocationPolicy", "package_id": "$pkg_port", "requirement_ids": [nfr_id] },
                { "op": "upsert_relation", "ref_id": "$rel_seq_1", "kind": "sync-message", "name": "isWithinTemp(targetTemp)", "source_id": "$seq_coord", "target_id": "$seq_bin" },
                { "op": "upsert_relation", "ref_id": "$rel_seq_2", "kind": "sync-message", "name": "allocate(waveId, binCode)", "source_id": "$seq_coord", "target_id": "$seq_pol" },

                // 2.6 状态机元素（挂载到 WavePlan）
                { "op": "upsert_element", "ref_id": "$st_init", "kind": "initial_state", "name": "Init", "package_id": "$pkg_domain" },
                {
                    "op": "upsert_element",
                    "ref_id": "$st_pending",
                    "kind": "state",
                    "name": "PENDING",
                    "package_id": "$pkg_domain",
                    "requirement_ids": [fr_id],
                    "state_behaviors": { "entry": "initWavePlan()", "do_activity": "validateTempRange()" }
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$st_locked",
                    "kind": "state",
                    "name": "LOCKED",
                    "package_id": "$pkg_domain",
                    "requirement_ids": [fr_id, br_id],
                    "state_behaviors": { "entry": "reserveStorageBins()" }
                },
                { "op": "upsert_element", "ref_id": "$st_final", "kind": "final_state", "name": "Completed", "package_id": "$pkg_domain" },
                { "op": "upsert_relation", "ref_id": "$rel_st_1", "kind": "transition", "name": "create", "source_id": "$st_init", "target_id": "$st_pending" },
                {
                    "op": "upsert_relation",
                    "ref_id": "$rel_st_2",
                    "kind": "transition",
                    "name": "lockWave",
                    "source_id": "$st_pending",
                    "target_id": "$st_locked",
                    "guard": "bin.isWithinTemp(targetTemp)",
                    "effect": "auditRepository.recordLock()"
                },
                { "op": "upsert_relation", "ref_id": "$rel_st_3", "kind": "transition", "name": "finish", "source_id": "$st_locked", "target_id": "$st_final" },

                // 2.7 ER 物理模型表（满足 ER-FK-03）
                {
                    "op": "upsert_element",
                    "ref_id": "$tbl_wave",
                    "kind": "table",
                    "name": "t_wave_plan",
                    "logical_name": "波次计划表",
                    "package_id": "$pkg_infra",
                    "requirement_ids": [fr_id],
                    "columns": [
                        { "name": "id", "logical_name": "主键", "data_type": "BIGINT", "pk": true, "not_null": true },
                        { "name": "wave_id", "logical_name": "波次编号", "data_type": "VARCHAR(64)", "not_null": true, "unique": true }
                    ]
                },
                {
                    "op": "upsert_element",
                    "ref_id": "$tbl_bin",
                    "kind": "table",
                    "name": "t_storage_bin_lock",
                    "logical_name": "冷链库位锁库明细表",
                    "package_id": "$pkg_infra",
                    "requirement_ids": [fr_id, br_id],
                    "columns": [
                        { "name": "id", "logical_name": "主键", "data_type": "BIGINT", "pk": true, "not_null": true },
                        { "name": "wave_pk_id", "logical_name": "所属波次外键", "data_type": "BIGINT", "fk": true, "not_null": true },
                        { "name": "bin_code", "logical_name": "库位编码", "data_type": "VARCHAR(32)", "not_null": true }
                    ]
                },
                { "op": "upsert_relation", "ref_id": "$rel_er_fk", "kind": "er-non-identifying", "name": "fk_wave_bin", "source_id": "$tbl_bin", "target_id": "$tbl_wave" },

                // 2.8 创建 6 张图表并完成视图投影
                { "op": "create_diagram", "ref_id": "$diag_uc", "kind": "use-case", "name": "L0 波次履约用例图", "level": "L0", "owner_package_id": "$pkg_app" },
                { "op": "add_node_presentation", "ref_id": "$n_uc_actor", "diagram_id": "$diag_uc", "element_id": "$actor_disp", "node_type": "actor", "x": 80.0, "y": 140.0 },
                { "op": "add_node_presentation", "ref_id": "$n_uc_lock", "diagram_id": "$diag_uc", "element_id": "$uc_lock", "node_type": "use_case", "x": 300.0, "y": 120.0 },
                { "op": "add_node_presentation", "ref_id": "$n_uc_breach", "diagram_id": "$diag_uc", "element_id": "$uc_breach", "node_type": "use_case", "x": 540.0, "y": 120.0 },
                { "op": "add_edge_presentation", "diagram_id": "$diag_uc", "relation_id": "$rel_uc_assoc", "kind": "association", "source_node_id": "$n_uc_actor", "target_node_id": "$n_uc_lock", "label": "发起" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_uc", "relation_id": "$rel_uc_ext", "kind": "extend", "source_node_id": "$n_uc_breach", "target_node_id": "$n_uc_lock", "label": "«extend»" },

                { "op": "create_diagram", "ref_id": "$diag_dfd", "kind": "data-flow", "name": "L0 冷链波次数据流图", "level": "L0", "owner_package_id": "$pkg_app" },
                { "op": "add_node_presentation", "ref_id": "$n_dfd_ext", "diagram_id": "$diag_dfd", "element_id": "$dfd_ext", "node_type": "external_entity", "x": 60.0, "y": 140.0 },
                { "op": "add_node_presentation", "ref_id": "$n_dfd_proc", "diagram_id": "$diag_dfd", "element_id": "$dfd_proc", "node_type": "process", "x": 300.0, "y": 140.0 },
                { "op": "add_node_presentation", "ref_id": "$n_dfd_store", "diagram_id": "$diag_dfd", "element_id": "$dfd_store", "node_type": "data_store", "x": 540.0, "y": 140.0 },
                { "op": "add_edge_presentation", "diagram_id": "$diag_dfd", "relation_id": "$rel_dfd_1", "kind": "data-flow", "source_node_id": "$n_dfd_ext", "target_node_id": "$n_dfd_proc", "label": "波次下发指令" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_dfd", "relation_id": "$rel_dfd_2", "kind": "data-flow", "source_node_id": "$n_dfd_proc", "target_node_id": "$n_dfd_store", "label": "锁库状态写入" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_dfd", "relation_id": "$rel_dfd_3", "kind": "data-flow", "source_node_id": "$n_dfd_store", "target_node_id": "$n_dfd_proc", "label": "温控状态反馈" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_dfd", "relation_id": "$rel_dfd_4", "kind": "data-flow", "source_node_id": "$n_dfd_proc", "target_node_id": "$n_dfd_ext", "label": "履约回执" },

                { "op": "create_diagram", "ref_id": "$diag_class", "kind": "class", "name": "L1 冷链波次领域类图", "level": "L1", "owner_package_id": "$pkg_domain" },
                { "op": "add_node_presentation", "ref_id": "$n_cls_policy", "diagram_id": "$diag_class", "element_id": "$el_policy", "node_type": "interface", "x": 100.0, "y": 60.0 },
                { "op": "add_node_presentation", "ref_id": "$n_cls_base", "diagram_id": "$diag_class", "element_id": "$el_base_strategy", "node_type": "abstract_class", "x": 100.0, "y": 240.0 },
                { "op": "add_node_presentation", "ref_id": "$n_cls_fefo", "diagram_id": "$diag_class", "element_id": "$el_fefo", "node_type": "class", "x": 100.0, "y": 420.0 },
                { "op": "add_node_presentation", "ref_id": "$n_cls_coord", "diagram_id": "$diag_class", "element_id": "$el_coordinator", "node_type": "service", "x": 420.0, "y": 60.0 },
                { "op": "add_node_presentation", "ref_id": "$n_cls_repo", "diagram_id": "$diag_class", "element_id": "$el_repo", "node_type": "class", "x": 720.0, "y": 60.0 },
                { "op": "add_node_presentation", "ref_id": "$n_cls_wave", "diagram_id": "$diag_class", "element_id": "$el_wave_plan", "node_type": "class", "x": 420.0, "y": 240.0 },
                { "op": "add_node_presentation", "ref_id": "$n_cls_bin", "diagram_id": "$diag_class", "element_id": "$el_bin", "node_type": "class", "x": 420.0, "y": 420.0 },
                { "op": "add_node_presentation", "ref_id": "$n_cls_status", "diagram_id": "$diag_class", "element_id": "$el_wave_status", "node_type": "enum", "x": 720.0, "y": 240.0 },
                { "op": "add_node_presentation", "ref_id": "$n_cls_temp", "diagram_id": "$diag_class", "element_id": "$el_temp_range", "node_type": "value_object", "x": 720.0, "y": 420.0 },
                { "op": "add_edge_presentation", "diagram_id": "$diag_class", "relation_id": "$rel_base_impl", "kind": "realization", "source_node_id": "$n_cls_base", "target_node_id": "$n_cls_policy", "label": "implements" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_class", "relation_id": "$rel_fefo_ext", "kind": "generalization", "source_node_id": "$n_cls_fefo", "target_node_id": "$n_cls_base", "label": "extends" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_class", "relation_id": "$rel_wave_comp_bin", "kind": "composition", "source_node_id": "$n_cls_wave", "target_node_id": "$n_cls_bin", "label": "assignedBins" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_class", "relation_id": "$rel_coord_agg_policy", "kind": "aggregation", "source_node_id": "$n_cls_coord", "target_node_id": "$n_cls_policy", "label": "allocationPolicy" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_class", "relation_id": "$rel_coord_assoc_repo", "kind": "association", "source_node_id": "$n_cls_coord", "target_node_id": "$n_cls_repo", "label": "auditRepository" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_class", "relation_id": "$rel_bin_dep_temp", "kind": "dependency", "source_node_id": "$n_cls_bin", "target_node_id": "$n_cls_temp", "label": "checks" },

                { "op": "create_diagram", "ref_id": "$diag_seq", "kind": "sequence", "name": "L1 波次锁库时序图", "level": "L1", "owner_package_id": "$pkg_app" },
                { "op": "add_node_presentation", "ref_id": "$n_seq_1", "diagram_id": "$diag_seq", "element_id": "$seq_coord", "node_type": "lifeline", "x": 80.0, "y": 40.0 },
                { "op": "add_node_presentation", "ref_id": "$n_seq_2", "diagram_id": "$diag_seq", "element_id": "$seq_bin", "node_type": "lifeline", "x": 320.0, "y": 40.0 },
                { "op": "add_node_presentation", "ref_id": "$n_seq_3", "diagram_id": "$diag_seq", "element_id": "$seq_pol", "node_type": "lifeline", "x": 560.0, "y": 40.0 },
                { "op": "add_edge_presentation", "diagram_id": "$diag_seq", "relation_id": "$rel_seq_1", "kind": "sync-message", "source_node_id": "$n_seq_1", "target_node_id": "$n_seq_2", "label": "isWithinTemp(targetTemp)", "y_offset": 120.0 },
                { "op": "add_edge_presentation", "diagram_id": "$diag_seq", "relation_id": "$rel_seq_2", "kind": "sync-message", "source_node_id": "$n_seq_1", "target_node_id": "$n_seq_3", "label": "allocate(waveId, binCode)", "y_offset": 190.0 },

                { "op": "create_diagram", "ref_id": "$diag_stm", "kind": "state-machine", "name": "L2 波次状态机图", "level": "L2", "owner_element_id": "$el_wave_plan" },
                { "op": "add_node_presentation", "ref_id": "$n_st_init", "diagram_id": "$diag_stm", "element_id": "$st_init", "node_type": "initial_state", "x": 60.0, "y": 140.0 },
                { "op": "add_node_presentation", "ref_id": "$n_st_pending", "diagram_id": "$diag_stm", "element_id": "$st_pending", "node_type": "state", "x": 200.0, "y": 120.0 },
                { "op": "add_node_presentation", "ref_id": "$n_st_locked", "diagram_id": "$diag_stm", "element_id": "$st_locked", "node_type": "state", "x": 440.0, "y": 120.0 },
                { "op": "add_node_presentation", "ref_id": "$n_st_final", "diagram_id": "$diag_stm", "element_id": "$st_final", "node_type": "final_state", "x": 660.0, "y": 140.0 },
                { "op": "add_edge_presentation", "diagram_id": "$diag_stm", "relation_id": "$rel_st_1", "kind": "transition", "source_node_id": "$n_st_init", "target_node_id": "$n_st_pending", "label": "create" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_stm", "relation_id": "$rel_st_2", "kind": "transition", "source_node_id": "$n_st_pending", "target_node_id": "$n_st_locked", "label": "lockWave [isWithinTemp]" },
                { "op": "add_edge_presentation", "diagram_id": "$diag_stm", "relation_id": "$rel_st_3", "kind": "transition", "source_node_id": "$n_st_locked", "target_node_id": "$n_st_final", "label": "finish" },

                { "op": "create_diagram", "ref_id": "$diag_er", "kind": "entity-relationship", "name": "L2 冷链锁库物理 ER 图", "level": "L2", "owner_package_id": "$pkg_infra" },
                { "op": "add_node_presentation", "ref_id": "$n_er_wave", "diagram_id": "$diag_er", "element_id": "$tbl_wave", "node_type": "table", "x": 100.0, "y": 120.0 },
                { "op": "add_node_presentation", "ref_id": "$n_er_bin", "diagram_id": "$diag_er", "element_id": "$tbl_bin", "node_type": "table", "x": 420.0, "y": 120.0 },
                { "op": "add_edge_presentation", "diagram_id": "$diag_er", "relation_id": "$rel_er_fk", "kind": "er-non-identifying", "source_node_id": "$n_er_bin", "target_node_id": "$n_er_wave", "label": "fk_wave_bin" }
            ]
        }),
    )
    .unwrap();

    let class_diag_id = model_batch["created_ids"]["$diag_class"]
        .as_str()
        .unwrap()
        .to_string();
    let uc_diag_id = model_batch["created_ids"]["$diag_uc"].as_str().unwrap().to_string();
    let dfd_diag_id = model_batch["created_ids"]["$diag_dfd"].as_str().unwrap().to_string();
    let seq_diag_id = model_batch["created_ids"]["$diag_seq"].as_str().unwrap().to_string();
    let stm_diag_id = model_batch["created_ids"]["$diag_stm"].as_str().unwrap().to_string();
    let er_diag_id = model_batch["created_ids"]["$diag_er"].as_str().unwrap().to_string();

    let wave_el_id = model_batch["created_ids"]["$el_wave_plan"]
        .as_str()
        .unwrap()
        .to_string();
    let temp_el_id = model_batch["created_ids"]["$el_temp_range"]
        .as_str()
        .unwrap()
        .to_string();
    let policy_el_id = model_batch["created_ids"]["$el_policy"]
        .as_str()
        .unwrap()
        .to_string();
    let coord_el_id = model_batch["created_ids"]["$el_coordinator"]
        .as_str()
        .unwrap()
        .to_string();

    // 通过 provision_ooad_member 补建 WavePlan.lockWave() 并绑定验收标准 AC-01..03 印证
    call_tool(
        "apply_batch",
        &json!({
            "path": p,
            "summary": "补建 WavePlan.lockWave() 方法并完成 AC-01..03 验收印证",
            "ops": [
                {
                    "op": "provision_ooad_member",
                    "requirement_id": fr_id,
                    "target_element_id": wave_el_id,
                    "kind": "method",
                    "member_dsl": "+ lockWave(): void"
                },
                {
                    "op": "upsert_requirement",
                    "id": fr_id,
                    "code": "FR-01",
                    "category": "functional",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "波次拣选分配与库位锁库",
                    "description": "调度员下发波次计划后，协调器调用分配策略完成冷链库位锁库。",
                    "source_clause_ids": [active_clause_ids[0]],
                    "acceptance_criteria": [{
                        "id": "ac-01",
                        "code": "AC-01",
                        "description": "正常温区内波次可成功锁定冷链库位并切换至 LOCKED 状态",
                        "verified_by_element_ids": [wave_el_id, coord_el_id]
                    }],
                    "ooad": {
                        "objects": [
                            { "term": "波次计划", "target": "WavePlan", "kind": "class", "element_id": wave_el_id }
                        ],
                        "behaviors": [{
                            "term": "锁定波次",
                            "member_dsl": "+ lockWave(): void",
                            "target_element_id": wave_el_id,
                            "member_name": "lockWave",
                            "kind": "method"
                        }],
                        "attributes": [{
                            "term": "波次编号",
                            "member_dsl": "- waveId: String",
                            "target_element_id": wave_el_id,
                            "member_name": "waveId",
                            "kind": "attribute"
                        }],
                        "metrics": []
                    }
                },
                {
                    "op": "upsert_requirement",
                    "id": br_id,
                    "code": "BR-01",
                    "category": "business_rule",
                    "priority": "P0",
                    "status": "confirmed",
                    "title": "冷链温控超限禁止锁库规则",
                    "description": "库位实时温度超出波次目标温区时必须中断锁库并允许降级改派。",
                    "source_clause_ids": [active_clause_ids[1]],
                    "acceptance_criteria": [{
                        "id": "ac-02",
                        "code": "AC-02",
                        "description": "温区校验方法可精确识别超限温度并拒绝锁库",
                        "verified_by_element_ids": [temp_el_id]
                    }],
                    "ooad": {
                        "objects": [
                            { "term": "温区范围", "target": "TempRange", "kind": "value_object", "element_id": temp_el_id }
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
                    "priority": "P1",
                    "status": "confirmed",
                    "title": "策略热插拔与低延迟响应约束",
                    "description": "分配策略需通过端口接口解耦，锁库校验延迟 < 100ms。",
                    "source_clause_ids": [active_clause_ids[2]],
                    "acceptance_criteria": [{
                        "id": "ac-03",
                        "code": "AC-03",
                        "description": "通过 AllocationPolicy 接口解耦具体策略并支持降级扩展",
                        "verified_by_element_ids": [policy_el_id]
                    }],
                    "ooad": {
                        "objects": [
                            { "term": "分配策略接口", "target": "AllocationPolicy", "kind": "interface", "element_id": policy_el_id }
                        ],
                        "behaviors": [],
                        "attributes": [],
                        "metrics": [{ "label": "锁库响应耗时", "value": "< 100ms" }]
                    }
                }
            ]
        }),
    )
    .unwrap();

    // 对所有 6 张图执行 auto_layout
    for diag_id in [
        &uc_diag_id,
        &dfd_diag_id,
        &class_diag_id,
        &seq_diag_id,
        &stm_diag_id,
        &er_diag_id,
    ] {
        call_tool(
            "auto_layout",
            &json!({ "path": p, "diagram_id": diag_id, "preserve_pinned": true }),
        )
        .unwrap();
    }

    // 校验全量规则与全链路闭环
    let val_report = call_tool("validate_project", &json!({ "path": p })).unwrap();
    assert_eq!(val_report["error_count"], 0, "规则校验存在错误: {val_report}");
    assert_eq!(val_report["metrics"]["clause_decomposition_rate"], 1.0);
    assert_eq!(val_report["metrics"]["requirement_confirmation_rate"], 1.0);
    assert_eq!(val_report["metrics"]["deep_coverage_rate"], 1.0);
    assert_eq!(val_report["metrics"]["ac_verification_rate"], 1.0);

    // 验证 architecture_overview 展示完整全局架构
    let overview_before = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "architecture_overview" }),
    )
    .unwrap();
    assert_eq!(overview_before["packages"].as_array().unwrap().len(), 4);
    assert_eq!(overview_before["state_machines"].as_array().unwrap().len(), 1);
    assert!(overview_before["types"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "WaveCoordinator"));

    // ========================================================================
    // 阶段 3：导出纯 Java 模块与本机 JDK 21 实测编译
    // ========================================================================
    let java_src_dir = dir.path().join("wms_java_src");
    let export_res = call_tool(
        "export_code",
        &json!({
            "path": p,
            "out_dir": java_src_dir.to_str().unwrap(),
            "lang": "java",
            "base_package": "com.coldchain.wms"
        }),
    )
    .unwrap();
    let exported_files = export_res["files"].as_array().unwrap();
    assert_eq!(exported_files.len(), 9);

    // 断言无任何 pom.xml / build.gradle / xml 构建配置文件
    let disk_files = collect_all_files(&java_src_dir);
    assert_eq!(disk_files.len(), 9);
    for file in &disk_files {
        assert_eq!(
            file.extension().and_then(|e| e.to_str()),
            Some("java"),
            "发现非 .java 构建配置污染: {}",
            file.display()
        );
        let fname = file.file_name().unwrap().to_str().unwrap();
        assert_ne!(fname, "pom.xml");
        assert_ne!(fname, "build.gradle");
    }

    // 调用本机 JDK 21 javac.exe 编译导出的全部 .java 文件
    let stage3_classes = dir.path().join("stage3_classes");
    fs::create_dir_all(&stage3_classes).unwrap();
    let javac = find_jdk_tool("javac.exe");
    let mut cmd3 = Command::new(&javac);
    cmd3.arg("-encoding").arg("UTF-8").arg("-d").arg(&stage3_classes);
    for file in &disk_files {
        cmd3.arg(file);
    }
    let out3 = cmd3.output().expect("应能调用本机 JDK 21 javac.exe");
    assert!(
        out3.status.success(),
        "阶段 3 导出的纯 Java 模块编译失败:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out3.stdout),
        String::from_utf8_lossy(&out3.stderr)
    );

    // ========================================================================
    // 阶段 4：Agent 依据设计开发业务实现 + 遇到超温异常扩展架构 + 本机实测运行验证
    // ========================================================================
    let domain_dir = java_src_dir.join("com/coldchain/wms/domain");
    let app_dir = java_src_dir.join("com/coldchain/wms/application");
    let infra_dir = java_src_dir.join("com/coldchain/wms/infrastructure");

    // 4.1 补全现有设计类的业务实现（保留 @modelElement Javadoc 标签）
    fs::write(
        domain_dir.join("TempRange.java"),
        format!(
            "package com.coldchain.wms.domain;\n\n\
            /**\n * @modelElement {temp_el_id}\n */\n\
            public record TempRange(double minCelsius, double maxCelsius) {{\n\
                public boolean contains(double tempCelsius) {{\n\
                    return tempCelsius >= minCelsius && tempCelsius <= maxCelsius;\n\
                }}\n\
            }}\n"
        ),
    )
    .unwrap();

    let bin_el_id = model_batch["created_ids"]["$el_bin"].as_str().unwrap();
    fs::write(
        domain_dir.join("StorageBin.java"),
        format!(
            "package com.coldchain.wms.domain;\n\n\
            /**\n * @modelElement {bin_el_id}\n */\n\
            public class StorageBin {{\n\
                private String binCode;\n\
                private double currentTempCelsius;\n\
                private boolean locked = false;\n\n\
                public StorageBin(String binCode, double currentTempCelsius) {{\n\
                    this.binCode = binCode;\n\
                    this.currentTempCelsius = currentTempCelsius;\n\
                }}\n\n\
                public boolean lockBin() {{\n\
                    this.locked = true;\n\
                    return true;\n\
                }}\n\n\
                public boolean isWithinTemp(TempRange range) {{\n\
                    return range.contains(this.currentTempCelsius);\n\
                }}\n\n\
                public String readBinCode() {{ return binCode; }}\n\
                public double readCurrentTemp() {{ return currentTempCelsius; }}\n\
                public boolean isBinLocked() {{ return locked; }}\n\
            }}\n"
        ),
    )
    .unwrap();

    fs::write(
        domain_dir.join("WavePlan.java"),
        format!(
            "package com.coldchain.wms.domain;\n\n\
            import java.util.ArrayList;\n\
            import java.util.List;\n\n\
            /**\n * @modelElement {wave_el_id}\n */\n\
            public class WavePlan {{\n\
                private String waveId;\n\
                private WaveStatus status;\n\
                private TempRange targetTemp;\n\
                private List<StorageBin> assignedBins = new ArrayList<>();\n\n\
                public WavePlan(String waveId, TempRange targetTemp) {{\n\
                    this.waveId = waveId;\n\
                    this.targetTemp = targetTemp;\n\
                    this.status = WaveStatus.PENDING;\n\
                }}\n\n\
                public void lockWave() {{\n\
                    this.status = WaveStatus.LOCKED;\n\
                }}\n\n\
                public String readWaveId() {{ return waveId; }}\n\
                public WaveStatus readStatus() {{ return status; }}\n\
                public TempRange readTargetTemp() {{ return targetTemp; }}\n\
                public List<StorageBin> readAssignedBins() {{ return assignedBins; }}\n\
            }}\n"
        ),
    )
    .unwrap();

    let fefo_el_id = model_batch["created_ids"]["$el_fefo"].as_str().unwrap();
    fs::write(
        domain_dir.join("DefaultFefoStrategy.java"),
        format!(
            "package com.coldchain.wms.domain;\n\n\
            /**\n * @modelElement {fefo_el_id}\n */\n\
            public class DefaultFefoStrategy extends BaseStrategy {{\n\
                @Override\n\
                public boolean allocate(String waveId, String binCode) {{\n\
                    return waveId != null && !waveId.isBlank() && binCode != null && !binCode.isBlank();\n\
                }}\n\
            }}\n"
        ),
    )
    .unwrap();

    let repo_el_id = model_batch["created_ids"]["$el_repo"].as_str().unwrap();
    fs::write(
        infra_dir.join("WaveAuditRepository.java"),
        format!(
            "package com.coldchain.wms.infrastructure;\n\n\
            /**\n * @modelElement {repo_el_id}\n */\n\
            public class WaveAuditRepository {{\n\
                private int auditCount = 0;\n\n\
                public void recordLock(String waveId, String binCode) {{\n\
                    this.auditCount++;\n\
                }}\n\n\
                public int readAuditCount() {{ return auditCount; }}\n\
            }}\n"
        ),
    )
    .unwrap();

    // 4.2 Agent 针对冷链超温异常场景新增架构类型与方法
    // (1) com/coldchain/wms/domain/TemperatureBreachException.java
    fs::write(
        domain_dir.join("TemperatureBreachException.java"),
        r#"package com.coldchain.wms.domain;

/**
 * 冷链库位温控超限异常。
 */
public class TemperatureBreachException extends RuntimeException {
    private String binCode;
    private double actualTemp;

    public TemperatureBreachException(String binCode, double actualTemp, String message) {
        super(message);
        this.binCode = binCode;
        this.actualTemp = actualTemp;
    }

    public String formatBreachAlert() {
        return "BREACH[" + binCode + "]@" + actualTemp;
    }
}
"#,
    )
    .unwrap();

    // (2) com/coldchain/wms/domain/ColdStorageFallbackStrategy.java (implements AllocationPolicy)
    fs::write(
        domain_dir.join("ColdStorageFallbackStrategy.java"),
        r#"package com.coldchain.wms.domain;

import com.coldchain.wms.application.port.AllocationPolicy;

/**
 * 超温异常场景下的备用冷库降级分配策略。
 */
public class ColdStorageFallbackStrategy implements AllocationPolicy {
    private String backupZoneCode = "ZONE-BACKUP-MINUS25";

    @Override
    public boolean allocate(String waveId, String binCode) {
        return waveId != null && binCode != null;
    }

    @Override
    public String strategyName() {
        return "COLD_STORAGE_FALLBACK:" + backupZoneCode;
    }
}
"#,
    )
    .unwrap();

    // (3) 更新 WaveCoordinator：接入超温异常抛出 + 新增字段 fallbackStrategy + 新增方法 rerouteColdChain
    fs::write(
        app_dir.join("WaveCoordinator.java"),
        format!(
            r#"package com.coldchain.wms.application;

import com.coldchain.wms.application.port.AllocationPolicy;
import com.coldchain.wms.domain.ColdStorageFallbackStrategy;
import com.coldchain.wms.domain.StorageBin;
import com.coldchain.wms.domain.TemperatureBreachException;
import com.coldchain.wms.domain.WavePlan;
import com.coldchain.wms.infrastructure.WaveAuditRepository;

/**
 * @modelElement {coord_el_id}
 */
public class WaveCoordinator {{
    private AllocationPolicy allocationPolicy;
    private WaveAuditRepository auditRepository;
    private ColdStorageFallbackStrategy fallbackStrategy;

    public WaveCoordinator(
            AllocationPolicy allocationPolicy,
            WaveAuditRepository auditRepository) {{
        this.allocationPolicy = allocationPolicy;
        this.auditRepository = auditRepository;
        this.fallbackStrategy = new ColdStorageFallbackStrategy();
    }}

    public boolean dispatchWave(WavePlan wave, StorageBin bin) {{
        if (!bin.isWithinTemp(wave.readTargetTemp())) {{
            throw new TemperatureBreachException(
                    bin.readBinCode(),
                    bin.readCurrentTemp(),
                    "冷链温度越限，拒绝锁定库位 " + bin.readBinCode());
        }}
        if (!allocationPolicy.allocate(wave.readWaveId(), bin.readBinCode())) {{
            return false;
        }}
        bin.lockBin();
        wave.lockWave();
        wave.readAssignedBins().add(bin);
        auditRepository.recordLock(wave.readWaveId(), bin.readBinCode());
        return true;
    }}

    public String rerouteColdChain(String waveId, String targetZone) {{
        boolean ok = fallbackStrategy.allocate(waveId, targetZone);
        if (!ok) {{
            throw new IllegalStateException("降级改派失败");
        }}
        return fallbackStrategy.strategyName() + "->" + targetZone;
    }}
}}
"#
        ),
    )
    .unwrap();

    // (4) 编写无外部依赖的纯 Java 验证入口 WmsVerificationMain.java
    let main_java_path = java_src_dir.join("com/coldchain/wms/WmsVerificationMain.java");
    fs::write(
        &main_java_path,
        r#"package com.coldchain.wms;

import com.coldchain.wms.application.WaveCoordinator;
import com.coldchain.wms.domain.DefaultFefoStrategy;
import com.coldchain.wms.domain.StorageBin;
import com.coldchain.wms.domain.TempRange;
import com.coldchain.wms.domain.TemperatureBreachException;
import com.coldchain.wms.domain.WavePlan;
import com.coldchain.wms.domain.WaveStatus;
import com.coldchain.wms.infrastructure.WaveAuditRepository;

public class WmsVerificationMain {
    public static void main(String[] args) {
        WaveAuditRepository repo = new WaveAuditRepository();
        WaveCoordinator coordinator = new WaveCoordinator(new DefaultFefoStrategy(), repo);
        TempRange deepFreeze = new TempRange(-22.0, -15.0);

        // 场景 A：正常温区波次拣选锁库
        WavePlan okWave = new WavePlan("WAVE-2026-001", deepFreeze);
        StorageBin okBin = new StorageBin("BIN-A01", -18.5);
        boolean dispatched = coordinator.dispatchWave(okWave, okBin);
        if (!dispatched || okWave.readStatus() != WaveStatus.LOCKED || !okBin.isBinLocked()) {
            throw new AssertionError("正常冷链锁库验证失败");
        }
        if (repo.readAuditCount() != 1) {
            throw new AssertionError("审计记录计数异常");
        }

        // 场景 B：超温库位触发 TemperatureBreachException 并执行降级策略
        WavePlan hotWave = new WavePlan("WAVE-2026-002", deepFreeze);
        StorageBin hotBin = new StorageBin("BIN-B09", -7.5);
        boolean caughtBreach = false;
        try {
            coordinator.dispatchWave(hotWave, hotBin);
        } catch (TemperatureBreachException ex) {
            caughtBreach = ex.formatBreachAlert().contains("BIN-B09");
            String routeResult = coordinator.rerouteColdChain(hotWave.readWaveId(), "ZONE-C02");
            if (!routeResult.contains("COLD_STORAGE_FALLBACK") || !routeResult.contains("ZONE-C02")) {
                throw new AssertionError("冷链降级改派结果异常: " + routeResult);
            }
        }
        if (!caughtBreach || hotBin.isBinLocked() || hotWave.readStatus() != WaveStatus.PENDING) {
            throw new AssertionError("超温异常拦截失败");
        }

        System.out.println("WMS_E2E_VERIFIED_OK");
    }
}
"#,
    )
    .unwrap();

    // 编译并实际运行 WmsVerificationMain
    let stage4_classes = dir.path().join("stage4_classes");
    fs::create_dir_all(&stage4_classes).unwrap();
    let all_stage4_java = collect_all_files(&java_src_dir);
    let mut cmd4_compile = Command::new(&javac);
    cmd4_compile
        .arg("-encoding")
        .arg("UTF-8")
        .arg("-d")
        .arg(&stage4_classes);
    for file in &all_stage4_java {
        cmd4_compile.arg(file);
    }
    let out4_compile = cmd4_compile.output().expect("应能调用 javac.exe 编译阶段 4 代码");
    assert!(
        out4_compile.status.success(),
        "阶段 4 Java 编译失败:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out4_compile.stdout),
        String::from_utf8_lossy(&out4_compile.stderr)
    );

    let java_exe = find_jdk_tool("java.exe");
    let out4_run = Command::new(&java_exe)
        .arg("-cp")
        .arg(&stage4_classes)
        .arg("com.coldchain.wms.WmsVerificationMain")
        .output()
        .expect("应能调用 java.exe 运行 WmsVerificationMain");
    let run_stdout = String::from_utf8_lossy(&out4_run.stdout);
    assert!(
        out4_run.status.success(),
        "WmsVerificationMain 运行退出码非 0:\nstdout:\n{run_stdout}\nstderr:\n{}",
        String::from_utf8_lossy(&out4_run.stderr)
    );
    assert!(
        run_stdout.contains("WMS_E2E_VERIFIED_OK"),
        "WmsVerificationMain 输出不符合预期: {run_stdout}"
    );

    // ========================================================================
    // 阶段 5：反黑盒（偏离检查 -> 反向同步上图 -> SVG 验证 -> 人类回滚把控）
    // ========================================================================
    // 记录同步前的类图节点数与边数
    let diag_before_sync = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "diagram", "diagram_id": class_diag_id }),
    )
    .unwrap();
    let before_node_count = diag_before_sync["diagram"]["nodes"].as_array().unwrap().len();
    let before_edge_count = diag_before_sync["diagram"]["edges"].as_array().unwrap().len();

    // 5.1 删除测试驱动入口 WmsVerificationMain.java 后调用 sync_code(mode="check")
    fs::remove_file(&main_java_path).unwrap();
    let check_report = call_tool(
        "sync_code",
        &json!({
            "path": p,
            "src_dir": java_src_dir.to_str().unwrap(),
            "mode": "check",
            "lang": "java",
            "base_package": "com.coldchain.wms",
            "target_diagram_id": class_diag_id
        }),
    )
    .unwrap();
    assert_eq!(check_report["in_sync"], false);
    let added = check_report["added_in_code"].as_array().unwrap();
    assert!(
        added.iter().any(|d| {
            d["category"] == "added_type"
                && d["target"] == "com.coldchain.wms.domain.TemperatureBreachException"
        }),
        "未捕获新增异常类 TemperatureBreachException: {added:?}"
    );
    assert!(
        added.iter().any(|d| {
            d["category"] == "added_type"
                && d["target"] == "com.coldchain.wms.domain.ColdStorageFallbackStrategy"
        }),
        "未捕获新增降级策略类 ColdStorageFallbackStrategy: {added:?}"
    );
    assert!(
        added.iter().any(|d| {
            d["category"] == "added_method"
                && d["target"].as_str().unwrap().contains("WaveCoordinator.rerouteColdChain")
        }),
        "未捕获 WaveCoordinator 新增方法 rerouteColdChain: {added:?}"
    );
    assert!(
        added.iter().any(|d| {
            d["category"] == "added_relation"
                && d["target"] == "ColdStorageFallbackStrategy implements AllocationPolicy"
        }),
        "未捕获新增实现关系: {added:?}"
    );

    // 5.2 调用 sync_code(mode="apply", auto_layout=true) 原子反向同步上图
    let sync_apply = call_tool(
        "sync_code",
        &json!({
            "path": p,
            "src_dir": java_src_dir.to_str().unwrap(),
            "mode": "apply",
            "lang": "java",
            "base_package": "com.coldchain.wms",
            "target_diagram_id": class_diag_id,
            "auto_layout": true
        }),
    )
    .unwrap();
    assert!(sync_apply["applied_ops_count"].as_u64().unwrap() > 0);
    assert_eq!(sync_apply["diagram_id"], class_diag_id);
    let sync_journal_id = sync_apply["journal_id"]
        .as_str()
        .expect("sync_code(mode=apply) 必须生成可回滚的 journal_id")
        .to_string();

    // 5.3 通过 query_project 校验新类/构造型/实现关系/方法/SVG 渲染与规则校验
    let elements_after_sync = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "elements", "kind": "class" }),
    )
    .unwrap();
    let cls_list = elements_after_sync["elements"].as_array().unwrap();
    let exc_el = cls_list
        .iter()
        .find(|e| e["name"] == "TemperatureBreachException")
        .expect("模型中应同步写入 TemperatureBreachException");
    assert_eq!(exc_el["agent_added"], true);
    assert!(exc_el["stereotypes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "exception"));

    let fallback_el = cls_list
        .iter()
        .find(|e| e["name"] == "ColdStorageFallbackStrategy")
        .expect("模型中应同步写入 ColdStorageFallbackStrategy");
    assert_eq!(fallback_el["agent_added"], true);
    let fallback_id = fallback_el["id"].as_str().unwrap();

    let relations_after_sync = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "relations", "kind": "realization" }),
    )
    .unwrap();
    assert!(
        relations_after_sync["relations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["source_id"] == fallback_id && r["target_id"] == policy_el_id),
        "模型中应新增 ColdStorageFallbackStrategy -> AllocationPolicy 的 Realization 关系"
    );

    let coord_after_sync = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "elements", "element_id": coord_el_id }),
    )
    .unwrap();
    assert!(coord_after_sync["elements"][0]["operations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|op| op["name"] == "rerouteColdChain"));

    let svg_after_sync = call_tool(
        "export_diagram",
        &json!({ "path": p, "diagram_id": class_diag_id, "format": "svg" }),
    )
    .unwrap();
    let svg_content = svg_after_sync["content"].as_str().unwrap();
    assert!(svg_content.contains("<svg"));
    assert!(svg_content.contains("TemperatureBreachException"));
    assert!(svg_content.contains("ColdStorageFallbackStrategy"));
    assert!(svg_content.contains("AllocationPolicy"));
    assert!(svg_content.contains("rerouteColdChain"));

    let val_after_sync = call_tool("validate_project", &json!({ "path": p })).unwrap();
    assert_eq!(val_after_sync["error_count"], 0);

    // 5.4 人类专家不认可该黑盒改动时，调用 rollback_journal 回滚 sync_code 生成的 journal_id
    call_tool(
        "rollback_journal",
        &json!({ "path": p, "journal_id": sync_journal_id }),
    )
    .unwrap();

    let diag_after_rb = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "diagram", "diagram_id": class_diag_id }),
    )
    .unwrap();
    assert_eq!(
        diag_after_rb["diagram"]["nodes"].as_array().unwrap().len(),
        before_node_count
    );
    assert_eq!(
        diag_after_rb["diagram"]["edges"].as_array().unwrap().len(),
        before_edge_count
    );

    let overview_after_rb = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "architecture_overview" }),
    )
    .unwrap();
    let rb_type_names: Vec<&str> = overview_after_rb["types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(!rb_type_names.contains(&"TemperatureBreachException"));
    assert!(!rb_type_names.contains(&"ColdStorageFallbackStrategy"));

    let coord_after_rb = call_tool(
        "query_project",
        &json!({ "path": p, "scope": "elements", "element_id": coord_el_id }),
    )
    .unwrap();
    assert!(!coord_after_rb["elements"][0]["operations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|op| op["name"] == "rerouteColdChain"));
}
