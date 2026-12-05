//! Whether a finished deck does its task: the slide added at the end of the deck, and what
//! the task fixes on it: every string and number (as many times as the task lists it), the
//! picture of a `picture` task, and the value of the cells a `merge` joins. The scorer counts
//! the mistakes that reach the output; a deck that reaches it with none can still have left
//! the task undone. A run through the API and a deck finished by an author outside the runner
//! are judged by this one check, so both report the same acceptance.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typeslides_doc::{ContentSummary, DeckModel, ENTRY, SlideContent, build};
use typeslides_pptx::{Content, Package};

use crate::EvalError;
use crate::score::{Score, Usage, score_files};
use crate::session::{Session, final_files};
use crate::tasks::{Task, read_tasks};

/// One thing the task fixes.
#[derive(Debug, Clone, PartialEq)]
enum Fixed {
    Text(String),
    Number(f64),
    /// A picture of the deck, by deck path: the slide shows the file's image.
    Picture(String),
    /// The cell a `merge` makes: in the row whose first cell is `label`, `span` columns from
    /// `column` (from 0) are one cell, holding `value` when the task fixes it.
    Merged {
        label: String,
        column: usize,
        span: usize,
        value: Option<String>,
    },
}

impl Fixed {
    fn shown(&self) -> String {
        match self {
            Fixed::Text(t) => t.clone(),
            Fixed::Number(n) => n.to_string(),
            Fixed::Picture(path) => format!("picture {path}"),
            Fixed::Merged { label, value, .. } => match value {
                Some(value) => format!("merged cell {value} in the {label} row"),
                None => format!("merged cell in the {label} row"),
            },
        }
    }
}

/// What the acceptance found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Acceptance {
    /// Slides of the starting deck and of the finished deck; `None` where it did not build.
    pub slides_before: Option<usize>,
    pub slides_after: Option<usize>,
    /// The finished deck holds exactly one slide more than the starting deck.
    pub slide_added: bool,
    /// What the task fixes that the last slide does not show: a string or number once for
    /// each time it falls short of the times the task lists it, the picture, the merged cell.
    pub missing: Vec<String>,
    pub accepted: bool,
}

/// What the task fixes in `content`. `picture` names a file of the deck, and `merge` names
/// the cells of `rows` that are written as one: those cells are required as the one cell
/// `merge` describes, not as the strings they were before.
fn fixed(content: &Value) -> Vec<Fixed> {
    fn walk(value: &Value, out: &mut Vec<Fixed>) {
        match value {
            Value::String(s) => out.push(Fixed::Text(s.clone())),
            Value::Number(n) => out.extend(n.as_f64().map(Fixed::Number)),
            Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            Value::Object(map) => {
                for (key, v) in map {
                    match key.as_str() {
                        "picture" => {
                            out.extend(v.as_str().map(|p| Fixed::Picture(p.to_string())));
                        }
                        "merge" => out.extend(merged(map.get("rows"), v)),
                        "rows" if map.contains_key("merge") => {
                            walk(&unmerged_rows(v, &map["merge"]), out);
                        }
                        _ => walk(v, out),
                    }
                }
            }
            Value::Bool(_) | Value::Null => {}
        }
    }
    let mut out = Vec::new();
    walk(content, &mut out);
    out
}

/// The cell `merge` (`row`, `from_column`, `to_column`, from 0, and the cell's `value`)
/// makes in `rows`.
fn merged(rows: Option<&Value>, merge: &Value) -> Option<Fixed> {
    let index = |key: &str| merge.get(key).and_then(Value::as_u64).map(|n| n as usize);
    let (row, from, to) = (index("row")?, index("from_column")?, index("to_column")?);
    let label = rows?.get(row)?.get(0)?.as_str()?.to_string();
    Some(Fixed::Merged {
        label,
        column: from,
        span: to.checked_sub(from)? + 1,
        value: merge
            .get("value")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// `rows` without the cells `merge` joins.
fn unmerged_rows(rows: &Value, merge: &Value) -> Value {
    let index = |key: &str| merge.get(key).and_then(Value::as_u64);
    let (Some(row), Some(from), Some(to)) =
        (index("row"), index("from_column"), index("to_column"))
    else {
        return rows.clone();
    };
    let Some(rows) = rows.as_array() else {
        return rows.clone();
    };
    Value::Array(
        rows.iter()
            .enumerate()
            .map(|(r, cells)| match cells.as_array() {
                Some(cells) if r as u64 == row => Value::Array(
                    cells
                        .iter()
                        .enumerate()
                        .filter(|(c, _)| !(from..=to).contains(&(*c as u64)))
                        .map(|(_, v)| v.clone())
                        .collect(),
                ),
                _ => cells.clone(),
            })
            .collect(),
    )
}

/// What the last slide holds that [`ContentSummary`] leaves out: the bytes of each picture's
/// image, and each table cell's text with the columns it spans.
#[derive(Debug, Default)]
struct Facts {
    images: Vec<Vec<u8>>,
    tables: Vec<Vec<Vec<(String, usize)>>>,
}

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The bytes of the part `name` of `package`.
fn part_bytes(package: &Package, name: &str) -> Option<Vec<u8>> {
    package
        .parts
        .iter()
        .find(|p| p.name == name)
        .map(|p| match &p.content {
            Content::Typed { prolog, root } => format!("{prolog}{}", root.write()).into_bytes(),
            Content::Xml(bytes) | Content::Binary(bytes) => bytes.clone(),
        })
}

/// A cell's text as [`ContentSummary`] reads it: its paragraphs' runs and breaks, one
/// paragraph to a line.
fn cell_text(cell: roxmltree::Node<'_, '_>) -> String {
    cell.descendants()
        .filter(|p| p.has_tag_name((A, "p")))
        .map(|p| {
            let mut text = String::new();
            for n in p.descendants() {
                if n.has_tag_name((A, "t")) {
                    text.push_str(n.text().unwrap_or(""));
                } else if n.has_tag_name((A, "br")) {
                    text.push('\n');
                }
            }
            text
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The facts of slide `number` (from 1) of `package`.
fn facts(package: &Package, number: usize) -> Facts {
    let mut out = Facts::default();
    let text = |name: String| part_bytes(package, &name).and_then(|b| String::from_utf8(b).ok());
    let Some(slide) = text(format!("ppt/slides/slide{number}.xml")) else {
        return out;
    };
    let Ok(slide) = roxmltree::Document::parse(&slide) else {
        return out;
    };
    let rels = text(format!("ppt/slides/_rels/slide{number}.xml.rels"));
    let rels = rels
        .as_deref()
        .and_then(|t| roxmltree::Document::parse(t).ok());
    let targets: BTreeMap<&str, &str> = rels
        .iter()
        .flat_map(|d| d.descendants())
        .filter(|n| n.has_tag_name("Relationship"))
        .filter_map(|n| Some((n.attribute("Id")?, n.attribute("Target")?)))
        .collect();
    for pic in slide.descendants().filter(|n| n.has_tag_name((P, "pic"))) {
        let embed = pic
            .descendants()
            .find(|n| n.has_tag_name((A, "blip")))
            .and_then(|blip| blip.attribute((R, "embed")));
        let part = embed
            .and_then(|id| targets.get(id))
            .map(|t| match t.strip_prefix("../") {
                Some(rest) => format!("ppt/{rest}"),
                None => t.trim_start_matches('/').to_string(),
            });
        if let Some(bytes) = part.and_then(|name| part_bytes(package, &name)) {
            out.images.push(bytes);
        }
    }
    for table in slide.descendants().filter(|n| n.has_tag_name((A, "tbl"))) {
        out.tables.push(
            table
                .children()
                .filter(|r| r.has_tag_name((A, "tr")))
                .map(|row| {
                    row.children()
                        .filter(|c| c.has_tag_name((A, "tc")))
                        .map(|cell| {
                            let span = cell.attribute("gridSpan").and_then(|s| s.parse().ok());
                            (cell_text(cell), span.unwrap_or(1))
                        })
                        .collect()
                })
                .collect(),
        );
    }
    out
}

/// A finished deck: what it says, and the facts of its last slide.
struct Finished {
    content: ContentSummary,
    last: Facts,
}

/// The deck `files` build to.
fn finish(files: &Files, fonts: Option<&Arc<AppFonts>>) -> Option<Finished> {
    let built = build(files, ENTRY, fonts).ok()?;
    let deck_model = DeckModel::of(&built);
    let content = ContentSummary::of(&deck_model.deck).ok()?;
    let last = match content.slides.len() {
        0 => Facts::default(),
        n => facts(&typeslides_pptx::assemble(&deck_model.deck).ok()?, n),
    };
    Some(Finished { content, last })
}

/// How many times `slide` shows `wanted` as text: the occurrences inside its paragraphs,
/// table cells, series names, categories and values, and for a number the chart values equal
/// to it.
fn times_shown(slide: &SlideContent, wanted: &Fixed) -> usize {
    let series = slide.charts.iter().flat_map(|c| &c.series);
    let texts = slide
        .paragraphs
        .iter()
        .chain(slide.tables.iter().flatten().flatten())
        .chain(series.clone().map(|s| &s.name))
        .chain(series.clone().flat_map(|s| &s.categories))
        .chain(series.clone().flat_map(|s| &s.values));
    let inside = |needle: &str| texts.map(|s| s.matches(needle).count()).sum::<usize>();
    match wanted {
        Fixed::Text(t) => inside(t),
        Fixed::Number(n) => {
            let equal = series
                .flat_map(|s| &s.values)
                .filter(|v| v.trim().parse::<f64>().is_ok_and(|v| v == *n))
                .count();
            equal + inside(&n.to_string())
        }
        Fixed::Picture(_) | Fixed::Merged { .. } => 0,
    }
}

/// Whether the last slide shows `wanted`, a picture or a merged cell.
fn shows_object(facts: &Facts, start: &Files, wanted: &Fixed) -> bool {
    match wanted {
        Fixed::Picture(path) => start
            .get(path)
            .is_some_and(|bytes| facts.images.contains(bytes)),
        Fixed::Merged {
            label,
            column,
            span,
            value,
        } => facts.tables.iter().flatten().any(|row| {
            row.first().is_some_and(|(first, _)| first == label)
                && row
                    .iter()
                    .scan(0, |at, (text, s)| {
                        let cell = (*at, text, *s);
                        *at += s;
                        Some(cell)
                    })
                    .any(|(at, text, s)| {
                        at == *column && s == *span && value.as_ref().is_none_or(|v| text == v)
                    })
        }),
        Fixed::Text(_) | Fixed::Number(_) => false,
    }
}

/// What of `wanted` the last slide does not show, in the task's order: a string or number
/// once for each time the task lists it that the slide shows fewer times.
fn absent(
    wanted: &[Fixed],
    slide: Option<&SlideContent>,
    facts: &Facts,
    start: &Files,
) -> Vec<String> {
    let mut listed: Vec<(&Fixed, usize)> = Vec::new();
    for w in wanted {
        match listed.iter_mut().find(|(f, _)| *f == w) {
            Some((_, n)) => *n += 1,
            None => listed.push((w, 1)),
        }
    }
    let mut out = Vec::new();
    for (w, listed) in listed {
        let short = match w {
            Fixed::Picture(_) | Fixed::Merged { .. } => usize::from(!shows_object(facts, start, w)),
            Fixed::Text(_) | Fixed::Number(_) => {
                listed.saturating_sub(slide.map_or(0, |s| times_shown(s, w)))
            }
        };
        out.extend(std::iter::repeat_n(w.shown(), short));
    }
    out
}

/// Judges `files` as `task` done from `start`.
pub fn accept(
    task: &Task,
    start: &Files,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> Acceptance {
    let before = finish(start, fonts);
    let after = finish(files, fonts);
    let slides_before = before.as_ref().map(|c| c.content.slides.len());
    let slides_after = after.as_ref().map(|c| c.content.slides.len());
    let slide_added = matches!((slides_before, slides_after), (Some(b), Some(a)) if a == b + 1);
    let missing = match &after {
        Some(after) => absent(
            &fixed(&task.content),
            after.content.slides.last(),
            &after.last,
            start,
        ),
        None => fixed(&task.content).iter().map(Fixed::shown).collect(),
    };
    Acceptance {
        slides_before,
        slides_after,
        slide_added,
        accepted: slide_added && missing.is_empty(),
        missing,
    }
}

/// A finished deck's score: the mistakes that reached the output, as a run's last deck is
/// scored, and whether it does its task. For a deck finished outside the runner there is no
/// session, so the metrics read from one (first-write acceptance, repairs, context tokens)
/// are empty.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeckScore {
    pub task: String,
    pub score: Score,
    pub acceptance: Acceptance,
}

/// Scores `files` as the deck an author finished for `task`.
pub fn score_deck(
    task: &Task,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<DeckScore, EvalError> {
    let session = Session {
        deck: task.deck.clone(),
        files: Default::default(),
        run: None,
        note: None,
        steps: Vec::new(),
    };
    judge(task, &session, files, &[], fonts)
}

/// Scores a recorded run of `task`: its last deck is its starting deck with its kept edits
/// made, scored with the session's metrics and judged by the same acceptance as a deck
/// folder.
pub fn score_run(
    task: &Task,
    session: &Session,
    usage: &[Usage],
    fonts: Option<&Arc<AppFonts>>,
) -> Result<DeckScore, EvalError> {
    let files = final_files(session, fonts)?;
    judge(task, session, &files, usage, fonts)
}

/// The task a recorded session ran, from the task file.
pub fn session_task(session: &Session) -> Result<Task, EvalError> {
    let run = session
        .run
        .as_ref()
        .ok_or_else(|| EvalError::new("the session records no run, so it names no task"))?;
    read_tasks()?.task(&run.task)
}

fn judge(
    task: &Task,
    session: &Session,
    files: &Files,
    usage: &[Usage],
    fonts: Option<&Arc<AppFonts>>,
) -> Result<DeckScore, EvalError> {
    let start = session.start()?;
    Ok(DeckScore {
        task: task.id.clone(),
        score: score_files(session, files, usage, fonts)?,
        acceptance: accept(task, &start, files, fonts),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn slide(paragraphs: &[&str], tables: Vec<Vec<Vec<String>>>) -> SlideContent {
        SlideContent {
            key: "s".into(),
            paragraphs: paragraphs.iter().map(|p| p.to_string()).collect(),
            tables,
            charts: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn table(rows: &[&[&str]]) -> Vec<Vec<Vec<String>>> {
        vec![
            rows.iter()
                .map(|r| r.iter().map(|c| c.to_string()).collect())
                .collect(),
        ]
    }

    #[test]
    fn a_merge_leaves_out_its_cells_and_asks_for_the_cell_it_makes() {
        let content = json!({
            "title": "T",
            "picture": "media/photo.png",
            "rows": [["a", "1"], ["Total", "2.8", "3.0", "4"]],
            "merge": { "row": 1, "from_column": 1, "to_column": 2, "value": "5.8" },
            "values": [9.5],
        });
        let wanted = fixed(&content);
        assert!(wanted.contains(&Fixed::Picture("media/photo.png".into())));
        assert!(wanted.contains(&Fixed::Merged {
            label: "Total".into(),
            column: 1,
            span: 2,
            value: Some("5.8".into()),
        }));
        let mut shown: Vec<String> = wanted.iter().map(Fixed::shown).collect();
        shown.sort();
        assert_eq!(
            shown,
            [
                "1",
                "4",
                "9.5",
                "T",
                "Total",
                "a",
                "merged cell 5.8 in the Total row",
                "picture media/photo.png"
            ]
        );
    }

    #[test]
    fn a_string_the_task_lists_twice_is_shown_twice() {
        let wanted = fixed(&json!({ "rows": [["South", "1.0", "1.0"], ["East", "0.8", "1.0"]] }));
        let once = slide(&[], table(&[&["South", "1.0", "0.9"], &["East", "0.8"]]));
        assert_eq!(
            absent(&wanted, Some(&once), &Facts::default(), &Files::new()),
            ["1.0", "1.0"]
        );
        let all = slide(
            &[],
            table(&[&["South", "1.0", "1.0"], &["East", "0.8", "1.0"]]),
        );
        assert!(absent(&wanted, Some(&all), &Facts::default(), &Files::new()).is_empty());
    }

    #[test]
    fn a_picture_needs_an_element_showing_the_file() {
        let wanted = fixed(&json!({ "picture": "media/photo.png" }));
        let start = Files::from([("media/photo.png".to_string(), vec![1, 2, 3])]);
        assert_eq!(
            absent(&wanted, None, &Facts::default(), &start),
            ["picture media/photo.png"]
        );
        let other = Facts {
            images: vec![vec![9]],
            ..Facts::default()
        };
        assert_eq!(absent(&wanted, None, &other, &start).len(), 1);
        let shown = Facts {
            images: vec![vec![9], vec![1, 2, 3]],
            ..Facts::default()
        };
        assert!(absent(&wanted, None, &shown, &start).is_empty());
    }

    #[test]
    fn a_merged_cell_needs_its_value_and_its_span() {
        let wanted = fixed(&json!({
            "rows": [["Total", "2.8", "3.0", "3.2"]],
            "merge": { "row": 0, "from_column": 1, "to_column": 2, "value": "5.8" },
        }));
        let facts = |row: &[(&str, usize)]| Facts {
            tables: vec![vec![row.iter().map(|(t, s)| (t.to_string(), *s)).collect()]],
            ..Facts::default()
        };
        let missing = |facts: &Facts| absent(&wanted, None, facts, &Files::new());
        let cell = "merged cell 5.8 in the Total row";
        // Only the strings the merge leaves (the label and 3.2) are not asked of the table
        // here: these facts carry no paragraphs, so they show up as missing text.
        let merged = facts(&[("Total", 1), ("5.8", 2), ("", 1), ("3.2", 1)]);
        assert!(!missing(&merged).iter().any(|m| m == cell));
        // The value in an unmerged cell, a span without the value and the span in another
        // column are each short of the cell.
        let unmerged = facts(&[("Total", 1), ("5.8", 1), ("", 1), ("3.2", 1)]);
        assert!(missing(&unmerged).iter().any(|m| m == cell));
        let blank = facts(&[("Total", 1), ("", 2), ("3.2", 1)]);
        assert!(missing(&blank).iter().any(|m| m == cell));
        let shifted = facts(&[("Total", 1), ("3.2", 1), ("5.8", 2)]);
        assert!(missing(&shifted).iter().any(|m| m == cell));
    }
}
