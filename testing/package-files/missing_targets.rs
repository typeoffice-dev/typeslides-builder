//! Copies of decks of this repository that lack one part an element names, or the relationship that
//! leads to it: those `testing/powerpoint-probes/missing-targets/make_decks.py` makes for PowerPoint.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::package_files::{files_of, zipped};

/// The cases of the probe, one a line: its name, its deck under `testing` and the part it loses.
const CASES: &str = include_str!("../powerpoint-probes/missing-targets/cases.tsv");

/// The timing the deck of the case `effect-sound` is given on its fourth slide, an effect with a
/// sound.
const EFFECT_SOUND: &str = include_str!("../powerpoint-probes/missing-targets/effect-sound.xml");

/// A deck and the part it loses.
#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub name: &'static str,
    pub deck: &'static str,
    pub part: &'static str,
}

/// Every case.
pub fn cases() -> Vec<Case> {
    let rows = CASES.lines().skip(1).map(|row| {
        let mut fields = row.split('\t');
        let mut next = || fields.next().expect("three fields a row");
        Case {
            name: next(),
            deck: next(),
            part: next(),
        }
    });
    rows.collect()
}

impl Case {
    /// The files of the deck; `manifest` is the folder of the crate the test is of.
    fn files(&self, manifest: &str) -> BTreeMap<String, Vec<u8>> {
        let path = Path::new(manifest).join("../../testing").join(self.deck);
        let mut files = files_of(&fs::read(path).unwrap());
        if self.name == "effect-sound" {
            let sound = files["ppt/media/audio3.wav"].clone();
            files.insert(self.part.to_string(), sound);
            let mut put = |name: &str, end: &str, more: &str| {
                let text = String::from_utf8(files[name].clone()).unwrap();
                let text = text.replacen(end, &format!("{more}{end}"), 1);
                files.insert(name.to_string(), text.into_bytes());
            };
            put("ppt/slides/slide4.xml", "</p:sld>", EFFECT_SOUND.trim());
            put(
                "ppt/slides/_rels/slide4.xml.rels",
                "</Relationships>",
                r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio" Target="../media/effect.wav"/>"#,
            );
        }
        assert!(files.contains_key(self.part), "{self:?}");
        files
    }

    /// The deck as it is, the part in it.
    pub fn whole(&self, manifest: &str) -> Vec<u8> {
        zipped(&self.files(manifest))
    }

    /// The deck without the part.
    pub fn without_part(&self, manifest: &str) -> Vec<u8> {
        let mut files = self.files(manifest);
        files.remove(self.part);
        zipped(&files)
    }

    /// The deck with the part and without the relationships that lead to it.
    pub fn without_relationship(&self, manifest: &str) -> Vec<u8> {
        let mut files = self.files(manifest);
        let (_, file) = self.part.rsplit_once('/').unwrap();
        let mut cut = 0;
        for (name, data) in &mut files {
            if name.ends_with(".rels") {
                let text = String::from_utf8(data.clone()).unwrap();
                let (kept, gone) = without_targets(&text, file);
                *data = kept.into_bytes();
                cut += gone;
            }
        }
        assert!(cut > 0, "{self:?}");
        zipped(&files)
    }
}

/// `rels` without the relationships whose target is the file `file`, and how many they were.
fn without_targets(rels: &str, file: &str) -> (String, usize) {
    let mut parts = rels.split("<Relationship ");
    let mut out = parts.next().unwrap_or_default().to_string();
    let mut gone = 0;
    for part in parts {
        let end = part.find("/>").map_or(part.len(), |at| at + 2);
        let target = part.split("Target=\"").nth(1);
        let target = target.and_then(|t| t.split('"').next()).unwrap();
        if target.rsplit('/').next() == Some(file) {
            gone += 1;
            out.push_str(&part[end..]);
        } else {
            out.push_str("<Relationship ");
            out.push_str(part);
        }
    }
    (out, gone)
}
