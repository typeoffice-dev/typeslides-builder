//! `typeslides upgrade-components` and `typeslides check-designs`: moving a deck to the newest versions of the
//! library components it calls (`docs/design/deck-inputs.md`, the versions of library
//! components) and checking a library package (`docs/design/component-model.md`, the library
//! package and screen text). Every line either command prints for a person is a resource of
//! `strings/<tag>/versions.ftl`, in the language `--ui-language` names; the JSON answer and
//! the diagnostics are not.

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;
use typecore_doc::is_module;
use typecore_lang::Edits;
use typecore_lang::ast::AstEdit;
use typecore_registry::{Diagnostic, Severity, SourceEdit};
use typeslides_author::renamed_imports;
use typeslides_doc::{ENTRY, deck_config, evaluate};
use typeslides_lang::{
    ComponentUpgrade, EditRequest, ManualSite, updatable_components, upgrade_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::package::generate;

use crate::args::{ArgError, Args, deck, print_json};
use crate::check::diagnostic_line;
use crate::edit::apply_request;
use crate::fonts::app_fonts;
use crate::strings::Language;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// How many lines the help text of each command has.
const UPGRADE_HELP_LINES: usize = 6;
const DESIGNS_HELP_LINES: usize = 5;

/// What the two commands share: the language, the parsed arguments, or the exit code of the
/// help text and of a usage mistake already printed.
fn begin(
    args: &[String],
    command: &'static str,
    help_lines: usize,
    valued: &[&str],
    switches: &[&str],
) -> Result<(Language, Args), ExitCode> {
    let help = |language: Language| {
        (1..=help_lines)
            .map(|n| language.say(&format!("versions-help-{command}-{n}"), &[]))
            .collect::<Vec<_>>()
            .join("\n")
    };
    if args.iter().any(|a| a == "--help" || a == "-h") {
        say!("{}", help(Language::of_args(args).unwrap_or_default()));
        return Err(ExitCode::SUCCESS);
    }
    let language = match Language::of_args(args) {
        Ok(l) => l,
        Err(tag) => {
            eprintln!(
                "{}",
                Language::default().say("versions-error-language", &[("value", &tag)])
            );
            return Err(ExitCode::from(2));
        }
    };
    let usage = |reason: String| {
        eprintln!(
            "{}\n\n{}",
            language.say(
                "versions-error-usage",
                &[("command", command), ("reason", &reason)]
            ),
            help(language)
        );
        ExitCode::from(2)
    };
    let mut valued = valued.to_vec();
    valued.push("--ui-language");
    let parsed = match Args::parse_typed(args, &valued, switches) {
        Ok(a) => a,
        Err(ArgError::Unknown(option)) => {
            return Err(usage(
                language.say("versions-error-unknown-option", &[("option", &option)]),
            ));
        }
        Err(ArgError::NeedsValue(option)) => {
            return Err(usage(
                language.say("versions-error-needs-value", &[("option", &option)]),
            ));
        }
    };
    if parsed.words.len() != 1 {
        return Err(usage(
            language.say(&format!("versions-error-needs-{command}"), &[]),
        ));
    }
    Ok((language, parsed))
}

/// What `--check --json` prints: each component's update.
#[derive(Serialize)]
struct UpgradeReport<'u> {
    upgrades: &'u [ComponentUpgrade],
}

fn print_upgrade(u: &ComponentUpgrade, language: Language) {
    say!(
        "{}",
        language.say(
            "versions-upgrade-contract",
            &[
                ("component", &u.component),
                ("from", &u.from.to_string()),
                ("to", &u.to.to_string()),
            ],
        )
    );
    for d in &u.designs {
        say!(
            "{}",
            language.say(
                "versions-upgrade-design",
                &[
                    ("design", &d.design),
                    ("from", &d.from.to_string()),
                    ("to", &d.to.to_string()),
                ],
            )
        );
    }
    for change in &u.changes {
        say!(
            "{}",
            language.say("versions-upgrade-change", &[("change", change)])
        );
    }
    for ManualSite {
        element,
        prop,
        reason,
    } in &u.manual
    {
        say!(
            "{}",
            language.say(
                "versions-upgrade-manual",
                &[("element", element), ("prop", prop), ("reason", reason)],
            )
        );
    }
}

/// `typeslides upgrade-components <deck-folder> [--component <name>] [--check] [--json]`: moves the
/// deck to the newest version of each library component it calls that has one (or of the
/// component named), through the same check as `typeslides edit`. With `--check` nothing is written
/// and the exit code is 1 when an update is waiting.
pub fn upgrade(args: &[String]) -> ExitCode {
    let (language, args) = match begin(
        args,
        "upgrade",
        UPGRADE_HELP_LINES,
        &["--component"],
        &["--check"],
    ) {
        Ok(started) => started,
        Err(code) => return code,
    };
    let folder = &args.words[0];
    let (files, fonts) = match (
        deck("upgrade-components", folder),
        app_fonts("upgrade-components"),
    ) {
        (Ok(files), Ok(fonts)) => (files, fonts),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };
    let run = || -> Result<bool, String> {
        // A deck that imports TypeSlides's package names imports TypeSlides' first.
        let renamed: Vec<SourceEdit> = files
            .iter()
            .filter(|(path, _)| is_module(path))
            .filter_map(|(path, bytes)| {
                Some(renamed_imports(path, std::str::from_utf8(bytes).ok()?))
            })
            .flatten()
            .collect();
        if !renamed.is_empty() && !args.json {
            say!(
                "{}",
                language.say(
                    "versions-upgrade-imports",
                    &[("count", &renamed.len().to_string())]
                )
            );
        }
        if args.has("--check") && !renamed.is_empty() && !args.json {
            return Ok(false);
        }
        let files = if renamed.is_empty() || args.has("--check") {
            files.clone()
        } else {
            let request = EditRequest {
                edits: Edits::Source(renamed),
                expect: None,
            };
            if !apply_request(
                folder,
                &files,
                fonts.as_ref(),
                &request,
                args.json,
                language,
            )? {
                return Ok(false);
            }
            deck("upgrade-components", folder)?
        };
        let registry = Registry::shared();
        let evaluated = evaluate(&files, ENTRY).map_err(|e| e.to_string())?;
        let pins = deck_config(&files).map(|c| c.library).unwrap_or_default();
        let names = match args.value("--component") {
            Some(name) => vec![name.to_string()],
            None => updatable_components(registry, &evaluated.root, &pins),
        };
        let mut upgrades = Vec::new();
        for name in &names {
            upgrades.push(
                upgrade_edits(registry, &files, &evaluated.root, name, None)
                    .map_err(|e| e.to_string())?,
            );
        }
        upgrades.retain(|u| !u.edits.is_empty() || !u.manual.is_empty());
        if args.json && args.has("--check") {
            print_json(&UpgradeReport {
                upgrades: &upgrades,
            })?;
        } else if !args.json {
            for u in &upgrades {
                print_upgrade(u, language);
            }
        }
        if args.has("--check") {
            return Ok(upgrades.is_empty());
        }
        let edits: Vec<AstEdit> = upgrades.iter().flat_map(|u| u.edits.clone()).collect();
        if edits.is_empty() {
            return Ok(true);
        }
        let request = EditRequest {
            edits: Edits::Ast(edits),
            expect: None,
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
        Err(e) => {
            eprintln!(
                "{}",
                language.say(
                    "versions-error",
                    &[("command", "upgrade-components"), ("reason", &e)]
                )
            );
            ExitCode::FAILURE
        }
    }
}

/// What `typeslides check-designs --json` prints.
#[derive(Serialize)]
struct DesignsReport {
    diagnostics: Vec<Diagnostic>,
    errors: usize,
    warnings: usize,
}

/// `typeslides check-designs <package-folder> [--json]`: reads the package the way the generate
/// step of `packages/library` does and reports each check it fails, without writing
/// anything: a screen text that does not match the package's records is a
/// `library-text-missing` warning (its `expected` the language and the message key), any
/// other failure `library-invalid` with the check's name as `actual`. Exits 1 when a check
/// that is an error fails.
pub fn check_designs(args: &[String]) -> ExitCode {
    let (language, args) = match begin(args, "designs", DESIGNS_HELP_LINES, &[], &[]) {
        Ok(started) => started,
        Err(code) => return code,
    };
    let natives = Registry::new(&PRESENTATION_COMPONENTS).native_designs();
    let diagnostics: Vec<Diagnostic> = match generate(Path::new(&args.words[0]), &natives) {
        Ok(_) => Vec::new(),
        Err(findings) => findings.iter().map(|f| f.diagnostic()).collect(),
    };
    let errors = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let warnings = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .count();
    if args.json {
        let report = DesignsReport {
            diagnostics,
            errors,
            warnings,
        };
        if let Err(e) = print_json(&report) {
            eprintln!(
                "{}",
                language.say(
                    "versions-error",
                    &[("command", "check-designs"), ("reason", &e)]
                )
            );
            return ExitCode::FAILURE;
        }
    } else {
        for d in &diagnostics {
            say!("{}", diagnostic_line(language, d));
            if !d.expected.is_empty() {
                say!(
                    "{}",
                    language.say(
                        "versions-designs-expected",
                        &[("expected", &d.expected.join(", "))]
                    )
                );
            }
        }
        say!(
            "{}",
            language.say(
                "versions-designs-summary",
                &[
                    ("errors", &errors.to_string()),
                    ("warnings", &warnings.to_string())
                ],
            )
        );
    }
    if errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The message keys a source file names: its string literals shaped like a key of
    /// `strings/<tag>/versions.ftl`.
    fn keys_in(source: &str) -> Vec<String> {
        source
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|piece| piece.starts_with("versions-"))
            .filter(|piece| !piece.ends_with('-') && !piece.contains([' ', '{', '.']))
            .map(str::to_string)
            .collect()
    }

    fn used() -> Vec<String> {
        let mut used = keys_in(include_str!("versions.rs"));
        for n in 1..=UPGRADE_HELP_LINES {
            used.push(format!("versions-help-upgrade-{n}"));
        }
        for n in 1..=DESIGNS_HELP_LINES {
            used.push(format!("versions-help-designs-{n}"));
        }
        used.extend(
            ["upgrade", "designs"]
                .iter()
                .map(|c| format!("versions-error-needs-{c}")),
        );
        used.sort();
        used.dedup();
        used
    }

    #[test]
    fn every_message_the_commands_use_is_in_every_language() {
        let used = used();
        assert!(used.len() > 15, "{used:?}");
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
    fn every_version_message_of_the_resources_is_used() {
        let used = used();
        for key in Language::English
            .keys()
            .into_iter()
            .filter(|k| k.starts_with("versions-"))
        {
            assert!(used.iter().any(|u| u == key), "{key} is never printed");
        }
    }

    #[test]
    fn the_code_holds_no_text_for_a_person() {
        let source = include_str!("versions.rs");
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
