//! `astahrust-project` —— AstahRust V2 项目工程事务存储、需求切片与追溯校验库。
//!
//! 职责涵盖：
//! - [`store`]：跨进程文件锁、原子 JSON 存储、`schema_version = 2` 校验与 SHA-256 指纹；
//! - [`batch`]：强类型 `BatchOp`（支持 `$ref` 与 `ProvisionOoadMember`）与 `JournalEntry` 整批原子回滚；
//! - [`docx`]：基于 `zip` + `quick-xml` 的 `.docx` 结构化切片提取与启发式 Abbott OOAD 初稿生成；
//! - [`traceability`]：四级需求覆盖漏斗与 4 列追溯核对表计算；
//! - [`rules`]：全量 10 类正反向需求与工程建模规则码校验；
//! - [`scaffold`]：准备闸门与 `L0 -> L1 -> L2` 三阶渐进建模脚手架预览与生成。

pub mod batch;
pub mod docx;
pub mod gap_analysis;
pub mod gap_visual;
pub mod java_code;
pub mod reverse_code;
pub mod rules;
pub mod scaffold;
pub mod store;
pub mod traceability;

pub use batch::{
    apply_batch, apply_batch_in_memory, rollback_journal, rollback_journal_in_memory, BatchOp,
    BatchResult,
};
pub use docx::{
    annotate_clause_pos, draft_requirements_from_clauses, draft_requirements_preview,
    extract_docx, extract_docx_with_prefix, slice_plain_text_clauses, DocxDocument, DocxSection,
};
pub use gap_analysis::{compute_architecture_gap, is_reversed_element, is_reversed_package};
pub use gap_visual::{assign_orphan_elements_to_diagram_packages, rebuild_gap_visual_diagrams};
pub use java_code::{
    export_java_modules, inspect_java_drift, sync_java_to_model, CodeDriftReport, DriftItem,
    ExportedJavaFile, JavaCodeOptions, JavaExportReport, JavaSyncResult,
};
pub use reverse_code::{
    auto_bridge_design_and_reversed, promote_shadow_elements_to_design,
    reverse_java_sql_into_project, reverse_java_sql_to_new_project, ArchitectureSmell,
    ReverseCodeOptions, ReverseCodeReport,
};
pub use rules::validate_rules;
pub use scaffold::{
    apply_three_stage_scaffold, preview_three_stage_scaffold, ScaffoldActionPreview,
    ScaffoldGateCheck, ScaffoldPreview, ScaffoldSelection, ScaffoldStagePreview,
};
pub use store::{create_project, load_project, save_project_atomic, ProjectError};
pub use traceability::compute_traceability;
