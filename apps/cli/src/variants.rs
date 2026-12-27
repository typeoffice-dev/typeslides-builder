//! `typeslides export` in document variants and `typeslides variants` (`docs/design/deck-inputs.md`,
//! 「내보내기와 질의」).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use typecore_doc::Files;
use typecore_doc::variants::variant_settings;
use typecore_font::AppFonts;
use typecore_registry::variants::VariantChoices;
use typeslides_doc::PRESENTATION_VARIANTS;
use typeslides_doc::variants_report;
use typeslides_doc::{
    DeckConfig, DeckModel, ENTRY, EmbedFonts, VariantSelection, build_variant, deck_config,
    export_name, write_pptx_at, write_pptx_embedding,
};
use typeslides_pptx::SavedAt;

use crate::args::{Args, deck, print_json, usage, write_output};
use crate::fonts::{app_fonts, installed_warnings};
use crate::saved_at::{OPTION, saved_at};

/// The selection `--variant` names; every default without it.
pub fn selection_of(command: &str, args: &Args) -> Result<VariantSelection, ExitCode> {
    match args.value("--variant") {
        Some(text) => VariantSelection::parse(text).map_err(|e| usage(command, &e)),
        None => Ok(VariantSelection::default()),
    }
}

/// `typeslides export <deck-folder> <out.pptx | folder> [--variant <axis>=<option>,...] [--all-variants]
/// [--embed-fonts used|all] [--saved-at <time>]`.
pub fn export(args: &[String]) -> ExitCode {
    let args = match Args::parse(
        args,
        &["--variant", "--embed-fonts", OPTION],
        &["--all-variants"],
    ) {
        Ok(a) => a,
        Err(e) => return usage("export", &e),
    };
    let [folder, out] = args.words.as_slice() else {
        return usage("export", "needs <deck-folder> <out.pptx>");
    };
    if args.has("--all-variants") && args.value("--variant").is_some() {
        return usage(
            "export",
            "--all-variants exports every selection; leave --variant out",
        );
    }
    let selection = match selection_of("export", &args) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let (files, fonts) = match (deck("export", folder), app_fonts("export")) {
        (Ok(files), Ok(fonts)) => (files, fonts),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let embed = match embed_mode(&args, &files) {
        Ok(e) => e,
        Err(code) => return code,
    };
    let at = match saved_at(args.value(OPTION)) {
        Ok(at) => at,
        Err(given) => {
            let why = format!(
                "{OPTION} takes a time in UTC to the second, 2026-01-02T03:04:05Z, not `{given}`"
            );
            return usage("export", &why);
        }
    };
    let deck_name = Path::new(folder)
        .canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "deck".to_string());
    if args.has("--all-variants") {
        let settings = match settings(&files) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("typeslides export: {e}");
                return ExitCode::FAILURE;
            }
        };
        let dir = PathBuf::from(out);
        let mut failed = false;
        for chosen in settings.combinations() {
            let target = dir.join(export_name(&deck_name, &settings, &chosen));
            failed |= write_one(
                &files,
                fonts.as_ref(),
                &chosen,
                (embed, at),
                Path::new(folder),
                &target,
            ) != ExitCode::SUCCESS;
        }
        return if failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }
    // A folder takes the selection's file name.
    let target = if Path::new(out).is_dir() {
        let settings = match settings(&files) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("typeslides export: {e}");
                return ExitCode::FAILURE;
            }
        };
        Path::new(out).join(export_name(&deck_name, &settings, &selection))
    } else {
        PathBuf::from(out)
    };
    write_one(
        &files,
        fonts.as_ref(),
        &selection,
        (embed, at),
        Path::new(folder),
        &target,
    )
}

/// The embedding `--embed-fonts` names, else the deck config's `embedFonts`; none embeds
/// nothing past the faces the deck lists itself.
fn embed_mode(args: &Args, files: &Files) -> Result<Option<EmbedFonts>, ExitCode> {
    if let Some(text) = args.value("--embed-fonts") {
        return EmbedFonts::parse(text)
            .map(Some)
            .ok_or_else(|| usage("export", "--embed-fonts takes `used` or `all`"));
    }
    match deck_config(files) {
        Ok(config) => Ok(config.embed_fonts),
        Err(e) => {
            eprintln!("typeslides export: {e}");
            Err(ExitCode::FAILURE)
        }
    }
}

/// The deck's variant options, or why the settings do not read.
fn settings(files: &Files) -> Result<VariantChoices, String> {
    let config: DeckConfig = deck_config(files).map_err(|d| d.to_string())?;
    variant_settings(files, &PRESENTATION_VARIANTS, config.variants.as_ref())
        .map(|settings| settings.choices())
        .map_err(|d| d.to_string())
}

/// Builds the deck in `selection` and writes it to `target` with the faces `embed` says, saved at
/// `at`; what does not refuse the build is reported on stderr.
fn write_one(
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    selection: &VariantSelection,
    (embed, at): (Option<EmbedFonts>, SavedAt),
    deck: &Path,
    target: &Path,
) -> ExitCode {
    let named = if selection.is_default() {
        String::new()
    } else {
        format!(" ({selection})")
    };
    let built = match build_variant(files, ENTRY, fonts, selection) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("typeslides export{named}: {e}");
            return ExitCode::FAILURE;
        }
    };
    for d in &built.diagnostics {
        eprintln!("typeslides export{named}: {d}");
    }
    let deck_model = DeckModel::of(&built);
    for line in installed_warnings(&deck_model.layout.installed, "laid out") {
        eprintln!("typeslides export{named}: warning: {line}");
    }
    let written = match embed {
        Some(mode) => write_pptx_embedding(&built, files, fonts, mode, Some(at)).map(|(e, _)| e),
        None => write_pptx_at(&built, Some(at)),
    };
    let exported = match written {
        Ok(e) => e,
        Err(e) => {
            eprintln!("typeslides export{named}: {e}");
            return ExitCode::FAILURE;
        }
    };
    for line in &exported.warnings {
        eprintln!("typeslides export{named}: warning: {line}");
    }
    match write_output(deck, target, &exported.bytes) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!(
                "typeslides export{named}: cannot write {}: {e}",
                target.display()
            );
            ExitCode::FAILURE
        }
    }
}

/// `typeslides variants <deck-folder> [--json]`: the axes and options, each option's values and
/// translations, the keys that find no literal, and the paragraphs untranslated or translated
/// from a text that changed. Exits 1 when the settings or a file is invalid.
pub fn variants(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &[], &[]) {
        Ok(a) => a,
        Err(e) => return usage("variants", &e),
    };
    let [folder] = args.words.as_slice() else {
        return usage("variants", "needs <deck-folder>");
    };
    let files = match deck("variants", folder) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let report = variants_report(&files);
    if args.json {
        if let Err(e) = print_json(&report) {
            eprintln!("typeslides variants: {e}");
            return ExitCode::FAILURE;
        }
    } else {
        for axis in &report.axes {
            say!("{}", axis.axis);
            for o in &axis.options {
                say!(
                    "  {} ({}): {} values, {} translations, {} unresolved, {} untranslated, {} stale",
                    o.id,
                    o.label,
                    o.values,
                    o.texts,
                    o.unresolved.len(),
                    o.missing.len(),
                    o.stale.len()
                );
            }
        }
        for d in &report.diagnostics {
            say!("{:?}: {d}", d.severity);
        }
    }
    if report.diagnostics.iter().any(|d| d.is_error()) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
