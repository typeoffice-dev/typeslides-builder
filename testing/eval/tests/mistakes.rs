//! The mistake corpus (`testing/eval/mistakes`): every entry's broken form reports its code
//! more often than the starting deck does, and its fixed form no more often; every code has
//! an entry; and every safe fix the broken forms offer passes its judgement (the deck it gives
//! differs from the broken one only at the paths its code declares, `Tier::Field`) and is
//! applied. One trial per entry and check.

mod common;
#[path = "../../../crates/typeslides-lsp/tests/lsp_client/mod.rs"]
mod lsp_client;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::json;
use std::path::Path;
use typecore_doc::Built;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_doc::profiles;
use typecore_font::AppFonts;
use typecore_lang::batch::{BatchOptions, BatchSink, OutputFormat};
use typeslides_doc::{Code, ENTRY, deck_config, evaluate, export_pptx};
use typeslides_eval::mistakes::{Form, Mistake, Through, corpus, edit_package, versioned_library};
use typeslides_lang::batch;
use typeslides_lang::{check_package, fix_deck, run_variant};
use typeslides_registry::package::generate;
use typeslides_registry::{Registry, build_deck_with};

use common::app_fonts;
use lsp_client::Client;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// A sink for a run that writes nothing.
struct Nothing;

impl BatchSink for Nothing {
    fn exists(&mut self, _: &str) -> bool {
        false
    }

    fn write(
        &mut self,
        _: &str,
        _: OutputFormat,
        _: &Built,
        _: &Files,
        _: &mut DocumentFaces,
    ) -> Result<(), String> {
        Err("a check writes nothing".into())
    }
}

/// How many diagnostics of `code` the surface `through` reports for `files`.
fn count(
    mistake: &Mistake,
    form: Option<&Form>,
    files: &Files,
    code: Code,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<usize, String> {
    match mistake.through {
        Through::Check => {
            let selection = mistake.selection().map_err(|e| e.0)?;
            let report = run_variant(files, ENTRY, fonts, &selection).report;
            Ok(report.diagnostics.iter().filter(|d| d.code == code).count())
        }
        Through::LanguageServer => {
            let mut client = Client::start(files.clone(), json!({}));
            client.open(ENTRY);
            client.built();
            let found = files
                .keys()
                .flat_map(|path| client.diagnostics(path))
                .filter(|d| d["code"] == code.as_str())
                .count();
            client.shutdown();
            Ok(found)
        }
        Through::Batch => {
            let options = BatchOptions {
                check: true,
                ..BatchOptions::default()
            };
            let report = batch(files, fonts, &options, &mut Nothing);
            let in_rows = report
                .rows
                .iter()
                .flat_map(|row| &row.diagnostics)
                .filter(|d| d.code == code)
                .count();
            let problems = report.problems.iter().filter(|d| d.code == code).count();
            Ok(problems + in_rows)
        }
        Through::Library => {
            let registry =
                Registry::new(&PRESENTATION_COMPONENTS).using_library(versioned_library());
            let evaluated = evaluate(files, ENTRY).map_err(|e| e.to_string())?;
            let profiles = profiles(files, &deck_config(files).unwrap_or_default().profiles);
            let found = match build_deck_with(&registry, &evaluated.root, files, &profiles) {
                Ok(built) => built.diagnostics,
                Err(found) => found,
            };
            Ok(found.iter().filter(|d| d.code == code).count())
        }
        Through::Designs => {
            let dir =
                Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("designs-{}", mistake.code));
            // A run's leftovers from an earlier test run, named for this entry.
            let _ = std::fs::remove_dir_all(&dir);
            for (path, bytes) in files {
                let target = dir.join(path);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
            }
            let found = match generate(
                &dir,
                &Registry::new(&PRESENTATION_COMPONENTS).native_designs(),
            ) {
                Ok(_) => Vec::new(),
                Err(findings) => findings.iter().map(|f| f.diagnostic()).collect(),
            };
            std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
            Ok(found.iter().filter(|d| d.code == code).count())
        }
        Through::Package => {
            let bytes = export_pptx(files, ENTRY, fonts).map_err(|e| e.to_string())?;
            let bytes = match form {
                Some(form) => edit_package(&bytes, form).map_err(|e| e.0)?,
                None => bytes,
            };
            let report = check_package(&bytes);
            if let Some(failure) = report.failure {
                return Err(failure);
            }
            Ok(report.diagnostics.iter().filter(|d| d.code == code).count())
        }
    }
}

fn check_entry(mistake: &Mistake, fonts: &Arc<AppFonts>) -> Result<(), Failed> {
    let code = mistake.code().map_err(|e| e.0)?;
    let fonts_for = |form: &Form| form.fonts.then_some(fonts);
    let base = mistake.base().map_err(|e| e.0)?;
    let had = count(mistake, None, &base, code, fonts_for(&mistake.fixed))?;
    let broken = mistake.files(&mistake.broken).map_err(|e| e.0)?;
    let in_broken = count(
        mistake,
        Some(&mistake.broken),
        &broken,
        code,
        fonts_for(&mistake.broken),
    )?;
    let fixed = mistake.files(&mistake.fixed).map_err(|e| e.0)?;
    let in_fixed = count(
        mistake,
        Some(&mistake.fixed),
        &fixed,
        code,
        fonts_for(&mistake.fixed),
    )?;
    if in_broken <= had {
        return Err(format!(
            "the broken form reports {code} {in_broken} times, the starting deck {had}"
        )
        .into());
    }
    if in_fixed > had {
        return Err(format!(
            "the fixed form reports {code} {in_fixed} times, the starting deck {had}"
        )
        .into());
    }
    Ok(())
}

/// The codes whose broken forms offer a safe fix, so the judgement below is never vacuous.
const OFFERING_SAFE_FIXES: &[&str] = &["contrast-low", "hex-theme", "override-redundant"];

/// Every safe fix of the broken form is judged to change only its declared fields, and
/// applied. Entries checked through another surface than `typeslides check` offer none.
fn safe_fixes_pass(mistake: &Mistake, fonts: &Arc<AppFonts>) -> Result<(), Failed> {
    if mistake.through != Through::Check {
        return Ok(());
    }
    let broken = mistake.files(&mistake.broken).map_err(|e| e.0)?;
    let (outcome, _) = fix_deck(&broken, ENTRY, mistake.broken.fonts.then_some(fonts));
    if OFFERING_SAFE_FIXES.contains(&mistake.code.as_str()) && outcome.fixes.is_empty() {
        return Err(format!("the broken form of {} offers no safe fix", mistake.code).into());
    }
    let refused: Vec<String> = outcome
        .fixes
        .iter()
        .filter(|f| !f.applied)
        .map(|f| {
            format!(
                "{} {:?}: {:?} {:?} {:?}",
                f.diagnostic.code,
                f.fix.title(),
                f.differences,
                f.brought_in,
                f.unjudged
            )
        })
        .collect();
    if refused.is_empty() {
        Ok(())
    } else {
        Err(format!("safe fixes not applied: {refused:#?}").into())
    }
}

fn every_code_has_an_entry(entries: &[Mistake]) -> Result<(), Failed> {
    let missing: Vec<&str> = Code::ALL
        .iter()
        .map(|c| c.as_str())
        .filter(|c| !entries.iter().any(|m| m.code == *c))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("no corpus entry for {missing:?}").into())
    }
}

fn main() {
    let args = Arguments::from_args();
    let entries = corpus().expect("the corpus reads");
    let fonts = app_fonts();
    let mut trials = vec![{
        let entries = entries.clone();
        Trial::test("every_code_has_an_entry", move || {
            every_code_has_an_entry(&entries)
        })
    }];
    for mistake in entries {
        let (m, f) = (mistake.clone(), Arc::clone(&fonts));
        let name = format!("entry::{}", mistake.code);
        trials.push(Trial::test(name, move || check_entry(&m, &f)));
        let f = Arc::clone(&fonts);
        let name = format!("safe-fix::{}", mistake.code);
        trials.push(Trial::test(name, move || safe_fixes_pass(&mistake, &f)));
    }
    libtest_mimic::run(&args, trials).exit();
}
