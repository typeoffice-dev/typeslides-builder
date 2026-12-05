//! `typeslides-eval`: the authoring evaluation's command line.
//!
//! ```text
//! typeslides-eval tasks
//! typeslides-eval instruction <task>
//! typeslides-eval run --task <id> --condition A|B|C|A+S --model <id> --budget-usd <dollars> --out <dir>
//!             [--effort <level>] [--max-turns <n>] [--skill <file> --skill-commit <sha>]
//!             [--tsc <path>] [--cli <path>] [--key-var <name>] [--no-fallbacks]
//! typeslides-eval score <run.json>
//! typeslides-eval score-deck <task> <deck-folder> [--out <score.json>]
//! typeslides-eval start-deck <deck> <folder>
//! typeslides-eval replay <session.json>
//! ```
//!
//! `run` calls the Messages API and spends money, so it takes the budget as an argument and
//! reads the key from the environment variable `--key-var` names (`ANTHROPIC_API_KEY`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use typecore_font::{AppFonts, DirectorySource};
use typeslides_doc::read_folder;
use typeslides_eval::EvalError;
use typeslides_eval::accept::{DeckScore, score_deck, score_run, session_task};
use typeslides_eval::api::Api;
use typeslides_eval::mistakes::write_starting_deck;
use typeslides_eval::runner::{Condition, RunConfig, RunRecord, Skill, run_task};
use typeslides_eval::session::{read_session, replay};
use typeslides_eval::tasks::read_tasks;

/// The app font set `$TYPECORE_FONTS` names, or none. A folder that is missing or reads no
/// face is an error naming the first file that did not read.
fn fonts() -> Result<Option<Arc<AppFonts>>, EvalError> {
    match typecore_font::env::FONTS.get() {
        None => Ok(None),
        Some(dir) => AppFonts::checked(DirectorySource::new(PathBuf::from(dir)))
            .map(|f| Some(Arc::new(f)))
            .map_err(|e| EvalError::new(format!("TYPECORE_FONTS: {e}"))),
    }
}

/// `--name value` pairs and bare `--flag`s.
fn options(args: &[String]) -> Result<BTreeMap<String, String>, EvalError> {
    let mut out = BTreeMap::new();
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        let name = a
            .strip_prefix("--")
            .ok_or_else(|| EvalError::new(format!("unexpected argument {a}")))?;
        let value = match it.peek() {
            Some(v) if !v.starts_with("--") => it.next().cloned().unwrap_or_default(),
            _ => String::new(),
        };
        out.insert(name.to_string(), value);
    }
    Ok(out)
}

fn required<'o>(o: &'o BTreeMap<String, String>, name: &str) -> Result<&'o str, EvalError> {
    o.get(name)
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| EvalError::new(format!("--{name} is required")))
}

fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<(), EvalError> {
    let text = serde_json::to_string_pretty(value).map_err(|e| EvalError::new(e.to_string()))?;
    std::fs::write(path, text + "\n")
        .map_err(|e| EvalError::new(format!("{}: {e}", path.display())))
}

/// The commit the builder checkout stands at.
fn builder_commit() -> Result<String, EvalError> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(typeslides_eval::root())
        .output()
        .map_err(|e| EvalError::new(format!("git: {e}")))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn run(args: &[String]) -> Result<(), EvalError> {
    // Before anything is written: a run over a set that reads no face is not started.
    let fonts = fonts()?;
    let o = options(args)?;
    let budget: f64 = required(&o, "budget-usd")?
        .parse()
        .map_err(|_| EvalError::new("--budget-usd is a number of dollars"))?;
    let out = PathBuf::from(required(&o, "out")?);
    std::fs::create_dir_all(&out).map_err(|e| EvalError::new(format!("{}: {e}", out.display())))?;
    let task = read_tasks()?.task(required(&o, "task")?)?;
    let skill = match o.get("skill") {
        Some(path) => Some(Skill {
            text: std::fs::read_to_string(path)
                .map_err(|e| EvalError::new(format!("{path}: {e}")))?,
            commit: required(&o, "skill-commit")?.to_string(),
        }),
        None => None,
    };
    let config = RunConfig {
        condition: Condition::parse(required(&o, "condition")?)?,
        model: required(&o, "model")?.to_string(),
        effort: o.get("effort").cloned().unwrap_or_else(|| "high".into()),
        max_turns: o
            .get("max-turns")
            .map(|n| {
                n.parse()
                    .map_err(|_| EvalError::new("--max-turns is a count"))
            })
            .transpose()?
            .unwrap_or(40),
        budget_usd: budget,
        skill,
        tsc: o.get("tsc").map(PathBuf::from),
        cli: o.get("cli").map(PathBuf::from),
        builder_commit: builder_commit()?,
        fallbacks: !o.contains_key("no-fallbacks"),
        scratch: out.join("scratch"),
    };
    let key_var = o.get("key-var").map_or("ANTHROPIC_API_KEY", String::as_str);
    let mut api = Api::new(key_var, out.join("scratch"));
    let output = run_task(&task, &config, &mut api, fonts.as_ref())?;
    let stem = task.id.replace('/', "-");
    let record = RunRecord {
        session: output.session,
        usage: output.usage,
        stop: output.stop,
        cost_usd: output.cost_usd,
    };
    write_json(&out.join(format!("{stem}.run.json")), &record)?;
    write_json(
        &out.join(format!("{stem}.transcript.json")),
        &output.transcript,
    )?;
    let scored = score_run(&task, &record.session, &record.usage, fonts.as_ref())?;
    write_json(&out.join(format!("{stem}.score.json")), &scored)?;
    println!(
        "{}, stopped: {}, ${:.4}",
        verdict(&scored),
        record.stop,
        record.cost_usd
    );
    Ok(())
}

/// The one line that says how a deck scored: the mistakes that reached the output, and
/// whether it does its task.
fn verdict(scored: &DeckScore) -> String {
    let a = &scored.acceptance;
    format!(
        "{}: {} mistakes reached the output, accepted: {}{}{}",
        scored.task,
        scored.score.mistakes.total,
        if a.accepted { "yes" } else { "no" },
        if a.slide_added {
            ""
        } else {
            ", no slide added"
        },
        if a.missing.is_empty() {
            String::new()
        } else {
            format!(", missing {:?}", a.missing)
        }
    )
}

/// `score-deck`: a deck folder an author finished outside the runner, scored as a run's last
/// deck and judged against its task; one line, and the JSON at `--out`.
fn score_folder(args: &[String]) -> Result<(), EvalError> {
    let (Some(id), Some(folder)) = (args.first(), args.get(1)) else {
        return Err(EvalError::new(
            "typeslides-eval score-deck <task> <deck-folder> [--out <score.json>]",
        ));
    };
    let o = options(&args[2..])?;
    let fonts = fonts()?;
    let task = read_tasks()?.task(id)?;
    let files =
        read_folder(Path::new(folder)).map_err(|e| EvalError::new(format!("{folder}: {e}")))?;
    let scored = score_deck(&task, &files, fonts.as_ref())?;
    if let Some(out) = o.get("out") {
        write_json(Path::new(out), &scored)?;
    }
    println!("{}", verdict(&scored));
    Ok(())
}

/// `start-deck`: the files of a starting deck written into a new or empty folder.
fn start_folder(args: &[String]) -> Result<(), EvalError> {
    let (Some(name), Some(folder)) = (args.first(), args.get(1)) else {
        return Err(EvalError::new("typeslides-eval start-deck <deck> <folder>"));
    };
    write_starting_deck(name, Path::new(folder))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("tasks") => read_tasks().and_then(|f| f.tasks()).map(|tasks| {
            for t in tasks {
                println!("{}", t.id);
            }
        }),
        Some("instruction") => args
            .get(1)
            .ok_or_else(|| EvalError::new("typeslides-eval instruction <task>"))
            .and_then(|id| read_tasks()?.task(id))
            .map(|task| println!("{}", task.instruction())),
        Some("run") => run(&args[1..]),
        Some("score") => args
            .get(1)
            .ok_or_else(|| EvalError::new("typeslides-eval score <run.json>"))
            .and_then(|path| {
                let fonts = fonts()?;
                let text = std::fs::read_to_string(path)
                    .map_err(|e| EvalError::new(format!("{path}: {e}")))?;
                let record: RunRecord = serde_json::from_str(&text)
                    .map_err(|e| EvalError::new(format!("{path}: {e}")))?;
                let task = session_task(&record.session)?;
                let scored = score_run(&task, &record.session, &record.usage, fonts.as_ref())?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&scored)
                        .map_err(|e| EvalError::new(e.to_string()))?
                );
                Ok(())
            }),
        Some("score-deck") => score_folder(&args[1..]),
        Some("start-deck") => start_folder(&args[1..]),
        Some("replay") => args
            .get(1)
            .ok_or_else(|| EvalError::new("typeslides-eval replay <session.json>"))
            .and_then(|path| {
                let fonts = fonts()?;
                let session = read_session(Path::new(path))?;
                let departures = replay(&session, fonts.as_ref())?;
                for d in &departures {
                    println!("{d:?}");
                }
                if departures.is_empty() {
                    Ok(())
                } else {
                    Err(EvalError::new(format!("{} departures", departures.len())))
                }
            }),
        _ => Err(EvalError::new(
            "typeslides-eval tasks | instruction | run | score | score-deck | start-deck | replay",
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("typeslides-eval: {e}");
            ExitCode::FAILURE
        }
    }
}
