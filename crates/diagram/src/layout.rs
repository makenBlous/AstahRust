//! 分图种自动布局与节点尺寸估算模块。
//!
//! 覆盖三大布局引擎：
//! 1. 时序图二维约束布局（生命线顶部等距对齐 + 消息垂直步进 + 组合片段自适应包裹）；
//! 2. 时间图横向多轨道布局（生命线横向时间轨道纵向等距排布 + 状态沿时间轴有序分布）；
//! 3. 脑图树形布局（根节点向右子树加权展开）；
//! 4. Sugiyama 分层有向图布局（DFS 破环、最长路径分层、重心法交叉最小化、网格定位、
//!    `pinned` 节点坐标保护与碰撞推离、容器包围盒自适应与正交避让折线生成）。

use astahrust_model::{
    DiagramDocument, DiagramKind, EdgePresentation, EdgeRouteStyle, NodePresentation, Point2D,
    ProjectDocument, RelationKind, SemanticElement, SemanticKind, SemanticRelation, Visibility,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const CANVAS_MARGIN_X: f64 = 60.0;
const CANVAS_MARGIN_Y: f64 = 60.0;
const SUGIYAMA_H_GAP: f64 = 108.0;
const SUGIYAMA_V_GAP: f64 = 124.0;
const COLLISION_PAD: f64 = 24.0;

const SEQ_TOP_Y: f64 = 48.0;
const SEQ_LIFELINE_MIN_STEP: f64 = 200.0;
const SEQ_MSG_START_Y: f64 = 120.0;
const SEQ_MSG_STEP_Y: f64 = 54.0;

const TIMING_TRACK_MIN_W: f64 = 520.0;
const TIMING_TRACK_MIN_H: f64 = 96.0;
const TIMING_TRACK_LABEL_W: f64 = 160.0;
const TIMING_TRACK_V_GAP: f64 = 44.0;
const TIMING_STATE_H_GAP: f64 = 92.0;

const MINDMAP_H_GAP: f64 = 72.0;
const MINDMAP_V_GAP: f64 = 28.0;

const CONTAINER_PAD_TOP: f64 = 42.0;
const CONTAINER_PAD_SIDE: f64 = 28.0;

/// 矩形包围盒简写 `(x, y, w, h)`。
type Rect = (f64, f64, f64, f64);

/// 估算字符串在渲染字体下的像素宽度（CJK 与全角字符按双倍宽近似）。
pub(crate) fn estimate_text_width(text: &str, ascii_char_px: f64) -> f64 {
    text.chars()
        .map(|ch| {
            if ch.is_ascii() {
                ascii_char_px
            } else {
                ascii_char_px * 1.8
            }
        })
        .sum()
}

/// 将可见性枚举转换为 UML 前缀字符。
pub(crate) fn visibility_symbol(vis: Visibility) -> &'static str {
    match vis {
        Visibility::Public => "+",
        Visibility::Private => "-",
        Visibility::Protected => "#",
        Visibility::Package => "~",
    }
}

/// 仅按画布投影的 `node_type` 字符串推断视觉节点语义。
fn kind_from_node_type(node_type: &str) -> Option<SemanticKind> {
    let normalized = node_type.trim().to_ascii_lowercase().replace('-', "_");
    match normalized.as_str() {
        "class" => Some(SemanticKind::Class),
        "interface" => Some(SemanticKind::Interface),
        "abstract" | "abstract_class" => Some(SemanticKind::AbstractClass),
        "enum" => Some(SemanticKind::Enum),
        "service" => Some(SemanticKind::Service),
        "value_object" => Some(SemanticKind::ValueObject),
        "component" => Some(SemanticKind::Component),
        "node" => Some(SemanticKind::Node),
        "artifact" => Some(SemanticKind::Artifact),
        "port" => Some(SemanticKind::Port),
        "actor" => Some(SemanticKind::Actor),
        "use_case" | "usecase" => Some(SemanticKind::UseCase),
        "system_boundary" | "boundary" => Some(SemanticKind::SystemBoundary),
        "lifeline" | "participant" => Some(SemanticKind::Lifeline),
        "combined_fragment" | "fragment" => Some(SemanticKind::CombinedFragment),
        "action" => Some(SemanticKind::Action),
        "decision" => Some(SemanticKind::Decision),
        "fork_join" | "fork" | "join" => Some(SemanticKind::ForkJoin),
        "swimlane" => Some(SemanticKind::Swimlane),
        "initial_node" | "initial" => Some(SemanticKind::InitialNode),
        "final_node" | "final" => Some(SemanticKind::FinalNode),
        "object_node" => Some(SemanticKind::ObjectNode),
        "state" => Some(SemanticKind::State),
        "initial_state" => Some(SemanticKind::InitialState),
        "final_state" => Some(SemanticKind::FinalState),
        "choice_state" | "choice" => Some(SemanticKind::ChoiceState),
        "process" => Some(SemanticKind::Process),
        "external_entity" => Some(SemanticKind::ExternalEntity),
        "data_store" | "datastore" => Some(SemanticKind::DataStore),
        "table" | "entity" => Some(SemanticKind::Table),
        "er_domain" | "domain" => Some(SemanticKind::ErDomain),
        "er_entity" => Some(SemanticKind::ErEntity),
        "er_attribute" | "attribute" => Some(SemanticKind::ErAttribute),
        "er_relationship" | "relationship" => Some(SemanticKind::ErRelationship),
        "dfd_anchor" | "anchor" => Some(SemanticKind::DfdAnchor),
        "requirement" => Some(SemanticKind::Requirement),
        "test_case" | "testcase" => Some(SemanticKind::TestCase),
        "mind_topic" | "topic" => Some(SemanticKind::MindTopic),
        "note" => Some(SemanticKind::Note),
        "text" => Some(SemanticKind::Text),
        _ => None,
    }
}

/// 解析节点实际代表的语义类型（优先读取 [`SemanticElement::kind`]，无绑定元素时按 `node_type` 推断）。
pub(crate) fn resolve_node_kind(
    el: Option<&SemanticElement>,
    node: &NodePresentation,
) -> Option<SemanticKind> {
    if let Some(element) = el {
        return Some(element.kind);
    }
    kind_from_node_type(&node.node_type)
}

/// 判断节点是否为容器节点（`SystemBoundary` 或 `Swimlane`）。
pub(crate) fn is_container_node(el: Option<&SemanticElement>, node: &NodePresentation) -> bool {
    matches!(
        resolve_node_kind(el, node),
        Some(SemanticKind::SystemBoundary | SemanticKind::Swimlane)
    )
}

/// 判断节点在时序图中是否作为生命线参与水平排布（兼容跨图复用 `Class`/`Service`/`Interface` 作为生命线投影）。
pub(crate) fn is_sequence_lifeline(
    el: Option<&SemanticElement>,
    node: &NodePresentation,
) -> bool {
    let resolved = resolve_node_kind(el, node);
    if matches!(
        resolved,
        Some(SemanticKind::CombinedFragment | SemanticKind::Note | SemanticKind::Text)
    ) {
        return false;
    }
    matches!(
        kind_from_node_type(&node.node_type),
        Some(SemanticKind::Lifeline | SemanticKind::Actor)
    ) || matches!(
        resolved,
        Some(SemanticKind::Lifeline | SemanticKind::Actor)
    )
}

/// 判断节点是否为时序图组合片段。
fn is_combined_fragment(el: Option<&SemanticElement>, node: &NodePresentation) -> bool {
    matches!(
        resolve_node_kind(el, node),
        Some(SemanticKind::CombinedFragment)
    )
}

/// 提取节点展示标题（优先 `custom_title`，其次中文逻辑名 `logical_name`，再次英文物理名 `name`）。
pub(crate) fn node_display_title<'a>(
    el: Option<&'a SemanticElement>,
    node: &'a NodePresentation,
) -> &'a str {
    if let Some(custom) = node.custom_title.as_deref() {
        if !custom.trim().is_empty() {
            return custom;
        }
    }
    if let Some(element) = el {
        if let Some(ln) = element.logical_name.as_deref() {
            if !ln.trim().is_empty() {
                return ln;
            }
        }
        if !element.name.trim().is_empty() {
            return &element.name;
        }
    }
    &node.id
}

/// 根据元素语义内容、视图选项与图表类型，确定性估算节点宽高 `(w, h)` 以防止渲染裁切。
pub fn estimate_node_size(
    el: Option<&SemanticElement>,
    node: &NodePresentation,
    kind: DiagramKind,
) -> (f64, f64) {
    let resolved_kind = resolve_node_kind(el, node);
    let title = node_display_title(el, node);
    let title_w = estimate_text_width(title, 8.2);

    // 伪状态与小型控制节点尺寸固定或紧凑
    match resolved_kind {
        Some(SemanticKind::InitialNode | SemanticKind::InitialState) => return (28.0, 28.0),
        Some(SemanticKind::FinalNode | SemanticKind::FinalState) => return (32.0, 32.0),
        Some(SemanticKind::ChoiceState) => return (40.0, 40.0),
        Some(SemanticKind::Decision) => {
            if title.trim().is_empty() || title == node.id {
                return (48.0, 48.0);
            }
            let lines_vec: Vec<&str> = title.lines().collect();
            let max_line_w = lines_vec
                .iter()
                .map(|l| estimate_text_width(l, 8.2))
                .fold(0.0_f64, f64::max);
            // 流程图 Decision 或宽文本判断菱形按内接安全文本区估算宽高，确保文本居中不裁切
            if kind == DiagramKind::Flowchart || max_line_w > 72.0 || lines_vec.len() > 1 {
                let w = (max_line_w + 84.0).clamp(220.0, 320.0);
                let inner_w = (w - 64.0).max(80.0);
                let mut total_lines = 0usize;
                for l in &lines_vec {
                    let lw = estimate_text_width(l, 8.2);
                    total_lines += ((lw / inner_w).ceil() as usize).max(1);
                }
                let lines = total_lines.max(lines_vec.len()).max(1);
                let h = (lines as f64 * 18.0 + 52.0).clamp(80.0, 110.0);
                return (w, h);
            }
            let side = (title_w + 36.0).clamp(56.0, 160.0);
            return (side, 52.0);
        }
        Some(SemanticKind::ForkJoin) => return (120.0, 16.0),
        Some(SemanticKind::Port) => return (24.0, 24.0),
        _ => {}
    }

    // 折叠状态下仅展示标题栏
    if node.view.collapsed {
        let w = (title_w + 40.0).clamp(130.0, 320.0);
        return (w, 42.0);
    }

    if kind == DiagramKind::Sequence && is_sequence_lifeline(el, node) {
        let stereo_w = el
            .and_then(|e| e.stereotypes.first())
            .map(|s| estimate_text_width(s, 7.2) + 24.0)
            .unwrap_or(0.0);
        let w = (title_w.max(stereo_w) + 40.0).clamp(132.0, 280.0);
        return (w, 260.0);
    }

    match resolved_kind {
        Some(SemanticKind::Lifeline) => {
            let stereo_w = el
                .and_then(|e| e.stereotypes.first())
                .map(|s| estimate_text_width(s, 7.2) + 24.0)
                .unwrap_or(0.0);
            let w = title_w.max(stereo_w) + 40.0;
            match kind {
                DiagramKind::Timing => (w.clamp(TIMING_TRACK_MIN_W, 760.0), TIMING_TRACK_MIN_H),
                DiagramKind::Communication => (w.clamp(132.0, 280.0), 56.0),
                _ => (w.clamp(132.0, 280.0), 260.0),
            }
        }
        Some(SemanticKind::CombinedFragment) => {
            let guard_w = node
                .custom_guard
                .as_deref()
                .map(|g| estimate_text_width(g, 7.4) + 32.0)
                .unwrap_or(0.0);
            let w = (title_w + 72.0).max(guard_w).clamp(240.0, 520.0);
            let h = if node.custom_else.is_some() {
                180.0
            } else {
                140.0
            };
            (w, h)
        }
        Some(SemanticKind::SystemBoundary | SemanticKind::Swimlane) => {
            ((title_w + 64.0).clamp(260.0, 600.0), 200.0)
        }
        Some(SemanticKind::Actor) => {
            if kind == DiagramKind::Sequence {
                ((title_w + 40.0).clamp(132.0, 260.0), 260.0)
            } else {
                ((title_w + 28.0).clamp(84.0, 200.0), 92.0)
            }
        }
        Some(SemanticKind::UseCase) => ((title_w + 52.0).clamp(136.0, 280.0), 64.0),
        Some(SemanticKind::Table | SemanticKind::ErDomain) => {
            estimate_table_node_size(el, title_w)
        }
        Some(SemanticKind::ErEntity) => {
            if el.is_some_and(|e| !e.columns.is_empty()) {
                estimate_table_node_size(el, title_w)
            } else {
                ((title_w + 48.0).clamp(132.0, 280.0), 56.0)
            }
        }
        Some(SemanticKind::ErAttribute) => ((title_w + 56.0).clamp(108.0, 240.0), 46.0),
        Some(SemanticKind::ErRelationship) => ((title_w + 88.0).clamp(128.0, 260.0), 76.0),
        Some(SemanticKind::DfdAnchor) => {
            let side = (title_w + 20.0).clamp(40.0, 72.0);
            (side, side)
        }
        Some(
            SemanticKind::Class
            | SemanticKind::Interface
            | SemanticKind::AbstractClass
            | SemanticKind::Enum
            | SemanticKind::Service
            | SemanticKind::ValueObject
            | SemanticKind::Component
            | SemanticKind::Node
            | SemanticKind::Artifact,
        ) => {
            let Some(element) = el else {
                return ((title_w + 40.0).clamp(160.0, 320.0), 84.0);
            };
            let phys_title_w = estimate_text_width(&element.name, 8.2);
            let logic_title_w = element
                .logical_name
                .as_deref()
                .map(|ln| estimate_text_width(ln, 8.2))
                .unwrap_or(0.0);
            let mut max_line_w = title_w.max(phys_title_w).max(logic_title_w);
            if let Some(stereo) = element.stereotypes.first() {
                max_line_w = max_line_w.max(estimate_text_width(&format!("<<{stereo}>>"), 7.4));
            } else if matches!(
                element.kind,
                SemanticKind::Interface
                    | SemanticKind::Enum
                    | SemanticKind::Service
                    | SemanticKind::Component
                    | SemanticKind::Artifact
            ) {
                max_line_w = max_line_w.max(estimate_text_width("<<stereotype>>", 7.4));
            }

            let visible_attrs: Vec<String> = if node.view.show_attributes {
                if element.kind == SemanticKind::Enum && !element.enum_literals.is_empty() {
                    element.enum_literals.clone()
                } else {
                    element
                        .attributes
                        .iter()
                        .filter(|a| !(node.view.hide_private && a.visibility == Visibility::Private))
                        .flat_map(|a| {
                            let mult = a
                                .multiplicity
                                .as_deref()
                                .map(|m| format!("[{m}]"))
                                .unwrap_or_default();
                            let def = a
                                .default_value
                                .as_deref()
                                .map(|d| format!(" = {d}"))
                                .unwrap_or_default();
                            let phys_line = format!(
                                "{} {}: {}{}{}",
                                visibility_symbol(a.visibility),
                                a.name,
                                a.data_type,
                                mult,
                                def
                            );
                            if let Some(ln) = a.logical_name.as_deref().filter(|s| !s.trim().is_empty()) {
                                let logic_line = format!(
                                    "{} {}: {}{}{}",
                                    visibility_symbol(a.visibility),
                                    ln,
                                    a.data_type,
                                    mult,
                                    def
                                );
                                vec![phys_line, logic_line]
                            } else {
                                vec![phys_line]
                            }
                        })
                        .collect()
                }
            } else {
                Vec::new()
            };

            let visible_ops: Vec<String> = if node.view.show_operations {
                element
                    .operations
                    .iter()
                    .filter(|op| !(node.view.hide_private && op.visibility == Visibility::Private))
                    .flat_map(|op| {
                        let params = op
                            .params
                            .iter()
                            .map(|p| format!("{}: {}", p.name, p.data_type))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let phys_line = format!(
                            "{} {}({}): {}",
                            visibility_symbol(op.visibility),
                            op.name,
                            params,
                            op.return_type
                        );
                        if let Some(ln) = op.logical_name.as_deref().filter(|s| !s.trim().is_empty()) {
                            let logic_line = format!(
                                "{} {}({}): {}",
                                visibility_symbol(op.visibility),
                                ln,
                                params,
                                op.return_type
                            );
                            vec![phys_line, logic_line]
                        } else {
                            vec![phys_line]
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };

            for line in visible_attrs.iter().chain(visible_ops.iter()) {
                max_line_w = max_line_w.max(estimate_text_width(line, 7.4));
            }

            // 属性/方法真实行数（剔除用于双语宽估算的影子行）
            let attr_count = if node.view.show_attributes {
                if element.kind == SemanticKind::Enum && !element.enum_literals.is_empty() {
                    element.enum_literals.len()
                } else {
                    element
                        .attributes
                        .iter()
                        .filter(|a| !(node.view.hide_private && a.visibility == Visibility::Private))
                        .count()
                }
            } else {
                0
            };
            let op_count = if node.view.show_operations {
                element
                    .operations
                    .iter()
                    .filter(|op| !(node.view.hide_private && op.visibility == Visibility::Private))
                    .count()
            } else {
                0
            };

            let has_stereo = !element.stereotypes.is_empty()
                || matches!(
                    element.kind,
                    SemanticKind::Interface
                        | SemanticKind::AbstractClass
                        | SemanticKind::Enum
                        | SemanticKind::Service
                        | SemanticKind::ValueObject
                        | SemanticKind::Component
                        | SemanticKind::Artifact
                );
            let has_sub_label = element
                .logical_name
                .as_deref()
                .is_some_and(|ln| !ln.trim().is_empty() && ln != element.name);
            let header_h = (if has_stereo { 48.0 } else { 34.0 })
                + if has_sub_label { 14.0 } else { 0.0 };
            let attr_h = if node.view.show_attributes {
                if attr_count == 0 {
                    24.0
                } else {
                    attr_count as f64 * 21.0 + 16.0
                }
            } else {
                0.0
            };
            let op_h = if element.kind == SemanticKind::Enum {
                0.0
            } else if node.view.show_operations {
                if op_count == 0 {
                    24.0
                } else {
                    op_count as f64 * 21.0 + 16.0
                }
            } else {
                0.0
            };
            let w = (max_line_w + 40.0).clamp(164.0, 480.0);
            let h = (header_h + attr_h + op_h + 6.0).max(72.0);
            (w, h)
        }
        Some(SemanticKind::State) => {
            let mut behavior_lines = Vec::new();
            if let Some(beh) = el.and_then(|e| e.state_behaviors.as_ref()) {
                if let Some(entry) = &beh.entry {
                    if !entry.trim().is_empty() {
                        behavior_lines.push(format!("entry / {entry}"));
                    }
                }
                if let Some(do_act) = &beh.do_activity {
                    if !do_act.trim().is_empty() {
                        behavior_lines.push(format!("do / {do_act}"));
                    }
                }
                if let Some(exit) = &beh.exit {
                    if !exit.trim().is_empty() {
                        behavior_lines.push(format!("exit / {exit}"));
                    }
                }
            }
            let max_line_w = behavior_lines
                .iter()
                .map(|line| estimate_text_width(line, 7.4))
                .fold(title_w, f64::max);
            let w = (max_line_w + 36.0).clamp(132.0, 380.0);
            let h = if behavior_lines.is_empty() {
                54.0
            } else {
                36.0 + behavior_lines.len() as f64 * 20.0 + 14.0
            };
            (w, h)
        }
        Some(SemanticKind::Process) => ((title_w + 46.0).clamp(132.0, 260.0), 68.0),
        Some(SemanticKind::ExternalEntity) => ((title_w + 42.0).clamp(132.0, 250.0), 60.0),
        Some(SemanticKind::DataStore) => ((title_w + 56.0).clamp(150.0, 280.0), 54.0),
        Some(SemanticKind::MindTopic) => ((title_w + 38.0).clamp(112.0, 260.0), 44.0),
        Some(SemanticKind::Requirement | SemanticKind::TestCase) => {
            let code_w = el
                .and_then(|e| e.code.as_deref())
                .map(|c| estimate_text_width(c, 7.6) + 28.0)
                .unwrap_or(0.0);
            let desc = el.map(|e| e.description.as_str()).unwrap_or("");
            let desc_lines = if desc.trim().is_empty() {
                0
            } else {
                ((estimate_text_width(desc, 7.2) / 240.0).ceil() as usize).clamp(1, 3)
            };
            let w = title_w.max(code_w) + 36.0;
            (w.clamp(176.0, 320.0), 56.0 + desc_lines as f64 * 18.0)
        }
        Some(SemanticKind::Note | SemanticKind::Text) => {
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
                } else if !e.name.trim().is_empty() {
                    e.name.as_str()
                } else {
                    title
                }
            } else {
                title
            };
            let lines: Vec<&str> = content.lines().collect();
            let line_count = lines.len().max(1);
            let max_w = lines
                .iter()
                .map(|l| estimate_text_width(l, 7.4))
                .fold(title_w, f64::max);
            let w = (max_w + 32.0).clamp(140.0, 320.0);
            let wrapped_extra = (max_w / (w - 28.0)).ceil().max(1.0) as usize;
            let total_lines = line_count.max(wrapped_extra);
            let h = (total_lines as f64 * 18.0 + 26.0).clamp(56.0, 240.0);
            (w, h)
        }
        _ => ((title_w + 40.0).clamp(124.0, 280.0), 54.0),
    }
}

/// 估算表格式节点（`Table` / `ErDomain` / 带列 `ErEntity`）的确定性宽高。
///
/// 与前端 `PolymorphicNode.tsx` 1:1 对齐：表头固定按 `50.0px` 估算，PK/非 PK 双栏上下内边距共 `24.0px`，
/// 每列行高 `24.5px`（空栏至少保留 `20.0px`），宽度结合 `PK/FK/NN/UQ` 徽标与数据类型估算。
fn estimate_table_node_size(el: Option<&SemanticElement>, title_w: f64) -> (f64, f64) {
    let Some(element) = el else {
        return ((title_w + 44.0).clamp(196.0, 340.0), 114.0);
    };
    let phys_w = estimate_text_width(&element.name, 8.2);
    let logic_w = element
        .logical_name
        .as_deref()
        .map(|ln| estimate_text_width(ln, 8.2))
        .unwrap_or(0.0);
    let both_w = match element.logical_name.as_deref() {
        Some(ln) if !ln.trim().is_empty() && ln != element.name => {
            estimate_text_width(&format!("{} ({ln})", element.name), 8.2)
        }
        _ => 0.0,
    };
    let mut max_line_w = title_w.max(phys_w).max(logic_w).max(both_w);
    for col in &element.columns {
        let mut line = String::new();
        if col.pk {
            line.push_str("PK ");
        }
        if col.fk {
            line.push_str("FK ");
        }
        line.push_str(&col.name);
        if let Some(ln) = &col.logical_name {
            if !ln.trim().is_empty() {
                line.push_str(&format!(" / {ln}"));
            }
        }
        line.push_str(&format!(": {}", col.data_type));
        if col.not_null {
            line.push_str(" NN");
        }
        if col.unique {
            line.push_str(" UQ");
        }
        let badge_count = [col.pk, col.fk, col.not_null, col.unique]
            .into_iter()
            .filter(|&b| b)
            .count();
        let row_w = estimate_text_width(&line, 7.4) + badge_count as f64 * 5.0;
        max_line_w = max_line_w.max(row_w);
    }
    let w = (max_line_w + 44.0).clamp(196.0, 480.0);
    let pk_count = element.columns.iter().filter(|c| c.pk).count();
    let non_pk_count = element.columns.len().saturating_sub(pk_count);
    let pk_h = if pk_count == 0 {
        20.0
    } else {
        (pk_count as f64 * 24.5).max(20.0)
    };
    let non_pk_h = if non_pk_count == 0 {
        20.0
    } else {
        (non_pk_count as f64 * 24.5).max(20.0)
    };
    let has_sub_label = element
        .logical_name
        .as_deref()
        .is_some_and(|ln| !ln.trim().is_empty() && ln != element.name);
    let header_h = 50.0 + if has_sub_label { 14.0 } else { 0.0 };
    let compartments_pad = 24.0;
    let h = (header_h + compartments_pad + pk_h + non_pk_h).max(114.0);
    (w, h)
}

/// 按图种对指定图表执行确定性自动布局。
///
/// 当 `preserve_pinned == true` 时，严格保留 `node.pinned == true` 节点的原 `(x, y)` 坐标不变，
/// 并自动避让产生重叠的未锁定节点；当存在容器父节点（`SystemBoundary`/`Swimlane`）时，
/// 按其全部子节点包围盒自动重算容器矩形。
pub fn auto_layout_diagram(
    doc: &mut ProjectDocument,
    diagram_id: &str,
    preserve_pinned: bool,
) -> Result<(), String> {
    let ProjectDocument {
        elements,
        relations,
        diagrams,
        ..
    } = doc;
    let diag = diagrams
        .get_mut(diagram_id)
        .ok_or_else(|| format!("Diagram not found: `{diagram_id}`"))?;

    // 第一步：统一刷新所有未折叠、非容器节点的确定性尺寸
    let diag_kind = diag.kind;
    let parent_ids: BTreeSet<String> = diag
        .nodes
        .iter()
        .filter_map(|n| n.parent_node_id.clone())
        .collect();
    for node in &mut diag.nodes {
        let el = node.element_id.as_deref().and_then(|id| elements.get(id));
        let acts_as_container = is_container_node(el, node)
            || is_combined_fragment(el, node)
            || (diag_kind != DiagramKind::Sequence
                && diag_kind != DiagramKind::Timing
                && parent_ids.contains(&node.id));
        if !node.view.collapsed && !acts_as_container {
            let (w, h) = estimate_node_size(el, node, diag_kind);
            node.w = w;
            node.h = h;
        }
    }

    if diag.nodes.is_empty() {
        return Ok(());
    }

    // 第二步：按图种与容器特征分派专业布局算法
    let has_swimlanes = diag.nodes.iter().any(|n| {
        let el = n.element_id.as_deref().and_then(|id| elements.get(id));
        resolve_node_kind(el, n) == Some(SemanticKind::Swimlane)
    });

    match diag.kind {
        DiagramKind::Sequence => layout_sequence(diag, elements, preserve_pinned),
        DiagramKind::Timing => layout_timing(diag, elements, relations, preserve_pinned),
        DiagramKind::MindMap => layout_mindmap(diag, elements, preserve_pinned),
        DiagramKind::UseCase => layout_use_case(diag, elements, preserve_pinned),
        _ if has_swimlanes => layout_swimlane_partitioned(diag, elements, preserve_pinned),
        DiagramKind::DataFlow => layout_data_flow(diag, elements, preserve_pinned),
        DiagramKind::EntityRelationship => {
            layout_entity_relationship(diag, elements, preserve_pinned)
        }
        DiagramKind::Flowchart if is_guard_chain_flowchart(diag, elements) => {
            layout_guard_chain_flowchart(diag, elements, preserve_pinned)
        }
        DiagramKind::Class
        | DiagramKind::Activity
        | DiagramKind::StateMachine
        | DiagramKind::Component
        | DiagramKind::Deployment
        | DiagramKind::CompositeStructure
        | DiagramKind::Requirement
        | DiagramKind::Communication
        | DiagramKind::Matrix
        | DiagramKind::Flowchart => layout_sugiyama(diag, elements, preserve_pinned),
    }

    Ok(())
}

/// 分支 1：时序图二维约束布局。
fn layout_sequence(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    preserve_pinned: bool,
) {
    let mut lifeline_indices = Vec::new();
    let mut fragment_indices = Vec::new();
    let mut other_indices = Vec::new();

    for (idx, node) in diag.nodes.iter().enumerate() {
        let el = node.element_id.as_deref().and_then(|id| elements.get(id));
        if is_combined_fragment(el, node) {
            fragment_indices.push(idx);
        } else if is_sequence_lifeline(el, node) {
            lifeline_indices.push(idx);
        } else {
            other_indices.push(idx);
        }
    }

    // 若存在既有 X 坐标且互不相同，按现有 X 从左到右排序；否则按节点数组顺序保留
    let has_distinct_x = lifeline_indices.windows(2).any(|w| {
        (diag.nodes[w[0]].x - diag.nodes[w[1]].x).abs() > f64::EPSILON
    });
    if has_distinct_x {
        lifeline_indices.sort_by(|&a, &b| {
            diag.nodes[a]
                .x
                .total_cmp(&diag.nodes[b].x)
                .then_with(|| a.cmp(&b))
        });
    }

    let max_lifeline_w = lifeline_indices
        .iter()
        .map(|&i| diag.nodes[i].w)
        .fold(132.0, f64::max);
    let step_x = SEQ_LIFELINE_MIN_STEP.max(max_lifeline_w + 68.0);

    // 先收集锁定生命线区间，避免未锁定生命线重叠
    let mut occupied_x: Vec<(f64, f64)> = Vec::new();
    if preserve_pinned {
        for &idx in &lifeline_indices {
            let n = &diag.nodes[idx];
            if n.pinned {
                occupied_x.push((n.x, n.x + n.w));
            }
        }
    }

    let seq_start_x = if !fragment_indices.is_empty() {
        // 存在 CombinedFragment 时右移生命线起点，在最左生命线左侧保留充足的 alt/guard/else 阅读净空区
        CANVAS_MARGIN_X + 136.0
    } else {
        CANVAS_MARGIN_X
    };
    let mut cursor_x = seq_start_x;
    for &idx in &lifeline_indices {
        let n = &mut diag.nodes[idx];
        if preserve_pinned && n.pinned {
            continue;
        }
        loop {
            let candidate_end = cursor_x + n.w;
            let overlaps = occupied_x.iter().any(|&(ox0, ox1)| {
                cursor_x < ox1 + 48.0 && candidate_end + 48.0 > ox0
            });
            if !overlaps {
                break;
            }
            cursor_x += step_x;
        }
        n.x = cursor_x;
        n.y = SEQ_TOP_Y;
        occupied_x.push((n.x, n.x + n.w));
        cursor_x += step_x;
    }

    // 记录重排前每条消息的旧 y_offset，用于精确映射既有 CombinedFragment 覆盖区间
    let old_edge_ys: Vec<Option<f64>> = diag.edges.iter().map(|e| e.y_offset).collect();

    // 按当前 y_offset 升序（无 y_offset 按数组顺序在后）递增分配消息 y_offset
    let mut msg_order: Vec<usize> = (0..diag.edges.len()).collect();
    msg_order.sort_by(|&a, &b| {
        let ya = diag.edges[a].y_offset.unwrap_or(f64::INFINITY);
        let yb = diag.edges[b].y_offset.unwrap_or(f64::INFINITY);
        ya.total_cmp(&yb).then_with(|| a.cmp(&b))
    });

    for (rank, &edge_idx) in msg_order.iter().enumerate() {
        let y = SEQ_MSG_START_Y + rank as f64 * SEQ_MSG_STEP_Y;
        diag.edges[edge_idx].y_offset = Some(y);
    }

    // 计算生命线所需最小高度（覆盖全部消息）
    let max_msg_y = diag
        .edges
        .iter()
        .filter_map(|e| e.y_offset)
        .fold(SEQ_MSG_START_Y, f64::max);
    let mut required_lifeline_h = (max_msg_y + 72.0).max(260.0);

    // 为消息边生成中心线连接控制点
    let node_centers: BTreeMap<String, (f64, f64)> = diag
        .nodes
        .iter()
        .map(|n| (n.id.clone(), (n.x + n.w / 2.0, n.y)))
        .collect();
    for edge in &mut diag.edges {
        if let (Some(&(sx, _)), Some(&(tx, _))) = (
            node_centers.get(&edge.source_node_id),
            node_centers.get(&edge.target_node_id),
        ) {
            let y = edge.y_offset.unwrap_or(SEQ_MSG_START_Y);
            if edge.source_node_id == edge.target_node_id {
                edge.waypoints = vec![
                    Point2D { x: sx, y },
                    Point2D { x: sx + 44.0, y },
                    Point2D {
                        x: sx + 44.0,
                        y: y + 26.0,
                    },
                    Point2D { x: sx, y: y + 26.0 },
                ];
            } else {
                edge.waypoints = vec![Point2D { x: sx, y }, Point2D { x: tx, y }];
            }
        }
    }

    // 自适应定位 CombinedFragment 组合片段包围所覆盖的生命线左右边界与归属消息区间
    if !lifeline_indices.is_empty() && !fragment_indices.is_empty() {
        let min_ll_x = lifeline_indices
            .iter()
            .map(|&i| diag.nodes[i].x)
            .fold(f64::INFINITY, f64::min);
        let max_ll_right = lifeline_indices
            .iter()
            .map(|&i| diag.nodes[i].x + diag.nodes[i].w)
            .fold(f64::NEG_INFINITY, f64::max);

        let frag_count = fragment_indices.len();
        let msg_span_top = (SEQ_MSG_START_Y - 24.0).max(SEQ_TOP_Y + 48.0);
        let msg_span_bottom = (max_msg_y + 34.0).max(msg_span_top + 110.0);
        let slice_h = ((msg_span_bottom - msg_span_top) / frag_count as f64).max(110.0);
        let mut prev_frag_bottom = SEQ_TOP_Y + 48.0;

        for (f_rank, &frag_idx) in fragment_indices.iter().enumerate() {
            let frag_id = diag.nodes[frag_idx].id.clone();
            let prev_x = diag.nodes[frag_idx].x;
            let prev_y = diag.nodes[frag_idx].y;
            let prev_w = diag.nodes[frag_idx].w;
            let prev_h = diag.nodes[frag_idx].h;
            let prev_ratio = diag.nodes[frag_idx].divider_ratio.unwrap_or(0.52).clamp(0.15, 0.85);
            let has_else = diag.nodes[frag_idx]
                .custom_else
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty());
            let is_pinned = preserve_pinned && diag.nodes[frag_idx].pinned;
            let default_frag_y = msg_span_top + f_rank as f64 * (slice_h + 14.0);

            // 若已有有效的历史垂直区间，尽量按原先框住的消息起止索引保持语义范围
            let mut matched_msg_indices: Vec<usize> = Vec::new();
            if prev_h > 0.0 && prev_y > 0.0 {
                for (ei, old_y_opt) in old_edge_ys.iter().enumerate() {
                    if let Some(oy) = old_y_opt {
                        if *oy >= prev_y - 6.0 && *oy <= prev_y + prev_h + 6.0 {
                            matched_msg_indices.push(ei);
                        }
                    }
                }
            }

            let (frag_y, frag_h, next_ratio) = if !matched_msg_indices.is_empty() {
                let min_new_y = matched_msg_indices
                    .iter()
                    .filter_map(|&ei| diag.edges[ei].y_offset)
                    .fold(f64::INFINITY, f64::min);
                let max_new_y = matched_msg_indices
                    .iter()
                    .filter_map(|&ei| diag.edges[ei].y_offset)
                    .fold(f64::NEG_INFINITY, f64::max);
                let y0 = (min_new_y - 36.0)
                    .max(SEQ_TOP_Y + 48.0)
                    .max(if f_rank > 0 { prev_frag_bottom + 14.0 } else { 0.0 });
                let y1 = (max_new_y + 28.0).max(y0 + 110.0);
                let h = y1 - y0;

                let ratio = if has_else {
                    let old_div_y = prev_y + prev_h * prev_ratio;
                    let top_max = matched_msg_indices
                        .iter()
                        .filter(|&&ei| old_edge_ys[ei].unwrap_or(0.0) <= old_div_y)
                        .filter_map(|&ei| diag.edges[ei].y_offset)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let bot_min = matched_msg_indices
                        .iter()
                        .filter(|&&ei| old_edge_ys[ei].unwrap_or(0.0) > old_div_y)
                        .filter_map(|&ei| diag.edges[ei].y_offset)
                        .fold(f64::INFINITY, f64::min);
                    if top_max.is_finite() && bot_min.is_finite() && bot_min > top_max {
                        let div_y = (top_max + bot_min) * 0.5 - 10.0;
                        Some(((div_y - y0) / h).clamp(0.18, 0.82))
                    } else {
                        diag.nodes[frag_idx].divider_ratio
                    }
                } else {
                    None
                };
                (y0, h, ratio)
            } else {
                (default_frag_y, slice_h, diag.nodes[frag_idx].divider_ratio)
            };

            // 1) 若已有节点将此片段设为父节点，优先包裹其子生命线
            let mut covered_ids: BTreeSet<String> = lifeline_indices
                .iter()
                .filter_map(|&li| {
                    let ll = &diag.nodes[li];
                    (ll.parent_node_id.as_deref() == Some(frag_id.as_str())).then(|| ll.id.clone())
                })
                .collect();

            // 2) 未显式指定子生命线时：结合原水平重叠与落在片段垂直区间附近的消息相关生命线，
            //    避免 alt/opt 框悬空窄过单条生命线
            if covered_ids.is_empty() {
                let y_lo = frag_y - 12.0;
                let y_hi = frag_y + frag_h + 12.0;

                for edge in &diag.edges {
                    let ey = edge.y_offset.unwrap_or(SEQ_MSG_START_Y);
                    if ey >= y_lo && ey <= y_hi && edge.source_node_id != edge.target_node_id {
                        if lifeline_indices
                            .iter()
                            .any(|&li| diag.nodes[li].id == edge.source_node_id)
                        {
                            covered_ids.insert(edge.source_node_id.clone());
                        }
                        if lifeline_indices
                            .iter()
                            .any(|&li| diag.nodes[li].id == edge.target_node_id)
                        {
                            covered_ids.insert(edge.target_node_id.clone());
                        }
                    }
                }

                if prev_w > 0.0 && prev_x > 0.0 {
                    for &li in &lifeline_indices {
                        let ll = &diag.nodes[li];
                        let cx = ll.x + ll.w / 2.0;
                        if cx >= prev_x && cx <= prev_x + prev_w {
                            covered_ids.insert(ll.id.clone());
                        }
                    }
                }

                // 若仍仅命中 0 或 1 根生命线且存在多根生命线，扩展至全部跨生命线消息或全部生命线
                if covered_ids.len() < 2 && lifeline_indices.len() >= 2 {
                    for edge in &diag.edges {
                        if edge.source_node_id != edge.target_node_id {
                            if lifeline_indices
                                .iter()
                                .any(|&li| diag.nodes[li].id == edge.source_node_id)
                            {
                                covered_ids.insert(edge.source_node_id.clone());
                            }
                            if lifeline_indices
                                .iter()
                                .any(|&li| diag.nodes[li].id == edge.target_node_id)
                            {
                                covered_ids.insert(edge.target_node_id.clone());
                            }
                        }
                    }
                }
            }

            let covered_xs: Vec<(f64, f64)> = lifeline_indices
                .iter()
                .filter_map(|&li| {
                    let ll = &diag.nodes[li];
                    covered_ids.contains(&ll.id).then_some((ll.x, ll.x + ll.w))
                })
                .collect();

            let (left_x, right_x) = if covered_xs.len() < 2 && lifeline_indices.len() >= 2 {
                (min_ll_x - 168.0, max_ll_right + 32.0)
            } else if covered_xs.is_empty() {
                (min_ll_x - 168.0, max_ll_right + 32.0)
            } else {
                let l = covered_xs.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                let r = covered_xs
                    .iter()
                    .map(|p| p.1)
                    .fold(f64::NEG_INFINITY, f64::max);
                (l - 168.0, r + 32.0)
            };

            let frag = &mut diag.nodes[frag_idx];
            if !is_pinned {
                frag.x = left_x.max(16.0);
                frag.y = frag_y;
                frag.w = (right_x - frag.x).max(200.0);
                frag.h = frag_h;
                frag.divider_ratio = next_ratio;
            }
            prev_frag_bottom = frag.y + frag.h;
            required_lifeline_h = required_lifeline_h.max(prev_frag_bottom - SEQ_TOP_Y + 36.0);
        }
    }

    for &idx in &lifeline_indices {
        let n = &mut diag.nodes[idx];
        n.h = n.h.max(required_lifeline_h);
    }

    // 放置其余辅助注记节点至生命线右侧避免遮挡
    if !other_indices.is_empty() {
        let mut right_edge = diag
            .nodes
            .iter()
            .enumerate()
            .filter(|(i, _)| !other_indices.contains(i))
            .map(|(_, n)| n.x + n.w)
            .fold(CANVAS_MARGIN_X, f64::max);
        right_edge += 48.0;
        let mut note_y = SEQ_TOP_Y;
        for &idx in &other_indices {
            let n = &mut diag.nodes[idx];
            if preserve_pinned && n.pinned {
                continue;
            }
            n.x = right_edge;
            n.y = note_y;
            note_y += n.h + 28.0;
        }
    }
}

/// 分支 1.5：时间图（`Timing`）横向多轨道布局。
///
/// 将生命线（`Lifeline` / `Actor`）排布为纵向等距排列的横向时间轨道（最小宽度 `520.0`），
/// 并将其关联的 `State` / 事件节点沿所属轨道时间轴横向有序分布、互不重叠。
fn layout_timing(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    relations: &BTreeMap<String, SemanticRelation>,
    preserve_pinned: bool,
) {
    let mut track_indices: Vec<usize> = diag
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(idx, n)| {
            let el = n.element_id.as_deref().and_then(|id| elements.get(id));
            matches!(resolve_node_kind(el, n), Some(SemanticKind::Lifeline)).then_some(idx)
        })
        .collect();

    if track_indices.is_empty() {
        track_indices = diag
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(idx, n)| {
                let el = n.element_id.as_deref().and_then(|id| elements.get(id));
                matches!(resolve_node_kind(el, n), Some(SemanticKind::Actor)).then_some(idx)
            })
            .collect();
    }

    if track_indices.is_empty() {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    }

    // 若生命线已有互异 Y 坐标则沿用其纵向次序，否则保留数组顺序
    let has_distinct_y = track_indices
        .windows(2)
        .any(|w| (diag.nodes[w[0]].y - diag.nodes[w[1]].y).abs() > f64::EPSILON);
    if has_distinct_y {
        track_indices.sort_by(|&a, &b| {
            diag.nodes[a]
                .y
                .total_cmp(&diag.nodes[b].y)
                .then_with(|| a.cmp(&b))
        });
    }

    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();
    let track_set: BTreeSet<usize> = track_indices.iter().copied().collect();

    // 为每条时间轨道归集下属状态/事件节点
    let mut node_track: BTreeMap<usize, usize> = BTreeMap::new();
    let mut other_indices: Vec<usize> = Vec::new();

    for (idx, node) in diag.nodes.iter().enumerate() {
        if track_set.contains(&idx) {
            continue;
        }
        let el = node.element_id.as_deref().and_then(|id| elements.get(id));
        let kind = resolve_node_kind(el, node);
        if matches!(
            kind,
            Some(SemanticKind::Note | SemanticKind::Text | SemanticKind::SystemBoundary | SemanticKind::Swimlane)
        ) {
            other_indices.push(idx);
            continue;
        }
        if let Some(pid) = node.parent_node_id.as_deref() {
            if let Some(&t_idx) = id_to_idx.get(pid) {
                if track_set.contains(&t_idx) {
                    node_track.insert(idx, t_idx);
                    continue;
                }
            }
        }
        // 次选：通过直接连边推断归属轨道
        let mut linked_track = None;
        for edge in &diag.edges {
            let s = id_to_idx.get(&edge.source_node_id).copied();
            let t = id_to_idx.get(&edge.target_node_id).copied();
            if s == Some(idx) {
                if let Some(ti) = t.filter(|ti| track_set.contains(ti)) {
                    linked_track = Some(ti);
                    break;
                }
            } else if t == Some(idx) {
                if let Some(si) = s.filter(|si| track_set.contains(si)) {
                    linked_track = Some(si);
                    break;
                }
            }
        }
        if let Some(ti) = linked_track {
            node_track.insert(idx, ti);
        }
    }

    // 沿同轨道相邻状态链传递未直连的归属关系
    let mut changed = true;
    while changed {
        changed = false;
        for edge in &diag.edges {
            let (Some(&u), Some(&v)) = (
                id_to_idx.get(&edge.source_node_id),
                id_to_idx.get(&edge.target_node_id),
            ) else {
                continue;
            };
            if track_set.contains(&u) || track_set.contains(&v) {
                continue;
            }
            if let Some(&ti) = node_track.get(&u) {
                if !node_track.contains_key(&v) && !other_indices.contains(&v) {
                    node_track.insert(v, ti);
                    changed = true;
                }
            } else if let Some(&ti) = node_track.get(&v) {
                if !node_track.contains_key(&u) && !other_indices.contains(&u) {
                    node_track.insert(u, ti);
                    changed = true;
                }
            }
        }
    }

    // 剩余未归属的普通状态/事件节点按最近 Y（或轮询）分配到轨道
    let mut rr = 0usize;
    for idx in 0..diag.nodes.len() {
        if track_set.contains(&idx)
            || node_track.contains_key(&idx)
            || other_indices.contains(&idx)
        {
            continue;
        }
        let ny = diag.nodes[idx].y;
        let chosen = if ny > 0.0 {
            *track_indices
                .iter()
                .min_by(|&&a, &&b| {
                    (diag.nodes[a].y - ny)
                        .abs()
                        .total_cmp(&(diag.nodes[b].y - ny).abs())
                        .then_with(|| a.cmp(&b))
                })
                .unwrap_or(&track_indices[0])
        } else {
            let ti = track_indices[rr % track_indices.len()];
            rr += 1;
            ti
        };
        node_track.insert(idx, chosen);
    }

    // 计算各轨道左侧标题栏统一宽度，保证多轨道时间轴起点对齐
    let label_zone_w = track_indices
        .iter()
        .map(|&ti| {
            let n = &diag.nodes[ti];
            let el = n.element_id.as_deref().and_then(|id| elements.get(id));
            estimate_text_width(node_display_title(el, n), 8.2) + 32.0
        })
        .fold(TIMING_TRACK_LABEL_W, f64::max)
        .clamp(132.0, 210.0);

    // 逐轨道排列纵向位置与内部横向时间状态节点
    let mut cur_y = CANVAS_MARGIN_Y;
    let mut global_max_track_w = TIMING_TRACK_MIN_W;

    // 第一趟：排布每条轨道及其内部状态节点并收集最大宽度以对齐所有轨道右端
    for &t_idx in &track_indices {
        let mut children: Vec<usize> = node_track
            .iter()
            .filter_map(|(&n_idx, &owner)| (owner == t_idx).then_some(n_idx))
            .collect();

        // 轨内拓扑排序（有向边前驱在左、后继在右），平局按原 x 与数组下标
        let child_set: BTreeSet<usize> = children.iter().copied().collect();
        let mut in_deg: BTreeMap<usize, usize> = children.iter().map(|&c| (c, 0)).collect();
        let mut adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for edge in &diag.edges {
            let (Some(&u), Some(&v)) = (
                id_to_idx.get(&edge.source_node_id),
                id_to_idx.get(&edge.target_node_id),
            ) else {
                continue;
            };
            if u != v && child_set.contains(&u) && child_set.contains(&v) {
                let list = adj.entry(u).or_default();
                if !list.contains(&v) {
                    list.push(v);
                    *in_deg.entry(v).or_insert(0) += 1;
                }
            }
        }

        let mut ordered_children: Vec<usize> = Vec::with_capacity(children.len());
        let mut ready: Vec<usize> = children
            .iter()
            .copied()
            .filter(|c| in_deg.get(c).copied().unwrap_or(0) == 0)
            .collect();
        let sort_key = |a: usize, b: usize| {
            diag.nodes[a]
                .x
                .total_cmp(&diag.nodes[b].x)
                .then_with(|| a.cmp(&b))
        };
        ready.sort_by(|&a, &b| sort_key(a, b));
        while !ready.is_empty() {
            let u = ready.remove(0);
            ordered_children.push(u);
            if let Some(nexts) = adj.get(&u) {
                for &v in nexts {
                    if let Some(d) = in_deg.get_mut(&v) {
                        *d = d.saturating_sub(1);
                        if *d == 0 {
                            ready.push(v);
                        }
                    }
                }
                ready.sort_by(|&a, &b| sort_key(a, b));
            }
        }
        if ordered_children.len() < children.len() {
            children.sort_by(|&a, &b| sort_key(a, b));
            for c in children {
                if !ordered_children.contains(&c) {
                    ordered_children.push(c);
                }
            }
        }

        let max_child_h = ordered_children
            .iter()
            .map(|&c| diag.nodes[c].h)
            .fold(0.0, f64::max);
        let track_h = TIMING_TRACK_MIN_H.max(max_child_h + 32.0);

        let (track_x, track_y) = if preserve_pinned && diag.nodes[t_idx].pinned {
            (diag.nodes[t_idx].x, diag.nodes[t_idx].y)
        } else {
            (CANVAS_MARGIN_X, cur_y)
        };
        diag.nodes[t_idx].x = track_x;
        diag.nodes[t_idx].y = track_y;
        diag.nodes[t_idx].h = track_h;

        // 收集该轨道内已锁定状态节点的水平占用区间
        let mut pinned_spans: Vec<(f64, f64)> = Vec::new();
        if preserve_pinned {
            for &c_idx in &ordered_children {
                let cn = &diag.nodes[c_idx];
                if cn.pinned {
                    pinned_spans.push((cn.x, cn.x + cn.w));
                }
            }
        }

        // 计算轨内相邻状态的动态水平间距（保证迁移边标签完全不被状态方框遮挡）
        let mut pair_label_gap: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for edge in &diag.edges {
            let (Some(&u), Some(&v)) = (
                id_to_idx.get(&edge.source_node_id),
                id_to_idx.get(&edge.target_node_id),
            ) else {
                continue;
            };
            if child_set.contains(&u) && child_set.contains(&v) && u != v {
                let rel = edge.relation_id.as_deref().and_then(|rid| relations.get(rid));
                let rel_text = rel
                    .and_then(|r| r.logical_name.as_deref().filter(|s| !s.trim().is_empty()).or(Some(r.name.as_str())))
                    .unwrap_or(edge.label.as_str());
                let guard_text = rel.and_then(|r| r.guard.as_deref()).unwrap_or("");
                let combined = if guard_text.trim().is_empty() {
                    rel_text.trim().to_string()
                } else {
                    format!("{} [{}]", rel_text.trim(), guard_text.trim())
                };
                if !combined.trim().is_empty() {
                    let lw = estimate_text_width(combined.trim(), 7.4) + 42.0;
                    let entry = pair_label_gap.entry((u, v)).or_insert(TIMING_STATE_H_GAP);
                    *entry = entry.max(lw.clamp(TIMING_STATE_H_GAP, 280.0));
                }
            }
        }

        let eff_label_w = label_zone_w.max(160.0);
        let mut cursor_x = track_x + eff_label_w + 36.0;
        let mut max_right = track_x + TIMING_TRACK_MIN_W;
        let mut max_bottom = track_y + track_h;

        for (pos, &c_idx) in ordered_children.iter().enumerate() {
            let step_gap = if pos + 1 < ordered_children.len() {
                let next_idx = ordered_children[pos + 1];
                pair_label_gap
                    .get(&(c_idx, next_idx))
                    .copied()
                    .or_else(|| pair_label_gap.get(&(next_idx, c_idx)).copied())
                    .unwrap_or(TIMING_STATE_H_GAP)
            } else {
                TIMING_STATE_H_GAP
            };

            let cn = &mut diag.nodes[c_idx];
            let right_pad = if pos + 1 == ordered_children.len() { 116.0 } else { 42.0 };
            if preserve_pinned && cn.pinned {
                max_right = max_right.max(cn.x + cn.w + right_pad);
                max_bottom = max_bottom.max(cn.y + cn.h + 16.0);
                continue;
            }
            loop {
                let cand_end = cursor_x + cn.w;
                let hits = pinned_spans
                    .iter()
                    .any(|&(px0, px1)| cursor_x < px1 + TIMING_STATE_H_GAP && cand_end + TIMING_STATE_H_GAP > px0);
                if !hits {
                    break;
                }
                cursor_x += cn.w + step_gap;
            }
            cn.x = cursor_x;
            cn.y = track_y + (track_h - cn.h) / 2.0;
            pinned_spans.push((cn.x, cn.x + cn.w));
            cursor_x += cn.w + step_gap;
            max_right = max_right.max(cn.x + cn.w + right_pad);
        }

        let track_w = (max_right - track_x).max(TIMING_TRACK_MIN_W);
        diag.nodes[t_idx].w = track_w;
        diag.nodes[t_idx].h = (max_bottom - track_y).max(track_h);
        global_max_track_w = global_max_track_w.max(track_w);
        cur_y = (track_y + diag.nodes[t_idx].h + TIMING_TRACK_V_GAP).max(cur_y);
    }

    // 对齐全部时间轨道宽度，使右侧时间轴标尺整齐一致
    for &t_idx in &track_indices {
        diag.nodes[t_idx].w = diag.nodes[t_idx].w.max(global_max_track_w);
    }

    // 放置辅助注释/其它节点到轨道下方，互不重叠
    if !other_indices.is_empty() {
        let mut ox = CANVAS_MARGIN_X;
        let oy = cur_y + 36.0;
        for idx in other_indices {
            let n = &mut diag.nodes[idx];
            if preserve_pinned && n.pinned {
                continue;
            }
            n.x = ox;
            n.y = oy;
            ox += n.w + COLLISION_PAD;
        }
    }

    route_orthogonal_edges(diag, elements);
}

/// 分支 2：脑图子树高度加权向右展开树形布局。
fn layout_mindmap(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    preserve_pinned: bool,
) {
    let n_count = diag.nodes.len();
    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n_count];
    let mut in_deg = vec![0usize; n_count];

    for edge in &diag.edges {
        if let (Some(&u), Some(&v)) = (
            id_to_idx.get(&edge.source_node_id),
            id_to_idx.get(&edge.target_node_id),
        ) {
            if u != v && !adj[u].contains(&v) {
                adj[u].push(v);
                in_deg[v] += 1;
            }
        }
    }

    // 优先选择入度为 0 的 MindTopic，其次入度为 0 的节点，最后退化为首个节点
    let mut roots: Vec<usize> = (0..n_count)
        .filter(|&i| {
            in_deg[i] == 0
                && matches!(
                    resolve_node_kind(
                        diag.nodes[i]
                            .element_id
                            .as_deref()
                            .and_then(|id| elements.get(id)),
                        &diag.nodes[i]
                    ),
                    Some(SemanticKind::MindTopic)
                )
        })
        .collect();
    if roots.is_empty() {
        roots = (0..n_count).filter(|&i| in_deg[i] == 0).collect();
    }
    if roots.is_empty() {
        roots.push(0);
    }

    // 构建确定性生成森林（BFS 避免环路）
    let mut visited = vec![false; n_count];
    let mut tree_children: Vec<Vec<usize>> = vec![Vec::new(); n_count];
    let mut forest_roots = Vec::new();

    for r in roots.into_iter().chain(0..n_count) {
        if visited[r] {
            continue;
        }
        forest_roots.push(r);
        visited[r] = true;
        let mut queue = VecDeque::new();
        queue.push_back(r);
        while let Some(u) = queue.pop_front() {
            for &v in &adj[u] {
                if !visited[v] {
                    visited[v] = true;
                    tree_children[u].push(v);
                    queue.push_back(v);
                }
            }
        }
    }

    // 计算子树加权高度
    let mut subtree_h = vec![0.0; n_count];
    for &r in &forest_roots {
        compute_mindmap_subtree_height(r, &tree_children, &diag.nodes, &mut subtree_h);
    }

    // 递归分配理想坐标（若单一根节点有 >= 4 个主分支则采用左右平衡双翼脑图，降低纵向高度）
    let mut target_pos: Vec<Option<(f64, f64)>> = vec![None; n_count];
    if forest_roots.len() == 1 && tree_children[forest_roots[0]].len() >= 4 {
        let root = forest_roots[0];
        let mut right_branches = Vec::new();
        let mut left_branches = Vec::new();
        let mut right_h = 0.0f64;
        let mut left_h = 0.0f64;
        for &b in &tree_children[root] {
            if right_h <= left_h {
                right_h += subtree_h[b];
                right_branches.push(b);
            } else {
                left_h += subtree_h[b];
                left_branches.push(b);
            }
        }
        let left_span_w = compute_mindmap_left_span(&left_branches, &tree_children, &diag.nodes);
        let side_h = right_h.max(left_h).max(diag.nodes[root].h + MINDMAP_V_GAP);
        let root_x = CANVAS_MARGIN_X + left_span_w + MINDMAP_H_GAP;
        let root_y = CANVAS_MARGIN_Y + (side_h - MINDMAP_V_GAP - diag.nodes[root].h).max(0.0) / 2.0;
        target_pos[root] = Some((root_x, root_y));

        let mut ry = CANVAS_MARGIN_Y + (side_h - right_h).max(0.0) / 2.0;
        let right_x = root_x + diag.nodes[root].w + MINDMAP_H_GAP;
        for &b in &right_branches {
            assign_mindmap_coords(b, right_x, ry, &tree_children, &subtree_h, &diag.nodes, &mut target_pos);
            ry += subtree_h[b];
        }

        let mut ly = CANVAS_MARGIN_Y + (side_h - left_h).max(0.0) / 2.0;
        let left_anchor_right = root_x - MINDMAP_H_GAP;
        for &b in &left_branches {
            assign_mindmap_coords_left(b, left_anchor_right, ly, &tree_children, &subtree_h, &diag.nodes, &mut target_pos);
            ly += subtree_h[b];
        }
    } else {
        let mut cur_top_y = CANVAS_MARGIN_Y;
        for &r in &forest_roots {
            assign_mindmap_coords(
                r,
                CANVAS_MARGIN_X,
                cur_top_y,
                &tree_children,
                &subtree_h,
                &diag.nodes,
                &mut target_pos,
            );
            cur_top_y += subtree_h[r] + MINDMAP_V_GAP;
        }
    }

    apply_positions_with_pinned_protection(diag, &target_pos, preserve_pinned);

    // 直接为每条脑图非自环边写入精确边界中点 2 锚点（不再调用正交折线路由器）
    for edge in &mut diag.edges {
        if edge.source_node_id == edge.target_node_id {
            edge.waypoints.clear();
            continue;
        }
        let (Some(&si), Some(&ti)) = (
            id_to_idx.get(&edge.source_node_id),
            id_to_idx.get(&edge.target_node_id),
        ) else {
            continue;
        };
        let sn = &diag.nodes[si];
        let tn = &diag.nodes[ti];
        let scx = sn.x + sn.w / 2.0;
        let scy = sn.y + sn.h / 2.0;
        let tcx = tn.x + tn.w / 2.0;
        let tcy = tn.y + tn.h / 2.0;
        let is_tree_edge = tree_children[si].contains(&ti) || tree_children[ti].contains(&si);

        let (p0, p1) = if tn.x >= sn.x + sn.w - 4.0 {
            (
                Point2D { x: sn.x + sn.w, y: scy },
                Point2D { x: tn.x, y: tcy },
            )
        } else if sn.x >= tn.x + tn.w - 4.0 {
            (
                Point2D { x: sn.x, y: scy },
                Point2D { x: tn.x + tn.w, y: tcy },
            )
        } else if is_tree_edge {
            if tcx >= scx {
                (
                    Point2D { x: sn.x + sn.w, y: scy },
                    Point2D { x: tn.x, y: tcy },
                )
            } else {
                (
                    Point2D { x: sn.x, y: scy },
                    Point2D { x: tn.x + tn.w, y: tcy },
                )
            }
        } else if tcy >= scy {
            (
                Point2D { x: scx, y: sn.y + sn.h },
                Point2D { x: tcx, y: tn.y },
            )
        } else {
            (
                Point2D { x: scx, y: sn.y },
                Point2D { x: tcx, y: tn.y + tn.h },
            )
        };
        edge.waypoints = vec![p0, p1];
    }
}

fn compute_mindmap_left_span(
    branches: &[usize],
    children: &[Vec<usize>],
    nodes: &[NodePresentation],
) -> f64 {
    let mut max_w = 0.0f64;
    for &u in branches {
        let child_span = compute_mindmap_left_span(&children[u], children, nodes);
        let self_span = if children[u].is_empty() {
            nodes[u].w
        } else {
            nodes[u].w + MINDMAP_H_GAP + child_span
        };
        max_w = max_w.max(self_span);
    }
    max_w
}

fn assign_mindmap_coords_left(
    u: usize,
    right_x: f64,
    top_y: f64,
    children: &[Vec<usize>],
    subtree_h: &[f64],
    nodes: &[NodePresentation],
    out: &mut [Option<(f64, f64)>],
) {
    let x = right_x - nodes[u].w;
    let y = top_y + (subtree_h[u] - MINDMAP_V_GAP - nodes[u].h).max(0.0) / 2.0;
    out[u] = Some((x, y));

    if children[u].is_empty() {
        return;
    }
    let children_total: f64 = children[u].iter().map(|&c| subtree_h[c]).sum();
    let mut child_y = top_y + (subtree_h[u] - children_total).max(0.0) / 2.0;
    let next_right_x = x - MINDMAP_H_GAP;
    for &c in &children[u] {
        assign_mindmap_coords_left(c, next_right_x, child_y, children, subtree_h, nodes, out);
        child_y += subtree_h[c];
    }
}

fn compute_mindmap_subtree_height(
    u: usize,
    children: &[Vec<usize>],
    nodes: &[NodePresentation],
    out: &mut [f64],
) -> f64 {
    let self_h = nodes[u].h + MINDMAP_V_GAP;
    if children[u].is_empty() {
        out[u] = self_h;
        return self_h;
    }
    let children_sum: f64 = children[u]
        .iter()
        .map(|&c| compute_mindmap_subtree_height(c, children, nodes, out))
        .sum();
    let total = self_h.max(children_sum);
    out[u] = total;
    total
}

fn assign_mindmap_coords(
    u: usize,
    x: f64,
    top_y: f64,
    children: &[Vec<usize>],
    subtree_h: &[f64],
    nodes: &[NodePresentation],
    out: &mut [Option<(f64, f64)>],
) {
    let y = top_y + (subtree_h[u] - MINDMAP_V_GAP - nodes[u].h).max(0.0) / 2.0;
    out[u] = Some((x, y));

    if children[u].is_empty() {
        return;
    }
    let children_total: f64 = children[u].iter().map(|&c| subtree_h[c]).sum();
    let mut child_y = top_y + (subtree_h[u] - children_total).max(0.0) / 2.0;
    let next_x = x + nodes[u].w + MINDMAP_H_GAP;
    for &c in &children[u] {
        assign_mindmap_coords(c, next_x, child_y, children, subtree_h, nodes, out);
        child_y += subtree_h[c];
    }
}

/// 分支 3：Astah 三栏式用例图布局（主 Actor 居左 + SystemBoundary 包裹双列用例 + 辅 Actor 居右，标准辐射直线）。
fn layout_use_case(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    preserve_pinned: bool,
) {
    // 依据 UML 2.5 规范，用例图非自环边统一采用辐射直线，彻底消除直角总线交叉
    for edge in &mut diag.edges {
        if edge.source_node_id != edge.target_node_id {
            edge.style = EdgeRouteStyle::Straight;
        }
    }

    let n_count = diag.nodes.len();
    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();

    let mut actor_indices = Vec::new();
    let mut usecase_indices = Vec::new();
    let mut boundary_indices = Vec::new();
    let mut other_indices = Vec::new();

    for (idx, node) in diag.nodes.iter().enumerate() {
        let el = node.element_id.as_deref().and_then(|id| elements.get(id));
        match resolve_node_kind(el, node) {
            Some(SemanticKind::Actor | SemanticKind::ExternalEntity) => actor_indices.push(idx),
            Some(SemanticKind::UseCase) => usecase_indices.push(idx),
            Some(SemanticKind::SystemBoundary) => boundary_indices.push(idx),
            _ => other_indices.push(idx),
        }
    }

    if usecase_indices.is_empty() && actor_indices.is_empty() {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    }

    // 统计各用例与 Actor 的连接邻接表，区分“被包含/扩展的子用例”与“主海平面用例”
    let mut actor_adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut uc_actor_adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut uc_main_adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut uc_has_actor: BTreeSet<usize> = BTreeSet::new();
    let mut is_sub_uc: BTreeSet<usize> = BTreeSet::new();
    for edge in &diag.edges {
        let (Some(&u), Some(&v)) = (
            id_to_idx.get(&edge.source_node_id),
            id_to_idx.get(&edge.target_node_id),
        ) else {
            continue;
        };
        if actor_indices.contains(&u) && usecase_indices.contains(&v) {
            actor_adj.entry(u).or_default().push(v);
            uc_actor_adj.entry(v).or_default().push(u);
            uc_has_actor.insert(v);
        } else if actor_indices.contains(&v) && usecase_indices.contains(&u) {
            actor_adj.entry(v).or_default().push(u);
            uc_actor_adj.entry(u).or_default().push(v);
            uc_has_actor.insert(u);
        } else if usecase_indices.contains(&u) && usecase_indices.contains(&v) {
            if edge.kind == RelationKind::Include {
                is_sub_uc.insert(v);
                uc_main_adj.entry(v).or_default().push(u);
            } else if edge.kind == RelationKind::Extend {
                is_sub_uc.insert(u);
                uc_main_adj.entry(u).or_default().push(v);
            }
        }
    }

    let mut main_ucs: Vec<usize> = Vec::new();
    let mut sub_ucs: Vec<usize> = Vec::new();
    for &u in &usecase_indices {
        if is_sub_uc.contains(&u) && !uc_has_actor.contains(&u) {
            sub_ucs.push(u);
        } else {
            main_ucs.push(u);
        }
    }

    // 划分左右侧 Actor
    let mut left_actors: Vec<usize> = Vec::new();
    let mut right_actors: Vec<usize> = Vec::new();
    for &a_idx in &actor_indices {
        let el = diag.nodes[a_idx]
            .element_id
            .as_deref()
            .and_then(|id| elements.get(id));
        let title = node_display_title(el, &diag.nodes[a_idx]);
        let lower = title.to_ascii_lowercase();
        let is_aux = lower.contains("gateway")
            || lower.contains("external")
            || lower.contains("robot")
            || title.contains("网关")
            || title.contains("外部")
            || title.contains("硬件")
            || title.contains("机器人")
            || title.contains("第三方")
            || title.contains("辅");
        if is_aux {
            right_actors.push(a_idx);
        } else {
            left_actors.push(a_idx);
        }
    }
    if actor_indices.len() >= 2 && right_actors.is_empty() && left_actors.len() >= 2 {
        if let Some(last) = left_actors.pop() {
            right_actors.push(last);
        }
    } else if actor_indices.len() >= 2 && left_actors.is_empty() && right_actors.len() >= 2 {
        let first = right_actors.remove(0);
        left_actors.push(first);
    }

    // 执行「Actor -> UseCase -> Actor」双向重心迭代排序（4 轮），最小化二分图辐射直线交叉
    for _ in 0..4 {
        let mut actor_weight: BTreeMap<usize, f64> = BTreeMap::new();
        let left_len = left_actors.len().max(1) as f64;
        for (pos, &a) in left_actors.iter().enumerate() {
            actor_weight.insert(a, (pos as f64 + 0.5) / left_len);
        }
        let right_len = right_actors.len().max(1) as f64;
        for (pos, &a) in right_actors.iter().enumerate() {
            actor_weight.insert(a, (pos as f64 + 0.5) / right_len);
        }
        let cur_uc_pos: BTreeMap<usize, f64> = main_ucs
            .iter()
            .enumerate()
            .map(|(i, &u)| (u, (i as f64 + 0.5) / main_ucs.len().max(1) as f64))
            .collect();
        main_ucs.sort_by(|&ua, &ub| {
            let wa = uc_actor_adj
                .get(&ua)
                .filter(|v| !v.is_empty())
                .map(|v| {
                    v.iter()
                        .filter_map(|a| actor_weight.get(a).copied())
                        .sum::<f64>()
                        / v.len() as f64
                })
                .unwrap_or_else(|| cur_uc_pos.get(&ua).copied().unwrap_or(0.5));
            let wb = uc_actor_adj
                .get(&ub)
                .filter(|v| !v.is_empty())
                .map(|v| {
                    v.iter()
                        .filter_map(|a| actor_weight.get(a).copied())
                        .sum::<f64>()
                        / v.len() as f64
                })
                .unwrap_or_else(|| cur_uc_pos.get(&ub).copied().unwrap_or(0.5));
            wa.total_cmp(&wb).then_with(|| ua.cmp(&ub))
        });

        let uc_len = main_ucs.len().max(1) as f64;
        let uc_weight: BTreeMap<usize, f64> = main_ucs
            .iter()
            .enumerate()
            .map(|(i, &u)| (u, (i as f64 + 0.5) / uc_len))
            .collect();
        for actors in [&mut left_actors, &mut right_actors] {
            let cur_a_pos: BTreeMap<usize, f64> = actors
                .iter()
                .enumerate()
                .map(|(i, &a)| (a, (i as f64 + 0.5) / actors.len().max(1) as f64))
                .collect();
            actors.sort_by(|&a, &b| {
                let wa = actor_adj
                    .get(&a)
                    .filter(|v| !v.is_empty())
                    .map(|v| {
                        let vals: Vec<f64> =
                            v.iter().filter_map(|u| uc_weight.get(u).copied()).collect();
                        if vals.is_empty() {
                            cur_a_pos.get(&a).copied().unwrap_or(0.5)
                        } else {
                            vals.iter().sum::<f64>() / vals.len() as f64
                        }
                    })
                    .unwrap_or_else(|| cur_a_pos.get(&a).copied().unwrap_or(0.5));
                let wb = actor_adj
                    .get(&b)
                    .filter(|v| !v.is_empty())
                    .map(|v| {
                        let vals: Vec<f64> =
                            v.iter().filter_map(|u| uc_weight.get(u).copied()).collect();
                        if vals.is_empty() {
                            cur_a_pos.get(&b).copied().unwrap_or(0.5)
                        } else {
                            vals.iter().sum::<f64>() / vals.len() as f64
                        }
                    })
                    .unwrap_or_else(|| cur_a_pos.get(&b).copied().unwrap_or(0.5));
                wa.total_cmp(&wb).then_with(|| a.cmp(&b))
            });
        }
    }

    // 从属用例按其关联主用例在 main_ucs 中的相对顺序排序
    let main_pos_map: BTreeMap<usize, f64> = main_ucs
        .iter()
        .enumerate()
        .map(|(i, &u)| (u, i as f64))
        .collect();
    sub_ucs.sort_by(|&sa, &sb| {
        let wa = uc_main_adj
            .get(&sa)
            .filter(|v| !v.is_empty())
            .map(|v| {
                let vals: Vec<f64> = v
                    .iter()
                    .filter_map(|m| main_pos_map.get(m).copied())
                    .collect();
                if vals.is_empty() {
                    f64::MAX
                } else {
                    vals.iter().sum::<f64>() / vals.len() as f64
                }
            })
            .unwrap_or(f64::MAX);
        let wb = uc_main_adj
            .get(&sb)
            .filter(|v| !v.is_empty())
            .map(|v| {
                let vals: Vec<f64> = v
                    .iter()
                    .filter_map(|m| main_pos_map.get(m).copied())
                    .collect();
                if vals.is_empty() {
                    f64::MAX
                } else {
                    vals.iter().sum::<f64>() / vals.len() as f64
                }
            })
            .unwrap_or(f64::MAX);
        wa.total_cmp(&wb).then_with(|| sa.cmp(&sb))
    });

    let left_col_max_w = left_actors
        .iter()
        .map(|&i| diag.nodes[i].w)
        .fold(0.0, f64::max);
    let is_compact_uc = main_ucs.len() <= 4 && sub_ucs.len() <= 2;
    let actor_side_gap = if is_compact_uc { 136.0 } else { 196.0 };
    // 左侧 Actor 与 SystemBoundary 之间保留充足净空供辐射直线标签错位展示
    let uc_area_left = if left_actors.is_empty() {
        CANVAS_MARGIN_X + 40.0
    } else {
        CANVAS_MARGIN_X + left_col_max_w + actor_side_gap + CONTAINER_PAD_SIDE
    };
    let uc_area_top = CANVAS_MARGIN_Y + if boundary_indices.is_empty() { 16.0 } else { 60.0 };

    // 主用例多列纵向排列（<= 7 个强制 1 列，> 7 个排 2 列，并按左右 Actor 亲和度优先分配列）
    let main_cols = if main_ucs.len() > 7 { 2 } else { 1 };
    let rows_per_main_col = if main_cols == 1 {
        main_ucs.len()
    } else {
        (main_ucs.len() + 1) / 2
    }
    .max(1);

    let mut uc_cols: Vec<Vec<usize>> = vec![Vec::new(); main_cols];
    if main_cols == 1 {
        for &u in &main_ucs {
            uc_cols[0].push(u);
        }
    } else {
        let left_set: BTreeSet<usize> = left_actors.iter().copied().collect();
        let right_set: BTreeSet<usize> = right_actors.iter().copied().collect();
        let mut col0 = Vec::new();
        let mut col1 = Vec::new();
        let mut neutral = Vec::new();
        for &u in &main_ucs {
            let actors = uc_actor_adj.get(&u);
            let has_l = actors.is_some_and(|v| v.iter().any(|a| left_set.contains(a)));
            let has_r = actors.is_some_and(|v| v.iter().any(|a| right_set.contains(a)));
            if has_l && !has_r && col0.len() < rows_per_main_col {
                col0.push(u);
            } else if has_r && !has_l && col1.len() < rows_per_main_col {
                col1.push(u);
            } else {
                neutral.push(u);
            }
        }
        for u in neutral {
            if col0.len() <= col1.len() && col0.len() < rows_per_main_col {
                col0.push(u);
            } else {
                col1.push(u);
            }
        }
        uc_cols[0] = col0;
        uc_cols[1] = col1;
    }

    let mut target_pos: Vec<Option<(f64, f64)>> = vec![None; n_count];
    let mut cur_x = uc_area_left;
    let mut main_max_right = uc_area_left;
    let mut uc_max_bottom = uc_area_top;
    let uc_col_gap = 84.0;
    let uc_row_gap = if is_compact_uc { 54.0 } else { 44.0 };
    let mut placed_uc_rects: Vec<(usize, Rect)> = Vec::new();

    for col in &uc_cols {
        if col.is_empty() {
            continue;
        }
        let col_w = col.iter().map(|&i| diag.nodes[i].w).fold(156.0, f64::max);
        let mut cur_y = uc_area_top;
        for &u in col {
            let nw = diag.nodes[u].w;
            let nh = diag.nodes[u].h;
            let nx = cur_x + (col_w - nw) / 2.0;
            target_pos[u] = Some((nx, cur_y));
            placed_uc_rects.push((u, (nx, cur_y, nw, nh)));
            main_max_right = main_max_right.max(nx + nw);
            uc_max_bottom = uc_max_bottom.max(cur_y + nh);
            cur_y += nh + uc_row_gap;
        }
        cur_x += col_w + uc_col_gap;
    }

    let sub_col_w = sub_ucs
        .iter()
        .map(|&i| diag.nodes[i].w)
        .fold(0.0_f64, f64::max);
    let sub_right_reserve = if sub_ucs.is_empty() {
        0.0
    } else {
        uc_col_gap + sub_col_w.max(156.0)
    };
    let mut uc_max_right = main_max_right;

    // 先预放置左右 Actor（基于主用例中心），以便精确检测 Actor <-> UseCase 辐射线段碰撞
    let uc_mid_y = (uc_area_top + uc_max_bottom) / 2.0;
    let place_actor_column =
        |actors: &[usize], fixed_x: f64, target: &mut Vec<Option<(f64, f64)>>| {
            if actors.is_empty() {
                return;
            }
            let gap = if is_compact_uc { 74.0 } else { 58.0 };
            let total_h: f64 = actors.iter().map(|&i| diag.nodes[i].h).sum::<f64>()
                + gap * (actors.len().saturating_sub(1) as f64);
            let mut ay = (uc_mid_y - total_h / 2.0).max(CANVAS_MARGIN_Y);
            for &a in actors {
                target[a] = Some((fixed_x, ay));
                ay += diag.nodes[a].h + gap;
            }
        };

    place_actor_column(&left_actors, CANVAS_MARGIN_X, &mut target_pos);
    let right_actor_x = main_max_right + sub_right_reserve + actor_side_gap;
    place_actor_column(&right_actors, right_actor_x, &mut target_pos);

    // 若有 include/extend 子用例，检测并确保 0 穿 Actor <-> UseCase 椭圆直线
    if !sub_ucs.is_empty() {
        let actor_lines: Vec<(usize, usize)> = diag
            .edges
            .iter()
            .filter_map(|e| {
                let (&u, &v) = (
                    id_to_idx.get(&e.source_node_id)?,
                    id_to_idx.get(&e.target_node_id)?,
                );
                if (actor_indices.contains(&u) && usecase_indices.contains(&v))
                    || (actor_indices.contains(&v) && usecase_indices.contains(&u))
                {
                    Some((u, v))
                } else {
                    None
                }
            })
            .collect();

        let sub_col_x = main_max_right + uc_col_gap;
        let sub_eff_col_w = sub_col_w.max(156.0);
        let mut cur_sub_y = uc_area_top;

        for &su in &sub_ucs {
            let nw = diag.nodes[su].w;
            let nh = diag.nodes[su].h;
            let pref_y = uc_main_adj
                .get(&su)
                .filter(|v| !v.is_empty())
                .and_then(|v| {
                    let ys: Vec<f64> = v
                        .iter()
                        .filter_map(|m| target_pos[*m].map(|p| p.1 + diag.nodes[*m].h / 2.0 - nh / 2.0))
                        .collect();
                    if ys.is_empty() {
                        None
                    } else {
                        Some(ys.iter().sum::<f64>() / ys.len() as f64)
                    }
                })
                .unwrap_or(cur_sub_y)
                .max(uc_area_top);

            let is_sub_pos_clear = |cx: f64, cy: f64| -> bool {
                let cand = (cx, cy, nw, nh);
                if placed_uc_rects
                    .iter()
                    .any(|&(_, r)| rects_overlap(cand, r, 24.0))
                {
                    return false;
                }
                for &(eu, ev) in &actor_lines {
                    if eu == su || ev == su {
                        continue;
                    }
                    let (Some(pu), Some(pv)) = (target_pos[eu], target_pos[ev]) else {
                        continue;
                    };
                    let p0 = Point2D {
                        x: pu.0 + diag.nodes[eu].w / 2.0,
                        y: pu.1 + diag.nodes[eu].h / 2.0,
                    };
                    let p1 = Point2D {
                        x: pv.0 + diag.nodes[ev].w / 2.0,
                        y: pv.1 + diag.nodes[ev].h / 2.0,
                    };
                    if segment_hits_rect_any_angle(p0, p1, cand, 8.0) {
                        return false;
                    }
                }
                true
            };

            let right_nx = sub_col_x + (sub_eff_col_w - nw) / 2.0;
            let last_main_nx = uc_area_left
                + (uc_cols[0]
                    .iter()
                    .map(|&i| diag.nodes[i].w)
                    .fold(156.0, f64::max)
                    - nw)
                    / 2.0;
            let mut chosen: Option<(f64, f64)> = None;
            let y_offsets = [
                0.0, 44.0, -44.0, 88.0, -88.0, 132.0, -132.0, 176.0, -176.0, 220.0, -220.0, 264.0,
            ];
            for &dy in &y_offsets {
                let cy = (pref_y + dy).max(uc_area_top);
                if is_sub_pos_clear(right_nx, cy) {
                    chosen = Some((right_nx, cy));
                    break;
                }
            }
            // 若右子列全被右 Actor 放射线阻挡，尝试放在主用例列远离连线侧（主列下方或上方安全错位栏）
            if chosen.is_none() {
                for step in 0..10 {
                    let cy = uc_max_bottom + uc_row_gap + step as f64 * (nh + 28.0);
                    if is_sub_pos_clear(last_main_nx, cy) {
                        chosen = Some((last_main_nx, cy));
                        break;
                    }
                }
            }
            if chosen.is_none() {
                for step in 0..10 {
                    let cy = uc_max_bottom + uc_row_gap + step as f64 * (nh + 28.0);
                    if is_sub_pos_clear(right_nx, cy) {
                        chosen = Some((right_nx, cy));
                        break;
                    }
                }
            }
            let (fx, fy) = chosen.unwrap_or((right_nx, cur_sub_y.max(pref_y)));
            target_pos[su] = Some((fx, fy));
            placed_uc_rects.push((su, (fx, fy, nw, nh)));
            uc_max_right = uc_max_right.max(fx + nw);
            uc_max_bottom = uc_max_bottom.max(fy + nh);
            cur_sub_y = (fy + nh + uc_row_gap).max(cur_sub_y);
        }

        // 若子用例最终放置超出最初估计边界，则向右微调右侧 Actor 保持 actor_side_gap 净空
        if !right_actors.is_empty() && uc_max_right + actor_side_gap > right_actor_x {
            place_actor_column(&right_actors, uc_max_right + actor_side_gap, &mut target_pos);
        }
    }

    // 其他注释或辅助元素置放在底部一行
    if !other_indices.is_empty() {
        let mut ox = uc_area_left;
        let oy = uc_max_bottom + 76.0;
        for &o in &other_indices {
            target_pos[o] = Some((ox, oy));
            ox += diag.nodes[o].w + 48.0;
        }
    }

    apply_positions_with_pinned_protection(diag, &target_pos, preserve_pinned);

    // 依据落位后的用例真实包围盒更新 SystemBoundary
    let parent_ids: BTreeSet<String> = diag
        .nodes
        .iter()
        .filter_map(|n| n.parent_node_id.clone())
        .collect();
    let is_container: Vec<bool> = (0..n_count)
        .map(|i| boundary_indices.contains(&i) || parent_ids.contains(&diag.nodes[i].id))
        .collect();
    if !boundary_indices.is_empty() {
        update_container_bounds(diag, elements, &is_container, preserve_pinned);
    }

    route_orthogonal_edges(diag, elements);
}

/// 分支 4：Astah 标准垂直分栏泳道布局（多泳道并排等高且严格不重叠）。
fn layout_swimlane_partitioned(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    preserve_pinned: bool,
) {
    let n_count = diag.nodes.len();
    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();

    let mut lane_indices: Vec<usize> = (0..n_count)
        .filter(|&i| {
            let el = diag.nodes[i]
                .element_id
                .as_deref()
                .and_then(|id| elements.get(id));
            resolve_node_kind(el, &diag.nodes[i]) == Some(SemanticKind::Swimlane)
        })
        .collect();
    if lane_indices.is_empty() {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    }

    let lane_set: BTreeSet<usize> = lane_indices.iter().copied().collect();
    if preserve_pinned && lane_indices.iter().any(|&i| diag.nodes[i].pinned) {
        lane_indices.sort_by(|&a, &b| {
            diag.nodes[a]
                .x
                .total_cmp(&diag.nodes[b].x)
                .then_with(|| a.cmp(&b))
        });
    }

    let non_lane_indices: Vec<usize> = (0..n_count).filter(|i| !lane_set.contains(i)).collect();
    if non_lane_indices.is_empty() {
        let mut lx = CANVAS_MARGIN_X;
        for &li in &lane_indices {
            if !(preserve_pinned && diag.nodes[li].pinned) {
                diag.nodes[li].x = lx;
                diag.nodes[li].y = CANVAS_MARGIN_Y;
            }
            diag.nodes[li].w = diag.nodes[li].w.max(260.0);
            diag.nodes[li].h = diag.nodes[li].h.max(360.0);
            lx = diag.nodes[li].x + diag.nodes[li].w + 6.0;
        }
        return;
    }

    // 1. 计算全部动作/判定/同步节点的全局纵向步骤层
    let mut raw_edges: Vec<(usize, usize)> = Vec::new();
    for edge in &diag.edges {
        let (Some(&u), Some(&v)) = (
            id_to_idx.get(&edge.source_node_id),
            id_to_idx.get(&edge.target_node_id),
        ) else {
            continue;
        };
        if u == v || lane_set.contains(&u) || lane_set.contains(&v) {
            continue;
        }
        if !raw_edges.contains(&(u, v)) {
            raw_edges.push((u, v));
        }
    }
    let dag_edges = break_cycles_dfs(&non_lane_indices, &raw_edges);
    let layer_of = assign_longest_path_layers(&non_lane_indices, &dag_edges);
    let max_layer = layer_of.values().copied().max().unwrap_or(0);

    // 2. 将所有非泳道节点归属于对应泳道列（无 parent_node_id 的挂入第 0 列）
    let lane_id_to_col: BTreeMap<&str, usize> = lane_indices
        .iter()
        .enumerate()
        .map(|(col, &li)| (diag.nodes[li].id.as_str(), col))
        .collect();
    let mut col_of: BTreeMap<usize, usize> = BTreeMap::new();
    for &u in &non_lane_indices {
        let col = diag.nodes[u]
            .parent_node_id
            .as_deref()
            .and_then(|pid| lane_id_to_col.get(pid).copied())
            .unwrap_or(0);
        col_of.insert(u, col);
    }

    // 3. 按 (layer, lane_col) 聚合；识别分叉 Decision（出度 >= 2 且带长守卫文字）并自适应撑宽泳道与层距
    let lane_count = lane_indices.len();
    let mut cell_subrows: BTreeMap<(usize, usize), Vec<Vec<usize>>> = BTreeMap::new();
    let mut col_content_w = vec![200.0_f64; lane_count];
    for (col, &li) in lane_indices.iter().enumerate() {
        let el = diag.nodes[li]
            .element_id
            .as_deref()
            .and_then(|id| elements.get(id));
        let title_w = estimate_text_width(node_display_title(el, &diag.nodes[li]), 8.5) + 48.0;
        col_content_w[col] = col_content_w[col].max(title_w);
    }

    let mut out_edges_by_node: BTreeMap<usize, Vec<(usize, f64)>> = BTreeMap::new();
    let mut in_nodes_by_node: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for edge in &diag.edges {
        let (Some(&u), Some(&v)) = (
            id_to_idx.get(&edge.source_node_id),
            id_to_idx.get(&edge.target_node_id),
        ) else {
            continue;
        };
        if u == v || lane_set.contains(&u) || lane_set.contains(&v) {
            continue;
        }
        let guard_w = estimate_text_width(edge.label.trim(), 7.8);
        out_edges_by_node.entry(u).or_default().push((v, guard_w));
        in_nodes_by_node.entry(v).or_default().push(u);
    }

    let mut lane_has_wide_decision = vec![false; lane_count];
    let mut lane_branch_gap = vec![36.0_f64; lane_count];
    let mut col_extra_guard_pad = vec![0.0_f64; lane_count];
    let mut layer_has_wide_branch = vec![false; max_layer + 1];

    for &u in &non_lane_indices {
        let el = diag.nodes[u]
            .element_id
            .as_deref()
            .and_then(|id| elements.get(id));
        let is_decision = matches!(
            resolve_node_kind(el, &diag.nodes[u]),
            Some(SemanticKind::Decision | SemanticKind::ChoiceState)
        );
        if !is_decision {
            continue;
        }
        let Some(outs) = out_edges_by_node.get(&u) else {
            continue;
        };
        if outs.len() < 2 {
            continue;
        }
        let max_guard_w = outs.iter().map(|(_, gw)| *gw).fold(0.0_f64, f64::max);
        if max_guard_w < 32.0 {
            continue;
        }
        let d_col = col_of[&u];
        let d_layer = layer_of.get(&u).copied().unwrap_or(0);
        let needed_gap = (max_guard_w + 56.0).max(156.0);
        lane_has_wide_decision[d_col] = true;
        lane_branch_gap[d_col] = lane_branch_gap[d_col].max(needed_gap);
        col_extra_guard_pad[d_col] =
            col_extra_guard_pad[d_col].max((max_guard_w * 0.9).min(140.0));
        layer_has_wide_branch[d_layer] = true;

        let mut target_lane_counts: BTreeMap<usize, usize> = BTreeMap::new();
        for &(v, _) in outs {
            let t_col = col_of[&v];
            let t_layer = layer_of.get(&v).copied().unwrap_or(0);
            layer_has_wide_branch[t_layer] = true;
            *target_lane_counts.entry(t_col).or_insert(0) += 1;
        }
        for (t_col, cnt) in target_lane_counts {
            if cnt >= 2 {
                lane_has_wide_decision[t_col] = true;
                lane_branch_gap[t_col] = lane_branch_gap[t_col].max(needed_gap);
            }
        }
    }

    let mut layer_subrow_count = vec![1usize; max_layer + 1];
    for l in 0..=max_layer {
        for col in 0..lane_count {
            let mut items: Vec<usize> = non_lane_indices
                .iter()
                .copied()
                .filter(|u| layer_of.get(u).copied().unwrap_or(0) == l && col_of[u] == col)
                .collect();
            if items.is_empty() {
                continue;
            }
            // 按跨泳道邻接列重心排序，减少分岔连线交叉
            items.sort_by(|&a, &b| {
                let bary = |node_idx: usize| -> f64 {
                    let mut sum = 0.0;
                    let mut cnt = 0usize;
                    if let Some(ins) = in_nodes_by_node.get(&node_idx) {
                        for &p in ins {
                            sum += col_of[&p] as f64;
                            cnt += 1;
                        }
                    }
                    if let Some(outs) = out_edges_by_node.get(&node_idx) {
                        for &(q, _) in outs {
                            sum += col_of[&q] as f64;
                            cnt += 1;
                        }
                    }
                    if cnt == 0 {
                        col as f64
                    } else {
                        sum / cnt as f64
                    }
                };
                bary(a).total_cmp(&bary(b)).then_with(|| a.cmp(&b))
            });

            let chunk_size = if lane_has_wide_decision[col] && items.len() <= 3 {
                3
            } else {
                2
            };
            let cell_gap = lane_branch_gap[col];
            let subrows: Vec<Vec<usize>> = items.chunks(chunk_size).map(|c| c.to_vec()).collect();
            layer_subrow_count[l] = layer_subrow_count[l].max(subrows.len());
            for sr in &subrows {
                let w_sum: f64 = sr.iter().map(|&u| diag.nodes[u].w).sum::<f64>()
                    + cell_gap * (sr.len().saturating_sub(1) as f64);
                let single_guard_w = if sr.len() == 1 {
                    diag.nodes[sr[0]].w + col_extra_guard_pad[col]
                } else {
                    0.0
                };
                col_content_w[col] = col_content_w[col].max(w_sum).max(single_guard_w);
            }
            cell_subrows.insert((l, col), subrows);
        }
    }

    // 4. 分配互不重叠的垂直泳道列 X 坐标与宽度
    let lane_gap = 6.0;
    let mut lane_x = vec![0.0; lane_count];
    let mut lane_w = vec![0.0; lane_count];
    let mut cur_lx = CANVAS_MARGIN_X;
    for col in 0..lane_count {
        let li = lane_indices[col];
        let w = (col_content_w[col] + CONTAINER_PAD_SIDE * 2.0).max(248.0);
        let x = if preserve_pinned && diag.nodes[li].pinned {
            diag.nodes[li].x.max(cur_lx)
        } else {
            cur_lx
        };
        lane_x[col] = x;
        lane_w[col] = w;
        cur_lx = x + w + lane_gap;
    }

    // 5. 自顶向下排布每一全局层的子节点坐标
    let mut target_pos: Vec<Option<(f64, f64)>> = vec![None; n_count];
    let mut cur_y = CANVAS_MARGIN_Y + CONTAINER_PAD_TOP + 26.0;
    let subrow_v_gap = 42.0;

    for l in 0..=max_layer {
        let num_sr = layer_subrow_count[l];
        let row_v_gap = if layer_has_wide_branch[l]
            || (l + 1 <= max_layer && layer_has_wide_branch[l + 1])
        {
            96.0
        } else {
            58.0
        };
        for sr_idx in 0..num_sr {
            let mut sr_max_h = 0.0f64;
            for col in 0..lane_count {
                let Some(subrows) = cell_subrows.get(&(l, col)) else {
                    continue;
                };
                let Some(sr) = subrows.get(sr_idx) else {
                    continue;
                };
                let cell_gap = lane_branch_gap[col];
                let row_w: f64 = sr.iter().map(|&u| diag.nodes[u].w).sum::<f64>()
                    + cell_gap * (sr.len().saturating_sub(1) as f64);
                let mut nx = lane_x[col] + (lane_w[col] - row_w) / 2.0;
                for &u in sr {
                    target_pos[u] = Some((nx, cur_y));
                    sr_max_h = sr_max_h.max(diag.nodes[u].h);
                    nx += diag.nodes[u].w + cell_gap;
                }
            }
            if sr_max_h > 0.0 {
                cur_y += sr_max_h + if sr_idx + 1 < num_sr { subrow_v_gap } else { row_v_gap };
            }
        }
    }

    // 落位非泳道子节点（锁定保护）
    for &u in &non_lane_indices {
        if let Some((tx, ty)) = target_pos[u] {
            if !(preserve_pinned && diag.nodes[u].pinned) {
                diag.nodes[u].x = tx;
                diag.nodes[u].y = ty;
            }
        }
    }

    // 若存在 pinned 子节点越界，微调对应泳道宽并统一底部高
    for col in 0..lane_count {
        let li = lane_indices[col];
        let mut right_edge = lane_x[col] + lane_w[col];
        for &u in &non_lane_indices {
            if col_of[&u] == col {
                right_edge = right_edge.max(diag.nodes[u].x + diag.nodes[u].w + CONTAINER_PAD_SIDE);
            }
        }
        lane_w[col] = right_edge - lane_x[col];
        // 若向右扩展会碰撞下一泳道，推开右侧泳道及右侧所有节点
        if col + 1 < lane_count && lane_x[col] + lane_w[col] + lane_gap > lane_x[col + 1] {
            let delta = (lane_x[col] + lane_w[col] + lane_gap) - lane_x[col + 1];
            for shift_col in (col + 1)..lane_count {
                lane_x[shift_col] += delta;
                for &u in &non_lane_indices {
                    if col_of[&u] == shift_col && !(preserve_pinned && diag.nodes[u].pinned) {
                        diag.nodes[u].x += delta;
                    }
                }
            }
        }
        diag.nodes[li].x = lane_x[col];
        diag.nodes[li].y = CANVAS_MARGIN_Y;
        diag.nodes[li].w = lane_w[col];
    }

    let max_bottom = non_lane_indices
        .iter()
        .map(|&u| diag.nodes[u].y + diag.nodes[u].h)
        .fold(CANVAS_MARGIN_Y + 260.0, f64::max);
    let uniform_h = (max_bottom + CONTAINER_PAD_SIDE - CANVAS_MARGIN_Y).max(360.0);
    for &li in &lane_indices {
        diag.nodes[li].h = uniform_h;
    }

    route_orthogonal_edges(diag, elements);
}

/// 分支 4.5：Yourdon/DeMarco 数据流图横向分层布局（L0 中心放射 + L1/L2 三栏流：外部实体 ⇄ 加工处理 ⇄ 数据存储）。
fn layout_data_flow(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    preserve_pinned: bool,
) {
    let has_containers = diag.nodes.iter().any(|n| {
        let el = n.element_id.as_deref().and_then(|id| elements.get(id));
        is_container_node(el, n) || n.parent_node_id.is_some()
    });
    if has_containers {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    }

    let n_count = diag.nodes.len();
    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();

    let mut externals = Vec::new();
    let mut processes = Vec::new();
    let mut stores = Vec::new();
    let mut others = Vec::new();

    for (idx, node) in diag.nodes.iter().enumerate() {
        let el = node.element_id.as_deref().and_then(|id| elements.get(id));
        match resolve_node_kind(el, node) {
            Some(SemanticKind::ExternalEntity | SemanticKind::Actor) => externals.push(idx),
            Some(SemanticKind::Process) => processes.push(idx),
            Some(SemanticKind::DataStore) => stores.push(idx),
            _ => others.push(idx),
        }
    }

    if processes.is_empty() || (externals.is_empty() && stores.is_empty()) {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    }

    let mut target_pos: Vec<Option<(f64, f64)>> = vec![None; n_count];

    // 情况 A：L0 Context DFD（仅 1 个总加工 P0，0 个数据存储）—— P0 >= 240x140，外部实体左<=2/右<=2/下上四向环绕正对 P0
    if processes.len() == 1 && stores.is_empty() && externals.len() >= 2 {
        let p0 = processes[0];
        diag.nodes[p0].w = diag.nodes[p0].w.max(240.0);
        diag.nodes[p0].h = diag.nodes[p0].h.max(140.0);

        let left_cnt = (externals.len().min(4) + 1) / 2;
        let right_cnt = externals.len().min(4) - left_cnt;
        let left_exts = &externals[..left_cnt];
        let right_exts = &externals[left_cnt..(left_cnt + right_cnt)];
        let rem_exts = &externals[(left_cnt + right_cnt)..];
        let bottom_cnt = (rem_exts.len() + 1) / 2;
        let bottom_exts = &rem_exts[..bottom_cnt];
        let top_exts = &rem_exts[bottom_cnt..];

        let side_h_gap = 280.0;
        let side_v_gap = 20.0;
        let tb_h_gap = 28.0;
        let tb_v_gap = 160.0;

        let calc_col_h = |idxs: &[usize], gap: f64| -> f64 {
            if idxs.is_empty() {
                0.0
            } else {
                idxs.iter().map(|&i| diag.nodes[i].h).sum::<f64>()
                    + gap * (idxs.len().saturating_sub(1) as f64)
            }
        };
        let calc_row_w = |nodes: &[NodePresentation], idxs: &[usize], gap: f64| -> f64 {
            if idxs.is_empty() {
                0.0
            } else {
                idxs.iter().map(|&i| nodes[i].w).sum::<f64>()
                    + gap * (idxs.len().saturating_sub(1) as f64)
            }
        };

        let left_h = calc_col_h(left_exts, side_v_gap);
        let right_h = calc_col_h(right_exts, side_v_gap);
        let p0_h = diag.nodes[p0].h.max(left_h).max(right_h);
        diag.nodes[p0].h = p0_h;

        let top_h = top_exts.iter().map(|&i| diag.nodes[i].h).fold(0.0, f64::max);
        let bot_h = bottom_exts
            .iter()
            .map(|&i| diag.nodes[i].h)
            .fold(0.0, f64::max);

        let left_max_w = left_exts.iter().map(|&i| diag.nodes[i].w).fold(140.0, f64::max);
        let p0_w = diag.nodes[p0].w;
        let top_band_offset = if top_exts.is_empty() {
            0.0
        } else {
            top_h + tb_v_gap
        };
        let mid_y = CANVAS_MARGIN_Y + top_band_offset + p0_h / 2.0;

        let mut ly = mid_y - left_h / 2.0;
        for &ei in left_exts {
            target_pos[ei] = Some((CANVAS_MARGIN_X + (left_max_w - diag.nodes[ei].w) / 2.0, ly));
            ly += diag.nodes[ei].h + side_v_gap;
        }

        let p0_x = CANVAS_MARGIN_X + left_max_w + side_h_gap;
        let p0_y = mid_y - p0_h / 2.0;
        target_pos[p0] = Some((p0_x, p0_y));

        let right_x = p0_x + p0_w + side_h_gap;
        let mut ry = mid_y - right_h / 2.0;
        for &ei in right_exts {
            target_pos[ei] = Some((right_x, ry));
            ry += diag.nodes[ei].h + side_v_gap;
        }

        let p0_cx = p0_x + p0_w / 2.0;
        if !top_exts.is_empty() {
            let tw = calc_row_w(&diag.nodes, top_exts, tb_h_gap);
            let mut tx = p0_cx - tw / 2.0;
            let ty = CANVAS_MARGIN_Y;
            for &ei in top_exts {
                target_pos[ei] = Some((tx, ty));
                tx += diag.nodes[ei].w + tb_h_gap;
            }
        }
        if !bottom_exts.is_empty() {
            let bw = calc_row_w(&diag.nodes, bottom_exts, tb_h_gap);
            let mut bx = p0_cx - bw / 2.0;
            let by = p0_y + p0_h + tb_v_gap;
            for &ei in bottom_exts {
                target_pos[ei] = Some((bx, by));
                bx += diag.nodes[ei].w + tb_h_gap;
            }
        }

        let max_bottom = p0_y + p0_h + if bottom_exts.is_empty() { 0.0 } else { tb_v_gap + bot_h };
        if !others.is_empty() {
            let mut ox = p0_x;
            let oy = max_bottom + 64.0;
            for &oi in &others {
                target_pos[oi] = Some((ox, oy));
                ox += diag.nodes[oi].w + 40.0;
            }
        }
    } else {
        // 情况 B：L1/L2 多加工与存储 DFD —— 对 externals / processes / stores 执行 4 轮双向重心扫描排序
        let mut undirected_adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for edge in &diag.edges {
            let (Some(&u), Some(&v)) = (
                id_to_idx.get(&edge.source_node_id),
                id_to_idx.get(&edge.target_node_id),
            ) else {
                continue;
            };
            if u != v {
                undirected_adj.entry(u).or_default().push(v);
                undirected_adj.entry(v).or_default().push(u);
            }
        }

        let ext_set: BTreeSet<usize> = externals.iter().copied().collect();
        let store_set: BTreeSet<usize> = stores.iter().copied().collect();
        let proc_set: BTreeSet<usize> = processes.iter().copied().collect();

        for _ in 0..4 {
            let mut pos_map: BTreeMap<usize, f64> = BTreeMap::new();
            for list in [&externals, &processes, &stores] {
                let len = list.len().max(1) as f64;
                for (i, &idx) in list.iter().enumerate() {
                    pos_map.insert(idx, (i as f64 + 0.5) / len);
                }
            }

            // 1. 重排中间列 processes（结合外部实体、数据存储及同列过程重心）
            processes.sort_by(|&a, &b| {
                let score = |idx: usize| -> f64 {
                    let mut sum = 0.0;
                    let mut w_sum = 0.0;
                    if let Some(nbrs) = undirected_adj.get(&idx) {
                        for &nb in nbrs {
                            if let Some(&p) = pos_map.get(&nb) {
                                let w = if ext_set.contains(&nb) || store_set.contains(&nb) {
                                    1.0
                                } else {
                                    0.45
                                };
                                sum += p * w;
                                w_sum += w;
                            }
                        }
                    }
                    if w_sum > 0.0 {
                        sum / w_sum
                    } else {
                        pos_map.get(&idx).copied().unwrap_or(0.5)
                    }
                };
                score(a).total_cmp(&score(b)).then_with(|| a.cmp(&b))
            });

            // 2. 刷新 processes 位置，再反向重排 externals 与 stores
            let proc_len = processes.len().max(1) as f64;
            for (i, &idx) in processes.iter().enumerate() {
                pos_map.insert(idx, (i as f64 + 0.5) / proc_len);
            }
            for col_items in [&mut externals, &mut stores] {
                col_items.sort_by(|&a, &b| {
                    let score = |idx: usize| -> f64 {
                        let mut sum = 0.0;
                        let mut w_sum = 0.0;
                        if let Some(nbrs) = undirected_adj.get(&idx) {
                            for &nb in nbrs {
                                if let Some(&p) = pos_map.get(&nb) {
                                    let w = if proc_set.contains(&nb) { 1.0 } else { 0.4 };
                                    sum += p * w;
                                    w_sum += w;
                                }
                            }
                        }
                        if w_sum > 0.0 {
                            sum / w_sum
                        } else {
                            pos_map.get(&idx).copied().unwrap_or(0.5)
                        }
                    };
                    score(a).total_cmp(&score(b)).then_with(|| a.cmp(&b))
                });
            }
        }

        let calc_col_h = |idxs: &[usize], gap: f64| -> f64 {
            if idxs.is_empty() {
                0.0
            } else {
                idxs.iter().map(|&i| diag.nodes[i].h).sum::<f64>()
                    + gap * (idxs.len().saturating_sub(1) as f64)
            }
        };

        let ext_max_w = externals.iter().map(|&i| diag.nodes[i].w).fold(0.0, f64::max);
        let proc_max_w = processes.iter().map(|&i| diag.nodes[i].w).fold(0.0, f64::max);
        let l1_row_gap = 112.0;
        let proc_gap = 112.0;
        let ext_h = calc_col_h(&externals, l1_row_gap);
        let proc_h = calc_col_h(&processes, proc_gap);
        let store_h = calc_col_h(&stores, l1_row_gap);
        let total_h = ext_h.max(proc_h).max(store_h);
        let mid_y = CANVAS_MARGIN_Y + total_h / 2.0;

        let mut cur_x = CANVAS_MARGIN_X + 56.0;
        let l1_col_gap = 380.0;
        if !externals.is_empty() {
            let mut ey = mid_y - ext_h / 2.0;
            for &ei in &externals {
                target_pos[ei] = Some((cur_x + (ext_max_w - diag.nodes[ei].w) / 2.0, ey));
                ey += diag.nodes[ei].h + l1_row_gap;
            }
            cur_x += ext_max_w + l1_col_gap;
        }

        let mut py = mid_y - proc_h / 2.0;
        for &pi in &processes {
            target_pos[pi] = Some((cur_x + (proc_max_w - diag.nodes[pi].w) / 2.0, py));
            py += diag.nodes[pi].h + proc_gap;
        }
        cur_x += proc_max_w + l1_col_gap;

        if !stores.is_empty() {
            let mut sy = mid_y - store_h / 2.0;
            for &si in &stores {
                target_pos[si] = Some((cur_x, sy));
                sy += diag.nodes[si].h + l1_row_gap;
            }
        }

        if !others.is_empty() {
            let mut ox = CANVAS_MARGIN_X;
            let oy = CANVAS_MARGIN_Y + total_h + 64.0;
            for &oi in &others {
                target_pos[oi] = Some((ox, oy));
                ox += diag.nodes[oi].w + 40.0;
            }
        }
    }

    apply_positions_with_pinned_protection(diag, &target_pos, preserve_pinned);
    route_orthogonal_edges(diag, elements);
}

/// 判断任意角度线段 `(p0, p1)` 是否穿入或擦碰外扩 `pad` 后的矩形。
fn segment_hits_rect_any_angle(p0: Point2D, p1: Point2D, r: Rect, pad: f64) -> bool {
    let rx0 = r.0 - pad;
    let ry0 = r.1 - pad;
    let rx1 = r.0 + r.2 + pad;
    let ry1 = r.1 + r.3 + pad;
    let dx = p1.x - p0.x;
    let dy = p1.y - p0.y;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    for (p, q) in [
        (-dx, p0.x - rx0),
        (dx, rx1 - p0.x),
        (-dy, p0.y - ry0),
        (dy, ry1 - p0.y),
    ] {
        if p.abs() < 1e-9 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                if t > t1 {
                    return false;
                }
                t0 = t0.max(t);
            } else {
                if t < t0 {
                    return false;
                }
                t1 = t1.min(t);
            }
        }
    }
    t0 <= t1
}

/// 分支 4.8：ER 图布局 —— 当无容器、非纯 Chen 氏图且存在度数 >= 4 的中心主表时，
/// 启用中心星型四象限辐射布局；其余复杂/分层 ER 图回退至 Sugiyama。
fn layout_entity_relationship(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    preserve_pinned: bool,
) {
    let has_containers = diag.nodes.iter().any(|n| {
        let el = n.element_id.as_deref().and_then(|id| elements.get(id));
        is_container_node(el, n) || n.parent_node_id.is_some()
    });
    let has_chen_nodes = diag.nodes.iter().any(|n| {
        let el = n.element_id.as_deref().and_then(|id| elements.get(id));
        matches!(
            resolve_node_kind(el, n),
            Some(SemanticKind::ErAttribute | SemanticKind::ErRelationship)
        )
    });
    if has_containers || has_chen_nodes || diag.nodes.len() < 5 {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    }

    let n_count = diag.nodes.len();
    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();

    let mut adj: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n_count];
    let mut edge_deg = vec![0usize; n_count];
    for edge in &diag.edges {
        let (Some(&u), Some(&v)) = (
            id_to_idx.get(&edge.source_node_id),
            id_to_idx.get(&edge.target_node_id),
        ) else {
            continue;
        };
        if u != v {
            adj[u].insert(v);
            adj[v].insert(u);
            edge_deg[u] += 1;
            edge_deg[v] += 1;
        }
    }

    let hub_opt = (0..n_count)
        .filter(|&i| adj[i].len() >= 4 || edge_deg[i] >= 4)
        .max_by(|&a, &b| {
            adj[a]
                .len()
                .cmp(&adj[b].len())
                .then_with(|| edge_deg[a].cmp(&edge_deg[b]))
                .then_with(|| b.cmp(&a))
        });

    let Some(hub) = hub_opt else {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    };

    // 将非 Hub 节点分派到中心表周边四个象限（优先安排 Hub 直连节点，其次挂载其附属叶子）
    let mut visited = vec![false; n_count];
    visited[hub] = true;
    let mut direct_sats: Vec<usize> = adj[hub].iter().copied().collect();
    direct_sats.sort_by(|&a, &b| {
        adj[b]
            .len()
            .cmp(&adj[a].len())
            .then_with(|| edge_deg[b].cmp(&edge_deg[a]))
            .then_with(|| a.cmp(&b))
    });
    for &s in &direct_sats {
        visited[s] = true;
    }

    // [Top, Right, Bottom, Left]
    let mut quads: [Vec<usize>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut quad_load = [0usize; 4];
    let mut node_quad: BTreeMap<usize, usize> = BTreeMap::new();
    for s in direct_sats {
        let q = (0..4)
            .min_by(|&qa, &qb| quad_load[qa].cmp(&quad_load[qb]).then_with(|| qa.cmp(&qb)))
            .unwrap_or(0);
        quads[q].push(s);
        quad_load[q] += 1;
        node_quad.insert(s, q);
    }

    // 剩余未直连 Hub 的表/节点：归入已分配邻居所在象限，若孤立则按均衡轮询
    let mut rem: Vec<usize> = (0..n_count).filter(|&i| !visited[i]).collect();
    let mut progress = true;
    while !rem.is_empty() && progress {
        progress = false;
        let mut next_rem = Vec::new();
        for u in rem {
            if let Some(q) = adj[u].iter().find_map(|nb| node_quad.get(nb).copied()) {
                quads[q].push(u);
                node_quad.insert(u, q);
                progress = true;
            } else {
                next_rem.push(u);
            }
        }
        rem = next_rem;
    }
    for u in rem {
        let q = (0..4)
            .min_by(|&qa, &qb| {
                quads[qa]
                    .len()
                    .cmp(&quads[qb].len())
                    .then_with(|| qa.cmp(&qb))
            })
            .unwrap_or(0);
        quads[q].push(u);
    }

    let h_gap = 128.0;
    let v_gap = 124.0;
    let cell_gap_x = 64.0;
    let cell_gap_y = 64.0;

    // 组织成每象限局部块（Top/Bottom 为水平多行，Left/Right 为垂直多列）
    let layout_h_band = |items: &[usize]| -> (f64, f64, Vec<(usize, f64, f64)>) {
        if items.is_empty() {
            return (0.0, 0.0, Vec::new());
        }
        let per_row = items.len().min(3).max(1);
        let mut rows: Vec<&[usize]> = items.chunks(per_row).collect();
        if rows.len() > 1 {
            rows.reverse();
        }
        let row_ws: Vec<f64> = rows
            .iter()
            .map(|r| {
                r.iter().map(|&i| diag.nodes[i].w).sum::<f64>()
                    + cell_gap_x * (r.len().saturating_sub(1) as f64)
            })
            .collect();
        let total_w = row_ws.iter().copied().fold(0.0, f64::max);
        let mut cur_y = 0.0;
        let mut rel = Vec::with_capacity(items.len());
        for (ri, r) in rows.iter().enumerate() {
            let mut cur_x = (total_w - row_ws[ri]) / 2.0;
            let mut rh = 0.0_f64;
            for &i in *r {
                rel.push((i, cur_x, cur_y));
                cur_x += diag.nodes[i].w + cell_gap_x;
                rh = rh.max(diag.nodes[i].h);
            }
            cur_y += rh + if ri + 1 < rows.len() { cell_gap_y } else { 0.0 };
        }
        (total_w, cur_y, rel)
    };

    let layout_v_band = |items: &[usize]| -> (f64, f64, Vec<(usize, f64, f64)>) {
        if items.is_empty() {
            return (0.0, 0.0, Vec::new());
        }
        let per_col = items.len().min(3).max(1);
        let cols: Vec<&[usize]> = items.chunks(per_col).collect();
        let col_hs: Vec<f64> = cols
            .iter()
            .map(|c| {
                c.iter().map(|&i| diag.nodes[i].h).sum::<f64>()
                    + cell_gap_y * (c.len().saturating_sub(1) as f64)
            })
            .collect();
        let total_h = col_hs.iter().copied().fold(0.0, f64::max);
        let mut cur_x = 0.0;
        let mut rel = Vec::with_capacity(items.len());
        for (ci, c) in cols.iter().enumerate() {
            let mut cur_y = (total_h - col_hs[ci]) / 2.0;
            let mut cw = 0.0_f64;
            for &i in *c {
                rel.push((i, cur_x, cur_y));
                cur_y += diag.nodes[i].h + cell_gap_y;
                cw = cw.max(diag.nodes[i].w);
            }
            cur_x += cw + if ci + 1 < cols.len() { cell_gap_x } else { 0.0 };
        }
        (cur_x, total_h, rel)
    };

    let (top_w, top_h, top_rel) = layout_h_band(&quads[0]);
    let (right_w, right_h, right_rel) = layout_v_band(&quads[1]);
    let (bot_w, _bot_h, bot_rel) = layout_h_band(&quads[2]);
    let (left_w, left_h, left_rel) = layout_v_band(&quads[3]);

    let hub_w = diag.nodes[hub].w;
    let hub_h = diag.nodes[hub].h;
    // 确保角部（Top/Bottom 与 Left/Right 之间）有明确净空，绝不重叠
    let center_half_w = (hub_w / 2.0).max(top_w / 2.0).max(bot_w / 2.0);
    let center_half_h = (hub_h / 2.0).max(left_h / 2.0).max(right_h / 2.0);

    let hub_cx = CANVAS_MARGIN_X + left_w + h_gap + center_half_w;
    let hub_cy = CANVAS_MARGIN_Y
        + if top_rel.is_empty() {
            0.0
        } else {
            top_h + v_gap
        }
        + center_half_h;

    let mut target_pos: Vec<Option<(f64, f64)>> = vec![None; n_count];
    target_pos[hub] = Some((hub_cx - hub_w / 2.0, hub_cy - hub_h / 2.0));

    let top_y = hub_cy - center_half_h - v_gap - top_h;
    let top_x0 = hub_cx - top_w / 2.0;
    for (i, rx, ry) in top_rel {
        target_pos[i] = Some((top_x0 + rx, top_y + ry));
    }

    let bot_y = hub_cy + center_half_h + v_gap;
    let bot_x0 = hub_cx - bot_w / 2.0;
    for (i, rx, ry) in bot_rel {
        target_pos[i] = Some((bot_x0 + rx, bot_y + ry));
    }

    let left_x = hub_cx - center_half_w - h_gap - left_w;
    let left_y0 = hub_cy - left_h / 2.0;
    for (i, rx, ry) in left_rel {
        target_pos[i] = Some((left_x + rx, left_y0 + ry));
    }

    let right_x = hub_cx + center_half_w + h_gap;
    let right_y0 = hub_cy - right_h / 2.0;
    for (i, rx, ry) in right_rel {
        target_pos[i] = Some((right_x + rx, right_y0 + ry));
    }

    // 防止在特殊极端尺寸下与 corner 产生意外接触，归一化左上留白
    let min_x = target_pos
        .iter()
        .flatten()
        .map(|p| p.0)
        .fold(f64::INFINITY, f64::min);
    let min_y = target_pos
        .iter()
        .flatten()
        .map(|p| p.1)
        .fold(f64::INFINITY, f64::min);
    let shift_x = if min_x.is_finite() {
        (CANVAS_MARGIN_X - min_x).max(0.0)
    } else {
        0.0
    };
    let shift_y = if min_y.is_finite() {
        (CANVAS_MARGIN_Y - min_y).max(0.0)
    } else {
        0.0
    };
    if shift_x > 0.0 || shift_y > 0.0 {
        for pos in target_pos.iter_mut().flatten() {
            pos.0 += shift_x;
            pos.1 += shift_y;
        }
    }

    let _ = right_w;
    apply_positions_with_pinned_protection(diag, &target_pos, preserve_pinned);
    route_orthogonal_edges(diag, elements);
}

/// 提取节点列表中最长的有向简单 `Decision` 链（至少包含 1 个节点，若存在环则跳过已访问节点）。
fn extract_longest_decision_chain(
    decision_indices: &[usize],
    decision_set: &BTreeSet<usize>,
    out_edges: &BTreeMap<usize, Vec<(usize, usize)>>,
) -> Vec<usize> {
    let mut in_dec_deg: BTreeMap<usize, usize> = decision_indices.iter().map(|&d| (d, 0)).collect();
    for &u in decision_indices {
        if let Some(outs) = out_edges.get(&u) {
            for &(_, v) in outs {
                if decision_set.contains(&v) && u != v {
                    *in_dec_deg.entry(v).or_insert(0) += 1;
                }
            }
        }
    }

    fn dfs_chain(
        cur: usize,
        decision_set: &BTreeSet<usize>,
        out_edges: &BTreeMap<usize, Vec<(usize, usize)>>,
        visited: &mut BTreeSet<usize>,
        cur_path: &mut Vec<usize>,
        best_path: &mut Vec<usize>,
    ) {
        if cur_path.len() > best_path.len() {
            *best_path = cur_path.clone();
        }
        if let Some(outs) = out_edges.get(&cur) {
            for &(_, nxt) in outs {
                if decision_set.contains(&nxt) && !visited.contains(&nxt) {
                    visited.insert(nxt);
                    cur_path.push(nxt);
                    dfs_chain(nxt, decision_set, out_edges, visited, cur_path, best_path);
                    cur_path.pop();
                    visited.remove(&nxt);
                }
            }
        }
    }

    // 优先从零入度 Decision 起点搜索，确保主干链顺序符合从上到下判定流
    let mut starts: Vec<usize> = decision_indices
        .iter()
        .copied()
        .filter(|d| in_dec_deg.get(d).copied().unwrap_or(0) == 0)
        .collect();
    if starts.is_empty() {
        starts = decision_indices.to_vec();
    }

    let mut best_path = Vec::new();
    for start in starts {
        let mut visited = BTreeSet::new();
        visited.insert(start);
        let mut cur_path = vec![start];
        dfs_chain(
            start,
            decision_set,
            out_edges,
            &mut visited,
            &mut cur_path,
            &mut best_path,
        );
    }
    best_path
}

/// 检测流程图是否命中「卫语句判定链」特征：
/// 无泳道容器，存在 `>= 3` 个串联的 `Decision` 节点，且至少存在 1 个入度 `>= 3` 的 `FinalNode`。
fn is_guard_chain_flowchart(
    diag: &DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
) -> bool {
    if diag.kind != DiagramKind::Flowchart {
        return false;
    }
    let has_swimlanes = diag.nodes.iter().any(|n| {
        let el = n.element_id.as_deref().and_then(|id| elements.get(id));
        resolve_node_kind(el, n) == Some(SemanticKind::Swimlane)
    });
    if has_swimlanes {
        return false;
    }

    let id_to_idx: BTreeMap<&str, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();

    let mut decision_indices = Vec::new();
    let mut final_set = BTreeSet::new();
    for (i, n) in diag.nodes.iter().enumerate() {
        let el = n.element_id.as_deref().and_then(|id| elements.get(id));
        match resolve_node_kind(el, n) {
            Some(SemanticKind::Decision) => decision_indices.push(i),
            Some(SemanticKind::FinalNode | SemanticKind::FinalState) => {
                final_set.insert(i);
            }
            _ => {}
        }
    }
    if decision_indices.len() < 3 || final_set.is_empty() {
        return false;
    }

    let decision_set: BTreeSet<usize> = decision_indices.iter().copied().collect();
    let mut out_edges: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    let mut final_in_counts: BTreeMap<usize, usize> = BTreeMap::new();
    for (ei, edge) in diag.edges.iter().enumerate() {
        let (Some(&u), Some(&v)) = (
            id_to_idx.get(edge.source_node_id.as_str()),
            id_to_idx.get(edge.target_node_id.as_str()),
        ) else {
            continue;
        };
        if u == v {
            continue;
        }
        out_edges.entry(u).or_default().push((ei, v));
        if final_set.contains(&v) {
            *final_in_counts.entry(v).or_insert(0) += 1;
        }
    }

    let has_converging_final = final_in_counts.values().any(|&cnt| cnt >= 3);
    if !has_converging_final {
        return false;
    }

    let longest_chain = extract_longest_decision_chain(&decision_indices, &decision_set, &out_edges);
    longest_chain.len() >= 3
}

/// 卫语句判定链流程图专用对称分层布局：
/// - 主轴链（`InitialNode` ➔ `Decision` 链 ➔ 主放行分支 ➔ `FinalNode`）沿同一 `center_x` 居中对齐，垂直直连；
/// - 拦截/豁免旁路动作分列左右并与对应 `Decision` 垂直中心对齐、水平直连（净距 `>= 100px`）；
/// - 旁路汇入 `FinalNode` 的连线按自上而下分配外侧独立阶梯轨道（`32 + track * 24`），保证 0 交叉/0 撞框/0 平行贴面。
fn layout_guard_chain_flowchart(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    preserve_pinned: bool,
) {
    let n_count = diag.nodes.len();
    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();

    let mut decision_indices = Vec::new();
    let mut initial_indices = Vec::new();
    let mut final_indices = Vec::new();
    for (i, n) in diag.nodes.iter().enumerate() {
        let el = n.element_id.as_deref().and_then(|id| elements.get(id));
        match resolve_node_kind(el, n) {
            Some(SemanticKind::Decision) => decision_indices.push(i),
            Some(SemanticKind::InitialNode | SemanticKind::InitialState) => initial_indices.push(i),
            Some(SemanticKind::FinalNode | SemanticKind::FinalState) => final_indices.push(i),
            _ => {}
        }
    }

    let decision_set: BTreeSet<usize> = decision_indices.iter().copied().collect();
    let mut out_edges: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    let mut in_edges: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (ei, edge) in diag.edges.iter().enumerate() {
        let (Some(&u), Some(&v)) = (
            id_to_idx.get(&edge.source_node_id),
            id_to_idx.get(&edge.target_node_id),
        ) else {
            continue;
        };
        if u == v {
            continue;
        }
        out_edges.entry(u).or_default().push((ei, v));
        in_edges.entry(v).or_default().push((ei, u));
    }

    let Some(spine_final) = final_indices
        .iter()
        .copied()
        .max_by_key(|&fi| (in_edges.get(&fi).map(|v| v.len()).unwrap_or(0), usize::MAX - fi))
    else {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    };

    let decision_chain = extract_longest_decision_chain(&decision_indices, &decision_set, &out_edges);
    if decision_chain.len() < 3 {
        layout_sugiyama(diag, elements, preserve_pinned);
        return;
    }

    let mut placed_set: BTreeSet<usize> = BTreeSet::new();
    let mut spine_edges: BTreeSet<usize> = BTreeSet::new();

    // 1. 提取主轴头部（InitialNode 及前置单步动作）
    let mut pre_spine: Vec<usize> = Vec::new();
    let mut cur_head = decision_chain[0];
    for _ in 0..3 {
        let Some(ins) = in_edges.get(&cur_head) else {
            break;
        };
        let cand = ins
            .iter()
            .copied()
            .filter(|&(_, u)| {
                u != spine_final && !decision_set.contains(&u) && !pre_spine.contains(&u)
            })
            .max_by_key(|&(_, u)| initial_indices.contains(&u) as usize);
        let Some((ei, prev_u)) = cand else {
            break;
        };
        pre_spine.push(prev_u);
        spine_edges.insert(ei);
        cur_head = prev_u;
        if initial_indices.contains(&prev_u) {
            break;
        }
    }
    pre_spine.reverse();
    if pre_spine.is_empty() && !initial_indices.is_empty() {
        pre_spine.push(initial_indices[0]);
    }

    // 统计前几级主干边的多数标签（用于末级判定区分放行分支与拦截旁路）
    let mut spine_label_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for pair in decision_chain.windows(2) {
        if let Some(outs) = out_edges.get(&pair[0]) {
            if let Some((ei, _)) = outs.iter().find(|&&(_, v)| v == pair[1]) {
                spine_edges.insert(*ei);
                let lbl = diag.edges[*ei].label.trim();
                if !lbl.is_empty() {
                    *spine_label_counts.entry(lbl).or_insert(0) += 1;
                }
            }
        }
    }
    let majority_spine_label: Option<String> = spine_label_counts
        .into_iter()
        .max_by_key(|&(_, c)| c)
        .map(|(s, _)| s.to_string());

    for &u in &pre_spine {
        placed_set.insert(u);
    }
    for &d in &decision_chain {
        placed_set.insert(d);
    }
    placed_set.insert(spine_final);

    // 2. 提取主轴尾部（末级 Decision -> 主放行分支 -> spine_final）
    let last_dec = *decision_chain.last().unwrap();
    let mut post_spine: Vec<usize> = Vec::new();
    if let Some(last_outs) = out_edges.get(&last_dec) {
        if let Some(&(ei, _)) = last_outs.iter().find(|&&(_, v)| v == spine_final) {
            spine_edges.insert(ei);
        } else {
            let score_pass_branch = |ei: usize, target: usize| -> i32 {
                let lbl = diag.edges[ei].label.trim().to_ascii_lowercase();
                let el = diag.nodes[target]
                    .element_id
                    .as_deref()
                    .and_then(|id| elements.get(id));
                let title = node_display_title(el, &diag.nodes[target]).to_ascii_lowercase();
                let mut sc = 0i32;
                let pass_kw = [
                    "放行", "通过", "正常", "合法", "有效", "允许", "成功", "执行", "完成",
                    "继续", "提交", "创建", "pass", "allow", "accept", "success", "normal",
                    "proceed", "grant", "valid",
                ];
                let reject_kw = [
                    "拦截", "拒绝", "失败", "异常", "无效", "错误", "阻断", "驳回", "终止",
                    "退回", "超时", "豁免", "跳过", "降级", "reject", "deny", "block", "fail",
                    "abort", "error", "invalid", "skip", "exempt",
                ];
                for kw in pass_kw {
                    if lbl.contains(kw) || title.contains(kw) {
                        sc += 4;
                    }
                }
                for kw in reject_kw {
                    if lbl.contains(kw) || title.contains(kw) {
                        sc -= 5;
                    }
                }
                if let Some(maj) = &majority_spine_label {
                    if diag.edges[ei].label.trim() == maj {
                        sc += 3;
                    }
                }
                if out_edges
                    .get(&target)
                    .is_some_and(|v| v.iter().any(|&(_, nxt)| nxt == spine_final))
                {
                    sc += 1;
                }
                sc
            };

            let cand = last_outs
                .iter()
                .copied()
                .filter(|&(_, v)| !placed_set.contains(&v))
                .max_by(|&(ei_a, va), &(ei_b, vb)| {
                    score_pass_branch(ei_a, va)
                        .cmp(&score_pass_branch(ei_b, vb))
                        .then_with(|| vb.cmp(&va))
                });
            if let Some((ei_first, mut cur_post)) = cand {
                spine_edges.insert(ei_first);
                for _ in 0..3 {
                    if cur_post == spine_final || placed_set.contains(&cur_post) {
                        break;
                    }
                    post_spine.push(cur_post);
                    placed_set.insert(cur_post);
                    let Some(outs) = out_edges.get(&cur_post) else {
                        break;
                    };
                    if let Some(&(ei_fin, _)) = outs.iter().find(|&&(_, v)| v == spine_final) {
                        spine_edges.insert(ei_fin);
                        break;
                    }
                    if let Some(&(ei_nxt, nxt)) =
                        outs.iter().find(|&&(_, v)| !placed_set.contains(&v))
                    {
                        spine_edges.insert(ei_nxt);
                        cur_post = nxt;
                    } else {
                        break;
                    }
                }
            }
        }
    }

    let mut spine_nodes: Vec<usize> = Vec::new();
    spine_nodes.extend(pre_spine);
    spine_nodes.extend(decision_chain.iter().copied());
    spine_nodes.extend(post_spine);
    spine_nodes.push(spine_final);

    // 3. 为每个 Decision 收集左右旁路动作链及直达 FinalNode 的旁路边
    #[derive(Clone)]
    struct SideBranch {
        nodes: Vec<usize>,
        branch_edges: Vec<usize>, // dec -> n0, n0 -> n1, ...
        to_final_edge: Option<usize>,
    }

    let mut left_branches: BTreeMap<usize, SideBranch> = BTreeMap::new();
    let mut right_branches: BTreeMap<usize, SideBranch> = BTreeMap::new();
    let mut direct_bypasses: Vec<(usize, usize, bool)> = Vec::new(); // (dec_node, edge_idx, go_left)

    for &d in &decision_chain {
        let Some(outs) = out_edges.get(&d) else {
            continue;
        };
        let mut side_outs: Vec<(usize, usize)> = outs
            .iter()
            .copied()
            .filter(|&(ei, _)| !spine_edges.contains(&ei))
            .collect();
        side_outs.sort_by_key(|&(ei, _)| ei);

        for (ei, target) in side_outs {
            if target == spine_final {
                let go_left = !left_branches.contains_key(&d);
                direct_bypasses.push((d, ei, go_left));
                continue;
            }
            if placed_set.contains(&target) {
                continue;
            }
            let mut chain_nodes = Vec::new();
            let mut chain_edges = vec![ei];
            let mut to_final_edge = None;
            let mut cur = target;
            for _ in 0..3 {
                if placed_set.contains(&cur) {
                    break;
                }
                chain_nodes.push(cur);
                placed_set.insert(cur);
                let Some(c_outs) = out_edges.get(&cur) else {
                    break;
                };
                if let Some(&(ei_fin, _)) = c_outs.iter().find(|&&(_, v)| v == spine_final) {
                    to_final_edge = Some(ei_fin);
                    break;
                }
                if let Some(&(ei_nxt, nxt)) =
                    c_outs.iter().find(|&&(_, v)| !placed_set.contains(&v))
                {
                    chain_edges.push(ei_nxt);
                    cur = nxt;
                } else {
                    break;
                }
            }
            if !chain_nodes.is_empty() {
                let sb = SideBranch {
                    nodes: chain_nodes,
                    branch_edges: chain_edges,
                    to_final_edge,
                };
                if !left_branches.contains_key(&d) {
                    left_branches.insert(d, sb);
                } else if !right_branches.contains_key(&d) {
                    right_branches.insert(d, sb);
                }
            }
        }
    }

    // 4. 计算对称坐标表
    let mut left_track_count = left_branches
        .values()
        .filter(|b| b.to_final_edge.is_some())
        .count()
        + direct_bypasses.iter().filter(|&&(_, _, l)| l).count();
    let right_track_count = right_branches
        .values()
        .filter(|b| b.to_final_edge.is_some())
        .count()
        + direct_bypasses.iter().filter(|&&(_, _, l)| !l).count();
    let has_left_nodes = !left_branches.is_empty();
    if left_track_count == 0 && has_left_nodes {
        left_track_count = 1;
    }

    let chain_total_w = |nodes: &[usize]| -> f64 {
        nodes.iter().map(|&u| diag.nodes[u].w).sum::<f64>()
            + 48.0 * (nodes.len().saturating_sub(1) as f64)
    };
    let max_spine_w = spine_nodes
        .iter()
        .map(|&u| diag.nodes[u].w)
        .fold(120.0_f64, f64::max);
    let max_left_w = left_branches
        .values()
        .map(|b| chain_total_w(&b.nodes))
        .fold(0.0_f64, f64::max);

    let side_gap = 120.0_f64; // >= 100px 净间隔以清晰容纳 是/否 文字
    let left_track_pad = if left_track_count > 0 {
        32.0 + (left_track_count.saturating_sub(1) as f64) * 24.0 + 24.0
    } else {
        0.0
    };
    let min_left = CANVAS_MARGIN_X + left_track_pad;
    let left_col_right_x = min_left + max_left_w;
    let center_x = if max_left_w > 0.0 || left_track_count > 0 {
        left_col_right_x + side_gap + max_spine_w / 2.0
    } else {
        CANVAS_MARGIN_X + max_spine_w / 2.0 + 40.0
    };
    let right_col_left_x = center_x + max_spine_w / 2.0 + side_gap;

    let mut row_heights = Vec::with_capacity(spine_nodes.len());
    for &su in &spine_nodes {
        let mut h = diag.nodes[su].h;
        if let Some(lb) = left_branches.get(&su) {
            for &u in &lb.nodes {
                h = h.max(diag.nodes[u].h);
            }
        }
        if let Some(rb) = right_branches.get(&su) {
            for &u in &rb.nodes {
                h = h.max(diag.nodes[u].h);
            }
        }
        row_heights.push(h);
    }

    let max_lr = left_track_count.max(right_track_count);
    let final_v_gap = 64.0_f64.max((max_lr as f64 / 2.0) * 24.0 + 48.0);
    let normal_v_gap = 64.0_f64;

    let mut row_cys = Vec::with_capacity(spine_nodes.len());
    let mut cur_y = CANVAS_MARGIN_Y;
    for (r, &rh) in row_heights.iter().enumerate() {
        row_cys.push(cur_y + rh / 2.0);
        let gap = if r + 2 == spine_nodes.len() {
            final_v_gap
        } else {
            normal_v_gap
        };
        cur_y += rh + gap;
    }

    let mut target_pos: Vec<Option<(f64, f64)>> = vec![None; n_count];
    for (r, &su) in spine_nodes.iter().enumerate() {
        let cy = row_cys[r];
        target_pos[su] = Some((center_x - diag.nodes[su].w / 2.0, cy - diag.nodes[su].h / 2.0));
        if let Some(lb) = left_branches.get(&su) {
            let mut rx = left_col_right_x;
            for &u in &lb.nodes {
                let x = rx - diag.nodes[u].w;
                target_pos[u] = Some((x, cy - diag.nodes[u].h / 2.0));
                rx = x - 48.0;
            }
        }
        if let Some(rb) = right_branches.get(&su) {
            let mut lx = right_col_left_x;
            for &u in &rb.nodes {
                target_pos[u] = Some((lx, cy - diag.nodes[u].h / 2.0));
                lx += diag.nodes[u].w + 48.0;
            }
        }
    }

    // 放置未纳入卫语句主轴/旁路的辅助节点（如 Note / Text / 孤立节点）
    let extra_nodes: Vec<usize> = (0..n_count).filter(|i| !placed_set.contains(i)).collect();
    if !extra_nodes.is_empty() {
        let extra_y = cur_y + (max_lr as f64 / 2.0) * 24.0 + 24.0;
        let mut ex = min_left;
        for u in extra_nodes {
            target_pos[u] = Some((ex, extra_y));
            ex += diag.nodes[u].w + 48.0;
        }
    }

    apply_positions_with_pinned_protection(diag, &target_pos, preserve_pinned);

    // 检查是否因 pinned 节点导致相对对齐被破坏；若被破坏则回退通用正交路由保证不穿模
    let pinned_deviated = preserve_pinned
        && diag.nodes.iter().enumerate().any(|(i, n)| {
            n.pinned
                && target_pos[i].is_some_and(|(tx, ty)| {
                    (n.x - tx).abs() > 2.0 || (n.y - ty).abs() > 2.0
                })
        });
    if pinned_deviated {
        route_orthogonal_edges(diag, elements);
        return;
    }

    // 5. 生成卫语句专属零交叉/零平行贴面精确折线 waypoints
    let mut routed_edges: BTreeSet<usize> = BTreeSet::new();

    // 5.1 主轴垂直相邻直连（2 点纯垂直）
    for pair in spine_nodes.windows(2) {
        let (u, v) = (pair[0], pair[1]);
        if let Some(outs) = out_edges.get(&u) {
            for &(ei, target) in outs {
                if target == v {
                    let nu = &diag.nodes[u];
                    let nv = &diag.nodes[v];
                    let cx = nu.x + nu.w / 2.0;
                    diag.edges[ei].waypoints = vec![
                        Point2D { x: cx, y: nu.y + nu.h },
                        Point2D { x: cx, y: nv.y },
                    ];
                    routed_edges.insert(ei);
                }
            }
        }
    }

    // 5.2 左右水平分支直连（2 点纯水平）
    for (&d, lb) in &left_branches {
        let mut prev = d;
        for (pos, &u) in lb.nodes.iter().enumerate() {
            let ei = lb.branch_edges[pos];
            let np = &diag.nodes[prev];
            let nu = &diag.nodes[u];
            let cy = np.y + np.h / 2.0;
            diag.edges[ei].waypoints = vec![
                Point2D { x: np.x, y: cy },
                Point2D { x: nu.x + nu.w, y: cy },
            ];
            routed_edges.insert(ei);
            prev = u;
        }
    }
    for (&d, rb) in &right_branches {
        let mut prev = d;
        for (pos, &u) in rb.nodes.iter().enumerate() {
            let ei = rb.branch_edges[pos];
            let np = &diag.nodes[prev];
            let nu = &diag.nodes[u];
            let cy = np.y + np.h / 2.0;
            diag.edges[ei].waypoints = vec![
                Point2D { x: np.x + np.w, y: cy },
                Point2D { x: nu.x, y: cy },
            ];
            routed_edges.insert(ei);
            prev = u;
        }
    }

    // 5.3 汇入 FinalNode 的外侧独立阶梯轨道（自上而下有序排布，避免交叉与平行贴面）
    struct OuterTrackJob {
        edge_idx: usize,
        exit_node: usize,
    }

    let mut left_jobs: Vec<OuterTrackJob> = Vec::new();
    let mut right_jobs: Vec<OuterTrackJob> = Vec::new();

    for &d in &decision_chain {
        if let Some(lb) = left_branches.get(&d) {
            if let (Some(ei), Some(&outer_u)) = (lb.to_final_edge, lb.nodes.last()) {
                left_jobs.push(OuterTrackJob {
                    edge_idx: ei,
                    exit_node: outer_u,
                });
            }
        }
        if let Some(rb) = right_branches.get(&d) {
            if let (Some(ei), Some(&outer_u)) = (rb.to_final_edge, rb.nodes.last()) {
                right_jobs.push(OuterTrackJob {
                    edge_idx: ei,
                    exit_node: outer_u,
                });
            }
        }
    }
    for &(d, ei, go_left) in &direct_bypasses {
        let job = OuterTrackJob {
            edge_idx: ei,
            exit_node: d,
        };
        if go_left {
            left_jobs.push(job);
        } else {
            right_jobs.push(job);
        }
    }

    left_jobs.sort_by(|a, b| {
        let ya = diag.nodes[a.exit_node].y + diag.nodes[a.exit_node].h / 2.0;
        let yb = diag.nodes[b.exit_node].y + diag.nodes[b.exit_node].h / 2.0;
        ya.total_cmp(&yb).then_with(|| a.edge_idx.cmp(&b.edge_idx))
    });
    right_jobs.sort_by(|a, b| {
        let ya = diag.nodes[a.exit_node].y + diag.nodes[a.exit_node].h / 2.0;
        let yb = diag.nodes[b.exit_node].y + diag.nodes[b.exit_node].h / 2.0;
        ya.total_cmp(&yb).then_with(|| a.edge_idx.cmp(&b.edge_idx))
    });

    let fin = &diag.nodes[spine_final];
    let final_rect: Rect = (fin.x, fin.y, fin.w, fin.h);
    let final_cx = fin.x + fin.w / 2.0;
    let final_cy = fin.y + fin.h / 2.0;

    if !left_jobs.is_empty() {
        let l_cnt = left_jobs.len();
        let actual_min_left = left_jobs
            .iter()
            .map(|j| diag.nodes[j.exit_node].x)
            .fold(f64::INFINITY, f64::min);
        for (k, job) in left_jobs.iter().enumerate() {
            // k=0（最上方）走最外侧轨道，k=l_cnt-1（最下方）走最内侧轨道 x = actual_min_left - 32
            let outer_rank = l_cnt - 1 - k;
            let track_x = actual_min_left - 32.0 - outer_rank as f64 * 24.0;
            let ex_node = &diag.nodes[job.exit_node];
            let exit_x = ex_node.x;
            let exit_y = ex_node.y + ex_node.h / 2.0;

            let pts = if l_cnt == 1 {
                vec![
                    Point2D { x: exit_x, y: exit_y },
                    Point2D { x: track_x, y: exit_y },
                    Point2D { x: track_x, y: final_cy },
                    Point2D { x: final_rect.0, y: final_cy },
                ]
            } else if l_cnt == 2 {
                // 最下方(k=1, 内轨)走上入点 final_cy-10，最上方(k=0, 外轨)走下入点 final_cy+10，间距 20px 且零交叉
                let bus_y = if k == 0 {
                    final_cy + 10.0
                } else {
                    final_cy - 10.0
                };
                vec![
                    Point2D { x: exit_x, y: exit_y },
                    Point2D { x: track_x, y: exit_y },
                    Point2D { x: track_x, y: bus_y },
                    Point2D { x: final_rect.0, y: bus_y },
                ]
            } else {
                let bus_y =
                    final_cy + (outer_rank as f64 - (l_cnt as f64 - 1.0) / 2.0) * 24.0;
                let fan_x = final_rect.0 - 18.0;
                let entry =
                    clip_ray_to_rect_coords(final_cx, final_cy, fan_x, bus_y, final_rect);
                vec![
                    Point2D { x: exit_x, y: exit_y },
                    Point2D { x: track_x, y: exit_y },
                    Point2D { x: track_x, y: bus_y },
                    Point2D { x: fan_x, y: bus_y },
                    entry,
                ]
            };
            diag.edges[job.edge_idx].waypoints = pts;
            routed_edges.insert(job.edge_idx);
        }
    }

    if !right_jobs.is_empty() {
        let r_cnt = right_jobs.len();
        let actual_max_right = right_jobs
            .iter()
            .map(|j| diag.nodes[j.exit_node].x + diag.nodes[j.exit_node].w)
            .fold(f64::NEG_INFINITY, f64::max);
        for (k, job) in right_jobs.iter().enumerate() {
            let outer_rank = r_cnt - 1 - k;
            let track_x = actual_max_right + 32.0 + outer_rank as f64 * 24.0;
            let ex_node = &diag.nodes[job.exit_node];
            let exit_x = ex_node.x + ex_node.w;
            let exit_y = ex_node.y + ex_node.h / 2.0;

            let pts = if r_cnt == 1 {
                vec![
                    Point2D { x: exit_x, y: exit_y },
                    Point2D { x: track_x, y: exit_y },
                    Point2D { x: track_x, y: final_cy },
                    Point2D {
                        x: final_rect.0 + final_rect.2,
                        y: final_cy,
                    },
                ]
            } else if r_cnt == 2 {
                let bus_y = if k == 0 {
                    final_cy + 10.0
                } else {
                    final_cy - 10.0
                };
                vec![
                    Point2D { x: exit_x, y: exit_y },
                    Point2D { x: track_x, y: exit_y },
                    Point2D { x: track_x, y: bus_y },
                    Point2D {
                        x: final_rect.0 + final_rect.2,
                        y: bus_y,
                    },
                ]
            } else {
                let bus_y =
                    final_cy + (outer_rank as f64 - (r_cnt as f64 - 1.0) / 2.0) * 24.0;
                let fan_x = final_rect.0 + final_rect.2 + 18.0;
                let entry =
                    clip_ray_to_rect_coords(final_cx, final_cy, fan_x, bus_y, final_rect);
                vec![
                    Point2D { x: exit_x, y: exit_y },
                    Point2D { x: track_x, y: exit_y },
                    Point2D { x: track_x, y: bus_y },
                    Point2D { x: fan_x, y: bus_y },
                    entry,
                ]
            };
            diag.edges[job.edge_idx].waypoints = pts;
            routed_edges.insert(job.edge_idx);
        }
    }

    // 5.4 为其余未覆盖辅助边（如 NoteLink）补充简洁端点路径，避免干扰已布好的阶梯轨道
    let mut routed_segs: Vec<(Point2D, Point2D)> = Vec::new();
    for &ei in &routed_edges {
        for w in diag.edges[ei].waypoints.windows(2) {
            routed_segs.push((w[0], w[1]));
        }
    }
    let all_rects: Vec<(String, Rect)> = diag
        .nodes
        .iter()
        .map(|n| (n.id.clone(), (n.x, n.y, n.w, n.h)))
        .collect();
    for ei in 0..diag.edges.len() {
        if routed_edges.contains(&ei) {
            continue;
        }
        let edge = &diag.edges[ei];
        if edge.source_node_id == edge.target_node_id {
            diag.edges[ei].waypoints.clear();
            continue;
        }
        let (Some(&su), Some(&tu)) = (
            id_to_idx.get(&edge.source_node_id),
            id_to_idx.get(&edge.target_node_id),
        ) else {
            continue;
        };
        let sr: Rect = (
            diag.nodes[su].x,
            diag.nodes[su].y,
            diag.nodes[su].w,
            diag.nodes[su].h,
        );
        let tr: Rect = (
            diag.nodes[tu].x,
            diag.nodes[tu].y,
            diag.nodes[tu].w,
            diag.nodes[tu].h,
        );
        let scx = sr.0 + sr.2 / 2.0;
        let scy = sr.1 + sr.3 / 2.0;
        let tcx = tr.0 + tr.2 / 2.0;
        let tcy = tr.1 + tr.3 / 2.0;
        if edge.style == EdgeRouteStyle::Straight {
            let p0 = clip_ray_to_rect_coords(scx, scy, tcx, tcy, sr);
            let p1 = clip_ray_to_rect_coords(tcx, tcy, scx, scy, tr);
            diag.edges[ei].waypoints = vec![p0, p1];
            continue;
        }
        let vc = tr.1 >= sr.1 + sr.3 - 4.0 || sr.1 >= tr.1 + tr.3 - 4.0;
        let (sx, sy, tx, ty, mid) = if vc {
            let sy = if tcy >= scy { sr.1 + sr.3 } else { sr.1 };
            let ty = if tcy >= scy { tr.1 } else { tr.1 + tr.3 };
            (scx, sy, tcx, ty, (sy + ty) / 2.0)
        } else {
            let sx = if tcx >= scx { sr.0 + sr.2 } else { sr.0 };
            let tx = if tcx >= scx { tr.0 } else { tr.0 + tr.2 };
            (sx, scy, tx, tcy, (sx + tx) / 2.0)
        };
        let plan = OrthoEdgePlan {
            vertical_clear: vc,
            sx,
            sy,
            tx,
            ty,
            mid_coord: mid,
            track_idx: 0,
        };
        let pts = compute_orthogonal_waypoints(
            &diag.edges[ei],
            sr,
            tr,
            plan,
            &all_rects,
            &routed_segs,
            true,
        );
        for w in pts.windows(2) {
            routed_segs.push((w[0], w[1]));
        }
        diag.edges[ei].waypoints = pts;
    }
}

/// 分支 5：Sugiyama 分层有向图布局（支持自底向上复合父容器与自适应网格折行）。
fn layout_sugiyama(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    preserve_pinned: bool,
) {
    let n_count = diag.nodes.len();
    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();

    let parent_ids: BTreeSet<String> = diag
        .nodes
        .iter()
        .filter_map(|n| n.parent_node_id.clone())
        .collect();

    let is_container: Vec<bool> = diag
        .nodes
        .iter()
        .map(|n| {
            let el = n.element_id.as_deref().and_then(|id| elements.get(id));
            is_container_node(el, n) || parent_ids.contains(&n.id)
        })
        .collect();

    // 1. 自底向上计算带子节点的容器相对布局与包围盒尺寸
    let mut children_by_parent: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (idx, n) in diag.nodes.iter().enumerate() {
        if let Some(pid) = n.parent_node_id.as_deref() {
            if let Some(&p_idx) = id_to_idx.get(pid) {
                children_by_parent.entry(p_idx).or_default().push(idx);
            }
        }
    }

    // 计算节点嵌套深度，自底向上依次定尺寸
    let depth_of: Vec<usize> = (0..n_count)
        .map(|idx| {
            let mut d = 0usize;
            let mut cur = diag.nodes[idx].parent_node_id.as_deref();
            let mut guard = 0usize;
            while let Some(pid) = cur {
                guard += 1;
                if guard > n_count {
                    break;
                }
                d += 1;
                cur = id_to_idx
                    .get(pid)
                    .and_then(|&pi| diag.nodes[pi].parent_node_id.as_deref());
            }
            d
        })
        .collect();
    let mut containers_bottom_up: Vec<usize> = children_by_parent.keys().copied().collect();
    containers_bottom_up.sort_by(|&a, &b| depth_of[b].cmp(&depth_of[a]).then_with(|| a.cmp(&b)));

    let mut child_rel_offsets: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
    for &p_idx in &containers_bottom_up {
        let Some(children) = children_by_parent.get(&p_idx) else {
            continue;
        };
        let has_pinned_child =
            preserve_pinned && children.iter().any(|&ci| diag.nodes[ci].pinned);
        if has_pinned_child {
            continue;
        }
        let p_el = diag.nodes[p_idx]
            .element_id
            .as_deref()
            .and_then(|id| elements.get(id));
        let pad_top = if is_container_node(p_el, &diag.nodes[p_idx]) {
            CONTAINER_PAD_TOP
        } else {
            58.0
        };
        let mut port_children = Vec::new();
        let mut body_children = Vec::new();
        for &ci in children {
            let cel = diag.nodes[ci].element_id.as_deref().and_then(|id| elements.get(id));
            if resolve_node_kind(cel, &diag.nodes[ci]) == Some(SemanticKind::Port) {
                port_children.push(ci);
            } else {
                body_children.push(ci);
            }
        }
        let max_inner_cols = if body_children.len() <= 2 {
            body_children.len().max(1)
        } else {
            (body_children.len() as f64).sqrt().ceil().clamp(2.0, 3.0) as usize
        };
        let h_gap = if !port_children.is_empty() { 118.0 } else { 52.0 };
        let v_gap = if !port_children.is_empty() { 108.0 } else { 44.0 };
        let mut cur_dy = pad_top;
        let mut max_w = 0.0f64;
        let mut max_h = 0.0f64;

        if !port_children.is_empty() {
            let mut px = CONTAINER_PAD_SIDE + 44.0;
            for &pi in &port_children {
                let pw = diag.nodes[pi].w;
                let ph = diag.nodes[pi].h;
                let pel = diag.nodes[pi].element_id.as_deref().and_then(|id| elements.get(id));
                let ptitle = node_display_title(pel, &diag.nodes[pi]);
                let label_span = estimate_text_width(ptitle, 7.2).max(120.0);
                child_rel_offsets.insert(pi, (px, cur_dy));
                max_w = max_w.max(px + pw.max(label_span / 2.0) + CONTAINER_PAD_SIDE + 24.0);
                max_h = max_h.max(cur_dy + ph + CONTAINER_PAD_SIDE);
                px += label_span + 44.0;
            }
            cur_dy += 24.0 + 96.0;
        }

        let mut cur_dx = CONTAINER_PAD_SIDE;
        let mut row_h = 0.0f64;
        for (pos, &ci) in body_children.iter().enumerate() {
            if pos > 0 && pos % max_inner_cols == 0 {
                cur_dx = CONTAINER_PAD_SIDE;
                cur_dy += row_h + v_gap;
                row_h = 0.0;
            }
            let cw = diag.nodes[ci].w;
            let ch = diag.nodes[ci].h;
            child_rel_offsets.insert(ci, (cur_dx, cur_dy));
            max_w = max_w.max(cur_dx + cw + CONTAINER_PAD_SIDE);
            max_h = max_h.max(cur_dy + ch + CONTAINER_PAD_SIDE);
            row_h = row_h.max(ch);
            cur_dx += cw + h_gap;
        }
        diag.nodes[p_idx].w = max_w.max(168.0);
        diag.nodes[p_idx].h = max_h.max(120.0);
    }

    // 2. 找出所有顶层节点（包含顶层宏父容器与独立叶子节点）
    let mut top_of: Vec<usize> = (0..n_count).collect();
    for i in 0..n_count {
        let mut cur = i;
        let mut guard = 0usize;
        while let Some(pid) = diag.nodes[cur].parent_node_id.as_deref() {
            guard += 1;
            if guard > n_count {
                break;
            }
            if let Some(&pi) = id_to_idx.get(pid) {
                cur = pi;
            } else {
                break;
            }
        }
        top_of[i] = cur;
    }

    let top_indices: Vec<usize> = (0..n_count)
        .filter(|&i| diag.nodes[i].parent_node_id.is_none())
        .collect();

    if !top_indices.is_empty() {
        let mut raw_edges: Vec<(usize, usize)> = Vec::new();
        for edge in &diag.edges {
            let (Some(&u0), Some(&v0)) = (
                id_to_idx.get(&edge.source_node_id),
                id_to_idx.get(&edge.target_node_id),
            ) else {
                continue;
            };
            let u = top_of[u0];
            let v = top_of[v0];
            if u == v {
                continue;
            }
            let (from, to) = match edge.kind {
                RelationKind::Generalization
                | RelationKind::Realization
                | RelationKind::ErSubtype => (v, u),
                _ => (u, v),
            };
            if !raw_edges.contains(&(from, to)) {
                raw_edges.push((from, to));
            }
        }

        let dag_edges = break_cycles_dfs(&top_indices, &raw_edges);
        let layer_of = assign_longest_path_layers(&top_indices, &dag_edges);
        let max_layer = layer_of.values().copied().max().unwrap_or(0);
        let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
        for &u in &top_indices {
            let l = layer_of.get(&u).copied().unwrap_or(0);
            layers[l].push(u);
        }

        let mut preds: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut succs: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &(u, v) in &dag_edges {
            succs.entry(u).or_default().push(v);
            preds.entry(v).or_default().push(u);
        }
        for _ in 0..4 {
            for l in 1..layers.len() {
                let prev_pos = layer_position_map(&layers[l - 1]);
                sort_layer_by_barycenter(&mut layers[l], &preds, &prev_pos);
                let next_pos = layers.get(l + 1).map(|row| layer_position_map(row));
                transpose_layer(
                    &mut layers[l],
                    &preds,
                    Some(&prev_pos),
                    &succs,
                    next_pos.as_ref(),
                );
            }
            for l in (0..layers.len().saturating_sub(1)).rev() {
                let next_pos = layer_position_map(&layers[l + 1]);
                sort_layer_by_barycenter(&mut layers[l], &succs, &next_pos);
                let prev_pos = l.checked_sub(1).map(|p| layer_position_map(&layers[p]));
                transpose_layer(
                    &mut layers[l],
                    &preds,
                    prev_pos.as_ref(),
                    &succs,
                    Some(&next_pos),
                );
            }
        }

        // 3. 自适应网格折行，防止宽长蛇阵、极细竖条或超大扁担图
        let max_cols: usize = match diag.kind {
            DiagramKind::StateMachine | DiagramKind::Flowchart | DiagramKind::Activity => 3,
            DiagramKind::Requirement | DiagramKind::DataFlow => 4,
            _ => (top_indices.len() as f64).sqrt().ceil().clamp(3.0, 5.0) as usize,
        };
        let is_serpentine_chain = matches!(
            diag.kind,
            DiagramKind::StateMachine | DiagramKind::Communication
        ) && containers_bottom_up.is_empty()
            && layers.len() >= 5
            && (top_indices.len() as f64) <= (layers.len() as f64) * 1.6
            && (!preserve_pinned || top_indices.iter().all(|&i| !diag.nodes[i].pinned));

        let (sub_rows, eff_h_gap, eff_v_gap) = if is_serpentine_chain {
            let ordered: Vec<usize> = layers.iter().flat_map(|r| r.iter().copied()).collect();
            let per_row = if ordered.len() >= 8 { 4 } else { 3 };
            let mut snake_rows: Vec<Vec<usize>> = ordered
                .chunks(per_row)
                .enumerate()
                .map(|(r_idx, chunk)| {
                    let mut row = chunk.to_vec();
                    if r_idx % 2 == 1 {
                        row.reverse();
                    }
                    row
                })
                .collect();
            if snake_rows.is_empty() {
                snake_rows.push(Vec::new());
            }
            (snake_rows, 180.0, 146.0)
        } else {
            let h_gap = if diag.kind == DiagramKind::Communication {
                164.0
            } else {
                SUGIYAMA_H_GAP
            };
            let v_gap = if diag.kind == DiagramKind::Communication {
                132.0
            } else {
                SUGIYAMA_V_GAP
            };
            (
                wrap_sugiyama_layers(diag, &layers, max_cols, 1880.0),
                h_gap,
                v_gap,
            )
        };

        let row_widths: Vec<f64> = sub_rows
            .iter()
            .map(|row| {
                row.iter().map(|&u| diag.nodes[u].w).sum::<f64>()
                    + (row.len().saturating_sub(1) as f64) * eff_h_gap
            })
            .collect();
        let max_row_w = row_widths.iter().copied().fold(0.0, f64::max);

        let pinned_center_x = if preserve_pinned {
            let pinned_xs: Vec<f64> = top_indices
                .iter()
                .filter(|&&i| diag.nodes[i].pinned)
                .map(|&i| diag.nodes[i].x + diag.nodes[i].w / 2.0)
                .collect();
            if pinned_xs.is_empty() {
                None
            } else {
                Some(pinned_xs.iter().sum::<f64>() / pinned_xs.len() as f64)
            }
        } else {
            None
        };
        let canvas_center_x = pinned_center_x
            .unwrap_or(CANVAS_MARGIN_X + max_row_w / 2.0)
            .max(CANVAS_MARGIN_X + max_row_w / 2.0);

        let mut target_pos: Vec<Option<(f64, f64)>> = vec![None; n_count];
        let mut cur_y = CANVAS_MARGIN_Y;

        for (sr_idx, row) in sub_rows.iter().enumerate() {
            if row.is_empty() {
                continue;
            }
            let rw = row_widths[sr_idx];
            let mut cur_x = (canvas_center_x - rw / 2.0).max(CANVAS_MARGIN_X);
            let mut row_max_bottom = cur_y;

            for &u in row {
                let n = &diag.nodes[u];
                target_pos[u] = Some((cur_x, cur_y));
                let eff_y = if preserve_pinned && n.pinned {
                    n.y
                } else {
                    cur_y
                };
                row_max_bottom = row_max_bottom.max(eff_y + n.h);
                cur_x += n.w + eff_h_gap;
            }
            cur_y = row_max_bottom + eff_v_gap;
        }

        apply_positions_with_pinned_protection(diag, &target_pos, preserve_pinned);
    }

    // 4. 自顶向下展开子节点的相对坐标到全局绝对坐标
    let mut containers_top_down = containers_bottom_up;
    containers_top_down.reverse();
    for &p_idx in &containers_top_down {
        let (px, py) = (diag.nodes[p_idx].x, diag.nodes[p_idx].y);
        if let Some(children) = children_by_parent.get(&p_idx) {
            for &ci in children {
                if let Some(&(dx, dy)) = child_rel_offsets.get(&ci) {
                    if !(preserve_pinned && diag.nodes[ci].pinned) {
                        diag.nodes[ci].x = px + dx;
                        diag.nodes[ci].y = py + dy;
                    }
                }
            }
        }
    }

    // 5. 若某些容器含 pinned 子节点导致未提前计算相对偏移，执行兜底包围盒重算
    update_container_bounds(diag, elements, &is_container, preserve_pinned);

    // 6. 为正交连线生成避让不贴边的折线控制点
    route_orthogonal_edges(diag, elements);
}

/// 将宽于阈值或节点数多于 `max_cols` 的 Sugiyama 单层平滑折分为紧凑子行。
fn wrap_sugiyama_layers(
    diag: &DiagramDocument,
    layers: &[Vec<usize>],
    max_cols: usize,
    max_row_w: f64,
) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    for row in layers {
        if row.is_empty() {
            continue;
        }
        let mut cur: Vec<usize> = Vec::new();
        let mut cur_w = 0.0f64;
        for &u in row {
            let nw = diag.nodes[u].w;
            let next_w = if cur.is_empty() {
                nw
            } else {
                cur_w + SUGIYAMA_H_GAP + nw
            };
            if !cur.is_empty() && (cur.len() >= max_cols || next_w > max_row_w) {
                out.push(std::mem::take(&mut cur));
                cur_w = nw;
            } else {
                cur_w = next_w;
            }
            cur.push(u);
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out
}

/// 使用 DFS 检测并反转回边，返回保证无环的有向边集合。
fn break_cycles_dfs(nodes: &[usize], edges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(u, v) in edges {
        adj.entry(u).or_default().push(v);
    }
    // state: 0 = 未访问, 1 = 访问栈中, 2 = 已完成
    let mut state: BTreeMap<usize, u8> = BTreeMap::new();
    let mut back_edges: BTreeSet<(usize, usize)> = BTreeSet::new();

    for &start in nodes {
        if state.get(&start).copied().unwrap_or(0) != 0 {
            continue;
        }
        dfs_mark_back_edges(start, &adj, &mut state, &mut back_edges);
    }

    let mut dag_edges = Vec::with_capacity(edges.len());
    for &(u, v) in edges {
        let candidate = if back_edges.contains(&(u, v)) {
            (v, u)
        } else {
            (u, v)
        };
        if candidate.0 != candidate.1 && !dag_edges.contains(&candidate) {
            dag_edges.push(candidate);
        }
    }
    dag_edges
}

fn dfs_mark_back_edges(
    u: usize,
    adj: &BTreeMap<usize, Vec<usize>>,
    state: &mut BTreeMap<usize, u8>,
    back_edges: &mut BTreeSet<(usize, usize)>,
) {
    state.insert(u, 1);
    if let Some(neighbors) = adj.get(&u) {
        for &v in neighbors {
            match state.get(&v).copied().unwrap_or(0) {
                0 => dfs_mark_back_edges(v, adj, state, back_edges),
                1 => {
                    back_edges.insert((u, v));
                }
                _ => {}
            }
        }
    }
    state.insert(u, 2);
}

/// 基于 Kahn 拓扑排序与最长路径为 DAG 节点分配层级。
fn assign_longest_path_layers(nodes: &[usize], edges: &[(usize, usize)]) -> BTreeMap<usize, usize> {
    let mut in_deg: BTreeMap<usize, usize> = nodes.iter().map(|&u| (u, 0)).collect();
    let mut adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(u, v) in edges {
        adj.entry(u).or_default().push(v);
        *in_deg.entry(v).or_insert(0) += 1;
    }

    let mut queue: VecDeque<usize> = in_deg
        .iter()
        .filter_map(|(&u, &deg)| if deg == 0 { Some(u) } else { None })
        .collect();
    let mut layer: BTreeMap<usize, usize> = nodes.iter().map(|&u| (u, 0)).collect();
    let mut visited_count = 0usize;

    while let Some(u) = queue.pop_front() {
        visited_count += 1;
        let u_layer = layer.get(&u).copied().unwrap_or(0);
        if let Some(neighbors) = adj.get(&u) {
            for &v in neighbors {
                let entry = layer.entry(v).or_insert(0);
                if *entry < u_layer + 1 {
                    *entry = u_layer + 1;
                }
                if let Some(deg) = in_deg.get_mut(&v) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(v);
                    }
                }
            }
        }
    }

    // 防御性兜底：理论上 DAG 必然全访问，此处确保孤立/异常索引也具备确定层级
    if visited_count < nodes.len() {
        for &u in nodes {
            layer.entry(u).or_insert(0);
        }
    }
    layer
}

fn layer_position_map(row: &[usize]) -> BTreeMap<usize, f64> {
    row.iter()
        .enumerate()
        .map(|(pos, &u)| (u, pos as f64))
        .collect()
}

fn sort_layer_by_barycenter(
    row: &mut [usize],
    neighbors: &BTreeMap<usize, Vec<usize>>,
    adj_pos: &BTreeMap<usize, f64>,
) {
    let current_pos = layer_position_map(row);
    let mut weights: BTreeMap<usize, f64> = BTreeMap::new();
    for &u in row.iter() {
        let vals: Vec<f64> = neighbors
            .get(&u)
            .map(|list| list.iter().filter_map(|v| adj_pos.get(v).copied()).collect())
            .unwrap_or_default();
        let w = if vals.is_empty() {
            current_pos.get(&u).copied().unwrap_or(0.0)
        } else {
            vals.iter().sum::<f64>() / vals.len() as f64
        };
        weights.insert(u, w);
    }

    row.sort_by(|a, b| {
        let wa = weights.get(a).copied().unwrap_or(0.0);
        let wb = weights.get(b).copied().unwrap_or(0.0);
        wa.total_cmp(&wb).then_with(|| a.cmp(b))
    });
}

/// 同层相邻节点交换检验（Adjacent Transpose）：若交换 `row[i]` 与 `row[i+1]` 能严格降低与相邻层之间的交叉边数则执行交换。
fn transpose_layer(
    row: &mut [usize],
    preds: &BTreeMap<usize, Vec<usize>>,
    prev_pos: Option<&BTreeMap<usize, f64>>,
    succs: &BTreeMap<usize, Vec<usize>>,
    next_pos: Option<&BTreeMap<usize, f64>>,
) {
    if row.len() < 2 {
        return;
    }
    let count_pair_crossings =
        |u_left: usize, u_right: usize, adj: &BTreeMap<usize, Vec<usize>>, pos_map: &BTreeMap<usize, f64>| -> usize {
            let Some(l_list) = adj.get(&u_left) else {
                return 0;
            };
            let Some(r_list) = adj.get(&u_right) else {
                return 0;
            };
            let mut crosses = 0usize;
            for &lp in l_list {
                let Some(&pl) = pos_map.get(&lp) else {
                    continue;
                };
                for &rp in r_list {
                    let Some(&pr) = pos_map.get(&rp) else {
                        continue;
                    };
                    if pl > pr {
                        crosses += 1;
                    }
                }
            }
            crosses
        };

    let mut improved = true;
    let mut rounds = 0usize;
    while improved && rounds < 4 {
        improved = false;
        rounds += 1;
        for i in 0..(row.len() - 1) {
            let a = row[i];
            let b = row[i + 1];
            let before = prev_pos
                .map(|m| count_pair_crossings(a, b, preds, m))
                .unwrap_or(0)
                + next_pos
                    .map(|m| count_pair_crossings(a, b, succs, m))
                    .unwrap_or(0);
            let after = prev_pos
                .map(|m| count_pair_crossings(b, a, preds, m))
                .unwrap_or(0)
                + next_pos
                    .map(|m| count_pair_crossings(b, a, succs, m))
                    .unwrap_or(0);
            if after < before {
                row.swap(i, i + 1);
                improved = true;
            }
        }
    }
}

/// 将目标坐标应用到节点，并在 `preserve_pinned == true` 时保留锁定节点且推离重叠的未锁定节点。
fn apply_positions_with_pinned_protection(
    diag: &mut DiagramDocument,
    target_pos: &[Option<(f64, f64)>],
    preserve_pinned: bool,
) {
    let mut placed_rects: Vec<Rect> = Vec::new();
    let mut unpinned_order: Vec<usize> = Vec::new();

    for (idx, pos_opt) in target_pos.iter().enumerate() {
        if pos_opt.is_none() {
            continue;
        }
        let n = &diag.nodes[idx];
        if preserve_pinned && n.pinned {
            placed_rects.push((n.x, n.y, n.w, n.h));
        } else {
            unpinned_order.push(idx);
        }
    }

    // 按目标 (y, x) 顺序依次落位，保证确定性且自顶向下推离
    unpinned_order.sort_by(|&a, &b| {
        let pa = target_pos[a].unwrap_or((0.0, 0.0));
        let pb = target_pos[b].unwrap_or((0.0, 0.0));
        pa.1.total_cmp(&pb.1)
            .then_with(|| pa.0.total_cmp(&pb.0))
            .then_with(|| a.cmp(&b))
    });

    for idx in unpinned_order {
        let (mut x, mut y) = target_pos[idx].unwrap_or((CANVAS_MARGIN_X, CANVAS_MARGIN_Y));
        let w = diag.nodes[idx].w;
        let h = diag.nodes[idx].h;

        let mut resolved = false;
        for _ in 0..240 {
            let blocker = placed_rects
                .iter()
                .copied()
                .find(|&obs| rects_overlap((x, y, w, h), obs, COLLISION_PAD));
            let Some(obs) = blocker else {
                resolved = true;
                break;
            };
            let push_right = (obs.0 + obs.2 + COLLISION_PAD) - x;
            let push_down = (obs.1 + obs.3 + COLLISION_PAD) - y;
            if x + push_right + w <= 1600.0 && push_right <= push_down * 2.2 {
                x += push_right;
            } else {
                y += push_down;
            }
        }

        if !resolved {
            let max_bottom = placed_rects
                .iter()
                .map(|r| r.1 + r.3)
                .fold(CANVAS_MARGIN_Y, f64::max);
            x = CANVAS_MARGIN_X;
            y = max_bottom + COLLISION_PAD;
        }

        diag.nodes[idx].x = x;
        diag.nodes[idx].y = y;
        placed_rects.push((x, y, w, h));
    }
}

fn rects_overlap(a: Rect, b: Rect, pad: f64) -> bool {
    a.0 < b.0 + b.2 + pad
        && a.0 + a.2 + pad > b.0
        && a.1 < b.1 + b.3 + pad
        && a.1 + a.3 + pad > b.1
}

/// 按子节点包围盒重新计算容器（`SystemBoundary`/`Swimlane` 及带子节点的父容器）的 `(x, y, w, h)`。
fn update_container_bounds(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
    is_container: &[bool],
    preserve_pinned: bool,
) {
    let container_indices: Vec<usize> = (0..diag.nodes.len())
        .filter(|&i| is_container[i])
        .collect();
    if container_indices.is_empty() {
        return;
    }

    // 计算容器嵌套深度，先更新内层容器再更新外层容器
    let id_to_idx: BTreeMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();

    let mut depth_order: Vec<(usize, usize)> = container_indices
        .iter()
        .map(|&idx| {
            let mut d = 0usize;
            let mut cur = diag.nodes[idx].parent_node_id.as_deref();
            let mut guard = 0usize;
            while let Some(pid) = cur {
                guard += 1;
                if guard > diag.nodes.len() {
                    break;
                }
                d += 1;
                cur = id_to_idx
                    .get(pid)
                    .and_then(|&pi| diag.nodes[pi].parent_node_id.as_deref());
            }
            (d, idx)
        })
        .collect();
    depth_order.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    for (_, c_idx) in depth_order {
        let cid = diag.nodes[c_idx].id.clone();
        let child_rects: Vec<Rect> = diag
            .nodes
            .iter()
            .filter(|n| n.parent_node_id.as_deref() == Some(cid.as_str()))
            .map(|n| (n.x, n.y, n.w, n.h))
            .collect();

        if child_rects.is_empty() {
            continue;
        }

        let min_x = child_rects.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
        let min_y = child_rects.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
        let max_x = child_rects
            .iter()
            .map(|r| r.0 + r.2)
            .fold(f64::NEG_INFINITY, f64::max);
        let max_y = child_rects
            .iter()
            .map(|r| r.1 + r.3)
            .fold(f64::NEG_INFINITY, f64::max);

        let c_el = diag.nodes[c_idx]
            .element_id
            .as_deref()
            .and_then(|id| elements.get(id));
        let pad_top = if is_container_node(c_el, &diag.nodes[c_idx]) {
            CONTAINER_PAD_TOP
        } else {
            54.0
        };

        let target_x = min_x - CONTAINER_PAD_SIDE;
        let target_y = min_y - pad_top;
        let target_right = max_x + CONTAINER_PAD_SIDE;
        let target_bottom = max_y + CONTAINER_PAD_SIDE;

        let c_node = &mut diag.nodes[c_idx];
        if preserve_pinned && c_node.pinned {
            c_node.w = c_node.w.max((target_right - c_node.x).max(160.0));
            c_node.h = c_node.h.max((target_bottom - c_node.y).max(120.0));
        } else {
            c_node.x = target_x;
            c_node.y = target_y;
            c_node.w = (target_right - target_x).max(160.0);
            c_node.h = (target_bottom - target_y).max(120.0);
        }
    }
}

/// 节点四边端口枚举。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PortSide {
    Top,
    Bottom,
    Left,
    Right,
}

/// 走廊分离与端口分配后的单条正交边路由参数。
#[derive(Debug, Clone, Copy)]
struct OrthoEdgePlan {
    vertical_clear: bool,
    sx: f64,
    sy: f64,
    tx: f64,
    ty: f64,
    mid_coord: f64,
    track_idx: usize,
}

/// 为非时序图连线生成清晰路径控制点：
/// - `Straight` 多边（同无序节点对 `{min_id, max_id}` 数量 > 1 且尚未指定用户手绘多折点）
///   沿中心连线单位法向量偏移生成 2 个微偏控制点，保证多边与标签不重叠；
/// - `Orthogonal` 非自环边执行四阶段路由：
///   1. 同对节点平行双向直通车道（重叠 >= 28px 且通道无障碍时，按 26/32px 分配 2 点纯水平/垂直直连）；
///   2. 节点边缘端口均匀分散（禁止多边挤在中心点）；
///   3. 同水平/垂直走廊 24px 独立轨道分离 + 确定性局部交换消除反序自交；
///   4. 增量感知多候选代价寻路（5 类候选 + 24px 外轨自动推开 + 全局最小代价择优）。
fn route_orthogonal_edges(
    diag: &mut DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
) {
    let node_rects: BTreeMap<String, Rect> = diag
        .nodes
        .iter()
        .map(|n| (n.id.clone(), (n.x, n.y, n.w, n.h)))
        .collect();
    let parent_ids: BTreeSet<&str> = diag
        .nodes
        .iter()
        .filter_map(|n| n.parent_node_id.as_deref())
        .collect();
    // 容器与时间图生命线轨道不作为折线绕行障碍物，避免跨容器/跨轨道连线绕行整条外框
    let all_rects: Vec<(String, Rect)> = diag
        .nodes
        .iter()
        .filter(|n| {
            let el = n.element_id.as_deref().and_then(|id| elements.get(id));
            let is_timing_track = diag.kind == DiagramKind::Timing
                && matches!(
                    resolve_node_kind(el, n),
                    Some(SemanticKind::Lifeline | SemanticKind::Actor)
                );
            !is_container_node(el, n) && !parent_ids.contains(n.id.as_str()) && !is_timing_track
        })
        .map(|n| (n.id.clone(), (n.x, n.y, n.w, n.h)))
        .collect();

    // 统计无向节点对上的平行边数量与槽位索引（供直线边错开）
    let mut pair_groups: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    let mut ortho_pair_groups: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (idx, edge) in diag.edges.iter().enumerate() {
        if edge.source_node_id == edge.target_node_id {
            continue;
        }
        let key = if edge.source_node_id <= edge.target_node_id {
            (edge.source_node_id.clone(), edge.target_node_id.clone())
        } else {
            (edge.target_node_id.clone(), edge.source_node_id.clone())
        };
        pair_groups.entry(key.clone()).or_default().push(idx);
        if edge.style != EdgeRouteStyle::Straight {
            ortho_pair_groups.entry(key).or_default().push(idx);
        }
    }

    let mut parallel_slot: Vec<(usize, usize)> = vec![(0, 1); diag.edges.len()];
    for indices in pair_groups.values() {
        let total = indices.len();
        for (slot, &edge_idx) in indices.iter().enumerate() {
            parallel_slot[edge_idx] = (slot, total);
        }
    }

    // 先处理自环与 Straight 边，同时收集所有正交边
    let mut all_ortho_indices: Vec<usize> = Vec::new();
    for (idx, edge) in diag.edges.iter_mut().enumerate() {
        if edge.source_node_id == edge.target_node_id {
            edge.waypoints.clear();
            continue;
        }
        let (Some(&src_r), Some(&tgt_r)) = (
            node_rects.get(&edge.source_node_id),
            node_rects.get(&edge.target_node_id),
        ) else {
            continue;
        };

        if edge.style == EdgeRouteStyle::Straight {
            let (slot, total) = parallel_slot[idx];
            let offset = (slot as f64 - (total as f64 - 1.0) / 2.0) * 24.0;
            if total <= 1 {
                if edge.waypoints.len() <= 2 {
                    edge.waypoints.clear();
                }
            } else if edge.waypoints.len() <= 2 {
                edge.waypoints = compute_parallel_straight_waypoints(
                    &edge.source_node_id,
                    &edge.target_node_id,
                    src_r,
                    tgt_r,
                    offset,
                );
            }
            continue;
        }

        all_ortho_indices.push(idx);
    }

    if all_ortho_indices.is_empty() {
        return;
    }

    // 已布线段集合（增量感知寻路全局共享）
    let mut routed_segments: Vec<(Point2D, Point2D)> = Vec::new();
    let mut direct_lane_done: BTreeSet<usize> = BTreeSet::new();

    // Step 4.0: 同对节点平行双向直通车道（k >= 2 条正交边，重叠 >= 28px 且直线通道无障碍）
    for indices in ortho_pair_groups.values() {
        let k = indices.len();
        if k < 2 {
            continue;
        }
        let first_edge = &diag.edges[indices[0]];
        let (Some(&u_r), Some(&v_r)) = (
            node_rects.get(&first_edge.source_node_id),
            node_rects.get(&first_edge.target_node_id),
        ) else {
            continue;
        };
        let x_separated = u_r.0 + u_r.2 <= v_r.0 + 2.0 || v_r.0 + v_r.2 <= u_r.0 + 2.0;
        let y_separated = u_r.1 + u_r.3 <= v_r.1 + 2.0 || v_r.1 + v_r.3 <= u_r.1 + 2.0;
        let overlap_h = (u_r.1 + u_r.3).min(v_r.1 + v_r.3) - u_r.1.max(v_r.1);
        let overlap_w = (u_r.0 + u_r.2).min(v_r.0 + v_r.2) - u_r.0.max(v_r.0);

        if x_separated && overlap_h >= 28.0 {
            let oy0 = u_r.1.max(v_r.1);
            let oy1 = (u_r.1 + u_r.3).min(v_r.1 + v_r.3);
            let cy = (oy0 + oy1) / 2.0;
            let step = if (k as f64 - 1.0) * 26.0 <= overlap_h - 2.0 {
                26.0
            } else {
                ((overlap_h - 4.0) / (k as f64 - 1.0)).max(10.0)
            };
            let mut lane_pts: Vec<(usize, Vec<Point2D>)> = Vec::with_capacity(k);
            let mut all_clear = true;
            for (slot, &edge_idx) in indices.iter().enumerate() {
                let edge = &diag.edges[edge_idx];
                let src_r = node_rects[&edge.source_node_id];
                let tgt_r = node_rects[&edge.target_node_id];
                let y = cy + (slot as f64 - (k as f64 - 1.0) / 2.0) * step;
                let (sx, tx) = if src_r.0 + src_r.2 / 2.0 <= tgt_r.0 + tgt_r.2 / 2.0 {
                    (src_r.0 + src_r.2, tgt_r.0)
                } else {
                    (src_r.0, tgt_r.0 + tgt_r.2)
                };
                let pts = vec![Point2D { x: sx, y }, Point2D { x: tx, y }];
                if !collect_hit_obstacles(
                    &pts,
                    &all_rects,
                    &edge.source_node_id,
                    &edge.target_node_id,
                    6.0,
                )
                .is_empty()
                {
                    all_clear = false;
                    break;
                }
                lane_pts.push((edge_idx, pts));
            }
            if all_clear {
                for (edge_idx, pts) in lane_pts {
                    routed_segments.push((pts[0], pts[1]));
                    diag.edges[edge_idx].waypoints = pts;
                    direct_lane_done.insert(edge_idx);
                }
            }
        } else if y_separated && overlap_w >= 28.0 {
            let ox0 = u_r.0.max(v_r.0);
            let ox1 = (u_r.0 + u_r.2).min(v_r.0 + v_r.2);
            let cx = (ox0 + ox1) / 2.0;
            let step = if (k as f64 - 1.0) * 32.0 <= overlap_w - 2.0 {
                32.0
            } else {
                ((overlap_w - 4.0) / (k as f64 - 1.0)).max(12.0)
            };
            let mut lane_pts: Vec<(usize, Vec<Point2D>)> = Vec::with_capacity(k);
            let mut all_clear = true;
            for (slot, &edge_idx) in indices.iter().enumerate() {
                let edge = &diag.edges[edge_idx];
                let src_r = node_rects[&edge.source_node_id];
                let tgt_r = node_rects[&edge.target_node_id];
                let x = cx + (slot as f64 - (k as f64 - 1.0) / 2.0) * step;
                let (sy, ty) = if src_r.1 + src_r.3 / 2.0 <= tgt_r.1 + tgt_r.3 / 2.0 {
                    (src_r.1 + src_r.3, tgt_r.1)
                } else {
                    (src_r.1, tgt_r.1 + tgt_r.3)
                };
                let pts = vec![Point2D { x, y: sy }, Point2D { x, y: ty }];
                if !collect_hit_obstacles(
                    &pts,
                    &all_rects,
                    &edge.source_node_id,
                    &edge.target_node_id,
                    6.0,
                )
                .is_empty()
                {
                    all_clear = false;
                    break;
                }
                lane_pts.push((edge_idx, pts));
            }
            if all_clear {
                for (edge_idx, pts) in lane_pts {
                    routed_segments.push((pts[0], pts[1]));
                    diag.edges[edge_idx].waypoints = pts;
                    direct_lane_done.insert(edge_idx);
                }
            }
        }
    }

    let ortho_indices: Vec<usize> = all_ortho_indices
        .into_iter()
        .filter(|idx| !direct_lane_done.contains(idx))
        .collect();
    if ortho_indices.is_empty() {
        return;
    }

    // Step 4.1: 端口均匀分散（Port Distribution）
    #[derive(Clone, Copy)]
    struct PortEndpoint {
        edge_idx: usize,
        is_source: bool,
        other_center: f64,
    }
    let mut port_groups: BTreeMap<(String, PortSide), Vec<PortEndpoint>> = BTreeMap::new();
    let mut edge_vertical_clear: BTreeMap<usize, bool> = BTreeMap::new();
    let mut edge_sides: BTreeMap<usize, (PortSide, PortSide)> = BTreeMap::new();

    for &idx in &ortho_indices {
        let edge = &diag.edges[idx];
        let src = node_rects[&edge.source_node_id];
        let tgt = node_rects[&edge.target_node_id];
        let scx = src.0 + src.2 / 2.0;
        let scy = src.1 + src.3 / 2.0;
        let tcx = tgt.0 + tgt.2 / 2.0;
        let tcy = tgt.1 + tgt.3 / 2.0;

        let vertical_clear_raw = tgt.1 >= src.1 + src.3 - 4.0 || src.1 >= tgt.1 + tgt.3 - 4.0;
        let horizontal_clear = tgt.0 >= src.0 + src.2 - 4.0 || src.0 >= tgt.0 + tgt.2 - 4.0;
        let prefer_horizontal = matches!(
            diag.kind,
            DiagramKind::DataFlow | DiagramKind::MindMap | DiagramKind::Timing
        );
        let vertical_clear = if horizontal_clear && (!vertical_clear_raw || prefer_horizontal) {
            false
        } else {
            vertical_clear_raw
        };
        edge_vertical_clear.insert(idx, vertical_clear);

        let (src_side, tgt_side, src_other, tgt_other) = if vertical_clear {
            let down = tcy >= scy;
            if down {
                (PortSide::Bottom, PortSide::Top, tcx, scx)
            } else {
                (PortSide::Top, PortSide::Bottom, tcx, scx)
            }
        } else {
            let right = tcx >= scx;
            if right {
                (PortSide::Right, PortSide::Left, tcy, scy)
            } else {
                (PortSide::Left, PortSide::Right, tcy, scy)
            }
        };
        edge_sides.insert(idx, (src_side, tgt_side));

        port_groups
            .entry((edge.source_node_id.clone(), src_side))
            .or_default()
            .push(PortEndpoint {
                edge_idx: idx,
                is_source: true,
                other_center: src_other,
            });
        port_groups
            .entry((edge.target_node_id.clone(), tgt_side))
            .or_default()
            .push(PortEndpoint {
                edge_idx: idx,
                is_source: false,
                other_center: tgt_other,
            });
    }

    let mut assigned_src_pt: BTreeMap<usize, Point2D> = BTreeMap::new();
    let mut assigned_tgt_pt: BTreeMap<usize, Point2D> = BTreeMap::new();
    let mut port_side_count: BTreeMap<(String, PortSide), usize> = BTreeMap::new();

    for ((node_id, side), mut list) in port_groups {
        let r = node_rects[&node_id];
        list.sort_by(|a, b| {
            a.other_center
                .total_cmp(&b.other_center)
                .then_with(|| a.edge_idx.cmp(&b.edge_idx))
        });
        let total = list.len();
        port_side_count.insert((node_id.clone(), side), total);
        for (slot, ep) in list.into_iter().enumerate() {
            let pt = match side {
                PortSide::Top | PortSide::Bottom => {
                    let y = if side == PortSide::Top { r.1 } else { r.1 + r.3 };
                    let pad = if r.2 > 36.0 { 16.0 } else { (r.2 * 0.18).min(16.0) };
                    let lo = r.0 + pad;
                    let hi = r.0 + r.2 - pad;
                    let x = if total <= 1 || hi <= lo + 1.0 {
                        r.0 + r.2 / 2.0
                    } else {
                        lo + (hi - lo) * ((slot as f64 + 0.5) / total as f64)
                    };
                    Point2D { x, y }
                }
                PortSide::Left | PortSide::Right => {
                    let x = if side == PortSide::Left { r.0 } else { r.0 + r.2 };
                    let pad = if r.3 > 36.0 { 16.0 } else { (r.3 * 0.18).min(16.0) };
                    let lo = r.1 + pad;
                    let hi = r.1 + r.3 - pad;
                    let y = if total <= 1 || hi <= lo + 1.0 {
                        r.1 + r.3 / 2.0
                    } else {
                        lo + (hi - lo) * ((slot as f64 + 0.5) / total as f64)
                    };
                    Point2D { x, y }
                }
            };
            if ep.is_source {
                assigned_src_pt.insert(ep.edge_idx, pt);
            } else {
                assigned_tgt_pt.insert(ep.edge_idx, pt);
            }
        }
    }

    // Step 4.2: 同走廊多轨道分离（24.0px 轨道间距）+ 局部交换消除走廊内反序自交
    const TRACK_GAP: f64 = 24.0;
    let mut plans: BTreeMap<usize, OrthoEdgePlan> = BTreeMap::new();

    #[derive(Clone, Copy)]
    struct ChannelItem {
        edge_idx: usize,
        base_mid: f64,
        span_lo: f64,
        span_hi: f64,
        gap_lo: f64,
        gap_hi: f64,
    }

    let mut h_items: Vec<ChannelItem> = Vec::new();
    let mut v_items: Vec<ChannelItem> = Vec::new();

    for &idx in &ortho_indices {
        let vc = edge_vertical_clear[&idx];
        let sp = assigned_src_pt[&idx];
        let tp = assigned_tgt_pt[&idx];
        if vc {
            let base_mid = (sp.y + tp.y) / 2.0;
            h_items.push(ChannelItem {
                edge_idx: idx,
                base_mid,
                span_lo: sp.x.min(tp.x) - 8.0,
                span_hi: sp.x.max(tp.x) + 8.0,
                gap_lo: sp.y.min(tp.y),
                gap_hi: sp.y.max(tp.y),
            });
        } else {
            let base_mid = (sp.x + tp.x) / 2.0;
            v_items.push(ChannelItem {
                edge_idx: idx,
                base_mid,
                span_lo: sp.y.min(tp.y) - 8.0,
                span_hi: sp.y.max(tp.y) + 8.0,
                gap_lo: sp.x.min(tp.x),
                gap_hi: sp.x.max(tp.x),
            });
        }
        plans.insert(
            idx,
            OrthoEdgePlan {
                vertical_clear: vc,
                sx: sp.x,
                sy: sp.y,
                tx: tp.x,
                ty: tp.y,
                mid_coord: if vc { (sp.y + tp.y) / 2.0 } else { (sp.x + tp.x) / 2.0 },
                track_idx: 0,
            },
        );
    }

    let allocate_channel_tracks =
        |mut items: Vec<ChannelItem>, plans: &mut BTreeMap<usize, OrthoEdgePlan>| {
            if items.is_empty() {
                return;
            }
            items.sort_by(|a, b| {
                a.base_mid
                    .total_cmp(&b.base_mid)
                    .then_with(|| a.edge_idx.cmp(&b.edge_idx))
            });

            // 将 base_mid 相距 <= 28.0 的边聚入同一走廊簇
            let mut clusters: Vec<Vec<ChannelItem>> = Vec::new();
            for item in items {
                if let Some(last_cluster) = clusters.last_mut() {
                    let cluster_anchor = last_cluster[0].base_mid;
                    if (item.base_mid - cluster_anchor).abs() <= 28.0 {
                        last_cluster.push(item);
                        continue;
                    }
                }
                clusters.push(vec![item]);
            }

            for mut cluster in clusters {
                if cluster.len() <= 1 {
                    continue;
                }
                // 走廊中心取组内共享间隙中点（或 base_mid 均值）
                let shared_lo = cluster
                    .iter()
                    .map(|c| c.gap_lo)
                    .fold(f64::NEG_INFINITY, f64::max);
                let shared_hi = cluster
                    .iter()
                    .map(|c| c.gap_hi)
                    .fold(f64::INFINITY, f64::min);
                let raw_center = if shared_lo + 20.0 <= shared_hi {
                    (shared_lo + shared_hi) / 2.0
                } else {
                    cluster.iter().map(|c| c.base_mid).sum::<f64>() / cluster.len() as f64
                };

                // 按横向/纵向投影左端点排序做贪心区间着色
                cluster.sort_by(|a, b| {
                    a.span_lo
                        .total_cmp(&b.span_lo)
                        .then_with(|| a.span_hi.total_cmp(&b.span_hi))
                        .then_with(|| a.edge_idx.cmp(&b.edge_idx))
                });

                let mut track_intervals: Vec<Vec<(f64, f64)>> = Vec::new();
                let mut assigned_track: Vec<(usize, usize)> = Vec::with_capacity(cluster.len());
                for item in &cluster {
                    let mut chosen: Option<usize> = None;
                    for (t_idx, intervals) in track_intervals.iter().enumerate() {
                        let overlaps = intervals
                            .iter()
                            .any(|&(lo, hi)| !(item.span_hi < lo || item.span_lo > hi));
                        if !overlaps {
                            chosen = Some(t_idx);
                            break;
                        }
                    }
                    let t_idx = match chosen {
                        Some(t) => {
                            track_intervals[t].push((item.span_lo, item.span_hi));
                            t
                        }
                        None => {
                            track_intervals.push(vec![(item.span_lo, item.span_hi)]);
                            track_intervals.len() - 1
                        }
                    };
                    assigned_track.push((item.edge_idx, t_idx));
                }

                let num_tracks = track_intervals.len();
                let avail_span = shared_hi - shared_lo;
                let track_gap =
                    if num_tracks > 1 && avail_span >= 34.0 + (num_tracks as f64 - 1.0) * 14.0 {
                        ((avail_span - 34.0) / (num_tracks as f64 - 1.0)).min(TRACK_GAP)
                    } else {
                        TRACK_GAP
                    };
                let half_span = ((num_tracks as f64 - 1.0) / 2.0) * track_gap;
                let center_coord = if avail_span >= half_span * 2.0 + 34.0 {
                    raw_center.clamp(
                        shared_lo + 17.0 + half_span,
                        shared_hi - 17.0 - half_span,
                    )
                } else {
                    raw_center
                };

                // 确定性局部交换，消除同走廊内反序自交（禁止各边单独 clamp 压扁轨道）
                let mut perm: Vec<usize> = (0..num_tracks).collect();
                let eval_cluster_score = |perm: &[usize]| -> (usize, usize) {
                    let polylines: Vec<Vec<Point2D>> = assigned_track
                        .iter()
                        .map(|&(edge_idx, t_idx)| {
                            let p = plans[&edge_idx];
                            let slot = perm[t_idx];
                            let mid = center_coord
                                + (slot as f64 - (num_tracks as f64 - 1.0) / 2.0) * track_gap;
                            if p.vertical_clear {
                                vec![
                                    Point2D { x: p.sx, y: p.sy },
                                    Point2D { x: p.sx, y: mid },
                                    Point2D { x: p.tx, y: mid },
                                    Point2D { x: p.tx, y: p.ty },
                                ]
                            } else {
                                vec![
                                    Point2D { x: p.sx, y: p.sy },
                                    Point2D { x: mid, y: p.sy },
                                    Point2D { x: mid, y: p.ty },
                                    Point2D { x: p.tx, y: p.ty },
                                ]
                            }
                        })
                        .collect();
                    let mut crosses = 0usize;
                    let mut overlaps = 0usize;
                    for i in 0..polylines.len() {
                        for j in (i + 1)..polylines.len() {
                            let (c, o) = count_polyline_pair_conflicts(&polylines[i], &polylines[j]);
                            crosses += c;
                            overlaps += o;
                        }
                    }
                    (crosses, overlaps)
                };

                if num_tracks >= 2 {
                    let mut best_score = eval_cluster_score(&perm);
                    for _round in 0..12 {
                        let mut improved = false;
                        for a in 0..num_tracks {
                            for b in (a + 1)..num_tracks {
                                perm.swap(a, b);
                                let sc = eval_cluster_score(&perm);
                                if sc < best_score {
                                    best_score = sc;
                                    improved = true;
                                } else {
                                    perm.swap(a, b);
                                }
                            }
                        }
                        if !improved {
                            break;
                        }
                    }
                }

                for (edge_idx, t_idx) in assigned_track {
                    let phys_slot = perm[t_idx];
                    if let Some(plan) = plans.get_mut(&edge_idx) {
                        let offset = (phys_slot as f64 - (num_tracks as f64 - 1.0) / 2.0) * track_gap;
                        plan.mid_coord = center_coord + offset;
                        plan.track_idx = phys_slot;
                    }
                }
            }
        };

    allocate_channel_tracks(h_items, &mut plans);
    allocate_channel_tracks(v_items, &mut plans);

    // Step 4.3: 按 Manhattan 跨度升序（短边优先）执行增量感知多候选代价寻路
    let mut route_order = ortho_indices;
    route_order.sort_by(|&a, &b| {
        let pa = plans[&a];
        let pb = plans[&b];
        let da = (pa.tx - pa.sx).abs() + (pa.ty - pa.sy).abs();
        let db = (pb.tx - pb.sx).abs() + (pb.ty - pb.sy).abs();
        da.total_cmp(&db).then_with(|| a.cmp(&b))
    });

    for idx in route_order {
        let plan = plans[&idx];
        let (src_side, tgt_side) = edge_sides[&idx];
        let src_port_total = port_side_count
            .get(&(diag.edges[idx].source_node_id.clone(), src_side))
            .copied()
            .unwrap_or(1);
        let tgt_port_total = port_side_count
            .get(&(diag.edges[idx].target_node_id.clone(), tgt_side))
            .copied()
            .unwrap_or(1);
        let allow_alt_l_ports = src_port_total <= 1 && tgt_port_total <= 1;

        let edge = &mut diag.edges[idx];
        let src_r = node_rects[&edge.source_node_id];
        let tgt_r = node_rects[&edge.target_node_id];
        let pts = compute_orthogonal_waypoints(
            edge,
            src_r,
            tgt_r,
            plan,
            &all_rects,
            &routed_segments,
            allow_alt_l_ports,
        );
        for seg in pts.windows(2) {
            if (seg[0].x - seg[1].x).abs() > 0.5 || (seg[0].y - seg[1].y).abs() > 0.5 {
                routed_segments.push((seg[0], seg[1]));
            }
        }
        edge.waypoints = pts;
    }
}

/// 基于规范无向节点对 `{min_id, max_id}` 的单位法向量，为直线平行边生成 `[起点, 控制点1, 控制点2, 终点]`。
fn compute_parallel_straight_waypoints(
    src_id: &str,
    tgt_id: &str,
    src: Rect,
    tgt: Rect,
    offset: f64,
) -> Vec<Point2D> {
    let scx = src.0 + src.2 / 2.0;
    let scy = src.1 + src.3 / 2.0;
    let tcx = tgt.0 + tgt.2 / 2.0;
    let tcy = tgt.1 + tgt.3 / 2.0;

    let (c0x, c0y, c1x, c1y) = if src_id <= tgt_id {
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

    let c1 = Point2D {
        x: scx + (tcx - scx) * 0.28 + nx * offset,
        y: scy + (tcy - scy) * 0.28 + ny * offset,
    };
    let c2 = Point2D {
        x: scx + (tcx - scx) * 0.72 + nx * offset,
        y: scy + (tcy - scy) * 0.72 + ny * offset,
    };
    let p_start = clip_ray_to_rect_coords(scx, scy, c1.x, c1.y, src);
    let p_end = clip_ray_to_rect_coords(tcx, tcy, c2.x, c2.y, tgt);
    vec![p_start, c1, c2, p_end]
}

fn clip_ray_to_rect_coords(cx: f64, cy: f64, tx: f64, ty: f64, r: Rect) -> Point2D {
    let dx = tx - cx;
    let dy = ty - cy;
    if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
        return Point2D { x: cx, y: cy };
    }
    let hw = (r.2 / 2.0).max(1.0);
    let hh = (r.3 / 2.0).max(1.0);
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

/// 检测单个线段（优先水平/垂直正交段）是否穿越外扩 `pad` 后的矩形内部。
fn segment_hits_expanded_rect(p1: Point2D, p2: Point2D, r: Rect, pad: f64) -> bool {
    let rx0 = r.0 - pad;
    let ry0 = r.1 - pad;
    let rx1 = r.0 + r.2 + pad;
    let ry1 = r.1 + r.3 + pad;
    if (p1.x - p2.x).abs() < 1e-3 {
        let y_lo = p1.y.min(p2.y);
        let y_hi = p1.y.max(p2.y);
        p1.x > rx0 && p1.x < rx1 && y_hi > ry0 && y_lo < ry1
    } else if (p1.y - p2.y).abs() < 1e-3 {
        let x_lo = p1.x.min(p2.x);
        let x_hi = p1.x.max(p2.x);
        p1.y > ry0 && p1.y < ry1 && x_hi > rx0 && x_lo < rx1
    } else {
        let bx0 = p1.x.min(p2.x);
        let bx1 = p1.x.max(p2.x);
        let by0 = p1.y.min(p2.y);
        let by1 = p1.y.max(p2.y);
        bx1 > rx0 && bx0 < rx1 && by1 > ry0 && by0 < ry1
    }
}

/// 检测整条正交折线命中的所有非源非目标障碍物矩形。
fn collect_hit_obstacles(
    pts: &[Point2D],
    obstacles: &[(String, Rect)],
    src_id: &str,
    tgt_id: &str,
    pad: f64,
) -> Vec<Rect> {
    let mut hits = Vec::new();
    for (nid, r) in obstacles {
        if nid == src_id || nid == tgt_id {
            continue;
        }
        if pts
            .windows(2)
            .any(|w| segment_hits_expanded_rect(w[0], w[1], *r, pad))
        {
            hits.push(*r);
        }
    }
    hits
}

/// 检测折线是否穿过了源/目标自身内部矩形（仅用于排除穿自己肚子的同侧退化折线）。
fn path_cuts_through_endpoint(pts: &[Point2D], r: Rect) -> bool {
    let inner_pad = -2.0;
    pts.windows(2)
        .any(|w| segment_hits_expanded_rect(w[0], w[1], r, inner_pad))
}

fn path_manhattan_len(pts: &[Point2D]) -> f64 {
    pts.windows(2)
        .map(|w| (w[1].x - w[0].x).abs() + (w[1].y - w[0].y).abs())
        .sum()
}

fn simplify_orthogonal_collinear(pts: Vec<Point2D>) -> Vec<Point2D> {
    if pts.len() <= 2 {
        return pts;
    }
    let mut dedup: Vec<Point2D> = Vec::with_capacity(pts.len());
    for p in pts {
        if let Some(last) = dedup.last() {
            if (last.x - p.x).abs() < 0.5 && (last.y - p.y).abs() < 0.5 {
                continue;
            }
        }
        dedup.push(p);
    }
    if dedup.len() <= 2 {
        return dedup;
    }
    let mut out = Vec::with_capacity(dedup.len());
    out.push(dedup[0]);
    for i in 1..(dedup.len() - 1) {
        let a = *out.last().unwrap();
        let b = dedup[i];
        let c = dedup[i + 1];
        let collinear_x = (a.x - b.x).abs() < 0.5 && (b.x - c.x).abs() < 0.5;
        let collinear_y = (a.y - b.y).abs() < 0.5 && (b.y - c.y).abs() < 0.5;
        if !(collinear_x || collinear_y) {
            out.push(b);
        }
    }
    out.push(*dedup.last().unwrap());
    out
}

fn union_rects_bounds(rects: &[Rect]) -> (f64, f64, f64, f64) {
    let min_x = rects.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
    let max_x = rects
        .iter()
        .map(|r| r.0 + r.2)
        .fold(f64::NEG_INFINITY, f64::max);
    let min_y = rects.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
    let max_y = rects
        .iter()
        .map(|r| r.1 + r.3)
        .fold(f64::NEG_INFINITY, f64::max);
    (min_x, max_x, min_y, max_y)
}

/// 计算两条正交线段 `(a0, a1)` 与 `(b0, b1)` 的 (十字交叉数, 平行贴近或共线重叠数)。
fn segment_pair_crossing_and_parallel(
    a0: Point2D,
    a1: Point2D,
    b0: Point2D,
    b1: Point2D,
) -> (usize, usize) {
    let a_horiz = (a0.y - a1.y).abs() < 1.0 && (a0.x - a1.x).abs() > 1.0;
    let a_vert = (a0.x - a1.x).abs() < 1.0 && (a0.y - a1.y).abs() > 1.0;
    let b_horiz = (b0.y - b1.y).abs() < 1.0 && (b0.x - b1.x).abs() > 1.0;
    let b_vert = (b0.x - b1.x).abs() < 1.0 && (b0.y - b1.y).abs() > 1.0;

    let mut crossings = 0usize;
    let mut close_parallel = 0usize;

    if a_horiz && b_vert {
        let hx0 = a0.x.min(a1.x);
        let hx1 = a0.x.max(a1.x);
        let vy0 = b0.y.min(b1.y);
        let vy1 = b0.y.max(b1.y);
        if b0.x > hx0 + 1.0 && b0.x < hx1 - 1.0 && a0.y > vy0 + 1.0 && a0.y < vy1 - 1.0 {
            crossings += 1;
        }
    } else if a_vert && b_horiz {
        let vx = a0.x;
        let vy0 = a0.y.min(a1.y);
        let vy1 = a0.y.max(a1.y);
        let hx0 = b0.x.min(b1.x);
        let hx1 = b0.x.max(b1.x);
        if vx > hx0 + 1.0 && vx < hx1 - 1.0 && b0.y > vy0 + 1.0 && b0.y < vy1 - 1.0 {
            crossings += 1;
        }
    } else if a_horiz && b_horiz {
        let dist = (a0.y - b0.y).abs();
        let overlap = a0.x.max(a1.x).min(b0.x.max(b1.x)) - a0.x.min(a1.x).max(b0.x.min(b1.x));
        if dist < 20.0 && overlap > 16.0 {
            close_parallel += 1;
        }
    } else if a_vert && b_vert {
        let dist = (a0.x - b0.x).abs();
        let overlap = a0.y.max(a1.y).min(b0.y.max(b1.y)) - a0.y.min(a1.y).max(b0.y.min(b1.y));
        if dist < 20.0 && overlap > 16.0 {
            close_parallel += 1;
        }
    }

    (crossings, close_parallel)
}

/// 统计两条折线之间的 `(十字交叉数, 平行贴近/重叠数)`（用于走廊轨道交换优化）。
fn count_polyline_pair_conflicts(pa: &[Point2D], pb: &[Point2D]) -> (usize, usize) {
    let mut crosses = 0usize;
    let mut parallels = 0usize;
    for wa in pa.windows(2) {
        for wb in pb.windows(2) {
            let (c, p) = segment_pair_crossing_and_parallel(wa[0], wa[1], wb[0], wb[1]);
            crosses += c;
            parallels += p;
        }
    }
    (crosses, parallels)
}

/// 统计候选折线与全局已布线段集合的 `(十字交叉数, 平行贴近数)`。
fn evaluate_routed_conflicts(
    pts: &[Point2D],
    routed_segments: &[(Point2D, Point2D)],
) -> (usize, usize) {
    let mut crosses = 0usize;
    let mut parallels = 0usize;
    for w in pts.windows(2) {
        if (w[0].x - w[1].x).abs() < 0.5 && (w[0].y - w[1].y).abs() < 0.5 {
            continue;
        }
        for &(rb0, rb1) in routed_segments {
            let (c, p) = segment_pair_crossing_and_parallel(w[0], w[1], rb0, rb1);
            crosses += c;
            parallels += p;
        }
    }
    (crosses, parallels)
}

/// 检查折线各线段是否沿源/目标矩形边框滑行贴边（不含垂直端口点本身）。
fn path_skims_endpoint_border(pts: &[Point2D], r: Rect) -> bool {
    let rx0 = r.0;
    let ry0 = r.1;
    let rx1 = r.0 + r.2;
    let ry1 = r.1 + r.3;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a.y - b.y).abs() < 1.0 {
            let on_top_or_bot = (a.y - ry0).abs() < 1.5 || (a.y - ry1).abs() < 1.5;
            if on_top_or_bot {
                let overlap_x = a.x.max(b.x).min(rx1) - a.x.min(b.x).max(rx0);
                if overlap_x > 2.0 {
                    return true;
                }
            }
        } else if (a.x - b.x).abs() < 1.0 {
            let on_left_or_right = (a.x - rx0).abs() < 1.5 || (a.x - rx1).abs() < 1.5;
            if on_left_or_right {
                let overlap_y = a.y.max(b.y).min(ry1) - a.y.min(b.y).max(ry0);
                if overlap_y > 2.0 {
                    return true;
                }
            }
        }
    }
    false
}

/// 增量感知多候选代价寻路：评估 2 点直连、3 点 L 形、4 点 Z 形、4 点 U 形外通道、6 点联合包络绕行，
/// 并对 ④/⑤ 外通道冲突段按 24.0px 步进自动外推，最终按代价公式择优。
fn compute_orthogonal_waypoints(
    edge: &EdgePresentation,
    src: Rect,
    tgt: Rect,
    plan: OrthoEdgePlan,
    all_rects: &[(String, Rect)],
    routed_segments: &[(Point2D, Point2D)],
    allow_alt_l_ports: bool,
) -> Vec<Point2D> {
    let sx = plan.sx;
    let sy = plan.sy;
    let tx = plan.tx;
    let ty = plan.ty;
    let detour_off = plan.track_idx as f64 * 24.0;
    const OBS_PAD: f64 = 16.0;

    let is_valid = |pts: &[Point2D], pad: f64| -> bool {
        collect_hit_obstacles(
            pts,
            all_rects,
            &edge.source_node_id,
            &edge.target_node_id,
            pad,
        )
        .is_empty()
            && !path_cuts_through_endpoint(pts, src)
            && !path_cuts_through_endpoint(pts, tgt)
            && !path_skims_endpoint_border(pts, src)
            && !path_skims_endpoint_border(pts, tgt)
    };

    let mut candidates: Vec<Vec<Point2D>> = Vec::new();

    // ① 2 点直连候选
    if (plan.vertical_clear && (sx - tx).abs() < 1.0)
        || (!plan.vertical_clear && (sy - ty).abs() < 1.0)
    {
        candidates.push(vec![Point2D { x: sx, y: sy }, Point2D { x: tx, y: ty }]);
    }

    // ② 3 点单折 L 形候选（先横后竖 & 先竖后横，及单边端口兼容的自然外角 L 形）
    candidates.push(vec![
        Point2D { x: sx, y: sy },
        Point2D { x: tx, y: sy },
        Point2D { x: tx, y: ty },
    ]);
    candidates.push(vec![
        Point2D { x: sx, y: sy },
        Point2D { x: sx, y: ty },
        Point2D { x: tx, y: ty },
    ]);
    if allow_alt_l_ports {
        let scx = src.0 + src.2 / 2.0;
        let scy = src.1 + src.3 / 2.0;
        let tcx = tgt.0 + tgt.2 / 2.0;
        let tcy = tgt.1 + tgt.3 / 2.0;
        let s_lr_x = if tcx >= scx { src.0 + src.2 } else { src.0 };
        let t_tb_y = if tcy >= scy { tgt.1 } else { tgt.1 + tgt.3 };
        candidates.push(vec![
            Point2D { x: s_lr_x, y: scy },
            Point2D { x: tcx, y: scy },
            Point2D { x: tcx, y: t_tb_y },
        ]);
        let s_tb_y = if tcy >= scy { src.1 + src.3 } else { src.1 };
        let t_lr_x = if tcx >= scx { tgt.0 } else { tgt.0 + tgt.2 };
        candidates.push(vec![
            Point2D { x: scx, y: s_tb_y },
            Point2D { x: scx, y: tcy },
            Point2D { x: t_lr_x, y: tcy },
        ]);
    }

    // ③ 4 点标准 Z 形候选（采用走廊分配后的 mid_coord）
    let z_pts = if plan.vertical_clear {
        vec![
            Point2D { x: sx, y: sy },
            Point2D { x: sx, y: plan.mid_coord },
            Point2D { x: tx, y: plan.mid_coord },
            Point2D { x: tx, y: ty },
        ]
    } else {
        vec![
            Point2D { x: sx, y: sy },
            Point2D { x: plan.mid_coord, y: sy },
            Point2D { x: plan.mid_coord, y: ty },
            Point2D { x: tx, y: ty },
        ]
    };
    let initial_hits = collect_hit_obstacles(
        &z_pts,
        all_rects,
        &edge.source_node_id,
        &edge.target_node_id,
        OBS_PAD,
    );
    candidates.push(z_pts);

    // 辅助闭包：对 ④/⑤ 类外绕轨道若与已布线段出现平行贴近 (<20px 且投影重叠 >16px)，按 24px 步进自动外推
    let push_out_outer_track = |base: Vec<Point2D>,
                                rail_pair: (usize, usize),
                                axis_is_x: bool,
                                step_sign: f64,
                                pad: f64,
                                out: &mut Vec<Vec<Point2D>>| {
        if is_valid(&base, pad) {
            out.push(base.clone());
        }
        let (_, init_par) = evaluate_routed_conflicts(
            &[base[rail_pair.0], base[rail_pair.1]],
            routed_segments,
        );
        let (_, full_par) = evaluate_routed_conflicts(&base, routed_segments);
        if init_par == 0 && full_par == 0 && is_valid(&base, pad) {
            return;
        }
        for step_i in 1..=16 {
            let mut shifted = base.clone();
            let delta = step_i as f64 * 24.0 * step_sign;
            if axis_is_x {
                shifted[rail_pair.0].x += delta;
                shifted[rail_pair.1].x += delta;
            } else {
                shifted[rail_pair.0].y += delta;
                shifted[rail_pair.1].y += delta;
            }
            if !is_valid(&shifted, pad) {
                continue;
            }
            let (_, rail_par) = evaluate_routed_conflicts(
                &[shifted[rail_pair.0], shifted[rail_pair.1]],
                routed_segments,
            );
            out.push(shifted);
            if rail_par == 0 {
                break;
            }
        }
    };

    if plan.vertical_clear {
        let down = (tgt.1 + tgt.3 / 2.0) >= (src.1 + src.3 / 2.0);
        let span_y = (ty - sy).abs();
        let lead = if span_y >= 48.0 {
            20.0
        } else {
            (span_y * 0.32).max(12.0)
        };
        let y1 = if down { sy + lead } else { sy - lead };
        let y2 = if down { ty - lead } else { ty + lead };

        // ⑤ 6 点多障碍物联合包络绕行（左/右）
        for go_left in [true, false] {
            let mut union_rects = initial_hits.clone();
            if union_rects.is_empty() {
                union_rects.push(src);
                union_rects.push(tgt);
            }
            for _ in 0..6 {
                let (u_min_x, u_max_x, _, _) = union_rects_bounds(&union_rects);
                let dx = if go_left {
                    u_min_x - 24.0 - detour_off
                } else {
                    u_max_x + 24.0 + detour_off
                };
                let pts = vec![
                    Point2D { x: sx, y: sy },
                    Point2D { x: sx, y: y1 },
                    Point2D { x: dx, y: y1 },
                    Point2D { x: dx, y: y2 },
                    Point2D { x: tx, y: y2 },
                    Point2D { x: tx, y: ty },
                ];
                let hits = collect_hit_obstacles(
                    &pts,
                    all_rects,
                    &edge.source_node_id,
                    &edge.target_node_id,
                    OBS_PAD,
                );
                if hits.is_empty() {
                    let sign = if go_left { -1.0 } else { 1.0 };
                    push_out_outer_track(pts, (2, 3), true, sign, OBS_PAD, &mut candidates);
                    break;
                }
                union_rects.extend(hits);
            }
        }

        // ④ 4 点同侧 U 形外通道（左/右）
        for go_left in [true, false] {
            let mut union_rects: Vec<Rect> = all_rects
                .iter()
                .filter(|(nid, r)| {
                    nid != &edge.source_node_id
                        && nid != &edge.target_node_id
                        && r.1 < sy.max(ty) + 24.0
                        && r.1 + r.3 > sy.min(ty) - 24.0
                })
                .map(|(_, r)| *r)
                .collect();
            union_rects.push(src);
            union_rects.push(tgt);
            let (u_min_x, u_max_x, _, _) = union_rects_bounds(&union_rects);
            let dx = if go_left {
                u_min_x - 36.0 - detour_off
            } else {
                u_max_x + 36.0 + detour_off
            };
            let s_side_x = if go_left { src.0 } else { src.0 + src.2 };
            let t_side_x = if go_left { tgt.0 } else { tgt.0 + tgt.2 };
            let sy_c = src.1 + src.3 / 2.0;
            let ty_c = tgt.1 + tgt.3 / 2.0;
            let pts = vec![
                Point2D { x: s_side_x, y: sy_c },
                Point2D { x: dx, y: sy_c },
                Point2D { x: dx, y: ty_c },
                Point2D { x: t_side_x, y: ty_c },
            ];
            let sign = if go_left { -1.0 } else { 1.0 };
            push_out_outer_track(pts, (1, 2), true, sign, OBS_PAD, &mut candidates);
        }
    } else {
        let right = (tgt.0 + tgt.2 / 2.0) >= (src.0 + src.2 / 2.0);
        let span_x = (tx - sx).abs();
        let lead = if span_x >= 48.0 {
            20.0
        } else {
            (span_x * 0.32).max(12.0)
        };
        let x1 = if right { sx + lead } else { sx - lead };
        let x2 = if right { tx - lead } else { tx + lead };

        // ⑤ 6 点多障碍物联合包络绕行（上/下）
        for go_top in [true, false] {
            let mut union_rects = initial_hits.clone();
            if union_rects.is_empty() {
                union_rects.push(src);
                union_rects.push(tgt);
            }
            for _ in 0..6 {
                let (_, _, u_min_y, u_max_y) = union_rects_bounds(&union_rects);
                let dy = if go_top {
                    u_min_y - 24.0 - detour_off
                } else {
                    u_max_y + 24.0 + detour_off
                };
                let pts = vec![
                    Point2D { x: sx, y: sy },
                    Point2D { x: x1, y: sy },
                    Point2D { x: x1, y: dy },
                    Point2D { x: x2, y: dy },
                    Point2D { x: x2, y: ty },
                    Point2D { x: tx, y: ty },
                ];
                let hits = collect_hit_obstacles(
                    &pts,
                    all_rects,
                    &edge.source_node_id,
                    &edge.target_node_id,
                    OBS_PAD,
                );
                if hits.is_empty() {
                    let sign = if go_top { -1.0 } else { 1.0 };
                    push_out_outer_track(pts, (2, 3), false, sign, OBS_PAD, &mut candidates);
                    break;
                }
                union_rects.extend(hits);
            }
        }

        // ④ 4 点同侧 U 形外通道（上/下）
        for go_top in [true, false] {
            let mut union_rects = initial_hits.clone();
            union_rects.push(src);
            union_rects.push(tgt);
            for _ in 0..6 {
                let (_, _, u_min_y, u_max_y) = union_rects_bounds(&union_rects);
                let dy = if go_top {
                    u_min_y - 36.0 - detour_off
                } else {
                    u_max_y + 36.0 + detour_off
                };
                let sy_u = if go_top { src.1 } else { src.1 + src.3 };
                let ty_u = if go_top { tgt.1 } else { tgt.1 + tgt.3 };
                let sx_u = src.0 + src.2 / 2.0;
                let tx_u = tgt.0 + tgt.2 / 2.0;
                let pts = vec![
                    Point2D { x: sx_u, y: sy_u },
                    Point2D { x: sx_u, y: dy },
                    Point2D { x: tx_u, y: dy },
                    Point2D { x: tx_u, y: ty_u },
                ];
                let hits = collect_hit_obstacles(
                    &pts,
                    all_rects,
                    &edge.source_node_id,
                    &edge.target_node_id,
                    OBS_PAD,
                );
                if hits.is_empty() {
                    let sign = if go_top { -1.0 } else { 1.0 };
                    push_out_outer_track(pts, (1, 2), false, sign, OBS_PAD, &mut candidates);
                    break;
                }
                union_rects.extend(hits);
            }
        }
    }

    let score_candidate = |pts: &[Point2D]| -> f64 {
        let (crossings, close_parallel) = evaluate_routed_conflicts(pts, routed_segments);
        let bends = pts.len().saturating_sub(2) as f64;
        let len = path_manhattan_len(pts);
        crossings as f64 * 2000.0 + close_parallel as f64 * 1200.0 + bends * 85.0 + len * 0.25
    };

    if let Some(best) = candidates
        .into_iter()
        .map(simplify_orthogonal_collinear)
        .filter(|pts| pts.len() >= 2 && is_valid(pts, OBS_PAD))
        .min_by(|a, b| score_candidate(a).total_cmp(&score_candidate(b)))
    {
        return best;
    }

    // 极端 pinned 重叠兜底：按实体边界外框（pad = 2.0）沿全图外围安全通道绕行，并同样应用外轨推开与代价择优
    let all_only: Vec<Rect> = all_rects.iter().map(|(_, r)| *r).collect();
    if !all_only.is_empty() {
        let (g_min_x, g_max_x, g_min_y, g_max_y) = union_rects_bounds(&all_only);
        let mut fallback_candidates: Vec<Vec<Point2D>> = Vec::new();
        let raw_fallbacks = [
            (
                vec![
                    Point2D { x: src.0, y: src.1 + src.3 / 2.0 },
                    Point2D { x: g_min_x - 36.0 - detour_off, y: src.1 + src.3 / 2.0 },
                    Point2D { x: g_min_x - 36.0 - detour_off, y: tgt.1 + tgt.3 / 2.0 },
                    Point2D { x: tgt.0, y: tgt.1 + tgt.3 / 2.0 },
                ],
                true,
                -1.0,
            ),
            (
                vec![
                    Point2D { x: src.0 + src.2, y: src.1 + src.3 / 2.0 },
                    Point2D { x: g_max_x + 36.0 + detour_off, y: src.1 + src.3 / 2.0 },
                    Point2D { x: g_max_x + 36.0 + detour_off, y: tgt.1 + tgt.3 / 2.0 },
                    Point2D { x: tgt.0 + tgt.2, y: tgt.1 + tgt.3 / 2.0 },
                ],
                true,
                1.0,
            ),
            (
                vec![
                    Point2D { x: src.0 + src.2 / 2.0, y: src.1 },
                    Point2D { x: src.0 + src.2 / 2.0, y: g_min_y - 36.0 - detour_off },
                    Point2D { x: tgt.0 + tgt.2 / 2.0, y: g_min_y - 36.0 - detour_off },
                    Point2D { x: tgt.0 + tgt.2 / 2.0, y: tgt.1 },
                ],
                false,
                -1.0,
            ),
            (
                vec![
                    Point2D { x: src.0 + src.2 / 2.0, y: src.1 + src.3 },
                    Point2D { x: src.0 + src.2 / 2.0, y: g_max_y + 36.0 + detour_off },
                    Point2D { x: tgt.0 + tgt.2 / 2.0, y: g_max_y + 36.0 + detour_off },
                    Point2D { x: tgt.0 + tgt.2 / 2.0, y: tgt.1 + tgt.3 },
                ],
                false,
                1.0,
            ),
        ];
        for (pts, axis_x, sign) in raw_fallbacks {
            push_out_outer_track(pts, (1, 2), axis_x, sign, 2.0, &mut fallback_candidates);
        }
        if let Some(best) = fallback_candidates
            .into_iter()
            .map(simplify_orthogonal_collinear)
            .filter(|pts| pts.len() >= 2 && is_valid(pts, 2.0))
            .min_by(|a, b| score_candidate(a).total_cmp(&score_candidate(b)))
        {
            return best;
        }
    }

    simplify_orthogonal_collinear(if plan.vertical_clear {
        vec![
            Point2D { x: sx, y: sy },
            Point2D { x: sx, y: plan.mid_coord },
            Point2D { x: tx, y: plan.mid_coord },
            Point2D { x: tx, y: ty },
        ]
    } else {
        vec![
            Point2D { x: sx, y: sy },
            Point2D { x: plan.mid_coord, y: sy },
            Point2D { x: plan.mid_coord, y: ty },
            Point2D { x: tx, y: ty },
        ]
    })
}

/// 图表确定性几何审计体检结果（供静态规则门禁与自动布局自测调用）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiagramGeometryAudit {
    /// 非容器且不互为父子的图元矩形真实重叠数（容差 `> 4.0px`）。
    pub node_overlaps: usize,
    /// 非自环且已有 2+ 点折线穿过非端点非容器节点内芯数量。
    pub edge_node_pierces: usize,
    /// 非自环、非时序、非时间波形图的边线段严格真交叉数量。
    pub edge_crossings: usize,
    /// 同方向平行线段间距 `< 12.0px` 且重叠长度 `> 20.0px` 的数量。
    pub close_parallel_segments: usize,
    /// 非容器、非纯注释节点数量。
    pub core_node_count: usize,
    /// 图表边总数。
    pub edge_count: usize,
}

/// 判断两条二维线段是否在严格内点处产生真交叉（距离各自端点均 `> 1.0px`）。
fn segments_strictly_intersect(a0: Point2D, a1: Point2D, b0: Point2D, b1: Point2D) -> bool {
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

/// 判断两条平行线段是否间距 `< 12.0px` 且投影重叠长度 `> 20.0px`。
fn segments_close_parallel(a0: Point2D, a1: Point2D, b0: Point2D, b1: Point2D) -> bool {
    let d1x = a1.x - a0.x;
    let d1y = a1.y - a0.y;
    let d2x = b1.x - b0.x;
    let d2y = b1.y - b0.y;
    let len_a = (d1x * d1x + d1y * d1y).sqrt();
    let len_b = (d2x * d2x + d2y * d2y).sqrt();
    if len_a <= 20.0 || len_b <= 20.0 {
        return false;
    }
    let ua = (d1x / len_a, d1y / len_a);
    let ub = (d2x / len_b, d2y / len_b);
    let dot = (ua.0 * ub.0 + ua.1 * ub.1).abs();
    if dot < 0.999 {
        return false;
    }
    let perp0 = ((b0.x - a0.x) * (-ua.1) + (b0.y - a0.y) * ua.0).abs();
    let perp1 = ((b1.x - a0.x) * (-ua.1) + (b1.y - a0.y) * ua.0).abs();
    if perp0.max(perp1) >= 12.0 {
        return false;
    }
    let pb0 = (b0.x - a0.x) * ua.0 + (b0.y - a0.y) * ua.1;
    let pb1 = (b1.x - a0.x) * ua.0 + (b1.y - a0.y) * ua.1;
    let overlap = len_a.min(pb0.max(pb1)) - 0.0_f64.max(pb0.min(pb1));
    overlap > 20.0
}

/// 对图表执行确定性几何审计体检，返回重叠、穿芯、交叉与贴面冲突统计。
pub fn audit_diagram_geometry(
    diag: &DiagramDocument,
    elements: &BTreeMap<String, SemanticElement>,
) -> DiagramGeometryAudit {
    let parent_ids: BTreeSet<&str> = diag
        .nodes
        .iter()
        .filter_map(|n| n.parent_node_id.as_deref())
        .collect();

    let mut is_container = Vec::with_capacity(diag.nodes.len());
    let mut is_timing_track = Vec::with_capacity(diag.nodes.len());
    let mut core_node_count = 0usize;

    for n in &diag.nodes {
        let el = n.element_id.as_deref().and_then(|id| elements.get(id));
        let kind = resolve_node_kind(el, n);
        let container = is_container_node(el, n)
            || is_combined_fragment(el, n)
            || parent_ids.contains(n.id.as_str());
        let timing_track = diag.kind == DiagramKind::Timing
            && matches!(kind, Some(SemanticKind::Lifeline | SemanticKind::Actor));
        let note_or_text = matches!(kind, Some(SemanticKind::Note | SemanticKind::Text));
        if !container && !note_or_text {
            core_node_count += 1;
        }
        is_container.push(container);
        is_timing_track.push(timing_track);
    }

    // 1. 节点真实重叠数（非容器、不互为父子、宽高重叠均 > 4.0px）
    let mut node_overlaps = 0usize;
    for i in 0..diag.nodes.len() {
        if is_container[i] {
            continue;
        }
        let a = &diag.nodes[i];
        for j in (i + 1)..diag.nodes.len() {
            if is_container[j] {
                continue;
            }
            let b = &diag.nodes[j];
            if a.parent_node_id.as_deref() == Some(b.id.as_str())
                || b.parent_node_id.as_deref() == Some(a.id.as_str())
            {
                continue;
            }
            let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
            let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
            if ox > 4.0 && oy > 4.0 {
                node_overlaps += 1;
            }
        }
    }

    let node_rects: BTreeMap<&str, Rect> = diag
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), (n.x, n.y, n.w, n.h)))
        .collect();

    // 2. 非自环且已有 2+ 点折线穿过非端点非容器节点内芯数量
    let mut edge_node_pierces = 0usize;
    for edge in &diag.edges {
        if edge.source_node_id == edge.target_node_id || edge.waypoints.len() < 2 {
            continue;
        }
        for (idx, n) in diag.nodes.iter().enumerate() {
            if is_container[idx]
                || is_timing_track[idx]
                || n.id == edge.source_node_id
                || n.id == edge.target_node_id
            {
                continue;
            }
            let r: Rect = (n.x, n.y, n.w, n.h);
            if edge
                .waypoints
                .windows(2)
                .any(|w| segment_hits_rect_any_angle(w[0], w[1], r, -2.0))
            {
                edge_node_pierces += 1;
            }
        }
    }

    // 3. 边线段严格真交叉 & 同方向近距平行重叠线段检查
    let is_seq_or_timing = matches!(diag.kind, DiagramKind::Sequence | DiagramKind::Timing);
    let mut edge_polylines: Vec<Vec<Point2D>> = Vec::new();
    for edge in &diag.edges {
        if edge.source_node_id == edge.target_node_id {
            continue;
        }
        if edge.waypoints.len() >= 2 {
            edge_polylines.push(edge.waypoints.clone());
        } else if !is_seq_or_timing {
            if let (Some(&sr), Some(&tr)) = (
                node_rects.get(edge.source_node_id.as_str()),
                node_rects.get(edge.target_node_id.as_str()),
            ) {
                edge_polylines.push(vec![
                    Point2D {
                        x: sr.0 + sr.2 / 2.0,
                        y: sr.1 + sr.3 / 2.0,
                    },
                    Point2D {
                        x: tr.0 + tr.2 / 2.0,
                        y: tr.1 + tr.3 / 2.0,
                    },
                ]);
            }
        }
    }

    let mut edge_crossings = 0usize;
    let mut close_parallel_segments = 0usize;
    for i in 0..edge_polylines.len() {
        for j in (i + 1)..edge_polylines.len() {
            for wa in edge_polylines[i].windows(2) {
                for wb in edge_polylines[j].windows(2) {
                    if !is_seq_or_timing && segments_strictly_intersect(wa[0], wa[1], wb[0], wb[1])
                    {
                        edge_crossings += 1;
                    }
                    if segments_close_parallel(wa[0], wa[1], wb[0], wb[1]) {
                        close_parallel_segments += 1;
                    }
                }
            }
        }
    }

    DiagramGeometryAudit {
        node_overlaps,
        edge_node_pierces,
        edge_crossings,
        close_parallel_segments,
        core_node_count,
        edge_count: diag.edges.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astahrust_model::{ColumnDef, DiagramLevel};

    fn mk_edge(id: &str, kind: RelationKind, src: &str, tgt: &str, label: &str) -> EdgePresentation {
        EdgePresentation {
            id: id.to_string(),
            relation_id: None,
            kind,
            source_node_id: src.to_string(),
            target_node_id: tgt.to_string(),
            label: label.to_string(),
            style: EdgeRouteStyle::Orthogonal,
            waypoints: Vec::new(),
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: None,
            target_handle: None,
        }
    }

    fn mk_pinned(id: &str, eid: &str, nt: &str, x: f64, y: f64, w: f64, h: f64) -> NodePresentation {
        let mut n = NodePresentation::for_element(id, eid, nt, x, y);
        n.w = w;
        n.h = h;
        n.pinned = true;
        n
    }

    #[test]
    fn parallel_bidirectional_orthogonal_direct_lanes() {
        let mut elements = BTreeMap::new();
        for (id, name) in [("a", "A"), ("b", "B"), ("c", "C"), ("d", "D")] {
            elements.insert(id.to_string(), SemanticElement::minimal(id, SemanticKind::Class, name));
        }

        // 1. 水平并排：高度重叠 80px >= 28px，两条双向边应生成 2 点纯水平直连且间距 26px
        let mut diag_h = DiagramDocument::empty("dh", DiagramKind::Class, "HorizLanes", DiagramLevel::L1);
        diag_h.nodes = vec![
            mk_pinned("na", "a", "class", 60.0, 100.0, 160.0, 80.0),
            mk_pinned("nb", "b", "class", 380.0, 100.0, 160.0, 80.0),
        ];
        diag_h.edges = vec![
            mk_edge("e1", RelationKind::Association, "na", "nb", "req"),
            mk_edge("e2", RelationKind::Association, "nb", "na", "ack"),
        ];
        route_orthogonal_edges(&mut diag_h, &elements);

        assert_eq!(diag_h.edges[0].waypoints.len(), 2);
        assert_eq!(diag_h.edges[1].waypoints.len(), 2);
        assert!((diag_h.edges[0].waypoints[0].y - diag_h.edges[0].waypoints[1].y).abs() < 1e-6);
        assert!((diag_h.edges[1].waypoints[0].y - diag_h.edges[1].waypoints[1].y).abs() < 1e-6);
        let gap_y = (diag_h.edges[0].waypoints[0].y - diag_h.edges[1].waypoints[0].y).abs();
        assert!((gap_y - 26.0).abs() < 1e-3, "水平双向车道应相距 26.0px，实际={gap_y}");

        // 2. 垂直上下对正：宽度重叠 160px >= 28px，两条双向边应生成 2 点纯垂直直连且间距 32px
        let mut diag_v = DiagramDocument::empty("dv", DiagramKind::Class, "VertLanes", DiagramLevel::L1);
        diag_v.nodes = vec![
            mk_pinned("nc", "c", "class", 100.0, 60.0, 160.0, 80.0),
            mk_pinned("nd", "d", "class", 100.0, 260.0, 160.0, 80.0),
        ];
        diag_v.edges = vec![
            mk_edge("e3", RelationKind::Association, "nc", "nd", "down"),
            mk_edge("e4", RelationKind::Association, "nd", "nc", "up"),
        ];
        route_orthogonal_edges(&mut diag_v, &elements);

        assert_eq!(diag_v.edges[0].waypoints.len(), 2);
        assert_eq!(diag_v.edges[1].waypoints.len(), 2);
        assert!((diag_v.edges[0].waypoints[0].x - diag_v.edges[0].waypoints[1].x).abs() < 1e-6);
        assert!((diag_v.edges[1].waypoints[0].x - diag_v.edges[1].waypoints[1].x).abs() < 1e-6);
        let gap_x = (diag_v.edges[0].waypoints[0].x - diag_v.edges[1].waypoints[0].x).abs();
        assert!((gap_x - 32.0).abs() < 1e-3, "垂直双向车道应相距 32.0px，实际={gap_x}");
    }

    #[test]
    fn corridor_track_permutation_eliminates_twisting() {
        let mut elements = BTreeMap::new();
        for i in 1..=6 {
            elements.insert(
                format!("e{i}"),
                SemanticElement::minimal(format!("e{i}"), SemanticKind::Class, format!("C{i}")),
            );
        }
        let mut diag = DiagramDocument::empty("dc", DiagramKind::Class, "NoTwist", DiagramLevel::L1);
        diag.nodes = vec![
            mk_pinned("t1", "e1", "class", 60.0, 60.0, 140.0, 70.0),
            mk_pinned("t2", "e2", "class", 260.0, 60.0, 140.0, 70.0),
            mk_pinned("t3", "e3", "class", 460.0, 60.0, 140.0, 70.0),
            mk_pinned("b1", "e4", "class", 60.0, 260.0, 140.0, 70.0),
            mk_pinned("b2", "e5", "class", 260.0, 260.0, 140.0, 70.0),
            mk_pinned("b3", "e6", "class", 460.0, 260.0, 140.0, 70.0),
        ];
        // t1->b2 与 t2->b3 投影重叠且在无局部交换时若分配反序轨道会出现十字交叉
        diag.edges = vec![
            mk_edge("ed1", RelationKind::Association, "t1", "b2", "A"),
            mk_edge("ed2", RelationKind::Association, "t2", "b3", "B"),
        ];
        route_orthogonal_edges(&mut diag, &elements);

        let w0 = &diag.edges[0].waypoints;
        let w1 = &diag.edges[1].waypoints;
        assert_eq!(w0.len(), 4);
        assert_eq!(w1.len(), 4);
        assert!((w0[1].y - w1[1].y).abs() >= 23.9, "轨道间距应 >= 24px: {}, {}", w0[1].y, w1[1].y);
        let (crosses, overlaps) = count_polyline_pair_conflicts(w0, w1);
        assert_eq!(crosses, 0, "局部交换后同走廊同向边不应发生自交: w0={w0:?}, w1={w1:?}");
        assert_eq!(overlaps, 0);
    }

    #[test]
    fn incremental_outer_detour_pushes_parallel_rails_apart() {
        let mut elements = BTreeMap::new();
        for (id, name) in [
            ("a1", "Top1"),
            ("a2", "Top2"),
            ("obs", "BigBlocker"),
            ("b1", "Bot1"),
            ("b2", "Bot2"),
        ] {
            elements.insert(id.to_string(), SemanticElement::minimal(id, SemanticKind::Class, name));
        }

        let mut diag = DiagramDocument::empty("do", DiagramKind::Class, "OuterPush", DiagramLevel::L1);
        diag.nodes = vec![
            mk_pinned("na1", "a1", "class", 200.0, 60.0, 140.0, 60.0),
            mk_pinned("na2", "a2", "class", 380.0, 60.0, 140.0, 60.0),
            // 宽障碍块横跨中间区域，迫使两条边均须从外侧包络绕行
            mk_pinned("nobs", "obs", "class", 120.0, 200.0, 480.0, 100.0),
            mk_pinned("nb1", "b1", "class", 200.0, 380.0, 140.0, 60.0),
            mk_pinned("nb2", "b2", "class", 380.0, 380.0, 140.0, 60.0),
        ];
        diag.edges = vec![
            mk_edge("e1", RelationKind::Association, "na1", "nb1", "L1"),
            mk_edge("e2", RelationKind::Association, "na2", "nb2", "L2"),
        ];
        route_orthogonal_edges(&mut diag, &elements);

        let pts1 = &diag.edges[0].waypoints;
        let pts2 = &diag.edges[1].waypoints;
        assert!(pts1.len() >= 4 && pts2.len() >= 4);
        let (_, close_parallel) = count_polyline_pair_conflicts(pts1, pts2);
        assert_eq!(
            close_parallel, 0,
            "多外框绕行轨道应以 24px 推开而不互相压线: pts1={pts1:?}, pts2={pts2:?}"
        );
    }

    #[test]
    fn mindmap_direct_two_point_anchors() {
        let mut doc = ProjectDocument::new("p_mm", "MindMapTest", "");
        doc.elements
            .insert("r".into(), SemanticElement::minimal("r", SemanticKind::MindTopic, "核心中心"));
        for i in 1..=6 {
            doc.elements.insert(
                format!("b{i}"),
                SemanticElement::minimal(format!("b{i}"), SemanticKind::MindTopic, format!("分支{i}")),
            );
        }
        let mut diag = DiagramDocument::empty("d_mm", DiagramKind::MindMap, "MM", DiagramLevel::L0);
        diag.nodes.push(NodePresentation::for_element("nr", "r", "mind_topic", 0.0, 0.0));
        for i in 1..=6 {
            diag.nodes.push(NodePresentation::for_element(
                format!("nb{i}"),
                format!("b{i}"),
                "mind_topic",
                0.0,
                0.0,
            ));
            diag.edges.push(mk_edge(
                &format!("em{i}"),
                RelationKind::Association,
                "nr",
                &format!("nb{i}"),
                "",
            ));
        }
        doc.diagrams.insert("d_mm".into(), diag);
        auto_layout_diagram(&mut doc, "d_mm", false).unwrap();

        let d = &doc.diagrams["d_mm"];
        let root = &d.nodes[0];
        let mut has_left = false;
        let mut has_right = false;
        for (i, edge) in d.edges.iter().enumerate() {
            assert_eq!(edge.waypoints.len(), 2, "脑图父子树边应只含 2 个精确锚点");
            let child = &d.nodes[i + 1];
            let p0 = edge.waypoints[0];
            let p1 = edge.waypoints[1];
            if child.x > root.x + root.w / 2.0 {
                has_right = true;
                assert!((p0.x - (root.x + root.w)).abs() < 1e-3);
                assert!((p0.y - (root.y + root.h / 2.0)).abs() < 1e-3);
                assert!((p1.x - child.x).abs() < 1e-3);
                assert!((p1.y - (child.y + child.h / 2.0)).abs() < 1e-3);
            } else {
                has_left = true;
                assert!((p0.x - root.x).abs() < 1e-3);
                assert!((p0.y - (root.y + root.h / 2.0)).abs() < 1e-3);
                assert!((p1.x - (child.x + child.w)).abs() < 1e-3);
                assert!((p1.y - (child.y + child.h / 2.0)).abs() < 1e-3);
            }
        }
        assert!(has_left && has_right, "6 分支脑图应左右平衡展开");
    }

    #[test]
    fn star_er_four_quadrant_radial_layout() {
        let mut doc = ProjectDocument::new("p_star", "StarER", "");
        let mk_tbl = |id: &str, name: &str| {
            let mut el = SemanticElement::minimal(id, SemanticKind::Table, name);
            el.columns.push(ColumnDef {
                name: "id".into(),
                logical_name: None,
                data_type: "BIGINT".into(),
                pk: true,
                fk: false,
                not_null: true,
                unique: true,
                default_value: None,
            });
            el
        };
        doc.elements.insert("hub".into(), mk_tbl("hub", "orders"));
        for i in 1..=6 {
            doc.elements.insert(format!("s{i}"), mk_tbl(&format!("s{i}"), &format!("dim_{i}")));
        }
        let mut diag =
            DiagramDocument::empty("d_star", DiagramKind::EntityRelationship, "Star", DiagramLevel::L2);
        diag.nodes.push(NodePresentation::for_element("nhub", "hub", "table", 0.0, 0.0));
        for i in 1..=6 {
            diag.nodes.push(NodePresentation::for_element(
                format!("ns{i}"),
                format!("s{i}"),
                "table",
                0.0,
                0.0,
            ));
            diag.edges.push(mk_edge(
                &format!("es{i}"),
                RelationKind::ErNonIdentifying,
                &format!("ns{i}"),
                "nhub",
                &format!("rel_{i}"),
            ));
        }
        doc.diagrams.insert("d_star".into(), diag);
        auto_layout_diagram(&mut doc, "d_star", false).unwrap();

        let d = &doc.diagrams["d_star"];
        for i in 0..d.nodes.len() {
            for j in (i + 1)..d.nodes.len() {
                assert!(!rects_overlap(
                    (d.nodes[i].x, d.nodes[i].y, d.nodes[i].w, d.nodes[i].h),
                    (d.nodes[j].x, d.nodes[j].y, d.nodes[j].w, d.nodes[j].h),
                    1.0,
                ));
            }
        }
        let hub = &d.nodes[0];
        let hub_cx = hub.x + hub.w / 2.0;
        let hub_cy = hub.y + hub.h / 2.0;
        let has_top = d.nodes[1..].iter().any(|n| n.y + n.h < hub.y);
        let has_bot = d.nodes[1..].iter().any(|n| n.y > hub.y + hub.h);
        let has_left = d.nodes[1..].iter().any(|n| n.x + n.w < hub.x);
        let has_right = d.nodes[1..].iter().any(|n| n.x > hub.x + hub.w);
        assert!(has_top && has_bot && has_left && has_right, "星型 ER 应覆盖上下左右四象限: hub=({hub_cx}, {hub_cy})");
    }

    #[test]
    fn dfd_l0_four_way_and_multi_process_barycenter() {
        // 1. L0 Context DFD（P0 + 5 外部实体，左右双向直连）
        let mut doc_l0 = ProjectDocument::new("p_dfd0", "DfdL0", "");
        doc_l0
            .elements
            .insert("p0".into(), SemanticElement::minimal("p0", SemanticKind::Process, "核心系统"));
        for i in 1..=5 {
            doc_l0.elements.insert(
                format!("ex{i}"),
                SemanticElement::minimal(format!("ex{i}"), SemanticKind::ExternalEntity, format!("实体{i}")),
            );
        }
        let mut d0 = DiagramDocument::empty("d0", DiagramKind::DataFlow, "L0", DiagramLevel::L0);
        d0.nodes.push(NodePresentation::for_element("np0", "p0", "process", 0.0, 0.0));
        for i in 1..=5 {
            d0.nodes.push(NodePresentation::for_element(
                format!("nex{i}"),
                format!("ex{i}"),
                "external_entity",
                0.0,
                0.0,
            ));
            d0.edges.push(mk_edge(
                &format!("f_in_{i}"),
                RelationKind::DataFlow,
                &format!("nex{i}"),
                "np0",
                &format!("输入{i}"),
            ));
            d0.edges.push(mk_edge(
                &format!("f_out_{i}"),
                RelationKind::DataFlow,
                "np0",
                &format!("nex{i}"),
                &format!("输出{i}"),
            ));
        }
        doc_l0.diagrams.insert("d0".into(), d0);
        auto_layout_diagram(&mut doc_l0, "d0", false).unwrap();

        let l0 = &doc_l0.diagrams["d0"];
        let p0 = &l0.nodes[0];
        assert!(p0.w >= 240.0 && p0.h >= 140.0, "L0 P0 最小尺寸应 >= 240x140");
        // 前 4 个左右分布的实体应走纯水平 2 点平行直连
        for i in 0..8 {
            assert_eq!(l0.edges[i].waypoints.len(), 2, "L0 双向数据流应为 2 点直线");
            assert!(
                (l0.edges[i].waypoints[0].y - l0.edges[i].waypoints[1].y).abs() < 1e-6,
                "左右外部实体应与 P0 纯水平直连"
            );
        }

        // 2. 多加工 DFD 双向重心扫描排序（故意构造交叉输入序）
        let mut doc_l1 = ProjectDocument::new("p_dfd1", "DfdL1", "");
        for i in 0..2 {
            doc_l1.elements.insert(
                format!("e{i}"),
                SemanticElement::minimal(format!("e{i}"), SemanticKind::ExternalEntity, format!("Ext{i}")),
            );
            doc_l1.elements.insert(
                format!("p{i}"),
                SemanticElement::minimal(format!("p{i}"), SemanticKind::Process, format!("Proc{i}")),
            );
            doc_l1.elements.insert(
                format!("s{i}"),
                SemanticElement::minimal(format!("s{i}"), SemanticKind::DataStore, format!("Store{i}")),
            );
        }
        let mut d1 = DiagramDocument::empty("d1", DiagramKind::DataFlow, "L1", DiagramLevel::L1);
        d1.nodes = vec![
            NodePresentation::for_element("ne0", "e0", "external_entity", 0.0, 0.0),
            NodePresentation::for_element("ne1", "e1", "external_entity", 0.0, 0.0),
            NodePresentation::for_element("np0", "p0", "process", 0.0, 0.0),
            NodePresentation::for_element("np1", "p1", "process", 0.0, 0.0),
            NodePresentation::for_element("ns0", "s0", "data_store", 0.0, 0.0),
            NodePresentation::for_element("ns1", "s1", "data_store", 0.0, 0.0),
        ];
        // 交叉连线：ne0 -> np1 -> ns1, ne1 -> np0 -> ns0
        d1.edges = vec![
            mk_edge("d_a", RelationKind::DataFlow, "ne0", "np1", "f1"),
            mk_edge("d_b", RelationKind::DataFlow, "np1", "ns1", "f2"),
            mk_edge("d_c", RelationKind::DataFlow, "ne1", "np0", "f3"),
            mk_edge("d_d", RelationKind::DataFlow, "np0", "ns0", "f4"),
        ];
        doc_l1.diagrams.insert("d1".into(), d1);
        auto_layout_diagram(&mut doc_l1, "d1", false).unwrap();

        let l1 = &doc_l1.diagrams["d1"];
        // ne0 与 np1、ns1 应同侧对齐（都在同一 Y 高度附近，不再交叉）
        let y_ne0 = l1.nodes[0].y;
        let y_ne1 = l1.nodes[1].y;
        let y_np0 = l1.nodes[2].y;
        let y_np1 = l1.nodes[3].y;
        let y_ns0 = l1.nodes[4].y;
        let y_ns1 = l1.nodes[5].y;
        assert!((y_ne0 < y_ne1) == (y_np1 < y_np0));
        assert!((y_np1 < y_np0) == (y_ns1 < y_ns0));
        assert!(l1.nodes[2].x - (l1.nodes[0].x + l1.nodes[0].w) >= 379.0);
    }

    #[test]
    fn use_case_barycenter_and_zero_ellipse_piercing() {
        let mut doc = ProjectDocument::new("p_uc_x", "UseCaseNoPierce", "");
        doc.elements.insert(
            "bnd".into(),
            SemanticElement::minimal("bnd", SemanticKind::SystemBoundary, "交易域"),
        );
        doc.elements
            .insert("al".into(), SemanticElement::minimal("al", SemanticKind::Actor, "买家"));
        doc.elements.insert(
            "ar".into(),
            SemanticElement::minimal("ar", SemanticKind::Actor, "外部支付网关"),
        );
        for i in 1..=3 {
            doc.elements.insert(
                format!("uc{i}"),
                SemanticElement::minimal(format!("uc{i}"), SemanticKind::UseCase, format!("主用例{i}")),
            );
        }
        doc.elements.insert(
            "sub1".into(),
            SemanticElement::minimal("sub1", SemanticKind::UseCase, "风控拦截子用例"),
        );

        let mut diag = DiagramDocument::empty("duc", DiagramKind::UseCase, "UC", DiagramLevel::L0);
        diag.nodes.push(NodePresentation::for_element("nbnd", "bnd", "system_boundary", 0.0, 0.0));
        diag.nodes.push(NodePresentation::for_element("nal", "al", "actor", 0.0, 0.0));
        diag.nodes.push(NodePresentation::for_element("nar", "ar", "actor", 0.0, 0.0));
        for i in 1..=3 {
            let mut u = NodePresentation::for_element(format!("nuc{i}"), format!("uc{i}"), "use_case", 0.0, 0.0);
            u.parent_node_id = Some("nbnd".into());
            diag.nodes.push(u);
        }
        let mut sub = NodePresentation::for_element("nsub", "sub1", "use_case", 0.0, 0.0);
        sub.parent_node_id = Some("nbnd".into());
        diag.nodes.push(sub);

        diag.edges = vec![
            mk_edge("e1", RelationKind::Association, "nal", "nuc1", ""),
            mk_edge("e2", RelationKind::Association, "nar", "nuc2", ""),
            mk_edge("e3", RelationKind::Association, "nal", "nuc3", ""),
            mk_edge("e4", RelationKind::Include, "nuc2", "nsub", ""),
        ];
        doc.diagrams.insert("duc".into(), diag);
        auto_layout_diagram(&mut doc, "duc", false).unwrap();

        let d = &doc.diagrams["duc"];
        // 主用例 nuc1..nuc3 强制单列（X 中心一致）
        let cxs: Vec<f64> = d.nodes[3..6].iter().map(|n| n.x + n.w / 2.0).collect();
        assert!((cxs[0] - cxs[1]).abs() < 1.0 && (cxs[1] - cxs[2]).abs() < 1.0);

        // 检查子用例椭圆不被任何 Actor <-> MainUseCase 直线穿过
        let sub_node = &d.nodes[6];
        let sub_rect = (sub_node.x, sub_node.y, sub_node.w, sub_node.h);
        for (a_idx, uc_idx) in [(1usize, 3usize), (2, 4), (1, 5)] {
            let na = &d.nodes[a_idx];
            let nu = &d.nodes[uc_idx];
            let p0 = Point2D { x: na.x + na.w / 2.0, y: na.y + na.h / 2.0 };
            let p1 = Point2D { x: nu.x + nu.w / 2.0, y: nu.y + nu.h / 2.0 };
            assert!(
                !segment_hits_rect_any_angle(p0, p1, sub_rect, 2.0),
                "Actor<->UseCase 直线不应穿透子用例椭圆"
            );
        }
    }

    #[test]
    fn guard_chain_flowchart_five_gates_symmetric_zero_conflicts() {
        let mut doc = ProjectDocument::new("p_guard", "GuardChainFlow", "");
        doc.elements.insert(
            "init".into(),
            SemanticElement::minimal("init", SemanticKind::InitialNode, "开始"),
        );
        doc.elements.insert(
            "fin".into(),
            SemanticElement::minimal("fin", SemanticKind::FinalNode, "结束"),
        );
        doc.elements.insert(
            "pass_act".into(),
            SemanticElement::minimal("pass_act", SemanticKind::Action, "创建并提交核心订单"),
        );

        let gate_titles = [
            "是否已完成实名认证？",
            "账户状态是否正常未冻结？",
            "风控反欺诈评分是否达标？",
            "可用余额与信用额度是否充足？",
            "并发限流令牌校验是否通过？",
        ];
        let reject_titles = [
            "引导跳转实名认证页",
            "返回账户冻结拦截提示",
            "触发风控阻断并告警",
            "提示余额不足引导充值",
            "返回限流降级请稍后重试",
        ];

        for i in 0..5 {
            doc.elements.insert(
                format!("d{i}"),
                SemanticElement::minimal(format!("d{i}"), SemanticKind::Decision, gate_titles[i]),
            );
            doc.elements.insert(
                format!("r{i}"),
                SemanticElement::minimal(format!("r{i}"), SemanticKind::Action, reject_titles[i]),
            );
        }

        let mut diag =
            DiagramDocument::empty("d_guard", DiagramKind::Flowchart, "5重门禁", DiagramLevel::L1);
        // 故意错乱初始坐标
        diag.nodes
            .push(NodePresentation::for_element("n_init", "init", "initial_node", 300.0, 10.0));
        diag.nodes
            .push(NodePresentation::for_element("n_fin", "fin", "final_node", 10.0, 20.0));
        diag.nodes
            .push(NodePresentation::for_element("n_pass", "pass_act", "action", 500.0, 50.0));
        for i in 0..5 {
            diag.nodes.push(NodePresentation::for_element(
                format!("nd{i}"),
                format!("d{i}"),
                "decision",
                (i as f64) * 50.0,
                (i as f64) * 30.0,
            ));
            diag.nodes.push(NodePresentation::for_element(
                format!("nr{i}"),
                format!("r{i}"),
                "action",
                20.0,
                20.0,
            ));
        }

        diag.edges
            .push(mk_edge("e_init", RelationKind::ControlFlow, "n_init", "nd0", ""));
        for i in 0..4 {
            diag.edges.push(mk_edge(
                &format!("e_spine_{i}"),
                RelationKind::ControlFlow,
                &format!("nd{i}"),
                &format!("nd{}", i + 1),
                "是",
            ));
        }
        diag.edges.push(mk_edge(
            "e_pass",
            RelationKind::ControlFlow,
            "nd4",
            "n_pass",
            "放行",
        ));
        diag.edges.push(mk_edge(
            "e_pass_fin",
            RelationKind::ControlFlow,
            "n_pass",
            "n_fin",
            "",
        ));
        for i in 0..5 {
            diag.edges.push(mk_edge(
                &format!("e_rej_{i}"),
                RelationKind::ControlFlow,
                &format!("nd{i}"),
                &format!("nr{i}"),
                "否",
            ));
            diag.edges.push(mk_edge(
                &format!("e_fin_{i}"),
                RelationKind::ControlFlow,
                &format!("nr{i}"),
                "n_fin",
                "",
            ));
        }

        doc.diagrams.insert("d_guard".into(), diag);
        auto_layout_diagram(&mut doc, "d_guard", false).unwrap();

        let d = &doc.diagrams["d_guard"];
        let audit = audit_diagram_geometry(d, &doc.elements);
        assert_eq!(audit.node_overlaps, 0, "卫语句流程图不应有节点重叠: {audit:?}");
        assert_eq!(audit.edge_node_pierces, 0, "卫语句流程图不应有连线穿芯: {audit:?}");
        assert_eq!(audit.edge_crossings, 0, "卫语句流程图不应有连线交叉: {audit:?}");
        assert_eq!(
            audit.close_parallel_segments, 0,
            "卫语句流程图不应有平行贴面线段: {audit:?}"
        );

        // 验证主干居中对齐与 Decision 宽度像素对齐
        let nd0 = d.nodes.iter().find(|n| n.id == "nd0").unwrap();
        let n_fin = d.nodes.iter().find(|n| n.id == "n_fin").unwrap();
        let nr0 = d.nodes.iter().find(|n| n.id == "nr0").unwrap();
        assert!(nd0.w >= 220.0 && nd0.h >= 80.0);
        let spine_cx0 = nd0.x + nd0.w / 2.0;
        let spine_cx_fin = n_fin.x + n_fin.w / 2.0;
        assert!((spine_cx0 - spine_cx_fin).abs() < 1e-3);
        assert!(nd0.x - (nr0.x + nr0.w) >= 100.0);
    }

    #[test]
    fn swimlane_long_guard_decision_adaptive_width_zero_conflicts() {
        let mut doc = ProjectDocument::new("p_sw_guard", "SwimlaneLongGuard", "");
        doc.elements.insert(
            "l1".into(),
            SemanticElement::minimal("l1", SemanticKind::Swimlane, "风控审批域"),
        );
        doc.elements.insert(
            "l2".into(),
            SemanticElement::minimal("l2", SemanticKind::Swimlane, "清算执行域"),
        );
        doc.elements.insert(
            "init".into(),
            SemanticElement::minimal("init", SemanticKind::InitialNode, "开始"),
        );
        doc.elements.insert(
            "dec".into(),
            SemanticElement::minimal("dec", SemanticKind::Decision, "是否满足高额自动审批策略？"),
        );
        doc.elements.insert(
            "act_fast".into(),
            SemanticElement::minimal("act_fast", SemanticKind::Action, "自动直通放行"),
        );
        doc.elements.insert(
            "act_manual".into(),
            SemanticElement::minimal("act_manual", SemanticKind::Action, "转人工复核"),
        );
        doc.elements.insert(
            "act_settle".into(),
            SemanticElement::minimal("act_settle", SemanticKind::Action, "入账清算"),
        );
        doc.elements.insert(
            "fin".into(),
            SemanticElement::minimal("fin", SemanticKind::FinalNode, "结束"),
        );

        let mut diag =
            DiagramDocument::empty("d_sw", DiagramKind::Activity, "长守卫泳道图", DiagramLevel::L1);
        diag.nodes = vec![
            NodePresentation::for_element("nl1", "l1", "swimlane", 0.0, 0.0),
            NodePresentation::for_element("nl2", "l2", "swimlane", 0.0, 0.0),
        ];
        for (nid, eid, nt, lane) in [
            ("n_init", "init", "initial_node", "nl1"),
            ("n_dec", "dec", "decision", "nl1"),
            ("n_fast", "act_fast", "action", "nl1"),
            ("n_man", "act_manual", "action", "nl1"),
            ("n_set", "act_settle", "action", "nl2"),
            ("n_fin", "fin", "final_node", "nl2"),
        ] {
            let mut np = NodePresentation::for_element(nid, eid, nt, 0.0, 0.0);
            np.parent_node_id = Some(lane.into());
            diag.nodes.push(np);
        }
        diag.edges = vec![
            mk_edge("e1", RelationKind::ControlFlow, "n_init", "n_dec", ""),
            mk_edge(
                "e2",
                RelationKind::ControlFlow,
                "n_dec",
                "n_fast",
                "[信用分>=750 且 无历史逾期]",
            ),
            mk_edge(
                "e3",
                RelationKind::ControlFlow,
                "n_dec",
                "n_man",
                "[金额超限或触发风控规则]",
            ),
            mk_edge("e4", RelationKind::ControlFlow, "n_fast", "n_set", ""),
            mk_edge("e5", RelationKind::ControlFlow, "n_man", "n_set", "复核通过"),
            mk_edge("e6", RelationKind::ControlFlow, "n_set", "n_fin", ""),
        ];
        doc.diagrams.insert("d_sw".into(), diag);
        auto_layout_diagram(&mut doc, "d_sw", false).unwrap();

        let d = &doc.diagrams["d_sw"];
        let audit = audit_diagram_geometry(d, &doc.elements);
        assert_eq!(audit.node_overlaps, 0, "泳道图不应有节点重叠: {audit:?}");
        assert_eq!(audit.edge_node_pierces, 0, "泳道图不应有连线穿芯: {audit:?}");

        // 校验同泳道内分叉同层分支节点净水平间距 >= 150px 且泳道自适应撑宽包裹全部子节点
        let n_fast = d.nodes.iter().find(|n| n.id == "n_fast").unwrap();
        let n_man = d.nodes.iter().find(|n| n.id == "n_man").unwrap();
        let h_gap = if n_fast.x < n_man.x {
            n_man.x - (n_fast.x + n_fast.w)
        } else {
            n_fast.x - (n_man.x + n_man.w)
        };
        assert!(h_gap >= 150.0, "长守卫分岔同层水平净间距应 >= 150px，实际={h_gap}");
        let nl1 = d.nodes.iter().find(|n| n.id == "nl1").unwrap();
        assert!(nl1.w >= n_fast.w + n_man.w + 150.0);
    }

    #[test]
    fn multi_column_physical_er_tables_pixel_aligned_zero_conflicts() {
        let mut doc = ProjectDocument::new("p_er12", "PhysicalEr12Cols", "");
        let mk_col = |name: &str, ln: &str, dt: &str, pk: bool, fk: bool| ColumnDef {
            name: name.into(),
            logical_name: Some(ln.into()),
            data_type: dt.into(),
            pk,
            fk,
            not_null: true,
            unique: pk,
            default_value: None,
        };
        let mut t_order = SemanticElement::minimal("t_order", SemanticKind::Table, "t_trade_order");
        t_order.logical_name = Some("交易主订单表".into());
        t_order.columns = (0..12)
            .map(|i| {
                if i == 0 {
                    mk_col("order_id", "订单主键", "BIGINT", true, false)
                } else {
                    mk_col(
                        &format!("col_attr_{i:02}"),
                        &format!("业务字段{i}"),
                        "VARCHAR(128)",
                        false,
                        i == 1,
                    )
                }
            })
            .collect();

        let mut t_item = SemanticElement::minimal("t_item", SemanticKind::Table, "t_order_item");
        t_item.logical_name = Some("订单明细表".into());
        t_item.columns = (0..12)
            .map(|i| {
                if i == 0 {
                    mk_col("item_id", "明细主键", "BIGINT", true, false)
                } else {
                    mk_col(
                        &format!("item_col_{i:02}"),
                        &format!("明细字段{i}"),
                        "DECIMAL(18,4)",
                        false,
                        i == 1,
                    )
                }
            })
            .collect();

        let mut t_pay = SemanticElement::minimal("t_pay", SemanticKind::Table, "t_payment_log");
        t_pay.logical_name = Some("支付流水表".into());
        t_pay.columns = (0..12)
            .map(|i| {
                if i == 0 {
                    mk_col("pay_id", "支付主键", "BIGINT", true, false)
                } else {
                    mk_col(
                        &format!("pay_col_{i:02}"),
                        &format!("支付字段{i}"),
                        "TIMESTAMP",
                        false,
                        i == 1,
                    )
                }
            })
            .collect();

        doc.elements.insert("t_order".into(), t_order);
        doc.elements.insert("t_item".into(), t_item);
        doc.elements.insert("t_pay".into(), t_pay);

        let mut diag =
            DiagramDocument::empty("d_er12", DiagramKind::EntityRelationship, "物理ER", DiagramLevel::L2);
        diag.nodes = vec![
            NodePresentation::for_element("n_ord", "t_order", "table", 0.0, 0.0),
            NodePresentation::for_element("n_itm", "t_item", "table", 0.0, 0.0),
            NodePresentation::for_element("n_pay", "t_pay", "table", 0.0, 0.0),
        ];
        diag.edges = vec![
            mk_edge("e_oi", RelationKind::ErIdentifying, "n_ord", "n_itm", "1..N"),
            mk_edge("e_op", RelationKind::ErNonIdentifying, "n_ord", "n_pay", "1..N"),
        ];
        doc.diagrams.insert("d_er12".into(), diag);
        auto_layout_diagram(&mut doc, "d_er12", false).unwrap();

        let d = &doc.diagrams["d_er12"];
        for n in &d.nodes {
            // 12 列物理表：50 + 14(双名) + 24(双栏内边距) + 12 * 24.5 = 382px
            assert!(n.h >= 360.0, "12 字段物理表高度应充足防止溢出压叠，实际={}", n.h);
        }
        let audit = audit_diagram_geometry(d, &doc.elements);
        assert_eq!(audit.node_overlaps, 0, "多列 ER 图不应有表框重叠: {audit:?}");
        assert_eq!(audit.edge_node_pierces, 0, "多列 ER 图不应有连线穿芯: {audit:?}");
    }
}
