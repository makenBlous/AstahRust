//! `astahrust-diagram` —— AstahRust V2 图表自动布局与矢量/文本导出引擎。
//!
//! 本 crate 基于 `astahrust-model` V2 单一真源，提供：
//! - 节点尺寸确定性估算（[`estimate_node_size`]）；
//! - 分图种自动布局（[`auto_layout_diagram`] / [`auto_layout_diagrams`]），支持时序图二维约束、
//!   脑图树形展开与 Sugiyama 分层有向图布局，并在 `preserve_pinned == true` 时严格保护人工锁定节点坐标；
//! - 自包含工程矢量 [`export_svg`] 与标准 Mermaid 文本 [`export_mermaid`] 导出。

pub mod export;
pub mod layout;

pub use export::{export_mermaid, export_svg};
pub use layout::{
    audit_diagram_geometry, auto_layout_diagram, estimate_node_size, DiagramGeometryAudit,
};

use astahrust_model::ProjectDocument;

/// 对多个图表批量执行增量自动布局。
///
/// 按传入顺序依次调用 [`auto_layout_diagram`]，任一图表不存在时立即返回错误。
pub fn auto_layout_diagrams(
    doc: &mut ProjectDocument,
    diagram_ids: &[String],
    preserve_pinned: bool,
) -> Result<(), String> {
    for diagram_id in diagram_ids {
        auto_layout_diagram(doc, diagram_id, preserve_pinned)?;
    }
    Ok(())
}
