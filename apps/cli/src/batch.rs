//! `typeslides batch`: one deck file for each row of a data file (`docs/design/deck-inputs.md`,
//! 「일괄 생성」). The checking and the incremental builds are `typecore_lang::batch`;
//! this file reads the folder, writes the files and prints the report.

use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_lang::batch::{
    BatchOptions, BatchReport, BatchSink, FileOutcome, OutputFormat, RowStatus,
    out_inside_folder_problem,
};
use typecore_registry::batch::BatchExisting;
use typecore_registry::{Code, Diagnostic};
use typeslides_doc::{DeckModel, Severity, read_folder, write_pptx};
use typeslides_lang::{batch, batch_format};
use typeslides_registry::batch::{BATCH, BatchFile, BatchFormat};

use crate::args::print_json;
use crate::fonts::app_fonts;
use crate::render::deck_pdf;
use crate::strings::Language;

/// The command's arguments.
struct Cli {
    deck: String,
    options: BatchOptions,
    json: bool,
}

/// The words after a flag, up to the next flag.
fn words<'a>(rest: &mut std::iter::Peekable<std::slice::Iter<'a, String>>) -> Vec<String> {
    let mut out = Vec::new();
    while let Some(word) = rest.peek() {
        if word.starts_with("--") {
            break;
        }
        out.push((*word).clone());
        rest.next();
    }
    out
}

/// The value of `option`: the word after it.
fn take(
    rest: &mut std::iter::Peekable<std::slice::Iter<'_, String>>,
    option: &str,
    language: Language,
) -> Result<String, String> {
    rest.next()
        .cloned()
        .ok_or_else(|| language.say("batch-error-option-value", &[("option", option)]))
}

fn parse(args: &[String], language: Language) -> Result<Cli, String> {
    let mut deck = None;
    let mut options = BatchOptions::default();
    let mut json = false;
    let mut rest = args.iter().peekable();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--check" => options.check = true,
            "--ui-language" => {
                take(&mut rest, "--ui-language", language)?;
            }
            "--rows" => {
                let text = take(&mut rest, "--rows", language)?;
                let bad = || language.say("batch-error-rows", &[("value", &text)]);
                let (from, to) = text.split_once('-').ok_or_else(bad)?;
                let (from, to) = (
                    from.trim().parse::<usize>().map_err(|_| bad())?,
                    to.trim().parse::<usize>().map_err(|_| bad())?,
                );
                if from > to {
                    return Err(bad());
                }
                options.rows = Some((from, to));
            }
            "--existing" => {
                let text = take(&mut rest, "--existing", language)?;
                options.existing = Some(match text.as_str() {
                    "overwrite" => BatchExisting::Overwrite,
                    "skip" => BatchExisting::Skip,
                    _ => {
                        return Err(language.say("batch-error-existing", &[("value", &text)]));
                    }
                });
            }
            "--out" => options.out = Some(take(&mut rest, "--out", language)?),
            "--only" => options.only = words(&mut rest),
            "--include-held" => options.include_held = words(&mut rest),
            other if other.starts_with("--") => {
                return Err(language.say("batch-error-unknown-option", &[("option", other)]));
            }
            other => {
                if deck.replace(other.to_string()).is_some() {
                    return Err(language.say("batch-error-needs-deck", &[]));
                }
            }
        }
    }
    let deck = deck.ok_or_else(|| language.say("batch-error-needs-deck", &[]))?;
    Ok(Cli {
        deck,
        options,
        json,
    })
}

/// The help text of the command in `language`.
pub fn help(language: Language) -> String {
    (1..=13)
        .map(|n| language.say(&format!("batch-help-{n}"), &[]))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `path` made absolute and cleaned of `.` and `..`, with the part that exists resolved
/// through symbolic links, so a link into the deck folder is a folder inside it.
fn resolved(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    for part in absolute.components() {
        match part {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            other => clean.push(other.as_os_str()),
        }
    }
    let mut missing = Vec::new();
    let mut base = clean.clone();
    while !base.exists() {
        match base.file_name().map(|n| n.to_os_string()) {
            Some(name) => missing.push(name),
            None => return clean,
        }
        base.pop();
    }
    let mut out = base.canonicalize().unwrap_or(base);
    out.extend(missing.iter().rev());
    out
}

/// Writes files into a folder.
struct Folder {
    dir: PathBuf,
    fonts: Option<Arc<AppFonts>>,
}

impl BatchSink for Folder {
    fn exists(&mut self, file: &str) -> bool {
        self.dir.join(file).exists()
    }

    fn write(
        &mut self,
        file: &str,
        format: OutputFormat,
        built: &Built,
        files: &Files,
        faces: &mut DocumentFaces,
    ) -> Result<(), String> {
        let deck_model = DeckModel::of(built);
        let format = batch_format(format)
            .ok_or_else(|| format!("`{}` is no format a deck is written in", format.name))?;
        let bytes = match format {
            BatchFormat::Pptx => write_pptx(built).map_err(|e| e.to_string())?.bytes,
            BatchFormat::Pdf => deck_pdf(&deck_model.deck, files, self.fonts.as_ref(), faces)?,
        };
        if bytes.is_empty() {
            return Err("the file would be empty".into());
        }
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("cannot create {}: {e}", self.dir.display()))?;
        let target = self.dir.join(file);
        std::fs::write(&target, bytes)
            .map_err(|e| format!("cannot write {}: {e}", target.display()))
    }
}

fn severity(s: Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

fn status_key(status: RowStatus) -> &'static str {
    match status {
        RowStatus::Ok => "batch-status-ok",
        RowStatus::Held => "batch-status-held",
        RowStatus::Error => "batch-status-error",
    }
}

fn problem_line(language: Language, d: &Diagnostic) -> String {
    let title = language.say(&format!("batch-code-{}", d.code), &[]);
    let line = language.say(
        "batch-problem",
        &[
            ("severity", severity(d.severity)),
            ("code", d.code.as_str()),
            ("message", &d.message),
        ],
    );
    match &d.source {
        Some(at) => format!("{line}\n  {}:{}:{} {title}", at.file, at.line, at.column),
        None => format!("{line}\n  {title}"),
    }
}

fn print_text(report: &BatchReport, language: Language, check: bool) {
    for d in &report.problems {
        say!("{}", problem_line(language, d));
    }
    if !report.out.is_empty() && !check {
        say!("{}", language.say("batch-out", &[("out", &report.out)]));
    }
    for row in &report.rows {
        let status = language.say(status_key(row.status), &[]);
        say!(
            "{}",
            language.say(
                "batch-row",
                &[
                    ("row", &row.row.to_string()),
                    ("key", &row.key),
                    ("variant", &row.variant),
                    ("status", &status),
                ],
            )
        );
        for d in row
            .diagnostics
            .iter()
            .filter(|d| d.severity != Severity::Info)
        {
            let slide = d.page.as_ref().map_or(String::new(), |s| {
                format!("{} ", language.say("batch-slide", &[("slide", s)]))
            });
            say!(
                "  {}",
                language.say(
                    "batch-diagnostic",
                    &[
                        ("severity", severity(d.severity)),
                        ("code", d.code.as_str()),
                        ("slide", &slide),
                        ("message", &d.message),
                    ],
                )
            );
        }
        if let Some(failure) = &row.failure {
            say!("  {failure}");
        }
        for file in &row.files {
            let outcome = match &file.outcome {
                FileOutcome::Written => language.say("batch-outcome-written", &[]),
                FileOutcome::Skipped => language.say("batch-outcome-skipped", &[]),
                FileOutcome::Failed { reason } => {
                    language.say("batch-outcome-failed", &[("reason", reason)])
                }
            };
            say!(
                "  {}",
                language.say("batch-file", &[("name", &file.name), ("outcome", &outcome)])
            );
        }
    }
    if report.rows.is_empty() {
        return;
    }
    let count = |s: RowStatus| report.rows.iter().filter(|r| r.status == s).count();
    let line = if check {
        language.say(
            "batch-summary-check",
            &[
                ("rows", &report.rows.len().to_string()),
                ("ok", &count(RowStatus::Ok).to_string()),
                ("held", &count(RowStatus::Held).to_string()),
                ("error", &count(RowStatus::Error).to_string()),
            ],
        )
    } else {
        language.say(
            "batch-summary",
            &[
                ("rows", &report.rows.len().to_string()),
                ("written", &report.written.to_string()),
                ("skipped", &report.skipped.to_string()),
                ("not_made", &report.not_made.to_string()),
            ],
        )
    };
    say!("{line}");
}

/// `typeslides batch <deck-folder> [--check] [--rows <from>-<to>] [--only <key>...]
/// [--existing overwrite|skip] [--out <folder>] [--include-held <key>...]
/// [--ui-language en|ko] [--json]`.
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
                Language::default().say("batch-error-language", &[("value", &tag)])
            );
            return ExitCode::from(2);
        }
    };
    let cli = match parse(args, language) {
        Ok(cli) => cli,
        Err(reason) => {
            eprintln!(
                "{}\n\n{}",
                language.say("batch-error-usage", &[("reason", &reason)]),
                help(language)
            );
            return ExitCode::from(2);
        }
    };
    let root = Path::new(&cli.deck);
    let mut files = match read_folder(root) {
        Ok(f) => f,
        Err(e) => {
            eprintln!(
                "{}",
                language.say(
                    "batch-error-deck",
                    &[("folder", &cli.deck), ("reason", &e.to_string())]
                )
            );
            return ExitCode::FAILURE;
        }
    };
    // The settings file is a hidden one the deck reading leaves out.
    match typeslides_doc::read_deck_path(root, BATCH) {
        Ok(bytes) => {
            files.insert(BATCH.to_string(), bytes);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            eprintln!(
                "{}",
                language.say(
                    "batch-error-settings",
                    &[("file", BATCH), ("reason", &e.to_string())]
                )
            );
            return ExitCode::FAILURE;
        }
    }
    let fonts = match app_fonts("batch") {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{}", language.say("batch-error-fonts", &[("reason", &e)]));
            return ExitCode::FAILURE;
        }
    };
    let settings_out = files
        .get(BATCH)
        .and_then(|b| serde_json::from_slice::<BatchFile>(b).ok())
        .map(|s| s.out);
    let target = match (&cli.options.out, &settings_out) {
        (Some(out), _) => Some(PathBuf::from(out)),
        (None, Some(out)) => Some(root.join(out)),
        (None, None) => None,
    };
    let dir = target.as_deref().map(resolved);
    let deck_dir = resolved(root);
    let inside = dir.as_ref().is_some_and(|d| d.starts_with(&deck_dir));
    // A folder the settings name, through a link too, stays beside the deck folder.
    let beyond = cli.options.out.is_none()
        && dir.as_ref().is_some_and(|d| {
            deck_dir
                .parent()
                .is_some_and(|beside| !d.starts_with(beside))
        });
    let report = if beyond {
        let shown = settings_out.clone().unwrap_or_default();
        BatchReport::stopped(vec![
            Diagnostic::new(
                Code::BatchInvalid,
                format!("`out` is `{shown}`, which resolves beyond the folder that holds the deck folder; pass --out for another place"),
            )
            .actual(shown),
        ])
    } else if inside {
        let shown = cli.options.out.clone().or(settings_out).unwrap_or_default();
        BatchReport::stopped(vec![out_inside_folder_problem(&shown)])
    } else {
        let mut sink = Folder {
            dir: dir.unwrap_or_default(),
            fonts: fonts.clone(),
        };
        batch(&files, fonts.as_ref(), &cli.options, &mut sink)
    };
    if cli.json {
        if let Err(e) = print_json(&report) {
            eprintln!("{}", language.say("batch-error-json", &[("reason", &e)]));
            return ExitCode::FAILURE;
        }
    } else {
        print_text(&report, language, cli.options.check);
    }
    if report.complete() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use typecore_doc::face_parses;
    use typeslides_doc::CONFIG;

    use super::*;
    use crate::fonts::app_fonts_detail;

    #[test]
    fn every_message_the_command_uses_is_in_every_language() {
        let source = include_str!("batch.rs");
        let mut used = Vec::new();
        for piece in source.split('"').skip(1).step_by(2) {
            if piece.starts_with("batch-") && !piece.ends_with('-') && !piece.contains([' ', '{']) {
                used.push(piece.to_string());
            }
        }
        assert!(used.len() > 20, "{used:?}");
        for language in Language::ALL {
            let keys = language.keys();
            for key in &used {
                assert!(keys.contains(&key.as_str()), "{key} in {language:?}");
            }
            for n in 1..=13 {
                assert!(keys.contains(&format!("batch-help-{n}").as_str()));
            }
            for code in Code::ALL
                .iter()
                .filter(|c| c.as_str().starts_with("batch-"))
            {
                let key = format!("batch-code-{code}");
                assert!(keys.contains(&key.as_str()), "{key} in {language:?}");
            }
        }
    }

    #[test]
    fn a_folder_reached_through_a_link_into_the_deck_is_inside_it() {
        let temp =
            std::env::temp_dir().join(format!("typeslides-batch-resolved-{}", std::process::id()));
        let deck = temp.join("deck");
        std::fs::create_dir_all(&deck).expect("creates");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&deck, temp.join("link")).expect("links");
            assert!(resolved(&temp.join("link/out")).starts_with(resolved(&deck)));
        }
        assert!(!resolved(&temp.join("elsewhere")).starts_with(resolved(&deck)));
        assert!(resolved(&deck.join("out/../out2")).starts_with(resolved(&deck)));
        std::fs::remove_dir_all(&temp).expect("removes");
    }

    /// The `new` deck with a cover reading one variable, a face in its `fonts/`, the batch
    /// settings for PDF files and `rows` customers.
    fn deck_with_a_face(rows: usize) -> Files {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files =
            read_folder(&root.join("testing/eval/decks/new")).expect("the new deck reads");
        files.insert(
            "fonts/TypecoreTest-Regular.ttf".into(),
            crate::typecore_dir::fixture_face("TypecoreTest-Regular.ttf"),
        );
        files.insert(
            CONFIG.into(),
            br#"{ "variables": "variables.ts" }"#.to_vec(),
        );
        files.insert(
            "variables.ts".into(),
            concat!(
                "/** @variable {\"label\":\"Client\",\"kind\":\"text\"} */\n",
                "export const client = \"Default Co\";\n",
            )
            .as_bytes()
            .to_vec(),
        );
        files.insert(
            "slides/cover.tsx".into(),
            concat!(
                "import { CenteredTitle, Slide } from \"@typeslides/components\";\n",
                "import { client } from \"../variables\";\n\n",
                "export default function Cover() {\n",
                "  return (\n",
                "    <Slide layout=\"title\" key=\"cover\">\n",
                "      <CenteredTitle>{client}</CenteredTitle>\n",
                "    </Slide>\n",
                "  );\n",
                "}\n",
            )
            .as_bytes()
            .to_vec(),
        );
        let mut data = String::from("company\n");
        for n in 0..rows {
            data.push_str(&format!("Customer {n}\n"));
        }
        files.insert("data/customers.csv".into(), data.into_bytes());
        files.insert(
            BATCH.into(),
            br#"{
  "rows": { "file": "data/customers.csv", "key": "company" },
  "variables": { "client": "company" },
  "formats": ["pdf"],
  "name": "{company}",
  "out": "../out"
}"#
            .to_vec(),
        );
        files
    }

    #[test]
    fn rows_drawn_as_pdf_parse_each_face_of_the_deck_once() {
        let fonts = app_fonts_detail()
            .expect("the app font set reads")
            .expect("$TYPECORE_FONTS is set");
        const ROWS: usize = 4;
        let files = deck_with_a_face(ROWS);
        let temp =
            std::env::temp_dir().join(format!("typeslides-batch-faces-{}", std::process::id()));
        let mut sink = Folder {
            dir: temp.join("out"),
            fonts: Some(fonts.clone()),
        };
        let before = face_parses();
        let report = batch(&files, Some(&fonts), &BatchOptions::default(), &mut sink);
        let parsed = face_parses() - before;
        let made = (0..ROWS)
            .map(|n| temp.join(format!("out/Customer {n}.pdf")).exists())
            .collect::<Vec<_>>();
        // The folder is absent when the run stopped before writing.
        let _ = std::fs::remove_dir_all(&temp);
        assert!(report.complete(), "{report:?}");
        assert_eq!(report.written, ROWS, "one PDF for each row");
        assert!(made.iter().all(|&m| m), "every PDF is on disk");
        assert_eq!(
            parsed, 1,
            "the first build parses the face; the other rows and every drawing take it"
        );
    }
}
