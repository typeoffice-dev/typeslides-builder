//! `typeslides describe` and `typeslides layout`: a built deck's context and its layout report.

use std::process::ExitCode;
use std::sync::Arc;

use serde::Serialize;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_lang::QueryError;
use typecore_lang::Wants;
use typeslides_doc::{ENTRY, VariantSelection};
use typeslides_lang::{
    Analysis, DeckContext, ElementReport, LayoutReport, Located, analyse, analyse_with,
    layout_of_slides, layout_of_slides_with, located, read_locator,
};

use crate::args::{Args, PackageRead, deck, deck_or_package, print_json, usage};
use crate::fonts::app_fonts;
use crate::measures::KeptMeasures;

/// The files and the context of the deck folder `folder`, what `typeslides describe` prints. When the
/// deck cannot be read or does not build, the reasons are printed (as a `not-built` error in
/// JSON, with `json`) and the exit code to end the command with is the error.
pub fn files_and_context(
    command: &str,
    folder: &str,
    json: bool,
) -> Result<(Files, DeckContext), ExitCode> {
    let (files, fonts) = match (deck(command, folder), app_fonts(command)) {
        (Ok(files), Ok(fonts)) => (files, fonts),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return Err(ExitCode::FAILURE);
        }
    };
    let wants = Wants {
        context: true,
        ..Wants::default()
    };
    let mut kept = KeptMeasures::open(folder, &VariantSelection::default());
    let mut analysis = analysis_of(&files, fonts.as_ref(), wants, kept.as_mut());
    if let Some(kept) = &kept {
        kept.keep(command);
    }
    let context = analysis.context.take().ok_or_else(|| {
        let e = QueryError::NotBuilt {
            check: Box::new(analysis.run.report),
        };
        if json {
            let _ = print_json(&e);
        }
        eprintln!("typeslides {command}: {e}");
        ExitCode::FAILURE
    })?;
    Ok((files, context))
}

/// Builds the deck folder or PPTX file of the command's one word and answers what `answer`
/// takes of its files, the package they were read from (none for a folder), and fonts; exits 1 when the deck does not build or the answer is an error, with the
/// reasons (as the error in JSON). `valued` are the command's flags that take a value.
fn over_built<T: Serialize>(
    command: &str,
    args: &[String],
    valued: &[&str],
    answer: impl FnOnce(
        &Args,
        &Files,
        Option<&PackageRead>,
        Option<&Arc<AppFonts>>,
        Option<&mut KeptMeasures>,
    ) -> Result<T, QueryError>,
    text: impl FnOnce(&T),
) -> ExitCode {
    let args = match Args::parse(args, valued, &[]) {
        Ok(a) => a,
        Err(e) => return usage(command, &e),
    };
    let [folder] = args.words.as_slice() else {
        return usage(command, "needs <deck-folder | in.pptx>");
    };
    let ((files, package), fonts) = match (deck_or_package(command, folder), app_fonts(command)) {
        (Ok(files), Ok(fonts)) => (files, fonts),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut kept = KeptMeasures::open(folder, &VariantSelection::default());
    let answered = answer(
        &args,
        &files,
        package.as_ref(),
        fonts.as_ref(),
        kept.as_mut(),
    );
    if let Some(kept) = &kept {
        kept.keep(command);
    }
    match answered {
        Ok(answer) => {
            if args.json {
                if let Err(e) = print_json(&answer) {
                    eprintln!("typeslides {command}: {e}");
                    return ExitCode::FAILURE;
                }
            } else {
                text(&answer);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if args.json {
                let _ = print_json(&e);
            }
            eprintln!("typeslides {command}: {e}");
            ExitCode::FAILURE
        }
    }
}

/// What `pick` takes of the analysis `wants` asks for; the deck not building where the
/// analysis holds nothing, as an analysis holds what it was asked for whenever the deck built.
fn analysed<T>(
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
    kept: Option<&mut KeptMeasures>,
    pick: impl FnOnce(&mut Analysis) -> Option<T>,
) -> Result<T, QueryError> {
    let mut analysis = analysis_of(files, fonts, wants, kept);
    pick(&mut analysis).ok_or_else(|| QueryError::NotBuilt {
        check: Box::new(analysis.run.report),
    })
}

/// The analysis `wants` asks for, its texts taken from the measurements `kept` holds and
/// the ones it measures kept there.
fn analysis_of(
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
    kept: Option<&mut KeptMeasures>,
) -> Analysis {
    match kept {
        Some(kept) => analyse_with(
            files,
            ENTRY,
            fonts,
            wants,
            &VariantSelection::default(),
            &mut kept.texts,
        ),
        None => analyse(files, ENTRY, fonts, wants),
    }
}

fn describe_text(c: &DeckContext) {
    if let Some(s) = &c.slide_size {
        say!("slide {} x {} {}", s.width, s.height, s.unit.as_str());
    }
    for m in &c.masters {
        say!("master {}", m.id);
        for color in &m.theme.colors {
            say!(
                "  color {} {} (used {})",
                color.slot,
                color.hex.as_deref().unwrap_or("?"),
                color.uses
            );
        }
        for l in &m.layouts {
            say!(
                "  layout {} ({}): {}",
                l.id,
                l.kind.as_deref().unwrap_or("custom"),
                l.placeholders
                    .iter()
                    .map(|p| match p.idx {
                        Some(i) => format!("{}#{i}", p.kind),
                        None => p.kind.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }
    for s in &c.slides {
        say!(
            "slide {} on {}: {} ({} diagnostics)",
            s.key,
            s.layout,
            s.title.as_deref().unwrap_or("(no title)"),
            s.diagnostics
        );
    }
    for convention in &c.conventions {
        say!(
            "convention {} {} {}: {} ({} of {})",
            convention.layout,
            convention.kind,
            convention.property,
            convention.value.clone().unwrap_or_else(|| convention
                .frame
                .as_ref()
                .map(|f| format!("{} {} {} {}", f.x, f.y, f.width, f.height))
                .unwrap_or_default()),
            convention.count,
            convention.of
        );
    }
    if let Some(plan) = &c.plan {
        say!(
            "plan: {} ({} diagnostics)",
            plan.plan
                .as_ref()
                .map_or("does not read".to_string(), |p| format!(
                    "{} slides",
                    p.slides.len()
                )),
            plan.diagnostics.len()
        );
    }
}

/// One element of a layout report, as text.
fn element_line(e: &ElementReport) {
    let name = e
        .key
        .as_deref()
        .or(e.component.as_deref())
        .unwrap_or("(no key)");
    let frame = e.frame.as_ref().map_or("no frame".to_string(), |f| {
        format!(
            "at {}, {} size {} x {} {}",
            f.x,
            f.y,
            f.width,
            f.height,
            f.unit.as_str()
        )
    });
    let text = e.text.as_ref().map_or(String::new(), |t| {
        format!(
            ": {:?} {} of {} lines, {}pt",
            t.excerpt, t.lines, t.capacity, t.autofit_size
        )
    });
    say!("  {name} {frame} ({}){text}", e.placed_by);
    if !e.render_reasons.is_empty() {
        say!("    render: {}", e.render_reasons.join(", "));
    }
}

fn layout_text(r: &LayoutReport) {
    for slide in &r.slides {
        say!(
            "slide {} on {} ({}, {} to render)",
            slide.key,
            slide.layout,
            slide.fingerprint.hash,
            slide.to_render
        );
        for e in &slide.elements {
            element_line(e);
        }
    }
    for part in &r.parts {
        say!("{} {}", part.part.kind, part.part.id);
        for e in &part.elements {
            say!(
                "  {} at {}, {} size {} x {} {}: {} lines, overflow {}",
                e.name.key.as_deref().unwrap_or("(no key)"),
                e.frame.x,
                e.frame.y,
                e.frame.width,
                e.frame.height,
                e.frame.unit.as_str(),
                e.lines,
                e.overflow.value
            );
        }
    }
    for run in &r.runs {
        say!(
            "run {} to {}: {} slides of one structure",
            run.first,
            run.last,
            run.slides
        );
    }
}

/// The element `--at` names in the deck `files` with the answers `wants` asks for, and the
/// analysis it was found in.
fn at_locator(
    files: &Files,
    package: Option<&PackageRead>,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
    kept: Option<&mut KeptMeasures>,
    text: &str,
) -> Result<(Located, Analysis), QueryError> {
    let locator = read_locator(text)?;
    let analysis = analysis_of(files, fonts, wants, kept);
    let Some(built) = analysis.run.built.as_ref() else {
        return Err(QueryError::NotBuilt {
            check: Box::new(analysis.run.report),
        });
    };
    let found = located(built, &locator, &PackageRead::origin(package))?;
    Ok((found, analysis))
}

/// What `--at` found, as text; a slide whose content changed since the locator was made is a
/// warning on stderr.
fn located_text(l: &Located) {
    say!("slide {} ({}), found by {}", l.slide, l.key, l.slide_by);
    if l.same_content == Some(false) {
        eprintln!(
            "warning: slide {} changed since the locator was made; check the element is the one meant",
            l.slide
        );
    }
    if let Some(by) = &l.element_by {
        let at: Vec<String> = l.location.iter().map(|i| (i + 1).to_string()).collect();
        say!("element {}, found by {by}", at.join("."));
    }
    if let Some(e) = &l.layout {
        element_line(e);
        if let Some(source) = &e.source {
            say!("    source: {source}");
        }
    }
    if let Some(c) = &l.context {
        say!(
            "  on {}: {} ({} diagnostics)",
            c.layout,
            c.title.as_deref().unwrap_or("(no title)"),
            c.diagnostics
        );
    }
    if let Some(text) = &l.text {
        for line in text.lines() {
            say!("  | {line}");
        }
    }
    say!("now: {}", l.found);
}

/// `typeslides describe <deck-folder | in.pptx> [--at <locator>] [--json]`.
pub fn describe(args: &[String]) -> ExitCode {
    let wants = Wants {
        context: true,
        ..Wants::default()
    };
    if args.iter().any(|a| a == "--at") {
        return over_built(
            "describe",
            args,
            &["--at"],
            |args, files, package, fonts, kept| {
                let (found, mut analysis) = at_locator(
                    files,
                    package,
                    fonts,
                    wants,
                    kept,
                    args.value("--at").unwrap_or(""),
                )?;
                let context = analysis.context.take();
                Ok(match context {
                    Some(c) => found.with_context(&c.slides),
                    None => found,
                })
            },
            located_text,
        );
    }
    over_built(
        "describe",
        args,
        &[],
        |_, files, _, fonts, kept| analysed(files, fonts, wants, kept, |a| a.context.take()),
        describe_text,
    )
}

/// `typeslides layout <deck-folder | in.pptx> [--slide <key>]... [--at <locator>] [--json]`: with
/// `--slide`, the named slides' layout alone ([`layout_of_slides`]); with `--at`, the element
/// a locator names.
pub fn layout(args: &[String]) -> ExitCode {
    let wants = Wants {
        layout: true,
        ..Wants::default()
    };
    if args.iter().any(|a| a == "--at") {
        return over_built(
            "layout",
            args,
            &["--at"],
            |args, files, package, fonts, kept| {
                let (found, mut analysis) = at_locator(
                    files,
                    package,
                    fonts,
                    wants,
                    kept,
                    args.value("--at").unwrap_or(""),
                )?;
                let report = analysis.layout.take();
                Ok(match report {
                    Some(r) => found.with_layout(&r),
                    None => found,
                })
            },
            located_text,
        );
    }
    over_built(
        "layout",
        args,
        &["--slide"],
        |args, files, _, fonts, kept| {
            let keys = args.values("--slide");
            if keys.is_empty() {
                analysed(files, fonts, wants, kept, |a| a.layout.take())
            } else {
                match kept {
                    Some(kept) => {
                        layout_of_slides_with(files, ENTRY, fonts, &keys, &mut kept.texts)
                    }
                    None => layout_of_slides(files, ENTRY, fonts, &keys),
                }
            }
        },
        layout_text,
    )
}
