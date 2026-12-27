//! Documents written for one way each an edit could leave the kept tree behind: a call that read
//! what another gave, an element a module made once, a component changed with the one it holds.
//! After every edit the kept evaluation answers what the full one answers, positions and errors
//! included, and no edit starts a new engine.

use std::collections::{BTreeMap, BTreeSet};
use std::pin::pin;
use std::sync::Arc;

use typecore_registry::steps::{block_on, step};
use typecore_script::ModuleSources;
use typeslides_author::transform;
use typeslides_script::{Evaluator, evaluate};

/// The entry of every document.
const DECK: &str = "deck.tsx";
/// What every module imports; the transform leaves out what a module does not use.
const HEAD: &str = "import { Presentation, Slide, Shape, P, R, Group, Cover, Agenda } from \"@typeslides/components\";\n";
/// A module an edit leaves as it was.
const KEPT: &str = "";

/// A module: its path, its source, and its source after each edit.
type Edits<'a> = (&'a str, &'a [&'a str]);

/// A component every document that holds it changes from `a` to `b`.
const X: Edits<'static> = (
    "x.tsx",
    &[
        "export default function X({ t, render }) { return <Shape name=\"a\">{t}{render?.()}</Shape>; }",
        "export default function X({ t, render }) { return <Shape name=\"b\">{t}{render?.()}</Shape>; }",
    ],
);

/// A component that reads the element it is given.
const READER: Edits<'static> = (
    "r.tsx",
    &[
        "export default function Reader({ children }) { return <Group name={String(children.props.name)}>{children}</Group>; }",
    ],
);

/// The modules of `edits` as they stand after `edit` edits, transformed.
fn modules(edits: &[Edits<'_>], edit: usize) -> ModuleSources {
    edits
        .iter()
        .map(|(path, sources)| {
            let source = sources[..sources.len().min(edit + 1)]
                .iter()
                .rfind(|source| **source != KEPT)
                .expect("a module starts with a source");
            let js = transform(path, &format!("{HEAD}{source}"));
            let js = js.unwrap_or_else(|errors| panic!("{path}: {errors:?}"));
            (path.to_string(), Arc::from(js))
        })
        .collect::<BTreeMap<_, _>>()
}

/// Evaluates the document of `edits` and every edit of it on a kept engine, each as the full
/// evaluation; answers how many edits ran the changed modules alone.
fn same(edits: &[Edits<'_>]) -> u64 {
    let mut kept = Evaluator::default();
    let count = edits.iter().map(|(_, sources)| sources.len()).max();
    for edit in 0..count.expect("a document has modules") {
        let now = modules(edits, edit);
        let full = evaluate(now.clone(), DECK);
        full.as_ref().expect("the document evaluates");
        let answer = kept.evaluate(now, DECK, true);
        assert_eq!(answer, full, "after edit {edit}");
        assert_eq!(kept.reuse().full, 1, "edit {edit} started a new engine");
    }
    kept.reuse().relinked
}

#[test]
fn a_call_reads_what_a_call_among_its_children_gave() {
    let deck = "import X from \"./x\";\nimport Reader from \"./r\";\n\
                export default (<Presentation><Reader><X /></Reader><P>end</P></Presentation>);";
    assert_eq!(same(&[X, READER, (DECK, &[deck])]), 1);
}

#[test]
fn a_call_reads_what_a_call_it_made_gave() {
    let reader = "import X from \"./x\";\n\
                  export default function Reader() { const el = <X />; return <Group name={String(el.props.name)} />; }";
    let deck = "import Reader from \"./r\";\n\
                export default (<Presentation><Reader /><P>end</P></Presentation>);";
    assert_eq!(same(&[X, ("r.tsx", &[reader]), (DECK, &[deck])]), 1);
}

#[test]
fn a_call_reads_what_a_call_further_inside_gave() {
    let between = "import X from \"./x\";\nexport default function Y() { return <X />; }";
    let reader = "import Y from \"./y\";\n\
                  export default function Reader() { const el = <Y />; return <Group name={String(el.props.name)} />; }";
    let deck = "import Reader from \"./r\";\n\
                export default (<Presentation><Reader /><P>end</P></Presentation>);";
    let ran = same(&[
        X,
        ("y.tsx", &[between]),
        ("r.tsx", &[reader]),
        (DECK, &[deck]),
    ]);
    assert_eq!(ran, 1);
}

#[test]
fn a_copy_of_an_element_around_a_call_and_of_what_a_call_gave() {
    let around = "import X from \"./x\";\n\
                  export default function W() { const el = <Group><X /></Group>; return { ...el, key: \"copy\" }; }";
    let gave = "import X from \"./x\";\n\
                export default function W() { const el = <X />; return { ...el, key: \"copy\" }; }";
    let deck = "import W from \"./w\";\n\
                export default (<Presentation><W /><P>end</P></Presentation>);";
    for copy in [around, gave] {
        same(&[X, ("w.tsx", &[copy]), (DECK, &[deck])]);
    }
}

#[test]
fn a_list_an_item_leaves() {
    let calls: Edits<'_> = (
        "m.tsx",
        &[
            "import X from \"./x\";\nexport default function M() { return <Group>{[\"a\", \"b\", \"c\"].map((t) => <X t={t} />)}</Group>; }",
            "import X from \"./x\";\nexport default function M() { return <Group>{[\"b\", \"c\"     ].map((t) => <X t={t} />)}</Group>; }",
        ],
    );
    let written: Edits<'_> = (
        "m.tsx",
        &[
            "export default function M() { return <Group>{[\"a\", \"b\", \"c\"].map((t) => <Shape name={t} />)}</Group>; }",
            "export default function M() { return <Group>{[\"b\", \"c\"     ].map((t) => <Shape name={t} />)}</Group>; }",
        ],
    );
    let deck = "import M from \"./m\";\n\
                export default (<Presentation><M /><P>end</P></Presentation>);";
    assert_eq!(same(&[("x.tsx", &X.1[..1]), calls, (DECK, &[deck])]), 1);
    assert_eq!(same(&[written, (DECK, &[deck])]), 1);
}

#[test]
fn a_function_given_to_a_call_reads_what_its_caller_left() {
    let caller = "import X from \"./x\";\nexport default function F() {\n  const out = [];\n  for (const n of [1, 2, 3]) out.push(<X t={n} render={() => <P>{String(out.length)}</P>} />);\n  return <Group>{out}</Group>;\n}";
    let deck = "import F from \"./f\";\n\
                export default (<Presentation><F /><P>end</P></Presentation>);";
    assert_eq!(same(&[X, ("f.tsx", &[caller]), (DECK, &[deck])]), 1);
}

#[test]
fn a_module_reads_what_a_call_gave() {
    let value = "import X from \"./x\";\nconst el = <X />;\n\
                 export default <Group name={String(el.props.name)}>{el}</Group>;";
    let deck = "import v from \"./v\";\n\
                export default (<Presentation>{v}<P>end</P></Presentation>);";
    same(&[X, ("v.tsx", &[value]), (DECK, &[deck])]);
}

#[test]
fn a_component_and_what_it_holds_changed_in_one_edit() {
    let holder: Edits<'_> = (
        "w.tsx",
        &[
            "import X from \"./x\";\nexport default function W({ t }) { return <Group name=\"one\"><X t={t} /></Group>; }",
            "import X from \"./x\";\nexport default function W({ t }) { return <Group name=\"two\"><X t={t + \"!\"} /></Group>; }",
        ],
    );
    let deck = "import W from \"./w\";\n\
                export default (<Presentation><W t=\"1\" /><W t=\"2\" /><P>end</P></Presentation>);";
    assert_eq!(same(&[X, holder, (DECK, &[deck])]), 1);
}

#[test]
fn a_component_between_two_changed_ones() {
    let between = "import X from \"./x\";\n\
                   export default function Y() { return <Group><X t=\"y\" /></Group>; }";
    let slide: Edits<'_> = (
        "s.tsx",
        &[
            "import X from \"./x\";\nimport Y from \"./y\";\nexport default function S() { return <Slide name=\"one\"><Y /><X t=\"s\" /></Slide>; }",
            "import X from \"./x\";\nimport Y from \"./y\";\nexport default function S() { return <Slide name=\"two\"><Y /><X t=\"s\" /></Slide>; }",
        ],
    );
    let deck = "import S from \"./s\";\nimport Y from \"./y\";\n\
                export default (<Presentation><S /><Y /></Presentation>);";
    assert_eq!(same(&[X, ("y.tsx", &[between]), slide, (DECK, &[deck])]), 1);
}

#[test]
fn an_element_a_module_made_once_of_a_component_changed_before() {
    let value: Edits<'_> = (
        "v.tsx",
        &[
            "import X from \"./x\";\nconst once = <X t=\"v\" />;\nexport default <Group name=\"one\">{once}</Group>;",
            KEPT,
            "import X from \"./x\";\nconst once = <X t=\"v\" />;\nexport default <Group name=\"two\">{once}</Group>;",
        ],
    );
    let deck = "import v from \"./v\";\nimport X from \"./x\";\n\
                export default (<Presentation>{v}<X t=\"d\" /></Presentation>);";
    assert_eq!(same(&[X, value, (DECK, &[deck])]), 2);
}

#[test]
fn a_call_given_an_exported_element_that_is_replaced_twice() {
    let value: Edits<'_> = (
        "v.tsx",
        &[
            "export default <P>one</P>;",
            "export default <P>two</P>;",
            "export default <P>three</P>;",
        ],
    );
    let reader = "export default function Reader({ children }) { return <Group name={String(children.props.children)}>{children}</Group>; }";
    let deck = "import v from \"./v\";\nimport Reader from \"./r\";\n\
                export default (<Presentation><Reader>{v}</Reader>{v}</Presentation>);";
    assert_eq!(same(&[value, ("r.tsx", &[reader]), (DECK, &[deck])]), 2);
}

#[test]
fn a_call_given_an_element_that_holds_an_exported_one() {
    let value: Edits<'_> = (
        "v.tsx",
        &[
            "export default <Shape name=\"one\" />;",
            "export default <Shape name=\"two\" />;",
            "export default <Shape name=\"three\" />;",
        ],
    );
    let reader = "export default function Reader({ children }) { return <Group name={String(children.props.children.props.name)} />; }";
    let slide = "import v from \"./v\";\nimport Reader from \"./r\";\n\
                 export default function S() { return <Reader><Group>{v}</Group></Reader>; }";
    let deck = "import S from \"./s\";\n\
                export default (<Presentation><S /><P>end</P></Presentation>);";
    let ran = same(&[
        value,
        ("r.tsx", &[reader]),
        ("s.tsx", &[slide]),
        (DECK, &[deck]),
    ]);
    assert_eq!(ran, 2);
}

#[test]
fn a_call_that_hands_on_an_exported_element_in_a_prop() {
    let value: Edits<'_> = (
        "v.tsx",
        &[
            "export default <Shape name=\"one\" />;",
            "export default <Shape name=\"two\" />;",
        ],
    );
    let reader = "export default function Reader({ of }) { return <Group name={String(of.list[0].props.name)} />; }";
    let slide = "import Reader from \"./r\";\n\
                 export default function S({ children }) { return <Reader of={{ list: [children] }} />; }";
    let deck = "import S from \"./s\";\nimport v from \"./v\";\n\
                export default (<Presentation><S>{v}</S><P>end</P></Presentation>);";
    let ran = same(&[
        value,
        ("r.tsx", &[reader]),
        ("s.tsx", &[slide]),
        (DECK, &[deck]),
    ]);
    assert_eq!(ran, 1);
}

#[test]
fn a_component_changed_with_one_it_holds_that_gives_nothing_any_more() {
    let holder: Edits<'_> = (
        "w.tsx",
        &[
            "import X from \"./x\";\nexport default function W() { return <Group name=\"one\"><X /></Group>; }",
            "import X from \"./x\";\nexport default function W() { return <Group name=\"two\"><X /></Group>; }",
        ],
    );
    let held: Edits<'_> = (
        "x.tsx",
        &[
            "export default function X() { return <P>one</P>; }",
            "export default function X() { return null; }",
        ],
    );
    let deck = "import W from \"./w\";\n\
                export default (<Presentation><W /><P>end</P></Presentation>);";
    assert_eq!(same(&[holder, held, (DECK, &[deck])]), 1);
}

#[test]
fn a_call_made_anew_reads_an_element_made_of_a_component_changed_with_its_caller() {
    let caller: Edits<'_> = (
        "c.tsx",
        &[
            "import M from \"./m\";\nexport default function C() { return <M t=\"a\" />; }",
            "import M from \"./m\";\nexport default function C() { return <M t=\"b\" />; }",
        ],
    );
    let made = "import X from \"./x\";\nconst made = <X />;\n\
                export default function M({ t }) { return <Shape name={t === \"b\" ? String(made.props.name) : t} />; }";
    let deck = "import C from \"./c\";\n\
                export default (<Presentation><C /><P>end</P></Presentation>);";
    assert_eq!(same(&[caller, ("m.tsx", &[made]), X, (DECK, &[deck])]), 1);
}

#[test]
fn a_call_that_gives_nothing_after_an_edit_and_something_again() {
    let nothing: Edits<'_> = (
        "x.tsx",
        &[
            "export default function X() { return <P>one</P>; }",
            "export default function X() { return null; }",
            "export default function X() { return <P>two</P>; }",
        ],
    );
    let holder = "import X from \"./x\";\n\
                  export default function W({ children }) { return <Group>{children}<X /></Group>; }";
    let deck = "import W from \"./w\";\nimport X from \"./x\";\n\
                export default (<Presentation><W><X /></W><X /></Presentation>);";
    same(&[nothing, ("w.tsx", &[holder]), (DECK, &[deck])]);
}

#[test]
fn a_call_that_gives_several_then_one_then_a_text() {
    let several: Edits<'_> = (
        "x.tsx",
        &[
            "export default function X({ children }) { return <><P>one</P>{children}</>; }",
            "export default function X({ children }) { return <P>two</P>; }",
            "export default function X({ children }) { return \"three\"; }",
        ],
    );
    let deck = "import X from \"./x\";\n\
                export default (<Presentation><X><P>in</P></X><Group><X /></Group></Presentation>);";
    same(&[several, (DECK, &[deck])]);
}

#[test]
fn a_component_that_throws_where_its_caller_no_longer_makes_the_call() {
    let throws: Edits<'_> = (
        "x.tsx",
        &[
            "export default function X({ t }) { return <P>{t}</P>; }",
            "export default function X({ t }) { if (t === \"one\") throw new Error(\"no\"); return <P>{t}</P>; }",
        ],
    );
    let given: Edits<'_> = (
        "y.tsx",
        &[
            "export default function Y() { return <P>one</P>; }",
            "export default function Y() { return <P>two</P>; }",
        ],
    );
    let caller = "import X from \"./x\";\nimport Y from \"./y\";\n\
                  export default function W() { const y = <Y />; return <Group><X t={String(y.props.children)} /></Group>; }";
    let deck = "import W from \"./w\";\n\
                export default (<Presentation><W /><P>end</P></Presentation>);";
    let ran = same(&[throws, given, ("w.tsx", &[caller]), (DECK, &[deck])]);
    assert_eq!(ran, 1);
}

#[test]
fn a_document_exported_as_a_function() {
    let deck = "import X from \"./x\";\n\
                export default () => <Presentation><X t=\"1\" /><X t=\"2\" /></Presentation>;";
    assert_eq!(same(&[X, (DECK, &[deck])]), 1);
}

#[test]
fn a_design_draws_a_components_children() {
    let deck = "import X from \"./x\";\n\
                export default (<Presentation><Cover title=\"c\"><X /><P>in</P></Cover><Agenda items={[\"1\", \"2\", \"3\", \"4\", \"5\"]} /></Presentation>);";
    assert_eq!(same(&[X, (DECK, &[deck])]), 1);
}

/// A text a module exports is placed by the modules importing it, so they run again; the
/// component exported beside it is made again alone while the text stays.
#[test]
fn a_text_exported_beside_a_component() {
    let both: Edits<'_> = (
        "b.tsx",
        &[
            "export const word = \"one\";\nexport default function B() { return <P>first</P>; }",
            "export const word = \"one\";\nexport default function B() { return <P>second</P>; }",
            "export const word = \"two\";\nexport default function B() { return <P>second</P>; }",
        ],
    );
    let deck = "import B, { word } from \"./b\";\n\
                export default (<Presentation><B /><P>{word}</P></Presentation>);";
    assert_eq!(same(&[both, (DECK, &[deck])]), 1);
}

/// A module that exports a component and an element, both used by the modules importing it, runs
/// alone whichever of them an edit changes.
#[test]
fn an_element_exported_beside_a_component() {
    let both: Edits<'_> = (
        "b.tsx",
        &[
            "export const badge = <Shape name=\"one\" />;\nexport default function B() { return <Group>{badge}</Group>; }",
            "export const badge = <Shape name=\"two\" />;\nexport default function B() { return <Group>{badge}</Group>; }",
            "export const badge = <Shape name=\"two\" />;\nexport default function B() { return <Group name=\"n\">{badge}</Group>; }",
            "export const badge = <Shape name=\"three\" />;\nexport default function B() { return <Group>{badge}</Group>; }",
        ],
    );
    let slide = "import B, { badge } from \"./b\";\n\
                 export default function S() { return <Slide>{badge}<B /></Slide>; }";
    let deck = "import B, { badge } from \"./b\";\nimport S from \"./s\";\n\
                export default (<Presentation>{badge}<S /><B /></Presentation>);";
    assert_eq!(same(&[both, ("s.tsx", &[slide]), (DECK, &[deck])]), 3);
}

/// A component's name exported as a text names another component after an edit.
#[test]
fn an_exported_name_of_a_component() {
    let name: Edits<'_> = (
        "n.tsx",
        &[
            "export const Box = \"Shape\";",
            "export const Box = \"Group\";",
        ],
    );
    let deck = "import { Box } from \"./n\";\n\
                export default (<Presentation><Box name=\"n\" /></Presentation>);";
    same(&[name, (DECK, &[deck])]);
}

/// A component that names one the document does not know, however deep, is told where it stands
/// after every edit, in the module edited or in another.
#[test]
fn an_unknown_component_inside_a_component() {
    let inner: Edits<'_> = (
        "x.tsx",
        &[
            "export default function X({ t }) { return <Group><Bogus /><P>{t}</P></Group>; }",
            "export default function X({ t }) { return <Group><P>{t}</P><Bogus /></Group>; }",
            "export default function X({ t }) { return <Group><P>{t}</P></Group>; }",
            "export default function X({ t }) { return <Group><Other /><P>{t}</P></Group>; }",
        ],
    );
    let beside: Edits<'_> = (
        "y.tsx",
        &[
            "export default function Y() { return <P>one</P>; }",
            KEPT,
            KEPT,
            KEPT,
            "export default function Y() { return <P>two</P>; }",
        ],
    );
    let holder = "import X from \"./x\";\n\
                  export default function W() { return <Group><X t=\"w\" /></Group>; }";
    let deck = "import W from \"./w\";\nimport X from \"./x\";\nimport Y from \"./y\";\n\
                export default (<Presentation><W /><Y /><X t=\"d\" /></Presentation>);";
    same(&[inner, beside, ("w.tsx", &[holder]), (DECK, &[deck])]);
}

/// A prop named anew in a component and in what calls it, by one edit.
#[test]
fn a_prop_named_anew_in_a_component_and_its_caller() {
    let component: Edits<'_> = (
        "x.tsx",
        &[
            "export default function X({ title }) { return <P>{title.toUpperCase()}</P>; }",
            "export default function X({ heading }) { return <P>{heading.toUpperCase()}</P>; }",
        ],
    );
    let caller: Edits<'_> = (
        "w.tsx",
        &[
            "import X from \"./x\";\nexport default function W() { return <Group><X title=\"t\" /></Group>; }",
            "import X from \"./x\";\nexport default function W() { return <Group><X heading=\"t\" /></Group>; }",
        ],
    );
    let deck = "import W from \"./w\";\n\
                export default (<Presentation><W /></Presentation>);";
    assert_eq!(same(&[component, caller, (DECK, &[deck])]), 1);
}

/// A module no import leads to any more runs no more, though an edit makes it throw; imported
/// again, it runs as it stands then.
#[test]
fn a_module_nothing_imports_any_more_does_not_run() {
    let left: Edits<'_> = (
        "y.tsx",
        &[
            "export default function Y() { return <P>one</P>; }",
            KEPT,
            "throw new Error(\"nothing imports this\");\nexport default null;",
            "export default function Y() { return <P>two</P>; }",
        ],
    );
    let deck: Edits<'_> = (
        DECK,
        &[
            "import X from \"./x\";\nimport Y from \"./y\";\nexport default (<Presentation><X /><Y /></Presentation>);",
            "import X from \"./x\";\nexport default (<Presentation><X /></Presentation>);",
            KEPT,
            "import X from \"./x\";\nimport Y from \"./y\";\nexport default (<Presentation><X /><Y /></Presentation>);",
        ],
    );
    same(&[("x.tsx", &X.1[..1]), left, deck]);
}

/// The modules of a document of slides in modules of their own, each holding the component of
/// `x.tsx` several times, as each of three edits leaves them: the component changed, every module
/// changed, and the component giving nothing for some of its calls.
fn slides_of_a_component() -> Vec<ModuleSources> {
    const SLIDES: usize = 40;
    let shape = |name: &str| {
        format!(
            "export default function X({{ t }}) {{ return <Shape name=\"{name}\"><P>{{t}}</P><P>{name}</P></Shape>; }}"
        )
    };
    let nothing =
        "export default function X({ t }) { return t % 3 ? <Shape name=\"d\">{t}</Shape> : null; }";
    let slide = |i: usize, title: &str| {
        let calls: String = (0..4).map(|t| format!("<X t={{{t}}} />")).collect();
        format!(
            "import X from \"./x\";\nexport default function S() {{ return <Slide key=\"s{i}\"><P>{title}</P>{calls}</Slide>; }}"
        )
    };
    let imports: String = (0..SLIDES)
        .map(|i| format!("import S{i} from \"./s{i}\";\n"))
        .collect();
    let calls: String = (0..SLIDES).map(|i| format!("<S{i} />")).collect();
    let deck = format!("{imports}export default (<Presentation>{calls}</Presentation>);");
    [
        (shape("a"), "one"),
        (shape("b"), "one"),
        (shape("c"), "two"),
        (nothing.to_string(), "two"),
    ]
    .iter()
    .map(|(component, title)| {
        let mut sources = vec![
            (DECK.to_string(), deck.clone()),
            ("x.tsx".to_string(), component.clone()),
        ];
        sources.extend((0..SLIDES).map(|i| (format!("s{i}.tsx"), slide(i, title))));
        sources
            .into_iter()
            .map(|(path, source)| {
                let js = transform(&path, &format!("{HEAD}{source}"))
                    .unwrap_or_else(|errors| panic!("{path}: {errors:?}"));
                (path, Arc::from(js))
            })
            .collect()
    })
    .collect()
}

/// What an edit of every slide replaces is let go of with it, so the engine holds as much after
/// many of them as after the first evaluation, but for the sources of the module edited.
#[test]
fn an_edit_of_every_slide_holds_nothing_of_the_document_before_it() {
    let edits = slides_of_a_component();
    let mut kept = Evaluator::default();
    kept.evaluate(edits[0].clone(), DECK, true)
        .expect("the document evaluates");
    let (_, first) = kept.held();
    let rounds = 10;
    for round in 0..rounds {
        for edit in [1, 0] {
            kept.evaluate(edits[edit].clone(), DECK, true)
                .unwrap_or_else(|e| panic!("round {round}: {e}"));
        }
    }
    let reuse = kept.reuse();
    assert_eq!((reuse.full, reuse.relinked), (1, 2 * rounds));
    let (_, last) = kept.held();
    assert!(
        last < first + first / 4,
        "{last} bytes after {} edits of every slide, {first} after the first evaluation",
        2 * rounds
    );
}

/// An evaluation let go between two of its steps is gone on with by the next, of the same modules
/// or of the next edit's, told what that edit changed or nothing: whatever was under way, the
/// answer is the full evaluation's, and nothing starts a new engine.
#[test]
fn an_evaluation_let_go_between_two_of_its_steps_is_gone_on_with() {
    let edits = slides_of_a_component();
    let full: Vec<_> = edits
        .iter()
        .map(|modules| Some(evaluate(modules.clone(), DECK).expect("the document evaluates")))
        .collect();
    let changed = |edit: usize, next: usize| -> BTreeSet<String> {
        edits[next]
            .iter()
            .filter(|(path, source)| edits[edit].get(*path) != Some(*source))
            .map(|(path, _)| path.clone())
            .collect()
    };
    let nexts = |edit: usize| edit..edits.len().min(edit + 2);
    let cases = (0..edits.len())
        .flat_map(|edit| nexts(edit).map(move |next| (edit, next)))
        .flat_map(|(edit, next)| [(edit, next, false), (edit, next, true)]);
    let mut let_go = 0;
    for (edit, next, told) in cases {
        let told = told.then(|| changed(edit, next));
        let again = BTreeSet::new();
        for steps in 1.. {
            let mut kept = Evaluator::default();
            for before in &edits[..edit] {
                kept.evaluate(before.clone(), DECK, true)
                    .expect("the document evaluates");
            }
            let now = edits[edit].clone();
            let ended = {
                let mut evaluation =
                    pin!(kept.evaluate_changed_stepping(now, DECK, true, &again, None));
                (0..steps).any(|_| step(evaluation.as_mut()).is_some())
            };
            if ended {
                break;
            }
            let_go += 1;
            let now = edits[next].clone();
            let answer =
                block_on(kept.evaluate_changed_stepping(now, DECK, true, &again, told.as_ref()));
            let what =
                format!("edit {next} after edit {edit} let go after {steps} steps: {told:?}");
            assert_eq!(answer.ok(), full[next], "{what}");
            assert_eq!(kept.reuse().full, 1, "{what}");
        }
    }
    assert!(let_go > 80, "{let_go} evaluations were let go");
}
