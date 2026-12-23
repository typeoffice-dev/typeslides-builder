//! A deck module transformed against the presentation's components package.

use typecore_registry::Code;
use typeslides_author::transform;

#[test]
fn jsx_becomes_development_runtime_calls_with_positions() {
    let source = "import { Slide } from \"@typeslides/components\";\n\nconst title: string = \"x\";\nexport default <Slide layout=\"a\">{title}</Slide>;\n";
    let js = transform("slides/a.tsx", source).unwrap();
    assert!(
        js.contains("@typeslides/components/jsx-dev-runtime"),
        "{js}"
    );
    assert!(js.contains("jsxDEV"), "{js}");
    assert!(
        flat(&js).contains("_positionsOf(\"slides/a.tsx\",[4,16,4,49])"),
        "the module states its file and where its element starts and ends: {js}"
    );
    assert!(
        js.contains("_at[0]"),
        "the element names its position: {js}"
    );
    assert!(!js.contains(": string"), "types are stripped: {js}");
}

#[test]
fn a_syntax_error_is_a_syntax_diagnostic_with_its_range() {
    let err = transform("deck.tsx", "export default <Slide>;\n").unwrap_err();
    assert_eq!(err[0].code, Code::Syntax);
    let source = err[0].source.as_ref().unwrap();
    assert_eq!(source.file, "deck.tsx");
    assert_eq!(source.line, 1);
    assert!(
        (source.end_line, source.end_column) >= (source.line, source.column),
        "{source:?}"
    );
}

#[test]
fn every_element_states_the_start_and_the_end_of_its_range() {
    let source = "export default (\n  <Slide layout=\"a\">\n    <P>x</P>\n  </Slide>\n);\n";
    let js = transform("deck.tsx", source).unwrap();
    // The slide's closing tag ends on line 4 after column 10, `<P>x</P>` on line 3 after column 12.
    assert!(
        flat(&js).contains("_positionsOf(\"deck.tsx\",[2,3,4,11,3,5,3,13])"),
        "{js}"
    );
    for place in ["_at[0]", "_at[1]"] {
        assert!(js.contains(place), "{js}");
    }
}

/// A fragment stands for its children, so it has no position, and a module that makes no element
/// but calls what another exports states that it has none.
#[test]
fn a_module_without_elements_of_its_own_states_no_position() {
    let source = "import card from \"./card\";\nexport default card(1);\n";
    let js = transform("deck.tsx", source).unwrap();
    assert!(flat(&js).contains("_positionsOf(\"deck.tsx\",[])"), "{js}");
    let js = transform("deck.tsx", "export default <><P /></>;\n").unwrap();
    assert!(
        flat(&js).contains("_positionsOf(\"deck.tsx\",[1,18,1,23])"),
        "{js}"
    );
    let js = transform("word.ts", "export const word = \"one\";\n").unwrap();
    assert!(!js.contains("positionsOf"), "{js}");
}

/// A key written after spread props is given apart from them, as one written before is.
#[test]
fn a_key_after_spread_props_is_given_as_the_key() {
    let of = |source: &str| flat(&transform("a.tsx", source).unwrap());
    let after = of("export default (p) => <P {...p} key=\"k\" name=\"n\" />;\n");
    assert!(after.contains("jsxDEV"), "{after}");
    assert!(!after.contains("createElement"), "{after}");
    assert!(after.contains("},\"k\",false,_at[0])"), "{after}");
}

/// `js` without its white space, which the printer lays long lists out with.
fn flat(js: &str) -> String {
    js.split_whitespace().collect()
}
