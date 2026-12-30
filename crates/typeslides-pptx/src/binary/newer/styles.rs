//! The newer copy of a master's text styles ([MS-PPT] 2.11.18, 2.11.19): how the letters of each
//! level look, for what the older styles have no property for.
//!
//! PowerPoint 16.114 takes the paragraphs of a level from the older style and the letters as it
//! does those of a text: what the older style states stands by its value, the rest by the copy. The
//! levels the older format has none for are the copy's. The style of the texts that are no title and
//! no body is the copy's alone, and that of a new presentation where there is no copy: what the
//! older one states stands with each text.

use std::sync::Arc;

use typecore_model::schema::a;
use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::Copies;
use super::pages::LayoutCopy;
use super::words::{LOOK, Look, fragment};
use crate::binary::levels::{Deep, Deeper, other_levels};
use crate::binary::record::{Record, kind};
use crate::binary::text::Styles;
use crate::binary::xml::Rels;

/// How the levels of the texts of a master look.
#[derive(Debug, Default)]
pub(crate) struct StyleLooks {
    title: Levels,
    body: Levels,
    /// The levels the copy states of the texts that are no title and no body, each one element;
    /// none where there is no copy of the style.
    other: Option<String>,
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
            _ => &[],
        }
    }

    /// Where the levels six to nine of the texts of type `ty` come from.
    pub fn deeper(&self, ty: u16) -> Deeper<'_> {
        let (levels, new) = match ty {
            1 => (&self.body, Deeper::NewBody),
            2 => (&self.body, Deeper::NewNotes),
            _ => (&self.title, Deeper::Last),
        };
        levels.deep.as_ref().map_or(new, Deeper::Copy)
    }

    /// The levels of the texts of a master that are no title and no body.
    pub fn other(&self) -> String {
        self.other.clone().unwrap_or_else(other_levels)
    }
}

impl Copies {
    /// The text styles the copy `atom` of the page holds, with what they name added to `rels`.
    pub fn styles(&self, atom: &Record<'_>, rels: &mut Rels) -> Option<StyleLooks> {
        let opened = self.open(atom.data)?;
        let (part, xml) = opened.main("/slideMaster")?;
        let styles: p::SlideMasterTextStyles = read_part(xml).ok()?;
        let mut linked = |xml| self.linked(&opened, &part, xml, rels);
        let mut read = |list: Option<Box<a::TextListStyle>>| {
            let Some(list) = list else {
                return Some(Levels::default());
            };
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
                deep[at] = Some(linked(element(level, i + 1)?)?);
            }
            read.deep = Some(deep);
            Some(read)
        };
        let (title, body) = (read(styles.title_style)?, read(styles.body_style)?);
        let other = match styles.other_style {
            Some(list) => {
                let stated = levels(&list).into_iter().zip(1..);
                let mut stated = stated.filter_map(|(level, n)| Some((level?, n)));
                let xml: Option<String> = stated.try_fold(String::new(), |xml, (level, n)| {
                    Some(xml + &linked(element(level, n)?)?)
                });
                Some(xml?)
            }
            None => None,
        };
        Some(StyleLooks { title, body, other })
    }

    /// Marks the levels of `styles`, those of the master `page`, whose letters look otherwise than
    /// the copy of the styles says. A version that knows nothing of the copies altered them, and
    /// PowerPoint 16.114 then takes no copy of a text that stands on such a level. A master that is
    /// the slide layout `layout` merged with its master may look as any placeholder of the layout does.
    pub fn mark_altered(
        &self,
        page: &Record<'_>,
        layout: Option<&LayoutCopy>,
        styles: &mut Styles,
    ) {
        let Some(copy) = page
            .child(kind::TEXT_STYLES)
            .and_then(|atom| self.open(atom.data))
            .and_then(|opened| {
                read_part::<p::SlideMasterTextStyles>(opened.main("/slideMaster")?.1).ok()
            })
        else {
            return;
        };
        for (ty, style) in styles {
            let list = match ty {
                0 => &copy.title_style,
                1 => &copy.body_style,
                4 => &copy.other_style,
                _ => continue,
            };
            let Some(looks) = list.as_deref().map(letters) else {
                continue;
            };
            let placed = || {
                layout
                    .into_iter()
                    .flat_map(|layout| layout.list_styles(*ty))
            };
            let altered = |n: usize| {
                let own = &style.levels[n].1;
                let stands = |look: &Look| look.stands_for(own);
                !stands(&looks[n])
                    && !placed().any(|list| stands(&letters(list)[n].over(&looks[n])))
            };
            let altered = (0..style.levels.len().min(looks.len()))
                .filter(|n| altered(*n))
                .fold(0, |marks, n| marks | 1 << n);
            if altered != 0 {
                Arc::make_mut(style).altered = altered;
            }
        }
    }
}

/// The element of the level `n`, from 1; none for one that takes more than a look may.
fn element(level: &a::TextParagraphProperties, n: usize) -> Option<String> {
    let xml = fragment(level, &format!("a:lvl{n}pPr"));
    (xml.len() <= LOOK).then_some(xml)
}

/// How the letters of each level of `list` look; a level that takes too much says nothing.
fn letters(list: &a::TextListStyle) -> [Look; 9] {
    levels(list).map(|level| {
        let letters = level.and_then(|level| level.def_r_pr.as_deref());
        Look::of(letters, false, &mut Some).unwrap_or_default()
    })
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
