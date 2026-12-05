//! `--against svg`: the `typecore-svg` backend checked against
//! `typecore-raster`. Each slide of a `powerpoint` case, and each page of
//! the notes of a slide that has notes (`render_notes_text`), is drawn once
//! into a display list; the list is written by `typecore-svg` and
//! rasterized by `rsvg-convert`, and drawn by `typecore-raster` onto
//! white, and the two renders are compared pixel by pixel.
//!
//! Two rasterizers anti-alias every edge apart, so a page is held to the
//! counts measured on it, in `svg.tsv` beside the manifest: a header
//! `# rasterizer: <rsvg-convert's version line>`, then one line per page,
//! tab separated, the case, the key (the slide key of the deck's slide
//! list, with `#notes-<page>` for a notes page), the most differing pixels,
//! the most strong pixels and the reason the two renders differ that much.
//! Another `rsvg-convert` stops the run, a line without a reason stops it,
//! every page drawn needs a line and every line of a case run a page;
//! `--record` measures the counts of the cases run and keeps each line's
//! reason, leaving the reason of a page it has not seen empty for a person
//! to fill.
//!
//! Text is drawn in the faces PowerPoint drew the deck with (the
//! references' `fonts.txt`), as in the PowerPoint mode, and `typecore-svg`
//! writes it as outlines, so both renders draw the same glyphs.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use typeslides_render::{
    NotesTextOptions, RenderOptions, Rendered, render_notes_text, render_slide, slide_fragment,
};

use crate::cases::Case;
use crate::diff::{Difference, difference, read_png};
use crate::powerpoint::{Tolerance, deck_folder, difference_image, parse_slide_list};
use crate::powerpoint_fonts::FontIndex;
use crate::{raster, svg};

/// The most pixels and the most strong pixels a page may differ in, and why,
/// by case and key.
pub type Tolerances = BTreeMap<(String, String), Tolerance>;

/// The header line naming the rasterizer the counts were measured with.
const RASTERIZER: &str = "# rasterizer: ";

/// The rasterizer `svg.tsv` was measured with and its lines. A line's reason
/// is read as written, empty included: [`require_reasons`] refuses it.
pub fn parse_tolerances(text: &str) -> Result<(Option<String>, Tolerances), String> {
    let mut rasterizer = None;
    let mut out = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if let Some(version) = line.strip_prefix(RASTERIZER) {
            rasterizer = Some(version.to_owned());
            continue;
        }
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [case, key, differing, strong, reason] = cols[..] else {
            return Err(format!(
                "svg.tsv line {}: five tab-separated columns expected, {} found",
                number + 1,
                cols.len()
            ));
        };
        let count = |what: &str, value: &str| {
            value
                .parse::<u64>()
                .map_err(|e| format!("svg.tsv line {}: {what}: {e}", number + 1))
        };
        let tolerance = Tolerance {
            differing: count("differing", differing)?,
            strong: count("strong", strong)?,
            reason: reason.to_owned(),
        };
        if out
            .insert((case.to_owned(), key.to_owned()), tolerance)
            .is_some()
        {
            return Err(format!(
                "svg.tsv line {}: {case} {key} listed twice",
                number + 1
            ));
        }
    }
    Ok((rasterizer, out))
}

/// `tolerances` written as `svg.tsv`, measured with `rasterizer`.
pub fn write_tolerances(rasterizer: &str, tolerances: &Tolerances) -> String {
    let mut out = format!("{RASTERIZER}{rasterizer}\n# case\tkey\tdiffering\tstrong\treason\n");
    for ((case, key), tolerance) in tolerances {
        let Tolerance {
            differing,
            strong,
            reason,
        } = tolerance;
        out.push_str(&format!("{case}\t{key}\t{differing}\t{strong}\t{reason}\n"));
    }
    out
}

/// Refuses `tolerances` when a page's reason is empty or blank: a count a
/// page is held to says why the two rasterizers differ that much there.
pub fn require_reasons(tolerances: &Tolerances) -> Result<(), String> {
    let missing: Vec<String> = tolerances
        .iter()
        .filter(|(_, tolerance)| tolerance.reason.trim().is_empty())
        .map(|((case, key), _)| format!("{case} {key}"))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    const SHOWN: usize = 8;
    let more = missing.len().saturating_sub(SHOWN);
    let mut named = missing[..missing.len().min(SHOWN)].join(", ");
    if more > 0 {
        named.push_str(&format!(" and {more} more"));
    }
    Err(format!(
        "svg.tsv: {} line(s) have no reason in the fifth column: {named}",
        missing.len()
    ))
}

/// `svg.tsv`'s text read for a run: the rasterizer it names and its lines.
/// A run that checks (not `record`) refuses a line without a reason before
/// any page is drawn; a recording run reads them, since it is the one that
/// leaves a new page's reason empty.
pub fn read_tolerances(text: &str, record: bool) -> Result<(Option<String>, Tolerances), String> {
    let (rasterizer, tolerances) = parse_tolerances(text)?;
    if !record {
        require_reasons(&tolerances)?;
    }
    Ok((rasterizer, tolerances))
}

/// One page compared.
pub struct Row {
    pub case: String,
    pub key: String,
    pub diff: Difference,
}

/// `rendered` through both backends, its renders written into `dir` as
/// `<stem>.svg`, `<stem>.svg.png` and `<stem>.raster.png` (and
/// `<stem>.diff.png` where they differ), compared.
fn both(rendered: &Rendered, dir: &Path, stem: &str) -> Result<Difference, Box<dyn Error>> {
    let document =
        typecore_svg::write_svg(&rendered.list, rendered.faces.as_slice(), &slide_fragment)?;
    let svg_path = dir.join(format!("{stem}.svg"));
    let svg_png = dir.join(format!("{stem}.svg.png"));
    fs::write(&svg_path, document)?;
    svg::rasterize(&svg_path, &svg_png)?;
    let through_svg = read_png(&svg_png)?;
    let drawn = raster::on_white(&rendered.list, rendered.faces.as_slice())?;
    raster::write_png(&drawn, &dir.join(format!("{stem}.raster.png")))?;
    let diff = difference(&through_svg, &drawn);
    if diff.pixels > 0 && (drawn.width, drawn.height) == (through_svg.width, through_svg.height) {
        raster::write_png(
            &difference_image(&through_svg, &drawn),
            &dir.join(format!("{stem}.diff.png")),
        )?;
    }
    Ok(diff)
}

/// Every slide of `case` and every notes page of its slides with notes,
/// drawn through both backends and compared.
pub fn run_case(
    case: &Case,
    fonts: &FontIndex,
    references: &Path,
    root: &Path,
    out: &Path,
) -> Result<Vec<Row>, Box<dyn Error>> {
    let deck_path = root.join(&case.deck);
    let list_path = deck_path
        .parent()
        .ok_or_else(|| format!("{}: deck path without a folder", case.name))?
        .join("slides.tsv");
    let keys: BTreeMap<u32, String> = parse_slide_list(
        &fs::read_to_string(&list_path).map_err(|e| format!("{}: {e}", list_path.display()))?,
    )?
    .into_iter()
    .map(|(key, slide)| (slide, key))
    .collect();
    let deck =
        typeslides_pptx::disassemble(&typeslides_pptx::read(&fs::read(&deck_path)?)?)?.deck;
    let faces = fonts.faces_of(&references.join(deck_folder(&case.deck)).join("fonts.txt"))?;
    let options = RenderOptions {
        text: Some(fonts.text_fonts(&faces)),
        ..RenderOptions::default()
    };
    let case_out = out.join(&case.name);
    fs::create_dir_all(&case_out)?;
    let mut rows = Vec::new();
    for (index, slide) in deck.slides.iter().enumerate() {
        let number = u32::try_from(index + 1)?;
        if !case.slides.is_empty() && !case.slides.contains(&number) {
            continue;
        }
        let key = keys
            .get(&number)
            .ok_or_else(|| format!("{}: slide {number} is not in the slide list", case.name))?;
        let rendered = render_slide(&deck, index, &options)?;
        rows.push(Row {
            case: case.name.clone(),
            key: key.clone(),
            diff: both(&rendered, &case_out, &format!("slide-{number}"))?,
        });
        if slide.notes.is_none() {
            continue;
        }
        let pages = render_notes_text(&deck, index, &NotesTextOptions::default(), &options)?;
        for (page, rendered) in pages.iter().enumerate() {
            let page = page + 1;
            rows.push(Row {
                case: case.name.clone(),
                key: format!("{key}#notes-{page}"),
                diff: both(rendered, &case_out, &format!("notes-{number}-{page}"))?,
            });
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tolerances_name_their_rasterizer_and_read_back_as_written() {
        let mut tolerances = Tolerances::new();
        tolerances.insert(("deck".into(), "text/a".into()), tolerance(120, 3, "edges"));
        tolerances.insert(
            ("deck".into(), "text/a#notes-1".into()),
            tolerance(40, 0, "glyph edges"),
        );
        let text = write_tolerances("rsvg-convert version 2.61.3", &tolerances);
        let (rasterizer, read) = parse_tolerances(&text).expect("tolerances");
        assert_eq!(rasterizer.as_deref(), Some("rsvg-convert version 2.61.3"));
        assert_eq!(read, tolerances);
    }

    fn tolerance(differing: u64, strong: u64, reason: &str) -> Tolerance {
        Tolerance {
            differing,
            strong,
            reason: reason.to_owned(),
        }
    }

    #[test]
    fn a_short_line_or_a_page_listed_twice_is_refused() {
        assert!(parse_tolerances("deck\ttext/a\t1\t1\n").is_err());
        assert!(parse_tolerances("deck\ttext/a\t1\t1\tr\ndeck\ttext/a\t2\t2\tr\n").is_err());
        assert!(parse_tolerances("deck\ttext/a\tmany\t1\tr\n").is_err());
    }

    #[test]
    fn a_page_without_a_reason_is_refused_by_a_run_that_checks() {
        let header = "# rasterizer: rsvg-convert version 2.61.3\n";
        let filled = format!("{header}deck\ttext/a\t1\t1\tedges\n");
        assert!(read_tolerances(&filled, false).is_ok());
        for blank in ["", "  "] {
            let text = format!("{filled}deck\ttext/b\t1\t1\t{blank}\n");
            let refused = read_tolerances(&text, false).expect_err("a line without a reason");
            assert!(refused.contains("deck text/b"), "{refused}");
        }
    }

    #[test]
    fn a_recording_run_reads_a_page_without_a_reason() {
        let text = "# rasterizer: rsvg-convert version 2.61.3\ndeck\ttext/a\t1\t1\t\n";
        let (_, read) = read_tolerances(text, true).expect("recording reads it");
        assert_eq!(read.len(), 1);
        assert!(require_reasons(&read).is_err());
    }

    #[test]
    fn the_committed_svg_tsv_gives_every_page_a_reason() {
        let text = include_str!("../svg.tsv");
        let (rasterizer, read) = read_tolerances(text, false).expect("svg.tsv");
        assert!(rasterizer.is_some());
        assert!(!read.is_empty());
    }
}
