//! Children written over modules indexed against the presentation.

use std::sync::Arc;

use typecore_author::edit::{move_element, move_written, written_children};
use typecore_author::{IndexedModule, offset};
use typeslides_author::presentation;

/// A module whose elements write every kind of child: text, whitespace around line breaks,
/// expressions, an empty expression, a fragment, a spread and elements inline and on lines
/// of their own, the list children of a deck module among them.
const MIXED: &str = "import S0 from \"./s0\";\nexport default (\n  <Presentation>\n    <Master />\n    <S0 />\n    {/* note */}\n    <S1 />\n    {c && <S2 />}\n    <>\n      <S3 />\n    </>\n    <Section title=\"b\">\n      <S4 /> text <S5 />\n      {...rest}\n    </Section>\n    <S6 key={\"x\"} />\n  </Presentation>\n);\n";

fn held(source: &str) -> IndexedModule {
    IndexedModule::new("deck.tsx", Arc::from(source), presentation()).unwrap()
}

#[test]
fn the_held_index_answers_the_written_children_a_parse_does() {
    let module = held(MIXED);
    assert!(!module.index.elements.is_empty());
    for (i, element) in module.index.elements.iter().enumerate() {
        let start = element.ranges.range.start;
        assert_eq!(module.element_starting(start), Some(i));
        assert_eq!(
            module.written_children(i),
            written_children("deck.tsx", MIXED, start)
                .unwrap()
                .as_slice(),
            "children of {}",
            element.ranges.name
        );
    }
    // Positions read through the line table as a walk of the text reads them.
    for (line, column) in [(1, 1), (3, 3), (5, 5), (12, 7), (12, 30), (40, 1), (3, 99)] {
        assert_eq!(
            module.offset(line, column),
            offset(MIXED, line, column),
            "{line}:{column}"
        );
    }
    let named = |name: &str| {
        module
            .index
            .elements
            .iter()
            .position(|e| e.ranges.name == name)
            .unwrap()
    };
    let list = named("Presentation");
    assert_eq!(module.written_parent(named("S0")), Some(list));
    assert_eq!(module.written_parent(named("S6")), Some(list));
    assert_eq!(module.written_parent(named("S5")), Some(named("Section")));
    // In an expression or a fragment, an element is not a child of its own of the list.
    assert_eq!(module.written_parent(named("S2")), None);
    assert_eq!(module.written_parent(named("S3")), None);
    assert_eq!(module.written_parent(list), None);
}

#[test]
fn a_move_over_held_indexes_writes_what_a_move_over_parses_writes() {
    let module = held(MIXED);
    let named = |name: &str| {
        module
            .index
            .elements
            .iter()
            .position(|e| e.ranges.name == name)
            .unwrap()
    };
    let start = |e: usize| module.ranges(e).range.start;
    let movers = ["Master", "S0", "S1", "Section", "S6", "S4", "S5"];
    let parents = ["Presentation", "Section"];
    let mut moves = 0;
    for mover in movers {
        for parent in parents {
            let (m, p) = (named(mover), named(parent));
            let count = module.written_children(p).len();
            for index in (0..=count).map(Some).chain([None]) {
                let parsed = move_element(
                    "deck.tsx",
                    MIXED,
                    start(m),
                    "deck.tsx",
                    MIXED,
                    start(p),
                    index,
                );
                let indexed = move_written(&module, m, &module, p, index);
                assert_eq!(
                    parsed.as_ref().ok(),
                    indexed.as_ref().ok(),
                    "{mover} to {index:?} of {parent}"
                );
                assert_eq!(parsed.is_err(), indexed.is_err());
                moves += usize::from(parsed.is_ok_and(|p| !p.is_empty()));
            }
        }
    }
    assert!(moves > 20, "{moves}");
    // Across modules, into a module that holds no copy of the element.
    let other = "export const Part = () => (\n  <Section>\n    <A />\n  </Section>\n);\n";
    let target = IndexedModule::new("part.tsx", Arc::from(other), presentation()).unwrap();
    let section = target
        .element_starting(other.find("<Section").unwrap())
        .unwrap();
    for index in [Some(0), Some(1), None] {
        assert_eq!(
            move_element(
                "deck.tsx",
                MIXED,
                start(named("S1")),
                "part.tsx",
                other,
                target.ranges(section).range.start,
                index
            )
            .unwrap(),
            move_written(&module, named("S1"), &target, section, index).unwrap()
        );
    }
    // An element in an expression does not move as it is.
    assert!(move_written(&module, named("S2"), &module, named("Section"), None).is_err());
}
