use super::*;
use typecore_registry::node::object;
use typecore_registry::variants::{VARIANT, VariantSelection, VariantSettings};

fn list(ids: &[&str]) -> Prop {
    Prop::List(ids.iter().map(|i| Prop::String((*i).into())).collect())
}

fn variant(prop: &str, axis: &str, ids: &[&str], slide: &str) -> Node {
    Node::new(VARIANT)
        .prop(prop, object([(axis, list(ids))]))
        .child(Node::new("Slide").prop("key", Prop::String(slide.into())))
}

fn slide_keys(node: &Node) -> Vec<String> {
    let mut out = Vec::new();
    for c in &node.children {
        if let Child::Node(n) = c {
            if n.component == "Slide"
                && let Some(Prop::String(k)) = n.props.get("key")
            {
                out.push(k.clone());
            }
            out.extend(slide_keys(n));
        }
    }
    out
}

fn selection(text: &str) -> VariantSelection {
    VariantSelection::parse(text).unwrap()
}

#[test]
fn a_variant_keeps_its_children_where_the_selection_meets_it() {
    let deck = Node::new("Presentation").child(
        Node::new("Section")
            .child(Node::new("Slide").prop("key", Prop::String("always".into())))
            .child(variant("except", "audience", &["exec"], "detail"))
            .child(variant("only", "language", &["en"], "english"))
            .child(variant("only", "audience", &["exec", "board"], "summary")),
    );
    let keys = |text: &str| {
        let s = selection(text);
        let selected = Selected {
            selection: s.clone(),
            ..Selected::default()
        };
        slide_keys(&select(deck.clone(), &selected))
    };
    assert_eq!(keys(""), ["always", "detail"]);
    assert_eq!(keys("audience=exec"), ["always", "summary"]);
    assert_eq!(
        keys("audience=board,language=en"),
        ["always", "detail", "english", "summary"]
    );
    // A deck with no Variant and no size is built as it is.
    let plain = Node::new("Presentation").child(Node::new("Slide"));
    let s = selection("audience=exec");
    assert_eq!(
        select(
            plain.clone(),
            &Selected {
                selection: s.clone(),
                ..Selected::default()
            }
        ),
        plain
    );
}

#[test]
fn every_combination_starts_with_the_defaults() {
    let settings: VariantSettings<SizeOption> = serde_json::from_str(
        r#"{ "size": [{ "id": "a4", "label": "A4", "width": "21cm", "height": "29.7cm" }],
             "language": [{ "id": "en", "label": "English", "lang": "en-US" }] }"#,
    )
    .unwrap();
    let all: Vec<String> = settings
        .choices()
        .combinations()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(all, ["", "language=en", "size=a4", "size=a4,language=en"]);
    assert_eq!(settings.size[0].fit, Fit::Contain);
}

fn frame(x: &str, y: &str, w: &str, h: &str) -> Prop {
    object([
        ("x", Prop::String(x.into())),
        ("y", Prop::String(y.into())),
        ("width", Prop::String(w.into())),
        ("height", Prop::String(h.into())),
    ])
}

fn frame_emu(node: &Node) -> [f64; 4] {
    let Some(Prop::Object(f)) = node.props.get("frame") else {
        panic!("no frame");
    };
    ["x", "y", "width", "height"].map(|k| match &f[k] {
        Prop::Number(n) => *n,
        Prop::String(s) => length_emu(s).unwrap(),
        _ => panic!(),
    })
}

fn nth(node: &Node, path: &[usize]) -> Node {
    let mut at = node;
    for i in path {
        let Child::Node(n) = &at.children[*i] else {
            panic!()
        };
        at = n;
    }
    at.clone()
}

#[test]
fn a_size_option_scales_the_frames_and_centres_what_is_left_over() {
    let shape = |key: &str, line: u32| {
        let mut n = Node::new("Shape")
            .prop("key", Prop::String(key.into()))
            .prop("frame", frame("1cm", "2cm", "10cm", "4cm"));
        n.source = Some(Source {
            file: "deck.tsx".into(),
            line,
            column: 3,
            end_line: line,
            end_column: 9,
        });
        n
    };
    let deck = Node::new("Presentation")
        .prop(
            "slideSize",
            object([
                ("width", Prop::String("20cm".into())),
                ("height", Prop::String("10cm".into())),
            ]),
        )
        .child(Node::new("Master").child(shape("ph", 1)))
        .child(
            Node::new("Section").child(
                Node::new("Slide")
                    .child(shape("free", 2))
                    .child(shape("written", 3))
                    .child(
                        Node::new("Connector")
                            .prop(
                                "from",
                                object([("shape", "free".into()), ("site", Prop::Number(3.0))]),
                            )
                            .prop("to", object([("x", "4cm".into()), ("y", "6cm".into())])),
                    )
                    .child(
                        Node::new("Box")
                            .prop("inset", Prop::String("1cm auto auto 2cm".into()))
                            .prop("width", Prop::String("8cm".into()))
                            .child(shape("inside", 4)),
                    ),
            ),
        );
    let s = selection("size=half");
    let size = SizeOption {
        id: "half".into(),
        label: "Half".into(),
        width: "10cm".into(),
        height: "10cm".into(),
        fit: Fit::Contain,
    };
    let framed = BTreeSet::from([("deck.tsx".to_string(), 3, 3)]);
    let out = select(
        deck.clone(),
        &Selected {
            selection: s.clone(),
            size: Some(size.clone()),
            framed,
        },
    );
    let cm = 360_000.0;
    // Half the width, the smaller ratio: everything halves and is moved down by 2.5cm.
    assert_eq!(
        out.props["slideSize"],
        object([
            ("width", Prop::String(format!("{}emu", 10.0 * cm))),
            ("height", Prop::String(format!("{}emu", 10.0 * cm))),
        ])
    );
    assert_eq!(
        frame_emu(&nth(&out, &[0, 0])),
        [0.5 * cm, 3.5 * cm, 5.0 * cm, 2.0 * cm],
        "the master's placeholder"
    );
    assert_eq!(
        frame_emu(&nth(&out, &[1, 0, 0])),
        [0.5 * cm, 3.5 * cm, 5.0 * cm, 2.0 * cm]
    );
    assert_eq!(
        frame_emu(&nth(&out, &[1, 0, 1])),
        [1.0 * cm, 2.0 * cm, 10.0 * cm, 4.0 * cm],
        "a frame the size option's values wrote is left"
    );
    let connector = nth(&out, &[1, 0, 2]);
    assert_eq!(
        connector.props["to"],
        object([
            ("x", Prop::String(format!("{}emu", 2.0 * cm))),
            ("y", Prop::String(format!("{}emu", 5.5 * cm))),
        ]),
        "a point a connector ends at"
    );
    assert_eq!(
        connector.props["from"],
        object([("shape", "free".into()), ("site", Prop::Number(3.0))])
    );
    let laid = nth(&out, &[1, 0, 3]);
    assert_eq!(
        laid.props["inset"],
        Prop::String(format!("{}emu auto auto {}emu", 3.0 * cm, 1.0 * cm))
    );
    assert_eq!(
        laid.props["width"],
        Prop::String(format!("{}emu", 4.0 * cm))
    );
    assert_eq!(
        frame_emu(&nth(&laid, &[0])),
        [1.0 * cm, 2.0 * cm, 10.0 * cm, 4.0 * cm],
        "what a Box holds is laid out again, not scaled"
    );
    // Cover scales by the larger ratio, 1, and moves left by 5cm.
    let out = select(
        deck,
        &Selected {
            selection: s.clone(),
            size: Some(SizeOption {
                fit: Fit::Cover,
                ..size
            }),
            framed: BTreeSet::new(),
        },
    );
    assert_eq!(
        frame_emu(&nth(&out, &[1, 0, 0])),
        [-4.0 * cm, 2.0 * cm, 10.0 * cm, 4.0 * cm]
    );
}
