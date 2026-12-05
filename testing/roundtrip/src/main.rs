//! Usage: roundtrip <deck-list.txt> <report.json> [--out <dir>] [--rows <rows.json>]
//!
//! Reads every listed deck into the model, writes it back and compares the two
//! packages part by part as normalized XML. With `--out`, each written deck is saved
//! under that directory for the Open XML SDK validator and PowerPoint. The opaque
//! fragments the typed parts keep are counted by namespace, per deck and in all. With
//! `--rows`, the coverage table's rows file names the child rows, and a fragment that is
//! one of them (an element the schemas declare in the type that keeps it) is a row the
//! model does not read: it fails the run. Exits 1 when any deck differs or fails to read,
//! or keeps such a fragment.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use typeslides_roundtrip::fragments::{self, Fragment};

struct DeckResult {
    deck: String,
    strict: bool,
    findings: usize,
    differences: Vec<String>,
    fragments: Vec<Fragment>,
    error: Option<String>,
}

fn run(path: &str, out_dir: Option<&str>) -> DeckResult {
    let mut r = DeckResult { deck: path.replace('\\', "/"), strict: false, findings: 0, differences: Vec::new(), fragments: Vec::new(), error: None };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            r.error = Some(e.to_string());
            return r;
        }
    };
    let package = match typeslides_pptx::read(&bytes) {
        Ok(p) => p,
        Err(e) => {
            r.error = Some(format!("read: {e}"));
            return r;
        }
    };
    r.strict = package.strict;
    r.findings = package.findings.len();
    r.fragments = fragments::of_package(&package);
    let written = match typeslides_pptx::write(&package) {
        Ok(w) => w,
        Err(e) => {
            r.error = Some(format!("write: {e}"));
            return r;
        }
    };
    if let Some(dir) = out_dir {
        let name = r.deck.replace('/', "__");
        if let Err(e) = std::fs::write(format!("{dir}/{name}"), &written) {
            r.error = Some(format!("save: {e}"));
        }
    }
    // A Strict deck is written Strict, so both packages are compared in the transitional form (the
    // comparison reads `75%` and `75000` as one value).
    let (reference, written) = if package.strict {
        (strict_reference(&bytes), strict_reference(&written))
    } else {
        (Ok(bytes), Ok(written))
    };
    match reference.and_then(|reference| {
        typecore_ooxml_compare::diff_packages(&reference, &written?).map_err(|e| e.to_string())
    }) {
        Ok(diffs) => r.differences = diffs.into_iter().map(|d| format!("{}: {}", d.part, d.detail)).collect(),
        Err(e) => r.error = Some(format!("compare: {e}")),
    }
    r
}

/// `bytes` with every XML part mapped to its transitional form.
fn strict_reference(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::{Cursor, Read, Write};
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() {
            continue;
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| e.to_string())?.into_owned();
        let xml = name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".vml");
        let data = if xml { typecore_package::to_transitional(&data) } else { data };
        out.start_file(name, options).map_err(|e| e.to_string())?;
        out.write_all(&data).map_err(|e| e.to_string())?;
    }
    Ok(out.finish().map_err(|e| e.to_string())?.into_inner())
}

fn json_escape(s: &str) -> String {
    format!("{s:?}")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: roundtrip <deck-list.txt> <report.json> [--out <dir>] [--rows <rows.json>]");
        return ExitCode::from(2);
    }
    let out_dir = args.iter().position(|a| a == "--out").and_then(|i| args.get(i + 1)).map(String::as_str);
    let rows: Option<BTreeSet<(String, String)>> = match args.iter().position(|a| a == "--rows").and_then(|i| args.get(i + 1)) {
        None => None,
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => Some(fragments::child_rows(&text)),
            Err(e) => {
                eprintln!("{path}: {e}");
                return ExitCode::from(2);
            }
        },
    };
    let Ok(list) = std::fs::read_to_string(&args[0]) else {
        eprintln!("cannot read {}", args[0]);
        return ExitCode::from(2);
    };
    let results: Vec<DeckResult> = list.lines().map(str::trim).filter(|l| !l.is_empty()).map(|p| run(p, out_dir)).collect();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for r in &results {
        for d in &r.differences {
            let part = d.split(':').next().unwrap_or("");
            let kind = part.rsplit('/').next().unwrap_or(part).trim_end_matches(char::is_numeric).to_string();
            *kinds.entry(kind).or_default() += 1;
        }
    }
    let differing = results.iter().filter(|r| !r.differences.is_empty()).count();
    let failed = results.iter().filter(|r| r.error.is_some()).count();
    let strict = results.iter().filter(|r| r.strict).count();
    let findings: usize = results.iter().map(|r| r.findings).sum();
    let mut by_namespace: BTreeMap<String, usize> = BTreeMap::new();
    for r in &results {
        for (namespace, n) in fragments::count_by_namespace(&r.fragments) {
            *by_namespace.entry(namespace).or_default() += n;
        }
    }
    // A fragment that is a row of the coverage table is a declared element the model does not read.
    let unread_rows: Vec<(&str, &Fragment)> = rows.as_ref().map_or_else(Vec::new, |rows| {
        results.iter().flat_map(|r| fragments::in_rows(&r.fragments, rows).into_iter().map(move |f| (r.deck.as_str(), f))).collect()
    });
    let counts_json = |counts: &BTreeMap<String, usize>| counts.iter().map(|(k, v)| format!("{}: {v}", json_escape(k))).collect::<Vec<_>>().join(", ");
    let mut json = format!(
        "{{\n\"decks\": {},\n\"identical\": {},\n\"differing\": {differing},\n\"failed\": {failed},\n\"strict\": {strict},\n\"findings\": {findings},\n\"differences_by_part_kind\": {{{}}},\n\"fragments_by_namespace\": {{{}}},\n\"fragments_that_are_rows\": {},\n\"fragment_decks\": [\n{}\n],\n\"results\": [\n",
        results.len(),
        results.len() - differing - failed,
        kinds.iter().map(|(k, v)| format!("{}: {v}", json_escape(k))).collect::<Vec<_>>().join(", "),
        counts_json(&by_namespace),
        rows.as_ref().map_or("null".to_string(), |_| unread_rows.len().to_string()),
        results
            .iter()
            .filter(|r| !r.fragments.is_empty())
            .map(|r| format!(
                "{{\"deck\": {}, \"namespaces\": {{{}}}, \"fragments\": [{}]}}",
                json_escape(&r.deck),
                counts_json(&fragments::count_by_namespace(&r.fragments)),
                r.fragments.iter().take(20).map(|f| json_escape(&f.describe())).collect::<Vec<_>>().join(", ")
            ))
            .collect::<Vec<_>>()
            .join(",\n")
    );
    let rows: Vec<String> = results
        .iter()
        .filter(|r| !r.differences.is_empty() || r.error.is_some())
        .map(|r| {
            format!(
                "{{\"deck\": {}, \"error\": {}, \"differences\": [{}]}}",
                json_escape(&r.deck),
                r.error.as_deref().map_or("null".into(), json_escape),
                r.differences.iter().take(20).map(|d| json_escape(d)).collect::<Vec<_>>().join(", ")
            )
        })
        .collect();
    json.push_str(&rows.join(",\n"));
    json.push_str("\n]\n}\n");
    if let Err(e) = std::fs::write(&args[1], json) {
        eprintln!("{}: {e}", args[1]);
        return ExitCode::from(2);
    }
    println!(
        "{} deck(s): {} identical, {differing} differing, {failed} failed, {strict} strict, {findings} finding(s), {} opaque fragment(s) in {} namespace(s)",
        results.len(),
        results.len() - differing - failed,
        by_namespace.values().sum::<usize>(),
        by_namespace.len()
    );
    if !unread_rows.is_empty() {
        eprintln!("{} opaque fragment(s) are rows of the coverage table; each is a declared element the model does not read:", unread_rows.len());
        for (deck, f) in unread_rows.iter().take(20) {
            eprintln!("  {deck}: {}", f.describe());
        }
    }
    if differing + failed == 0 && unread_rows.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}
