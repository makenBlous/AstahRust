//! `astahrust-model` V2 领域模型 Schema 定义。
//!
//! 严格对齐 NextGen Workbench 设计规范第 5 节（`schema_version = 2`），
//! 作为全系统唯一的数据契约真源，覆盖一等公民需求基线、OOAD 提取结构、
//! 语义元素与关系层、图表视图投影层、变更日志及只读追溯诊断模型。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// 当前项目文件架构版本号（V2 架构，零 v1 兼容）。
pub const SCHEMA_VERSION: u32 = 2;

fn default_zoom() -> f64 {
    1.0
}

fn default_true() -> bool {
    true
}

// ============================================================================
// 5.1 顶层工程、需求基线与命名空间
// ============================================================================

/// 顶层项目工程文档（单一真源 JSON 文档结构）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectDocument {
    /// 固定为 [`SCHEMA_VERSION`] (`2`)。
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    /// 中文逻辑命名（默认展示层优先使用，关键词保留英文）。
    #[serde(default)]
    pub logical_name: Option<String>,
    #[serde(default)]
    pub description: String,
    /// 单调递增 ID 计数器，永不因删除回退。
    pub next_seq: u64,
    /// 原始需求源仓库（一等公民，按 ID 有序）。
    #[serde(default)]
    pub source_documents: BTreeMap<String, SourceDocument>,
    /// 统一术语表（一等公民，按 ID 有序）。
    #[serde(default)]
    pub glossary: BTreeMap<String, GlossaryTerm>,
    /// 结构化需求规格仓库（一等公民，按 ID 有序）。
    #[serde(default)]
    pub requirements: BTreeMap<String, RequirementSpec>,
    /// 多级包命名空间。
    #[serde(default)]
    pub packages: Vec<PackageNode>,
    /// 语义元素仓库（按 ID 有序）。
    #[serde(default)]
    pub elements: BTreeMap<String, SemanticElement>,
    /// 语义关系仓库（按 ID 有序）。
    #[serde(default)]
    pub relations: BTreeMap<String, SemanticRelation>,
    /// 图表投影仓库（按 ID 有序）。
    #[serde(default)]
    pub diagrams: BTreeMap<String, DiagramDocument>,
    #[serde(default)]
    pub open_diagram_ids: Vec<String>,
    #[serde(default)]
    pub active_diagram_id: Option<String>,
    /// 变更事务与回滚日志。
    #[serde(default)]
    pub journal: Vec<JournalEntry>,
}

impl ProjectDocument {
    /// 创建一个空的 V2 项目工程文档。
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            id: id.into(),
            name: name.into(),
            logical_name: None,
            description: description.into(),
            next_seq: 1,
            source_documents: BTreeMap::new(),
            glossary: BTreeMap::new(),
            requirements: BTreeMap::new(),
            packages: Vec::new(),
            elements: BTreeMap::new(),
            relations: BTreeMap::new(),
            diagrams: BTreeMap::new(),
            open_diagram_ids: Vec::new(),
            active_diagram_id: None,
            journal: Vec::new(),
        }
    }
}

/// 模型空间分层标识（正向设计层 `Design` / 逆向现状层 `Reversed`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelLayer {
    /// 正向架构设计空间。
    Design,
    /// 代码现状逆向空间（As-Is）。
    Reversed,
}

/// 多级包命名空间节点。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageNode {
    pub id: String,
    pub name: String,
    /// 中文逻辑命名（默认展示层优先使用，关键词保留英文）。
    #[serde(default)]
    pub logical_name: Option<String>,
    #[serde(default)]
    pub parent_id: Option<String>,
    /// 目标实现语言标识（如 `rust`、`java`、`typescript`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// 对应源码模块根目录相对路径。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module_root: Option<String>,
    /// 模型空间分层标识（未指定时默认归属正向设计空间）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<ModelLayer>,
}

// ============================================================================
// 5.2 一等公民需求基线与语义层
// ============================================================================

/// 原始需求文档格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceFormat {
    Docx,
    Emmx,
    SrsMarkdown,
    PlainText,
}

/// 需求原文切片的块类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClauseKind {
    Heading,
    Paragraph,
    TableRow,
    ListItem,
}

/// 启发式词性下划线标注类别（对象名词 / 行为动词 / 性能与规则约束）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PosKind {
    NounObject,
    VerbBehavior,
    ConstraintMetric,
}

/// 需求原文条款上的轻量词性标注。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClauseAnnotation {
    pub pos: PosKind,
    pub phrase: String,
}

/// 需求原文切片条款。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceClause {
    pub id: String,
    /// 稳定条款锚点，如 `SRC-01`。
    pub code: String,
    pub kind: ClauseKind,
    #[serde(default)]
    pub section: String,
    pub text: String,
    /// 寒暄/封面/目录等无业务含义条款标记。
    #[serde(default)]
    pub ignored: bool,
    /// 轻量词性下划线标注（蓝=对象名词/紫=行为动词/青=性能规则）。
    #[serde(default)]
    pub annotations: Vec<ClauseAnnotation>,
}

/// 导入的原始需求源文档。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceDocument {
    pub id: String,
    pub title: String,
    pub format: SourceFormat,
    #[serde(default)]
    pub raw_path: Option<String>,
    #[serde(default)]
    pub imported_at: String,
    #[serde(default)]
    pub clauses: Vec<SourceClause>,
}

/// 统一领域术语词典条目。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlossaryTerm {
    pub id: String,
    pub term_zh: String,
    pub term_en: String,
    #[serde(default)]
    pub definition: String,
    /// 禁止在模型命名中漂移使用的同义词。
    #[serde(default)]
    pub forbidden_synonyms: Vec<String>,
}

/// 需求三分法类别（`Functional` / `BusinessRule` / `NonFunctional`，以及可选高层 `Goal`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequirementCategory {
    Functional,
    BusinessRule,
    NonFunctional,
    Goal,
}

/// 需求优先级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RequirementPriority {
    P0,
    P1,
    P2,
}

/// 需求确认状态（拍板状态机）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequirementStatus {
    Confirmed,
    Assumption,
    Question,
}

/// 结构化验收标准（`AC-xx`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptanceCriterion {
    pub id: String,
    /// 验收标准编号，如 `AC-01`。
    pub code: String,
    pub description: String,
    #[serde(default)]
    pub verified_by_element_ids: Vec<String>,
    #[serde(default)]
    pub verified_by_relation_ids: Vec<String>,
}

/// Abbott OOAD 提取出的候选领域对象引用。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OoadObjectRef {
    pub term: String,
    pub target: String,
    pub kind: SemanticKind,
    #[serde(default)]
    pub element_id: Option<String>,
}

/// OOAD 成员级提取的目标成员类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OoadMemberKind {
    Attribute,
    Method,
    Column,
}

/// Abbott OOAD 提取出的候选行为方法/属性/字段引用。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OoadMemberRef {
    pub term: String,
    pub member_dsl: String,
    #[serde(default)]
    pub target_element_id: Option<String>,
    pub member_name: String,
    pub kind: OoadMemberKind,
}

/// Abbott OOAD 提取出的量化约束指标。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OoadMetric {
    pub label: String,
    pub value: String,
}

/// Abbott OOAD 动名词五维结构。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OoadExtraction {
    #[serde(default)]
    pub objects: Vec<OoadObjectRef>,
    #[serde(default)]
    pub behaviors: Vec<OoadMemberRef>,
    #[serde(default)]
    pub attributes: Vec<OoadMemberRef>,
    #[serde(default)]
    pub metrics: Vec<OoadMetric>,
}

/// 结构化需求规格条目。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequirementSpec {
    pub id: String,
    /// 全项目唯一需求编号，如 `FR-01`, `BR-01`, `NFR-01`。
    pub code: String,
    pub category: RequirementCategory,
    pub priority: RequirementPriority,
    pub status: RequirementStatus,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// 六维工程缺口探针维度标识。
    #[serde(default)]
    pub probe_dimension: Option<String>,
    /// 假设依据或待澄清缺口说明。
    #[serde(default)]
    pub gap_note: Option<String>,
    /// 溯源指向 `SourceClause.id`。
    #[serde(default)]
    pub source_clause_ids: Vec<String>,
    #[serde(default)]
    pub acceptance_criteria: Vec<AcceptanceCriterion>,
    /// Abbott OOAD 动名词五维结构。
    #[serde(default)]
    pub ooad: OoadExtraction,
    #[serde(default)]
    pub stakeholder: Option<String>,
}

/// 语义元素类型（覆盖结构、用例、交互、活动、状态机、数据流、ER、需求与标注）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticKind {
    // 结构与架构
    Class,
    Interface,
    AbstractClass,
    Enum,
    Service,
    ValueObject,
    Component,
    Node,
    Artifact,
    Port,
    // 用例
    Actor,
    UseCase,
    SystemBoundary,
    // 交互与行为
    Lifeline,
    CombinedFragment,
    Action,
    Decision,
    ForkJoin,
    Swimlane,
    InitialNode,
    FinalNode,
    ObjectNode,
    // 状态机
    State,
    InitialState,
    FinalState,
    ChoiceState,
    // 数据流与实体关系
    Process,
    ExternalEntity,
    DataStore,
    DfdAnchor,
    Table,
    ErDomain,
    ErEntity,
    ErAttribute,
    ErRelationship,
    // 需求、脑图与标注
    Requirement,
    TestCase,
    MindTopic,
    Note,
    Text,
}

/// UML 成员可见性修饰符。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    #[default]
    Public,
    Private,
    Protected,
    Package,
}

/// 类/接口结构化属性定义。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeDef {
    pub visibility: Visibility,
    pub name: String,
    /// 中文逻辑命名（默认展示层优先使用，关键词保留英文）。
    #[serde(default)]
    pub logical_name: Option<String>,
    pub data_type: String,
    #[serde(default)]
    pub multiplicity: Option<String>,
    #[serde(default)]
    pub default_value: Option<String>,
}

/// 方法参数定义。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterDef {
    pub name: String,
    pub data_type: String,
}

/// 类/接口/服务结构化方法定义。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationDef {
    pub visibility: Visibility,
    pub name: String,
    /// 中文逻辑命名（默认展示层优先使用，关键词保留英文）。
    #[serde(default)]
    pub logical_name: Option<String>,
    #[serde(default)]
    pub params: Vec<ParameterDef>,
    pub return_type: String,
    /// 对外契约端点或入口签名（如 `POST /api/orders`、`cmd:place_order`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// 方法前置契约条件列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preconditions: Vec<String>,
    /// 方法后置契约条件列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub postconditions: Vec<String>,
    /// 方法级关联的需求 ID 列表（绑定 `RequirementSpec.id`）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requirement_ids: Vec<String>,
}

/// 物理/逻辑 ER 表字段定义。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnDef {
    /// 物理列名。
    pub name: String,
    /// 逻辑中文名。
    #[serde(default)]
    pub logical_name: Option<String>,
    pub data_type: String,
    #[serde(default)]
    pub pk: bool,
    #[serde(default)]
    pub fk: bool,
    #[serde(default)]
    pub not_null: bool,
    #[serde(default)]
    pub unique: bool,
    #[serde(default)]
    pub default_value: Option<String>,
}

/// 状态节点内部行为定义（`entry` / `do` / `exit`）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StateBehaviors {
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub do_activity: Option<String>,
    #[serde(default)]
    pub exit: Option<String>,
}

/// 语义模型核心元素（跨图复用的单一语义实体）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticElement {
    pub id: String,
    pub kind: SemanticKind,
    pub name: String,
    #[serde(default)]
    pub logical_name: Option<String>,
    #[serde(default)]
    pub package_id: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub stereotypes: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub attributes: Vec<AttributeDef>,
    #[serde(default)]
    pub operations: Vec<OperationDef>,
    #[serde(default)]
    pub columns: Vec<ColumnDef>,
    #[serde(default)]
    pub enum_literals: Vec<String>,
    #[serde(default)]
    pub state_behaviors: Option<StateBehaviors>,
    /// 多对多绑定 `RequirementSpec.id`。
    #[serde(default)]
    pub requirement_ids: Vec<String>,
    /// 对应源码文件路径（相对工程根目录）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    /// 关联的持久化表/ER 实体元素 ID（指向 `SemanticElement.id`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapped_table_id: Option<String>,
    /// 元素起源分层（正向设计 `Design` / 逆向现状 `Reversed`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<ModelLayer>,
    /// 正向设计元素映射到的逆向代码元素 ID 列表（`Design -> Reversed` 落地桥接）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub realized_by_ids: Vec<String>,
    #[serde(default)]
    pub tags: BTreeMap<String, String>,
    #[serde(default)]
    pub agent_added: bool,
}

impl SemanticElement {
    /// 构造一个最小化的语义元素（其余集合与可选字段保持为空）。
    pub fn minimal(
        id: impl Into<String>,
        kind: SemanticKind,
        name: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            logical_name: None,
            package_id: None,
            code: None,
            stereotypes: Vec::new(),
            description: String::new(),
            attributes: Vec::new(),
            operations: Vec::new(),
            columns: Vec::new(),
            enum_literals: Vec::new(),
            state_behaviors: None,
            requirement_ids: Vec::new(),
            source_path: None,
            mapped_table_id: None,
            origin: None,
            realized_by_ids: Vec::new(),
            tags: BTreeMap::new(),
            agent_added: false,
        }
    }
}

/// 语义关系类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RelationKind {
    Association,
    Aggregation,
    Composition,
    Generalization,
    Realization,
    Dependency,
    Include,
    Extend,
    SyncMessage,
    AsyncMessage,
    ReturnMessage,
    Transition,
    ControlFlow,
    DataFlow,
    ErIdentifying,
    ErNonIdentifying,
    ErLink,
    ErManyToMany,
    ErSubtype,
    Derive,
    Satisfy,
    Verify,
    Trace,
    NoteLink,
}

/// ER 关系基数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErCardinality {
    One,
    ZeroOne,
    OneMany,
    ZeroMany,
}

/// 语义关系端点定义。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RelationEnd {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub multiplicity: Option<String>,
    #[serde(default)]
    pub cardinality: Option<ErCardinality>,
    #[serde(default)]
    pub navigable: Option<bool>,
}

/// 语义关系实体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticRelation {
    pub id: String,
    pub kind: RelationKind,
    #[serde(default)]
    pub name: String,
    /// 中文逻辑命名（默认展示层优先使用，关键词保留英文）。
    #[serde(default)]
    pub logical_name: Option<String>,
    pub source_id: String,
    pub target_id: String,
    #[serde(default)]
    pub stereotype: Option<String>,
    #[serde(default)]
    pub guard: Option<String>,
    #[serde(default)]
    pub effect: Option<String>,
    #[serde(default)]
    pub source_end: RelationEnd,
    #[serde(default)]
    pub target_end: RelationEnd,
}

// ============================================================================
// 5.3 视图层：DiagramDocument、NodePresentation、EdgePresentation
// ============================================================================

/// 支持的全部 16 种软件工程图表类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiagramKind {
    Class,
    UseCase,
    Sequence,
    Communication,
    Activity,
    StateMachine,
    Component,
    Deployment,
    CompositeStructure,
    Requirement,
    MindMap,
    DataFlow,
    EntityRelationship,
    Timing,
    Matrix,
    Flowchart,
}

impl DiagramKind {
    /// 全部 16 种图表类型枚举列表（顺序固定）。
    pub const ALL: [DiagramKind; 16] = [
        Self::Class,
        Self::UseCase,
        Self::Sequence,
        Self::Communication,
        Self::Activity,
        Self::StateMachine,
        Self::Component,
        Self::Deployment,
        Self::CompositeStructure,
        Self::Requirement,
        Self::MindMap,
        Self::DataFlow,
        Self::EntityRelationship,
        Self::Timing,
        Self::Matrix,
        Self::Flowchart,
    ];

    /// 返回标准 kebab-case 字符串标签。
    pub fn label(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::UseCase => "use-case",
            Self::Sequence => "sequence",
            Self::Communication => "communication",
            Self::Activity => "activity",
            Self::StateMachine => "state-machine",
            Self::Component => "component",
            Self::Deployment => "deployment",
            Self::CompositeStructure => "composite-structure",
            Self::Requirement => "requirement",
            Self::MindMap => "mind-map",
            Self::DataFlow => "data-flow",
            Self::EntityRelationship => "entity-relationship",
            Self::Timing => "timing",
            Self::Matrix => "matrix",
            Self::Flowchart => "flowchart",
        }
    }

    /// 从 kebab-case（或等价驼峰/下划线）字符串解析图表类型。
    pub fn parse(s: &str) -> Option<Self> {
        let normalized = s.trim().to_ascii_lowercase().replace('_', "-");
        match normalized.as_str() {
            "class" => Some(Self::Class),
            "use-case" | "usecase" => Some(Self::UseCase),
            "sequence" => Some(Self::Sequence),
            "communication" => Some(Self::Communication),
            "activity" => Some(Self::Activity),
            "state-machine" | "statemachine" => Some(Self::StateMachine),
            "component" => Some(Self::Component),
            "deployment" => Some(Self::Deployment),
            "composite-structure" | "compositestructure" => Some(Self::CompositeStructure),
            "requirement" => Some(Self::Requirement),
            "mind-map" | "mindmap" => Some(Self::MindMap),
            "data-flow" | "dataflow" => Some(Self::DataFlow),
            "entity-relationship" | "entityrelationship" | "er" => Some(Self::EntityRelationship),
            "timing" => Some(Self::Timing),
            "matrix" => Some(Self::Matrix),
            "flowchart" | "flow-chart" => Some(Self::Flowchart),
            _ => None,
        }
    }
}

impl fmt::Display for DiagramKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// 三阶渐进建模层级（`L0` 宏观边界 / `L1` 领域类与交互 / `L2` 状态与物理表）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub enum DiagramLevel {
    L0,
    #[default]
    L1,
    L2,
}

/// ER 图显示模式（概念视图 / 逻辑视图 / 物理视图 / 双视图）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ErDisplayMode {
    Conceptual,
    #[default]
    Logical,
    Physical,
    Both,
}

/// 连线路由样式（直线 / 正交折线）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EdgeRouteStyle {
    Straight,
    #[default]
    Orthogonal,
}

/// 二维画布坐标点。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

/// 图表视图投影文档。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramDocument {
    pub id: String,
    pub kind: DiagramKind,
    pub name: String,
    /// 中文逻辑命名（默认展示层优先使用，关键词保留英文）。
    #[serde(default)]
    pub logical_name: Option<String>,
    #[serde(default)]
    pub level: DiagramLevel,
    #[serde(default)]
    pub owner_package_id: Option<String>,
    /// 挂载父元素（下钻起点）。
    #[serde(default)]
    pub owner_element_id: Option<String>,
    /// 挂载父图（面包屑回退路径）。
    #[serde(default)]
    pub parent_diagram_id: Option<String>,
    #[serde(default)]
    pub er_display_mode: ErDisplayMode,
    #[serde(default)]
    pub pan_x: f64,
    #[serde(default)]
    pub pan_y: f64,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
    #[serde(default)]
    pub agent_added: bool,
    #[serde(default)]
    pub nodes: Vec<NodePresentation>,
    #[serde(default)]
    pub edges: Vec<EdgePresentation>,
}

impl DiagramDocument {
    /// 创建一个空图表投影文档（默认缩放 `1.0`，正交路由）。
    pub fn empty(
        id: impl Into<String>,
        kind: DiagramKind,
        name: impl Into<String>,
        level: DiagramLevel,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            logical_name: None,
            level,
            owner_package_id: None,
            owner_element_id: None,
            parent_diagram_id: None,
            er_display_mode: ErDisplayMode::default(),
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            agent_added: false,
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }
}

/// 节点渲染视图选项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeViewOptions {
    #[serde(default = "default_true")]
    pub show_attributes: bool,
    #[serde(default = "default_true")]
    pub show_operations: bool,
    #[serde(default)]
    pub hide_private: bool,
    #[serde(default)]
    pub color_token: String,
    #[serde(default)]
    pub edge_style: EdgeRouteStyle,
    #[serde(default)]
    pub collapsed: bool,
}

impl Default for NodeViewOptions {
    fn default() -> Self {
        Self {
            show_attributes: true,
            show_operations: true,
            hide_private: false,
            color_token: String::new(),
            edge_style: EdgeRouteStyle::Orthogonal,
            collapsed: false,
        }
    }
}

/// 图表节点视图投影。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodePresentation {
    pub id: String,
    /// 指向 `SemanticElement.id`；纯图形注记等可为 `None`。
    #[serde(default)]
    pub element_id: Option<String>,
    #[serde(default)]
    pub custom_title: Option<String>,
    /// 供组合片段 `alt`/`opt` 使用的守卫条件。
    #[serde(default)]
    pub custom_guard: Option<String>,
    #[serde(default)]
    pub custom_else: Option<String>,
    /// `CombinedFragment` (`alt`) 分割线相对高度比例（`0.15..=0.85`），未设置时默认 `0.52`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divider_ratio: Option<f64>,
    pub node_type: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// 人类手工拖拽置 `true`，增量布局保留其坐标。
    #[serde(default)]
    pub pinned: bool,
    /// 泳道/边界等嵌套父节点 ID。
    #[serde(default)]
    pub parent_node_id: Option<String>,
    #[serde(default)]
    pub view: NodeViewOptions,
}

impl NodePresentation {
    /// 为指定语义元素创建一个带默认尺寸与视图选项的节点投影。
    pub fn for_element(
        node_id: impl Into<String>,
        element_id: impl Into<String>,
        node_type: impl Into<String>,
        x: f64,
        y: f64,
    ) -> Self {
        Self {
            id: node_id.into(),
            element_id: Some(element_id.into()),
            custom_title: None,
            custom_guard: None,
            custom_else: None,
            divider_ratio: None,
            node_type: node_type.into(),
            x,
            y,
            w: 180.0,
            h: 100.0,
            pinned: false,
            parent_node_id: None,
            view: NodeViewOptions::default(),
        }
    }
}

/// 图表边视图投影。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgePresentation {
    pub id: String,
    /// 指向 `SemanticRelation.id`。
    #[serde(default)]
    pub relation_id: Option<String>,
    pub kind: RelationKind,
    pub source_node_id: String,
    pub target_node_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub style: EdgeRouteStyle,
    #[serde(default)]
    pub waypoints: Vec<Point2D>,
    /// 时序图消息 Y 坐标。
    #[serde(default)]
    pub y_offset: Option<f64>,
    #[serde(default)]
    pub source_label: Option<String>,
    #[serde(default)]
    pub target_label: Option<String>,
    /// 源端锚点句柄 ID（如 `top-1`、`right-2`、`s-bottom`、`t-top` 等）。
    #[serde(default)]
    pub source_handle: Option<String>,
    /// 目标端锚点句柄 ID（如 `left-1`、`bottom-2`、`t-top` 等）。
    #[serde(default)]
    pub target_handle: Option<String>,
}

// ============================================================================
// 5.4 变更事务日志、校验结果与只读追溯诊断模型
// ============================================================================

/// 变更操作者身份。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalActor {
    Agent,
    Human,
}

/// 批提交变更日志（支持整批原子回滚）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: String,
    pub timestamp: String,
    pub actor: JournalActor,
    pub summary: String,
    pub ops_count: usize,
    #[serde(default)]
    pub affected_diagram_ids: Vec<String>,
    #[serde(default)]
    pub affected_element_ids: Vec<String>,
    /// 批提交前紧凑 JSON 快照，支持整批原子回滚。
    #[serde(default)]
    pub before_snapshot: Option<String>,
}

/// 静态校验问题严重级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity {
    Error,
    Warning,
    Info,
}

/// 静态规则校验问题记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// 规则码，如 `DFD-BAL-01`, `UML-INT-02`, `ER-FK-03`, `SRC-UNMAPPED-01` 等。
    pub code: String,
    pub severity: ValidationSeverity,
    pub resolved: bool,
    pub message: String,
    #[serde(default)]
    pub diagram_id: Option<String>,
    #[serde(default)]
    pub element_id: Option<String>,
}

/// 需求设计覆盖闭环结论（只读诊断，不落盘）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceabilityConclusion {
    FullLoop,
    Shallow,
    Uncovered,
}

/// 需求对应的代码落地状态（只读诊断，不落盘）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CodeLandingStatus {
    /// 项目尚未引入逆向代码层。
    #[default]
    NotReversed,
    /// 已完整落地到逆向代码元素。
    Landed,
    /// 部分落地（仅部分设计元素已实现或存在缺口）。
    Partial,
    /// 尚未在逆向代码中落地。
    Unimplemented,
}

/// 四级覆盖率漏斗指标（只读诊断，不落盘）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoverageMetrics {
    pub total_clauses: usize,
    /// `ignored == false` 的有效原文条款数。
    pub active_clauses: usize,
    /// 已被至少一条 `RequirementSpec` 引用的条款数。
    pub mapped_clauses: usize,
    /// 四级漏斗 L1: 条款拆解率。
    pub clause_decomposition_rate: f64,
    pub total_requirements: usize,
    pub confirmed_requirements: usize,
    pub assumption_requirements: usize,
    pub question_requirements: usize,
    /// 四级漏斗 L2: 需求确认率。
    pub requirement_confirmation_rate: f64,
    pub full_loop_requirements: usize,
    pub shallow_requirements: usize,
    pub uncovered_requirements: usize,
    /// 四级漏斗 L3: 架构深层覆盖率。
    pub deep_coverage_rate: f64,
    pub total_acceptance_criteria: usize,
    pub verified_acceptance_criteria: usize,
    /// 四级漏斗 L4: 验收标准印证率。
    pub ac_verification_rate: f64,
    /// 已完整落地到逆向代码的需求数。
    #[serde(default)]
    pub code_landed_requirements: usize,
    /// 部分落地到逆向代码的需求数。
    #[serde(default)]
    pub code_partial_requirements: usize,
    /// 需求代码落地率。
    #[serde(default)]
    pub code_landing_rate: f64,
}

/// 追溯矩阵中关联的设计元素引用。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceElementRef {
    pub element_id: String,
    pub name: String,
    pub kind: SemanticKind,
    #[serde(default)]
    pub diagram_ids: Vec<String>,
}

/// OOAD 成员级落地缺口记录（供一键 `[+ 补建]` 使用）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingOoadMember {
    pub kind: OoadMemberKind,
    pub term: String,
    pub member_dsl: String,
    pub member_name: String,
    #[serde(default)]
    pub target_element_id: Option<String>,
}

/// 4 列设计覆盖核对表行记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceabilityRow {
    pub requirement_id: String,
    pub code: String,
    pub category: RequirementCategory,
    pub priority: RequirementPriority,
    pub status: RequirementStatus,
    pub title: String,
    /// 列 2「业务与流程设计」：L0 业务入口 + L1 交互/活动流。
    #[serde(default)]
    pub flow_elements: Vec<TraceElementRef>,
    /// 列 3「领域模型与数据表」：L1 领域结构 + L1/L2 状态与物理表。
    #[serde(default)]
    pub model_db_elements: Vec<TraceElementRef>,
    /// 列 4「代码现实落地」：直接或通过 `realized_by_ids` 桥接关联的逆向代码元素。
    #[serde(default)]
    pub code_elements: Vec<TraceElementRef>,
    /// 需求级代码落地状态。
    #[serde(default)]
    pub code_status: CodeLandingStatus,
    /// OOAD 成员级落地缺口统计（供一键 `[+ 补建]`）。
    #[serde(default)]
    pub missing_ooad_members: Vec<MissingOoadMember>,
    pub ac_total: usize,
    pub ac_verified: usize,
    pub conclusion: TraceabilityConclusion,
}

/// 实时计算的全链路追溯诊断报告。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceabilityReport {
    pub metrics: CoverageMetrics,
    #[serde(default)]
    pub rows: Vec<TraceabilityRow>,
}

// ============================================================================
// 5.5 双空间架构差距分析只读诊断模型（Design vs Reversed）
// ============================================================================

/// 正逆向双空间架构差距总览指标。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GapSummaryMetrics {
    pub has_reversed_layer: bool,
    pub design_codable_total: usize,
    pub design_realized_count: usize,
    pub design_unimplemented_count: usize,
    pub design_drift_count: usize,
    pub design_realization_rate: f64,
    pub reversed_core_total: usize,
    pub reversed_mapped_count: usize,
    pub reversed_shadow_count: usize,
    pub shadow_subdomain_count: usize,
    pub requirement_code_landed_count: usize,
    pub requirement_code_landing_rate: f64,
}

/// 正向设计未编码落地缺口项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnimplementedDesignGap {
    pub design_element_id: String,
    pub name: String,
    pub logical_name: Option<String>,
    pub kind: SemanticKind,
    pub package_name: String,
    #[serde(default)]
    pub requirement_ids: Vec<String>,
    #[serde(default)]
    pub requirement_codes: Vec<String>,
    pub expected_operation_count: usize,
    pub expected_column_count: usize,
    #[serde(default)]
    pub diagram_ids: Vec<String>,
}

/// 代码侧野生（未映射到正向设计与需求）元素条目。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShadowCodeItem {
    pub reversed_element_id: String,
    pub name: String,
    pub logical_name: Option<String>,
    pub kind: SemanticKind,
    pub subdomain: String,
    pub subdomain_logical_name: String,
    pub source_path: Option<String>,
    #[serde(default)]
    pub endpoints: Vec<String>,
    pub operation_count: usize,
    pub column_count: usize,
    #[serde(default)]
    pub diagram_ids: Vec<String>,
}

/// 野生代码按业务子域聚合摘要。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShadowSubdomainSummary {
    pub subdomain: String,
    pub logical_name: String,
    pub package_id: Option<String>,
    pub total_core_count: usize,
    pub shadow_count: usize,
    #[serde(default)]
    pub sample_elements: Vec<String>,
}

/// 已映射设计元素与代码实现之间的契约偏离记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MappedContractDrift {
    pub design_element_id: String,
    pub design_name: String,
    pub design_logical_name: Option<String>,
    pub design_kind: SemanticKind,
    #[serde(default)]
    pub design_diagram_ids: Vec<String>,
    #[serde(default)]
    pub reversed_element_ids: Vec<String>,
    #[serde(default)]
    pub reversed_names: Vec<String>,
    #[serde(default)]
    pub reversed_diagram_ids: Vec<String>,
    #[serde(default)]
    pub missing_in_code: Vec<String>,
    #[serde(default)]
    pub extra_in_code: Vec<String>,
    #[serde(default)]
    pub mismatch_notes: Vec<String>,
}

/// 双空间架构差距全量只读分析报告。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchitectureGapReport {
    pub summary: GapSummaryMetrics,
    #[serde(default)]
    pub unimplemented_designs: Vec<UnimplementedDesignGap>,
    #[serde(default)]
    pub shadow_subdomains: Vec<ShadowSubdomainSummary>,
    #[serde(default)]
    pub shadow_code_items: Vec<ShadowCodeItem>,
    #[serde(default)]
    pub contract_drifts: Vec<MappedContractDrift>,
}
