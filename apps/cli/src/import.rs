//! `typeslides import`: a PPTX written as a deck folder, restructured by default
//! (`docs/design/import-restructuring.md`).

use std::path::Path;
use std::process::ExitCode;

use serde::Deserialize;
use typecore_doc::write_deck_file;
use typeslides_doc::{ImportForm, ImportOptions, KeyRules, import_pptx_with_options};

use crate::args::{Args, usage};
use crate::fonts::app_fonts;

/// The import settings file (`--settings <file.json>`): what a project decides about the
/// decks it imports, and about the cleanup items of what it imported (`typeslides suggest`).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Settings {
    /// Whole-name globs of the shape names a generator gives (`Rectangle *`): such a shape
    /// takes its key from its position.
    #[serde(default)]
    generated_names: Vec<String>,
    /// Whole-name globs of the shape names `--drop-names` takes out.
    #[serde(default)]
    drop_names: Vec<String>,
    /// The share of the basic form's printed size a library call's residue stays under.
    residue_ratio: Option<f64>,
    /// How many times a prop value repeats before it becomes a shared constant.
    repeat: Option<usize>,
    /// How many times an element form repeats before it becomes a component of the deck.
    form_repeat: Option<usize>,
    /// How far the gaps and lines of a run may differ for a layout cleanup item, as a length
    /// (`0.1cm`), where the deck policy states no `alignmentTolerance`.
    pub(crate) layout_tolerance: Option<String>,
}

/// The settings file `--settings` names, or the defaults where none is named.
pub(crate) fn settings(command: &str, args: &Args) -> Result<Settings, String> {
    match args.value("--settings") {
        None => Ok(Settings::default()),
        Some(path) => std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))
            .map_err(|e| format!("typeslides {command}: {path}: {e}")),
    }
}

/// `typeslides import <in.pptx> <deck-folder> [--literal | --strict | --applied] [--template]
/// [--settings <file>]
/// [--drop-proofing] [--theme-colours] [--merge-cards] [--drop-names]`.
pub fn import(args: &[String]) -> ExitCode {
    let args = match Args::parse(
        args,
        &["--settings"],
        &[
            "--literal",
            "--strict",
            "--applied",
            "--template",
            "--drop-proofing",
            "--theme-colours",
            "--merge-cards",
            "--drop-names",
        ],
    ) {
        Ok(a) => a,
        Err(e) => return usage("import", &e),
    };
    let [input, folder] = args.words.as_slice() else {
        return usage("import", "needs <in.pptx> <deck-folder>");
    };
    let forms = ["--literal", "--strict", "--applied"];
    if forms.iter().filter(|f| args.has(f)).count() > 1 {
        return usage(
            "import",
            "--literal, --strict and --applied are three forms; give one",
        );
    }
    let settings = match settings("import", &args) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let fonts = match app_fonts("import") {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut options = ImportOptions {
        form: if args.has("--literal") {
            ImportForm::Literal
        } else if args.has("--strict") {
            ImportForm::Package
        } else if args.has("--applied") {
            ImportForm::Applied
        } else {
            ImportForm::Identity
        },
        keys: KeyRules {
            generated_names: settings.generated_names,
            ..KeyRules::default()
        },
        template: args.has("--template"),
        fonts,
        ..ImportOptions::default()
    };
    options.normalise.proofing = args.has("--drop-proofing");
    options.normalise.theme_colours = args.has("--theme-colours");
    options.normalise.merge_cards = args.has("--merge-cards");
    if args.has("--drop-names") {
        if settings.drop_names.is_empty() {
            return usage(
                "import",
                "--drop-names takes its patterns from --settings dropNames",
            );
        }
        options.normalise.names = settings.drop_names;
    }
    if let Some(r) = settings.residue_ratio {
        options.residue_ratio = r;
    }
    if let Some(n) = settings.repeat {
        options.repeat = n;
    }
    if let Some(n) = settings.form_repeat {
        options.form_repeat = n;
    }
    write(input, folder, &options)
}

fn write(input: &str, folder: &str, options: &ImportOptions) -> ExitCode {
    let bytes = match std::fs::read(input) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("typeslides import: cannot read {input}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let imported = match import_pptx_with_options(&bytes, options) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("typeslides import: {e}");
            return ExitCode::FAILURE;
        }
    };
    let root = Path::new(folder);
    if let Err(e) = std::fs::create_dir_all(root) {
        eprintln!("typeslides import: cannot create {}: {e}", root.display());
        return ExitCode::FAILURE;
    }
    for (path, content) in &imported.files {
        let target = root.join(path);
        if let Err(e) = write_deck_file(root, path, content) {
            eprintln!("typeslides import: cannot write {}: {e}", target.display());
            return ExitCode::FAILURE;
        }
    }
    for line in &imported.findings {
        eprintln!("typeslides import: read: {line}");
    }
    for line in &imported.dropped {
        eprintln!("typeslides import: left out: {line}");
    }
    for line in &imported.warnings {
        eprintln!("typeslides import: warning: {line}");
    }
    for line in &imported.problems {
        eprintln!("typeslides import: not written as components: {line}");
    }
    // The package is reported, not refused: the deck folder holds what it read.
    for d in &imported.diagnostics {
        eprintln!("typeslides import: {d}");
    }
    if options.form != ImportForm::Literal {
        for line in imported.report.to_string().lines() {
            eprintln!("typeslides import: restructured: {line}");
        }
    }
    ExitCode::SUCCESS
}
