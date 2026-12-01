/**
 * AstahRust V2 领域模型与前后端通讯 DTO 类型定义。
 *
 * 与 Rust 后端 `crates/model/src/schema.rs`、`crates/project/src/{batch,scaffold}.rs`
 * 及 `apps/canvas/src-tauri/src/state.rs` 保持 100% 字段对齐（snake_case）。
 */

export type SourceFormat = "docx" | "emmx" | "srs_markdown" | "plain_text";

export type ClauseKind = "heading" | "paragraph" | "table_row" | "list_item";

export type PosKind = "noun_object" | "verb_behavior" | "constraint_metric";

export interface ClauseAnnotation {
  pos: PosKind;
  phrase: string;
}

export interface SourceClause {
  id: string;
  code: string;
  kind: ClauseKind;
  section: string;
  text: string;
  ignored: boolean;
  annotations: ClauseAnnotation[];
}

export interface SourceDocument {
  id: string;
  title: string;
  format: SourceFormat;
  raw_path?: string | null;
  imported_at: string;
  clauses: SourceClause[];
}

export interface GlossaryTerm {
  id: string;
  term_zh: string;
  term_en: string;
  definition: string;
  forbidden_synonyms: string[];
}

export type RequirementCategory =
  | "functional"
  | "business_rule"
  | "non_functional"
  | "goal";

export type RequirementPriority = "P0" | "P1" | "P2";

export type RequirementStatus = "confirmed" | "assumption" | "question";

export interface AcceptanceCriterion {
  id: string;
  code: string;
  description: string;
  verified_by_element_ids: string[];
  verified_by_relation_ids: string[];
}

export type SemanticKind =
  | "class"
  | "interface"
  | "abstract_class"
  | "enum"
  | "service"
  | "value_object"
  | "component"
  | "node"
  | "artifact"
  | "port"
  | "actor"
  | "use_case"
  | "system_boundary"
  | "lifeline"
  | "combined_fragment"
  | "action"
  | "decision"
  | "fork_join"
  | "swimlane"
  | "initial_node"
  | "final_node"
  | "object_node"
  | "state"
  | "initial_state"
  | "final_state"
  | "choice_state"
  | "process"
  | "external_entity"
  | "data_store"
  | "dfd_anchor"
  | "er_entity"
  | "er_attribute"
  | "er_relationship"
  | "table"
  | "er_domain"
  | "requirement"
  | "test_case"
  | "mind_topic"
  | "note"
  | "text";

export interface OoadObjectRef {
  term: string;
  target: string;
  kind: SemanticKind;
  element_id?: string | null;
}

export type OoadMemberKind = "attribute" | "method" | "column";

export interface OoadMemberRef {
  term: string;
  member_dsl: string;
  target_element_id?: string | null;
  member_name: string;
  kind: OoadMemberKind;
}

export interface OoadMetric {
  label: string;
  value: string;
}

export interface OoadExtraction {
  objects: OoadObjectRef[];
  behaviors: OoadMemberRef[];
  attributes: OoadMemberRef[];
  metrics: OoadMetric[];
}

export interface RequirementSpec {
  id: string;
  code: string;
  category: RequirementCategory;
  priority: RequirementPriority;
  status: RequirementStatus;
  title: string;
  description: string;
  probe_dimension?: string | null;
  gap_note?: string | null;
  source_clause_ids: string[];
  acceptance_criteria: AcceptanceCriterion[];
  ooad: OoadExtraction;
  stakeholder?: string | null;
}

export type ModelLayer = "design" | "reversed";

export type CodeLandingStatus =
  | "not_reversed"
  | "landed"
  | "partial"
  | "unimplemented";

export interface PackageNode {
  id: string;
  name: string;
  logical_name?: string | null;
  parent_id?: string | null;
  language?: string | null;
  module_root?: string | null;
  layer?: ModelLayer | null;
}

export type Visibility = "public" | "private" | "protected" | "package";

export interface AttributeDef {
  visibility: Visibility;
  name: string;
  logical_name?: string | null;
  data_type: string;
  multiplicity?: string | null;
  default_value?: string | null;
}

export interface ParameterDef {
  name: string;
  data_type: string;
}

export interface OperationDef {
  visibility: Visibility;
  name: string;
  logical_name?: string | null;
  params: ParameterDef[];
  return_type: string;
  endpoint?: string | null;
  preconditions?: string[];
  postconditions?: string[];
  requirement_ids?: string[];
}

export interface ColumnDef {
  name: string;
  logical_name?: string | null;
  data_type: string;
  pk: boolean;
  fk: boolean;
  not_null: boolean;
  unique: boolean;
  default_value?: string | null;
}

export interface StateBehaviors {
  entry?: string | null;
  do_activity?: string | null;
  exit?: string | null;
}

export interface SemanticElement {
  id: string;
  kind: SemanticKind;
  name: string;
  logical_name?: string | null;
  package_id?: string | null;
  code?: string | null;
  stereotypes: string[];
  description: string;
  attributes: AttributeDef[];
  operations: OperationDef[];
  columns: ColumnDef[];
  enum_literals: string[];
  state_behaviors?: StateBehaviors | null;
  requirement_ids: string[];
  source_path?: string | null;
  mapped_table_id?: string | null;
  origin?: ModelLayer | null;
  realized_by_ids?: string[];
  tags: Record<string, string>;
  agent_added: boolean;
}

export type RelationKind =
  | "association"
  | "aggregation"
  | "composition"
  | "generalization"
  | "realization"
  | "dependency"
  | "include"
  | "extend"
  | "sync-message"
  | "async-message"
  | "return-message"
  | "transition"
  | "control-flow"
  | "data-flow"
  | "er-identifying"
  | "er-non-identifying"
  | "er-link"
  | "er-many-to-many"
  | "er-subtype"
  | "derive"
  | "satisfy"
  | "verify"
  | "trace"
  | "note-link";

export type ErCardinality = "one" | "zero-one" | "one-many" | "zero-many";

export interface RelationEnd {
  role?: string | null;
  multiplicity?: string | null;
  cardinality?: ErCardinality | null;
  navigable?: boolean | null;
}

export interface SemanticRelation {
  id: string;
  kind: RelationKind;
  name: string;
  logical_name?: string | null;
  source_id: string;
  target_id: string;
  stereotype?: string | null;
  guard?: string | null;
  effect?: string | null;
  source_end: RelationEnd;
  target_end: RelationEnd;
}

export type DiagramKind =
  | "class"
  | "use-case"
  | "sequence"
  | "communication"
  | "activity"
  | "state-machine"
  | "component"
  | "deployment"
  | "composite-structure"
  | "requirement"
  | "mind-map"
  | "data-flow"
  | "flowchart"
  | "entity-relationship"
  | "timing"
  | "matrix";

export type DiagramLevel = "L0" | "L1" | "L2";

export type ErDisplayMode = "conceptual" | "logical" | "physical" | "both";

/** 全局中英双语命名切换模式 */
export type NamingMode = "logical" | "physical" | "both";

export type EdgeRouteStyle = "straight" | "orthogonal";

export interface Point2D {
  x: number;
  y: number;
}

export interface NodeViewOptions {
  show_attributes: boolean;
  show_operations: boolean;
  hide_private: boolean;
  color_token: string;
  edge_style: EdgeRouteStyle;
  collapsed: boolean;
}

export interface NodePresentation {
  id: string;
  element_id?: string | null;
  custom_title?: string | null;
  custom_guard?: string | null;
  custom_else?: string | null;
  divider_ratio?: number | null;
  node_type: string;
  x: number;
  y: number;
  w: number;
  h: number;
  pinned: boolean;
  parent_node_id?: string | null;
  view: NodeViewOptions;
}

export interface EdgePresentation {
  id: string;
  relation_id?: string | null;
  kind: RelationKind;
  source_node_id: string;
  target_node_id: string;
  source_handle?: string | null;
  target_handle?: string | null;
  label: string;
  style: EdgeRouteStyle;
  waypoints: Point2D[];
  y_offset?: number | null;
  source_label?: string | null;
  target_label?: string | null;
}

export interface DiagramDocument {
  id: string;
  kind: DiagramKind;
  name: string;
  logical_name?: string | null;
  level: DiagramLevel;
  owner_package_id?: string | null;
  owner_element_id?: string | null;
  parent_diagram_id?: string | null;
  er_display_mode: ErDisplayMode;
  pan_x: number;
  pan_y: number;
  zoom: number;
  agent_added: boolean;
  nodes: NodePresentation[];
  edges: EdgePresentation[];
}

export type JournalActor = "agent" | "human";

export interface JournalEntry {
  id: string;
  timestamp: string;
  actor: JournalActor;
  summary: string;
  ops_count: number;
  affected_diagram_ids: string[];
  affected_element_ids: string[];
  before_snapshot?: string | null;
}

export interface ProjectDocument {
  schema_version: number;
  id: string;
  name: string;
  logical_name?: string | null;
  description: string;
  next_seq: number;
  source_documents: Record<string, SourceDocument>;
  glossary: Record<string, GlossaryTerm>;
  requirements: Record<string, RequirementSpec>;
  packages: PackageNode[];
  elements: Record<string, SemanticElement>;
  relations: Record<string, SemanticRelation>;
  diagrams: Record<string, DiagramDocument>;
  open_diagram_ids: string[];
  active_diagram_id?: string | null;
  journal: JournalEntry[];
}

export type ValidationSeverity = "error" | "warning" | "info";

export interface ValidationIssue {
  code: string;
  severity: ValidationSeverity;
  resolved: boolean;
  message: string;
  diagram_id?: string | null;
  element_id?: string | null;
}

export type TraceabilityConclusion = "full_loop" | "shallow" | "uncovered";

export interface CoverageMetrics {
  total_clauses: number;
  active_clauses: number;
  mapped_clauses: number;
  clause_decomposition_rate: number;
  total_requirements: number;
  confirmed_requirements: number;
  assumption_requirements: number;
  question_requirements: number;
  requirement_confirmation_rate: number;
  full_loop_requirements: number;
  shallow_requirements: number;
  uncovered_requirements: number;
  deep_coverage_rate: number;
  total_acceptance_criteria: number;
  verified_acceptance_criteria: number;
  ac_verification_rate: number;
  code_landed_requirements: number;
  code_partial_requirements: number;
  code_landing_rate: number;
}

export interface TraceElementRef {
  element_id: string;
  name: string;
  kind: SemanticKind;
  diagram_ids: string[];
}

export interface MissingOoadMember {
  kind: OoadMemberKind;
  term: string;
  member_dsl: string;
  member_name: string;
  target_element_id?: string | null;
}

export interface TraceabilityRow {
  requirement_id: string;
  code: string;
  category: RequirementCategory;
  priority: RequirementPriority;
  status: RequirementStatus;
  title: string;
  flow_elements: TraceElementRef[];
  model_db_elements: TraceElementRef[];
  code_elements: TraceElementRef[];
  code_status: CodeLandingStatus;
  missing_ooad_members: MissingOoadMember[];
  ac_total: number;
  ac_verified: number;
  conclusion: TraceabilityConclusion;
}

export interface TraceabilityReport {
  metrics: CoverageMetrics;
  rows: TraceabilityRow[];
}

export interface GapSummaryMetrics {
  has_reversed_layer: boolean;
  design_codable_total: number;
  design_realized_count: number;
  design_unimplemented_count: number;
  design_drift_count: number;
  design_realization_rate: number;
  reversed_core_total: number;
  reversed_mapped_count: number;
  reversed_shadow_count: number;
  shadow_subdomain_count: number;
  requirement_code_landed_count: number;
  requirement_code_landing_rate: number;
}

export interface UnimplementedDesignGap {
  design_element_id: string;
  name: string;
  logical_name?: string | null;
  kind: SemanticKind;
  package_name: string;
  requirement_ids: string[];
  requirement_codes: string[];
  expected_operation_count: number;
  expected_column_count: number;
  diagram_ids: string[];
}

export interface ShadowCodeItem {
  reversed_element_id: string;
  name: string;
  logical_name?: string | null;
  kind: SemanticKind;
  subdomain: string;
  subdomain_logical_name: string;
  source_path?: string | null;
  endpoints: string[];
  operation_count: number;
  column_count: number;
  diagram_ids: string[];
}

export interface ShadowSubdomainSummary {
  subdomain: string;
  logical_name: string;
  package_id?: string | null;
  total_core_count: number;
  shadow_count: number;
  sample_elements: string[];
}

export interface MappedContractDrift {
  design_element_id: string;
  design_name: string;
  design_logical_name?: string | null;
  design_kind: SemanticKind;
  design_diagram_ids: string[];
  reversed_element_ids: string[];
  reversed_names: string[];
  reversed_diagram_ids: string[];
  missing_in_code: string[];
  extra_in_code: string[];
  mismatch_notes: string[];
}

export interface ArchitectureGapReport {
  summary: GapSummaryMetrics;
  unimplemented_designs: UnimplementedDesignGap[];
  shadow_subdomains: ShadowSubdomainSummary[];
  shadow_code_items: ShadowCodeItem[];
  contract_drifts: MappedContractDrift[];
}

export type ParsedMember =
  | { Attribute: AttributeDef }
  | { Operation: OperationDef };

export interface ScaffoldSelection {
  l0: boolean;
  l1: boolean;
  l2: boolean;
  skip_unconfirmed: boolean;
}

export interface ScaffoldGateCheck {
  ready: boolean;
  unmapped_clauses: number;
  open_requirements: number;
  missing_ooad_members: number;
  blocking_reasons: string[];
}

export interface ScaffoldActionPreview {
  stage: string;
  action: string;
  target: string;
  detail: string;
}

export interface ScaffoldStagePreview {
  stage: string;
  title: string;
  items: ScaffoldActionPreview[];
}

export interface ScaffoldPreview {
  gate: ScaffoldGateCheck;
  stages: ScaffoldStagePreview[];
  items: ScaffoldActionPreview[];
}

export type BatchOp =
  | {
      op: "upsert_package";
      ref_id?: string | null;
      id?: string | null;
      name: string;
      logical_name?: string | null;
      parent_id?: string | null;
      language?: string | null;
      module_root?: string | null;
      layer?: ModelLayer | null;
    }
  | { op: "delete_package"; id: string }
  | {
      op: "upsert_source_document";
      ref_id?: string | null;
      id?: string | null;
      title: string;
      format: SourceFormat;
      raw_path?: string | null;
      imported_at?: string;
      clauses: SourceClause[];
    }
  | {
      op: "import_docx_source";
      ref_id?: string | null;
      id?: string | null;
      docx_path: string;
      title: string;
      code_prefix?: string | null;
    }
  | {
      op: "set_clauses_ignored";
      source_id: string;
      clause_codes: string[];
      ignored: boolean;
    }
  | { op: "delete_source_document"; id: string }
  | {
      op: "upsert_glossary_term";
      ref_id?: string | null;
      id?: string | null;
      term_zh: string;
      term_en: string;
      definition: string;
      forbidden_synonyms: string[];
    }
  | { op: "delete_glossary_term"; id: string }
  | {
      op: "upsert_requirement";
      ref_id?: string | null;
      id?: string | null;
      code: string;
      category: RequirementCategory;
      priority: RequirementPriority;
      status: RequirementStatus;
      title: string;
      description: string;
      probe_dimension?: string | null;
      gap_note?: string | null;
      source_clause_ids: string[];
      acceptance_criteria: AcceptanceCriterion[];
      ooad: OoadExtraction;
      stakeholder?: string | null;
    }
  | {
      op: "confirm_requirement";
      id: string;
      resolved_note?: string | null;
    }
  | {
      op: "provision_ooad_member";
      requirement_id?: string | null;
      target_element_id: string;
      kind: OoadMemberKind;
      member_dsl: string;
    }
  | { op: "delete_requirement"; id: string }
  | {
      op: "upsert_element";
      ref_id?: string | null;
      id?: string | null;
      kind: SemanticKind;
      name: string;
      logical_name?: string | null;
      package_id?: string | null;
      code?: string | null;
      stereotypes?: string[];
      description?: string;
      attributes?: AttributeDef[];
      operations?: OperationDef[];
      columns?: ColumnDef[];
      enum_literals?: string[];
      state_behaviors?: StateBehaviors | null;
      requirement_ids?: string[];
      source_path?: string | null;
      mapped_table_id?: string | null;
      origin?: ModelLayer | null;
      realized_by_ids?: string[] | null;
      agent_added?: boolean;
    }
  | { op: "delete_element"; id: string }
  | {
      op: "upsert_relation";
      ref_id?: string | null;
      id?: string | null;
      kind: RelationKind;
      name?: string;
      logical_name?: string | null;
      source_id: string;
      target_id: string;
      stereotype?: string | null;
      guard?: string | null;
      effect?: string | null;
      source_end?: RelationEnd;
      target_end?: RelationEnd;
    }
  | { op: "delete_relation"; id: string }
  | {
      op: "create_diagram";
      ref_id?: string | null;
      id?: string | null;
      kind: DiagramKind;
      name: string;
      logical_name?: string | null;
      level?: DiagramLevel;
      owner_package_id?: string | null;
      owner_element_id?: string | null;
      parent_diagram_id?: string | null;
      agent_added?: boolean;
    }
  | {
      op: "update_diagram";
      id: string;
      name?: string;
      logical_name?: string | null;
      level?: DiagramLevel;
      owner_package_id?: string | null;
      owner_element_id?: string | null;
      parent_diagram_id?: string | null;
      er_display_mode?: ErDisplayMode;
      pan_x?: number;
      pan_y?: number;
      zoom?: number;
    }
  | { op: "delete_diagram"; id: string }
  | {
      op: "add_node_presentation";
      ref_id?: string | null;
      id?: string | null;
      diagram_id: string;
      element_id?: string | null;
      custom_title?: string | null;
      custom_guard?: string | null;
      custom_else?: string | null;
      node_type: string;
      x: number;
      y: number;
      w?: number | null;
      h?: number | null;
      pinned?: boolean;
      parent_node_id?: string | null;
      view?: NodeViewOptions | null;
    }
  | {
      op: "update_node_presentation";
      diagram_id: string;
      node_id: string;
      custom_title?: string | null;
      custom_guard?: string | null;
      custom_else?: string | null;
      x?: number;
      y?: number;
      w?: number;
      h?: number;
      pinned?: boolean;
      parent_node_id?: string | null;
      view?: NodeViewOptions;
    }
  | {
      op: "remove_node_presentation";
      diagram_id: string;
      node_id: string;
    }
  | {
      op: "add_edge_presentation";
      ref_id?: string | null;
      id?: string | null;
      diagram_id: string;
      relation_id?: string | null;
      kind: RelationKind;
      source_node_id: string;
      target_node_id: string;
      source_handle?: string | null;
      target_handle?: string | null;
      label?: string;
      style?: EdgeRouteStyle;
      waypoints?: Point2D[];
      y_offset?: number | null;
      source_label?: string | null;
      target_label?: string | null;
    }
  | {
      op: "update_edge_presentation";
      diagram_id: string;
      edge_id: string;
      kind?: RelationKind;
      source_node_id?: string;
      target_node_id?: string;
      source_handle?: string | null;
      target_handle?: string | null;
      label?: string;
      style?: EdgeRouteStyle;
      waypoints?: Point2D[];
      y_offset?: number | null;
      source_label?: string | null;
      target_label?: string | null;
    }
  | {
      op: "remove_edge_presentation";
      diagram_id: string;
      edge_id: string;
    };

export interface NodeMoveUpdate {
  node_id: string;
  x: number;
  y: number;
}

export interface SessionSummary {
  session_id: string;
  title: string;
  logical_name?: string | null;
  file_path?: string | null;
  is_demo: boolean;
  dirty: boolean;
  element_count: number;
  diagram_count: number;
  last_sha256: string;
}

export interface SessionSnapshot {
  session_id: string;
  file_path?: string | null;
  is_demo: boolean;
  dirty: boolean;
  project: ProjectDocument;
  traceability: TraceabilityReport;
  gap_report: ArchitectureGapReport;
  issues: ValidationIssue[];
  external_update: boolean;
}

export interface WorkbenchSnapshot {
  sessions: SessionSummary[];
  active_session_id: string;
  active: SessionSnapshot;
}

/** 前端视图选中目标状态 */
export type WorkbenchSelection =
  | { type: "none" }
  | { type: "node"; nodeId: string; elementId: string | null }
  | { type: "edge"; edgeId: string; relationId: string | null }
  | { type: "element"; elementId: string }
  | { type: "package"; packageId: string }
  | { type: "requirement"; requirementId: string }
  | { type: "source"; sourceDocId: string; clauseId: string };

/** Java 代码模块正反向同步配置选项 */
export interface JavaCodeOptions {
  base_package?: string | null;
  package_ids?: string[];
  include_er_entities?: boolean;
  target_diagram_id?: string | null;
}

/** 单个已导出的纯净 Java 源文件元数据 */
export interface ExportedJavaFile {
  relative_path: string;
  java_package: string;
  type_name: string;
  element_id: string;
  kind: SemanticKind;
}

/** 正向导出 Java 代码模块报告 */
export interface JavaExportReport {
  out_dir: string;
  files: ExportedJavaFile[];
}

/** 单条代码与语义模型结构漂移记录 */
export interface DriftItem {
  category: string;
  target: string;
  detail: string;
}

/** Java 代码与模型架构偏离检查报告 */
export interface CodeDriftReport {
  in_sync: boolean;
  scanned_files: number;
  added_in_code: DriftItem[];
  missing_in_code: DriftItem[];
  signature_mismatches: DriftItem[];
}

/** Java 代码反向同步至模型与架构类图的事务结果 */
export interface JavaSyncResult {
  drift: CodeDriftReport;
  applied_ops_count: number;
  diagram_id?: string | null;
  journal_id?: string | null;
}

/** 代码反向同步 Tauri 聚合响应 */
export interface CodeSyncSessionResponse {
  snapshot: SessionSnapshot;
  result: JavaSyncResult;
}

/** 逆向阶段自动检出的架构异味与技术债线索 */
export interface ArchitectureSmell {
  kind: string;
  severity: string;
  target: string;
  message: string;
}

/** Java + SQL 四阶逆向工程执行报告 */
export interface ReverseCodeReport {
  project_name: string;
  scanned_java_files: number;
  scanned_sql_files: number;
  table_count: number;
  business_domain_count: number;
  core_element_count: number;
  folded_noise_count: number;
  generated_diagrams: string[];
  l0_diagram_ids: string[];
  l1_diagram_ids: string[];
  l2_diagram_ids: string[];
  pending_enrichment_count: number;
  bridged_design_count: number;
  architecture_smells: ArchitectureSmell[];
}

/** 黑盒代码逆向建模 Tauri 聚合响应 */
export interface ReverseCodeSessionResponse {
  snapshot: SessionSnapshot;
  report: ReverseCodeReport;
}
