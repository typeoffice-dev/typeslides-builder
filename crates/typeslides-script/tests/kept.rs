//! The kept evaluation against the full one: after every edit, [`Evaluator::evaluate`] answers
//! what [`evaluate`] answers for the same modules, and runs again only what the edit reaches.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_script::{ModuleSources, Reuse, SUPERSEDED_FLOOR, ScriptError};
use typeslides_author::transform;
use typeslides_script::{Evaluator, evaluate};

const RUNTIME: &str = "import { jsx } from '@typeslides/components/jsx-runtime';\n\
                       import { Presentation, Slide, Title } from '@typeslides/components';\n";

/// A slide module titled `title` through the component module `./parts.js`.
fn slide(title: &str) -> String {
    format!(
        "{RUNTIME}import {{ heading }} from './parts.js';\nexport default jsx(Slide, {{ children: [heading('{title}')] }});"
    )
}

/// The deck: the slides `a` and `b` in order.
fn deck() -> BTreeMap<String, String> {
    [
        (
            "deck.js",
            format!("{RUNTIME}import a from './slides/a.js';\nimport b from './slides/b.js';\nexport default jsx(Presentation, {{ children: [a, b] }});"),
        ),
        (
            "slides/parts.js",
            format!("{RUNTIME}export function heading(text) {{ return jsx(Title, {{ children: [text] }}); }}"),
        ),
        ("slides/a.js", slide("A")),
        ("slides/b.js", slide("B")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

/// Evaluates `modules` through `kept` and checks the answer is the full evaluation's;
/// answers what this evaluation ran.
fn same(kept: &mut Evaluator, modules: &BTreeMap<String, String>) -> Reuse {
    same_of(kept, &sources(modules))
}

/// [`same`] of modules as the evaluator takes them.
fn same_of(kept: &mut Evaluator, modules: &ModuleSources) -> Reuse {
    let before = kept.reuse();
    let full = evaluate(modules.clone(), "deck.js");
    let answer = kept.evaluate(modules.clone(), "deck.js", true);
    assert_eq!(answer, full, "the kept evaluation answers as the full one");
    let after = kept.reuse();
    Reuse {
        full: after.full - before.full,
        kept: after.kept - before.kept,
        modules_rerun: after.modules_rerun - before.modules_rerun,
        retried: after.retried - before.retried,
        ..Reuse::default()
    }
}

fn kept_run(modules_rerun: u64) -> Reuse {
    Reuse {
        kept: 1,
        modules_rerun,
        ..Reuse::default()
    }
}

fn full_run() -> Reuse {
    Reuse {
        full: 1,
        ..Reuse::default()
    }
}

#[test]
fn a_slide_edit_runs_the_slide_alone_when_its_importer_places_it_as_a_child() {
    let mut modules = deck();
    let mut kept = Evaluator::default();
    assert_eq!(same(&mut kept, &modules), full_run());
    modules.insert("slides/a.js".into(), slide("A edited"));
    assert_eq!(
        same(&mut kept, &modules),
        kept_run(1),
        "the slide alone: the deck places it as a child, so its new element stands in the tree"
    );
    assert_eq!(same(&mut kept, &modules), kept_run(0), "nothing changed");
}

#[test]
fn a_shared_component_edit_runs_every_module_importing_it() {
    let mut modules = deck();
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    modules.insert(
        "slides/parts.js".into(),
        format!("{RUNTIME}export function heading(text) {{ return jsx(Title, {{ name: 'h', children: [text, '!'] }}); }}"),
    );
    assert_eq!(same(&mut kept, &modules), kept_run(4));
}

#[test]
fn a_deck_edit_runs_the_deck_alone() {
    let mut modules = deck();
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    modules.insert(
        "deck.js".into(),
        format!("{RUNTIME}import a from './slides/a.js';\nimport b from './slides/b.js';\nexport default jsx(Presentation, {{ children: [b, a] }});"),
    );
    assert_eq!(same(&mut kept, &modules), kept_run(1));
}

#[test]
fn modules_added_and_removed_answer_as_the_full_evaluation() {
    let mut modules = deck();
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    // Added: a slide imports a module new to the deck.
    modules.insert(
        "slides/note.js".into(),
        "export const note = 'from a new module';".into(),
    );
    modules.insert(
        "slides/a.js".into(),
        format!("{RUNTIME}import {{ heading }} from './parts.js';\nimport {{ note }} from './note.js';\nexport default jsx(Slide, {{ children: [heading(note)] }});"),
    );
    assert_eq!(same(&mut kept, &modules), kept_run(1));
    // Removed while still imported: the full evaluation's error.
    modules.remove("slides/note.js");
    let r = same(&mut kept, &modules);
    assert_eq!((r.retried, r.full), (1, 1));
    // Removed with its import.
    modules.insert("slides/a.js".into(), slide("A"));
    assert_eq!(same(&mut kept, &modules), full_run());
    assert_eq!(same(&mut kept, &modules), kept_run(0));
    // An import dropped, then the module it named removed: nothing evaluated reaches it.
    modules.insert(
        "slides/note.js".into(),
        "export const note = 'from a new module';".into(),
    );
    assert_eq!(same(&mut kept, &modules), kept_run(0));
    modules.insert(
        "slides/a.js".into(),
        format!("{RUNTIME}import {{ heading }} from './parts.js';\nimport {{ note }} from './note.js';\nexport default jsx(Slide, {{ children: [heading(note)] }});"),
    );
    assert_eq!(same(&mut kept, &modules), kept_run(1));
    modules.insert("slides/a.js".into(), slide("A"));
    assert_eq!(same(&mut kept, &modules), kept_run(1));
    modules.remove("slides/note.js");
    assert_eq!(
        same(&mut kept, &modules),
        kept_run(0),
        "the module was let go with the last import of it"
    );
    // A module no module imports changes nothing.
    modules.insert("slides/unused.js".into(), "export const x = 1;".into());
    assert_eq!(same(&mut kept, &modules), kept_run(0));
}

#[test]
fn another_entry_runs_on_a_new_engine() {
    let mut modules = deck();
    modules.insert(
        "other.js".into(),
        format!("{RUNTIME}import b from './slides/b.js';\nexport default jsx(Presentation, {{ children: [b] }});"),
    );
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    let full = evaluate(sources(&modules), "other.js");
    assert_eq!(kept.evaluate(sources(&modules), "other.js", true), full);
    assert_eq!(kept.reuse().full, 2);
}

#[test]
fn an_import_that_resolves_elsewhere_runs_its_importer_again() {
    let mut modules = deck();
    modules.insert(
        "slides/text/index.ts".into(),
        "export const text = 'index';".into(),
    );
    modules.insert(
        "slides/a.js".into(),
        format!("{RUNTIME}import {{ heading }} from './parts.js';\nimport {{ text }} from './text';\nexport default jsx(Slide, {{ children: [heading(text)] }});"),
    );
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    // `./text` now resolves to `text.js` before `text/index.ts`; no module source changed.
    modules.insert(
        "slides/text.js".into(),
        "export const text = 'file';".into(),
    );
    assert_eq!(same(&mut kept, &modules), kept_run(2));
}

#[test]
fn an_error_and_its_repair_answer_as_the_full_evaluation() {
    let mut modules = deck();
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    let good = modules["slides/b.js"].clone();
    modules.insert("slides/b.js".into(), "export default (;".into());
    let r = same(&mut kept, &modules);
    assert_eq!((r.retried, r.full), (1, 1), "a syntax error");
    modules.insert("slides/b.js".into(), good.clone());
    assert_eq!(same(&mut kept, &modules), full_run());
    modules.insert(
        "slides/b.js".into(),
        format!("{RUNTIME}throw new Error('no slide');"),
    );
    let r = same(&mut kept, &modules);
    assert_eq!((r.retried, r.full), (1, 1), "a module that throws");
    modules.insert("slides/b.js".into(), good);
    assert_eq!(same(&mut kept, &modules), full_run());
}

#[test]
fn state_written_across_modules_is_evaluated_on_a_new_engine() {
    // `next` keeps a count in its module: running `b` again on the kept engine would number
    // its slide 3, where every module run on a new engine numbers it 2.
    let mut modules = deck();
    modules.insert(
        "slides/parts.js".into(),
        format!("{RUNTIME}let n = 0;\nexport function heading(text) {{ n += 1; return jsx(Title, {{ children: [text, String(n)] }}); }}"),
    );
    let mut kept = Evaluator::default();
    let full = evaluate(sources(&modules), "deck.js");
    assert_eq!(kept.evaluate(sources(&modules), "deck.js", false), full);
    modules.insert("slides/b.js".into(), slide("B edited"));
    let full = evaluate(sources(&modules), "deck.js");
    assert_eq!(kept.evaluate(sources(&modules), "deck.js", false), full);
    assert_eq!(kept.reuse().kept, 0);
    assert_eq!(kept.held(), (0, 0), "no engine is kept for such a deck");

    // Kept anyway, the count goes on from the first evaluation.
    let mut wrong = Evaluator::default();
    wrong.evaluate(sources(&modules), "deck.js", true).unwrap();
    modules.insert("slides/b.js".into(), slide("B again"));
    assert_ne!(
        wrong.evaluate(sources(&modules), "deck.js", true),
        evaluate(sources(&modules), "deck.js")
    );
}

#[test]
fn the_same_edit_repeated_keeps_what_it_holds_bounded() {
    const K: usize = 400;
    // A slide of about 64 KiB, so the superseded instances pass the floor every few edits.
    let long = "x".repeat(64 * 1024);
    let edits = ["A", "B"].map(|title| {
        let mut modules = deck();
        modules.insert("slides/a.js".into(), slide(&format!("{title} {long}")));
        sources(&modules)
    });
    let mut kept = Evaluator::default();
    same(&mut kept, &deck());
    let (_, start_memory) = kept.held();
    let entries = kept.entries();
    let mut fresh = 0;
    let mut most = (0, 0);
    for k in 0..K {
        let modules = &edits[k % 2];
        let r = same_of(&mut kept, modules);
        fresh += r.full;
        let live: usize = modules.values().map(|source| source.len()).sum();
        let (bytes, memory) = kept.held();
        // Live modules, superseded ones up to the bound, and the last edit's.
        let bound = live
            + live.max(SUPERSEDED_FLOOR)
            + modules["slides/a.js"].len()
            + modules["deck.js"].len();
        assert!(
            bytes <= bound,
            "round {k}: {bytes} source bytes held against {bound}"
        );
        assert_eq!(
            kept.entries(),
            entries,
            "round {k}: the record of the loaded modules holds one entry per module and import"
        );
        most = (most.0.max(bytes), most.1.max(memory));
    }
    assert!(fresh > 0, "the engine was started anew");
    assert!(
        fresh < K as u64 / 4,
        "most edits ran on the kept engine: {fresh} of {K} on a new one"
    );
    assert!(
        most.1 < start_memory + 16 * SUPERSEDED_FLOOR as i64,
        "allocated bytes stay bounded: {} against {start_memory} for a new engine",
        most.1
    );
}

#[test]
fn an_evaluation_a_new_engine_would_stop_runs_on_a_new_engine() {
    // The engine asks whether to stop on a count of backward jumps and calls, the same on
    // every platform: a loop of `turns` turns asks about `turns` times, and a new engine
    // stops at `INTERRUPT_BUDGET` times ten thousand.
    let spin = |turns: u64| {
        format!(
            "{RUNTIME}import {{ heading }} from './parts.js';\nlet n = {turns};\ndo {{}} while (--n);\nexport default jsx(Slide, {{ children: [heading('spun')] }});"
        )
    };
    // Each slide alone takes three fifths of the budget: two are stopped.
    let share = 600_000_000;
    let mut modules = deck();
    modules.insert("slides/a.js".into(), spin(share));
    let mut kept = Evaluator::default();
    kept.evaluate(sources(&modules), "deck.js", true)
        .expect("one slide alone fits the budget");
    modules.insert("slides/b.js".into(), spin(share));
    let answer = kept.evaluate(sources(&modules), "deck.js", true);
    assert!(
        matches!(&answer, Err(ScriptError::Thrown { message, .. }) if message.contains("interrupted")),
        "a new engine stops the deck: {answer:?}"
    );
    let reuse = kept.reuse();
    assert_eq!(
        Reuse {
            elements_read: 0,
            elements_made: 0,
            elements_walked: 0,
            entries_scanned: 0,
            ..reuse
        },
        Reuse {
            full: 2,
            ..Reuse::default()
        },
        "the kept engine, running the edited slide alone, would not have stopped it"
    );
}

/// A deck whose entry writes its slides' components only as element types.
fn tagged_deck() -> BTreeMap<String, String> {
    let slide = |title: &str| {
        format!(
            "{RUNTIME}export default function S() {{ return jsx(Slide, {{ children: [jsx(Title, {{ children: ['{title}'] }})] }}); }}"
        )
    };
    [
        (
            "deck.js",
            format!("{RUNTIME}import A from './slides/a.js';\nimport B from './slides/b.js';\nexport default jsx(Presentation, {{ children: [jsx(A, {{}}), jsx(B, {{}})] }});"),
        ),
        ("slides/a.js", slide("A")),
        ("slides/b.js", slide("B")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

#[test]
fn a_slide_written_only_as_an_element_type_runs_without_its_importer() {
    let mut modules = tagged_deck();
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    for title in ["A2", "A3"] {
        let source = modules["slides/a.js"].replace("'A", &format!("'{title}"));
        let source = source.replacen(&format!("'{}'", &title[..1]), &format!("'{title}'"), 1);
        modules.insert("slides/a.js".into(), source);
        let before = kept.reuse();
        assert_eq!(same(&mut kept, &modules), kept_run(1));
        assert_eq!(kept.reuse().relinked - before.relinked, 1);
    }
    // The other slide after the first was relinked, and the entry edited after both.
    let b = modules["slides/b.js"].replace("'B'", "'B2'");
    modules.insert("slides/b.js".into(), b);
    assert_eq!(same(&mut kept, &modules), kept_run(1));
    let deck = modules["deck.js"].replace("jsx(B, {})", "jsx(B, {}), jsx(A, {})");
    modules.insert("deck.js".into(), deck);
    assert_eq!(same(&mut kept, &modules), kept_run(1));
    // An export added is one no importer names; one taken out may be, so its importer runs again
    // and says so.
    let a = modules["slides/a.js"].clone();
    let extra = format!("{a}\nexport const extra = 1;");
    modules.insert("slides/a.js".into(), extra);
    let before = kept.reuse();
    assert_eq!(same(&mut kept, &modules), kept_run(1));
    assert_eq!(kept.reuse().relinked - before.relinked, 1);
    modules.insert("slides/a.js".into(), a);
    assert_eq!(same(&mut kept, &modules), kept_run(2));
    assert_eq!(kept.reuse().relinked - before.relinked, 1);
}

#[test]
fn a_slide_whose_importer_reads_it_otherwise_runs_its_importer() {
    let mut modules = tagged_deck();
    let deck = modules["deck.js"].replace("jsx(B, {})", "jsx(B, {}), String(A.name)");
    modules.insert("deck.js".into(), deck);
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    let a = modules["slides/a.js"].replace("'A'", "'A2'");
    modules.insert("slides/a.js".into(), a);
    assert_eq!(same(&mut kept, &modules), kept_run(2));
    assert_eq!(kept.reuse().relinked, 0);
}

#[test]
fn a_call_reached_through_another_function_or_a_copy_answers_as_the_full_evaluation() {
    let slide = |title: &str| {
        format!(
            "{RUNTIME}export default function B() {{ return jsx(Slide, {{ children: [jsx(Title, {{ children: ['{title}'] }})] }}); }}"
        )
    };
    let mut modules: BTreeMap<String, String> = [
        (
            "deck.js",
            format!("{RUNTIME}import A from './slides/a.js';\nexport default jsx(Presentation, {{ children: [jsx(A, {{}})] }});"),
        ),
        (
            "slides/a.js",
            format!("{RUNTIME}import B from './b.js';\nexport default function A() {{ return jsx(B, {{}}); }}"),
        ),
        ("slides/b.js", slide("B")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let mut kept = Evaluator::default();
    same(&mut kept, &modules);
    // B's call stands in A's: A is called again with B's new function.
    modules.insert("slides/b.js".into(), slide("B2"));
    assert_eq!(same(&mut kept, &modules), kept_run(1));
    assert_eq!(kept.reuse().relinked, 1);
    // A copy the deck's code made of A's element is no call: the deck runs again.
    let deck = format!(
        "{RUNTIME}import A from './slides/a.js';\nconst a = jsx(A, {{}});\nexport default jsx(Presentation, {{ children: [{{ ...a }}] }});"
    );
    modules.insert("deck.js".into(), deck);
    same(&mut kept, &modules);
    modules.insert("slides/b.js".into(), slide("B3"));
    let before = kept.reuse();
    same(&mut kept, &modules);
    assert_eq!(kept.reuse().relinked, before.relinked);
}

/// An evaluation that relinks says which of the root's children it put anew, told against the
/// tree of the evaluation before alone; every other evaluation says its tree was read whole.
#[test]
fn an_evaluation_tells_what_it_put_anew_in_the_tree_before_it() {
    let mut modules = tagged_deck();
    let mut kept = Evaluator::default();
    let mut edit = |path: &str, from: &str, to: &str| {
        let source = modules[path].replace(from, to);
        assert_ne!(source, modules[path], "{path} has no {from}");
        modules.insert(path.into(), source);
        let answer = kept.evaluate(sources(&modules), "deck.js", true);
        assert_eq!(answer, evaluate(sources(&modules), "deck.js"));
        answer.expect("the deck evaluates").renewed
    };
    let first = edit("slides/a.js", "'A'", "'A1'");
    assert_eq!(first.places(), None, "a new engine reads the tree whole");
    let second = edit("slides/b.js", "'B'", "'B1'");
    assert_eq!(second.places(), Some(&[1][..]));
    assert_eq!(second.since(&first), Some(&[1][..]));
    let third = edit("slides/a.js", "'A1'", "'A2'");
    assert_eq!(third.since(&second), Some(&[0][..]));
    assert_eq!(third.since(&first), None, "the tree between was missed");
    // The entry run again: the tree is read whole.
    let fourth = edit("deck.js", "jsx(B, {})", "jsx(B, {}), jsx(A, {})");
    assert_eq!(fourth.places(), None);
    let fifth = edit("slides/b.js", "'B1'", "'B2'");
    assert_eq!(fifth.since(&fourth), Some(&[1][..]));
}

/// The modules as the evaluator takes them, transformed: each states first of all that it runs
/// and where its elements are written. One that does not parse is handed as it is, for the
/// engine's error.
fn sources(modules: &BTreeMap<String, String>) -> ModuleSources {
    modules
        .iter()
        .map(|(path, source)| {
            let js = transform(path, source).unwrap_or_else(|_| source.clone());
            (path.clone(), Arc::from(js))
        })
        .collect()
}
