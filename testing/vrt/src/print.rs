//! `--against print`: notes pages and handouts beside the ones PowerPoint printed.
//!
//! PowerPoint's `save as PDF` writes slides only, so its notes pages and handouts come from its
//! print path: `testing/reference print --repo-root testing` lays them out under
//! `powerpoint-print/` beside the manifest, one folder per deck at its path under `testing/`
//! without `.pptx` and one folder per output below it (`notes`, `handouts-N`): `page-N.png`
//! (pdftocairo at 96 dpi), `reference.json` (the deck's SHA-256, the pages, the paper, the print
//! options) and `fonts.txt` (the faces PowerPoint printed with).
//!
//! Each page is drawn in those faces and compared pixel by pixel with PowerPoint's:
//!
//! - a notes page is drawn by `typecore-raster` onto the paper PowerPoint printed on, placed
//!   as PowerPoint places it ([`notes_on_paper`]);
//! - a handout sheet is written by `typecore-pdf` and rasterized by the same `pdftocairo` as
//!   PowerPoint's, so the two sheets differ only by what was placed on them.
//!
//! Each page is held to its line of `print.tsv`: the deck, the output, the page, the most
//! differing and the most strong pixels, and what the pixels are. `--record` measures the pages
//! run and writes their counts, keeping each line's reason; a new page gets an empty reason,
//! which the next check refuses until a person fills it.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};
use typecore_draw::{Affine, DisplayList};
use typecore_font::FontFace;
use typecore_pdf::{Handout, HandoutSlots, Paper, PdfOptions, PdfPage};
use typeslides_render::{RenderOptions, render_notes_page, render_slide};
use std::sync::Arc;

use crate::diff::{Difference, Rgba, difference, read_png};
use crate::powerpoint::{Tolerance, deck_folder};
use crate::powerpoint_fonts::FontIndex;
use crate::raster;

/// The margin PowerPoint keeps round a printed notes page on every edge of the paper, in
/// points: the page is scaled, keeping its proportions, into the paper less this margin and
/// centred. SlideGlance 1 read a 7.5 x 10 in page on A4 at scale 559/540 and origin (18 pt,
/// 47.8 pt) (`probes/notes.pptx` page 1, PowerPoint 16.113); centring gives 48.09 pt, within
/// 0.3 pt of that origin.
pub const NOTES_MARGIN_PT: f64 = 18.0;

/// What a print holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Output {
    Notes,
    Handouts(u8),
}

impl Output {
    /// Reads `notes` or `handouts-N`.
    pub fn parse(name: &str) -> Result<Self, String> {
        if name == "notes" {
            return Ok(Self::Notes);
        }
        name.strip_prefix("handouts-")
            .and_then(|n| n.parse::<u8>().ok())
            .filter(|n| slots(*n).is_some())
            .map(Self::Handouts)
            .ok_or_else(|| format!("`{name}` is not an output; name notes or handouts-N"))
    }

    pub fn name(self) -> String {
        match self {
            Self::Notes => String::from("notes"),
            Self::Handouts(n) => format!("handouts-{n}"),
        }
    }
}

/// The handout layout of `n` slides to a sheet.
fn slots(n: u8) -> Option<HandoutSlots> {
    match n {
        2 => Some(HandoutSlots::Two),
        3 => Some(HandoutSlots::Three),
        4 => Some(HandoutSlots::Four),
        6 => Some(HandoutSlots::Six),
        9 => Some(HandoutSlots::Nine),
        _ => None,
    }
}

/// A line of `print.tsv`: the deck (its path from the repository root), the output and the
/// page.
pub type PageKey = (String, Output, u32);

/// `print.tsv`: one line per page, tab separated: the deck, the output, the page, the most
/// differing pixels, the most strong pixels and the reason. `#` starts a comment. With
/// `record`, an empty reason is allowed.
pub fn read_tolerances(text: &str, record: bool) -> Result<BTreeMap<PageKey, Tolerance>, String> {
    let mut out = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [deck, output, page, differing, strong, reason] = cols[..] else {
            return Err(format!(
                "print.tsv line {}: six columns expected",
                number + 1
            ));
        };
        let bad = |e: &dyn std::fmt::Display| format!("print.tsv line {}: {e}", number + 1);
        if reason.trim().is_empty() && !record {
            return Err(format!(
                "print.tsv line {}: {deck} {output} page {page} has no reason",
                number + 1
            ));
        }
        out.insert(
            (
                deck.to_owned(),
                Output::parse(output).map_err(|e| bad(&e))?,
                page.parse::<u32>().map_err(|e| bad(&e))?,
            ),
            Tolerance {
                differing: differing.parse::<u64>().map_err(|e| bad(&e))?,
                strong: strong.parse::<u64>().map_err(|e| bad(&e))?,
                reason: reason.to_owned(),
            },
        );
    }
    Ok(out)
}

/// `print.tsv` written from `tolerances`.
pub fn write_tolerances(tolerances: &BTreeMap<PageKey, Tolerance>) -> String {
    let mut text = String::from(
        "# Notes pages and handouts against PowerPoint's print (testing/vrt README, 「Notes pages and handouts」).\n# deck\toutput\tpage\tdiffering\tstrong\treason\n",
    );
    for ((deck, output, page), t) in tolerances {
        text.push_str(&format!(
            "{deck}\t{}\t{page}\t{}\t{}\t{}\n",
            output.name(),
            t.differing,
            t.strong,
            t.reason
        ));
    }
    text
}

/// One page's comparison.
pub struct Row {
    pub deck: String,
    pub output: Output,
    pub page: u32,
    pub diff: Difference,
    pub stale: bool,
}

/// Where a notes page `notes` (width, height) lands on `paper`, both in the same unit, as
/// PowerPoint prints it: scaled to fit the paper less [`NOTES_MARGIN_PT`] (given in that unit
/// as `margin`) on every edge, keeping its proportions, and centred. Returns the map from the
/// page's space to the paper's.
pub fn notes_on_paper(notes: (f64, f64), paper: (f64, f64), margin: f64) -> Affine {
    let (nw, nh) = notes;
    let (pw, ph) = paper;
    if nw <= 0.0 || nh <= 0.0 {
        return Affine::IDENTITY;
    }
    let scale = ((pw - 2.0 * margin) / nw).min((ph - 2.0 * margin) / nh);
    let (w, h) = (nw * scale, nh * scale);
    Affine::new([scale, 0.0, 0.0, scale, (pw - w) / 2.0, (ph - h) / 2.0])
}

/// `list` drawn through `transform` onto a white sheet of `width` by `height` pixels.
fn on_white_sheet(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    transform: Affine,
    width: u32,
    height: u32,
) -> Result<Rgba, Box<dyn Error>> {
    let raster =
        typecore_raster::render_items(list, faces, &list.items, transform, width, height)?;
    Ok(raster::over_white(&raster))
}

/// The pixels per point the references are drawn at: 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// Compares every page of one deck's output; `out` receives our pages and the difference
/// images.
pub fn run_output(
    deck: &str,
    output: Output,
    references: &Path,
    fonts: &FontIndex,
    root: &Path,
    out: &Path,
) -> Result<Vec<Row>, Box<dyn Error>> {
    let dir = references.join(deck_folder(deck)).join(output.name());
    let record_path = dir.join("reference.json");
    let record: serde_json::Value = serde_json::from_slice(
        &fs::read(&record_path).map_err(|e| format!("{}: {e}", record_path.display()))?,
    )?;
    if record["status"] != "ok" {
        return Err(format!("{}: the print failed: {}", dir.display(), record["reason"]).into());
    }
    let bytes = fs::read(root.join(deck))?;
    let stale = record["deck_sha256"].as_str() != Some(&hex(&Sha256::digest(&bytes)));
    let pages = record["pages"]
        .as_u64()
        .ok_or("reference.json names no page count")?;
    let paper_pt = record["paper_pt"]
        .as_array()
        .and_then(|a| Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?)))
        .ok_or("reference.json names no paper")?;
    let package = typeslides_pptx::read(&bytes)?;
    let model = typeslides_pptx::disassemble(&package)?.deck;
    let faces = fonts.faces_of(&dir.join("fonts.txt"))?;
    let options = RenderOptions {
        text: Some(fonts.text_fonts(&faces)),
        ..RenderOptions::default()
    };
    let case_out = out.join(deck_folder(deck)).join(output.name());
    fs::create_dir_all(&case_out)?;
    let ours: Vec<PathBuf> = match output {
        Output::Notes => {
            let mut drawn = Vec::new();
            for index in 0..model.slides.len() {
                let rendered = render_notes_page(&model, index, &options)?;
                let page = rendered
                    .first()
                    .ok_or_else(|| format!("{deck}: slide {} drew no notes page", index + 1))?;
                let reference = read_png(&dir.join(format!("page-{}.png", index + 1)))?;
                let bounds = page.list.bounds();
                // The list is in px at 96 dpi; the paper is placed in the same unit.
                let transform = notes_on_paper(
                    (bounds.width, bounds.height),
                    (paper_pt.0 * PX_PER_PT, paper_pt.1 * PX_PER_PT),
                    NOTES_MARGIN_PT * PX_PER_PT,
                );
                let image = on_white_sheet(
                    &page.list,
                    page.faces.as_slice(),
                    transform,
                    reference.width,
                    reference.height,
                )?;
                let path = case_out.join(format!("page-{}.raster.png", index + 1));
                raster::write_png(&image, &path)?;
                drawn.push(path);
            }
            drawn
        }
        Output::Handouts(n) => {
            let per_page = slots(n).ok_or("no such handout layout")?;
            let paper = if (paper_pt.0.min(paper_pt.1) - 612.0).abs() < 1.0 {
                Paper::Letter
            } else {
                Paper::A4
            };
            let rendered = (0..model.slides.len())
                .map(|index| render_slide(&model, index, &options))
                .collect::<Result<Vec<_>, _>>()?;
            let slides: Vec<PdfPage<'_>> = rendered
                .iter()
                .map(|r| PdfPage::new(&r.list, r.faces.as_slice()))
                .collect();
            let pdf = typecore_pdf::export(
                &slides,
                &PdfOptions {
                    handout: Some(Handout { per_page, paper }),
                    ..PdfOptions::default()
                },
            )?;
            let pdf_path = case_out.join("handout.pdf");
            fs::write(&pdf_path, &pdf.pdf)?;
            rasterize(&pdf_path, &case_out.join("page"))?
        }
    };
    if ours.len() as u64 != pages {
        return Err(format!(
            "{deck} {}: PowerPoint printed {pages} pages, ours are {}",
            output.name(),
            ours.len()
        )
        .into());
    }
    let mut rows = Vec::new();
    for (index, path) in ours.iter().enumerate() {
        let page = u32::try_from(index + 1)?;
        let reference = read_png(&dir.join(format!("page-{page}.png")))?;
        let image = read_png(path)?;
        if (reference.width, reference.height) == (image.width, image.height) {
            raster::write_png(
                &crate::powerpoint::difference_image(&reference, &image),
                &case_out.join(format!("page-{page}.diff.png")),
            )?;
        }
        rows.push(Row {
            deck: deck.to_owned(),
            output,
            page,
            diff: difference(&reference, &image),
            stale,
        });
    }
    Ok(rows)
}

/// `pdf` through `pdftocairo -r 96 -png` as `<prefix>-N.png`, in page order.
fn rasterize(pdf: &Path, prefix: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let status = Command::new("pdftocairo")
        .args(["-r", "96", "-png"])
        .arg(pdf)
        .arg(prefix)
        .status()
        .map_err(|e| format!("pdftocairo: {e}"))?;
    if !status.success() {
        return Err(format!("pdftocairo would not read {}", pdf.display()).into());
    }
    let dir = prefix.parent().ok_or("no folder")?;
    let stem = prefix
        .file_name()
        .ok_or("no name")?
        .to_string_lossy()
        .into_owned();
    // pdftocairo pads the page number to the width of the page count.
    let mut pages: Vec<(u32, PathBuf)> = fs::read_dir(dir)?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let number = name
                .strip_prefix(&format!("{stem}-"))?
                .strip_suffix(".png")?
                .parse::<u32>()
                .ok()?;
            Some((number, entry.path()))
        })
        .collect();
    pages.sort();
    Ok(pages.into_iter().map(|(_, p)| p).collect())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 7.5 by 10 in notes page on A4 lands where PowerPoint printed SlideGlance 1's
    /// `probes/notes.pptx`: 18 pt in from the left, scaled by 559/540.
    #[test]
    fn a_notes_page_is_fitted_into_the_paper_less_its_margin() {
        let [a, _, _, d, e, f] =
            notes_on_paper((540.0, 720.0), (595.2756, 841.8898), NOTES_MARGIN_PT).matrix();
        assert!((a - 559.2756 / 540.0).abs() < 1e-9, "{a}");
        assert!((d - a).abs() < 1e-12);
        assert!((e - 18.0).abs() < 1e-9, "{e}");
        assert!((f - (841.8898 - 720.0 * a) / 2.0).abs() < 1e-9, "{f}");
    }

    #[test]
    fn print_tsv_reads_back_what_it_writes() {
        let text =
            "deck.pptx\tnotes\t1\t10\t2\ttext antialiasing\ndeck.pptx\thandouts-6\t1\t0\t0\tsame\n";
        let read = read_tolerances(text, false).expect("read");
        assert_eq!(read.len(), 2);
        let again = read_tolerances(&write_tolerances(&read), false).expect("again");
        assert_eq!(read, again);
        assert!(read_tolerances("deck.pptx\tnotes\t1\t0\t0\t\n", false).is_err());
        assert!(read_tolerances("deck.pptx\tnotes\t1\t0\t0\t\n", true).is_ok());
        assert!(read_tolerances("deck.pptx\thandouts-5\t1\t0\t0\tx\n", false).is_err());
    }
}
