//! `typeslides kit check` and `typeslides kit apply` (`docs/design/component-model.md`, 「키트」): checking a
//! kit folder as an app checks a kit it installs, and applying a kit, or no kit, to a deck as
//! one edit through the same check as `typeslides edit`. Every line either command prints for a
//! person is a resource of `strings/<tag>/kit.ftl` in the language `--ui-language` names, the
//! reasons a kit is `kit-invalid` among them; the JSON answer and the diagnostics are not.

use std::process::ExitCode;

use serde::Serialize;
use typecore_doc::Files;
use typecore_registry::Diagnostic;
use typeslides_doc::{ENTRY, build, evaluate};
use typeslides_lang::{
    EditRequest, InstalledKit, KitAnswers, KitApplyPlan, KitCallChange, KitCheck, KitScope,
    KitTarget, install_kit, kit_apply_edits, kit_apply_plan,
};
use typeslides_registry::Registry;
use typeslides_registry::kits::KitFinding;
use typeslides_registry::package::{Finding, kit_strings};

use crate::args::{ArgError, Args, deck, print_json};
use crate::check::diagnostic_line;
use crate::edit::apply_request;
use crate::fonts::app_fonts;
use crate::help::asked;
use crate::kit_list::{self, list};
use crate::strings::Language;

/// How many lines the help text of each command has.
const CHECK_HELP_LINES: usize = 5;
const APPLY_HELP_LINES: usize = 8;

/// The help text of `typeslides kit <command>`.
fn help(language: Language, command: &str, lines: usize) -> String {
    (1..=lines)
        .map(|n| language.say(&format!("kit-help-{command}-{n}"), &[]))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The language and the parsed arguments of `typeslides kit <command>`, or the exit code of the help
/// text and of a usage mistake already printed.
pub fn begin(
    args: &[String],
    command: &'static str,
    help_lines: usize,
    valued: &[&str],
    switches: &[&str],
    words: usize,
) -> Result<(Language, Args), ExitCode> {
    let help = |language: Language| help(language, command, help_lines);
    if asked(args) {
        say!("{}", help(Language::of_args(args).unwrap_or_default()));
        return Err(ExitCode::SUCCESS);
    }
    let language = match Language::of_args(args) {
        Ok(l) => l,
        Err(tag) => {
            eprintln!(
                "{}",
                Language::default().say("kit-error-language", &[("value", &tag)])
            );
            return Err(ExitCode::from(2));
        }
    };
    let usage = |reason: String| {
        eprintln!(
            "{}\n\n{}",
            language.say(
                "kit-error-usage",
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
                language.say("kit-error-unknown-option", &[("option", &option)]),
            ));
        }
        Err(ArgError::NeedsValue(option)) => {
            return Err(usage(
                language.say("kit-error-needs-value", &[("option", &option)]),
            ));
        }
    };
    if parsed.words.len() != words {
        return Err(usage(
            language.say(&format!("kit-error-needs-{command}"), &[]),
        ));
    }
    Ok((language, parsed))
}

/// `typeslides kit <command> ...`; `--help` without a command prints the help of each.
pub fn run(args: &[String]) -> ExitCode {
    let language = Language::of_args(args).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("check") => check(&args[1..]),
        Some("apply") => apply(&args[1..]),
        Some("list") => list(&args[1..]),
        _ if asked(args) => {
            let texts = [
                help(language, "check", CHECK_HELP_LINES),
                help(language, "apply", APPLY_HELP_LINES),
                help(language, "list", kit_list::HELP_LINES),
            ];
            say!("{}", texts.join("\n\n"));
            ExitCode::SUCCESS
        }
        _ => {
            let reason = language.say("kit-error-needs-command", &[]);
            let values = [("command", "kit"), ("reason", reason.as_str())];
            eprintln!("{}", language.say("kit-error", &values));
            ExitCode::from(2)
        }
    }
}

/// Tells why `command` did not do its work.
pub fn fail(language: Language, command: &str, reason: &str) -> ExitCode {
    let values = [("command", command), ("reason", reason)];
    eprintln!("{}", language.say("kit-error", &values));
    ExitCode::FAILURE
}

/// A finding's text in `language`: its reason's message with the finding's values.
fn finding_line(language: Language, f: &KitFinding) -> String {
    let values: Vec<(&str, &str)> = f
        .values
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    language.say(
        "kit-finding",
        &[
            ("file", &f.file),
            (
                "reason",
                &language.say(&format!("kit-reason-{}", f.reason.as_str()), &values),
            ),
        ],
    )
}

/// What `typeslides kit check --json` prints.
#[derive(Serialize)]
struct CheckReport<'c> {
    #[serde(flatten)]
    check: &'c KitCheck,
    /// The screen text the kit's records name and its strings lack, as warnings.
    text: Vec<Diagnostic>,
    installs: bool,
}

fn text_diagnostics(kit: &InstalledKit) -> Vec<Diagnostic> {
    kit_strings(&kit.kit)
        .iter()
        .map(Finding::diagnostic)
        .collect()
}

/// Reads the kit folder `folder` and checks it as an app installs it.
fn installed(command: &str, folder: &str) -> Result<(InstalledKit, Files), String> {
    let files = deck(command, folder)?;
    let fonts = app_fonts(command)?;
    Ok((
        install_kit(Registry::shared(), &files, fonts.as_ref()),
        files,
    ))
}

fn print_check(kit: &InstalledKit, text: &[Diagnostic], language: Language) {
    let check = &kit.check;
    for f in &check.findings {
        say!("{}", finding_line(language, f));
    }
    for d in &check.designs {
        let key = if d.passes {
            "kit-design-passes"
        } else {
            "kit-design-fails"
        };
        say!(
            "{}",
            language.say(key, &[("component", &d.component), ("design", &d.design)])
        );
        for diagnostic in &d.diagnostics {
            say!("{}", diagnostic_line(language, diagnostic));
        }
    }
    for diagnostic in text {
        say!("{}", diagnostic_line(language, diagnostic));
    }
    let failing = check.designs.iter().filter(|d| !d.passes).count();
    say!(
        "{}",
        language.say(
            if check.installs() {
                "kit-check-installs"
            } else {
                "kit-check-refused"
            },
            &[
                ("findings", &check.findings.len().to_string()),
                ("failing", &failing.to_string()),
                ("designs", &check.designs.len().to_string()),
                ("warnings", &text.len().to_string()),
            ],
        )
    );
}

/// `typeslides kit check <kit-folder> [--json]`: reads the kit and reports what its records break
/// (`kit-invalid`), what each design's conformance checks find on a scratch deck of the kit's
/// master, and the screen text its strings lack (`library-text-missing` warnings). Writes
/// nothing; exits 1 when the kit does not install or a design fails.
pub fn check(args: &[String]) -> ExitCode {
    let (language, args) = match begin(args, "check", CHECK_HELP_LINES, &[], &[], 1) {
        Ok(started) => started,
        Err(code) => return code,
    };
    let (kit, _) = match installed("kit check", &args.words[0]) {
        Ok(k) => k,
        Err(e) => {
            return fail(language, "kit check", &e);
        }
    };
    let text = text_diagnostics(&kit);
    if args.json {
        let report = CheckReport {
            check: &kit.check,
            text,
            installs: kit.check.installs(),
        };
        if let Err(e) = print_json(&report) {
            return fail(language, "kit check", &e);
        }
    } else {
        print_check(&kit, &text, language);
    }
    let failing = kit.check.designs.iter().any(|d| !d.passes);
    if kit.check.installs() && !failing {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_plan(plan: &KitApplyPlan, language: Language) {
    let kit = plan
        .kit
        .clone()
        .unwrap_or_else(|| language.say("kit-none", &[]));
    say!(
        "{}",
        language.say("kit-plan-kit", &[("kit", &kit), ("master", &plan.master)])
    );
    for s in &plan.slides {
        let key = if s.exact {
            "kit-plan-slide"
        } else {
            "kit-plan-slide-nearest"
        };
        say!(
            "{}",
            language.say(
                key,
                &[("slide", &s.slide), ("from", &s.from), ("to", &s.to)]
            )
        );
        for p in s.placeholders.iter().filter(|p| p.paired.is_none()) {
            say!(
                "{}",
                language.say("kit-plan-unpaired", &[("element", &p.element)])
            );
        }
    }
    for c in &plan.calls {
        let line = match &c.change {
            KitCallChange::Swap => language.say(
                "kit-plan-swap",
                &[
                    ("element", &c.element),
                    ("from", &c.from),
                    ("to", c.to.as_deref().unwrap_or_default()),
                ],
            ),
            KitCallChange::NoKitDesign => language.say(
                "kit-plan-no-design",
                &[("element", &c.element), ("component", &c.component)],
            ),
            KitCallChange::NeedsContract { update, version } => language.say(
                "kit-plan-needs-contract",
                &[
                    ("element", &c.element),
                    ("component", &c.component),
                    ("update", update),
                    ("version", &version.to_string()),
                ],
            ),
        };
        say!("{}", line);
        if !c.hidden.is_empty() {
            say!(
                "{}",
                language.say("kit-plan-hidden", &[("roles", &c.hidden.join(", "))])
            );
        }
        if !c.removed.is_empty() {
            say!(
                "{}",
                language.say("kit-plan-removed", &[("settings", &c.removed.join(", "))])
            );
        }
    }
    for color in &plan.colors {
        say!(
            "{}",
            language.say(
                "kit-plan-color",
                &[
                    ("element", &color.element),
                    ("prop", &color.prop),
                    ("color", &color.color)
                ],
            )
        );
    }
    for kit in &plan.removes {
        say!("{}", language.say("kit-plan-removes", &[("kit", kit)]));
    }
}

/// Whether applying `plan` changes the deck.
fn changes(plan: &KitApplyPlan) -> bool {
    !plan.slides.is_empty()
        || !plan.removes.is_empty()
        || plan.calls.iter().any(|c| c.change == KitCallChange::Swap)
}

/// `typeslides kit apply <deck-folder> (<kit-folder> | --none) [--master <key>] [--check] [--json]`:
/// applies the kit (or no kit) to the deck, over its every slide or those on the master
/// `--master` names, as one edit kept through the same check as `typeslides edit`. A kit that does not
/// install is refused with what it breaks. With `--check` the plan is printed and nothing is
/// written, and the exit code is 1 when applying would change the deck.
pub fn apply(args: &[String]) -> ExitCode {
    let none = args.iter().any(|a| a == "--none");
    let (language, args) = match begin(
        args,
        "apply",
        APPLY_HELP_LINES,
        &["--master"],
        &["--check", "--none"],
        if none { 1 } else { 2 },
    ) {
        Ok(started) => started,
        Err(code) => return code,
    };
    let fail = |e: String| {
        eprintln!(
            "{}",
            language.say("kit-error", &[("command", "kit apply"), ("reason", &e)])
        );
        ExitCode::FAILURE
    };
    let folder = &args.words[0];
    let (files, fonts) = match (deck("kit apply", folder), app_fonts("kit apply")) {
        (Ok(files), Ok(fonts)) => (files, fonts),
        (Err(e), _) | (_, Err(e)) => return fail(e),
    };
    let kit = if none {
        None
    } else {
        match installed("kit apply", &args.words[1]) {
            Ok((kit, _)) => Some(kit),
            Err(e) => return fail(e),
        }
    };
    if let Some(kit) = &kit
        && !kit.check.installs()
    {
        for f in &kit.check.findings {
            eprintln!("{}", finding_line(language, f));
        }
        return fail(language.say("kit-error-refused", &[]));
    }
    let target = match &kit {
        Some(kit) => KitTarget::Kit(kit),
        None => KitTarget::None,
    };
    let scope = match args.value("--master") {
        Some(master) => KitScope::Master {
            master: master.to_string(),
        },
        None => KitScope::Deck,
    };
    let run = || -> Result<bool, String> {
        let registry = Registry::shared();
        let tree = evaluate(&files, ENTRY).map_err(|e| e.to_string())?.root;
        let built = build(&files, ENTRY, fonts.as_ref()).map_err(|e| e.to_string())?;
        let plan = kit_apply_plan(
            registry,
            &files,
            &tree,
            &built,
            target,
            &scope,
            fonts.as_ref(),
        )
        .map_err(|e| e.to_string())?;
        if args.json && args.has("--check") {
            print_json(&plan)?;
        } else if !args.json {
            print_plan(&plan, language);
        }
        if args.has("--check") {
            return Ok(!changes(&plan));
        }
        let edits = kit_apply_edits(
            registry,
            &files,
            &tree,
            target,
            &plan,
            &KitAnswers::default(),
        )
        .map_err(|e| e.to_string())?;
        if edits.is_empty() {
            return Ok(true);
        }
        apply_request(
            folder,
            &files,
            fonts.as_ref(),
            &EditRequest::source(edits),
            args.json,
            language,
        )
    };
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => fail(e),
    }
}

#[cfg(test)]
mod tests {
    use typeslides_registry::kits::KitReason;

    use super::*;
    use crate::kit_list::HELP_LINES;

    /// The message keys a source file names: its string literals shaped like a key of
    /// `strings/<tag>/kit.ftl`.
    fn keys_in(source: &str) -> Vec<String> {
        source
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|piece| piece.starts_with("kit-"))
            .filter(|piece| !piece.ends_with('-') && !piece.contains([' ', '{', '.', '/']))
            .map(str::to_string)
            .collect()
    }

    fn used() -> Vec<String> {
        let mut used = keys_in(include_str!("kit.rs"));
        used.extend(keys_in(include_str!("kit_list.rs")));
        for n in 1..=HELP_LINES {
            used.push(format!("kit-help-list-{n}"));
        }
        for n in 1..=CHECK_HELP_LINES {
            used.push(format!("kit-help-check-{n}"));
        }
        for n in 1..=APPLY_HELP_LINES {
            used.push(format!("kit-help-apply-{n}"));
        }
        used.extend(
            ["check", "apply", "list", "command"]
                .iter()
                .map(|c| format!("kit-error-needs-{c}")),
        );
        used.extend(
            KitReason::ALL
                .iter()
                .map(|r| format!("kit-reason-{}", r.as_str())),
        );
        used.sort();
        used.dedup();
        used
    }

    #[test]
    fn every_message_the_commands_use_is_in_every_language() {
        let used = used();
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
    fn every_kit_message_of_the_resources_is_used() {
        let used = used();
        for key in Language::English
            .keys()
            .into_iter()
            .filter(|k| k.starts_with("kit-"))
        {
            assert!(used.iter().any(|u| u == key), "{key} is never printed");
        }
    }

    #[test]
    fn each_reason_states_the_values_its_finding_names_in_every_language() {
        for reason in KitReason::ALL {
            let template = reason.template();
            let names: Vec<&str> = template
                .split('{')
                .skip(1)
                .filter_map(|p| p.split_once('}').map(|(n, _)| n))
                .collect();
            for language in Language::ALL {
                let text = language.say(&format!("kit-reason-{}", reason.as_str()), &[]);
                for name in &names {
                    assert!(
                        text.contains(&format!("{{{name}}}")),
                        "kit-reason-{} in {language:?} does not state {{{name}}}: {text}",
                        reason.as_str()
                    );
                }
            }
        }
    }

    #[test]
    fn the_code_holds_no_text_for_a_person() {
        let source = include_str!("kit.rs");
        let code = source.split("#[cfg(test)]").next().expect("the code");
        let code = [code, include_str!("kit_list.rs")].concat();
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
