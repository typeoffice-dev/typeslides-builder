//! A structure index parsed before edits, moved over them (`typecore_lsp::shifted`), read
//! from a presentation module.

use typecore_lsp::{Edit, shifted};
use typeslides_author::index;

#[test]
fn an_element_after_an_edit_moves_and_one_cut_by_it_is_dropped() {
    let src = "import { Shape, Slide } from \"@typeslides/components\";\n\
export default <Slide layout=\"a\">\n  <Shape key=\"one\" />\n  <Shape key=\"two\" />\n</Slide>;\n";
    let index = index("deck.tsx", src).unwrap();
    // Two bytes written before the first shape; then the first shape's key cut into.
    let one = src.find("<Shape key=\"one\"").unwrap();
    let edits = [
        Edit {
            start: one,
            end: one,
            len: 2,
        },
        Edit {
            start: one + 2 + 8,
            end: one + 2 + 14,
            len: 1,
        },
    ];
    let moved = shifted(&index, &edits);
    let names: Vec<(&str, usize)> = moved
        .elements
        .iter()
        .map(|e| (e.ranges.name.as_str(), e.ranges.range.start))
        .collect();
    let two = src.find("<Shape key=\"two\"").unwrap() + 2 - 5;
    assert_eq!(
        names,
        [("Slide", src.find("<Slide").unwrap()), ("Shape", two)]
    );
    assert_eq!(moved.elements[1].parent, Some(0));
}
