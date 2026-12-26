//! `vrt`: the renderer's pixel checks over the cases of `cases.tsv`.
//!
//! ```text
//! vrt --against powerpoint [--out <dir>] [--diff] [--pdf] [<case>...]
//! vrt --against snapshot [--out <dir>] [--record] [<case>...]
//! vrt --against svg [--out <dir>] [--record] [<case>...]
//! vrt --against print [--out <dir>] [--record] [<deck folder>...]
//! vrt --against playback [--out <dir>] [--record] [<case>...]
//! vrt --noise-from <second session's renders>
//! ```
//!
//! `--against powerpoint` compares `typecore-raster`'s render of each
//! `powerpoint` case with PowerPoint's own render of each slide
//! (`src/powerpoint.rs`), writing `<dir>/report-powerpoint.tsv` (default
//! `target/vrt-powerpoint`) and, with `--diff`, a difference image per slide
//! (`--pdf`: the slide as a PDF beside it); it exits 1 when a slide is over
//! its tolerance in `powerpoint.tsv` (or, for a `slides` case, its slide's
//! line in `powerpoint-slides.tsv`) or its reference is stale.
//!
//! `--against snapshot` compares each `snapshot` case, which PowerPoint
//! gives no render of, with the render committed under `snapshots/`
//! (`src/snapshot.rs`), writing `<dir>/report-snapshot.tsv` (default
//! `target/vrt-snapshot`); it exits 1 when a pixel differs. `--record`
//! writes the pins.
//!
//! `--against svg` draws each `powerpoint` case through `typecore-svg`
//! and `rsvg-convert` beside `typecore-raster` (`src/svg_raster.rs`),
//! writing `<dir>/report-svg.tsv` (default `target/vrt-svg`); it exits 1
//! when a page is over its counts in `svg.tsv` and 2 when a line of it has no
//! reason. `--record` writes the counts and keeps each line's reason.
//!
//! `--against print` compares notes pages and handouts with the ones PowerPoint
//! printed (`src/print.rs`), writing `<dir>/report-print.tsv` (default
//! `target/vrt-print`); it exits 1 when a page is over its counts in
//! `print.tsv` or its reference is stale. `--record` writes the counts and
//! keeps each line's reason.
//!
//! `--against playback` compares each `playback` case's frames of PowerPoint's
//! movie with `typeslides-playback`'s drawing of the same position
//! (`src/playback.rs`), writing `<dir>/report-playback.tsv` (default
//! `target/vrt-playback`); it exits 1 when a frame is over its counts in
//! `playback.tsv` or its reference is stale. `--record` writes the counts and
//! keeps each line's reason.
//!
//! `--noise-from` measures the decks a second session rendered against
//! the references and replaces their lines of `powerpoint/noise.tsv`.
//!
//! Every mode exits 2 when a case cannot be run.

mod cases;
mod diff;
mod playback;
mod powerpoint;
mod powerpoint_fonts;
mod print;
mod raster;
mod snapshot;
mod svg;
mod svg_raster;
#[cfg(test)]
#[path = "../../../crates/typeslides-model/tests/typecore/mod.rs"]
mod typecore_dir;
mod warp_check;

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cases::{Case, Status};

/// The repository root: two folders above this manifest.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What a run compares the renderer's output with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Against {
    PowerPoint,
    Snapshot,
    Svg,
    Print,
    Playback,
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("vrt: {e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, Box<dyn Error>> {
    let root = repo_root();
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = None;
    let mut only = Vec::new();
    let mut against = None;
    let mut record = false;
    let mut extras = powerpoint::Extras::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--against" {
            against = Some(match args.next().as_deref() {
                Some("powerpoint") => Against::PowerPoint,
                Some("snapshot") => Against::Snapshot,
                Some("svg") => Against::Svg,
                Some("print") => Against::Print,
                Some("playback") => Against::Playback,
                _ => {
                    return Err(
                        "--against takes powerpoint, snapshot, svg, print or playback".into(),
                    );
                }
            });
        } else if arg == "--noise-from" {
            // The second session's renders, compared with the references
            // into powerpoint/noise.tsv: the decks it rendered are measured
            // again, the others keep their lines.
            let second = PathBuf::from(args.next().ok_or("--noise-from takes a folder")?);
            let first = manifest.join("powerpoint");
            let existing = fs::read_to_string(first.join("noise.tsv")).unwrap_or_default();
            fs::write(
                first.join("noise.tsv"),
                powerpoint::merge_noise(&existing, &powerpoint::noise_between(&first, &second)?)?,
            )?;
            return Ok(true);
        } else if arg == "--diff" {
            extras.diff_images = true;
        } else if arg == "--pdf" {
            extras.pdf = true;
        } else if arg == "--record" {
            record = true;
        } else if arg == "--out" {
            out = Some(PathBuf::from(args.next().ok_or("--out takes a folder")?));
        } else {
            only.push(arg);
        }
    }
    let against =
        against.ok_or("--against powerpoint, snapshot, svg, print or playback is required")?;
    if record && against == Against::PowerPoint {
        return Err("--record writes snapshot pins or svg.tsv; PowerPoint's renders come from testing/reference".into());
    }
    let cases = cases::read(&manifest.join("cases.tsv"))?;
    let selected = |status: Status| -> Vec<&Case> {
        cases
            .iter()
            .filter(|c| c.status == status && (only.is_empty() || only.contains(&c.name)))
            .collect()
    };
    match against {
        Against::PowerPoint => {
            let out = out.unwrap_or_else(|| root.join("target/vrt-powerpoint"));
            run_against_powerpoint(&root, &selected(Status::PowerPoint), &out, extras)
        }
        Against::Snapshot => {
            let out = out.unwrap_or_else(|| root.join("target/vrt-snapshot"));
            run_against_snapshot(&root, &selected(Status::Snapshot), &out, record)
        }
        Against::Svg => {
            let out = out.unwrap_or_else(|| root.join("target/vrt-svg"));
            run_against_svg(&root, &selected(Status::PowerPoint), &out, record)
        }
        Against::Print => {
            let out = out.unwrap_or_else(|| root.join("target/vrt-print"));
            run_against_print(&root, &only, &out, record)
        }
        Against::Playback => {
            let out = out.unwrap_or_else(|| root.join("target/vrt-playback"));
            run_against_playback(&root, &selected(Status::Playback), &out, record)
        }
    }
}

/// `--against playback`: every frame of each `playback` case's movie beside
/// the playback's drawing of its position; whether every frame is within its
/// counts in `playback.tsv`.
fn run_against_playback(
    root: &Path,
    cases: &[&Case],
    out: &Path,
    record: bool,
) -> Result<bool, Box<dyn Error>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = manifest.join("playback.tsv");
    let mut tolerances = match fs::read_to_string(&path) {
        Ok(text) => playback::parse_tolerances(&text, record)?,
        Err(e) if e.kind() == ErrorKind::NotFound && record => BTreeMap::new(),
        Err(e) => return Err(format!("{}: {e}", path.display()).into()),
    };
    let fonts = powerpoint_fonts::FontIndex::load(&powerpoint_fonts::app_fonts(root))?;
    fs::create_dir_all(out)?;
    let mut report = format!(
        "# reference: PowerPoint's movie through testing/reference playback\n# differing: a channel past {}; strong: past {}\ncase\tframe\tdrawn_t\tdiffering\tstrong\tmax_delta\ttotal\ttolerance\tstrong_tolerance\tverdict\n",
        playback::NOISE,
        diff::STRONG
    );
    let mut all_pass = true;
    for case in cases {
        let rows = playback::run_case(case, root, &fonts, out)?;
        let seen: Vec<(String, String)> = rows
            .iter()
            .map(|r| (r.case.clone(), r.file.clone()))
            .collect();
        if record {
            tolerances.retain(|k, _| k.0 != case.name || seen.contains(k));
        }
        for row in rows {
            let key = (row.case.clone(), row.file.clone());
            if record {
                let reason = tolerances
                    .get(&key)
                    .map(|t| t.reason.clone())
                    .unwrap_or_default();
                tolerances.insert(
                    key.clone(),
                    powerpoint::Tolerance {
                        differing: row.diff.pixels,
                        strong: row.diff.strong,
                        reason,
                    },
                );
            }
            let tolerance = tolerances
                .get(&key)
                .ok_or_else(|| format!("{} {} has no line in playback.tsv", row.case, row.file))?;
            let passes = !row.stale
                && row.diff.pixels <= tolerance.differing
                && row.diff.strong <= tolerance.strong;
            let verdict = match (record, row.stale, passes) {
                (true, _, _) => "recorded",
                (false, true, _) => "STALE",
                (false, false, true) => "pass",
                (false, false, false) => "OVER",
            };
            all_pass &= record || passes;
            println!(
                "{:<22} {:<24} t {:>5}  {:>7} differing  {:>7} strong  max {:>3}  tolerance {}/{}  {verdict}",
                row.case,
                row.file,
                row.drawn_t,
                row.diff.pixels,
                row.diff.strong,
                row.diff.max_delta,
                tolerance.differing,
                tolerance.strong
            );
            report.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{verdict}\n",
                row.case,
                row.file,
                row.drawn_t,
                row.diff.pixels,
                row.diff.strong,
                row.diff.max_delta,
                row.diff.total,
                tolerance.differing,
                tolerance.strong
            ));
        }
        if !record
            && let Some(orphan) = tolerances
                .keys()
                .find(|k| k.0 == case.name && !seen.contains(k))
        {
            return Err(format!(
                "playback.tsv names {} {}, which the reference does not hold",
                orphan.0, orphan.1
            )
            .into());
        }
    }
    if record {
        fs::write(&path, playback::write_tolerances(&tolerances))?;
    }
    fs::write(out.join("report-playback.tsv"), report)?;
    Ok(all_pass)
}

/// `--against print`: every page PowerPoint printed under `powerpoint-print/`
/// (or, with deck folders named, theirs) beside ours; whether every page is
/// within its counts in `print.tsv`.
fn run_against_print(
    root: &Path,
    only: &[String],
    out: &Path,
    record: bool,
) -> Result<bool, Box<dyn Error>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = manifest.join("print.tsv");
    let mut tolerances = match fs::read_to_string(&path) {
        Ok(text) => print::read_tolerances(&text, record)?,
        Err(e) if e.kind() == ErrorKind::NotFound && record => BTreeMap::new(),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err("--against print needs recorded prints: `testing/reference print` writes them under powerpoint-print/ and `--record` writes print.tsv".into());
        }
        Err(e) => return Err(format!("{}: {e}", path.display()).into()),
    };
    let references = manifest.join("powerpoint-print");
    let mut runs = Vec::new();
    print_outputs(&references, Path::new(""), &mut runs)?;
    runs.retain(|(folder, _)| only.is_empty() || only.contains(folder));
    if runs.is_empty() {
        return Err(format!("no printed reference under {}", references.display()).into());
    }
    let fonts = powerpoint_fonts::FontIndex::load(&powerpoint_fonts::app_fonts(root))?;
    fs::create_dir_all(out)?;
    let mut report = format!(
        "# reference: PowerPoint's print through testing/reference print, rasterized at 96 dpi\n# strong: a channel differs by more than {}\ndeck\toutput\tpage\tdiffering\tstrong\tmax_delta\ttotal\ttolerance\tstrong_tolerance\tverdict\n",
        diff::STRONG
    );
    let mut all_pass = true;
    let mut seen = Vec::new();
    for (folder, output) in &runs {
        let deck = format!("testing/{folder}.pptx");
        for row in print::run_output(&deck, *output, &references, &fonts, root, out)? {
            let key = (row.deck.clone(), row.output, row.page);
            seen.push(key.clone());
            if record {
                let reason = tolerances
                    .get(&key)
                    .map(|t| t.reason.clone())
                    .unwrap_or_default();
                tolerances.insert(
                    key.clone(),
                    powerpoint::Tolerance {
                        differing: row.diff.pixels,
                        strong: row.diff.strong,
                        reason,
                    },
                );
            }
            let tolerance = tolerances.get(&key).ok_or_else(|| {
                format!(
                    "{} {} page {} has no line in print.tsv",
                    row.deck,
                    row.output.name(),
                    row.page
                )
            })?;
            let passes = !row.stale
                && row.diff.pixels <= tolerance.differing
                && row.diff.strong <= tolerance.strong;
            let verdict = match (record, row.stale, passes) {
                (true, _, _) => "recorded",
                (false, true, _) => "STALE",
                (false, false, true) => "pass",
                (false, false, false) => "OVER",
            };
            all_pass &= record || passes;
            println!(
                "{:<40} {:<11} page {:>3}  {:>7} differing  {:>7} strong  max {:>3}  tolerance {}/{}  {verdict}",
                row.deck,
                row.output.name(),
                row.page,
                row.diff.pixels,
                row.diff.strong,
                row.diff.max_delta,
                tolerance.differing,
                tolerance.strong
            );
            report.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{verdict}\n",
                row.deck,
                row.output.name(),
                row.page,
                row.diff.pixels,
                row.diff.strong,
                row.diff.max_delta,
                row.diff.total,
                tolerance.differing,
                tolerance.strong
            ));
        }
    }
    let run_decks: Vec<(String, print::Output)> = runs
        .iter()
        .map(|(folder, output)| (format!("testing/{folder}.pptx"), *output))
        .collect();
    let orphan = tolerances
        .keys()
        .find(|k| run_decks.contains(&(k.0.clone(), k.1)) && !seen.contains(k))
        .cloned();
    if let Some((deck, output, page)) = orphan {
        if record {
            tolerances.retain(|k, _| !run_decks.contains(&(k.0.clone(), k.1)) || seen.contains(k));
        } else {
            return Err(format!(
                "print.tsv names {deck} {} page {page}, which was not printed",
                output.name()
            )
            .into());
        }
    }
    if record {
        fs::write(&path, print::write_tolerances(&tolerances))?;
    }
    fs::write(out.join("report-print.tsv"), report)?;
    if record
        && let Some(((deck, output, page), _)) =
            tolerances.iter().find(|(_, t)| t.reason.trim().is_empty())
    {
        return Err(format!(
            "print.tsv: {deck} {} page {page} needs its reason before a check will run",
            output.name()
        )
        .into());
    }
    Ok(all_pass)
}

/// Every printed output under `root`: the deck folder (its path under
/// `root`, `/` between the parts) and the output, for each folder holding
/// a `reference.json` whose name is an output.
fn print_outputs(
    root: &Path,
    under: &Path,
    out: &mut Vec<(String, print::Output)>,
) -> Result<(), Box<dyn Error>> {
    let mut entries: Vec<PathBuf> = fs::read_dir(root.join(under))?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| under.join(e.file_name()))
        .collect();
    entries.sort();
    for entry in entries {
        let name = entry
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match print::Output::parse(&name) {
            Ok(output) if root.join(&entry).join("reference.json").exists() => {
                let folder = under
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push((folder, output));
            }
            _ => print_outputs(root, &entry, out)?,
        }
    }
    Ok(())
}

/// `--against snapshot`: every snapshot case drawn and compared with its
/// pins; whether every slide draws its pin's pixels.
fn run_against_snapshot(
    root: &Path,
    cases: &[&Case],
    out: &Path,
    record: bool,
) -> Result<bool, Box<dyn Error>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fonts = powerpoint_fonts::FontIndex::load(&powerpoint_fonts::app_fonts(root))?;
    fs::create_dir_all(out)?;
    let mut report = String::from(
        "# new side: typecore-raster, onto white, from the app font set\n# pin: snapshots/<case>/slide-N.png\ncase\tslide\tdiffering\tstrong\tmax_delta\ttotal\tverdict\n",
    );
    let mut all_pass = true;
    for case in cases {
        for row in snapshot::run_case(case, &fonts, root, &manifest.join("snapshots"), out, record)?
        {
            let verdict = match (row.recorded, row.passes()) {
                (true, _) => "recorded",
                (false, true) => "pass",
                (false, false) => "CHANGED",
            };
            all_pass &= row.passes();
            println!(
                "{:<40} slide {:>3}  {:>7} differing  {:>7} strong  max {:>3}  {verdict}",
                row.case, row.slide, row.diff.pixels, row.diff.strong, row.diff.max_delta
            );
            report.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{verdict}\n",
                row.case,
                row.slide,
                row.diff.pixels,
                row.diff.strong,
                row.diff.max_delta,
                row.diff.total
            ));
        }
    }
    fs::write(out.join("report-snapshot.tsv"), report)?;
    Ok(all_pass)
}

/// `--against svg`: every page of the PowerPoint cases through both
/// backends; whether every page is within its counts in `svg.tsv`.
fn run_against_svg(
    root: &Path,
    cases: &[&Case],
    out: &Path,
    record: bool,
) -> Result<bool, Box<dyn Error>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = manifest.join("svg.tsv");
    let (measured_with, mut tolerances) = match fs::read_to_string(&path) {
        Ok(text) => svg_raster::read_tolerances(&text, record)?,
        Err(e) if e.kind() == ErrorKind::NotFound && record => (None, BTreeMap::new()),
        Err(e) => return Err(format!("{}: {e}", path.display()).into()),
    };
    let rasterizer = svg::rasterizer_version()?;
    if !record && measured_with.as_deref() != Some(rasterizer.as_str()) {
        return Err(format!(
            "svg.tsv was measured with {}, the installed rasterizer is {rasterizer}; measure it again with --record",
            measured_with.as_deref().unwrap_or("no named rasterizer")
        )
        .into());
    }
    let fonts = powerpoint_fonts::FontIndex::load(&powerpoint_fonts::app_fonts(root))?;
    fs::create_dir_all(out)?;
    let mut report = format!(
        "# rasterizer: {rasterizer}\n# strong: a channel differs by more than {}\ncase\tkey\tdiffering\tstrong\tmax_delta\ttotal\ttolerance\tstrong_tolerance\tverdict\n",
        diff::STRONG
    );
    let mut all_pass = true;
    for case in cases {
        let rows = svg_raster::run_case(case, &fonts, &manifest.join("powerpoint"), root, out)?;
        if record {
            // A page still drawn keeps its line, so its reason survives the new counts.
            tolerances.retain(|(c, k), _| c != &case.name || rows.iter().any(|r| &r.key == k));
        } else if let Some((_, key)) = tolerances
            .keys()
            .filter(|(c, _)| c == &case.name)
            .find(|(_, k)| !rows.iter().any(|r| &r.key == k))
        {
            return Err(format!(
                "{}: svg.tsv names {key}, which the case does not draw",
                case.name
            )
            .into());
        }
        for row in rows {
            let id = (row.case.clone(), row.key.clone());
            if record {
                let reason = tolerances
                    .get(&id)
                    .map(|t| t.reason.clone())
                    .unwrap_or_default();
                tolerances.insert(
                    id.clone(),
                    powerpoint::Tolerance {
                        differing: row.diff.pixels,
                        strong: row.diff.strong,
                        reason,
                    },
                );
            }
            let powerpoint::Tolerance {
                differing, strong, ..
            } = tolerances
                .get(&id)
                .ok_or_else(|| format!("{}: {} has no line in svg.tsv", row.case, row.key))?;
            let (differing, strong) = (*differing, *strong);
            let passes = row.diff.pixels <= differing && row.diff.strong <= strong;
            let verdict = match (record, passes) {
                (true, _) => "recorded",
                (false, true) => "pass",
                (false, false) => "OVER",
            };
            all_pass &= passes;
            println!(
                "{:<40} {:<44} {:>7} differing  {:>7} strong  max {:>3}  tolerance {differing}/{strong}  {verdict}",
                row.case, row.key, row.diff.pixels, row.diff.strong, row.diff.max_delta
            );
            report.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{differing}\t{strong}\t{verdict}\n",
                row.case,
                row.key,
                row.diff.pixels,
                row.diff.strong,
                row.diff.max_delta,
                row.diff.total
            ));
        }
    }
    if record {
        fs::write(
            &path,
            svg_raster::write_tolerances(&rasterizer, &tolerances),
        )?;
    }
    fs::write(out.join("report-svg.tsv"), report)?;
    if record {
        // The new pages' lines are written; each needs its reason before a check will run.
        svg_raster::require_reasons(&tolerances)?;
    }
    Ok(all_pass)
}

/// `--against powerpoint`: every PowerPoint case drawn by
/// `typecore-raster` beside PowerPoint's render; whether every slide is
/// within its tolerance.
fn run_against_powerpoint(
    root: &Path,
    cases: &[&Case],
    out: &Path,
    extras: powerpoint::Extras,
) -> Result<bool, Box<dyn Error>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tolerances =
        powerpoint::parse_tolerances(&fs::read_to_string(manifest.join("powerpoint.tsv"))?)?;
    // No file holds no per-slide line; a `slides` case then fails in `by_slide`.
    let slide_tolerances = match fs::read_to_string(manifest.join("powerpoint-slides.tsv")) {
        Ok(text) => powerpoint::parse_slide_tolerances(&text)?,
        Err(e) if e.kind() == ErrorKind::NotFound => BTreeMap::new(),
        Err(e) => return Err(format!("powerpoint-slides.tsv: {e}").into()),
    };
    let references = powerpoint::References::load(&manifest.join("powerpoint"), root)?;
    let fonts = powerpoint_fonts::FontIndex::load(&powerpoint_fonts::app_fonts(root))?;
    fs::create_dir_all(out)?;
    let dirs: Vec<String> = fonts.dirs.iter().map(|d| d.display().to_string()).collect();
    let mut report = format!(
        "# reference: PowerPoint {}, rasterized by {}\n# new side: typecore-raster, onto white, in the faces PowerPoint drew with (from {})\n# strong: a channel differs by more than {}\ncase\tslide\tkey\tdiffering\tstrong\tmax_delta\ttotal\tnoise\ttolerance\tstrong_tolerance\tverdict\tnot_drawn\tapproximated\tmissing_faces\n",
        references.build,
        references.rasterizer,
        dirs.join(":"),
        diff::STRONG
    );
    let mut all_pass = true;
    for case in cases {
        let tolerance = tolerances
            .get(&case.name)
            .ok_or_else(|| format!("{}: no line in powerpoint.tsv", case.name))?;
        let held = match tolerance {
            powerpoint::CaseTolerance::Whole(tolerance) => {
                powerpoint::SlideTolerances::Whole(tolerance)
            }
            powerpoint::CaseTolerance::PerSlide(_) => {
                let list_path = root
                    .join(&case.deck)
                    .parent()
                    .ok_or_else(|| format!("{}: deck path without a folder", case.name))?
                    .join("slides.tsv");
                let list = powerpoint::parse_slide_list(
                    &fs::read_to_string(&list_path)
                        .map_err(|e| format!("{}: {e}", list_path.display()))?,
                )?;
                powerpoint::SlideTolerances::ByNumber(powerpoint::by_slide(
                    &case.name,
                    &list,
                    slide_tolerances.get(&case.name),
                )?)
            }
        };
        let rows = powerpoint::run_case(case, &held, &references, &fonts, root, out, extras)?;
        if let Some(first) = rows.first() {
            report.push_str(&format!(
                "# {}: faces from {}\n",
                case.name,
                first.face_files.join(", ")
            ));
        }
        for row in rows {
            let verdict = if row.stale {
                "STALE"
            } else if !row.missing_faces.is_empty() {
                "FACES"
            } else if row.passes() {
                "pass"
            } else {
                "OVER"
            };
            all_pass &= row.passes();
            let key = row.key.as_deref().unwrap_or("-");
            println!(
                "{:<40} slide {:>3} {key:<36} {:>7} differing  {:>7} strong  max {:>3}  noise {}  tolerance {}/{}  {verdict}",
                row.case,
                row.slide,
                row.diff.pixels,
                row.diff.strong,
                row.diff.max_delta,
                row.noise.0,
                row.tolerance.differing,
                row.tolerance.strong
            );
            report.push_str(&format!(
                "{}\t{}\t{key}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{verdict}\t{}\t{}\t{}\n",
                row.case,
                row.slide,
                row.diff.pixels,
                row.diff.strong,
                row.diff.max_delta,
                row.diff.total,
                row.noise.0,
                row.tolerance.differing,
                row.tolerance.strong,
                row.not_drawn.join("; "),
                row.approximated.join("; "),
                row.missing_faces.join("; ")
            ));
        }
    }
    fs::write(out.join("report-powerpoint.tsv"), report)?;
    Ok(all_pass)
}
