//! `reference render <deck>... --out <root> [--repo-root <dir>]`: `PowerPoint`'s own slide
//! PNGs of each deck, through its `save as PDF`.
//!
//! ```text
//! <root>/report.json   the run, in the format of testing/powerpoint-open's report
//! <root>/<deck path under --repo-root, without .pptx>/
//!     slide-N.png      one per slide the deck shows; N is its position in the deck
//!     deck.pdf         the PDF the pages were drawn from
//!     reference.json   status, which slide each page is, the hidden slides and the deck's SHA-256
//! ```
//!
//! Each deck is exported twice and adopted only when the two rasters are byte-identical
//! page for page: the PDFs differ between runs by their timestamps, and an export that
//! draws differently on two runs is not a reference. A failing deck does not stop the
//! batch; a dialog that could not be cleared does, and the decks not reached are listed.

use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::deck::{map_pages, read_slides, sha256_file};
use crate::powerpoint::{ExportError, export_locked, move_file};
use crate::raster::rasterize;
use crate::report;

/// The results a render report counts.
pub const RESULTS: [&str; 2] = ["ok", "ERROR"];

/// Why a deck has no pages.
#[derive(Debug)]
pub enum DeckFailure {
    /// The export failed.
    Export(ExportError),
    /// Anything else, as text.
    Other(String),
}

impl Display for DeckFailure {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Export(e) => e.fmt(f),
            Self::Other(e) => f.write_str(e),
        }
    }
}

impl DeckFailure {
    /// Whether nothing more can be exported after this failure.
    pub fn aborts_run(&self) -> bool {
        matches!(self, Self::Export(e) if e.aborts_run())
    }
}

/// Exports `deck` `runs` times in one locked session and rasterises each PDF. Returns
/// each run's PDF and pages: `dir/.export-<k>.pdf` and `dir/.raster-<k>/slide-<page>.png`.
pub fn render_runs(
    deck: &Path,
    dir: &Path,
    runs: usize,
) -> Result<Vec<(PathBuf, Vec<PathBuf>)>, DeckFailure> {
    std::fs::create_dir_all(dir)
        .map_err(|e| DeckFailure::Other(format!("{}: {e}", dir.display())))?;
    let pdfs: Vec<PathBuf> = (1..=runs)
        .map(|k| dir.join(format!(".export-{k}.pdf")))
        .collect();
    export_locked(deck, &pdfs).map_err(DeckFailure::Export)?;
    pdfs.into_iter()
        .enumerate()
        .map(|(k, pdf)| {
            let pages = rasterize(&pdf, &dir.join(format!(".raster-{}", k + 1)))
                .map_err(|e| DeckFailure::Other(e.to_string()))?;
            Ok((pdf, pages))
        })
        .collect()
}

/// Removes what [`render_runs`] leaves in `dir`.
pub fn remove_runs(dir: &Path, runs: usize) {
    for k in 1..=runs {
        let _ = std::fs::remove_file(dir.join(format!(".export-{k}.pdf")));
        let _ = std::fs::remove_dir_all(dir.join(format!(".raster-{k}")));
    }
}

/// Runs the command; returns the number of decks adopted and the number that failed.
pub fn run(decks: &[PathBuf], out: &Path, repo_root: &Path) -> Result<(usize, usize), String> {
    if decks.is_empty() {
        return Err(String::from("name at least one deck"));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let repo_root = repo_root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", repo_root.display()))?;
    let header = report::header()?;
    let mut rows = Vec::new();
    let mut stopped = None;
    for deck in decks {
        let path = report::shown_path(deck, Some(&repo_root));
        let sha256 = sha256_file(deck)
            .map_err(|e| format!("{}: {e}", deck.display()))
            .unwrap_or_default();
        if let Some(why) = &stopped {
            rows.push(json!({ "path": path, "sha256": sha256, "result": "ERROR", "detail": format!("not reached: {why}") }));
            continue;
        }
        let dir = out.join(Path::new(&path).with_extension(""));
        let outcome = reference_deck(deck, &dir, &sha256);
        let (result, detail) = match outcome {
            Ok(pages) => ("ok", format!("slides {pages:?}")),
            Err(failure) => {
                if failure.aborts_run() {
                    stopped = Some(failure.to_string());
                }
                ("ERROR", failure.to_string())
            }
        };
        println!("{result}: {path}: {detail}");
        rows.push(json!({ "path": path, "sha256": sha256, "result": result, "detail": detail }));
    }
    let failed = rows.iter().filter(|r| r["result"] != "ok").count();
    let adopted = rows.len() - failed;
    report::write(
        &out.join("report.json"),
        "powerpoint-render",
        header,
        &RESULTS,
        rows,
    )?;
    Ok((adopted, failed))
}

/// Exports, checks and lays out one deck, writing its `reference.json` whatever happens.
/// Returns the slide number of each page.
fn reference_deck(deck: &Path, dir: &Path, sha256: &str) -> Result<Vec<u32>, DeckFailure> {
    let other = DeckFailure::Other;
    std::fs::create_dir_all(dir).map_err(|e| other(format!("{}: {e}", dir.display())))?;
    clear_pages(dir).map_err(other)?;
    let slides = read_slides(deck).map_err(|e| other(e.to_string()))?;
    let result = render_runs(deck, dir, 2).and_then(|runs| adopt(dir, &runs, &slides.hidden));
    remove_runs(dir, 2);
    let record = match &result {
        Ok(pages) => {
            json!({ "status": "ok", "pages": pages, "hidden": slides.hidden_numbers(), "deck_sha256": sha256 })
        }
        Err(e) => {
            json!({ "status": "failed", "reason": e.to_string(), "pages": [], "hidden": slides.hidden_numbers(), "deck_sha256": sha256 })
        }
    };
    let text = serde_json::to_string_pretty(&record).map_err(|e| other(e.to_string()))? + "\n";
    std::fs::write(dir.join("reference.json"), text)
        .map_err(|e| other(format!("{}: {e}", dir.display())))?;
    result
}

/// Checks the two runs drew the same pages and lays the first out as `slide-N.png` with
/// `deck.pdf` beside it.
fn adopt(
    dir: &Path,
    runs: &[(PathBuf, Vec<PathBuf>)],
    hidden: &[bool],
) -> Result<Vec<u32>, DeckFailure> {
    let other = DeckFailure::Other;
    let [(pdf, first), (_, second)] = runs else {
        return Err(other(format!("expected two exports, got {}", runs.len())));
    };
    if first.len() != second.len() {
        return Err(other(format!(
            "the two exports have {} and {} pages",
            first.len(),
            second.len()
        )));
    }
    for (page, (a, b)) in first.iter().zip(second).enumerate() {
        let a_bytes = std::fs::read(a).map_err(|e| other(format!("{}: {e}", a.display())))?;
        let b_bytes = std::fs::read(b).map_err(|e| other(format!("{}: {e}", b.display())))?;
        if a_bytes != b_bytes {
            return Err(other(format!(
                "page {} differs between the two exports, so neither is a reference",
                page + 1
            )));
        }
    }
    let pages = map_pages(hidden, first.len()).map_err(|e| other(e.to_string()))?;
    for (raster, slide) in first.iter().zip(&pages) {
        let target = dir.join(format!("slide-{slide}.png"));
        std::fs::rename(raster, &target)
            .map_err(|e| other(format!("{}: {e}", target.display())))?;
    }
    move_file(pdf, &dir.join("deck.pdf")).map_err(|e| other(format!("{}: {e}", pdf.display())))?;
    Ok(pages)
}

/// Clears what an earlier run left in the deck's folder, so no page from another export
/// can be read as this one's.
fn clear_pages(dir: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let page = name.starts_with("slide-")
            && Path::new(&name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("png"));
        if page || name == "deck.pdf" || name == "reference.json" {
            std::fs::remove_file(entry.path()).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}
