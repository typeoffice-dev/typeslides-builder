//! A tree design (`docs/design/component-model.md`, 「전개와 평가」): the JSX runtime runs the
//! design module's function in the call's place, the elements it builds stand under the call's
//! path with the call on their stack, the build puts them where the call stands, and a value
//! the call states is found at the call's prop while the design's own defaults are no deck
//! source an edit can change.

use typecore_author::{Form, Hop, Literal};
use typecore_doc::Files;
use typecore_registry::{Child, Node, Prop};
use typeslides_author::literal_of;
use typeslides_doc::evaluate;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;

const RING: &str = "@typeslides/library/components/NumberBadge/designs/ring.tsx";

const DECK: &str = r##"import { Presentation, Slide } from "@typeslides/components";
import { NumberBadge } from "@typeslides/library";

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }}>
    <Slide key="s">
      <NumberBadge key="badge" design="ring" number="7" fill={{ scheme: "accent2" }} frame={{ x: "1in", y: "1in", width: "1in", height: "1in" }} />
      <NumberBadge key="plain" number="8" frame={{ x: "3in", y: "1in", width: "1in", height: "1in" }} />
    </Slide>
  </Presentation>
);
"##;

fn files() -> Files {
    Files::from([("deck.tsx".to_string(), DECK.as_bytes().to_vec())])
}

fn find<'n>(node: &'n Node, want: &dyn Fn(&Node) -> bool) -> Option<&'n Node> {
    if want(node) {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, want),
        Child::Text(_) => None,
    })
}

fn source(files: &Files) -> impl Fn(&str) -> Option<String> + '_ {
    |p: &str| {
        files
            .get(p)
            .map(|b| String::from_utf8(b.clone()).expect("UTF-8"))
    }
}

#[test]
fn a_tree_design_runs_in_the_calls_place_under_the_calls_path() {
    let files = files();
    let root = evaluate(&files, "deck.tsx")
        .expect("the deck evaluates")
        .root;
    let call = find(&root, &|n| n.key.as_deref() == Some("badge")).expect("the call");
    assert_eq!(call.component, "NumberBadge");
    assert_eq!(call.props.get("design"), Some(&Prop::String("ring".into())));
    let [Child::Node(shape)] = call.children.as_slice() else {
        panic!("the ring draws one shape: {:#?}", call.children);
    };
    assert_eq!(shape.component, "Shape");
    assert_eq!(
        shape.path.to_string(),
        format!("{}/Shape[0]", call.path),
        "the drawn shape stands under the call's path"
    );
    let at = shape.source.as_ref().expect("a position");
    assert_eq!(at.file, RING);
    assert_eq!(shape.call_stack.first(), call.source.as_ref());

    // The build puts what the ring drew where the call stands; the native design expands.
    let (expanded, findings) = Registry::new(&PRESENTATION_COMPONENTS).expand_tree(&root);
    assert!(findings.is_empty(), "{findings:#?}");
    let donut = find(&expanded, &|n| {
        n.component == "Shape"
            && matches!(n.props.get("geometry"), Some(Prop::Object(g)) if g.get("preset") == Some(&Prop::String("donut".into())))
    })
    .expect("the ring's donut");
    assert_eq!(donut.path, shape.path);
    assert!(find(&expanded, &|n| n.component == "NumberBadge").is_none());
    assert!(
        find(&expanded, &|n| n.props.get("geometry")
            == Some(&Prop::String("ellipse".into())))
        .is_some(),
        "the default design expands natively"
    );
}

#[test]
fn a_value_the_call_states_is_found_at_the_calls_prop_and_a_design_default_is_no_deck_source() {
    let files = files();
    let root = evaluate(&files, "deck.tsx")
        .expect("the deck evaluates")
        .root;
    let shape = find(&root, &|n| {
        n.component == "Shape" && n.source.as_ref().is_some_and(|s| s.file == RING)
    })
    .expect("the drawn shape");
    let read = source(&files);
    let fill = literal_of(shape, "fill.scheme", &read)
        .expect("resolves")
        .expect("the call's literal");
    assert_eq!(fill.file, "deck.tsx");
    assert_eq!(fill.value, Literal::String("accent2".into()));
    assert_eq!(fill.form, Form::Quoted);
    assert_eq!(fill.hops, [Hop::Prop { site: 0 }]);
    assert_eq!(&DECK[fill.range.clone()], "\"accent2\"");

    let run = find(shape, &|n| n.component == "R").expect("the number's run");
    let number = literal_of(run, "children.0", &read)
        .expect("resolves")
        .expect("the call's literal");
    assert_eq!(
        (number.file.as_str(), &number.value),
        ("deck.tsx", &Literal::String("7".into()))
    );

    // The number's color the call does not state is the design's default, written in the
    // design module.
    let color = literal_of(run, "color.scheme", &read)
        .expect("resolves")
        .expect("the default");
    assert_eq!(color.file, RING);
    assert_eq!(color.value, Literal::String("tx1".into()));
    assert_eq!(color.hops, [Hop::Default { site: 0 }]);
}

#[test]
fn a_slide_patterns_roots_stand_where_its_call_stands() {
    let deck = r##"import { Presentation, Slide } from "@typeslides/components";
import { KpiRow } from "@typeslides/library";

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }}>
    <Slide key="s">
      <KpiRow design="tiles" title="The quarter" metrics={[{ label: "Revenue", value: "$12.5M" }]} />
    </Slide>
  </Presentation>
);
"##;
    let files = Files::from([("deck.tsx".to_string(), deck.as_bytes().to_vec())]);
    let root = evaluate(&files, "deck.tsx")
        .expect("the deck evaluates")
        .root;
    let (expanded, findings) = Registry::new(&PRESENTATION_COMPONENTS).expand_tree(&root);
    assert!(findings.is_empty(), "{findings:#?}");
    let slide = find(&expanded, &|n| n.component == "Slide").expect("the slide");
    let roots: Vec<&str> = slide
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(n.component.as_str()),
            Child::Text(_) => None,
        })
        .collect();
    // The title placeholder and the body box the design drew, each a child of the slide.
    assert_eq!(roots.len(), 2, "{roots:?}");
    assert!(roots.iter().all(|c| *c != "KpiRow"), "{roots:?}");
    assert!(find(&expanded, &|n| n.props.contains_key("area")).is_some());
}
