//! Usage: decks <deck-list.txt> [--lines]
//!
//! Reads every listed deck back into the deck it would be written from
//! (`typeslides_pptx::disassemble`) and counts what the deck has no place for, by kind,
//! with an example deck for each. A deck that cannot be read back at all is listed with
//! the reason. Each deck read back is written, read back and written again, and the two
//! packages must be the same bytes: what the package writer writes, it reads back whole.
//! `--lines` also prints every dropped line under its deck. With `--components`, each
//! deck read back also goes through the component tree it would be written from
//! (`Registry::deck_nodes`) and the deck builder, and the package that deck writes is
//! compared with the one the deck read back writes; the differences are counted by part
//! and kind. Exits 1 when any deck fails to read back or the second package differs from
//! the first. `--outline` prints each deck's component tree, components and keys only.
//! `--tsx` takes the component round trip through TSX: each deck is imported as TSX
//! (`typeslides_doc::import_pptx`), evaluated and built, and its package compared the same
//! way. A deck whose only difference is children its source ordered outside the schema's
//! order, which the components write in schema order, counts as the same and is listed.
//! With `--strict`, each deck also takes the tier A round trip `typeslides_doc::round_trip`
//! decides, and `--expect-strict <n>` fails the run when fewer than `n` decks come back byte
//! for byte. `--restructured` imports each deck restructured (`typeslides import`'s default form, tier B) rather
//! than literal, `--strict` restructured at tier A and `--applied` at tier C (R10); the import
//! reports are summed and
//! printed, and with `$TYPECORE_FONTS` set each restructured deck is exported with the
//! app fonts and by estimate and the run fails when the two packages differ (font
//! independence). `--metrics <file.json>` sums the import metrics M1 to M7 over the decks
//! (`docs/design/import-restructuring.md`, 「중단 기준」), over the whole list and over the
//! subset the file's `excluded` globs leave, and fails the run when M1 or M2 falls below the
//! file's or M3 to M7 rises above it for the run's form; `--pin` writes the form's metrics
//! into the file instead. `--repeat <n>` sets R12's repeat threshold.
//! With `--components` every library call `raise` offers for a node of the deck is expanded
//! again and compared with the node (`expand(raise(n)) == n`); a call that differs fails
//! the run. `--expect-same <n>` fails the run when fewer than `n` decks come back through
//! components the same, so the count only grows. `--out <dir>` writes each deck the
//! component round trip builds into `dir`, named by its path with `/` as `__`, for the
//! validator's `--written` check and PowerPoint. Built decks are laid out with text measured
//! in the app font set in `$TYPECORE_FONTS`, or by estimate when it is not set; a folder
//! that is missing or reads no face stops the run at startup with the first file that did not
//! read (exit 2).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};
use std::process::ExitCode;
use std::sync::Arc;

use typeslides_doc::DeckModel;
use typecore_doc::DocError;
use typecore_font::{AppFonts, DirectorySource};
use typeslides_registry::PRESENTATION_COMPONENTS;

/// What a dropped line is about, without the part names that vary from deck to deck.
fn kind(line: &str) -> String {
    let (_, what) = line.split_once(": ").unwrap_or(("", line));
    let what = match what.split_once(" to ") {
        Some((head, _)) => head,
        None => what,
    };
    what.split_whitespace()
        .map(|w| if w.contains('/') && w.contains('.') && !w.starts_with("http") { "<part>" } else { w })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A component tree, one node per line, indented by depth.
/// Raises every node of `node`'s tree that `raise` offers a library call for, and checks
/// `expand(raise(n)) == n` with both sides' conveniences resolved.
fn raise_check(registry: &typeslides_registry::Registry, node: &typecore_registry::Node, raised: &mut usize, failed: &mut dyn FnMut(String)) {
    if !registry.is_library(&node.component)
        && let Some(call) = registry.raise(node)
    {
        *raised += 1;
        let back = registry.expand(&call).map(|e| registry.normalized(&e));
        if back.as_ref().ok() != Some(&registry.normalized(node)) {
            failed(format!("{} raised as {} does not expand back", node.component, call.component));
        }
    }
    for child in &node.children {
        if let typecore_registry::Child::Node(n) = child {
            raise_check(registry, n, raised, failed);
        }
    }
}

fn print_outline(node: &typecore_registry::Node, depth: usize) {
    let props: Vec<&String> = node.props.keys().collect();
    println!("{}{} {:?} {:?}", "  ".repeat(depth), node.component, node.key, props);
    for child in &node.children {
        if let typecore_registry::Child::Node(n) = child {
            print_outline(n, depth + 1);
        }
    }
}

/// A message without its indexes and numbers, so the same kind groups together.
fn generic(text: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in text.chars() {
        match c {
            '[' => skip = true,
            ']' => skip = false,
            _ if skip => {}
            c if c.is_ascii_digit() => {
                if !out.ends_with('#') {
                    out.push('#');
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// What a failed build found, as messages: the diagnostics' own, or the error's first line.
fn doc_findings(e: DocError) -> Vec<String> {
    match e {
        DocError::Model(found) => messages(found),
        other => vec![other.to_string().lines().next().unwrap_or_default().to_string()],
    }
}

fn messages(found: Vec<typecore_registry::Diagnostic>) -> Vec<String> {
    found.into_iter().map(|d| d.message).collect()
}

/// A part name without its number: `ppt/slides/slide3.xml` → `ppt/slides/slide#.xml`.
fn generic_part(name: &str) -> String {
    generic(name)
}

/// The parts whose bytes differ between two packages, with the first difference of each.
fn differing_parts(a: &[u8], b: &[u8]) -> String {
    let parts = |bytes: &[u8]| -> BTreeMap<String, Vec<u8>> {
        let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes.to_vec())) else { return BTreeMap::new() };
        (0..zip.len())
            .filter_map(|i| {
                let mut f = zip.by_index(i).ok()?;
                let mut data = Vec::new();
                f.read_to_end(&mut data).ok()?;
                Some((f.name().ok()?.into_owned(), data))
            })
            .collect()
    };
    let (x, y) = (parts(a), parts(b));
    let names: BTreeSet<&String> = x.keys().chain(y.keys()).collect();
    names
        .into_iter()
        .filter(|n| x.get(*n) != y.get(*n))
        .map(|n| match (x.get(n), y.get(n)) {
            (Some(p), Some(q)) => {
                let at = p.iter().zip(q.iter()).position(|(c, d)| c != d).unwrap_or(p.len().min(q.len()));
                let from = at.saturating_sub(80);
                format!(
                    "{n} at {at}: {:?} / {:?}",
                    String::from_utf8_lossy(&p[from..(at + 80).min(p.len())]),
                    String::from_utf8_lossy(&q[from..(at + 80).min(q.len())])
                )
            }
            _ => format!("{n} on one side only"),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn main() -> ExitCode {
    let Some(list) = std::env::args().nth(1) else {
        eprintln!("usage: decks <deck-list.txt>");
        return ExitCode::from(2);
    };
    let decks = match std::fs::read_to_string(&list) {
        Ok(t) => t.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect::<Vec<_>>(),
        Err(e) => {
            eprintln!("{list}: {e}");
            return ExitCode::from(2);
        }
    };
    let lines = std::env::args().any(|a| a == "--lines");
    let components = std::env::args().any(|a| a == "--components");
    let outline = std::env::args().any(|a| a == "--outline");
    let restructured = std::env::args().any(|a| a == "--restructured");
    let strict = std::env::args().any(|a| a == "--strict");
    let applied = std::env::args().any(|a| a == "--applied");
    let tsx = std::env::args().any(|a| a == "--tsx") || restructured || strict || applied;
    let args: Vec<String> = std::env::args().collect();
    let out_dir: Option<String> = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let expect_same: Option<usize> = args
        .iter()
        .position(|a| a == "--expect-same")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok());
    let fonts = match typecore_font::env::FONTS.get() {
        Some(dir) => match AppFonts::checked(DirectorySource::new(dir)) {
            Ok(f) => Some(Arc::new(f)),
            Err(e) => {
                eprintln!("$TYPECORE_FONTS: {e}");
                return ExitCode::from(2);
            }
        },
        None => {
            if components {
                eprintln!("$TYPECORE_FONTS is not set; text is measured by estimate");
            }
            None
        }
    };
    let registry = typeslides_registry::Registry::new(&PRESENTATION_COMPONENTS);
    let options = typeslides_doc::ImportOptions {
        repeat: args
            .iter()
            .position(|a| a == "--repeat")
            .and_then(|i| args.get(i + 1))
            .and_then(|n| n.parse().ok())
            .unwrap_or(typeslides_doc::ImportOptions::default().repeat),
        form: if strict {
            typeslides_doc::ImportForm::Package
        } else if applied {
            typeslides_doc::ImportForm::Applied
        } else if restructured {
            typeslides_doc::ImportForm::Identity
        } else {
            typeslides_doc::ImportForm::Literal
        },
        fonts: fonts.clone(),
        ..typeslides_doc::ImportOptions::default()
    };
    let mut totals: BTreeMap<String, (usize, usize, BTreeMap<String, usize>)> = BTreeMap::new();
    let mut reverted: Vec<String> = Vec::new();
    let mut unmarked = 0;
    let mut raised = 0;
    let mut raise_failed: Vec<String> = Vec::new();
    let mut font_independent = 0;
    let mut font_dependent: Vec<String> = Vec::new();
    let mut metrics = typeslides_doc::ImportMetrics::default();
    let metrics_file: Option<String> = args
        .iter()
        .position(|a| a == "--metrics")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let pin = std::env::args().any(|a| a == "--pin");
    // The pin file names the decks its subset leaves out (`excluded`, whole-path globs) and
    // holds, for each import form, the metrics of the whole list and of that subset.
    let pinned: serde_json::Value = metrics_file
        .as_ref()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let excluded: Vec<String> = pinned
        .get("excluded")
        .and_then(|e| e.as_array())
        .map(|a| a.iter().filter_map(|g| g.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let mut subset = typeslides_doc::ImportMetrics::default();
    let mut component_kinds: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut component_clean = 0;
    let mut reordered: Vec<String> = Vec::new();
    let mut kinds: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut failed = Vec::new();
    let mut unstable = Vec::new();
    let mut clean = 0;
    let expect_strict: Option<usize> = args
        .iter()
        .position(|a| a == "--expect-strict")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok());
    let mut strict_same = 0;
    let mut strict_carried = 0;
    let mut strict_differing: Vec<String> = Vec::new();
    for deck in &decks {
        // Tier A: the deck imported restructured comes back byte for byte
        // (`typeslides_doc::round_trip`).
        if strict {
            match std::fs::read(deck).map_err(|e| e.to_string()).and_then(|b| typeslides_doc::round_trip(&b, typeslides_doc::ImportForm::Package, fonts.as_ref()).map_err(|e| e.to_string())) {
                Ok(r) => {
                    strict_carried += usize::from(r.carries_original());
                    if r.same() {
                        strict_same += 1;
                    } else {
                        strict_differing.push(format!("{deck}: {}", r.differing.join(", ")));
                    }
                }
                Err(e) => strict_differing.push(format!("{deck}: {e}")),
            }
        }
        let read = std::fs::read(deck).map_err(|e| e.to_string()).and_then(|b| typeslides_pptx::read(&b).map_err(|e| e.to_string()));
        let back = read.and_then(|p| typeslides_pptx::disassemble(&p).map_err(|e| e.to_string()));
        match back {
            Ok(d) => {
                let first = typeslides_pptx::assemble(&d.deck).map_err(|e| e.to_string()).and_then(|p| typeslides_pptx::write(&p).map_err(|e| e.to_string()));
                let second = first.clone().and_then(|b| typeslides_pptx::read(&b).map_err(|e| e.to_string())).and_then(|p| typeslides_pptx::disassemble(&p).map_err(|e| e.to_string())).and_then(|d| typeslides_pptx::assemble(&d.deck).map_err(|e| e.to_string())).and_then(|p| typeslides_pptx::write(&p).map_err(|e| e.to_string()));
                match (&first, &second) {
                    (Ok(a), Ok(b)) if a == b => {}
                    (Ok(a), Ok(b)) => unstable.push(format!("{deck}: {}", differing_parts(a, b))),
                    (Err(e), _) | (_, Err(e)) => unstable.push(format!("{deck}: {e}")),
                }
                if outline {
                    print_outline(&registry.deck_nodes(&d.deck).root, 0);
                }
                if components {
                    let mut found: BTreeSet<String> = BTreeSet::new();
                    let nodes = registry.deck_nodes(&d.deck);
                    // Every call `raise` offers expands back to the node it was raised from.
                    raise_check(&registry, &nodes.root, &mut raised, &mut |n| raise_failed.push(format!("{deck}: {n}")));
                    found.extend(nodes.problems.iter().map(|p| format!("problem: {}", generic(p))));
                    let built = if tsx {
                        let imported = first.clone().map_err(|e| e.to_string()).and_then(|b| typeslides_doc::import_pptx_with_options(&b, &options).map_err(|e| e.to_string()));
                        // A restructured deck is judged against the literal deck at its
                        // tier; the literal deck is what is compared with the package.
                        let literal = match (&imported, options.form.tier()) {
                            (Ok(_), Some(tier)) => Some((tier, first.clone().map_err(|e| e.to_string()).and_then(|b| typeslides_doc::import_pptx(&b).map_err(|e| e.to_string())))),
                            _ => None,
                        };
                        match imported {
                            Ok(i) => {
                                for (code, count) in &i.report.rewrites {
                                    let t = totals.entry(code.clone()).or_default();
                                    t.0 += count.applied;
                                    t.1 += count.kept;
                                    for (reason, n) in &count.reasons {
                                        *t.2.entry(reason.clone()).or_default() += n;
                                    }
                                }
                                reverted.extend(i.report.reverted.iter().map(|r| format!("{deck}: {r}")));
                                unmarked += i.report.unmarked.len();
                                metrics += i.report.metrics;
                                if !excluded.iter().any(|g| typecore_registry::glob_matches(g, deck)) {
                                    subset += i.report.metrics;
                                }
                                // Font independence: the restructured deck writes the same
                                // package with the app fonts and by estimate.
                                if fonts.is_some() {
                                    let with = typeslides_doc::export_pptx(&i.files, typeslides_doc::ENTRY, fonts.as_ref());
                                    let without = typeslides_doc::export_pptx(&i.files, typeslides_doc::ENTRY, None);
                                    match (with, without) {
                                        (Ok(a), Ok(b)) if a == b => font_independent += 1,
                                        (Ok(a), Ok(b)) => font_dependent.push(format!("{deck}: {}", differing_parts(&a, &b))),
                                        (Err(e), _) | (_, Err(e)) => font_dependent.push(format!("{deck}: {e}")),
                                    }
                                }
                                let rebuilt = typeslides_doc::build(&i.files, typeslides_doc::ENTRY, fonts.as_ref()).map_err(doc_findings);
                                match (literal, rebuilt) {
                                    (Some((tier, Ok(l))), Ok(r)) => match typeslides_doc::build(&l.files, typeslides_doc::ENTRY, fonts.as_ref()).map_err(doc_findings) {
                                        Ok(lb) => {
                                            if let Err(d) = typeslides_doc::same_deck(&lb, &r, &tier) {
                                                found.extend(d.iter().take(5).map(|d| format!("restructured: {}", generic(&d.to_string()))));
                                            }
                                            Ok(lb)
                                        }
                                        Err(e) => Err(e),
                                    },
                                    (Some((_, Err(e))), _) => Err(vec![format!("literal import: {e}")]),
                                    (_, rebuilt) => rebuilt,
                                }
                            }
                            Err(e) => Err(vec![format!("import: {e}")]),
                        }
                    } else {
                        let mut files = d.deck.assets.to_map();
                        files.extend(nodes.files.clone());
                        typeslides_registry::build_deck(&registry, &nodes.root, &files)
                            .map_err(messages)
                            .and_then(|b| typeslides_doc::lay_out(b, &files, fonts.as_ref()).map_err(doc_findings))
                    };
                    match built {
                        Ok(rebuilt) => {
                            let a = first.clone();
                            let b = typeslides_pptx::assemble(&DeckModel::of(&rebuilt).deck).map_err(|e| e.to_string()).and_then(|p| typeslides_pptx::write(&p).map_err(|e| e.to_string()));
                            match (a, b) {
                                (Ok(a), Ok(b)) => {
                                    if let Some(dir) = &out_dir {
                                        let name = deck.replace('/', "__");
                                        if let Err(e) = std::fs::write(format!("{dir}/{name}"), &b) {
                                            eprintln!("{dir}/{name}: {e}");
                                        }
                                    }
                                    // Children the source ordered outside the schema's order come
                                    // back in schema order, as an edited node is written
                                    // (docs/design/components.md); such a deck counts as the same
                                    // and is listed.
                                    match typecore_ooxml_compare::compare_packages(&a, &b) {
                                        Ok(typecore_ooxml_compare::Comparison::Same) => {}
                                        Ok(typecore_ooxml_compare::Comparison::ChildOrderOnly) => reordered.push(deck.clone()),
                                        Ok(typecore_ooxml_compare::Comparison::Different(rest)) => found.extend(rest.into_iter().map(|d| format!("{}: {}", generic_part(&d.part), generic(&d.detail)))),
                                        Err(e) => {
                                            found.insert(format!("compare: {e}"));
                                        }
                                    }
                                }
                                (_, Err(e)) => {
                                    found.insert(format!("rebuilt deck does not write: {e}"));
                                }
                                (Err(_), _) => {}
                            }
                        }
                        Err(findings) => found.extend(findings.into_iter().map(|f| format!("builder: {}", generic(&f)))),
                    }
                    if found.is_empty() {
                        component_clean += 1;
                    }
                    for k in found {
                        let e = component_kinds.entry(k).or_insert((0, deck.clone()));
                        e.0 += 1;
                    }
                }
                if d.dropped.is_empty() {
                    clean += 1;
                } else if lines {
                    println!("{deck}");
                    for line in &d.dropped {
                        println!("    {line}");
                    }
                }
                let mut seen = BTreeSet::new();
                for line in &d.dropped {
                    let k = kind(line);
                    if seen.insert(k.clone()) {
                        let e = kinds.entry(k).or_insert((0, deck.clone()));
                        e.0 += 1;
                    }
                }
            }
            Err(e) => failed.push(format!("{deck}: {e}")),
        }
    }
    let mut sorted: Vec<_> = kinds.into_iter().collect();
    sorted.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));
    for (k, (count, example)) in &sorted {
        println!("{count:5} {k}  [{example}]");
    }
    if components {
        let mut sorted: Vec<_> = component_kinds.iter().collect();
        sorted.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
        println!("Component round trip:");
        for (k, (count, example)) in sorted.iter().take(80) {
            println!("{count:5} {}  [{example}]", k.chars().take(240).collect::<String>());
        }
        if !reordered.is_empty() {
            println!("{} deck(s) come back the same with the children their source ordered outside the schema's order written in schema order:", reordered.len());
            for deck in &reordered {
                println!("    {deck}");
            }
        }
        if restructured || strict || applied {
            println!("Restructuring:");
            for (code, (applied, kept, reasons)) in &totals {
                let reasons: Vec<String> = reasons.iter().map(|(r, n)| format!("{n} {r}")).collect();
                println!("    {code}: {applied} applied, {kept} kept {reasons:?}");
            }
            println!("    {unmarked} module(s) written without the import marker");
            for r in &reverted {
                println!("    reverted {}", r.chars().take(300).collect::<String>());
            }
        }
        println!("{component_clean} deck(s) come back through components the same; {} distinct difference(s)", component_kinds.len());
    }
    for f in &failed {
        println!("FAILED {f}");
    }
    for u in &unstable {
        println!("NOT A FIXPOINT {}", u.chars().take(600).collect::<String>());
    }
    println!(
        "{} deck(s): {clean} carried whole, {} read back with parts left out, {} failed, {} not written back the same",
        decks.len(),
        decks.len() - clean - failed.len(),
        failed.len(),
        unstable.len()
    );
    if components {
        println!(
            "raise and expand: {raised} call(s) raised, {} do not expand back to their node",
            raise_failed.len()
        );
        for f in &raise_failed {
            println!("    {}", f.chars().take(300).collect::<String>());
        }
    }
    if (restructured || strict || applied) && fonts.is_some() {
        println!(
            "Font independence: {font_independent} restructured deck(s) write the same package with the app fonts and by estimate, {} do not",
            font_dependent.len()
        );
        for d in &font_dependent {
            println!("    {}", d.chars().take(600).collect::<String>());
        }
    }
    if strict {
        println!("Tier A: {strict_same} deck(s) come back from import byte for byte; {} do not", strict_differing.len());
        println!("Written back: {strict_carried} deck(s) carry every original byte of a part an edit writes again");
        for d in &strict_differing {
            println!("    {}", d.chars().take(300).collect::<String>());
        }
    }
    let strict_failed = expect_strict.is_some_and(|n| strict_same < n);
    if strict_failed {
        println!("FAILED: fewer than {} deck(s) come back from import byte for byte", expect_strict.unwrap_or(0));
    }
    let mut metrics_failed = false;
    if let Some(path) = &metrics_file {
        let form = if strict { "package" } else if applied { "applied" } else { "identity" };
        let show = |scope: &str, m: &typeslides_doc::ImportMetrics| {
            println!(
                "Metrics ({form}, {scope}) over {} frame element(s): M1 {:.4}, M2 {:.4}, M3 {}, M4 {:.4}, M5 {:.4}, M6 {:.1}, M7 {}, module bytes {}",
                m.frame_elements, m.m1(), m.m2(), m.m3(), m.m4(), m.m5(), m.m6(), m.m7(), m.module_bytes
            );
        };
        show("whole", &metrics);
        show("subset", &subset);
        if pin {
            let mut file = pinned.clone();
            if !file.is_object() {
                file = serde_json::json!({});
            }
            file["excluded"] = serde_json::json!(excluded);
            file[form] = serde_json::json!({
                "whole": serde_json::to_value(metrics).unwrap_or_default(),
                "subset": serde_json::to_value(subset).unwrap_or_default(),
            });
            let text = serde_json::to_string_pretty(&file).unwrap_or_default();
            if let Err(e) = std::fs::write(path, format!("{text}\n")) {
                eprintln!("{path}: {e}");
                metrics_failed = true;
            }
        } else {
            for (scope, m) in [("whole", &metrics), ("subset", &subset)] {
                let Some(p) = pinned
                    .get(form)
                    .and_then(|f| f.get(scope))
                    .and_then(|v| serde_json::from_value::<typeslides_doc::ImportMetrics>(v.clone()).ok())
                else {
                    println!("{path}: no {form} {scope} metrics; pin them (--pin)");
                    metrics_failed = true;
                    continue;
                };
                // A ratio may not move the wrong way; a small float tolerance absorbs nothing
                // but rounding.
                let worse = |now: f64, then: f64, up_is_bad: bool| if up_is_bad { now > then + 1e-9 } else { now + 1e-9 < then };
                let checks = [
                    ("M1", worse(m.m1(), p.m1(), false)),
                    ("M2", worse(m.m2(), p.m2(), false)),
                    ("M3", m.m3() > p.m3()),
                    ("M4", worse(m.m4(), p.m4(), true)),
                    ("M5", worse(m.m5(), p.m5(), true)),
                    ("M6", worse(m.m6(), p.m6(), true)),
                    ("M7", m.m7() > p.m7()),
                ];
                for (name, bad) in checks {
                    if bad {
                        println!("{name} ({form}, {scope}) moved the wrong way against {path}; a change that means it updates the file in the same commit (--pin)");
                        metrics_failed = true;
                    }
                }
            }
        }
    }
    let too_few = expect_same.is_some_and(|n| component_clean < n);
    if too_few {
        println!("fewer decks come back through components the same than the {} expected", expect_same.unwrap_or_default());
    }
    if failed.is_empty() && unstable.is_empty() && !too_few && !strict_failed && !metrics_failed && font_dependent.is_empty() && raise_failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
