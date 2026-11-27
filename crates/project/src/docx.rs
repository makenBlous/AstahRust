//! `.docx` 流式结构化解析、纯文本条款切片与启发式 Abbott OOAD 初稿提取。
//!
//! 基于 `zip` + `quick-xml` 流式读取 `word/document.xml`，还原标题层级（`Heading1..6`）、
//! 列表项、正文与 Markdown 表格，并生成带稳定 `SRC-xx` 编号及启发式词性标注的
//! [`SourceClause`] 列表。

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use astahrust_model::{
    AcceptanceCriterion, ClauseAnnotation, ClauseKind, GlossaryTerm, OoadExtraction,
    OoadMemberKind, OoadMemberRef, OoadMetric, OoadObjectRef, PosKind, ProjectDocument,
    RequirementCategory, RequirementPriority, RequirementSpec, RequirementStatus, SemanticKind,
    SourceClause,
};
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

use crate::store::ProjectError;

/// `.docx` 提取出的结构化章节。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocxSection {
    pub heading: String,
    pub level: u8,
    pub body: String,
}

/// `.docx` 解析完整产物。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocxDocument {
    pub markdown: String,
    pub sections: Vec<DocxSection>,
    pub clauses: Vec<SourceClause>,
}

/// 解析 `.docx` 文件，提取保留标题层级、列表与表格的 Markdown、章节结构及条款切片。
pub fn extract_docx(path: &Path) -> Result<DocxDocument, ProjectError> {
    let file = File::open(path).map_err(|err| {
        ProjectError::DocxError(format!("无法打开 docx 文件 {}: {err}", path.display()))
    })?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|err| ProjectError::DocxError(format!("无效的 docx 压缩包: {err}")))?;
    let mut entry = archive
        .by_name("word/document.xml")
        .map_err(|_| ProjectError::DocxError("docx 缺少 word/document.xml".to_string()))?;

    let mut xml = String::new();
    entry
        .read_to_string(&mut xml)
        .map_err(|err| ProjectError::DocxError(format!("读取 word/document.xml 失败: {err}")))?;

    parse_word_document_xml(&xml)
}

#[derive(Debug, Default)]
struct ParagraphState {
    style: Option<String>,
    is_list: bool,
    in_text: bool,
    text: String,
}

#[derive(Debug, Default)]
struct TableState {
    rows: Vec<Vec<String>>,
    current_row: Vec<String>,
    current_cell_parts: Vec<String>,
    in_row: bool,
    in_cell: bool,
}

/// 流式解析 `word/document.xml` 内容。
fn parse_word_document_xml(xml: &str) -> Result<DocxDocument, ProjectError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut markdown_blocks: Vec<String> = Vec::new();
    let mut sections: Vec<DocxSection> = Vec::new();
    let mut clauses: Vec<SourceClause> = Vec::new();

    let mut current_section_title = String::new();
    let mut seq: usize = 1;

    let mut para: Option<ParagraphState> = None;
    let mut table: Option<TableState> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let qname = e.name();
                match local_name(qname.as_ref()) {
                    "tbl" => {
                        table = Some(TableState::default());
                    }
                    "tr" => {
                        if let Some(tbl) = table.as_mut() {
                            tbl.in_row = true;
                            tbl.current_row.clear();
                        }
                    }
                    "tc" => {
                        if let Some(tbl) = table.as_mut() {
                            tbl.in_cell = true;
                            tbl.current_cell_parts.clear();
                        }
                    }
                    "p" => {
                        para = Some(ParagraphState::default());
                    }
                    "pStyle" => {
                        if let Some(p) = para.as_mut() {
                            p.style = attr_val(e, "val");
                        }
                    }
                    "numPr" => {
                        if let Some(p) = para.as_mut() {
                            p.is_list = true;
                        }
                    }
                    "t" => {
                        if let Some(p) = para.as_mut() {
                            p.in_text = true;
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                let qname = e.name();
                match local_name(qname.as_ref()) {
                    "pStyle" => {
                        if let Some(p) = para.as_mut() {
                            p.style = attr_val(e, "val");
                        }
                    }
                    "numPr" => {
                        if let Some(p) = para.as_mut() {
                            p.is_list = true;
                        }
                    }
                    "tab" => {
                        if let Some(p) = para.as_mut() {
                            p.text.push(' ');
                        }
                    }
                    "br" | "cr" => {
                        if let Some(p) = para.as_mut() {
                            p.text.push(' ');
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                if let Some(p) = para.as_mut() {
                    if p.in_text {
                        p.text.push_str(&e.xml10_content());
                    }
                }
            }
            Ok(Event::GeneralRef(e)) => {
                if let Some(p) = para.as_mut() {
                    if p.in_text {
                        let raw = e.xml10_content();
                        p.text.push_str(&decode_entity(&raw));
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let qname = e.name();
                match local_name(qname.as_ref()) {
                    "t" => {
                        if let Some(p) = para.as_mut() {
                            p.in_text = false;
                        }
                    }
                    "p" => {
                        if let Some(p) = para.take() {
                            let clean = normalize_whitespace(&p.text);
                            if !clean.is_empty() {
                                if let Some(tbl) = table.as_mut() {
                                    if tbl.in_cell {
                                        tbl.current_cell_parts.push(clean);
                                    }
                                } else if let Some(level) = heading_level(p.style.as_deref()) {
                                    let hashes = "#".repeat(level as usize);
                                    markdown_blocks.push(format!("{hashes} {clean}"));
                                    current_section_title = clean.clone();
                                    sections.push(DocxSection {
                                        heading: clean.clone(),
                                        level,
                                        body: String::new(),
                                    });
                                    clauses.push(build_clause(
                                        seq,
                                        ClauseKind::Heading,
                                        &current_section_title,
                                        &clean,
                                    ));
                                    seq += 1;
                                } else if p.is_list {
                                    markdown_blocks.push(format!("- {clean}"));
                                    append_section_body(&mut sections, &clean);
                                    clauses.push(build_clause(
                                        seq,
                                        ClauseKind::ListItem,
                                        &current_section_title,
                                        &clean,
                                    ));
                                    seq += 1;
                                } else {
                                    markdown_blocks.push(clean.clone());
                                    append_section_body(&mut sections, &clean);
                                    clauses.push(build_clause(
                                        seq,
                                        ClauseKind::Paragraph,
                                        &current_section_title,
                                        &clean,
                                    ));
                                    seq += 1;
                                }
                            }
                        }
                    }
                    "tc" => {
                        if let Some(tbl) = table.as_mut() {
                            tbl.in_cell = false;
                            let cell_text = tbl.current_cell_parts.join(" ");
                            tbl.current_row.push(cell_text);
                            tbl.current_cell_parts.clear();
                        }
                    }
                    "tr" => {
                        if let Some(tbl) = table.as_mut() {
                            tbl.in_row = false;
                            if tbl.current_row.iter().any(|c| !c.is_empty()) {
                                let row_line = format!("| {} |", tbl.current_row.join(" | "));
                                append_section_body(&mut sections, &row_line);
                                clauses.push(build_clause(
                                    seq,
                                    ClauseKind::TableRow,
                                    &current_section_title,
                                    &row_line,
                                ));
                                seq += 1;
                                tbl.rows.push(std::mem::take(&mut tbl.current_row));
                            } else {
                                tbl.current_row.clear();
                            }
                        }
                    }
                    "tbl" => {
                        if let Some(tbl) = table.take() {
                            if !tbl.rows.is_empty() {
                                let md_table = render_markdown_table(&tbl.rows);
                                markdown_blocks.push(md_table);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(ProjectError::DocxError(format!(
                    "word/document.xml 语法解析错误: {err}"
                )));
            }
            _ => {}
        }
    }

    Ok(DocxDocument {
        markdown: markdown_blocks.join("\n\n"),
        sections,
        clauses,
    })
}

fn local_name(full: &str) -> &str {
    match full.rfind(':') {
        Some(idx) => &full[idx + 1..],
        None => full,
    }
}

fn attr_val(e: &quick_xml::events::BytesStart<'_>, target_local: &str) -> Option<String> {
    for attr in e.attributes().flatten() {
        if local_name(attr.key.as_ref()) == target_local {
            if let Ok(v) = attr.normalized_value(XmlVersion::Explicit1_0) {
                return Some(v.into_owned());
            }
        }
    }
    None
}

fn decode_entity(raw: &str) -> String {
    match raw {
        "amp" => "&".to_string(),
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        _ if raw.starts_with("#x") || raw.starts_with("#X") => {
            u32::from_str_radix(&raw[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
                .unwrap_or_else(|| format!("&{raw};"))
        }
        _ if raw.starts_with('#') => raw[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string())
            .unwrap_or_else(|| format!("&{raw};")),
        _ => format!("&{raw};"),
    }
}

fn heading_level(style: Option<&str>) -> Option<u8> {
    let s = style?.trim();
    let lower = s.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("heading") {
        let trimmed = rest.trim();
        if let Ok(lvl) = trimmed.parse::<u8>() {
            return Some(lvl.clamp(1, 6));
        }
    }
    if lower == "title" {
        return Some(1);
    }
    None
}

fn append_section_body(sections: &mut [DocxSection], text: &str) {
    if let Some(last) = sections.last_mut() {
        if !last.body.is_empty() {
            last.body.push('\n');
        }
        last.body.push_str(text);
    }
}

fn render_markdown_table(rows: &[Vec<String>]) -> String {
    let col_count = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if col_count == 0 {
        return String::new();
    }
    let mut lines = Vec::new();
    for (idx, row) in rows.iter().enumerate() {
        let mut cells = Vec::with_capacity(col_count);
        for c in 0..col_count {
            let val = row.get(c).map(|s| s.replace('|', "\\|")).unwrap_or_default();
            cells.push(val);
        }
        lines.push(format!("| {} |", cells.join(" | ")));
        if idx == 0 {
            let sep = vec!["---"; col_count].join(" | ");
            lines.push(format!("| {sep} |"));
        }
    }
    lines.join("\n")
}

fn normalize_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 对纯文本或 Markdown 需求描述按标题/列表/表格行/段落切分为 [`SourceClause`] 列表。
///
/// `start_seq` 为起始序号（通常传 `1`，将依次生成 `SRC-01`, `SRC-02`...）。
pub fn slice_plain_text_clauses(text: &str, start_seq: usize) -> Vec<SourceClause> {
    let mut clauses = Vec::new();
    let mut seq = start_seq.max(1);
    let mut current_section = String::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        // 跳过 Markdown 表格分隔线 | --- | --- |
        if line.starts_with('|')
            && line
                .trim_matches('|')
                .split('|')
                .all(|seg| seg.trim().chars().all(|c| c == '-' || c == ':'))
        {
            continue;
        }

        let (kind, clean_text) = if let Some(rest) = strip_markdown_heading(line) {
            current_section = rest.to_string();
            (ClauseKind::Heading, rest.to_string())
        } else if let Some(rest) = strip_list_prefix(line) {
            (ClauseKind::ListItem, rest.to_string())
        } else if line.starts_with('|') && line.ends_with('|') {
            (ClauseKind::TableRow, line.to_string())
        } else {
            (ClauseKind::Paragraph, line.to_string())
        };

        let clean = normalize_whitespace(&clean_text);
        if clean.is_empty() {
            continue;
        }

        clauses.push(build_clause(seq, kind, &current_section, &clean));
        seq += 1;
    }

    clauses
}

fn strip_markdown_heading(line: &str) -> Option<&str> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) {
        let rest = line[hashes..].trim();
        if !rest.is_empty() {
            return Some(rest);
        }
    }
    None
}

fn strip_list_prefix(line: &str) -> Option<&str> {
    for prefix in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return Some(rest.trim());
        }
    }
    // 有序列表 "1. xxx"
    if let Some((num, rest)) = line.split_once(". ") {
        if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
            return Some(rest.trim());
        }
    }
    None
}

fn build_clause(seq: usize, kind: ClauseKind, section: &str, text: &str) -> SourceClause {
    let ignored = is_boilerplate_clause(kind, text);
    let annotations = if ignored {
        Vec::new()
    } else {
        annotate_clause_pos(text)
    };
    SourceClause {
        id: format!("clause-{seq}"),
        code: format!("SRC-{seq:02}"),
        kind,
        section: section.to_string(),
        text: text.to_string(),
        ignored,
        annotations,
    }
}

fn is_boilerplate_clause(kind: ClauseKind, text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    if matches!(kind, ClauseKind::Heading) {
        let lower = trimmed.to_ascii_lowercase();
        return matches!(
            lower.as_str(),
            "目录" | "修订记录" | "版本历史" | "toc" | "table of contents" | "致谢"
        );
    }
    false
}

/// 启发式 Abbott 词性标注（对象名词 / 行为动词 / 约束指标）。
pub fn annotate_clause_pos(text: &str) -> Vec<ClauseAnnotation> {
    let mut annotations = Vec::new();
    let mut seen = BTreeSet::new();

    // 1. 约束与量化指标（ConstraintMetric）
    for metric in extract_metric_phrases(text) {
        if seen.insert((PosKind::ConstraintMetric as u8, metric.clone())) {
            annotations.push(ClauseAnnotation {
                pos: PosKind::ConstraintMetric,
                phrase: metric,
            });
        }
    }
    for kw in [
        "不得", "禁止", "必须", "超时", "自动", "发货前", "支付前", "仅限", "最多", "至少", "不超过",
    ] {
        if text.contains(kw) && seen.insert((PosKind::ConstraintMetric as u8, kw.to_string())) {
            annotations.push(ClauseAnnotation {
                pos: PosKind::ConstraintMetric,
                phrase: kw.to_string(),
            });
        }
    }

    // 2. 行为动词（VerbBehavior）
    for verb in [
        "提交", "发起", "申请", "审核", "审批", "支付", "扣减", "冻结", "退款", "退单", "取消",
        "创建", "更新", "删除", "查询", "导出", "通知", "验证", "校验", "计算", "生成", "处理",
        "submit", "create", "pay", "refund", "cancel", "approve", "deduct", "verify",
    ] {
        if contains_token_or_substr(text, verb)
            && seen.insert((PosKind::VerbBehavior as u8, verb.to_string()))
        {
            annotations.push(ClauseAnnotation {
                pos: PosKind::VerbBehavior,
                phrase: verb.to_string(),
            });
        }
    }

    // 3. 领域对象名词（NounObject）
    for noun in [
        "用户", "买家", "卖家", "管理员", "系统", "订单", "退款单", "退款申请", "退单", "库存",
        "商品", "支付单", "支付", "账户", "账单", "优惠券", "物流", "发货", "状态", "记录",
    ] {
        if text.contains(noun) && seen.insert((PosKind::NounObject as u8, noun.to_string())) {
            annotations.push(ClauseAnnotation {
                pos: PosKind::NounObject,
                phrase: noun.to_string(),
            });
        }
    }
    // 识别英文 PascalCase 名词对象（如 Order, RefundOrder）
    for token in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if token.len() >= 3
            && token.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            && token.chars().any(|c| c.is_ascii_lowercase())
            && seen.insert((PosKind::NounObject as u8, token.to_string()))
        {
            annotations.push(ClauseAnnotation {
                pos: PosKind::NounObject,
                phrase: token.to_string(),
            });
        }
    }

    annotations
}

fn contains_token_or_substr(text: &str, word: &str) -> bool {
    if word.is_ascii() {
        text.to_ascii_lowercase().contains(&word.to_ascii_lowercase())
    } else {
        text.contains(word)
    }
}

fn extract_metric_phrases(text: &str) -> Vec<String> {
    let mut metrics = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let is_cmp = matches!(chars[i], '<' | '>' | '≤' | '≥');
        let is_digit = chars[i].is_ascii_digit();
        if is_cmp || is_digit {
            let start = i;
            if is_cmp {
                i += 1;
                while i < chars.len() && (chars[i] == '=' || chars[i].is_whitespace()) {
                    i += 1;
                }
            }
            let mut has_digit = false;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '%')
            {
                if chars[i].is_ascii_digit() {
                    has_digit = true;
                }
                i += 1;
            }
            if has_digit {
                while i < chars.len()
                    && (chars[i].is_ascii_alphabetic()
                        || matches!(chars[i], '秒' | '分' | '时' | '天' | '次' | '条'))
                {
                    i += 1;
                }
                let phrase: String = chars[start..i].iter().collect();
                let trimmed = phrase.trim().to_string();
                if !trimmed.is_empty() {
                    metrics.push(trimmed);
                }
                continue;
            }
        }
        i += 1;
    }
    metrics
}

/// 根据已导入文档中的指定条款 ID，启发式 1:N 拆解生成结构化需求与候选术语并写入 `doc`。
///
/// 能够从一句复合需求中同时拆解出 `FR`、`BR`（含待确认规则提示）与 `NFR`，并附带初始 `OoadExtraction`。
/// 返回新写入 `doc.requirements` 的需求 ID 列表。
pub fn draft_requirements_from_clauses(
    doc: &mut ProjectDocument,
    clause_ids: &[String],
) -> Vec<String> {
    let mut selected_clauses = Vec::new();
    for cid in clause_ids {
        for src in doc.source_documents.values() {
            if let Some(c) = src.clauses.iter().find(|c| &c.id == cid) {
                selected_clauses.push(c.clone());
                break;
            }
        }
    }

    let (draft_terms, draft_reqs) = draft_requirements_preview(&selected_clauses);

    // 合并候选术语（按 term_en 去重）
    for mut term in draft_terms {
        let exists = doc
            .glossary
            .values()
            .any(|g| g.term_en.eq_ignore_ascii_case(&term.term_en) || g.term_zh == term.term_zh);
        if !exists {
            term.id = doc.allocate_id("gls");
            doc.glossary.insert(term.id.clone(), term);
        }
    }

    // 统计现有 FR/BR/NFR 序号以避免 code 冲突
    let mut fr_seq = next_code_seq(doc, "FR-");
    let mut br_seq = next_code_seq(doc, "BR-");
    let mut nfr_seq = next_code_seq(doc, "NFR-");

    let mut created_ids = Vec::new();
    for mut req in draft_reqs {
        req.id = doc.allocate_id("req");
        req.code = match req.category {
            RequirementCategory::BusinessRule => {
                let code = format!("BR-{br_seq:02}");
                br_seq += 1;
                code
            }
            RequirementCategory::NonFunctional => {
                let code = format!("NFR-{nfr_seq:02}");
                nfr_seq += 1;
                code
            }
            RequirementCategory::Functional | RequirementCategory::Goal => {
                let code = format!("FR-{fr_seq:02}");
                fr_seq += 1;
                code
            }
        };
        for ac in &mut req.acceptance_criteria {
            ac.id = doc.allocate_id("ac");
        }
        let rid = req.id.clone();
        doc.requirements.insert(rid.clone(), req);
        created_ids.push(rid);
    }

    created_ids
}

fn next_code_seq(doc: &ProjectDocument, prefix: &str) -> usize {
    let max_existing = doc
        .requirements
        .values()
        .filter_map(|r| r.code.strip_prefix(prefix)?.parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    max_existing + 1
}

/// 纯函数启发式拆解：将条款切片 1:N 转化为候选术语词典与初始 `RequirementSpec` 列表。
pub fn draft_requirements_preview(
    clauses: &[SourceClause],
) -> (Vec<GlossaryTerm>, Vec<RequirementSpec>) {
    let mut terms: Vec<GlossaryTerm> = Vec::new();
    let mut seen_terms: BTreeSet<String> = BTreeSet::new();
    let mut reqs: Vec<RequirementSpec> = Vec::new();

    let mut fr_idx = 1usize;
    let mut br_idx = 1usize;
    let mut nfr_idx = 1usize;
    let mut ac_idx = 1usize;

    for clause in clauses {
        if clause.ignored || matches!(clause.kind, ClauseKind::Heading) {
            continue;
        }

        let nouns: Vec<String> = clause
            .annotations
            .iter()
            .filter(|a| a.pos == PosKind::NounObject)
            .map(|a| a.phrase.clone())
            .collect();
        let verbs: Vec<String> = clause
            .annotations
            .iter()
            .filter(|a| a.pos == PosKind::VerbBehavior)
            .map(|a| a.phrase.clone())
            .collect();
        let metrics: Vec<String> = clause
            .annotations
            .iter()
            .filter(|a| a.pos == PosKind::ConstraintMetric)
            .map(|a| a.phrase.clone())
            .collect();

        for noun in &nouns {
            let en = map_zh_noun_to_en(noun);
            if seen_terms.insert(en.clone()) {
                terms.push(GlossaryTerm {
                    id: format!("gls-draft-{}", terms.len() + 1),
                    term_zh: noun.clone(),
                    term_en: en,
                    definition: format!("从原文 {} 识别的领域概念「{}」", clause.code, noun),
                    forbidden_synonyms: Vec::new(),
                });
            }
        }

        let ooad = build_initial_ooad(&nouns, &verbs, &metrics);

        // 1) 功能需求 FR
        let title_fr = summarize_title(&clause.text, 24);
        reqs.push(RequirementSpec {
            id: format!("req-draft-{}", reqs.len() + 1),
            code: format!("FR-{fr_idx:02}"),
            category: RequirementCategory::Functional,
            priority: RequirementPriority::P0,
            status: RequirementStatus::Confirmed,
            title: title_fr.clone(),
            description: clause.text.clone(),
            probe_dimension: None,
            gap_note: None,
            source_clause_ids: vec![clause.id.clone()],
            acceptance_criteria: vec![AcceptanceCriterion {
                id: format!("ac-draft-{ac_idx}"),
                code: format!("AC-{ac_idx:02}"),
                description: format!("验证「{title_fr}」主流程与异常边界可正确执行"),
                verified_by_element_ids: Vec::new(),
                verified_by_relation_ids: Vec::new(),
            }],
            ooad: ooad.clone(),
            stakeholder: nouns.first().cloned(),
        });
        fr_idx += 1;
        ac_idx += 1;

        // 2) 若条款中包含前置条件/规则/状态约束，额外裂变出 BR（待拍板状态）
        let has_rule_signal = [
            "前", "若", "如果", "必须", "禁止", "不得", "超时", "自动", "仅限", "规则", "校验",
        ]
        .iter()
        .any(|kw| clause.text.contains(kw));
        if has_rule_signal {
            reqs.push(RequirementSpec {
                id: format!("req-draft-{}", reqs.len() + 1),
                code: format!("BR-{br_idx:02}"),
                category: RequirementCategory::BusinessRule,
                priority: RequirementPriority::P0,
                status: RequirementStatus::Question,
                title: format!("{}：业务规则约束", summarize_title(&clause.text, 16)),
                description: format!("源自 {}：{}", clause.code, clause.text),
                probe_dimension: Some("前置条件与业务规则边界".to_string()),
                gap_note: Some("待确认该规则的例外场景、超时阈值与失败回退策略".to_string()),
                source_clause_ids: vec![clause.id.clone()],
                acceptance_criteria: vec![AcceptanceCriterion {
                    id: format!("ac-draft-{ac_idx}"),
                    code: format!("AC-{ac_idx:02}"),
                    description: "违反规则条件时必须拦截并给出明确错误提示".to_string(),
                    verified_by_element_ids: Vec::new(),
                    verified_by_relation_ids: Vec::new(),
                }],
                ooad: ooad.clone(),
                stakeholder: None,
            });
            br_idx += 1;
            ac_idx += 1;
        }

        // 3) 若条款包含量化指标（ms/%/QPS/< / > 等），额外裂变出 NFR
        let metric_values: Vec<String> = extract_metric_phrases(&clause.text);
        if !metric_values.is_empty()
            || ["响应", "并发", "性能", "可用性", "延迟", "吞吐"]
                .iter()
                .any(|kw| clause.text.contains(kw))
        {
            let mut nfr_ooad = OoadExtraction::default();
            for m in &metric_values {
                nfr_ooad.metrics.push(OoadMetric {
                    label: "性能/容量约束".to_string(),
                    value: m.clone(),
                });
            }
            reqs.push(RequirementSpec {
                id: format!("req-draft-{}", reqs.len() + 1),
                code: format!("NFR-{nfr_idx:02}"),
                category: RequirementCategory::NonFunctional,
                priority: RequirementPriority::P1,
                status: RequirementStatus::Assumption,
                title: format!("非功能指标：{}", metric_values.join(", ")),
                description: format!("源自 {} 的量化服务质量要求：{}", clause.code, clause.text),
                probe_dimension: Some("非功能与合规约束".to_string()),
                gap_note: Some("需确认该指标的统计口径（如 P95/P99）及压测基线".to_string()),
                source_clause_ids: vec![clause.id.clone()],
                acceptance_criteria: Vec::new(),
                ooad: nfr_ooad,
                stakeholder: None,
            });
            nfr_idx += 1;
        }
    }

    (terms, reqs)
}

fn build_initial_ooad(nouns: &[String], verbs: &[String], metrics: &[String]) -> OoadExtraction {
    let mut ooad = OoadExtraction::default();
    let mut primary_target = "DomainEntity".to_string();

    for noun in nouns {
        let en = map_zh_noun_to_en(noun);
        if primary_target == "DomainEntity" && !is_actor_noun(noun) {
            primary_target = en.clone();
        }
        let kind = if is_actor_noun(noun) {
            SemanticKind::Actor
        } else {
            SemanticKind::Class
        };
        ooad.objects.push(OoadObjectRef {
            term: noun.clone(),
            target: en,
            kind,
            element_id: None,
        });
    }

    for verb in verbs {
        let method_name = map_verb_to_method(verb);
        ooad.behaviors.push(OoadMemberRef {
            term: verb.clone(),
            member_dsl: format!("+ {method_name}(): void"),
            target_element_id: None,
            member_name: method_name,
            kind: OoadMemberKind::Method,
        });
    }

    for m in metrics {
        ooad.metrics.push(OoadMetric {
            label: "约束条件".to_string(),
            value: m.clone(),
        });
    }

    let _ = primary_target;
    ooad
}

fn is_actor_noun(noun: &str) -> bool {
    matches!(noun, "用户" | "买家" | "卖家" | "管理员" | "User" | "Admin")
}

fn map_zh_noun_to_en(noun: &str) -> String {
    match noun {
        "用户" => "User".to_string(),
        "买家" => "Buyer".to_string(),
        "卖家" => "Seller".to_string(),
        "管理员" => "Admin".to_string(),
        "系统" => "System".to_string(),
        "订单" => "Order".to_string(),
        "退款单" | "退款申请" | "退单" => "RefundOrder".to_string(),
        "库存" => "Inventory".to_string(),
        "商品" => "Product".to_string(),
        "支付单" | "支付" => "Payment".to_string(),
        "账户" => "Account".to_string(),
        "账单" => "Bill".to_string(),
        "优惠券" => "Coupon".to_string(),
        "物流" | "发货" => "Shipment".to_string(),
        "状态" => "Status".to_string(),
        "记录" => "Record".to_string(),
        other => other.to_string(),
    }
}

fn map_verb_to_method(verb: &str) -> String {
    match verb {
        "提交" | "发起" | "申请" => "submitRequest".to_string(),
        "审核" | "审批" => "review".to_string(),
        "支付" => "pay".to_string(),
        "扣减" => "deduct".to_string(),
        "冻结" => "freeze".to_string(),
        "退款" | "退单" => "refund".to_string(),
        "取消" => "cancel".to_string(),
        "创建" => "create".to_string(),
        "更新" => "update".to_string(),
        "删除" => "delete".to_string(),
        "查询" => "query".to_string(),
        "导出" => "export".to_string(),
        "通知" => "notify".to_string(),
        "验证" | "校验" => "validate".to_string(),
        "计算" => "calculate".to_string(),
        "生成" => "generate".to_string(),
        "处理" => "handle".to_string(),
        other => other.to_ascii_lowercase(),
    }
}

fn summarize_title(text: &str, max_chars: usize) -> String {
    let clean = text.trim().trim_end_matches(['。', '.', '；', ';']);
    let mut out = String::new();
    for (idx, ch) in clean.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
