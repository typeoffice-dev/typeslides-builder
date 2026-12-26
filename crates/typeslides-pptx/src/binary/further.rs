//! What later versions add to the runs of a text: the automatic numbering of PowerPoint 2000
//! (`StyleTextProp9Atom`, [MS-PPT] 2.9.67) and the East Asian and complex-script fonts of
//! PowerPoint 2002 (`StyleTextProp10Atom`, 2.9.69). Both stand beside the text, as lists its runs
//! name the entries of.

use std::sync::Arc;

use super::language::Language;
use super::record::{Record, kind, u16_at, u32_at};
use super::sheet::program_tag;
use super::text::Text;

/// The fonts a run of PowerPoint 2002 states in place of the older East Asian one, by their numbers
/// in the collection of further fonts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FurtherFonts {
    pub east_asian: Option<u16>,
    pub complex: Option<u16>,
}

/// An entry of PowerPoint 2000.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    /// The automatic numbering of the paragraph: its scheme and its first number.
    number: Option<(u16, i16)>,
    /// The number of the entry of PowerPoint 2002 the runs take.
    next: u8,
}

/// Gives the runs of `text` what the tags of its shape's client data `data` state for them.
pub(crate) fn add_further(text: &mut Arc<Text>, data: &Record<'_>) {
    let stated = |tag, kind| {
        program_tag(data, tag).and_then(|r| r.held().find(|r| r.kind == kind).map(|r| r.data))
    };
    let entries = stated("___PPT9", kind::STYLE_TEXT_PROP_9_ATOM)
        .map(read_entries)
        .unwrap_or_default();
    let fonts = stated("___PPT10", kind::STYLE_TEXT_PROP_10_ATOM)
        .map(read_fonts)
        .unwrap_or_default();
    if entries.iter().all(|entry| entry.number.is_none()) && fonts.is_empty() {
        return;
    }
    // The text is shared with the outline: the shape changes a copy of its own, the one case a
    // shared text is copied.
    let text = Arc::make_mut(text);
    let named: Vec<Option<Entry>> = {
        let runs = text.runs.iter().map(|run| run.props.pp9rt.unwrap_or(0));
        pick(&entries, runs)
    };
    let further = pick(
        &fonts,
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
        let entry = current.map_or_else(|| entries.first().copied(), |(_, entry)| entry);
        if let Some(number) = entry.and_then(|entry| entry.number) {
            paragraph.props.auto_number = Some(number);
        }
        start = start.saturating_add(paragraph.count);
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
fn read_entry(data: &[u8], mut at: usize) -> Option<(Entry, usize)> {
    let masks = u32_at(data, at)?;
    at += 4;
    if masks & 0x0080_0000 != 0 {
        at += 2;
    }
    let mut numbered = false;
    if masks & 0x0100_0000 != 0 {
        numbered = u16_at(data, at).is_some_and(|v| v != 0);
        at += 2;
    }
    // Numbers with a full stop from 1, where only the numbering is stated.
    let mut number = (3, 1);
    if masks & 0x0200_0000 != 0 {
        number = (u16_at(data, at)?, u16_at(data, at + 2)? as i16);
        at += 4;
    }
    let mut next = 0;
    let characters = u32_at(data, at)?;
    at += 4;
    if characters & 0x0010_0000 != 0 {
        next = (u32_at(data, at)? & 0xF) as u8;
        at += 4;
    }
    let (_, length) = Language::read(data, at)?;
    let number = numbered.then_some(number);
    Some((Entry { number, next }, at.checked_add(length)?))
}

/// The entries of a `StyleTextProp10Atom`, each a `TextCFException10`; one that cannot be read ends
/// the list.
fn read_fonts(data: &[u8]) -> Vec<FurtherFonts> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(masks) = u32_at(data, at) {
        at += 4;
        let mut font = |bit: u32| {
            if masks & bit == 0 {
                return Some(None);
            }
            at += 2;
            u16_at(data, at - 2).map(Some)
        };
        let (Some(east_asian), Some(complex)) = (font(0x0100_0000), font(0x0200_0000)) else {
            break;
        };
        if masks & 0x0400_0000 != 0 {
            at += 4;
        }
        out.push(FurtherFonts {
            east_asian,
            complex,
        });
    }
    out
}

#[cfg(test)]
mod tests;
