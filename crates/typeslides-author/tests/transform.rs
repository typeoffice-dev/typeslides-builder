//! A deck module transformed against the presentation's components package.

use typecore_author::END_PROP;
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
        js.contains("slides/a.tsx"),
        "the element's file reaches the runtime: {js}"
    );
    assert!(js.contains("lineNumber: 4"), "{js}");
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
fn every_element_carries_the_end_of_its_range() {
    let source = "export default (\n  <Slide layout=\"a\">\n    <P>x</P>\n  </Slide>\n);\n";
    let js = transform("deck.tsx", source).unwrap();
    // `<P>x</P>` ends on line 3 after column 12; the slide's closing tag on line 4 after
    // column 11.
    assert!(js.contains(&format!("{END_PROP}: [3, 13]")), "{js}");
    assert!(js.contains(&format!("{END_PROP}: [4, 11]")), "{js}");
}
