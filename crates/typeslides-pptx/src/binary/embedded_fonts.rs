//! The faces a binary presentation carries of its fonts ([MS-PPT] 2.9.9): each is the Embedded
//! OpenType container a package holds as a part of its own.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::REL;
use super::font::Font;
use super::record::{Record, kind, u16_at};
use super::xml::Rels;

/// The slots a package has for the faces of a font, in the order of the numbers the records have.
const SLOTS: [&str; 4] = ["regular", "bold", "italic", "boldItalic"];

/// What tells an Embedded OpenType container, and where it stands.
const MAGIC: (usize, u16) = (34, 0x504C);

/// The faces as a package has them.
#[derive(Debug, Default)]
pub(crate) struct EmbeddedFonts {
    /// The list of the presentation, empty where there is none.
    pub list: String,
    pub parts: Vec<(String, Vec<u8>)>,
    /// How many faces belong to no font or are no container.
    pub unread: usize,
}

impl EmbeddedFonts {
    /// The faces in the collections `lists`, whose parts `rels` of the presentation lead to. Of two
    /// faces for one slot of a typeface the first counts.
    pub fn read(lists: &[Option<Record<'_>>], rels: &mut Rels) -> EmbeddedFonts {
        let mut read = EmbeddedFonts::default();
        let mut fonts: Vec<(Font, [Option<&[u8]>; 4])> = Vec::new();
        let mut places: BTreeMap<String, usize> = BTreeMap::new();
        for list in lists.iter().flatten() {
            let mut before: Option<Font> = None;
            for r in list.children() {
                match r.kind {
                    kind::FONT_ENTITY_ATOM => {
                        before = Some(Font::read(&r)).filter(|font| !font.typeface.is_empty());
                    }
                    kind::FONT_EMBED_DATA_BLOB => {
                        let slot = usize::from(r.instance);
                        let whole = u16_at(r.data, MAGIC.0) == Some(MAGIC.1);
                        let Some(font) = before.as_ref().filter(|_| whole && slot < SLOTS.len())
                        else {
                            read.unread += 1;
                            continue;
                        };
                        let place = *places.entry(font.typeface.clone()).or_insert_with(|| {
                            fonts.push((font.clone(), [None; 4]));
                            fonts.len() - 1
                        });
                        fonts[place].1[slot].get_or_insert(r.data);
                    }
                    _ => {}
                }
            }
        }
        for (font, faces) in &fonts {
            let mut slots = String::new();
            for (slot, face) in SLOTS.iter().zip(faces) {
                let Some(face) = face else { continue };
                let name = format!("fonts/font{}.fntdata", read.parts.len() + 1);
                let rid = rels.add(&format!("{REL}font"), &name, false);
                let _ = write!(slots, "<p:{slot} r:id=\"{rid}\"/>");
                read.parts.push((format!("ppt/{name}"), face.to_vec()));
            }
            let _ = write!(
                read.list,
                "<p:embeddedFont><p:font{}/>{slots}</p:embeddedFont>",
                font.attributes()
            );
        }
        if !read.list.is_empty() {
            read.list = format!("<p:embeddedFontLst>{}</p:embeddedFontLst>", read.list);
        }
        read
    }
}

#[cfg(test)]
mod tests;
