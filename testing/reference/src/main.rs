//! `reference`: `PowerPoint`'s own renders of decks.
//!
//! ```text
//! reference render <deck>... --out <root> [--repo-root <dir>]
//! reference compare <pairs.tsv> <report.json> --out <dir> [--root <dir>]
//! reference print <deck>... --output <slides|slides-black-and-white|stated|notes|handouts-N>[,...]
//!     --out <root> [--repo-root <dir>] [--relaunch-powerpoint]
//! reference printer-probe <deck> --relaunch-powerpoint
//! reference playback <deck> --plan <plan.json> --out <dir> [--movie <movie>] [--repo-root <dir>]
//! reference slideshow <deck> --plan <plan.json> --out <dir> [--repo-root <dir>]
//! ```
//!
//! `render` is described in `src/render.rs`, `compare` in `src/compare.rs`, `print` in
//! `src/printed.rs` (and its print path in `src/print.rs`), `printer-probe` in `src/print.rs`,
//! `playback` in `src/playback.rs`, `slideshow` in `src/slideshow.rs`.
//! Each drives the
//! local `PowerPoint` for macOS under the machine-wide lock (`TYPESLIDES_POWERPOINT_LOCK`, by
//! default `/tmp/typeoffice-powerpoint.lock`) and rasterise with `pdftocairo`. The
//! `export`, `print-session`, `print-inner` and `printer-probe-session` commands are how the binary runs its own locked
//! sessions and are not for people.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use typeslides_reference::{compare, playback, powerpoint, print, printed, render, slideshow};

const USAGE: &str = "usage:
  reference render <deck>... --out <root> [--repo-root <dir>]
  reference compare <pairs.tsv> <report.json> --out <dir> [--root <dir>]
  reference print <deck>... --output <slides|slides-black-and-white|stated|notes|handouts-N>[,...]
      --out <root> [--repo-root <dir>] [--relaunch-powerpoint]
  reference printer-probe <deck> --relaunch-powerpoint
  reference playback <deck> --plan <plan.json> --out <dir> [--movie <movie>] [--repo-root <dir>]
  reference slideshow <deck> --plan <plan.json> --out <dir> [--repo-root <dir>]";

/// The positional arguments and the value of each `--flag value`.
struct Args {
    positional: Vec<String>,
    flags: Vec<(String, String)>,
}

impl Args {
    fn parse(args: &[String], known: &[&str]) -> Result<Self, String> {
        let mut positional = Vec::new();
        let mut flags = Vec::new();
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            if let Some(name) = arg.strip_prefix("--") {
                if !known.contains(&name) {
                    return Err(format!("unknown flag --{name}"));
                }
                let value = rest
                    .next()
                    .ok_or_else(|| format!("--{name} needs a value"))?;
                flags.push((name.to_string(), value.clone()));
            } else {
                positional.push(arg.clone());
            }
        }
        Ok(Self { positional, flags })
    }

    fn flag(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let Some((command, rest)) = args.split_first() else {
        return Err(USAGE.to_string());
    };
    match command.as_str() {
        "render" => {
            let args = Args::parse(rest, &["out", "repo-root"])?;
            let out = args.flag("out").ok_or("render needs --out")?;
            let decks: Vec<PathBuf> = args.positional.iter().map(PathBuf::from).collect();
            let (adopted, failed) = render::run(
                &decks,
                Path::new(out),
                Path::new(args.flag("repo-root").unwrap_or(".")),
            )?;
            println!("{adopted} adopted, {failed} failed");
            Ok(if failed == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        "compare" => {
            let args = Args::parse(rest, &["out", "root"])?;
            let [pairs, report] = args.positional.as_slice() else {
                return Err(USAGE.to_string());
            };
            let out = args.flag("out").ok_or("compare needs --out")?;
            let text = std::fs::read_to_string(pairs).map_err(|e| format!("{pairs}: {e}"))?;
            let pairs = compare::read_pairs(&text)?;
            let [ok, different, error, expected] = compare::run(
                &pairs,
                Path::new(report),
                Path::new(out),
                args.flag("root").map(Path::new),
            )?;
            println!("ok={ok} DIFFERENT={different} ERROR={error} EXPECTED_REPAIR={expected}");
            Ok(if different + error == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        "print" => run_print(rest),
        "playback" => run_playback(rest),
        "slideshow" => run_slideshow(rest),
        "print-session" => {
            let (list, relaunch) = match rest {
                [list] => (list, print::Relaunch::Never),
                [list, flag] if flag == "--relaunch" => (list, print::Relaunch::IfRunning),
                _ => return Err(String::from("print-session needs a job list")),
            };
            println!("{}", print::print_session(Path::new(list), relaunch)?);
            Ok(ExitCode::SUCCESS)
        }
        "printer-probe" => {
            // Quitting PowerPoint is asked for by name, as for a print batch.
            let [deck, flag] = rest else {
                return Err(USAGE.to_string());
            };
            if flag != "--relaunch-powerpoint" {
                return Err(String::from(
                    "printer-probe quits PowerPoint and needs --relaunch-powerpoint",
                ));
            }
            println!(
                "{}",
                print::printer_probe_locked(Path::new(deck)).map_err(|e| e.to_string())?
            );
            Ok(ExitCode::SUCCESS)
        }
        "printer-probe-session" => {
            let [deck] = rest else {
                return Err(String::from("printer-probe-session needs a deck"));
            };
            println!("{}", print::printer_probe_session(Path::new(deck))?);
            Ok(ExitCode::SUCCESS)
        }
        "print-inner" => {
            let [list] = rest else {
                return Err(String::from("print-inner needs a job list"));
            };
            println!("{}", print::print_inner(Path::new(list))?);
            Ok(ExitCode::SUCCESS)
        }
        "export" => {
            let Some((deck, pdfs)) = rest.split_first() else {
                return Err(String::from(
                    "export needs a deck and at least one PDF path",
                ));
            };
            let pdfs: Vec<PathBuf> = pdfs.iter().map(PathBuf::from).collect();
            powerpoint::export_session(Path::new(deck), &pdfs)?;
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(USAGE.to_string()),
    }
}

/// `playback`: a deck's movie read into the frames the playback VRT compares with.
fn run_playback(rest: &[String]) -> Result<ExitCode, String> {
    let args = Args::parse(rest, &["plan", "out", "movie", "repo-root"])?;
    let [deck] = args.positional.as_slice() else {
        return Err(USAGE.to_string());
    };
    let kept = playback::run(
        Path::new(deck),
        Path::new(args.flag("plan").ok_or("playback needs --plan")?),
        Path::new(args.flag("out").ok_or("playback needs --out")?),
        args.flag("movie").map(Path::new),
        Path::new(args.flag("repo-root").unwrap_or(".")),
    )?;
    println!("{kept} frames kept");
    Ok(ExitCode::SUCCESS)
}

/// `slideshow`: a deck played as a slide show into the still states the playback VRT compares with.
fn run_slideshow(rest: &[String]) -> Result<ExitCode, String> {
    let args = Args::parse(rest, &["plan", "out", "repo-root"])?;
    let [deck] = args.positional.as_slice() else {
        return Err(USAGE.to_string());
    };
    let kept = slideshow::run(
        Path::new(deck),
        Path::new(args.flag("plan").ok_or("slideshow needs --plan")?),
        Path::new(args.flag("out").ok_or("slideshow needs --out")?),
        Path::new(args.flag("repo-root").unwrap_or(".")),
    )?;
    println!("{kept} pictures kept");
    Ok(ExitCode::SUCCESS)
}

/// `print`: every deck and output of the run printed in one batch.
fn run_print(rest: &[String]) -> Result<ExitCode, String> {
    // The one flag that takes no value: quitting a running PowerPoint is asked for by name.
    let relaunch = if rest.iter().any(|a| a == "--relaunch-powerpoint") {
        print::Relaunch::IfRunning
    } else {
        print::Relaunch::Never
    };
    let rest: Vec<String> = rest
        .iter()
        .filter(|a| *a != "--relaunch-powerpoint")
        .cloned()
        .collect();
    let args = Args::parse(&rest, &["out", "repo-root", "output"])?;
    let out = args.flag("out").ok_or("print needs --out")?;
    let outputs = args
        .flag("output")
        .ok_or("print needs --output")?
        .split(',')
        .map(print::PrintOutput::parse)
        .collect::<Result<Vec<_>, _>>()?;
    let decks: Vec<PathBuf> = args.positional.iter().map(PathBuf::from).collect();
    let (adopted, failed) = printed::run(
        &decks,
        &outputs,
        Path::new(out),
        Path::new(args.flag("repo-root").unwrap_or(".")),
        relaunch,
    )?;
    println!("{adopted} adopted, {failed} failed");
    Ok(if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
