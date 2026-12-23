//! The patches of several changes made as one.

use std::collections::BTreeMap;
use std::str;

use typecore_author::edit::{Patch, move_element};
use typecore_author::{Edit, offset, shift};
use typecore_doc::Files;
use typecore_lang::ast::{source_edit, tag_imports};
use typecore_registry::SourceEdit;

use crate::ast::SLIDES_LANG;

/// An element whose JSX goes to a place among the children of another: a module and the byte
/// each starts at.
pub(super) struct Move {
    pub(super) from: (String, usize),
    pub(super) to: (String, usize),
    /// Its index among the children written there, once it is taken out.
    pub(super) index: usize,
}

/// The one change that makes `patches` and then `moved`, with the imports of the components they
/// write, each file edited once in the least range that differs; none where nothing changes. A
/// patch that touches what another writes, or writes the same literal, is left out: a value
/// several places share is written once.
pub(super) fn together(
    files: &Files,
    patches: Vec<Patch>,
    moved: Option<&Move>,
) -> Vec<SourceEdit> {
    let mut texts = Texts {
        files,
        texts: BTreeMap::new(),
    };
    texts.write(patches);
    if let Some(moved) = moved {
        texts.make(moved);
    }
    texts.import();
    texts.edits()
}

/// The deck's files with the changes made to them so far.
struct Texts<'f> {
    files: &'f Files,
    /// Each file read.
    texts: BTreeMap<String, Text>,
}

/// A file as it stands.
#[derive(Default)]
struct Text {
    text: String,
    /// The edits it took.
    edits: Vec<Edit>,
    /// What they wrote.
    put: Vec<String>,
}

impl Texts<'_> {
    fn of(&mut self, file: &str) -> &mut Text {
        let files = self.files;
        self.texts.entry(file.to_string()).or_insert_with(|| {
            let text = files.get(file).and_then(|text| str::from_utf8(text).ok());
            Text {
                text: text.unwrap_or_default().to_string(),
                ..Text::default()
            }
        })
    }

    /// Where a byte of a file of the deck stands now.
    fn offset(&mut self, (file, at): &(String, usize)) -> Option<usize> {
        shift(&self.of(file).edits, *at)
    }

    fn make(&mut self, Move { from, to, index }: &Move) {
        let (Some(start), Some(parent)) = (self.offset(from), self.offset(to)) else {
            return;
        };
        let (source, target) = (self.of(&from.0).text.clone(), self.of(&to.0).text.clone());
        let moved = move_element(
            &from.0,
            &source,
            start,
            &to.0,
            &target,
            parent,
            Some(*index),
        );
        self.write(moved.unwrap_or_default());
    }

    /// Makes `patches`, whose ranges are those of the files as they stand.
    fn write(&mut self, patches: Vec<Patch>) {
        let mut by_file: BTreeMap<String, Vec<Patch>> = BTreeMap::new();
        for patch in patches {
            by_file.entry(patch.file.clone()).or_default().push(patch);
        }
        for (file, mut patches) in by_file {
            patches.sort_by_key(|patch| (patch.range.start, patch.range.end));
            let mut kept: Vec<Patch> = Vec::with_capacity(patches.len());
            for patch in patches {
                let clear = |last: &Patch| last.range.end <= patch.range.start;
                if kept.last().is_none_or(clear) && !kept.contains(&patch) {
                    kept.push(patch);
                }
            }
            let Text { text, edits, put } = self.of(&file);
            for Patch {
                range, text: new, ..
            } in kept.into_iter().rev()
            {
                edits.push(Edit {
                    start: range.start,
                    end: range.end,
                    len: new.len(),
                });
                text.replace_range(range, &new);
                put.push(new);
            }
        }
    }

    /// Imports what the text written opens and its module does not bind.
    fn import(&mut self) {
        let missing = self
            .texts
            .iter()
            .flat_map(|(file, Text { text, put, .. })| {
                let imports = |tsx: &String| tag_imports(&SLIDES_LANG, file, text, tsx);
                put.iter()
                    .flat_map(move |tsx| imports(tsx).unwrap_or_default())
                    .filter_map(|edit| {
                        let start = offset(text, edit.line, edit.column)?;
                        let end = offset(text, edit.end_line, edit.end_column)?;
                        Some(Patch::new(file, start..end, edit.text))
                    })
            });
        let missing = missing.collect();
        self.write(missing);
    }

    fn edits(self) -> Vec<SourceEdit> {
        let Texts { files, texts } = self;
        texts
            .into_iter()
            .filter_map(|(file, Text { text, .. })| {
                let before = str::from_utf8(files.get(&file)?).ok()?;
                changed(&file, before, &text)
            })
            .collect()
    }
}

/// The edit that makes `before`, the text of `file`, `after`, in the least range that differs;
/// none for the same text.
pub(super) fn changed(file: &str, before: &str, after: &str) -> Option<SourceEdit> {
    fn same(a: impl Iterator<Item = char>, b: impl Iterator<Item = char>) -> usize {
        a.zip(b)
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum()
    }
    if before == after {
        return None;
    }
    let start = same(before.chars(), after.chars());
    let end = same(before[start..].chars().rev(), after[start..].chars().rev());
    Some(source_edit(
        file,
        before,
        start..before.len() - end,
        after[start..after.len() - end].to_string(),
    ))
}
