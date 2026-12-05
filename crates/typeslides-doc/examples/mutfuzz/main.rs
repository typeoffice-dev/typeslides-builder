//! Usage: mutfuzz <out-dir> <seed-from> <seed-to> <package>...
//!
//! Mutates each package (a PPTX or a binary .ppt) once per seed and runs the import, repair and
//! merge readers on the result, in process, under `catch_unwind`: `import_pptx_with_options`
//! (the repair on and off, every import form in turn), `import_pptx_deferred`, `build`,
//! `export_pptx`, `read_unlocked`, `package_diagnostics`, `write` and `merge_edit`. A panic is
//! written to `<out-dir>/failures.tsv` (package, seed, stage, mutation, message); a case over the
//! time or memory cap ends the process, and the case in progress is kept in
//! `<out-dir>/current.txt`, so a driver that restarts the process after an abort
//! (`testing/mutation/driver.py`) knows which case aborted. `stats.tsv` counts, per stage, the
//! cases that succeeded and the ones that were refused with an error.
//!
//! A seed picks the mutation: kinds 0 to 9 in turn, over the numbers, identifiers, relationship
//! targets, parts, archive records, element texts and embedded workbooks of a PPTX, and the
//! record headers and bodies of a .ppt. Environment:
//!
//! | Variable | Effect |
//! | --- | --- |
//! | `MUTFUZZ_TIME_CAP_SECS` | seconds one case may run before the process exits with status 3 (300) |
//! | `MUTFUZZ_MEMORY_CAP_MIB` | MiB the process may hold before it exits with status 4 (3072) |
//! | `MUTFUZZ_KINDS` | comma separated mutation kinds to use, in turn (all) |
//! | `MUTFUZZ_PARTS` | comma separated part-name fragments the attribute mutations are limited to (all) |
//! | `MUTFUZZ_SETTINGS` | set: vary the import options (normalisations, `template`, `repeat`, `residue_ratio`) |
//! | `MUTFUZZ_LITERAL` | set: import in the literal form only |
//! | `MUTFUZZ_RAW` | set: run the unmutated package (to time or trace one case) |
//! | `MUTFUZZ_TRACE` | set: print each case and stage with its time |
//! | `MUTFUZZ_SAVE` | a directory the mutated package of each case is written to |
//!
//! Build it with overflow checks and optimisation, so arithmetic that wraps in release panics
//! and a case takes seconds:
//! `CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_OVERFLOW_CHECKS=true cargo build -p typeslides-doc --example mutfuzz`.

mod archive;
mod mutate;
mod package;
mod stages;
mod tables;

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use typecore_alloc_count::{Counting, bytes_alive};

use crate::archive::{damage_zip, mutate_compound};
use crate::mutate::{mutate_embedded, mutate_texts, mutate_zip};
use crate::package::{unzip, zip_up};
use crate::stages::{PANICS, STATS, run_stages};
use crate::tables::Rng;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

static CASE_START: AtomicU64 = AtomicU64::new(0);

const TIME_CAP_SECS: u64 = 300;
const MEMORY_CAP_MIB: usize = 3072;

/// The number in the environment variable `name`, or `default`.
fn limit<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        eprintln!("usage: mutfuzz <out-dir> <seed-from> <seed-to> <package>...");
        std::process::exit(2);
    }
    let out_dir = Path::new(&args[0]);
    let (from, to): (u64, u64) = (args[1].parse().unwrap(), args[2].parse().unwrap());
    std::fs::create_dir_all(out_dir).unwrap();
    std::panic::set_hook(Box::new(|info| {
        let place = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        PANICS.lock().unwrap().push(format!("{message} @ {place}"));
    }));
    let time_cap = Duration::from_secs(limit("MUTFUZZ_TIME_CAP_SECS", TIME_CAP_SECS));
    let memory_cap = limit("MUTFUZZ_MEMORY_CAP_MIB", MEMORY_CAP_MIB) << 20;
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(50));
            let started = CASE_START.load(Ordering::Relaxed);
            if started != 0 && now_ms().saturating_sub(started) > time_cap.as_millis() as u64 {
                eprintln!("HANG");
                std::process::exit(3);
            }
            if bytes_alive() > memory_cap {
                eprintln!("MEMORY {}", bytes_alive());
                std::process::exit(4);
            }
        }
    });
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(out_dir.join("failures.tsv"))
        .unwrap();
    for path in &args[3..] {
        let original = std::fs::read(path).unwrap();
        let name = Path::new(path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let compound = original.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]);
        let parts = if compound { None } else { unzip(&original) };
        for seed in from..to {
            std::fs::write(out_dir.join("current.txt"), format!("{name}\t{seed}\n")).unwrap();
            let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ name.len() as u64 | 1);
            for _ in 0..4 {
                rng.next();
            }
            let (mutated, note) = if compound {
                match rng.below(5) {
                    0 => damage_zip(&original, &mut rng),
                    _ => mutate_compound(&original, &mut rng)
                        .unwrap_or_else(|| (original.clone(), "ppt unchanged".into())),
                }
            } else if let Some(parts) = &parts {
                // Kinds 0..=6 of `mutate_zip` and archive damage (7), evenly over the seeds.
                let kinds: Vec<usize> = std::env::var("MUTFUZZ_KINDS")
                    .ok()
                    .map(|k| k.split(',').filter_map(|k| k.parse().ok()).collect())
                    .filter(|k: &Vec<usize>| !k.is_empty())
                    .unwrap_or_else(|| (0..10).collect());
                let kind = kinds[seed as usize % kinds.len()];
                if kind == 7 {
                    damage_zip(&original, &mut rng)
                } else if kind == 8 {
                    let mut copy = parts.clone();
                    let note = mutate_texts(&mut copy, &mut rng);
                    (zip_up(&copy), note)
                } else if kind == 9 {
                    let mut copy = parts.clone();
                    let note = mutate_embedded(&mut copy, &mut rng);
                    (zip_up(&copy), note)
                } else {
                    let mut copy = parts.clone();
                    let note = mutate_zip(&mut copy, kind, &mut rng);
                    (zip_up(&copy), note)
                }
            } else {
                damage_zip(&original, &mut rng)
            };
            let (mutated, note) = if std::env::var_os("MUTFUZZ_RAW").is_some() {
                (original.clone(), String::from("raw"))
            } else {
                (mutated, note)
            };
            if std::env::var_os("MUTFUZZ_TRACE").is_some() {
                eprintln!("case {name} {seed}: {note}");
            }
            if let Some(dir) = std::env::var_os("MUTFUZZ_SAVE") {
                let _ = std::fs::write(Path::new(&dir).join(format!("{seed}-{name}")), &mutated);
            }
            let mut failures = Vec::new();
            CASE_START.store(now_ms(), Ordering::Relaxed);
            run_stages(&mutated, &original, seed, &mut failures);
            CASE_START.store(0, Ordering::Relaxed);
            for f in failures {
                let row = format!(
                    "{name}\t{seed}\t{}\t{}\t{}\n",
                    f.stage,
                    note.replace(['\t', '\n'], " "),
                    f.message.replace(['\t', '\n'], " ")
                );
                log.write_all(row.as_bytes()).unwrap();
            }
        }
    }
    let mut counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (stage, ok) in STATS.lock().unwrap().iter() {
        let c = counts.entry(stage).or_default();
        if *ok { c.0 += 1 } else { c.1 += 1 }
    }
    let mut stats = OpenOptions::new()
        .create(true)
        .append(true)
        .open(out_dir.join("stats.tsv"))
        .unwrap();
    for (stage, (ok, err)) in counts {
        let _ = writeln!(
            stats,
            "{}\t{stage}\t{ok}\t{err}",
            Path::new(&args[3]).file_name().unwrap().to_string_lossy()
        );
    }
    std::fs::write(out_dir.join("done.txt"), "done\n").unwrap();
}
