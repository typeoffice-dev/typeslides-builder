//! The SmartArt layout map (`docs/design/component-model.md`, import): `packages/library/
//! smartart.json` names, for each SmartArt layout id, the library component and design an
//! imported diagram of that layout becomes and how its points become the component's items.
//! The generate step checks every component and design it names and writes the table into
//! `src/library/generated.rs`.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::Finding;

/// The file the map is declared in, from the package.
pub const FILE: &str = "smartart.json";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MapFile {
    layouts: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    layout: String,
    component: String,
    design: String,
    items: Items,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Items {
    List,
    Tree,
    Hub,
}

fn finding(message: String) -> Finding {
    Finding {
        check: "library-invalid",
        file: FILE.to_string(),
        message,
        expected: Vec::new(),
    }
}

/// The table's Rust source, or what the map breaks; `designs` holds every `(component,
/// design)` the package declares.
pub fn table(dir: &Path, designs: &[(String, String)]) -> Result<String, Vec<Finding>> {
    let text = fs::read_to_string(dir.join(FILE)).map_err(|e| vec![finding(e.to_string())])?;
    let map: MapFile = serde_json::from_str(&text).map_err(|e| vec![finding(e.to_string())])?;
    let mut findings = Vec::new();
    let mut seen = Vec::new();
    let mut out = String::from(
        "use crate::contract::{SmartArtItems, SmartArtLayout};\n\n/// Every SmartArt layout an import draws as a library component, by layout id.\npub(crate) const SMARTART: &[SmartArtLayout] = &[\n",
    );
    for e in &map.layouts {
        if seen.contains(&e.layout) {
            findings.push(finding(format!("{} is mapped twice", e.layout)));
        }
        seen.push(e.layout.clone());
        if !designs
            .iter()
            .any(|(c, d)| *c == e.component && *d == e.design)
        {
            findings.push(finding(format!(
                "{} maps to {}/{}, which the package does not declare",
                e.layout, e.component, e.design
            )));
        }
        let items = match e.items {
            Items::List => "SmartArtItems::List",
            Items::Tree => "SmartArtItems::Tree",
            Items::Hub => "SmartArtItems::Hub",
        };
        let _ = writeln!(
            out,
            "    SmartArtLayout {{ layout: {:?}, component: {:?}, design: {:?}, items: {items} }},",
            e.layout, e.component, e.design
        );
    }
    out.push_str("];\n");
    if findings.is_empty() {
        Ok(out)
    } else {
        Err(findings)
    }
}
