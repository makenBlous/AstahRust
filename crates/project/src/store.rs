use std::fs;
use std::path::Path;

use astahrust_model::{DiagramFile, DiagramKind, EdgeFile, NodeFile, ProjectFile};

use crate::ProjectError;

pub fn create_project(path: &Path, name: &str) -> Result<ProjectFile, ProjectError> {
    let project = ProjectFile::new(name);
    save_project(path, &project)?;
    Ok(project)
}

pub fn load_project(path: &Path) -> Result<ProjectFile, ProjectError> {
    let text = fs::read_to_string(path).map_err(|err| ProjectError {
        message: format!("failed to read {}: {err}", path.display()),
    })?;
    serde_json::from_str(&text).map_err(|err| ProjectError {
        message: format!("invalid project file: {err}"),
    })
}

pub fn save_project(path: &Path, project: &ProjectFile) -> Result<(), ProjectError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| ProjectError {
            message: format!("failed to create {}: {err}", parent.display()),
        })?;
    }
    let text = serde_json::to_string_pretty(project).map_err(|err| ProjectError {
        message: format!("failed to encode project: {err}"),
    })?;
    fs::write(path, text).map_err(|err| ProjectError {
        message: format!("failed to write {}: {err}", path.display()),
    })
}

pub fn add_diagram(project: &mut ProjectFile, kind: &str, name: &str) -> Result<String, ProjectError> {
    if DiagramKind::parse(kind).is_none() {
        return Err(ProjectError {
            message: format!("unknown diagram kind {kind}"),
        });
    }
    let id = next_id("diagram", project.diagrams.len());
    project.diagrams.push(DiagramFile {
        id: id.clone(),
        kind: kind.to_string(),
        name: name.to_string(),
        nodes: Vec::new(),
        edges: Vec::new(),
    });
    Ok(id)
}

pub fn add_node(
    project: &mut ProjectFile,
    diagram_id: &str,
    name: &str,
    semantic: &str,
    x: f64,
    y: f64,
) -> Result<String, ProjectError> {
    let diagram = diagram_mut(project, diagram_id)?;
    let id = next_id("node", diagram.nodes.len());
    diagram.nodes.push(NodeFile {
        id: id.clone(),
        name: name.to_string(),
        semantic: semantic.to_string(),
        x,
        y,
    });
    Ok(id)
}

pub fn add_edge(
    project: &mut ProjectFile,
    diagram_id: &str,
    source: &str,
    target: &str,
    label: &str,
) -> Result<String, ProjectError> {
    let diagram = diagram_mut(project, diagram_id)?;
    if !diagram.nodes.iter().any(|node| node.id == source) || !diagram.nodes.iter().any(|node| node.id == target) {
        return Err(ProjectError {
            message: "edge endpoints must be nodes on the diagram".to_string(),
        });
    }
    let id = next_id("edge", diagram.edges.len());
    diagram.edges.push(EdgeFile {
        id: id.clone(),
        source: source.to_string(),
        target: target.to_string(),
        label: label.to_string(),
    });
    Ok(id)
}

pub fn set_label(
    project: &mut ProjectFile,
    diagram_id: &str,
    element_id: &str,
    kind: &str,
    label: &str,
) -> Result<(), ProjectError> {
    let diagram = diagram_mut(project, diagram_id)?;
    match kind {
        "node" => {
            let node = diagram.nodes.iter_mut().find(|node| node.id == element_id).ok_or_else(|| ProjectError {
                message: format!("missing node {element_id}"),
            })?;
            node.name = label.to_string();
        }
        "edge" => {
            let edge = diagram.edges.iter_mut().find(|edge| edge.id == element_id).ok_or_else(|| ProjectError {
                message: format!("missing edge {element_id}"),
            })?;
            edge.label = label.to_string();
        }
        other => {
            return Err(ProjectError {
                message: format!("unknown element kind {other}"),
            });
        }
    }
    Ok(())
}

pub fn delete_diagram(project: &mut ProjectFile, diagram_id: &str) -> Result<(), ProjectError> {
    let before = project.diagrams.len();
    project.diagrams.retain(|diagram| diagram.id != diagram_id);
    if project.diagrams.len() == before {
        return Err(ProjectError {
            message: format!("missing diagram {diagram_id}"),
        });
    }
    Ok(())
}

pub fn delete_element(
    project: &mut ProjectFile,
    diagram_id: &str,
    element_id: &str,
    kind: &str,
) -> Result<(), ProjectError> {
    let diagram = diagram_mut(project, diagram_id)?;
    match kind {
        "node" => {
            let before = diagram.nodes.len();
            diagram.nodes.retain(|node| node.id != element_id);
            if diagram.nodes.len() == before {
                return Err(ProjectError {
                    message: format!("missing node {element_id}"),
                });
            }
            diagram.edges.retain(|edge| edge.source != element_id && edge.target != element_id);
        }
        "edge" => {
            let before = diagram.edges.len();
            diagram.edges.retain(|edge| edge.id != element_id);
            if diagram.edges.len() == before {
                return Err(ProjectError {
                    message: format!("missing edge {element_id}"),
                });
            }
        }
        other => {
            return Err(ProjectError {
                message: format!("unknown element kind {other}"),
            });
        }
    }
    Ok(())
}

pub fn layout_diagram(project: &mut ProjectFile, diagram_id: &str) -> Result<(), ProjectError> {
    let diagram = diagram_mut(project, diagram_id)?;
    for (index, node) in diagram.nodes.iter_mut().enumerate() {
        node.x = (index % 4) as f64 * 220.0;
        node.y = (index / 4) as f64 * 140.0;
    }
    Ok(())
}

fn diagram_mut<'a>(project: &'a mut ProjectFile, diagram_id: &str) -> Result<&'a mut DiagramFile, ProjectError> {
    project.diagrams.iter_mut().find(|diagram| diagram.id == diagram_id).ok_or_else(|| ProjectError {
        message: format!("missing diagram {diagram_id}"),
    })
}

fn next_id(prefix: &str, len: usize) -> String {
    format!("{prefix}-{}", len + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_diagram_removes_only_that_diagram() {
        let mut project = ProjectFile::new("p");
        let kept = add_diagram(&mut project, "use-case", "Checkout").unwrap();
        let removed = add_diagram(&mut project, "class", "Order").unwrap();
        delete_diagram(&mut project, &removed).unwrap();
        assert_eq!(project.diagrams.len(), 1);
        assert_eq!(project.diagrams[0].id, kept);
    }
}
