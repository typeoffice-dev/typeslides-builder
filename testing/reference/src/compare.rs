//! `reference compare <pairs.tsv> <report.json> --out <dir> [--root <dir>]`: `PowerPoint`'s
//! render of each deck against its render of the deck's written copy.
//!
//! Each line of `pairs.tsv` names an original deck and its written copy, tab separated.
//! The original is exported twice and the copy once, all by the same `PowerPoint`, and
//! every slide gets two figures ([`crate::diff::Difference`]): the original's two renders
//! against each other, which is the slide's tolerance, and the original's first render
//! against the copy's. A slide whose second figure exceeds its first is `DIFFERENT`
//! ([`crate::diff::verdict`]). The renders of a `DIFFERENT` deck are kept under
//! `<out>/<n>-<copy name>/` for a person to look at; the others are removed.
//!
//! A pair whose deck the corpus data marks as one `PowerPoint` asks to repair as it is
//! (`testing/corpus/sources.json`, `powerpoint_repairs`, read through
//! `testing/powerpoint-open/report.py expected`, as its open check reads it) is
//! `EXPECTED_REPAIR` when `PowerPoint` stops at a dialog on it, with the reason recorded:
//! listed, not `ok`, and not a failure.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::deck::{CopyEdits, clock_fields, map_pages, read_slides, sha256_file, write_copy};
use crate::diff::{Difference, Verdict, difference, nearest, read_png, verdict};
use crate::render::{DeckFailure, remove_runs, render_runs};
use crate::report;

/// The results a comparison report counts. `EXPECTED_REPAIR` is a deck the corpus data
/// expects `PowerPoint` to repair that stopped at a dialog; it is not a failure.
pub const RESULTS: [&str; 4] = ["ok", "DIFFERENT", "ERROR", "EXPECTED_REPAIR"];

/// The detail a row records when `PowerPoint` stopped at a dialog, which is what a repair
/// prompt does.
const DIALOG: &str = "dialog";

/// Reads `pairs.tsv`: one original and its written copy per line, tab separated.
pub fn read_pairs(text: &str) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| match line.split_once('\t') {
            Some((original, written)) if !written.contains('\t') => {
                Ok((PathBuf::from(original), PathBuf::from(written)))
            }
            _ => Err(format!(
                "a pair line needs two tab-separated paths: {line:?}"
            )),
        })
        .collect()
}

/// Runs the command; returns the count of each of [`RESULTS`].
pub fn run(
    pairs: &[(PathBuf, PathBuf)],
    report_path: &Path,
    out: &Path,
    root: Option<&Path>,
) -> Result<[usize; 4], String> {
    if pairs.is_empty() {
        return Err(String::from("name at least one pair"));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let root = root
        .map(Path::canonicalize)
        .transpose()
        .map_err(|e| format!("--root: {e}"))?;
    let header = report::header()?;
    let mut rows = Vec::new();
    let mut stopped: Option<String> = None;
    for (index, (original, written)) in pairs.iter().enumerate() {
        let mut row = json!({
            "path": report::shown_path(original, root.as_deref()),
            "sha256": sha256_file(original).unwrap_or_default(),
            "written": report::shown_path(written, root.as_deref()),
            "written_sha256": sha256_file(written).unwrap_or_default(),
        });
        let outcome = if let Some(why) = &stopped {
            Err(DeckFailure::Other(format!("not reached: {why}")))
        } else {
            let name = written
                .file_stem()
                .map_or_else(|| "deck".into(), |s| s.to_string_lossy().into_owned());
            compare_twice_if_needed(
                original,
                written,
                &out.join(format!("{}-{name}", index + 1)),
            )
        };
        match outcome {
            Ok((slides, first)) => {
                let (result, detail) = judge(&slides, first.as_deref());
                row["result"] = Value::from(result);
                row["detail"] = Value::from(detail);
                row["slides"] = Value::Array(slides);
                if let Some(first) = first {
                    row["first_attempt"] = Value::Array(first);
                }
            }
            Err(failure) => {
                if failure.aborts_run() {
                    stopped = Some(failure.to_string());
                }
                record_failure(&mut row, &failure);
            }
        }
        rows.push(row);
    }
    let paths: Vec<String> = rows
        .iter()
        .flat_map(|r| [&r["path"], &r["written"]])
        .filter_map(|p| p.as_str().map(String::from))
        .collect();
    for path in classify(&mut rows, &report::expected_repairs(&paths)?) {
        eprintln!("{path}: the corpus data expects a repair, and PowerPoint opened it");
    }
    for row in &rows {
        println!(
            "{}: {}: {}",
            row["result"].as_str().unwrap_or(""),
            row["path"].as_str().unwrap_or(""),
            row["detail"].as_str().unwrap_or("")
        );
    }
    let count = |result: &str| rows.iter().filter(|r| r["result"] == result).count();
    let counts = RESULTS.map(count);
    report::write(report_path, "powerpoint-compare", header, &RESULTS, rows)?;
    Ok(counts)
}

/// Records a pair that could not be compared as `ERROR`, with what failed and, when
/// `PowerPoint` stopped at a dialog, `stopped_at` saying so.
pub fn record_failure(row: &mut Value, failure: &DeckFailure) {
    row["result"] = Value::from("ERROR");
    row["detail"] = Value::from(failure.to_string());
    if matches!(failure, DeckFailure::Export(e) if e.stopped_at_dialog()) {
        row["stopped_at"] = Value::from(DIALOG);
    }
}

/// Records on every row whose original or copy `expected` names the reason it gives, and
/// makes such a row that stopped at a dialog `EXPECTED_REPAIR`. Returns the paths of the
/// rows so named that `PowerPoint` opened without asking, since the mark no longer holds
/// for that `PowerPoint`.
pub fn classify(rows: &mut [Value], expected: &BTreeMap<String, String>) -> Vec<String> {
    let mut opened = Vec::new();
    for row in rows {
        let reason = [&row["path"], &row["written"]]
            .into_iter()
            .find_map(|p| p.as_str().and_then(|p| expected.get(p)))
            .cloned();
        let Some(reason) = reason else {
            continue;
        };
        if row["result"] == "ERROR" && row["stopped_at"] == DIALOG {
            row["result"] = Value::from("EXPECTED_REPAIR");
        } else if row["result"] != "ERROR" {
            opened.push(row["path"].as_str().unwrap_or("").to_owned());
        }
        row["expected_repair"] = Value::from(reason);
    }
    opened
}

/// Compares a pair, and once more in new sessions when a slide exceeds its tolerance.
/// Returns the slides of the comparison that decides, and the first comparison's slides
/// when there was a second.
///
/// The tolerance is measured within one session, where `PowerPoint` drew every slide of
/// the corpus byte for byte the same twice. Across sessions it once drew four glyphs of
/// one slide differently and drew them the same on two later runs, so a difference counts
/// only when a second comparison finds it again.
///
/// A slide the second comparison finds past its tolerance is judged once more over the renders
/// of both: the copy against the nearest of the original's four renders, within the largest
/// difference any two of those show. `PowerPoint` draws parts of a slide differently from one
/// export to the next (shadow-transform slide 1: the far end of a skewed, blurred shadow took
/// three forms over two sessions, and the copy's render in the second session was the
/// original's first render in the first, pixel for pixel).
fn compare_twice_if_needed(
    original: &Path,
    written: &Path,
    dir: &Path,
) -> Result<(Vec<Value>, Option<Vec<Value>>), DeckFailure> {
    let first = compare_pair(original, written, dir)?;
    if !first.rows.iter().any(|s| s["verdict"] == "exceeds") {
        return Ok((first.rows, None));
    }
    let mut retry = dir.as_os_str().to_owned();
    retry.push("-again");
    let mut second = compare_pair(original, written, Path::new(&retry))?;
    for (i, row) in second.rows.iter_mut().enumerate() {
        if row["verdict"] != "exceeds" {
            continue;
        }
        let (Some(a), Some(b)) = (first.pages.get(i), second.pages.get(i)) else {
            continue;
        };
        let read = |p: &PathBuf| read_png(p).map_err(|e| DeckFailure::Other(e.to_string()));
        let originals = [read(&a[0])?, read(&a[1])?, read(&b[0])?, read(&b[1])?];
        let copies = [read(&a[2])?, read(&b[2])?];
        let mut tolerance = Difference::NONE;
        for (x, o) in originals.iter().enumerate() {
            for p in &originals[x + 1..] {
                let d = difference(o, p);
                tolerance.pixels = tolerance.pixels.max(d.pixels);
                tolerance.max_delta = tolerance.max_delta.max(d.max_delta);
                tolerance.size_mismatch |= d.size_mismatch;
            }
        }
        let found = copies
            .iter()
            .flat_map(|c| originals.iter().map(move |o| difference(o, c)))
            .min_by_key(|d| (d.size_mismatch, d.pixels, d.max_delta))
            .unwrap_or(Difference::NONE);
        let slide = row["slide"]
            .as_u64()
            .and_then(|s| u32::try_from(s).ok())
            .unwrap_or(0);
        *row = slide_row(slide, found, tolerance);
    }
    Ok((second.rows, Some(first.rows)))
}

/// One comparison's slides, and each page's renders (the original's two and the copy's) while
/// they are kept, which they are when a slide exceeds its tolerance.
struct Compared {
    rows: Vec<Value>,
    pages: Vec<[PathBuf; 3]>,
}

/// The pair's result and a line saying why, from the deciding comparison's slides and the
/// first comparison's, when there were two.
pub fn judge(slides: &[Value], first: Option<&[Value]>) -> (&'static str, String) {
    let exceeding = |slides: &[Value]| -> Vec<u64> {
        slides
            .iter()
            .filter(|s| s["verdict"] == "exceeds")
            .filter_map(|s| s["slide"].as_u64())
            .collect()
    };
    let now = exceeding(slides);
    if !now.is_empty() {
        let again = if first.is_some() {
            " on two comparisons"
        } else {
            ""
        };
        return (
            "DIFFERENT",
            format!("slides {now:?} exceed the tolerance{again}"),
        );
    }
    let noisy = slides
        .iter()
        .filter(|s| s["tolerance"]["pixels"].as_u64() != Some(0))
        .count();
    let unrepeated = first.map_or_else(String::new, |first| {
        format!(
            "; slides {:?} exceeded it on a first comparison that a second did not repeat",
            exceeding(first)
        )
    });
    (
        "ok",
        format!(
            "{} slides within tolerance; {noisy} drew differently on the two renders of the original{unrepeated}",
            slides.len()
        ),
    )
}

/// Renders the original twice and the copy once in `dir` and compares them slide by
/// slide. Removes `dir` unless a slide exceeds its tolerance.
fn compare_pair(original: &Path, written: &Path, dir: &Path) -> Result<Compared, DeckFailure> {
    let other = DeckFailure::Other;
    std::fs::create_dir_all(dir).map_err(|e| other(format!("{}: {e}", dir.display())))?;
    let result = (|| {
        let hidden = read_slides(original)
            .map_err(|e| other(e.to_string()))?
            .hidden;
        let written_hidden = read_slides(written)
            .map_err(|e| other(e.to_string()))?
            .hidden;
        if hidden != written_hidden {
            return Err(other(format!(
                "the original hides slides {hidden:?} and the copy {written_hidden:?}"
            )));
        }
        let clock = clock_fields(original).map_err(|e| other(e.to_string()))?;
        let written_clock = clock_fields(written).map_err(|e| other(e.to_string()))?;
        if clock != written_clock {
            return Err(other(format!(
                "the original has the date and time fields {clock:?} and the copy {written_clock:?}"
            )));
        }
        // PowerPoint saves an empty PDF for a deck with no shown slide and draws the current
        // time in a date and time field, so such decks are drawn from copies that show their
        // slides and hold the fields' stored text; the hidden flags and the fields matched above.
        let edits = CopyEdits {
            show_slides: hidden.iter().all(|h| *h),
            freeze_clock: !clock.is_empty(),
        };
        let (hidden, original, written) = if edits.show_slides || edits.freeze_clock {
            (
                if edits.show_slides {
                    vec![false; hidden.len()]
                } else {
                    hidden
                },
                edited_copy(original, &dir.join("original-edited"), edits)?,
                edited_copy(written, &dir.join("written-edited"), edits)?,
            )
        } else {
            (hidden, original.to_path_buf(), written.to_path_buf())
        };
        let originals = render_runs(&original, &dir.join("original"), 2)?;
        let copies = render_runs(&written, &dir.join("written"), 1)?;
        let [(_, first), (_, second)] = originals.as_slice() else {
            return Err(other(String::from("the original was not exported twice")));
        };
        let [(_, copy)] = copies.as_slice() else {
            return Err(other(String::from("the copy was not exported")));
        };
        if first.len() != second.len() {
            return Err(other(format!(
                "the original's two exports have {} and {} pages",
                first.len(),
                second.len()
            )));
        }
        let slides = map_pages(&hidden, first.len()).map_err(|e| other(e.to_string()))?;
        if copy.len() != first.len() {
            return Err(other(format!(
                "the original has {} pages and the copy {}",
                first.len(),
                copy.len()
            )));
        }
        let mut rows = Vec::new();
        let mut pages = Vec::new();
        for (i, slide) in slides.iter().enumerate() {
            pages.push([first[i].clone(), second[i].clone(), copy[i].clone()]);
            let read = |p: &PathBuf| read_png(p).map_err(|e| other(e.to_string()));
            let (a, b) = (read(&first[i])?, read(&second[i])?);
            let tolerance = difference(&a, &b);
            let found = nearest(&read(&copy[i])?, &a, &b);
            rows.push(slide_row(*slide, found, tolerance));
        }
        Ok(Compared { rows, pages })
    })();
    let keep = matches!(&result, Ok(c) if c.rows.iter().any(|r| r["verdict"] == "exceeds"));
    for sub in ["original-edited", "written-edited"] {
        let _ = std::fs::remove_dir_all(dir.join(sub));
    }
    if keep {
        for sub in ["original", "written"] {
            let _ = std::fs::remove_file(dir.join(sub).join(".export-1.pdf"));
            let _ = std::fs::remove_file(dir.join(sub).join(".export-2.pdf"));
        }
    } else {
        remove_runs(&dir.join("original"), 2);
        remove_runs(&dir.join("written"), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
    result
}

/// A copy of `deck` with `edits` made, in `dir`, under the deck's own file name.
fn edited_copy(deck: &Path, dir: &Path, edits: CopyEdits) -> Result<PathBuf, DeckFailure> {
    let other = DeckFailure::Other;
    std::fs::create_dir_all(dir).map_err(|e| other(format!("{}: {e}", dir.display())))?;
    let copy = dir.join(deck.file_name().unwrap_or_default());
    write_copy(deck, &copy, edits).map_err(|e| other(e.to_string()))?;
    Ok(copy)
}

/// One slide's figures and verdict.
fn slide_row(slide: u32, found: Difference, tolerance: Difference) -> Value {
    let verdict = match verdict(found, tolerance) {
        Verdict::Within => "within",
        Verdict::Exceeds => "exceeds",
    };
    json!({
        "slide": slide,
        "pixels": found.pixels,
        "max_delta": found.max_delta,
        "size_mismatch": found.size_mismatch,
        "tolerance": { "pixels": tolerance.pixels, "max_delta": tolerance.max_delta },
        "verdict": verdict,
    })
}
