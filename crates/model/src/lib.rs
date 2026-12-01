//! `astahrust-model` —— AstahRust V2 领域模型、成员 DSL 与引用不变量校验库。
//!
//! 本 crate 是整个工作区（`project` / `diagram` / `mcp` / `cli` / `desktop`）
//! 唯一的数据 Schema 真源。

pub mod dsl;
pub mod schema;
pub mod validation;

pub use dsl::{parse_member_dsl, ParsedMember};
pub use schema::*;
pub use validation::validate_document_invariants;

impl ProjectDocument {
    /// 基于单调递增计数器 `next_seq` 分配全局唯一 ID（`<prefix>-<seq>`）。
    ///
    /// 若偶发与现有任意实体 ID 冲突则继续递增直到全库唯一，永不复用已删除的 ID。
    pub fn allocate_id(&mut self, prefix: &str) -> String {
        let trimmed = prefix.trim();
        let p = if trimmed.is_empty() { "id" } else { trimmed };
        loop {
            self.next_seq = self.next_seq.saturating_add(1);
            let candidate = format!("{p}-{}", self.next_seq);
            if !self.contains_global_id(&candidate) {
                return candidate;
            }
        }
    }

    /// 检查给定 ID 是否已被任意全局命名空间占用。
    pub fn contains_global_id(&self, id: &str) -> bool {
        if self.source_documents.contains_key(id)
            || self.glossary.contains_key(id)
            || self.requirements.contains_key(id)
            || self.elements.contains_key(id)
            || self.relations.contains_key(id)
            || self.diagrams.contains_key(id)
        {
            return true;
        }
        if self
            .source_documents
            .values()
            .any(|src| src.clauses.iter().any(|c| c.id == id))
        {
            return true;
        }
        if self
            .requirements
            .values()
            .any(|req| req.acceptance_criteria.iter().any(|ac| ac.id == id))
        {
            return true;
        }
        if self.packages.iter().any(|pkg| pkg.id == id) {
            return true;
        }
        self.diagrams.values().any(|diag| {
            diag.nodes.iter().any(|n| n.id == id) || diag.edges.iter().any(|e| e.id == id)
        })
    }

    /// 校验当前项目文档是否满足全部 V2 领域引用不变量。
    pub fn validate_invariants(&self) -> Result<(), Vec<String>> {
        validate_document_invariants(self)
    }

    /// 从指定图表中移出节点投影及该图内连接到它的边投影。
    ///
    /// 仅移除视图投影，保留底层 [`SemanticElement`] 与其他图表中的投影。
    pub fn remove_node_from_diagram(&mut self, diagram_id: &str, node_id: &str) -> bool {
        let Some(diag) = self.diagrams.get_mut(diagram_id) else {
            return false;
        };
        let before_len = diag.nodes.len();
        diag.nodes.retain(|n| n.id != node_id);
        if diag.nodes.len() == before_len {
            return false;
        }
        for node in &mut diag.nodes {
            if node.parent_node_id.as_deref() == Some(node_id) {
                node.parent_node_id = None;
            }
        }
        diag.edges
            .retain(|e| e.source_node_id != node_id && e.target_node_id != node_id);
        true
    }

    /// 从语义库永久删除指定元素，并级联清理全库所有视图与追溯引用。
    ///
    /// 清理范围包括：
    /// - 关联 [`SemanticRelation`]；
    /// - 所有图表中的关联 [`NodePresentation`] 与 [`EdgePresentation`]（含悬空 `parent_node_id` 置 `None`）；
    /// - 图表的悬空 `owner_element_id` 置 `None`；
    /// - 验收标准 `verified_by_element_ids` / `verified_by_relation_ids`；
    /// - OOAD 提取记录中的 `OoadObjectRef.element_id` 与 `OoadMemberRef.target_element_id`。
    pub fn delete_element_cascade(&mut self, element_id: &str) -> bool {
        if self.elements.remove(element_id).is_none() {
            return false;
        }

        let removed_relation_ids: Vec<String> = self
            .relations
            .iter()
            .filter(|(_, rel)| rel.source_id == element_id || rel.target_id == element_id)
            .map(|(id, _)| id.clone())
            .collect();
        for rid in &removed_relation_ids {
            self.relations.remove(rid);
        }

        for diag in self.diagrams.values_mut() {
            if diag.owner_element_id.as_deref() == Some(element_id) {
                diag.owner_element_id = None;
            }
            let removed_node_ids: Vec<String> = diag
                .nodes
                .iter()
                .filter(|n| n.element_id.as_deref() == Some(element_id))
                .map(|n| n.id.clone())
                .collect();

            if !removed_node_ids.is_empty() {
                diag.nodes.retain(|n| !removed_node_ids.contains(&n.id));
                for node in &mut diag.nodes {
                    if let Some(pid) = &node.parent_node_id {
                        if removed_node_ids.contains(pid) {
                            node.parent_node_id = None;
                        }
                    }
                }
            }

            diag.edges.retain(|e| {
                !removed_node_ids.contains(&e.source_node_id)
                    && !removed_node_ids.contains(&e.target_node_id)
                    && e.relation_id
                        .as_ref()
                        .map_or(true, |rid| !removed_relation_ids.contains(rid))
            });
        }

        for req in self.requirements.values_mut() {
            for ac in &mut req.acceptance_criteria {
                ac.verified_by_element_ids.retain(|eid| eid != element_id);
                ac.verified_by_relation_ids
                    .retain(|rid| !removed_relation_ids.contains(rid));
            }
            for obj in &mut req.ooad.objects {
                if obj.element_id.as_deref() == Some(element_id) {
                    obj.element_id = None;
                }
            }
            for mem in req
                .ooad
                .behaviors
                .iter_mut()
                .chain(req.ooad.attributes.iter_mut())
            {
                if mem.target_element_id.as_deref() == Some(element_id) {
                    mem.target_element_id = None;
                }
            }
        }

        for other in self.elements.values_mut() {
            other.realized_by_ids.retain(|rid| rid != element_id);
            if other.mapped_table_id.as_deref() == Some(element_id) {
                other.mapped_table_id = None;
            }
        }

        true
    }
}
