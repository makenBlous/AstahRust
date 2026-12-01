//! 矢量 SVG 与标准 Mermaid 文本导出模块。
//!
//! - [`export_svg`]：生成完整自包含、具备工程纸面底色、标准 `<marker>` 箭头与 IE Crow's Foot
//!   基数端点、支持全部 16 种图表（含时间图波形刻度与追溯/CRUD 矩阵矢量表）及 XML 安全转义的矢量图；
//! - [`export_mermaid`]：按 [`DiagramKind`] 输出标准 Mermaid 文本（`classDiagram`、`sequenceDiagram`、
//!   `stateDiagram-v2`、`erDiagram`、`gantt`、`flowchart LR` 与 `flowchart TD`）。

use crate::layout::{
    estimate_text_width, is_container_node, is_sequence_lifeline, node_display_title,
    resolve_node_kind, visibility_symbol,
};
use astahrust_model::{
    DiagramDocument, DiagramKind, EdgePresentation, EdgeRouteStyle, ErCardinality, ErDisplayMode,
    NodePresentation, Point2D, ProjectDocument, RelationKind, SemanticElement, SemanticKind,
    SemanticRelation, Visibility,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// XML 特殊字符安全转义，防止 `&` / `<` / `>` / 引号破坏 SVG 结构。
fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 生成自包含的工程矢量 `<svg>` 文档。
pub fn export_svg(doc: &ProjectDocument, diagram_id: &str) -> Result<String, String> {
    let diag = doc
        .diagrams
        .get(diagram_id)
        .ok_or_else(|| format!("Diagram not found: `{diagram_id}`"))?;

    if diag.kind == DiagramKind::Matrix {
        return Ok(export_matrix_svg(doc, diag));
    }

    let (min_x, min_y, width, height) = compute_svg_viewbox(diag);
    let mut svg = String::with_capacity(8192);

    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{min_x:.1} {min_y:.1} {width:.1} {height:.1}" width="{width:.0}" height="{height:.0}" font-family="Inter, 'Noto Sans SC', 'PingFang SC', 'Microsoft YaHei', sans-serif">"#
    );

    append_svg_defs(&mut svg);

    // 浅色工程纸面底色与细网格
    let _ = writeln!(
        svg,
        r##"  <rect x="{min_x:.1}" y="{min_y:.1}" width="{width:.1}" height="{height:.1}" fill="#FAFBFD"/>"##
    );
    let _ = writeln!(
        svg,
        r#"  <rect x="{min_x:.1}" y="{min_y:.1}" width="{width:.1}" height="{height:.1}" fill="url(#engineering-grid)"/>"#
    );

    let parent_ids: BTreeSet<&str> = diag
        .nodes
        .iter()
        .filter_map(|n| n.parent_node_id.as_deref())
        .collect();
    let is_timing_track = |el: Option<&SemanticElement>, node: &NodePresentation| -> bool {
        diag.kind == DiagramKind::Timing
            && matches!(
                resolve_node_kind(el, node),
                Some(SemanticKind::Lifeline | SemanticKind::Actor)
            )
    };
    let is_dynamic_parent = |el: Option<&SemanticElement>, node: &NodePresentation| -> bool {
        diag.kind != DiagramKind::Timing
            && diag.kind != DiagramKind::Sequence
            && !is_container_node(el, node)
            && !matches!(resolve_node_kind(el, node), Some(SemanticKind::CombinedFragment))
            && parent_ids.contains(node.id.as_str())
    };

    // Z-order 1: 容器（SystemBoundary / Swimlane）
    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        if is_container_node(el, node) {
            render_container_svg(&mut svg, node, el);
        }
    }

    // Z-order 1.5: 时间图横向轨道背景与嵌套父容器（部署节点/复合结构类）
    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        if is_timing_track(el, node) {
            render_timing_track_svg(&mut svg, node, el);
        } else if is_dynamic_parent(el, node) {
            render_node_svg(&mut svg, diag, node, el);
        }
    }

    // Z-order 3: 普通语义节点
    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        if is_container_node(el, node)
            || matches!(resolve_node_kind(el, node), Some(SemanticKind::CombinedFragment))
            || is_timing_track(el, node)
            || is_dynamic_parent(el, node)
        {
            continue;
        }
        render_node_svg(&mut svg, diag, node, el);
    }

    // Z-order 3.5: 时序图 10px 标准 Activation 激活矩形框与消息层级序号
    let node_map: BTreeMap<&str, &NodePresentation> =
        diag.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let (seq_activations, seq_numbers) = if diag.kind == DiagramKind::Sequence {
        let acts = compute_sequence_activations(diag, &doc.elements);
        render_sequence_activations_svg(&mut svg, &node_map, &acts);
        let nums = compute_sequence_message_numbers(diag);
        (acts, nums)
    } else {
        (BTreeMap::new(), BTreeMap::new())
    };

    // Z-order 3.8: 时序图组合片段（CombinedFragment）置于激活条之上（主矩形透明 fill="none"，标签收容于最左生命线左侧空白安全区并带白底衬防遮挡）
    let min_lifeline_cx = if diag.kind == DiagramKind::Sequence {
        diag.nodes
            .iter()
            .filter_map(|n| {
                let el = n.element_id.as_deref().and_then(|id| doc.elements.get(id));
                is_sequence_lifeline(el, n).then_some(n.x + n.w / 2.0)
            })
            .reduce(f64::min)
    } else {
        None
    };
    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        if matches!(resolve_node_kind(el, node), Some(SemanticKind::CombinedFragment)) {
            render_combined_fragment_svg(&mut svg, node, el, min_lifeline_cx);
        }
    }

    // 收集全图普通实体节点作为边标签防碰撞障碍矩形（跳过容器框与时间图轨道背景）
    let node_obstacle_rects: Vec<(f64, f64, f64, f64)> = diag
        .nodes
        .iter()
        .filter(|n| {
            let el = n.element_id.as_deref().and_then(|id| doc.elements.get(id));
            !is_container_node(el, n)
                && !matches!(resolve_node_kind(el, n), Some(SemanticKind::CombinedFragment))
                && !is_timing_track(el, n)
                && !is_dynamic_parent(el, n)
        })
        .map(|n| (n.x, n.y, n.w, n.h))
        .collect();

    // Z-order 4: 关系连线与标签（维护全局已放置标签矩形，防止标签叠字或遮挡节点）
    let parallel_slots = compute_parallel_edge_slots(diag);
    let mut placed_label_rects: Vec<(f64, f64, f64, f64)> = Vec::new();
    for (idx, edge) in diag.edges.iter().enumerate() {
        let rel = edge
            .relation_id
            .as_deref()
            .and_then(|id| doc.relations.get(id));
        render_edge_svg(
            &mut svg,
            diag,
            edge,
            rel,
            &doc.elements,
            &node_map,
            &seq_activations,
            &seq_numbers,
            parallel_slots[idx],
            &node_obstacle_rects,
            &mut placed_label_rects,
        );
    }

    // Z-order 5: 时间图底部横向时间刻度标尺（t0, t1, t2...）
    if diag.kind == DiagramKind::Timing {
        render_timing_ruler_svg(&mut svg, diag, &doc.elements);
    }

    svg.push_str("</svg>\n");
    Ok(svg)
}

fn compute_svg_viewbox(diag: &DiagramDocument) -> (f64, f64, f64, f64) {
    if diag.nodes.is_empty() {
        return (0.0, 0.0, 800.0, 520.0);
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for n in &diag.nodes {
        min_x = min_x.min(n.x);
        min_y = min_y.min(n.y);
        max_x = max_x.max(n.x + n.w);
        max_y = max_y.max(n.y + n.h);
    }
    for e in &diag.edges {
        for p in &e.waypoints {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
        if let Some(y) = e.y_offset {
            min_y = min_y.min(y);
            max_y = max_y.max(y + 24.0);
        }
        if e.source_node_id == e.target_node_id {
            if let Some(node) = diag.nodes.iter().find(|n| n.id == e.source_node_id) {
                min_x = min_x.min(node.x - 42.0);
                min_y = min_y.min(node.y - 42.0);
                let extra_right = if diag.kind == DiagramKind::Sequence {
                    140.0
                } else {
                    48.0
                };
                max_x = max_x.max(node.x + node.w + extra_right);
                max_y = max_y.max(node.y + node.h + 42.0);
            }
        }
    }

    if diag.kind == DiagramKind::Timing {
        max_y += 56.0;
    }

    let pad = 48.0;
    let vx = (min_x - pad).floor();
    let vy = (min_y - pad).floor();
    let vw = (max_x - min_x + pad * 2.0).max(360.0).ceil();
    let vh = (max_y - min_y + pad * 2.0).max(260.0).ceil();
    (vx, vy, vw, vh)
}

fn append_svg_defs(svg: &mut String) {
    svg.push_str(
        r##"  <defs>
    <pattern id="engineering-grid" width="24" height="24" patternUnits="userSpaceOnUse">
      <path d="M 24 0 L 0 0 0 24" fill="none" stroke="#EDF1F7" stroke-width="0.8"/>
    </pattern>
    <marker id="arrow-open" viewBox="0 0 12 12" refX="10.5" refY="6" markerWidth="10" markerHeight="10" orient="auto-start-reverse">
      <path d="M 1.5 2.5 L 10.5 6 L 1.5 9.5" fill="none" stroke="#334155" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
    </marker>
    <marker id="arrow-solid" viewBox="0 0 12 12" refX="10.5" refY="6" markerWidth="10" markerHeight="10" orient="auto-start-reverse">
      <path d="M 1.5 2.5 L 10.5 6 L 1.5 9.5 Z" fill="#334155" stroke="#334155" stroke-width="1"/>
    </marker>
    <marker id="arrow-hollow-triangle" viewBox="0 0 14 14" refX="12.5" refY="7" markerWidth="12" markerHeight="12" orient="auto-start-reverse">
      <path d="M 1.5 2 L 12.5 7 L 1.5 12 Z" fill="#FFFFFF" stroke="#334155" stroke-width="1.5" stroke-linejoin="round"/>
    </marker>
    <marker id="diamond-filled" viewBox="0 0 16 12" refX="1.5" refY="6" markerWidth="14" markerHeight="10" orient="auto">
      <path d="M 1.5 6 L 8.5 1.5 L 15.5 6 L 8.5 10.5 Z" fill="#334155" stroke="#334155" stroke-width="1.2"/>
    </marker>
    <marker id="diamond-hollow" viewBox="0 0 16 12" refX="1.5" refY="6" markerWidth="14" markerHeight="10" orient="auto">
      <path d="M 1.5 6 L 8.5 1.5 L 15.5 6 L 8.5 10.5 Z" fill="#FFFFFF" stroke="#334155" stroke-width="1.4"/>
    </marker>
    <marker id="crows-one" viewBox="0 0 16 14" refX="14" refY="7" markerWidth="14" markerHeight="12" orient="auto-start-reverse">
      <line x1="10" y1="2" x2="10" y2="12" stroke="#334155" stroke-width="1.5"/>
      <line x1="6" y1="2" x2="6" y2="12" stroke="#334155" stroke-width="1.5"/>
    </marker>
    <marker id="crows-zero-one" viewBox="0 0 18 14" refX="16" refY="7" markerWidth="16" markerHeight="12" orient="auto-start-reverse">
      <circle cx="5" cy="7" r="3" fill="#FFFFFF" stroke="#334155" stroke-width="1.4"/>
      <line x1="12" y1="2" x2="12" y2="12" stroke="#334155" stroke-width="1.5"/>
    </marker>
    <marker id="crows-one-many" viewBox="0 0 18 14" refX="16" refY="7" markerWidth="16" markerHeight="12" orient="auto-start-reverse">
      <line x1="6" y1="2" x2="6" y2="12" stroke="#334155" stroke-width="1.5"/>
      <path d="M 16 2 L 8 7 L 16 12 M 8 7 L 16 7" fill="none" stroke="#334155" stroke-width="1.4"/>
    </marker>
    <marker id="crows-zero-many" viewBox="0 0 20 14" refX="18" refY="7" markerWidth="18" markerHeight="12" orient="auto-start-reverse">
      <circle cx="5" cy="7" r="3" fill="#FFFFFF" stroke="#334155" stroke-width="1.4"/>
      <path d="M 18 2 L 10 7 L 18 12 M 10 7 L 18 7" fill="none" stroke="#334155" stroke-width="1.4"/>
    </marker>
  </defs>
"##
    );
}

fn render_container_svg(svg: &mut String, node: &NodePresentation, el: Option<&SemanticElement>) {
    let title = escape_xml(node_display_title(el, node));
    let kind = resolve_node_kind(el, node);
    let is_swimlane = kind == Some(SemanticKind::Swimlane);
    let stroke_dash = if is_swimlane { "" } else { r#" stroke-dasharray="6,4""# };

    let _ = writeln!(svg, r#"  <g data-node-id="{}">"#, escape_xml(&node.id));
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="8" fill="#F1F5F9" fill-opacity="0.45" stroke="#64748B" stroke-width="1.4"{stroke_dash}/>"##,
        node.x, node.y, node.w, node.h
    );
    let _ = writeln!(
        svg,
        r##"    <path d="M {:.1} {:.1} H {:.1} V {:.1} H {:.1} Z" fill="#E2E8F0" stroke="#64748B" stroke-width="1"/>"##,
        node.x,
        node.y,
        node.x + node.w,
        node.y + 30.0,
        node.x
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" font-size="12" font-weight="600" fill="#1E293B">{title}</text>"##,
        node.x + 12.0,
        node.y + 19.5
    );
    svg.push_str("  </g>\n");
}

fn normalize_bracketed_condition(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
        trimmed.to_string()
    } else {
        format!("[{trimmed}]")
    }
}

fn wrap_fragment_lines(text: &str, max_width: f64, ascii_char_px: f64) -> Vec<String> {
    if estimate_text_width(text, ascii_char_px) <= max_width {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut current_w = 0.0;
    for ch in text.chars() {
        let ch_w = if ch.is_ascii() {
            ascii_char_px
        } else {
            ascii_char_px * 1.8
        };
        if !current.is_empty() && current_w + ch_w > max_width {
            lines.push(current);
            current = String::new();
            current_w = 0.0;
        }
        current.push(ch);
        current_w += ch_w;
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn render_combined_fragment_svg(
    svg: &mut String,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
    min_lifeline_cx: Option<f64>,
) {
    let raw_operator = node
        .custom_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| el.map(|e| e.name.trim()).filter(|s| !s.is_empty()))
        .unwrap_or("alt");
    let operator = escape_xml(raw_operator);
    let guard = node.custom_guard.as_deref().unwrap_or("");
    let _ = writeln!(svg, r#"  <g data-node-id="{}">"#, escape_xml(&node.id));
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="none" stroke="#475569" stroke-width="1.3"/>"##,
        node.x, node.y, node.w, node.h
    );
    let tag_w = (estimate_text_width(raw_operator, 7.6) + 20.0).clamp(40.0, 96.0);
    let _ = writeln!(
        svg,
        r##"    <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="#E2E8F0" stroke="#475569" stroke-width="1.2"/>"##,
        node.x,
        node.y,
        node.x + tag_w,
        node.y,
        node.x + tag_w,
        node.y + 16.0,
        node.x + tag_w - 8.0,
        node.y + 24.0,
        node.x,
        node.y + 24.0
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" font-size="11.5" font-weight="700" fill="#0F172A">{operator}</text>"##,
        node.x + 8.0,
        node.y + 16.0
    );
    if !guard.trim().is_empty() {
        let guard_text = normalize_bracketed_condition(guard);
        let guard_x = node.x + tag_w + 8.0;
        let guard_max_w = match min_lifeline_cx {
            Some(cx) if cx > guard_x + 48.0 => (cx - 10.0 - guard_x).max(96.0),
            _ => (node.w - tag_w - 20.0).max(120.0),
        };
        let lines = wrap_fragment_lines(&guard_text, guard_max_w, 6.4);
        let max_line_w = lines
            .iter()
            .map(|l| estimate_text_width(l, 6.4))
            .fold(20.0, f64::max);
        let guard_bg_w = (max_line_w + 10.0).min(guard_max_w + 8.0).max(28.0);
        let guard_bg_h = lines.len() as f64 * 14.0 + 3.0;
        let _ = writeln!(
            svg,
            r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="3" fill="#FFFFFF" fill-opacity="0.94"/>"##,
            guard_x - 4.0,
            node.y + 3.0,
            guard_bg_w,
            guard_bg_h
        );
        for (li, line) in lines.iter().enumerate() {
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" font-size="11" fill="#334155">{}</text>"##,
                guard_x,
                node.y + 15.0 + li as f64 * 14.0,
                escape_xml(line)
            );
        }
    }
    if let Some(else_cond) = &node.custom_else {
        if !else_cond.trim().is_empty() {
            let ratio = node.divider_ratio.unwrap_or(0.52).clamp(0.15, 0.85);
            let mid_y = node.y + node.h * ratio;
            let else_text = normalize_bracketed_condition(else_cond);
            let else_x = node.x + 10.0;
            let else_max_w = match min_lifeline_cx {
                Some(cx) if cx > else_x + 48.0 => (cx - 10.0 - else_x).max(110.0),
                _ => (node.w - 20.0).max(140.0),
            };
            let lines = wrap_fragment_lines(&else_text, else_max_w, 6.4);
            let max_line_w = lines
                .iter()
                .map(|l| estimate_text_width(l, 6.4))
                .fold(20.0, f64::max);
            let else_bg_w = (max_line_w + 10.0).min(else_max_w + 8.0).max(28.0);
            let else_bg_h = lines.len() as f64 * 14.0 + 3.0;
            let _ = writeln!(
                svg,
                r##"    <line x1="{:.1}" y1="{mid_y:.1}" x2="{:.1}" y2="{mid_y:.1}" stroke="#64748B" stroke-width="1.2" stroke-dasharray="5,4"/>"##,
                node.x,
                node.x + node.w
            );
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="3" fill="#FFFFFF" fill-opacity="0.94"/>"##,
                else_x - 4.0,
                mid_y + 3.0,
                else_bg_w,
                else_bg_h
            );
            for (li, line) in lines.iter().enumerate() {
                let _ = writeln!(
                    svg,
                    r##"    <text x="{:.1}" y="{:.1}" font-size="11" fill="#334155">{}</text>"##,
                    else_x,
                    mid_y + 15.0 + li as f64 * 14.0,
                    escape_xml(line)
                );
            }
        }
    }
    svg.push_str("  </g>\n");
}

fn render_node_svg(
    svg: &mut String,
    diag: &DiagramDocument,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let resolved = resolve_node_kind(el, node);
    let _ = writeln!(svg, r#"  <g data-node-id="{}">"#, escape_xml(&node.id));

    if diag.kind == DiagramKind::Sequence && is_sequence_lifeline(el, node) {
        render_lifeline_svg(svg, node, el);
        let _ = writeln!(svg, "  </g>");
        return;
    }

    match resolved {
        Some(SemanticKind::InitialNode | SemanticKind::InitialState) => {
            let cx = node.x + node.w / 2.0;
            let cy = node.y + node.h / 2.0;
            let r = (node.w.min(node.h) / 2.0 - 2.0).max(8.0);
            let _ = writeln!(
                svg,
                r##"    <circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="#1E293B"/>"##
            );
        }
        Some(SemanticKind::FinalNode | SemanticKind::FinalState) => {
            let cx = node.x + node.w / 2.0;
            let cy = node.y + node.h / 2.0;
            let r = (node.w.min(node.h) / 2.0 - 2.0).max(10.0);
            let _ = writeln!(
                svg,
                r##"    <circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="#FFFFFF" stroke="#1E293B" stroke-width="2"/>"##
            );
            let _ = writeln!(
                svg,
                r##"    <circle cx="{cx:.1}" cy="{cy:.1}" r="{:.1}" fill="#1E293B"/>"##,
                (r * (2.0 / 3.0)).max(4.0)
            );
        }
        Some(SemanticKind::ChoiceState | SemanticKind::Decision) => {
            let cx = node.x + node.w / 2.0;
            let cy = node.y + node.h / 2.0;
            let _ = writeln!(
                svg,
                r##"    <polygon points="{cx:.1},{:.1} {:.1},{cy:.1} {cx:.1},{:.1} {:.1},{cy:.1}" fill="#FEF3C7" stroke="#B45309" stroke-width="1.5"/>"##,
                node.y,
                node.x + node.w,
                node.y + node.h,
                node.x
            );
            let title = node_display_title(el, node);
            if resolved == Some(SemanticKind::Decision) && title != node.id && !title.trim().is_empty()
            {
                let _ = writeln!(
                    svg,
                    r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="11" fill="#1E293B">{}</text>"##,
                    cy + 4.0,
                    escape_xml(title)
                );
            }
        }
        Some(SemanticKind::ForkJoin) => {
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="3" fill="#1E293B"/>"##,
                node.x, node.y, node.w, node.h
            );
        }
        Some(SemanticKind::Lifeline) => {
            if diag.kind == DiagramKind::Communication {
                render_communication_object_svg(svg, node, el);
            } else {
                render_lifeline_svg(svg, node, el);
            }
        }
        Some(SemanticKind::Actor) => {
            if diag.kind == DiagramKind::Sequence {
                render_lifeline_svg(svg, node, el);
            } else {
                render_actor_svg(svg, node, el);
            }
        }
        Some(SemanticKind::UseCase) => {
            let cx = node.x + node.w / 2.0;
            let cy = node.y + node.h / 2.0;
            let _ = writeln!(
                svg,
                r##"    <ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{:.1}" ry="{:.1}" fill="#EFF6FF" stroke="#2563EB" stroke-width="1.5"/>"##,
                node.w / 2.0,
                node.h / 2.0
            );
            let _ = writeln!(
                svg,
                r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="600" fill="#1E293B">{}</text>"##,
                cy + 4.0,
                escape_xml(node_display_title(el, node))
            );
        }
        Some(SemanticKind::Table | SemanticKind::ErDomain) => {
            render_er_table_svg(svg, diag.er_display_mode, node, el);
        }
        Some(SemanticKind::ErEntity) => {
            if el.is_some_and(|e| !e.columns.is_empty())
                && diag.er_display_mode != ErDisplayMode::Conceptual
            {
                render_er_table_svg(svg, diag.er_display_mode, node, el);
            } else {
                render_er_entity_svg(svg, diag.er_display_mode, node, el);
            }
        }
        Some(SemanticKind::ErAttribute) => {
            render_er_attribute_svg(svg, node, el);
        }
        Some(SemanticKind::ErRelationship) => {
            render_er_relationship_svg(svg, node, el);
        }
        Some(SemanticKind::DfdAnchor) => {
            let cx = node.x + node.w / 2.0;
            let cy = node.y + node.h / 2.0;
            let r = (node.w.min(node.h) / 2.0 - 2.0).max(12.0);
            let _ = writeln!(
                svg,
                r##"    <circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="#F0FDFA" stroke="#0F766E" stroke-width="1.8"/>"##
            );
            let _ = writeln!(
                svg,
                r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="11.5" font-weight="700" fill="#134E4A">{}</text>"##,
                cy + 4.0,
                escape_xml(node_display_title(el, node))
            );
        }
        Some(SemanticKind::State) => {
            if diag.kind == DiagramKind::Timing {
                render_timing_state_svg(svg, node, el);
            } else {
                render_state_svg(svg, node, el);
            }
        }
        Some(SemanticKind::ObjectNode) => {
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="2" fill="#F0F9FF" stroke="#0284C7" stroke-width="1.6"/>"##,
                node.x, node.y, node.w, node.h
            );
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12" font-weight="600" fill="#0C4A6E">{}</text>"##,
                node.x + node.w / 2.0,
                node.y + node.h / 2.0 + 4.0,
                escape_xml(node_display_title(el, node))
            );
        }
        Some(SemanticKind::Process) => {
            let cx = node.x + node.w / 2.0;
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="18" fill="#ECFDF5" stroke="#059669" stroke-width="1.6"/>"##,
                node.x, node.y, node.w, node.h
            );
            let code_opt = el
                .and_then(|e| e.code.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(code) = code_opt {
                let _ = writeln!(
                    svg,
                    r##"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#059669" stroke-width="1"/>"##,
                    node.x + 8.0,
                    node.y + 22.0,
                    node.x + node.w - 8.0,
                    node.y + 22.0
                );
                let _ = writeln!(
                    svg,
                    r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="10.5" font-weight="600" fill="#047857">{}</text>"##,
                    node.y + 15.0,
                    escape_xml(code)
                );
            }
            let raw_title = node_display_title(el, node);
            let display_title = strip_code_prefix(raw_title, code_opt);
            let _ = writeln!(
                svg,
                r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="600" fill="#064E3B">{}</text>"##,
                node.y + node.h / 2.0 + 7.0,
                escape_xml(display_title)
            );
        }
        Some(SemanticKind::ExternalEntity) => {
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="#F8FAFC" stroke="#334155" stroke-width="1.6"/>"##,
                node.x, node.y, node.w, node.h
            );
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="none" stroke="#94A3B8" stroke-width="0.9"/>"##,
                node.x + 4.0,
                node.y + 4.0,
                (node.w - 8.0).max(8.0),
                (node.h - 8.0).max(8.0)
            );
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="600" fill="#0F172A">{}</text>"##,
                node.x + node.w / 2.0,
                node.y + node.h / 2.0 + 4.0,
                escape_xml(node_display_title(el, node))
            );
        }
        Some(SemanticKind::DataStore) => {
            // Gane-Sarson 数据存储：上下水平线 + 最左侧封口竖线 + 编号分割竖线，右侧完全开口
            let code_w = 28.0;
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="#F0FDFA" stroke="none"/>"##,
                node.x, node.y, node.w, node.h
            );
            let _ = writeln!(
                svg,
                r##"    <path class="dfd-datastore-outline" d="M {:.1} {:.1} H {:.1} V {:.1} H {:.1}" fill="none" stroke="#0F766E" stroke-width="1.6"/>"##,
                node.x + node.w,
                node.y,
                node.x,
                node.y + node.h,
                node.x + node.w
            );
            let _ = writeln!(
                svg,
                r##"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#0F766E" stroke-width="1.3"/>"##,
                node.x + code_w,
                node.y,
                node.x + code_w,
                node.y + node.h
            );
            let code_opt = el
                .and_then(|e| e.code.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(code) = code_opt {
                let _ = writeln!(
                    svg,
                    r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="10.5" font-weight="600" fill="#0F766E">{}</text>"##,
                    node.x + code_w / 2.0,
                    node.y + node.h / 2.0 + 4.0,
                    escape_xml(code)
                );
            }
            let raw_title = node_display_title(el, node);
            let display_title = strip_code_prefix(raw_title, code_opt);
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="600" fill="#134E4A">{}</text>"##,
                node.x + code_w + (node.w - code_w) / 2.0,
                node.y + node.h / 2.0 + 4.0,
                escape_xml(display_title)
            );
        }
        Some(SemanticKind::Note) => {
            let fold = 14.0;
            let _ = writeln!(
                svg,
                r##"    <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="#FEFCE8" stroke="#CA8A04" stroke-width="1.3"/>"##,
                node.x,
                node.y,
                node.x + node.w - fold,
                node.y,
                node.x + node.w,
                node.y + fold,
                node.x + node.w,
                node.y + node.h,
                node.x,
                node.y + node.h
            );
            let _ = writeln!(
                svg,
                r##"    <polyline points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="none" stroke="#CA8A04" stroke-width="1.1"/>"##,
                node.x + node.w - fold,
                node.y,
                node.x + node.w - fold,
                node.y + fold,
                node.x + node.w,
                node.y + fold
            );
            let custom_non_empty = node
                .custom_title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let content = if let Some(custom) = custom_non_empty {
                custom
            } else if let Some(e) = el {
                if !e.description.trim().is_empty() {
                    e.description.as_str()
                } else if let Some(ln) = e.logical_name.as_deref().filter(|s| !s.trim().is_empty()) {
                    ln
                } else if !e.name.trim().is_empty() {
                    e.name.as_str()
                } else {
                    &node.id
                }
            } else {
                &node.id
            };
            for (idx, line) in content.lines().take(6).enumerate() {
                let _ = writeln!(
                    svg,
                    r##"    <text x="{:.1}" y="{:.1}" font-size="11.5" fill="#713F12">{}</text>"##,
                    node.x + 10.0,
                    node.y + 22.0 + idx as f64 * 17.0,
                    escape_xml(line)
                );
            }
        }
        Some(SemanticKind::Action | SemanticKind::MindTopic) => {
            let fill = if resolved == Some(SemanticKind::MindTopic) {
                "#EEF2FF"
            } else {
                "#F8FAFC"
            };
            let stroke = if resolved == Some(SemanticKind::MindTopic) {
                "#4F46E5"
            } else {
                "#334155"
            };
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="14" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"##,
                node.x, node.y, node.w, node.h
            );
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="600" fill="#1E293B">{}</text>"##,
                node.x + node.w / 2.0,
                node.y + node.h / 2.0 + 4.0,
                escape_xml(node_display_title(el, node))
            );
        }
        Some(SemanticKind::Requirement | SemanticKind::TestCase) => {
            let is_req = resolved == Some(SemanticKind::Requirement);
            let stroke = if is_req { "#7C3AED" } else { "#0284C7" };
            let fill = if is_req { "#F5F3FF" } else { "#F0F9FF" };
            let stereo = if is_req { "<<requirement>>" } else { "<<testCase>>" };
            let _ = writeln!(
                svg,
                r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="6" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"##,
                node.x, node.y, node.w, node.h
            );
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="10.5" fill="{stroke}">{}</text>"##,
                node.x + node.w / 2.0,
                node.y + 16.0,
                escape_xml(stereo)
            );
            let title = match el.and_then(|e| e.code.as_deref()) {
                Some(code) if !code.trim().is_empty() => {
                    format!("{code} {}", node_display_title(el, node))
                }
                _ => node_display_title(el, node).to_string(),
            };
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12" font-weight="600" fill="#1E293B">{}</text>"##,
                node.x + node.w / 2.0,
                node.y + 34.0,
                escape_xml(&title)
            );
        }
        Some(SemanticKind::Node) => {
            render_deployment_node_svg(svg, node, el);
        }
        _ => {
            render_class_like_svg(svg, node, el, resolved);
        }
    }

    svg.push_str("  </g>\n");
}

fn render_lifeline_svg(svg: &mut String, node: &NodePresentation, el: Option<&SemanticElement>) {
    let head_h = 46.0;
    let cx = node.x + node.w / 2.0;
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{head_h:.1}" rx="6" fill="#FFFFFF" stroke="#334155" stroke-width="1.6"/>"##,
        node.x, node.y, node.w
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="600" fill="#0F172A">{}</text>"##,
        node.y + 27.0,
        escape_xml(node_display_title(el, node))
    );
    let _ = writeln!(
        svg,
        r##"    <line x1="{cx:.1}" y1="{:.1}" x2="{cx:.1}" y2="{:.1}" stroke="#64748B" stroke-width="1.4" stroke-dasharray="6,4"/>"##,
        node.y + head_h,
        node.y + node.h
    );
}

/// 绘制通信图中的协作对象矩形框（无垂直生命线虚线尾）。
fn render_communication_object_svg(
    svg: &mut String,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="4" fill="#FFFFFF" stroke="#334155" stroke-width="1.6"/>"##,
        node.x, node.y, node.w, node.h
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="600" text-decoration="underline" fill="#0F172A">{}</text>"##,
        node.x + node.w / 2.0,
        node.y + node.h / 2.0 + 4.0,
        escape_xml(node_display_title(el, node))
    );
}

/// 绘制时间图横向生命线时间轨道（轨道标题栏 + 时间波形基线）。
fn render_timing_track_svg(
    svg: &mut String,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let label_w = 148.0_f64.min(node.w * 0.34);
    let title = escape_xml(node_display_title(el, node));
    let _ = writeln!(
        svg,
        r#"  <g class="timing-track" data-node-id="{}">"#,
        escape_xml(&node.id)
    );
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="6" fill="#F8FAFC" stroke="#475569" stroke-width="1.4"/>"##,
        node.x, node.y, node.w, node.h
    );
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{label_w:.1}" height="{:.1}" rx="6" fill="#E2E8F0" stroke="#475569" stroke-width="1.1"/>"##,
        node.x, node.y, node.h
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="700" fill="#0F172A">{title}</text>"##,
        node.x + label_w / 2.0,
        node.y + node.h / 2.0 + 4.0
    );
    let baseline_y = node.y + node.h / 2.0;
    let _ = writeln!(
        svg,
        r##"    <line x1="{:.1}" y1="{baseline_y:.1}" x2="{:.1}" y2="{baseline_y:.1}" stroke="#94A3B8" stroke-width="1.2" stroke-dasharray="4,3"/>"##,
        node.x + label_w + 8.0,
        node.x + node.w - 12.0
    );
    svg.push_str("  </g>\n");
}

/// 绘制时间图轨道内的时间状态波形带。
fn render_timing_state_svg(
    svg: &mut String,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let bevel = 8.0_f64.min(node.w * 0.12);
    let x0 = node.x;
    let x1 = node.x + node.w;
    let y0 = node.y;
    let y1 = node.y + node.h;
    let ym = (y0 + y1) / 2.0;
    let _ = writeln!(
        svg,
        r##"    <polygon class="timing-state-band" points="{x0:.1},{ym:.1} {:.1},{y0:.1} {:.1},{y0:.1} {x1:.1},{ym:.1} {:.1},{y1:.1} {:.1},{y1:.1}" fill="#EFF6FF" stroke="#2563EB" stroke-width="1.6" stroke-linejoin="round"/>"##,
        x0 + bevel,
        x1 - bevel,
        x1 - bevel,
        x0 + bevel
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12" font-weight="700" fill="#1E3A8A">{}</text>"##,
        node.x + node.w / 2.0,
        ym + 4.0,
        escape_xml(node_display_title(el, node))
    );
}

/// 在时间图所有轨道底部绘制横向时间刻度标尺（`t0, t1, t2...`）与竖向时间参照线。
fn render_timing_ruler_svg(
    svg: &mut String,
    diag: &DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
) {
    let tracks: Vec<&NodePresentation> = diag
        .nodes
        .iter()
        .filter(|n| {
            let el = n.element_id.as_deref().and_then(|id| elements.get(id));
            matches!(
                resolve_node_kind(el, n),
                Some(SemanticKind::Lifeline | SemanticKind::Actor)
            )
        })
        .collect();
    if tracks.is_empty() {
        return;
    }

    let min_track_x = tracks.iter().map(|t| t.x).fold(f64::INFINITY, f64::min);
    let min_track_y = tracks.iter().map(|t| t.y).fold(f64::INFINITY, f64::min);
    let max_track_right = tracks
        .iter()
        .map(|t| t.x + t.w)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_track_bottom = tracks
        .iter()
        .map(|t| t.y + t.h)
        .fold(f64::NEG_INFINITY, f64::max);

    let timeline_start = (min_track_x + 156.0).min(max_track_right - 80.0);
    let timeline_end = (max_track_right - 16.0).max(timeline_start + 120.0);
    let ruler_y = max_track_bottom + 24.0;

    // 收集状态节点切换时刻或生成均匀 5 个时间刻度点 t0..t4
    let mut tick_xs: Vec<f64> = Vec::new();
    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| elements.get(id));
        if !matches!(
            resolve_node_kind(el, node),
            Some(SemanticKind::Lifeline | SemanticKind::Actor | SemanticKind::Note | SemanticKind::Text)
        ) {
            let sx = node.x.clamp(timeline_start, timeline_end);
            if !tick_xs.iter().any(|&x| (x - sx).abs() < 28.0) {
                tick_xs.push(sx);
            }
        }
    }
    tick_xs.sort_by(|a, b| a.total_cmp(b));
    if tick_xs.len() < 4 {
        tick_xs.clear();
        let steps = 5;
        for i in 0..steps {
            let ratio = i as f64 / (steps - 1) as f64;
            tick_xs.push(timeline_start + (timeline_end - timeline_start) * ratio);
        }
    }

    svg.push_str(r#"  <g class="timing-ruler">"#);
    svg.push('\n');
    let _ = writeln!(
        svg,
        r##"    <line x1="{timeline_start:.1}" y1="{ruler_y:.1}" x2="{timeline_end:.1}" y2="{ruler_y:.1}" stroke="#334155" stroke-width="1.6"/>"##
    );
    for (idx, &tx) in tick_xs.iter().enumerate() {
        let _ = writeln!(
            svg,
            r##"    <line x1="{tx:.1}" y1="{min_track_y:.1}" x2="{tx:.1}" y2="{ruler_y:.1}" stroke="#CBD5E1" stroke-width="1" stroke-dasharray="3,3"/>"##
        );
        let _ = writeln!(
            svg,
            r##"    <line x1="{tx:.1}" y1="{:.1}" x2="{tx:.1}" y2="{:.1}" stroke="#334155" stroke-width="1.5"/>"##,
            ruler_y - 5.0,
            ruler_y + 5.0
        );
        let _ = writeln!(
            svg,
            r##"    <text x="{tx:.1}" y="{:.1}" text-anchor="middle" font-size="11" font-weight="600" fill="#1E293B">t{idx}</text>"##,
            ruler_y + 19.0
        );
    }
    svg.push_str("  </g>\n");
}

fn render_actor_svg(svg: &mut String, node: &NodePresentation, el: Option<&SemanticElement>) {
    let cx = node.x + node.w / 2.0;
    let head_y = node.y + 14.0;
    let _ = writeln!(
        svg,
        r##"    <circle cx="{cx:.1}" cy="{head_y:.1}" r="10" fill="#FFFFFF" stroke="#1E293B" stroke-width="1.6"/>"##
    );
    let _ = writeln!(
        svg,
        r##"    <line x1="{cx:.1}" y1="{:.1}" x2="{cx:.1}" y2="{:.1}" stroke="#1E293B" stroke-width="1.6"/>"##,
        head_y + 10.0,
        head_y + 34.0
    );
    let _ = writeln!(
        svg,
        r##"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#1E293B" stroke-width="1.6"/>"##,
        cx - 16.0,
        head_y + 19.0,
        cx + 16.0,
        head_y + 19.0
    );
    let _ = writeln!(
        svg,
        r##"    <path d="M {:.1} {:.1} L {cx:.1} {:.1} L {:.1} {:.1}" fill="none" stroke="#1E293B" stroke-width="1.6"/>"##,
        cx - 13.0,
        head_y + 52.0,
        head_y + 34.0,
        cx + 13.0,
        head_y + 52.0
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="12" font-weight="600" fill="#0F172A">{}</text>"##,
        node.y + node.h - 6.0,
        escape_xml(node_display_title(el, node))
    );
}

fn render_state_svg(svg: &mut String, node: &NodePresentation, el: Option<&SemanticElement>) {
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12" fill="#FFFFFF" stroke="#334155" stroke-width="1.6"/>"##,
        node.x, node.y, node.w, node.h
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="600" fill="#0F172A">{}</text>"##,
        node.x + node.w / 2.0,
        node.y + 22.0,
        escape_xml(node_display_title(el, node))
    );

    let mut lines = Vec::new();
    if let Some(beh) = el.and_then(|e| e.state_behaviors.as_ref()) {
        if let Some(entry) = &beh.entry {
            if !entry.trim().is_empty() {
                lines.push(format!("entry / {entry}"));
            }
        }
        if let Some(do_act) = &beh.do_activity {
            if !do_act.trim().is_empty() {
                lines.push(format!("do / {do_act}"));
            }
        }
        if let Some(exit) = &beh.exit {
            if !exit.trim().is_empty() {
                lines.push(format!("exit / {exit}"));
            }
        }
    }

    if !lines.is_empty() {
        let div_y = node.y + 32.0;
        let _ = writeln!(
            svg,
            r##"    <line x1="{:.1}" y1="{div_y:.1}" x2="{:.1}" y2="{div_y:.1}" stroke="#CBD5E1" stroke-width="1.1"/>"##,
            node.x,
            node.x + node.w
        );
        for (idx, line) in lines.iter().enumerate() {
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" font-size="11.5" fill="#334155">{}</text>"##,
                node.x + 12.0,
                div_y + 18.0 + idx as f64 * 20.0,
                escape_xml(line)
            );
        }
    }
}

fn render_er_table_svg(
    svg: &mut String,
    mode: ErDisplayMode,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let header_h = 34.0;
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="6" fill="#FFFFFF" stroke="#334155" stroke-width="1.6"/>"##,
        node.x, node.y, node.w, node.h
    );
    let _ = writeln!(
        svg,
        r##"    <path d="M {:.1} {:.1} H {:.1} V {:.1} H {:.1} Z" fill="#EEF2FF" stroke="#334155" stroke-width="1.2"/>"##,
        node.x,
        node.y,
        node.x + node.w,
        node.y + header_h,
        node.x
    );
    let table_title = match el {
        Some(e) => match mode {
            ErDisplayMode::Conceptual | ErDisplayMode::Logical => {
                e.logical_name.as_deref().unwrap_or(&e.name).to_string()
            }
            ErDisplayMode::Physical => e.name.clone(),
            ErDisplayMode::Both => match &e.logical_name {
                Some(ln) if !ln.trim().is_empty() && ln != &e.name => {
                    format!("{} ({ln})", e.name)
                }
                _ => e.name.clone(),
            },
        },
        None => node_display_title(el, node).to_string(),
    };
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12.5" font-weight="700" fill="#1E293B">{}</text>"##,
        node.x + node.w / 2.0,
        node.y + 22.0,
        escape_xml(&table_title)
    );

    if let Some(element) = el {
        for (idx, col) in element.columns.iter().enumerate() {
            let mut badge = String::new();
            if col.pk {
                badge.push_str("PK");
            }
            if col.fk {
                if !badge.is_empty() {
                    badge.push(',');
                }
                badge.push_str("FK");
            }
            let col_name = match mode {
                ErDisplayMode::Conceptual | ErDisplayMode::Logical => {
                    col.logical_name.as_deref().unwrap_or(&col.name)
                }
                ErDisplayMode::Physical => &col.name,
                ErDisplayMode::Both => &col.name,
            };
            let suffix = match (col.not_null, col.unique) {
                (true, true) => " [NN, UQ]",
                (true, false) => " [NN]",
                (false, true) => " [UQ]",
                (false, false) => "",
            };
            let text = if badge.is_empty() {
                format!("{col_name}: {}{suffix}", col.data_type)
            } else {
                format!("[{badge}] {col_name}: {}{suffix}", col.data_type)
            };
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" font-size="11.5" fill="#334155">{}</text>"##,
                node.x + 12.0,
                node.y + header_h + 18.0 + idx as f64 * 22.0,
                escape_xml(&text)
            );
        }
    }
}

/// 检查语义元素的 stereotypes 中是否包含指定构造型（忽略大小写及 `«»`/`<<>>`）。
fn has_stereotype(el: Option<&SemanticElement>, target: &str) -> bool {
    let Some(element) = el else {
        return false;
    };
    element.stereotypes.iter().any(|s| {
        let cleaned = s
            .trim()
            .trim_matches(|c| matches!(c, '«' | '»' | '<' | '>'))
            .trim();
        cleaned.eq_ignore_ascii_case(target)
    })
}

/// 检查语义关系的 stereotype 中是否包含指定修饰（忽略大小写及 `«»`/`<<>>`）。
fn rel_has_stereotype(rel: Option<&SemanticRelation>, target: &str) -> bool {
    let Some(r) = rel else {
        return false;
    };
    r.stereotype.as_deref().is_some_and(|s| {
        let cleaned = s
            .trim()
            .trim_matches(|c| matches!(c, '«' | '»' | '<' | '>'))
            .trim();
        cleaned.eq_ignore_ascii_case(target)
    })
}

/// 绘制 Chen 氏概念 ER 实体矩形（`stereotypes` 含 `"weak"` 时绘制双线外框）。
fn render_er_entity_svg(
    svg: &mut String,
    mode: ErDisplayMode,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let is_weak = has_stereotype(el, "weak");
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="3" fill="#FFFFFF" stroke="#1E293B" stroke-width="1.8"/>"##,
        node.x, node.y, node.w, node.h
    );
    if is_weak {
        let _ = writeln!(
            svg,
            r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="2" fill="none" stroke="#1E293B" stroke-width="1.2"/>"##,
            node.x + 4.0,
            node.y + 4.0,
            (node.w - 8.0).max(8.0),
            (node.h - 8.0).max(8.0)
        );
    }
    let title = match el {
        Some(e) => match mode {
            ErDisplayMode::Conceptual | ErDisplayMode::Logical => {
                e.logical_name.as_deref().unwrap_or(&e.name).to_string()
            }
            ErDisplayMode::Physical => e.name.clone(),
            ErDisplayMode::Both => match &e.logical_name {
                Some(ln) if !ln.trim().is_empty() && ln != &e.name => {
                    format!("{ln} ({})", e.name)
                }
                _ => e.name.clone(),
            },
        },
        None => node_display_title(el, node).to_string(),
    };
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="13" font-weight="700" fill="#0F172A">{}</text>"##,
        node.x + node.w / 2.0,
        node.y + node.h / 2.0 + 4.5,
        escape_xml(&title)
    );
}

/// 绘制 Chen 氏概念 ER 椭圆属性：
/// - `"pk"`：主码文字加下划线 `text-decoration="underline"`
/// - `"multivalued"`：双同心椭圆
/// - `"derived"`：虚线描边椭圆
fn render_er_attribute_svg(
    svg: &mut String,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let cx = node.x + node.w / 2.0;
    let cy = node.y + node.h / 2.0;
    let rx = (node.w / 2.0).max(16.0);
    let ry = (node.h / 2.0).max(12.0);
    let is_pk = has_stereotype(el, "pk");
    let is_multivalued = has_stereotype(el, "multivalued");
    let is_derived = has_stereotype(el, "derived");
    let dash_attr = if is_derived {
        r#" stroke-dasharray="5,3""#
    } else {
        ""
    };
    let _ = writeln!(
        svg,
        r##"    <ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{rx:.1}" ry="{ry:.1}" fill="#FFFDF5" stroke="#334155" stroke-width="1.5"{dash_attr}/>"##
    );
    if is_multivalued {
        let _ = writeln!(
            svg,
            r##"    <ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{:.1}" ry="{:.1}" fill="none" stroke="#334155" stroke-width="1.2"{dash_attr}/>"##,
            (rx - 4.5).max(8.0),
            (ry - 4.5).max(6.0)
        );
    }
    let text_deco = if is_pk {
        r#" text-decoration="underline" font-weight="700""#
    } else {
        r#" font-weight="500""#
    };
    let title = el
        .and_then(|e| e.logical_name.as_deref().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| node_display_title(el, node));
    let _ = writeln!(
        svg,
        r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="11.5"{text_deco} fill="#1E293B">{}</text>"##,
        cy + 4.0,
        escape_xml(title)
    );
}

/// 绘制 Chen 氏概念 ER 菱形联系（`stereotypes` 含 `"identifying"` 时绘制双菱形）。
fn render_er_relationship_svg(
    svg: &mut String,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let cx = node.x + node.w / 2.0;
    let cy = node.y + node.h / 2.0;
    let is_identifying = has_stereotype(el, "identifying");
    let _ = writeln!(
        svg,
        r##"    <polygon points="{cx:.1},{:.1} {:.1},{cy:.1} {cx:.1},{:.1} {:.1},{cy:.1}" fill="#EFF6FF" stroke="#1D4ED8" stroke-width="1.6"/>"##,
        node.y,
        node.x + node.w,
        node.y + node.h,
        node.x
    );
    if is_identifying {
        let inset_x = 6.0_f64.min(node.w * 0.16);
        let inset_y = 5.0_f64.min(node.h * 0.16);
        let _ = writeln!(
            svg,
            r##"    <polygon points="{cx:.1},{:.1} {:.1},{cy:.1} {cx:.1},{:.1} {:.1},{cy:.1}" fill="none" stroke="#1D4ED8" stroke-width="1.2"/>"##,
            node.y + inset_y,
            node.x + node.w - inset_x,
            node.y + node.h - inset_y,
            node.x + inset_x
        );
    }
    let title = el
        .and_then(|e| e.logical_name.as_deref().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| node_display_title(el, node));
    let _ = writeln!(
        svg,
        r##"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="12" font-weight="600" fill="#1E3A8A">{}</text>"##,
        cy + 4.0,
        escape_xml(title)
    );
}

/// 绘制 UML 部署节点（`SemanticKind::Node`）右上 45° 斜二测 3D 立方体轮廓。
fn render_deployment_node_svg(
    svg: &mut String,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let d = 8.0_f64.min(node.w * 0.18).min(node.h * 0.25);
    let fx = node.x;
    let fy = node.y + d;
    let fw = (node.w - d).max(20.0);
    let fh = (node.h - d).max(20.0);

    // 顶面与右侧面 45° 斜二测透视棱面
    let _ = writeln!(
        svg,
        r##"    <polygon class="uml-node-top" points="{fx:.1},{fy:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{fy:.1}" fill="#F1F5F9" stroke="#334155" stroke-width="1.4" stroke-linejoin="round"/>"##,
        fx + d,
        node.y,
        fx + fw + d,
        node.y,
        fx + fw
    );
    let _ = writeln!(
        svg,
        r##"    <polygon class="uml-node-side" points="{:.1},{fy:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="#E2E8F0" stroke="#334155" stroke-width="1.4" stroke-linejoin="round"/>"##,
        fx + fw,
        fx + fw + d,
        node.y,
        fx + fw + d,
        node.y + fh,
        fx + fw,
        fy + fh
    );
    let _ = writeln!(
        svg,
        r##"    <rect class="uml-node-front" x="{fx:.1}" y="{fy:.1}" width="{fw:.1}" height="{fh:.1}" fill="#FFFFFF" stroke="#334155" stroke-width="1.6"/>"##
    );

    let stereo = el.and_then(|e| e.stereotypes.first().map(String::as_str));
    if let Some(st) = stereo {
        let _ = writeln!(
            svg,
            r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="10.5" fill="#475569">&lt;&lt;{}&gt;&gt;</text>"##,
            fx + fw / 2.0,
            fy + 16.0,
            escape_xml(st)
        );
    }
    let title_y = if stereo.is_some() { fy + 34.0 } else { fy + 24.0 };
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{title_y:.1}" text-anchor="middle" font-size="12.5" font-weight="700" fill="#0F172A">{}</text>"##,
        fx + fw / 2.0,
        escape_xml(node_display_title(el, node))
    );
}

fn render_class_like_svg(
    svg: &mut String,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
    resolved: Option<SemanticKind>,
) {
    let _ = writeln!(
        svg,
        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="6" fill="#FFFFFF" stroke="#334155" stroke-width="1.6"/>"##,
        node.x, node.y, node.w, node.h
    );

    // UML 2.x Component：右上角绘制标准 16×16 小组件图标（白色填充主体与左侧两只遮断边框小耳）
    if resolved == Some(SemanticKind::Component) {
        let bx = node.x + node.w - 24.0;
        let by = node.y + 8.0;
        let _ = writeln!(
            svg,
            r##"    <g class="uml-component-icon">
      <rect x="{:.1}" y="{by:.1}" width="12.0" height="16.0" fill="#FFFFFF" stroke="#334155" stroke-width="1.2"/>
      <rect x="{bx:.1}" y="{:.1}" width="8.0" height="4.0" fill="#FFFFFF" stroke="#334155" stroke-width="1.2"/>
      <rect x="{bx:.1}" y="{:.1}" width="8.0" height="4.0" fill="#FFFFFF" stroke="#334155" stroke-width="1.2"/>
    </g>"##,
            bx + 4.0,
            by + 3.0,
            by + 9.0
        );
    }

    let default_stereo = match resolved {
        Some(SemanticKind::Interface) => Some("interface"),
        Some(SemanticKind::AbstractClass) => Some("abstract"),
        Some(SemanticKind::Enum) => Some("enumeration"),
        Some(SemanticKind::Service) => Some("service"),
        Some(SemanticKind::ValueObject) => Some("valueObject"),
        Some(SemanticKind::Component) => Some("component"),
        Some(SemanticKind::Artifact) => Some("artifact"),
        _ => None,
    };
    let stereo = el
        .and_then(|e| e.stereotypes.first().map(String::as_str))
        .or(default_stereo);

    let header_h = if stereo.is_some() { 48.0 } else { 34.0 };
    if let Some(st) = stereo {
        let _ = writeln!(
            svg,
            r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="10.5" fill="#475569">&lt;&lt;{}&gt;&gt;</text>"##,
            node.x + node.w / 2.0,
            node.y + 16.0,
            escape_xml(st)
        );
    }

    let is_abstract = resolved == Some(SemanticKind::AbstractClass) || has_stereotype(el, "abstract");
    let font_style = if is_abstract {
        r#" font-style="italic""#
    } else {
        ""
    };
    let title_y = if stereo.is_some() {
        node.y + 35.0
    } else {
        node.y + 22.0
    };
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{title_y:.1}" text-anchor="middle" font-size="13" font-weight="700"{font_style} fill="#0F172A">{}</text>"##,
        node.x + node.w / 2.0,
        escape_xml(node_display_title(el, node))
    );

    if node.view.collapsed {
        return;
    }

    let Some(element) = el else {
        return;
    };

    let mut cur_y = node.y + header_h;

    if node.view.show_attributes {
        let _ = writeln!(
            svg,
            r##"    <line x1="{:.1}" y1="{cur_y:.1}" x2="{:.1}" y2="{cur_y:.1}" stroke="#CBD5E1" stroke-width="1.2"/>"##,
            node.x,
            node.x + node.w
        );
        let attr_lines: Vec<String> =
            if element.kind == SemanticKind::Enum && !element.enum_literals.is_empty() {
                element.enum_literals.clone()
            } else {
                element
                    .attributes
                    .iter()
                    .filter(|a| !(node.view.hide_private && a.visibility == Visibility::Private))
                    .map(|a| {
                        format!(
                            "{} {}: {}",
                            visibility_symbol(a.visibility),
                            a.name,
                            a.data_type
                        )
                    })
                    .collect()
            };
        for (idx, line) in attr_lines.iter().enumerate() {
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" font-size="11.5" fill="#334155">{}</text>"##,
                node.x + 10.0,
                cur_y + 18.0 + idx as f64 * 20.0,
                escape_xml(line)
            );
        }
        cur_y += if attr_lines.is_empty() {
            18.0
        } else {
            attr_lines.len() as f64 * 20.0 + 12.0
        };
    }

    if node.view.show_operations {
        let _ = writeln!(
            svg,
            r##"    <line x1="{:.1}" y1="{cur_y:.1}" x2="{:.1}" y2="{cur_y:.1}" stroke="#CBD5E1" stroke-width="1.2"/>"##,
            node.x,
            node.x + node.w
        );
        let op_lines: Vec<String> = element
            .operations
            .iter()
            .filter(|op| !(node.view.hide_private && op.visibility == Visibility::Private))
            .map(|op| {
                let params = op
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, p.data_type))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "{} {}({}): {}",
                    visibility_symbol(op.visibility),
                    op.name,
                    params,
                    op.return_type
                )
            })
            .collect();
        for (idx, line) in op_lines.iter().enumerate() {
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" font-size="11.5" fill="#334155">{}</text>"##,
                node.x + 10.0,
                cur_y + 18.0 + idx as f64 * 20.0,
                escape_xml(line)
            );
        }
    }
}

/// 节点四边锚点朝向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandleSide {
    Top,
    Right,
    Bottom,
    Left,
}

impl HandleSide {
    fn normal(self) -> (f64, f64) {
        match self {
            Self::Top => (0.0, -1.0),
            Self::Right => (1.0, 0.0),
            Self::Bottom => (0.0, 1.0),
            Self::Left => (-1.0, 0.0),
        }
    }

    fn is_vertical_normal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

/// 根据 `source_handle` / `target_handle` 字符串解析节点边界精确锚点坐标及法线方向。
///
/// 支持 `top-1..3`、`right-1..3`、`bottom-1..3`、`left-1..3`、`t-top`、`s-bottom`、
/// 裸方向名（`top`/`right`/`bottom`/`left`）以及生命线锚点（`lifeline*`）。
fn resolve_handle_anchor(node: &NodePresentation, handle: &str) -> Option<(Point2D, HandleSide)> {
    let raw = handle.trim().to_ascii_lowercase();
    if raw.is_empty() {
        return None;
    }
    let trimmed = raw
        .strip_prefix("source-")
        .or_else(|| raw.strip_prefix("target-"))
        .or_else(|| raw.strip_prefix("s-"))
        .or_else(|| raw.strip_prefix("t-"))
        .unwrap_or(&raw);

    if trimmed == "lifeline" || trimmed.starts_with("lifeline-") {
        return Some((
            Point2D {
                x: node.x + node.w / 2.0,
                y: node.y + node.h / 2.0,
            },
            HandleSide::Right,
        ));
    }

    let (side_str, ratio) = match trimmed.split_once('-') {
        Some((s, idx_str)) => {
            let idx: usize = idx_str.parse().ok()?;
            let r = match idx {
                0 => 0.15,
                1 => 0.25,
                2 => 0.50,
                3 => 0.75,
                n => (n as f64 / (n as f64 + 1.0)).clamp(0.15, 0.85),
            };
            (s, r)
        }
        None => (trimmed, 0.5),
    };

    let (pt, side) = match side_str {
        "top" => (
            Point2D {
                x: node.x + node.w * ratio,
                y: node.y,
            },
            HandleSide::Top,
        ),
        "bottom" => (
            Point2D {
                x: node.x + node.w * ratio,
                y: node.y + node.h,
            },
            HandleSide::Bottom,
        ),
        "left" => (
            Point2D {
                x: node.x,
                y: node.y + node.h * ratio,
            },
            HandleSide::Left,
        ),
        "right" => (
            Point2D {
                x: node.x + node.w,
                y: node.y + node.h * ratio,
            },
            HandleSide::Right,
        ),
        _ => return None,
    };
    Some((pt, side))
}

/// 将折线顶点数列转换为带平滑圆角的 SVG `<path d="...">` 指令。
fn build_rounded_polyline_path(pts: &[Point2D], radius: f64) -> String {
    if pts.is_empty() {
        return String::new();
    }
    if pts.len() == 1 {
        return format!("M {:.1} {:.1}", pts[0].x, pts[0].y);
    }

    let mut d = format!("M {:.1} {:.1}", pts[0].x, pts[0].y);
    for i in 1..(pts.len() - 1) {
        let prev = pts[i - 1];
        let curr = pts[i];
        let next = pts[i + 1];

        let dx1 = curr.x - prev.x;
        let dy1 = curr.y - prev.y;
        let len1 = (dx1 * dx1 + dy1 * dy1).sqrt();

        let dx2 = next.x - curr.x;
        let dy2 = next.y - curr.y;
        let len2 = (dx2 * dx2 + dy2 * dy2).sqrt();

        let r = radius.min(len1 * 0.45).min(len2 * 0.45);
        if r < 0.5 || len1 < 1e-6 || len2 < 1e-6 {
            let _ = write!(d, " L {:.1} {:.1}", curr.x, curr.y);
            continue;
        }

        let in_x = curr.x - (dx1 / len1) * r;
        let in_y = curr.y - (dy1 / len1) * r;
        let out_x = curr.x + (dx2 / len2) * r;
        let out_y = curr.y + (dy2 / len2) * r;
        let _ = write!(
            d,
            " L {in_x:.1} {in_y:.1} Q {:.1} {:.1} {out_x:.1} {out_y:.1}",
            curr.x, curr.y
        );
    }

    let last = pts[pts.len() - 1];
    let _ = write!(d, " L {:.1} {:.1}", last.x, last.y);
    d
}

/// 为自环边（`source_node_id == target_node_id`）生成清晰的圆角矩形拐点与标签中心坐标。
fn build_self_loop_geometry(
    diag_kind: DiagramKind,
    src: &NodePresentation,
    edge: &EdgePresentation,
    src_active: bool,
) -> (Vec<Point2D>, Point2D) {
    if diag_kind == DiagramKind::Sequence {
        let y = edge.y_offset.unwrap_or(120.0);
        let scx = src.x + src.w / 2.0;
        let sx = scx + if src_active { 5.0 } else { 0.0 };
        let pts = vec![
            Point2D { x: sx, y },
            Point2D { x: sx + 44.0, y },
            Point2D {
                x: sx + 44.0,
                y: y + 26.0,
            },
            Point2D { x: sx, y: y + 26.0 },
        ];
        return (
            pts,
            Point2D {
                x: sx + 50.0,
                y: y + 16.5,
            },
        );
    }

    let src_anchor = edge
        .source_handle
        .as_deref()
        .and_then(|h| resolve_handle_anchor(src, h));
    let tgt_anchor = edge
        .target_handle
        .as_deref()
        .and_then(|h| resolve_handle_anchor(src, h));

    let (start, sside, mut end, eside) = match (src_anchor, tgt_anchor) {
        (Some((sp, ss)), Some((ep, es))) => (sp, ss, ep, es),
        (Some((sp, ss)), None) => {
            let (ep, es) = match ss {
                HandleSide::Top => (
                    Point2D {
                        x: src.x + src.w,
                        y: src.y + src.h * 0.25,
                    },
                    HandleSide::Right,
                ),
                HandleSide::Right => (
                    Point2D {
                        x: src.x + src.w * 0.75,
                        y: src.y,
                    },
                    HandleSide::Top,
                ),
                HandleSide::Bottom => (
                    Point2D {
                        x: src.x + src.w,
                        y: src.y + src.h * 0.75,
                    },
                    HandleSide::Right,
                ),
                HandleSide::Left => (
                    Point2D {
                        x: src.x + src.w * 0.25,
                        y: src.y,
                    },
                    HandleSide::Top,
                ),
            };
            (sp, ss, ep, es)
        }
        (None, Some((ep, es))) => {
            let (sp, ss) = match es {
                HandleSide::Right => (
                    Point2D {
                        x: src.x + src.w * 0.75,
                        y: src.y,
                    },
                    HandleSide::Top,
                ),
                HandleSide::Top => (
                    Point2D {
                        x: src.x + src.w,
                        y: src.y + src.h * 0.25,
                    },
                    HandleSide::Right,
                ),
                HandleSide::Bottom => (
                    Point2D {
                        x: src.x + src.w,
                        y: src.y + src.h * 0.75,
                    },
                    HandleSide::Right,
                ),
                HandleSide::Left => (
                    Point2D {
                        x: src.x + src.w * 0.25,
                        y: src.y,
                    },
                    HandleSide::Top,
                ),
            };
            (sp, ss, ep, es)
        }
        // 默认在节点右上角绘制清晰的矩形/圆角自环
        (None, None) => (
            Point2D {
                x: src.x + src.w * 0.75,
                y: src.y,
            },
            HandleSide::Top,
            Point2D {
                x: src.x + src.w,
                y: src.y + src.h * 0.25,
            },
            HandleSide::Right,
        ),
    };

    // 防止同一点句柄造成零长度退化线条
    if ((start.x - end.x).powi(2) + (start.y - end.y).powi(2)).sqrt() < 4.0 {
        match eside {
            HandleSide::Top | HandleSide::Bottom => {
                let candidate = start.x + 20.0;
                end.x = if candidate <= src.x + src.w - 4.0 {
                    candidate
                } else {
                    (start.x - 20.0).max(src.x + 4.0)
                };
            }
            HandleSide::Left | HandleSide::Right => {
                let candidate = start.y + 20.0;
                end.y = if candidate <= src.y + src.h - 4.0 {
                    candidate
                } else {
                    (start.y - 20.0).max(src.y + 4.0)
                };
            }
        }
    }

    let loop_out = 34.0;
    let (snx, sny) = sside.normal();
    let (enx, eny) = eside.normal();
    let p1 = Point2D {
        x: start.x + snx * loop_out,
        y: start.y + sny * loop_out,
    };
    let p2 = Point2D {
        x: end.x + enx * loop_out,
        y: end.y + eny * loop_out,
    };

    let pts = if sside == eside {
        vec![start, p1, p2, end]
    } else if sside.is_vertical_normal() != eside.is_vertical_normal() {
        let corner = if sside.is_vertical_normal() {
            Point2D { x: p2.x, y: p1.y }
        } else {
            Point2D { x: p1.x, y: p2.y }
        };
        vec![start, p1, corner, p2, end]
    } else {
        // 相对两边（如 Top <-> Bottom 或 Left <-> Right）沿外侧绕行
        if sside.is_vertical_normal() {
            let out_x = src.x + src.w + loop_out;
            vec![
                start,
                p1,
                Point2D { x: out_x, y: p1.y },
                Point2D { x: out_x, y: p2.y },
                p2,
                end,
            ]
        } else {
            let out_y = src.y - loop_out;
            vec![
                start,
                p1,
                Point2D { x: p1.x, y: out_y },
                Point2D { x: p2.x, y: out_y },
                p2,
                end,
            ]
        }
    };

    let label_pt = if pts.len() >= 5 {
        Point2D {
            x: (pts[1].x + pts[2].x) / 2.0,
            y: pts[1].y.min(pts[2].y) - 6.0,
        }
    } else {
        let mid = polyline_midpoint(&pts);
        Point2D {
            x: mid.x,
            y: mid.y - 6.0,
        }
    };
    (pts, label_pt)
}

/// 根据时序图消息的 `y_offset` 推算每条生命线上的激活区间列表 `[y_start, y_end]`。
fn compute_sequence_activations<'a>(
    diag: &'a DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
) -> BTreeMap<&'a str, Vec<(f64, f64)>> {
    let lifeline_ids: BTreeSet<&str> = diag
        .nodes
        .iter()
        .filter(|n| {
            let el = n.element_id.as_deref().and_then(|id| elements.get(id));
            is_sequence_lifeline(el, n)
        })
        .map(|n| n.id.as_str())
        .collect();

    let mut ordered_edges: Vec<(usize, &EdgePresentation, f64)> = diag
        .edges
        .iter()
        .enumerate()
        .map(|(idx, e)| (idx, e, e.y_offset.unwrap_or(120.0 + idx as f64 * 54.0)))
        .collect();
    ordered_edges.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));

    let mut raw_intervals: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();
    let mut active_stacks: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    let mut last_y_map: BTreeMap<&str, f64> = BTreeMap::new();

    for &(_, edge, y) in &ordered_edges {
        let s = edge.source_node_id.as_str();
        let t = edge.target_node_id.as_str();
        if !lifeline_ids.contains(s) || !lifeline_ids.contains(t) {
            continue;
        }
        last_y_map
            .entry(s)
            .and_modify(|v| *v = v.max(y))
            .or_insert(y);
        last_y_map
            .entry(t)
            .and_modify(|v| *v = v.max(y))
            .or_insert(y);

        if s == t {
            // 自调用占用 [y, y + 26.0] 激活段
            raw_intervals.entry(s).or_default().push((y, y + 26.0));
            last_y_map
                .entry(s)
                .and_modify(|v| *v = v.max(y + 26.0))
                .or_insert(y + 26.0);
        } else if edge.kind == RelationKind::ReturnMessage {
            if let Some(start_y) = active_stacks.get_mut(s).and_then(Vec::pop) {
                raw_intervals
                    .entry(s)
                    .or_default()
                    .push((start_y, y.max(start_y + 20.0)));
            }
            // 若调用方发出请求并等待此返回消息，确保调用方激活框延续到返回位置
            if let Some(caller_start) = active_stacks.get_mut(t).and_then(Vec::pop) {
                raw_intervals
                    .entry(t)
                    .or_default()
                    .push((caller_start, y.max(caller_start + 20.0)));
            }
        } else {
            // 同步/异步请求：调用方（若未激活）记录起点，被调用方进入激活状态
            let caller_stack = active_stacks.entry(s).or_default();
            if caller_stack.is_empty() {
                caller_stack.push(y);
            }
            active_stacks.entry(t).or_default().push(y);
        }
    }

    // 闭合尚未被 ReturnMessage 显式结束的激活帧
    for (nid, stack) in active_stacks {
        let end_y = last_y_map.get(nid).copied().unwrap_or(120.0) + 28.0;
        for start_y in stack {
            raw_intervals
                .entry(nid)
                .or_default()
                .push((start_y, end_y.max(start_y + 28.0)));
        }
    }

    // 合并同生命线上重叠或相邻的激活区间
    let mut merged: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();
    for (nid, mut spans) in raw_intervals {
        spans.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        let mut out: Vec<(f64, f64)> = Vec::new();
        for (s, e) in spans {
            if let Some(last) = out.last_mut() {
                if s <= last.1 + 4.0 {
                    last.1 = last.1.max(e);
                    continue;
                }
            }
            out.push((s, e));
        }
        merged.insert(nid, out);
    }
    merged
}

/// 内部调用栈帧，用于对齐 Astah `SequenceDiagramHelper` 的树形层级消息编号。
struct SeqCallFrame<'a> {
    caller: &'a str,
    callee: &'a str,
    seq: String,
    child_count: usize,
}

/// 计算时序图非返回消息的层级序号（`1`、`1.1`、`1.2`、`2`）。
///
/// 按 `y_offset` 升序扫描非 `NoteLink` 消息，配对 `SyncMessage` / `ReturnMessage`：
/// `ReturnMessage` 跳过不编号且不占号，仅触发调用栈回退配对。
fn compute_sequence_message_numbers<'a>(
    diag: &'a DiagramDocument,
) -> BTreeMap<&'a str, String> {
    let mut ordered_edges: Vec<(usize, &EdgePresentation, f64)> = diag
        .edges
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind != RelationKind::NoteLink)
        .map(|(idx, e)| (idx, e, e.y_offset.unwrap_or(120.0 + idx as f64 * 54.0)))
        .collect();
    ordered_edges.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));

    let mut numbers = BTreeMap::new();
    let mut call_stack: Vec<SeqCallFrame<'a>> = Vec::new();
    let mut top_counter: usize = 0;

    for &(_, edge, _) in &ordered_edges {
        let s = edge.source_node_id.as_str();
        let t = edge.target_node_id.as_str();

        if edge.kind == RelationKind::ReturnMessage {
            // 返回消息跳过不编号、不占号；从栈顶向下寻找匹配的调用帧并弹出
            if let Some(pos) = call_stack
                .iter()
                .rposition(|f| f.callee == s && f.caller == t)
                .or_else(|| call_stack.iter().rposition(|f| f.callee == s))
            {
                call_stack.truncate(pos);
            }
            continue;
        }

        let seq = if let Some(pos) = call_stack.iter().rposition(|f| f.callee == s) {
            call_stack.truncate(pos + 1);
            call_stack[pos].child_count += 1;
            format!("{}.{}", call_stack[pos].seq, call_stack[pos].child_count)
        } else {
            call_stack.clear();
            top_counter += 1;
            top_counter.to_string()
        };

        numbers.insert(edge.id.as_str(), seq.clone());

        if s != t {
            call_stack.push(SeqCallFrame {
                caller: s,
                callee: t,
                seq,
                child_count: 0,
            });
        }
    }

    numbers
}

/// 绘制时序图标准 10px 宽 `Activation` 激活矩形框。
fn render_sequence_activations_svg(
    svg: &mut String,
    node_map: &BTreeMap<&str, &NodePresentation>,
    activations: &BTreeMap<&str, Vec<(f64, f64)>>,
) {
    for (nid, spans) in activations {
        let Some(node) = node_map.get(nid) else {
            continue;
        };
        let cx = node.x + node.w / 2.0;
        let rect_x = cx - 5.0;
        for &(y0, y1) in spans {
            let h = (y1 - y0).max(16.0);
            let _ = writeln!(
                svg,
                r##"  <rect class="seq-activation" data-activation-lifeline="{}" x="{rect_x:.1}" y="{y0:.1}" width="10.0" height="{h:.1}" rx="1.5" fill="#EEF2FF" stroke="#334155" stroke-width="1.4"/>"##,
                escape_xml(nid)
            );
        }
    }
}

/// 判断给定纵坐标 `y` 是否命中指定生命线的任一激活条区间。
fn is_y_in_activation(
    activations: &BTreeMap<&str, Vec<(f64, f64)>>,
    node_id: &str,
    y: f64,
) -> bool {
    activations.get(node_id).is_some_and(|spans| {
        spans
            .iter()
            .any(|&(y0, y1)| y >= y0 - 1.5 && y <= y1 + 1.5)
    })
}

/// 剥离渲染编号格后正文中重复的 `"{code} "` 前缀。
fn strip_code_prefix<'a>(title: &'a str, code: Option<&str>) -> &'a str {
    let Some(c) = code.map(str::trim).filter(|s| !s.is_empty()) else {
        return title;
    };
    let prefix = format!("{c} ");
    title
        .strip_prefix(&prefix)
        .map(str::trim_start)
        .filter(|s| !s.is_empty())
        .unwrap_or(title)
}

/// 剥离时序图消息文本头部手写残留的 `^\d+(?:\.\d+)*[a-z]?:\s*` 前缀，避免出现双重序号。
fn strip_seq_number_prefix(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let start_digits = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start_digits {
        return raw;
    }
    while i < bytes.len() && bytes[i] == b'.' {
        let dot_pos = i;
        i += 1;
        let sub_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == sub_start {
            i = dot_pos;
            break;
        }
    }
    if i < bytes.len() && bytes[i].is_ascii_lowercase() {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b':' {
        i += 1;
        return raw[i..].trim_start();
    }
    raw
}

/// 查找折线中最长线段 `(start, end)` 与是否近似水平。
fn longest_polyline_segment(pts: &[Point2D]) -> (Point2D, Point2D, bool) {
    if pts.len() < 2 {
        let p = pts.first().copied().unwrap_or(Point2D { x: 0.0, y: 0.0 });
        return (p, p, true);
    }
    let mut best_a = pts[0];
    let mut best_b = pts[1];
    let mut best_len = -1.0_f64;
    for w in pts.windows(2) {
        let len = ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt();
        if len > best_len {
            best_len = len;
            best_a = w[0];
            best_b = w[1];
        }
    }
    let is_horiz = (best_b.x - best_a.x).abs() >= (best_b.y - best_a.y).abs();
    (best_a, best_b, is_horiz)
}

/// 计算每条非时序图非自环边的标签槽位 `(slot, total)`：
/// 1. 同无序节点对 `{min_id, max_id}` 的平行边分组；
/// 2. 对正交多段 `waypoints` 且共用同一水平/垂直走廊的邻近边合并入同走廊防撞槽位，错开标签位置。
fn compute_parallel_edge_slots(diag: &DiagramDocument) -> Vec<(usize, usize)> {
    let mut slots = vec![(0, 1); diag.edges.len()];
    if diag.kind == DiagramKind::Sequence {
        return slots;
    }
    let mut pair_groups: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (idx, edge) in diag.edges.iter().enumerate() {
        if edge.source_node_id == edge.target_node_id {
            continue;
        }
        let key = if edge.source_node_id <= edge.target_node_id {
            (edge.source_node_id.clone(), edge.target_node_id.clone())
        } else {
            (edge.target_node_id.clone(), edge.source_node_id.clone())
        };
        pair_groups.entry(key).or_default().push(idx);
    }
    for indices in pair_groups.values() {
        let total = indices.len();
        for (slot, &edge_idx) in indices.iter().enumerate() {
            slots[edge_idx] = (slot, total);
        }
    }

    // 对正交多段折线（未构成同无序节点对平行边的）按最长线段中点邻近走廊聚类，避免标签碰撞
    let mut ortho_mids: Vec<(usize, Point2D, bool)> = Vec::new();
    for (idx, edge) in diag.edges.iter().enumerate() {
        if edge.source_node_id == edge.target_node_id
            || edge.style != EdgeRouteStyle::Orthogonal
            || edge.waypoints.len() < 3
            || slots[idx].1 > 1
        {
            continue;
        }
        let (a, b, is_h) = longest_polyline_segment(&edge.waypoints);
        ortho_mids.push((
            idx,
            Point2D {
                x: (a.x + b.x) / 2.0,
                y: (a.y + b.y) / 2.0,
            },
            is_h,
        ));
    }

    let mut visited = vec![false; ortho_mids.len()];
    for i in 0..ortho_mids.len() {
        if visited[i] {
            continue;
        }
        visited[i] = true;
        let (_, pi, hi) = ortho_mids[i];
        let mut group = vec![ortho_mids[i].0];
        for j in (i + 1)..ortho_mids.len() {
            if visited[j] {
                continue;
            }
            let (_, pj, hj) = ortho_mids[j];
            if hi == hj && (pi.x - pj.x).abs() < 64.0 && (pi.y - pj.y).abs() < 42.0 {
                visited[j] = true;
                group.push(ortho_mids[j].0);
            }
        }
        if group.len() > 1 {
            let total = group.len();
            for (slot, edge_idx) in group.into_iter().enumerate() {
                slots[edge_idx] = (slot, total);
            }
        }
    }

    slots
}

fn rect_collision_area(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64), pad: f64) -> f64 {
    let ix0 = a.0.max(b.0 - pad);
    let iy0 = a.1.max(b.1 - pad);
    let ix1 = (a.0 + a.2).min(b.0 + b.2 + pad);
    let iy1 = (a.1 + a.3).min(b.1 + b.3 + pad);
    if ix1 > ix0 && iy1 > iy0 {
        (ix1 - ix0) * (iy1 - iy0)
    } else {
        0.0
    }
}

fn estimate_label_rect(
    x: f64,
    y: f64,
    label: &str,
    anchor_start: bool,
) -> (f64, f64, f64, f64) {
    let w = estimate_text_width(label, 6.8).max(16.0);
    let h = 15.0;
    let rx = if anchor_start { x } else { x - w / 2.0 };
    let ry = y - 11.5;
    (rx, ry, w, h)
}

fn mindmap_bezier_point_and_normal(
    p0: Point2D,
    p1: Point2D,
    t: f64,
) -> (Point2D, (f64, f64)) {
    let mx = (p0.x + p1.x) / 2.0;
    let c1 = Point2D { x: mx, y: p0.y };
    let c2 = Point2D { x: mx, y: p1.y };
    let mt = 1.0 - t;
    let pt = Point2D {
        x: mt.powi(3) * p0.x
            + 3.0 * mt.powi(2) * t * c1.x
            + 3.0 * mt * t.powi(2) * c2.x
            + t.powi(3) * p1.x,
        y: mt.powi(3) * p0.y
            + 3.0 * mt.powi(2) * t * c1.y
            + 3.0 * mt * t.powi(2) * c2.y
            + t.powi(3) * p1.y,
    };
    let dx = 3.0 * mt.powi(2) * (c1.x - p0.x)
        + 6.0 * mt * t * (c2.x - c1.x)
        + 3.0 * t.powi(2) * (p1.x - c2.x);
    let dy = 3.0 * mt.powi(2) * (c1.y - p0.y)
        + 6.0 * mt * t * (c2.y - c1.y)
        + 3.0 * t.powi(2) * (p1.y - c2.y);
    let len = (dx * dx + dy * dy).sqrt();
    let normal = if len > 1e-6 {
        (-dy / len, dx / len)
    } else {
        (0.0, 1.0)
    };
    (pt, normal)
}

fn polyline_point_and_normal_at_ratio(pts: &[Point2D], ratio: f64) -> (Point2D, (f64, f64)) {
    if pts.len() < 2 {
        let p = pts.first().copied().unwrap_or(Point2D { x: 0.0, y: 0.0 });
        return (p, (0.0, 1.0));
    }
    let mut seg_lens = Vec::with_capacity(pts.len() - 1);
    let mut total_len = 0.0;
    for w in pts.windows(2) {
        let len = ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt();
        seg_lens.push(len);
        total_len += len;
    }
    if total_len < 1e-6 {
        return (polyline_midpoint(pts), (0.0, 1.0));
    }
    let target = total_len * ratio.clamp(0.0, 1.0);
    let mut acc = 0.0;
    for (idx, &len) in seg_lens.iter().enumerate() {
        if acc + len >= target || idx + 1 == seg_lens.len() {
            let t = if len > 1e-6 {
                ((target - acc) / len).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let a = pts[idx];
            let b = pts[idx + 1];
            let pt = Point2D {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
            };
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let normal = if len > 1e-6 {
                if dx.abs() >= dy.abs() {
                    (0.0, 1.0)
                } else {
                    (1.0, 0.0)
                }
            } else {
                (0.0, 1.0)
            };
            return (pt, normal);
        }
        acc += len;
    }
    (polyline_midpoint(pts), (0.0, 1.0))
}

#[allow(clippy::too_many_arguments)]
fn render_edge_svg(
    svg: &mut String,
    diag: &DiagramDocument,
    edge: &EdgePresentation,
    rel: Option<&SemanticRelation>,
    elements: &BTreeMap<String, SemanticElement>,
    node_map: &BTreeMap<&str, &NodePresentation>,
    seq_activations: &BTreeMap<&str, Vec<(f64, f64)>>,
    seq_numbers: &BTreeMap<&str, String>,
    parallel_slot: (usize, usize),
    node_obstacle_rects: &[(f64, f64, f64, f64)],
    placed_label_rects: &mut Vec<(f64, f64, f64, f64)>,
) {
    let (Some(src), Some(tgt)) = (
        node_map.get(edge.source_node_id.as_str()),
        node_map.get(edge.target_node_id.as_str()),
    ) else {
        return;
    };

    let src_kind = resolve_node_kind(
        src.element_id.as_deref().and_then(|id| elements.get(id)),
        src,
    );
    let tgt_kind = resolve_node_kind(
        tgt.element_id.as_deref().and_then(|id| elements.get(id)),
        tgt,
    );

    let (slot, total) = parallel_slot;
    let is_self_loop = src.id == tgt.id;
    let (points, custom_label_pt, label_anchor_start) = if is_self_loop {
        let y = edge.y_offset.unwrap_or(120.0);
        let src_active =
            diag.kind == DiagramKind::Sequence && is_y_in_activation(seq_activations, &src.id, y);
        let (pts, lbl_pt) = build_self_loop_geometry(diag.kind, src, edge, src_active);
        (pts, Some(lbl_pt), diag.kind == DiagramKind::Sequence)
    } else if diag.kind == DiagramKind::Sequence {
        let y = edge
            .y_offset
            .unwrap_or_else(|| edge.waypoints.first().map(|p| p.y).unwrap_or(120.0));
        let scx = src.x + src.w / 2.0;
        let tcx = tgt.x + tgt.w / 2.0;
        let src_active = is_y_in_activation(seq_activations, &src.id, y);
        let tgt_active = is_y_in_activation(seq_activations, &tgt.id, y);
        let going_right = tcx >= scx;
        let sx = if src_active {
            scx + if going_right { 5.0 } else { -5.0 }
        } else {
            scx
        };
        let tx = if tgt_active {
            tcx + if going_right { -5.0 } else { 5.0 }
        } else {
            tcx
        };
        (
            vec![Point2D { x: sx, y }, Point2D { x: tx, y }],
            None,
            false,
        )
    } else if edge.waypoints.len() >= 2 {
        let mut pts = edge.waypoints.clone();
        if let Some((sp, _)) = edge
            .source_handle
            .as_deref()
            .and_then(|h| resolve_handle_anchor(src, h))
        {
            pts[0] = sp;
        }
        if let Some((ep, _)) = edge
            .target_handle
            .as_deref()
            .and_then(|h| resolve_handle_anchor(tgt, h))
        {
            if let Some(last) = pts.last_mut() {
                *last = ep;
            }
        }
        (pts, None, false)
    } else if total > 1 {
        // 未经自动布局的平行非自环边：沿规范节点对中心连线单位法向量错开
        let scx = src.x + src.w / 2.0;
        let scy = src.y + src.h / 2.0;
        let tcx = tgt.x + tgt.w / 2.0;
        let tcy = tgt.y + tgt.h / 2.0;
        let (c0x, c0y, c1x, c1y) = if src.id <= tgt.id {
            (scx, scy, tcx, tcy)
        } else {
            (tcx, tcy, scx, scy)
        };
        let vx = c1x - c0x;
        let vy = c1y - c0y;
        let len = (vx * vx + vy * vy).sqrt();
        let (nx, ny) = if len > 1e-6 {
            (-vy / len, vx / len)
        } else {
            (0.0, 1.0)
        };
        let offset = (slot as f64 - (total as f64 - 1.0) / 2.0) * 24.0;
        let c1 = Point2D {
            x: scx + (tcx - scx) * 0.28 + nx * offset,
            y: scy + (tcy - scy) * 0.28 + ny * offset,
        };
        let c2 = Point2D {
            x: scx + (tcx - scx) * 0.72 + nx * offset,
            y: scy + (tcy - scy) * 0.72 + ny * offset,
        };
        let start = edge
            .source_handle
            .as_deref()
            .and_then(|h| resolve_handle_anchor(src, h))
            .map(|(p, _)| p)
            .unwrap_or_else(|| clip_ray_to_node(scx, scy, c1.x, c1.y, src, src_kind));
        let end = edge
            .target_handle
            .as_deref()
            .and_then(|h| resolve_handle_anchor(tgt, h))
            .map(|(p, _)| p)
            .unwrap_or_else(|| clip_ray_to_node(tcx, tcy, c2.x, c2.y, tgt, tgt_kind));
        (vec![start, c1, c2, end], None, false)
    } else {
        let scx = src.x + src.w / 2.0;
        let scy = src.y + src.h / 2.0;
        let tcx = tgt.x + tgt.w / 2.0;
        let tcy = tgt.y + tgt.h / 2.0;
        let src_anchor = edge
            .source_handle
            .as_deref()
            .and_then(|h| resolve_handle_anchor(src, h));
        let tgt_anchor = edge
            .target_handle
            .as_deref()
            .and_then(|h| resolve_handle_anchor(tgt, h));
        let p_tgt_hint = tgt_anchor
            .map(|(p, _)| p)
            .unwrap_or(Point2D { x: tcx, y: tcy });
        let p_src_hint = src_anchor
            .map(|(p, _)| p)
            .unwrap_or(Point2D { x: scx, y: scy });
        let start = src_anchor
            .map(|(p, _)| p)
            .unwrap_or_else(|| clip_ray_to_node(scx, scy, p_tgt_hint.x, p_tgt_hint.y, src, src_kind));
        let end = tgt_anchor
            .map(|(p, _)| p)
            .unwrap_or_else(|| clip_ray_to_node(tcx, tcy, p_src_hint.x, p_src_hint.y, tgt, tgt_kind));
        (vec![start, end], None, false)
    };

    let is_dashed = matches!(
        edge.kind,
        RelationKind::Dependency
            | RelationKind::Realization
            | RelationKind::Include
            | RelationKind::Extend
            | RelationKind::ReturnMessage
            | RelationKind::NoteLink
            | RelationKind::Derive
            | RelationKind::Satisfy
            | RelationKind::Verify
            | RelationKind::Trace
            | RelationKind::ErNonIdentifying
    );
    let dash_attr = if is_dashed {
        r#" stroke-dasharray="6,4""#
    } else {
        ""
    };

    let is_total_er_link =
        edge.kind == RelationKind::ErLink && rel_has_stereotype(rel, "total");

    let (marker_start, marker_end) = edge_svg_markers(edge.kind, rel);
    let ms_attr = marker_start
        .map(|m| format!(r#" marker-start="url(#{m})""#))
        .unwrap_or_default();
    let me_attr = marker_end
        .map(|m| format!(r#" marker-end="url(#{m})""#))
        .unwrap_or_default();

    let _ = writeln!(svg, r#"  <g data-edge-id="{}">"#, escape_xml(&edge.id));
    let is_mindmap_bezier =
        diag.kind == DiagramKind::MindMap && !is_self_loop && points.len() == 2;
    if is_self_loop {
        let d_attr = build_rounded_polyline_path(&points, 8.0);
        let _ = writeln!(
            svg,
            r##"    <path d="{d_attr}" fill="none" stroke="#334155" stroke-width="1.5"{dash_attr}{ms_attr}{me_attr}/>"##
        );
    } else if is_mindmap_bezier {
        let p0 = points[0];
        let p1 = points[1];
        let mx = (p0.x + p1.x) / 2.0;
        let d_attr = format!(
            "M {:.1} {:.1} C {:.1} {:.1}, {:.1} {:.1}, {:.1} {:.1}",
            p0.x, p0.y, mx, p0.y, mx, p1.y, p1.x, p1.y
        );
        let _ = writeln!(
            svg,
            r##"    <path d="{d_attr}" fill="none" stroke="#334155" stroke-width="1.5"{dash_attr}{ms_attr}{me_attr}/>"##
        );
    } else {
        let pts_attr = points
            .iter()
            .map(|p| format!("{:.1},{:.1}", p.x, p.y))
            .collect::<Vec<_>>()
            .join(" ");
        if is_total_er_link {
            // 全参与关系绘制双实线（底层宽线 + 中心底色镂空线）
            let _ = writeln!(
                svg,
                r##"    <polyline points="{pts_attr}" fill="none" stroke="#334155" stroke-width="4.6"/>"##
            );
            let _ = writeln!(
                svg,
                r##"    <polyline points="{pts_attr}" fill="none" stroke="#FAFBFD" stroke-width="1.8"/>"##
            );
        } else {
            let _ = writeln!(
                svg,
                r##"    <polyline points="{pts_attr}" fill="none" stroke="#334155" stroke-width="1.5"{dash_attr}{ms_attr}{me_attr}/>"##
            );
        }
    }

    let raw_label = if diag.kind == DiagramKind::MindMap && edge.kind == RelationKind::Derive {
        let mut lbl = rel
            .and_then(|r| {
                r.logical_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        let nm = r.name.trim();
                        if !nm.is_empty() { Some(nm) } else { None }
                    })
            })
            .unwrap_or(edge.label.trim())
            .to_string();
        if let Some(guard) = rel.and_then(|r| r.guard.as_deref()) {
            let clean_g = guard.trim().trim_matches(&['[', ']'][..]).trim();
            if !clean_g.is_empty() && !lbl.contains(clean_g) {
                if lbl.is_empty() {
                    lbl = format!("[{clean_g}]");
                } else {
                    lbl = format!("{lbl} [{clean_g}]");
                }
            }
        }
        lbl
    } else {
        compose_edge_label(edge, rel)
    };
    let full_label = if diag.kind == DiagramKind::Sequence && !raw_label.is_empty() {
        if let Some(seq) = seq_numbers.get(edge.id.as_str()) {
            let cleaned = strip_seq_number_prefix(&raw_label);
            if cleaned.is_empty() {
                format!("{seq}:")
            } else {
                format!("{seq}: {cleaned}")
            }
        } else {
            raw_label
        }
    } else {
        raw_label
    };
    if !full_label.is_empty() {
        const LABEL_TS: [f64; 3] = [0.32, 0.5, 0.68];
        let (default_x, default_y) = if let Some(lp) = custom_label_pt {
            (lp.x, lp.y)
        } else if edge.style == EdgeRouteStyle::Orthogonal && points.len() >= 3 {
            // 正交多段折线取最长线段，并根据平行/同走廊轨道号在 [0.32, 0.5, 0.68] 错开 t
            let (seg_a, seg_b, is_horiz) = longest_polyline_segment(&points);
            let t = if total <= 1 {
                0.5
            } else if total == 2 {
                if slot == 0 { 0.32 } else { 0.68 }
            } else {
                LABEL_TS[slot % 3]
            };
            let px = seg_a.x + (seg_b.x - seg_a.x) * t;
            let py = seg_a.y + (seg_b.y - seg_a.y) * t;
            if total > 1 {
                if is_horiz {
                    let y_shift = if slot % 2 == 0 { -7.0 } else { 12.0 };
                    (px, py + y_shift)
                } else {
                    let x_shift = if slot % 2 == 0 { -8.0 } else { 8.0 };
                    (px + x_shift, py)
                }
            } else if is_horiz {
                (px, py - 6.0)
            } else {
                (px, py - 4.0)
            }
        } else if total > 1 {
            // 平行直线边标签沿路径总长按槽位比例 [0.32, 0.5, 0.68] 交错分布，确保绝对不重叠
            let ratio = if total == 2 {
                if slot == 0 { 0.32 } else { 0.68 }
            } else {
                LABEL_TS[slot % 3]
            };
            let pt = polyline_point_at_ratio(&points, ratio);
            let y_shift = if slot % 2 == 0 { -8.0 } else { 13.0 };
            (pt.x, pt.y + y_shift)
        } else {
            let mid = polyline_midpoint(&points);
            let ly = if diag.kind == DiagramKind::Sequence {
                mid.y - 7.0
            } else {
                mid.y - 6.0
            };
            (mid.x, ly)
        };

        let mut candidates: Vec<(f64, f64)> = vec![(default_x, default_y)];
        if is_self_loop {
            for dy in [-16.0, 16.0, -28.0, 28.0] {
                candidates.push((default_x, default_y + dy));
            }
        } else {
            for ratio in [0.5, 0.36, 0.64, 0.25, 0.75, 0.15, 0.85] {
                let (pt, (nx, ny)) = if is_mindmap_bezier {
                    mindmap_bezier_point_and_normal(points[0], points[1], ratio)
                } else {
                    polyline_point_and_normal_at_ratio(&points, ratio)
                };
                for off in [0.0, -16.0, 16.0, -28.0, 28.0] {
                    if off == 0.0 {
                        candidates.push((pt.x, pt.y - 6.0));
                    } else {
                        candidates.push((pt.x + nx * off, pt.y + ny * off + 4.0));
                    }
                }
            }
            for ratio in [0.5, 0.36, 0.64, 0.25, 0.75] {
                let (pt, (nx, ny)) = if is_mindmap_bezier {
                    mindmap_bezier_point_and_normal(points[0], points[1], ratio)
                } else {
                    polyline_point_and_normal_at_ratio(&points, ratio)
                };
                for off in [-42.0, 42.0] {
                    candidates.push((pt.x + nx * off, pt.y + ny * off + 4.0));
                }
            }
        }

        let eval_label_collisions = |rect: (f64, f64, f64, f64)| -> (usize, f64) {
            let mut count = 0usize;
            let mut area = 0.0f64;
            for &placed in placed_label_rects.iter() {
                let a = rect_collision_area(rect, placed, 2.0);
                if a > 0.0 {
                    count += 1;
                    area += a;
                }
            }
            if diag.kind != DiagramKind::Sequence {
                for &obs in node_obstacle_rects {
                    let a = rect_collision_area(rect, obs, 3.0);
                    if a > 0.0 {
                        count += 1;
                        area += a;
                    }
                }
            }
            (count, area)
        };

        let mut best_pos = (default_x, default_y);
        let mut best_rect = estimate_label_rect(default_x, default_y, &full_label, label_anchor_start);
        let mut best_score = (usize::MAX, f64::INFINITY);
        for (cx, cy) in candidates {
            let rect = estimate_label_rect(cx, cy, &full_label, label_anchor_start);
            let (cnt, area) = eval_label_collisions(rect);
            if cnt == 0 {
                best_pos = (cx, cy);
                best_rect = rect;
                break;
            }
            if cnt < best_score.0 || (cnt == best_score.0 && area < best_score.1) {
                best_score = (cnt, area);
                best_pos = (cx, cy);
                best_rect = rect;
            }
        }
        placed_label_rects.push(best_rect);

        let (label_x, label_y) = best_pos;
        let anchor = if label_anchor_start { "start" } else { "middle" };
        let _ = writeln!(
            svg,
            r##"    <text x="{label_x:.1}" y="{label_y:.1}" text-anchor="{anchor}" font-size="11" fill="#1E293B" paint-order="stroke" stroke="#FAFBFD" stroke-width="3">{}</text>"##,
            escape_xml(&full_label)
        );
    }

    if let Some(sl) = &edge.source_label {
        if !sl.trim().is_empty() && points.len() >= 2 {
            let p = points[0];
            let sx = p.x + 8.0;
            let sy = p.y - 6.0;
            placed_label_rects.push(estimate_label_rect(sx, sy, sl, true));
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" font-size="10.5" fill="#475569">{}</text>"##,
                sx,
                sy,
                escape_xml(sl)
            );
        }
    }
    if let Some(tl) = &edge.target_label {
        if !tl.trim().is_empty() && points.len() >= 2 {
            let p = points[points.len() - 1];
            let tx = p.x + 8.0;
            let ty = p.y - 6.0;
            placed_label_rects.push(estimate_label_rect(tx, ty, tl, true));
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" font-size="10.5" fill="#475569">{}</text>"##,
                tx,
                ty,
                escape_xml(tl)
            );
        }
    }

    svg.push_str("  </g>\n");
}

/// 按节点几何形状（椭圆、菱形、圆或矩形）计算从中心 `(cx, cy)` 射向 `(tx, ty)` 的精确边界交点，
/// 确保斜向连线与箭头严丝合缝贴在轮廓边缘而不悬空或穿透。
fn clip_ray_to_node(
    cx: f64,
    cy: f64,
    tx: f64,
    ty: f64,
    node: &NodePresentation,
    kind: Option<SemanticKind>,
) -> Point2D {
    let dx = tx - cx;
    let dy = ty - cy;
    if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
        return Point2D { x: cx, y: cy };
    }
    match kind {
        Some(SemanticKind::UseCase | SemanticKind::ErAttribute) => {
            let rx = (node.w / 2.0).max(1.0);
            let ry = (node.h / 2.0).max(1.0);
            let denom = ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt();
            let t = if denom > 1e-9 { 1.0 / denom } else { 0.0 };
            Point2D {
                x: cx + dx * t,
                y: cy + dy * t,
            }
        }
        Some(SemanticKind::Decision | SemanticKind::ChoiceState | SemanticKind::ErRelationship) => {
            let hw = (node.w / 2.0).max(1.0);
            let hh = (node.h / 2.0).max(1.0);
            let denom = dx.abs() / hw + dy.abs() / hh;
            let t = if denom > 1e-9 { 1.0 / denom } else { 0.0 };
            Point2D {
                x: cx + dx * t,
                y: cy + dy * t,
            }
        }
        Some(
            SemanticKind::InitialNode
            | SemanticKind::InitialState
            | SemanticKind::FinalNode
            | SemanticKind::FinalState
            | SemanticKind::DfdAnchor,
        ) => {
            let r = match kind {
                Some(SemanticKind::InitialNode | SemanticKind::InitialState) => {
                    (node.w.min(node.h) / 2.0 - 2.0).max(8.0)
                }
                Some(SemanticKind::FinalNode | SemanticKind::FinalState) => {
                    (node.w.min(node.h) / 2.0 - 2.0).max(10.0)
                }
                _ => (node.w.min(node.h) / 2.0 - 2.0).max(12.0),
            };
            let len = (dx * dx + dy * dy).sqrt();
            let t = if len > 1e-9 { r / len } else { 0.0 };
            Point2D {
                x: cx + dx * t,
                y: cy + dy * t,
            }
        }
        _ => clip_ray_to_rect(cx, cy, tx, ty, node),
    }
}

fn clip_ray_to_rect(cx: f64, cy: f64, tx: f64, ty: f64, r: &NodePresentation) -> Point2D {
    let dx = tx - cx;
    let dy = ty - cy;
    if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
        return Point2D { x: cx, y: cy };
    }
    let hw = (r.w / 2.0).max(1.0);
    let hh = (r.h / 2.0).max(1.0);
    let scale_x = if dx.abs() > 1e-6 {
        hw / dx.abs()
    } else {
        f64::INFINITY
    };
    let scale_y = if dy.abs() > 1e-6 {
        hh / dy.abs()
    } else {
        f64::INFINITY
    };
    let t = scale_x.min(scale_y);
    Point2D {
        x: cx + dx * t,
        y: cy + dy * t,
    }
}

fn polyline_midpoint(pts: &[Point2D]) -> Point2D {
    if pts.is_empty() {
        return Point2D { x: 0.0, y: 0.0 };
    }
    if pts.len() == 1 {
        return pts[0];
    }
    let mid_idx = (pts.len() - 1) / 2;
    let a = pts[mid_idx];
    let b = pts[mid_idx + 1];
    Point2D {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
    }
}

fn polyline_point_at_ratio(pts: &[Point2D], ratio: f64) -> Point2D {
    if pts.is_empty() {
        return Point2D { x: 0.0, y: 0.0 };
    }
    if pts.len() == 1 {
        return pts[0];
    }
    let mut seg_lens = Vec::with_capacity(pts.len() - 1);
    let mut total_len = 0.0;
    for w in pts.windows(2) {
        let len = ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt();
        seg_lens.push(len);
        total_len += len;
    }
    if total_len < 1e-6 {
        return polyline_midpoint(pts);
    }
    let target = total_len * ratio.clamp(0.0, 1.0);
    let mut acc = 0.0;
    for (idx, &len) in seg_lens.iter().enumerate() {
        if acc + len >= target || idx + 1 == seg_lens.len() {
            let t = if len > 1e-6 {
                ((target - acc) / len).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let a = pts[idx];
            let b = pts[idx + 1];
            return Point2D {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
            };
        }
        acc += len;
    }
    polyline_midpoint(pts)
}

fn er_marker_name(card: ErCardinality) -> &'static str {
    match card {
        ErCardinality::One => "crows-one",
        ErCardinality::ZeroOne => "crows-zero-one",
        ErCardinality::OneMany => "crows-one-many",
        ErCardinality::ZeroMany => "crows-zero-many",
    }
}

fn edge_svg_markers(
    kind: RelationKind,
    rel: Option<&SemanticRelation>,
) -> (Option<&'static str>, Option<&'static str>) {
    match kind {
        RelationKind::Generalization | RelationKind::Realization | RelationKind::ErSubtype => {
            (None, Some("arrow-hollow-triangle"))
        }
        RelationKind::Composition => (Some("diamond-filled"), None),
        RelationKind::Aggregation => (Some("diamond-hollow"), None),
        RelationKind::SyncMessage => (None, Some("arrow-solid")),
        RelationKind::Association => {
            let nav = rel.and_then(|r| r.target_end.navigable).unwrap_or(true);
            if nav {
                (None, Some("arrow-open"))
            } else {
                (None, None)
            }
        }
        RelationKind::Dependency
        | RelationKind::Include
        | RelationKind::Extend
        | RelationKind::AsyncMessage
        | RelationKind::ReturnMessage
        | RelationKind::Transition
        | RelationKind::ControlFlow
        | RelationKind::DataFlow
        | RelationKind::Derive
        | RelationKind::Satisfy
        | RelationKind::Verify
        | RelationKind::Trace => (None, Some("arrow-open")),
        RelationKind::ErIdentifying | RelationKind::ErNonIdentifying => {
            let start = rel
                .and_then(|r| r.source_end.cardinality)
                .map(er_marker_name)
                .or(Some("crows-one"));
            let end = rel
                .and_then(|r| r.target_end.cardinality)
                .map(er_marker_name)
                .or(Some("crows-zero-many"));
            (start, end)
        }
        RelationKind::ErManyToMany => {
            let start = rel
                .and_then(|r| r.source_end.cardinality)
                .map(er_marker_name)
                .or(Some("crows-zero-many"));
            let end = rel
                .and_then(|r| r.target_end.cardinality)
                .map(er_marker_name)
                .or(Some("crows-zero-many"));
            (start, end)
        }
        RelationKind::ErLink | RelationKind::NoteLink => (None, None),
    }
}

fn compose_edge_label(edge: &EdgePresentation, rel: Option<&SemanticRelation>) -> String {
    let mut parts = Vec::new();
    match edge.kind {
        RelationKind::Include => parts.push("<<include>>".to_string()),
        RelationKind::Extend => parts.push("<<extend>>".to_string()),
        RelationKind::Derive => parts.push("<<derive>>".to_string()),
        RelationKind::Satisfy => parts.push("<<satisfy>>".to_string()),
        RelationKind::Verify => parts.push("<<verify>>".to_string()),
        RelationKind::Trace => parts.push("<<trace>>".to_string()),
        RelationKind::ErLink => {
            if let Some(st) = rel.and_then(|r| r.stereotype.as_deref()) {
                let cleaned = st.trim();
                if !cleaned.is_empty() && !cleaned.eq_ignore_ascii_case("total") {
                    parts.push(format!("<<{cleaned}>>"));
                }
            }
        }
        _ => {
            if let Some(st) = rel.and_then(|r| r.stereotype.as_deref()) {
                if !st.trim().is_empty() {
                    parts.push(format!("<<{st}>>"));
                }
            }
        }
    }
    let main_text = rel
        .and_then(|r| {
            r.logical_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            let lbl = edge.label.trim();
            if !lbl.is_empty() {
                Some(lbl)
            } else {
                None
            }
        })
        .or_else(|| {
            rel.map(|r| r.name.trim())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("");
    if !main_text.is_empty() {
        parts.push(main_text.to_string());
    }
    if let Some(guard) = rel.and_then(|r| r.guard.as_deref()) {
        let clean_guard = guard.trim().trim_matches(&['[', ']'][..]).trim();
        let norm_main = main_text.trim().trim_matches(&['[', ']'][..]).trim();
        if !clean_guard.is_empty()
            && !norm_main
                .to_ascii_lowercase()
                .contains(&clean_guard.to_ascii_lowercase())
        {
            parts.push(format!("[{clean_guard}]"));
        }
    }
    if let Some(eff) = rel.and_then(|r| r.effect.as_deref()) {
        if !eff.trim().is_empty() {
            parts.push(format!("/ {eff}"));
        }
    }
    parts.join(" ")
}

/// 按 [`DiagramKind`] 导出标准 Mermaid 文本。
///
/// - `Class` -> `classDiagram`
/// - `Sequence` -> `sequenceDiagram`
/// - `StateMachine` -> `stateDiagram-v2`
/// - `EntityRelationship` -> `erDiagram`
/// - `Timing` -> `gantt`
/// - `Matrix` -> `flowchart LR`
/// - 其余图种 -> `flowchart TD`
pub fn export_mermaid(doc: &ProjectDocument, diagram_id: &str) -> Result<String, String> {
    let diag = doc
        .diagrams
        .get(diagram_id)
        .ok_or_else(|| format!("Diagram not found: `{diagram_id}`"))?;

    match diag.kind {
        DiagramKind::Class => Ok(export_mermaid_class(doc, diag)),
        DiagramKind::Sequence => Ok(export_mermaid_sequence(doc, diag)),
        DiagramKind::StateMachine => Ok(export_mermaid_state(doc, diag)),
        DiagramKind::EntityRelationship => Ok(export_mermaid_er(doc, diag)),
        DiagramKind::Timing => Ok(export_mermaid_timing(doc, diag)),
        DiagramKind::Matrix => Ok(export_mermaid_matrix(doc, diag)),
        _ => Ok(export_mermaid_flowchart(doc, diag)),
    }
}

/// 将任意节点 ID 清洗为 Mermaid 合法标识符。
fn mermaid_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        out.insert_str(0, "n_");
    }
    out
}

/// 转义 Mermaid 标签内的双引号与换行。
fn escape_mermaid_label(raw: &str) -> String {
    raw.replace('"', "'").replace(['\r', '\n'], " ")
}

fn export_mermaid_class(doc: &ProjectDocument, diag: &DiagramDocument) -> String {
    let mut out = String::from("classDiagram\n");
    let mut id_map: BTreeMap<&str, String> = BTreeMap::new();

    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        let title = node_display_title(el, node);
        let ident_src = el
            .map(|e| e.name.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(title);
        let cid = mermaid_ident(ident_src);
        let base_cid = if cid.chars().all(|c| c == '_') {
            mermaid_ident(&node.id)
        } else {
            cid
        };
        // 避免不同节点重名碰撞
        let unique_cid = if id_map.values().any(|v| v == &base_cid) {
            format!("{base_cid}_{}", mermaid_ident(&node.id))
        } else {
            base_cid
        };
        id_map.insert(node.id.as_str(), unique_cid.clone());

        let _ = writeln!(
            out,
            "    class {unique_cid}[\"{}\"] {{",
            escape_mermaid_label(title)
        );
        if let Some(element) = el {
            match element.kind {
                SemanticKind::Interface => {
                    let _ = writeln!(out, "        <<interface>>");
                }
                SemanticKind::AbstractClass => {
                    let _ = writeln!(out, "        <<abstract>>");
                }
                SemanticKind::Enum => {
                    let _ = writeln!(out, "        <<enumeration>>");
                }
                SemanticKind::Service => {
                    let _ = writeln!(out, "        <<service>>");
                }
                _ => {
                    for st in &element.stereotypes {
                        let _ = writeln!(out, "        <<{}>>", escape_mermaid_label(st));
                    }
                }
            }
            for lit in &element.enum_literals {
                let _ = writeln!(out, "        {}", escape_mermaid_label(lit));
            }
            for attr in &element.attributes {
                let _ = writeln!(
                    out,
                    "        {}{} {}",
                    visibility_symbol(attr.visibility),
                    escape_mermaid_label(&attr.data_type),
                    escape_mermaid_label(&attr.name)
                );
            }
            for op in &element.operations {
                let params = op
                    .params
                    .iter()
                    .map(|p| format!("{} {}", p.data_type, p.name))
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = writeln!(
                    out,
                    "        {}{}({}) {}",
                    visibility_symbol(op.visibility),
                    escape_mermaid_label(&op.name),
                    escape_mermaid_label(&params),
                    escape_mermaid_label(&op.return_type)
                );
            }
        }
        out.push_str("    }\n");
    }

    for edge in &diag.edges {
        let (Some(src), Some(tgt)) = (
            id_map.get(edge.source_node_id.as_str()),
            id_map.get(edge.target_node_id.as_str()),
        ) else {
            continue;
        };
        let rel = edge
            .relation_id
            .as_deref()
            .and_then(|id| doc.relations.get(id));
        let label = compose_edge_label(edge, rel);
        let (lhs, op, rhs) = match edge.kind {
            RelationKind::Generalization => (tgt, "<|--", src),
            RelationKind::Realization => (tgt, "<|..", src),
            RelationKind::Composition => (src, "*--", tgt),
            RelationKind::Aggregation => (src, "o--", tgt),
            RelationKind::Dependency => (src, "..>", tgt),
            RelationKind::Association => (src, "-->", tgt),
            _ => (src, "--", tgt),
        };
        if label.is_empty() {
            let _ = writeln!(out, "    {lhs} {op} {rhs}");
        } else {
            let _ = writeln!(
                out,
                "    {lhs} {op} {rhs} : {}",
                escape_mermaid_label(&label)
            );
        }
    }

    out
}

fn export_mermaid_sequence(doc: &ProjectDocument, diag: &DiagramDocument) -> String {
    let mut out = String::from("sequenceDiagram\n");
    let mut participants: Vec<&NodePresentation> = diag
        .nodes
        .iter()
        .filter(|n| {
            let el = n.element_id.as_deref().and_then(|id| doc.elements.get(id));
            is_sequence_lifeline(el, n)
        })
        .collect();
    participants.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.id.cmp(&b.id)));

    let mut id_map: BTreeMap<&str, String> = BTreeMap::new();
    for node in &participants {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        let pid = mermaid_ident(&node.id);
        let title = escape_mermaid_label(node_display_title(el, node));
        let decl = if resolve_node_kind(el, node) == Some(SemanticKind::Actor) {
            "actor"
        } else {
            "participant"
        };
        let _ = writeln!(out, "    {decl} {pid} as {title}");
        id_map.insert(node.id.as_str(), pid);
    }

    let mut ordered_edges: Vec<&EdgePresentation> = diag.edges.iter().collect();
    ordered_edges.sort_by(|a, b| {
        let ya = a.y_offset.unwrap_or(f64::INFINITY);
        let yb = b.y_offset.unwrap_or(f64::INFINITY);
        ya.total_cmp(&yb).then_with(|| a.id.cmp(&b.id))
    });

    for edge in ordered_edges {
        let (Some(src), Some(tgt)) = (
            id_map.get(edge.source_node_id.as_str()),
            id_map.get(edge.target_node_id.as_str()),
        ) else {
            continue;
        };
        let rel = edge
            .relation_id
            .as_deref()
            .and_then(|id| doc.relations.get(id));
        let arrow = match edge.kind {
            RelationKind::SyncMessage => "->>",
            RelationKind::AsyncMessage => "-)",
            RelationKind::ReturnMessage => "-->>",
            _ => "->>",
        };
        let label = compose_edge_label(edge, rel);
        let text = if label.is_empty() {
            "message".to_string()
        } else {
            escape_mermaid_label(&label)
        };
        let _ = writeln!(out, "    {src}{arrow}{tgt}: {text}");
    }

    out
}

fn export_mermaid_state(doc: &ProjectDocument, diag: &DiagramDocument) -> String {
    let mut out = String::from("stateDiagram-v2\n");
    let mut id_map: BTreeMap<&str, String> = BTreeMap::new();

    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        match resolve_node_kind(el, node) {
            Some(SemanticKind::InitialState | SemanticKind::InitialNode)
            | Some(SemanticKind::FinalState | SemanticKind::FinalNode) => {
                id_map.insert(node.id.as_str(), "[*]".to_string());
            }
            Some(SemanticKind::ChoiceState | SemanticKind::Decision) => {
                let sid = mermaid_ident(&node.id);
                let _ = writeln!(out, "    state {sid} <<choice>>");
                id_map.insert(node.id.as_str(), sid);
            }
            _ => {
                let sid = mermaid_ident(&node.id);
                let title = escape_mermaid_label(node_display_title(el, node));
                let _ = writeln!(out, "    state \"{title}\" as {sid}");
                if let Some(beh) = el.and_then(|e| e.state_behaviors.as_ref()) {
                    if let Some(entry) = &beh.entry {
                        if !entry.trim().is_empty() {
                            let _ = writeln!(
                                out,
                                "    {sid} : entry / {}",
                                escape_mermaid_label(entry)
                            );
                        }
                    }
                    if let Some(do_act) = &beh.do_activity {
                        if !do_act.trim().is_empty() {
                            let _ = writeln!(
                                out,
                                "    {sid} : do / {}",
                                escape_mermaid_label(do_act)
                            );
                        }
                    }
                    if let Some(exit) = &beh.exit {
                        if !exit.trim().is_empty() {
                            let _ = writeln!(
                                out,
                                "    {sid} : exit / {}",
                                escape_mermaid_label(exit)
                            );
                        }
                    }
                }
                id_map.insert(node.id.as_str(), sid);
            }
        }
    }

    for edge in &diag.edges {
        let (Some(src), Some(tgt)) = (
            id_map.get(edge.source_node_id.as_str()),
            id_map.get(edge.target_node_id.as_str()),
        ) else {
            continue;
        };
        let rel = edge
            .relation_id
            .as_deref()
            .and_then(|id| doc.relations.get(id));
        let label = compose_edge_label(edge, rel);
        if label.is_empty() {
            let _ = writeln!(out, "    {src} --> {tgt}");
        } else {
            let _ = writeln!(out, "    {src} --> {tgt} : {}", escape_mermaid_label(&label));
        }
    }

    out
}

fn export_mermaid_er(doc: &ProjectDocument, diag: &DiagramDocument) -> String {
    let mut out = String::from("erDiagram\n");
    let mut id_map: BTreeMap<&str, String> = BTreeMap::new();

    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        let kind = resolve_node_kind(el, node);
        if matches!(
            kind,
            Some(SemanticKind::ErAttribute | SemanticKind::ErRelationship)
        ) {
            continue;
        }
        let title = node_display_title(el, node);
        let ident_src = el
            .map(|e| e.name.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(title);
        let raw_eid = mermaid_ident(ident_src);
        let eid = if raw_eid.chars().all(|c| c == '_') {
            mermaid_ident(&node.id)
        } else {
            raw_eid
        };
        id_map.insert(node.id.as_str(), eid.clone());

        let _ = writeln!(out, "    {eid} {{");
        if let Some(element) = el {
            for col in &element.columns {
                let mut keys = Vec::new();
                if col.pk {
                    keys.push("PK");
                }
                if col.fk {
                    keys.push("FK");
                }
                if col.unique {
                    keys.push("UK");
                }
                let key_str = if keys.is_empty() {
                    String::new()
                } else {
                    format!(" {}", keys.join(","))
                };
                let comment = col
                    .logical_name
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| format!(" \"{}\"", escape_mermaid_label(s)))
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    "        {} {}{key_str}{comment}",
                    mermaid_ident(&col.data_type),
                    mermaid_ident(&col.name)
                );
            }
        }
        out.push_str("    }\n");
    }

    for edge in &diag.edges {
        let (Some(src), Some(tgt)) = (
            id_map.get(edge.source_node_id.as_str()),
            id_map.get(edge.target_node_id.as_str()),
        ) else {
            continue;
        };
        let rel = edge
            .relation_id
            .as_deref()
            .and_then(|id| doc.relations.get(id));
        let left_card = match rel.and_then(|r| r.source_end.cardinality) {
            Some(ErCardinality::One) | None => "||",
            Some(ErCardinality::ZeroOne) => "|o",
            Some(ErCardinality::OneMany) => "}|",
            Some(ErCardinality::ZeroMany) => "}o",
        };
        let right_card = match rel.and_then(|r| r.target_end.cardinality) {
            Some(ErCardinality::One) => "||",
            Some(ErCardinality::ZeroOne) => "o|",
            Some(ErCardinality::OneMany) => "}|",
            Some(ErCardinality::ZeroMany) | None => "o{",
        };
        let line_kind = if edge.kind == RelationKind::ErNonIdentifying {
            ".."
        } else {
            "--"
        };
        let label = compose_edge_label(edge, rel);
        let text = if label.is_empty() {
            "rel".to_string()
        } else {
            escape_mermaid_label(&label)
        };
        let _ = writeln!(
            out,
            "    {src} {left_card}{line_kind}{right_card} {tgt} : \"{text}\""
        );
    }

    // 对 Chen 氏概念 ER 中的 ErRelationship 菱形中转节点做投影折叠，导出实体间连接关系
    for rel_node in &diag.nodes {
        let rel_el = rel_node
            .element_id
            .as_deref()
            .and_then(|id| doc.elements.get(id));
        if resolve_node_kind(rel_el, rel_node) != Some(SemanticKind::ErRelationship) {
            continue;
        }
        let rel_title = node_display_title(rel_el, rel_node);
        let mut connected_entities: Vec<(String, String)> = Vec::new();
        for edge in &diag.edges {
            let (other_id, role_label) = if edge.source_node_id == rel_node.id {
                (&edge.target_node_id, compose_edge_label(edge, edge.relation_id.as_deref().and_then(|id| doc.relations.get(id))))
            } else if edge.target_node_id == rel_node.id {
                (&edge.source_node_id, compose_edge_label(edge, edge.relation_id.as_deref().and_then(|id| doc.relations.get(id))))
            } else {
                continue;
            };
            if let Some(eid) = id_map.get(other_id.as_str()) {
                connected_entities.push((eid.clone(), role_label));
            }
        }
        if connected_entities.len() >= 2 {
            let (ref src, ref c1) = connected_entities[0];
            for (tgt, c2) in connected_entities.iter().skip(1) {
                let card_txt = if c1.is_empty() && c2.is_empty() {
                    String::new()
                } else {
                    format!(" ({}:{})", if c1.is_empty() { "*" } else { c1 }, if c2.is_empty() { "*" } else { c2 })
                };
                let label = escape_mermaid_label(&format!("{rel_title}{card_txt}"));
                let _ = writeln!(out, "    {src} ||--o{{ {tgt} : \"{label}\"");
            }
        }
    }

    out
}

fn export_mermaid_flowchart(doc: &ProjectDocument, diag: &DiagramDocument) -> String {
    let mut out = String::from("flowchart TD\n");
    let mut id_map: BTreeMap<&str, String> = BTreeMap::new();
    for node in &diag.nodes {
        id_map.insert(node.id.as_str(), mermaid_ident(&node.id));
    }

    let parent_ids: BTreeSet<&str> = diag
        .nodes
        .iter()
        .filter_map(|n| n.parent_node_id.as_deref())
        .collect();
    let mut rendered_nodes: BTreeSet<&str> = BTreeSet::new();

    // 先输出容器 subgraph（SystemBoundary / Swimlane 或带子节点的父容器）及其直接子节点
    for node in &diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        if !is_container_node(el, node) && !parent_ids.contains(node.id.as_str()) {
            continue;
        }
        let cid = &id_map[node.id.as_str()];
        let title = escape_mermaid_label(node_display_title(el, node));
        let _ = writeln!(out, "    subgraph {cid}[\"{title}\"]");
        rendered_nodes.insert(node.id.as_str());
        for child in &diag.nodes {
            if child.parent_node_id.as_deref() == Some(node.id.as_str())
                && !rendered_nodes.contains(child.id.as_str())
            {
                let child_el = child
                    .element_id
                    .as_deref()
                    .and_then(|id| doc.elements.get(id));
                write_flowchart_node(&mut out, "        ", &id_map[child.id.as_str()], child, child_el);
                rendered_nodes.insert(child.id.as_str());
            }
        }
        out.push_str("    end\n");
    }

    // 再输出顶层普通节点
    for node in &diag.nodes {
        if rendered_nodes.contains(node.id.as_str()) {
            continue;
        }
        let el = node.element_id.as_deref().and_then(|id| doc.elements.get(id));
        write_flowchart_node(&mut out, "    ", &id_map[node.id.as_str()], node, el);
    }

    for edge in &diag.edges {
        let (Some(src), Some(tgt)) = (
            id_map.get(edge.source_node_id.as_str()),
            id_map.get(edge.target_node_id.as_str()),
        ) else {
            continue;
        };
        let rel = edge
            .relation_id
            .as_deref()
            .and_then(|id| doc.relations.get(id));
        let label = compose_edge_label(edge, rel);
        let dashed = matches!(
            edge.kind,
            RelationKind::Dependency
                | RelationKind::Include
                | RelationKind::Extend
                | RelationKind::NoteLink
                | RelationKind::Derive
                | RelationKind::Satisfy
                | RelationKind::Verify
                | RelationKind::Trace
        );
        if label.is_empty() {
            let arrow = if dashed { "-.->" } else { "-->" };
            let _ = writeln!(out, "    {src} {arrow} {tgt}");
        } else {
            let escaped = escape_mermaid_label(&label);
            if dashed {
                let _ = writeln!(out, "    {src} -. \"{escaped}\" .-> {tgt}");
            } else {
                let _ = writeln!(out, "    {src} -- \"{escaped}\" --> {tgt}");
            }
        }
    }

    out
}

fn write_flowchart_node(
    out: &mut String,
    indent: &str,
    mid: &str,
    node: &NodePresentation,
    el: Option<&SemanticElement>,
) {
    let title = escape_mermaid_label(node_display_title(el, node));
    let shape = match resolve_node_kind(el, node) {
        Some(SemanticKind::UseCase | SemanticKind::Process | SemanticKind::Action) => {
            format!("{mid}([\"{title}\"])")
        }
        Some(SemanticKind::DataStore) => format!("{mid}[(\"{title}\")]"),
        Some(SemanticKind::Decision | SemanticKind::ChoiceState) => {
            format!("{mid}{{\"{title}\"}}")
        }
        Some(SemanticKind::InitialNode | SemanticKind::FinalNode) => format!("{mid}((\"{title}\"))"),
        _ => format!("{mid}[\"{title}\"]"),
    };
    let _ = writeln!(out, "{indent}{shape}");
}

/// 导出时间图（`Timing`）为合法的 Mermaid `gantt` 阶段时间轴文本。
fn export_mermaid_timing(doc: &ProjectDocument, diag: &DiagramDocument) -> String {
    let mut out = String::from("gantt\n");
    let _ = writeln!(out, "    title {}", escape_mermaid_label(&diag.name));
    out.push_str("    dateFormat X\n");
    out.push_str("    axisFormat %s\n");

    let mut tracks: Vec<&NodePresentation> = diag
        .nodes
        .iter()
        .filter(|n| {
            let el = n.element_id.as_deref().and_then(|id| doc.elements.get(id));
            matches!(
                resolve_node_kind(el, n),
                Some(SemanticKind::Lifeline | SemanticKind::Actor)
            )
        })
        .collect();
    tracks.sort_by(|a, b| a.y.total_cmp(&b.y).then_with(|| a.id.cmp(&b.id)));

    let mut rendered_states: BTreeSet<&str> = BTreeSet::new();
    for track in &tracks {
        let t_el = track
            .element_id
            .as_deref()
            .and_then(|id| doc.elements.get(id));
        let _ = writeln!(
            out,
            "    section {}",
            escape_mermaid_label(node_display_title(t_el, track))
        );
        let mut states: Vec<&NodePresentation> = diag
            .nodes
            .iter()
            .filter(|n| n.parent_node_id.as_deref() == Some(track.id.as_str()))
            .collect();
        states.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.id.cmp(&b.id)));

        if states.is_empty() {
            let tid = mermaid_ident(&track.id);
            let _ = writeln!(out, "    Idle : {tid}_idle, 0, 10");
        } else {
            for (idx, st) in states.iter().enumerate() {
                rendered_states.insert(st.id.as_str());
                let s_el = st.element_id.as_deref().and_then(|id| doc.elements.get(id));
                let title = escape_mermaid_label(node_display_title(s_el, st));
                let sid = mermaid_ident(&st.id);
                let start = idx * 10;
                let end = start + 10;
                let _ = writeln!(out, "    {title} : {sid}, {start}, {end}");
            }
        }
    }

    let orphan_states: Vec<&NodePresentation> = diag
        .nodes
        .iter()
        .filter(|n| {
            let el = n.element_id.as_deref().and_then(|id| doc.elements.get(id));
            !matches!(
                resolve_node_kind(el, n),
                Some(SemanticKind::Lifeline | SemanticKind::Actor)
            ) && !rendered_states.contains(n.id.as_str())
        })
        .collect();
    if !orphan_states.is_empty() {
        out.push_str("    section Events\n");
        for (idx, st) in orphan_states.iter().enumerate() {
            let s_el = st.element_id.as_deref().and_then(|id| doc.elements.get(id));
            let title = escape_mermaid_label(node_display_title(s_el, st));
            let sid = mermaid_ident(&st.id);
            let start = idx * 10;
            let _ = writeln!(out, "    {title} : milestone, {sid}, {start}, 0");
        }
    }

    if tracks.is_empty() && orphan_states.is_empty() {
        out.push_str("    section Timeline\n    t0 : t0, 0, 10\n");
    }

    out
}

/// 追溯矩阵内部行/列/单元格数据模型（供 SVG 与 Mermaid 共享）。
struct MatrixRow {
    id: String,
    label: String,
    req_id: Option<String>,
    element_ids: Vec<String>,
}

struct MatrixCol<'a> {
    id: &'a str,
    label: String,
    kind: SemanticKind,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum MatrixBadge {
    Trace = 1,
    ReadWrite = 2,
    Verify = 3,
    Satisfy = 4,
}

impl MatrixBadge {
    fn text(self) -> &'static str {
        match self {
            Self::Satisfy => "✓ Satisfy",
            Self::Verify => "✓ Verify",
            Self::ReadWrite => "R·W",
            Self::Trace => "• Trace",
        }
    }

    fn colors(self) -> (&'static str, &'static str) {
        match self {
            Self::Satisfy => ("#DCFCE7", "#166534"),
            Self::Verify => ("#DBEAFE", "#1E40AF"),
            Self::ReadWrite => ("#FEF3C7", "#92400E"),
            Self::Trace => ("#F3E8FF", "#6B21A8"),
        }
    }
}

struct MatrixModel<'a> {
    rows: Vec<MatrixRow>,
    cols: Vec<MatrixCol<'a>>,
    cells: Vec<Vec<Option<MatrixBadge>>>,
}

fn build_matrix_model<'a>(doc: &'a ProjectDocument, _diag: &DiagramDocument) -> MatrixModel<'a> {
    let mut rows: Vec<MatrixRow> = Vec::new();
    let mut paired_req_elements: BTreeSet<&str> = BTreeSet::new();

    // 1. 收集所有正式 RequirementSpec 行，并聚合绑定到同一需求的 Requirement 语义元素
    let mut reqs: Vec<_> = doc.requirements.values().collect();
    reqs.sort_by(|a, b| a.code.cmp(&b.code).then_with(|| a.id.cmp(&b.id)));
    for req in reqs {
        let mut el_ids = Vec::new();
        for el in doc.elements.values() {
            if el.kind == SemanticKind::Requirement
                && (el.requirement_ids.contains(&req.id)
                    || el.code.as_deref() == Some(req.code.as_str()))
            {
                el_ids.push(el.id.clone());
                paired_req_elements.insert(el.id.as_str());
            }
        }
        rows.push(MatrixRow {
            id: req.id.clone(),
            label: format!("{} {}", req.code, req.title),
            req_id: Some(req.id.clone()),
            element_ids: el_ids,
        });
    }

    // 2. 补充独立 Requirement 与 UseCase 语义元素行
    let mut extra_rows: Vec<&SemanticElement> = doc
        .elements
        .values()
        .filter(|el| {
            matches!(el.kind, SemanticKind::Requirement | SemanticKind::UseCase)
                && !paired_req_elements.contains(el.id.as_str())
        })
        .collect();
    extra_rows.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
    for el in extra_rows {
        let label = match el.code.as_deref().filter(|c| !c.trim().is_empty()) {
            Some(c) => format!("{c} {}", el.name),
            None => el.name.clone(),
        };
        rows.push(MatrixRow {
            id: el.id.clone(),
            label,
            req_id: el.requirement_ids.first().cloned(),
            element_ids: vec![el.id.clone()],
        });
    }

    // 3. 收集核心领域类 / 组件 / ER 实体 / 测试用例列
    let mut col_elements: Vec<&SemanticElement> = doc
        .elements
        .values()
        .filter(|el| {
            matches!(
                el.kind,
                SemanticKind::Class
                    | SemanticKind::Interface
                    | SemanticKind::AbstractClass
                    | SemanticKind::Service
                    | SemanticKind::Component
                    | SemanticKind::Table
                    | SemanticKind::ErEntity
                    | SemanticKind::TestCase
                    | SemanticKind::DataStore
                    | SemanticKind::Process
            )
        })
        .collect();
    col_elements.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));

    let cols: Vec<MatrixCol<'a>> = col_elements
        .iter()
        .map(|el| MatrixCol {
            id: el.id.as_str(),
            label: el.name.clone(),
            kind: el.kind,
        })
        .collect();

    // 4. 计算单元格追溯与 CRUD 标记
    let mut cells = vec![vec![None; cols.len()]; rows.len()];
    for (r_idx, row) in rows.iter().enumerate() {
        let req_opt = row.req_id.as_deref().and_then(|id| doc.requirements.get(id));
        for (c_idx, col) in cols.iter().enumerate() {
            let mut best: Option<MatrixBadge> = None;
            let mut promote = |b: MatrixBadge| {
                if best.is_none_or(|cur| b > cur) {
                    best = Some(b);
                }
            };

            if let Some(col_el) = doc.elements.get(col.id) {
                if let Some(req_id) = row.req_id.as_deref() {
                    if col_el.requirement_ids.iter().any(|id| id == req_id) {
                        let badge = match col.kind {
                            SemanticKind::TestCase => MatrixBadge::Verify,
                            SemanticKind::Table | SemanticKind::ErEntity | SemanticKind::DataStore => {
                                MatrixBadge::ReadWrite
                            }
                            _ => MatrixBadge::Satisfy,
                        };
                        promote(badge);
                    }
                }
            }

            if let Some(req) = req_opt {
                if req
                    .acceptance_criteria
                    .iter()
                    .any(|ac| ac.verified_by_element_ids.iter().any(|id| id == col.id))
                {
                    promote(MatrixBadge::Verify);
                }
                if req
                    .ooad
                    .objects
                    .iter()
                    .any(|o| o.element_id.as_deref() == Some(col.id))
                {
                    promote(MatrixBadge::Trace);
                }
            }

            for rel in doc.relations.values() {
                let matches_pair = row.element_ids.iter().any(|eid| {
                    (rel.source_id == *eid && rel.target_id == col.id)
                        || (rel.target_id == *eid && rel.source_id == col.id)
                });
                if !matches_pair {
                    continue;
                }
                let badge = match rel.kind {
                    RelationKind::Satisfy => MatrixBadge::Satisfy,
                    RelationKind::Verify => MatrixBadge::Verify,
                    RelationKind::DataFlow
                    | RelationKind::Association
                    | RelationKind::Dependency
                    | RelationKind::Realization => {
                        if matches!(
                            col.kind,
                            SemanticKind::Table | SemanticKind::ErEntity | SemanticKind::DataStore
                        ) {
                            MatrixBadge::ReadWrite
                        } else {
                            MatrixBadge::Trace
                        }
                    }
                    RelationKind::Trace | RelationKind::Derive => MatrixBadge::Trace,
                    _ => MatrixBadge::Trace,
                };
                promote(badge);
            }

            cells[r_idx][c_idx] = best;
        }
    }

    MatrixModel { rows, cols, cells }
}

/// 渲染自适应 CRUD / 需求追溯矩阵矢量表 `<svg>`。
fn export_matrix_svg(doc: &ProjectDocument, diag: &DiagramDocument) -> String {
    let model = build_matrix_model(doc, diag);
    let pad = 32.0;
    let title_h = 46.0;
    let header_h = 48.0;
    let row_h = 36.0;
    let legend_h = 40.0;

    let row_header_w = model
        .rows
        .iter()
        .map(|r| estimate_text_width(&r.label, 7.6) + 28.0)
        .fold(200.0, f64::max)
        .clamp(190.0, 340.0);
    let col_w = model
        .cols
        .iter()
        .map(|c| estimate_text_width(&c.label, 7.4) + 26.0)
        .fold(112.0, f64::max)
        .clamp(108.0, 180.0);

    let cols_count = model.cols.len().max(1);
    let rows_count = model.rows.len().max(1);
    let table_w = row_header_w + cols_count as f64 * col_w;
    let table_h = header_h + rows_count as f64 * row_h;
    let svg_w = (table_w + pad * 2.0).max(560.0);
    let svg_h = (title_h + table_h + legend_h + pad * 2.0).max(320.0);

    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {svg_w:.1} {svg_h:.1}" width="{svg_w:.0}" height="{svg_h:.0}" font-family="Inter, 'Noto Sans SC', 'PingFang SC', 'Microsoft YaHei', sans-serif">"#
    );
    append_svg_defs(&mut svg);
    let _ = writeln!(
        svg,
        r##"  <rect x="0" y="0" width="{svg_w:.1}" height="{svg_h:.1}" fill="#FAFBFD"/>"##
    );
    let _ = writeln!(
        svg,
        r#"  <rect x="0" y="0" width="{svg_w:.1}" height="{svg_h:.1}" fill="url(#engineering-grid)"/>"#
    );

    let linked_count: usize = model
        .cells
        .iter()
        .flat_map(|r| r.iter())
        .filter(|c| c.is_some())
        .count();
    let _ = writeln!(
        svg,
        r##"  <text x="{pad:.1}" y="{:.1}" font-size="16" font-weight="700" fill="#0F172A">{}（{} × {}）</text>"##,
        pad + 18.0,
        escape_xml(&diag.name),
        model.rows.len(),
        model.cols.len()
    );
    let _ = writeln!(
        svg,
        r##"  <text x="{pad:.1}" y="{:.1}" font-size="11.5" fill="#475569">全链路需求追溯与 CRUD 映射矩阵 · 已建立 {linked_count} 项映射关系</text>"##,
        pad + 36.0
    );

    let tx = pad;
    let ty = pad + title_h;
    svg.push_str(r#"  <g class="trace-matrix-table">"#);
    svg.push('\n');
    let _ = writeln!(
        svg,
        r##"    <rect x="{tx:.1}" y="{ty:.1}" width="{table_w:.1}" height="{table_h:.1}" rx="6" fill="#FFFFFF" stroke="#CBD5E1" stroke-width="1.4"/>"##
    );
    let _ = writeln!(
        svg,
        r##"    <rect x="{tx:.1}" y="{ty:.1}" width="{table_w:.1}" height="{header_h:.1}" rx="6" fill="#F1F5F9" stroke="#CBD5E1" stroke-width="1.2"/>"##
    );
    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" font-size="12" font-weight="700" fill="#1E293B">需求 / 用例 ╲ 核心元素</text>"##,
        tx + 12.0,
        ty + header_h / 2.0 + 4.0
    );

    // 列标题
    for (c_idx, col) in model.cols.iter().enumerate() {
        let cx = tx + row_header_w + c_idx as f64 * col_w;
        let _ = writeln!(
            svg,
            r##"    <line x1="{cx:.1}" y1="{ty:.1}" x2="{cx:.1}" y2="{:.1}" stroke="#E2E8F0" stroke-width="1"/>"##,
            ty + table_h
        );
        let _ = writeln!(
            svg,
            r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="11.5" font-weight="700" fill="#0F172A">{}</text>"##,
            cx + col_w / 2.0,
            ty + 21.0,
            escape_xml(&col.label)
        );
        let _ = writeln!(
            svg,
            r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="9.5" fill="#64748B">{:?}</text>"##,
            cx + col_w / 2.0,
            ty + 37.0,
            col.kind
        );
    }

    // 数据行与单元格徽章
    if model.rows.is_empty() {
        let _ = writeln!(
            svg,
            r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12" fill="#64748B">暂无可追溯的需求或用例条目</text>"##,
            tx + table_w / 2.0,
            ty + header_h + row_h / 2.0 + 4.0
        );
    } else {
        for (r_idx, row) in model.rows.iter().enumerate() {
            let ry = ty + header_h + r_idx as f64 * row_h;
            if r_idx % 2 == 1 {
                let _ = writeln!(
                    svg,
                    r##"    <rect x="{tx:.1}" y="{ry:.1}" width="{table_w:.1}" height="{row_h:.1}" fill="#F8FAFC"/>"##
                );
            }
            let _ = writeln!(
                svg,
                r##"    <line x1="{tx:.1}" y1="{ry:.1}" x2="{:.1}" y2="{ry:.1}" stroke="#E2E8F0" stroke-width="1"/>"##,
                tx + table_w
            );
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" font-size="11.5" font-weight="600" fill="#1E293B">{}</text>"##,
                tx + 12.0,
                ry + row_h / 2.0 + 4.0,
                escape_xml(&row.label)
            );

            for (c_idx, badge_opt) in model.cells[r_idx].iter().enumerate() {
                let cx = tx + row_header_w + c_idx as f64 * col_w;
                if let Some(badge) = badge_opt {
                    let (bg, fg) = badge.colors();
                    let bw = (col_w - 14.0).max(76.0);
                    let bh = 22.0;
                    let bx = cx + (col_w - bw) / 2.0;
                    let by = ry + (row_h - bh) / 2.0;
                    let _ = writeln!(
                        svg,
                        r#"    <rect x="{bx:.1}" y="{by:.1}" width="{bw:.1}" height="{bh:.1}" rx="4" fill="{bg}"/>"#
                    );
                    let _ = writeln!(
                        svg,
                        r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="10.5" font-weight="700" fill="{fg}">{}</text>"#,
                        cx + col_w / 2.0,
                        by + 14.5,
                        escape_xml(badge.text())
                    );
                } else {
                    let _ = writeln!(
                        svg,
                        r##"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="11" fill="#CBD5E1">—</text>"##,
                        cx + col_w / 2.0,
                        ry + row_h / 2.0 + 4.0
                    );
                }
            }
        }
    }
    svg.push_str("  </g>\n");

    // 底部图例
    let ly = ty + table_h + 24.0;
    let _ = writeln!(
        svg,
        r##"  <text x="{tx:.1}" y="{ly:.1}" font-size="11" fill="#475569">图例：✓ Satisfy（需求实现）  |  ✓ Verify（用例验证）  |  R·W（表/存储读写）  |  • Trace（追溯关联）</text>"##
    );
    svg.push_str("</svg>\n");
    svg
}

/// 导出追溯矩阵（`Matrix`）为结构化 Mermaid `flowchart LR` 映射图。
fn export_mermaid_matrix(doc: &ProjectDocument, diag: &DiagramDocument) -> String {
    let model = build_matrix_model(doc, diag);
    let mut out = String::from("flowchart LR\n");

    out.push_str("    subgraph Rows[\"需求与用例基线\"]\n");
    for row in &model.rows {
        let rid = format!("row_{}", mermaid_ident(&row.id));
        let _ = writeln!(out, "        {rid}[\"{}\"]", escape_mermaid_label(&row.label));
    }
    out.push_str("    end\n");

    out.push_str("    subgraph Cols[\"领域类 / 组件 / 数据实体\"]\n");
    for col in &model.cols {
        let cid = format!("col_{}", mermaid_ident(col.id));
        let _ = writeln!(out, "        {cid}[\"{}\"]", escape_mermaid_label(&col.label));
    }
    out.push_str("    end\n");

    for (r_idx, row) in model.rows.iter().enumerate() {
        let rid = format!("row_{}", mermaid_ident(&row.id));
        for (c_idx, col) in model.cols.iter().enumerate() {
            if let Some(badge) = model.cells[r_idx][c_idx] {
                let cid = format!("col_{}", mermaid_ident(col.id));
                let text = escape_mermaid_label(badge.text());
                match badge {
                    MatrixBadge::Satisfy | MatrixBadge::ReadWrite => {
                        let _ = writeln!(out, "    {rid} -- \"{text}\" --> {cid}");
                    }
                    MatrixBadge::Verify | MatrixBadge::Trace => {
                        let _ = writeln!(out, "    {rid} -. \"{text}\" .-> {cid}");
                    }
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::auto_layout_diagram;
    use astahrust_model::DiagramLevel;

    #[test]
    fn mindmap_svg_renders_cubic_bezier() {
        let mut doc = ProjectDocument::new("p_mm_svg", "MindMapSvg", "");
        doc.elements
            .insert("r".into(), SemanticElement::minimal("r", SemanticKind::MindTopic, "Root"));
        doc.elements
            .insert("c".into(), SemanticElement::minimal("c", SemanticKind::MindTopic, "Branch"));

        let mut diag = DiagramDocument::empty("dm", DiagramKind::MindMap, "MM", DiagramLevel::L0);
        diag.nodes = vec![
            NodePresentation::for_element("nr", "r", "mind_topic", 0.0, 0.0),
            NodePresentation::for_element("nc", "c", "mind_topic", 0.0, 0.0),
        ];
        diag.edges = vec![EdgePresentation {
            id: "e1".into(),
            relation_id: None,
            kind: RelationKind::Association,
            source_node_id: "nr".into(),
            target_node_id: "nc".into(),
            label: "".into(),
            style: EdgeRouteStyle::Orthogonal,
            waypoints: Vec::new(),
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: None,
            target_handle: None,
        }];
        doc.diagrams.insert("dm".into(), diag);
        auto_layout_diagram(&mut doc, "dm", false).unwrap();

        let svg = export_svg(&doc, "dm").unwrap();
        assert!(svg.contains("<path d=\"M "), "脑图连线应导出平滑三次贝塞尔路径:\n{svg}");
        assert!(svg.contains(" C "), "脑图贝塞尔应包含 C 控制指令:\n{svg}");
        assert!(!svg.contains("<polyline "), "脑图 2 锚点树枝不应回退为 polyline");
    }

    #[test]
    fn svg_edge_labels_avoid_node_and_label_collisions() {
        let mut doc = ProjectDocument::new("p_lbl", "LabelAvoid", "");
        for i in 1..=3 {
            doc.elements.insert(
                format!("c{i}"),
                SemanticElement::minimal(format!("c{i}"), SemanticKind::Class, format!("Cls{i}")),
            );
        }
        let mut diag = DiagramDocument::empty("dl", DiagramKind::Class, "Labels", DiagramLevel::L1);
        let mk_n = |id: &str, eid: &str, x: f64, y: f64| {
            let mut n = NodePresentation::for_element(id, eid, "class", x, y);
            n.w = 140.0;
            n.h = 68.0;
            n
        };
        // 将 n3 故意放置于 n1 与 n2 连线中点附近，同时添加多条平行/同中点边
        diag.nodes = vec![
            mk_n("n1", "c1", 60.0, 120.0),
            mk_n("n2", "c2", 460.0, 120.0),
            mk_n("n3", "c3", 260.0, 110.0),
        ];
        let mk_e = |id: &str, lbl: &str| EdgePresentation {
            id: id.into(),
            relation_id: None,
            kind: RelationKind::Association,
            source_node_id: "n1".into(),
            target_node_id: "n2".into(),
            label: lbl.into(),
            style: EdgeRouteStyle::Straight,
            waypoints: vec![
                Point2D { x: 200.0, y: 154.0 },
                Point2D { x: 460.0, y: 154.0 },
            ],
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: None,
            target_handle: None,
        };
        diag.edges = vec![
            mk_e("e1", "第一条标签"),
            mk_e("e2", "第二条标签"),
            mk_e("e3", "第三条标签"),
        ];
        doc.diagrams.insert("dl".into(), diag);

        let svg = export_svg(&doc, "dl").unwrap();
        let node_obs = (260.0_f64, 110.0_f64, 140.0_f64, 68.0_f64);
        let mut label_rects = Vec::new();
        for lbl in ["第一条标签", "第二条标签", "第三条标签"] {
            let line = svg
                .lines()
                .find(|l| l.contains(lbl))
                .unwrap_or_else(|| panic!("SVG 中缺少标签 {lbl}"));
            let xs = line.find("x=\"").unwrap() + 3;
            let xe = line[xs..].find('"').unwrap() + xs;
            let ys = line.find("y=\"").unwrap() + 3;
            let ye = line[ys..].find('"').unwrap() + ys;
            let x: f64 = line[xs..xe].parse().unwrap();
            let y: f64 = line[ys..ye].parse().unwrap();
            let r = estimate_label_rect(x, y, lbl, false);
            assert_eq!(
                rect_collision_area(r, node_obs, 0.0),
                0.0,
                "标签 `{lbl}` ({r:?}) 不应与节点 n3 ({node_obs:?}) 碰撞"
            );
            for &prev in &label_rects {
                assert_eq!(
                    rect_collision_area(r, prev, 0.0),
                    0.0,
                    "标签 `{lbl}` ({r:?}) 不应与已有标签 ({prev:?}) 叠字"
                );
            }
            label_rects.push(r);
        }
    }
}
