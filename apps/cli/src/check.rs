//! `typeslides check`: a deck's or a package's diagnostics, with a deck's safe fixes applied on
//! request, and the report lines `typeslides edit` prints after it.

use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use serde::Serialize;
use typecore_doc::{Files, remove_deck_file};
use typecore_font::AppFonts;
use typecore_lang::CheckReport;
use typecore_lang::FixResult;
use typecore_lang::Run;
use typecore_registry::{Diagnostic, Severity};
use typeslides_doc::write_deck_path;
use typeslides_doc::{ENTRY, VariantSelection};
use typeslides_lang::{check_package, fix_deck, run_variant, run_variant_with, validated};

use crate::args::{Args, deck, is_presentation_file, print_json, usage};
use crate::fonts::app_fonts;
use crate::measures::KeptMeasures;
use crate::strings::Language;
use crate::variants::selection_of;

/// The word for a severity in `language`.
pub(crate) fn severity_word(language: Language, severity: Severity) -> String {
    let key = match severity {
        Severity::Error => "report-severity-error",
        Severity::Warning => "report-severity-warning",
        Severity::Info => "report-severity-info",
    };
    language.say(key, &[])
}

/// A diagnostic line: its severity word, then the diagnostic as the library words it.
pub(crate) fn diagnostic_line(language: Language, d: &Diagnostic) -> String {
    language.say(
        "report-diagnostic",
        &[
            ("severity", &severity_word(language, d.severity)),
            ("diagnostic", &d.to_string()),
        ],
    )
}

/// The failure line of a report whose build did not complete.
pub(crate) fn failure_line(language: Language, failure: &str) -> String {
    language.say("report-failure", &[("failure", failure)])
}

pub(crate) fn print_report(report: &CheckReport, language: Language) {
    for d in &report.diagnostics {
        say!("{}", diagnostic_line(language, d));
    }
    if let Some(failure) = &report.failure {
        say!("{}", failure_line(language, failure));
    }
    say!(
        "{}",
        language.say(
            "report-totals",
            &[
                ("errors", &report.errors.to_string()),
                ("warnings", &report.warnings.to_string()),
                ("infos", &report.infos.to_string()),
                ("measured", &format!("{:?}", report.measured)),
            ],
        )
    );
}

/// Whether `path` names a PPTX package rather than a deck folder.
fn is_package(path: &str) -> bool {
    is_presentation_file(Path::new(path))
}

/// Writes the files among `kept` named by `changed` into the deck folder, the folders of a
/// new file made first, and removes a changed file `kept` no longer has, never through a link
/// that leads out of the deck folder.
pub(crate) fn write_back(
    folder: &str,
    kept: &Files,
    changed: &[String],
    language: Language,
) -> Result<(), String> {
    for path in changed {
        let target = Path::new(folder).join(path);
        let failed = |e: io::Error| {
            language.say(
                "write-error",
                &[
                    ("path", &target.display().to_string()),
                    ("reason", &e.to_string()),
                ],
            )
        };
        match kept.get(path) {
            Some(bytes) => write_deck_path(Path::new(folder), path, bytes).map_err(failed)?,
            None => {
                match remove_deck_file(Path::new(folder), path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    Err(e) => return Err(failed(e)),
                }
                // The folders the file leaves empty go with it, up to the deck folder.
                let mut at = target.parent();
                while let Some(dir) = at.filter(|d| *d != Path::new(folder)) {
                    if std::fs::remove_dir(dir).is_err() {
                        break;
                    }
                    at = dir.parent();
                }
            }
        }
    }
    Ok(())
}

/// The line that says whether a fix was applied, its title worded in `language`.
fn fix_line(r: &FixResult, language: Language) -> String {
    let key = if r.applied {
        "fix-applied"
    } else {
        "fix-not-applied"
    };
    language.say(
        key,
        &[
            ("title", &r.fix.title_in(language.of_catalog())),
            ("diagnostic", &r.diagnostic.to_string()),
        ],
    )
}

pub(crate) fn print_fixes(fixes: &[FixResult], language: Language) {
    for r in fixes {
        say!("{}", fix_line(r, language));
        for d in &r.differences {
            say!(
                "{}",
                language.say("fix-differs", &[("detail", &d.to_string())])
            );
        }
        for d in &r.brought_in {
            say!(
                "{}",
                language.say("fix-brings-in", &[("detail", &d.to_string())])
            );
        }
        if let Some(why) = &r.unjudged {
            say!("  {why}");
        }
    }
}

/// `typeslides check <deck-folder | in.pptx> [--fix] [--json]`: exits 1 when the deck or the
/// package has an error. With `--fix`, a deck's safe fixes that pass their judgement are
/// applied and written first; a package takes no fixes.
pub fn run(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &["--variant"], &["--fix"]) {
        Ok(a) => a,
        Err(e) => return usage("check", &e),
    };
    let selection = match selection_of("check", &args) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let [input] = args.words.as_slice() else {
        return usage("check", "needs <deck-folder> or <in.pptx>");
    };
    if is_package(input) {
        if args.has("--fix") || !selection.is_default() {
            return usage(
                "check",
                "--fix and --variant take a deck folder, not a package",
            );
        }
        let report = match std::fs::read(input) {
            Ok(bytes) => check_package(&bytes),
            Err(e) => {
                eprintln!("typeslides check: cannot read {input}: {e}");
                return ExitCode::FAILURE;
            }
        };
        return finish(&report, &report, args.json);
    }
    let (files, fonts) = match (deck("check", input), app_fonts("check")) {
        (Ok(files), Ok(fonts)) => (files, fonts),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    if args.has("--fix") {
        if !selection.is_default() {
            return usage(
                "check",
                "--fix applies the fixes of the deck as written; leave --variant out",
            );
        }
        let (outcome, kept) = fix_deck(&files, ENTRY, fonts.as_ref());
        if let Some(kept) = kept
            && let Err(e) = write_back(input, &kept, &outcome.changed, Language::default())
        {
            eprintln!("typeslides check: {e}");
            return ExitCode::FAILURE;
        }
        if !args.json {
            print_fixes(&outcome.fixes, Language::default());
        }
        finish(&outcome, &outcome.check, args.json)
    } else {
        let run = run_kept(input, &files, fonts.as_ref(), &selection);
        let report = validated(&files, fonts.as_ref(), run);
        finish(&report, &report, args.json)
    }
}

/// The check of the deck in `folder`, its texts taken from the measurements an earlier run
/// kept in the folder ([`KeptMeasures`]) and the measurements of this one kept there for the
/// next.
fn run_kept(
    folder: &str,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    selection: &VariantSelection,
) -> Run {
    let Some(mut kept) = KeptMeasures::open(folder, selection) else {
        return run_variant(files, ENTRY, fonts, selection);
    };
    let run = run_variant_with(files, ENTRY, fonts, selection, &mut kept.texts);
    kept.keep("check");
    run
}

/// Prints `answer` as JSON, or `report` as text, and exits 1 when `report` does not pass.
fn finish(answer: &impl Serialize, report: &CheckReport, json: bool) -> ExitCode {
    if json {
        if let Err(e) = print_json(answer) {
            eprintln!("typeslides check: {e}");
            return ExitCode::FAILURE;
        }
    } else {
        print_report(report, Language::default());
    }
    if report.passes() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use typecore_registry::{Applicability, Code, Fix, FixKind};

    use super::*;

    #[test]
    fn a_fix_line_words_the_fix_in_the_language_asked_for() {
        let result = FixResult {
            diagnostic: Diagnostic::new(Code::ALL[0], "a finding"),
            fix: Fix::new(
                FixKind::RENAME_PROP,
                &[("prop", "colour"), ("name", "color")],
                Vec::new(),
                Applicability::MachineApplicable,
            ),
            applied: true,
            differences: Vec::new(),
            brought_in: Vec::new(),
            unjudged: None,
        };
        let korean = fix_line(&result, Language::Korean);
        assert!(
            korean.contains("속성 이름 바꾸기: colour → color"),
            "{korean}"
        );
        let english = fix_line(&result, Language::English);
        assert!(english.contains(result.fix.title()), "{english}");
    }
}
