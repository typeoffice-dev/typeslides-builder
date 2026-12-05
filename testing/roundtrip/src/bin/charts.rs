//! The measurement the chart-residue question waits on (`docs/design/import-restructuring.md`,
//! 「결정 대기」): how the charts of a set of decks fare under R8, and how much of a chart's
//! printed props its data is.
//!
//! `charts <dir>...` reads every `.pptx` under the folders, once per distinct content, counts
//! each chart by the group its plot area holds, imports the deck restructured (tier B, text
//! measured by estimate) and sums R8's report, and prints, for the charts R8 leaves literal,
//! the share of their printed props the series data takes (the names, categories and values
//! a `Chart` taking `categories` and `series` would fold). The output is counts only.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use typeslides_registry::Registry;
use typecore_registry::{Child, Node, Prop};
use typeslides_registry::PRESENTATION_COMPONENTS;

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

fn charts<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
    if node.component == "Chart" {
        out.push(node);
    }
    for child in &node.children {
        if let Child::Node(n) = child {
            charts(n, out);
        }
    }
}

/// The value at `path`, a list of one item read as the item.
fn at<'p>(value: &'p Prop, path: &[&str]) -> Option<&'p Prop> {
    path.iter().try_fold(value, |v, k| {
        let v = match v {
            Prop::List(items) if items.len() == 1 => &items[0],
            other => other,
        };
        match v {
            Prop::Object(o) => o.get(*k),
            _ => None,
        }
    })
}

/// The chart group a chart's plot area holds (`barChart`), or `several`.
fn kind(chart: &Node) -> String {
    let props = Prop::Object(chart.props.clone());
    let Some(Prop::Object(plot)) = at(&props, &["chart", "plotArea"]) else {
        return "none".into();
    };
    let groups: Vec<&String> = plot.keys().filter(|k| k.ends_with("Chart")).collect();
    match groups.as_slice() {
        [one] => (*one).clone(),
        [] => "none".into(),
        _ => "several".into(),
    }
}

/// The printed size of a chart's props, and of the part of them its series data is: each
/// series' name, categories and values (`tx`, `cat`, `val`, and `xVal`, `yVal` of a scatter).
fn sizes(chart: &Node) -> (usize, usize) {
    let total = typeslides_author::print_attributes(&chart.props).len();
    let mut data = BTreeMap::new();
    let props = Prop::Object(chart.props.clone());
    if let Some(Prop::Object(plot)) = at(&props, &["chart", "plotArea"]) {
        for (k, group) in plot {
            if !k.ends_with("Chart") {
                continue;
            }
            let groups = match group {
                Prop::List(items) => items.iter().collect::<Vec<_>>(),
                one => vec![one],
            };
            for g in groups {
                let Some(ser) = at(g, &["ser"]) else { continue };
                let list = match ser {
                    Prop::List(items) => items.iter().collect::<Vec<_>>(),
                    one => vec![one],
                };
                for s in list {
                    let Prop::Object(s) = s else { continue };
                    for field in ["tx", "cat", "val", "xVal", "yVal"] {
                        if let Some(v) = s.get(field) {
                            data.insert(format!("{}{field}", data.len()), v.clone());
                        }
                    }
                }
            }
        }
    }
    (total, typeslides_author::print_attributes(&data).len())
}

fn hash(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn main() -> ExitCode {
    let dirs: Vec<String> = std::env::args().skip(1).collect();
    if dirs.is_empty() {
        eprintln!("charts <dir>...");
        return ExitCode::from(2);
    }
    let mut paths = Vec::new();
    for d in &dirs {
        decks(Path::new(d), &mut paths);
    }
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let options = typeslides_doc::ImportOptions::default();
    let mut seen = BTreeSet::new();
    let (mut read, mut failed, mut with_charts) = (0, 0, 0);
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut r8 = typeslides_doc::RewriteCount::default();
    let (mut literal_total, mut literal_data, mut literal_count) = (0usize, 0usize, 0usize);
    for path in &paths {
        let Ok(bytes) = std::fs::read(path) else {
            failed += 1;
            continue;
        };
        if !seen.insert(hash(&bytes)) {
            continue;
        }
        let Ok(back) = typeslides_pptx::read(&bytes)
            .map_err(|e| e.to_string())
            .and_then(|p| typeslides_pptx::disassemble(&p).map_err(|e| e.to_string()))
        else {
            failed += 1;
            continue;
        };
        read += 1;
        let nodes = registry.deck_nodes(&back.deck);
        let mut found = Vec::new();
        charts(&nodes.root, &mut found);
        if found.is_empty() {
            continue;
        }
        with_charts += 1;
        for c in &found {
            *kinds.entry(kind(c)).or_default() += 1;
        }
        let Ok(imported) = typeslides_doc::import_pptx_with_options(&bytes, &options) else {
            failed += 1;
            continue;
        };
        if let Some(count) = imported.report.rewrites.get("R8") {
            r8.applied += count.applied;
            r8.kept += count.kept;
            for (reason, n) in &count.reasons {
                *r8.reasons.entry(reason.clone()).or_default() += n;
            }
        }
        // The charts the restructured deck still writes as `Chart`.
        let Ok(evaluated) = typeslides_doc::evaluate(&imported.files, typeslides_doc::ENTRY) else {
            continue;
        };
        let mut left = Vec::new();
        charts(&evaluated.root, &mut left);
        for c in left {
            let (total, data) = sizes(c);
            literal_total += total;
            literal_data += data;
            literal_count += 1;
        }
    }
    println!(
        "{} deck file(s), {} distinct, {read} read, {failed} failed; {with_charts} with charts",
        paths.len(),
        seen.len()
    );
    let total: usize = kinds.values().sum();
    println!("{total} chart(s) by plot-area group: {kinds:?}");
    println!(
        "R8: {} applied, {} kept {:?}",
        r8.applied, r8.kept, r8.reasons
    );
    if literal_count > 0 {
        println!(
            "{literal_count} chart(s) left as Chart: their series data is {literal_data} of {literal_total} printed bytes ({:.1}%)",
            100.0 * literal_data as f64 / literal_total as f64
        );
    }
    ExitCode::SUCCESS
}
