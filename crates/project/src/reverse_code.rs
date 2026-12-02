//! Java 21 (Spring Boot / MyBatis-Plus) + SQL DDL (Flyway) 四阶金字塔黑盒逆向引擎。
//!
//! 将庞大黑盒源码仓（如 Spring Boot 微服务 + Flyway 迁移脚本）自动逆向为分层清晰的
//! `L0 ➔ L1 ➔ L2` 灰盒领域模型与零交叉图表视图：
//! 1. **阶段 1**：SQL DDL 演进合并解析器（自然数字版本排序、`CREATE TABLE` + `ALTER TABLE` 合并、
//!    `DROP TABLE` / `DROP FOREIGN KEY` 演进跟踪与谨慎外键推断）；
//! 2. **阶段 2**：富语义 Java + Spring/MyBatis 解析器（Javadoc 中文摘要、词根词典回退、
//!    HTTP `@*Mapping` 端点与前置鉴权提取、`@TableName` 表映射、构造器/字段依赖注入、方法体调用链、
//!    样板访问器剥离与 `InfraGlue`/`Mapper` 噪音折叠）；
//! 3. **阶段 3**：纵向业务子域聚类与 `L0 ➔ L1 ➔ L2` 金字塔自动布局图表生成；
//! 4. **阶段 4**：架构异味检出（`cyclic_domain`、`god_class`、`orphan_table`、
//!    `direct_controller_mapper`、`unmapped_semantics`）。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use astahrust_diagram::auto_layout_diagram;
use astahrust_model::{
    AcceptanceCriterion, AttributeDef, ColumnDef, DiagramDocument, DiagramKind, DiagramLevel,
    EdgePresentation, EdgeRouteStyle, ErCardinality, ErDisplayMode, JournalActor, JournalEntry,
    ModelLayer, NodePresentation, NodeViewOptions, OperationDef, PackageNode, ParameterDef,
    ProjectDocument, RelationEnd, RelationKind, RequirementCategory, RequirementPriority,
    RequirementSpec, RequirementStatus, SemanticElement, SemanticKind, SemanticRelation,
    StateBehaviors, Visibility,
};
use serde::{Deserialize, Serialize};

use crate::gap_analysis::{
    is_design_codable_kind, is_gap_summary_node, is_reversed_core_kind, is_reversed_element,
    is_reversed_package,
};
use crate::gap_visual::{prune_gap_visual_diagrams, rebuild_gap_visual_diagrams};
use crate::java_code::{
    collect_java_files_recursive, infer_multiplicity_from_type, is_builtin_scalar_or_jdk,
    normalize_java_type_str, semantic_kind_to_node_type, simplify_type_fqn, skip_ws,
    split_top_level_comma, split_top_level_comma_with_brackets, starts_with_kw,
    strip_generics_and_parens, tokenize_header, unwrap_container_type,
};
use crate::store::{current_utc_timestamp, ProjectError};

// ============================================================================
// 公开 API 与报告数据结构
// ============================================================================

fn default_true_opt() -> bool {
    true
}

/// Java + SQL 逆向工程引擎配置选项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReverseCodeOptions {
    #[serde(default)]
    pub sql_dir: Option<PathBuf>,
    #[serde(default)]
    pub base_package: Option<String>,
    #[serde(default)]
    pub project_name: Option<String>,
    #[serde(default)]
    pub max_nodes_per_diagram: Option<usize>,
    /// 逆向完成后是否自动执行 `Design <-> Reversed` 语义桥接，默认 `true`。
    #[serde(default = "default_true_opt")]
    pub auto_bridge: bool,
}

impl Default for ReverseCodeOptions {
    fn default() -> Self {
        Self {
            sql_dir: None,
            base_package: None,
            project_name: None,
            max_nodes_per_diagram: None,
            auto_bridge: true,
        }
    }
}

/// 逆向阶段自动检出的架构异味与技术债线索。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchitectureSmell {
    pub kind: String,
    pub severity: String,
    pub target: String,
    pub message: String,
}

/// Java + SQL 四阶逆向工程执行报告。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReverseCodeReport {
    pub project_name: String,
    pub scanned_java_files: usize,
    pub scanned_sql_files: usize,
    pub table_count: usize,
    pub business_domain_count: usize,
    pub core_element_count: usize,
    pub folded_noise_count: usize,
    pub generated_diagrams: Vec<String>,
    pub l0_diagram_ids: Vec<String>,
    pub l1_diagram_ids: Vec<String>,
    pub l2_diagram_ids: Vec<String>,
    pub pending_enrichment_count: usize,
    pub bridged_design_count: usize,
    pub architecture_smells: Vec<ArchitectureSmell>,
}

/// 从 Java + SQL 源码目录创建全新 [`ProjectDocument`] 并执行四阶金字塔逆向建模。
pub fn reverse_java_sql_to_new_project(
    src_dir: &Path,
    opts: &ReverseCodeOptions,
) -> Result<(ProjectDocument, ReverseCodeReport), ProjectError> {
    let project_name = resolve_project_name(src_dir, opts);
    let mut doc = ProjectDocument::new("", &project_name, "Java + SQL 四阶金字塔黑盒逆向模型");
    doc.id = doc.allocate_id("proj");
    doc.logical_name = Some(format!("{project_name} 逆向架构模型"));
    let report = reverse_java_sql_into_project(&mut doc, src_dir, opts)?;
    Ok((doc, report))
}

/// 将 Java + SQL 源码目录逆向建模结果增量写入既有 [`ProjectDocument`]（支持幂等无损刷新）。
pub fn reverse_java_sql_into_project(
    doc: &mut ProjectDocument,
    src_dir: &Path,
    opts: &ReverseCodeOptions,
) -> Result<ReverseCodeReport, ProjectError> {
    if !src_dir.exists() {
        return Err(ProjectError::NotFound(format!(
            "Java 源码目录不存在: {}",
            src_dir.display()
        )));
    }

    let project_name = resolve_project_name(src_dir, opts);
    if doc.name.trim().is_empty() {
        doc.name = project_name.clone();
    }
    let max_nodes = opts.max_nodes_per_diagram.unwrap_or(8).clamp(4, 12);

    // ------------------------------------------------------------------------
    // 阶段 0：提取已有 Reversed 空间身份缓存并无损清理旧 Reversed 数据
    // ------------------------------------------------------------------------
    let mut preserved_cache = extract_and_prune_reversed_layer(doc);
    let was_diagrams_empty = doc.diagrams.is_empty();

    // ------------------------------------------------------------------------
    // 阶段 1：SQL DDL 演进合并解析
    // ------------------------------------------------------------------------
    let sql_dir_opt = detect_sql_dir(src_dir, opts.sql_dir.as_deref())?;
    let sql_files = match sql_dir_opt {
        Some(ref dir) => collect_sql_files_sorted(dir)?,
        None => Vec::new(),
    };
    let scanned_sql_files = sql_files.len();
    let mut parsed_tables = parse_sql_evolution(&sql_files)?;
    infer_implicit_foreign_keys(&mut parsed_tables);

    // ------------------------------------------------------------------------
    // 阶段 2：富语义 Java + Spring/MyBatis 解析
    // ------------------------------------------------------------------------
    let mut java_files = Vec::new();
    collect_java_files_recursive(src_dir, src_dir, &mut java_files)?;
    java_files.sort_by(|a, b| a.0.cmp(&b.0));
    let scanned_java_files = java_files.len();

    let mut rich_types: Vec<RichJavaType> = Vec::new();
    for (rel_path, abs_path) in &java_files {
        let content = fs::read_to_string(abs_path)?;
        rich_types.extend(parse_rich_java_file(rel_path, &content));
    }

    // 剥离与字段同名的样板 getter/setter/is 访问器
    for ty in &mut rich_types {
        strip_boilerplate_accessors(ty);
    }

    // ------------------------------------------------------------------------
    // 阶段 3：纵向子域聚类、语义物化与 L0 -> L1 -> L2 图表生成
    // ------------------------------------------------------------------------
    let base_pkg = detect_base_package(&rich_types, opts.base_package.as_deref());
    let mut model = build_domain_model(
        doc,
        src_dir,
        &base_pkg,
        &parsed_tables,
        &rich_types,
        &mut preserved_cache,
    );

    let (generated_diagrams, l0_ids, l1_ids, l2_ids) =
        build_pyramid_diagrams(doc, &mut model, max_nodes)?;

    // ------------------------------------------------------------------------
    // 阶段 4：自动语义桥接与架构异味检出
    // ------------------------------------------------------------------------
    if opts.auto_bridge {
        auto_bridge_design_and_reversed(doc);
    }
    let bridged_design_count = doc
        .elements
        .values()
        .filter(|el| !is_reversed_element(doc, el) && !el.realized_by_ids.is_empty())
        .count();

    let smells = detect_architecture_smells(&model, &parsed_tables, doc);

    // 仅在原本没有图表（全新空项目或纯逆向刷新）时设置默认打开/焦点图表，绝不抢占正向设计项目焦点
    if was_diagrams_empty {
        if doc.active_diagram_id.is_none() {
            doc.active_diagram_id =
                l0_ids.first().cloned().or_else(|| generated_diagrams.first().cloned());
        }
        for l0_id in &l0_ids {
            if !doc.open_diagram_ids.contains(l0_id) {
                doc.open_diagram_ids.push(l0_id.clone());
            }
        }
    }

    // 若存在正向设计元素，重建双空间可视化差距图（80_gap_views）
    let has_design_elements = doc.elements.values().any(|el| {
        !is_reversed_element(doc, el)
            && !is_gap_summary_node(el)
            && is_design_codable_kind(el.kind)
    });
    if has_design_elements {
        rebuild_gap_visual_diagrams(doc);
    }

    doc.validate_invariants()
        .map_err(ProjectError::InvariantViolation)?;

    Ok(ReverseCodeReport {
        project_name,
        scanned_java_files,
        scanned_sql_files,
        table_count: parsed_tables.len(),
        business_domain_count: model.business_domains.len(),
        core_element_count: model.core_element_count,
        folded_noise_count: model.folded_noise_count,
        generated_diagrams,
        l0_diagram_ids: l0_ids,
        l1_diagram_ids: l1_ids,
        l2_diagram_ids: l2_ids,
        pending_enrichment_count: model.pending_enrichment_count,
        bridged_design_count,
        architecture_smells: smells,
    })
}

fn resolve_project_name(src_dir: &Path, opts: &ReverseCodeOptions) -> String {
    if let Some(name) = opts.project_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        return name.to_string();
    }
    // 跳过通用的 src/main/java 目录名，向上取更有意义的模块名
    for anc in src_dir.ancestors() {
        if let Some(name) = anc.file_name().and_then(|n| n.to_str()) {
            if !matches!(name, "java" | "main" | "src" | "business" if anc == src_dir) {
                if !matches!(name, "java" | "main" | "src") {
                    return name.to_string();
                }
            }
        }
    }
    src_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ReverseProject")
        .to_string()
}

// ============================================================================
// 双语词根字典与语义注释提取
// ============================================================================

const ROOT_DICT: &[(&str, &str)] = &[
    ("Account", "账户"),
    ("Auth", "认证"),
    ("Authentication", "身份认证"),
    ("Authorization", "权限授权"),
    ("Login", "登录"),
    ("Credential", "凭证"),
    ("Session", "会话"),
    ("Token", "令牌"),
    ("Caller", "调用方"),
    ("Identity", "身份"),
    ("Subject", "受照护主体"),
    ("ServiceSubject", "服务主体"),
    ("Alert", "告警"),
    ("Risk", "风险"),
    ("Handling", "处置"),
    ("Evidence", "证据"),
    ("Candidate", "候选"),
    ("Observation", "观测"),
    ("Anomaly", "异常"),
    ("Snapshot", "快照"),
    ("Night", "夜间"),
    ("Episode", "事件段"),
    ("Contact", "联系人"),
    ("Party", "参与方"),
    ("Device", "设备"),
    ("Binding", "绑定"),
    ("Transfer", "过户"),
    ("Simulate", "模拟"),
    ("Agent", "智能体"),
    ("Turn", "对话轮次"),
    ("Intent", "意图"),
    ("Memory", "记忆"),
    ("Projection", "投影"),
    ("Order", "订单"),
    ("Sales", "销售"),
    ("Trade", "交易"),
    ("Pay", "支付"),
    ("Payment", "支付"),
    ("Attempt", "支付尝试"),
    ("Callback", "回调"),
    ("Refund", "退款"),
    ("Quota", "配额"),
    ("Entitlement", "权益"),
    ("Product", "产品"),
    ("Point", "积分"),
    ("Points", "积分"),
    ("Redemption", "兑换"),
    ("Redeem", "兑换"),
    ("Referral", "推荐"),
    ("Activity", "活动"),
    ("Registration", "报名"),
    ("Group", "社群拼团"),
    ("Campaign", "拼团活动"),
    ("Join", "参团"),
    ("Member", "成员"),
    ("Voucher", "代金券"),
    ("Participation", "参与"),
    ("Content", "内容"),
    ("Catalog", "目录"),
    ("License", "授权许可"),
    ("Interaction", "互动"),
    ("Target", "目标"),
    ("Tongue", "舌象"),
    ("Capture", "采集"),
    ("Profile", "画像"),
    ("Fact", "事实"),
    ("Tag", "标签"),
    ("Dictionary", "字典"),
    ("Feedback", "反馈"),
    ("Ad", "广告"),
    ("Ads", "广告"),
    ("Advertiser", "广告主"),
    ("Budget", "预算"),
    ("Creative", "创意"),
    ("Plan", "投放计划"),
    ("Billing", "计费"),
    ("Announcement", "公告"),
    ("Ops", "运营"),
    ("Admin", "管理"),
    ("Release", "发布"),
    ("Parameter", "参数"),
    ("Map", "地图"),
    ("Firmware", "固件"),
    ("Consent", "授权同意"),
    ("Legal", "法务"),
    ("Privacy", "隐私"),
    ("Cleanup", "清理"),
    ("Care", "照护"),
    ("Grant", "授权"),
    ("Reminder", "提醒"),
    ("Occurrence", "触发记录"),
    ("Family", "家属"),
    ("Message", "消息"),
    ("Notification", "通知"),
    ("Delivery", "投递"),
    ("Media", "媒体"),
    ("Live", "实时"),
    ("Stream", "流媒体"),
    ("Audit", "审计"),
    ("Report", "报告"),
    ("Control", "控制"),
    ("Command", "指令"),
    ("Ack", "回执"),
    ("Social", "社交"),
    ("Companion", "陪伴"),
    ("Conversation", "对话"),
    ("Match", "匹配"),
    ("Exposure", "曝光"),
    ("Ticket", "凭据"),
    ("Interest", "兴趣"),
    ("Vision", "视觉"),
    ("Sample", "样本"),
    ("Location", "定位"),
    ("Verification", "核验"),
    ("Review", "审核"),
    ("Role", "角色"),
    ("Assignment", "分配"),
    ("Preference", "偏好"),
    ("Today", "今日"),
    ("Items", "事项"),
    ("Gap", "增量"),
    ("Phase1", "一期"),
    ("Increment", "增量"),
    ("Business", "业务"),
    ("Operation", "操作"),
    ("Execution", "执行"),
    ("Fence", "围栏"),
    ("Extension", "扩展"),
    ("Health", "健康"),
    ("Model", "模型"),
    ("Capability", "能力"),
    ("Policy", "策略"),
    ("Rule", "规则"),
    ("Record", "记录"),
    ("Event", "事件"),
    ("Task", "任务"),
    ("Ai", "AI"),
    ("Sos", "SOS"),
    ("Version", "版本"),
    ("Change", "变更"),
    ("Case", "工单"),
    ("State", "状态"),
    ("Status", "状态"),
    ("Stage", "阶段"),
    ("Kind", "类型"),
    ("Outcome", "结果"),
    ("Store", "存储"),
    ("Application", "应用服务"),
    ("Service", "服务"),
    ("Controller", "控制器"),
    ("Mapper", "仓储映射"),
    ("Entity", "实体"),
    ("Query", "查询"),
    ("Request", "请求"),
    ("Response", "响应"),
    ("Support", "支持"),
    ("Config", "配置"),
    ("Configuration", "配置"),
    ("Properties", "配置项"),
    ("Filter", "过滤器"),
    ("Exception", "异常"),
    ("Handler", "处理器"),
    ("Created", "创建"),
    ("Updated", "更新"),
    ("At", "时间"),
    ("Id", "标识"),
    ("Name", "名称"),
    ("Code", "编码"),
    ("Type", "类型"),
    ("Amount", "金额"),
    ("Cent", "分"),
    ("Count", "数量"),
    ("Remaining", "剩余"),
    ("Available", "可用"),
    ("Frozen", "冻结"),
    ("Enabled", "启用"),
    ("Phone", "手机号"),
    ("Channel", "通道"),
    ("Source", "来源"),
    ("Reason", "原因"),
    ("Result", "结果"),
    ("Action", "动作"),
    ("Payload", "载荷"),
    ("Json", "JSON"),
    ("Key", "键"),
    ("Idempotency", "幂等"),
    ("Expires", "过期"),
    ("Confirmed", "已确认"),
    ("Revoked", "已撤销"),
    ("Purged", "已清理"),
    ("Simulated", "模拟"),
    ("Priority", "优先级"),
    ("Severity", "严重级别"),
    ("Level", "级别"),
    ("Latency", "延迟"),
    ("Ms", "毫秒"),
    ("Timeout", "超时"),
    ("Minutes", "分钟"),
    ("Days", "天数"),
    ("Summary", "摘要"),
    ("Note", "备注"),
    ("Detail", "详情"),
    ("Price", "价格"),
];

const DOMAIN_ZH_DICT: &[(&str, &str)] = &[
    ("account", "账户与隐私身份域"),
    ("activity", "社群活动与拼团域"),
    ("ads", "广告投放与审核域"),
    ("agent", "智能体对话与任务域"),
    ("alert", "风险告警与夜间照护域"),
    ("content", "内容分发与许可域"),
    ("device", "智能设备与控制域"),
    ("entitlement", "产品与权益域"),
    ("gap", "一期增量协同域"),
    ("ops", "运营参数与地图域"),
    ("pay", "交易订单与支付退款域"),
    ("points", "积分兑换与推荐域"),
    ("reminder", "日程提醒与家属消息域"),
    ("social", "社交匹配与陪伴域"),
    ("tongue", "舌象采集与报告域"),
    ("core", "核心基础域"),
    ("infra", "基础设施与配置支持"),
];

pub(crate) fn domain_logical_name(domain_key: &str) -> String {
    for &(k, zh) in DOMAIN_ZH_DICT {
        if k == domain_key {
            return zh.to_string();
        }
    }
    let syn = synthesize_logical_name(domain_key, Some("域"));
    if syn.ends_with('域') {
        syn
    } else {
        format!("{syn}域")
    }
}

fn split_identifier_tokens(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for part in raw.split(|c: char| !c.is_ascii_alphanumeric()) {
        if part.is_empty() {
            continue;
        }
        let mut cur = String::new();
        let chars: Vec<char> = part.chars().collect();
        for (i, &ch) in chars.iter().enumerate() {
            if i > 0 {
                let prev = chars[i - 1];
                let next_lower = chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase());
                let boundary = (prev.is_ascii_lowercase() && ch.is_ascii_uppercase())
                    || (prev.is_ascii_uppercase() && ch.is_ascii_uppercase() && next_lower)
                    || (prev.is_ascii_alphabetic() && ch.is_ascii_digit());
                if boundary && !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            cur.push(ch);
        }
        if !cur.is_empty() {
            tokens.push(cur);
        }
    }
    tokens
}

fn lookup_root_zh(token: &str) -> Option<&'static str> {
    let lower = token.to_ascii_lowercase();
    for &(en, zh) in ROOT_DICT {
        if en.to_ascii_lowercase() == lower {
            return Some(zh);
        }
    }
    None
}

/// 基于内置业务词根字典合成可读中文逻辑命名。
fn synthesize_logical_name(raw: &str, suffix_hint: Option<&str>) -> String {
    let tokens = split_identifier_tokens(raw);
    if tokens.is_empty() {
        return raw.to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    for tok in &tokens {
        if let Some(zh) = lookup_root_zh(tok) {
            if parts.last().map(String::as_str) != Some(zh) {
                parts.push(zh.to_string());
            }
        } else {
            parts.push(tok.clone());
        }
    }
    let mut joined = parts.join("");
    if let Some(suf) = suffix_hint {
        if !joined.ends_with(suf) && !joined.contains(suf) {
            joined.push_str(suf);
        }
    }
    joined
}

fn contains_cjk(s: &str) -> bool {
    s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

/// 从 Javadoc 原文中提取首句中文摘要（作为 `logical_name`）和完整清洗文本（作为 `description`）。
fn extract_javadoc_summary(raw_doc: &str) -> Option<(String, String)> {
    let mut lines = Vec::new();
    for line in raw_doc.lines() {
        let trimmed = line.trim().trim_start_matches('*').trim();
        if trimmed.is_empty() {
            if !lines.is_empty() {
                break;
            }
            continue;
        }
        if trimmed.starts_with('@') {
            break;
        }
        lines.push(trimmed);
    }
    if lines.is_empty() {
        return None;
    }
    let full = lines.join(" ");
    if !contains_cjk(&full) {
        return None;
    }

    // 尽量抽取最有业务含义的短句（跳过纯章节编号前缀如“详细设计 V0.2 第 3.6 节。”）
    let mut best = full.as_str();
    for seg in full.split(['。', '；', '\n']) {
        let s = seg.trim();
        if s.is_empty() {
            continue;
        }
        let is_section_ref = (s.contains("设计") || s.contains("第") && s.contains('节'))
            && s.chars().count() <= 18
            && full.contains('。');
        if !is_section_ref {
            best = s;
            break;
        }
    }
    let short: String = best.trim().chars().take(36).collect();
    if short.is_empty() {
        None
    } else {
        Some((short, full))
    }
}

// ============================================================================
// 阶段 1：SQL DDL 演进合并解析器
// ============================================================================

#[derive(Debug, Clone)]
struct ParsedSqlColumn {
    name: String,
    logical_name: Option<String>,
    data_type: String,
    pk: bool,
    fk: bool,
    not_null: bool,
    unique: bool,
    default_value: Option<String>,
}

#[derive(Debug, Clone)]
struct ParsedForeignKey {
    constraint_name: Option<String>,
    source_col: String,
    target_table: String,
    target_col: String,
}

#[derive(Debug, Clone)]
struct ParsedSqlTable {
    name: String,
    logical_name: Option<String>,
    semantic_source: &'static str,
    description: String,
    columns: Vec<ParsedSqlColumn>,
    foreign_keys: Vec<ParsedForeignKey>,
}

/// 在 `src_dir` 邻近路径探测 Flyway SQL 迁移目录。
fn detect_sql_dir(src_dir: &Path, explicit: Option<&Path>) -> Result<Option<PathBuf>, ProjectError> {
    if let Some(p) = explicit {
        if !p.exists() {
            return Err(ProjectError::NotFound(format!(
                "指定的 SQL 目录不存在: {}",
                p.display()
            )));
        }
        return Ok(Some(p.to_path_buf()));
    }

    let rel_candidates = [
        "resources/db/migration",
        "../resources/db/migration",
        "src/main/resources/db/migration",
        "db/migration",
        "sql",
    ];
    for anc in src_dir.ancestors().take(5) {
        for rel in &rel_candidates {
            let cand = anc.join(rel);
            if cand.is_dir() && dir_has_sql(&cand)? {
                return Ok(Some(cand));
            }
        }
    }
    Ok(None)
}

fn dir_has_sql(dir: &Path) -> Result<bool, ProjectError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("sql") {
            return Ok(true);
        }
    }
    Ok(false)
}

fn collect_sql_files_sorted(sql_dir: &Path) -> Result<Vec<PathBuf>, ProjectError> {
    let mut files = Vec::new();
    collect_sql_recursive(sql_dir, &mut files)?;
    files.sort_by_key(|p| flyway_sort_key(p));
    Ok(files)
}

fn collect_sql_recursive(cur: &Path, out: &mut Vec<PathBuf>) -> Result<(), ProjectError> {
    for entry in fs::read_dir(cur)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_sql_recursive(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("sql") {
            out.push(path);
        }
    }
    Ok(())
}

/// Flyway 版本自然数字排序键：确保 `V1 < V2 < ... < V10 < ... < V50`。
fn flyway_sort_key(path: &Path) -> (u8, Vec<u64>, String) {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    let upper = fname.to_ascii_uppercase();
    if let Some(rest) = upper.strip_prefix('V') {
        if let Some(ver_part) = rest.split("__").next() {
            let nums: Vec<u64> = ver_part
                .split(['.', '_'])
                .filter(|s| !s.is_empty())
                .filter_map(|s| s.parse::<u64>().ok())
                .collect();
            if !nums.is_empty() {
                return (1, nums, fname);
            }
        }
    }
    if upper.starts_with("R__") {
        return (2, Vec::new(), fname);
    }
    let embedded_nums: Vec<u64> = fname
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    (0, embedded_nums, fname)
}

fn parse_sql_evolution(sql_files: &[PathBuf]) -> Result<BTreeMap<String, ParsedSqlTable>, ProjectError> {
    let mut tables: BTreeMap<String, ParsedSqlTable> = BTreeMap::new();

    for path in sql_files {
        let content = fs::read_to_string(path)?;
        for (leading_comment, stmt) in split_sql_statements_with_comments(&content) {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            let upper = trimmed.to_ascii_uppercase();
            if upper.starts_with("CREATE TABLE") {
                if let Some(tbl) = parse_create_table(trimmed, leading_comment.as_deref()) {
                    tables.insert(tbl.name.clone(), tbl);
                }
            } else if upper.starts_with("ALTER TABLE") {
                apply_alter_table(trimmed, &mut tables);
            } else if upper.starts_with("DROP TABLE") {
                if let Some(tbl_name) = parse_drop_table_name(trimmed) {
                    tables.remove(&tbl_name);
                    for t in tables.values_mut() {
                        t.foreign_keys.retain(|fk| fk.target_table != tbl_name);
                    }
                }
            }
        }
    }

    // 清理指向已删除表或不存在表的外键引用标记
    let valid_tables: HashSet<String> = tables.keys().cloned().collect();
    for tbl in tables.values_mut() {
        tbl.foreign_keys.retain(|fk| valid_tables.contains(&fk.target_table));
        let fk_cols: HashSet<String> = tbl
            .foreign_keys
            .iter()
            .map(|fk| fk.source_col.clone())
            .collect();
        for col in &mut tbl.columns {
            col.fk = fk_cols.contains(&col.name);
        }
    }

    Ok(tables)
}

/// 将 SQL 文本按顶层 `;` 切分为 `(紧邻前置 -- 注释, 净化后语句)`。
fn split_sql_statements_with_comments(sql: &str) -> Vec<(Option<String>, String)> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut stmts = Vec::new();
    let mut cur = String::new();
    let mut pending_comments: Vec<String> = Vec::new();
    let mut i = 0usize;

    while i < len {
        // 单行注释 -- ...
        if i + 1 < len && bytes[i] == b'-' && bytes[i + 1] == b'-' {
            i += 2;
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            let cmt = sql[start..i].trim().to_string();
            if cur.trim().is_empty() && !cmt.is_empty() {
                pending_comments.push(cmt);
            }
            if i < len && bytes[i] == b'\n' {
                i += 1;
            }
            cur.push(' ');
            continue;
        }
        // 块注释 /* ... */
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            cur.push(' ');
            continue;
        }
        // 字符串 '...'
        if bytes[i] == b'\'' {
            cur.push('\'');
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    cur.push(bytes[i] as char);
                    cur.push(bytes[i + 1] as char);
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\'' {
                    cur.push('\'');
                    i += 1;
                    if i < len && bytes[i] == b'\'' {
                        cur.push('\'');
                        i += 1;
                        continue;
                    }
                    break;
                }
                let ch = sql[i..].chars().next().unwrap();
                cur.push(ch);
                i += ch.len_utf8();
            }
            continue;
        }
        // 标识符 `...` 或 "..."
        if bytes[i] == b'`' || bytes[i] == b'"' {
            let quote = bytes[i];
            cur.push(quote as char);
            i += 1;
            while i < len {
                let ch = sql[i..].chars().next().unwrap();
                cur.push(ch);
                i += ch.len_utf8();
                if ch as u32 == quote as u32 {
                    break;
                }
            }
            continue;
        }
        if bytes[i] == b';' {
            let stmt_text = cur.trim().to_string();
            cur.clear();
            let cmt = if pending_comments.is_empty() {
                None
            } else {
                Some(pending_comments.join(" "))
            };
            pending_comments.clear();
            if !stmt_text.is_empty() {
                stmts.push((cmt, stmt_text));
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'\n' && cur.trim().is_empty() {
            // 空行清空远距离文件头注释，仅保留紧邻注释（最多允许 1 行内注释）
        }
        let ch = sql[i..].chars().next().unwrap();
        cur.push(ch);
        i += ch.len_utf8();
    }

    let tail = cur.trim().to_string();
    if !tail.is_empty() {
        let cmt = if pending_comments.is_empty() {
            None
        } else {
            Some(pending_comments.join(" "))
        };
        stmts.push((cmt, tail));
    }
    stmts
}

fn unquote_sql_ident(raw: &str) -> String {
    let s = raw
        .trim()
        .trim_matches('`')
        .trim_matches('"')
        .trim_matches('\'');
    s.rsplit('.').next().unwrap_or(s).to_ascii_lowercase()
}

fn parse_create_table(stmt: &str, leading_comment: Option<&str>) -> Option<ParsedSqlTable> {
    let lparen = stmt.find('(')?;
    let rparen = find_matching_paren_sql(stmt, lparen)?;
    let head = stmt[..lparen].trim();
    let body = &stmt[lparen + 1..rparen];
    let tail_opts = &stmt[rparen + 1..];

    let head_tokens: Vec<&str> = head.split_whitespace().collect();
    // CREATE TABLE [IF NOT EXISTS] tbl_name
    let tbl_tok = head_tokens.last()?;
    let table_name = unquote_sql_ident(tbl_tok);
    if table_name.is_empty() {
        return None;
    }

    let tail_comment = extract_sql_comment_option(tail_opts);
    let (logical_name, semantic_source, description) = if let Some(tc) = tail_comment {
        let short: String = tc.chars().take(30).collect();
        (Some(short), "sql_comment", tc)
    } else if let Some(lc) = leading_comment.filter(|c| contains_cjk(c) && c.chars().count() <= 60) {
        let short: String = lc.chars().take(30).collect();
        (Some(short), "sql_comment", lc.to_string())
    } else {
        let syn = synthesize_logical_name(&table_name, Some("表"));
        (Some(syn), "inferred", String::new())
    };

    let mut tbl = ParsedSqlTable {
        name: table_name.clone(),
        logical_name,
        semantic_source,
        description,
        columns: Vec::new(),
        foreign_keys: Vec::new(),
    };

    for item in split_sql_top_level_comma(body) {
        let item_trim = item.trim();
        if item_trim.is_empty() {
            continue;
        }
        let upper = item_trim.to_ascii_uppercase();
        if upper.starts_with("PRIMARY KEY") {
            for col in extract_paren_ident_list(item_trim) {
                if let Some(c) = tbl.columns.iter_mut().find(|c| c.name == col) {
                    c.pk = true;
                    c.not_null = true;
                }
            }
        } else if upper.starts_with("UNIQUE") {
            let cols = extract_paren_ident_list(item_trim);
            if cols.len() == 1 {
                if let Some(c) = tbl.columns.iter_mut().find(|c| c.name == cols[0]) {
                    c.unique = true;
                }
            }
        } else if upper.starts_with("CONSTRAINT") || upper.starts_with("FOREIGN KEY") {
            if let Some(fk) = parse_sql_foreign_key(item_trim, &tbl.name) {
                if let Some(c) = tbl.columns.iter_mut().find(|c| c.name == fk.source_col) {
                    c.fk = true;
                }
                tbl.foreign_keys.push(fk);
            }
        } else if upper.starts_with("KEY ")
            || upper.starts_with("INDEX ")
            || upper.starts_with("FULLTEXT ")
            || upper.starts_with("CHECK ")
        {
            continue;
        } else if let Some((col, inline_fk)) = parse_sql_column_def(item_trim, &tbl.name) {
            tbl.columns.push(col);
            if let Some(fk) = inline_fk {
                tbl.foreign_keys.push(fk);
            }
        }
    }

    Some(tbl)
}

fn parse_sql_column_def(
    item: &str,
    _table_name: &str,
) -> Option<(ParsedSqlColumn, Option<ParsedForeignKey>)> {
    let mut parts = split_sql_tokens_preserving_quotes(item);
    if parts.len() < 2 {
        return None;
    }
    let col_name = unquote_sql_ident(&parts.remove(0));
    if col_name.is_empty()
        || matches!(
            col_name.as_str(),
            "primary" | "unique" | "key" | "index" | "constraint" | "foreign" | "check"
        )
    {
        return None;
    }

    // 数据类型可能包含括号如 VARCHAR(64) / DECIMAL(10,2)
    let data_type = parts.remove(0);
    let rest_upper: Vec<String> = parts.iter().map(|p| p.to_ascii_uppercase()).collect();

    let mut not_null = false;
    let mut pk = false;
    let mut unique = false;
    let mut default_value = None;
    let mut comment = None;
    let mut inline_fk = None;

    let mut idx = 0usize;
    while idx < parts.len() {
        let u = rest_upper[idx].as_str();
        if u == "NOT" && rest_upper.get(idx + 1).map(String::as_str) == Some("NULL") {
            not_null = true;
            idx += 2;
            continue;
        }
        if u == "PRIMARY" && rest_upper.get(idx + 1).map(String::as_str) == Some("KEY") {
            pk = true;
            not_null = true;
            idx += 2;
            continue;
        }
        if u == "UNIQUE" {
            unique = true;
            idx += 1;
            continue;
        }
        if u == "DEFAULT" {
            if let Some(val) = parts.get(idx + 1) {
                default_value = Some(val.trim_matches('\'').to_string());
                idx += 2;
                continue;
            }
        }
        if u == "COMMENT" {
            if let Some(val) = parts.get(idx + 1) {
                let c = val.trim_matches('\'').to_string();
                if !c.is_empty() {
                    comment = Some(c);
                }
                idx += 2;
                continue;
            }
        }
        if u == "REFERENCES" {
            if let Some(ref_tbl_tok) = parts.get(idx + 1) {
                let target_table = unquote_sql_ident(ref_tbl_tok.split('(').next().unwrap_or(ref_tbl_tok));
                let target_col = parts
                    .get(idx + 2)
                    .filter(|s| s.starts_with('('))
                    .and_then(|s| extract_paren_ident_list(s).into_iter().next())
                    .unwrap_or_else(|| "id".to_string());
                inline_fk = Some(ParsedForeignKey {
                    constraint_name: None,
                    source_col: col_name.clone(),
                    target_table,
                    target_col,
                });
            }
        }
        idx += 1;
    }

    let logical_name = match comment {
        Some(c) if contains_cjk(&c) => Some(c.chars().take(24).collect()),
        _ => Some(synthesize_logical_name(&col_name, None)),
    };

    Some((
        ParsedSqlColumn {
            name: col_name,
            logical_name,
            data_type,
            pk,
            fk: inline_fk.is_some(),
            not_null,
            unique,
            default_value,
        },
        inline_fk,
    ))
}

fn parse_sql_foreign_key(item: &str, _source_table: &str) -> Option<ParsedForeignKey> {
    let tokens = split_sql_tokens_preserving_quotes(item);
    let upper: Vec<String> = tokens.iter().map(|t| t.to_ascii_uppercase()).collect();

    let constraint_name = if upper.first().map(String::as_str) == Some("CONSTRAINT") {
        tokens.get(1).map(|s| unquote_sql_ident(s))
    } else {
        None
    };

    let fk_pos = upper
        .windows(2)
        .position(|w| w[0] == "FOREIGN" && w[1] == "KEY")?;
    let ref_pos = upper.iter().position(|u| u == "REFERENCES")?;
    if ref_pos <= fk_pos + 2 {
        return None;
    }

    let fk_slice = tokens[fk_pos + 2..ref_pos].join(" ");
    let source_col = extract_paren_ident_list(&fk_slice).into_iter().next()?;
    let ref_rest = tokens[ref_pos + 1..].join(" ");
    let target_table_raw = ref_rest.split('(').next()?.trim();
    let target_table = unquote_sql_ident(target_table_raw);
    let target_col = extract_paren_ident_list(&ref_rest)
        .into_iter()
        .next()
        .unwrap_or_else(|| "id".to_string());

    Some(ParsedForeignKey {
        constraint_name,
        source_col,
        target_table,
        target_col,
    })
}

fn apply_alter_table(stmt: &str, tables: &mut BTreeMap<String, ParsedSqlTable>) {
    // ALTER TABLE tbl_name <clause1>, <clause2>, ...
    let tokens = split_sql_tokens_preserving_quotes(stmt);
    if tokens.len() < 4 {
        return;
    }
    let table_name = unquote_sql_ident(&tokens[2]);
    let Some(tbl) = tables.get_mut(&table_name) else {
        return;
    };

    // 找到表名之后的子句文本
    let after_alter = stmt
        .split_once(&tokens[2])
        .map(|(_, r)| r.trim())
        .unwrap_or("");
    for clause in split_sql_top_level_comma(after_alter) {
        let c = clause.trim();
        if c.is_empty() {
            continue;
        }
        let upper = c.to_ascii_uppercase();
        if upper.starts_with("ADD CONSTRAINT") || upper.starts_with("ADD FOREIGN KEY") {
            if let Some(fk) = parse_sql_foreign_key(c.strip_prefix("ADD").unwrap_or(c).trim(), &table_name) {
                if let Some(col) = tbl.columns.iter_mut().find(|col| col.name == fk.source_col) {
                    col.fk = true;
                }
                tbl.foreign_keys.push(fk);
            }
        } else if upper.starts_with("ADD PRIMARY KEY") {
            for col in extract_paren_ident_list(c) {
                if let Some(col_def) = tbl.columns.iter_mut().find(|col_def| col_def.name == col) {
                    col_def.pk = true;
                    col_def.not_null = true;
                }
            }
        } else if upper.starts_with("ADD UNIQUE") {
            let cols = extract_paren_ident_list(c);
            if cols.len() == 1 {
                if let Some(col_def) = tbl.columns.iter_mut().find(|col_def| col_def.name == cols[0]) {
                    col_def.unique = true;
                }
            }
        } else if upper.starts_with("ADD COLUMN") || upper.starts_with("ADD ") {
            let mut rest = c[3..].trim();
            if rest.to_ascii_uppercase().starts_with("COLUMN ") {
                rest = rest[6..].trim();
            }
            // 排除 ADD INDEX / ADD KEY / ADD FULLTEXT / ADD CHECK
            let rest_up = rest.to_ascii_uppercase();
            if rest_up.starts_with("INDEX ")
                || rest_up.starts_with("KEY ")
                || rest_up.starts_with("FULLTEXT ")
                || rest_up.starts_with("CHECK ")
            {
                continue;
            }
            // 剥离尾部 FIRST / AFTER xxx
            let cleaned_col_spec = strip_alter_position_suffix(rest);
            if let Some((col, inline_fk)) = parse_sql_column_def(&cleaned_col_spec, &table_name) {
                if let Some(existing) = tbl.columns.iter_mut().find(|ec| ec.name == col.name) {
                    *existing = col;
                } else {
                    tbl.columns.push(col);
                }
                if let Some(fk) = inline_fk {
                    tbl.foreign_keys.push(fk);
                }
            }
        } else if upper.starts_with("MODIFY COLUMN") || upper.starts_with("MODIFY ") {
            let mut rest = c[6..].trim();
            if rest.to_ascii_uppercase().starts_with("COLUMN ") {
                rest = rest[6..].trim();
            }
            let cleaned_col_spec = strip_alter_position_suffix(rest);
            if let Some((col, _)) = parse_sql_column_def(&cleaned_col_spec, &table_name) {
                if let Some(existing) = tbl.columns.iter_mut().find(|ec| ec.name == col.name) {
                    *existing = col;
                }
            }
        } else if upper.starts_with("DROP FOREIGN KEY") {
            let fk_name = unquote_sql_ident(c[16..].trim());
            tbl.foreign_keys
                .retain(|fk| fk.constraint_name.as_deref() != Some(fk_name.as_str()));
        } else if upper.starts_with("DROP COLUMN") {
            let col_name = unquote_sql_ident(c[11..].trim());
            tbl.columns.retain(|col| col.name != col_name);
            tbl.foreign_keys.retain(|fk| fk.source_col != col_name);
        }
    }
}

fn strip_alter_position_suffix(spec: &str) -> String {
    let tokens = split_sql_tokens_preserving_quotes(spec);
    if tokens.len() >= 2 && tokens.last().unwrap().eq_ignore_ascii_case("FIRST") {
        return tokens[..tokens.len() - 1].join(" ");
    }
    if tokens.len() >= 3 && tokens[tokens.len() - 2].eq_ignore_ascii_case("AFTER") {
        return tokens[..tokens.len() - 2].join(" ");
    }
    spec.to_string()
}

fn parse_drop_table_name(stmt: &str) -> Option<String> {
    let tokens = split_sql_tokens_preserving_quotes(stmt);
    tokens.last().map(|t| unquote_sql_ident(t))
}

fn extract_sql_comment_option(tail: &str) -> Option<String> {
    let upper = tail.to_ascii_uppercase();
    let idx = upper.find("COMMENT")?;
    let after = tail[idx + "COMMENT".len()..].trim();
    let after = after.strip_prefix('=').unwrap_or(after).trim();
    if let Some(rest) = after.strip_prefix('\'') {
        let mut out = String::new();
        let mut chars = rest.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                    out.push('\'');
                } else {
                    break;
                }
            } else {
                out.push(ch);
            }
        }
        if !out.trim().is_empty() {
            return Some(out.trim().to_string());
        }
    }
    None
}

fn find_matching_paren_sql(s: &str, open_pos: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut i = open_pos;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\'' {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'\'' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            continue;
        }
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn split_sql_top_level_comma(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let bytes = input.as_bytes();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\'' {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'\'' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            continue;
        }
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                parts.push(input[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn split_sql_tokens_preserving_quotes(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut cur = String::new();
    let mut paren = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'\'' {
            cur.push('\'');
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    cur.push(bytes[i] as char);
                    cur.push(bytes[i + 1] as char);
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\'' {
                    cur.push('\'');
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'\'' {
                        cur.push('\'');
                        i += 1;
                        continue;
                    }
                    break;
                }
                let ch = input[i..].chars().next().unwrap();
                cur.push(ch);
                i += ch.len_utf8();
            }
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        match ch {
            '(' => {
                paren += 1;
                cur.push(ch);
            }
            ')' => {
                paren = paren.saturating_sub(1);
                cur.push(ch);
            }
            c if c.is_whitespace() && paren == 0 => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
        i += ch.len_utf8();
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

fn extract_paren_ident_list(slice: &str) -> Vec<String> {
    let Some(lp) = slice.find('(') else {
        return Vec::new();
    };
    let Some(rp) = find_matching_paren_sql(slice, lp) else {
        return Vec::new();
    };
    slice[lp + 1..rp]
        .split(',')
        .map(unquote_sql_ident)
        .filter(|s| !s.is_empty())
        .collect()
}

/// 针对未显式声明 `CONSTRAINT ... FOREIGN KEY` 的 `xxx_id` 列，
/// 在存在明确同名或唯一主键语义表时谨慎推断外键连接。
fn infer_implicit_foreign_keys(tables: &mut BTreeMap<String, ParsedSqlTable>) {
    let table_names: HashSet<String> = tables.keys().cloned().collect();

    // 收集唯一单列非 `id` 主键名 -> 表名映射（如 subject_id -> service_subject）
    let mut pk_col_owners: HashMap<String, Vec<String>> = HashMap::new();
    let mut table_pk_col: HashMap<String, String> = HashMap::new();
    for tbl in tables.values() {
        let pks: Vec<&ParsedSqlColumn> = tbl.columns.iter().filter(|c| c.pk).collect();
        if pks.len() == 1 {
            let pk_name = pks[0].name.clone();
            table_pk_col.insert(tbl.name.clone(), pk_name.clone());
            if pk_name != "id" {
                pk_col_owners.entry(pk_name).or_default().push(tbl.name.clone());
            }
        }
    }

    let tbl_keys: Vec<String> = tables.keys().cloned().collect();
    for tbl_name in tbl_keys {
        let existing_fk_cols: HashSet<String> = tables[&tbl_name]
            .foreign_keys
            .iter()
            .map(|fk| fk.source_col.clone())
            .collect();

        let mut inferred = Vec::new();
        for col in &tables[&tbl_name].columns {
            if col.pk || existing_fk_cols.contains(&col.name) || !col.name.ends_with("_id") {
                continue;
            }
            let prefix = col.name.trim_end_matches("_id");
            if prefix.is_empty() || matches!(prefix, "trace" | "correlation" | "external" | "biz") {
                continue;
            }

            let target = resolve_implicit_fk_target(
                &tbl_name,
                &col.name,
                prefix,
                &table_names,
                &pk_col_owners,
            );
            if let Some(target_tbl) = target {
                if target_tbl != tbl_name {
                    let target_col = table_pk_col
                        .get(&target_tbl)
                        .cloned()
                        .unwrap_or_else(|| "id".to_string());
                    inferred.push(ParsedForeignKey {
                        constraint_name: None,
                        source_col: col.name.clone(),
                        target_table: target_tbl,
                        target_col,
                    });
                }
            }
        }

        if let Some(tbl) = tables.get_mut(&tbl_name) {
            for fk in inferred {
                if let Some(c) = tbl.columns.iter_mut().find(|c| c.name == fk.source_col) {
                    c.fk = true;
                }
                tbl.foreign_keys.push(fk);
            }
        }
    }
}

fn resolve_implicit_fk_target(
    self_table: &str,
    col_name: &str,
    prefix: &str,
    table_names: &HashSet<String>,
    pk_col_owners: &HashMap<String, Vec<String>>,
) -> Option<String> {
    // 1. 精确同名表：<prefix>_id -> <prefix>
    if table_names.contains(prefix) && prefix != self_table {
        return Some(prefix.to_string());
    }
    // 2. 精确别名表（如 subject_id -> service_subject, order_id -> trade_order）
    let alias_target = match prefix {
        "subject" | "beneficiary_subject" => Some("service_subject"),
        "order" => Some("trade_order"),
        "risk" => Some("risk_event"),
        "observation" => Some("observation_session"),
        "identity" | "viewer_identity" | "publisher_identity" => Some("login_identity"),
        "login" | "family_login" | "payer_login" => {
            if table_names.contains("login_identity") {
                Some("login_identity")
            } else {
                Some("login_credential")
            }
        }
        "campaign" => Some("group_campaign"),
        "product" => Some("group_product"),
        "creative" => Some("ad_creative"),
        "plan" => Some("ad_plan"),
        "grant" | "consent_grant" => {
            if prefix == "consent_grant" {
                Some("consent_grant")
            } else {
                Some("care_grant")
            }
        }
        _ => None,
    };
    if let Some(cand) = alias_target {
        if table_names.contains(cand) && cand != self_table {
            return Some(cand.to_string());
        }
    }
    // 3. 唯一非通用主键列精确匹配（排除泛化的 event_id / session_id）
    if !matches!(col_name, "event_id" | "session_id" | "request_id" | "action_id") {
        if let Some(owners) = pk_col_owners.get(col_name) {
            if owners.len() == 1 && owners[0] != self_table {
                return Some(owners[0].clone());
            }
        }
    }
    None
}

// ============================================================================
// 阶段 2：富语义 Java 21 + Spring Boot / MyBatis 解析器
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArchRole {
    Entrypoint,
    AppService,
    DomainEntity,
    DomainEnum,
    PersistenceMapper,
    InfraGlue,
}

#[derive(Debug, Clone)]
struct RichField {
    visibility: Visibility,
    is_static: bool,
    name: String,
    raw_type: String,
}

#[derive(Debug, Clone)]
struct RichMethod {
    visibility: Visibility,
    name: String,
    logical_name: Option<String>,
    params: Vec<(String, String)>,
    return_type: String,
    endpoint: Option<String>,
    preconditions: Vec<String>,
    /// 方法体调用链 `(receiver_or_class, method_name)`
    calls: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
struct RichJavaType {
    relative_path: String,
    java_package: String,
    imports: Vec<String>,
    annotations: Vec<String>,
    is_interface: bool,
    is_abstract: bool,
    is_enum: bool,
    is_record: bool,
    is_nested: bool,
    parent_type_name: Option<String>,
    name: String,
    logical_name: Option<String>,
    semantic_source: &'static str,
    description: String,
    extends_list: Vec<String>,
    implements_list: Vec<String>,
    table_name_anno: Option<String>,
    fields: Vec<RichField>,
    injected_types: Vec<String>,
    methods: Vec<RichMethod>,
    enum_literals: Vec<String>,
    role: ArchRole,
    boilerplate_stripped: usize,
}

struct StrippedJavaWithDocs {
    /// 保留字符串字面量与注解、已剥离注释的代码流
    code: String,
    /// `(offset_in_code, raw_javadoc)`
    javadocs: Vec<(usize, String)>,
}

/// 剥离行注释与块注释（保留字符串字面量用于提取路由与表名），同时按偏移记录全部 Javadoc。
fn strip_comments_preserve_strings(src: &str) -> StrippedJavaWithDocs {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut code = String::with_capacity(len);
    let mut javadocs = Vec::new();
    let mut i = 0usize;

    while i < len {
        // 行注释 //
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            code.push(' ');
            continue;
        }
        // 块注释 /* ... */ 与 Javadoc /** ... */
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let is_doc = i + 2 < len && bytes[i + 2] == b'*';
            let start = i + 2;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            let end = i.min(len);
            if is_doc {
                javadocs.push((code.len(), src[start..end].to_string()));
            }
            i = if i + 1 < len { i + 2 } else { len };
            code.push(' ');
            continue;
        }
        // 文本块 """..."""
        if i + 2 < len && bytes[i] == b'"' && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' {
            code.push_str("\"\"\"");
            i += 3;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    code.push(bytes[i] as char);
                    code.push(bytes[i + 1] as char);
                    i += 2;
                    continue;
                }
                if i + 2 < len && bytes[i] == b'"' && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' {
                    code.push_str("\"\"\"");
                    i += 3;
                    break;
                }
                let ch = src[i..].chars().next().unwrap();
                code.push(ch);
                i += ch.len_utf8();
            }
            continue;
        }
        // 双引号字符串 "..."
        if bytes[i] == b'"' {
            code.push('"');
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    code.push(bytes[i] as char);
                    code.push(bytes[i + 1] as char);
                    i += 2;
                    continue;
                }
                let ch = src[i..].chars().next().unwrap();
                code.push(ch);
                i += ch.len_utf8();
                if ch == '"' {
                    break;
                }
            }
            continue;
        }
        // 字符字面量 '...'
        if bytes[i] == b'\'' {
            code.push('\'');
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    code.push(bytes[i] as char);
                    code.push(bytes[i + 1] as char);
                    i += 2;
                    continue;
                }
                let ch = src[i..].chars().next().unwrap();
                code.push(ch);
                i += ch.len_utf8();
                if ch == '\'' {
                    break;
                }
            }
            continue;
        }
        let ch = src[i..].chars().next().unwrap();
        code.push(ch);
        i += ch.len_utf8();
    }

    StrippedJavaWithDocs { code, javadocs }
}

fn parse_rich_java_file(relative_path: &str, src: &str) -> Vec<RichJavaType> {
    let stripped = strip_comments_preserve_strings(src);
    let code = stripped.code.as_str();
    let bytes = code.as_bytes();
    let len = bytes.len();

    let mut java_package = String::new();
    let mut imports = Vec::new();
    let mut types = Vec::new();

    let mut pos = 0usize;
    let mut last_cursor = 0usize;

    while pos < len {
        pos = skip_ws(code, pos);
        if pos >= len {
            break;
        }
        if bytes[pos] == b';' {
            pos += 1;
            continue;
        }
        if bytes[pos] != b'@' && starts_with_kw(code, pos, "package") {
            if let Some(semi) = find_char_outside_quotes(code, pos, b';') {
                java_package = code[pos + "package".len()..semi]
                    .split_whitespace()
                    .collect();
                pos = semi + 1;
                last_cursor = pos;
                continue;
            }
        }
        if bytes[pos] != b'@' && starts_with_kw(code, pos, "import") {
            if let Some(semi) = find_char_outside_quotes(code, pos, b';') {
                let mut imp = code[pos + "import".len()..semi].trim();
                if let Some(rest) = imp.strip_prefix("static") {
                    imp = rest.trim();
                }
                let cleaned: String = imp.split_whitespace().collect();
                if !cleaned.is_empty() {
                    imports.push(cleaned);
                }
                pos = semi + 1;
                last_cursor = pos;
                continue;
            }
        }

        // 读取包含前置注解的顶层类型头直到 `{` 或 `;`
        let header_start = pos;
        let Some((header_end, delim)) = find_header_end_quote_aware(code, pos) else {
            break;
        };
        if delim == b';' {
            pos = header_end + 1;
            last_cursor = pos;
            continue;
        }
        let body_end = find_matching_brace_quote_aware(code, header_end);
        let header = code[header_start..header_end].trim();
        let body = &code[header_end + 1..body_end];

        let javadoc_raw = stripped
            .javadocs
            .iter()
            .rfind(|(off, _)| *off >= last_cursor && *off <= header_start)
            .map(|(_, s)| s.as_str());

        let mut nested_out = Vec::new();
        if let Some(ty) = parse_rich_type_block(
            relative_path,
            &java_package,
            &imports,
            header,
            body,
            header_end + 1,
            javadoc_raw,
            &stripped.javadocs,
            false,
            None,
            &mut nested_out,
        ) {
            types.push(ty);
            types.extend(nested_out);
        }

        pos = (body_end + 1).min(len);
        last_cursor = pos;
    }

    types
}

#[allow(clippy::too_many_arguments)]
fn parse_rich_type_block(
    relative_path: &str,
    java_package: &str,
    imports: &[String],
    header: &str,
    body: &str,
    body_global_offset: usize,
    javadoc_raw: Option<&str>,
    all_javadocs: &[(usize, String)],
    is_nested: bool,
    parent_type_name: Option<&str>,
    nested_out: &mut Vec<RichJavaType>,
) -> Option<RichJavaType> {
    let (annotations, decl_header) = extract_leading_annotations(header);
    let tokens = tokenize_header(&decl_header);

    let mut is_abstract = false;
    let mut is_interface = false;
    let mut is_enum = false;
    let mut is_record = false;
    let mut kind_idx = None;

    for (idx, tok) in tokens.iter().enumerate() {
        match tok.as_str() {
            "abstract" => is_abstract = true,
            "class" => {
                kind_idx = Some(idx);
                break;
            }
            "interface" => {
                is_interface = true;
                kind_idx = Some(idx);
                break;
            }
            "enum" => {
                is_enum = true;
                kind_idx = Some(idx);
                break;
            }
            "record" => {
                is_record = true;
                kind_idx = Some(idx);
                break;
            }
            _ => {}
        }
    }

    let k_idx = kind_idx?;
    let name_tok = tokens.get(k_idx + 1)?;
    let type_name = strip_generics_and_parens(name_tok);
    if type_name.is_empty() {
        return None;
    }

    let mut fields = Vec::new();
    let mut injected_types = Vec::new();
    if is_record {
        if let Some(rec_comps) = extract_record_components_quote_aware(&decl_header, &type_name) {
            for (ty, name) in rec_comps {
                fields.push(RichField {
                    visibility: Visibility::Private,
                    is_static: false,
                    name,
                    raw_type: ty,
                });
            }
        }
    }

    let mut extends_list = Vec::new();
    let mut implements_list = Vec::new();
    parse_extends_implements(&tokens[k_idx + 2..], &mut extends_list, &mut implements_list);

    let table_name_anno = extract_table_name_from_annotations(&annotations);
    let request_mapping_prefix = extract_request_mapping_prefix(&annotations);

    let (body_fields, methods, enum_literals, ctor_injected) = parse_rich_type_body(
        relative_path,
        java_package,
        imports,
        body,
        body_global_offset,
        is_enum,
        &type_name,
        request_mapping_prefix.as_deref(),
        all_javadocs,
        nested_out,
    );
    fields.extend(body_fields);
    injected_types.extend(ctor_injected);

    for f in &fields {
        if !f.is_static {
            let inner = unwrap_container_type(&f.raw_type);
            let simple = simplify_type_fqn(&inner);
            if !is_builtin_scalar_or_jdk(&simple) && !injected_types.contains(&simple) {
                injected_types.push(simple);
            }
        }
    }

    let (logical_name, semantic_source, description) = match javadoc_raw.and_then(extract_javadoc_summary) {
        Some((short, full)) => (Some(short), "docstring", full),
        None => (Some(synthesize_logical_name(&type_name, None)), "inferred", String::new()),
    };

    let mut ty = RichJavaType {
        relative_path: relative_path.to_string(),
        java_package: java_package.to_string(),
        imports: imports.to_vec(),
        annotations,
        is_interface,
        is_abstract,
        is_enum,
        is_record,
        is_nested,
        parent_type_name: parent_type_name.map(str::to_string),
        name: type_name,
        logical_name,
        semantic_source,
        description,
        extends_list,
        implements_list,
        table_name_anno,
        fields,
        injected_types,
        methods,
        enum_literals,
        role: ArchRole::DomainEntity,
        boilerplate_stripped: 0,
    };
    ty.role = classify_arch_role(&ty);
    Some(ty)
}

#[allow(clippy::too_many_arguments)]
fn parse_rich_type_body(
    relative_path: &str,
    java_package: &str,
    imports: &[String],
    body: &str,
    body_global_offset: usize,
    is_enum: bool,
    owner_name: &str,
    class_route_prefix: Option<&str>,
    all_javadocs: &[(usize, String)],
    nested_out: &mut Vec<RichJavaType>,
) -> (Vec<RichField>, Vec<RichMethod>, Vec<String>, Vec<String>) {
    let mut fields = Vec::new();
    let mut methods = Vec::new();
    let mut enum_literals = Vec::new();
    let mut ctor_injected = Vec::new();

    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;

    if is_enum {
        let semi_or_end = find_enum_semi_quote_aware(body);
        let enum_head = &body[..semi_or_end];
        for part in split_top_level_comma_with_brackets(enum_head) {
            let (_, clean) = extract_leading_annotations(part);
            let ident = clean
                .split(|c: char| c == '(' || c == '{' || c.is_whitespace())
                .find(|s| !s.is_empty())
                .unwrap_or("")
                .trim();
            if !ident.is_empty() {
                enum_literals.push(ident.to_string());
            }
        }
        pos = (semi_or_end + 1).min(len);
    }

    let mut last_member_cursor = pos;
    while pos < len {
        pos = skip_ws(body, pos);
        if pos >= len {
            break;
        }
        if bytes[pos] == b';' {
            pos += 1;
            last_member_cursor = pos;
            continue;
        }
        if bytes[pos] == b'{' {
            let end = find_matching_brace_quote_aware(body, pos);
            pos = (end + 1).min(len);
            last_member_cursor = pos;
            continue;
        }
        if starts_with_kw(body, pos, "static") {
            let after_static = skip_ws(body, pos + "static".len());
            if after_static < len && bytes[after_static] == b'{' {
                let end = find_matching_brace_quote_aware(body, after_static);
                pos = (end + 1).min(len);
                last_member_cursor = pos;
                continue;
            }
        }

        let stmt_start = pos;
        let Some((delim_pos, delim)) = find_member_delimiter_quote_aware(body, stmt_start) else {
            break;
        };
        let member_header = body[stmt_start..delim_pos].trim();
        let (_, decl_only) = extract_leading_annotations(member_header);
        let is_nested_type = contains_type_keyword_outside_parens(&decl_only);

        let member_javadoc = all_javadocs
            .iter()
            .rfind(|(off, _)| {
                *off >= body_global_offset + last_member_cursor
                    && *off <= body_global_offset + stmt_start
            })
            .map(|(_, s)| s.as_str());

        if delim == b'{' {
            let block_end = find_matching_brace_quote_aware(body, delim_pos);
            let block_body = &body[delim_pos + 1..block_end];
            pos = (block_end + 1).min(len);
            last_member_cursor = pos;

            if is_nested_type {
                if let Some(nested) = parse_rich_type_block(
                    relative_path,
                    java_package,
                    imports,
                    member_header,
                    block_body,
                    body_global_offset + delim_pos + 1,
                    member_javadoc,
                    all_javadocs,
                    true,
                    Some(owner_name),
                    nested_out,
                ) {
                    nested_out.push(nested);
                }
                continue;
            }

            if let Some(parsed_m) = parse_rich_method(
                member_header,
                block_body,
                owner_name,
                class_route_prefix,
                member_javadoc,
                &mut ctor_injected,
            ) {
                methods.push(parsed_m);
            }
        } else {
            pos = (delim_pos + 1).min(len);
            last_member_cursor = pos;
            if is_nested_type {
                continue;
            }
            if looks_like_method_sig(&decl_only) {
                if let Some(parsed_m) = parse_rich_method(
                    member_header,
                    "",
                    owner_name,
                    class_route_prefix,
                    member_javadoc,
                    &mut ctor_injected,
                ) {
                    methods.push(parsed_m);
                }
            } else {
                fields.extend(parse_rich_fields(&decl_only));
            }
        }
    }

    (fields, methods, enum_literals, ctor_injected)
}

fn parse_rich_method(
    header: &str,
    method_body: &str,
    owner_name: &str,
    class_route_prefix: Option<&str>,
    javadoc_raw: Option<&str>,
    ctor_injected: &mut Vec<String>,
) -> Option<RichMethod> {
    let (annotations, decl) = extract_leading_annotations(header);
    let lparen = find_char_outside_quotes(&decl, 0, b'(')?;
    let rparen = find_matching_paren_quote_aware(&decl, lparen)?;
    let prefix = decl[..lparen].trim();
    let params_slice = decl[lparen + 1..rparen].trim();

    let prefix_tokens = tokenize_header(prefix);
    let mut visibility = Visibility::Package;
    let mut non_mod = Vec::new();
    for tok in prefix_tokens {
        match tok.as_str() {
            "public" => visibility = Visibility::Public,
            "private" => visibility = Visibility::Private,
            "protected" => visibility = Visibility::Protected,
            "static" | "final" | "abstract" | "synchronized" | "native" | "default" | "strictfp" => {}
            _ if tok.starts_with('<') && tok.ends_with('>') => {}
            _ => non_mod.push(tok),
        }
    }
    if non_mod.is_empty() {
        return None;
    }
    let method_name = non_mod.pop()?;

    let mut params = Vec::new();
    if !params_slice.is_empty() {
        for (idx, p) in split_top_level_comma(params_slice).into_iter().enumerate() {
            let (_, p_clean) = extract_leading_annotations(p);
            let p_clean = p_clean.replace("final ", " ");
            let toks = tokenize_header(&p_clean);
            if toks.len() >= 2 {
                let pname = toks.last().unwrap().trim().to_string();
                let ptype = toks[..toks.len() - 1].join(" ").replace("...", "[]");
                params.push((ptype, pname));
            } else if toks.len() == 1 {
                params.push((toks[0].clone(), format!("arg{idx}")));
            }
        }
    }

    // 构造器与 @Autowired 绑定方法：收集注入协作者类型
    let is_ctor = non_mod.is_empty() && method_name == owner_name;
    let is_autowired = annotations.iter().any(|a| a.contains("Autowired") || a.contains("Resource"));
    if is_ctor || is_autowired {
        for (ptype, _) in &params {
            let inner = unwrap_container_type(ptype);
            // 处理 ObjectProvider<Xxx> 等包装
            let inner2 = unwrap_provider_type(&inner);
            let simple = simplify_type_fqn(&inner2);
            if !is_builtin_scalar_or_jdk(&simple) && !ctor_injected.contains(&simple) {
                ctor_injected.push(simple);
            }
        }
        if is_ctor {
            return None;
        }
    }

    let return_type = if non_mod.is_empty() {
        "void".to_string()
    } else {
        non_mod.join(" ")
    };

    let endpoint = extract_method_endpoint(&annotations, class_route_prefix);
    let preconditions = extract_method_preconditions(method_body);
    let calls = extract_method_body_calls(method_body);
    let logical_name = match javadoc_raw.and_then(extract_javadoc_summary) {
        Some((short, _)) => Some(short),
        None => Some(synthesize_logical_name(&method_name, None)),
    };

    Some(RichMethod {
        visibility,
        name: method_name,
        logical_name,
        params,
        return_type,
        endpoint,
        preconditions,
        calls,
    })
}

fn unwrap_provider_type(raw: &str) -> String {
    let t = raw.trim();
    if let (Some(lt), Some(gt)) = (t.find('<'), t.rfind('>')) {
        if gt > lt {
            let outer = simplify_type_fqn(t[..lt].trim());
            if matches!(outer.as_str(), "ObjectProvider" | "Provider" | "Optional") {
                return t[lt + 1..gt].trim().to_string();
            }
        }
    }
    t.to_string()
}

fn parse_rich_fields(decl_slice: &str) -> Vec<RichField> {
    let decl_part = decl_slice.split('=').next().unwrap_or(decl_slice).trim();
    let tokens = tokenize_header(decl_part);

    let mut visibility = Visibility::Package;
    let mut is_static = false;
    let mut non_mod = Vec::new();
    for tok in tokens {
        match tok.as_str() {
            "public" => visibility = Visibility::Public,
            "private" => visibility = Visibility::Private,
            "protected" => visibility = Visibility::Protected,
            "static" => is_static = true,
            "final" | "transient" | "volatile" => {}
            _ => non_mod.push(tok),
        }
    }
    if non_mod.len() < 2 {
        return Vec::new();
    }

    let joined = non_mod.join(" ");
    let parts = split_top_level_comma(&joined);
    if parts.is_empty() {
        return Vec::new();
    }
    let first_tokens = tokenize_header(parts[0]);
    if first_tokens.len() < 2 {
        return Vec::new();
    }
    let first_name = first_tokens.last().unwrap().trim_end_matches("[]").to_string();
    let base_type = first_tokens[..first_tokens.len() - 1].join(" ");

    let mut out = Vec::new();
    if !(is_static && first_name == "serialVersionUID") {
        out.push(RichField {
            visibility,
            is_static,
            name: first_name,
            raw_type: base_type.clone(),
        });
    }
    for extra in parts.into_iter().skip(1) {
        let extra_name = extra.trim().trim_end_matches("[]").to_string();
        if !extra_name.is_empty() && !(is_static && extra_name == "serialVersionUID") {
            out.push(RichField {
                visibility,
                is_static,
                name: extra_name,
                raw_type: base_type.clone(),
            });
        }
    }
    out
}

/// 剥离紧贴与类字段同名的 `getXxx / setXxx / isXxx` 样板访问器以及 `equals/hashCode/toString`。
fn strip_boilerplate_accessors(ty: &mut RichJavaType) {
    let field_names: HashSet<String> = ty
        .fields
        .iter()
        .filter(|f| !f.is_static)
        .map(|f| f.name.to_ascii_lowercase())
        .collect();
    if field_names.is_empty() && !matches!(ty.role, ArchRole::DomainEntity) {
        return;
    }

    let before = ty.methods.len();
    ty.methods.retain(|m| {
        if m.endpoint.is_some() {
            return true;
        }
        let lower = m.name.to_ascii_lowercase();
        if matches!(m.name.as_str(), "toString" | "hashCode") && m.params.is_empty() {
            return false;
        }
        if m.name == "equals" && m.params.len() == 1 {
            return false;
        }
        if let Some(prop) = lower.strip_prefix("get") {
            if m.params.is_empty() && field_names.contains(prop) {
                return false;
            }
        }
        if let Some(prop) = lower.strip_prefix("is") {
            if m.params.is_empty() && field_names.contains(prop) {
                return false;
            }
        }
        if let Some(prop) = lower.strip_prefix("set") {
            if m.params.len() == 1 && field_names.contains(prop) {
                return false;
            }
        }
        true
    });
    ty.boilerplate_stripped = before.saturating_sub(ty.methods.len());
}

fn classify_arch_role(ty: &RichJavaType) -> ArchRole {
    let pkg = ty.java_package.to_ascii_lowercase();
    let has_anno = |key: &str| ty.annotations.iter().any(|a| a.contains(key));

    // Spring Boot 启动入口类
    if has_anno("SpringBootApplication")
        || (ty.name.ends_with("Application") && ty.methods.iter().any(|m| m.name == "main"))
    {
        return ArchRole::InfraGlue;
    }

    // 持久化 Mapper
    if has_anno("Mapper")
        || ty.name.ends_with("Mapper")
        || pkg.split('.').any(|seg| seg == "mapper")
        || ty.extends_list.iter().any(|e| e.contains("BaseMapper"))
    {
        return ArchRole::PersistenceMapper;
    }

    // 技术配置、过滤链、异常处理、Support 工具、嵌套 Request/Response/DTO
    let is_config_pkg = pkg.split('.').any(|seg| matches!(seg, "config" | "infra" | "filter" | "exception"));
    let is_glue_anno = has_anno("Configuration")
        || has_anno("ConfigurationProperties")
        || has_anno("RestControllerAdvice")
        || has_anno("ControllerAdvice");
    let is_glue_suffix = ty.name.ends_with("Filter")
        || ty.name.ends_with("Properties")
        || ty.name.ends_with("Configuration")
        || ty.name.ends_with("Config")
        || ty.name.ends_with("Exception")
        || ty.name.ends_with("ExceptionHandler")
        || ty.name.ends_with("Envelope")
        || ty.name.ends_with("Support")
        || ty.name.ends_with("Request")
        || ty.name.ends_with("Response")
        || ty.name.ends_with("DTO")
        || ty.name.ends_with("Dto")
        || ty.name.ends_with("Payload");

    if is_config_pkg || is_glue_anno || is_glue_suffix || (ty.is_nested && ty.is_record) {
        return ArchRole::InfraGlue;
    }

    if (has_anno("RestController") || has_anno("Controller") || ty.name.ends_with("Controller"))
        && !ty.name.ends_with("Support")
    {
        return ArchRole::Entrypoint;
    }

    if has_anno("Service")
        || ty.name.ends_with("Service")
        || ty.name.ends_with("Application")
        || pkg.split('.').any(|seg| seg == "service")
    {
        // 非嵌套且非枚举的 service 包类型优先归为应用/领域服务（内部静态 enum 保留为 DomainEnum）
        if ty.is_enum {
            return ArchRole::DomainEnum;
        }
        if ty.is_record {
            return ArchRole::InfraGlue;
        }
        return ArchRole::AppService;
    }

    if ty.is_enum {
        return ArchRole::DomainEnum;
    }

    if has_anno("TableName")
        || has_anno("Table")
        || has_anno("Entity")
        || ty.name.ends_with("Entity")
        || pkg.split('.').any(|seg| seg == "entity")
    {
        return ArchRole::DomainEntity;
    }

    if ty.is_record {
        ArchRole::InfraGlue
    } else {
        ArchRole::DomainEntity
    }
}

// ============================================================================
// Java 注解、路由、前置条件与调用链解析辅助函数
// ============================================================================

fn extract_leading_annotations(slice: &str) -> (Vec<String>, String) {
    let mut annos = Vec::new();
    let bytes = slice.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;

    while i < bytes.len() {
        i = skip_ws(slice, i);
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'@' {
            let end = skip_annotation_quote_aware(slice, i);
            annos.push(slice[i..end].trim().to_string());
            i = end;
            continue;
        }
        // 遇到非注解标记，把剩余声明拷出（同时剥离参数中残留的内联注解）
        out.push_str(&strip_inline_annotations_quote_aware(&slice[i..]));
        break;
    }
    (annos, out.trim().to_string())
}

fn strip_inline_annotations_quote_aware(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let end = skip_string_literal(s, i);
            out.push_str(&s[i..end]);
            i = end;
            continue;
        }
        if bytes[i] == b'@' {
            i = skip_annotation_quote_aware(s, i);
            out.push(' ');
            continue;
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn skip_annotation_quote_aware(s: &str, start: usize) -> usize {
    let bytes = s.as_bytes();
    let mut i = start + 1;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
    {
        i += 1;
    }
    let after = skip_ws(s, i);
    if after < bytes.len() && bytes[after] == b'(' {
        if let Some(rp) = find_matching_paren_quote_aware(s, after) {
            return rp + 1;
        }
    }
    i
}

fn extract_first_string_literal(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let end = skip_string_literal(s, i);
            if end >= i + 2 {
                return Some(s[i + 1..end - 1].to_string());
            }
        }
        i += 1;
    }
    None
}

fn extract_table_name_from_annotations(annos: &[String]) -> Option<String> {
    for a in annos {
        if a.starts_with("@TableName") || a.starts_with("@Table") {
            if let Some(val) = extract_first_string_literal(a) {
                if !val.trim().is_empty() {
                    return Some(val.trim().to_ascii_lowercase());
                }
            }
        }
    }
    None
}

fn extract_request_mapping_prefix(annos: &[String]) -> Option<String> {
    for a in annos {
        if a.starts_with("@RequestMapping") {
            if let Some(val) = extract_first_string_literal(a) {
                return Some(val.trim().to_string());
            }
        }
    }
    None
}

fn extract_method_endpoint(annos: &[String], class_prefix: Option<&str>) -> Option<String> {
    let mut method_verb = None;
    let mut sub_path = String::new();

    for a in annos {
        let trimmed = a.trim();
        let simple = trimmed
            .trim_start_matches('@')
            .split('(')
            .next()
            .unwrap_or("")
            .rsplit('.')
            .next()
            .unwrap_or("");
        match simple {
            "GetMapping" => {
                method_verb = Some("GET");
                sub_path = extract_first_string_literal(trimmed).unwrap_or_default();
                break;
            }
            "PostMapping" => {
                method_verb = Some("POST");
                sub_path = extract_first_string_literal(trimmed).unwrap_or_default();
                break;
            }
            "PutMapping" => {
                method_verb = Some("PUT");
                sub_path = extract_first_string_literal(trimmed).unwrap_or_default();
                break;
            }
            "DeleteMapping" => {
                method_verb = Some("DELETE");
                sub_path = extract_first_string_literal(trimmed).unwrap_or_default();
                break;
            }
            "PatchMapping" => {
                method_verb = Some("PATCH");
                sub_path = extract_first_string_literal(trimmed).unwrap_or_default();
                break;
            }
            "RequestMapping" => {
                sub_path = extract_first_string_literal(trimmed).unwrap_or_default();
                method_verb = Some(if trimmed.contains("POST") {
                    "POST"
                } else if trimmed.contains("PUT") {
                    "PUT"
                } else if trimmed.contains("DELETE") {
                    "DELETE"
                } else if trimmed.contains("PATCH") {
                    "PATCH"
                } else {
                    "GET"
                });
                break;
            }
            _ => {}
        }
    }

    let verb = method_verb?;
    let prefix = class_prefix.unwrap_or("").trim().trim_end_matches('/');
    let suffix = sub_path.trim();
    let full_path = if prefix.is_empty() && suffix.is_empty() {
        "/".to_string()
    } else if suffix.is_empty() {
        prefix.to_string()
    } else if prefix.is_empty() {
        if suffix.starts_with('/') {
            suffix.to_string()
        } else {
            format!("/{suffix}")
        }
    } else if suffix.starts_with('/') {
        format!("{prefix}{suffix}")
    } else {
        format!("{prefix}/{suffix}")
    };
    Some(format!("{verb} {full_path}"))
}

fn extract_method_preconditions(body: &str) -> Vec<String> {
    let mut preconds = Vec::new();
    for line in body.lines().take(12) {
        let t = line.trim();
        if t.is_empty() || t == "{" {
            continue;
        }
        if t.starts_with("require") || t.starts_with("authorize") {
            let short: String = t.trim_end_matches(';').chars().take(48).collect();
            if !preconds.contains(&short) {
                preconds.push(short);
            }
        } else if t.contains("AccessGate.require")
            || t.contains("Objects.requireNonNull")
            || t.contains("Assert.")
        {
            let short: String = t.trim_end_matches(';').chars().take(52).collect();
            if !preconds.contains(&short) {
                preconds.push(short);
            }
        }
        if preconds.len() >= 3 {
            break;
        }
    }
    preconds
}

/// 扫描方法体内的 `receiver.method(...)` 调用链，忽略 JDK 常规集合与日志调用。
fn extract_method_body_calls(body: &str) -> Vec<(String, String)> {
    let mut calls = Vec::new();
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        if bytes[i] == b'"' {
            i = skip_string_literal(body, i);
            continue;
        }
        if bytes[i] == b'.' && i > 0 {
            // 向前读取 receiver 标识符
            let mut r_start = i;
            while r_start > 0
                && (bytes[r_start - 1].is_ascii_alphanumeric() || bytes[r_start - 1] == b'_')
            {
                r_start -= 1;
            }
            let receiver = &body[r_start..i];
            let m_start = skip_ws(body, i + 1);
            let mut m_end = m_start;
            while m_end < len
                && (bytes[m_end].is_ascii_alphanumeric() || bytes[m_end] == b'_')
            {
                m_end += 1;
            }
            let method = &body[m_start..m_end];
            let after_m = skip_ws(body, m_end);
            if !receiver.is_empty()
                && !method.is_empty()
                && after_m < len
                && bytes[after_m] == b'('
                && !matches!(
                    receiver,
                    "log" | "logger" | "System" | "Objects" | "String" | "Map" | "List" | "Set"
                        | "UUID" | "Optional" | "Collections" | "Instant" | "Duration" | "Clock"
                        | "LocalDateTime" | "BigDecimal" | "Integer" | "Long" | "Boolean"
                )
            {
                let pair = (receiver.to_string(), method.to_string());
                if !calls.contains(&pair) {
                    calls.push(pair);
                }
            }
        }
        i += 1;
    }
    calls
}

fn parse_extends_implements(
    tokens: &[String],
    extends_list: &mut Vec<String>,
    implements_list: &mut Vec<String>,
) {
    #[derive(Copy, Clone, PartialEq, Eq)]
    enum Clause {
        None,
        Extends,
        Implements,
        Permits,
    }
    let mut cur = Clause::None;
    let mut buf = String::new();
    let flush = |c: Clause, b: &mut String, ext: &mut Vec<String>, imp: &mut Vec<String>| {
        let s = b.trim();
        if s.is_empty() {
            b.clear();
            return;
        }
        for part in split_top_level_comma(s) {
            let t = strip_generics_and_parens(part).trim().to_string();
            if !t.is_empty() {
                match c {
                    Clause::Extends => ext.push(t),
                    Clause::Implements => imp.push(t),
                    _ => {}
                }
            }
        }
        b.clear();
    };

    for tok in tokens {
        if tok.starts_with('(') {
            continue;
        }
        match tok.as_str() {
            "extends" => {
                flush(cur, &mut buf, extends_list, implements_list);
                cur = Clause::Extends;
            }
            "implements" => {
                flush(cur, &mut buf, extends_list, implements_list);
                cur = Clause::Implements;
            }
            "permits" => {
                flush(cur, &mut buf, extends_list, implements_list);
                cur = Clause::Permits;
            }
            _ => {
                if cur != Clause::None && cur != Clause::Permits {
                    if !buf.is_empty() {
                        buf.push(' ');
                    }
                    buf.push_str(tok);
                }
            }
        }
    }
    flush(cur, &mut buf, extends_list, implements_list);
}

fn extract_record_components_quote_aware(
    header: &str,
    type_name: &str,
) -> Option<Vec<(String, String)>> {
    let idx = header.find(type_name)?;
    let rest = &header[idx + type_name.len()..];
    let lparen = find_char_outside_quotes(rest, 0, b'(')?;
    let rparen = find_matching_paren_quote_aware(rest, lparen)?;
    let inside = rest[lparen + 1..rparen].trim();
    if inside.is_empty() {
        return Some(Vec::new());
    }
    let mut comps = Vec::new();
    for (i, part) in split_top_level_comma(inside).into_iter().enumerate() {
        let (_, p_clean) = extract_leading_annotations(part);
        let toks = tokenize_header(&p_clean);
        if toks.len() >= 2 {
            let name = toks.last().unwrap().clone();
            let ty = toks[..toks.len() - 1].join(" ");
            comps.push((ty, name));
        } else if toks.len() == 1 {
            comps.push((toks[0].clone(), format!("field{i}")));
        }
    }
    Some(comps)
}

fn skip_string_literal(s: &str, start: usize) -> usize {
    let bytes = s.as_bytes();
    if start + 2 < bytes.len()
        && bytes[start] == b'"'
        && bytes[start + 1] == b'"'
        && bytes[start + 2] == b'"'
    {
        let mut i = start + 3;
        while i < bytes.len() {
            if bytes[i] == b'\\' {
                i = (i + 2).min(bytes.len());
                continue;
            }
            if i + 2 < bytes.len() && bytes[i] == b'"' && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' {
                return i + 3;
            }
            i += 1;
        }
        return bytes.len();
    }
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i = (i + 2).min(bytes.len());
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn find_char_outside_quotes(s: &str, start: usize, target: u8) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = skip_string_literal(s, i);
            continue;
        }
        if bytes[i] == target {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_matching_paren_quote_aware(s: &str, open_pos: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut i = open_pos;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = skip_string_literal(s, i);
            continue;
        }
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn find_matching_brace_quote_aware(s: &str, open_pos: usize) -> usize {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut i = open_pos;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = skip_string_literal(s, i);
            continue;
        }
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    bytes.len().saturating_sub(1)
}

fn find_header_end_quote_aware(code: &str, start: usize) -> Option<(usize, u8)> {
    let bytes = code.as_bytes();
    let mut i = start;
    let mut paren = 0usize;
    let mut angle = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = skip_string_literal(code, i);
            continue;
        }
        if bytes[i] == b'@' && paren == 0 && angle == 0 {
            i = skip_annotation_quote_aware(code, i);
            continue;
        }
        match bytes[i] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'<' => angle += 1,
            b'>' => angle = angle.saturating_sub(1),
            b'{' | b';' if paren == 0 && angle == 0 => return Some((i, bytes[i])),
            _ => {}
        }
        i += 1;
    }
    None
}

fn find_enum_semi_quote_aware(body: &str) -> usize {
    let bytes = body.as_bytes();
    let mut paren = 0usize;
    let mut brace = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = skip_string_literal(body, i);
            continue;
        }
        match bytes[i] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'{' => brace += 1,
            b'}' => brace = brace.saturating_sub(1),
            b';' if paren == 0 && brace == 0 => return i,
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

fn find_member_delimiter_quote_aware(code: &str, start: usize) -> Option<(usize, u8)> {
    let bytes = code.as_bytes();
    let mut i = start;
    let mut paren = 0usize;
    let mut angle = 0usize;
    let mut bracket = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = skip_string_literal(code, i);
            continue;
        }
        if bytes[i] == b'@' && paren == 0 && angle == 0 && bracket == 0 {
            i = skip_annotation_quote_aware(code, i);
            continue;
        }
        match bytes[i] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            b'<' => angle += 1,
            b'>' => angle = angle.saturating_sub(1),
            b'{' | b';' if paren == 0 && angle == 0 && bracket == 0 => return Some((i, bytes[i])),
            _ => {}
        }
        i += 1;
    }
    None
}

fn contains_type_keyword_outside_parens(decl: &str) -> bool {
    let no_paren = decl.split('(').next().unwrap_or(decl);
    no_paren
        .split_whitespace()
        .any(|tok| matches!(tok, "class" | "interface" | "enum" | "record"))
}

fn looks_like_method_sig(decl: &str) -> bool {
    let eq_pos = find_char_outside_quotes(decl, 0, b'=');
    let lparen_pos = find_char_outside_quotes(decl, 0, b'(');
    match (lparen_pos, eq_pos) {
        (Some(lp), Some(eq)) => lp < eq,
        (Some(_), None) => true,
        _ => false,
    }
}

// ============================================================================
// 阶段 3：纵向子域聚类与模型物化
// ============================================================================

struct MaterializedModel {
    root_pkg_id: String,
    domain_pkg_ids: BTreeMap<String, String>,
    business_domains: Vec<String>,
    table_ids: BTreeMap<String, String>,
    table_domains: BTreeMap<String, String>,
    /// `(java_package, type_name)` -> `element_id`
    type_el_ids: BTreeMap<(String, String), String>,
    /// simple `type_name` -> `element_id`（优先核心非折叠类型）
    simple_name_to_el_id: HashMap<String, String>,
    /// `element_id` -> `domain_key`
    el_domains: HashMap<String, String>,
    /// `element_id` -> `ArchRole`
    el_roles: HashMap<String, ArchRole>,
    /// `Mapper` 元素名 -> 映射实体元素 ID
    mapper_to_entity_el: HashMap<String, String>,
    /// `Controller -> Mapper` 直接违规列表 `(controller_name, mapper_name)`
    direct_controller_mappers: Vec<(String, String)>,
    /// 原始解析 Java 类型快照（按 index 对应）
    rich_types: Vec<RichJavaType>,
    /// 跨域原始服务调用计数 `(src_domain, tgt_domain)` -> `weight`
    raw_domain_calls: BTreeMap<(String, String), usize>,
    core_element_count: usize,
    folded_noise_count: usize,
    pending_enrichment_count: usize,
}

fn detect_base_package(types: &[RichJavaType], explicit: Option<&str>) -> String {
    if let Some(bp) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return bp.to_string();
    }
    let layer_markers = [
        "controller",
        "service",
        "entity",
        "mapper",
        "config",
        "domain",
        "repository",
        "dto",
        "model",
        "api",
    ];
    let mut prefix_counts: HashMap<String, usize> = HashMap::new();
    for t in types {
        if t.java_package.is_empty() {
            continue;
        }
        let segs: Vec<&str> = t.java_package.split('.').collect();
        if let Some(idx) = segs
            .iter()
            .position(|s| layer_markers.contains(&s.to_ascii_lowercase().as_str()))
        {
            if idx > 0 {
                let prefix = segs[..idx].join(".");
                *prefix_counts.entry(prefix).or_insert(0) += 1;
            }
        }
    }
    prefix_counts
        .into_iter()
        .max_by_key(|(_, cnt)| *cnt)
        .map(|(p, _)| p)
        .unwrap_or_default()
}

fn extract_subdomain_from_package(java_package: &str, base_pkg: &str) -> String {
    let mut rel = java_package.trim();
    if !base_pkg.is_empty() {
        if let Some(rest) = rel.strip_prefix(base_pkg) {
            rel = rest.trim_start_matches('.');
        }
    }
    let tech_layers = [
        "controller",
        "service",
        "entity",
        "mapper",
        "impl",
        "domain",
        "repository",
        "application",
        "dto",
        "model",
        "support",
        "store",
        "api",
        "vo",
    ];
    let meaningful: Vec<&str> = rel
        .split('.')
        .filter(|s| !s.is_empty() && !tech_layers.contains(&s.to_ascii_lowercase().as_str()))
        .collect();
    if let Some(first) = meaningful.first() {
        first.to_ascii_lowercase()
    } else {
        "core".to_string()
    }
}

fn pascal_to_snake_base(name: &str) -> String {
    let trimmed = name.strip_suffix("Entity").unwrap_or(name);
    let mut out = String::new();
    for (i, ch) in trimmed.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

fn infer_table_domain_fallback(table_name: &str) -> &'static str {
    let t = table_name;
    if t.starts_with("risk_")
        || t.starts_with("notification_")
        || t.starts_with("night_")
        || t.starts_with("observation_")
        || t.starts_with("contact_")
        || t.starts_with("assessment_")
        || t.starts_with("live_stream_")
    {
        "alert"
    } else if t.starts_with("device_") || t == "device" || t.starts_with("command_") {
        "device"
    } else if t.starts_with("trade_")
        || t.starts_with("payment_")
        || t.starts_with("refund_")
        || t.starts_with("sales_")
    {
        "pay"
    } else if t.starts_with("entitlement")
        || t.starts_with("quota_")
        || t.starts_with("product")
    {
        "entitlement"
    } else if t.starts_with("ad_")
        || t.starts_with("advertiser_")
        || t.starts_with("review_")
        || t.starts_with("feedback_")
        || t == "announcement"
    {
        "ads"
    } else if t.starts_with("tongue_") {
        "tongue"
    } else if t.starts_with("content_") {
        "content"
    } else if t.starts_with("activity_")
        || t.starts_with("group_")
        || t.starts_with("social_group")
        || t.starts_with("participation_")
    {
        "activity"
    } else if t.starts_with("point") || t.starts_with("redemption") || t.starts_with("referral") {
        "points"
    } else if t.starts_with("match_")
        || t.starts_with("social_")
        || t.starts_with("conversation_")
        || t.starts_with("companion")
        || t.starts_with("subject_interest")
    {
        "social"
    } else if t.starts_with("agent_")
        || t.starts_with("turn")
        || t.starts_with("ai_task")
        || t.starts_with("action_intent")
        || t.starts_with("pending_action")
    {
        "agent"
    } else if t.starts_with("reminder_") || t.starts_with("family_message") {
        "reminder"
    } else if t.starts_with("auth_")
        || t.starts_with("login_")
        || t.starts_with("consent_")
        || t.starts_with("privacy_")
        || t.starts_with("profile_")
        || t.starts_with("role_")
        || t.starts_with("subject_")
        || t.starts_with("caller_")
        || t.starts_with("verification_")
        || t.starts_with("memory_")
        || t.starts_with("field_definition")
        || t.starts_with("app_preference")
    {
        "account"
    } else if t.starts_with("parameter_")
        || t.starts_with("map_")
        || t.starts_with("location_")
        || t.starts_with("vision_")
        || t.starts_with("business_operation")
    {
        "ops"
    } else {
        "core"
    }
}

fn build_domain_model(
    doc: &mut ProjectDocument,
    src_dir: &Path,
    base_pkg: &str,
    parsed_tables: &BTreeMap<String, ParsedSqlTable>,
    rich_types: &[RichJavaType],
    preserved_cache: &mut PreservedReverseCache,
) -> MaterializedModel {
    let root_pkg_id = doc.allocate_id("pkg");
    doc.packages.push(PackageNode {
        id: root_pkg_id.clone(),
        name: "90_code_reality".to_string(),
        logical_name: Some("90_代码现状逆向 (As-Is)".to_string()),
        parent_id: None,
        language: Some("java".to_string()),
        module_root: Some(src_dir.to_string_lossy().replace('\\', "/")),
        layer: Some(ModelLayer::Reversed),
    });

    let infra_pkg_id = doc.allocate_id("pkg");
    doc.packages.push(PackageNode {
        id: infra_pkg_id.clone(),
        name: "infra".to_string(),
        logical_name: Some("基础设施与配置支持".to_string()),
        parent_id: Some(root_pkg_id.clone()),
        language: Some("java".to_string()),
        module_root: None,
        layer: Some(ModelLayer::Reversed),
    });

    // 1. 预计算每个 Java 类型的业务子域（嵌套类型继承父类型域）
    let mut type_domains: Vec<String> = Vec::with_capacity(rich_types.len());
    for ty in rich_types {
        if ty.role == ArchRole::InfraGlue {
            type_domains.push("infra".to_string());
        } else {
            type_domains.push(extract_subdomain_from_package(&ty.java_package, base_pkg));
        }
    }

    // 2. 匹配 Entity -> Table，确定 SQL 表所属业务域
    let mut table_domains: BTreeMap<String, String> = BTreeMap::new();
    let mut entity_mapped_table_name: Vec<Option<String>> = vec![None; rich_types.len()];
    for (idx, ty) in rich_types.iter().enumerate() {
        if ty.role != ArchRole::DomainEntity {
            continue;
        }
        let candidate_tbl = ty
            .table_name_anno
            .clone()
            .filter(|t| parsed_tables.contains_key(t))
            .or_else(|| {
                let snake = pascal_to_snake_base(&ty.name);
                parsed_tables.contains_key(&snake).then_some(snake)
            });
        if let Some(tbl_name) = candidate_tbl {
            if type_domains[idx] != "core" && type_domains[idx] != "infra" {
                table_domains
                    .entry(tbl_name.clone())
                    .or_insert_with(|| type_domains[idx].clone());
            }
            entity_mapped_table_name[idx] = Some(tbl_name);
        }
    }
    for tbl_name in parsed_tables.keys() {
        table_domains
            .entry(tbl_name.clone())
            .or_insert_with(|| infer_table_domain_fallback(tbl_name).to_string());
    }

    // 收集所有非 infra 业务子域
    let mut domain_set: BTreeSet<String> = BTreeSet::new();
    for d in &type_domains {
        if d != "infra" {
            domain_set.insert(d.clone());
        }
    }
    for d in table_domains.values() {
        domain_set.insert(d.clone());
    }
    let business_domains: Vec<String> = domain_set.into_iter().collect();

    let mut domain_pkg_ids: BTreeMap<String, String> = BTreeMap::new();
    for dom in &business_domains {
        let pkg_id = doc.allocate_id("pkg");
        doc.packages.push(PackageNode {
            id: pkg_id.clone(),
            name: dom.clone(),
            logical_name: Some(domain_logical_name(dom)),
            parent_id: Some(root_pkg_id.clone()),
            language: Some("java".to_string()),
            module_root: Some(src_dir.join(dom).to_string_lossy().replace('\\', "/")),
            layer: Some(ModelLayer::Reversed),
        });
        domain_pkg_ids.insert(dom.clone(), pkg_id);
    }

    let mut pending_enrichment_count = 0usize;
    let mut core_element_count = 0usize;
    let mut folded_noise_count = 0usize;

    // 3. 物化 SQL Table 元素
    let mut table_ids: BTreeMap<String, String> = BTreeMap::new();
    let mut el_domains: HashMap<String, String> = HashMap::new();
    for (tbl_name, tbl) in parsed_tables {
        let id = doc.allocate_id("tbl");
        let dom = table_domains
            .get(tbl_name)
            .cloned()
            .unwrap_or_else(|| "core".to_string());
        let pkg_id = domain_pkg_ids
            .get(&dom)
            .cloned()
            .or_else(|| Some(root_pkg_id.clone()));
        let mut el = SemanticElement::minimal(&id, SemanticKind::Table, tbl_name);
        el.origin = Some(ModelLayer::Reversed);
        el.logical_name = tbl.logical_name.clone();
        el.package_id = pkg_id;
        el.description = tbl.description.clone();
        el.stereotypes = vec!["Table".to_string()];
        el.tags
            .insert("semantic_source".to_string(), tbl.semantic_source.to_string());
        el.tags.insert("domain".to_string(), dom.clone());
        let primary_key = format!("table::{}", tbl_name.to_ascii_lowercase());
        if let Some(meta) = preserved_cache.take(&primary_key, None) {
            apply_preserved_meta(doc, &mut el, meta);
        }
        if el.tags.get("semantic_source").map(String::as_str) == Some("inferred") {
            pending_enrichment_count += 1;
        }
        el.columns = tbl
            .columns
            .iter()
            .map(|c| ColumnDef {
                name: c.name.clone(),
                logical_name: c.logical_name.clone(),
                data_type: c.data_type.clone(),
                pk: c.pk,
                fk: c.fk,
                not_null: c.not_null,
                unique: c.unique,
                default_value: c.default_value.clone(),
            })
            .collect();
        doc.elements.insert(id.clone(), el);
        table_ids.insert(tbl_name.clone(), id.clone());
        el_domains.insert(id, dom);
        core_element_count += 1;
    }

    // 4. 物化 SQL 外键关系
    let mut seen_er_pairs: HashSet<(String, String)> = HashSet::new();
    for tbl in parsed_tables.values() {
        let Some(src_id) = table_ids.get(&tbl.name) else {
            continue;
        };
        for fk in &tbl.foreign_keys {
            let Some(tgt_id) = table_ids.get(&fk.target_table) else {
                continue;
            };
            if src_id == tgt_id || !seen_er_pairs.insert((src_id.clone(), tgt_id.clone())) {
                continue;
            }
            let is_identifying = tbl
                .columns
                .iter()
                .find(|c| c.name == fk.source_col)
                .is_some_and(|c| c.pk);
            let rel_kind = if is_identifying {
                RelationKind::ErIdentifying
            } else {
                RelationKind::ErNonIdentifying
            };
            let rel_id = doc.allocate_id("rel");
            doc.relations.insert(
                rel_id.clone(),
                SemanticRelation {
                    id: rel_id,
                    kind: rel_kind,
                    name: fk.source_col.clone(),
                    logical_name: Some(format!("关联 {}", fk.target_table)),
                    source_id: src_id.clone(),
                    target_id: tgt_id.clone(),
                    stereotype: None,
                    guard: None,
                    effect: None,
                    source_end: RelationEnd {
                        role: Some(fk.source_col.clone()),
                        cardinality: Some(ErCardinality::ZeroMany),
                        ..Default::default()
                    },
                    target_end: RelationEnd {
                        role: Some(fk.target_col.clone()),
                        cardinality: Some(ErCardinality::One),
                        ..Default::default()
                    },
                },
            );
        }
    }

    // 5. 物化 Java SemanticElement
    let mut type_el_ids: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut simple_name_to_el_id: HashMap<String, String> = HashMap::new();
    let mut el_roles: HashMap<String, ArchRole> = HashMap::new();
    let mut mapper_generic_target: Vec<(String, String)> = Vec::new(); // (mapper_el_id, entity_simple_name)

    for (idx, ty) in rich_types.iter().enumerate() {
        let dom = &type_domains[idx];
        let is_folded = matches!(ty.role, ArchRole::InfraGlue | ArchRole::PersistenceMapper);
        let pkg_id = if is_folded {
            Some(infra_pkg_id.clone())
        } else {
            domain_pkg_ids
                .get(dom)
                .cloned()
                .or_else(|| Some(root_pkg_id.clone()))
        };

        let sem_kind = match ty.role {
            ArchRole::Entrypoint => SemanticKind::Class,
            ArchRole::AppService => {
                if ty.is_interface {
                    SemanticKind::Interface
                } else {
                    SemanticKind::Service
                }
            }
            ArchRole::DomainEnum => SemanticKind::Enum,
            ArchRole::DomainEntity => {
                if ty.is_interface {
                    SemanticKind::Interface
                } else if ty.is_abstract {
                    SemanticKind::AbstractClass
                } else {
                    SemanticKind::Class
                }
            }
            ArchRole::PersistenceMapper => SemanticKind::Interface,
            ArchRole::InfraGlue => {
                if ty.is_enum {
                    SemanticKind::Enum
                } else if ty.is_interface {
                    SemanticKind::Interface
                } else if ty.is_record {
                    SemanticKind::ValueObject
                } else {
                    SemanticKind::Class
                }
            }
        };

        let id = doc.allocate_id("el");
        let display_name = if ty.is_nested {
            if let Some(p) = &ty.parent_type_name {
                format!("{p}.{}", ty.name)
            } else {
                ty.name.clone()
            }
        } else {
            ty.name.clone()
        };

        let mut el = SemanticElement::minimal(&id, sem_kind, &display_name);
        el.origin = Some(ModelLayer::Reversed);
        el.logical_name = ty.logical_name.clone();
        el.package_id = pkg_id;
        el.description = ty.description.clone();
        el.source_path = Some(ty.relative_path.clone());
        el.mapped_table_id = entity_mapped_table_name[idx]
            .as_ref()
            .and_then(|tname| table_ids.get(tname).cloned());

        el.stereotypes = match ty.role {
            ArchRole::Entrypoint => vec!["Controller".to_string()],
            ArchRole::AppService => vec!["Service".to_string()],
            ArchRole::DomainEntity => {
                if el.mapped_table_id.is_some() {
                    vec!["Entity".to_string()]
                } else {
                    Vec::new()
                }
            }
            ArchRole::PersistenceMapper => vec!["Mapper".to_string()],
            ArchRole::InfraGlue => vec!["Infra".to_string()],
            ArchRole::DomainEnum => vec!["Enum".to_string()],
        };

        el.tags
            .insert("semantic_source".to_string(), ty.semantic_source.to_string());
        el.tags.insert("domain".to_string(), dom.clone());
        if is_folded {
            el.tags.insert("folded_noise".to_string(), "true".to_string());
        }

        el.enum_literals = ty.enum_literals.clone();
        el.attributes = ty
            .fields
            .iter()
            .filter(|f| !f.is_static)
            .map(|f| {
                let mult = infer_multiplicity_from_type(&f.raw_type);
                let data_type = if mult.is_some() {
                    unwrap_container_type(&f.raw_type)
                } else {
                    normalize_java_type_str(&f.raw_type)
                };
                AttributeDef {
                    visibility: f.visibility,
                    name: f.name.clone(),
                    logical_name: Some(synthesize_logical_name(&f.name, None)),
                    data_type,
                    multiplicity: mult,
                    default_value: None,
                }
            })
            .collect();

        el.operations = ty
            .methods
            .iter()
            .map(|m| OperationDef {
                visibility: m.visibility,
                name: m.name.clone(),
                logical_name: m.logical_name.clone(),
                params: m
                    .params
                    .iter()
                    .map(|(pt, pn)| ParameterDef {
                        name: pn.clone(),
                        data_type: normalize_java_type_str(pt),
                    })
                    .collect(),
                return_type: normalize_java_type_str(&m.return_type),
                endpoint: m.endpoint.clone(),
                preconditions: m.preconditions.clone(),
                postconditions: Vec::new(),
                requirement_ids: Vec::new(),
            })
            .collect();

        let mut semantic_inferred = ty.semantic_source == "inferred";
        let primary_key = format!("java::{}::{display_name}", ty.relative_path);
        let fallback_key = format!("type::{display_name}");
        if let Some(meta) = preserved_cache.take(&primary_key, Some(&fallback_key)) {
            apply_preserved_meta(doc, &mut el, meta);
            semantic_inferred =
                el.tags.get("semantic_source").map(String::as_str) == Some("inferred");
        }

        if is_folded {
            folded_noise_count += 1;
        } else {
            core_element_count += 1;
            if semantic_inferred {
                pending_enrichment_count += 1;
            }
        }

        if ty.role == ArchRole::PersistenceMapper {
            // 解析 BaseMapper<XxxEntity> 泛型参数
            for raw_ext in &ty.extends_list {
                let target_guess = ty.name.strip_suffix("Mapper").unwrap_or("");
                if !target_guess.is_empty() {
                    mapper_generic_target.push((id.clone(), format!("{target_guess}Entity")));
                } else {
                    let _ = raw_ext;
                }
            }
            if let Some(imp_entity) = ty
                .imports
                .iter()
                .map(|im| simplify_type_fqn(im))
                .find(|s| s.ends_with("Entity"))
            {
                mapper_generic_target.push((id.clone(), imp_entity));
            }
        }

        doc.elements.insert(id.clone(), el);
        type_el_ids.insert((ty.java_package.clone(), display_name.clone()), id.clone());
        if !ty.is_nested {
            simple_name_to_el_id
                .entry(ty.name.clone())
                .or_insert_with(|| id.clone());
        } else {
            simple_name_to_el_id
                .entry(display_name)
                .or_insert_with(|| id.clone());
        }
        el_domains.insert(id.clone(), dom.clone());
        el_roles.insert(id, ty.role);
    }

    // 6. 解析 Mapper -> Entity/Table 映射，并建立 Java 类间继承/实现/依赖关系
    let mut mapper_to_entity_el: HashMap<String, String> = HashMap::new();
    for (mapper_id, entity_name) in mapper_generic_target {
        if let Some(ent_id) = simple_name_to_el_id.get(&entity_name) {
            mapper_to_entity_el.entry(mapper_id).or_insert_with(|| ent_id.clone());
        }
    }

    let mut seen_sem_rels: HashSet<(String, String, RelationKind)> = HashSet::new();
    let mut direct_controller_mappers: Vec<(String, String)> = Vec::new();
    let mut raw_domain_calls: BTreeMap<(String, String), usize> = BTreeMap::new();

    for ty in rich_types {
        let display_name = if ty.is_nested {
            if let Some(p) = &ty.parent_type_name {
                format!("{p}.{}", ty.name)
            } else {
                ty.name.clone()
            }
        } else {
            ty.name.clone()
        };
        let Some(src_id) = type_el_ids
            .get(&(ty.java_package.clone(), display_name.clone()))
            .cloned()
        else {
            continue;
        };
        let src_dom = el_domains.get(&src_id).cloned().unwrap_or_default();

        let resolve_target = |simple: &str| -> Option<String> {
            type_el_ids
                .get(&(ty.java_package.clone(), simple.to_string()))
                .cloned()
                .or_else(|| simple_name_to_el_id.get(simple).cloned())
        };

        for ext in &ty.extends_list {
            if let Some(tgt_id) = resolve_target(ext) {
                if tgt_id != src_id
                    && seen_sem_rels.insert((src_id.clone(), tgt_id.clone(), RelationKind::Generalization))
                {
                    let rid = doc.allocate_id("rel");
                    doc.relations.insert(
                        rid.clone(),
                        SemanticRelation {
                            id: rid,
                            kind: RelationKind::Generalization,
                            name: String::new(),
                            logical_name: Some("继承".to_string()),
                            source_id: src_id.clone(),
                            target_id: tgt_id,
                            stereotype: None,
                            guard: None,
                            effect: None,
                            source_end: RelationEnd::default(),
                            target_end: RelationEnd::default(),
                        },
                    );
                }
            }
        }

        for imp in &ty.implements_list {
            if let Some(tgt_id) = resolve_target(imp) {
                if tgt_id != src_id
                    && seen_sem_rels.insert((src_id.clone(), tgt_id.clone(), RelationKind::Realization))
                {
                    let rid = doc.allocate_id("rel");
                    doc.relations.insert(
                        rid.clone(),
                        SemanticRelation {
                            id: rid,
                            kind: RelationKind::Realization,
                            name: String::new(),
                            logical_name: Some("实现".to_string()),
                            source_id: src_id.clone(),
                            target_id: tgt_id,
                            stereotype: None,
                            guard: None,
                            effect: None,
                            source_end: RelationEnd::default(),
                            target_end: RelationEnd::default(),
                        },
                    );
                }
            }
        }

        // 协作者注入关系：若为 Mapper 则自动转译为 Service -> Entity/Table 访问边
        if ty.role != ArchRole::InfraGlue && ty.role != ArchRole::PersistenceMapper {
            for dep in &ty.injected_types {
                let Some(mut tgt_id) = resolve_target(dep) else {
                    continue;
                };
                let tgt_role = el_roles.get(&tgt_id).copied();
                if tgt_role == Some(ArchRole::PersistenceMapper) {
                    if ty.role == ArchRole::Entrypoint {
                        direct_controller_mappers.push((ty.name.clone(), dep.clone()));
                    }
                    if let Some(ent_id) = mapper_to_entity_el.get(&tgt_id) {
                        tgt_id = ent_id.clone();
                    } else {
                        continue;
                    }
                } else if tgt_role == Some(ArchRole::InfraGlue) {
                    continue;
                }

                if tgt_id == src_id {
                    continue;
                }
                if let Some(tgt_dom) = el_domains.get(&tgt_id) {
                    if tgt_dom != "infra" && src_dom != "infra" && tgt_dom != &src_dom {
                        *raw_domain_calls
                            .entry((src_dom.clone(), tgt_dom.clone()))
                            .or_insert(0) += 1;
                    }
                }
                if seen_sem_rels.insert((src_id.clone(), tgt_id.clone(), RelationKind::Dependency)) {
                    let rid = doc.allocate_id("rel");
                    doc.relations.insert(
                        rid.clone(),
                        SemanticRelation {
                            id: rid,
                            kind: RelationKind::Dependency,
                            name: "uses".to_string(),
                            logical_name: Some("调用/依赖".to_string()),
                            source_id: src_id.clone(),
                            target_id: tgt_id,
                            stereotype: None,
                            guard: None,
                            effect: None,
                            source_end: RelationEnd::default(),
                            target_end: RelationEnd::default(),
                        },
                    );
                }
            }
        }
    }

    MaterializedModel {
        root_pkg_id,
        domain_pkg_ids,
        business_domains,
        table_ids,
        table_domains,
        type_el_ids,
        simple_name_to_el_id,
        el_domains,
        el_roles,
        mapper_to_entity_el,
        direct_controller_mappers,
        rich_types: rich_types.to_vec(),
        raw_domain_calls,
        core_element_count,
        folded_noise_count,
        pending_enrichment_count,
    }
}

// ============================================================================
// 阶段 3B：L0 -> L1 -> L2 金字塔图表生成与自动布局
// ============================================================================

fn build_pyramid_diagrams(
    doc: &mut ProjectDocument,
    model: &mut MaterializedModel,
    max_nodes: usize,
) -> Result<(Vec<String>, Vec<String>, Vec<String>, Vec<String>), ProjectError> {
    let mut all_ids = Vec::new();
    let mut l0_ids = Vec::new();
    let mut l1_ids = Vec::new();
    let mut l2_ids = Vec::new();

    // 1. L0 组件全景图
    let l0_comp_id = generate_l0_component_diagram(doc, model, max_nodes)?;
    l0_ids.push(l0_comp_id.clone());
    all_ids.push(l0_comp_id.clone());

    // 2. L0 全域业务子域与数据流向图
    let l0_dfd_id = generate_l0_dataflow_diagram(doc, model, &l0_comp_id)?;
    l0_ids.push(l0_dfd_id.clone());
    all_ids.push(l0_dfd_id);

    // 3. 每个业务子域的 L1 类图与 L1 物理 ER 图
    let mut domain_l1_class_diag: HashMap<String, String> = HashMap::new();
    for dom in &model.business_domains.clone() {
        let cls_diags = generate_l1_domain_class_diagrams(doc, model, dom, &l0_comp_id, max_nodes)?;
        if let Some(first_cls) = cls_diags.first() {
            domain_l1_class_diag.insert(dom.clone(), first_cls.clone());
        }
        for d in cls_diags {
            l1_ids.push(d.clone());
            all_ids.push(d);
        }

        let er_diags = generate_l1_domain_er_diagrams(doc, model, dom, &l0_comp_id, max_nodes)?;
        for d in er_diags {
            l1_ids.push(d.clone());
            all_ids.push(d);
        }
    }

    // 4. L2 精选调用时序图（Top 6~10 深度 >= 2 核心链路）
    let seq_diags =
        generate_l2_sequence_diagrams(doc, model, &domain_l1_class_diag, &l0_comp_id)?;
    for d in seq_diags {
        l2_ids.push(d.clone());
        all_ids.push(d);
    }

    // 5. L2 状态机图（核心状态枚举）
    let sm_diags =
        generate_l2_statemachine_diagrams(doc, model, &domain_l1_class_diag, &l0_comp_id)?;
    for d in sm_diags {
        l2_ids.push(d.clone());
        all_ids.push(d);
    }

    Ok((all_ids, l0_ids, l1_ids, l2_ids))
}

/// 将 > max_nodes 的业务子域按功能亲和度与调用耦合归并成 `<= max_nodes` 个宏观域组件。
fn cluster_macro_domains(
    business_domains: &[String],
    raw_calls: &BTreeMap<(String, String), usize>,
    max_nodes: usize,
) -> Vec<(String, String, Vec<String>)> {
    if business_domains.len() <= max_nodes {
        return business_domains
            .iter()
            .map(|d| (d.clone(), domain_logical_name(d), vec![d.clone()]))
            .collect();
    }

    // 预设语义相近的宏观域归并分组
    let affinity_groups: &[(&str, &str, &[&str])] = &[
        ("trade_pay", "交易支付与权益域", &["pay", "entitlement"]),
        ("growth_marketing", "活动积分与营销域", &["activity", "points"]),
        ("health_content", "内容与健康评估域", &["content", "tongue"]),
        ("care_device", "设备与照护提醒域", &["device", "reminder"]),
        ("ops_platform", "运营配置与基础域", &["ops", "gap", "core"]),
    ];

    let mut assigned: HashSet<String> = HashSet::new();
    let mut macros: Vec<(String, String, Vec<String>)> = Vec::new();
    let dom_set: HashSet<&String> = business_domains.iter().collect();

    for &(m_key, m_zh, members) in affinity_groups {
        let present: Vec<String> = members
            .iter()
            .filter(|m| dom_set.contains(&m.to_string()))
            .map(|m| (*m).to_string())
            .collect();
        if !present.is_empty() {
            for p in &present {
                assigned.insert(p.clone());
            }
            if present.len() == 1 {
                let d = &present[0];
                macros.push((d.clone(), domain_logical_name(d), present));
            } else {
                macros.push((m_key.to_string(), m_zh.to_string(), present));
            }
        }
    }
    for d in business_domains {
        if !assigned.contains(d) {
            macros.push((d.clone(), domain_logical_name(d), vec![d.clone()]));
        }
    }

    // 若仍超过 max_nodes，则按跨域耦合权重把最小宏观域合并到耦合最强的邻居
    while macros.len() > max_nodes {
        let mut best_merge: Option<(usize, usize, usize)> = None;
        let last_idx = macros.len() - 1;
        // 挑成员最少的宏观域进行合并
        let src_idx = (0..macros.len())
            .min_by_key(|&i| macros[i].2.len())
            .unwrap_or(last_idx);
        for tgt_idx in 0..macros.len() {
            if tgt_idx == src_idx {
                continue;
            }
            let mut w = 0usize;
            for sd in &macros[src_idx].2 {
                for td in &macros[tgt_idx].2 {
                    w += raw_calls.get(&(sd.clone(), td.clone())).copied().unwrap_or(0);
                    w += raw_calls.get(&(td.clone(), sd.clone())).copied().unwrap_or(0);
                }
            }
            if best_merge.is_none_or(|(_, _, bw)| w > bw) {
                best_merge = Some((src_idx, tgt_idx, w));
            }
        }
        if let Some((s, t, _)) = best_merge {
            let moved = macros.remove(s);
            let adj_t = if s < t { t - 1 } else { t };
            macros[adj_t].2.extend(moved.2);
        } else {
            break;
        }
    }

    macros
}

fn generate_l0_component_diagram(
    doc: &mut ProjectDocument,
    model: &MaterializedModel,
    max_nodes: usize,
) -> Result<String, ProjectError> {
    let diag_id = doc.allocate_id("diag");
    let mut diag = DiagramDocument::empty(
        &diag_id,
        DiagramKind::Component,
        "L0_系统业务子域组件全景图",
        DiagramLevel::L0,
    );
    diag.logical_name = Some("L0 系统业务子域组件全景图".to_string());
    diag.owner_package_id = Some(model.root_pkg_id.clone());
    diag.agent_added = false;

    let macros = cluster_macro_domains(&model.business_domains, &model.raw_domain_calls, max_nodes);
    let mut sub_to_macro: HashMap<String, usize> = HashMap::new();
    let mut macro_comp_ids: Vec<String> = Vec::with_capacity(macros.len());
    let mut macro_node_ids: Vec<String> = Vec::with_capacity(macros.len());

    for (idx, (m_key, m_zh, subs)) in macros.iter().enumerate() {
        for s in subs {
            sub_to_macro.insert(s.clone(), idx);
        }
        let el_id = doc.allocate_id("el");
        let mut el = SemanticElement::minimal(&el_id, SemanticKind::Component, m_key);
        el.origin = Some(ModelLayer::Reversed);
        el.logical_name = Some(m_zh.clone());
        el.package_id = subs
            .first()
            .and_then(|s| model.domain_pkg_ids.get(s).cloned())
            .or_else(|| Some(model.root_pkg_id.clone()));
        el.stereotypes = vec!["Subsystem".to_string()];
        el.tags.insert("domain".to_string(), m_key.clone());
        el.tags.insert("subdomains".to_string(), subs.join(","));
        el.tags
            .insert("semantic_source".to_string(), "inferred".to_string());
        doc.elements.insert(el_id.clone(), el);

        let node_id = doc.allocate_id("node");
        diag.nodes.push(NodePresentation::for_element(
            &node_id,
            &el_id,
            "component",
            0.0,
            0.0,
        ));
        macro_comp_ids.push(el_id);
        macro_node_ids.push(node_id);
    }

    // 聚合跨宏观域调用权重，仅保留单向主干强依赖以消除双向毛刺
    let mut pair_weights: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for ((sd, td), &w) in &model.raw_domain_calls {
        if let (Some(&si), Some(&ti)) = (sub_to_macro.get(sd), sub_to_macro.get(td)) {
            if si != ti {
                *pair_weights.entry((si, ti)).or_insert(0) += w;
            }
        }
    }

    let mut chosen_edges: Vec<(usize, usize, usize)> = Vec::new();
    for i in 0..macros.len() {
        for j in (i + 1)..macros.len() {
            let wij = pair_weights.get(&(i, j)).copied().unwrap_or(0);
            let wji = pair_weights.get(&(j, i)).copied().unwrap_or(0);
            if wij == 0 && wji == 0 {
                continue;
            }
            if wij >= wji {
                chosen_edges.push((i, j, wij));
            } else {
                chosen_edges.push((j, i, wji));
            }
        }
    }

    // 每个组件至多保留 Top-3 最强出向主干边，控制画布整洁
    let mut by_src: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (s, t, w) in chosen_edges {
        by_src.entry(s).or_default().push((t, w));
    }
    for (s, mut targets) in by_src {
        targets.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (t, w) in targets.into_iter().take(3) {
            let rel_id = doc.allocate_id("rel");
            let label = format!("调用 ({w})");
            doc.relations.insert(
                rel_id.clone(),
                SemanticRelation {
                    id: rel_id.clone(),
                    kind: RelationKind::Dependency,
                    name: label.clone(),
                    logical_name: Some(label.clone()),
                    source_id: macro_comp_ids[s].clone(),
                    target_id: macro_comp_ids[t].clone(),
                    stereotype: None,
                    guard: None,
                    effect: None,
                    source_end: RelationEnd::default(),
                    target_end: RelationEnd::default(),
                },
            );
            let edge_id = doc.allocate_id("edge");
            diag.edges.push(EdgePresentation {
                id: edge_id,
                relation_id: Some(rel_id),
                kind: RelationKind::Dependency,
                source_node_id: macro_node_ids[s].clone(),
                target_node_id: macro_node_ids[t].clone(),
                label,
                style: EdgeRouteStyle::Orthogonal,
                waypoints: Vec::new(),
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: None,
                target_handle: None,
            });
        }
    }

    doc.diagrams.insert(diag_id.clone(), diag);
    auto_layout_diagram(doc, &diag_id, false).map_err(ProjectError::BatchError)?;
    Ok(diag_id)
}

fn generate_l0_dataflow_diagram(
    doc: &mut ProjectDocument,
    model: &MaterializedModel,
    parent_l0_id: &str,
) -> Result<String, ProjectError> {
    let diag_id = doc.allocate_id("diag");
    let mut diag = DiagramDocument::empty(
        &diag_id,
        DiagramKind::DataFlow,
        "L0_全域业务子域与数据流向图",
        DiagramLevel::L0,
    );
    diag.logical_name = Some("L0 全域业务子域与数据流向图".to_string());
    diag.owner_package_id = Some(model.root_pkg_id.clone());
    diag.parent_diagram_id = Some(parent_l0_id.to_string());
    diag.agent_added = false;

    // 外部客户端与网关
    let ext_id = doc.allocate_id("el");
    let mut ext_el = SemanticElement::minimal(&ext_id, SemanticKind::ExternalEntity, "ClientGateway");
    ext_el.origin = Some(ModelLayer::Reversed);
    ext_el.logical_name = Some("外部客户端与API网关".to_string());
    ext_el.package_id = Some(model.root_pkg_id.clone());
    doc.elements.insert(ext_id.clone(), ext_el);
    let ext_node_id = doc.allocate_id("node");
    diag.nodes.push(NodePresentation::for_element(
        &ext_node_id,
        &ext_id,
        "external_entity",
        0.0,
        0.0,
    ));

    // 核心加工群（<= 6，确保整图总节点 <= 12）
    let proc_macros = cluster_macro_domains(&model.business_domains, &model.raw_domain_calls, 6);
    let mut proc_ids = Vec::new();
    let mut proc_node_ids = Vec::new();
    for (idx, (key, zh, _)) in proc_macros.iter().take(6).enumerate() {
        let pid = doc.allocate_id("el");
        let mut pel = SemanticElement::minimal(&pid, SemanticKind::Process, format!("P{}_{key}", idx + 1));
        pel.origin = Some(ModelLayer::Reversed);
        pel.logical_name = Some(format!("P{} {zh}", idx + 1));
        pel.package_id = Some(model.root_pkg_id.clone());
        doc.elements.insert(pid.clone(), pel);
        let nid = doc.allocate_id("node");
        diag.nodes.push(NodePresentation::for_element(&nid, &pid, "process", 0.0, 0.0));
        proc_ids.push(pid);
        proc_node_ids.push(nid);
    }

    // 核心存储群（<= 5）
    let store_count = proc_ids.len().clamp(1, 5);
    let store_macros = cluster_macro_domains(&model.business_domains, &model.raw_domain_calls, store_count);
    let mut store_ids = Vec::new();
    let mut store_node_ids = Vec::new();
    for (idx, (key, zh, _)) in store_macros.iter().take(5).enumerate() {
        let sid = doc.allocate_id("el");
        let mut sel = SemanticElement::minimal(&sid, SemanticKind::DataStore, format!("D{}_{key}_db", idx + 1));
        sel.origin = Some(ModelLayer::Reversed);
        sel.logical_name = Some(format!("D{} {zh}数据存储", idx + 1));
        sel.package_id = Some(model.root_pkg_id.clone());
        doc.elements.insert(sid.clone(), sel);
        let nid = doc.allocate_id("node");
        diag.nodes.push(NodePresentation::for_element(&nid, &sid, "data_store", 0.0, 0.0));
        store_ids.push(sid);
        store_node_ids.push(nid);
    }

    // 单调无交叉流：ExternalEntity <-> Process[i] <-> DataStore[mapped]（确保全节点出入流平衡）
    let p_len = proc_ids.len();
    let s_len = store_ids.len();
    for i in 0..p_len {
        add_dfd_edge(
            doc,
            &mut diag,
            &ext_id,
            &proc_ids[i],
            &ext_node_id,
            &proc_node_ids[i],
            "业务请求",
        );
        add_dfd_edge(
            doc,
            &mut diag,
            &proc_ids[i],
            &ext_id,
            &proc_node_ids[i],
            &ext_node_id,
            "响应结果",
        );

        let s_idx = (i * s_len) / p_len.max(1);
        add_dfd_edge(
            doc,
            &mut diag,
            &proc_ids[i],
            &store_ids[s_idx],
            &proc_node_ids[i],
            &store_node_ids[s_idx],
            "持久化写入",
        );
        add_dfd_edge(
            doc,
            &mut diag,
            &store_ids[s_idx],
            &proc_ids[i],
            &store_node_ids[s_idx],
            &proc_node_ids[i],
            "查询读取",
        );
    }

    doc.diagrams.insert(diag_id.clone(), diag);
    auto_layout_diagram(doc, &diag_id, false).map_err(ProjectError::BatchError)?;
    Ok(diag_id)
}

fn add_dfd_edge(
    doc: &mut ProjectDocument,
    diag: &mut DiagramDocument,
    src_el: &str,
    tgt_el: &str,
    src_node: &str,
    tgt_node: &str,
    label: &str,
) {
    let rel_id = doc.allocate_id("rel");
    doc.relations.insert(
        rel_id.clone(),
        SemanticRelation {
            id: rel_id.clone(),
            kind: RelationKind::DataFlow,
            name: label.to_string(),
            logical_name: Some(label.to_string()),
            source_id: src_el.to_string(),
            target_id: tgt_el.to_string(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );
    let edge_id = doc.allocate_id("edge");
    diag.edges.push(EdgePresentation {
        id: edge_id,
        relation_id: Some(rel_id),
        kind: RelationKind::DataFlow,
        source_node_id: src_node.to_string(),
        target_node_id: tgt_node.to_string(),
        label: label.to_string(),
        style: EdgeRouteStyle::Orthogonal,
        waypoints: Vec::new(),
        y_offset: None,
        source_label: None,
        target_label: None,
        source_handle: None,
        target_handle: None,
    });
}

fn generate_l1_domain_class_diagrams(
    doc: &mut ProjectDocument,
    model: &MaterializedModel,
    dom: &str,
    l0_parent_id: &str,
    max_nodes: usize,
) -> Result<Vec<String>, ProjectError> {
    let mut core_ids: Vec<String> = doc
        .elements
        .iter()
        .filter(|(id, el)| {
            model.el_domains.get(*id).map(String::as_str) == Some(dom)
                && !matches!(el.kind, SemanticKind::Table | SemanticKind::Component | SemanticKind::Process | SemanticKind::DataStore | SemanticKind::ExternalEntity)
                && !matches!(
                    model.el_roles.get(*id).copied(),
                    Some(ArchRole::InfraGlue | ArchRole::PersistenceMapper)
                )
        })
        .map(|(id, _)| id.clone())
        .collect();

    if core_ids.is_empty() {
        return Ok(Vec::new());
    }

    // 优先排列 Entrypoint -> AppService -> DomainEntity -> DomainEnum，使连通分片更有序
    core_ids.sort_by_key(|id| {
        let rank = match model.el_roles.get(id).copied() {
            Some(ArchRole::Entrypoint) => 0,
            Some(ArchRole::AppService) => 1,
            Some(ArchRole::DomainEntity) => 2,
            Some(ArchRole::DomainEnum) => 3,
            _ => 4,
        };
        (rank, doc.elements[id].name.clone())
    });

    let slice_cap = if core_ids.len() > max_nodes {
        max_nodes.min(6)
    } else {
        max_nodes
    };
    let slices = partition_connected_slices(&core_ids, &doc.relations, slice_cap);
    let total_slices = slices.len();
    let dom_zh = domain_logical_name(dom);
    let pkg_id = model.domain_pkg_ids.get(dom).cloned();
    let mut created_ids = Vec::new();

    for (s_idx, slice) in slices.into_iter().enumerate() {
        let diag_id = doc.allocate_id("diag");
        let suffix = if total_slices > 1 {
            format!(" (分片{})", s_idx + 1)
        } else {
            String::new()
        };
        let title = format!("L1_{dom}_核心服务与领域类图{suffix}");
        let logical = format!("L1 {dom_zh} 核心服务与领域类图{suffix}");
        let mut diag = DiagramDocument::empty(&diag_id, DiagramKind::Class, title, DiagramLevel::L1);
        diag.logical_name = Some(logical);
        diag.owner_package_id = pkg_id.clone();
        diag.parent_diagram_id = Some(l0_parent_id.to_string());
        diag.agent_added = false;

        let mut el_to_node: HashMap<String, String> = HashMap::new();
        for eid in &slice {
            let kind = doc.elements[eid].kind;
            let node_id = doc.allocate_id("node");
            let mut np = NodePresentation::for_element(
                &node_id,
                eid,
                semantic_kind_to_node_type(kind),
                0.0,
                0.0,
            );
            np.view = NodeViewOptions {
                hide_private: true,
                ..Default::default()
            };
            diag.nodes.push(np);
            el_to_node.insert(eid.clone(), node_id);
        }

        // 添加片内语义关系边（同对节点优先保留继承/实现，去除冗余重复边）
        let mut seen_pair: HashMap<(String, String), (usize, usize)> = HashMap::new(); // (src_node, tgt_node) -> (edge_idx, priority)
        let mut rels_sorted: Vec<SemanticRelation> = doc
            .relations
            .values()
            .filter(|r| {
                r.source_id != r.target_id
                    && el_to_node.contains_key(&r.source_id)
                    && el_to_node.contains_key(&r.target_id)
            })
            .cloned()
            .collect();
        rels_sorted.sort_by_key(|r| match r.kind {
            RelationKind::Generalization | RelationKind::Realization => 0,
            RelationKind::Composition | RelationKind::Aggregation | RelationKind::Association => 1,
            _ => 2,
        });

        for rel in &rels_sorted {
            let snode = &el_to_node[&rel.source_id];
            let tnode = &el_to_node[&rel.target_id];
            let key = if snode <= tnode {
                (snode.clone(), tnode.clone())
            } else {
                (tnode.clone(), snode.clone())
            };
            if seen_pair.contains_key(&key) {
                continue;
            }
            let eid = doc.allocate_id("edge");
            let idx = diag.edges.len();
            diag.edges.push(EdgePresentation {
                id: eid,
                relation_id: Some(rel.id.clone()),
                kind: rel.kind,
                source_node_id: snode.clone(),
                target_node_id: tnode.clone(),
                label: rel.logical_name.clone().unwrap_or_else(|| rel.name.clone()),
                style: EdgeRouteStyle::Orthogonal,
                waypoints: Vec::new(),
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: None,
                target_handle: None,
            });
            seen_pair.insert(key, (idx, 0));
        }

        doc.diagrams.insert(diag_id.clone(), diag);
        auto_layout_diagram(doc, &diag_id, false).map_err(ProjectError::BatchError)?;
        created_ids.push(diag_id);
    }

    Ok(created_ids)
}

fn generate_l1_domain_er_diagrams(
    doc: &mut ProjectDocument,
    model: &MaterializedModel,
    dom: &str,
    l0_parent_id: &str,
    max_nodes: usize,
) -> Result<Vec<String>, ProjectError> {
    let mut table_ids: Vec<String> = model
        .table_domains
        .iter()
        .filter(|(_, d)| d.as_str() == dom)
        .filter_map(|(tname, _)| model.table_ids.get(tname).cloned())
        .collect();
    if table_ids.is_empty() {
        return Ok(Vec::new());
    }
    table_ids.sort_by(|a, b| doc.elements[a].name.cmp(&doc.elements[b].name));

    let slice_cap = if table_ids.len() > max_nodes {
        max_nodes.min(6)
    } else {
        max_nodes
    };
    let slices = partition_connected_slices(&table_ids, &doc.relations, slice_cap);
    let total_slices = slices.len();
    let dom_zh = domain_logical_name(dom);
    let pkg_id = model.domain_pkg_ids.get(dom).cloned();
    let mut created_ids = Vec::new();

    for (s_idx, slice) in slices.into_iter().enumerate() {
        let diag_id = doc.allocate_id("diag");
        let suffix = if total_slices > 1 {
            format!(" (分片{})", s_idx + 1)
        } else {
            String::new()
        };
        let title = format!("L1_{dom}_数据库物理ER图{suffix}");
        let logical = format!("L1 {dom_zh} 数据库物理ER图{suffix}");
        let mut diag = DiagramDocument::empty(
            &diag_id,
            DiagramKind::EntityRelationship,
            title,
            DiagramLevel::L1,
        );
        diag.logical_name = Some(logical);
        diag.er_display_mode = ErDisplayMode::Physical;
        diag.owner_package_id = pkg_id.clone();
        diag.parent_diagram_id = Some(l0_parent_id.to_string());
        diag.agent_added = false;

        let mut el_to_node: HashMap<String, String> = HashMap::new();
        for tid in &slice {
            let node_id = doc.allocate_id("node");
            diag.nodes
                .push(NodePresentation::for_element(&node_id, tid, "table", 0.0, 0.0));
            el_to_node.insert(tid.clone(), node_id);
        }

        let er_rels: Vec<SemanticRelation> = doc
            .relations
            .values()
            .filter(|rel| {
                matches!(
                    rel.kind,
                    RelationKind::ErIdentifying | RelationKind::ErNonIdentifying
                ) && el_to_node.contains_key(&rel.source_id)
                    && el_to_node.contains_key(&rel.target_id)
            })
            .cloned()
            .collect();
        for rel in &er_rels {
            let snode = &el_to_node[&rel.source_id];
            let tnode = &el_to_node[&rel.target_id];
            let edge_id = doc.allocate_id("edge");
            diag.edges.push(EdgePresentation {
                id: edge_id,
                relation_id: Some(rel.id.clone()),
                kind: rel.kind,
                source_node_id: snode.clone(),
                target_node_id: tnode.clone(),
                label: rel.name.clone(),
                style: EdgeRouteStyle::Orthogonal,
                waypoints: Vec::new(),
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: None,
                target_handle: None,
            });
        }

        doc.diagrams.insert(diag_id.clone(), diag);
        auto_layout_diagram(doc, &diag_id, false).map_err(ProjectError::BatchError)?;
        created_ids.push(diag_id);
    }

    Ok(created_ids)
}

/// 按主连通聚簇将超限元素切分为每片 `<= max_nodes` 的子图，高连接度枢纽节点优先聚合其邻居。
fn partition_connected_slices(
    element_ids: &[String],
    relations: &BTreeMap<String, SemanticRelation>,
    max_nodes: usize,
) -> Vec<Vec<String>> {
    if element_ids.len() <= max_nodes {
        return vec![element_ids.to_vec()];
    }

    let allowed: HashSet<&str> = element_ids.iter().map(String::as_str).collect();
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for rel in relations.values() {
        if rel.source_id != rel.target_id
            && allowed.contains(rel.source_id.as_str())
            && allowed.contains(rel.target_id.as_str())
        {
            adj.entry(rel.source_id.as_str())
                .or_default()
                .push(rel.target_id.as_str());
            adj.entry(rel.target_id.as_str())
                .or_default()
                .push(rel.source_id.as_str());
        }
    }

    // 度数高的优先作为 BFS 聚类种子
    let mut seeds: Vec<&str> = element_ids.iter().map(String::as_str).collect();
    seeds.sort_by(|&a, &b| {
        let da = adj.get(a).map_or(0, Vec::len);
        let db = adj.get(b).map_or(0, Vec::len);
        db.cmp(&da)
    });

    let mut visited: HashSet<&str> = HashSet::new();
    let mut slices: Vec<Vec<String>> = Vec::new();
    let mut orphans: Vec<String> = Vec::new();

    for seed in seeds {
        if visited.contains(seed) {
            continue;
        }
        let deg = adj.get(seed).map_or(0, Vec::len);
        if deg == 0 {
            visited.insert(seed);
            orphans.push(seed.to_string());
            continue;
        }
        let mut cluster = Vec::new();
        let mut q = VecDeque::new();
        visited.insert(seed);
        q.push_back(seed);
        while let Some(cur) = q.pop_front() {
            cluster.push(cur.to_string());
            if cluster.len() >= max_nodes {
                break;
            }
            if let Some(nbrs) = adj.get(cur) {
                for &nb in nbrs {
                    if !visited.contains(nb) && cluster.len() + q.len() < max_nodes {
                        visited.insert(nb);
                        q.push_back(nb);
                    }
                }
            }
        }
        slices.push(cluster);
    }

    // 把孤立节点尽量并入未满片或凑成独立片
    for orph in orphans {
        if let Some(last) = slices.iter_mut().find(|s| s.len() < max_nodes) {
            last.push(orph);
        } else {
            slices.push(vec![orph]);
        }
    }

    slices
}

struct SequenceCandidate<'a> {
    ctrl: &'a RichJavaType,
    method: &'a RichMethod,
    domain: String,
    score: usize,
    hops: Vec<(String, String, String)>, // (caller_el_id, callee_el_id, message_label)
}

fn generate_l2_sequence_diagrams(
    doc: &mut ProjectDocument,
    model: &MaterializedModel,
    domain_l1_class_diag: &HashMap<String, String>,
    l0_fallback_id: &str,
) -> Result<Vec<String>, ProjectError> {
    // 索引类型：simple_name -> &RichJavaType
    let mut type_by_simple: HashMap<&str, &RichJavaType> = HashMap::new();
    for ty in &model.rich_types {
        if !ty.is_nested {
            type_by_simple.entry(ty.name.as_str()).or_insert(ty);
        }
    }

    let mut candidates: Vec<SequenceCandidate> = Vec::new();

    for ctrl in &model.rich_types {
        if ctrl.role != ArchRole::Entrypoint {
            continue;
        }
        let Some(ctrl_id) = model
            .type_el_ids
            .get(&(ctrl.java_package.clone(), ctrl.name.clone()))
            .cloned()
        else {
            continue;
        };
        let dom = model.el_domains.get(&ctrl_id).cloned().unwrap_or_default();
        let ctrl_field_map: HashMap<&str, String> = ctrl
            .fields
            .iter()
            .map(|f| (f.name.as_str(), simplify_type_fqn(&unwrap_container_type(&f.raw_type))))
            .collect();

        for method in &ctrl.methods {
            let mut hops: Vec<(String, String, String)> = Vec::new();
            let mut participants: HashSet<String> = HashSet::new();
            participants.insert(ctrl_id.clone());

            for (recv, callee_m) in &method.calls {
                let Some(svc_simple) = ctrl_field_map.get(recv.as_str()) else {
                    continue;
                };
                let Some(svc_ty) = type_by_simple.get(svc_simple.as_str()) else {
                    continue;
                };
                if matches!(svc_ty.role, ArchRole::InfraGlue | ArchRole::PersistenceMapper) {
                    continue;
                }
                let Some(svc_id) = model
                    .type_el_ids
                    .get(&(svc_ty.java_package.clone(), svc_ty.name.clone()))
                    .cloned()
                else {
                    continue;
                };
                hops.push((
                    ctrl_id.clone(),
                    svc_id.clone(),
                    format!("{callee_m}()"),
                ));
                participants.insert(svc_id.clone());

                // 向第 2~3 跳追踪 Service -> 协作者 Service / 映射 Table
                let svc_field_map: HashMap<&str, String> = svc_ty
                    .fields
                    .iter()
                    .map(|f| (f.name.as_str(), simplify_type_fqn(&unwrap_container_type(&f.raw_type))))
                    .collect();

                if let Some(svc_m) = svc_ty.methods.iter().find(|m| &m.name == callee_m) {
                    for (sub_recv, sub_m) in &svc_m.calls {
                        let Some(sub_simple) = svc_field_map.get(sub_recv.as_str()) else {
                            continue;
                        };
                        let Some(sub_id) = model.simple_name_to_el_id.get(sub_simple).cloned() else {
                            continue;
                        };
                        let sub_role = model.el_roles.get(&sub_id).copied();
                        if sub_role == Some(ArchRole::PersistenceMapper) {
                            if let Some(ent_id) = model.mapper_to_entity_el.get(&sub_id) {
                                let tgt_id = doc.elements[ent_id]
                                    .mapped_table_id
                                    .clone()
                                    .unwrap_or_else(|| ent_id.clone());
                                hops.push((
                                    svc_id.clone(),
                                    tgt_id.clone(),
                                    format!("持久化.{sub_m}()"),
                                ));
                                participants.insert(tgt_id);
                            }
                        } else if sub_role != Some(ArchRole::InfraGlue) && sub_id != svc_id {
                            hops.push((svc_id.clone(), sub_id.clone(), format!("{sub_m}()")));
                            participants.insert(sub_id);
                        }
                        if hops.len() >= 6 {
                            break;
                        }
                    }
                }
                // 若未追踪到下一跳方法调用，尝试通过注入依赖补齐 Service -> Table/Entity 落库跳
                if hops.len() == 1 {
                    for dep in &svc_ty.injected_types {
                        if let Some(dep_id) = model.simple_name_to_el_id.get(dep) {
                            if model.el_roles.get(dep_id).copied() == Some(ArchRole::PersistenceMapper) {
                                if let Some(ent_id) = model.mapper_to_entity_el.get(dep_id) {
                                    let tgt_id = doc.elements[ent_id]
                                        .mapped_table_id
                                        .clone()
                                        .unwrap_or_else(|| ent_id.clone());
                                    hops.push((svc_id.clone(), tgt_id.clone(), "读写落库".to_string()));
                                    participants.insert(tgt_id);
                                    break;
                                }
                            }
                        }
                    }
                }
                if hops.len() >= 6 {
                    break;
                }
            }

            // 要求调用深度 >= 2（至少 Controller -> Service -> 下一跳，或 >= 2 条跨类消息）
            if hops.len() >= 2 && participants.len() >= 3 {
                let is_write = method.endpoint.as_deref().is_some_and(|e| {
                    e.starts_with("POST")
                        || e.starts_with("PUT")
                        || e.starts_with("DELETE")
                        || e.starts_with("PATCH")
                });
                let score = hops.len() * 10
                    + participants.len() * 5
                    + if is_write { 15 } else { 0 }
                    + if method.endpoint.is_some() { 8 } else { 0 };
                candidates.push(SequenceCandidate {
                    ctrl,
                    method,
                    domain: dom.clone(),
                    score,
                    hops,
                });
            }
        }
    }

    candidates.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.ctrl.name.cmp(&b.ctrl.name))
            .then_with(|| a.method.name.cmp(&b.method.name))
    });

    // 每个业务域优先挑 1 条最具代表性的链路，再按总分补足至最多 8 条（覆盖 Top 6~10）
    let mut selected: Vec<SequenceCandidate> = Vec::new();
    let mut seen_domains: HashSet<String> = HashSet::new();
    let mut deferred: Vec<SequenceCandidate> = Vec::new();
    for c in candidates {
        if seen_domains.insert(c.domain.clone()) && selected.len() < 8 {
            selected.push(c);
        } else {
            deferred.push(c);
        }
    }
    for c in deferred {
        if selected.len() >= 8 {
            break;
        }
        selected.push(c);
    }

    if selected.is_empty() {
        return Ok(Vec::new());
    }

    // 复用或新建外部调用方 Actor
    let caller_id = doc.allocate_id("el");
    let mut caller = SemanticElement::minimal(&caller_id, SemanticKind::Actor, "ExternalCaller");
    caller.origin = Some(ModelLayer::Reversed);
    caller.logical_name = Some("外部调用方".to_string());
    caller.package_id = Some(model.root_pkg_id.clone());
    doc.elements.insert(caller_id.clone(), caller);

    let mut created_ids = Vec::new();
    for cand in selected {
        let diag_id = doc.allocate_id("diag");
        let title = format!("L2_{}.{}_调用时序图", cand.ctrl.name, cand.method.name);
        let ctrl_zh = cand
            .ctrl
            .logical_name
            .as_deref()
            .unwrap_or(&cand.ctrl.name);
        let meth_zh = cand
            .method
            .logical_name
            .as_deref()
            .unwrap_or(&cand.method.name);
        let mut diag =
            DiagramDocument::empty(&diag_id, DiagramKind::Sequence, title, DiagramLevel::L2);
        diag.logical_name = Some(format!("L2 {ctrl_zh}.{meth_zh} 调用时序图"));
        diag.owner_package_id = model.domain_pkg_ids.get(&cand.domain).cloned();
        diag.parent_diagram_id = Some(
            domain_l1_class_diag
                .get(&cand.domain)
                .cloned()
                .unwrap_or_else(|| l0_fallback_id.to_string()),
        );
        diag.agent_added = false;

        let mut lifeline_nodes: HashMap<String, String> = HashMap::new();
        let caller_node_id = doc.allocate_id("node");
        diag.nodes.push(NodePresentation::for_element(
            &caller_node_id,
            &caller_id,
            "actor",
            0.0,
            0.0,
        ));
        lifeline_nodes.insert(caller_id.clone(), caller_node_id.clone());

        let ctrl_el_id = model
            .type_el_ids
            .get(&(cand.ctrl.java_package.clone(), cand.ctrl.name.clone()))
            .cloned()
            .unwrap();
        let ctrl_node_id = doc.allocate_id("node");
        diag.nodes.push(NodePresentation::for_element(
            &ctrl_node_id,
            &ctrl_el_id,
            "lifeline",
            0.0,
            0.0,
        ));
        lifeline_nodes.insert(ctrl_el_id.clone(), ctrl_node_id.clone());

        // 确保参与生命线 <= 6 条，保持时序图清爽
        for (src_el, tgt_el, _) in &cand.hops {
            for eid in [src_el, tgt_el] {
                if !lifeline_nodes.contains_key(eid) && lifeline_nodes.len() < 6 {
                    let nid = doc.allocate_id("node");
                    diag.nodes.push(NodePresentation::for_element(
                        &nid,
                        eid,
                        "lifeline",
                        0.0,
                        0.0,
                    ));
                    lifeline_nodes.insert(eid.clone(), nid);
                }
            }
        }

        let mut step_y = 140.0;
        let entry_label = cand
            .method
            .endpoint
            .clone()
            .unwrap_or_else(|| format!("{}()", cand.method.name));
        diag.edges.push(EdgePresentation {
            id: doc.allocate_id("edge"),
            relation_id: None,
            kind: RelationKind::SyncMessage,
            source_node_id: caller_node_id.clone(),
            target_node_id: ctrl_node_id.clone(),
            label: entry_label,
            style: EdgeRouteStyle::Straight,
            waypoints: Vec::new(),
            y_offset: Some(step_y),
            source_label: None,
            target_label: None,
            source_handle: None,
            target_handle: None,
        });
        step_y += 48.0;

        for (src_el, tgt_el, msg_label) in &cand.hops {
            if let (Some(sn), Some(tn)) = (lifeline_nodes.get(src_el), lifeline_nodes.get(tgt_el)) {
                diag.edges.push(EdgePresentation {
                    id: doc.allocate_id("edge"),
                    relation_id: None,
                    kind: RelationKind::SyncMessage,
                    source_node_id: sn.clone(),
                    target_node_id: tn.clone(),
                    label: msg_label.clone(),
                    style: EdgeRouteStyle::Straight,
                    waypoints: Vec::new(),
                    y_offset: Some(step_y),
                    source_label: None,
                    target_label: None,
                    source_handle: None,
                    target_handle: None,
                });
                step_y += 48.0;
            }
        }

        diag.edges.push(EdgePresentation {
            id: doc.allocate_id("edge"),
            relation_id: None,
            kind: RelationKind::ReturnMessage,
            source_node_id: ctrl_node_id,
            target_node_id: caller_node_id,
            label: "返回结果".to_string(),
            style: EdgeRouteStyle::Straight,
            waypoints: Vec::new(),
            y_offset: Some(step_y),
            source_label: None,
            target_label: None,
            source_handle: None,
            target_handle: None,
        });

        doc.diagrams.insert(diag_id.clone(), diag);
        auto_layout_diagram(doc, &diag_id, false).map_err(ProjectError::BatchError)?;
        created_ids.push(diag_id);
    }

    Ok(created_ids)
}

fn generate_l2_statemachine_diagrams(
    doc: &mut ProjectDocument,
    model: &MaterializedModel,
    domain_l1_class_diag: &HashMap<String, String>,
    l0_fallback_id: &str,
) -> Result<Vec<String>, ProjectError> {
    // 筛选核心业务域中含 3..=8 个状态值的状态枚举（每个域最多取 1 个最具代表性的）
    let mut picked_by_domain: BTreeMap<String, (&RichJavaType, String)> = BTreeMap::new();
    for ty in &model.rich_types {
        if !ty.is_enum || ty.role == ArchRole::InfraGlue {
            continue;
        }
        let is_state_enum = ty.name.ends_with("State")
            || ty.name.ends_with("Status")
            || ty.name.ends_with("Stage")
            || ty.name.ends_with("Outcome");
        if !is_state_enum || !(3..=8).contains(&ty.enum_literals.len()) {
            continue;
        }
        let display_name = if ty.is_nested {
            if let Some(p) = &ty.parent_type_name {
                format!("{p}.{}", ty.name)
            } else {
                ty.name.clone()
            }
        } else {
            ty.name.clone()
        };
        let Some(el_id) = model
            .type_el_ids
            .get(&(ty.java_package.clone(), display_name))
            .cloned()
        else {
            continue;
        };
        let dom = model.el_domains.get(&el_id).cloned().unwrap_or_default();
        if dom == "infra" {
            continue;
        }
        picked_by_domain
            .entry(dom)
            .or_insert((ty, el_id));
    }

    let mut created_ids = Vec::new();
    for (dom, (enum_ty, enum_el_id)) in picked_by_domain.into_iter().take(6) {
        let diag_id = doc.allocate_id("diag");
        let enum_name = doc.elements[&enum_el_id].name.clone();
        let dom_zh = domain_logical_name(&dom);
        let mut diag = DiagramDocument::empty(
            &diag_id,
            DiagramKind::StateMachine,
            format!("L2_{dom}_{enum_name}_状态机图"),
            DiagramLevel::L2,
        );
        diag.logical_name = Some(format!("L2 {dom_zh} {enum_name} 状态机图"));
        diag.owner_package_id = model.domain_pkg_ids.get(&dom).cloned();
        diag.parent_diagram_id = Some(
            domain_l1_class_diag
                .get(&dom)
                .cloned()
                .unwrap_or_else(|| l0_fallback_id.to_string()),
        );
        diag.agent_added = false;

        let init_el = doc.allocate_id("el");
        let mut init_st = SemanticElement::minimal(&init_el, SemanticKind::InitialState, "Start");
        init_st.origin = Some(ModelLayer::Reversed);
        init_st.package_id = model
            .domain_pkg_ids
            .get(&dom)
            .cloned()
            .or_else(|| Some(model.root_pkg_id.clone()));
        doc.elements.insert(init_el.clone(), init_st);
        let init_node = doc.allocate_id("node");
        diag.nodes.push(NodePresentation::for_element(
            &init_node,
            &init_el,
            "initial_state",
            0.0,
            0.0,
        ));

        let final_el = doc.allocate_id("el");
        let mut final_st = SemanticElement::minimal(&final_el, SemanticKind::FinalState, "End");
        final_st.origin = Some(ModelLayer::Reversed);
        final_st.package_id = model
            .domain_pkg_ids
            .get(&dom)
            .cloned()
            .or_else(|| Some(model.root_pkg_id.clone()));
        doc.elements.insert(final_el.clone(), final_st);
        let final_node = doc.allocate_id("node");
        diag.nodes.push(NodePresentation::for_element(
            &final_node,
            &final_el,
            "final_state",
            0.0,
            0.0,
        ));

        let mut active_nodes: Vec<(String, String)> = Vec::new();
        let mut terminal_nodes: Vec<(String, String)> = Vec::new();

        for lit in &enum_ty.enum_literals {
            let sid = doc.allocate_id("el");
            let mut st = SemanticElement::minimal(&sid, SemanticKind::State, lit);
            st.origin = Some(ModelLayer::Reversed);
            st.logical_name = Some(synthesize_logical_name(lit, None));
            st.package_id = model
                .domain_pkg_ids
                .get(&dom)
                .cloned()
                .or_else(|| Some(model.root_pkg_id.clone()));
            st.state_behaviors = Some(StateBehaviors::default());
            doc.elements.insert(sid.clone(), st);

            let snid = doc.allocate_id("node");
            diag.nodes
                .push(NodePresentation::for_element(&snid, &sid, "state", 0.0, 0.0));

            let up = lit.to_ascii_uppercase();
            if up.contains("CLOSED")
                || up.contains("CANCEL")
                || up.contains("EXPIRED")
                || up.contains("REJECT")
                || up.contains("FAIL")
                || up.contains("REFUNDED")
                || up.contains("COMPLETED")
                || up.contains("EXECUTED")
                || up.contains("APPLIED")
                || up.contains("USED")
                || up.contains("DELETED")
                || up.contains("REVOKED")
            {
                terminal_nodes.push((sid, snid));
            } else {
                active_nodes.push((sid, snid));
            }
        }

        if active_nodes.is_empty() && !terminal_nodes.is_empty() {
            active_nodes.push(terminal_nodes.remove(0));
        }
        if terminal_nodes.is_empty() && active_nodes.len() > 1 {
            terminal_nodes.push(active_nodes.pop().unwrap());
        }

        // 构建干净无交叉的 DAG 状态迁移链
        if let Some((first_el, first_node)) = active_nodes.first() {
            add_transition(
                doc,
                &mut diag,
                &init_el,
                first_el,
                &init_node,
                first_node,
                "创建/初始化",
            );
        }
        for w in active_nodes.windows(2) {
            add_transition(
                doc,
                &mut diag,
                &w[0].0,
                &w[1].0,
                &w[0].1,
                &w[1].1,
                "流转推进",
            );
        }
        let branch_src = active_nodes.last().or_else(|| active_nodes.first());
        if let Some((b_el, b_node)) = branch_src {
            for (t_el, t_node) in &terminal_nodes {
                add_transition(doc, &mut diag, b_el, t_el, b_node, t_node, "终态收敛");
                add_transition(doc, &mut diag, t_el, &final_el, t_node, &final_node, "结束");
            }
        }

        doc.diagrams.insert(diag_id.clone(), diag);
        auto_layout_diagram(doc, &diag_id, false).map_err(ProjectError::BatchError)?;
        created_ids.push(diag_id);
    }

    Ok(created_ids)
}

fn add_transition(
    doc: &mut ProjectDocument,
    diag: &mut DiagramDocument,
    src_el: &str,
    tgt_el: &str,
    src_node: &str,
    tgt_node: &str,
    label: &str,
) {
    let rel_id = doc.allocate_id("rel");
    doc.relations.insert(
        rel_id.clone(),
        SemanticRelation {
            id: rel_id.clone(),
            kind: RelationKind::Transition,
            name: label.to_string(),
            logical_name: Some(label.to_string()),
            source_id: src_el.to_string(),
            target_id: tgt_el.to_string(),
            stereotype: None,
            guard: None,
            effect: None,
            source_end: RelationEnd::default(),
            target_end: RelationEnd::default(),
        },
    );
    diag.edges.push(EdgePresentation {
        id: doc.allocate_id("edge"),
        relation_id: Some(rel_id),
        kind: RelationKind::Transition,
        source_node_id: src_node.to_string(),
        target_node_id: tgt_node.to_string(),
        label: label.to_string(),
        style: EdgeRouteStyle::Orthogonal,
        waypoints: Vec::new(),
        y_offset: None,
        source_label: None,
        target_label: None,
        source_handle: None,
        target_handle: None,
    });
}

// ============================================================================
// 阶段 4：架构异味检出
// ============================================================================

fn detect_architecture_smells(
    model: &MaterializedModel,
    parsed_tables: &BTreeMap<String, ParsedSqlTable>,
    doc: &ProjectDocument,
) -> Vec<ArchitectureSmell> {
    let mut smells = Vec::new();

    // 1. cyclic_domain：业务子域间存在双向/循环调用依赖
    let mut reported_pairs: HashSet<(String, String)> = HashSet::new();
    for ((a, b), &w_ab) in &model.raw_domain_calls {
        if let Some(&w_ba) = model.raw_domain_calls.get(&(b.clone(), a.clone())) {
            let pair = if a <= b {
                (a.clone(), b.clone())
            } else {
                (b.clone(), a.clone())
            };
            if reported_pairs.insert(pair.clone()) {
                smells.push(ArchitectureSmell {
                    kind: "cyclic_domain".to_string(),
                    severity: "warning".to_string(),
                    target: format!("{} <-> {}", pair.0, pair.1),
                    message: format!(
                        "业务子域 `{}` 与 `{}` 存在双向循环依赖 ({} -> {}: {w_ab} 次, {} -> {}: {w_ba} 次)",
                        pair.0, pair.1, a, b, b, a
                    ),
                });
            }
        }
    }

    // 2. god_class：非样板方法 > 15 个的超大核心类
    for ty in &model.rich_types {
        if !matches!(ty.role, ArchRole::InfraGlue | ArchRole::PersistenceMapper)
            && ty.methods.len() > 15
        {
            smells.push(ArchitectureSmell {
                kind: "god_class".to_string(),
                severity: "warning".to_string(),
                target: ty.name.clone(),
                message: format!(
                    "核心类 `{}` 拥有 {} 个非样板方法（阈值 > 15），建议按子职责拆分",
                    ty.name,
                    ty.methods.len()
                ),
            });
        }
    }

    // 3. direct_controller_mapper：Controller 直接注入/调用 Mapper 绕过 Service 层
    for (ctrl, mapper) in &model.direct_controller_mappers {
        smells.push(ArchitectureSmell {
            kind: "direct_controller_mapper".to_string(),
            severity: "warning".to_string(),
            target: format!("{ctrl} -> {mapper}"),
            message: format!(
                "控制器 `{ctrl}` 直接依赖持久化映射 `{mapper}`，建议下沉至 Service 层"
            ),
        });
    }

    // 4. orphan_table：未被任何 Entity 映射且无 Service/Mapper 引用的孤儿 SQL 表
    let mapped_table_ids: HashSet<&str> = doc
        .elements
        .values()
        .filter_map(|el| el.mapped_table_id.as_deref())
        .collect();
    for tbl_name in parsed_tables.keys() {
        let Some(tid) = model.table_ids.get(tbl_name) else {
            continue;
        };
        if !mapped_table_ids.contains(tid.as_str()) {
            smells.push(ArchitectureSmell {
                kind: "orphan_table".to_string(),
                severity: "info".to_string(),
                target: tbl_name.clone(),
                message: format!(
                    "SQL 表 `{tbl_name}` 尚未找到显式 `@TableName` 或同名 `*Entity` 映射（孤儿表/隐式访问表）"
                ),
            });
        }
    }

    // 5. unmapped_semantics：待 Agent/人工补齐中文业务语义的推断节点计数
    if model.pending_enrichment_count > 0 {
        smells.push(ArchitectureSmell {
            kind: "unmapped_semantics".to_string(),
            severity: "info".to_string(),
            target: "global".to_string(),
            message: format!(
                "共有 {} 个核心元素或物理表缺少 Javadoc/SQL 中文注释，当前使用词根字典推断命名（semantic_source = inferred）",
                model.pending_enrichment_count
            ),
        });
    }

    smells
}

// ============================================================================
// 阶段 5：幂等无损刷新、自动语义桥接与野生代码纳管
// ============================================================================

#[derive(Default, Clone)]
struct PreservedReverseMeta {
    logical_name: Option<String>,
    description: String,
    requirement_ids: Vec<String>,
    linked_designs: Vec<(String, Option<String>)>,
    verified_acs: Vec<(String, String)>,
    ooad_objs: Vec<(String, usize)>,
    ooad_mems: Vec<(String, bool, usize)>,
}

#[derive(Default)]
struct PreservedReverseCache {
    by_primary: HashMap<String, PreservedReverseMeta>,
    by_fallback: HashMap<String, PreservedReverseMeta>,
}

impl PreservedReverseCache {
    fn take(&mut self, primary_key: &str, fallback_key: Option<&str>) -> Option<PreservedReverseMeta> {
        if let Some(meta) = self.by_primary.remove(primary_key) {
            if let Some(fb) = fallback_key {
                self.by_fallback.remove(fb);
            }
            return Some(meta);
        }
        if let Some(fb) = fallback_key {
            return self.by_fallback.remove(fb);
        }
        None
    }
}

fn extract_and_prune_reversed_layer(doc: &mut ProjectDocument) -> PreservedReverseCache {
    prune_gap_visual_diagrams(doc);
    let mut cache = PreservedReverseCache::default();

    let old_rev_pkg_ids: HashSet<String> = doc
        .packages
        .iter()
        .filter(|p| is_reversed_package(doc, p))
        .map(|p| p.id.clone())
        .collect();

    let old_rev_el_ids: HashSet<String> = doc
        .elements
        .values()
        .filter(|el| is_reversed_element(doc, el))
        .map(|el| el.id.clone())
        .collect();

    if old_rev_pkg_ids.is_empty() && old_rev_el_ids.is_empty() {
        return cache;
    }

    // 1. 收集正向设计元素、AC、OOAD 对旧 Reversed 元素的引用
    let mut rev_to_designs: HashMap<String, Vec<(String, Option<String>)>> = HashMap::new();
    for el in doc.elements.values() {
        if old_rev_el_ids.contains(&el.id) {
            continue;
        }
        let bridge_src = el.tags.get("bridge_source").cloned();
        for rid in &el.realized_by_ids {
            if old_rev_el_ids.contains(rid) {
                rev_to_designs
                    .entry(rid.clone())
                    .or_default()
                    .push((el.id.clone(), bridge_src.clone()));
            }
        }
    }

    let mut rev_to_acs: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut rev_to_ooad_objs: HashMap<String, Vec<(String, usize)>> = HashMap::new();
    let mut rev_to_ooad_mems: HashMap<String, Vec<(String, bool, usize)>> = HashMap::new();
    for (req_id, req) in &doc.requirements {
        for ac in &req.acceptance_criteria {
            for eid in &ac.verified_by_element_ids {
                if old_rev_el_ids.contains(eid) {
                    rev_to_acs
                        .entry(eid.clone())
                        .or_default()
                        .push((req_id.clone(), ac.id.clone()));
                }
            }
        }
        for (idx, obj) in req.ooad.objects.iter().enumerate() {
            if let Some(eid) = obj.element_id.as_deref() {
                if old_rev_el_ids.contains(eid) {
                    rev_to_ooad_objs
                        .entry(eid.to_string())
                        .or_default()
                        .push((req_id.clone(), idx));
                }
            }
        }
        for (idx, mem) in req.ooad.behaviors.iter().enumerate() {
            if let Some(eid) = mem.target_element_id.as_deref() {
                if old_rev_el_ids.contains(eid) {
                    rev_to_ooad_mems
                        .entry(eid.to_string())
                        .or_default()
                        .push((req_id.clone(), true, idx));
                }
            }
        }
        for (idx, mem) in req.ooad.attributes.iter().enumerate() {
            if let Some(eid) = mem.target_element_id.as_deref() {
                if old_rev_el_ids.contains(eid) {
                    rev_to_ooad_mems
                        .entry(eid.to_string())
                        .or_default()
                        .push((req_id.clone(), false, idx));
                }
            }
        }
    }

    // 2. 构建身份缓存（保留非推断态 logical_name、description、requirement_ids 与桥接映射）
    for eid in &old_rev_el_ids {
        let Some(el) = doc.elements.get(eid) else {
            continue;
        };
        let is_non_inferred = el
            .tags
            .get("semantic_source")
            .is_none_or(|v| v != "inferred");
        let meta = PreservedReverseMeta {
            logical_name: if is_non_inferred {
                el.logical_name.clone()
            } else {
                None
            },
            description: if is_non_inferred {
                el.description.clone()
            } else {
                String::new()
            },
            requirement_ids: el.requirement_ids.clone(),
            linked_designs: rev_to_designs.remove(eid).unwrap_or_default(),
            verified_acs: rev_to_acs.remove(eid).unwrap_or_default(),
            ooad_objs: rev_to_ooad_objs.remove(eid).unwrap_or_default(),
            ooad_mems: rev_to_ooad_mems.remove(eid).unwrap_or_default(),
        };

        if el.kind == SemanticKind::Table {
            let key = format!("table::{}", el.name.to_ascii_lowercase());
            cache.by_primary.insert(key, meta);
        } else {
            if let Some(sp) = el.source_path.as_deref() {
                let key = format!("java::{sp}::{}", el.name);
                cache.by_primary.insert(key, meta.clone());
            }
            let fb_key = format!("type::{}", el.name);
            cache.by_fallback.entry(fb_key).or_insert(meta);
        }
    }

    // 3. 识别属于旧 Reversed 空间的图表（绝不误伤任何正向设计图表）
    let mut old_rev_diag_ids: HashSet<String> = doc
        .diagrams
        .iter()
        .filter(|(_, diag)| {
            let pkg_rev = diag
                .owner_package_id
                .as_deref()
                .is_some_and(|pid| old_rev_pkg_ids.contains(pid));
            let owner_el_rev = diag
                .owner_element_id
                .as_deref()
                .is_some_and(|eid| old_rev_el_ids.contains(eid));
            let node_els: Vec<&str> = diag
                .nodes
                .iter()
                .filter_map(|n| n.element_id.as_deref())
                .collect();
            let all_nodes_rev = !node_els.is_empty()
                && node_els.iter().all(|eid| old_rev_el_ids.contains(*eid));
            pkg_rev || owner_el_rev || all_nodes_rev
        })
        .map(|(id, _)| id.clone())
        .collect();

    loop {
        let mut added = false;
        for (id, diag) in &doc.diagrams {
            if !old_rev_diag_ids.contains(id)
                && diag
                    .parent_diagram_id
                    .as_deref()
                    .is_some_and(|pid| old_rev_diag_ids.contains(pid))
            {
                let has_design_node = diag.nodes.iter().any(|n| {
                    n.element_id
                        .as_deref()
                        .is_some_and(|eid| !old_rev_el_ids.contains(eid))
                });
                if !has_design_node && old_rev_diag_ids.insert(id.clone()) {
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }

    // 4. 清理旧 Reversed 包、元素、关系、图表及悬空引用
    doc.packages.retain(|p| !old_rev_pkg_ids.contains(&p.id));
    doc.elements.retain(|id, _| !old_rev_el_ids.contains(id));

    let removed_rel_ids: HashSet<String> = doc
        .relations
        .iter()
        .filter(|(_, r)| {
            old_rev_el_ids.contains(&r.source_id) || old_rev_el_ids.contains(&r.target_id)
        })
        .map(|(id, _)| id.clone())
        .collect();
    doc.relations.retain(|id, _| !removed_rel_ids.contains(id));

    doc.diagrams.retain(|id, _| !old_rev_diag_ids.contains(id));
    doc.open_diagram_ids
        .retain(|id| !old_rev_diag_ids.contains(id));
    if doc
        .active_diagram_id
        .as_deref()
        .is_some_and(|id| old_rev_diag_ids.contains(id))
    {
        doc.active_diagram_id = doc.open_diagram_ids.first().cloned();
    }

    // 清理残留在正向图表与正向元素上的旧逆向引用，保证不变量绝对闭合
    for diag in doc.diagrams.values_mut() {
        if diag
            .owner_package_id
            .as_deref()
            .is_some_and(|pid| old_rev_pkg_ids.contains(pid))
        {
            diag.owner_package_id = None;
        }
        if diag
            .owner_element_id
            .as_deref()
            .is_some_and(|eid| old_rev_el_ids.contains(eid))
        {
            diag.owner_element_id = None;
        }
        if diag
            .parent_diagram_id
            .as_deref()
            .is_some_and(|pdid| old_rev_diag_ids.contains(pdid))
        {
            diag.parent_diagram_id = None;
        }

        let removed_nodes: HashSet<String> = diag
            .nodes
            .iter()
            .filter(|n| {
                n.element_id
                    .as_deref()
                    .is_some_and(|eid| old_rev_el_ids.contains(eid))
            })
            .map(|n| n.id.clone())
            .collect();
        if !removed_nodes.is_empty() {
            diag.nodes.retain(|n| !removed_nodes.contains(&n.id));
            for n in &mut diag.nodes {
                if n.parent_node_id
                    .as_deref()
                    .is_some_and(|pid| removed_nodes.contains(pid))
                {
                    n.parent_node_id = None;
                }
            }
        }
        diag.edges.retain(|e| {
            !removed_nodes.contains(&e.source_node_id)
                && !removed_nodes.contains(&e.target_node_id)
                && e.relation_id
                    .as_deref()
                    .is_none_or(|rid| !removed_rel_ids.contains(rid))
        });
    }

    for el in doc.elements.values_mut() {
        if el
            .package_id
            .as_deref()
            .is_some_and(|pid| old_rev_pkg_ids.contains(pid))
        {
            el.package_id = None;
        }
        if el
            .mapped_table_id
            .as_deref()
            .is_some_and(|tid| old_rev_el_ids.contains(tid))
        {
            el.mapped_table_id = None;
        }
        el.realized_by_ids.retain(|id| !old_rev_el_ids.contains(id));
    }

    for req in doc.requirements.values_mut() {
        for ac in &mut req.acceptance_criteria {
            ac.verified_by_element_ids
                .retain(|id| !old_rev_el_ids.contains(id));
            ac.verified_by_relation_ids
                .retain(|id| !removed_rel_ids.contains(id));
        }
        for obj in &mut req.ooad.objects {
            if obj
                .element_id
                .as_deref()
                .is_some_and(|id| old_rev_el_ids.contains(id))
            {
                obj.element_id = None;
            }
        }
        for mem in req
            .ooad
            .behaviors
            .iter_mut()
            .chain(req.ooad.attributes.iter_mut())
        {
            if mem
                .target_element_id
                .as_deref()
                .is_some_and(|id| old_rev_el_ids.contains(id))
            {
                mem.target_element_id = None;
            }
        }
    }

    cache
}

fn apply_preserved_meta(
    doc: &mut ProjectDocument,
    el: &mut SemanticElement,
    meta: PreservedReverseMeta,
) {
    if let Some(ln) = meta.logical_name {
        if !ln.trim().is_empty() {
            el.logical_name = Some(ln);
            el.tags
                .insert("semantic_source".to_string(), "enriched".to_string());
        }
    }
    if !meta.description.trim().is_empty() {
        el.description = meta.description;
    }
    for rid in meta.requirement_ids {
        if doc.requirements.contains_key(&rid) && !el.requirement_ids.contains(&rid) {
            el.requirement_ids.push(rid);
        }
    }
    for (design_id, bridge_src) in meta.linked_designs {
        if let Some(design_el) = doc.elements.get_mut(&design_id) {
            if !design_el.realized_by_ids.contains(&el.id) {
                design_el.realized_by_ids.push(el.id.clone());
            }
            if !design_el.tags.contains_key("bridge_source") {
                if let Some(src) = bridge_src {
                    design_el.tags.insert("bridge_source".to_string(), src);
                }
            }
        }
    }
    for (req_id, ac_id) in meta.verified_acs {
        if let Some(req) = doc.requirements.get_mut(&req_id) {
            if let Some(ac) = req.acceptance_criteria.iter_mut().find(|a| a.id == ac_id) {
                if !ac.verified_by_element_ids.contains(&el.id) {
                    ac.verified_by_element_ids.push(el.id.clone());
                }
            }
        }
    }
    for (req_id, obj_idx) in meta.ooad_objs {
        if let Some(req) = doc.requirements.get_mut(&req_id) {
            if let Some(obj) = req.ooad.objects.get_mut(obj_idx) {
                obj.element_id = Some(el.id.clone());
            }
        }
    }
    for (req_id, is_behavior, mem_idx) in meta.ooad_mems {
        if let Some(req) = doc.requirements.get_mut(&req_id) {
            let slice = if is_behavior {
                &mut req.ooad.behaviors
            } else {
                &mut req.ooad.attributes
            };
            if let Some(mem) = slice.get_mut(mem_idx) {
                mem.target_element_id = Some(el.id.clone());
            }
        }
    }
}

/// 自动语义桥接：将正向 `Design` 可编码元素与逆向 `Reversed` 核心代码/表元素高置信匹配并写入 `realized_by_ids`。
///
/// 返回本次新建立或补充了桥接映射的正向设计元素数量。
pub fn auto_bridge_design_and_reversed(doc: &mut ProjectDocument) -> usize {
    let pkg_names: HashMap<String, String> = doc
        .packages
        .iter()
        .map(|p| (p.id.clone(), p.name.to_ascii_lowercase()))
        .collect();

    let design_ids: Vec<String> = doc
        .elements
        .values()
        .filter(|el| {
            !is_reversed_element(doc, el)
                && !is_gap_summary_node(el)
                && matches!(
                    el.kind,
                    SemanticKind::Class
                        | SemanticKind::Interface
                        | SemanticKind::AbstractClass
                        | SemanticKind::Service
                        | SemanticKind::ValueObject
                        | SemanticKind::Enum
                        | SemanticKind::Component
                        | SemanticKind::Port
                        | SemanticKind::Table
                        | SemanticKind::ErEntity
                )
        })
        .map(|el| el.id.clone())
        .collect();

    let reversed_candidates: Vec<SemanticElement> = doc
        .elements
        .values()
        .filter(|el| {
            is_reversed_element(doc, el)
                && is_reversed_core_kind(el.kind)
                && el.tags.get("folded_noise").is_none_or(|v| v != "true")
        })
        .cloned()
        .collect();

    if design_ids.is_empty() || reversed_candidates.is_empty() {
        return 0;
    }

    const CONFIDENCE_THRESHOLD: i32 = 55;
    let mut newly_bridged_count = 0usize;

    for did in design_ids {
        let Some(design_el) = doc.elements.get(&did).cloned() else {
            continue;
        };
        let d_pkg = design_el
            .package_id
            .as_deref()
            .and_then(|pid| pkg_names.get(pid))
            .map(String::as_str)
            .unwrap_or("");

        let mut scored: Vec<(i32, &str)> = reversed_candidates
            .iter()
            .filter_map(|rev| {
                let s = score_design_reversed_match(&design_el, d_pkg, rev);
                (s >= CONFIDENCE_THRESHOLD).then_some((s, rev.id.as_str()))
            })
            .collect();

        if scored.is_empty() {
            continue;
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let top_score = scored[0].0;
        let selected_ids: Vec<String> = scored
            .into_iter()
            .filter(|(s, _)| *s >= top_score - 15)
            .take(3)
            .map(|(_, id)| id.to_string())
            .collect();

        if let Some(mut_el) = doc.elements.get_mut(&did) {
            let was_empty = mut_el.realized_by_ids.is_empty();
            let mut added = false;
            for rid in selected_ids {
                if !mut_el.realized_by_ids.contains(&rid) {
                    mut_el.realized_by_ids.push(rid);
                    added = true;
                }
            }
            if added {
                newly_bridged_count += 1;
                if was_empty && !mut_el.tags.contains_key("bridge_source") {
                    mut_el
                        .tags
                        .insert("bridge_source".to_string(), "auto".to_string());
                }
            }
        }
    }

    newly_bridged_count
}

fn score_design_reversed_match(
    design: &SemanticElement,
    design_pkg_name: &str,
    rev: &SemanticElement,
) -> i32 {
    let mut score = 0i32;

    let d_is_table = matches!(design.kind, SemanticKind::Table | SemanticKind::ErEntity);
    let r_is_table = rev.kind == SemanticKind::Table;
    let d_is_enum = design.kind == SemanticKind::Enum;
    let r_is_enum = rev.kind == SemanticKind::Enum;
    let d_is_code = !d_is_table && !d_is_enum;
    let r_is_code = !r_is_table && !r_is_enum;

    // 1. 类型大类兼容性加权
    if d_is_table && r_is_table {
        score += 20;
    } else if d_is_enum && r_is_enum {
        score += 20;
    } else if d_is_code && r_is_code {
        score += 15;
    }

    // 2. 表名去前缀规范化匹配
    let d_tbl = normalize_table_stem(&design.name);
    let r_tbl = normalize_table_stem(&rev.name);
    if !d_tbl.is_empty() && d_tbl == r_tbl {
        score += if d_is_table || r_is_table { 100 } else { 85 };
    }

    // 3. Java 类型去前后缀词根匹配
    let d_stems = extract_code_stems(&design.name);
    let r_stems = extract_code_stems(&rev.name);
    let d_joined = d_stems.join("");
    let r_joined = r_stems.join("");
    if !d_joined.is_empty() && d_joined == r_joined {
        score += 90;
    } else if !d_stems.is_empty() && !r_stems.is_empty() {
        let d_set: HashSet<&str> = d_stems.iter().map(String::as_str).collect();
        let r_set: HashSet<&str> = r_stems.iter().map(String::as_str).collect();
        let overlap = d_set.intersection(&r_set).count();
        if overlap >= 2 {
            score += 45 + (overlap as i32) * 12;
        } else if overlap == 1 {
            let max_len = d_set.len().max(r_set.len());
            let shared = d_set.intersection(&r_set).next().copied().unwrap_or("");
            if max_len <= 2 && shared.len() >= 4 {
                score += 45;
            } else if shared.len() >= 4 {
                score += 25;
            }
        }
    }

    // 4. 中文 logical_name 业务双字词与主题群匹配
    let d_zh = design.logical_name.as_deref().unwrap_or("");
    let r_zh = rev.logical_name.as_deref().unwrap_or("");
    if !d_zh.trim().is_empty() && !r_zh.trim().is_empty() {
        let d_grams = extract_zh_bigrams(d_zh);
        let r_grams = extract_zh_bigrams(r_zh);
        let zh_overlap = d_grams.intersection(&r_grams).count();
        if zh_overlap >= 2 {
            score += 35 + (zh_overlap as i32) * 12;
        } else if zh_overlap == 1 {
            score += 22;
        }

        let theme_hits = count_shared_business_themes(d_zh, r_zh);
        if theme_hits >= 2 {
            score += 55;
        } else if theme_hits == 1 {
            score += 35;
        }
    }

    // 5. 子域关键词加权
    if let Some(rev_dom) = rev.tags.get("domain") {
        let dom_lower = rev_dom.to_ascii_lowercase();
        if !dom_lower.is_empty()
            && (design_pkg_name.contains(&dom_lower)
                || design.name.to_ascii_lowercase().contains(&dom_lower))
        {
            score += 10;
        }
    }

    score
}

fn normalize_table_stem(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    let stripped = lower
        .strip_prefix("tb_")
        .or_else(|| lower.strip_prefix("tbl_"))
        .or_else(|| lower.strip_prefix("t_"))
        .unwrap_or(&lower);
    let mut s = stripped.replace('_', "");
    for suf in ["entity", "table", "po", "do"] {
        if let Some(head) = s.strip_suffix(suf) {
            if head.len() >= 3 {
                s = head.to_string();
                break;
            }
        }
    }
    s
}

fn extract_code_stems(name: &str) -> Vec<String> {
    let mut s = name.trim();
    if s.starts_with('I') && s.chars().nth(1).is_some_and(|c| c.is_ascii_uppercase()) {
        s = &s[1..];
    }
    for suf in [
        "ServiceImpl",
        "Controller",
        "Application",
        "Repository",
        "Service",
        "Adapter",
        "Handler",
        "Manager",
        "Provider",
        "Gateway",
        "Client",
        "Entity",
        "Mapper",
        "Store",
        "Port",
        "Impl",
        "Dto",
        "DTO",
        "Vo",
        "VO",
    ] {
        if let Some(head) = s.strip_suffix(suf) {
            if !head.is_empty() {
                s = head;
                break;
            }
        }
    }
    split_identifier_tokens(s)
        .into_iter()
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| {
            !t.is_empty()
                && !matches!(
                    t.as_str(),
                    "t" | "tb" | "tbl" | "base" | "common" | "default" | "simple" | "info" | "data"
                )
        })
        .collect()
}

fn extract_zh_bigrams(raw: &str) -> HashSet<String> {
    const STOP_WORDS: &[&str] = &[
        "控制器",
        "应用服务",
        "仓储映射",
        "持久化",
        "处理器",
        "服务",
        "管理",
        "平台",
        "系统",
        "接口",
        "数据",
        "记录",
        "信息",
        "配置",
        "中心",
        "模块",
        "领域",
        "实体",
        "存储",
        "对象",
        "状态",
        "枚举",
        "功能",
        "业务",
        "操作",
        "表",
        "端",
    ];
    let mut cleaned = raw.to_string();
    for sw in STOP_WORDS {
        cleaned = cleaned.replace(sw, " ");
    }

    let mut bigrams = HashSet::new();
    let mut run: Vec<char> = Vec::new();
    let flush_run = |chars: &mut Vec<char>, out: &mut HashSet<String>| {
        if chars.len() >= 2 {
            for w in chars.windows(2) {
                out.insert(w.iter().collect());
            }
        }
        chars.clear();
    };
    for ch in cleaned.chars() {
        if ('\u{4E00}'..='\u{9FFF}').contains(&ch) {
            run.push(ch);
        } else {
            flush_run(&mut run, &mut bigrams);
        }
    }
    flush_run(&mut run, &mut bigrams);
    bigrams
}

fn count_shared_business_themes(a: &str, b: &str) -> usize {
    const THEMES: &[&[&str]] = &[
        &["跌倒", "告警", "风险", "预警", "SOS", "sos", "求助", "应急", "报警"],
        &["语音", "关怀", "陪伴", "对话", "聊天", "智能体"],
        &["监护", "家庭", "亲情", "家属", "照护", "联系人"],
        &["账号", "账户", "认证", "会话", "登录", "身份", "隐私"],
        &["设备", "机器人", "固件", "OTA", "ota", "硬件", "绑定", "指令"],
        &["支付", "订单", "会员", "权益", "积分", "交易", "退款", "兑换", "配额"],
        &["提醒", "日程", "通知", "消息", "推送", "投递"],
        &["健康", "舌象", "评估", "档案", "报告", "采集"],
        &["内容", "活动", "社群", "拼团", "推荐", "广告"],
    ];
    let a_lower = a.to_ascii_lowercase();
    let b_lower = b.to_ascii_lowercase();
    THEMES
        .iter()
        .filter(|kws| {
            kws.iter().any(|k| a_lower.contains(&k.to_ascii_lowercase()))
                && kws.iter().any(|k| b_lower.contains(&k.to_ascii_lowercase()))
        })
        .count()
}

/// 一键纳管野生代码元素至正向设计空间，并记录支持原子回滚的事务快照。
///
/// 返回 `(本次实际新纳管数量, 事务日志 journal_id)`。
pub fn promote_shadow_elements_to_design(
    doc: &mut ProjectDocument,
    reversed_element_ids: &[String],
    target_package_id: Option<&str>,
    create_requirement: bool,
) -> Result<(usize, Option<String>), ProjectError> {
    if reversed_element_ids.is_empty() {
        return Ok((0, None));
    }

    let mut unique_ids: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw_id in reversed_element_ids {
        let el = doc.elements.get(raw_id).ok_or_else(|| {
            ProjectError::NotFound(format!("未找到逆向代码元素 `{raw_id}`"))
        })?;
        if !is_reversed_element(doc, el) {
            return Err(ProjectError::BatchError(format!(
                "元素 `{raw_id}` ({}) 不属于逆向代码空间，无需纳管",
                el.name
            )));
        }
        if seen.insert(raw_id.clone()) {
            unique_ids.push(raw_id.clone());
        }
    }

    if let Some(pkg_id) = target_package_id {
        let pkg = doc
            .packages
            .iter()
            .find(|p| p.id == pkg_id)
            .ok_or_else(|| ProjectError::NotFound(format!("目标正向包 `{pkg_id}` 不存在")))?;
        if is_reversed_package(doc, pkg) {
            return Err(ProjectError::BatchError(format!(
                "目标包 `{pkg_id}` ({}) 属于逆向代码空间，不能作为纳管目标包",
                pkg.name
            )));
        }
    }

    // 捕获变更前紧凑快照以支持 rollback_journal 原子回滚
    let mut snap_doc = doc.clone();
    snap_doc.journal.clear();
    let before_snapshot = serde_json::to_string(&snap_doc)?;

    let mut working = doc.clone();

    let dest_pkg_id = match target_package_id {
        Some(pid) => pid.to_string(),
        None => {
            if let Some(existing) = working
                .packages
                .iter()
                .find(|p| p.name == "08_promoted_design" && !is_reversed_package(&working, p))
            {
                existing.id.clone()
            } else {
                let new_pid = working.allocate_id("pkg");
                working.packages.push(PackageNode {
                    id: new_pid.clone(),
                    name: "08_promoted_design".to_string(),
                    logical_name: Some("纳管现状设计包".to_string()),
                    parent_id: None,
                    language: Some("java".to_string()),
                    module_root: None,
                    layer: Some(ModelLayer::Design),
                });
                new_pid
            }
        }
    };

    let already_bridged_rev_ids: HashSet<String> = working
        .elements
        .values()
        .filter(|el| !is_reversed_element(&working, el))
        .flat_map(|el| el.realized_by_ids.iter().cloned())
        .collect();

    let mut existing_req_codes: HashSet<String> = working
        .requirements
        .values()
        .map(|r| r.code.clone())
        .collect();
    let mut next_asis_num = 1usize;

    let mut promoted_count = 0usize;
    let mut affected_element_ids: Vec<String> = Vec::new();

    for rev_id in unique_ids {
        if already_bridged_rev_ids.contains(&rev_id) {
            continue;
        }
        let rev_el = working.elements[&rev_id].clone();
        let new_design_id = working.allocate_id("el");

        let mut design_el = SemanticElement::minimal(&new_design_id, rev_el.kind, &rev_el.name);
        design_el.logical_name = rev_el.logical_name.clone();
        design_el.package_id = Some(dest_pkg_id.clone());
        design_el.code = rev_el.code.clone();
        design_el.stereotypes = rev_el.stereotypes.clone();
        design_el.description = if rev_el.description.trim().is_empty() {
            format!("纳管逆向现状实现 `{}`", rev_el.name)
        } else {
            rev_el.description.clone()
        };
        design_el.attributes = rev_el.attributes.clone();
        design_el.operations = rev_el.operations.clone();
        design_el.columns = rev_el.columns.clone();
        design_el.enum_literals = rev_el.enum_literals.clone();
        design_el.state_behaviors = rev_el.state_behaviors.clone();
        design_el.origin = Some(ModelLayer::Design);
        design_el.realized_by_ids = vec![rev_id.clone()];
        design_el.agent_added = true;
        design_el
            .tags
            .insert("bridge_source".to_string(), "promoted".to_string());

        if create_requirement {
            let req_code = loop {
                let cand = format!("REQ-ASIS-{next_asis_num:03}");
                next_asis_num += 1;
                if existing_req_codes.insert(cand.clone()) {
                    break cand;
                }
            };
            let req_id = working.allocate_id("req");
            let ac_id = working.allocate_id("ac");
            let title_label = rev_el.logical_name.as_deref().unwrap_or(&rev_el.name);
            working.requirements.insert(
                req_id.clone(),
                RequirementSpec {
                    id: req_id.clone(),
                    code: req_code,
                    category: RequirementCategory::Functional,
                    priority: RequirementPriority::P1,
                    status: RequirementStatus::Confirmed,
                    title: format!("纳管现状能力：{title_label}"),
                    description: format!(
                        "从逆向代码元素 `{}` ({}) 自动纳管补齐的正向需求基线。",
                        rev_el.name,
                        rev_el.source_path.as_deref().unwrap_or("DB/Schema")
                    ),
                    probe_dimension: None,
                    gap_note: None,
                    source_clause_ids: Vec::new(),
                    acceptance_criteria: vec![AcceptanceCriterion {
                        id: ac_id,
                        code: "AC-01".to_string(),
                        description: format!("由现状实现 `{}` 及其桥接设计元素印证", rev_el.name),
                        verified_by_element_ids: vec![new_design_id.clone()],
                        verified_by_relation_ids: Vec::new(),
                    }],
                    ooad: Default::default(),
                    stakeholder: None,
                },
            );
            design_el.requirement_ids.push(req_id);
        }

        working.elements.insert(new_design_id.clone(), design_el);
        affected_element_ids.push(new_design_id);
        promoted_count += 1;
    }

    if promoted_count == 0 {
        return Ok((0, None));
    }

    rebuild_gap_visual_diagrams(&mut working);

    working
        .validate_invariants()
        .map_err(ProjectError::InvariantViolation)?;

    let journal_id = working.allocate_id("jrn");
    working.journal.push(JournalEntry {
        id: journal_id.clone(),
        timestamp: current_utc_timestamp(),
        actor: JournalActor::Agent,
        summary: format!("一键纳管 {promoted_count} 个野生代码元素至正向设计"),
        ops_count: promoted_count,
        affected_diagram_ids: Vec::new(),
        affected_element_ids,
        before_snapshot: Some(before_snapshot),
    });
    if working.journal.len() > 30 {
        let excess = working.journal.len() - 30;
        working.journal.drain(0..excess);
    }

    *doc = working;
    Ok((promoted_count, Some(journal_id)))
}
