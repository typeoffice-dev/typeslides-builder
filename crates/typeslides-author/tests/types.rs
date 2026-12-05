//! A deck component's props read from its annotations.

use typecore_author::TypeKind;
use typeslides_author::prop_types;

const SOURCE: &str = r##"import type { Length } from "@typeslides/components";
import type * as S from "@typeslides/components";

type Align = "left" | "right";
interface Extra { note?: string }

export function Kpi({ label, value = 0, fill = "#F1F5F9", align, items = [], frame, extra, loose = 1 }: {
  label: string;
  value?: number;
  fill?: S.Color;
  align?: Align;
  items?: { text: string; on: boolean }[];
  frame?: { x: Length; y: Length } | undefined;
  extra: Extra;
}) {
  return null;
}

const Plain = (props: { title: string }) => null;
"##;

#[test]
fn prop_types_follow_the_annotation_and_the_pattern() {
    let props = prop_types("kpi.tsx", SOURCE, "Kpi").unwrap().unwrap();
    let of = |name: &str| props.iter().find(|p| p.name == name).unwrap().clone();
    assert_eq!(of("label").ty, TypeKind::String);
    assert!(!of("label").optional);
    assert_eq!(of("value").ty, TypeKind::Number);
    assert_eq!(of("value").default.as_deref(), Some("0"));
    assert_eq!(
        of("fill").ty,
        TypeKind::Registry {
            name: "Color".into()
        }
    );
    assert_eq!(
        of("align").ty,
        TypeKind::Choice {
            values: vec!["left".into(), "right".into()]
        }
    );
    let TypeKind::Array { item } = of("items").ty else {
        panic!("items is an array");
    };
    let TypeKind::Object { fields } = *item else {
        panic!("an item is an object");
    };
    assert_eq!(fields[1].ty, TypeKind::Boolean);
    let TypeKind::Object { fields } = of("frame").ty else {
        panic!("frame is an object");
    };
    assert_eq!(
        fields[0].ty,
        TypeKind::Registry {
            name: "Length".into()
        }
    );
    let TypeKind::Object { fields } = of("extra").ty else {
        panic!("extra is an object");
    };
    assert_eq!(fields[0].name, "note");
    assert_eq!(of("loose").ty, TypeKind::Unknown);
    assert!(of("loose").optional);
    let plain = prop_types("kpi.tsx", SOURCE, "Plain").unwrap().unwrap();
    assert_eq!(plain[0].name, "title");
    assert_eq!(prop_types("kpi.tsx", SOURCE, "Missing").unwrap(), None);
}
