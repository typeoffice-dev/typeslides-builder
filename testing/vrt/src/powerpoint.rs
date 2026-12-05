//! `--against powerpoint`: each case drawn by `typecore-raster` beside
//! PowerPoint's own render of the deck, and compared pixel by pixel.
//!
//! The references live under `powerpoint/` beside the manifest, one folder
//! per deck at its path under `testing/` without `.pptx`, as
//! `testing/reference render --repo-root testing` lays them out:
//! `slide-N.png`, `reference.json` (the deck's SHA-256, the pages) and
//! `fonts.txt` (what `pdffonts` printed for the PDF the pages were drawn
//! from). `powerpoint/report.json` records the PowerPoint build and the
//! rasterizer; `powerpoint/noise.tsv` the difference between two sessions'
//! renders of each slide. The tolerance of each case is in
//! `powerpoint.tsv`, or, for a case whose line there says `slides`, each
//! slide's in `powerpoint-slides.tsv`, keyed by the slide key the deck's
//! slide list (`slides.tsv` in the deck's folder) gives it, so a slide
//! moving to another position keeps its tolerance.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};
use typeslides_render::{RenderOptions, render_slide};

use crate::cases::Case;
use crate::diff::{Difference, Rgba, STRONG, difference, read_png};
use crate::powerpoint_fonts::FontIndex;
use crate::raster;

/// A slide's tolerance against PowerPoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tolerance {
    /// The most pixels a slide may differ in.
    pub differing: u64,
    /// The most pixels a slide may differ in by more than [`STRONG`].
    pub strong: u64,
    /// What the differing pixels are.
    pub reason: String,
}

/// How a case of `powerpoint.tsv` is compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseTolerance {
    /// Every slide under one tolerance.
    Whole(Tolerance),
    /// Each slide under its own line of `powerpoint-slides.tsv`; what the
    /// case is.
    PerSlide(String),
}

/// The tolerances of `powerpoint.tsv`, by case: one line per case, tab
/// separated, the case, `compare` or `slides`, the most differing
/// pixels, the most strong pixels and the reason; a `slides` line writes
/// `-` for both counts. A line starting with `#` is a comment.
pub fn parse_tolerances(text: &str) -> Result<BTreeMap<String, CaseTolerance>, String> {
    let mut out = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [case, status, differing, strong, reason] = cols[..] else {
            return Err(format!(
                "line {}: five tab-separated columns expected, {} found",
                number + 1,
                cols.len()
            ));
        };
        if reason.trim().is_empty() {
            return Err(format!("line {}: case {case} has no reason", number + 1));
        }
        let count = |what: &str, value: &str| {
            value
                .parse::<u64>()
                .map_err(|e| format!("line {}: {what}: {e}", number + 1))
        };
        let tolerance = match status {
            "compare" => CaseTolerance::Whole(Tolerance {
                differing: count("differing", differing)?,
                strong: count("strong", strong)?,
                reason: reason.to_owned(),
            }),
            "slides" if (differing, strong) == ("-", "-") => {
                CaseTolerance::PerSlide(reason.to_owned())
            }
            "slides" => {
                return Err(format!(
                    "line {}: a slides line writes - for both counts",
                    number + 1
                ));
            }
            other => {
                return Err(format!(
                    "line {}: status {other:?} is neither compare nor slides",
                    number + 1
                ));
            }
        };
        if out.insert(case.to_owned(), tolerance).is_some() {
            return Err(format!("line {}: case {case} listed twice", number + 1));
        }
    }
    Ok(out)
}

/// The per-slide tolerances of `powerpoint-slides.tsv`, by case and slide
/// key: one line per slide, tab separated, the case, the slide key, the
/// most differing pixels, the most strong pixels and the reason; a line
/// starting with `#` is a comment.
pub fn parse_slide_tolerances(
    text: &str,
) -> Result<BTreeMap<String, BTreeMap<String, Tolerance>>, String> {
    let mut out: BTreeMap<String, BTreeMap<String, Tolerance>> = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [case, key, differing, strong, reason] = cols[..] else {
            return Err(format!(
                "slide tolerance line {}: five tab-separated columns expected, {} found",
                number + 1,
                cols.len()
            ));
        };
        if reason.trim().is_empty() {
            return Err(format!(
                "slide tolerance line {}: {case} {key} has no reason",
                number + 1
            ));
        }
        let count = |what: &str, value: &str| {
            value
                .parse::<u64>()
                .map_err(|e| format!("slide tolerance line {}: {what}: {e}", number + 1))
        };
        let tolerance = Tolerance {
            differing: count("differing", differing)?,
            strong: count("strong", strong)?,
            reason: reason.to_owned(),
        };
        if out
            .entry(case.to_owned())
            .or_default()
            .insert(key.to_owned(), tolerance)
            .is_some()
        {
            return Err(format!(
                "slide tolerance line {}: {case} {key} listed twice",
                number + 1
            ));
        }
    }
    Ok(out)
}

/// A deck's slide list: `slides.tsv` in its folder, a header line
/// `section\tkey\tslide` and one line per slide, as `(key, slide number)`.
pub fn parse_slide_list(text: &str) -> Result<Vec<(String, u32)>, String> {
    let mut out = Vec::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || (number == 0 && line == "section\tkey\tslide") {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [_, key, slide] = cols[..] else {
            return Err(format!(
                "slide list line {}: three tab-separated columns expected, {} found",
                number + 1,
                cols.len()
            ));
        };
        let slide = slide
            .parse::<u32>()
            .map_err(|e| format!("slide list line {}: slide: {e}", number + 1))?;
        out.push((key.to_owned(), slide));
    }
    Ok(out)
}

/// The tolerance of each slide of `case` by slide number, from its lines
/// of `powerpoint-slides.tsv` and its deck's slide list: every slide the
/// list names needs a line, and every line a slide the list names.
pub fn by_slide(
    case: &str,
    list: &[(String, u32)],
    lines: Option<&BTreeMap<String, Tolerance>>,
) -> Result<BTreeMap<u32, (String, Tolerance)>, String> {
    let empty = BTreeMap::new();
    let lines = lines.unwrap_or(&empty);
    let mut out = BTreeMap::new();
    for (key, slide) in list {
        let tolerance = lines.get(key).ok_or_else(|| {
            format!("{case}: slide {slide} ({key}) has no line in powerpoint-slides.tsv")
        })?;
        out.insert(*slide, (key.clone(), tolerance.clone()));
    }
    if let Some(key) = lines.keys().find(|k| !list.iter().any(|(l, _)| l == *k)) {
        return Err(format!(
            "{case}: powerpoint-slides.tsv names {key}, which the deck's slide list does not"
        ));
    }
    Ok(out)
}

/// The tolerances a case's slides are held to.
pub enum SlideTolerances<'a> {
    /// The case's one tolerance.
    Whole(&'a Tolerance),
    /// Each slide's, by slide number, with its key.
    ByNumber(BTreeMap<u32, (String, Tolerance)>),
}

/// For each deck folder and slide, the pixels two sessions' renders differ
/// in and the largest channel difference.
pub type Noise = BTreeMap<(String, u32), (u64, u8)>;

/// The noise of `noise.tsv`.
pub fn parse_noise(text: &str) -> Result<Noise, String> {
    let mut out = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [deck, slide, pixels, max_delta] = cols[..] else {
            return Err(format!("noise line {}: four columns expected", number + 1));
        };
        let bad = |e: &dyn std::fmt::Display| format!("noise line {}: {e}", number + 1);
        out.insert(
            (deck.to_owned(), slide.parse::<u32>().map_err(|e| bad(&e))?),
            (
                pixels.parse::<u64>().map_err(|e| bad(&e))?,
                max_delta.parse::<u8>().map_err(|e| bad(&e))?,
            ),
        );
    }
    Ok(out)
}

/// The deck folder of `deck` under the references: its path under
/// `testing/` without `.pptx`.
pub fn deck_folder(deck: &str) -> String {
    let under = deck.strip_prefix("testing/").unwrap_or(deck);
    under.strip_suffix(".pptx").unwrap_or(under).to_owned()
}

/// The references and what they were made with.
pub struct References {
    pub root: PathBuf,
    /// The PowerPoint build that drew them.
    pub build: String,
    pub rasterizer: String,
    noise: Noise,
}

/// The value at `keys` in a JSON object, as text.
fn json_text(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .try_fold(value, |v, k| v.get(k))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// The installed `pdftocairo`'s version line, as `testing/reference` records
/// it (`pdftocairo version 26.08.0`).
fn installed_rasterizer() -> Result<String, Box<dyn Error>> {
    let output = Command::new("pdftocairo")
        .arg("-v")
        .output()
        .map_err(|e| format!("pdftocairo: {e}"))?;
    let text = String::from_utf8_lossy(&output.stderr).into_owned()
        + &String::from_utf8_lossy(&output.stdout);
    text.lines()
        .map(str::trim)
        .find(|line| line.starts_with("pdftocairo version"))
        .map(ToOwned::to_owned)
        .ok_or_else(|| "pdftocairo -v printed no version".into())
}

/// The installed PowerPoint's build, from `testing/powerpoint-open/report.py
/// header`, which reads its `Info.plist`.
pub fn installed_build(root: &Path) -> Result<String, Box<dyn Error>> {
    let script = root.join("testing/powerpoint-open/report.py");
    let output = Command::new("python3")
        .arg("-I")
        .arg(&script)
        .arg("header")
        .output()
        .map_err(|e| format!("python3: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "report.py header: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    let header: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    json_text(&header, &["powerpoint", "build"])
        .ok_or_else(|| "report.py header names no PowerPoint build".into())
}

impl References {
    /// Reads `root/report.json` and `root/noise.tsv`, and refuses
    /// references a PowerPoint other than the installed one drew.
    pub fn load(root: &Path, repo: &Path) -> Result<Self, Box<dyn Error>> {
        let report: serde_json::Value = serde_json::from_slice(
            &fs::read(root.join("report.json"))
                .map_err(|e| format!("{}: {e}", root.join("report.json").display()))?,
        )?;
        let build = json_text(&report, &["powerpoint", "build"])
            .ok_or("the references' report.json names no PowerPoint build")?;
        let rasterizer = json_text(&report, &["rasterizer_version"])
            .ok_or("the references' report.json names no rasterizer version")?;
        let installed = installed_build(repo)?;
        if installed != build {
            return Err(format!(
                "stale references: PowerPoint {build} drew them, the installed one is {installed}; \
                 regenerate them (testing/vrt/README.md)"
            )
            .into());
        }
        let raster = installed_rasterizer()?;
        if raster != rasterizer {
            return Err(format!(
                "stale references: {rasterizer} drew their pixels, the installed one is {raster}; \
                 regenerate them (testing/vrt/README.md)"
            )
            .into());
        }
        let noise = parse_noise(
            &fs::read_to_string(root.join("noise.tsv"))
                .map_err(|e| format!("{}: {e}", root.join("noise.tsv").display()))?,
        )?;
        Ok(Self {
            root: root.to_owned(),
            build,
            rasterizer,
            noise,
        })
    }
}

/// One slide compared with PowerPoint's render.
pub struct Row {
    pub case: String,
    pub slide: u32,
    /// The slide key, for a case with a tolerance per slide.
    pub key: Option<String>,
    pub diff: Difference,
    /// Two sessions' renders of the slide: pixels and largest delta.
    pub noise: (u64, u8),
    pub tolerance: Tolerance,
    /// Whether the reference was drawn from the deck as it is now.
    pub stale: bool,
    pub not_drawn: Vec<String>,
    pub approximated: Vec<String>,
    /// PostScript names PowerPoint drew with that no font folder holds, or
    /// that a folder holds as a file the system has not registered.
    pub missing_faces: Vec<String>,
    /// The names of the files the faces PowerPoint drew with were read from.
    pub face_files: Vec<String>,
}

impl Row {
    /// Within tolerance, drawn from the deck as it is now, and in faces every
    /// one of which a font folder holds: a face gone from the folders is drawn
    /// through the substitution chain instead and can pass unseen.
    pub fn passes(&self) -> bool {
        !self.stale
            && self.missing_faces.is_empty()
            && self.diff.pixels <= self.tolerance.differing
            && self.diff.strong <= self.tolerance.strong
    }
}

/// The SHA-256 of `bytes` in lower-case hex.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `reference` with every pixel `ours` differs from marked: unchanged
/// pixels faded towards white, a difference up to [`STRONG`] orange, a
/// larger one red.
pub fn difference_image(reference: &Rgba, ours: &Rgba) -> Rgba {
    let pixels = reference
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(ours.pixels.as_chunks::<4>().0)
        .flat_map(|(a, b)| {
            let delta = a
                .iter()
                .zip(b)
                .map(|(x, y)| x.abs_diff(*y))
                .max()
                .unwrap_or(0);
            if delta > STRONG {
                [220, 0, 0, 255]
            } else if delta > 0 {
                [255, 150, 0, 255]
            } else {
                let fade = |c: u8| u8::try_from((u16::from(c) + 3 * 255) / 4).unwrap_or(u8::MAX);
                [fade(a[0]), fade(a[1]), fade(a[2]), 255]
            }
        })
        .collect();
    Rgba {
        width: reference.width,
        height: reference.height,
        pixels,
    }
}

/// What a run writes beside each slide's render on demand.
#[derive(Debug, Clone, Copy, Default)]
pub struct Extras {
    /// A difference image, `slide-N.diff.png`.
    pub diff_images: bool,
    /// The slide through `typecore-pdf`, `slide-N.pdf`, for reading its
    /// text and shapes beside PowerPoint's PDF.
    pub pdf: bool,
}

/// Every slide PowerPoint drew of `case`, drawn and compared.
pub fn run_case(
    case: &Case,
    tolerances: &SlideTolerances<'_>,
    references: &References,
    fonts: &FontIndex,
    root: &Path,
    out: &Path,
    extras: Extras,
) -> Result<Vec<Row>, Box<dyn Error>> {
    let folder = deck_folder(&case.deck);
    let dir = references.root.join(&folder);
    let bytes = fs::read(root.join(&case.deck))?;
    let record: serde_json::Value = serde_json::from_slice(
        &fs::read(dir.join("reference.json"))
            .map_err(|e| format!("{}: {e}", dir.join("reference.json").display()))?,
    )?;
    let stale = json_text(&record, &["deck_sha256"]).as_deref() != Some(&sha256_hex(&bytes));
    let pages: Vec<u32> = record
        .get("pages")
        .and_then(serde_json::Value::as_array)
        .map(|pages| {
            pages
                .iter()
                .filter_map(serde_json::Value::as_u64)
                .filter_map(|p| u32::try_from(p).ok())
                .collect()
        })
        .unwrap_or_default();
    let slides: Vec<u32> = if case.slides.is_empty() {
        pages
    } else {
        case.slides
            .iter()
            .copied()
            .filter(|s| pages.contains(s))
            .collect()
    };
    if let SlideTolerances::ByNumber(listed) = tolerances
        && let Some((slide, (key, _))) = listed.iter().find(|(s, _)| !slides.contains(s))
    {
        return Err(format!(
            "{}: slide {slide} ({key}) has no PowerPoint render",
            case.name
        )
        .into());
    }
    let package = typeslides_pptx::read(&bytes)?;
    let deck = typeslides_pptx::disassemble(&package)?.deck;
    let faces = fonts.faces_of(&dir.join("fonts.txt"))?;
    let options = RenderOptions {
        text: Some(fonts.text_fonts(&faces)),
        ..RenderOptions::default()
    };
    let case_out = out.join(&case.name);
    fs::create_dir_all(&case_out)?;
    let mut rows = Vec::new();
    for slide in slides {
        let index = usize::try_from(slide)?.checked_sub(1).ok_or("slide 0")?;
        let rendered = render_slide(&deck, index, &options)?;
        let ours = raster::on_white(&rendered.list, rendered.faces.as_slice())?;
        let reference = read_png(&dir.join(format!("slide-{slide}.png")))?;
        raster::write_png(&ours, &case_out.join(format!("slide-{slide}.raster.png")))?;
        if extras.pdf {
            let page = typecore_pdf::PdfPage::new(&rendered.list, rendered.faces.as_slice());
            let pdf = typecore_pdf::export(&[page], &typecore_pdf::PdfOptions::default())?;
            fs::write(case_out.join(format!("slide-{slide}.pdf")), pdf.pdf)?;
        }
        if extras.diff_images && (reference.width, reference.height) == (ours.width, ours.height) {
            raster::write_png(
                &difference_image(&reference, &ours),
                &case_out.join(format!("slide-{slide}.diff.png")),
            )?;
        }
        let reasons = |whats: &mut dyn Iterator<Item = &'static str>| {
            let mut out: Vec<String> = whats.map(str::to_owned).collect();
            out.sort();
            out.dedup();
            out
        };
        let (key, tolerance) = match tolerances {
            SlideTolerances::Whole(tolerance) => (None, (*tolerance).clone()),
            SlideTolerances::ByNumber(listed) => {
                let (key, tolerance) = listed.get(&slide).ok_or_else(|| {
                    format!(
                        "{}: slide {slide} is in no line of the slide list",
                        case.name
                    )
                })?;
                (Some(key.clone()), tolerance.clone())
            }
        };
        rows.push(Row {
            case: case.name.clone(),
            slide,
            key,
            diff: difference(&reference, &ours),
            noise: references
                .noise
                .get(&(folder.clone(), slide))
                .copied()
                .unwrap_or((0, 0)),
            tolerance,
            stale,
            not_drawn: reasons(&mut rendered.not_drawn.iter().map(|n| n.what)),
            approximated: reasons(&mut rendered.approximated.iter().map(|n| n.what)),
            missing_faces: faces
                .missing
                .iter()
                .cloned()
                .chain(
                    faces
                        .unregistered
                        .iter()
                        .map(|name| format!("{name} (not registered)")),
                )
                .collect(),
            face_files: faces
                .files
                .iter()
                .filter_map(|f| f.file_name())
                .map(|f| f.to_string_lossy().into_owned())
                .collect(),
        });
    }
    Ok(rows)
}

/// Every deck folder under `root` holding a `reference.json`, as its path
/// under `root` with `/` between the parts.
fn deck_folders(root: &Path, under: &Path, out: &mut Vec<String>) -> Result<(), Box<dyn Error>> {
    let mut entries: Vec<PathBuf> = fs::read_dir(root.join(under))?
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            let name = path.file_name().ok_or("folder without a name")?;
            deck_folders(root, &under.join(name), out)?;
        } else if path.file_name().is_some_and(|n| n == "reference.json") {
            let parts: Vec<String> = under
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            out.push(parts.join("/"));
        }
    }
    Ok(())
}

/// The noise lines for the decks a second session rendered under
/// `second`, against the references under `first`: per slide, the pixels
/// the two differ in and the largest channel difference. Every deck of
/// the second session needs its reference, and every slide of a reference
/// a second render.
pub fn noise_between(first: &Path, second: &Path) -> Result<String, Box<dyn Error>> {
    let mut folders = Vec::new();
    deck_folders(second, Path::new(""), &mut folders)?;
    if folders.is_empty() {
        return Err(format!("{}: no deck rendered", second.display()).into());
    }
    let mut out = String::new();
    for folder in folders {
        if !first.join(&folder).join("reference.json").exists() {
            return Err(
                format!("{folder}: the second session rendered a deck with no reference").into(),
            );
        }
        let mut slides: Vec<u32> = fs::read_dir(first.join(&folder))?
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.strip_prefix("slide-")
                    .and_then(|r| r.strip_suffix(".png"))
                    .and_then(|n| n.parse().ok())
            })
            .collect();
        slides.sort_unstable();
        for slide in slides {
            let name = format!("slide-{slide}.png");
            let other = second.join(&folder).join(&name);
            if !other.exists() {
                return Err(
                    format!("{}: the second session has no render", other.display()).into(),
                );
            }
            let diff = difference(
                &read_png(&first.join(&folder).join(&name))?,
                &read_png(&other)?,
            );
            out.push_str(&format!(
                "{folder}\t{slide}\t{}\t{}\n",
                diff.pixels, diff.max_delta
            ));
        }
    }
    Ok(out)
}

/// `existing` noise lines with every deck `fresh` measures replaced by
/// `fresh`'s lines, the other decks' lines kept, sorted by deck and slide.
pub fn merge_noise(existing: &str, fresh: &str) -> Result<String, String> {
    let fresh_noise = parse_noise(fresh)?;
    let mut merged: Noise = parse_noise(existing)?
        .into_iter()
        .filter(|((deck, _), _)| !fresh_noise.keys().any(|(d, _)| d == deck))
        .collect();
    merged.extend(fresh_noise);
    let mut out = String::from(
        "# deck\tslide\tpixels\tmax_delta: two sessions' renders of the slide compared\n",
    );
    for ((deck, slide), (pixels, max_delta)) in merged {
        out.push_str(&format!("{deck}\t{slide}\t{pixels}\t{max_delta}\n"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tolerance_line_holds_five_columns() {
        let tolerances =
            parse_tolerances("# comment\na\tcompare\t120\t3\tedges\nc\tslides\t-\t-\tthe deck\n")
                .expect("tolerances");
        let CaseTolerance::Whole(a) = &tolerances["a"] else {
            panic!("a is compared as a whole");
        };
        assert_eq!((a.differing, a.strong), (120, 3));
        assert_eq!(
            tolerances["c"],
            CaseTolerance::PerSlide(String::from("the deck"))
        );
        assert!(parse_tolerances("c\tslides\t0\t0\tthe deck\n").is_err());
        assert!(parse_tolerances("a\tcompare\t1\t1\n").is_err());
        assert!(parse_tolerances("a\tmaybe\t1\t1\tr\n").is_err());
        assert!(parse_tolerances("b\tnone\t0\t0\tno render\n").is_err());
        assert!(parse_tolerances("a\tcompare\t1\t1\tr\na\tcompare\t1\t1\tr\n").is_err());
        assert!(parse_tolerances("a\tcompare\t1\t1\t\n").is_err());
        assert!(parse_tolerances("c\tslides\t-\t-\t  \n").is_err());
    }

    #[test]
    fn a_slide_tolerance_follows_its_key_not_its_position() {
        let lines = parse_slide_tolerances(
            "# case\tkey\ndeck\ttext/a\t10\t1\tglyphs\ndeck\ttext/b\t20\t2\tedges\n",
        )
        .expect("lines");
        let list = parse_slide_list("section\tkey\tslide\ntext\ttext/a\t1\ntext\ttext/b\t2\n")
            .expect("list");
        let held = by_slide("deck", &list, lines.get("deck")).expect("by slide");
        assert_eq!(held[&1].0, "text/a");
        assert_eq!(held[&2].1.differing, 20);
        // The same keys in the other order: each tolerance moves with its slide.
        let swapped = parse_slide_list("section\tkey\tslide\ntext\ttext/b\t1\ntext\ttext/a\t2\n")
            .expect("list");
        let held = by_slide("deck", &swapped, lines.get("deck")).expect("by slide");
        assert_eq!((held[&1].0.as_str(), held[&1].1.differing), ("text/b", 20));
        assert_eq!((held[&2].0.as_str(), held[&2].1.differing), ("text/a", 10));
    }

    #[test]
    fn a_slide_without_a_line_or_a_line_without_a_slide_is_refused() {
        let lines = parse_slide_tolerances("deck\ttext/a\t10\t1\tglyphs\n").expect("lines");
        let two = parse_slide_list("section\tkey\tslide\ntext\ttext/a\t1\ntext\ttext/b\t2\n")
            .expect("list");
        assert!(by_slide("deck", &two, lines.get("deck")).is_err());
        let none = parse_slide_list("section\tkey\tslide\n").expect("list");
        assert!(by_slide("deck", &none, lines.get("deck")).is_err());
        assert!(by_slide("deck", &two, None).is_err());
        assert!(parse_slide_tolerances("deck\ttext/a\t1\t1\tr\ndeck\ttext/a\t2\t2\tr\n").is_err());
        assert!(parse_slide_tolerances("deck\ttext/a\t1\t1\t\n").is_err());
        assert!(parse_slide_tolerances("deck\ttext/a\t1\t1\t \n").is_err());
        assert!(parse_slide_list("text\ttext/a\n").is_err());
    }

    #[test]
    fn merged_noise_replaces_the_measured_decks_and_keeps_the_others() {
        let existing = "# header\nfixtures/a\t1\t0\t0\nfixtures/b\t1\t5\t3\nfixtures/b\t2\t6\t3\n";
        let fresh = "fixtures/b\t1\t0\t0\nfeature-deck/feature-deck\t1\t2\t1\n";
        let merged = merge_noise(existing, fresh).expect("merged");
        let noise = parse_noise(&merged).expect("noise");
        assert_eq!(noise[&(String::from("fixtures/a"), 1)], (0, 0));
        assert_eq!(noise[&(String::from("fixtures/b"), 1)], (0, 0));
        assert!(!noise.contains_key(&(String::from("fixtures/b"), 2)));
        assert_eq!(
            noise[&(String::from("feature-deck/feature-deck"), 1)],
            (2, 1)
        );
    }

    #[test]
    fn a_deck_maps_to_its_folder_under_testing() {
        assert_eq!(
            deck_folder("testing/feature-deck/variants/kinsoku-standard/kinsoku-standard.pptx"),
            "feature-deck/variants/kinsoku-standard/kinsoku-standard"
        );
        assert_eq!(
            deck_folder("testing/corpus/decks/first-product/chartex-box.pptx"),
            "corpus/decks/first-product/chartex-box"
        );
    }

    #[test]
    fn the_difference_image_marks_weak_and_strong_pixels_apart() {
        let image = |pixels: &[[u8; 4]]| Rgba {
            width: 3,
            height: 1,
            pixels: pixels.concat(),
        };
        let reference = image(&[[0, 0, 0, 255], [0, 0, 0, 255], [0, 0, 0, 255]]);
        let ours = image(&[[0, 0, 0, 255], [10, 0, 0, 255], [200, 0, 0, 255]]);
        let marked = difference_image(&reference, &ours);
        assert_eq!(&marked.pixels[0..4], &[191, 191, 191, 255]);
        assert_eq!(&marked.pixels[4..8], &[255, 150, 0, 255]);
        assert_eq!(&marked.pixels[8..12], &[220, 0, 0, 255]);
    }

    #[test]
    fn a_slide_over_either_tolerance_or_stale_fails() {
        let row = |pixels, strong, stale| Row {
            case: String::from("a"),
            slide: 1,
            key: None,
            diff: Difference {
                pixels,
                strong,
                max_delta: 0,
                total: 100,
            },
            noise: (0, 0),
            tolerance: Tolerance {
                differing: 10,
                strong: 2,
                reason: String::new(),
            },
            stale,
            not_drawn: Vec::new(),
            approximated: Vec::new(),
            missing_faces: Vec::new(),
            face_files: Vec::new(),
        };
        assert!(row(10, 2, false).passes());
        assert!(!row(11, 2, false).passes());
        assert!(!row(10, 3, false).passes());
        assert!(!row(0, 0, true).passes());
    }

    /// A face PowerPoint drew with that no font folder holds fails the slide
    /// even within its counts: the substitution chain can draw it unseen.
    #[test]
    fn a_slide_drawn_without_one_of_its_faces_fails() {
        let row = |missing: &[&str]| Row {
            case: String::from("a"),
            slide: 1,
            key: None,
            diff: Difference {
                pixels: 0,
                strong: 0,
                max_delta: 0,
                total: 100,
            },
            noise: (0, 0),
            tolerance: Tolerance {
                differing: 10,
                strong: 2,
                reason: String::new(),
            },
            stale: false,
            not_drawn: Vec::new(),
            approximated: Vec::new(),
            missing_faces: missing.iter().map(|m| (*m).to_owned()).collect(),
            face_files: Vec::new(),
        };
        assert!(row(&[]).passes());
        assert!(!row(&["NotoSansCJKkr-Regular"]).passes());
    }
}
