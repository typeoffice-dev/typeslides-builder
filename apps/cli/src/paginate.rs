//! `typeslides paginate <deck-folder> [--max-rounds <n>] [--full] [--ui-language en|ko] [--json]`:
//! each manuscript `.typeslides/paginate.json` names flowed across the deck's page slides
//! (`docs/design/deck-inputs.md`, 「원고 쪽 나눔」). The paginating is
//! `typeslides_lang::paginate`; this file reads the settings, keeps the cache of converged
//! plans under `.typeslides/paginate/`, writes the modules and prints the report.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sha2::{Digest, Sha256};
use std::sync::Arc;

use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_lang::QueryError;
use typeslides_doc::{read_deck_path, write_deck_path};
use typeslides_lang::{
    FlowStatus, PAGINATE, PAGINATE_CACHE, PaginateFile, PaginateInputs, PaginateReport, PlanCache,
    StoredPlan, Unsettled, check_settings, paginate,
};

use crate::args::{deck, print_json};
use crate::fonts::{app_fonts, fonts_dir, reads_installed};
use crate::strings::Language;

/// The help text of the command in `language`.
fn help(language: Language) -> String {
    (1..=7)
        .map(|n| language.say(&format!("paginate-help-{n}"), &[]))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Cli {
    folder: String,
    max_rounds: Option<usize>,
    jobs: Option<usize>,
    full: bool,
    json: bool,
}

fn parse(args: &[String], language: Language) -> Result<Cli, String> {
    let mut cli = Cli {
        folder: String::new(),
        max_rounds: None,
        jobs: None,
        full: false,
        json: false,
    };
    let mut folder = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--full" => cli.full = true,
            "--json" => cli.json = true,
            "--ui-language" => {
                rest.next();
            }
            "--max-rounds" => {
                let value = rest.next().map_or("", String::as_str);
                let rounds = value
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or_else(|| language.say("paginate-error-rounds", &[("value", value)]))?;
                cli.max_rounds = Some(rounds);
            }
            "--jobs" => {
                let value = rest.next().map_or("", String::as_str);
                let jobs = value
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or_else(|| language.say("paginate-error-jobs", &[("value", value)]))?;
                cli.jobs = Some(jobs);
            }
            other if other.starts_with("--") => {
                return Err(language.say("paginate-error-unknown-option", &[("option", other)]));
            }
            other => {
                if folder.replace(other.to_string()).is_some() {
                    return Err(language.say("paginate-error-needs-deck", &[]));
                }
            }
        }
    }
    cli.folder = folder.ok_or_else(|| language.say("paginate-error-needs-deck", &[]))?;
    Ok(cli)
}

/// The pagination settings of the deck in `root`, or why they do not read.
pub(crate) fn read_settings(root: &Path) -> Result<PaginateFile, String> {
    read_deck_path(root, PAGINATE)
        .map_err(|e| e.to_string())
        .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))
}

/// Why a pagination stopped: a reason as it is, a reason the settings give, or the query's
/// own error.
pub(crate) enum PaginateFailure {
    Plain(String),
    Settings(String),
    Query(QueryError),
}

/// Flows the manuscripts `settings` names across the deck in `root` whose files are `files`,
/// writes each converged flow's module that changed into the folder and keeps the converged
/// plans under `.typeslides/paginate/`; answers the report and the first cache file that
/// could not be written.
pub(crate) fn paginate_folder(
    root: &Path,
    files: &mut Files,
    fonts: Option<&Arc<AppFonts>>,
    settings: &PaginateFile,
    full: bool,
    jobs: Option<usize>,
) -> Result<(PaginateReport, Option<String>), PaginateFailure> {
    let fonts_dir = fonts_dir();
    let measure = measure_name(fonts.and(fonts_dir.as_deref())).map_err(PaginateFailure::Plain)?;
    let inputs = PaginateInputs {
        fonts,
        measure: &measure,
        version: env!("CARGO_PKG_VERSION"),
        full: full || reads_installed(),
        jobs: jobs.unwrap_or_else(default_jobs),
    };
    check_settings(settings).map_err(|e| PaginateFailure::Settings(e.to_string()))?;
    let real_root = root
        .canonicalize()
        .map_err(|e| PaginateFailure::Plain(format!("{}: {e}", root.display())))?;
    let mut cache = FolderCache {
        root: real_root.clone(),
        failed: None,
    };
    let before = files.clone();
    let report = paginate(files, settings, &inputs, &mut cache).map_err(PaginateFailure::Query)?;
    for flow in &report.flows {
        if flow.status == FlowStatus::Unconverged {
            continue;
        }
        let Some(bytes) = files.get(&flow.module) else {
            continue;
        };
        if before.get(&flow.module) == Some(bytes) {
            continue;
        }
        write_deck_path(&real_root, &flow.module, bytes)
            .map_err(|e| PaginateFailure::Plain(format!("{}: {e}", flow.module)))?;
    }
    Ok((report, cache.failed))
}

/// One flow's converged plan as stored in `.typeslides/paginate/<flow>.json`.
struct FolderCache {
    /// The deck folder, its links resolved.
    root: PathBuf,
    /// The first write that failed, reported after the run.
    failed: Option<String>,
}

impl FolderCache {
    /// The deck path of a flow's cache file; the id is one of `check_settings`' ids, so the
    /// name stays in the cache folder.
    fn file(flow: &str) -> String {
        format!("{PAGINATE_CACHE}/{flow}.json")
    }
}

impl PlanCache for FolderCache {
    fn get(&self, flow: &str) -> Option<StoredPlan> {
        let bytes = read_deck_path(&self.root, &Self::file(flow)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn put(&mut self, flow: &str, plan: &StoredPlan) {
        let file = Self::file(flow);
        let written = serde_json::to_vec_pretty(plan)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                write_deck_path(&self.root, &file, &bytes).map_err(|e| e.to_string())
            });
        if let Err(e) = written
            && self.failed.is_none()
        {
            self.failed = Some(format!("{file}: {e}"));
        }
    }
}

/// The flows paginated at once by default: each holds a build of the whole deck, so at most
/// four, and no more than the machine's threads.
fn default_jobs() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
}

fn measure_name(fonts_dir: Option<&Path>) -> Result<String, String> {
    let Some(dir) = fonts_dir else {
        return Ok("estimate".to_string());
    };
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        let read = std::fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for entry in read {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path
                    .strip_prefix(dir)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                files.push((relative, path));
            }
        }
    }
    files.sort();
    let mut hash = Sha256::new();
    for (relative, path) in &files {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        hash.update(relative.as_bytes());
        hash.update([0]);
        hash.update(Sha256::digest(&bytes));
    }
    let mut name = String::from("fonts ");
    for byte in hash.finalize() {
        let _ = write!(name, "{byte:02x}");
    }
    Ok(name)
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
                Language::default().say("paginate-error-language", &[("value", &tag)])
            );
            return ExitCode::from(2);
        }
    };
    let cli = match parse(args, language) {
        Ok(c) => c,
        Err(reason) => {
            eprintln!(
                "{}\n\n{}",
                language.say("paginate-error", &[("reason", &reason)]),
                help(language)
            );
            return ExitCode::from(2);
        }
    };
    let failed = |reason: String| {
        eprintln!("{}", language.say("paginate-error", &[("reason", &reason)]));
        ExitCode::FAILURE
    };
    let root = Path::new(&cli.folder);
    let settings_path = root.join(PAGINATE);
    let mut settings: PaginateFile = match read_settings(root) {
        Ok(s) => s,
        Err(e) => {
            let file = settings_path.display().to_string();
            return failed(language.say(
                "paginate-error-settings",
                &[("file", &file), ("reason", &e)],
            ));
        }
    };
    if let Some(rounds) = cli.max_rounds {
        settings.max_rounds = rounds;
    }
    if settings.max_rounds == 0 {
        let file = settings_path.display().to_string();
        let reason = language.say("paginate-error-rounds", &[("value", "0")]);
        return failed(language.say(
            "paginate-error-settings",
            &[("file", &file), ("reason", &reason)],
        ));
    }
    let (mut files, fonts) = match (deck("paginate", &cli.folder), app_fonts("paginate")) {
        (Ok(files), Ok(fonts)) => (files, fonts),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let (report, cache_failed) = match paginate_folder(
        root,
        &mut files,
        fonts.as_ref(),
        &settings,
        cli.full,
        cli.jobs,
    ) {
        Ok(done) => done,
        Err(PaginateFailure::Plain(reason)) => return failed(reason),
        Err(PaginateFailure::Settings(reason)) => {
            let file = settings_path.display().to_string();
            return failed(language.say(
                "paginate-error-settings",
                &[("file", &file), ("reason", &reason)],
            ));
        }
        Err(PaginateFailure::Query(e)) => {
            if cli.json {
                let _ = print_json(&e);
            }
            return failed(e.to_string());
        }
    };
    if let Some(e) = cache_failed {
        eprintln!(
            "{}",
            language.say("paginate-cache-unwritten", &[("reason", &e)])
        );
    }
    if cli.json {
        if let Err(e) = print_json(&report) {
            return failed(e);
        }
    } else {
        print_text(&report, language);
    }
    if report.converged() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_text(report: &PaginateReport, language: Language) {
    for flow in &report.flows {
        let pages = flow.pages.to_string();
        let rounds = flow.rounds.to_string();
        let values = [
            ("flow", flow.id.as_str()),
            ("module", flow.module.as_str()),
            ("pages", pages.as_str()),
            ("rounds", rounds.as_str()),
        ];
        match flow.status {
            FlowStatus::Converged => say!("{}", language.say("paginate-converged", &values)),
            FlowStatus::Cached => say!("{}", language.say("paginate-cached", &values)),
            FlowStatus::Unconverged => {
                eprintln!("{}", language.say("paginate-unconverged", &values));
                for page in &flow.unsettled {
                    let reason = match page.reason {
                        Unsettled::Overflow => "paginate-reason-overflow",
                        Unsettled::NotFull => "paginate-reason-not-full",
                        Unsettled::ParagraphTooLong => "paginate-reason-too-long",
                        Unsettled::Unmeasured => "paginate-reason-unmeasured",
                    };
                    let number = page.page.to_string();
                    let lines = page.overflow_lines.to_string();
                    let reason = language.say(reason, &[("lines", &lines)]);
                    eprintln!(
                        "{}",
                        language.say(
                            "paginate-unsettled",
                            &[
                                ("page", &number),
                                ("slide", &page.slide),
                                ("reason", &reason),
                                ("excerpt", &page.excerpt),
                            ],
                        )
                    );
                }
            }
        }
    }
}
