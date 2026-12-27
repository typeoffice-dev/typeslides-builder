//! The newer copy of a master's text styles ([MS-PPT] 2.11.18, 2.11.19): how the letters of each
//! level look, for what the older styles have no property for.
//!
//! PowerPoint 16.114 takes the paragraphs of a level from the older style and the letters as it
//! does those of a text: what the older style states stands by its value, the rest by the copy.

use typecore_model::schema::a;
use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::Copies;
use super::words::Look;
use crate::binary::record::Record;
use crate::binary::xml::Rels;

/// How the levels of the texts of a master look.
#[derive(Debug, Default)]
pub(crate) struct StyleLooks {
    title: Vec<Look>,
    body: Vec<Look>,
    other: Vec<Look>,
}

impl StyleLooks {
    /// The looks of the levels of the texts of type `ty` ([MS-PPT] 2.13.33 `TextTypeEnum`). The
    /// copy of a notes master holds the texts of notes as its body texts.
    pub fn looks(&self, ty: u16) -> &[Look] {
        match ty {
            0 => &self.title,
            1 | 2 => &self.body,
            4 => &self.other,
            _ => &[],
        }
    }
}

impl Copies {
    /// The text styles the copy `atom` of the page holds, with what they name added to `rels`.
    pub fn styles(&self, atom: &Record<'_>, rels: &mut Rels) -> Option<StyleLooks> {
        let opened = self.open(atom.data)?;
        let (part, xml) = opened.main("/slideMaster")?;
        let styles: p::SlideMasterTextStyles = read_part(xml).ok()?;
        let mut looks = |list: Option<Box<a::TextListStyle>>| {
            let Some(list) = list else {
                return Some(Vec::new());
            };
            levels(&list)
                .into_iter()
                .map(|level| {
                    let letters = level.and_then(|level| level.def_r_pr.as_deref());
                    let look = Look::of(letters, false, &mut |xml| {
                        self.linked(&opened, &part, xml, rels)
                    });
                    look.map(Look::of_a_level)
                })
                .collect::<Option<Vec<Look>>>()
        };
        Some(StyleLooks {
            title: looks(styles.title_style)?,
            body: looks(styles.body_style)?,
            other: looks(styles.other_style)?,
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
