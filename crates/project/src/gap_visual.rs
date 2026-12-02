//! 正逆向双空间可视化差距图引擎（`80_gap_views`）。
//!
//! 负责从 [`ProjectDocument`] 的 `Design` 层与 `Reversed` 层（`90_code_reality`）自动生成三类零重叠、零穿模、
//! 严控交叉的可视化差距图：
//! 1. `L0_设计与代码全景对照图`（三列宏观导航全景：`Design` 模块 ➔ 已对接代码子域 | 未纳管野生代码边界）；
//! 2. `L1_<领域>_设计与代码对照图`（左右配对双列无交叉正交对照图）；
//! 3. `L1_待编码设计缺口总览图`（4 列 × 2 行宽松网格待实现蓝图）。

use std::collections::{BTreeMap, HashMap, HashSet};

use astahrust_diagram::{audit_diagram_geometry, estimate_node_size};
use astahrust_model::{
    ArchitectureGapReport, DiagramDocument, DiagramKind, DiagramLevel, EdgePresentation,
    EdgeRouteStyle, ModelLayer, NodePresentation, NodeViewOptions, PackageNode, Point2D,
    ProjectDocument, RelationKind, SemanticElement, SemanticKind,
};

use crate::gap_analysis::{
    compute_architecture_gap, has_reversed_layer, is_design_codable_kind, is_gap_summary_node,
    is_reversed_element, is_reversed_package,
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

/// 幂等重建 `80_gap_views` 下的全套双空间可视化差距图。
///
/// 返回本次新建的所有差距图 ID 列表（`L0` 图 + 各类 `L1` 图）。
/// 若文档不含逆向代码层（`!has_reversed_layer(doc)`），仅清理旧差距视图后返回空列表。
pub fn rebuild_gap_visual_diagrams(doc: &mut ProjectDocument) -> Vec<String> {
    prune_gap_visual_diagrams(doc);

    if !has_reversed_layer(doc) {
        return Vec::new();
    }

    // 在插入汇总导航节点之前计算纯净的架构差距报告
    let gap = compute_architecture_gap(doc);

    // 将 `80_gap_views` 插入到最后一个正向设计包之后、`90_code_reality` 之前
    let gap_pkg_id = insert_gap_views_package(doc);

    // 收集各正向包的已桥接元素及总可编码数量
    let pkg_data = collect_design_package_stats(doc);

    // 1. 生成第 1 类图：L1_<领域>_设计与代码对照图（左右配对双列无交叉布局）
    let mut created_diagram_ids = Vec::new();
    let mut l1_comp_diags_by_pkg: HashMap<String, Vec<String>> = HashMap::new();
    for stat in &pkg_data {
        if stat.bridged_items.is_empty() {
            continue;
        }
        let ids = build_paired_comparison_diagrams(doc, &gap_pkg_id, stat);
        created_diagram_ids.extend(ids.iter().cloned());
        l1_comp_diags_by_pkg.insert(stat.pkg_key.clone(), ids);
    }

    // 2. 生成第 2 类图：L1_待编码设计缺口总览图（宽松网格蓝图）
    let unimpl_diag_ids = build_unimplemented_overview_diagrams(doc, &gap_pkg_id, &gap);
    created_diagram_ids.extend(unimpl_diag_ids.iter().cloned());

    // 3. 生成第 3 类图：L0_设计与代码全景对照图，并将 L1 图挂载至对应汇总卡片下钻链
    let l0_id = build_l0_panorama_diagram(
        doc,
        &gap_pkg_id,
        &gap,
        &pkg_data,
        &l1_comp_diags_by_pkg,
        &unimpl_diag_ids,
    );

    let mut all_ids = Vec::with_capacity(1 + created_diagram_ids.len());
    all_ids.push(l0_id);
    all_ids.extend(created_diagram_ids);

    // 几何自检（仅在调试/测试断言触发，保证全量生成图满足零重叠、零穿模、交叉 <= 2）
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

    // 定位第一个逆向包（如 90_code_reality）的位置，确保插入到其之前且紧随前置正向包之后
    let insert_idx = doc
        .packages
        .iter()
        .position(|p| p.name == "90_code_reality" || is_reversed_package(doc, p))
        .unwrap_or(doc.packages.len());
    doc.packages.insert(insert_idx, pkg);
    gap_pkg_id
}

struct BridgedDesignItem {
    design_id: String,
    reversed_ids: Vec<String>,
}

struct DesignPackageStat {
    pkg_key: String,
    pkg_display_name: String,
    total_codable: usize,
    bridged_items: Vec<BridgedDesignItem>,
}

fn collect_design_package_stats(doc: &ProjectDocument) -> Vec<DesignPackageStat> {
    let pkg_map: HashMap<&str, &PackageNode> =
        doc.packages.iter().map(|p| (p.id.as_str(), p)).collect();

    let mut total_by_pkg: HashMap<String, usize> = HashMap::new();
    let mut bridged_by_pkg: HashMap<String, Vec<BridgedDesignItem>> = HashMap::new();

    for el in doc.elements.values() {
        if is_reversed_element(doc, el)
            || is_gap_summary_node(el)
            || !is_design_codable_kind(el.kind)
        {
            continue;
        }
        let pkg_key = el
            .package_id
            .as_deref()
            .filter(|pid| pkg_map.contains_key(*pid))
            .unwrap_or("__unassigned__")
            .to_string();

        *total_by_pkg.entry(pkg_key.clone()).or_insert(0) += 1;

        let mut valid_rev_ids: Vec<String> = Vec::new();
        let mut seen_rev: HashSet<String> = HashSet::new();
        for rid in &el.realized_by_ids {
            if let Some(rev) = doc.elements.get(rid) {
                if is_reversed_element(doc, rev) && seen_rev.insert(rid.clone()) {
                    valid_rev_ids.push(rid.clone());
                }
            }
        }
        if !valid_rev_ids.is_empty() {
            bridged_by_pkg
                .entry(pkg_key)
                .or_default()
                .push(BridgedDesignItem {
                    design_id: el.id.clone(),
                    reversed_ids: valid_rev_ids,
                });
        }
    }

    let mut stats = Vec::new();
    let mut visited_keys = HashSet::new();

    for pkg in &doc.packages {
        if is_reversed_package(doc, pkg) || pkg.name == GAP_VIEWS_PACKAGE_NAME {
            continue;
        }
        let total = total_by_pkg.get(&pkg.id).copied().unwrap_or(0);
        if total == 0 {
            continue;
        }
        visited_keys.insert(pkg.id.clone());
        let label = pkg
            .logical_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&pkg.name)
            .to_string();
        let bridged_items = bridged_by_pkg.remove(&pkg.id).unwrap_or_default();
        stats.push(DesignPackageStat {
            pkg_key: pkg.id.clone(),
            pkg_display_name: label,
            total_codable: total,
            bridged_items,
        });
    }

    if let Some(unassigned_total) = total_by_pkg.get("__unassigned__").copied() {
        if unassigned_total > 0 && !visited_keys.contains("__unassigned__") {
            stats.push(DesignPackageStat {
                pkg_key: "__unassigned__".to_string(),
                pkg_display_name: "未分包设计".to_string(),
                total_codable: unassigned_total,
                bridged_items: bridged_by_pkg.remove("__unassigned__").unwrap_or_default(),
            });
        }
    }

    stats
}

// ============================================================================
// 第 1 类图：L1_<领域>_设计与代码对照图（左右配对双列无交叉布局）
// ============================================================================

fn build_paired_comparison_diagrams(
    doc: &mut ProjectDocument,
    gap_pkg_id: &str,
    stat: &DesignPackageStat,
) -> Vec<String> {
    // 0. 按共享逆向元素连通性重排设计元素，让映射到同一代码类的设计元素尽量同片且相邻
    let ordered_items = order_bridged_items_by_connectivity(&stat.bridged_items);

    // 贪心切分分片：每片最多 4 个正向元素，且总节点数尽量 <= 12
    let mut slices: Vec<Vec<&BridgedDesignItem>> = Vec::new();
    let mut cur_slice: Vec<&BridgedDesignItem> = Vec::new();
    let mut cur_rev_set: HashSet<&str> = HashSet::new();

    for item in ordered_items {
        let mut extra_revs = 0usize;
        for rid in &item.reversed_ids {
            if !cur_rev_set.contains(rid.as_str()) {
                extra_revs += 1;
            }
        }
        let projected_total = (cur_slice.len() + 1) + (cur_rev_set.len() + extra_revs);
        if !cur_slice.is_empty() && (cur_slice.len() >= 4 || projected_total > 12) {
            slices.push(cur_slice);
            cur_slice = Vec::new();
            cur_rev_set.clear();
        }
        cur_slice.push(item);
        for rid in &item.reversed_ids {
            cur_rev_set.insert(rid.as_str());
        }
    }
    if !cur_slice.is_empty() {
        slices.push(cur_slice);
    }

    // 预优化每片左右序列，若个别稠密跨连分片优化后仍存在 > 2 处交叉则继续拆分，确保数学上可控交叉 <= 2
    let mut final_slices: Vec<(Vec<&BridgedDesignItem>, Vec<String>)> = Vec::new();
    let mut pending_slices: std::collections::VecDeque<Vec<&BridgedDesignItem>> =
        slices.into_iter().collect();
    while let Some(slice) = pending_slices.pop_front() {
        let (opt_left, opt_right, inv) = optimize_slice_bipartite_order(slice);
        if inv > 2 && opt_left.len() > 1 {
            let mid = opt_left.len() / 2;
            let right_half = opt_left[mid..].to_vec();
            let left_half = opt_left[..mid].to_vec();
            pending_slices.push_front(right_half);
            pending_slices.push_front(left_half);
        } else {
            final_slices.push((opt_left, opt_right));
        }
    }

    let total_slices = final_slices.len();
    let mut created_ids = Vec::with_capacity(total_slices);

    for (s_idx, (slice, right_el_ids)) in final_slices.into_iter().enumerate() {
        let suffix = if total_slices > 1 {
            format!(" (分片{})", s_idx + 1)
        } else {
            String::new()
        };
        let title = format!("L1_{}_设计与代码对照图{suffix}", stat.pkg_display_name);
        let diag_id = doc.allocate_id("diag");
        let mut diag = DiagramDocument::empty(
            &diag_id,
            DiagramKind::Class,
            title.clone(),
            DiagramLevel::L1,
        );
        diag.logical_name = Some(title);
        diag.owner_package_id = Some(gap_pkg_id.to_string());
        diag.agent_added = true;

        let mut right_idx_by_id: HashMap<String, usize> = HashMap::new();
        for (idx, rid) in right_el_ids.iter().enumerate() {
            right_idx_by_id.insert(rid.clone(), idx);
        }

        // 2. 估算所有左右节点尺寸
        let left_sizes: Vec<(f64, f64)> = slice
            .iter()
            .map(|item| estimate_gap_node_size(doc, &item.design_id, DiagramKind::Class, 240.0))
            .collect();
        let right_sizes: Vec<(f64, f64)> = right_el_ids
            .iter()
            .map(|rid| estimate_gap_node_size(doc, rid, DiagramKind::Class, 240.0))
            .collect();

        let max_left_right = left_sizes
            .iter()
            .map(|(w, _)| 80.0 + *w)
            .fold(320.0_f64, f64::max);

        let edge_count: usize = slice.iter().map(|i| i.reversed_ids.len()).sum();
        let track_step = 18.0;
        let min_corridor_w = (edge_count as f64) * track_step + 72.0;
        let right_x = 640.0_f64.max(max_left_right + min_corridor_w);

        // 3. 双列纵向按水平带配对排布（严格保持优化后的 right_el_ids 相对顺序，最小间距 >= 40.0）
        const GAP_Y: f64 = 40.0;
        let mut left_coords: Vec<(f64, f64, f64, f64)> = Vec::with_capacity(slice.len());
        let mut right_placed: Vec<Option<(f64, f64, f64, f64)>> = vec![None; right_el_ids.len()];

        // 严格按 left 顺序与 right_el_ids 顺序递增分配 Y，避免打乱优化序引入额外交叉
        let mut left_cursor_y = 100.0_f64;
        let mut right_cursor_y = 100.0_f64;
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

        // 防御性兜底：任何尚未放置的右节点补齐到末尾
        for (ri, slot) in right_placed.iter_mut().enumerate() {
            if slot.is_none() {
                let (rw, rh) = right_sizes[ri];
                *slot = Some((right_x, right_cursor_y, rw, rh));
                right_cursor_y += rh + GAP_Y;
            }
        }

        // 4. 创建 NodePresentation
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

        // 5. 生成无交叉正交桥接边（利用纯净中走廊 + 轨道交叉交换最小化）
        let mut raw_edges: Vec<BipartiteEdgeSpec> = Vec::new();
        for (li, item) in slice.iter().enumerate() {
            let (lx, ly, lw, lh) = left_coords[li];
            let start = Point2D {
                x: lx + lw,
                y: ly + lh / 2.0,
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
                label: String::new(),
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
    let mut queue = std::collections::VecDeque::new();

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

/// 联合优化分片内左列顺序（最多 4! = 24 种排列）与右列顺序，返回交叉最少的 `(左列, 右列, 逆序交叉数)`。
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
    // 计算每个右节点对应的平均左索引（barycenter）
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

    // 局部相邻交换精调，消除残余逆序对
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
// 第 2 类图：L1_待编码设计缺口总览图（4 列 × 2 行宽松网格）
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
        let title = format!("L1_待编码设计缺口总览图{suffix}");
        let diag_id = doc.allocate_id("diag");
        let mut diag = DiagramDocument::empty(
            &diag_id,
            DiagramKind::Class,
            title.clone(),
            DiagramLevel::L1,
        );
        diag.logical_name = Some(title);
        diag.owner_package_id = Some(gap_pkg_id.to_string());
        diag.agent_added = true;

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

        // 列中心距至少 340.0，遇超宽表时自动外扩保留 48px 安全间隙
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
// 第 3 类图：L0_设计与代码全景对照图（三列宏观架构全景）
// ============================================================================

fn build_l0_panorama_diagram(
    doc: &mut ProjectDocument,
    gap_pkg_id: &str,
    gap: &ArchitectureGapReport,
    pkg_data: &[DesignPackageStat],
    l1_comp_diags_by_pkg: &HashMap<String, Vec<String>>,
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
    diag.agent_added = true;

    // 1. 选出左列最多 5 个已有落地元素的正向设计包（保留原有包顺序）
    let mut bridged_pkgs: Vec<&DesignPackageStat> = pkg_data
        .iter()
        .filter(|s| !s.bridged_items.is_empty())
        .collect();
    if bridged_pkgs.len() > 5 {
        let mut by_count: Vec<(usize, usize)> = bridged_pkgs
            .iter()
            .enumerate()
            .map(|(i, s)| (i, s.bridged_items.len()))
            .collect();
        by_count.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let keep: HashSet<usize> = by_count.into_iter().take(5).map(|(i, _)| i).collect();
        bridged_pkgs = bridged_pkgs
            .into_iter()
            .enumerate()
            .filter(|(i, _)| keep.contains(i))
            .map(|(_, s)| s)
            .collect();
    }

    // 2. 统计每个包 -> 逆向代码子域的映射权重，以及全量前 6 个最热代码子域
    let pkg_map: HashMap<&str, &PackageNode> =
        doc.packages.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut subdomain_total_refs: BTreeMap<String, usize> = BTreeMap::new();
    let mut pkg_to_sub_weights: HashMap<String, BTreeMap<String, usize>> = HashMap::new();

    for stat in &bridged_pkgs {
        let weights = pkg_to_sub_weights.entry(stat.pkg_key.clone()).or_default();
        for item in &stat.bridged_items {
            for rid in &item.reversed_ids {
                if let Some(rev) = doc.elements.get(rid) {
                    let sub = extract_reversed_subdomain(rev, &pkg_map);
                    *subdomain_total_refs.entry(sub.clone()).or_insert(0) += 1;
                    *weights.entry(sub).or_insert(0) += 1;
                }
            }
        }
    }

    let mut top_subdomains: Vec<(String, usize)> = subdomain_total_refs.into_iter().collect();
    top_subdomains.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_subdomains.truncate(6);

    let mut mid_subdomains: Vec<String> = top_subdomains.into_iter().map(|(s, _)| s).collect();

    // 3. 决定左列 ➔ 中列连线并重排中列顺序，确保交叉 <= 2
    let chosen_links =
        choose_low_crossing_links(&bridged_pkgs, &mut mid_subdomains, &pkg_to_sub_weights);

    // 4. 在 doc.elements 创建左列汇总组件，并关联 L1 子图
    let mut left_el_ids: Vec<String> = Vec::with_capacity(bridged_pkgs.len() + 1);
    for stat in &bridged_pkgs {
        let name = format!(
            "{} · 落地 {}/{}",
            stat.pkg_display_name,
            stat.bridged_items.len(),
            stat.total_codable
        );
        let el_id = create_gap_summary_component(
            doc,
            gap_pkg_id,
            &name,
            "design_module_hub",
            None,
            None,
            Some(&stat.pkg_key),
        );
        if let Some(child_diags) = l1_comp_diags_by_pkg.get(&stat.pkg_key) {
            for (idx, did) in child_diags.iter().enumerate() {
                if let Some(child) = doc.diagrams.get_mut(did) {
                    child.parent_diagram_id = Some(l0_id.clone());
                    if idx == 0 {
                        child.owner_element_id = Some(el_id.clone());
                    }
                }
            }
        }
        left_el_ids.push(el_id);
    }

    let unimpl_el_id = if !gap.unimplemented_designs.is_empty() {
        let name = format!("待编码设计缺口 ({} 项)", gap.unimplemented_designs.len());
        let el_id = create_gap_summary_component(
            doc,
            gap_pkg_id,
            &name,
            "unimplemented_hub",
            None,
            None,
            None,
        );
        for (idx, did) in unimpl_diag_ids.iter().enumerate() {
            if let Some(child) = doc.diagrams.get_mut(did) {
                child.parent_diagram_id = Some(l0_id.clone());
                if idx == 0 {
                    child.owner_element_id = Some(el_id.clone());
                }
            }
        }
        Some(el_id)
    } else {
        None
    };

    // 预索引 90_code_reality 中各子域首张类图 ID（不更改原有子域图表的任何父子指向）
    let code_l1_target_by_sub = index_first_reversed_class_diagram_by_subdomain(doc);

    // 5. 在 doc.elements 创建中列代码子域组件
    let mut mid_el_ids: Vec<String> = Vec::with_capacity(mid_subdomains.len());
    for sub in &mid_subdomains {
        let sub_zh = domain_logical_name(sub);
        let name = format!("{sub_zh} ({sub})");
        let target_diag = code_l1_target_by_sub.get(sub.as_str()).map(String::as_str);
        let el_id = create_gap_summary_component(
            doc,
            gap_pkg_id,
            &name,
            "code_subdomain_hub",
            Some(sub.as_str()),
            target_diag,
            None,
        );
        mid_el_ids.push(el_id);
    }

    // 6. 在 doc.elements 创建右列野生边界与 Top 6 野生子域组件
    let top_shadows: Vec<_> = gap.shadow_subdomains.iter().take(6).collect();
    let boundary_el_id = if !top_shadows.is_empty() {
        let eid = doc.allocate_id("el");
        let mut el =
            SemanticElement::minimal(&eid, SemanticKind::SystemBoundary, "未纳管野生代码域");
        el.logical_name = Some("未纳管野生代码域".to_string());
        el.package_id = Some(gap_pkg_id.to_string());
        el.origin = Some(ModelLayer::Design);
        el.agent_added = true;
        el.tags
            .insert("gap_summary_node".to_string(), "true".to_string());
        el.tags
            .insert("gap_role".to_string(), "shadow_boundary".to_string());
        doc.elements.insert(eid.clone(), el);
        Some(eid)
    } else {
        None
    };

    let mut shadow_el_ids: Vec<String> = Vec::with_capacity(top_shadows.len());
    for sub in &top_shadows {
        let name = format!("{} · 未纳管 {}", sub.logical_name, sub.shadow_count);
        let target_diag = code_l1_target_by_sub
            .get(sub.subdomain.as_str())
            .map(String::as_str);
        let el_id = create_gap_summary_component(
            doc,
            gap_pkg_id,
            &name,
            "shadow_hub",
            Some(&sub.subdomain),
            target_diag,
            None,
        );
        shadow_el_ids.push(el_id);
    }

    // 7. 估算三列全部节点尺寸并排布坐标（严格零重叠）
    let mut all_left_els: Vec<String> = left_el_ids.clone();
    if let Some(ref uid) = unimpl_el_id {
        all_left_els.push(uid.clone());
    }
    let left_sizes: Vec<(f64, f64)> = all_left_els
        .iter()
        .map(|eid| estimate_gap_node_size(doc, eid, DiagramKind::Component, 240.0))
        .collect();
    let mid_sizes: Vec<(f64, f64)> = mid_el_ids
        .iter()
        .map(|eid| estimate_gap_node_size(doc, eid, DiagramKind::Component, 240.0))
        .collect();
    let shadow_sizes: Vec<(f64, f64)> = shadow_el_ids
        .iter()
        .map(|eid| estimate_gap_node_size(doc, eid, DiagramKind::Component, 250.0))
        .collect();

    let max_left_right = left_sizes
        .iter()
        .map(|(w, _)| 80.0 + *w)
        .fold(320.0_f64, f64::max);
    let track_step = 16.0;
    let mid_col_x = 500.0_f64.max(max_left_right + (chosen_links.len() as f64) * track_step + 72.0);
    let max_mid_right = mid_sizes
        .iter()
        .map(|(w, _)| mid_col_x + *w)
        .fold(mid_col_x + 240.0, f64::max);
    let right_boundary_x = 920.0_f64.max(max_mid_right + 80.0);

    const COL_GAP_Y: f64 = 40.0;
    let mut left_coords = Vec::with_capacity(all_left_els.len());
    let mut cur_y = 100.0_f64;
    for (idx, &(w, h)) in left_sizes.iter().enumerate() {
        let extra = if unimpl_el_id.is_some() && idx + 1 == all_left_els.len() && idx > 0 {
            16.0
        } else {
            0.0
        };
        cur_y += extra;
        left_coords.push((80.0, cur_y, w, h));
        cur_y += h + COL_GAP_Y;
    }

    let mut mid_coords = Vec::with_capacity(mid_el_ids.len());
    cur_y = 100.0_f64;
    for &(w, h) in &mid_sizes {
        mid_coords.push((mid_col_x, cur_y, w, h));
        cur_y += h + COL_GAP_Y;
    }

    // 写入左列与中列 NodePresentation
    let mut left_node_ids = Vec::with_capacity(all_left_els.len());
    for (idx, eid) in all_left_els.iter().enumerate() {
        let (x, y, w, h) = left_coords[idx];
        let nid = doc.allocate_id("node");
        let mut np = NodePresentation::for_element(&nid, eid, "component", x, y);
        np.w = w;
        np.h = h;
        diag.nodes.push(np);
        left_node_ids.push(nid);
    }

    let mut mid_node_ids = Vec::with_capacity(mid_el_ids.len());
    for (idx, eid) in mid_el_ids.iter().enumerate() {
        let (x, y, w, h) = mid_coords[idx];
        let nid = doc.allocate_id("node");
        let mut np = NodePresentation::for_element(&nid, eid, "component", x, y);
        np.w = w;
        np.h = h;
        diag.nodes.push(np);
        mid_node_ids.push(nid);
    }

    // 写入右列 SystemBoundary 容器及其内部 Top 6 野生子域节点
    if let Some(ref b_eid) = boundary_el_id {
        let max_child_w = shadow_sizes
            .iter()
            .map(|(w, _)| *w)
            .fold(280.0_f64, f64::max);
        let boundary_w = 340.0_f64.max(max_child_w + 52.0);
        let boundary_nid = doc.allocate_id("node");
        let boundary_y = 76.0_f64;

        let mut child_cur_y = boundary_y + 54.0;
        let mut child_nodes = Vec::with_capacity(shadow_el_ids.len());
        for (idx, eid) in shadow_el_ids.iter().enumerate() {
            let (cw, ch) = shadow_sizes[idx];
            let cx = right_boundary_x + (boundary_w - cw) / 2.0;
            let nid = doc.allocate_id("node");
            let mut np = NodePresentation::for_element(&nid, eid, "component", cx, child_cur_y);
            np.w = cw;
            np.h = ch;
            np.parent_node_id = Some(boundary_nid.clone());
            child_nodes.push(np);
            child_cur_y += ch + 28.0;
        }
        let boundary_h = (child_cur_y - 28.0 + 24.0) - boundary_y;

        let mut b_np = NodePresentation::for_element(
            &boundary_nid,
            b_eid,
            "system_boundary",
            right_boundary_x,
            boundary_y,
        );
        b_np.w = boundary_w;
        b_np.h = boundary_h;
        diag.nodes.push(b_np);
        diag.nodes.extend(child_nodes);
    }

    // 8. 生成左列 ➔ 中列正交连接边（零穿模、交叉 <= 2）
    let mut raw_edges: Vec<BipartiteEdgeSpec> = Vec::with_capacity(chosen_links.len());
    for (li, mi) in chosen_links {
        let (lx, ly, lw, lh) = left_coords[li];
        let (mx, my, _mw, mh) = mid_coords[mi];
        raw_edges.push(BipartiteEdgeSpec {
            source_node_id: left_node_ids[li].clone(),
            target_node_id: mid_node_ids[mi].clone(),
            start: Point2D {
                x: lx + lw,
                y: ly + lh / 2.0,
            },
            end: Point2D {
                x: mx,
                y: my + mh / 2.0,
            },
        });
    }

    let routed = route_bipartite_orthogonal_edges(
        &raw_edges,
        max_left_right + 28.0,
        mid_col_x - 28.0,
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
            label: String::new(),
            style: EdgeRouteStyle::Orthogonal,
            waypoints,
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: Some("right-2".to_string()),
            target_handle: Some("left-2".to_string()),
        });
    }

    doc.diagrams.insert(l0_id.clone(), diag);
    l0_id
}

/// 在全排列空间内寻找交叉 `<= 2` 的左➔中边集合与最优中列节点顺序。
///
/// 优先尝试每个左列包连接 Top-2 主导代码子域；若找不到交叉 `<= 2` 的排列，
/// 自动退回每个左列包仅连 Top-1 主导代码子域（按排序规律必可达 `<= 2` 乃至 0 交叉）。
fn choose_low_crossing_links(
    bridged_pkgs: &[&DesignPackageStat],
    mid_subdomains: &mut Vec<String>,
    pkg_to_sub_weights: &HashMap<String, BTreeMap<String, usize>>,
) -> Vec<(usize, usize)> {
    let mid_set: HashSet<String> = mid_subdomains.iter().cloned().collect();

    let build_edges = |max_per_pkg: usize, order: &[String]| -> Vec<(usize, usize)> {
        let sub_to_idx: HashMap<&str, usize> = order
            .iter()
            .enumerate()
            .map(|(i, s)| (s.as_str(), i))
            .collect();
        let mut edges = Vec::new();
        for (li, stat) in bridged_pkgs.iter().enumerate() {
            let Some(weights) = pkg_to_sub_weights.get(&stat.pkg_key) else {
                continue;
            };
            let mut ranked: Vec<(&str, usize)> = weights
                .iter()
                .filter(|(s, _)| mid_set.contains(s.as_str()))
                .map(|(s, &w)| (s.as_str(), w))
                .collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            for (sub, _) in ranked.into_iter().take(max_per_pkg) {
                if let Some(&mi) = sub_to_idx.get(sub) {
                    edges.push((li, mi));
                }
            }
        }
        edges
    };

    for max_per_pkg in [2usize, 1usize] {
        let mut best_order = mid_subdomains.clone();
        let mut best_cross = usize::MAX;
        let mut perm = mid_subdomains.clone();

        // 中列节点最多 6 个，全排列最多 720 种，可直接求全局最优
        search_best_mid_permutation(0, &mut perm, &mut best_order, &mut best_cross, &|ord| {
            count_bipartite_crossings(&build_edges(max_per_pkg, ord))
        });

        if best_cross <= 2 || max_per_pkg == 1 {
            *mid_subdomains = best_order;
            return build_edges(max_per_pkg, mid_subdomains);
        }
    }

    Vec::new()
}

fn search_best_mid_permutation<F>(
    start: usize,
    perm: &mut [String],
    best_order: &mut Vec<String>,
    best_cross: &mut usize,
    eval: &F,
) where
    F: Fn(&[String]) -> usize,
{
    if start >= perm.len() {
        let c = eval(perm);
        if c < *best_cross {
            *best_cross = c;
            *best_order = perm.to_vec();
        }
        return;
    }
    for i in start..perm.len() {
        perm.swap(start, i);
        search_best_mid_permutation(start + 1, perm, best_order, best_cross, eval);
        perm.swap(start, i);
        if *best_cross == 0 {
            return;
        }
    }
}

fn count_bipartite_crossings(edges: &[(usize, usize)]) -> usize {
    let mut count = 0usize;
    for i in 0..edges.len() {
        for j in (i + 1)..edges.len() {
            let (l1, m1) = edges[i];
            let (l2, m2) = edges[j];
            if (l1 < l2 && m1 > m2) || (l1 > l2 && m1 < m2) {
                count += 1;
            }
        }
    }
    count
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
    el.agent_added = true;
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

    let mut candidates: BTreeMap<String, Vec<(usize, String, String)>> = BTreeMap::new();
    for diag in doc.diagrams.values() {
        if diag.kind != DiagramKind::Class || diag.level != DiagramLevel::L1 {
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
        let slice_num = extract_slice_number(&diag.name);
        candidates
            .entry(pkg.name.clone())
            .or_default()
            .push((slice_num, diag.name.clone(), diag.id.clone()));
    }

    let mut first_map = HashMap::new();
    for (sub, mut list) in candidates {
        list.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        if let Some((_, _, id)) = list.into_iter().next() {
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

    // 区分近乎纯水平的直连边与需要垂直转折的边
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

    // 初始按 (start.y 升序, 同组按垂直跨度降序) 排布，优先避免扇出边互相交叉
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

    // 成对交换轨道 X，确保同向错位边的交叉降至理论最低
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
