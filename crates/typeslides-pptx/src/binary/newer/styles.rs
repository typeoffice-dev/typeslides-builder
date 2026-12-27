//! The newer copy of a master's text styles ([MS-PPT] 2.11.18, 2.11.19): how the letters of each
//! level look, for what the older styles have no property for.
//!
//! PowerPoint 16.114 takes the paragraphs of a level from the older style and the letters as it
//! does those of a text: what the older style states stands by its value, the rest by the copy. The
//! levels the older format has none for are the copy's.

use typecore_model::schema::a;
use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::Copies;
use super::words::{LOOK, Look, fragment};
use crate::binary::levels::{Deep, Deeper};
use crate::binary::record::Record;
use crate::binary::xml::Rels;

/// How the levels of the texts of a master look.
#[derive(Debug, Default)]
pub(crate) struct StyleLooks {
    title: Levels,
    body: Levels,
    other: Levels,
}

/// The levels of one style of the copy.
#[derive(Debug, Default)]
struct Levels {
    looks: Vec<Look>,
    /// The levels six to nine; none where there is no copy of the style.
    deep: Option<Deep>,
}

impl StyleLooks {
    /// The looks of the levels of the texts of type `ty` ([MS-PPT] 2.13.33 `TextTypeEnum`). The
    /// copy of a notes master holds the texts of notes as its body texts.
    pub fn looks(&self, ty: u16) -> &[Look] {
        match ty {
            0 => &self.title.looks,
            1 | 2 => &self.body.looks,
            4 => &self.other.looks,
            _ => &[],
        }
    }

    /// Where the levels six to nine of the texts of type `ty` come from.
    pub fn deeper(&self, ty: u16) -> Deeper<'_> {
        let (levels, new) = match ty {
            1 => (&self.body, Deeper::NewBody),
            2 => (&self.body, Deeper::NewText(1200)),
            4 => (&self.other, Deeper::NewText(1800)),
            _ => (&self.title, Deeper::Last),
        };
        levels.deep.as_ref().map_or(new, Deeper::Copy)
    }
}

impl Copies {
    /// The text styles the copy `atom` of the page holds, with what they name added to `rels`.
    pub fn styles(&self, atom: &Record<'_>, rels: &mut Rels) -> Option<StyleLooks> {
        let opened = self.open(atom.data)?;
        let (part, xml) = opened.main("/slideMaster")?;
        let styles: p::SlideMasterTextStyles = read_part(xml).ok()?;
        let mut read = |list: Option<Box<a::TextListStyle>>| {
            let Some(list) = list else {
                return Some(Levels::default());
            };
            let mut linked = |xml| self.linked(&opened, &part, xml, rels);
            let mut read = Levels::default();
            let mut deep = Deep::default();
            for (i, level) in levels(&list).into_iter().enumerate() {
                let letters = level.and_then(|level| level.def_r_pr.as_deref());
                let look = Look::of(letters, false, &mut linked)?;
                read.looks.push(look.of_a_level());
                let Some((level, at)) = level.zip(i.checked_sub(levels(&list).len() - deep.len()))
                else {
                    continue;
                };
                let xml = fragment(level, &format!("a:lvl{}pPr", i + 1));
                if xml.len() > LOOK {
                    return None;
                }
                deep[at] = Some(linked(xml)?);
            }
            read.deep = Some(deep);
            Some(read)
        };
        Some(StyleLooks {
            title: read(styles.title_style)?,
            body: read(styles.body_style)?,
            other: read(styles.other_style)?,
        })
    }
}

/// The nine levels of `list`.
fn levels(list: &a::TextListStyle) -> [Option<&a::TextParagraphProperties>; 9] {
    [
        &list.lvl1p_pr,
        &list.lvl2p_pr,
        &list.lvl3p_pr,
        &list.lvl4p_pr,
        &list.lvl5p_pr,
        &list.lvl6p_pr,
        &list.lvl7p_pr,
        &list.lvl8p_pr,
        &list.lvl9p_pr,
    ]
    .map(Option::as_deref)
}

#[cfg(test)]
mod tests;
