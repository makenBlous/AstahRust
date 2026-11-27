use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use astahrust_model::{Class, Model, Package};
use astahrust_project::{ExtractedGraph, GraphValue};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        eprintln!("usage: astahrust <open|xml|diagrams|layout|elements|svg|graph> <file.asta>");
        eprintln!("       astahrust save <file.asta> <out.json>");
        eprintln!("       astahrust plugins <plugin-dir>");
        eprintln!("       astahrust files <app-dir>");
        eprintln!("       astahrust mcp");
        return ExitCode::from(2);
    };
    if command == "mcp" {
        if args.next().is_some() {
            eprintln!("usage: astahrust mcp");
            return ExitCode::from(2);
        }
        return match astahrust_mcp::serve_stdio() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(1)
            }
        };
    }
    let Some(path) = args.next() else {
        eprintln!("usage: astahrust {command} <file.asta>");
        return ExitCode::from(2);
    };
    let extra = args.next();
    if args.next().is_some() {
        eprintln!("usage: astahrust {command} <file.asta>");
        return ExitCode::from(2);
    }
    if command == "files" {
        return match astahrust_project::extract_install(Path::new(&path)) {
            Ok(extract) => {
                println!("files {}", extract.files.len());
                println!("jar_entries {}", extract.jar_entries.len());
                println!("classes {}", extract.classes.len());
                let methods_with_code = extract.classes.iter().flat_map(|class| &class.methods).filter(|method| {
                    method.split(",code=").nth(1).is_some_and(|size| size != "0")
                }).count();
                println!("methods_with_code {methods_with_code}");
                println!("texts {}", extract.texts.len());
                println!("jimage_names {}", extract.jimage_names.len());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(1)
            }
        };
    }
    if command == "plugins" {
        return match astahrust_project::read_plugins(Path::new(&path)) {
            Ok(plugins) => {
                for plugin in plugins {
                    println!("plugin {} {} {}", plugin.file_name, plugin.symbolic_name, plugin.version);
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(1)
            }
        };
    }
    if command == "save" {
        let Some(out) = extra else {
            eprintln!("usage: astahrust save <file.asta> <out.json>");
            return ExitCode::from(2);
        };
        let model = match astahrust_project::open_asta(Path::new(&path)) {
            Ok(model) => model,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(1);
            }
        };
        let graph = match astahrust_project::open_graph(Path::new(&path)) {
            Ok(graph) => graph,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(1);
            }
        };
        return match std::fs::write(&out, model_json_with_graph(&model, &graph)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(1)
            }
        };
    }
    if extra.is_some() {
        eprintln!("usage: astahrust {command} <file.asta>");
        return ExitCode::from(2);
    }

    if command == "graph" {
        return match astahrust_project::open_graph(Path::new(&path)) {
            Ok(graph) => {
                print_graph(&graph);
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(1)
            }
        };
    }

    let model = match command.as_str() {
        "open" | "xml" | "diagrams" | "layout" | "elements" | "svg" => match astahrust_project::open_asta(Path::new(&path)) {
            Ok(model) => model,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(1);
            }
        },
        other => {
            eprintln!("unknown command {other}");
            return ExitCode::from(2);
        }
    };

    match command.as_str() {
        "open" => print_model(&model),
        "xml" => {
            let stdout = io::stdout();
            let mut out = stdout.lock();
            if let Err(error) = write_xml(&mut out, &model) {
                eprintln!("{error}");
                return ExitCode::from(1);
            }
        }
        "diagrams" => print_diagrams(&model),
        "layout" => print!("{}", astahrust_diagram::class_diagram_text(&model)),
        "elements" => print_elements(&model),
        "svg" => print!("{}", astahrust_diagram::figures_svg(&model)),
        _ => unreachable!(),
    }
    ExitCode::SUCCESS
}

fn print_model(model: &Model) {
    println!("model {}", model.name);
    for package in &model.packages {
        print_package(package);
    }
    for class in &model.classes {
        print_class(class);
    }
    for association in &model.associations {
        println!("association {}", association.name);
    }
}

fn print_package(package: &Package) {
    println!("package {}", package.name);
    for child in &package.packages {
        print_package(child);
    }
    for class in &package.classes {
        print_class(class);
    }
}

fn print_class(class: &Class) {
    println!("class {}", class.name);
    for attribute in &class.attributes {
        println!(
            "attribute {} {} {} {}",
            class.name, attribute.name, attribute.type_expression, attribute.visibility
        );
    }
    for operation in &class.operations {
        println!(
            "operation {} {} {} {}",
            class.name, operation.name, operation.return_type, operation.visibility
        );
    }
    for nested in &class.nested {
        print_class(nested);
    }
}

fn print_elements(model: &Model) {
    if model.elements.is_empty() {
        println!("elements 0");
        return;
    }
    for element in &model.elements {
        if element.detail.is_empty() {
            println!("element {} {}", element.kind, element.name);
        } else {
            println!("element {} {} {}", element.kind, element.name, element.detail);
        }
    }
    for fact in &model.facts {
        if fact.detail.is_empty() {
            println!("fact {} {}", fact.class_name, fact.name);
        } else {
            println!("fact {} {} {}", fact.class_name, fact.name, fact.detail);
        }
    }
}

fn print_diagrams(model: &Model) {
    let diagrams = astahrust_diagram::diagrams_in(model);
    if diagrams.is_empty() {
        println!("diagrams 0");
        return;
    }
    for diagram in diagrams {
        println!("diagram {} {}", diagram.kind, diagram.name);
    }
}

fn write_xml(out: &mut impl Write, model: &Model) -> io::Result<()> {
    writeln!(out, r#"<?xml version="1.0" encoding="UTF-8"?>"#)?;
    writeln!(out, r#"<model name="{}">"#, escape_xml(&model.name))?;
    for package in &model.packages {
        write_package(out, package, 1)?;
    }
    for class in &model.classes {
        write_class(out, class, 1)?;
    }
    for association in &model.associations {
        write_indent(out, 1)?;
        writeln!(
            out,
            r#"<association name="{}"/>"#,
            escape_xml(&association.name)
        )?;
    }
    for diagram in &model.diagrams {
        write_indent(out, 1)?;
        writeln!(
            out,
            r#"<diagram kind="{}" name="{}"/>"#,
            diagram.kind,
            escape_xml(&diagram.name)
        )?;
    }
    for element in &model.elements {
        write_indent(out, 1)?;
        writeln!(
            out,
            r#"<element kind="{}" name="{}" detail="{}"/>"#,
            element.kind,
            escape_xml(&element.name),
            escape_xml(&element.detail)
        )?;
    }
    writeln!(out, "</model>")?;
    Ok(())
}

fn write_package(out: &mut impl Write, package: &Package, level: usize) -> io::Result<()> {
    write_indent(out, level)?;
    writeln!(out, r#"<package name="{}">"#, escape_xml(&package.name))?;
    for child in &package.packages {
        write_package(out, child, level + 1)?;
    }
    for class in &package.classes {
        write_class(out, class, level + 1)?;
    }
    write_indent(out, level)?;
    writeln!(out, "</package>")?;
    Ok(())
}

fn write_class(out: &mut impl Write, class: &Class, level: usize) -> io::Result<()> {
    write_indent(out, level)?;
    writeln!(out, r#"<class name="{}">"#, escape_xml(&class.name))?;
    for attribute in &class.attributes {
        write_indent(out, level + 1)?;
        writeln!(
            out,
            r#"<attribute name="{}" type="{}" visibility="{}"/>"#,
            escape_xml(&attribute.name),
            escape_xml(&attribute.type_expression),
            escape_xml(&attribute.visibility)
        )?;
    }
    for operation in &class.operations {
        write_indent(out, level + 1)?;
        writeln!(
            out,
            r#"<operation name="{}" return="{}" visibility="{}"/>"#,
            escape_xml(&operation.name),
            escape_xml(&operation.return_type),
            escape_xml(&operation.visibility)
        )?;
    }
    for nested in &class.nested {
        write_class(out, nested, level + 1)?;
    }
    write_indent(out, level)?;
    writeln!(out, "</class>")?;
    Ok(())
}

fn write_indent(out: &mut impl Write, level: usize) -> io::Result<()> {
    for _ in 0..level {
        write!(out, "  ")?;
    }
    Ok(())
}

fn print_graph(graph: &ExtractedGraph) {
    for node in &graph.nodes {
        println!("node {} {}", node.index, node.class_name);
        for field in &node.fields {
            println!("  {} {}", field.name, render_value(&field.value));
        }
    }
}

fn render_value(value: &GraphValue) -> String {
    match value {
        GraphValue::Null => "null".to_string(),
        GraphValue::Bool(value) => {
            if *value {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        GraphValue::Int(value) => value.to_string(),
        GraphValue::Float(value) => value.to_string(),
        GraphValue::Text(value) => collapse_newlines(value),
        GraphValue::Ref(index) => format!("ref {index}"),
        GraphValue::List(items) => format!("list {}", items.len()),
        GraphValue::Map(entries) => {
            let mut rendered = String::from("map");
            for (key, value) in entries {
                rendered.push(' ');
                rendered.push_str(key);
                rendered.push('=');
                rendered.push_str(&render_value(value));
            }
            rendered
        }
        GraphValue::Enum { label, .. } => format!("enum {label}"),
    }
}

fn collapse_newlines(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            collapsed.push(' ');
        } else if ch == '\n' {
            collapsed.push(' ');
        } else {
            collapsed.push(ch);
        }
    }
    collapsed
}

fn model_json_with_graph(model: &Model, graph: &ExtractedGraph) -> String {
    let mut json = astahrust_model::extract_json(model);
    if json.ends_with("\n}\n") {
        json.truncate(json.len() - 3);
        json.push_str(",\n");
    }
    json.push_str("  \"graph\": [\n");
    for (index, node) in graph.nodes.iter().enumerate() {
        if index > 0 {
            json.push_str(",\n");
        }
        json.push_str("    {\"index\": ");
        json.push_str(&node.index.to_string());
        json.push_str(", \"class_name\": \"");
        json.push_str(&json_escape(&node.class_name));
        json.push_str("\", \"fields\": [");
        for (field_index, field) in node.fields.iter().enumerate() {
            if field_index > 0 {
                json.push_str(", ");
            }
            json.push_str("{\"name\": \"");
            json.push_str(&json_escape(&field.name));
            json.push_str("\", \"value\": ");
            json.push_str(&graph_value_json(&field.value));
            json.push('}');
        }
        json.push_str("]}");
    }
    json.push_str("\n  ]\n}\n");
    json
}

fn graph_value_json(value: &GraphValue) -> String {
    match value {
        GraphValue::Null => "null".to_string(),
        GraphValue::Bool(value) => {
            if *value {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        GraphValue::Int(value) => value.to_string(),
        GraphValue::Float(value) => json_float(*value),
        GraphValue::Text(value) => format!("\"{}\"", json_escape(value)),
        GraphValue::Ref(index) => format!("{{\"ref\": {index}}}"),
        GraphValue::List(items) => {
            let rendered = items.iter().map(graph_value_json).collect::<Vec<_>>().join(", ");
            format!("[{rendered}]")
        }
        GraphValue::Map(entries) => {
            let rendered = entries
                .iter()
                .map(|(key, value)| {
                    format!(
                        "{{\"key\": \"{}\", \"value\": {}}}",
                        json_escape(key),
                        graph_value_json(value)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("{{\"map\": [{rendered}]}}")
        }
        GraphValue::Enum { class_name, label } => format!(
            "{{\"enum\": \"{}\", \"class_name\": \"{}\"}}",
            json_escape(label),
            json_escape(class_name)
        ),
    }
}

fn json_float(value: f64) -> String {
    if value.is_finite() {
        value.to_string()
    } else {
        "null".to_string()
    }
}

fn json_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if c.is_control() => escaped.push_str(&format!("\\u{:04x}", c as u32)),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn escape_xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::{
        collapse_newlines, escape_xml, json_escape, model_json_with_graph, render_value, write_xml,
    };
    use astahrust_model::{
        Association, Attribute, Class, Diagram, DiagramKind, Element, ElementKind, Figure, Model,
        Operation, Package,
    };
    use astahrust_project::{ExtractedGraph, GraphField, GraphNode, GraphValue};

    #[test]
    fn escapes_xml_text() {
        assert_eq!(escape_xml("plain"), "plain");
        assert_eq!(escape_xml(""), "");
        assert_eq!(
            escape_xml(r#"a&b<c>d"e'f"#),
            "a&amp;b&lt;c&gt;d&quot;e&apos;f"
        );
    }

    #[test]
    fn xml_document_escapes_text_and_has_no_dtd() {
        let model = Model {
            name: "M&<>".into(),
            packages: vec![Package {
                name: "P<1>".into(),
                classes: vec![Class {
                    name: "C&".into(),
                    attributes: vec![Attribute {
                        name: "a\"".into(),
                        type_expression: "T'".into(),
                        visibility: "public".into(),
                    }],
                    operations: vec![Operation {
                        name: "op".into(),
                        return_type: "void".into(),
                        visibility: "private".into(),
                    }],
                    ..Class::default()
                }],
                ..Package::default()
            }],
            classes: vec![Class {
                name: "Top".into(),
                ..Class::default()
            }],
            associations: vec![Association {
                name: "A>B".into(),
                ends: Vec::new(),
            }],
            ..Model::default()
        };

        let mut buf = Vec::new();
        write_xml(&mut buf, &model).unwrap();
        let xml = String::from_utf8(buf).unwrap();

        assert!(xml.starts_with(r#"<?xml version="1.0" encoding="UTF-8"?>"#));
        assert!(!xml.contains("<!DOCTYPE"));
        assert!(xml.contains(r#"<model name="M&amp;&lt;&gt;">"#));
        assert!(xml.contains(r#"<package name="P&lt;1&gt;">"#));
        assert!(xml.contains(r#"<class name="C&amp;">"#));
        assert!(xml.contains(
            r#"<attribute name="a&quot;" type="T&apos;" visibility="public"/>"#
        ));
        assert!(xml.contains(r#"<operation name="op" return="void" visibility="private"/>"#));
        assert!(xml.contains(r#"<class name="Top">"#));
        assert!(xml.contains(r#"<association name="A&gt;B"/>"#));
        assert!(!xml.contains("M&<>"));
    }

    #[test]
    fn collapses_text_newlines_and_renders_graph_values() {
        assert_eq!(collapse_newlines("a\r\nb\nc\rd"), "a b c d");
        assert_eq!(collapse_newlines("a\n\nb"), "a  b");
        assert_eq!(render_value(&GraphValue::Null), "null");
        assert_eq!(render_value(&GraphValue::Bool(true)), "true");
        assert_eq!(render_value(&GraphValue::Bool(false)), "false");
        assert_eq!(render_value(&GraphValue::Int(-4)), "-4");
        assert_eq!(render_value(&GraphValue::Float(1.5)), "1.5");
        assert_eq!(render_value(&GraphValue::Text("a\nb".into())), "a b");
        assert_eq!(render_value(&GraphValue::Ref(3)), "ref 3");
        assert_eq!(
            render_value(&GraphValue::List(vec![GraphValue::Int(1), GraphValue::Int(2)])),
            "list 2"
        );
        assert_eq!(render_value(&GraphValue::List(vec![])), "list 0");
        assert_eq!(
            render_value(&GraphValue::Map(vec![
                ("parent".into(), GraphValue::Ref(1)),
                ("label".into(), GraphValue::Text("x\ny".into())),
            ])),
            "map parent=ref 1 label=x y"
        );
        assert_eq!(
            render_value(&GraphValue::Enum {
                class_name: "Visibility".into(),
                label: "public".into(),
            }),
            "enum public"
        );
    }

    #[test]
    fn save_json_appends_graph_without_dropping_existing_sections() {
        let model = Model {
            name: "Sample".into(),
            diagrams: vec![Diagram {
                name: "Class Diagram".into(),
                kind: DiagramKind::Class,
            }],
            elements: vec![Element {
                kind: ElementKind::Comment,
                name: "note".into(),
                detail: "a\"b".into(),
            }],
            figures: vec![Figure {
                kind: "node".into(),
                id: "f1".into(),
                name: "Box".into(),
                x: 1.0,
                y: 2.0,
                width: 3.0,
                height: 4.0,
                points: Vec::new(),
            }],
            ..Model::default()
        };
        let graph = ExtractedGraph {
            nodes: vec![
                GraphNode {
                    index: 0,
                    class_name: "Empty".into(),
                    fields: Vec::new(),
                },
                GraphNode {
                    index: 2,
                    class_name: "A\"B\\C".into(),
                    fields: vec![GraphField {
                        name: "line\nname".into(),
                        value: GraphValue::Text("say \"hi\"\nnext".into()),
                    }],
                },
            ],
        };
        let json = model_json_with_graph(&model, &graph);
        assert!(json.contains("\"diagrams\""));
        assert!(json.contains("\"elements\""));
        assert!(json.contains("\"figures\""));
        assert!(json.contains("\"facts\""));
        assert!(json.contains("Class Diagram"));
        assert!(json.contains("\"kind\": \"comment\""));
        assert!(json.contains("\"id\": \"f1\""));
        assert!(json.contains("\"index\": 0, \"class_name\": \"Empty\", \"fields\": []"));
        assert!(json.contains(&format!(
            "\"class_name\": \"{}\"",
            json_escape("A\"B\\C")
        )));
        assert!(json.contains(&format!("\"name\": \"{}\"", json_escape("line\nname"))));
        assert!(json.contains(&format!(
            "\"value\": \"{}\"",
            json_escape("say \"hi\"\nnext")
        )));
        assert!(json.trim_end().ends_with('}'));
        assert!(!json.contains("\n}\n,"));
    }
}
