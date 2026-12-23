//! Keys given to elements of deck modules indexed against the presentation.

use typecore_author::edit::ensure_element_key;
use typecore_author::position;
use typecore_registry::{KeyRules, Source};
use typeslides_author::edit::applied;
use typeslides_author::presentation;

const SLIDE: &str = "export default (\n  <Slide key=\"a\">\n    <Shape name=\"Total\" />\n    <Shape />\n    <Box key=\"row\">\n      <Shape />\n    </Box>\n  </Slide>\n);\n";

fn at(source: &str, nth: usize) -> Source {
    let offset = source.match_indices("<Shape").nth(nth).unwrap().0;
    let (line, column) = crate::key::position(source, offset);
    Source {
        file: "deck.tsx".into(),
        line,
        column,
        end_line: line,
        end_column: column,
    }
}

#[test]
fn a_keyless_element_gets_a_key_from_its_name_or_its_place() {
    let rules = KeyRules::default();
    let named =
        ensure_element_key("deck.tsx", SLIDE, &at(SLIDE, 0), &rules, presentation()).unwrap();
    assert_eq!(named.key, "total");
    assert_eq!(
        applied(SLIDE, &[named.patch.unwrap()]),
        SLIDE.replacen(
            "<Shape name=\"Total\"",
            "<Shape key=\"total\" name=\"Total\"",
            1
        )
    );
    let plain =
        ensure_element_key("deck.tsx", SLIDE, &at(SLIDE, 1), &rules, presentation()).unwrap();
    assert_eq!(plain.key, "shape-2");
}

#[test]
fn a_key_is_unique_in_the_part_not_only_among_siblings() {
    let rules = KeyRules::default();
    // The shape inside the box has no sibling of its tag, so its place gives `shape-1`,
    // which the shape outside the box already has.
    let src = "export default (\n  <Slide key=\"a\">\n    <Shape key=\"shape-1\" />\n    <Box key=\"row\">\n      <Shape />\n    </Box>\n  </Slide>\n);\n";
    let inner = ensure_element_key("deck.tsx", src, &at(src, 1), &rules, presentation()).unwrap();
    assert_eq!(inner.key, "shape-1-2");
}

#[test]
fn an_element_that_has_a_key_keeps_it_and_a_computed_key_is_refused() {
    let rules = KeyRules::default();
    let src = "export default (\n  <Slide key=\"a\">\n    <Shape key=\"mine\" />\n    <Shape key={k} />\n  </Slide>\n);\n";
    let kept = ensure_element_key("deck.tsx", src, &at(src, 0), &rules, presentation()).unwrap();
    assert_eq!(kept.key, "mine");
    assert!(kept.patch.is_none());
    assert!(ensure_element_key("deck.tsx", src, &at(src, 1), &rules, presentation()).is_err());
}
