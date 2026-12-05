//! Relationship ids, targets and the relationship parts' names.

use super::*;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// The relationship part of a part: `ppt/slides/slide1.xml` → `ppt/slides/_rels/slide1.xml.rels`.
pub(super) fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// The path of `target` relative to the folder `from` is in.
pub(super) fn relative(from: &str, target: &str) -> String {
    let from_parts: Vec<&str> = from.split('/').collect();
    let from_dir = &from_parts[..from_parts.len().saturating_sub(1)];
    let to: Vec<&str> = target.split('/').collect();
    let common = from_dir.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut out: Vec<&str> = vec![".."; from_dir.len() - common];
    out.extend(&to[common..]);
    out.join("/")
}

/// One relationship as the package writes it.
pub(super) struct Rel {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) target: String,
    pub(super) external: bool,
}

/// The relationships of one part. Structural ones are numbered `rId1` upwards in the order
/// added, skipping the IDs the deck's own take; the deck's own keep the IDs its parts'
/// XML uses.
#[derive(Default)]
pub(super) struct Relationships {
    pub(super) entries: Vec<Rel>,
    numbered: usize,
    /// The IDs the part's own relationships take.
    taken: BTreeSet<String>,
}

impl Relationships {
    /// Relationships for a part whose own relationships are `own`.
    pub(super) fn avoiding(own: &[Relationship]) -> Self {
        Relationships {
            taken: own.iter().map(|r| r.id.clone()).collect(),
            ..Default::default()
        }
    }

    /// Adds a structural relationship to a part of the package and returns its ID.
    pub(super) fn add(&mut self, kind: &'static str, target: String) -> String {
        let id = loop {
            self.numbered += 1;
            let id = format!("rId{}", self.numbered);
            if !self.taken.contains(&id) {
                break id;
            }
        };
        self.entries.push(Rel {
            id: id.clone(),
            kind: kind.to_string(),
            target,
            external: false,
        });
        id
    }

    pub(super) fn xml(&self) -> Vec<u8> {
        let mut out = String::from(DECLARATION);
        out.push_str(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
        for r in &self.entries {
            let mode = if r.external {
                r#" TargetMode="External""#
            } else {
                ""
            };
            out.push_str(&format!(
                r#"<Relationship Id="{}" Type="{}" Target="{}"{mode}/>"#,
                r.id,
                r.kind,
                escape(&r.target)
            ));
        }
        out.push_str("</Relationships>");
        out.into_bytes()
    }
}
