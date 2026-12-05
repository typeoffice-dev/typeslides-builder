//! The measurement R14 waits on (`docs/design/import-restructuring.md`, 「결정 대기」): how
//! many decks keep a default Office master unchanged.
//!
//! `masters <dir>...` reads every `.pptx` under the folders, once per distinct content, and
//! fingerprints each master: its XML, its theme's and its slide layouts', as the model
//! writes them, with what differs from deck to deck for the same master taken out (the
//! `p14:creationId` values and relationship ids). A master whose theme is named after
//! Office and whose fingerprint two decks or more share is a default Office master kept
//! unchanged: decks that share nothing else share it because PowerPoint wrote it. The
//! output is counts only, so it can be run over folders whose decks are not to be quoted.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn decks(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.starts_with('.') || name.starts_with("~$") {
            continue;
        }
        if path.is_dir() {
            decks(&path, out);
        } else if name.ends_with(".pptx") {
            out.push(path);
        }
    }
}

fn hash(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// `xml` with every value of the attribute `name` emptied.
fn blank(xml: &str, name: &str) -> String {
    let needle = format!(" {name}=\"");
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(at) = rest.find(&needle) {
        let start = at + needle.len();
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('"').unwrap_or(rest.len());
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The first value of attribute `attr` on the first `<tag ` after `after` in `xml`.
fn attribute_after(xml: &str, after: &str, tag: &str, attr: &str) -> String {
    let from = xml.find(after).map_or(xml, |i| &xml[i..]);
    let Some(at) = from.find(&format!("<{tag} ")) else {
        return String::new();
    };
    let rest = &from[at..];
    let end = rest.find('>').unwrap_or(rest.len());
    rest[..end]
        .split_once(&format!(" {attr}=\""))
        .and_then(|(_, v)| v.split_once('"'))
        .map(|(v, _)| v.to_string())
        .unwrap_or_default()
}

/// What tells two default masters apart without naming a deck: the theme's name and fonts,
/// the slide size and the number of slide layouts.
fn describe(master: &typeslides_model::deck::Master, presentation: &str) -> String {
    let theme = typecore_ooxml::write_fragment(&master.theme, "a:theme");
    format!(
        "theme {:?}, major {:?}/{:?}, minor {:?}/{:?}, slide {}x{} EMU, {} slide layout(s)",
        theme
            .split_once(" name=\"")
            .and_then(|(_, r)| r.split_once('"'))
            .map(|(n, _)| n)
            .unwrap_or_default(),
        attribute_after(&theme, "<a:majorFont", "a:latin", "typeface"),
        attribute_after(&theme, "<a:majorFont", "a:ea", "typeface"),
        attribute_after(&theme, "<a:minorFont", "a:latin", "typeface"),
        attribute_after(&theme, "<a:minorFont", "a:ea", "typeface"),
        attribute_after(presentation, "", "p:sldSz", "cx"),
        attribute_after(presentation, "", "p:sldSz", "cy"),
        master.layouts.len()
    )
}

/// What a master is, as two decks with the same master write it.
fn fingerprint(master: &typeslides_model::deck::Master) -> (String, u64) {
    let theme = typecore_ooxml::write_fragment(&master.theme, "a:theme");
    let mut text = theme.clone();
    text.push_str(&typecore_ooxml::write_fragment(&master.master, "p:sldMaster"));
    for layout in &master.layouts {
        text.push_str(&typecore_ooxml::write_fragment(&layout.layout, "p:sldLayout"));
    }
    for attribute in ["val", "r:id", "r:embed", "r:link"] {
        // A creation id is the only `val` that differs between copies of one master; the
        // other `val`s are kept by blanking only inside creation ids.
        if attribute == "val" {
            text = text
                .split("<p14:creationId")
                .enumerate()
                .map(|(i, piece)| if i == 0 { piece.to_string() } else { blank(piece, "val") })
                .collect::<Vec<_>>()
                .join("<p14:creationId");
        } else {
            text = blank(&text, attribute);
        }
    }
    let name = theme
        .split_once(" name=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(name, _)| name.to_string())
        .unwrap_or_default();
    (name, hash(text.as_bytes()))
}

fn main() -> ExitCode {
    let dirs: Vec<String> = std::env::args().skip(1).collect();
    if dirs.is_empty() {
        eprintln!("masters <dir>...");
        return ExitCode::from(2);
    }
    let mut paths = Vec::new();
    for d in &dirs {
        decks(Path::new(d), &mut paths);
    }
    let mut seen = BTreeSet::new();
    let mut failed = 0;
    // Each deck's masters: whether its theme is named after Office, and its fingerprint.
    let mut read: Vec<Vec<(bool, u64)>> = Vec::new();
    let mut described: BTreeMap<u64, String> = BTreeMap::new();
    for path in &paths {
        let Ok(bytes) = std::fs::read(path) else {
            failed += 1;
            continue;
        };
        if !seen.insert(hash(&bytes)) {
            continue;
        }
        let deck = typeslides_pptx::read(&bytes)
            .map_err(|e| e.to_string())
            .and_then(|p| typeslides_pptx::disassemble(&p).map_err(|e| e.to_string()));
        match deck {
            Ok(back) => {
                let presentation =
                    typecore_ooxml::write_fragment(&back.deck.presentation, "p:presentation");
                read.push(
                    back.deck
                        .masters
                        .iter()
                        .map(|m| {
                            let (name, print) = fingerprint(m);
                            described
                                .entry(print)
                                .or_insert_with(|| describe(m, &presentation));
                            (name.contains("Office"), print)
                        })
                        .collect(),
                )
            }
            Err(_) => failed += 1,
        }
    }
    let mut decks_of: BTreeMap<u64, usize> = BTreeMap::new();
    for masters in &read {
        let distinct: BTreeSet<u64> = masters.iter().map(|(_, p)| *p).collect();
        for p in distinct {
            *decks_of.entry(p).or_default() += 1;
        }
    }
    let office_named = read.iter().filter(|m| m.iter().any(|(o, _)| *o)).count();
    let kept = |masters: &Vec<(bool, u64)>| {
        masters.iter().any(|(office, p)| *office && decks_of[p] >= 2)
    };
    let only = |masters: &Vec<(bool, u64)>| {
        !masters.is_empty() && masters.iter().all(|(office, p)| *office && decks_of[p] >= 2)
    };
    let with_kept = read.iter().filter(|m| kept(m)).count();
    let only_kept = read.iter().filter(|m| only(m)).count();
    let mut shared: Vec<usize> = decks_of.values().copied().filter(|n| *n >= 2).collect();
    shared.sort_unstable_by(|a, b| b.cmp(a));
    let masters: usize = read.iter().map(Vec::len).sum();
    println!(
        "{} deck file(s), {} distinct, {} read, {failed} failed; {masters} master(s)",
        paths.len(),
        seen.len(),
        read.len()
    );
    println!("{office_named} deck(s) have a master whose theme is named after Office");
    println!(
        "{with_kept} deck(s) keep a default Office master unchanged (an Office-named master two decks or more share), {only_kept} of them with no other master"
    );
    println!("master fingerprints two decks or more share, by how many decks: {shared:?}");
    let mut clusters: Vec<(usize, &String)> = decks_of
        .iter()
        .filter(|(_, n)| **n >= 2)
        .map(|(p, n)| (*n, &described[p]))
        .collect();
    clusters.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    for (n, d) in clusters {
        println!("    {n} deck(s): {d}");
    }
    ExitCode::SUCCESS
}
