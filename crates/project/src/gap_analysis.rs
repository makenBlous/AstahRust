//! 正逆向双空间（`Design` vs `Reversed`）架构差距分析与分层判别引擎。
//!
//! 实时计算 [`ArchitectureGapReport`]（只读诊断，不落盘），揭示：
//! 1. **设计未编码缺口（`unimplemented_designs`）**：正向设计可编码元素尚未映射到任何逆向代码；
//! 2. **野生代码与子域聚合（`shadow_code_items` / `shadow_subdomains`）**：逆向空间中未回绑设计或需求的存量实现；
//! 3. **已映射契约偏离（`contract_drifts`）**：已桥接的设计契约与逆向代码实现之间的方法、列或枚举差异。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use astahrust_model::{
    ArchitectureGapReport, GapSummaryMetrics, MappedContractDrift, ModelLayer, PackageNode,
    ProjectDocument, SemanticElement, SemanticKind, ShadowCodeItem, ShadowSubdomainSummary,
    UnimplementedDesignGap,
};

use crate::reverse_code::domain_logical_name;
use crate::traceability::compute_traceability;

/// 判断给定包是否属于逆向代码空间（`Reversed`）。
///
/// 判定逻辑：沿 `parent_id` 向上追溯包祖先链（防环）：
/// - 若节点自身或任意祖先标记了 `layer == Some(ModelLayer::Reversed)` 或 `name == "90_code_reality"`，返回 `true`；
/// - 若节点自身显式标记了 `layer == Some(ModelLayer::Design)`，优先视为正向设计包并返回 `false`。
pub fn is_reversed_package(doc: &ProjectDocument, pkg: &PackageNode) -> bool {
    if pkg.layer == Some(ModelLayer::Reversed) || pkg.name == "90_code_reality" {
        return true;
    }
    if pkg.layer == Some(ModelLayer::Design) {
        return false;
    }
    let pkg_map: HashMap<&str, &PackageNode> =
        doc.packages.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut visited: HashSet<&str> = HashSet::new();
    visited.insert(pkg.id.as_str());
    let mut cur = pkg.parent_id.as_deref();
    while let Some(pid) = cur {
        if !visited.insert(pid) {
            break;
        }
        let Some(parent) = pkg_map.get(pid).copied() else {
            break;
        };
        if parent.layer == Some(ModelLayer::Reversed) || parent.name == "90_code_reality" {
            return true;
        }
        if parent.layer == Some(ModelLayer::Design) {
            return false;
        }
        cur = parent.parent_id.as_deref();
    }
    false
}

/// 判断给定语义元素是否属于逆向代码空间（`Reversed`）。
///
/// 优先采信元素自身 `origin` 显式标记；若 `origin` 为 `None`，则依据所属包是否属于逆向空间判定。
pub fn is_reversed_element(doc: &ProjectDocument, el: &SemanticElement) -> bool {
    match el.origin {
        Some(ModelLayer::Reversed) => return true,
        Some(ModelLayer::Design) => return false,
        None => {}
    }
    if let Some(pid) = el.package_id.as_deref() {
        if let Some(pkg) = doc.packages.iter().find(|p| p.id == pid) {
            return is_reversed_package(doc, pkg);
        }
    }
    false
}

/// 判断项目文档是否已包含逆向代码层（`Reversed` 包或元素）。
pub(crate) fn has_reversed_layer(doc: &ProjectDocument) -> bool {
    doc.packages.iter().any(|p| is_reversed_package(doc, p))
        || doc.elements.values().any(|e| is_reversed_element(doc, e))
}

/// 判断元素是否为差距可视化视图生成的轻量汇总导航节点。
pub(crate) fn is_gap_summary_node(el: &SemanticElement) -> bool {
    el.tags
        .get("gap_summary_node")
        .is_some_and(|v| v == "true")
}

/// 判断语义元素类型是否属于正向可编码/可落地设计契约类型。
pub(crate) fn is_design_codable_kind(kind: SemanticKind) -> bool {
    matches!(
        kind,
        SemanticKind::Class
            | SemanticKind::Interface
            | SemanticKind::AbstractClass
            | SemanticKind::Service
            | SemanticKind::ValueObject
            | SemanticKind::Enum
            | SemanticKind::Table
            | SemanticKind::ErEntity
    )
}

/// 判断逆向元素类型是否属于核心代码/数据实体类型（排除宏视图组件、DFD、Actor、状态机伪节点）。
pub(crate) fn is_reversed_core_kind(kind: SemanticKind) -> bool {
    matches!(
        kind,
        SemanticKind::Class
            | SemanticKind::Interface
            | SemanticKind::AbstractClass
            | SemanticKind::Service
            | SemanticKind::ValueObject
            | SemanticKind::Enum
            | SemanticKind::Table
    )
}

/// 实时计算项目正逆向双空间的架构差距全量诊断报告。
pub fn compute_architecture_gap(doc: &ProjectDocument) -> ArchitectureGapReport {
    let has_reversed = has_reversed_layer(doc);

    // 索引每个元素所属图表列表，以及包 ID -> 包节点
    let mut element_diagrams: HashMap<&str, Vec<String>> = HashMap::new();
    for diag in doc.diagrams.values() {
        for node in &diag.nodes {
            if let Some(eid) = node.element_id.as_deref() {
                let list = element_diagrams.entry(eid).or_default();
                if !list.contains(&diag.id) {
                    list.push(diag.id.clone());
                }
            }
        }
    }
    let pkg_by_id: HashMap<&str, &PackageNode> =
        doc.packages.iter().map(|p| (p.id.as_str(), p)).collect();

    // 1. 分析正向设计可编码元素：未编码缺口 + 已映射契约偏离
    let mut design_codable_total = 0usize;
    let mut design_realized_count = 0usize;
    let mut unimplemented_designs = Vec::new();
    let mut contract_drifts = Vec::new();
    let mut mapped_reversed_ids: HashSet<String> = HashSet::new();

    for el in doc.elements.values() {
        if is_reversed_element(doc, el)
            || is_gap_summary_node(el)
            || !is_design_codable_kind(el.kind)
        {
            continue;
        }
        design_codable_total += 1;

        let valid_reversed: Vec<&SemanticElement> = el
            .realized_by_ids
            .iter()
            .filter_map(|rid| doc.elements.get(rid))
            .filter(|rev| is_reversed_element(doc, rev))
            .collect();

        if valid_reversed.is_empty() {
            let pkg_name = el
                .package_id
                .as_deref()
                .and_then(|pid| pkg_by_id.get(pid))
                .map(|p| p.logical_name.clone().unwrap_or_else(|| p.name.clone()))
                .unwrap_or_else(|| "(未分包)".to_string());
            let req_codes: Vec<String> = el
                .requirement_ids
                .iter()
                .filter_map(|rid| doc.requirements.get(rid).map(|r| r.code.clone()))
                .collect();
            unimplemented_designs.push(UnimplementedDesignGap {
                design_element_id: el.id.clone(),
                name: el.name.clone(),
                logical_name: el.logical_name.clone(),
                kind: el.kind,
                package_name: pkg_name,
                requirement_ids: el.requirement_ids.clone(),
                requirement_codes: req_codes,
                expected_operation_count: el.operations.len(),
                expected_column_count: el.columns.len(),
                diagram_ids: element_diagrams
                    .get(el.id.as_str())
                    .cloned()
                    .unwrap_or_default(),
            });
        } else {
            design_realized_count += 1;
            for rev in &valid_reversed {
                mapped_reversed_ids.insert(rev.id.clone());
            }
            if let Some(drift) = detect_contract_drift(el, &valid_reversed, &element_diagrams) {
                contract_drifts.push(drift);
            }
        }
    }

    // 2. 分析逆向层野生代码与子域聚合
    let mut reversed_core_total = 0usize;
    let mut reversed_mapped_count = 0usize;
    let mut shadow_code_items = Vec::new();
    let mut subdomain_stats: BTreeMap<String, SubdomainAccum> = BTreeMap::new();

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
        reversed_core_total += 1;

        let subdomain = el
            .tags
            .get("domain")
            .cloned()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                el.package_id
                    .as_deref()
                    .and_then(|pid| pkg_by_id.get(pid))
                    .map(|p| p.name.clone())
            })
            .unwrap_or_else(|| "core".to_string());
        let sub_pkg = el
            .package_id
            .as_deref()
            .and_then(|pid| pkg_by_id.get(pid))
            .copied();
        let subdomain_logical_name = sub_pkg
            .and_then(|p| p.logical_name.clone())
            .unwrap_or_else(|| domain_logical_name(&subdomain));

        let acc = subdomain_stats
            .entry(subdomain.clone())
            .or_insert_with(|| SubdomainAccum {
                logical_name: subdomain_logical_name.clone(),
                package_id: sub_pkg.map(|p| p.id.clone()),
                total_core_count: 0,
                shadow_count: 0,
                sample_elements: Vec::new(),
            });
        acc.total_core_count += 1;

        let is_mapped = mapped_reversed_ids.contains(&el.id)
            || !el.requirement_ids.is_empty()
            || el.operations.iter().any(|op| !op.requirement_ids.is_empty());

        if is_mapped {
            reversed_mapped_count += 1;
        } else {
            acc.shadow_count += 1;
            if acc.sample_elements.len() < 5 {
                let label = el
                    .logical_name
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|ln| format!("{} ({ln})", el.name))
                    .unwrap_or_else(|| el.name.clone());
                acc.sample_elements.push(label);
            }

            let endpoints: Vec<String> = el
                .operations
                .iter()
                .filter_map(|op| op.endpoint.clone())
                .collect();
            shadow_code_items.push(ShadowCodeItem {
                reversed_element_id: el.id.clone(),
                name: el.name.clone(),
                logical_name: el.logical_name.clone(),
                kind: el.kind,
                subdomain,
                subdomain_logical_name,
                source_path: el.source_path.clone(),
                endpoints,
                operation_count: el.operations.len(),
                column_count: el.columns.len(),
                diagram_ids: element_diagrams
                    .get(el.id.as_str())
                    .cloned()
                    .unwrap_or_default(),
            });
        }
    }

    let mut shadow_subdomains: Vec<ShadowSubdomainSummary> = subdomain_stats
        .into_iter()
        .filter(|(_, acc)| acc.shadow_count > 0)
        .map(|(subdomain, acc)| ShadowSubdomainSummary {
            subdomain,
            logical_name: acc.logical_name,
            package_id: acc.package_id,
            total_core_count: acc.total_core_count,
            shadow_count: acc.shadow_count,
            sample_elements: acc.sample_elements,
        })
        .collect();
    shadow_subdomains.sort_by(|a, b| {
        b.shadow_count
            .cmp(&a.shadow_count)
            .then_with(|| a.subdomain.cmp(&b.subdomain))
    });

    // 3. 与追溯矩阵对齐计算需求侧代码落地率
    let trace = compute_traceability(doc);
    let requirement_code_landed_count = trace.metrics.code_landed_requirements;
    let requirement_code_landing_rate = trace.metrics.code_landing_rate;

    let design_unimplemented_count = unimplemented_designs.len();
    let design_drift_count = contract_drifts.len();
    let reversed_shadow_count = shadow_code_items.len();
    let shadow_subdomain_count = shadow_subdomains.len();

    ArchitectureGapReport {
        summary: GapSummaryMetrics {
            has_reversed_layer: has_reversed,
            design_codable_total,
            design_realized_count,
            design_unimplemented_count,
            design_drift_count,
            design_realization_rate: safe_rate(design_realized_count, design_codable_total),
            reversed_core_total,
            reversed_mapped_count,
            reversed_shadow_count,
            shadow_subdomain_count,
            requirement_code_landed_count,
            requirement_code_landing_rate,
        },
        unimplemented_designs,
        shadow_subdomains,
        shadow_code_items,
        contract_drifts,
    }
}

struct SubdomainAccum {
    logical_name: String,
    package_id: Option<String>,
    total_core_count: usize,
    shadow_count: usize,
    sample_elements: Vec<String>,
}

/// 对比正向设计元素与映射到的逆向代码元素，仅在存在实质缺失或显著规模落差时返回偏离记录。
fn detect_contract_drift(
    design_el: &SemanticElement,
    rev_targets: &[&SemanticElement],
    element_diagrams: &HashMap<&str, Vec<String>>,
) -> Option<MappedContractDrift> {
    let mut missing_in_code = Vec::new();
    let mut extra_in_code = Vec::new();
    let mut mismatch_notes = Vec::new();

    if matches!(design_el.kind, SemanticKind::Table | SemanticKind::ErEntity) {
        let design_cols: Vec<String> = design_el
            .columns
            .iter()
            .map(|c| c.name.to_ascii_lowercase())
            .collect();
        let mut code_cols: BTreeSet<String> = BTreeSet::new();
        for rev in rev_targets {
            for c in &rev.columns {
                code_cols.insert(c.name.to_ascii_lowercase());
            }
            // 若映射对象为 Java Entity 类，兼容其属性名转 snake_case
            for a in &rev.attributes {
                code_cols.insert(camel_to_snake_lower(&a.name));
            }
        }

        if !design_cols.is_empty() && code_cols.is_empty() {
            mismatch_notes.push("逆向实现表/实体缺少列或字段定义".to_string());
        } else if !design_cols.is_empty() {
            let design_col_set: BTreeSet<String> = design_cols.iter().cloned().collect();
            for dc in &design_cols {
                if !code_cols.contains(dc) {
                    missing_in_code.push(format!("column:{dc}"));
                }
            }
            for cc in &code_cols {
                if !design_col_set.contains(cc) {
                    extra_in_code.push(format!("column:{cc}"));
                }
            }
        }
    } else if design_el.kind == SemanticKind::Enum {
        let design_lits: BTreeSet<String> = design_el
            .enum_literals
            .iter()
            .map(|s| s.to_ascii_uppercase())
            .collect();
        let code_lits: BTreeSet<String> = rev_targets
            .iter()
            .flat_map(|r| r.enum_literals.iter().map(|s| s.to_ascii_uppercase()))
            .collect();
        if !design_lits.is_empty() && code_lits.is_empty() {
            mismatch_notes.push("逆向枚举元素缺少枚举常量定义".to_string());
        } else if !design_lits.is_empty() {
            let has_name_overlap = names_share_stem(&design_el.name, rev_targets)
                || design_lits.iter().any(|l| code_lits.contains(l));
            if has_name_overlap {
                for lit in &design_lits {
                    if !code_lits.contains(lit) {
                        missing_in_code.push(format!("enum:{lit}"));
                    }
                }
            }
        }
    } else {
        // 类 / 接口 / 抽象类 / 服务 / 值对象
        let design_ops = collect_non_boilerplate_ops(design_el);
        let code_ops: Vec<&str> = rev_targets
            .iter()
            .flat_map(|r| r.operations.iter().map(|op| op.name.as_str()))
            .collect();
        let code_attrs_count: usize = rev_targets.iter().map(|r| r.attributes.len()).sum();

        if !design_ops.is_empty() && code_ops.is_empty() && code_attrs_count == 0 {
            mismatch_notes.push("逆向代码实现侧没有任何方法或字段定义".to_string());
        } else if !design_ops.is_empty() && code_ops.is_empty() {
            mismatch_notes.push("正向设计声明了业务方法，但逆向实现仅包含数据字段".to_string());
        } else if !design_ops.is_empty() {
            let design_op_set: BTreeSet<String> =
                design_ops.iter().map(|o| o.to_ascii_lowercase()).collect();
            let code_op_set: BTreeSet<String> =
                code_ops.iter().map(|o| o.to_ascii_lowercase()).collect();

            // 判定是否属同一命名体系（类名词根相同，或至少有一个方法名直接重合）
            let same_naming_family = names_share_stem(&design_el.name, rev_targets)
                || design_op_set.iter().any(|op| code_op_set.contains(op));

            if same_naming_family {
                for op in &design_ops {
                    if !code_op_set.contains(&op.to_ascii_lowercase()) {
                        missing_in_code.push(format!("method:{op}()"));
                    }
                }
                for cop in &code_ops {
                    if !design_op_set.contains(&cop.to_ascii_lowercase()) {
                        extra_in_code.push(format!("method:{cop}()"));
                    }
                }
            } else if design_ops.len() >= 2 && code_ops.len() * 2 < design_ops.len() {
                mismatch_notes.push(format!(
                    "异名实现方法规模差异较大：设计预期 {} 个核心方法，逆向代码共 {} 个方法，建议核对契约承载完整性",
                    design_ops.len(),
                    code_ops.len()
                ));
            }
        }
    }

    // 仅当确实有缺口（missing_in_code 非空）或明确 mismatch_notes 非空时记录为偏离，
    // 避免把仅含额外扩展方法/列的兼容实现误判为契约破坏。
    if missing_in_code.is_empty() && mismatch_notes.is_empty() {
        return None;
    }

    let reversed_element_ids: Vec<String> =
        rev_targets.iter().map(|r| r.id.clone()).collect();
    let reversed_names: Vec<String> = rev_targets.iter().map(|r| r.name.clone()).collect();
    let mut rev_diag_set: BTreeSet<String> = BTreeSet::new();
    for r in rev_targets {
        if let Some(dids) = element_diagrams.get(r.id.as_str()) {
            for d in dids {
                rev_diag_set.insert(d.clone());
            }
        }
    }

    Some(MappedContractDrift {
        design_element_id: design_el.id.clone(),
        design_name: design_el.name.clone(),
        design_logical_name: design_el.logical_name.clone(),
        design_kind: design_el.kind,
        design_diagram_ids: element_diagrams
            .get(design_el.id.as_str())
            .cloned()
            .unwrap_or_default(),
        reversed_element_ids,
        reversed_names,
        reversed_diagram_ids: rev_diag_set.into_iter().collect(),
        missing_in_code,
        extra_in_code,
        mismatch_notes,
    })
}

fn collect_non_boilerplate_ops<'a>(el: &'a SemanticElement) -> Vec<&'a str> {
    let attr_lower: HashSet<String> = el
        .attributes
        .iter()
        .map(|a| a.name.to_ascii_lowercase())
        .collect();
    el.operations
        .iter()
        .filter(|op| {
            if op.name == el.name {
                return false;
            }
            let lower = op.name.to_ascii_lowercase();
            if let Some(prop) = lower.strip_prefix("get") {
                if op.params.is_empty() && attr_lower.contains(prop) {
                    return false;
                }
            }
            if let Some(prop) = lower.strip_prefix("set") {
                if op.params.len() == 1 && attr_lower.contains(prop) {
                    return false;
                }
            }
            if let Some(prop) = lower.strip_prefix("is") {
                if op.params.is_empty() && attr_lower.contains(prop) {
                    return false;
                }
            }
            true
        })
        .map(|op| op.name.as_str())
        .collect()
}

fn strip_type_affixes(name: &str) -> String {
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
        "Entity",
        "Mapper",
        "Store",
        "Port",
        "Impl",
    ] {
        if let Some(prefix) = s.strip_suffix(suf) {
            if !prefix.is_empty() {
                s = prefix;
                break;
            }
        }
    }
    s.to_ascii_lowercase().replace('_', "")
}

fn names_share_stem(design_name: &str, rev_targets: &[&SemanticElement]) -> bool {
    let d_stem = strip_type_affixes(design_name);
    if d_stem.is_empty() {
        return false;
    }
    rev_targets.iter().any(|r| {
        let r_stem = strip_type_affixes(&r.name);
        !r_stem.is_empty() && d_stem == r_stem
    })
}

fn camel_to_snake_lower(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 4);
    for (i, ch) in raw.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

fn safe_rate(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}
