//! Usage: instances <instance-dir> [--rows <out.json>]
//!
//! Reads every schema instance `testing/schema-instances/generate.py` wrote into the
//! model and writes it back. An instance is valid against the schemas, so reading it
//! must type every element and value: a missing required value, a rejected value, an
//! undeclared attribute or an opaque fragment is a row the model reads wrongly, and so is any difference
//! between what the model writes and the instance's `.expected` copy, which holds
//! every value in the form the model writes it (the generator knows each value's
//! type; this comparison maps no value). Exits 1 on any of them.
//!
//! With `--rows`, writes for every schema row an instance held whether it was read into
//! a typed field and written back with no difference, as `[owner, xml, kind, read, write]`
//! (`typeslides_roundtrip::rows`); `testing/coverage/join.py` joins it. A held row
//! not read or not written, and a name no binding of its owning type declares, also
//! exit 1.

use std::collections::BTreeMap;
use std::process::ExitCode;

use typeslides_roundtrip::instance::check;
use typeslides_roundtrip::rows::Record;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rows_out = args.iter().position(|a| a == "--rows").and_then(|i| args.get(i + 1)).cloned();
    let Some(dir) = args.first().filter(|a| !a.starts_with("--")).cloned() else {
        eprintln!("usage: instances <instance-dir> [--rows <out.json>]");
        return ExitCode::from(2);
    };
    let mut files: Vec<_> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "xml")).collect(),
        Err(e) => {
            eprintln!("{dir}: {e}");
            return ExitCode::from(2);
        }
    };
    files.sort();
    let mut problems: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut failed = 0;
    let mut record = Record::default();
    for path in &files {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let Some((stem, _)) = name.split_once('.') else { continue };
        let Some((prefix, local)) = stem.split_once('_') else { continue };
        let qname = format!("{prefix}:{local}");
        let xml = match std::fs::read(path) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                return ExitCode::from(2);
            }
        };
        let expected = match std::fs::read(path.with_extension("expected")) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("{}: no expected copy: {e}", path.display());
                return ExitCode::from(2);
            }
        };
        let found = check(&qname, &xml, &expected, &mut record);
        if !found.is_empty() {
            failed += 1;
        }
        for p in found {
            let entry = problems.entry(p).or_insert((0, name.to_string()));
            entry.0 += 1;
        }
    }
    let mut missing_roots = 0;
    // Every part root in an ECMA-376 namespace has instances: the generator's root
    // list is a copy and must not fall behind the model's.
    for root in typeslides_pptx::ROOT_ELEMENTS {
        let Some((prefix, local)) = root.split_once(':') else { continue };
        let ecma = typecore_ooxml::NAMESPACES.iter().any(|(p, u)| *p == prefix && u.starts_with("http://schemas.openxmlformats.org/"));
        let stem = format!("{prefix}_{local}.");
        if ecma && !files.iter().any(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&stem))) {
            problems.insert(format!("no instance of {root}"), (1, String::new()));
            missing_roots += 1;
        }
    }
    for name in &record.unresolved {
        problems.insert(format!("no binding declares {name}"), (1, String::new()));
    }
    if let Some(out) = &rows_out
        && let Err(e) = std::fs::write(out, record.to_json())
    {
        eprintln!("{out}: {e}");
        return ExitCode::from(2);
    }
    for (problem, (count, example)) in &problems {
        println!("{count:6} {problem}  [{example}]");
    }
    let read = record.rows.values().filter(|j| j.read).count();
    let written = record.rows.values().filter(|j| j.write).count();
    println!(
        "{} instance(s): {} clean, {failed} with problems, {} distinct problem(s), {missing_roots} part root(s) without instances; {} row(s) held, {read} read, {written} written",
        files.len(),
        files.len() - failed,
        problems.len(),
        record.rows.len()
    );
    let unproven = record.rows.len() - written + record.unresolved.len();
    if failed == 0 && missing_roots == 0 && unproven == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
