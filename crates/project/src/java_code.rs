//! 纯 Java 代码模块正反向结构引擎。
//!
//! 职责涵盖：
//! - [`export_java_modules`]：从 [`ProjectDocument`] 语义模型正向导出干净的纯 Java 21 包目录与 `.java` 源码
//!   （绝不生成任何 `pom.xml`、`build.gradle` 或框架 XML 配置文件）；
//! - [`inspect_java_drift`]：纯 Rust 扫描 Java 源码目录并对照模型检测双向结构漂移；
//! - [`sync_java_to_model`]：将代码中的新增类型、成员、异常标牌与继承/实现/关联关系原子同步回模型与类图，
//!   支持通过 `rollback_journal` 整批回滚。

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use astahrust_model::{
    AttributeDef, DiagramKind, DiagramLevel, EdgeRouteStyle, JournalActor, OperationDef,
    ParameterDef, ProjectDocument, RelationEnd, RelationKind, SemanticElement,
    SemanticKind, Visibility,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::batch::{apply_batch_in_memory, BatchOp};
use crate::store::ProjectError;

/// Java 代码正反向同步配置选项。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JavaCodeOptions {
    #[serde(default)]
    pub base_package: Option<String>,
    #[serde(default)]
    pub package_ids: Vec<String>,
    #[serde(default)]
    pub include_er_entities: bool,
    #[serde(default)]
    pub target_diagram_id: Option<String>,
}

/// 单个已导出的 Java 源文件元数据。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedJavaFile {
    pub relative_path: String,
    pub java_package: String,
    pub type_name: String,
    pub element_id: String,
    pub kind: SemanticKind,
}

/// 正向导出 Java 代码模块报告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JavaExportReport {
    pub out_dir: String,
    pub files: Vec<ExportedJavaFile>,
}

/// 单条代码与模型结构漂移记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftItem {
    pub category: String,
    pub target: String,
    pub detail: String,
}

/// Java 代码与模型架构漂移检查报告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeDriftReport {
    pub in_sync: bool,
    pub scanned_files: usize,
    pub added_in_code: Vec<DriftItem>,
    pub missing_in_code: Vec<DriftItem>,
    pub signature_mismatches: Vec<DriftItem>,
}

/// Java 代码反向同步至模型与类图的事务提交结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JavaSyncResult {
    pub drift: CodeDriftReport,
    pub applied_ops_count: usize,
    pub diagram_id: Option<String>,
    pub journal_id: Option<String>,
}

// ============================================================================
// 内部规划与解析数据结构
// ============================================================================

#[derive(Debug, Clone)]
struct PlannedMemberField {
    visibility: Visibility,
    name: String,
    java_type: String,
    default_value: Option<String>,
}

#[derive(Debug, Clone)]
struct PlannedMethod {
    visibility: Visibility,
    name: String,
    params: Vec<(String, String)>, // (java_type, param_name)
    return_type: String,
    is_override: bool,
}

#[derive(Debug, Clone)]
struct PlannedTypeModel {
    element_id: String,
    kind: SemanticKind,
    java_package: String,
    type_name: String,
    extends_fqns: Vec<String>,
    implements_fqns: Vec<String>,
    fields: Vec<PlannedMemberField>,
    methods: Vec<PlannedMethod>,
    source_code: String,
}

#[derive(Debug, Clone)]
struct TypeLookupEntry {
    kind: SemanticKind,
    java_package: String,
    type_name: String,
    fqn: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParsedTypeKind {
    Class,
    AbstractClass,
    Interface,
    Enum,
    Record,
}

#[derive(Debug, Clone)]
struct ParsedField {
    visibility: Visibility,
    is_static: bool,
    name: String,
    raw_type: String,
}

#[derive(Debug, Clone)]
struct ParsedMethod {
    visibility: Visibility,
    name: String,
    params: Vec<(String, String)>, // (raw_type, param_name)
    return_type: String,
}

#[derive(Debug, Clone)]
struct ParsedJavaType {
    relative_path: String,
    java_package: String,
    imports: Vec<String>,
    model_element_id: Option<String>,
    kind: ParsedTypeKind,
    name: String,
    extends_list: Vec<String>,
    implements_list: Vec<String>,
    fields: Vec<ParsedField>,
    methods: Vec<ParsedMethod>,
    enum_literals: Vec<String>,
}

// ============================================================================
// 公开 API：正向导出
// ============================================================================

/// 将语义模型中的结构元素导出为纯净的 Java 21 模块目录与 `.java` 源码。
///
/// 严格遵守纯代码模块规范：绝不生成 `pom.xml`、`build.gradle` 或任何框架配置文件。
pub fn export_java_modules(
    doc: &ProjectDocument,
    out_dir: &Path,
    opts: &JavaCodeOptions,
) -> Result<JavaExportReport, ProjectError> {
    fs::create_dir_all(out_dir)?;
    let planned = build_planned_models(doc, opts);

    let mut exported_files = Vec::with_capacity(planned.len());
    for model in planned {
        let pkg_rel = if model.java_package.is_empty() {
            PathBuf::new()
        } else {
            model.java_package.replace('.', "/") .into()
        };
        let target_dir = out_dir.join(&pkg_rel);
        fs::create_dir_all(&target_dir)?;

        let file_name = format!("{}.java", model.type_name);
        let full_path = target_dir.join(&file_name);
        fs::write(&full_path, model.source_code.as_bytes())?;

        let relative_path = if model.java_package.is_empty() {
            file_name
        } else {
            format!("{}/{}", model.java_package.replace('.', "/"), file_name)
        };
        exported_files.push(ExportedJavaFile {
            relative_path,
            java_package: model.java_package,
            type_name: model.type_name,
            element_id: model.element_id,
            kind: model.kind,
        });
    }

    Ok(JavaExportReport {
        out_dir: out_dir.to_string_lossy().to_string(),
        files: exported_files,
    })
}

// ============================================================================
// 公开 API：漂移检查
// ============================================================================

/// 扫描 `src_dir` 下的 `.java` 源码，与 [`ProjectDocument`] 语义模型比对并输出漂移报告。
pub fn inspect_java_drift(
    doc: &ProjectDocument,
    src_dir: &Path,
    opts: &JavaCodeOptions,
) -> Result<CodeDriftReport, ProjectError> {
    let parsed_types = scan_java_directory(src_dir)?;
    let planned = build_planned_models(doc, opts);
    Ok(compute_drift_report(doc, &planned, &parsed_types, opts))
}

// ============================================================================
// 公开 API：反向同步上图
// ============================================================================

/// 将 Java 源码目录中的新增类型、成员、异常标牌及关系原子同步回 [`ProjectDocument`] 与目标类图。
pub fn sync_java_to_model(
    doc: &mut ProjectDocument,
    src_dir: &Path,
    opts: &JavaCodeOptions,
) -> Result<JavaSyncResult, ProjectError> {
    let parsed_types = scan_java_directory(src_dir)?;
    let planned = build_planned_models(doc, opts);
    let drift = compute_drift_report(doc, &planned, &parsed_types, opts);

    let (ops, target_diagram_id_or_ref) = build_sync_ops(doc, &planned, &parsed_types, opts);

    if ops.is_empty() {
        return Ok(JavaSyncResult {
            drift,
            applied_ops_count: 0,
            diagram_id: target_diagram_id_or_ref,
            journal_id: None,
        });
    }

    let res = apply_batch_in_memory(
        doc,
        JournalActor::Agent,
        "从 Java 代码模块同步架构现状",
        ops,
    )?;

    let final_diagram_id = match target_diagram_id_or_ref {
        Some(ref r) if r.starts_with('$') => res.created_ids.get(r).cloned(),
        other => other,
    };

    Ok(JavaSyncResult {
        drift,
        applied_ops_count: res.applied_ops,
        diagram_id: final_diagram_id,
        journal_id: Some(res.journal_id),
    })
}

// ============================================================================
// 正向推导与代码生成核心
// ============================================================================

fn is_exportable_kind(kind: SemanticKind, include_er: bool) -> bool {
    match kind {
        SemanticKind::Class
        | SemanticKind::AbstractClass
        | SemanticKind::Interface
        | SemanticKind::Enum
        | SemanticKind::Service
        | SemanticKind::ValueObject
        | SemanticKind::Component => true,
        SemanticKind::ErEntity | SemanticKind::Table => include_er,
        _ => false,
    }
}

fn collect_allowed_package_ids(doc: &ProjectDocument, root_ids: &[String]) -> HashSet<String> {
    let mut allowed: HashSet<String> = root_ids.iter().cloned().collect();
    if allowed.is_empty() {
        return allowed;
    }
    loop {
        let mut added = false;
        for pkg in &doc.packages {
            if let Some(pid) = &pkg.parent_id {
                if allowed.contains(pid) && allowed.insert(pkg.id.clone()) {
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }
    allowed
}

fn collect_exportable_elements<'a>(
    doc: &'a ProjectDocument,
    opts: &JavaCodeOptions,
) -> Vec<&'a SemanticElement> {
    let allowed_pkgs = collect_allowed_package_ids(doc, &opts.package_ids);
    let filter_pkg = !opts.package_ids.is_empty();

    doc.elements
        .values()
        .filter(|el| !crate::gap_analysis::is_gap_summary_node(el))
        .filter(|el| is_exportable_kind(el.kind, opts.include_er_entities))
        .filter(|el| {
            if !filter_pkg {
                return !crate::gap_analysis::is_reversed_element(doc, el);
            }
            el.package_id
                .as_ref()
                .map_or(false, |pid| allowed_pkgs.contains(pid))
        })
        .collect()
}

fn build_planned_models(doc: &ProjectDocument, opts: &JavaCodeOptions) -> Vec<PlannedTypeModel> {
    let elements = collect_exportable_elements(doc, opts);

    // 1. 预计算所有导出元素的包名与唯一类名索引
    let mut used_fqns: HashSet<String> = HashSet::new();
    let mut lookup_by_id: HashMap<String, TypeLookupEntry> = HashMap::new();
    let mut lookup_by_name: HashMap<String, Vec<TypeLookupEntry>> = HashMap::new();

    for el in &elements {
        let java_package = resolve_element_package(doc, el.package_id.as_deref(), opts);
        let base_type_name = sanitize_type_name(&el.name);
        let mut type_name = base_type_name.clone();
        let mut suffix = 2usize;
        loop {
            let candidate_fqn = if java_package.is_empty() {
                type_name.clone()
            } else {
                format!("{java_package}.{type_name}")
            };
            if used_fqns.insert(candidate_fqn.clone()) {
                let entry = TypeLookupEntry {
                    kind: el.kind,
                    java_package: java_package.clone(),
                    type_name: type_name.clone(),
                    fqn: candidate_fqn,
                };
                lookup_by_id.insert(el.id.clone(), entry.clone());
                lookup_by_name
                    .entry(el.name.trim().to_string())
                    .or_default()
                    .push(entry.clone());
                if base_type_name != el.name.trim() {
                    lookup_by_name
                        .entry(base_type_name.clone())
                        .or_default()
                        .push(entry);
                }
                break;
            }
            type_name = format!("{base_type_name}_{suffix}");
            suffix += 1;
        }
    }

    // 2. 构建每个元素的完整生成计划
    let mut results = Vec::with_capacity(elements.len());
    for el in &elements {
        let self_entry = lookup_by_id.get(&el.id).expect("element lookup must exist");
        let mut imports: BTreeSet<String> = BTreeSet::new();
        // 记录当前类作用域内已占用的简单名，避免跨包同名 import 冲突
        let mut simple_name_owner: HashMap<String, String> = HashMap::new();
        simple_name_owner.insert(self_entry.type_name.clone(), self_entry.fqn.clone());
        for other in lookup_by_id.values() {
            if other.java_package == self_entry.java_package {
                simple_name_owner.insert(other.type_name.clone(), other.fqn.clone());
            }
        }

        // 2.1 继承与实现关系
        let mut extends_types = Vec::new();
        let mut implements_types = Vec::new();
        let mut extends_fqns = Vec::new();
        let mut implements_fqns = Vec::new();

        let is_interface = el.kind == SemanticKind::Interface;
        let is_enum = el.kind == SemanticKind::Enum;
        let is_record = el.kind == SemanticKind::ValueObject;

        for rel in doc.relations.values() {
            if rel.source_id != el.id {
                continue;
            }
            match rel.kind {
                RelationKind::Generalization => {
                    if let Some(target) = lookup_by_id.get(&rel.target_id) {
                        if is_enum || is_record {
                            continue;
                        }
                        if !is_interface && !extends_types.is_empty() {
                            continue; // Java 类只允许单继承
                        }
                        if is_interface && target.kind != SemanticKind::Interface {
                            continue;
                        }
                        if !is_interface && target.kind == SemanticKind::Interface {
                            continue;
                        }
                        let ref_name = register_target_import(
                            target,
                            &self_entry.java_package,
                            &mut imports,
                            &mut simple_name_owner,
                        );
                        if !extends_fqns.contains(&target.fqn) {
                            extends_types.push(ref_name);
                            extends_fqns.push(target.fqn.clone());
                        }
                    }
                }
                RelationKind::Realization => {
                    if is_interface {
                        continue;
                    }
                    if let Some(target) = lookup_by_id.get(&rel.target_id) {
                        let ref_name = register_target_import(
                            target,
                            &self_entry.java_package,
                            &mut imports,
                            &mut simple_name_owner,
                        );
                        if !implements_fqns.contains(&target.fqn) {
                            implements_types.push(ref_name);
                            implements_fqns.push(target.fqn.clone());
                        }
                    }
                }
                _ => {}
            }
        }

        // 携带 «exception» 构造型且无显式业务父类时，Java 侧默认映射为 extends RuntimeException，保持正反向同构
        if !is_interface
            && !is_enum
            && !is_record
            && extends_types.is_empty()
            && el
                .stereotypes
                .iter()
                .any(|s| s.eq_ignore_ascii_case("exception"))
        {
            extends_types.push("RuntimeException".to_string());
            extends_fqns.push("java.lang.RuntimeException".to_string());
        }

        // 2.2 成员字段：自身 attributes + (include_er_entities 时的 columns) + 关联/聚合/组合关系字段
        let mut fields = Vec::new();
        let mut seen_field_names: HashSet<String> = HashSet::new();

        for attr in &el.attributes {
            let fname = sanitize_identifier(&attr.name);
            if !seen_field_names.insert(fname.clone()) {
                continue;
            }
            let jtype = resolve_attribute_type(
                attr,
                &self_entry.java_package,
                &lookup_by_name,
                &mut imports,
                &mut simple_name_owner,
            );
            let default_val = if is_interface {
                Some(
                    attr.default_value
                        .as_deref()
                        .and_then(|d| sanitize_java_literal(d, &jtype))
                        .unwrap_or_else(|| default_java_literal(&jtype)),
                )
            } else {
                attr.default_value
                    .as_deref()
                    .and_then(|d| sanitize_java_literal(d, &jtype))
            };
            fields.push(PlannedMemberField {
                visibility: if is_interface {
                    Visibility::Public
                } else {
                    attr.visibility
                },
                name: fname,
                java_type: jtype,
                default_value: default_val,
            });
        }

        if opts.include_er_entities
            && matches!(el.kind, SemanticKind::ErEntity | SemanticKind::Table)
        {
            for col in &el.columns {
                let fname = sanitize_identifier(&col.name);
                if !seen_field_names.insert(fname.clone()) {
                    continue;
                }
                let jtype = resolve_java_type(
                    &col.data_type,
                    &self_entry.java_package,
                    &lookup_by_name,
                    &mut imports,
                    &mut simple_name_owner,
                    false,
                    false,
                );
                let default_val = col
                    .default_value
                    .as_deref()
                    .and_then(|d| sanitize_java_literal(d, &jtype));
                fields.push(PlannedMemberField {
                    visibility: Visibility::Private,
                    name: fname,
                    java_type: jtype,
                    default_value: default_val,
                });
            }
        }

        // 关联 / 聚合 / 组合生成成员字段
        for rel in doc.relations.values() {
            if rel.source_id != el.id || is_interface {
                continue;
            }
            let is_field_rel = matches!(
                rel.kind,
                RelationKind::Aggregation | RelationKind::Composition
            ) || (rel.kind == RelationKind::Association
                && rel.target_end.navigable == Some(true));
            if !is_field_rel {
                continue;
            }
            let Some(target) = lookup_by_id.get(&rel.target_id) else {
                continue;
            };
            let raw_role = rel
                .target_end
                .role
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(sanitize_identifier)
                .unwrap_or_else(|| to_lower_camel(&target.type_name));
            if !seen_field_names.insert(raw_role.clone()) {
                continue;
            }
            let target_ref = register_target_import(
                target,
                &self_entry.java_package,
                &mut imports,
                &mut simple_name_owner,
            );
            let field_type = wrap_multiplicity_type(
                &target_ref,
                rel.target_end.multiplicity.as_deref(),
                &mut imports,
            );
            fields.push(PlannedMemberField {
                visibility: Visibility::Private,
                name: raw_role,
                java_type: field_type,
                default_value: None,
            });
        }

        // 2.3 方法签名与接口实现自动补全
        let realized_iface_ops = collect_realized_interface_operations(doc, el);
        let iface_sig_set: HashSet<(String, Vec<String>)> = realized_iface_ops
            .iter()
            .map(|(op, src_pkg)| {
                let mut dummy_imports = BTreeSet::new();
                let mut dummy_owner = HashMap::new();
                normalize_op_sig(
                    op,
                    src_pkg,
                    &lookup_by_name,
                    &mut dummy_imports,
                    &mut dummy_owner,
                )
            })
            .collect();

        let mut methods = Vec::new();
        let mut seen_method_sigs: HashSet<(String, Vec<String>)> = HashSet::new();

        // 若是 record，先记录自动生成的无参组件访问器，避免与接口方法冲突重复生成
        let record_accessor_sigs: HashSet<(String, Vec<String>)> = if is_record {
            fields
                .iter()
                .map(|f| (f.name.clone(), Vec::new()))
                .collect()
        } else {
            HashSet::new()
        };

        for op in &el.operations {
            let mname = sanitize_identifier(&op.name);
            let mut params = Vec::with_capacity(op.params.len());
            let mut param_types_key = Vec::with_capacity(op.params.len());
            for (idx, p) in op.params.iter().enumerate() {
                let pt = resolve_java_type(
                    &p.data_type,
                    &self_entry.java_package,
                    &lookup_by_name,
                    &mut imports,
                    &mut simple_name_owner,
                    false,
                    false,
                );
                let pname = if p.name.trim().is_empty() {
                    format!("arg{idx}")
                } else {
                    sanitize_identifier(&p.name)
                };
                param_types_key.push(pt.clone());
                params.push((pt, pname));
            }
            let sig_key = (mname.clone(), param_types_key);
            if !seen_method_sigs.insert(sig_key.clone()) {
                continue;
            }
            let ret_type = resolve_java_type(
                &op.return_type,
                &self_entry.java_package,
                &lookup_by_name,
                &mut imports,
                &mut simple_name_owner,
                false,
                true,
            );
            let is_override = !is_interface && iface_sig_set.contains(&sig_key);
            methods.push(PlannedMethod {
                visibility: if is_interface {
                    Visibility::Public
                } else {
                    op.visibility
                },
                name: mname,
                params,
                return_type: ret_type,
                is_override,
            });
        }

        // 具体非抽象类（Class / Service / Component / ValueObject / Enum）：补全未实现的接口方法骨架
        let is_concrete_implementor = matches!(
            el.kind,
            SemanticKind::Class
                | SemanticKind::Service
                | SemanticKind::Component
                | SemanticKind::ValueObject
                | SemanticKind::Enum
        );
        if is_concrete_implementor {
            let concrete_parent_sigs = collect_concrete_parent_method_sigs(
                doc,
                el,
                &lookup_by_id,
                &lookup_by_name,
            );
            for (op, _iface_pkg) in realized_iface_ops {
                let mname = sanitize_identifier(&op.name);
                let mut params = Vec::with_capacity(op.params.len());
                let mut param_types_key = Vec::with_capacity(op.params.len());
                for (idx, p) in op.params.iter().enumerate() {
                    let pt = resolve_java_type(
                        &p.data_type,
                        &self_entry.java_package,
                        &lookup_by_name,
                        &mut imports,
                        &mut simple_name_owner,
                        false,
                        false,
                    );
                    let pname = if p.name.trim().is_empty() {
                        format!("arg{idx}")
                    } else {
                        sanitize_identifier(&p.name)
                    };
                    param_types_key.push(pt.clone());
                    params.push((pt, pname));
                }
                let sig_key = (mname.clone(), param_types_key);
                if record_accessor_sigs.contains(&sig_key)
                    || concrete_parent_sigs.contains(&sig_key)
                    || !seen_method_sigs.insert(sig_key)
                {
                    continue;
                }
                let ret_type = resolve_java_type(
                    &op.return_type,
                    &self_entry.java_package,
                    &lookup_by_name,
                    &mut imports,
                    &mut simple_name_owner,
                    false,
                    true,
                );
                methods.push(PlannedMethod {
                    visibility: Visibility::Public,
                    name: mname,
                    params,
                    return_type: ret_type,
                    is_override: true,
                });
            }
        }

        // 2.4 枚举常量清洗
        let mut enum_literals = Vec::new();
        let mut seen_lits = HashSet::new();
        for lit in &el.enum_literals {
            let cleaned = sanitize_enum_literal(lit);
            if seen_lits.insert(cleaned.clone()) {
                enum_literals.push(cleaned);
            }
        }

        // 2.5 渲染 Java 源码
        let source_code = render_java_file(
            doc,
            el,
            &self_entry.java_package,
            &self_entry.type_name,
            &imports,
            &extends_types,
            &implements_types,
            &fields,
            &methods,
            &enum_literals,
        );

        results.push(PlannedTypeModel {
            element_id: el.id.clone(),
            kind: el.kind,
            java_package: self_entry.java_package.clone(),
            type_name: self_entry.type_name.clone(),
            extends_fqns,
            implements_fqns,
            fields,
            methods,
            source_code,
        });
    }

    results
}

fn collect_realized_interface_operations(
    doc: &ProjectDocument,
    el: &SemanticElement,
) -> Vec<(OperationDef, String)> {
    let mut visited_ifaces: HashSet<String> = HashSet::new();
    let mut queue: Vec<String> = Vec::new();

    // 直接 Realization 的接口，以及通过 AbstractClass 父类继承链间接实现的接口
    let mut class_chain = vec![el.id.clone()];
    let mut visited_classes: HashSet<String> = HashSet::new();
    visited_classes.insert(el.id.clone());
    let mut cursor = Some(el.id.clone());
    while let Some(cid) = cursor {
        let mut next_parent = None;
        for rel in doc.relations.values() {
            if rel.source_id != cid {
                continue;
            }
            if rel.kind == RelationKind::Realization {
                if let Some(target) = doc.elements.get(&rel.target_id) {
                    if target.kind == SemanticKind::Interface && visited_ifaces.insert(target.id.clone())
                    {
                        queue.push(target.id.clone());
                    }
                }
            } else if rel.kind == RelationKind::Generalization {
                if let Some(parent) = doc.elements.get(&rel.target_id) {
                    if parent.kind == SemanticKind::AbstractClass
                        && visited_classes.insert(parent.id.clone())
                    {
                        class_chain.push(parent.id.clone());
                        next_parent = Some(parent.id.clone());
                    }
                }
            }
        }
        cursor = next_parent;
    }

    // 遍历接口的父接口（Generalization）
    let mut ordered_ifaces = Vec::new();
    let mut idx = 0;
    while idx < queue.len() {
        let iid = queue[idx].clone();
        idx += 1;
        ordered_ifaces.push(iid.clone());
        for rel in doc.relations.values() {
            if rel.source_id == iid && rel.kind == RelationKind::Generalization {
                if let Some(parent) = doc.elements.get(&rel.target_id) {
                    if parent.kind == SemanticKind::Interface
                        && visited_ifaces.insert(parent.id.clone())
                    {
                        queue.push(parent.id.clone());
                    }
                }
            }
        }
    }

    let mut ops = Vec::new();
    for iid in ordered_ifaces {
        if let Some(iface) = doc.elements.get(&iid) {
            for op in &iface.operations {
                ops.push((op.clone(), iface.package_id.clone().unwrap_or_default()));
            }
        }
    }
    ops
}

fn collect_concrete_parent_method_sigs(
    doc: &ProjectDocument,
    el: &SemanticElement,
    lookup_by_id: &HashMap<String, TypeLookupEntry>,
    lookup_by_name: &HashMap<String, Vec<TypeLookupEntry>>,
) -> HashSet<(String, Vec<String>)> {
    let mut sigs = HashSet::new();
    let mut visited = HashSet::new();
    visited.insert(el.id.clone());
    let mut cur = Some(el.id.clone());
    while let Some(cid) = cur {
        let mut next = None;
        for rel in doc.relations.values() {
            if rel.source_id == cid && rel.kind == RelationKind::Generalization {
                if let Some(parent) = doc.elements.get(&rel.target_id) {
                    if parent.kind != SemanticKind::Interface && visited.insert(parent.id.clone()) {
                        let parent_pkg = lookup_by_id
                            .get(&parent.id)
                            .map(|e| e.java_package.as_str())
                            .unwrap_or("");
                        let mut dummy_imports = BTreeSet::new();
                        let mut dummy_owner = HashMap::new();
                        for op in &parent.operations {
                            let sig = normalize_op_sig(
                                op,
                                parent_pkg,
                                lookup_by_name,
                                &mut dummy_imports,
                                &mut dummy_owner,
                            );
                            sigs.insert(sig);
                        }
                        next = Some(parent.id.clone());
                    }
                }
            }
        }
        cur = next;
    }
    sigs
}

fn normalize_op_sig(
    op: &OperationDef,
    pkg: &str,
    lookup_by_name: &HashMap<String, Vec<TypeLookupEntry>>,
    imports: &mut BTreeSet<String>,
    simple_name_owner: &mut HashMap<String, String>,
) -> (String, Vec<String>) {
    let mname = sanitize_identifier(&op.name);
    let params = op
        .params
        .iter()
        .map(|p| {
            resolve_java_type(
                &p.data_type,
                pkg,
                lookup_by_name,
                imports,
                simple_name_owner,
                false,
                false,
            )
        })
        .collect();
    (mname, params)
}

fn register_target_import(
    target: &TypeLookupEntry,
    current_pkg: &str,
    imports: &mut BTreeSet<String>,
    simple_name_owner: &mut HashMap<String, String>,
) -> String {
    if target.java_package == current_pkg || target.java_package.is_empty() {
        return target.type_name.clone();
    }
    match simple_name_owner.get(&target.type_name) {
        Some(existing_fqn) if existing_fqn != &target.fqn => target.fqn.clone(),
        _ => {
            simple_name_owner.insert(target.type_name.clone(), target.fqn.clone());
            imports.insert(target.fqn.clone());
            target.type_name.clone()
        }
    }
}

fn resolve_attribute_type(
    attr: &AttributeDef,
    current_pkg: &str,
    lookup_by_name: &HashMap<String, Vec<TypeLookupEntry>>,
    imports: &mut BTreeSet<String>,
    simple_name_owner: &mut HashMap<String, String>,
) -> String {
    let mult = attr.multiplicity.as_deref().map(str::trim).unwrap_or("");
    let is_many = mult.contains('*') || mult.to_ascii_lowercase().contains("many");
    let is_opt = mult == "0..1" || mult.eq_ignore_ascii_case("optional");

    let raw_trimmed = attr.data_type.trim();
    let already_wrapped = raw_trimmed.starts_with("List<")
        || raw_trimmed.starts_with("Set<")
        || raw_trimmed.starts_with("Optional<");

    let inner = resolve_java_type(
        raw_trimmed,
        current_pkg,
        lookup_by_name,
        imports,
        simple_name_owner,
        (is_many || is_opt) && !already_wrapped,
        false,
    );
    if !already_wrapped {
        wrap_multiplicity_type(&inner, attr.multiplicity.as_deref(), imports)
    } else {
        inner
    }
}

fn wrap_multiplicity_type(
    inner_type: &str,
    multiplicity: Option<&str>,
    imports: &mut BTreeSet<String>,
) -> String {
    let Some(mult) = multiplicity.map(str::trim).filter(|s| !s.is_empty()) else {
        return inner_type.to_string();
    };
    let lower = mult.to_ascii_lowercase();
    if lower.contains('*') || lower.contains("many") {
        imports.insert("java.util.List".to_string());
        format!("List<{}>", box_primitive(inner_type))
    } else if lower == "0..1" || lower == "optional" {
        imports.insert("java.util.Optional".to_string());
        format!("Optional<{}>", box_primitive(inner_type))
    } else {
        inner_type.to_string()
    }
}

fn box_primitive(ty: &str) -> &str {
    match ty {
        "int" => "Integer",
        "long" => "Long",
        "boolean" => "Boolean",
        "double" => "Double",
        "float" => "Float",
        "short" => "Short",
        "byte" => "Byte",
        "char" => "Character",
        other => other,
    }
}

fn resolve_java_type(
    raw: &str,
    current_pkg: &str,
    lookup_by_name: &HashMap<String, Vec<TypeLookupEntry>>,
    imports: &mut BTreeSet<String>,
    simple_name_owner: &mut HashMap<String, String>,
    in_generic: bool,
    allow_void: bool,
) -> String {
    let mut trimmed = raw.trim();
    if trimmed.is_empty() {
        return if allow_void {
            "void".to_string()
        } else {
            "Object".to_string()
        };
    }

    // 处理数组后缀 []
    let mut array_suffix = String::new();
    while let Some(stripped) = trimmed.strip_suffix("[]") {
        array_suffix.push_str("[]");
        trimmed = stripped.trim();
    }

    // 处理泛型 Outer<A, B>
    if let (Some(lt), Some(gt)) = (trimmed.find('<'), trimmed.rfind('>')) {
        if gt > lt {
            let outer_raw = trimmed[..lt].trim();
            let inner_raw = trimmed[lt + 1..gt].trim();
            let outer = match outer_raw.to_ascii_lowercase().as_str() {
                "list" | "arraylist" => {
                    imports.insert("java.util.List".to_string());
                    "List".to_string()
                }
                "set" | "hashset" => {
                    imports.insert("java.util.Set".to_string());
                    "Set".to_string()
                }
                "map" | "hashmap" => {
                    imports.insert("java.util.Map".to_string());
                    "Map".to_string()
                }
                "optional" => {
                    imports.insert("java.util.Optional".to_string());
                    "Optional".to_string()
                }
                "collection" => {
                    imports.insert("java.util.Collection".to_string());
                    "Collection".to_string()
                }
                _ => resolve_java_type(
                    outer_raw,
                    current_pkg,
                    lookup_by_name,
                    imports,
                    simple_name_owner,
                    false,
                    false,
                ),
            };
            let args: Vec<String> = split_top_level_comma(inner_raw)
                .into_iter()
                .map(|arg| {
                    resolve_java_type(
                        arg,
                        current_pkg,
                        lookup_by_name,
                        imports,
                        simple_name_owner,
                        true,
                        false,
                    )
                })
                .collect();
            return format!("{outer}<{}>{array_suffix}", args.join(", "));
        }
    }

    // 标量与标准 JDK 类型映射
    let lower = trimmed.to_ascii_lowercase();
    let mapped = match lower.as_str() {
        "decimal" | "bigdecimal" | "numeric" | "money" => {
            imports.insert("java.math.BigDecimal".to_string());
            Some("BigDecimal".to_string())
        }
        "datetime" | "timestamp" | "localdatetime" => {
            imports.insert("java.time.LocalDateTime".to_string());
            Some("LocalDateTime".to_string())
        }
        "date" | "localdate" => {
            imports.insert("java.time.LocalDate".to_string());
            Some("LocalDate".to_string())
        }
        "time" | "localtime" => {
            imports.insert("java.time.LocalTime".to_string());
            Some("LocalTime".to_string())
        }
        "instant" => {
            imports.insert("java.time.Instant".to_string());
            Some("Instant".to_string())
        }
        "uuid" => {
            imports.insert("java.util.UUID".to_string());
            Some("UUID".to_string())
        }
        "int" | "integer" | "int32" => Some(if in_generic && array_suffix.is_empty() {
            "Integer".to_string()
        } else {
            "int".to_string()
        }),
        "long" | "int64" | "bigint" => Some(if in_generic && array_suffix.is_empty() {
            "Long".to_string()
        } else {
            "long".to_string()
        }),
        "bool" | "boolean" => Some(if in_generic && array_suffix.is_empty() {
            "Boolean".to_string()
        } else {
            "boolean".to_string()
        }),
        "float" => Some(if in_generic && array_suffix.is_empty() {
            "Float".to_string()
        } else {
            "float".to_string()
        }),
        "double" | "real" | "number" => Some(if in_generic && array_suffix.is_empty() {
            "Double".to_string()
        } else {
            "double".to_string()
        }),
        "short" => Some(if in_generic && array_suffix.is_empty() {
            "Short".to_string()
        } else {
            "short".to_string()
        }),
        "byte" => Some(if in_generic && array_suffix.is_empty() {
            "Byte".to_string()
        } else {
            "byte".to_string()
        }),
        "char" | "character" => Some(if in_generic && array_suffix.is_empty() {
            "Character".to_string()
        } else {
            "char".to_string()
        }),
        "string" | "str" | "text" | "varchar" => Some("String".to_string()),
        "void" | "unit" => Some(if allow_void && array_suffix.is_empty() {
            "void".to_string()
        } else {
            "Void".to_string()
        }),
        "object" => Some("Object".to_string()),
        "list" => {
            imports.insert("java.util.List".to_string());
            Some("List".to_string())
        }
        "set" => {
            imports.insert("java.util.Set".to_string());
            Some("Set".to_string())
        }
        "map" => {
            imports.insert("java.util.Map".to_string());
            Some("Map".to_string())
        }
        "optional" => {
            imports.insert("java.util.Optional".to_string());
            Some("Optional".to_string())
        }
        _ => None,
    };
    if let Some(m) = mapped {
        return format!("{m}{array_suffix}");
    }

    // 全限定类名（如 java.math.BigDecimal 或 com.foo.Bar）
    if trimmed.contains('.') {
        if let Some(simple) = trimmed.rsplit('.').next() {
            if !trimmed.starts_with("java.lang.") {
                imports.insert(trimmed.to_string());
            }
            return format!("{simple}{array_suffix}");
        }
    }

    // 查找模型内部目标类型并处理跨包 import
    let sanitized = sanitize_type_name(trimmed);
    if let Some(candidates) = lookup_by_name
        .get(trimmed)
        .or_else(|| lookup_by_name.get(&sanitized))
    {
        let chosen = candidates
            .iter()
            .find(|c| c.java_package == current_pkg)
            .unwrap_or(&candidates[0]);
        let ref_name =
            register_target_import(chosen, current_pkg, imports, simple_name_owner);
        return format!("{ref_name}{array_suffix}");
    }

    format!("{sanitized}{array_suffix}")
}

pub(crate) fn split_top_level_comma(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(input[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn render_java_file(
    doc: &ProjectDocument,
    el: &SemanticElement,
    java_package: &str,
    type_name: &str,
    imports: &BTreeSet<String>,
    extends_types: &[String],
    implements_types: &[String],
    fields: &[PlannedMemberField],
    methods: &[PlannedMethod],
    enum_literals: &[String],
) -> String {
    let mut out = String::new();
    if !java_package.is_empty() {
        out.push_str(&format!("package {java_package};\n\n"));
    }

    if !imports.is_empty() {
        for imp in imports {
            out.push_str(&format!("import {imp};\n"));
        }
        out.push('\n');
    }

    // 类顶部 Javadoc 契约
    out.push_str("/**\n");
    let summary = if el.description.trim().is_empty() {
        el.name.trim()
    } else {
        el.description.trim()
    };
    for line in summary.lines() {
        out.push_str(&format!(" * {}\n", line.trim().replace("*/", "* /")));
    }
    out.push_str(" *\n");
    out.push_str(&format!(" * @modelElement {}\n", el.id));
    if !el.requirement_ids.is_empty() {
        let req_labels: Vec<String> = el
            .requirement_ids
            .iter()
            .map(|rid| {
                doc.requirements
                    .get(rid)
                    .map(|r| r.code.clone())
                    .unwrap_or_else(|| rid.clone())
            })
            .collect();
        out.push_str(&format!(" * @requirements {}\n", req_labels.join(", ")));
    }
    if let Some(state_summary) = summarize_element_states(doc, el) {
        out.push_str(&format!(" * @states {state_summary}\n"));
    }
    out.push_str(" */\n");

    match el.kind {
        SemanticKind::ValueObject => {
            let comps: Vec<String> = fields
                .iter()
                .map(|f| format!("{} {}", f.java_type, f.name))
                .collect();
            let impl_clause = if implements_types.is_empty() {
                String::new()
            } else {
                format!(" implements {}", implements_types.join(", "))
            };
            out.push_str(&format!(
                "public record {type_name}({}){impl_clause} {{\n",
                comps.join(", ")
            ));
            for (idx, m) in methods.iter().enumerate() {
                if idx > 0 {
                    out.push('\n');
                }
                render_concrete_method(&mut out, m);
            }
            out.push_str("}\n");
        }
        SemanticKind::Enum => {
            let impl_clause = if implements_types.is_empty() {
                String::new()
            } else {
                format!(" implements {}", implements_types.join(", "))
            };
            out.push_str(&format!("public enum {type_name}{impl_clause} {{\n"));
            if enum_literals.is_empty() {
                out.push_str("    ;\n");
            } else {
                out.push_str(&format!("    {};\n", enum_literals.join(", ")));
            }
            for f in fields {
                let vis = visibility_prefix(f.visibility);
                if let Some(dv) = &f.default_value {
                    out.push_str(&format!("\n    {vis}{} {} = {dv};", f.java_type, f.name));
                } else {
                    out.push_str(&format!("\n    {vis}{} {};", f.java_type, f.name));
                }
            }
            if !fields.is_empty() {
                out.push('\n');
            }
            for m in methods {
                out.push('\n');
                render_concrete_method(&mut out, m);
            }
            out.push_str("}\n");
        }
        SemanticKind::Interface => {
            let ext_clause = if extends_types.is_empty() {
                String::new()
            } else {
                format!(" extends {}", extends_types.join(", "))
            };
            out.push_str(&format!("public interface {type_name}{ext_clause} {{\n"));
            for f in fields {
                let dv = f
                    .default_value
                    .clone()
                    .unwrap_or_else(|| default_java_literal(&f.java_type));
                out.push_str(&format!("    {} {} = {dv};\n", f.java_type, f.name));
            }
            if !fields.is_empty() && !methods.is_empty() {
                out.push('\n');
            }
            for m in methods {
                let params: Vec<String> = m
                    .params
                    .iter()
                    .map(|(ty, name)| format!("{ty} {name}"))
                    .collect();
                out.push_str(&format!(
                    "    {} {}({});\n",
                    m.return_type,
                    m.name,
                    params.join(", ")
                ));
            }
            out.push_str("}\n");
        }
        _ => {
            let abstract_kw = if el.kind == SemanticKind::AbstractClass {
                "abstract "
            } else {
                ""
            };
            let ext_clause = if extends_types.is_empty() {
                String::new()
            } else {
                format!(" extends {}", extends_types[0])
            };
            let impl_clause = if implements_types.is_empty() {
                String::new()
            } else {
                format!(" implements {}", implements_types.join(", "))
            };
            out.push_str(&format!(
                "public {abstract_kw}class {type_name}{ext_clause}{impl_clause} {{\n"
            ));
            for f in fields {
                let vis = visibility_prefix(f.visibility);
                if let Some(dv) = &f.default_value {
                    out.push_str(&format!("    {vis}{} {} = {dv};\n", f.java_type, f.name));
                } else {
                    out.push_str(&format!("    {vis}{} {};\n", f.java_type, f.name));
                }
            }
            for (idx, m) in methods.iter().enumerate() {
                if idx > 0 || !fields.is_empty() {
                    out.push('\n');
                }
                render_concrete_method(&mut out, m);
            }
            out.push_str("}\n");
        }
    }

    out
}

fn render_concrete_method(out: &mut String, m: &PlannedMethod) {
    if m.is_override {
        out.push_str("    @Override\n");
    }
    let vis = visibility_prefix(m.visibility);
    let params: Vec<String> = m
        .params
        .iter()
        .map(|(ty, name)| format!("{ty} {name}"))
        .collect();
    out.push_str(&format!(
        "    {vis}{} {}({}) {{\n",
        m.return_type,
        m.name,
        params.join(", ")
    ));
    out.push_str(
        "        throw new UnsupportedOperationException(\"TODO: implement per model\");\n",
    );
    out.push_str("    }\n");
}

fn visibility_prefix(v: Visibility) -> &'static str {
    match v {
        Visibility::Public => "public ",
        Visibility::Private => "private ",
        Visibility::Protected => "protected ",
        Visibility::Package => "",
    }
}

fn sanitize_java_literal(raw: &str, java_type: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if t == "null" || t == "true" || t == "false" {
        return Some(t.to_string());
    }
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 3)
    {
        return Some(t.to_string());
    }
    if t.parse::<i64>().is_ok() || t.parse::<f64>().is_ok() {
        if java_type == "long" && !t.ends_with('L') && t.parse::<i64>().is_ok() {
            return Some(format!("{t}L"));
        }
        return Some(t.to_string());
    }
    if java_type == "String" {
        let escaped = t.replace('\\', "\\\\").replace('"', "\\\"");
        return Some(format!("\"{escaped}\""));
    }
    None
}

fn default_java_literal(java_type: &str) -> String {
    match java_type {
        "int" | "short" | "byte" => "0".to_string(),
        "long" => "0L".to_string(),
        "float" => "0.0f".to_string(),
        "double" => "0.0d".to_string(),
        "boolean" => "false".to_string(),
        "char" => "'\\0'".to_string(),
        _ => "null".to_string(),
    }
}

fn summarize_element_states(doc: &ProjectDocument, el: &SemanticElement) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(sb) = &el.state_behaviors {
        if let Some(e) = &sb.entry {
            parts.push(format!("entry={e}"));
        }
        if let Some(d) = &sb.do_activity {
            parts.push(format!("do={d}"));
        }
        if let Some(x) = &sb.exit {
            parts.push(format!("exit={x}"));
        }
    }
    for diag in doc.diagrams.values() {
        if diag.kind == DiagramKind::StateMachine
            && diag.owner_element_id.as_deref() == Some(el.id.as_str())
        {
            let state_names: Vec<String> = diag
                .nodes
                .iter()
                .filter_map(|n| n.element_id.as_ref().and_then(|eid| doc.elements.get(eid)))
                .filter(|s| matches!(s.kind, SemanticKind::State))
                .map(|s| s.name.clone())
                .collect();
            if !state_names.is_empty() {
                parts.push(format!("[{}]", state_names.join(" -> ")));
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("; "))
    }
}

// ============================================================================
// 包路径与标识符清洗映射
// ============================================================================

fn resolve_element_package(
    doc: &ProjectDocument,
    package_id: Option<&str>,
    opts: &JavaCodeOptions,
) -> String {
    let mut segments: Vec<String> = Vec::new();

    if let Some(base) = opts.base_package.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        for part in base.split('.') {
            let cleaned = sanitize_package_segment(part);
            if !cleaned.is_empty() {
                segments.push(cleaned);
            }
        }
    }

    if let Some(pid) = package_id {
        let mut chain = Vec::new();
        let mut visited = HashSet::new();
        let mut cur = Some(pid);
        while let Some(id) = cur {
            if !visited.insert(id.to_string()) {
                break;
            }
            if let Some(pkg) = doc.packages.iter().find(|p| p.id == id) {
                chain.push(pkg.name.as_str());
                cur = pkg.parent_id.as_deref();
            } else {
                break;
            }
        }
        chain.reverse();
        for pkg_name in chain {
            for part in pkg_name.split(['.', '/']) {
                let cleaned = sanitize_package_segment(part);
                if !cleaned.is_empty() {
                    segments.push(cleaned);
                }
            }
        }
    } else if segments.is_empty() {
        segments.push("app".to_string());
    }

    if segments.is_empty() {
        "app".to_string()
    } else {
        segments.join(".")
    }
}

fn sanitize_package_segment(raw: &str) -> String {
    let mut s = raw.trim();
    if s.is_empty() {
        return String::new();
    }

    // 剥离前置编号，如 "01_", "03-", "1."
    loop {
        let digit_count = s.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digit_count > 0 {
            let rest = &s[digit_count..];
            if let Some(stripped) = rest.strip_prefix(['_', '-', '.']) {
                s = stripped.trim_start();
                continue;
            }
            if rest.starts_with(char::is_whitespace) {
                s = rest.trim_start();
                continue;
            }
        }
        break;
    }

    if s.is_empty() {
        return hash_pkg_segment(raw);
    }

    // 优先检查精确中文架构映射词
    if let Some(mapped) = match_exact_zh_pkg(s) {
        return ensure_non_keyword_pkg(mapped);
    }

    // 提取其中的合法 ASCII 标识符部分（如 "03_domain" -> "domain"）
    let mut ascii_buf = String::new();
    let mut has_ascii_alpha = false;
    for ch in s.chars() {
        if ch.is_ascii_alphabetic() {
            has_ascii_alpha = true;
            ascii_buf.push(ch.to_ascii_lowercase());
        } else if ch.is_ascii_digit() || ch == '_' {
            ascii_buf.push(ch);
        } else if ch == '-' || ch.is_whitespace() {
            ascii_buf.push('_');
        }
    }

    if has_ascii_alpha {
        let collapsed: Vec<&str> = ascii_buf
            .split('_')
            .filter(|part| !part.is_empty())
            .collect();
        let mut joined = collapsed.join("_");
        if joined.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            joined = format!("p_{joined}");
        }
        return ensure_non_keyword_pkg(&joined);
    }

    // 若无英文标识，检查是否包含常见中文架构词
    if let Some(mapped) = match_contains_zh_pkg(s) {
        return ensure_non_keyword_pkg(&mapped);
    }

    hash_pkg_segment(s)
}

fn match_exact_zh_pkg(s: &str) -> Option<&'static str> {
    match s {
        "需求" => Some("requirement"),
        "用例" => Some("usecase"),
        "领域" => Some("domain"),
        "应用" => Some("application"),
        "服务" => Some("service"),
        "接口" | "端口" => Some("port"),
        "持久化" | "基础设施" | "数据" => Some("infrastructure"),
        "架构" => Some("architecture"),
        "订单" => Some("order"),
        "仓储" => Some("wms"),
        _ => None,
    }
}

fn match_contains_zh_pkg(s: &str) -> Option<String> {
    const MAPPINGS: &[(&str, &str)] = &[
        ("基础设施", "infrastructure"),
        ("持久化", "infrastructure"),
        ("需求", "requirement"),
        ("用例", "usecase"),
        ("领域", "domain"),
        ("应用", "application"),
        ("服务", "service"),
        ("接口", "port"),
        ("端口", "port"),
        ("数据", "infrastructure"),
        ("架构", "architecture"),
        ("订单", "order"),
        ("仓储", "wms"),
    ];
    let mut hits: Vec<&'static str> = Vec::new();
    for &(zh, en) in MAPPINGS {
        if s.contains(zh) && !hits.contains(&en) {
            hits.push(en);
        }
    }
    if hits.is_empty() {
        None
    } else {
        Some(hits.join("_"))
    }
}

fn hash_pkg_segment(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.trim().as_bytes());
    let digest = hasher.finalize();
    format!(
        "pkg_{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3]
    )
}

fn ensure_non_keyword_pkg(seg: &str) -> String {
    if is_java_keyword(seg) {
        format!("{seg}_pkg")
    } else {
        seg.to_string()
    }
}

fn sanitize_type_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "UnnamedType".to_string();
    }
    let mut result = String::new();
    let mut cap_next = true;
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            if cap_next {
                result.push(ch.to_ascii_uppercase());
                cap_next = false;
            } else {
                result.push(ch);
            }
        } else if ch == '_' {
            cap_next = true;
        } else {
            cap_next = true;
        }
    }
    if result.is_empty() {
        let mut hasher = Sha256::new();
        hasher.update(trimmed.as_bytes());
        let d = hasher.finalize();
        return format!("Type_{:02x}{:02x}{:02x}{:02x}", d[0], d[1], d[2], d[3]);
    }
    if result.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        result = format!("Type{result}");
    }
    if is_java_keyword(&result) {
        result.push_str("Type");
    }
    result
}

fn sanitize_identifier(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "unnamed".to_string();
    }
    let mut result = String::new();
    let mut cap_next = false;
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            if cap_next && ch.is_ascii_alphabetic() {
                result.push(ch.to_ascii_uppercase());
                cap_next = false;
            } else {
                result.push(ch);
                cap_next = false;
            }
        } else {
            cap_next = !result.is_empty();
        }
    }
    if result.is_empty() || result == "_" {
        let mut hasher = Sha256::new();
        hasher.update(trimmed.as_bytes());
        let d = hasher.finalize();
        return format!("id_{:02x}{:02x}{:02x}", d[0], d[1], d[2]);
    }
    if result.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        result = format!("v_{result}");
    }
    if is_java_keyword(&result) {
        result.push('_');
    }
    result
}

fn sanitize_enum_literal(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "UNKNOWN".to_string();
    }
    let mut out = String::new();
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        } else if ch == '_' || ch == '-' || ch.is_whitespace() {
            if !out.ends_with('_') && !out.is_empty() {
                out.push('_');
            }
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        let mut hasher = Sha256::new();
        hasher.update(trimmed.as_bytes());
        let d = hasher.finalize();
        return format!("VAL_{:02x}{:02x}{:02x}", d[0], d[1], d[2]);
    }
    if out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("E_{out}")
    } else if is_java_keyword(&out) {
        format!("{out}_VALUE")
    } else {
        out
    }
}

fn to_lower_camel(type_name: &str) -> String {
    let mut chars = type_name.chars();
    let Some(first) = chars.next() else {
        return "item".to_string();
    };
    let candidate = format!("{}{}", first.to_ascii_lowercase(), chars.as_str());
    sanitize_identifier(&candidate)
}

fn is_java_keyword(s: &str) -> bool {
    matches!(
        s,
        "abstract"
            | "assert"
            | "boolean"
            | "break"
            | "byte"
            | "case"
            | "catch"
            | "char"
            | "class"
            | "const"
            | "continue"
            | "default"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "extends"
            | "final"
            | "finally"
            | "float"
            | "for"
            | "goto"
            | "if"
            | "implements"
            | "import"
            | "instanceof"
            | "int"
            | "interface"
            | "long"
            | "native"
            | "new"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "return"
            | "short"
            | "static"
            | "strictfp"
            | "super"
            | "switch"
            | "synchronized"
            | "this"
            | "throw"
            | "throws"
            | "transient"
            | "try"
            | "void"
            | "volatile"
            | "while"
            | "true"
            | "false"
            | "null"
            | "var"
            | "yield"
            | "record"
            | "sealed"
            | "permits"
            | "non-sealed"
            | "_"
    )
}

// ============================================================================
// 纯 Rust Java 结构扫描器
// ============================================================================

fn scan_java_directory(src_dir: &Path) -> Result<Vec<ParsedJavaType>, ProjectError> {
    if !src_dir.exists() {
        return Err(ProjectError::NotFound(format!(
            "Java 源码目录不存在: {}",
            src_dir.display()
        )));
    }
    let mut files = Vec::new();
    collect_java_files_recursive(src_dir, src_dir, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut parsed = Vec::new();
    for (rel_path, abs_path) in files {
        let content = fs::read_to_string(&abs_path)?;
        parsed.extend(parse_java_source(&rel_path, &content));
    }
    Ok(parsed)
}

pub(crate) fn collect_java_files_recursive(
    root: &Path,
    cur: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), ProjectError> {
    for entry in fs::read_dir(cur)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_java_files_recursive(root, &path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("java") {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, path));
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct StrippedSource {
    code: String,
    /// `(char_byte_offset_in_code, model_element_id)`：Javadoc 中提取的 `@modelElement`
    javadoc_anchors: Vec<(usize, String)>,
}

/// 屏蔽行注释、块注释、字符字面量、双引号字符串与 `"""..."""` 文本块，
/// 同时从紧贴顶层声明前的 Javadoc 提取 `@modelElement <id>`。
fn strip_comments_and_literals(src: &str) -> StrippedSource {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut anchors = Vec::new();
    let mut i = 0usize;

    while i < len {
        // 1. 行注释 //
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push(' ');
            continue;
        }
        // 2. 块注释 /* ... */ 或 /** ... */
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let is_javadoc = i + 2 < len && bytes[i + 2] == b'*';
            let start = i + 2;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            let end = i.min(len);
            if is_javadoc {
                let raw_doc = &src[start..end];
                if let Some(el_id) = extract_model_element_tag(raw_doc) {
                    anchors.push((out.len(), el_id));
                }
            }
            if i + 1 < len {
                i += 2;
            } else {
                i = len;
            }
            out.push(' ');
            continue;
        }
        // 3. 文本块 """ ... """
        if i + 2 < len && bytes[i] == b'"' && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' {
            i += 3;
            while i < len {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if i + 2 < len && bytes[i] == b'"' && bytes[i + 1] == b'"' && bytes[i + 2] == b'"'
                {
                    i += 3;
                    break;
                }
                i += 1;
            }
            out.push_str("\"\"");
            continue;
        }
        // 4. 普通双引号字符串 "..."
        if bytes[i] == b'"' {
            i += 1;
            while i < len {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push_str("\"\"");
            continue;
        }
        // 5. 字符字面量 '...'
        if bytes[i] == b'\'' {
            i += 1;
            while i < len {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if bytes[i] == b'\'' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push_str("''");
            continue;
        }

        // 保留普通 UTF-8 字符
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    StrippedSource {
        code: out,
        javadoc_anchors: anchors,
    }
}

fn extract_model_element_tag(javadoc: &str) -> Option<String> {
    for line in javadoc.lines() {
        let trimmed = line.trim().trim_start_matches('*').trim();
        if let Some(rest) = trimmed.strip_prefix("@modelElement") {
            let id = rest.split_whitespace().next().unwrap_or("").trim();
            if !id.is_empty() {
                return Some(id.to_string());
            }
        }
    }
    None
}

fn parse_java_source(relative_path: &str, src: &str) -> Vec<ParsedJavaType> {
    let stripped = strip_comments_and_literals(src);
    let code = stripped.code.as_str();
    let bytes = code.as_bytes();
    let len = bytes.len();

    let mut java_package = String::new();
    let mut imports = Vec::new();
    let mut types = Vec::new();

    let mut pos = 0usize;
    let mut last_anchor_cursor = 0usize;

    while pos < len {
        pos = skip_ws(code, pos);
        if pos >= len {
            break;
        }

        // 跳过包级或类型级注解 @Anno(...)
        if bytes[pos] == b'@' {
            pos = skip_annotation(code, pos);
            continue;
        }

        // package 声明
        if starts_with_kw(code, pos, "package") {
            if let Some(semi) = code[pos..].find(';') {
                let pkg = code[pos + "package".len()..pos + semi].trim();
                java_package = pkg.split_whitespace().collect::<String>();
                pos += semi + 1;
                last_anchor_cursor = pos;
                continue;
            }
        }

        // import 声明
        if starts_with_kw(code, pos, "import") {
            if let Some(semi) = code[pos..].find(';') {
                let mut imp = code[pos + "import".len()..pos + semi].trim();
                if let Some(rest) = imp.strip_prefix("static") {
                    imp = rest.trim();
                }
                let cleaned = imp.split_whitespace().collect::<String>();
                if !cleaned.is_empty() {
                    imports.push(cleaned);
                }
                pos += semi + 1;
                last_anchor_cursor = pos;
                continue;
            }
        }

        // 孤立分号
        if bytes[pos] == b';' {
            pos += 1;
            continue;
        }

        // 尝试读取顶层类型声明（直到 `{` 或 `;`）
        let header_start = pos;
        if let Some((type_decl_end, brace_pos)) = find_top_level_header_end(code, pos) {
            let header = code[header_start..type_decl_end].trim();
            if bytes[brace_pos] == b'{' {
                let body_end = find_matching_brace(code, brace_pos);
                let body = &code[brace_pos + 1..body_end];

                if let Some(mut parsed) =
                    parse_type_header_and_body(relative_path, &java_package, &imports, header, body)
                {
                    // 查找距离该类型声明最近的 Javadoc @modelElement 标签
                    parsed.model_element_id = stripped
                        .javadoc_anchors
                        .iter()
                        .rfind(|(off, _)| *off >= last_anchor_cursor && *off <= header_start)
                        .map(|(_, id)| id.clone());
                    types.push(parsed);
                }
                pos = (body_end + 1).min(len);
                last_anchor_cursor = pos;
                continue;
            } else {
                pos = (type_decl_end + 1).min(len);
                last_anchor_cursor = pos;
                continue;
            }
        } else {
            break;
        }
    }

    types
}

fn find_top_level_header_end(code: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = code.as_bytes();
    let mut i = start;
    let mut paren = 0usize;
    let mut angle = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'<' => angle += 1,
            b'>' => angle = angle.saturating_sub(1),
            b'{' | b';' if paren == 0 && angle == 0 => return Some((i, i)),
            _ => {}
        }
        i += 1;
    }
    None
}

fn parse_type_header_and_body(
    relative_path: &str,
    java_package: &str,
    imports: &[String],
    header: &str,
    body: &str,
) -> Option<ParsedJavaType> {
    let cleaned_header = strip_annotations_in_slice(header);
    let tokens = tokenize_header(&cleaned_header);

    let mut is_abstract = false;
    let mut kind_opt = None;
    let mut kind_idx = 0usize;

    for (idx, tok) in tokens.iter().enumerate() {
        match tok.as_str() {
            "abstract" => is_abstract = true,
            "class" => {
                kind_opt = Some(if is_abstract {
                    ParsedTypeKind::AbstractClass
                } else {
                    ParsedTypeKind::Class
                });
                kind_idx = idx;
                break;
            }
            "interface" => {
                kind_opt = Some(ParsedTypeKind::Interface);
                kind_idx = idx;
                break;
            }
            "enum" => {
                kind_opt = Some(ParsedTypeKind::Enum);
                kind_idx = idx;
                break;
            }
            "record" => {
                kind_opt = Some(ParsedTypeKind::Record);
                kind_idx = idx;
                break;
            }
            _ => {}
        }
    }

    let kind = kind_opt?;
    let name_tok = tokens.get(kind_idx + 1)?;
    let type_name = strip_generics_and_parens(name_tok);
    if type_name.is_empty() {
        return None;
    }

    // 如果是 record，解析其 Header 参数列表作为字段
    let mut fields = Vec::new();
    if kind == ParsedTypeKind::Record {
        if let Some(rec_params) = extract_record_components(&cleaned_header, &type_name) {
            for (ty, name) in rec_params {
                fields.push(ParsedField {
                    visibility: Visibility::Private,
                    is_static: false,
                    name,
                    raw_type: ty,
                });
            }
        }
    }

    // 解析 extends / implements（忽略 permits）
    let mut extends_list = Vec::new();
    let mut implements_list = Vec::new();

    #[derive(Copy, Clone, PartialEq, Eq)]
    enum Clause {
        None,
        Extends,
        Implements,
        Permits,
    }
    let mut cur_clause = Clause::None;
    let mut buf = String::new();
    let flush_clause = |clause: Clause,
                        buf: &mut String,
                        ext: &mut Vec<String>,
                        imp: &mut Vec<String>| {
        let s = buf.trim();
        if s.is_empty() {
            buf.clear();
            return;
        }
        for part in split_top_level_comma(s) {
            let tname = strip_generics_and_parens(part).trim().to_string();
            if !tname.is_empty() {
                match clause {
                    Clause::Extends => ext.push(tname),
                    Clause::Implements => imp.push(tname),
                    _ => {}
                }
            }
        }
        buf.clear();
    };

    for tok in tokens.iter().skip(kind_idx + 2) {
        // 跳过 record 的 (...) 头部
        if tok.starts_with('(') {
            continue;
        }
        match tok.as_str() {
            "extends" => {
                flush_clause(cur_clause, &mut buf, &mut extends_list, &mut implements_list);
                cur_clause = Clause::Extends;
            }
            "implements" => {
                flush_clause(cur_clause, &mut buf, &mut extends_list, &mut implements_list);
                cur_clause = Clause::Implements;
            }
            "permits" => {
                flush_clause(cur_clause, &mut buf, &mut extends_list, &mut implements_list);
                cur_clause = Clause::Permits;
            }
            _ => {
                if cur_clause != Clause::None && cur_clause != Clause::Permits {
                    if !buf.is_empty() {
                        buf.push(' ');
                    }
                    buf.push_str(tok);
                }
            }
        }
    }
    flush_clause(cur_clause, &mut buf, &mut extends_list, &mut implements_list);

    let (body_fields, methods, enum_literals) = parse_type_body(body, kind, &type_name);
    fields.extend(body_fields);

    Some(ParsedJavaType {
        relative_path: relative_path.to_string(),
        java_package: java_package.to_string(),
        imports: imports.to_vec(),
        model_element_id: None,
        kind,
        name: type_name,
        extends_list,
        implements_list,
        fields,
        methods,
        enum_literals,
    })
}

fn parse_type_body(
    body: &str,
    kind: ParsedTypeKind,
    owner_name: &str,
) -> (Vec<ParsedField>, Vec<ParsedMethod>, Vec<String>) {
    let mut fields = Vec::new();
    let mut methods = Vec::new();
    let mut enum_literals = Vec::new();

    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;

    // 如果是 Enum，先解析枚举常量列表直到第一个顶层 `;` 或结尾
    if kind == ParsedTypeKind::Enum {
        let mut paren = 0usize;
        let mut brace = 0usize;
        let mut semi_or_end = len;
        let mut i = 0usize;
        while i < len {
            match bytes[i] {
                b'(' => paren += 1,
                b')' => paren = paren.saturating_sub(1),
                b'{' => brace += 1,
                b'}' => brace = brace.saturating_sub(1),
                b';' if paren == 0 && brace == 0 => {
                    semi_or_end = i;
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        let enum_head = &body[..semi_or_end];
        for part in split_top_level_comma_with_brackets(enum_head) {
            let cleaned = strip_annotations_in_slice(part);
            let ident = cleaned
                .split(|c: char| c == '(' || c == '{' || c.is_whitespace())
                .find(|s| !s.is_empty())
                .unwrap_or("")
                .trim();
            if !ident.is_empty() {
                enum_literals.push(ident.to_string());
            }
        }
        pos = if semi_or_end < len {
            semi_or_end + 1
        } else {
            len
        };
    }

    while pos < len {
        pos = skip_ws(body, pos);
        if pos >= len {
            break;
        }
        if bytes[pos] == b'@' {
            pos = skip_annotation(body, pos);
            continue;
        }
        if bytes[pos] == b';' {
            pos += 1;
            continue;
        }
        // 静态或实例初始化块 { ... } / static { ... }
        if bytes[pos] == b'{' {
            let end = find_matching_brace(body, pos);
            pos = (end + 1).min(len);
            continue;
        }
        if starts_with_kw(body, pos, "static") {
            let after_static = skip_ws(body, pos + "static".len());
            if after_static < len && bytes[after_static] == b'{' {
                let end = find_matching_brace(body, after_static);
                pos = (end + 1).min(len);
                continue;
            }
        }

        // 扫描成员头直到顶层 `;` 或 `{`
        let stmt_start = pos;
        let Some((end_pos, delim)) = find_member_delimiter(body, stmt_start) else {
            break;
        };
        let header_slice = body[stmt_start..end_pos].trim();

        if delim == b'{' {
            let block_end = find_matching_brace(body, end_pos);
            pos = (block_end + 1).min(len);

            // 如果是嵌套内部类型（class/interface/enum/record），直接跳过
            if contains_type_keyword(header_slice) {
                continue;
            }
            if let Some(m) = parse_method_signature(header_slice, owner_name) {
                methods.push(m);
            }
        } else {
            pos = (end_pos + 1).min(len);
            if contains_type_keyword(header_slice) {
                continue;
            }
            // 接口抽象方法或 abstract 方法以 `;` 结尾（含 `(` 且在 `=` 前）
            if looks_like_method_header(header_slice) {
                if let Some(m) = parse_method_signature(header_slice, owner_name) {
                    methods.push(m);
                }
            } else {
                fields.extend(parse_field_declaration(header_slice));
            }
        }
    }

    (fields, methods, enum_literals)
}

fn find_member_delimiter(code: &str, start: usize) -> Option<(usize, u8)> {
    let bytes = code.as_bytes();
    let mut i = start;
    let mut paren = 0usize;
    let mut angle = 0usize;
    let mut bracket = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            b'<' => angle += 1,
            b'>' => angle = angle.saturating_sub(1),
            b'{' | b';' if paren == 0 && angle == 0 && bracket == 0 => {
                return Some((i, bytes[i]));
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn looks_like_method_header(header: &str) -> bool {
    let eq_pos = header.find('=');
    let lparen_pos = header.find('(');
    match (lparen_pos, eq_pos) {
        (Some(lp), Some(eq)) => lp < eq,
        (Some(_), None) => true,
        _ => false,
    }
}

fn contains_type_keyword(header: &str) -> bool {
    let no_paren = header.split('(').next().unwrap_or(header);
    no_paren.split_whitespace().any(|tok| {
        matches!(tok, "class" | "interface" | "enum" | "record")
    })
}

fn parse_method_signature(header: &str, owner_name: &str) -> Option<ParsedMethod> {
    let cleaned = strip_annotations_in_slice(header);
    let lparen = cleaned.find('(')?;
    let rparen = find_matching_paren(&cleaned, lparen)?;
    let prefix = cleaned[..lparen].trim();
    let params_slice = cleaned[lparen + 1..rparen].trim();

    let prefix_tokens = tokenize_header(prefix);
    let mut visibility = Visibility::Package;
    let mut non_mod_tokens = Vec::new();
    for tok in prefix_tokens {
        match tok.as_str() {
            "public" => visibility = Visibility::Public,
            "private" => visibility = Visibility::Private,
            "protected" => visibility = Visibility::Protected,
            "static" | "final" | "abstract" | "synchronized" | "native" | "default"
            | "strictfp" => {}
            _ => {
                // 跳过泛型方法前缀 <T>
                if tok.starts_with('<') && tok.ends_with('>') {
                    continue;
                }
                non_mod_tokens.push(tok);
            }
        }
    }

    if non_mod_tokens.is_empty() {
        return None;
    }
    let method_name = non_mod_tokens.pop()?;
    // 构造器无返回类型且与类名同名：跳过不作为业务方法比较
    if non_mod_tokens.is_empty() && method_name == owner_name {
        return None;
    }
    let return_type = if non_mod_tokens.is_empty() {
        "void".to_string()
    } else {
        non_mod_tokens.join(" ")
    };

    let mut params = Vec::new();
    if !params_slice.is_empty() {
        for (idx, p) in split_top_level_comma(params_slice).into_iter().enumerate() {
            let p_clean = strip_annotations_in_slice(p);
            let p_clean = p_clean.replace("final ", " ");
            let parts: Vec<String> = tokenize_header(&p_clean);
            if parts.len() >= 2 {
                let pname = parts.last().unwrap().trim().to_string();
                let ptype = parts[..parts.len() - 1].join(" ").replace("...", "[]");
                params.push((ptype, pname));
            } else if parts.len() == 1 {
                params.push((parts[0].clone(), format!("arg{idx}")));
            }
        }
    }

    Some(ParsedMethod {
        visibility,
        name: method_name,
        params,
        return_type,
    })
}

fn parse_field_declaration(header: &str) -> Vec<ParsedField> {
    let decl_part = header.split('=').next().unwrap_or(header).trim();
    let cleaned = strip_annotations_in_slice(decl_part);
    let tokens = tokenize_header(&cleaned);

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

    // 合并可能存在逗号分隔的多变量声明 `int a, b`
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

    let mut fields = Vec::new();
    if !(is_static && first_name == "serialVersionUID") {
        fields.push(ParsedField {
            visibility,
            is_static,
            name: first_name,
            raw_type: base_type.clone(),
        });
    }
    for extra in parts.into_iter().skip(1) {
        let extra_name = extra.trim().trim_end_matches("[]").to_string();
        if !extra_name.is_empty() && !(is_static && extra_name == "serialVersionUID") {
            fields.push(ParsedField {
                visibility,
                is_static,
                name: extra_name,
                raw_type: base_type.clone(),
            });
        }
    }
    fields
}

// ============================================================================
// 扫描辅助工具函数
// ============================================================================

pub(crate) fn skip_ws(s: &str, mut pos: usize) -> usize {
    let bytes = s.as_bytes();
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}

pub(crate) fn starts_with_kw(s: &str, pos: usize, kw: &str) -> bool {
    if !s[pos..].starts_with(kw) {
        return false;
    }
    let end = pos + kw.len();
    end == s.len() || !s.as_bytes()[end].is_ascii_alphanumeric() && s.as_bytes()[end] != b'_'
}

fn skip_annotation(s: &str, start: usize) -> usize {
    let bytes = s.as_bytes();
    let mut i = start + 1; // skip '@'
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
    {
        i += 1;
    }
    let after = skip_ws(s, i);
    if after < bytes.len() && bytes[after] == b'(' {
        if let Some(rp) = find_matching_paren(s, after) {
            return rp + 1;
        }
    }
    i
}

fn strip_annotations_in_slice(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            i = skip_annotation(s, i);
            out.push(' ');
            continue;
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn find_matching_paren(s: &str, open_pos: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut i = open_pos;
    while i < bytes.len() {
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

fn find_matching_brace(s: &str, open_pos: usize) -> usize {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut i = open_pos;
    while i < bytes.len() {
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

pub(crate) fn tokenize_header(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut angle = 0usize;
    let mut paren = 0usize;
    for ch in s.chars() {
        match ch {
            '<' => {
                angle += 1;
                cur.push(ch);
            }
            '>' => {
                angle = angle.saturating_sub(1);
                cur.push(ch);
            }
            '(' => {
                if angle == 0 && paren == 0 && !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
                paren += 1;
                cur.push(ch);
            }
            ')' => {
                paren = paren.saturating_sub(1);
                cur.push(ch);
                if angle == 0 && paren == 0 {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            c if c.is_whitespace() && angle == 0 && paren == 0 => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

pub(crate) fn strip_generics_and_parens(tok: &str) -> String {
    let base = tok.split('<').next().unwrap_or(tok);
    let base = base.split('(').next().unwrap_or(base);
    base.trim().to_string()
}

fn extract_record_components(header: &str, type_name: &str) -> Option<Vec<(String, String)>> {
    let idx = header.find(type_name)?;
    let rest = &header[idx + type_name.len()..];
    let lparen = rest.find('(')?;
    let rparen = find_matching_paren(rest, lparen)?;
    let inside = rest[lparen + 1..rparen].trim();
    if inside.is_empty() {
        return Some(Vec::new());
    }
    let mut comps = Vec::new();
    for (i, part) in split_top_level_comma(inside).into_iter().enumerate() {
        let p_clean = strip_annotations_in_slice(part);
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

pub(crate) fn split_top_level_comma_with_brackets(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut paren = 0usize;
    let mut brace = 0usize;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '(' => paren += 1,
            ')' => paren = paren.saturating_sub(1),
            '{' => brace += 1,
            '}' => brace = brace.saturating_sub(1),
            ',' if paren == 0 && brace == 0 => {
                parts.push(input[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

// ============================================================================
// 漂移分析引擎
// ============================================================================

/// 将解析到的 Java 类型名、已规划类型与已有模型元素进行对齐。
fn match_parsed_to_planned<'a>(
    parsed: &[ParsedJavaType],
    planned: &'a [PlannedTypeModel],
) -> (
    HashMap<usize, &'a PlannedTypeModel>,
    HashSet<String>, // matched planned element_ids
) {
    let mut planned_by_id: HashMap<&str, &PlannedTypeModel> = HashMap::new();
    let mut planned_by_fqn: HashMap<String, &PlannedTypeModel> = HashMap::new();
    for p in planned {
        planned_by_id.insert(p.element_id.as_str(), p);
        planned_by_fqn.insert(format_fqn(&p.java_package, &p.type_name), p);
    }

    let mut matched_by_parsed_idx: HashMap<usize, &PlannedTypeModel> = HashMap::new();
    let mut matched_el_ids: HashSet<String> = HashSet::new();

    // 第一轮：优先使用 @modelElement 精准对齐
    for (idx, pt) in parsed.iter().enumerate() {
        if let Some(eid) = &pt.model_element_id {
            if let Some(&pm) = planned_by_id.get(eid.as_str()) {
                matched_by_parsed_idx.insert(idx, pm);
                matched_el_ids.insert(pm.element_id.clone());
            }
        }
    }

    // 第二轮：用 (java_package, type_name) 对齐尚未匹配的
    for (idx, pt) in parsed.iter().enumerate() {
        if matched_by_parsed_idx.contains_key(&idx) {
            continue;
        }
        let fqn = format_fqn(&pt.java_package, &pt.name);
        if let Some(&pm) = planned_by_fqn.get(&fqn) {
            if !matched_el_ids.contains(&pm.element_id) {
                matched_by_parsed_idx.insert(idx, pm);
                matched_el_ids.insert(pm.element_id.clone());
            }
        }
    }

    (matched_by_parsed_idx, matched_el_ids)
}

fn format_fqn(pkg: &str, name: &str) -> String {
    if pkg.is_empty() {
        name.to_string()
    } else {
        format!("{pkg}.{name}")
    }
}

fn compute_drift_report(
    doc: &ProjectDocument,
    planned: &[PlannedTypeModel],
    parsed: &[ParsedJavaType],
    _opts: &JavaCodeOptions,
) -> CodeDriftReport {
    let (matched_map, matched_el_ids) = match_parsed_to_planned(parsed, planned);

    let mut added_in_code = Vec::new();
    let mut missing_in_code = Vec::new();
    let mut signature_mismatches = Vec::new();

    // 所有代码类型与模型类型名称集合（用于识别关联字段指向的已知/新增类型）
    let mut all_known_type_fqns: HashMap<String, String> = HashMap::new();
    for p in planned {
        all_known_type_fqns.insert(p.type_name.clone(), format_fqn(&p.java_package, &p.type_name));
        all_known_type_fqns.insert(
            format_fqn(&p.java_package, &p.type_name),
            format_fqn(&p.java_package, &p.type_name),
        );
    }
    for pt in parsed {
        let fqn = format_fqn(&pt.java_package, &pt.name);
        all_known_type_fqns.entry(pt.name.clone()).or_insert(fqn.clone());
        all_known_type_fqns.insert(fqn.clone(), fqn);
    }

    // 1. 检查代码中存在的所有类型
    for (idx, pt) in parsed.iter().enumerate() {
        let fqn = format_fqn(&pt.java_package, &pt.name);
        if let Some(pm) = matched_map.get(&idx) {
            // 已匹配类型：比对字段、方法、继承/实现关系
            let expected_fields: HashMap<String, &PlannedMemberField> =
                pm.fields.iter().map(|f| (f.name.clone(), f)).collect();

            for cf in &pt.fields {
                if cf.is_static {
                    continue;
                }
                if !expected_fields.contains_key(&cf.name) {
                    added_in_code.push(DriftItem {
                        category: "added_field".to_string(),
                        target: format!("{}.{}", pm.type_name, cf.name),
                        detail: format!(
                            "代码中新增字段 `{}: {}`",
                            cf.name,
                            normalize_java_type_str(&cf.raw_type)
                        ),
                    });
                    if let Some(target_ref) = resolve_parsed_type_target(
                        &cf.raw_type,
                        &pt.java_package,
                        &pt.imports,
                        parsed,
                        planned,
                    ) {
                        added_in_code.push(DriftItem {
                            category: "added_relation".to_string(),
                            target: format!("{} -> {}", pm.type_name, target_ref),
                            detail: format!("字段 `{}` 引入新的模型关联 `{target_ref}`", cf.name),
                        });
                    }
                }
            }

            // 比对 extends / implements
            let expected_ext_simple: HashSet<String> = pm
                .extends_fqns
                .iter()
                .map(|f| f.rsplit('.').next().unwrap_or(f).to_string())
                .collect();
            for ext in &pt.extends_list {
                let simple = ext.rsplit('.').next().unwrap_or(ext);
                if !expected_ext_simple.contains(simple) {
                    added_in_code.push(DriftItem {
                        category: "added_relation".to_string(),
                        target: format!("{} extends {simple}", pm.type_name),
                        detail: format!("代码中新增继承关系 `extends {simple}`"),
                    });
                }
            }

            let expected_imp_simple: HashSet<String> = pm
                .implements_fqns
                .iter()
                .map(|f| f.rsplit('.').next().unwrap_or(f).to_string())
                .collect();
            for imp in &pt.implements_list {
                let simple = imp.rsplit('.').next().unwrap_or(imp);
                if !expected_imp_simple.contains(simple) {
                    added_in_code.push(DriftItem {
                        category: "added_relation".to_string(),
                        target: format!("{} implements {simple}", pm.type_name),
                        detail: format!("代码中新增接口实现 `implements {simple}`"),
                    });
                }
            }

            // 比对方法（考虑 record 自动访问器）
            let mut expected_methods_by_name: HashMap<&str, Vec<&PlannedMethod>> = HashMap::new();
            for m in &pm.methods {
                expected_methods_by_name
                    .entry(m.name.as_str())
                    .or_default()
                    .push(m);
            }
            let mut code_methods_by_name: HashMap<&str, Vec<&ParsedMethod>> = HashMap::new();
            for m in &pt.methods {
                code_methods_by_name
                    .entry(m.name.as_str())
                    .or_default()
                    .push(m);
            }

            for cm in &pt.methods {
                let Some(exp_list) = expected_methods_by_name.get(cm.name.as_str()) else {
                    added_in_code.push(DriftItem {
                        category: "added_method".to_string(),
                        target: format!("{}.{}()", pm.type_name, cm.name),
                        detail: format!(
                            "代码中新增方法 `{}` -> `{}`",
                            format_parsed_sig(cm),
                            normalize_java_type_str(&cm.return_type)
                        ),
                    });
                    continue;
                };
                let exact_match = exp_list.iter().any(|em| methods_match(em, cm));
                if !exact_match && exp_list.len() == 1 && code_methods_by_name[cm.name.as_str()].len() == 1
                {
                    let em = exp_list[0];
                    signature_mismatches.push(DriftItem {
                        category: "signature_mismatch".to_string(),
                        target: format!("{}.{}", pm.type_name, cm.name),
                        detail: format!(
                            "方法签名漂移：模型为 `{} -> {}`，代码为 `{} -> {}`",
                            format_planned_sig(em),
                            em.return_type,
                            format_parsed_sig(cm),
                            normalize_java_type_str(&cm.return_type)
                        ),
                    });
                } else if !exact_match {
                    added_in_code.push(DriftItem {
                        category: "added_method".to_string(),
                        target: format!("{}.{}", pm.type_name, cm.name),
                        detail: format!("代码中新增重载方法 `{}`", format_parsed_sig(cm)),
                    });
                }
            }

            // 检查模型中声明的 operations 在代码中是否缺失（若为 record，跳过自动生成的组件 getter）
            let el = &doc.elements[&pm.element_id];
            for em in &pm.methods {
                // 只对未在代码中找到同名方法的报错（单签名不匹配已归入 signature_mismatches）
                if !code_methods_by_name.contains_key(em.name.as_str()) {
                    // 如果是 record 且正好对应一个组件字段且无参数，record 自带 getter 不算缺失
                    if el.kind == SemanticKind::ValueObject
                        && em.params.is_empty()
                        && pm.fields.iter().any(|f| f.name == em.name)
                    {
                        continue;
                    }
                    missing_in_code.push(DriftItem {
                        category: "missing_method".to_string(),
                        target: format!("{}.{}", pm.type_name, em.name),
                        detail: format!("模型方法 `{}` 在代码中缺失", format_planned_sig(em)),
                    });
                }
            }
        } else {
            // 代码新增类型
            added_in_code.push(DriftItem {
                category: "added_type".to_string(),
                target: fqn.clone(),
                detail: format!("代码中新增类型 `{}`", pt.name),
            });
            for ext in &pt.extends_list {
                let simple = ext.rsplit('.').next().unwrap_or(ext);
                added_in_code.push(DriftItem {
                    category: "added_relation".to_string(),
                    target: format!("{} extends {simple}", pt.name),
                    detail: format!("新增类型继承关系 `extends {simple}`"),
                });
            }
            for imp in &pt.implements_list {
                let simple = imp.rsplit('.').next().unwrap_or(imp);
                added_in_code.push(DriftItem {
                    category: "added_relation".to_string(),
                    target: format!("{} implements {simple}", pt.name),
                    detail: format!("新增类型实现关系 `implements {simple}`"),
                });
            }
            for cf in &pt.fields {
                if !cf.is_static {
                    if let Some(target_ref) = resolve_parsed_type_target(
                        &cf.raw_type,
                        &pt.java_package,
                        &pt.imports,
                        parsed,
                        planned,
                    ) {
                        added_in_code.push(DriftItem {
                            category: "added_relation".to_string(),
                            target: format!("{} -> {}", pt.name, target_ref),
                            detail: format!("字段 `{}` 关联类型 `{target_ref}`", cf.name),
                        });
                    }
                }
            }
        }
    }

    // 2. 检查模型中存在但代码中完全缺失的类型
    for pm in planned {
        if !matched_el_ids.contains(&pm.element_id) {
            let fqn = format_fqn(&pm.java_package, &pm.type_name);
            missing_in_code.push(DriftItem {
                category: "missing_type".to_string(),
                target: fqn,
                detail: format!("模型元素 `{}` (`{}`) 在代码中不存在", pm.type_name, pm.element_id),
            });
        }
    }

    let in_sync = added_in_code.is_empty()
        && missing_in_code.is_empty()
        && signature_mismatches.is_empty();

    CodeDriftReport {
        in_sync,
        scanned_files: parsed.len(),
        added_in_code,
        missing_in_code,
        signature_mismatches,
    }
}

fn methods_match(em: &PlannedMethod, cm: &ParsedMethod) -> bool {
    if em.name != cm.name {
        return false;
    }
    if normalize_java_type_str(&em.return_type) != normalize_java_type_str(&cm.return_type) {
        return false;
    }
    if em.params.len() != cm.params.len() {
        return false;
    }
    em.params.iter().zip(cm.params.iter()).all(|((et, _), (ct, _))| {
        normalize_java_type_str(et) == normalize_java_type_str(ct)
    })
}

fn format_planned_sig(m: &PlannedMethod) -> String {
    let ps: Vec<String> = m.params.iter().map(|(t, _)| t.clone()).collect();
    format!("{}({})", m.name, ps.join(", "))
}

fn format_parsed_sig(m: &ParsedMethod) -> String {
    let ps: Vec<String> = m
        .params
        .iter()
        .map(|(t, _)| normalize_java_type_str(t))
        .collect();
    format!("{}({})", m.name, ps.join(", "))
}

pub(crate) fn normalize_java_type_str(raw: &str) -> String {
    let no_spaces: String = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" <", "<")
        .replace("< ", "<")
        .replace(" >", ">")
        .replace(" ,", ",")
        .replace(", ", ",");
    // 剥离参数类型中的包路径前缀仅保留简单名对比（例如 java.math.BigDecimal -> BigDecimal）
    simplify_type_fqn(&no_spaces)
}

pub(crate) fn simplify_type_fqn(ty: &str) -> String {
    if let (Some(lt), Some(gt)) = (ty.find('<'), ty.rfind('>')) {
        if gt > lt {
            let outer = simplify_type_fqn(ty[..lt].trim());
            let inner: Vec<String> = split_top_level_comma(&ty[lt + 1..gt])
                .into_iter()
                .map(|p| simplify_type_fqn(p.trim()))
                .collect();
            return format!("{outer}<{}>", inner.join(","));
        }
    }
    if let Some(base) = ty.strip_suffix("[]") {
        return format!("{}[]", simplify_type_fqn(base));
    }
    ty.rsplit('.').next().unwrap_or(ty).trim().to_string()
}

/// 若解析出的字段类型（或其集合/Optional 内部类型）指向模型中或本次代码扫描中的已知类型，返回其简单类型名。
fn resolve_parsed_type_target(
    raw_type: &str,
    current_pkg: &str,
    imports: &[String],
    parsed: &[ParsedJavaType],
    planned: &[PlannedTypeModel],
) -> Option<String> {
    let inner = unwrap_container_type(raw_type);
    let simple = simplify_type_fqn(&inner);
    if is_builtin_scalar_or_jdk(&simple) {
        return None;
    }

    // 检查是否命中 imports 中的某已知类型，或同包/全局唯一类型
    for imp in imports {
        if imp.rsplit('.').next() == Some(simple.as_str()) {
            if parsed
                .iter()
                .any(|p| format_fqn(&p.java_package, &p.name) == *imp)
                || planned
                    .iter()
                    .any(|p| format_fqn(&p.java_package, &p.type_name) == *imp)
            {
                return Some(imp.clone());
            }
        }
    }
    if let Some(p) = parsed
        .iter()
        .find(|p| p.java_package == current_pkg && p.name == simple)
    {
        return Some(format_fqn(&p.java_package, &p.name));
    }
    if let Some(p) = planned
        .iter()
        .find(|p| p.java_package == current_pkg && p.type_name == simple)
    {
        return Some(format_fqn(&p.java_package, &p.type_name));
    }
    if let Some(p) = parsed.iter().find(|p| p.name == simple) {
        return Some(format_fqn(&p.java_package, &p.name));
    }
    if let Some(p) = planned.iter().find(|p| p.type_name == simple) {
        return Some(format_fqn(&p.java_package, &p.type_name));
    }
    None
}

pub(crate) fn unwrap_container_type(raw: &str) -> String {
    let t = raw.trim();
    if let Some(base) = t.strip_suffix("[]") {
        return base.trim().to_string();
    }
    if let (Some(lt), Some(gt)) = (t.find('<'), t.rfind('>')) {
        if gt > lt {
            let outer = simplify_type_fqn(t[..lt].trim());
            if matches!(
                outer.as_str(),
                "List" | "Set" | "Collection" | "Optional" | "ArrayList" | "HashSet"
            ) {
                return t[lt + 1..gt].trim().to_string();
            }
        }
    }
    t.to_string()
}

pub(crate) fn is_builtin_scalar_or_jdk(simple: &str) -> bool {
    matches!(
        simple,
        "int"
            | "Integer"
            | "long"
            | "Long"
            | "boolean"
            | "Boolean"
            | "double"
            | "Double"
            | "float"
            | "Float"
            | "short"
            | "Short"
            | "byte"
            | "Byte"
            | "char"
            | "Character"
            | "String"
            | "Object"
            | "void"
            | "Void"
            | "BigDecimal"
            | "LocalDateTime"
            | "LocalDate"
            | "LocalTime"
            | "Instant"
            | "UUID"
            | "List"
            | "Set"
            | "Map"
            | "Optional"
            | "Collection"
            | "Throwable"
            | "Exception"
            | "RuntimeException"
    )
}

// ============================================================================
// 反向原子同步与类图投影引擎
// ============================================================================

fn build_sync_ops(
    doc: &ProjectDocument,
    planned: &[PlannedTypeModel],
    parsed: &[ParsedJavaType],
    opts: &JavaCodeOptions,
) -> (Vec<BatchOp>, Option<String>) {
    let (matched_map, _) = match_parsed_to_planned(parsed, planned);
    let mut ops: Vec<BatchOp> = Vec::new();

    // 1. 包映射与按需创建
    let mut pkg_ref_by_java_pkg: HashMap<String, String> = HashMap::new();
    for pkg in &doc.packages {
        if opts.package_ids.is_empty() && crate::gap_analysis::is_reversed_package(doc, pkg) {
            continue;
        }
        let mapped = resolve_element_package(doc, Some(&pkg.id), opts);
        pkg_ref_by_java_pkg
            .entry(mapped)
            .or_insert_with(|| pkg.id.clone());
    }

    let mut ensure_package = |java_pkg: &str, ops: &mut Vec<BatchOp>| -> Option<String> {
        let trimmed = java_pkg.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(existing) = pkg_ref_by_java_pkg.get(trimmed) {
            return Some(existing.clone());
        }
        // 逐级创建缺失的包段
        let mut parent_ref: Option<String> = None;
        let mut acc_path = String::new();
        for seg in trimmed.split('.') {
            if !acc_path.is_empty() {
                acc_path.push('.');
            }
            acc_path.push_str(seg);
            if let Some(existing) = pkg_ref_by_java_pkg.get(&acc_path) {
                parent_ref = Some(existing.clone());
            } else {
                let ref_id = format!("$pkg_{}", acc_path.replace('.', "_"));
                ops.push(BatchOp::UpsertPackage {
                    ref_id: Some(ref_id.clone()),
                    id: None,
                    name: seg.to_string(),
                    logical_name: None,
                    parent_id: parent_ref.clone(),
                    language: None,
                    module_root: None,
                    layer: None,
                });
                pkg_ref_by_java_pkg.insert(acc_path.clone(), ref_id.clone());
                parent_ref = Some(ref_id);
            }
        }
        parent_ref
    };

    // 2. 为每个代码类型分配/查找元素 ID，并构造 UpsertElement
    let mut fqn_to_el_ref: HashMap<String, (String, SemanticKind)> = HashMap::new();
    for p in planned {
        fqn_to_el_ref.insert(
            format_fqn(&p.java_package, &p.type_name),
            (p.element_id.clone(), p.kind),
        );
    }

    let mut parsed_el_refs: Vec<(String, SemanticKind)> = Vec::with_capacity(parsed.len());
    let mut elements_to_project: Vec<(String, SemanticKind)> = Vec::new();
    let mut added_or_updated_el_refs: HashSet<String> = HashSet::new();

    for (idx, pt) in parsed.iter().enumerate() {
        let fqn = format_fqn(&pt.java_package, &pt.name);
        if let Some(pm) = matched_map.get(&idx) {
            let existing_el = &doc.elements[&pm.element_id];
            let mut merged_attrs = existing_el.attributes.clone();
            let mut merged_ops = existing_el.operations.clone();
            let mut changed = false;

            // 合并新增字段（排除模型已有或由关系/列生成的期望字段）
            let expected_field_names: HashSet<String> =
                pm.fields.iter().map(|f| f.name.clone()).collect();
            for cf in &pt.fields {
                if cf.is_static || expected_field_names.contains(&cf.name) {
                    continue;
                }
                if !merged_attrs.iter().any(|a| a.name == cf.name) {
                    merged_attrs.push(parsed_field_to_attr(cf));
                    changed = true;
                }
            }

            // 合并新增或签名变更的方法（跳过接口自动补全的未修改方法与 record 自动访问器）
            let auto_override_sigs: HashSet<(String, Vec<String>)> = pm
                .methods
                .iter()
                .filter(|m| {
                    m.is_override
                        && !existing_el
                            .operations
                            .iter()
                            .any(|eo| sanitize_identifier(&eo.name) == m.name)
                })
                .map(|m| {
                    (
                        m.name.clone(),
                        m.params
                            .iter()
                            .map(|(t, _)| normalize_java_type_str(t))
                            .collect(),
                    )
                })
                .collect();

            for cm in &pt.methods {
                if existing_el.kind == SemanticKind::ValueObject
                    && cm.params.is_empty()
                    && pm.fields.iter().any(|f| f.name == cm.name)
                {
                    continue;
                }
                let cm_sig = (
                    cm.name.clone(),
                    cm.params
                        .iter()
                        .map(|(t, _)| normalize_java_type_str(t))
                        .collect::<Vec<_>>(),
                );
                if auto_override_sigs.contains(&cm_sig) {
                    continue;
                }

                if let Some(existing_op) = merged_ops
                    .iter_mut()
                    .find(|o| sanitize_identifier(&o.name) == cm.name)
                {
                    let new_op = parsed_method_to_op(cm);
                    if existing_op.return_type != new_op.return_type
                        || existing_op.params != new_op.params
                    {
                        existing_op.return_type = new_op.return_type;
                        existing_op.params = new_op.params;
                        changed = true;
                    }
                } else {
                    merged_ops.push(parsed_method_to_op(cm));
                    changed = true;
                }
            }

            if changed {
                ops.push(BatchOp::UpsertElement {
                    ref_id: None,
                    id: Some(existing_el.id.clone()),
                    kind: existing_el.kind,
                    name: existing_el.name.clone(),
                    logical_name: existing_el.logical_name.clone(),
                    package_id: existing_el.package_id.clone(),
                    code: existing_el.code.clone(),
                    stereotypes: existing_el.stereotypes.clone(),
                    description: existing_el.description.clone(),
                    attributes: merged_attrs,
                    operations: merged_ops,
                    columns: existing_el.columns.clone(),
                    enum_literals: existing_el.enum_literals.clone(),
                    state_behaviors: existing_el.state_behaviors.clone(),
                    requirement_ids: existing_el.requirement_ids.clone(),
                    source_path: existing_el.source_path.clone(),
                    mapped_table_id: existing_el.mapped_table_id.clone(),
                    origin: existing_el.origin,
                    realized_by_ids: None,
                    agent_added: existing_el.agent_added,
                });
                added_or_updated_el_refs.insert(existing_el.id.clone());
                elements_to_project.push((existing_el.id.clone(), existing_el.kind));
            }
            parsed_el_refs.push((existing_el.id.clone(), existing_el.kind));
        } else {
            // 代码新增元素
            let ref_id = format!("$el_sync_{idx}");
            let pkg_ref = ensure_package(&pt.java_package, &mut ops);
            let sem_kind = match pt.kind {
                ParsedTypeKind::Interface => SemanticKind::Interface,
                ParsedTypeKind::AbstractClass => SemanticKind::AbstractClass,
                ParsedTypeKind::Enum => SemanticKind::Enum,
                ParsedTypeKind::Record => SemanticKind::ValueObject,
                ParsedTypeKind::Class => SemanticKind::Class,
            };
            let mut stereotypes = Vec::new();
            let inherits_std_exception = pt.extends_list.iter().any(|e| {
                matches!(
                    e.rsplit('.').next().unwrap_or(e),
                    "RuntimeException" | "Exception" | "Throwable"
                )
            });
            if pt.name.ends_with("Exception") || inherits_std_exception {
                stereotypes.push("exception".to_string());
            }
            let attributes: Vec<AttributeDef> = pt
                .fields
                .iter()
                .filter(|f| !f.is_static)
                .map(parsed_field_to_attr)
                .collect();
            let operations: Vec<OperationDef> =
                pt.methods.iter().map(parsed_method_to_op).collect();

            ops.push(BatchOp::UpsertElement {
                ref_id: Some(ref_id.clone()),
                id: None,
                kind: sem_kind,
                name: pt.name.clone(),
                logical_name: None,
                package_id: pkg_ref,
                code: None,
                stereotypes,
                description: format!("从 Java 代码 `{}` 反向同步新增", pt.relative_path),
                attributes,
                operations,
                columns: Vec::new(),
                enum_literals: pt.enum_literals.clone(),
                state_behaviors: None,
                requirement_ids: Vec::new(),
                source_path: None,
                mapped_table_id: None,
                origin: None,
                realized_by_ids: None,
                agent_added: true,
            });
            fqn_to_el_ref.insert(fqn, (ref_id.clone(), sem_kind));
            parsed_el_refs.push((ref_id.clone(), sem_kind));
            added_or_updated_el_refs.insert(ref_id.clone());
            elements_to_project.push((ref_id, sem_kind));
        }
    }

    // 3. 解析代码中的新增关系（Generalization / Realization / 单向 Association）
    let mut existing_rel_keys: HashSet<(RelationKind, String, String)> = doc
        .relations
        .values()
        .map(|r| (r.kind, r.source_id.clone(), r.target_id.clone()))
        .collect();

    struct PendingRel {
        ref_id: String,
        kind: RelationKind,
        source_ref: String,
        target_ref: String,
        target_kind: SemanticKind,
    }
    let mut pending_rels: Vec<PendingRel> = Vec::new();
    let mut rel_seq = 0usize;

    for (idx, pt) in parsed.iter().enumerate() {
        let (src_ref, src_kind) = parsed_el_refs[idx].clone();

        for ext in &pt.extends_list {
            if let Some((tgt_ref, tgt_kind)) = resolve_sync_target(
                ext,
                &pt.java_package,
                &pt.imports,
                &fqn_to_el_ref,
            ) {
                let key = (RelationKind::Generalization, src_ref.clone(), tgt_ref.clone());
                if src_ref != tgt_ref && existing_rel_keys.insert(key) {
                    let r_ref = format!("$rel_sync_{rel_seq}");
                    rel_seq += 1;
                    ops.push(BatchOp::UpsertRelation {
                        ref_id: Some(r_ref.clone()),
                        id: None,
                        kind: RelationKind::Generalization,
                        name: String::new(),
                        logical_name: None,
                        source_id: src_ref.clone(),
                        target_id: tgt_ref.clone(),
                        stereotype: None,
                        guard: None,
                        effect: None,
                        source_end: RelationEnd::default(),
                        target_end: RelationEnd::default(),
                    });
                    pending_rels.push(PendingRel {
                        ref_id: r_ref,
                        kind: RelationKind::Generalization,
                        source_ref: src_ref.clone(),
                        target_ref: tgt_ref,
                        target_kind: tgt_kind,
                    });
                }
            }
        }

        for imp in &pt.implements_list {
            if let Some((tgt_ref, tgt_kind)) = resolve_sync_target(
                imp,
                &pt.java_package,
                &pt.imports,
                &fqn_to_el_ref,
            ) {
                let key = (RelationKind::Realization, src_ref.clone(), tgt_ref.clone());
                if src_ref != tgt_ref && existing_rel_keys.insert(key) {
                    let r_ref = format!("$rel_sync_{rel_seq}");
                    rel_seq += 1;
                    ops.push(BatchOp::UpsertRelation {
                        ref_id: Some(r_ref.clone()),
                        id: None,
                        kind: RelationKind::Realization,
                        name: String::new(),
                        logical_name: None,
                        source_id: src_ref.clone(),
                        target_id: tgt_ref.clone(),
                        stereotype: None,
                        guard: None,
                        effect: None,
                        source_end: RelationEnd::default(),
                        target_end: RelationEnd::default(),
                    });
                    pending_rels.push(PendingRel {
                        ref_id: r_ref,
                        kind: RelationKind::Realization,
                        source_ref: src_ref.clone(),
                        target_ref: tgt_ref,
                        target_kind: tgt_kind,
                    });
                }
            }
        }

        // 单向关联字段（避免与已有的 Aggregation/Composition/Association 重复）
        for cf in &pt.fields {
            if cf.is_static {
                continue;
            }
            let inner = unwrap_container_type(&cf.raw_type);
            if let Some((tgt_ref, tgt_kind)) = resolve_sync_target(
                &inner,
                &pt.java_package,
                &pt.imports,
                &fqn_to_el_ref,
            ) {
                let already_has_struct_rel = existing_rel_keys
                    .contains(&(RelationKind::Association, src_ref.clone(), tgt_ref.clone()))
                    || existing_rel_keys
                        .contains(&(RelationKind::Aggregation, src_ref.clone(), tgt_ref.clone()))
                    || existing_rel_keys
                        .contains(&(RelationKind::Composition, src_ref.clone(), tgt_ref.clone()));
                if !already_has_struct_rel && src_ref != tgt_ref {
                    existing_rel_keys.insert((
                        RelationKind::Association,
                        src_ref.clone(),
                        tgt_ref.clone(),
                    ));
                    let r_ref = format!("$rel_sync_{rel_seq}");
                    rel_seq += 1;
                    let mult = infer_multiplicity_from_type(&cf.raw_type);
                    ops.push(BatchOp::UpsertRelation {
                        ref_id: Some(r_ref.clone()),
                        id: None,
                        kind: RelationKind::Association,
                        name: cf.name.clone(),
                        logical_name: None,
                        source_id: src_ref.clone(),
                        target_id: tgt_ref.clone(),
                        stereotype: None,
                        guard: None,
                        effect: None,
                        source_end: RelationEnd::default(),
                        target_end: RelationEnd {
                            role: Some(cf.name.clone()),
                            multiplicity: mult,
                            cardinality: None,
                            navigable: Some(true),
                        },
                    });
                    pending_rels.push(PendingRel {
                        ref_id: r_ref,
                        kind: RelationKind::Association,
                        source_ref: src_ref.clone(),
                        target_ref: tgt_ref,
                        target_kind: tgt_kind,
                    });
                }
            }
        }
        let _ = src_kind;
    }

    // 4. 选定或新建目标类图，并投射新增节点与关系边
    let existing_diag = opts
        .target_diagram_id
        .as_deref()
        .and_then(|id| doc.diagrams.get(id))
        .or_else(|| {
            doc.diagrams
                .values()
                .find(|d| d.kind == DiagramKind::Class)
        });

    if ops.is_empty() {
        return (ops, existing_diag.map(|d| d.id.clone()));
    }

    let (diag_ref, existing_nodes_map, existing_edge_rels, base_y, existing_count) =
        if let Some(d) = existing_diag {
            let mut n_map: HashMap<String, String> = HashMap::new();
            let mut max_y = 0.0_f64;
            for n in &d.nodes {
                if let Some(eid) = &n.element_id {
                    n_map.insert(eid.clone(), n.id.clone());
                }
                if n.y + n.h > max_y {
                    max_y = n.y + n.h;
                }
            }
            let e_rels: HashSet<String> = d
                .edges
                .iter()
                .filter_map(|e| e.relation_id.clone())
                .collect();
            (
                d.id.clone(),
                n_map,
                e_rels,
                if d.nodes.is_empty() {
                    100.0
                } else {
                    max_y + 80.0
                },
                d.nodes.len(),
            )
        } else {
            let d_ref = "$diag_java_sync".to_string();
            ops.push(BatchOp::CreateDiagram {
                ref_id: Some(d_ref.clone()),
                id: None,
                kind: DiagramKind::Class,
                name: "L1 代码架构现状类图".to_string(),
                logical_name: None,
                level: DiagramLevel::L1,
                owner_package_id: None,
                owner_element_id: None,
                parent_diagram_id: None,
                agent_added: true,
            });
            (d_ref, HashMap::new(), HashSet::new(), 100.0, 0)
        };

    let mut node_ref_by_el: HashMap<String, String> = existing_nodes_map;
    let mut new_node_idx = 0usize;

    // 确保本次涉及变更的元素及关系两端元素都在目标类图上拥有节点投影
    let mut ensure_node = |el_ref: &str, el_kind: SemanticKind, ops: &mut Vec<BatchOp>| -> String {
        if let Some(nid) = node_ref_by_el.get(el_ref) {
            return nid.clone();
        }
        let nid = format!("$node_sync_{}", existing_count + new_node_idx);
        let col = (new_node_idx % 4) as f64;
        let row = (new_node_idx / 4) as f64;
        new_node_idx += 1;
        ops.push(BatchOp::AddNodePresentation {
            ref_id: Some(nid.clone()),
            id: None,
            diagram_id: diag_ref.clone(),
            element_id: Some(el_ref.to_string()),
            custom_title: None,
            custom_guard: None,
            custom_else: None,
            node_type: semantic_kind_to_node_type(el_kind).to_string(),
            x: 100.0 + col * 260.0,
            y: base_y + row * 190.0,
            w: Some(220.0),
            h: Some(130.0),
            pinned: false,
            parent_node_id: None,
            view: None,
        });
        node_ref_by_el.insert(el_ref.to_string(), nid.clone());
        nid
    };

    for (el_ref, el_kind) in &elements_to_project {
        ensure_node(el_ref, *el_kind, &mut ops);
    }

    // 查找已有元素的 kind，确保关系两端均已投影
    let el_kind_lookup: HashMap<String, SemanticKind> = parsed_el_refs
        .iter()
        .cloned()
        .chain(doc.elements.values().map(|e| (e.id.clone(), e.kind)))
        .collect();

    for prel in pending_rels {
        if existing_edge_rels.contains(&prel.ref_id) {
            continue;
        }
        let src_kind = el_kind_lookup
            .get(&prel.source_ref)
            .copied()
            .unwrap_or(SemanticKind::Class);
        let src_nid = ensure_node(&prel.source_ref, src_kind, &mut ops);
        let tgt_nid = ensure_node(&prel.target_ref, prel.target_kind, &mut ops);

        ops.push(BatchOp::AddEdgePresentation {
            ref_id: None,
            id: None,
            diagram_id: diag_ref.clone(),
            relation_id: Some(prel.ref_id),
            kind: prel.kind,
            source_node_id: src_nid,
            target_node_id: tgt_nid,
            label: String::new(),
            style: EdgeRouteStyle::Orthogonal,
            waypoints: Vec::new(),
            y_offset: None,
            source_label: None,
            target_label: None,
            source_handle: None,
            target_handle: None,
        });
    }

    (ops, Some(diag_ref))
}

fn resolve_sync_target(
    raw_type_name: &str,
    current_pkg: &str,
    imports: &[String],
    fqn_to_el_ref: &HashMap<String, (String, SemanticKind)>,
) -> Option<(String, SemanticKind)> {
    let simple = simplify_type_fqn(raw_type_name);
    if is_builtin_scalar_or_jdk(&simple) {
        return None;
    }

    // 1. 若 raw_type_name 本身就是 FQN
    if raw_type_name.contains('.') {
        if let Some(found) = fqn_to_el_ref.get(raw_type_name.trim()) {
            return Some(found.clone());
        }
    }
    // 2. 通过 imports 匹配 FQN
    for imp in imports {
        if imp.rsplit('.').next() == Some(simple.as_str()) {
            if let Some(found) = fqn_to_el_ref.get(imp) {
                return Some(found.clone());
            }
        }
    }
    // 3. 同包匹配
    let same_pkg_fqn = format_fqn(current_pkg, &simple);
    if let Some(found) = fqn_to_el_ref.get(&same_pkg_fqn) {
        return Some(found.clone());
    }
    // 4. 全局唯一短名回退匹配
    for (fqn, entry) in fqn_to_el_ref {
        if fqn.rsplit('.').next() == Some(simple.as_str()) {
            return Some(entry.clone());
        }
    }
    None
}

fn parsed_field_to_attr(f: &ParsedField) -> AttributeDef {
    let mult = infer_multiplicity_from_type(&f.raw_type);
    let data_type = if mult.is_some() {
        unwrap_container_type(&f.raw_type)
    } else {
        normalize_java_type_str(&f.raw_type)
    };
    AttributeDef {
        visibility: f.visibility,
        name: f.name.clone(),
        logical_name: None,
        data_type,
        multiplicity: mult,
        default_value: None,
    }
}

fn parsed_method_to_op(m: &ParsedMethod) -> OperationDef {
    OperationDef {
        visibility: m.visibility,
        name: m.name.clone(),
        logical_name: None,
        params: m
            .params
            .iter()
            .map(|(ty, name)| ParameterDef {
                name: name.clone(),
                data_type: normalize_java_type_str(ty),
            })
            .collect(),
        return_type: normalize_java_type_str(&m.return_type),
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    }
}

pub(crate) fn infer_multiplicity_from_type(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.ends_with("[]") {
        return Some("*".to_string());
    }
    if let Some(lt) = t.find('<') {
        let outer = simplify_type_fqn(t[..lt].trim());
        if matches!(outer.as_str(), "List" | "Set" | "Collection" | "ArrayList" | "HashSet") {
            return Some("*".to_string());
        }
        if outer == "Optional" {
            return Some("0..1".to_string());
        }
    }
    None
}

pub(crate) fn semantic_kind_to_node_type(kind: SemanticKind) -> &'static str {
    match kind {
        SemanticKind::Interface => "interface",
        SemanticKind::Enum => "enum",
        SemanticKind::Service => "service",
        SemanticKind::ValueObject => "value_object",
        SemanticKind::AbstractClass => "abstract_class",
        SemanticKind::Component => "component",
        SemanticKind::ErEntity => "er_entity",
        SemanticKind::Table => "table",
        _ => "class",
    }
}
