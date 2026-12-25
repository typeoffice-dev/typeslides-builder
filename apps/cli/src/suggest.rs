//! `typeslides suggest`: the cleanup items of a deck's imported modules
//! (`docs/design/deck-inputs.md`, 「가져오기 정리 항목」).

use std::process::ExitCode;

use typecore_units::authored::length_emu;
use typeslides_doc::ENTRY;
use typeslides_lang::{BuildSources, SuggestOptions, built, restructure_suggestions, run};

use crate::args::{Args, deck, print_json, usage};
use crate::fonts::app_fonts;
use crate::import::settings;

/// `typeslides suggest <deck> [--settings <file>] [--json]`.
pub fn suggest(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &["--settings"], &[]) {
        Ok(a) => a,
        Err(e) => return usage("suggest", &e),
    };
    let [folder] = args.words.as_slice() else {
        return usage("suggest", "needs <deck>");
    };
    let settings = match settings("suggest", &args) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut options = SuggestOptions::default();
    if let Some(t) = &settings.layout_tolerance {
        match length_emu(t) {
            Some(emu) => options.layout_tolerance = emu.round() as i64,
            None => {
                eprintln!("typeslides suggest: layoutTolerance {t:?} is no length");
                return ExitCode::FAILURE;
            }
        }
    }
    let fonts = match app_fonts("suggest") {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let files = match deck("suggest", folder) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let (built, tree) = match built(run(&files, ENTRY, fonts.as_ref())) {
        Ok(b) => b,
        Err(e) => {
            if args.json {
                let _ = print_json(&e);
            }
            eprintln!("typeslides suggest: {e}");
            return ExitCode::FAILURE;
        }
    };
    let items = restructure_suggestions(
        &BuildSources {
            files: &files,
            built: &built,
            tree: &tree,
        },
        &options,
    );
    if args.json {
        if let Err(e) = print_json(&items) {
            eprintln!("typeslides suggest: {e}");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    for s in &items {
        say!(
            "{} {:?} {}{}{}{}: {} edit(s){}",
            s.slide,
            s.kind,
            s.elements.join(","),
            match (&s.component, &s.design) {
                (Some(component), Some(design)) => format!(" as {component} {design}"),
                _ => String::new(),
            },
            s.equality.map(|e| format!(" ({e:?})")).unwrap_or_default(),
            s.moved
                .as_ref()
                .map(|m| format!(" moves {m}"))
                .unwrap_or_default(),
            s.edits.len(),
            if s.clears_residue {
                ", clears the module's residue"
            } else {
                ""
            }
        );
    }
    ExitCode::SUCCESS
}
