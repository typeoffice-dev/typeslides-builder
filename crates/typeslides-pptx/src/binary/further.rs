//! What later versions add to the paragraphs and the runs of a text: the marks of paragraphs of
//! PowerPoint 2000, numbers and pictures ([MS-PPT] 2.9.26), and the East Asian and complex-script
//! fonts of PowerPoint 2002 (2.9.18). For a text both stand as lists beside it, whose entries its
//! runs name; a text the outline holds has them in the document's own tags.

use std::collections::BTreeMap;

use typecore_package::limits::LimitExceeded;

use super::held::Held;
use super::language::Language;
use super::record::{Record, kind, u16_at, u32_at};
use super::sheet::program_tag;
use super::text::Text;

pub(crate) mod styles;

/// The fonts PowerPoint 2002 states in place of the older East Asian one, by their numbers in the
/// collection of further fonts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FurtherFonts {
    pub east_asian: Option<u16>,
    pub complex: Option<u16>,
}

/// What stands before a paragraph that has a bullet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// The character of its bullet, whatever the text style has.
    Character,
    /// A number: its scheme and the first number.
    Number(u16, i16),
    /// A picture of the presentation's picture bullets, by its number.
    Picture(u16),
}

/// An entry of PowerPoint 2000.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    mark: Option<Mark>,
    /// The number of the entry of PowerPoint 2002 the runs take.
    next: u8,
}

/// The entries of one text.
#[derive(Debug, Default)]
pub(crate) struct Further {
    entries: Vec<Entry>,
    fonts: Vec<FurtherFonts>,
}

impl Further {
    /// Those the tags of the client data `data` of a shape state for the text in it.
    pub fn of_shape(data: &Record<'_>) -> Further {
        let stated = |tag, kind| {
            program_tag(data, tag).and_then(|r| r.held().find(|r| r.kind == kind).map(|r| r.data))
        };
        Further {
            entries: stated("___PPT9", kind::STYLE_TEXT_PROP_9_ATOM)
                .map(read_entries)
                .unwrap_or_default(),
            fonts: stated("___PPT10", kind::STYLE_TEXT_PROP_10_ATOM)
                .map(read_fonts)
                .unwrap_or_default(),
        }
    }

    /// Whether it states nothing a text takes.
    pub fn is_empty(&self) -> bool {
        self.fonts.is_empty() && self.entries.iter().all(|entry| entry.mark.is_none())
    }

    /// Gives the paragraphs and the runs of `text` what the entries they name state.
    pub fn add_to(&self, text: &mut Text) {
        let named: Vec<Option<Entry>> = {
            let runs = text.runs.iter().map(|run| run.props.pp9rt.unwrap_or(0));
            pick(&self.entries, runs)
        };
        let further = pick(
            &self.fonts,
            named.iter().map(|entry| entry.map_or(0, |e| e.next)),
        );
        for (run, fonts) in text.runs.iter_mut().zip(further) {
            run.props.further = fonts.filter(|fonts| *fonts != FurtherFonts::default());
        }
        // A paragraph run takes the entry its first character's run names.
        let mut ends = text
            .runs
            .iter()
            .zip(&named)
            .scan(0usize, |end, (run, entry)| {
                *end = end.saturating_add(run.count);
                Some((*end, *entry))
            });
        let mut current = ends.next();
        let mut start = 0usize;
        for paragraph in &mut text.paras {
            while current.is_some_and(|(end, _)| end <= start) {
                current = ends.next();
            }
            // A text without character runs takes the first entry.
            let entry = current.map_or_else(|| self.entries.first().copied(), |(_, entry)| entry);
            if let Some(mark) = entry.and_then(|entry| entry.mark) {
                paragraph.props.mark = Some(mark);
            }
            start = start.saturating_add(paragraph.count);
        }
    }
}

/// The most bytes an entry read takes for a byte it is stated in.
const HELD: u64 = 8;

/// What the document's tags state for the texts of the outline, by the slide each is of and its
/// number there.
#[derive(Debug, Default)]
pub(crate) struct OutlineTexts(BTreeMap<(u32, u16), Further>);

impl OutlineTexts {
    /// Those of the document `doc`: an entry names its text before it states what it adds. Of two
    /// for one text the first counts. What they are read into draws on what the conversion holds.
    pub fn read(doc: &Record<'_>, held: &Held) -> Result<OutlineTexts, LimitExceeded> {
        let mut texts: BTreeMap<(u32, u16), Further> = BTreeMap::new();
        let Some(list) = doc.child(kind::DOC_INFO_LIST) else {
            return Ok(OutlineTexts::default());
        };
        for (tag, container) in [
            ("___PPT9", kind::OUTLINE_TEXT_PROPS_9),
            ("___PPT10", kind::OUTLINE_TEXT_PROPS_10),
        ] {
            let Some(tag) = program_tag(&list, tag) else {
                continue;
            };
            let mut named = None;
            let stated: Vec<Record<'_>> = tag.held().filter(|r| r.kind == container).collect();
            for r in &stated {
                held.take("PowerPoint Document", HELD * r.data.len() as u64)?;
            }
            for r in stated.iter().flat_map(Record::children) {
                match r.kind {
                    kind::OUTLINE_TEXT_PROPS_HEADER_ATOM => {
                        named = r.u32(0).map(|slide| (slide, r.instance));
                    }
                    kind::STYLE_TEXT_PROP_9_ATOM => {
                        if let Some(of) = named.take() {
                            let further = texts.entry(of).or_default();
                            if further.entries.is_empty() {
                                further.entries = read_entries(r.data);
                            }
                        }
                    }
                    kind::STYLE_TEXT_PROP_10_ATOM => {
                        if let Some(of) = named.take() {
                            let further = texts.entry(of).or_default();
                            if further.fonts.is_empty() {
                                further.fonts = read_fonts(r.data);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(OutlineTexts(texts))
    }

    /// Gives the texts the outline holds for the slide `slide_id` what is stated for them.
    pub fn add_to(&self, slide_id: u32, texts: &mut [Text]) {
        for ((_, number), further) in self.0.range((slide_id, 0)..=(slide_id, u16::MAX)) {
            if let Some(text) = texts.get_mut(usize::from(*number)) {
                further.add_to(text);
            }
        }
    }
}

/// The entry of each run by the numbers the runs name, 0 to 15. Runs side by side that name one
/// number share an entry; the next ones take the next entry whose place counts to their number.
fn pick<T: Copy>(entries: &[T], numbers: impl Iterator<Item = u8>) -> Vec<Option<T>> {
    let mut at = 0usize;
    let mut before: Option<(u8, Option<T>)> = None;
    numbers
        .map(|number| {
            if let Some((last, entry)) = before
                && last == number
            {
                return entry;
            }
            at += (usize::from(number) + 16 - at % 16) % 16;
            let entry = entries.get(at).copied();
            at += 1;
            before = Some((number, entry));
            entry
        })
        .collect()
}

/// The entries of a `StyleTextProp9Atom`: each is a `TextPFException9`, a `TextCFException9` and a
/// `TextSIException`. One that cannot be read ends the list.
fn read_entries(data: &[u8]) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some((entry, end)) = read_entry(data, at).filter(|(_, end)| *end <= data.len()) {
        out.push(entry);
        at = end;
    }
    out
}

/// The entry at `at` in `data` and where it ends.
fn read_entry(data: &[u8], at: usize) -> Option<(Entry, usize)> {
    let (mark, at) = read_mark(data, at)?;
    let (next, at) = read_next(data, at)?;
    let (_, length) = Language::read(data, at)?;
    let entry = Entry {
        mark,
        next: next.unwrap_or(0),
    };
    Some((entry, at.checked_add(length)?))
}

/// The mark the `TextPFException9` at `at` in `data` states, and where it ends.
fn read_mark(data: &[u8], mut at: usize) -> Option<(Option<Mark>, usize)> {
    let masks = u32_at(data, at)?;
    at += 4;
    let (mut picture, mut numbered) = (None, None);
    if masks & 0x0080_0000 != 0 {
        picture = u16_at(data, at);
        at += 2;
    }
    if masks & 0x0200_0000 != 0 {
        numbered = u16_at(data, at).map(|v| v != 0);
        at += 2;
    }
    // Numbers with a full stop from 1, where only the numbering is stated.
    let mut number = Mark::Number(3, 1);
    if masks & 0x0100_0000 != 0 {
        number = Mark::Number(u16_at(data, at)?, u16_at(data, at + 2)? as i16);
        at += 4;
    }
    let mark = match (picture, numbered) {
        (Some(picture), _) if picture != u16::MAX => Some(Mark::Picture(picture)),
        (_, Some(true)) => Some(number),
        (None, None) => None,
        _ => Some(Mark::Character),
    };
    Some((mark, at))
}

/// The number of the entry of PowerPoint 2002 the `TextCFException9` at `at` in `data` names, and
/// where it ends.
fn read_next(data: &[u8], at: usize) -> Option<(Option<u8>, usize)> {
    let masks = u32_at(data, at)?;
    if masks & 0x0010_0000 == 0 {
        return Some((None, at + 4));
    }
    Some((Some((u32_at(data, at + 4)? & 0xF) as u8), at + 8))
}

/// The entries of a `StyleTextProp10Atom`; one that cannot be read ends the list.
fn read_fonts(data: &[u8]) -> Vec<FurtherFonts> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some((fonts, end)) = read_run_fonts(data, at) {
        out.push(fonts);
        at = end;
    }
    out
}

/// The fonts the `TextCFException10` at `at` in `data` states, and where it ends.
fn read_run_fonts(data: &[u8], mut at: usize) -> Option<(FurtherFonts, usize)> {
    let masks = u32_at(data, at)?;
    at += 4;
    let mut font = |bit: u32| {
        if masks & bit == 0 {
            return Some(None);
        }
        at += 2;
        u16_at(data, at - 2).map(Some)
    };
    let fonts = FurtherFonts {
        east_asian: font(0x0100_0000)?,
        complex: font(0x0200_0000)?,
    };
    if masks & 0x0400_0000 != 0 {
        at += 4;
    }
    Some((fonts, at))
}

#[cfg(test)]
mod tests;
