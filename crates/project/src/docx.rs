use std::io::Read;
use std::path::Path;

use crate::ProjectError;

pub fn extract_docx(path: &Path) -> Result<String, ProjectError> {
    let file = std::fs::File::open(path).map_err(|err| ProjectError {
        message: format!("failed to open {}: {err}", path.display()),
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| ProjectError {
        message: format!("not a docx zip: {err}"),
    })?;
    let mut document = archive.by_name("word/document.xml").map_err(|_| ProjectError {
        message: "docx has no word/document.xml".to_string(),
    })?;
    let mut xml = String::new();
    document.read_to_string(&mut xml).map_err(|err| ProjectError {
        message: format!("failed to read document.xml: {err}"),
    })?;
    Ok(word_text(&xml))
}

fn word_text(xml: &str) -> String {
    let mut texts = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<w:t") {
        let after = &rest[start..];
        let Some(open_end) = after.find('>') else { break };
        let body = &after[open_end + 1..];
        let Some(close) = body.find("</w:t>") else { break };
        texts.push(decode_xml(&body[..close]));
        rest = &body[close + 6..];
    }
    texts.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_xml(text: &str) -> String {
    text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
}
