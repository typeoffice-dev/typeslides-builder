//! The pictures that stand as bullets ([MS-PPT] 2.9.72): the document's tag of PowerPoint 2000 holds
//! them, and paragraphs and text styles name them by number.

use std::collections::BTreeMap;

use super::escher::stored_blip;
use super::held::Held;
use super::record::{Record, kind};
use super::sheet::program_tag;
use crate::PptxError;

/// The part of each picture by its number.
#[derive(Debug, Default)]
pub(crate) struct Bullets {
    parts: BTreeMap<u16, String>,
}

/// What the document holds of them.
#[derive(Debug, Default)]
pub(crate) struct Stored {
    pub bullets: Bullets,
    pub parts: Vec<(String, Vec<u8>)>,
    /// How many of the pictures cannot be read.
    pub unread: usize,
}

impl Bullets {
    /// The pictures of the document `doc` as parts numbered from `next`, which draw on what the
    /// conversion holds. Of two of one number the first counts.
    pub fn read(doc: &Record<'_>, next: usize, held: &Held) -> Result<Stored, PptxError> {
        let Stored {
            mut bullets,
            mut parts,
            mut unread,
        } = Stored::default();
        let tag = (doc.child(kind::DOC_INFO_LIST)).and_then(|list| program_tag(&list, "___PPT9"));
        let lists = tag.iter().flat_map(|tag| tag.held());
        for atom in lists
            .filter(|r| r.kind == kind::BLIP_COLLECTION_9)
            .flat_map(|r| r.children())
            .filter(|r| r.kind == kind::BLIP_ENTITY_9_ATOM)
        {
            if bullets.parts.contains_key(&atom.instance) {
                continue;
            }
            // The kind of the picture and a byte without a meaning stand before it.
            let blip = atom.data.get(2..).and_then(Record::read);
            let name = format!("ppt/media/image{}", next + parts.len());
            let picture = match &blip {
                Some((blip, _)) => stored_blip(blip, &name, held)?,
                None => None,
            };
            let Some(picture) = picture else {
                unread += 1;
                continue;
            };
            let name = format!("{name}.{}", picture.extension);
            bullets.parts.insert(atom.instance, name.clone());
            parts.push((name, picture.bytes));
        }
        Ok(Stored {
            bullets,
            parts,
            unread,
        })
    }

    /// The part of the picture `number`.
    pub fn part(&self, number: u16) -> Option<&str> {
        self.parts.get(&number).map(String::as_str)
    }
}

#[cfg(test)]
mod tests;
