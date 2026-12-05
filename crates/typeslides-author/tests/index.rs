//! A deck module's structure index, its tags read against the presentation's packages.

use typecore_author::{StructureIndex, Tag};
use typecore_registry::Code;
use typeslides_author::index;

fn tags(index: &StructureIndex) -> Vec<(&str, Tag, Option<&str>, bool)> {
    index
        .elements
        .iter()
        .map(|e| {
            (
                e.ranges.name.as_str(),
                e.tag.clone(),
                e.parent.map(|p| index.elements[p].ranges.name.as_str()),
                e.in_prop,
            )
        })
        .collect()
}

#[test]
fn tags_resolve_through_aliases_namespaces_and_local_components() {
    let src = "import { Shape as S, Slide } from \"@typeslides/components\";\n\
import * as C from \"@typeslides/components/primitives/text\";\n\
import Card, { Badge } from \"./parts\";\n\
const Local = ({ children }) => <S>{children}</S>;\n\
export default (\n  <Slide layout=\"a\">\n    <S icon={<C.R />} />\n    <Local>{[1].map(i => <Card key={i} />)}</Local>\n    <Badge />\n    <div />\n  </Slide>\n);\n";
    let index = index("deck.tsx", src).unwrap();
    let rt = |n: &str| Tag::Runtime(n.to_string());
    assert_eq!(
        tags(&index),
        vec![
            ("S", rt("Shape"), None, false),
            ("Slide", rt("Slide"), None, false),
            ("S", rt("Shape"), Some("Slide"), false),
            ("C.R", rt("R"), None, true),
            ("Local", Tag::Local("Local".into()), Some("Slide"), false),
            (
                "Card",
                Tag::Imported {
                    specifier: "./parts".into(),
                    name: None
                },
                Some("Local"),
                false
            ),
            (
                "Badge",
                Tag::Imported {
                    specifier: "./parts".into(),
                    name: Some("Badge".into())
                },
                Some("Slide"),
                false
            ),
            ("div", Tag::Intrinsic("div".into()), Some("Slide"), false),
        ]
    );
    let local = index.component("Local", false).unwrap();
    assert_eq!(local.root, Some(0));
    assert_eq!(local.children, Some(0), "the {{children}} is held by <S>");
}

#[test]
fn a_component_with_two_returns_or_two_children_slots_has_no_root_or_slot() {
    let src = "import { Shape, Group } from \"@typeslides/components\";\n\
export function Two({ a, children }) {\n  if (a) { return <Shape />; }\n  return <Group>{children}{children}</Group>;\n}\n\
export const One = (props) => {\n  return <Group>{props.children}</Group>;\n};\n\
const Hidden = () => <Shape />;\nexport { Hidden as Shown };\n";
    let index = index("parts.tsx", src).unwrap();
    let two = index.component("Two", true).unwrap();
    assert_eq!(two.root, Some(1), "the top-level return is the root");
    assert_eq!(two.children, None, "two {{children}} expressions");
    let one = index.component("One", true).unwrap();
    assert_eq!(
        one.root.map(|r| index.elements[r].ranges.name.as_str()),
        Some("Group")
    );
    assert_eq!(one.children, one.root);
    assert!(index.component("Shown", true).is_some());
    assert!(index.component("Hidden", true).is_none());
}

#[test]
fn the_parent_at_an_offset_is_the_innermost_children_range_and_none_in_a_tag() {
    let src = "import { Shape, Slide } from \"@typeslides/components\";\n\
export default <Slide layout=\"a\">\n  \n  <Shape frame={{ x: 1 }}></Shape>\n</Slide>;\n";
    let index = index("deck.tsx", src).unwrap();
    let blank = src.find("\n  \n").unwrap() + 3;
    assert_eq!(index.parent_at(blank), Some(0));
    let in_shape = src.find("></Shape>").unwrap() + 1;
    assert_eq!(index.parent_at(in_shape), Some(1));
    let in_attr = src.find("x: 1").unwrap();
    assert_eq!(index.parent_at(in_attr), None);
    let outside = src.find("export").unwrap();
    assert_eq!(index.parent_at(outside), None);
}

#[test]
fn a_source_that_does_not_parse_answers_its_syntax() {
    let err = index("deck.tsx", "export default <Slide>;\n").unwrap_err();
    assert_eq!(err[0].code, Code::Syntax);
}

/// A capitalised tag bound nowhere is the component of that name when the JSX runtime
/// registers one (the transform passes it as a string, which the runtime resolves), and
/// unfollowed otherwise; a parameter of that name stays a binding.
#[test]
fn a_registered_component_named_without_its_import_is_that_component() {
    let src = "import { P } from \"@typeslides/components\";\n\
export default (\n  <P>\n    <R bold>a</R>\n    <Br />\n    <Bogus />\n  </P>\n);\n\
const Wrap = ({ R }) => <R />;\n";
    let index = index("deck.tsx", src).unwrap();
    let rt = |n: &str| Tag::Runtime(n.to_string());
    let found: Vec<(&str, Tag)> = tags(&index)
        .into_iter()
        .map(|(n, t, _, _)| (n, t))
        .collect();
    assert_eq!(
        found,
        vec![
            ("P", rt("P")),
            ("R", rt("R")),
            ("Br", rt("Br")),
            ("Bogus", Tag::Opaque),
            ("R", Tag::Opaque),
        ]
    );
}
