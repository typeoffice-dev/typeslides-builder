//! `reference print <deck>... --output <output>[,...] --out <root> [--repo-root <dir>]
//! [--relaunch-powerpoint]`: `PowerPoint`'s own prints of each deck, through its print path
//! (`src/print.rs`): `slides`, `slides-black-and-white`, `notes`, `handouts-N` or `stated`, what the
//! deck's own print settings say.
//!
//! ```text
//! <root>/report.json   the run, in the format of testing/powerpoint-open's report
//! <root>/<deck path under --repo-root, without .pptx>/<output>/
//!     page-N.png       one per printed page, at 96 dpi on the paper PowerPoint printed on
//!     print.pdf        the PDF the pages were drawn from
//!     fonts.txt        `pdffonts` of print.pdf: the faces PowerPoint printed with
//!     reference.json   status, output, pages, the paper, the print options and the deck's SHA-256
//! ```
//!
//! Each deck is printed twice and adopted only when the two rasters are byte-identical page
//! for page, as `render` adopts a deck. A failing deck does not stop the batch; a dialog that
//! could not be cleared, or a printer switch that reported a problem, does.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

use crate::deck::sha256_file;
use crate::print::{PrintJob, PrintOutput, Relaunch, print_locked};
use crate::raster::rasterize;
use crate::report;

/// Runs the command; returns the number of outputs adopted and the number that failed.
///
/// Every deck and output of the run is printed in one batch, so `PowerPoint` is started with
/// the reference queue once ([`crate::print::Relaunch`]).
pub fn run(
    decks: &[PathBuf],
    outputs: &[PrintOutput],
    out: &Path,
    repo_root: &Path,
    relaunch: Relaunch,
) -> Result<(usize, usize), String> {
    if decks.is_empty() || outputs.is_empty() {
        return Err(String::from("name at least one deck and one output"));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let repo_root = repo_root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", repo_root.display()))?;
    let header = report::header()?;
    let mut planned = Vec::new();
    for deck in decks {
        let path = report::shown_path(deck, Some(&repo_root));
        let sha256 = sha256_file(deck)
            .map_err(|e| format!("{}: {e}", deck.display()))
            .unwrap_or_default();
        for output in outputs {
            let dir = out
                .join(Path::new(&path).with_extension(""))
                .join(output.as_str());
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            clear(&dir)?;
            planned.push((path.clone(), sha256.clone(), *output, dir));
        }
    }
    let jobs: Vec<PrintJob> = decks
        .iter()
        .flat_map(|deck| outputs.iter().map(move |output| (deck, output)))
        .zip(&planned)
        .map(|((deck, output), (_, _, _, dir))| PrintJob {
            deck: deck.clone(),
            output: *output,
            pdfs: vec![dir.join(".print-1.pdf"), dir.join(".print-2.pdf")],
        })
        .collect();
    let printed = print_locked(&jobs, relaunch, &out.join(".jobs.tsv"));
    let _ = std::fs::remove_file(out.join(".jobs.tsv"));
    let options = printed.as_ref().map(|said| options_by_job(said));
    let mut rows = Vec::new();
    for (job, (path, sha256, output, dir)) in jobs.iter().zip(&planned) {
        let result = match &options {
            Ok(options) => adopt(dir, &job.pdfs).map(|(pages, paper)| {
                let said = options
                    .iter()
                    .find(|(name, kind, _)| {
                        kind == output.as_str()
                            && job
                                .deck
                                .file_name()
                                .is_some_and(|n| name.ends_with(&*n.to_string_lossy()))
                    })
                    .map(|(_, _, lines)| lines.clone())
                    .unwrap_or_default();
                (pages, paper, said)
            }),
            Err(e) => Err(e.to_string()),
        };
        for (k, pdf) in job.pdfs.iter().enumerate() {
            let _ = std::fs::remove_file(pdf);
            let _ = std::fs::remove_dir_all(dir.join(format!(".raster-{}", k + 1)));
        }
        let record = match &result {
            Ok((pages, paper, said)) => json!({
                "status": "ok",
                "output": output.as_str(),
                "pages": pages,
                "paper_pt": paper,
                "print_options": said,
                "deck_sha256": sha256,
            }),
            Err(e) => json!({
                "status": "failed",
                "output": output.as_str(),
                "reason": e,
                "pages": 0,
                "deck_sha256": sha256,
            }),
        };
        let text = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())? + "\n";
        std::fs::write(dir.join("reference.json"), text)
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        let (result, detail) = match &result {
            Ok((pages, _, _)) => ("ok", format!("{pages} pages")),
            Err(e) => ("ERROR", e.clone()),
        };
        println!("{result}: {path} {}: {detail}", output.as_str());
        rows.push(json!({ "path": path, "output": output.as_str(), "sha256": sha256, "result": result, "detail": detail }));
    }
    let failed = rows.iter().filter(|r| r["result"] != "ok").count();
    let adopted = rows.len() - failed;
    report::write(
        &out.join("report.json"),
        "powerpoint-print",
        header,
        &crate::render::RESULTS,
        rows,
    )?;
    Ok((adopted, failed))
}

/// The `print options` blocks the batch printed: per print, a line `<deck copy>\t<output>`
/// followed by its `name=value` lines, blocks separated by a blank line. The second print of a
/// job repeats the first's block.
fn options_by_job(said: &str) -> Vec<(String, String, Vec<String>)> {
    said.split("\n\n")
        .filter_map(|block| {
            let mut lines = block.lines();
            let (name, kind) = lines.next()?.split_once('\t')?;
            Some((
                name.to_string(),
                kind.to_string(),
                lines.map(str::to_string).collect(),
            ))
        })
        .collect()
}

/// Checks the two prints drew the same pages and lays the first out as `page-N.png` with
/// `print.pdf` and `fonts.txt` beside it. Returns the page count and the paper in points.
fn adopt(dir: &Path, pdfs: &[PathBuf]) -> Result<(usize, [f64; 2]), String> {
    let other = |e: String| e;
    let [first_pdf, second_pdf] = pdfs else {
        return Err(format!("expected two prints, got {}", pdfs.len()));
    };
    let first = rasterize(first_pdf, &dir.join(".raster-1")).map_err(|e| other(e.to_string()))?;
    let second = rasterize(second_pdf, &dir.join(".raster-2")).map_err(|e| other(e.to_string()))?;
    if first.len() != second.len() {
        return Err(other(format!(
            "the two prints have {} and {} pages",
            first.len(),
            second.len()
        )));
    }
    for (page, (a, b)) in first.iter().zip(&second).enumerate() {
        let a_bytes = std::fs::read(a).map_err(|e| other(format!("{}: {e}", a.display())))?;
        let b_bytes = std::fs::read(b).map_err(|e| other(format!("{}: {e}", b.display())))?;
        if a_bytes != b_bytes {
            return Err(other(format!(
                "page {} differs between the two prints, so neither is a reference",
                page + 1
            )));
        }
    }
    for (index, raster) in first.iter().enumerate() {
        let target = dir.join(format!("page-{}.png", index + 1));
        std::fs::rename(raster, &target)
            .map_err(|e| other(format!("{}: {e}", target.display())))?;
    }
    let pdf = dir.join("print.pdf");
    crate::powerpoint::move_file(first_pdf, &pdf)
        .map_err(|e| other(format!("{}: {e}", first_pdf.display())))?;
    let fonts = Command::new("pdffonts")
        .arg(&pdf)
        .output()
        .map_err(|e| other(format!("pdffonts: {e}")))?;
    if !fonts.status.success() {
        return Err(other(format!("pdffonts would not read {}", pdf.display())));
    }
    std::fs::write(dir.join("fonts.txt"), &fonts.stdout)
        .map_err(|e| other(format!("{}: {e}", dir.display())))?;
    let paper = paper_pt(&pdf).map_err(other)?;
    Ok((first.len(), paper))
}

/// The first page's size in points, from `pdfinfo`.
fn paper_pt(pdf: &Path) -> Result<[f64; 2], String> {
    let out = Command::new("pdfinfo")
        .arg(pdf)
        .output()
        .map_err(|e| format!("pdfinfo: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    parse_page_size(&text)
        .ok_or_else(|| format!("pdfinfo named no page size for {}", pdf.display()))
}

/// `Page size: 595.276 x 841.89 pts (A4)` as `[595.276, 841.89]`.
pub fn parse_page_size(pdfinfo: &str) -> Option<[f64; 2]> {
    let line = pdfinfo.lines().find(|l| l.starts_with("Page size:"))?;
    let mut numbers = line["Page size:".len()..]
        .split_whitespace()
        .filter_map(|word| word.parse::<f64>().ok());
    Some([numbers.next()?, numbers.next()?])
}

/// Clears what an earlier run left in the output's folder.
fn clear(dir: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let page = name.starts_with("page-")
            && Path::new(&name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("png"));
        if page || ["print.pdf", "fonts.txt", "reference.json"].contains(&name.as_str()) {
            std::fs::remove_file(entry.path()).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_size_is_read_from_pdfinfo() {
        let text =
            "Pages:           7\nPage size:       595.276 x 841.89 pts (A4)\nPage rot:        0\n";
        assert_eq!(parse_page_size(text), Some([595.276, 841.89]));
        assert_eq!(parse_page_size("Pages: 1\n"), None);
    }
}
