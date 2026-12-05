//! `typeslides migrate-designs <deck-folder> [--check] [--ui-language en|ko] [--json]`: every alias
//! tag of a deck written as its component's tag and design through the edit check
//! (`docs/design/component-model.md`, 「원문 형식」). `--check` lists the calls and writes
//! nothing.

use std::process::ExitCode;

use serde::Serialize;
use typecore_lang::Rekeyed;
use typeslides_doc::{ENTRY, evaluate};
use typeslides_lang::{EditRequest, Migrated, apply_edit, migrate_designs};
use typeslides_registry::Registry;

use crate::args::{deck, print_json};
use crate::check::write_back;
use crate::fonts::app_fonts;
use crate::strings::Language;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// What `--json` prints.
#[derive(Serialize)]
struct Report<'m> {
    migrated: &'m [Migrated],
    rekeyed: &'m [Rekeyed],
    /// Whether the files were written: false with `--check` and when the edit is refused.
    written: bool,
    /// The files written, by deck path.
    changed: Vec<String>,
}

/// The help text of the command in `language`.
fn help(language: Language) -> String {
    (1..=5)
        .map(|n| language.say(&format!("migrate-help-{n}"), &[]))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The deck folder and whether `--check` and `--json` are given.
fn parse(args: &[String], language: Language) -> Result<(String, bool, bool), String> {
    let (mut folder, mut check, mut json) = (None, false, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--json" => json = true,
            "--ui-language" => {
                rest.next();
            }
            other if other.starts_with("--") => {
                return Err(language.say("migrate-error-unknown-option", &[("option", other)]));
            }
            other => {
                if folder.replace(other.to_string()).is_some() {
                    return Err(language.say("migrate-error-needs-deck", &[]));
                }
            }
        }
    }
    let folder = folder.ok_or_else(|| language.say("migrate-error-needs-deck", &[]))?;
    Ok((folder, check, json))
}

pub fn run(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        say!("{}", help(Language::of_args(args).unwrap_or_default()));
        return ExitCode::SUCCESS;
    }
    let language = match Language::of_args(args) {
        Ok(l) => l,
        Err(tag) => {
            eprintln!(
                "{}",
                Language::default().say("migrate-error-language", &[("value", &tag)])
            );
            return ExitCode::from(2);
        }
    };
    let (folder, check, json) = match parse(args, language) {
        Ok(p) => p,
        Err(reason) => {
            eprintln!(
                "{}\n\n{}",
                language.say("migrate-error-usage", &[("reason", &reason)]),
                help(language)
            );
            return ExitCode::from(2);
        }
    };
    let failed = |reason: String| {
        eprintln!("{}", language.say("migrate-error", &[("reason", &reason)]));
        ExitCode::FAILURE
    };
    let (files, fonts) = match (
        deck("migrate-designs", &folder),
        app_fonts("migrate-designs"),
    ) {
        (Ok(files), Ok(fonts)) => (files, fonts),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let tree = match evaluate(&files, ENTRY) {
        Ok(e) => e.root,
        Err(e) => return failed(e.to_string()),
    };
    let migration = match migrate_designs(&Registry::new(&PRESENTATION_COMPONENTS), &files, &tree) {
        Ok(m) => m,
        Err(e) => return failed(e.to_string()),
    };
    let print_rows = || {
        for m in &migration.migrated {
            say!(
                "{}",
                language.say(
                    "migrate-row",
                    &[
                        ("file", &m.file),
                        ("line", &m.line.to_string()),
                        ("alias", &m.alias),
                        ("component", &m.component),
                        ("design", &m.design),
                    ],
                )
            );
        }
        for k in &migration.rekeyed {
            say!(
                "{}",
                language.say("migrate-key", &[("from", &k.from), ("to", &k.to)])
            );
        }
    };
    if check || migration.migrated.is_empty() {
        if json {
            let report = Report {
                migrated: &migration.migrated,
                rekeyed: &migration.rekeyed,
                written: false,
                changed: Vec::new(),
            };
            if let Err(e) = print_json(&report) {
                return failed(e);
            }
        } else if migration.migrated.is_empty() {
            say!("{}", language.say("migrate-none", &[]));
        } else {
            print_rows();
            let count = migration.migrated.len().to_string();
            say!("{}", language.say("migrate-checked", &[("count", &count)]));
        }
        return ExitCode::SUCCESS;
    }
    let request = EditRequest::source(migration.edits.clone());
    let (outcome, kept) = match apply_edit(&files, ENTRY, fonts.as_ref(), &request, None) {
        Ok(o) => o,
        Err(e) => return failed(e.to_string()),
    };
    if let Some(kept) = &kept
        && let Err(e) = write_back(&folder, kept, &outcome.changed, language)
    {
        return failed(e);
    }
    if json {
        let report = Report {
            migrated: &migration.migrated,
            rekeyed: &migration.rekeyed,
            written: kept.is_some(),
            changed: outcome.changed.clone(),
        };
        if let Err(e) = print_json(&report) {
            return failed(e);
        }
    } else if outcome.accepted {
        print_rows();
        let files = outcome.changed.join(", ");
        say!("{}", language.say("migrate-written", &[("files", &files)]));
    } else {
        say!("{}", language.say("migrate-refused", &[]));
        for d in &outcome.refused_by {
            say!("{:?}: {d}", d.severity);
        }
    }
    if outcome.accepted {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
