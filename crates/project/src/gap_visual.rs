//! 正逆向双空间可视化差距图引擎（`80_gap_views`）。
//!
//! 负责从 [`ProjectDocument`] 的 `Design` 层与 `Reversed` 层（`90_code_reality`）自动生成三类零重叠、零穿模、
//! 严控交叉的直观可视化差距图：
//! 1. `L0_设计与代码全景对照图`（按统一业务板块同行 1:1 水平直连对照 + 下半区独立后端代码包边界）；
//! 2. `L1_<板块>_设计代码对照图`（整合该板块的已对接实现与待开发虚线缺口，左右水平配对）；
//! 3. `L1_全部待开发设计缺口清单图`（4 列 × 2 行宽松网格待实现蓝图）。

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use astahrust_diagram::{audit_diagram_geometry, estimate_node_size};
use astahrust_model::{
    ArchitectureGapReport, DiagramDocument, DiagramKind, DiagramLevel, EdgePresentation,
    EdgeRouteStyle, ModelLayer, NodePresentation, NodeViewOptions, PackageNode, Point2D,
    ProjectDocument, RelationKind, SemanticElement, SemanticKind,
};

use crate::gap_analysis::{
    compute_architecture_gap, has_reversed_layer, is_design_codable_kind, is_gap_summary_node,
    is_reversed_core_kind, is_reversed_element, is_reversed_package,
};
use crate::java_code::semantic_kind_to_node_type;
use crate::reverse_code::domain_logical_name;

/// 差距可视化视图包名称。
pub(crate) const GAP_VIEWS_PACKAGE_NAME: &str = "80_gap_views";

/// 清理文档中所有旧 `80_gap_views` 包、汇总导航元素（`gap_summary_node == "true"`）、关联关系及旧差距视图图表。
pub(crate) fn prune_gap_visual_diagrams(doc: &mut ProjectDocument) {
    let mut old_gap_pkg_ids: HashSet<String> = doc
        .packages
        .iter()
        .filter(|p| p.name == GAP_VIEWS_PACKAGE_NAME)
        .map(|p| p.id.clone())
        .collect();

    if !old_gap_pkg_ids.is_empty() {
        loop {
            let mut added = false;
            for pkg in &doc.packages {
                if let Some(pid) = pkg.parent_id.as_deref() {
                    if old_gap_pkg_ids.contains(pid) && old_gap_pkg_ids.insert(pkg.id.clone()) {
                        added = true;
                    }
                }
            }
            if !added {
                break;
            }
        }
    }

    let old_summary_el_ids: HashSet<String> = doc
        .elements
        .values()
        .filter(|el| is_gap_summary_node(el))
        .map(|el| el.id.clone())
        .collect();

    let mut old_gap_diag_ids: HashSet<String> = doc
        .diagrams
        .iter()
        .filter(|(_, diag)| {
            diag.owner_package_id
                .as_deref()
                .is_some_and(|pid| old_gap_pkg_ids.contains(pid))
                || diag
                    .owner_element_id
                    .as_deref()
                    .is_some_and(|eid| old_summary_el_ids.contains(eid))
        })
        .map(|(id, _)| id.clone())
        .collect();

    if !old_gap_diag_ids.is_empty() {
        loop {
            let mut added = false;
            for (id, diag) in &doc.diagrams {
                if !old_gap_diag_ids.contains(id)
                    && diag
                        .parent_diagram_id
                        .as_deref()
                        .is_some_and(|pid| old_gap_diag_ids.contains(pid))
                    && old_gap_diag_ids.insert(id.clone())
                {
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
    }

    if old_gap_pkg_ids.is_empty() && old_summary_el_ids.is_empty() && old_gap_diag_ids.is_empty() {
        return;
    }

    doc.packages.retain(|p| !old_gap_pkg_ids.contains(&p.id));
    doc.elements
        .retain(|id, _| !old_summary_el_ids.contains(id));
    doc.relations.retain(|_, r| {
        !old_summary_el_ids.contains(&r.source_id) && !old_summary_el_ids.contains(&r.target_id)
    });
    doc.diagrams.retain(|id, _| !old_gap_diag_ids.contains(id));
    doc.open_diagram_ids
        .retain(|id| !old_gap_diag_ids.contains(id));

    if doc
        .active_diagram_id
        .as_deref()
        .is_some_and(|id| old_gap_diag_ids.contains(id))
    {
        doc.active_diagram_id = doc.open_diagram_ids.first().cloned();
    }

    for diag in doc.diagrams.values_mut() {
        if diag
            .owner_package_id
            .as_deref()
            .is_some_and(|pid| old_gap_pkg_ids.contains(pid))
        {
            diag.owner_package_id = None;
        }
        if diag
            .owner_element_id
            .as_deref()
            .is_some_and(|eid| old_summary_el_ids.contains(eid))
        {
            diag.owner_element_id = None;
        }
        if diag
            .parent_diagram_id
            .as_deref()
            .is_some_and(|pid| old_gap_diag_ids.contains(pid))
        {
            diag.parent_diagram_id = None;
        }
    }
}

/// 将全库 `package_id.is_none()` 的语义元素沿引用它的第一张图及其祖先链补齐包归属。
///
/// 追溯优先级：引用它的第一张图 `diag.owner_package_id` ➔ 祖先图 `owner_package_id` ➔
/// 若为逆向元素则落到 `90_code_reality` 包，否则落到首个正向包。
pub fn assign_orphan_elements_to_diagram_packages(doc: &mut ProjectDocument) {
    let valid_pkgs: HashSet<String> = doc.packages.iter().map(|p| p.id.clone()).collect();
    if valid_pkgs.is_empty() {
        return;
    }

    let first_design_pkg_id = doc
        .packages
        .iter()
        .find(|p| !is_reversed_package(doc, p) && p.name != GAP_VIEWS_PACKAGE_NAME)
        .map(|p| p.id.clone());
    let reversed_root_pkg_id = doc
        .packages
        .iter()
        .find(|p| p.name == "90_code_reality")
        .or_else(|| doc.packages.iter().find(|p| is_reversed_package(doc, p)))
        .map(|p| p.id.clone());

    let resolve_diag_pkg = |start_diag_id: &str| -> Option<String> {
        let mut visited = HashSet::new();
        let mut cur_id = Some(start_diag_id);
        while let Some(did) = cur_id {
            if !visited.insert(did) {
                break;
            }
            let diag = doc.diagrams.get(did)?;
            if let Some(pid) = diag.owner_package_id.as_deref() {
                if valid_pkgs.contains(pid) {
                    return Some(pid.to_string());
                }
            }
            cur_id = diag.parent_diagram_id.as_deref();
        }
        None
    };

    // 记录每个孤儿元素被第一张可解析包归属的图表命中的包 ID
    let mut first_diag_pkg_by_el: HashMap<String, String> = HashMap::new();
    for diag in doc.diagrams.values() {
        let Some(resolved_pkg) = resolve_diag_pkg(&diag.id) else {
            continue;
        };
        for node in &diag.nodes {
            let Some(eid) = node.element_id.as_deref() else {
                continue;
            };
            if doc
                .elements
                .get(eid)
                .is_some_and(|el| el.package_id.is_none())
            {
                first_diag_pkg_by_el
                    .entry(eid.to_string())
                    .or_insert_with(|| resolved_pkg.clone());
            }
        }
    }

    let orphan_ids: Vec<(String, bool)> = doc
        .elements
        .iter()
        .filter(|(_, el)| el.package_id.is_none())
        .map(|(id, el)| (id.clone(), is_reversed_element(doc, el)))
        .collect();

    for (eid, is_rev) in orphan_ids {
        let target_pkg = first_diag_pkg_by_el.remove(&eid).or_else(|| {
            if is_rev {
                reversed_root_pkg_id
                    .clone()
                    .or_else(|| first_design_pkg_id.clone())
            } else {
                first_design_pkg_id
                    .clone()
                    .or_else(|| reversed_root_pkg_id.clone())
            }
        });
        if let (Some(pid), Some(el)) = (target_pkg, doc.elements.get_mut(&eid)) {
            el.package_id = Some(pid);
        }
    }
}

/// 幂等重建 `80_gap_views` 下的全套双空间可视化差距图。
///
/// 返回本次新建的所有差距图 ID 列表（`L0` 图 + 各类 `L1` 图）。
/// 若文档不含逆向代码层（`!has_reversed_layer(doc)`），仅清理旧差距视图并补齐孤儿归属后返回空列表。
pub fn rebuild_gap_visual_diagrams(doc: &mut ProjectDocument) -> Vec<String> {
    prune_gap_visual_diagrams(doc);
    assign_orphan_elements_to_diagram_packages(doc);

    if !has_reversed_layer(doc) {
        return Vec::new();
    }

    // 在插入汇总导航节点之前计算纯净的架构差距报告
    let gap = compute_architecture_gap(doc);
    let drift_summary_by_design: HashMap<String, (usize, usize)> = gap
        .contract_drifts
        .iter()
        .map(|d| {
            (
                d.design_element_id.clone(),
                (d.missing_in_code.len(), d.extra_in_code.len()),
            )
        })
        .collect();

    // 将 `80_gap_views` 插入到最后一个正向设计包之后、`90_code_reality` 之前
    let gap_pkg_id = insert_gap_views_package(doc);

    // 统一业务板块聚类与逆向子域独占归属计算
    let cluster_plan = build_sector_cluster_plan(doc, &drift_summary_by_design);

    // 1. 生成第 1 类图：L1_<板块>_设计代码对照图（整合已对接实现 + 待开发虚线缺口）
    let mut created_diagram_ids = Vec::new();
    let mut l1_diags_by_sector: HashMap<String, Vec<String>> = HashMap::new();
    for sector in &cluster_plan.sectors {
        if sector.bridged_items.is_empty() && sector.unimplemented_ids.is_empty() {
            continue;
        }
        let ids =
            build_sector_comparison_diagrams(doc, &gap_pkg_id, sector, &drift_summary_by_design);
        created_diagram_ids.extend(ids.iter().cloned());
        l1_diags_by_sector.insert(sector.sector_key.clone(), ids);
    }

    // 2. 生成第 2 类图：L1_全部待开发设计缺口清单图（宽松网格蓝图，每片 <= 8 节点）
    let unimpl_diag_ids = build_unimplemented_overview_diagrams(doc, &gap_pkg_id, &gap);
    created_diagram_ids.extend(unimpl_diag_ids.iter().cloned());

    // 3. 生成第 3 类图：L0_设计与代码全景对照图，并将 L1 图挂载至对应板块与全景树
    let l0_id = build_l0_panorama_diagram(
        doc,
        &gap_pkg_id,
        &cluster_plan,
        &l1_diags_by_sector,
        &unimpl_diag_ids,
    );

    let mut all_ids = Vec::with_capacity(1 + created_diagram_ids.len());
    all_ids.push(l0_id);
    all_ids.extend(created_diagram_ids);

    // 几何自检（调试/测试断言触发，保证全量生成图满足零重叠、零穿模、交叉 <= 2）
    #[cfg(debug_assertions)]
    for did in &all_ids {
        let diag = &doc.diagrams[did];
        let audit = audit_diagram_geometry(diag, &doc.elements);
        debug_assert_eq!(
            audit.node_overlaps, 0,
            "差距图 {} 存在节点重叠: {audit:?}",
            diag.name
        );
        debug_assert_eq!(
            audit.edge_node_pierces, 0,
            "差距图 {} 存在边穿模: {audit:?}",
            diag.name
        );
        debug_assert!(
            audit.edge_crossings <= 2,
            "差距图 {} 交叉数超过 2: {audit:?}",
            diag.name
        );
    }

    all_ids
}

fn insert_gap_views_package(doc: &mut ProjectDocument) -> String {
    let gap_pkg_id = doc.allocate_id("pkg");
    let pkg = PackageNode {
        id: gap_pkg_id.clone(),
        name: GAP_VIEWS_PACKAGE_NAME.to_string(),
        logical_name: Some("80_设计与代码差距图".to_string()),
        parent_id: None,
        language: None,
        module_root: None,
        layer: Some(ModelLayer::Design),
    };

    let insert_idx = doc
        .packages
        .iter()
        .position(|p| p.name == "90_code_reality" || is_reversed_package(doc, p))
        .unwrap_or(doc.packages.len());
    doc.packages.insert(insert_idx, pkg);
    gap_pkg_id
}

// ============================================================================
// 统一业务板块聚类与逆向子域独占分配
// ============================================================================

const CANONICAL_SECTORS: &[(&str, &str)] = &[
    ("account", "账户与家庭监护"),
    ("alert", "安全感知与风险告警"),
    ("reminder", "主动关怀与防骚扰"),
    ("device", "智能设备与端云交互"),
    ("profile", "健康档案与舌象评估"),
    ("commerce", "订单权益与社交运营"),
];

struct BridgedDesignItem {
    design_id: String,
    reversed_ids: Vec<String>,
}

struct BusinessSectorStat {
    sector_key: String,
    display_name: String,
    total_codable: usize,
    realized_count: usize,
    unimplemented_count: usize,
    drift_count: usize,
    bridged_items: Vec<BridgedDesignItem>,
    unimplemented_ids: Vec<String>,
    /// 该板块独占归属的逆向代码子域列表（按代码元素数降序）
    owned_subdomains: Vec<SubdomainCodeStat>,
    /// 该板块主代码子域（用于右卡 `tags["subdomain"]` 与 `target_diagram_id`）
    primary_subdomain: Option<String>,
}

struct SubdomainCodeStat {
    subdomain: String,
    logical_name: String,
    total_core: usize,
    aligned_core: usize,
}

struct SectorClusterPlan {
    sectors: Vec<BusinessSectorStat>,
    independent_subdomains: Vec<SubdomainCodeStat>,
}

fn classify_design_element_sector(
    el: &SemanticElement,
    pkg_map: &HashMap<&str, &PackageNode>,
    rev_els: &[&SemanticElement],
) -> (String, String) {
    let pkg_text = el
        .package_id
        .as_deref()
        .and_then(|pid| pkg_map.get(pid))
        .map(|p| {
            format!(
                "{} {}",
                p.name,
                p.logical_name.as_deref().unwrap_or_default()
            )
        })
        .unwrap_or_default();

    let hay = format!(
        "{} {} {}",
        el.name,
        el.logical_name.as_deref().unwrap_or_default(),
        pkg_text
    )
    .to_ascii_lowercase();

    let contains_any = |kws: &[&str]| kws.iter().any(|k| hay.contains(k));

    if contains_any(&[
        "robot",
        "xiaozhi",
        "telemetry",
        "firmware",
        "smartlight",
        "smart_light",
        "llm",
        "agent",
        "actionrisk",
        "action_risk",
        "device",
    ]) {
        return ("device".to_string(), "智能设备与端云交互".to_string());
    }
    if contains_any(&[
        "alert",
        "night",
        "incident",
        "judge",
        "detection",
        "wakeword",
        "voiceprint",
        "safety",
        "escalation",
        "risk",
    ]) {
        return ("alert".to_string(), "安全感知与风险告警".to_string());
    }
    if contains_any(&[
        "tongue",
        "memory",
        "healthprofile",
        "health_profile",
        "health",
        "profile",
    ]) {
        return ("profile".to_string(), "健康档案与舌象评估".to_string());
    }
    if contains_any(&[
        "reminder",
        "voicecare",
        "voice_care",
        "caretrigger",
        "care_trigger",
        "caretype",
        "care_type",
        "quiet",
        "elderly",
        "notification",
        "eventdriven",
        "event_driven",
    ]) {
        return ("reminder".to_string(), "主动关怀与防骚扰".to_string());
    }
    if contains_any(&[
        "account",
        "auth",
        "family",
        "care_subject",
        "caresubject",
        "guardian",
        "privacy",
        "consent",
    ]) {
        return ("account".to_string(), "账户与家庭监护".to_string());
    }
    if contains_any(&[
        "pay",
        "order",
        "membership",
        "points",
        "entitlement",
        "activity",
        "chat",
        "content",
        "bi",
        "analytics",
        "ad",
        "social",
        "chess",
        "referral",
        "feedback",
        "config",
        "billing",
    ]) {
        return ("commerce".to_string(), "订单权益与社交运营".to_string());
    }

    // 兜底 1：依据已桥接逆向子域归入对应预设板块
    for rev in rev_els {
        let sub = extract_reversed_subdomain(rev, pkg_map);
        if let Some((key, zh)) = map_subdomain_to_canonical_sector(&sub) {
            return (key.to_string(), zh.to_string());
        }
    }

    // 兜底 2（非安伴通用项目）：按正向设计所在包聚类，保证 100% 元素有板块归属
    if let Some(pkg) = el
        .package_id
        .as_deref()
        .and_then(|pid| pkg_map.get(pid).copied())
    {
        let label = pkg
            .logical_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&pkg.name)
            .to_string();
        return (format!("pkg:{}", pkg.id), label);
    }

    ("pkg:__unassigned__".to_string(), "其他设计模块".to_string())
}

fn map_subdomain_to_canonical_sector(sub: &str) -> Option<(&'static str, &'static str)> {
    match sub {
        "account" | "core" => Some(("account", "账户与家庭监护")),
        "alert" => Some(("alert", "安全感知与风险告警")),
        "reminder" => Some(("reminder", "主动关怀与防骚扰")),
        "device" | "agent" => Some(("device", "智能设备与端云交互")),
        "profile" | "tongue" => Some(("profile", "健康档案与舌象评估")),
        "pay" | "points" | "entitlement" | "activity" | "ads" | "social" | "content" | "ops" => {
            Some(("commerce", "订单权益与社交运营"))
        }
        _ => None,
    }
}

fn build_sector_cluster_plan(
    doc: &ProjectDocument,
    drift_summary_by_design: &HashMap<String, (usize, usize)>,
) -> SectorClusterPlan {
    let pkg_map: HashMap<&str, &PackageNode> =
        doc.packages.iter().map(|p| (p.id.as_str(), p)).collect();

    struct SectorAccum {
        display_name: String,
        bridged_items: Vec<BridgedDesignItem>,
        unimplemented_ids: Vec<String>,
        drift_count: usize,
        bridge_weights_by_sub: BTreeMap<String, usize>,
    }

    let mut sector_map: BTreeMap<String, SectorAccum> = BTreeMap::new();
    let mut mapped_reversed_ids: HashSet<String> = HashSet::new();

    // 1. 聚类所有正向可编码设计元素
    let mut design_els: Vec<&SemanticElement> = doc
        .elements
        .values()
        .filter(|el| {
            !is_reversed_element(doc, el)
                && !is_gap_summary_node(el)
                && is_design_codable_kind(el.kind)
        })
        .collect();
    design_els.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));

    for el in design_els {
        let mut valid_rev_els: Vec<&SemanticElement> = Vec::new();
        let mut seen_rev = HashSet::new();
        for rid in &el.realized_by_ids {
            if let Some(rev) = doc.elements.get(rid) {
                if is_reversed_element(doc, rev) && seen_rev.insert(rid.clone()) {
                    valid_rev_els.push(rev);
                }
            }
        }

        let (sec_key, sec_name) = classify_design_element_sector(el, &pkg_map, &valid_rev_els);
        let acc = sector_map
            .entry(sec_key)
            .or_insert_with(|| SectorAccum {
                display_name: sec_name,
                bridged_items: Vec::new(),
                unimplemented_ids: Vec::new(),
                drift_count: 0,
                bridge_weights_by_sub: BTreeMap::new(),
            });

        if valid_rev_els.is_empty() {
            acc.unimplemented_ids.push(el.id.clone());
        } else {
            if drift_summary_by_design.contains_key(&el.id) {
                acc.drift_count += 1;
            }
            for rev in &valid_rev_els {
                mapped_reversed_ids.insert(rev.id.clone());
                let sub = extract_reversed_subdomain(rev, &pkg_map);
                *acc.bridge_weights_by_sub.entry(sub).or_insert(0) += 1;
            }
            acc.bridged_items.push(BridgedDesignItem {
                design_id: el.id.clone(),
                reversed_ids: valid_rev_els.iter().map(|r| r.id.clone()).collect(),
            });
        }
    }

    // 2. 确定板块有序排列（预设板块按固定业务顺序优先，其余包板块按包序/名称）
    let mut ordered_keys: Vec<String> = Vec::new();
    for &(ckey, _) in CANONICAL_SECTORS {
        if sector_map.contains_key(ckey) {
            ordered_keys.push(ckey.to_string());
        }
    }
    let mut extra_keys: Vec<String> = sector_map
        .keys()
        .filter(|k| !CANONICAL_SECTORS.iter().any(|(ck, _)| ck == &k.as_str()))
        .cloned()
        .collect();
    extra_keys.sort();
    ordered_keys.extend(extra_keys);

    let sector_rank: HashMap<&str, usize> = ordered_keys
        .iter()
        .enumerate()
        .map(|(i, k)| (k.as_str(), i))
        .collect();

    // 3. 统计所有逆向核心子域的真实规模与对齐数
    let mut sub_core_totals: BTreeMap<String, (String, usize, usize, bool)> = BTreeMap::new(); // sub -> (zh, total, aligned, has_req)
    for el in doc.elements.values() {
        if !is_reversed_element(doc, el)
            || is_gap_summary_node(el)
            || !is_reversed_core_kind(el.kind)
        {
            continue;
        }
        if el.tags.get("folded_noise").is_some_and(|v| v == "true") {
            continue;
        }
        let sub = extract_reversed_subdomain(el, &pkg_map);
        let sub_zh = pkg_map
            .values()
            .find(|p| is_reversed_package(doc, p) && p.name == sub)
            .and_then(|p| p.logical_name.clone())
            .unwrap_or_else(|| domain_logical_name(&sub));
        let entry = sub_core_totals
            .entry(sub)
            .or_insert_with(|| (sub_zh, 0, 0, false));
        entry.1 += 1;
        let is_bridged = mapped_reversed_ids.contains(&el.id);
        let has_req = !el.requirement_ids.is_empty()
            || el.operations.iter().any(|op| !op.requirement_ids.is_empty());
        if is_bridged || has_req {
            entry.2 += 1;
        }
        if has_req {
            entry.3 = true;
        }
    }

    // 4. 每个被设计桥接过的逆向子域，独占归属到桥接权重最高的唯一业务板块
    let mut sub_weights_across_sectors: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    for (sec_key, acc) in &sector_map {
        for (sub, &w) in &acc.bridge_weights_by_sub {
            sub_weights_across_sectors
                .entry(sub.clone())
                .or_default()
                .push((sec_key.clone(), w));
        }
    }

    let mut owned_subs_by_sector: HashMap<String, Vec<SubdomainCodeStat>> = HashMap::new();
    let mut claimed_subdomains: HashSet<String> = HashSet::new();
    for (sub, candidates) in sub_weights_across_sectors {
        let Some((zh, total_core, aligned_core, _)) = sub_core_totals.get(&sub) else {
            continue;
        };
        let preferred_sec = map_subdomain_to_canonical_sector(&sub).map(|(k, _)| k);
        let best = candidates.into_iter().max_by(|a, b| {
            a.1.cmp(&b.1)
                .then_with(|| {
                    let pa = preferred_sec == Some(a.0.as_str());
                    let pb = preferred_sec == Some(b.0.as_str());
                    pa.cmp(&pb)
                })
                .then_with(|| {
                    let ra = sector_rank.get(a.0.as_str()).copied().unwrap_or(usize::MAX);
                    let rb = sector_rank.get(b.0.as_str()).copied().unwrap_or(usize::MAX);
                    rb.cmp(&ra)
                })
        });
        if let Some((best_sec, _)) = best {
            claimed_subdomains.insert(sub.clone());
            owned_subs_by_sector
                .entry(best_sec)
                .or_default()
                .push(SubdomainCodeStat {
                    subdomain: sub,
                    logical_name: zh.clone(),
                    total_core: *total_core,
                    aligned_core: *aligned_core,
                });
        }
    }

    for list in owned_subs_by_sector.values_mut() {
        list.sort_by(|a, b| {
            b.total_core
                .cmp(&a.total_core)
                .then_with(|| a.subdomain.cmp(&b.subdomain))
        });
    }

    // 5. 收集纯独立未立项后端子域（无任何正向设计关联、有核心元素、排除基础设施公共域）
    let mut independent_subdomains: Vec<SubdomainCodeStat> = sub_core_totals
        .into_iter()
        .filter(|(sub, (_, total_core, aligned_core, has_req))| {
            *total_core > 0
                && *aligned_core == 0
                && !*has_req
                && !claimed_subdomains.contains(sub)
                && !matches!(sub.as_str(), "infra" | "shared" | "common" | "core")
        })
        .map(
            |(sub, (zh, total_core, aligned_core, _))| SubdomainCodeStat {
                subdomain: sub,
                logical_name: zh,
                total_core,
                aligned_core,
            },
        )
        .collect();
    independent_subdomains.sort_by(|a, b| {
        b.total_core
            .cmp(&a.total_core)
            .then_with(|| a.subdomain.cmp(&b.subdomain))
    });
    independent_subdomains.truncate(12);

    // 6. 组装最终板块输出列表
    let mut sectors = Vec::with_capacity(ordered_keys.len());
    for key in ordered_keys {
        let acc = sector_map.remove(&key).unwrap();
        let realized = acc.bridged_items.len();
        let unimpl = acc.unimplemented_ids.len();
        let total = realized + unimpl;
        let owned = owned_subs_by_sector.remove(&key).unwrap_or_default();

        let primary_subdomain = owned
            .first()
            .map(|s| s.subdomain.clone())
            .or_else(|| {
                acc.bridge_weights_by_sub
                    .iter()
                    .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
                    .map(|(s, _)| s.clone())
            });

        sectors.push(BusinessSectorStat {
            sector_key: key,
            display_name: acc.display_name,
            total_codable: total,
            realized_count: realized,
            unimplemented_count: unimpl,
            drift_count: acc.drift_count,
            bridged_items: acc.bridged_items,
            unimplemented_ids: acc.unimplemented_ids,
            owned_subdomains: owned,
            primary_subdomain,
        });
    }

    SectorClusterPlan {
        sectors,
        independent_subdomains,
    }
}

// ============================================================================
// 第 1 类图：L1_<业务板块>_设计代码对照图（已实现配对 + 待开发虚线缺口）
// ============================================================================

fn build_sector_comparison_diagrams(
    doc: &mut ProjectDocument,
    gap_pkg_id: &str,
    sector: &BusinessSectorStat,
    drift_summary_by_design: &HashMap<String, (usize, usize)>,
) -> Vec<String> {
    let ordered_items = order_bridged_items_by_connectivity(&sector.bridged_items);

    // 1. 贪心切分已桥接分片（每片最多 4 个正向元素，总节点尽量 <= 12）
    let mut raw_slices: Vec<Vec<&BridgedDesignItem>> = Vec::new();
    let mut cur_slice: Vec<&BridgedDesignItem> = Vec::new();
    let mut cur_rev_set: HashSet<&str> = HashSet::new();

    for item in ordered_items {
        let extra_revs = item
            .reversed_ids
            .iter()
            .filter(|rid| !cur_rev_set.contains(rid.as_str()))
            .count();
        let projected_total = (cur_slice.len() + 1) + (cur_rev_set.len() + extra_revs);
        if !cur_slice.is_empty() && (cur_slice.len() >= 4 || projected_total > 12) {
            raw_slices.push(cur_slice);
            cur_slice = Vec::new();
            cur_rev_set.clear();
        }
        cur_slice.push(item);
        for rid in &item.reversed_ids {
            cur_rev_set.insert(rid.as_str());
        }
    }
    if !cur_slice.is_empty() {
        raw_slices.push(cur_slice);
    }

    // 2. 优化各片双列顺序（交叉 > 2 时拆半）
    let mut combined_slices: Vec<(Vec<&BridgedDesignItem>, Vec<String>, Vec<String>)> = Vec::new();
    let mut pending: VecDeque<Vec<&BridgedDesignItem>> = raw_slices.into_iter().collect();
    while let Some(slice) = pending.pop_front() {
        let (opt_left, opt_right, inv) = optimize_slice_bipartite_order(slice);
        if inv > 2 && opt_left.len() > 1 {
            let mid = opt_left.len() / 2;
            let right_half = opt_left[mid..].to_vec();
            let left_half = opt_left[..mid].to_vec();
            pending.push_front(right_half);
            pending.push_front(left_half);
        } else {
            combined_slices.push((opt_left, opt_right, Vec::new()));
        }
    }

    // 3. 将本板块待开发设计元素追加到末尾分片左列下方（或单独分片，单图核心节点 <= 12）
    let mut remaining_unimpl: VecDeque<String> =
        sector.unimplemented_ids.iter().cloned().collect();
    if let Some(last) = combined_slices.last_mut() {
        let used = last.0.len() + last.1.len();
        let can_fit = 12usize.saturating_sub(used).min(4);
        for _ in 0..can_fit {
            if let Some(uid) = remaining_unimpl.pop_front() {
                last.2.push(uid);
            }
        }
    }
    while !remaining_unimpl.is_empty() {
        let mut chunk = Vec::new();
        for _ in 0..6 {
            if let Some(uid) = remaining_unimpl.pop_front() {
                chunk.push(uid);
            }
        }
        combined_slices.push((Vec::new(), Vec::new(), chunk));
    }

    let total_slices = combined_slices.len();
    let mut created_ids = Vec::with_capacity(total_slices);

    for (s_idx, (slice, right_el_ids, unimpl_ids)) in combined_slices.into_iter().enumerate() {
        let suffix = if total_slices > 1 {
            format!(" (分片{})", s_idx + 1)
        } else {
            String::new()
        };
        let title = format!("L1_{}_设计代码对照图{suffix}", sector.display_name);
        let diag_id = doc.allocate_id("diag");
        let mut diag = DiagramDocument::empty(
            &diag_id,
            DiagramKind::Class,
            title.clone(),
            DiagramLevel::L1,
        );
        diag.logical_name = Some(title);
        diag.owner_package_id = Some(gap_pkg_id.to_string());
        diag.agent_added = false;

        let mut right_idx_by_id: HashMap<String, usize> = HashMap::new();
        for (idx, rid) in right_el_ids.iter().enumerate() {
            right_idx_by_id.insert(rid.clone(), idx);
        }

        let left_sizes: Vec<(f64, f64)> = slice
            .iter()
            .map(|item| estimate_gap_node_size(doc, &item.design_id, DiagramKind::Class, 240.0))
            .collect();
        let right_sizes: Vec<(f64, f64)> = right_el_ids
            .iter()
            .map(|rid| estimate_gap_node_size(doc, rid, DiagramKind::Class, 240.0))
            .collect();
        let unimpl_sizes: Vec<(f64, f64)> = unimpl_ids
            .iter()
            .map(|uid| estimate_gap_node_size(doc, uid, DiagramKind::Class, 240.0))
            .collect();

        let max_left_right = left_sizes
            .iter()
            .chain(unimpl_sizes.iter())
            .map(|(w, _)| 80.0 + *w)
            .fold(320.0_f64, f64::max);

        let edge_count: usize = slice.iter().map(|i| i.reversed_ids.len()).sum();
        let track_step = 18.0;
        let min_corridor_w = (edge_count as f64) * track_step + 72.0;
        let right_x = 600.0_f64.max(max_left_right + min_corridor_w);

        // 顶部左右列头 Text 节点（y = 24, h = 28，数据区自 y = 84 起）
        let lh_el_id = create_gap_annotation_node(
            doc,
            gap_pkg_id,
            SemanticKind::Text,
            "【正向设计类 / 数据表 (To-Be)】",
            "l1_col_header_left",
        );
        let lh_nid = doc.allocate_id("node");
        let mut lh_np = NodePresentation::for_element(&lh_nid, &lh_el_id, "text", 80.0, 24.0);
        lh_np.w = 300.0;
        lh_np.h = 28.0;
        diag.nodes.push(lh_np);

        let rh_el_id = create_gap_annotation_node(
            doc,
            gap_pkg_id,
            SemanticKind::Text,
            "【真实代码实现类 / 物理表 (As-Is)】",
            "l1_col_header_right",
        );
        let rh_nid = doc.allocate_id("node");
        let mut rh_np = NodePresentation::for_element(&rh_nid, &rh_el_id, "text", right_x, 24.0);
        rh_np.w = 320.0;
        rh_np.h = 28.0;
        diag.nodes.push(rh_np);

        // 双列纵向水平带排布
        const GAP_Y: f64 = 40.0;
        let mut left_coords: Vec<(f64, f64, f64, f64)> = Vec::with_capacity(slice.len());
        let mut right_placed: Vec<Option<(f64, f64, f64, f64)>> = vec![None; right_el_ids.len()];

        let mut left_cursor_y = 84.0_f64;
        let mut right_cursor_y = 84.0_f64;
        let mut next_right_idx = 0usize;

        for (li, item) in slice.iter().enumerate() {
            let (lw, lh) = left_sizes[li];
            let mut max_needed_ri: Option<usize> = None;
            for rid in &item.reversed_ids {
                if let Some(&ri) = right_idx_by_id.get(rid) {
                    max_needed_ri = Some(max_needed_ri.map_or(ri, |cur| cur.max(ri)));
                }
            }
            let target_end_ri = max_needed_ri
                .map(|m| m + 1)
                .unwrap_or(next_right_idx)
                .min(right_el_ids.len());

            if target_end_ri <= next_right_idx {
                let ly = left_cursor_y;
                left_coords.push((80.0, ly, lw, lh));
                left_cursor_y = ly + lh + GAP_Y;
            } else {
                let band_y = left_cursor_y.max(right_cursor_y);
                let mut cur_ry = band_y;
                for ri in next_right_idx..target_end_ri {
                    let (rw, rh) = right_sizes[ri];
                    right_placed[ri] = Some((right_x, cur_ry, rw, rh));
                    cur_ry += rh + GAP_Y;
                }
                next_right_idx = target_end_ri;
                let right_group_h = (cur_ry - GAP_Y) - band_y;
                let ly = if lh < right_group_h {
                    band_y + (right_group_h - lh) / 2.0
                } else {
                    band_y
                };
                left_coords.push((80.0, ly, lw, lh));
                left_cursor_y = (ly + lh + GAP_Y).max(cur_ry);
                right_cursor_y = cur_ry.max(ly + lh + GAP_Y);
            }
        }

        for (ri, slot) in right_placed.iter_mut().enumerate() {
            if slot.is_none() {
                let (rw, rh) = right_sizes[ri];
                *slot = Some((right_x, right_cursor_y, rw, rh));
                right_cursor_y += rh + GAP_Y;
            }
        }

        // 写入已桥接左列节点
        let mut left_node_ids = Vec::with_capacity(slice.len());
        for (li, item) in slice.iter().enumerate() {
            let (x, y, w, h) = left_coords[li];
            let el_kind = doc.elements[&item.design_id].kind;
            let nid = doc.allocate_id("node");
            let mut np = NodePresentation::for_element(
                &nid,
                &item.design_id,
                semantic_kind_to_node_type(el_kind),
                x,
                y,
            );
            np.w = w;
            np.h = h;
            np.view = NodeViewOptions {
                hide_private: true,
                ..Default::default()
            };
            diag.nodes.push(np);
            left_node_ids.push(nid);
        }

        // 写入已桥接右列节点
        let mut right_node_ids = Vec::with_capacity(right_el_ids.len());
        for (ri, rid) in right_el_ids.iter().enumerate() {
            let (x, y, w, h) = right_placed[ri].expect("右列节点必已排布");
            let el_kind = doc.elements[rid].kind;
            let nid = doc.allocate_id("node");
            let mut np = NodePresentation::for_element(
                &nid,
                rid,
                semantic_kind_to_node_type(el_kind),
                x,
                y,
            );
            np.w = w;
            np.h = h;
            np.view = NodeViewOptions {
                hide_private: true,
                ..Default::default()
            };
            diag.nodes.push(np);
            right_node_ids.push(nid);
        }

        // 写入本板块未编码待开发节点（放在左列下方，右列留空，diff 透镜下呈现蓝灰虚线 + 待开发）
        if !unimpl_ids.is_empty() {
            let mut unimpl_y = left_cursor_y.max(right_cursor_y);
            if !slice.is_empty() {
                unimpl_y += 8.0;
            }
            for (ui, uid) in unimpl_ids.iter().enumerate() {
                let (uw, uh) = unimpl_sizes[ui];
                let el_kind = doc.elements[uid].kind;
                let nid = doc.allocate_id("node");
                let mut np = NodePresentation::for_element(
                    &nid,
                    uid,
                    semantic_kind_to_node_type(el_kind),
                    80.0,
                    unimpl_y,
                );
                np.w = uw;
                np.h = uh;
                np.view = NodeViewOptions {
                    hide_private: true,
                    ..Default::default()
                };
                diag.nodes.push(np);
                unimpl_y += uh + GAP_Y;
            }
        }

        // 生成中间走廊无交叉正交连线（标注 已实现 或 差异 -X/+Y）
        let mut raw_edges: Vec<BipartiteEdgeSpec> = Vec::new();
        for (li, item) in slice.iter().enumerate() {
            let (lx, ly, lw, lh) = left_coords[li];
            let start = Point2D {
                x: lx + lw,
                y: ly + lh / 2.0,
            };
            let label = match drift_summary_by_design.get(&item.design_id) {
                Some(&(0, 0)) => "契约差异".to_string(),
                Some(&(missing, extra)) => format!("差异 -{missing}/+{extra}"),
                None => "已实现".to_string(),
            };
            for rid in &item.reversed_ids {
                if let Some(&ri) = right_idx_by_id.get(rid) {
                    let (rx, ry, _rw, rh) = right_placed[ri].expect("右列节点必已排布");
                    let end = Point2D {
                        x: rx,
                        y: ry + rh / 2.0,
                    };
                    raw_edges.push(BipartiteEdgeSpec {
                        source_node_id: left_node_ids[li].clone(),
                        target_node_id: right_node_ids[ri].clone(),
                        start,
                        end,
                        label: label.clone(),
                    });
                }
            }
        }

        let routed = route_bipartite_orthogonal_edges(
            &raw_edges,
            max_left_right + 28.0,
            right_x - 28.0,
            track_step,
        );
        for (spec, waypoints) in raw_edges.into_iter().zip(routed) {
            let eid = doc.allocate_id("edge");
            diag.edges.push(EdgePresentation {
                id: eid,
                relation_id: None,
                kind: RelationKind::Realization,
                source_node_id: spec.source_node_id,
                target_node_id: spec.target_node_id,
                label: spec.label,
                style: EdgeRouteStyle::Orthogonal,
                waypoints,
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: Some("right-2".to_string()),
                target_handle: Some("left-2".to_string()),
            });
        }

        doc.diagrams.insert(diag_id.clone(), diag);
        created_ids.push(diag_id);
    }

    created_ids
}

/// 按共享逆向目标的连通关系聚拢正向设计元素，减少跨分片拆散与跨边交叉。
fn order_bridged_items_by_connectivity<'a>(
    items: &'a [BridgedDesignItem],
) -> Vec<&'a BridgedDesignItem> {
    if items.len() <= 2 {
        return items.iter().collect();
    }
    let mut rev_to_items: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, item) in items.iter().enumerate() {
        for rid in &item.reversed_ids {
            rev_to_items.entry(rid.as_str()).or_default().push(idx);
        }
    }

    let mut visited = vec![false; items.len()];
    let mut ordered = Vec::with_capacity(items.len());
    let mut queue = VecDeque::new();

    for start in 0..items.len() {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        while let Some(cur) = queue.pop_front() {
            ordered.push(&items[cur]);
            for rid in &items[cur].reversed_ids {
                if let Some(neighbors) = rev_to_items.get(rid.as_str()) {
                    for &nxt in neighbors {
                        if !visited[nxt] {
                            visited[nxt] = true;
                            queue.push_back(nxt);
                        }
                    }
                }
            }
        }
    }
    ordered
}

/// 联合优化分片内左列顺序与右列顺序，返回交叉最少的 `(左列, 右列, 逆序交叉数)`。
fn optimize_slice_bipartite_order<'a>(
    slice: Vec<&'a BridgedDesignItem>,
) -> (Vec<&'a BridgedDesignItem>, Vec<String>, usize) {
    let build_right_for = |left: &[&'a BridgedDesignItem]| -> (Vec<String>, usize) {
        let mut right_el_ids: Vec<String> = Vec::new();
        let mut right_idx_by_id: HashMap<String, usize> = HashMap::new();
        for item in left {
            for rid in &item.reversed_ids {
                if !right_idx_by_id.contains_key(rid) {
                    let idx = right_el_ids.len();
                    right_el_ids.push(rid.clone());
                    right_idx_by_id.insert(rid.clone(), idx);
                }
            }
        }
        let raw_pairs: Vec<(usize, usize)> = {
            let idx_ref = &right_idx_by_id;
            left.iter()
                .enumerate()
                .flat_map(|(li, item)| {
                    item.reversed_ids
                        .iter()
                        .filter_map(move |rid| idx_ref.get(rid).map(|&ri| (li, ri)))
                })
                .collect()
        };
        let inv = if right_el_ids.len() > 1 && raw_pairs.len() > 1 {
            optimize_bipartite_right_order(&mut right_el_ids, left, &raw_pairs)
        } else {
            0
        };
        (right_el_ids, inv)
    };

    let (init_right, init_inv) = build_right_for(&slice);
    if init_inv == 0 || slice.len() <= 1 || slice.len() > 5 {
        return (slice, init_right, init_inv);
    }

    let mut best_left = slice.clone();
    let mut best_right = init_right;
    let mut best_inv = init_inv;
    let mut perm = slice;

    fn search<'a, F>(
        start: usize,
        perm: &mut Vec<&'a BridgedDesignItem>,
        best_left: &mut Vec<&'a BridgedDesignItem>,
        best_right: &mut Vec<String>,
        best_inv: &mut usize,
        eval: &F,
    ) where
        F: Fn(&[&'a BridgedDesignItem]) -> (Vec<String>, usize),
    {
        if start >= perm.len() {
            let (r, inv) = eval(perm);
            if inv < *best_inv {
                *best_inv = inv;
                *best_left = perm.clone();
                *best_right = r;
            }
            return;
        }
        for i in start..perm.len() {
            perm.swap(start, i);
            search(start + 1, perm, best_left, best_right, best_inv, eval);
            perm.swap(start, i);
            if *best_inv == 0 {
                return;
            }
        }
    }

    search(
        0,
        &mut perm,
        &mut best_left,
        &mut best_right,
        &mut best_inv,
        &build_right_for,
    );

    (best_left, best_right, best_inv)
}

/// 根据左列顺序对右列元素做局部相邻交换，最小化边反转（交叉）对数，返回最终逆序交叉数。
fn optimize_bipartite_right_order(
    right_el_ids: &mut [String],
    slice: &[&BridgedDesignItem],
    raw_pairs: &[(usize, usize)],
) -> usize {
    let mut sum_l = vec![0usize; right_el_ids.len()];
    let mut cnt_l = vec![0usize; right_el_ids.len()];
    for &(li, ri) in raw_pairs {
        sum_l[ri] += li;
        cnt_l[ri] += 1;
    }

    let mut indices: Vec<usize> = (0..right_el_ids.len()).collect();
    indices.sort_by(|&a, &b| {
        let ba = if cnt_l[a] == 0 {
            usize::MAX
        } else {
            (sum_l[a] * 100) / cnt_l[a]
        };
        let bb = if cnt_l[b] == 0 {
            usize::MAX
        } else {
            (sum_l[b] * 100) / cnt_l[b]
        };
        ba.cmp(&bb).then_with(|| a.cmp(&b))
    });

    let orig = right_el_ids.to_vec();
    for (new_pos, &old_idx) in indices.iter().enumerate() {
        right_el_ids[new_pos] = orig[old_idx].clone();
    }

    let pos_map = |ids: &[String]| -> HashMap<String, usize> {
        ids.iter()
            .enumerate()
            .map(|(i, id)| (id.clone(), i))
            .collect()
    };
    let count_inv = |ids: &[String]| -> usize {
        let pmap = pos_map(ids);
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for (li, item) in slice.iter().enumerate() {
            for rid in &item.reversed_ids {
                if let Some(&ri) = pmap.get(rid) {
                    edges.push((li, ri));
                }
            }
        }
        let mut inv = 0usize;
        for i in 0..edges.len() {
            for j in (i + 1)..edges.len() {
                let (l1, r1) = edges[i];
                let (l2, r2) = edges[j];
                if (l1 < l2 && r1 > r2) || (l1 > l2 && r1 < r2) {
                    inv += 1;
                }
            }
        }
        inv
    };

    let mut cur_inv = count_inv(right_el_ids);
    if cur_inv == 0 {
        return 0;
    }
    for _ in 0..right_el_ids.len() {
        let mut improved = false;
        for i in 0..(right_el_ids.len() - 1) {
            right_el_ids.swap(i, i + 1);
            let next_inv = count_inv(right_el_ids);
            if next_inv < cur_inv {
                cur_inv = next_inv;
                improved = true;
            } else {
                right_el_ids.swap(i, i + 1);
            }
        }
        if !improved || cur_inv == 0 {
            break;
        }
    }
    cur_inv
}

// ============================================================================
// 第 2 类图：L1_全部待开发设计缺口清单图（4 列 × 2 行宽松网格）
// ============================================================================

fn build_unimplemented_overview_diagrams(
    doc: &mut ProjectDocument,
    gap_pkg_id: &str,
    gap: &ArchitectureGapReport,
) -> Vec<String> {
    if gap.unimplemented_designs.is_empty() {
        return Vec::new();
    }

    let chunks: Vec<&[_]> = gap.unimplemented_designs.chunks(8).collect();
    let total_slices = chunks.len();
    let mut created_ids = Vec::with_capacity(total_slices);

    for (s_idx, chunk) in chunks.into_iter().enumerate() {
        let suffix = if total_slices > 1 {
            format!(" (分片{})", s_idx + 1)
        } else {
            String::new()
        };
        let title = format!("L1_全部待开发设计缺口清单图{suffix}");
        let diag_id = doc.allocate_id("diag");
        let mut diag = DiagramDocument::empty(
            &diag_id,
            DiagramKind::Class,
            title.clone(),
            DiagramLevel::L1,
        );
        diag.logical_name = Some(title);
        diag.owner_package_id = Some(gap_pkg_id.to_string());
        diag.agent_added = false;

        let sizes: Vec<(f64, f64)> = chunk
            .iter()
            .map(|u| estimate_gap_node_size(doc, &u.design_element_id, DiagramKind::Class, 220.0))
            .collect();

        let mut col_max_w = [0.0_f64; 4];
        let mut row_max_h = [0.0_f64; 2];
        for (i, &(w, h)) in sizes.iter().enumerate() {
            let col = i % 4;
            let row = i / 4;
            col_max_w[col] = col_max_w[col].max(w);
            row_max_h[row] = row_max_h[row].max(h);
        }

        let mut col_centers = [0.0_f64; 4];
        col_centers[0] = 220.0_f64.max(80.0 + col_max_w[0] / 2.0);
        for c in 1..4 {
            let min_needed =
                col_centers[c - 1] + col_max_w[c - 1] / 2.0 + col_max_w[c] / 2.0 + 48.0;
            col_centers[c] = (col_centers[c - 1] + 340.0).max(min_needed);
        }

        let row_y = [100.0_f64, 100.0 + row_max_h[0] + 64.0];

        for (i, item) in chunk.iter().enumerate() {
            let col = i % 4;
            let row = i / 4;
            let (w, h) = sizes[i];
            let x = col_centers[col] - w / 2.0;
            let y = row_y[row];

            let el_kind = doc.elements[&item.design_element_id].kind;
            let nid = doc.allocate_id("node");
            let mut np = NodePresentation::for_element(
                &nid,
                &item.design_element_id,
                semantic_kind_to_node_type(el_kind),
                x,
                y,
            );
            np.w = w;
            np.h = h;
            np.view = NodeViewOptions {
                hide_private: true,
                ..Default::default()
            };
            diag.nodes.push(np);
        }

        doc.diagrams.insert(diag_id.clone(), diag);
        created_ids.push(diag_id);
    }

    created_ids
}

// ============================================================================
// 第 3 类图：L0_设计与代码全景对照图（按业务板块同行 1:1 水平直连对照）
// ============================================================================

fn build_l0_panorama_diagram(
    doc: &mut ProjectDocument,
    gap_pkg_id: &str,
    plan: &SectorClusterPlan,
    l1_diags_by_sector: &HashMap<String, Vec<String>>,
    unimpl_diag_ids: &[String],
) -> String {
    let l0_id = doc.allocate_id("diag");
    let mut diag = DiagramDocument::empty(
        &l0_id,
        DiagramKind::Component,
        "L0_设计与代码全景对照图",
        DiagramLevel::L0,
    );
    diag.logical_name = Some("L0 设计与代码全景对照图".to_string());
    diag.owner_package_id = Some(gap_pkg_id.to_string());
    diag.agent_added = false;

    // 1. 顶部清晰导览行（Text 节点，均标 gap_summary_node = true, agent_added = false）
    let legend_eid = create_gap_annotation_node(
        doc,
        gap_pkg_id,
        SemanticKind::Text,
        "图例：实线绿框 = 设计已落地  |  琥珀框 = 接口或表字段有差异  |  蓝灰虚线 = 有设计无代码(待开发)  |  橙色虚线 = 代码多出的独立包",
        "legend_bar",
    );
    let legend_nid = doc.allocate_id("node");
    let mut legend_np =
        NodePresentation::for_element(&legend_nid, &legend_eid, "text", 80.0, 20.0);
    legend_np.w = 960.0;
    legend_np.h = 34.0;
    diag.nodes.push(legend_np);

    let left_hdr_eid = create_gap_annotation_node(
        doc,
        gap_pkg_id,
        SemanticKind::Text,
        "【左：正向业务设计模块 (To-Be)】",
        "col_header_left",
    );
    let left_hdr_nid = doc.allocate_id("node");
    let mut left_hdr_np =
        NodePresentation::for_element(&left_hdr_nid, &left_hdr_eid, "text", 80.0, 66.0);
    left_hdr_np.w = 360.0;
    left_hdr_np.h = 28.0;
    diag.nodes.push(left_hdr_np);

    let right_hdr_eid = create_gap_annotation_node(
        doc,
        gap_pkg_id,
        SemanticKind::Text,
        "【右：对应后端源码模块 (As-Is)】",
        "col_header_right",
    );
    let right_hdr_nid = doc.allocate_id("node");
    let mut right_hdr_np =
        NodePresentation::for_element(&right_hdr_nid, &right_hdr_eid, "text", 580.0, 66.0);
    right_hdr_np.w = 400.0;
    right_hdr_np.h = 28.0;
    diag.nodes.push(right_hdr_np);

    // 预索引 90_code_reality 中各子域首张逆向类图 ID
    let code_l1_target_by_sub = index_first_reversed_class_diagram_by_subdomain(doc);

    // 2. 上半区：各业务板块同行 1:1 对齐（row = 0..M, y = 110 + row * 112）
    for (row, sector) in plan.sectors.iter().enumerate() {
        let y = 110.0 + (row as f64) * 112.0;

        let left_title = format!(
            "{}（设计 {}：已实现 {} · 待开发 {}）",
            sector.display_name,
            sector.total_codable,
            sector.realized_count,
            sector.unimplemented_count
        );
        let left_role = if sector.unimplemented_count > 0 {
            "drift_or_partial"
        } else {
            "aligned"
        };
        let left_el_id = create_gap_summary_component(
            doc,
            gap_pkg_id,
            &left_title,
            left_role,
            sector.primary_subdomain.as_deref(),
            None,
            Some(&sector.sector_key),
        );

        // 将该板块对应的所有 L1_<板块>_设计代码对照图（含全部片）挂为它的下钻子图
        if let Some(child_diags) = l1_diags_by_sector.get(&sector.sector_key) {
            for did in child_diags {
                if let Some(child) = doc.diagrams.get_mut(did) {
                    child.parent_diagram_id = Some(l0_id.clone());
                    child.owner_element_id = Some(left_el_id.clone());
                }
            }
        }

        let left_nid = doc.allocate_id("node");
        let mut left_np =
            NodePresentation::for_element(&left_nid, &left_el_id, "component", 80.0, y);
        left_np.w = 360.0;
        left_np.h = 80.0;
        left_np.view = NodeViewOptions {
            show_attributes: false,
            show_operations: false,
            ..Default::default()
        };
        diag.nodes.push(left_np);

        // 右卡：独占归属的后端源码域（仅当本板块有对应后端源码子域时绘制）
        if let Some(primary_sub) = sector.primary_subdomain.as_deref() {
            let (sub_summary, rev_total, rev_aligned) = if !sector.owned_subdomains.is_empty() {
                let total: usize = sector.owned_subdomains.iter().map(|s| s.total_core).sum();
                let aligned: usize = sector.owned_subdomains.iter().map(|s| s.aligned_core).sum();
                let names: Vec<&str> = sector
                    .owned_subdomains
                    .iter()
                    .take(3)
                    .map(|s| s.subdomain.as_str())
                    .collect();
                let summary = if sector.owned_subdomains.len() > 3 {
                    format!("{} 等 {}", names.join(" / "), sector.owned_subdomains.len())
                } else {
                    names.join(" / ")
                };
                (summary, total, aligned)
            } else {
                (primary_sub.to_string(), sector.realized_count, sector.realized_count)
            };
            let rev_internal = rev_total.saturating_sub(rev_aligned);
            let right_title = format!(
                "后端源码：{sub_summary} 域（{rev_total} 类表：{rev_aligned} 对齐设计 · {rev_internal} 内部细化）"
            );
            let target_diag = code_l1_target_by_sub.get(primary_sub).map(String::as_str);

            let right_el_id = create_gap_summary_component(
                doc,
                gap_pkg_id,
                &right_title,
                "aligned_code_pkg",
                Some(primary_sub),
                target_diag,
                None,
            );
            let right_nid = doc.allocate_id("node");
            let mut right_np =
                NodePresentation::for_element(&right_nid, &right_el_id, "component", 580.0, y);
            right_np.w = 400.0;
            right_np.h = 80.0;
            right_np.view = NodeViewOptions {
                show_attributes: false,
                show_operations: false,
                ..Default::default()
            };
            diag.nodes.push(right_np);

            // 水平直连边：(440, y + 40) -> (580, y + 40)，绝对 0 交叉
            let edge_label = if sector.drift_count > 0 {
                format!("对齐 {} · 差异 {}", sector.realized_count, sector.drift_count)
            } else {
                format!("对齐 {}", sector.realized_count)
            };
            let eid = doc.allocate_id("edge");
            diag.edges.push(EdgePresentation {
                id: eid,
                relation_id: None,
                kind: RelationKind::Realization,
                source_node_id: left_nid,
                target_node_id: right_nid,
                label: edge_label,
                style: EdgeRouteStyle::Orthogonal,
                waypoints: vec![
                    Point2D {
                        x: 440.0,
                        y: y + 40.0,
                    },
                    Point2D {
                        x: 580.0,
                        y: y + 40.0,
                    },
                ],
                y_offset: None,
                source_label: None,
                target_label: None,
                source_handle: Some("right-2".to_string()),
                target_handle: Some("left-2".to_string()),
            });
        }
    }

    // 挂接全局未实现清单图到 L0（保持树层级一致）
    for did in unimpl_diag_ids {
        if let Some(child) = doc.diagrams.get_mut(did) {
            child.parent_diagram_id = Some(l0_id.clone());
        }
    }

    // 3. 下半区：纯独立未立项后端代码包（左列 Note 说明 + 右列 SystemBoundary 内 2 列网格）
    if !plan.independent_subdomains.is_empty() {
        let top_end_y = if plan.sectors.is_empty() {
            110.0
        } else {
            110.0 + ((plan.sectors.len() - 1) as f64) * 112.0 + 80.0
        };
        let bottom_y = top_end_y + 44.0;

        // 左侧说明 Note
        let note_eid = create_gap_annotation_node(
            doc,
            gap_pkg_id,
            SemanticKind::Note,
            "左侧无对应正向设计模块\n\n右侧这些后端源码包尚未在需求与正向设计中立项；选中右侧卡片可查看源码类图，或直接纳管进正向设计。",
            "shadow_note",
        );
        let note_nid = doc.allocate_id("node");
        let mut note_np =
            NodePresentation::for_element(&note_nid, &note_eid, "note", 80.0, bottom_y);
        note_np.w = 360.0;
        note_np.h = 110.0;
        diag.nodes.push(note_np);

        // 右侧 SystemBoundary 容器
        let b_eid = doc.allocate_id("el");
        let mut b_el = SemanticElement::minimal(
            &b_eid,
            SemanticKind::SystemBoundary,
            "代码多出的独立模块（当前设计未覆盖）",
        );
        b_el.logical_name = Some("代码多出的独立模块（当前设计未覆盖）".to_string());
        b_el.package_id = Some(gap_pkg_id.to_string());
        b_el.origin = Some(ModelLayer::Design);
        b_el.agent_added = false;
        b_el.tags
            .insert("gap_summary_node".to_string(), "true".to_string());
        b_el.tags
            .insert("gap_role".to_string(), "shadow_boundary".to_string());
        doc.elements.insert(b_eid.clone(), b_el);

        let boundary_nid = doc.allocate_id("node");
        let count = plan.independent_subdomains.len();
        let grid_rows = count.div_ceil(2);
        let card_w = 196.0_f64;
        let card_h = 64.0_f64;
        let col_gap = 16.0_f64;
        let row_gap = 16.0_f64;
        let boundary_w = 440.0_f64;
        let boundary_x = 560.0_f64;
        let boundary_h =
            48.0 + (grid_rows as f64) * card_h + (grid_rows.saturating_sub(1) as f64) * row_gap + 16.0;

        let mut b_np = NodePresentation::for_element(
            &boundary_nid,
            &b_eid,
            "system_boundary",
            boundary_x,
            bottom_y,
        );
        b_np.w = boundary_w;
        b_np.h = boundary_h;
        diag.nodes.push(b_np);

        for (idx, sub) in plan.independent_subdomains.iter().enumerate() {
            let r = idx / 2;
            let c = idx % 2;
            let cx = boundary_x + 16.0 + (c as f64) * (card_w + col_gap);
            let cy = bottom_y + 48.0 + (r as f64) * (card_h + row_gap);
            let short_zh = sub.logical_name.trim_end_matches('域');
            let title = format!("{short_zh} {} ({})", sub.subdomain, sub.total_core);
            let target_diag = code_l1_target_by_sub
                .get(sub.subdomain.as_str())
                .map(String::as_str);

            let card_eid = create_gap_summary_component(
                doc,
                gap_pkg_id,
                &title,
                "shadow_hub",
                Some(&sub.subdomain),
                target_diag,
                None,
            );
            let card_nid = doc.allocate_id("node");
            let mut card_np =
                NodePresentation::for_element(&card_nid, &card_eid, "component", cx, cy);
            card_np.w = card_w;
            card_np.h = card_h;
            card_np.parent_node_id = Some(boundary_nid.clone());
            card_np.view = NodeViewOptions {
                show_attributes: false,
                show_operations: false,
                ..Default::default()
            };
            diag.nodes.push(card_np);
        }
    }

    doc.diagrams.insert(l0_id.clone(), diag);
    l0_id
}

fn create_gap_annotation_node(
    doc: &mut ProjectDocument,
    gap_pkg_id: &str,
    kind: SemanticKind,
    text: &str,
    gap_role: &str,
) -> String {
    let eid = doc.allocate_id("el");
    let first_line = text.lines().next().unwrap_or(text);
    let mut el = SemanticElement::minimal(&eid, kind, first_line);
    el.logical_name = Some(first_line.to_string());
    el.description = text.to_string();
    el.package_id = Some(gap_pkg_id.to_string());
    el.origin = Some(ModelLayer::Design);
    el.agent_added = false;
    el.tags
        .insert("gap_summary_node".to_string(), "true".to_string());
    el.tags.insert("gap_role".to_string(), gap_role.to_string());
    doc.elements.insert(eid.clone(), el);
    eid
}

fn create_gap_summary_component(
    doc: &mut ProjectDocument,
    gap_pkg_id: &str,
    name: &str,
    gap_role: &str,
    subdomain: Option<&str>,
    target_diagram_id: Option<&str>,
    source_package_id: Option<&str>,
) -> String {
    let eid = doc.allocate_id("el");
    let mut el = SemanticElement::minimal(&eid, SemanticKind::Component, name);
    el.logical_name = Some(name.to_string());
    el.package_id = Some(gap_pkg_id.to_string());
    el.origin = Some(ModelLayer::Design);
    el.agent_added = false;
    el.tags
        .insert("gap_summary_node".to_string(), "true".to_string());
    el.tags.insert("gap_role".to_string(), gap_role.to_string());
    if let Some(sub) = subdomain {
        el.tags.insert("subdomain".to_string(), sub.to_string());
    }
    if let Some(tdid) = target_diagram_id {
        el.tags
            .insert("target_diagram_id".to_string(), tdid.to_string());
    }
    if let Some(spid) = source_package_id {
        el.tags
            .insert("source_package_id".to_string(), spid.to_string());
    }
    doc.elements.insert(eid.clone(), el);
    eid
}

fn extract_reversed_subdomain(
    rev: &SemanticElement,
    pkg_map: &HashMap<&str, &PackageNode>,
) -> String {
    rev.tags
        .get("domain")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            rev.package_id
                .as_deref()
                .and_then(|pid| pkg_map.get(pid))
                .map(|p| p.name.clone())
        })
        .unwrap_or_else(|| "core".to_string())
}

fn index_first_reversed_class_diagram_by_subdomain(
    doc: &ProjectDocument,
) -> HashMap<String, String> {
    let pkg_map: HashMap<&str, &PackageNode> =
        doc.packages.iter().map(|p| (p.id.as_str(), p)).collect();

    let mut candidates: BTreeMap<String, Vec<(usize, usize, String, String)>> = BTreeMap::new();
    for diag in doc.diagrams.values() {
        if !matches!(
            diag.kind,
            DiagramKind::Class | DiagramKind::EntityRelationship
        ) || diag.level != DiagramLevel::L1
        {
            continue;
        }
        let Some(pkg) = diag
            .owner_package_id
            .as_deref()
            .and_then(|pid| pkg_map.get(pid).copied())
        else {
            continue;
        };
        if !is_reversed_package(doc, pkg) {
            continue;
        }
        let kind_rank = if diag.kind == DiagramKind::Class {
            0
        } else {
            1
        };
        let slice_num = extract_slice_number(&diag.name);
        candidates.entry(pkg.name.clone()).or_default().push((
            kind_rank,
            slice_num,
            diag.name.clone(),
            diag.id.clone(),
        ));
    }

    let mut first_map = HashMap::new();
    for (sub, mut list) in candidates {
        list.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
        });
        if let Some((_, _, _, id)) = list.into_iter().next() {
            first_map.insert(sub, id);
        }
    }
    first_map
}

fn extract_slice_number(name: &str) -> usize {
    if let Some(pos) = name.rfind("(分片") {
        let rest = &name[pos + "(分片".len()..];
        if let Some(end) = rest.find(')') {
            if let Ok(n) = rest[..end].trim().parse::<usize>() {
                return n;
            }
        }
    }
    0
}

// ============================================================================
// 共享几何工具：节点尺寸估算 & 正交无穿模走廊路由
// ============================================================================

fn estimate_gap_node_size(
    doc: &ProjectDocument,
    element_id: &str,
    diag_kind: DiagramKind,
    min_w: f64,
) -> (f64, f64) {
    let el = doc.elements.get(element_id);
    let mut stub = NodePresentation::for_element(
        "__stub__",
        element_id,
        el.map(|e| semantic_kind_to_node_type(e.kind))
            .unwrap_or("class"),
        0.0,
        0.0,
    );
    stub.view = NodeViewOptions {
        hide_private: true,
        ..Default::default()
    };
    let (w, h) = estimate_node_size(el, &stub, diag_kind);
    (w.max(min_w), h)
}

struct BipartiteEdgeSpec {
    source_node_id: String,
    target_node_id: String,
    start: Point2D,
    end: Point2D,
    label: String,
}

/// 为左右双列连接生成中间走廊单折正交路径，并通过成对轨道交换消除可避免的轨道交叉。
fn route_bipartite_orthogonal_edges(
    edges: &[BipartiteEdgeSpec],
    corridor_min_x: f64,
    corridor_max_x: f64,
    track_step: f64,
) -> Vec<Vec<Point2D>> {
    if edges.is_empty() {
        return Vec::new();
    }

    let mut bend_indices: Vec<usize> = Vec::new();
    let mut result: Vec<Vec<Point2D>> = Vec::with_capacity(edges.len());

    for (idx, edge) in edges.iter().enumerate() {
        if (edge.start.y - edge.end.y).abs() < 1.0 {
            result.push(vec![edge.start, edge.end]);
        } else {
            bend_indices.push(idx);
            result.push(Vec::new());
        }
    }

    if bend_indices.is_empty() {
        return result;
    }

    bend_indices.sort_by(|&a, &b| {
        let ea = &edges[a];
        let eb = &edges[b];
        ea.start
            .y
            .total_cmp(&eb.start.y)
            .then_with(|| {
                (eb.end.y - eb.start.y)
                    .abs()
                    .total_cmp(&(ea.end.y - ea.start.y).abs())
            })
            .then_with(|| a.cmp(&b))
    });

    let avail_w = (corridor_max_x - corridor_min_x).max(20.0);
    let needed_w = (bend_indices.len().saturating_sub(1) as f64) * track_step;
    let (start_x, step_x) = if needed_w <= avail_w {
        let center_offset = (avail_w - needed_w) / 2.0;
        (corridor_min_x + center_offset, track_step)
    } else {
        (
            corridor_min_x,
            avail_w / (bend_indices.len().saturating_sub(1).max(1) as f64),
        )
    };

    let mut track_xs: Vec<f64> = vec![0.0; edges.len()];
    for (pos, &eidx) in bend_indices.iter().enumerate() {
        track_xs[eidx] = start_x + (pos as f64) * step_x;
    }

    let make_poly = |e: &BipartiteEdgeSpec, mid_x: f64| -> [Point2D; 4] {
        [
            e.start,
            Point2D {
                x: mid_x,
                y: e.start.y,
            },
            Point2D {
                x: mid_x,
                y: e.end.y,
            },
            e.end,
        ]
    };

    let total_crossings = |tx: &[f64]| -> usize {
        let mut all_polys: Vec<Vec<Point2D>> = Vec::with_capacity(edges.len());
        for (idx, e) in edges.iter().enumerate() {
            if (e.start.y - e.end.y).abs() < 1.0 {
                all_polys.push(vec![e.start, e.end]);
            } else {
                all_polys.push(make_poly(e, tx[idx]).to_vec());
            }
        }
        let mut cross = 0usize;
        for i in 0..all_polys.len() {
            for j in (i + 1)..all_polys.len() {
                for wa in all_polys[i].windows(2) {
                    for wb in all_polys[j].windows(2) {
                        if segments_strictly_cross(wa[0], wa[1], wb[0], wb[1]) {
                            cross += 1;
                        }
                    }
                }
            }
        }
        cross
    };

    let mut cur_cross = total_crossings(&track_xs);
    if cur_cross > 0 && bend_indices.len() > 1 {
        for _ in 0..4 {
            let mut improved = false;
            for i in 0..bend_indices.len() {
                for j in (i + 1)..bend_indices.len() {
                    let a = bend_indices[i];
                    let b = bend_indices[j];
                    track_xs.swap(a, b);
                    let next_cross = total_crossings(&track_xs);
                    if next_cross < cur_cross {
                        cur_cross = next_cross;
                        improved = true;
                    } else {
                        track_xs.swap(a, b);
                    }
                }
            }
            if !improved || cur_cross == 0 {
                break;
            }
        }
    }

    for &idx in &bend_indices {
        result[idx] = make_poly(&edges[idx], track_xs[idx]).to_vec();
    }

    result
}

fn segments_strictly_cross(a0: Point2D, a1: Point2D, b0: Point2D, b1: Point2D) -> bool {
    let d1x = a1.x - a0.x;
    let d1y = a1.y - a0.y;
    let d2x = b1.x - b0.x;
    let d2y = b1.y - b0.y;
    let len_a = (d1x * d1x + d1y * d1y).sqrt();
    let len_b = (d2x * d2x + d2y * d2y).sqrt();
    if len_a < 2.0 || len_b < 2.0 {
        return false;
    }
    let denom = d1x * d2y - d1y * d2x;
    if denom.abs() < 1e-6 * len_a * len_b {
        return false;
    }
    let dx = b0.x - a0.x;
    let dy = b0.y - a0.y;
    let t = (dx * d2y - dy * d2x) / denom;
    let u = (dx * d1y - dy * d1x) / denom;
    t * len_a > 1.0 && (1.0 - t) * len_a > 1.0 && u * len_b > 1.0 && (1.0 - u) * len_b > 1.0
}
