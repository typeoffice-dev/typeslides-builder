//! `typeslides edit`: edits kept only when they bring in no new mistake and change only what they
//! expect. Every line the command prints for a person is a resource of `strings/<tag>/
//! edit.ftl`, in the language `--ui-language` names; the JSON answer, the diagnostics and
//! the library errors it carries are not.

use std::io::Read as _;
use std::path::Path;
use std::process::ExitCode;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::Files;
use typecore_lang::Edits;
use typecore_lang::ast::{AstEdit, lower};
use typecore_registry::Node;
use typeslides_doc::{ENTRY, SourceEdit, build_evaluated, deck_config, evaluate, read_folder};
use typeslides_lang::{
    ContentCache, EditRequest, LayoutChoice, apply_edit, hidden_content_with, layout_change_edits,
    layout_change_plan, swap_component_edits, swap_design_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::DeckComponents;

use crate::args::{ArgError, Args, print_json};
use crate::check::{diagnostic_line, failure_line, print_fixes, print_report, write_back};
use crate::fonts::app_fonts_detail;
use crate::help::asked;
use crate::strings::Language;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// What `typeslides edit` is asked for.
enum Requested {
    /// The edit request of a file, or stdin for `-`.
    Edits(String),
    /// The design swap of the call at an element path.
    Design { element: String, design: String },
    /// The content the design of the call at an element path does not draw.
    Hidden(String),
    /// The swap of the call at an element path to another component.
    Component {
        element: String,
        target: String,
        design: Option<String>,
    },
    /// The layout change of the slide at an element path, with the treatments of a file.
    Layout {
        element: String,
        layout: String,
        choices: Option<String>,
    },
    /// The plan of a layout change, editing nothing.
    LayoutPlan { element: String, layout: String },
}

/// The help text of the command in `language`.
fn help(language: Language) -> String {
    (1..=HELP_LINES)
        .map(|n| language.say(&format!("edit-help-{n}"), &[]))
        .collect::<Vec<_>>()
        .join("\n")
}

/// How many lines the help text has.
const HELP_LINES: usize = 11;

/// A usage mistake: the reason, the command's help and the exit code 2.
fn usage_error(language: Language, reason: &str) -> ExitCode {
    eprintln!(
        "{}\n\n{}",
        language.say("edit-error-usage", &[("reason", reason)]),
        help(language)
    );
    ExitCode::from(2)
}

/// The request of a swap: its edits lowered, with the variant-file edits that rekey what it
/// renames, in one patch.
fn with_rekeys(
    files: &Files,
    tree: &Node,
    edits: &[AstEdit],
    rekeys: Vec<SourceEdit>,
) -> Result<EditRequest, String> {
    let mut lowered = lower(&SLIDES_LANG, files, Some(tree), edits).map_err(|e| e.to_string())?;
    lowered.extend(rekeys);
    Ok(EditRequest::source(lowered))
}

/// The text of a file, or of stdin for `-`.
fn read_text(path: &str, language: Language) -> Result<String, String> {
    let read = |reason: std::io::Error| {
        if path == "-" {
            language.say("edit-error-read-stdin", &[("reason", &reason.to_string())])
        } else {
            language.say(
                "edit-error-read-file",
                &[("path", path), ("reason", &reason.to_string())],
            )
        }
    };
    if path == "-" {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).map_err(read)?;
        Ok(text)
    } else {
        std::fs::read_to_string(path).map_err(read)
    }
}

/// The treatments of a layout change: a file, or stdin for `-`, holding a list of
/// [`LayoutChoice`].
fn read_choices(path: &str, language: Language) -> Result<Vec<LayoutChoice>, String> {
    let text = read_text(path, language)?;
    serde_json::from_str(&text).map_err(|e| {
        language.say(
            "edit-error-not-treatments",
            &[("path", path), ("reason", &e.to_string())],
        )
    })
}

/// The request of `--edits`: a file, or stdin for `-`, holding an [`EditRequest`] or a bare
/// list of source edits.
fn read_edits(path: &str, language: Language) -> Result<EditRequest, String> {
    let text = read_text(path, language)?;
    serde_json::from_str::<EditRequest>(&text)
        .or_else(|_| serde_json::from_str::<Vec<SourceEdit>>(&text).map(EditRequest::source))
        .map_err(|e| {
            language.say(
                "edit-error-not-request",
                &[("path", path), ("reason", &e.to_string())],
            )
        })
}

/// `typeslides edit <deck-folder> --edits <file.json | -> [--json]`: exits 1 when the edits are
/// refused, leaving the files as they were. A request's `expect.content` is the path of
/// the original PPTX, read from the working directory.
///
/// `typeslides edit <deck-folder> --element <path> --design <design> [--json]` swaps the design of
/// the library call at the element path through the same check
/// (`docs/design/component-model.md`, 「바꾸기」), and `--element <path> --hidden` prints the
/// content the call's design does not draw and the designs that draw it, editing nothing.
/// `--element <path> --component <target> [--design <design>]` swaps the call to another
/// component its contract declares a role mapping to, and `--element <slide> --layout <id>
/// [--choices <file.json | ->]` changes a slide's layout, `--plan` printing the pairs and
/// treatments instead. `--ui-language en|ko` words what is printed for a person, and
/// `--help` prints the options in that language.
pub fn edit(args: &[String]) -> ExitCode {
    if asked(args) {
        say!("{}", help(Language::of_args(args).unwrap_or_default()));
        return ExitCode::SUCCESS;
    }
    let language = match Language::of_args(args) {
        Ok(l) => l,
        Err(tag) => {
            eprintln!(
                "{}",
                Language::default().say("edit-error-language", &[("value", &tag)])
            );
            return ExitCode::from(2);
        }
    };
    let args = match Args::parse_typed(
        args,
        &[
            "--edits",
            "--element",
            "--design",
            "--component",
            "--layout",
            "--choices",
            "--ui-language",
        ],
        &["--hidden", "--plan"],
    ) {
        Ok(a) => a,
        Err(e) => {
            let reason = match e {
                ArgError::Unknown(option) => {
                    language.say("edit-error-unknown-option", &[("option", &option)])
                }
                ArgError::NeedsValue(option) => {
                    language.say("edit-error-needs-value", &[("option", &option)])
                }
            };
            return usage_error(language, &reason);
        }
    };
    let needs = language.say("edit-error-needs", &[]);
    let [folder] = args.words.as_slice() else {
        return usage_error(language, &needs);
    };
    let what = match (
        args.value("--edits"),
        args.value("--element"),
        args.value("--design"),
        args.has("--hidden"),
        args.value("--component"),
        args.value("--layout"),
    ) {
        (Some(edits), None, None, false, None, None) => Requested::Edits(edits.to_string()),
        (None, Some(element), Some(design), false, None, None) => Requested::Design {
            element: element.to_string(),
            design: design.to_string(),
        },
        (None, Some(element), None, true, None, None) => Requested::Hidden(element.to_string()),
        (None, Some(element), design, false, Some(target), None) => Requested::Component {
            element: element.to_string(),
            target: target.to_string(),
            design: design.map(str::to_string),
        },
        (None, Some(element), None, false, None, Some(layout)) if args.has("--plan") => {
            Requested::LayoutPlan {
                element: element.to_string(),
                layout: layout.to_string(),
            }
        }
        (None, Some(element), None, false, None, Some(layout)) => Requested::Layout {
            element: element.to_string(),
            layout: layout.to_string(),
            choices: args.value("--choices").map(str::to_string),
        },
        _ => return usage_error(language, &needs),
    };
    let failed = |reason: &str| {
        eprintln!("{}", language.say("edit-error", &[("reason", reason)]));
        ExitCode::FAILURE
    };
    let files = match read_folder(Path::new(folder)) {
        Ok(files) => files,
        Err(e) => {
            return failed(&language.say(
                "edit-error-read-deck",
                &[("folder", folder), ("reason", &e.to_string())],
            ));
        }
    };
    let fonts = match app_fonts_detail() {
        Ok(fonts) => fonts,
        Err(e) => {
            return failed(&language.say("edit-error-fonts", &[("reason", &e)]));
        }
    };
    if let Requested::Hidden(element) = &what {
        let hidden = evaluate(&files, ENTRY)
            .map_err(|e| e.to_string())
            .and_then(|e| {
                let pins = deck_config(&files).map(|c| c.library).unwrap_or_default();
                let registry = Registry::new(&PRESENTATION_COMPONENTS);
                let deck = DeckComponents::of_files(&registry, &files);
                hidden_content_with(&registry, Some(&*deck), &e.root, element, &pins)
                    .map_err(|e| e.to_string())
            });
        return match hidden {
            Ok(h) => {
                if args.json {
                    if let Err(e) = print_json(&h) {
                        return failed(&e);
                    }
                } else {
                    say!(
                        "{}",
                        language.say(
                            "edit-hidden-head",
                            &[("component", &h.component), ("design", &h.design)],
                        )
                    );
                    for path in &h.hidden {
                        say!("{}", language.say("edit-hidden-row", &[("path", path)]));
                    }
                    if !h.drawn_by.is_empty() {
                        say!(
                            "{}",
                            language.say(
                                "edit-hidden-drawn-by",
                                &[("designs", &h.drawn_by.join(", "))]
                            )
                        );
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => failed(&e),
        };
    }
    if let Requested::LayoutPlan { element, layout } = &what {
        let plan = evaluate(&files, ENTRY)
            .map_err(|e| e.to_string())
            .and_then(|e| {
                let built =
                    build_evaluated(&e, &files, fonts.as_ref()).map_err(|e| e.to_string())?;
                layout_change_plan(&built, &files, &e.root, element, layout)
                    .map_err(|e| e.to_string())
            });
        return match plan {
            Ok(plan) => {
                if args.json {
                    if let Err(e) = print_json(&plan) {
                        return failed(&e);
                    }
                } else {
                    say!(
                        "{}",
                        language.say("edit-plan-head", &[("from", &plan.from), ("to", &plan.to)])
                    );
                    for c in &plan.placeholders {
                        match &c.paired {
                            Some(p) => say!(
                                "{}",
                                language.say(
                                    "edit-plan-paired",
                                    &[
                                        ("element", &c.element),
                                        ("type", &p.type_),
                                        ("idx", &p.idx.unwrap_or_default().to_string()),
                                    ],
                                )
                            ),
                            None => say!(
                                "{}",
                                language.say(
                                    "edit-plan-unpaired",
                                    &[
                                        ("element", &c.element),
                                        ("count", &c.treatments.len().to_string()),
                                    ],
                                )
                            ),
                        }
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => failed(&e),
        };
    }
    let run = || -> Result<bool, String> {
        let request = match &what {
            Requested::Edits(edits) => read_edits(edits, language)?,
            Requested::Design { element, design } => {
                let evaluated = evaluate(&files, ENTRY).map_err(|e| e.to_string())?;
                let registry = Registry::new(&PRESENTATION_COMPONENTS);
                let deck = DeckComponents::of_files(&registry, &files);
                let swap = swap_design_edits(
                    &registry,
                    Some(&*deck),
                    &files,
                    &evaluated.root,
                    element,
                    design,
                )
                .map_err(|e| e.to_string())?;
                for path in &swap.hidden {
                    say!(
                        "{}",
                        language.say("edit-swap-hidden", &[("target", &swap.to), ("path", path)])
                    );
                }
                for prop in &swap.removed {
                    say!(
                        "{}",
                        language.say("edit-swap-removed-design", &[("prop", prop)])
                    );
                }
                for k in &swap.rekeyed {
                    say!(
                        "{}",
                        language.say(
                            "edit-swap-key",
                            &[("file", &k.file), ("from", &k.from), ("to", &k.to)],
                        )
                    );
                }
                with_rekeys(&files, &evaluated.root, &swap.edits, swap.rekeys)?
            }
            Requested::Component {
                element,
                target,
                design,
            } => {
                let evaluated = evaluate(&files, ENTRY).map_err(|e| e.to_string())?;
                let registry = Registry::new(&PRESENTATION_COMPONENTS);
                let swap = swap_component_edits(
                    &registry,
                    &DeckComponents::of_files(&registry, &files),
                    &files,
                    &evaluated.root,
                    element,
                    target,
                    design.as_deref(),
                )
                .map_err(|e| e.to_string())?;
                if let Some(warning) = &swap.warning {
                    say!(
                        "{}",
                        language.say(
                            "edit-swap-warning",
                            &[("component", &swap.component), ("warning", warning)],
                        )
                    );
                }
                for path in &swap.hidden {
                    say!(
                        "{}",
                        language.say(
                            "edit-swap-hidden",
                            &[("target", &swap.target), ("path", path)],
                        )
                    );
                }
                for prop in &swap.dropped {
                    say!("{}", language.say("edit-swap-dropped", &[("prop", prop)]));
                }
                for prop in &swap.removed {
                    say!("{}", language.say("edit-swap-removed", &[("prop", prop)]));
                }
                for k in &swap.rekeyed {
                    say!(
                        "{}",
                        language.say(
                            "edit-swap-key",
                            &[("file", &k.file), ("from", &k.from), ("to", &k.to)],
                        )
                    );
                }
                with_rekeys(&files, &evaluated.root, &swap.edits, swap.rekeys)?
            }
            Requested::Layout {
                element,
                layout,
                choices,
            } => {
                let evaluated = evaluate(&files, ENTRY).map_err(|e| e.to_string())?;
                let built = build_evaluated(&evaluated, &files, fonts.as_ref())
                    .map_err(|e| e.to_string())?;
                let plan = layout_change_plan(&built, &files, &evaluated.root, element, layout)
                    .map_err(|e| e.to_string())?;
                let choices = match choices {
                    Some(path) => read_choices(path, language)?,
                    None => Vec::new(),
                };
                let edits = layout_change_edits(&evaluated.root, &plan, &choices)
                    .map_err(|e| e.to_string())?;
                EditRequest {
                    edits: Edits::Ast(edits),
                    expect: None,
                }
            }
            Requested::Hidden(_) | Requested::LayoutPlan { .. } => {
                return Err(language.say("edit-error-nothing", &[]));
            }
        };
        apply_request(
            folder,
            &files,
            fonts.as_ref(),
            &request,
            args.json,
            language,
        )
    };
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => failed(&e),
    }
}

/// Applies `request` to a copy of the deck `files` of `folder`, keeping it only when the check
/// passes, writes the kept files back and prints what came of it (JSON when `json`).
/// `Ok(false)` when the edits are refused.
pub(crate) fn apply_request(
    folder: &str,
    files: &Files,
    fonts: Option<&std::sync::Arc<typecore_font::AppFonts>>,
    request: &EditRequest,
    json: bool,
    language: Language,
) -> Result<bool, String> {
    let mut cache = ContentCache::default();
    let content = match request.expect.as_ref().and_then(|e| e.content.as_deref()) {
        Some(pptx) => {
            let bytes = std::fs::read(pptx).map_err(|e| {
                language.say(
                    "edit-error-read-file",
                    &[("path", pptx), ("reason", &e.to_string())],
                )
            })?;
            Some(cache.summary(&bytes).map_err(|e| e.to_string())?.clone())
        }
        None => None,
    };
    let (outcome, kept) =
        apply_edit(files, ENTRY, fonts, request, content.as_ref()).map_err(|e| e.to_string())?;
    if let Some(kept) = kept {
        write_back(folder, &kept, &outcome.changed, language)?;
    }
    if json {
        print_json(&outcome)?;
    } else if outcome.accepted {
        say!(
            "{}",
            language.say("edit-kept", &[("files", &outcome.changed.join(", "))])
        );
        if let Some(diff) = &outcome.diff {
            for c in &diff.changed {
                say!(
                    "{}",
                    language.say(
                        "edit-changed",
                        &[("name", &c.name), ("fields", &c.fields.join(", "))],
                    )
                );
            }
            for name in &diff.added {
                say!("{}", language.say("edit-added", &[("name", name)]));
            }
            for name in &diff.removed {
                say!("{}", language.say("edit-removed", &[("name", name)]));
            }
            for d in &diff.closed {
                say!(
                    "{}",
                    language.say("edit-closed", &[("detail", &d.to_string())])
                );
            }
        }
        print_fixes(&outcome.fixes, language);
        print_report(&outcome.check, language);
    } else {
        say!("{}", language.say("edit-refused", &[]));
        for d in &outcome.refused_by {
            say!("{}", diagnostic_line(language, d));
        }
        for d in &outcome.unexpected {
            say!(
                "{}",
                language.say("edit-unexpected", &[("detail", &d.to_string())])
            );
        }
        if let Some(failure) = &outcome.check.failure {
            say!("{}", failure_line(language, failure));
        }
    }
    Ok(outcome.accepted)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The message keys a source file names: its string literals shaped like a key of
    /// `strings/<tag>/edit.ftl`.
    fn keys_in(source: &str) -> Vec<String> {
        source
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|piece| {
                ["edit-", "report-", "fix-"]
                    .iter()
                    .any(|prefix| piece.starts_with(prefix))
                    || *piece == "write-error"
            })
            .filter(|piece| !piece.ends_with('-') && !piece.contains([' ', '{', '.']))
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn every_message_the_command_uses_is_in_every_language() {
        let mut used = keys_in(include_str!("edit.rs"));
        used.extend(keys_in(include_str!("check.rs")));
        used.extend((1..=HELP_LINES).map(|n| format!("edit-help-{n}")));
        used.sort();
        used.dedup();
        assert!(used.len() > 40, "{used:?}");
        for language in Language::ALL {
            let keys = language.keys();
            for key in &used {
                assert!(keys.contains(&key.as_str()), "{key} in {language:?}");
                assert!(
                    !language.say(key, &[]).trim().is_empty(),
                    "{key} in {language:?}"
                );
            }
        }
    }

    #[test]
    fn every_edit_message_of_the_resources_is_used() {
        let mut used = keys_in(include_str!("edit.rs"));
        used.extend(keys_in(include_str!("check.rs")));
        used.extend((1..=HELP_LINES).map(|n| format!("edit-help-{n}")));
        for key in Language::English.keys().into_iter().filter(|k| {
            ["edit-", "report-", "fix-"]
                .iter()
                .any(|prefix| k.starts_with(prefix))
                || *k == "write-error"
        }) {
            assert!(used.iter().any(|u| u == key), "{key} is never printed");
        }
    }

    #[test]
    fn the_edit_code_holds_no_text_for_a_person() {
        let source = include_str!("edit.rs");
        let code = source.split("#[cfg(test)]").next().expect("the code");
        for opener in ["say!(", "eprintln!("] {
            for (at, _) in code.match_indices(opener) {
                let rest = code[at + opener.len()..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else {
                    continue;
                };
                let literal = rest
                    .split('"')
                    .next()
                    .expect("a literal")
                    .replace("\\n", "");
                assert!(
                    !literal.chars().any(|c| c.is_ascii_alphabetic()),
                    "{opener}\"{literal}\" is text for a person; make it a resource"
                );
            }
        }
    }
}
