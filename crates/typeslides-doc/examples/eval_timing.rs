//! One edit evaluated again and again: the full evaluation (every module on a new engine)
//! against the kept one (`typeslides_script::Evaluator`), alternating, each checked equal.
//!
//! `cargo run --release -p typeslides-doc --example eval_timing -- <deck folder> <rounds>
//! <file> <from> <to>`

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use typecore_doc::is_module;
use typecore_script::ModuleSources;
use typeslides_doc::{ENTRY, read_folder};
use typeslides_script::{Evaluator, evaluate};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root, rounds, file, from, to] = args.as_slice() else {
        eprintln!("usage: eval_timing <deck folder> <rounds> <file> <from> <to>");
        std::process::exit(2);
    };
    let rounds: usize = rounds.parse().expect("rounds is a number");
    let files = read_folder(Path::new(root)).expect("the deck reads");
    let transform = |path: &str, bytes: &[u8]| {
        let text = std::str::from_utf8(bytes).expect("the module is UTF-8");
        typeslides_author::transform(path, text).expect("the module transforms")
    };
    let mut modules: BTreeMap<String, String> = files
        .iter()
        .filter(|(p, _)| is_module(p))
        .map(|(p, b)| (p.clone(), transform(p, b)))
        .collect();
    let original = String::from_utf8(files[file.as_str()].clone()).expect("UTF-8");
    assert!(original.contains(from.as_str()), "{file} has no {from:?}");
    let texts = [
        transform(file, original.replacen(from.as_str(), to, 1).as_bytes()),
        transform(file, original.as_bytes()),
    ];
    let mut kept = Evaluator::default();
    kept.evaluate(sources(&modules), ENTRY, true)
        .expect("the deck evaluates");
    let (mut full_ms, mut kept_ms) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        modules.insert(file.clone(), texts[round % 2].clone());
        let before = kept.reuse();
        let started = Instant::now();
        let answer = kept.evaluate(sources(&modules), ENTRY, true);
        kept_ms.push(started.elapsed().as_secs_f64() * 1e3);
        let after = kept.reuse();
        let started = Instant::now();
        let full = evaluate(sources(&modules), ENTRY);
        full_ms.push(started.elapsed().as_secs_f64() * 1e3);
        assert!(answer == full, "round {round}: the kept evaluation differs");
        println!(
            "round {round}: full {:.1} ms, kept {:.1} ms ({} modules run again, {} on a new engine)",
            full_ms[round],
            kept_ms[round],
            after.modules_rerun - before.modules_rerun,
            after.full - before.full,
        );
    }
    for (name, times) in [("full", &mut full_ms), ("kept", &mut kept_ms)] {
        times.sort_by(f64::total_cmp);
        println!(
            "{name}: min {:.1} ms, median {:.1} ms, max {:.1} ms",
            times[0],
            times[times.len() / 2],
            times[times.len() - 1]
        );
    }
}

/// The modules as the evaluator takes them.
fn sources(modules: &BTreeMap<String, String>) -> ModuleSources {
    modules
        .iter()
        .map(|(path, source)| (path.clone(), Arc::from(source.as_str())))
        .collect()
}
