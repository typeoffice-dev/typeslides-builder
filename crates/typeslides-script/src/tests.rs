use std::path::Path;
use std::sync::{Arc, Mutex};

use typecore_registry::{Child, Code, Prop};
use typecore_script::{Evaluated, Host, ModuleSources, ScriptError};

use super::{COMPONENTS, Evaluator, evaluate, evaluate_with_host};

fn modules(entries: &[(&str, &str)]) -> ModuleSources {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), Arc::from(*v)))
        .collect()
}

#[test]
fn a_deck_evaluates_to_its_tree() {
    let deck = modules(&[
        (
            "deck.js",
            "import { jsxDEV } from '@typeslides/components/jsx-dev-runtime';\n\
                 import { Presentation, Slide } from '@typeslides/components';\n\
                 import { body } from './slides/body.js';\n\
                 export default jsxDEV(Presentation, { children: [jsxDEV(Slide, { layout: 'a', children: body }, 's1', false, { fileName: 'deck.tsx', lineNumber: 3, columnNumber: 5 })] }, undefined, false, undefined);",
        ),
        (
            "slides/body.js",
            "import { jsx } from '@typeslides/components/jsx-runtime';\nimport { Title } from '@typeslides/components';\nexport const body = [jsx(Title, { children: ['Hello ', 42] })];",
        ),
    ]);
    let root = evaluate(deck, "deck.js").unwrap().root;
    assert_eq!(root.component, "Presentation");
    let Child::Node(slide) = &root.children[0] else {
        panic!()
    };
    assert_eq!(slide.key.as_deref(), Some("s1"));
    assert_eq!(slide.props.get("layout"), Some(&Prop::String("a".into())));
    assert_eq!(slide.source.as_ref().map(|s| s.line), Some(3));
    let Child::Node(title) = &slide.children[0] else {
        panic!()
    };
    assert_eq!(
        title.component, "Title",
        "a library component reaches the host as written, for the registry to expand"
    );
    assert_eq!(
        *title.children,
        vec![Child::Text("Hello ".into()), Child::Text("42".into())]
    );
}

#[test]
fn null_reaches_the_tree_and_undefined_does_not() {
    let deck = modules(&[(
        "deck.js",
        "import { jsx } from '@typeslides/components/jsx-runtime';\n\
             import { Title } from '@typeslides/components';\n\
             export default jsx(Title, { name: null, frame: undefined, shape: { nvSpPr: null, txBody: undefined } });",
    )]);
    let root = evaluate(deck, "deck.js").unwrap().root;
    assert_eq!(root.props.get("name"), Some(&Prop::Null));
    assert!(!root.props.contains_key("frame"));
    let Some(Prop::Object(shape)) = root.props.get("shape") else {
        panic!("{:?}", root.props)
    };
    assert_eq!(shape.get("nvSpPr"), Some(&Prop::Null));
    assert!(!shape.contains_key("txBody"));
}

#[test]
fn the_clock_and_random_numbers_are_not_available() {
    let r = evaluate(
        modules(&[("deck.js", "export default typeof Date;")]),
        "deck.js",
    );
    assert!(
        matches!(&r, Err(ScriptError::Export(m)) if m.contains("string")),
        "{r:?}"
    );
    let r = evaluate(
        modules(&[("deck.js", "Math.random(); export default 1;")]),
        "deck.js",
    );
    assert!(
        matches!(&r, Err(ScriptError::Thrown { message, .. }) if message.contains("Math.random")),
        "{r:?}"
    );
}

#[test]
fn an_unregistered_deck_is_an_error_where_it_was_written() {
    let r = evaluate(
        modules(&[(
            "deck.js",
            "import { jsxDEV } from '@typeslides/components/jsx-dev-runtime';\nexport default jsxDEV('div', {}, undefined, false, { fileName: 'deck.tsx', lineNumber: 7, columnNumber: 1 });",
        )]),
        "deck.js",
    );
    let Err(ScriptError::Runtime(found)) = &r else {
        panic!("{r:?}");
    };
    assert_eq!(found[0].code, Code::ComponentUnknown);
    assert!(found[0].message.contains("<div>"), "{found:?}");
    let at = found[0].source.as_ref().unwrap();
    assert_eq!((at.file.as_str(), at.line, at.column), ("deck.tsx", 7, 1));
}

/// A slide holding `children`, evaluated.
fn slide_of(children: &str) -> Evaluated {
    let deck = format!(
        "import {{ jsxDEV }} from '@typeslides/components/jsx-dev-runtime';\n\
         import {{ Presentation, Slide, Shape }} from '@typeslides/components';\n\
         const at = (l) => ({{ fileName: 'deck.tsx', lineNumber: l, columnNumber: 3 }});\n\
         export default jsxDEV(Presentation, {{ children: [jsxDEV(Slide, {{ layout: 'a', children: [{children}] }}, undefined, false, at(2))] }}, undefined, false, at(1));"
    );
    evaluate(modules(&[("deck.js", &deck)]), "deck.js").unwrap()
}

#[test]
fn the_runtime_collects_every_mistake_and_evaluates_on() {
    let out = slide_of(
        "jsxDEV('Bogus', {}, undefined, false, at(3)), \
         jsxDEV(Shape, {}, undefined, false, at(4)), \
         jsxDEV('Nope', {}, undefined, false, at(5))",
    );
    let found: Vec<(Code, u32)> = out
        .diagnostics
        .iter()
        .map(|d| (d.code, d.source.as_ref().map_or(0, |s| s.line)))
        .collect();
    assert_eq!(
        found,
        vec![(Code::ComponentUnknown, 3), (Code::ComponentUnknown, 5)],
        "{:?}",
        out.diagnostics
    );
    let Child::Node(slide) = &out.root.children[0] else {
        panic!()
    };
    assert_eq!(
        slide.children.len(),
        1,
        "the shape between the two mistakes is still evaluated"
    );
}

#[test]
fn an_element_records_its_end_and_the_calls_it_was_built_in() {
    let deck = "import { jsxDEV } from '@typeslides/components/jsx-dev-runtime';\n\
                import { Presentation, Slide, Shape } from '@typeslides/components';\n\
                const at = (l) => ({ fileName: 'deck.tsx', lineNumber: l, columnNumber: 3 });\n\
                const Card = () => jsxDEV(Shape, {}, undefined, false, { ...at(10), endLineNumber: 11, endColumnNumber: 9 });\n\
                const Pair = () => jsxDEV(Card, {}, undefined, false, at(20));\n\
                export default jsxDEV(Presentation, { children: [jsxDEV(Slide, { layout: 'a', children: [jsxDEV(Pair, {}, undefined, false, at(30))] }, undefined, false, at(2))] }, undefined, false, at(1));";
    let out = evaluate(modules(&[("deck.js", deck)]), "deck.js").unwrap();
    let Child::Node(slide) = &out.root.children[0] else {
        panic!()
    };
    let Child::Node(card) = &slide.children[0] else {
        panic!()
    };
    let at = card.source.as_ref().unwrap();
    assert_eq!((at.line, at.end_line, at.end_column), (10, 11, 9));
    let calls: Vec<u32> = card.call_stack.iter().map(|s| s.line).collect();
    assert_eq!(calls, vec![20, 30], "innermost call first");
}

#[test]
fn an_element_records_the_items_of_the_map_callbacks_by_site() {
    // Rows over a map in the deck, each row a component mapping over its cells: a cell is
    // written in the cell callback (its own site) and its call in the row callback.
    let deck = "import { jsxDEV } from '@typeslides/components/jsx-dev-runtime';\n\
                import { Presentation, Slide, Shape } from '@typeslides/components';\n\
                const at = (l) => ({ fileName: 'deck.tsx', lineNumber: l, columnNumber: 3 });\n\
                const Row = ({ cells }) => jsxDEV(Slide, { layout: 'a', children: ['x', 'y'].map((c) => cells.map((n) => jsxDEV(Shape, { name: c + n }, undefined, false, at(10)))) }, undefined, false, at(9));\n\
                export default jsxDEV(Presentation, { children: [[1, 2], [3]].map((cells) => jsxDEV(Row, { cells }, undefined, false, at(20))) }, undefined, false, at(1));";
    let out = evaluate(modules(&[("deck.js", deck)]), "deck.js").unwrap();
    let Child::Node(second) = &out.root.children[1] else {
        panic!()
    };
    assert_eq!(
        second.map_items,
        vec![vec![], vec![1]],
        "the row stands in callback 1"
    );
    let shapes: Vec<(String, Vec<Vec<usize>>)> = second
        .children
        .iter()
        .map(|c| match c {
            Child::Node(n) => (format!("{:?}", n.props["name"]), n.map_items.clone()),
            Child::Text(_) => panic!(),
        })
        .collect();
    assert_eq!(
        shapes,
        [
            ("String(\"x3\")".to_string(), vec![vec![0, 0], vec![1]]),
            ("String(\"y3\")".to_string(), vec![vec![0, 1], vec![1]]),
        ],
        "cells innermost first, then the call's callbacks"
    );
    let Child::Node(slide) = &out.root.children[0] else {
        panic!()
    };
    assert_eq!(slide.children.len(), 4);
}

#[test]
fn an_element_built_without_a_position_takes_the_callbacks_around_its_call() {
    // `jsx` gives no position: the shape stands at the call of `Card`, so the callback
    // inside `Card` is no longer around it and the one around the call is its own.
    let deck = "import { jsx, jsxDEV } from '@typeslides/components/jsx-dev-runtime';\n\
                import { Presentation, Slide, Shape } from '@typeslides/components';\n\
                const at = (l) => ({ fileName: 'deck.tsx', lineNumber: l, columnNumber: 3 });\n\
                const Card = () => ['a', 'b'].map((n) => jsx(Shape, { name: n }))[1];\n\
                export default jsxDEV(Presentation, { children: [jsxDEV(Slide, { layout: 'a', children: [7, 8, 9].map(() => jsxDEV(Card, {}, undefined, false, at(20))) }, undefined, false, at(2))] }, undefined, false, at(1));";
    let out = evaluate(modules(&[("deck.js", deck)]), "deck.js").unwrap();
    let Child::Node(slide) = &out.root.children[0] else {
        panic!()
    };
    let Child::Node(card) = &slide.children[2] else {
        panic!()
    };
    assert_eq!(card.source.as_ref().map(|s| s.line), Some(20));
    assert!(card.call_stack.is_empty());
    assert_eq!(card.map_items, vec![vec![2]]);
}

#[test]
fn a_child_built_without_a_position_stands_at_the_call_with_its_callbacks() {
    // The child has no position and is not what `Card` returns: the host puts it at the
    // innermost call, whose callbacks are the ones around that call.
    let deck = "import { jsx, jsxDEV } from '@typeslides/components/jsx-dev-runtime';\n\
                import { Presentation, Slide, Shape } from '@typeslides/components';\n\
                const at = (l) => ({ fileName: 'deck.tsx', lineNumber: l, columnNumber: 3 });\n\
                const Card = () => jsxDEV(Slide, { layout: 'a', children: ['a', 'b'].map((n) => jsx(Shape, { name: n })) }, undefined, false, at(10));\n\
                export default jsxDEV(Presentation, { children: [3, 4].map(() => jsxDEV(Card, {}, undefined, false, at(20))) }, undefined, false, at(1));";
    let out = evaluate(modules(&[("deck.js", deck)]), "deck.js").unwrap();
    let Child::Node(slide) = &out.root.children[1] else {
        panic!()
    };
    assert_eq!(slide.map_items, vec![vec![], vec![1]]);
    let Child::Node(shape) = &slide.children[1] else {
        panic!()
    };
    assert_eq!(shape.source.as_ref().map(|s| s.line), Some(20));
    assert!(shape.call_stack.is_empty());
    assert_eq!(shape.map_items, vec![vec![1]]);
}

#[test]
fn map_keeps_its_arguments_this_and_result() {
    let deck = "import { jsxDEV } from '@typeslides/components/jsx-dev-runtime';\n\
                import { Presentation, Slide, Shape } from '@typeslides/components';\n\
                const seen = [];\n\
                const out = [5, 6].map(function (v, i, a) { seen.push(v, i, a.length, this.k); return v * 2; }, { k: 'k' });\n\
                let thrown = '';\n\
                try { [1].map(null); } catch (e) { thrown = e.constructor.name; }\n\
                const name = [...out, ...seen, thrown, Array.prototype.map.name, Array.prototype.map.length, Object.keys([].__proto__).length].join(',');\n\
                export default jsxDEV(Presentation, { children: [jsxDEV(Slide, { layout: 'a', children: [jsxDEV(Shape, { name })] })] });";
    let out = evaluate(modules(&[("deck.js", deck)]), "deck.js").unwrap();
    let Child::Node(slide) = &out.root.children[0] else {
        panic!()
    };
    let Child::Node(shape) = &slide.children[0] else {
        panic!()
    };
    assert_eq!(
        shape.props["name"],
        Prop::String("10,12,5,0,2,k,6,1,2,k,TypeError,map,1,0".into())
    );
    assert!(shape.map_items.is_empty(), "built outside any callback");
}

#[test]
fn a_runaway_deck_is_stopped() {
    let r = evaluate(
        modules(&[("deck.js", "for (;;) {}\nexport default 1;")]),
        "deck.js",
    );
    assert!(
        matches!(&r, Err(ScriptError::Thrown { message, .. }) if message.contains("interrupted")),
        "{r:?}"
    );
}

#[test]
fn a_module_outside_the_deck_is_refused() {
    let r = evaluate(
        modules(&[("deck.js", "import fs from 'fs';\nexport default 1;")]),
        "deck.js",
    );
    assert!(
        matches!(&r, Err(ScriptError::Module(m)) if m.contains("fs")),
        "{r:?}"
    );
}

/// Every module of the package, by the name a deck or a sibling module imports it by.
fn package_modules(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            package_modules(&path, &format!("{prefix}{name}/"), out);
        } else if let Some(stem) = name.strip_suffix(".js") {
            out.push(format!("{prefix}{stem}"));
        }
    }
}

#[test]
fn every_module_of_the_package_is_compiled_in() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components/src");
    let mut found = Vec::new();
    package_modules(&dir, "", &mut found);
    assert!(found.len() > 10, "{found:?}");
    for module in found {
        let entry = match module.as_str() {
            "index" => "@typeslides/components".to_string(),
            "jsx-runtime" | "preserved" => format!("@typeslides/components/{module}"),
            // What the package's own modules import by the file's name.
            beside if !beside.contains('/') => format!("@typeslides/components/{beside}.js"),
            primitives => format!("@typeslides/components/{primitives}"),
        };
        assert!(
            COMPONENTS.iter().any(|(name, _)| *name == entry),
            "{entry} is not compiled in"
        );
    }
}

#[test]
fn a_primitive_and_a_preserved_component_import_from_their_entries() {
    let deck = modules(&[(
        "deck.js",
        "import { jsx } from '@typeslides/components/jsx-runtime';\n\
             import { NumericValue } from '@typeslides/components/primitives/chart';\n\
             import { Preserved } from '@typeslides/components/preserved';\n\
             export default jsx(NumericValue, { children: [jsx(Preserved, { src: 'preserved/a.xml' })] });",
    )]);
    let root = evaluate(deck, "deck.js").unwrap().root;
    assert_eq!(root.component, "NumericValue");
    let Child::Node(kept) = &root.children[0] else {
        panic!()
    };
    assert_eq!(kept.component, "Preserved");
}

#[test]
fn the_main_entry_exports_no_primitive_outside_the_authoring_tier() {
    let deck = modules(&[(
        "deck.js",
        "import { NumericValue } from '@typeslides/components';\nexport default NumericValue;",
    )]);
    assert!(evaluate(deck, "deck.js").is_err());
}

/// A host that answers every request with one answer and keeps the requests.
struct Answers {
    requests: Mutex<Vec<String>>,
    answer: Mutex<String>,
}

impl Answers {
    fn new(answer: &str) -> Arc<Self> {
        Arc::new(Answers {
            requests: Mutex::new(Vec::new()),
            answer: Mutex::new(answer.to_string()),
        })
    }
}

impl Host for Answers {
    fn call(&self, request: &str) -> String {
        self.requests.lock().unwrap().push(request.to_string());
        self.answer.lock().unwrap().clone()
    }
}

fn data_deck() -> ModuleSources {
    modules(&[
        (
            "deck.js",
            "import { jsx } from '@typeslides/components/jsx-runtime';\n\
             import { Title } from '@typeslides/components';\n\
             import { value } from './body.js';\n\
             export default jsx(Title, { children: [value] });",
        ),
        (
            "body.js",
            "import { data } from '@typeslides/components';\n\
             const sales = data('data/a.csv', { encoding: 'euc-kr' });\n\
             export const value = sales.cell('B3', { format: '0' });",
        ),
    ])
}

fn title_text(e: &Evaluated) -> Vec<Child> {
    e.root.children.to_vec()
}

#[test]
fn a_data_read_is_answered_by_the_host_of_the_evaluation() {
    let host = Answers::new(r#"{"value":"12"}"#);
    let evaluated =
        evaluate_with_host(data_deck(), "deck.js", Some(host.clone() as Arc<dyn Host>)).unwrap();
    assert_eq!(title_text(&evaluated), vec![Child::Text("12".into())]);
    let request: serde_json::Value =
        serde_json::from_str(&host.requests.lock().unwrap()[0]).unwrap();
    assert_eq!(
        request,
        serde_json::json!({
            "op": "cell", "path": "data/a.csv", "encoding": "euc-kr",
            "reference": "B3", "format": "0", "divide": null,
        })
    );
    let no_host = evaluate(data_deck(), "deck.js").unwrap_err();
    assert!(
        no_host.to_string().contains("reads no data files"),
        "{no_host}"
    );
    let refused = evaluate_with_host(
        data_deck(),
        "deck.js",
        Some(Answers::new(r#"{"error":"no such file"}"#) as Arc<dyn Host>),
    )
    .unwrap_err();
    assert!(refused.to_string().contains("no such file"), "{refused}");
}

#[test]
fn a_kept_engine_runs_again_the_modules_it_is_told_to_though_their_source_is_the_same() {
    let host = Answers::new(r#"{"value":"1"}"#);
    let mut evaluator = Evaluator::default();
    evaluator.set_host(Some(host.clone() as Arc<dyn Host>));
    let first = evaluator.evaluate(data_deck(), "deck.js", true).unwrap();
    assert_eq!(title_text(&first), vec![Child::Text("1".into())]);
    *host.answer.lock().unwrap() = r#"{"value":"2"}"#.to_string();
    // Unchanged modules keep their instance: the value read before stays.
    let kept = evaluator.evaluate(data_deck(), "deck.js", true).unwrap();
    assert_eq!(title_text(&kept), vec![Child::Text("1".into())]);
    let again = std::collections::BTreeSet::from(["body.js".to_string()]);
    let read = evaluator
        .evaluate_again(data_deck(), "deck.js", true, &again)
        .unwrap();
    assert_eq!(title_text(&read), vec![Child::Text("2".into())]);
    let reuse = evaluator.reuse();
    assert_eq!((reuse.full, reuse.kept), (1, 2));
    // The module and the entry importing it.
    assert_eq!(reuse.modules_rerun, 2);
}
