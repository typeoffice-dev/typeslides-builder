//! `typeslides diff`: the element difference between two decks, or a PPTX that came back from
//! PowerPoint as edits of the deck it was exported from (`docs/design/deck-inputs.md`).

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::ValueOrigin;
use typecore_lang::QueryError;
use typecore_registry::Node;
use typeslides_doc::{ENTRY, ElementName, ImportForm, ImportOptions, import_against};
use typeslides_lang::{BuildSources, built, deck_diff_of, pptx_changes, run};

use crate::args::{Args, deck, is_presentation_file, print_json, usage};
use crate::fonts::app_fonts;

/// `typeslides diff <deck-a> <deck-b | file.pptx> [--json]`.
pub fn diff(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &[], &[]) {
        Ok(a) => a,
        Err(e) => return usage("diff", &e),
    };
    let [first, second] = args.words.as_slice() else {
        return usage("diff", "needs <deck-a> and <deck-b | file.pptx>");
    };
    let fonts = match app_fonts("diff") {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let built_of = |files: &Files| -> Result<(Built, Node), QueryError> {
        built(run(files, ENTRY, fonts.as_ref()))
    };
    let now_files = match deck("diff", first) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let now = match built_of(&now_files) {
        Ok(b) => b,
        Err(e) => return failed(&args, &e),
    };
    let returned = is_presentation_file(Path::new(second));
    if returned {
        let bytes = match std::fs::read(second) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("typeslides diff: cannot read {second}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let options = ImportOptions {
            form: ImportForm::Literal,
            fonts: fonts.clone(),
            ..ImportOptions::default()
        };
        let imported = match import_against(&bytes, &now.0, &options) {
            Ok(i) => i,
            Err(e) => {
                eprintln!("typeslides diff: {second}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let back = match built_of(&imported.files) {
            Ok(b) => b,
            Err(e) => return failed(&args, &e),
        };
        let changes = pptx_changes(
            &BuildSources {
                files: &now_files,
                built: &now.0,
                tree: &now.1,
            },
            &BuildSources {
                files: &imported.files,
                built: &back.0,
                tree: &back.1,
            },
        );
        return match changes {
            Ok(changes) => answer(&args, &changes, |c| {
                for e in &c.edits {
                    say!("edit {}", serde_json::to_string(e).unwrap_or_default());
                }
                for (path, from) in &c.files {
                    say!("file {path} <- {from}");
                }
                for u in &c.unmappable {
                    say!(
                        "unmappable {} {} {}: {:?}",
                        u.slide,
                        u.element
                            .as_ref()
                            .and_then(|e| e.key.as_deref().or(e.element.as_deref()))
                            .unwrap_or(""),
                        u.field.as_ref().map(|f| f.path.0.as_str()).unwrap_or(""),
                        u.reason
                    );
                }
            }),
            Err(e) => failed(&args, &e),
        };
    }
    let after_files = match deck("diff", second) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let after = match built_of(&after_files) {
        Ok(b) => b,
        Err(e) => return failed(&args, &e),
    };
    let diff = deck_diff_of(
        &now.0,
        &BuildSources {
            files: &after_files,
            built: &after.0,
            tree: &after.1,
        },
    );
    answer(&args, &diff, |d| {
        if let Some(order) = &d.order {
            say!(
                "order {} -> {}",
                order.before.join(","),
                order.after.join(",")
            );
        }
        for s in &d.slides {
            say!("slide {} {:?}", s.slide, s.change);
            let name = |e: &ElementName| {
                e.key
                    .clone()
                    .or_else(|| e.element.clone())
                    .unwrap_or_else(|| e.component.clone())
            };
            for e in &s.added {
                say!("  added {}", name(e));
            }
            for e in &s.removed {
                say!("  removed {}", name(e));
            }
            for e in &s.changed {
                if e.moved.is_some() {
                    say!("  moved {}", name(&e.after));
                }
                for f in &e.fields {
                    say!(
                        "  changed {} {}: {:?} -> {:?}{}",
                        name(&e.after),
                        f.difference.path,
                        f.difference.left,
                        f.difference.right,
                        origin_text(f.origin.as_ref())
                    );
                }
            }
            for f in &s.fields {
                say!(
                    "  slide {}: {:?} -> {:?}",
                    f.difference.path,
                    f.difference.left,
                    f.difference.right
                );
            }
        }
    })
}

/// Where a value came from, as a text line ends with it.
fn origin_text(origin: Option<&ValueOrigin>) -> String {
    match origin {
        Some(ValueOrigin::Literal { written, uses, .. }) => {
            format!(" (literal at {written}, used {uses})")
        }
        Some(ValueOrigin::Data { written }) => format!(" (data read at {written})"),
        Some(ValueOrigin::Variant { file, key }) => format!(" (variant {file} {key})"),
        Some(other) => format!(" ({other:?})"),
        None => String::new(),
    }
}

/// Prints `value` as JSON with `--json`, else as `text` writes it.
fn answer<T: Serialize>(args: &Args, value: &T, text: impl FnOnce(&T)) -> ExitCode {
    if args.json {
        if let Err(e) = print_json(value) {
            eprintln!("typeslides diff: {e}");
            return ExitCode::FAILURE;
        }
    } else {
        text(value);
    }
    ExitCode::SUCCESS
}

/// Reports why a deck has no answer, as JSON too with `--json`.
fn failed(args: &Args, e: &QueryError) -> ExitCode {
    if args.json {
        let _ = print_json(e);
    }
    eprintln!("typeslides diff: {e}");
    ExitCode::FAILURE
}
