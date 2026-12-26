//! The comments of a presentation ([MS-PPT] 2.5.25), which PowerPoint 2002 keeps in its tag on each
//! slide, and the authors they name.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::record::{Record, kind};
use super::xml::{Context, esc};

/// The authors of all comments, in the order their first comment stands.
#[derive(Debug, Default)]
pub(crate) struct Authors {
    list: Vec<Author>,
    /// The place of each in the list by its name and its initials.
    by_name: BTreeMap<(String, String), usize>,
}

#[derive(Debug)]
struct Author {
    name: String,
    initials: String,
    /// The highest number a comment of the author has.
    last: i32,
    /// The author's colour, where the presentation states it.
    color: Option<i32>,
}

impl Authors {
    /// The number of the author `name` with `initials`, the first of which is 1, of whom a comment
    /// has the number `index`.
    fn claim(&mut self, name: String, initials: String, index: i32) -> usize {
        let next = self.list.len();
        let id = *self
            .by_name
            .entry((name.clone(), initials.clone()))
            .or_insert(next);
        if id == next {
            self.list.push(Author {
                name,
                initials,
                last: 0,
                color: None,
            });
        }
        let author = &mut self.list[id];
        author.last = author.last.max(index);
        id + 1
    }

    /// Takes the colour and the last number the presentation's tag `blob` states of each author,
    /// the first record of a name winning.
    pub fn stated(&mut self, blob: &Record<'_>) {
        let mut told = BTreeSet::new();
        for r in blob.held().filter(|r| r.kind == kind::COMMENT_INDEX_10) {
            let (Some(name), Some(atom)) =
                (r.child(kind::CSTRING), r.child(kind::COMMENT_INDEX_10_ATOM))
            else {
                continue;
            };
            let name = name.string();
            if told.contains(&name) {
                continue;
            }
            let first = (name.clone(), String::new());
            let same = self.by_name.range(first..);
            for (_, id) in same.take_while(|((of, _), _)| *of == name) {
                let author = &mut self.list[*id];
                author.color = atom.i32(0).filter(|c| *c >= 0);
                author.last = author.last.max(atom.i32(4).unwrap_or(0));
            }
            told.insert(name);
        }
    }

    /// The part that lists the authors; none when no slide has a comment.
    pub fn xml(&self, declaration: &str, namespaces: &str) -> Option<String> {
        if self.list.is_empty() {
            return None;
        }
        let mut out = format!("{declaration}<p:cmAuthorLst {namespaces}>");
        for (id, a) in self.list.iter().enumerate() {
            let color = a.color.unwrap_or_else(|| i32::try_from(id).unwrap_or(0));
            let _ = write!(
                out,
                "<p:cmAuthor id=\"{}\" name=\"{}\" initials=\"{}\" lastIdx=\"{}\" clrIdx=\"{color}\"/>",
                id + 1,
                esc(&a.name),
                esc(&a.initials),
                a.last
            );
        }
        out.push_str("</p:cmAuthorLst>");
        Some(out)
    }
}

/// The comments the tag `blob` of a slide holds as the slide's comment part; none when it holds
/// none. It ends early past the cap of `cx`, which remembers it.
pub(crate) fn comments_xml(
    blob: &Record<'_>,
    authors: &mut Authors,
    cx: &Context<'_>,
    declaration: &str,
    namespaces: &str,
) -> Option<String> {
    let mut list = String::new();
    for comment in blob.held().filter(|r| r.kind == kind::COMMENT_10) {
        if cx.over(list.len()) {
            break;
        }
        let Some(atom) = comment.child(kind::COMMENT_10_ATOM) else {
            continue;
        };
        let string = |instance: u16| {
            comment
                .children()
                .find(|r| r.kind == kind::CSTRING && r.instance == instance)
                .map(|r| r.string())
                .unwrap_or_default()
        };
        let index = atom.i32(0).unwrap_or(0).max(0);
        let author = authors.claim(string(0), string(2), index);
        let _ = write!(
            list,
            "<p:cm authorId=\"{author}\"{} idx=\"{index}\"><p:pos x=\"{}\" y=\"{}\"/><p:text>{}</p:text></p:cm>",
            date(&atom, 4)
                .map(|d| format!(" dt=\"{d}\""))
                .unwrap_or_default(),
            atom.i32(20).unwrap_or(0),
            atom.i32(24).unwrap_or(0),
            esc(&string(1).replace('\r', "\n"))
        );
    }
    if list.is_empty() {
        return None;
    }
    Some(format!(
        "{declaration}<p:cmLst {namespaces}>{list}</p:cmLst>"
    ))
}

/// The moment `r` states at `at` ([MS-DTYP] `SYSTEMTIME`); none when it is no date.
fn date(r: &Record<'_>, at: usize) -> Option<String> {
    let [year, month, _, day, hour, minute, second, milli] =
        [0, 2, 4, 6, 8, 10, 12, 14].map(|o| r.u16(at + o));
    let (year, month, day) = (year?, month?, day?);
    let (hour, minute, second, milli) = (hour?, minute?, second?, milli?);
    let days = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    let valid = (1601..=9999).contains(&year)
        && (1..=12).contains(&month)
        && (1..=days).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60
        && milli < 1000;
    let parts = match milli {
        0 => String::new(),
        _ => format!(".{milli:03}"),
    };
    valid.then(|| format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{parts}"))
}

#[cfg(test)]
mod tests;
