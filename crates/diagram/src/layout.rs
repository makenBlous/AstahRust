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
const SUGIYAMA_H_GAP: f64 = 84.0;
const SUGIYAMA_V_GAP: f64 = 92.0;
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
            let header_h = if has_stereo { 48.0 } else { 34.0 };
            let attr_h = if node.view.show_attributes {
                if attr_count == 0 {
                    18.0
                } else {
                    attr_count as f64 * 20.0 + 12.0
                }
            } else {
                0.0
            };
            let op_h = if node.view.show_operations {
                if op_count == 0 {
                    18.0
                } else {
                    op_count as f64 * 20.0 + 12.0
                }
            } else {
                0.0
            };
            let w = (max_line_w + 36.0).clamp(164.0, 460.0);
            let h = (header_h + attr_h + op_h + 6.0).max(68.0);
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
fn estimate_table_node_size(el: Option<&SemanticElement>, title_w: f64) -> (f64, f64) {
    let Some(element) = el else {
        return ((title_w + 40.0).clamp(180.0, 320.0), 84.0);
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
        max_line_w = max_line_w.max(estimate_text_width(&line, 7.4));
    }
    let w = (max_line_w + 40.0).clamp(184.0, 440.0);
    let rows = element.columns.len().max(1) as f64;
    let header_h = if element.stereotypes.is_empty() {
        36.0
    } else {
        50.0
    };
    let h = (header_h + rows * 22.0 + 14.0).max(76.0);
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
        DiagramKind::Class
        | DiagramKind::Activity
        | DiagramKind::StateMachine
        | DiagramKind::Component
        | DiagramKind::Deployment
        | DiagramKind::CompositeStructure
        | DiagramKind::Requirement
        | DiagramKind::EntityRelationship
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
    route_orthogonal_edges(diag, elements);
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

    // 按 Actor 相对顺序的重心对 main_ucs 进行预排序，减少辐射连线交叉
    let mut actor_weight: BTreeMap<usize, f64> = BTreeMap::new();
    let left_len = left_actors.len().max(1) as f64;
    for (pos, &a) in left_actors.iter().enumerate() {
        actor_weight.insert(a, (pos as f64 + 0.5) / left_len);
    }
    let right_len = right_actors.len().max(1) as f64;
    for (pos, &a) in right_actors.iter().enumerate() {
        actor_weight.insert(a, (pos as f64 + 0.5) / right_len);
    }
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
            .unwrap_or(0.5);
        let wb = uc_actor_adj
            .get(&ub)
            .filter(|v| !v.is_empty())
            .map(|v| {
                v.iter()
                    .filter_map(|a| actor_weight.get(a).copied())
                    .sum::<f64>()
                    / v.len() as f64
            })
            .unwrap_or(0.5);
        wa.total_cmp(&wb).then_with(|| ua.cmp(&ub))
    });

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

    // 主用例多列纵向排列（<= 7 个排 1 列，> 7 个排 2 列），从属用例排最右子列
    let main_cols = if main_ucs.len() > 7 { 2 } else { 1 };
    let rows_per_main_col = if main_cols == 1 {
        main_ucs.len()
    } else {
        (main_ucs.len() + 1) / 2
    }
    .max(1);

    let mut uc_cols: Vec<Vec<usize>> = vec![Vec::new(); main_cols];
    for (pos, &u) in main_ucs.iter().enumerate() {
        let col = (pos / rows_per_main_col).min(main_cols - 1);
        uc_cols[col].push(u);
    }
    if !sub_ucs.is_empty() {
        uc_cols.push(sub_ucs);
    }

    let mut target_pos: Vec<Option<(f64, f64)>> = vec![None; n_count];
    let mut cur_x = uc_area_left;
    let mut uc_max_right = uc_area_left;
    let mut uc_max_bottom = uc_area_top;
    let uc_col_gap = 84.0;
    let uc_row_gap = if is_compact_uc { 54.0 } else { 44.0 };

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
            uc_max_right = uc_max_right.max(nx + nw);
            uc_max_bottom = uc_max_bottom.max(cur_y + nh);
            cur_y += nh + uc_row_gap;
        }
        cur_x += col_w + uc_col_gap;
    }

    // 让左右 Actor 垂直居中于其关联用例中心，保证紧凑平衡且不与系统边界压线
    let uc_mid_y = (uc_area_top + uc_max_bottom) / 2.0;
    let place_actor_column =
        |actors: &mut Vec<usize>, fixed_x: f64, target: &mut Vec<Option<(f64, f64)>>| {
            if actors.is_empty() {
                return;
            }
            actors.sort_by(|&a, &b| {
                let ya = actor_adj
                    .get(&a)
                    .filter(|v| !v.is_empty())
                    .map(|v| {
                        v.iter()
                            .filter_map(|&u| target[u].map(|p| p.1 + diag.nodes[u].h / 2.0))
                            .sum::<f64>()
                            / v.len() as f64
                    })
                    .unwrap_or(uc_mid_y);
                let yb = actor_adj
                    .get(&b)
                    .filter(|v| !v.is_empty())
                    .map(|v| {
                        v.iter()
                            .filter_map(|&u| target[u].map(|p| p.1 + diag.nodes[u].h / 2.0))
                            .sum::<f64>()
                            / v.len() as f64
                    })
                    .unwrap_or(uc_mid_y);
                ya.total_cmp(&yb).then_with(|| a.cmp(&b))
            });
            let gap = if is_compact_uc { 74.0 } else { 58.0 };
            let total_h: f64 = actors.iter().map(|&i| diag.nodes[i].h).sum::<f64>()
                + gap * (actors.len().saturating_sub(1) as f64);
            let mut ay = (uc_mid_y - total_h / 2.0).max(CANVAS_MARGIN_Y);
            for &a in actors.iter() {
                target[a] = Some((fixed_x, ay));
                ay += diag.nodes[a].h + gap;
            }
        };

    place_actor_column(&mut left_actors, CANVAS_MARGIN_X, &mut target_pos);
    let right_actor_x = uc_max_right + actor_side_gap;
    place_actor_column(&mut right_actors, right_actor_x, &mut target_pos);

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

    // 3. 按 (layer, lane_col) 聚合，对同一泳道同层多节点做 2 列微折行，并统计每列最小安全宽度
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

    let mut layer_subrow_count = vec![1usize; max_layer + 1];
    let inner_gap = 36.0;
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
            items.sort();
            let subrows: Vec<Vec<usize>> = items.chunks(2).map(|c| c.to_vec()).collect();
            layer_subrow_count[l] = layer_subrow_count[l].max(subrows.len());
            for sr in &subrows {
                let w_sum: f64 = sr.iter().map(|&u| diag.nodes[u].w).sum::<f64>()
                    + inner_gap * (sr.len().saturating_sub(1) as f64);
                col_content_w[col] = col_content_w[col].max(w_sum);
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
    let row_v_gap = 58.0;
    let subrow_v_gap = 36.0;

    for l in 0..=max_layer {
        let num_sr = layer_subrow_count[l];
        for sr_idx in 0..num_sr {
            let mut sr_max_h = 0.0f64;
            for col in 0..lane_count {
                let Some(subrows) = cell_subrows.get(&(l, col)) else {
                    continue;
                };
                let Some(sr) = subrows.get(sr_idx) else {
                    continue;
                };
                let row_w: f64 = sr.iter().map(|&u| diag.nodes[u].w).sum::<f64>()
                    + inner_gap * (sr.len().saturating_sub(1) as f64);
                let mut nx = lane_x[col] + (lane_w[col] - row_w) / 2.0;
                for &u in sr {
                    target_pos[u] = Some((nx, cur_y));
                    sr_max_h = sr_max_h.max(diag.nodes[u].h);
                    nx += diag.nodes[u].w + inner_gap;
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
    let col_gap = 280.0;
    let row_gap = 88.0;

    // 情况 A：L0 Context DFD（仅 1 个总加工 P0，0 个数据存储）—— 外部实体左右对称围绕 P0
    if processes.len() == 1 && stores.is_empty() && externals.len() >= 2 {
        let p0 = processes[0];
        let split = (externals.len() + 1) / 2;
        let left_exts = &externals[..split];
        let right_exts = &externals[split..];

        let left_max_w = left_exts.iter().map(|&i| diag.nodes[i].w).fold(140.0, f64::max);
        let p0_w = diag.nodes[p0].w;
        let p0_h = diag.nodes[p0].h;

        let calc_col_h = |idxs: &[usize]| -> f64 {
            if idxs.is_empty() {
                0.0
            } else {
                idxs.iter().map(|&i| diag.nodes[i].h).sum::<f64>()
                    + row_gap * (idxs.len().saturating_sub(1) as f64)
            }
        };
        let total_h = calc_col_h(left_exts).max(calc_col_h(right_exts)).max(p0_h);
        let mid_y = CANVAS_MARGIN_Y + total_h / 2.0;

        let mut ly = mid_y - calc_col_h(left_exts) / 2.0;
        for &ei in left_exts {
            target_pos[ei] = Some((CANVAS_MARGIN_X + (left_max_w - diag.nodes[ei].w) / 2.0, ly));
            ly += diag.nodes[ei].h + row_gap;
        }

        let p0_x = CANVAS_MARGIN_X + left_max_w + col_gap;
        target_pos[p0] = Some((p0_x, mid_y - p0_h / 2.0));

        let right_x = p0_x + p0_w + col_gap;
        let mut ry = mid_y - calc_col_h(right_exts) / 2.0;
        for &ei in right_exts {
            target_pos[ei] = Some((right_x, ry));
            ry += diag.nodes[ei].h + row_gap;
        }

        if !others.is_empty() {
            let mut ox = p0_x;
            let oy = CANVAS_MARGIN_Y + total_h + 64.0;
            for &oi in &others {
                target_pos[oi] = Some((ox, oy));
                ox += diag.nodes[oi].w + 40.0;
            }
        }
    } else {
        // 情况 B：L1/L2 多加工与存储 DFD —— 标准左中右三栏流布局（外部实体 | 加工处理 | 数据存储）
        // 按相连加工索引排布，尽量减少连线交叉
        let mut proc_pos: BTreeMap<usize, usize> = BTreeMap::new();
        for (pos, &p) in processes.iter().enumerate() {
            proc_pos.insert(p, pos);
        }
        let sort_by_proc_barycenter = |items: &mut Vec<usize>| {
            items.sort_by(|&a, &b| {
                let score = |idx: usize| -> f64 {
                    let mut sum = 0.0;
                    let mut cnt = 0usize;
                    for edge in &diag.edges {
                        let (Some(&u), Some(&v)) = (
                            id_to_idx.get(&edge.source_node_id),
                            id_to_idx.get(&edge.target_node_id),
                        ) else {
                            continue;
                        };
                        if u == idx {
                            if let Some(&pp) = proc_pos.get(&v) {
                                sum += pp as f64;
                                cnt += 1;
                            }
                        } else if v == idx {
                            if let Some(&pp) = proc_pos.get(&u) {
                                sum += pp as f64;
                                cnt += 1;
                            }
                        }
                    }
                    if cnt == 0 {
                        999.0
                    } else {
                        sum / cnt as f64
                    }
                };
                score(a).total_cmp(&score(b)).then_with(|| a.cmp(&b))
            });
        };
        sort_by_proc_barycenter(&mut externals);
        sort_by_proc_barycenter(&mut stores);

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
        let l1_row_gap = 96.0;
        let proc_gap = if processes.len() <= 5 { 96.0 } else { 86.0 };
        let ext_h = calc_col_h(&externals, l1_row_gap);
        let proc_h = calc_col_h(&processes, proc_gap);
        let store_h = calc_col_h(&stores, l1_row_gap);
        let total_h = ext_h.max(proc_h).max(store_h);
        let mid_y = CANVAS_MARGIN_Y + total_h / 2.0;

        let mut cur_x = CANVAS_MARGIN_X + 56.0;
        let l1_col_gap = 360.0;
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
/// - `Orthogonal` 非自环边执行三阶段路由：
///   1. 节点边缘端口均匀分散（禁止多边挤在中心点）；
///   2. 同水平/垂直走廊贪心区间着色与 18px 独立轨道分离（消除糖葫芦共线）；
///   3. 多障碍物联合包络绕行与同侧 U 型安全通道绕行（确保零穿模）。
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

    let mut parallel_slot: Vec<(usize, usize)> = vec![(0, 1); diag.edges.len()];
    for indices in pair_groups.values() {
        let total = indices.len();
        for (slot, &edge_idx) in indices.iter().enumerate() {
            parallel_slot[edge_idx] = (slot, total);
        }
    }

    // 先处理自环与 Straight 边，同时收集所有正交边
    let mut ortho_indices: Vec<usize> = Vec::new();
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

        ortho_indices.push(idx);
    }

    if ortho_indices.is_empty() {
        return;
    }

    // Step 4.1: 端口均匀分散（Port Distribution）
    // 按 (node_id, PortSide) 收集接入/接出端口，依另一端中心坐标升序在 [pad .. len - pad] 均匀分布
    #[derive(Clone, Copy)]
    struct PortEndpoint {
        edge_idx: usize,
        is_source: bool,
        other_center: f64,
    }
    let mut port_groups: BTreeMap<(String, PortSide), Vec<PortEndpoint>> = BTreeMap::new();
    let mut edge_vertical_clear: BTreeMap<usize, bool> = BTreeMap::new();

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

    for ((node_id, side), mut list) in port_groups {
        let r = node_rects[&node_id];
        list.sort_by(|a, b| {
            a.other_center
                .total_cmp(&b.other_center)
                .then_with(|| a.edge_idx.cmp(&b.edge_idx))
        });
        let total = list.len();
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

    // Step 4.2: 同走廊多轨道分离（Channel Track Separation，18.0px 轨道间距）
    const TRACK_GAP: f64 = 18.0;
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
                let center_coord = if shared_lo + 20.0 <= shared_hi {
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
                for (edge_idx, t_idx) in assigned_track {
                    if let Some(plan) = plans.get_mut(&edge_idx) {
                        let offset = (t_idx as f64 - (num_tracks as f64 - 1.0) / 2.0) * TRACK_GAP;
                        let mut mid = center_coord + offset;
                        // 仅当起止坐标间距足够时夹紧在起止坐标之间，保留各自独立轨道差
                        let (lo_bound, hi_bound) = if plan.vertical_clear {
                            (plan.sy.min(plan.ty), plan.sy.max(plan.ty))
                        } else {
                            (plan.sx.min(plan.tx), plan.sx.max(plan.tx))
                        };
                        if hi_bound - lo_bound > 24.0 {
                            mid = mid.clamp(lo_bound + 8.0, hi_bound - 8.0);
                        }
                        plan.mid_coord = mid;
                        plan.track_idx = t_idx;
                    }
                }
            }
        };

    allocate_channel_tracks(h_items, &mut plans);
    allocate_channel_tracks(v_items, &mut plans);

    // Step 4.3: 多障碍物联合包络绕行与同侧回折防穿模
    for &idx in &ortho_indices {
        let plan = plans[&idx];
        let edge = &mut diag.edges[idx];
        let src_r = node_rects[&edge.source_node_id];
        let tgt_r = node_rects[&edge.target_node_id];
        edge.waypoints = compute_orthogonal_waypoints(edge, src_r, tgt_r, plan, &all_rects);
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

fn compute_orthogonal_waypoints(
    edge: &EdgePresentation,
    src: Rect,
    tgt: Rect,
    plan: OrthoEdgePlan,
    all_rects: &[(String, Rect)],
) -> Vec<Point2D> {
    let sx = plan.sx;
    let sy = plan.sy;
    let tx = plan.tx;
    let ty = plan.ty;
    let detour_off = plan.track_idx as f64 * 18.0;

    let base_pts = if plan.vertical_clear {
        if (sx - tx).abs() < 1.0 {
            vec![Point2D { x: sx, y: sy }, Point2D { x: tx, y: ty }]
        } else {
            vec![
                Point2D { x: sx, y: sy },
                Point2D { x: sx, y: plan.mid_coord },
                Point2D { x: tx, y: plan.mid_coord },
                Point2D { x: tx, y: ty },
            ]
        }
    } else if (sy - ty).abs() < 1.0 {
        vec![Point2D { x: sx, y: sy }, Point2D { x: tx, y: ty }]
    } else {
        vec![
            Point2D { x: sx, y: sy },
            Point2D { x: plan.mid_coord, y: sy },
            Point2D { x: plan.mid_coord, y: ty },
            Point2D { x: tx, y: ty },
        ]
    };

    const OBS_PAD: f64 = 16.0;
    let initial_hits = collect_hit_obstacles(
        &base_pts,
        all_rects,
        &edge.source_node_id,
        &edge.target_node_id,
        OBS_PAD,
    );
    if initial_hits.is_empty()
        && !path_cuts_through_endpoint(&base_pts, src)
        && !path_cuts_through_endpoint(&base_pts, tgt)
    {
        return simplify_orthogonal_collinear(base_pts);
    }

    // 多障碍物联合包围盒迭代绕行（分别验证左/右或上/下两条绕行通道，选最短无碰撞通道）
    let mut candidates: Vec<Vec<Point2D>> = Vec::new();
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
    };

    if plan.vertical_clear {
        let down = (tgt.1 + tgt.3 / 2.0) >= (src.1 + src.3 / 2.0);
        // 引出/引入拐点安全距离：若紧邻间隙不足 20px 则适当收缩到 14px，防止穿过同层节点
        let span_y = (ty - sy).abs();
        let lead = if span_y >= 48.0 { 20.0 } else { (span_y * 0.32).max(12.0) };
        let y1 = if down { sy + lead } else { sy - lead };
        let y2 = if down { ty - lead } else { ty + lead };

        // 左绕行与右绕行独立外扩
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
                    candidates.push(pts);
                    break;
                }
                union_rects.extend(hits);
            }
        }

        // 同侧 U 型安全通道兜底（当源或目标与障碍物极度贴近导致 y1/y2 折返或同侧绕行更干净时）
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
            if is_valid(&pts, OBS_PAD) {
                candidates.push(pts);
            }
        }
    } else {
        let right = (tgt.0 + tgt.2 / 2.0) >= (src.0 + src.2 / 2.0);
        let span_x = (tx - sx).abs();
        let lead = if span_x >= 48.0 { 20.0 } else { (span_x * 0.32).max(12.0) };
        let x1 = if right { sx + lead } else { sx - lead };
        let x2 = if right { tx - lead } else { tx + lead };

        // 方案 A：水平引出后上下 6 点联合绕行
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
                    candidates.push(pts);
                    break;
                }
                union_rects.extend(hits);
            }
        }

        // 方案 B：同侧（Top->Top 或 Bottom->Bottom）U 型安全通道绕行，避免同层横向直穿相邻节点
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
                    candidates.push(pts);
                    break;
                }
                union_rects.extend(hits);
            }
        }
    }

    if let Some(best) = candidates
        .into_iter()
        .filter(|pts| is_valid(pts, OBS_PAD))
        .min_by(|a, b| path_manhattan_len(a).total_cmp(&path_manhattan_len(b)))
    {
        return simplify_orthogonal_collinear(best);
    }

    // 极端 pinned 重叠兜底：按实体边界外框（pad = 2.0）沿全图外围安全通道绕行，保证几何零穿透
    let all_only: Vec<Rect> = all_rects.iter().map(|(_, r)| *r).collect();
    if !all_only.is_empty() {
        let (g_min_x, g_max_x, g_min_y, g_max_y) = union_rects_bounds(&all_only);
        let fallback_paths = [
            vec![
                Point2D { x: src.0, y: src.1 + src.3 / 2.0 },
                Point2D { x: g_min_x - 36.0 - detour_off, y: src.1 + src.3 / 2.0 },
                Point2D { x: g_min_x - 36.0 - detour_off, y: tgt.1 + tgt.3 / 2.0 },
                Point2D { x: tgt.0, y: tgt.1 + tgt.3 / 2.0 },
            ],
            vec![
                Point2D { x: src.0 + src.2, y: src.1 + src.3 / 2.0 },
                Point2D { x: g_max_x + 36.0 + detour_off, y: src.1 + src.3 / 2.0 },
                Point2D { x: g_max_x + 36.0 + detour_off, y: tgt.1 + tgt.3 / 2.0 },
                Point2D { x: tgt.0 + tgt.2, y: tgt.1 + tgt.3 / 2.0 },
            ],
            vec![
                Point2D { x: src.0 + src.2 / 2.0, y: src.1 },
                Point2D { x: src.0 + src.2 / 2.0, y: g_min_y - 36.0 - detour_off },
                Point2D { x: tgt.0 + tgt.2 / 2.0, y: g_min_y - 36.0 - detour_off },
                Point2D { x: tgt.0 + tgt.2 / 2.0, y: tgt.1 },
            ],
            vec![
                Point2D { x: src.0 + src.2 / 2.0, y: src.1 + src.3 },
                Point2D { x: src.0 + src.2 / 2.0, y: g_max_y + 36.0 + detour_off },
                Point2D { x: tgt.0 + tgt.2 / 2.0, y: g_max_y + 36.0 + detour_off },
                Point2D { x: tgt.0 + tgt.2 / 2.0, y: tgt.1 + tgt.3 },
            ],
        ];
        if let Some(best) = fallback_paths
            .into_iter()
            .filter(|pts| is_valid(pts, 2.0))
            .min_by(|a, b| path_manhattan_len(a).total_cmp(&path_manhattan_len(b)))
        {
            return simplify_orthogonal_collinear(best);
        }
    }

    simplify_orthogonal_collinear(base_pts)
}
