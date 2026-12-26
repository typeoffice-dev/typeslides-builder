use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::PRESENTATION_COMPONENTS;
use typecore_registry::node::object;

fn n(x: f64) -> Prop {
    Prop::Number(x)
}

/// The title placeholder PowerPoint writes, as the literal import prints it.
fn powerpoint_title() -> Node {
    Node::new("Shape")
        .keyed("title")
        .prop(
            "nvSpPr",
            object([
                (
                    "cNvPr",
                    object([("id", n(2.0)), ("name", "Title 1".into())]),
                ),
                (
                    "cNvSpPr",
                    object([("spLocks", object([("noGrp", Prop::Bool(true))]))]),
                ),
                ("nvPr", object([("ph", object([("type", "title".into())]))])),
            ]),
        )
        .prop("spPr", Prop::Bool(true))
        .prop(
            "txBody",
            object([
                ("bodyPr", Prop::Bool(true)),
                ("lstStyle", Prop::Bool(true)),
                (
                    "p",
                    Prop::List(vec![object([(
                        "r",
                        Prop::List(vec![object([
                            (
                                "rPr",
                                object([
                                    ("lang", "ko-KR".into()),
                                    ("dirty", Prop::Bool(false)),
                                    ("sz", n(3200.0)),
                                ]),
                            ),
                            ("t", "분기 실적".into()),
                        ])]),
                    )])]),
                ),
            ]),
        )
}

#[test]
fn r1_takes_out_empty_required_elements_and_nothing_else() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let out = r.omit_defaults(&powerpoint_title()).expect("changes");
    assert!(!out.props.contains_key("spPr"), "{:?}", out.props);
    let Some(Prop::Object(body)) = out.props.get("txBody") else {
        panic!("{:?}", out.props)
    };
    assert!(!body.contains_key("bodyPr"));
    // An optional empty element is written, so it stays.
    assert_eq!(body.get("lstStyle"), Some(&Prop::Bool(true)));
}

#[test]
fn r1_takes_out_the_default_shape_tree_and_color_map() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let zero = || object([("x", n(0.0)), ("y", n(0.0))]);
    let empty = || object([("cx", n(0.0)), ("cy", n(0.0))]);
    let tree = object([
        (
            "grpSpPr",
            object([(
                "xfrm",
                object([
                    ("chExt", empty()),
                    ("chOff", zero()),
                    ("ext", empty()),
                    ("off", zero()),
                ]),
            )]),
        ),
        (
            "nvGrpSpPr",
            object([
                ("cNvGrpSpPr", Prop::Bool(true)),
                ("cNvPr", object([("id", n(1.0)), ("name", "".into())])),
                ("nvPr", Prop::Bool(true)),
            ]),
        ),
    ]);
    let slide = Node::new("Slide").prop("cSld", object([("spTree", tree.clone())]));
    let out = r.omit_defaults(&slide).expect("changes");
    assert!(out.props.is_empty(), "{:?}", out.props);
    // Another shape tree number is no default.
    let Prop::Object(mut other) = tree else {
        unreachable!()
    };
    other.insert(
        "nvGrpSpPr".into(),
        object([("cNvPr", object([("id", n(7.0)), ("name", "".into())]))]),
    );
    let slide = Node::new("Slide").prop("cSld", object([("spTree", Prop::Object(other))]));
    assert!(r.omit_defaults(&slide).is_none());
}

#[test]
fn r3_writes_unit_fields_with_their_units_and_leaves_other_numbers() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let shape = Node::new("Shape").prop(
        "spPr",
        object([(
            "xfrm",
            object([
                ("off", object([("x", n(609_600.0)), ("y", n(457_200.0))])),
                ("ext", object([("cx", n(10_696_575.0)), ("cy", n(1.0))])),
                ("rot", n(5_400_000.0)),
            ]),
        )]),
    );
    let out = r.print_units(&shape).expect("changes");
    assert_eq!(
        out.props["spPr"],
        object([(
            "xfrm",
            object([
                ("off", object([("x", "48pt".into()), ("y", "36pt".into())])),
                (
                    "ext",
                    object([("cx", "842.25pt".into()), ("cy", "1emu".into())])
                ),
                ("rot", "90deg".into()),
            ]),
        )])
    );
    // A shape number is no unit field.
    let numbered = Node::new("Shape").prop(
        "nvSpPr",
        object([("cNvPr", object([("id", n(2.0)), ("name", "x".into())]))]),
    );
    assert!(r.print_units(&numbered).is_none());
    // Color transforms in a choice list are percents.
    let run = Node::new("R").prop(
        "rPr",
        object([(
            "solidFill",
            object([(
                "schemeClr",
                object([
                    ("val", "accent1".into()),
                    (
                        "choice",
                        Prop::List(vec![object([("lumMod", object([("val", n(75_000.0))]))])]),
                    ),
                ]),
            )]),
        )]),
    );
    let out = r.print_units(&run).expect("changes");
    let text = format!("{:?}", out.props);
    assert!(text.contains("75%"), "{text}");
}

#[test]
fn r2_moves_what_the_conveniences_write_and_leaves_the_rest_beside_them() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let literal = r.omit_defaults(&powerpoint_title()).expect("changes");
    let literal = r.print_units(&literal).expect("changes");
    let out = r.fold_element(&literal).expect("changes");
    assert_eq!(out.props.get("name"), Some(&Prop::String("Title 1".into())));
    assert_eq!(
        out.props.get("placeholder"),
        Some(&object([("type", "title".into())]))
    );
    assert!(!out.props.contains_key("txBody"), "{:?}", out.props);
    let [Child::Node(p)] = out.children.as_slice() else {
        panic!("{:?}", out.children)
    };
    let [Child::Node(run)] = p.children.as_slice() else {
        panic!("{:?}", p.children)
    };
    assert_eq!(run.props.get("size"), Some(&Prop::String("32pt".into())));
    assert_eq!(run.props.get("lang"), Some(&Prop::String("ko-KR".into())));
    // What no convenience writes stays as the schema prop it was.
    assert_eq!(
        run.props.get("rPr"),
        Some(&object([("dirty", Prop::Bool(false))]))
    );
    assert_eq!(*run.children, vec![Child::Text("분기 실적".into())]);
}

#[test]
fn r2_keeps_a_text_body_without_a_list_style_as_props() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let notes_body = Node::new("Shape").prop(
        "txBody",
        object([(
            "p",
            Prop::List(vec![object([(
                "r",
                Prop::List(vec![object([("t", "x".into())])]),
            )])]),
        )]),
    );
    assert!(r.fold_element(&notes_body).is_none());
}

#[test]
fn a_shape_without_a_key_keeps_its_number() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let shape = Node::new("Shape").prop(
        "nvSpPr",
        object([("cNvPr", object([("id", n(2.0)), ("name", "x".into())]))]),
    );
    assert!(r.drop_shape_id(&shape).is_none());
    let out = r.drop_shape_id(&shape.keyed("k")).expect("drops");
    assert_eq!(
        out.props["nvSpPr"],
        object([("cNvPr", object([("name", "x".into())]))])
    );
}

/// A shape an export numbered by its key states nothing but its two identifiers: without them
/// nothing is left to write.
#[test]
fn a_shape_that_states_its_identifiers_alone_is_left_without_props() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let created = object([
        (
            "creationId",
            object([("id", "{0B0D4F2B-1C4E-4F5A-9A53-3E9D3C1F2A10}".into())]),
        ),
        ("uri", ELEMENT_CREATION_ID_URI.into()),
    ]);
    let listed = object([("ext", Prop::List(vec![created]))]);
    let c_nv_pr = object([("id", n(2.0)), ("extLst", listed)]);
    let shape = Node::new("Shape")
        .keyed("k")
        .prop("nvSpPr", object([("cNvPr", c_nv_pr)]));
    let out = r.drop_shape_id(&shape).expect("drops");
    assert!(out.props.is_empty(), "{:?}", out.props);
}

/// A run of `text` with run properties `rpr`, as the literal import prints it.
fn run(text: &str, rpr: Prop) -> Prop {
    object([("rPr", rpr), ("t", text.into())])
}

/// A shape keyed `key` with one paragraph of `runs`, its text body as the literal import
/// prints a PowerPoint text box.
fn text_box(key: &str, runs: Vec<Prop>) -> Node {
    Node::new("Shape").keyed(key).prop(
        "txBody",
        object([
            ("bodyPr", Prop::Bool(true)),
            ("lstStyle", Prop::Bool(true)),
            ("p", Prop::List(vec![object([("r", Prop::List(runs))])])),
        ]),
    )
}

fn scheme(slot: &str) -> Prop {
    object([("schemeClr", object([("val", slot.into())]))])
}

#[test]
fn a_shape_tree_writes_its_entries_with_references_by_key() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let connector = Node::new("Connector").keyed("c").prop(
        "nvCxnSpPr",
        object([(
            "cNvCxnSpPr",
            object([("stCxn", object([("id", "a".into()), ("idx", n(0.0))]))]),
        )]),
    );
    let entries = vec![
        Child::from(text_box("a", vec![run("x", object([]))])),
        Child::from(connector.clone()),
    ];
    let xml = r
        .shape_tree_xml(&entries, &BTreeMap::new())
        .expect("writes")
        .xml;
    assert!(xml.starts_with("<p:spTree"), "{xml}");
    // The connector names the text box by the number the text box took (the tree's own
    // number comes first).
    let id = xml
        .split("<p:cNvPr id=\"")
        .nth(2)
        .and_then(|s| s.split('"').next())
        .expect("a number");
    assert!(
        xml.contains(&format!("<a:stCxn id=\"{id}\" idx=\"0\"/>")),
        "{xml}"
    );
    // Alone, the connector names no shape of its part.
    assert!(
        r.shape_tree_xml(&[Child::from(connector)], &BTreeMap::new())
            .is_err()
    );
}

#[test]
fn a_slides_shape_tree_entries_leave_its_slots_out() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let slide = Node::new("Slide")
        .child(text_box("a", vec![]))
        .child(Node::new("Notes"))
        .child(Node::new("Picture").keyed("p"));
    assert_eq!(r.shape_tree_entries(&slide), vec![0, 2]);
}

#[test]
fn a_slides_props_read_the_same_through_their_conveniences_and_defaults() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let literal = Node::new("Slide").keyed("intro").prop(
        "cSld",
        object([
            ("name", "Intro".into()),
            (
                "extLst",
                object([(
                    "ext",
                    Prop::List(vec![object([
                        (
                            "creationId",
                            object([("val", n(slide_creation_id("intro") as f64))]),
                        ),
                        ("uri", CREATION_ID_URI.into()),
                    ])]),
                )]),
            ),
        ]),
    );
    let folded = Node::new("Slide")
        .keyed("intro")
        .prop("name", "Intro".into());
    assert_eq!(
        r.part_props_canonical(&literal),
        r.part_props_canonical(&folded)
    );
    // R1 takes the creation ID the package writer derives from the key, and only that one.
    let out = r.omit_defaults(&literal).expect("changes");
    assert_eq!(out.props["cSld"], object([("name", "Intro".into())]));
    assert!(r.omit_defaults(&literal.clone().keyed("other")).is_none());
}

#[test]
fn r11a_folds_the_scheme_colors_r2_left_on_runs() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let shape = text_box(
        "t",
        vec![run(
            "x",
            object([("b", Prop::Bool(true)), ("solidFill", scheme("accent1"))]),
        )],
    );
    let r2 = r.fold_element(&shape).expect("folds");
    let p = |n: &Node| match &n.children[0] {
        Child::Node(p) => match &p.children[0] {
            Child::Node(run) => run.props.clone(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    assert_eq!(
        p(&r2).get("rPr"),
        Some(&object([("solidFill", scheme("accent1"))]))
    );
    let r11a = r.fold_theme_colors(&r2).expect("folds");
    let run = p(&r11a);
    assert_eq!(
        run.get("color"),
        Some(&object([("scheme", "accent1".into())]))
    );
    assert_eq!(run.get("bold"), Some(&Prop::Bool(true)));
    assert!(!run.contains_key("rPr"), "{run:?}");
}

#[test]
fn a_fold_never_states_a_convenience_twice() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let shape = Node::new("Shape")
        .keyed("s")
        .prop("line", object([("width", "0pt".into())]))
        .prop(
            "spPr",
            object([("ln", object([("noFill", Prop::Bool(true))]))]),
        );
    // The stated `line` stays; the schema line beside it is not folded over it.
    assert!(r.fold_theme_colors(&shape).is_none());
}

#[test]
fn a_run_with_empty_text_keeps_its_text() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let shape = text_box("t", vec![run("", object([("b", Prop::Bool(true))]))]);
    let out = r.fold_element(&shape).expect("folds");
    let Child::Node(p) = &out.children[0] else {
        panic!()
    };
    let Child::Node(run) = &p.children[0] else {
        panic!("{:?}", p.children)
    };
    assert_eq!(*run.children, vec![Child::Text(String::new())]);
}

/// An element that states nothing is `true`: an empty paragraph and a plain break are children
/// as the words beside them are.
#[test]
fn an_empty_paragraph_and_a_plain_break_fold_with_their_text_body() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let words = |t: &str| object([("r", object([("t", t.into())]))]);
    let broken = Prop::List(vec![
        words("앞"),
        object([("br", Prop::Bool(true))]),
        words("뒤"),
    ]);
    let shape = Node::new("Shape").keyed("t").prop(
        "txBody",
        object([
            ("bodyPr", Prop::Bool(true)),
            ("lstStyle", Prop::Bool(true)),
            (
                "p",
                Prop::List(vec![object([("choice", broken)]), Prop::Bool(true)]),
            ),
        ]),
    );
    let out = r.fold_element(&shape).expect("folds");
    assert!(!out.props.contains_key("txBody"), "{:?}", out.props);
    let [Child::Node(first), Child::Node(empty)] = out.children.as_slice() else {
        panic!("{:?}", out.children)
    };
    assert_eq!(
        *first.children,
        vec![
            Child::Text("앞".into()),
            Child::from(Node::new("Br")),
            Child::Text("뒤".into()),
        ]
    );
    assert_eq!(*empty, Node::new("P"));
}

#[test]
fn a_library_calls_residue_moves_to_the_props_it_declares() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let call = Node::new("Placeholder").prop("type", "body".into()).prop(
        "shape",
        object([
            (
                "nvSpPr",
                object([("cNvPr", object([("name", "Body".into())]))]),
            ),
            (
                "spPr",
                object([
                    (
                        "xfrm",
                        object([
                            ("off", object([("x", "1pt".into()), ("y", "2pt".into())])),
                            ("ext", object([("cx", "3pt".into()), ("cy", "4pt".into())])),
                        ]),
                    ),
                    ("bwMode", "auto".into()),
                ]),
            ),
        ]),
    );
    let out = r.fold_residue(&call, false).expect("moves");
    assert_eq!(out.props.get("name"), Some(&Prop::String("Body".into())));
    assert!(out.props.contains_key("frame"), "{:?}", out.props);
    assert_eq!(
        out.props.get("shape"),
        Some(&object([("spPr", object([("bwMode", "auto".into())]))]))
    );
}

#[test]
fn a_module_keeps_its_mark_while_residue_stays() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let clean = Node::new("Slide")
        .keyed("s")
        .child(Node::new("Title").keyed("t").child("Q3"));
    assert!(!r.keeps_residue(&clean));
    // A schema container, a library residue, a primitive and a bare unit number each keep it.
    let container = clean
        .clone()
        .child(Node::new("TextBox").prop("spPr", object([("bwMode", "auto".into())])));
    assert!(r.keeps_residue(&container));
    let residue = Node::new("Slide").child(Node::new("Title").prop(
        "shape",
        object([("spPr", object([("bwMode", "auto".into())]))]),
    ));
    assert!(r.keeps_residue(&residue));
    let primitive = Node::new("Slide").child(Node::new("P188CommentList"));
    assert!(r.keeps_residue(&primitive));
    assert!(r.keeps_residue(&Node::new("Slide").child(Node::new("Preserved"))));
}

#[test]
fn the_normalisations_change_what_they_are_asked_to() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let shape = text_box(
        "t",
        vec![run(
            "x",
            object([
                ("dirty", Prop::Bool(false)),
                ("lang", "ko-KR".into()),
                ("b", Prop::Bool(true)),
                (
                    "solidFill",
                    object([("srgbClr", object([("val", "4472C4".into())]))]),
                ),
            ]),
        )],
    );
    let (proofed, count) = r.drop_proofing(&shape).expect("drops");
    assert_eq!(count, 2);
    let text = format!("{:?}", proofed.props);
    assert!(
        !text.contains("dirty") && !text.contains("lang") && text.contains("\"b\""),
        "{text}"
    );
    let slots = [("accent1", "4472C4".to_string())];
    let (slotted, count) = r.theme_slots(&shape, &slots).expect("slots");
    assert_eq!(count, 1);
    assert!(format!("{:?}", slotted.props).contains("schemeClr"));
    let named = Node::new("Shape").prop(
        "nvSpPr",
        object([(
            "cNvPr",
            object([("id", n(2.0)), ("name", "Rectangle 4".into())]),
        )]),
    );
    let dropped = r
        .drop_name(&named, &["Rectangle *".to_string()])
        .expect("drops");
    assert_eq!(
        dropped.props["nvSpPr"],
        object([("cNvPr", object([("id", n(2.0))]))])
    );
    assert!(r.drop_name(&named, &["Oval *".to_string()]).is_none());
}

#[test]
fn a_text_box_over_an_empty_card_merges_into_it() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let frame = object([(
        "xfrm",
        object([
            ("off", object([("x", n(0.0)), ("y", n(0.0))])),
            ("ext", object([("cx", n(10.0)), ("cy", n(10.0))])),
        ]),
    )]);
    let card = Node::new("Shape").keyed("card").prop("spPr", frame.clone());
    let mut label = text_box("label", vec![run("x", object([]))]).prop("spPr", frame.clone());
    label.props.insert(
        "nvSpPr".into(),
        object([("cNvSpPr", object([("txBox", Prop::Bool(true))]))]),
    );
    let (merged, count) = r
        .merge_cards(&[Child::from(card.clone()), Child::from(label.clone())])
        .expect("merges");
    assert_eq!(count, 1);
    let [Child::Node(one)] = merged.as_slice() else {
        panic!("{merged:?}")
    };
    assert_eq!(one.key.as_deref(), Some("card"));
    assert!(one.props.contains_key("txBody"));
    // A text box elsewhere stays.
    let mut moved = label.clone();
    moved
        .props
        .insert("spPr".into(), object([("xfrm", object([]))]));
    assert!(
        r.merge_cards(&[Child::from(card), Child::from(moved)])
            .is_none()
    );
}

#[test]
fn r6_writes_a_placeholders_level_only_paragraphs_as_items() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let p = |level: Option<f64>, text: &str| {
        let mut p = Node::new("P").child(text);
        if let Some(l) = level {
            p = p.prop("level", n(l));
        }
        p
    };
    let call = Node::new("Placeholder")
        .prop("type", "body".into())
        .child(p(None, "a"))
        .child(p(Some(1.0), "b"))
        .child(p(Some(2.0), "c"))
        .child(p(None, "d"));
    let out = r.placeholder_items(&call).expect("lists");
    assert!(out.children.is_empty());
    assert_eq!(
        out.props["items"],
        Prop::List(vec![
            object([
                (
                    "items",
                    Prop::List(vec![object([
                        ("items", Prop::List(vec!["c".into()])),
                        ("text", "b".into()),
                    ])])
                ),
                ("text", "a".into()),
            ]),
            "d".into(),
        ])
    );
    // The expansion gives the paragraphs back.
    let back = r.expand(&out).expect("expands");
    let again = r.expand(&call).expect("expands");
    assert_eq!(r.normalized(&back), r.normalized(&again));
    // A paragraph with another prop, or a level that skips one, stays.
    let bold = call
        .clone()
        .child(Node::new("P").prop("align", "center".into()).child("e"));
    assert!(r.placeholder_items(&bold).is_none());
    let skip = Node::new("Placeholder")
        .child(p(None, "a"))
        .child(p(Some(2.0), "b"));
    assert!(r.placeholder_items(&skip).is_none());
}

#[test]
fn r9_reads_an_animate_timing_back_as_its_effects() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let call = Node::new("Animate")
        .child(Node::new("Fade").prop("target", "title".into()))
        .child(
            Node::new("FlyIn")
                .prop("target", "box".into())
                .prop("from", "left".into())
                .prop("start", "withPrevious".into()),
        )
        .child(
            Node::new("Wipe")
                .prop("target", "box".into())
                .prop("start", "afterPrevious".into())
                .prop("duration", n(1.0))
                .prop("delay", n(0.25)),
        );
    let timing = r.expand(&call).expect("expands");
    // As the import prints it: every field that may repeat as a list.
    fn listed(value: &Prop, key: &str) -> Prop {
        match value {
            Prop::Object(o) => {
                let inner =
                    Prop::Object(o.iter().map(|(k, v)| (k.clone(), listed(v, k))).collect());
                if ["par", "seq", "cond"].contains(&key) {
                    Prop::List(vec![inner])
                } else {
                    inner
                }
            }
            Prop::List(items) => Prop::List(items.iter().map(|i| listed(i, "")).collect()),
            other => other.clone(),
        }
    }
    let printed = listed(&Prop::Object(timing.props.clone()), "");
    let back = r.raise_timing(&printed, &[], None).expect("reads");
    assert_eq!(r.expand(&back).expect("expands"), timing);
    // A preset Animate does not play is no candidate.
    fn renumber(value: &mut Prop, from: f64, to: f64) {
        match value {
            Prop::Object(o) => {
                for (k, v) in o.iter_mut() {
                    if k == "presetId" && *v == Prop::Number(from) {
                        *v = Prop::Number(to);
                    }
                    renumber(v, from, to);
                }
            }
            Prop::List(items) => items.iter_mut().for_each(|i| renumber(i, from, to)),
            _ => {}
        }
    }
    // An effect no preset writes is read as a `Kept` row holding its time node, the others
    // stay presets, and the slide writes the same timing with the call as with the timing.
    let mut other = printed.clone();
    renumber(&mut other, 22.0, 99.0);
    assert_ne!(other, printed);
    let back = r
        .raise_timing(&other, &[], None)
        .expect("reads the unknown effect as kept");
    let rows: Vec<&str> = back
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(n.component.as_str()),
            Child::Text(_) => None,
        })
        .collect();
    assert_eq!(rows.iter().filter(|c| **c == "Kept").count(), 1, "{rows:?}");
    assert_eq!(rows.len(), 3, "{rows:?}");
    let entries = vec![
        Child::from(card("title", [0, 0, 1_000_000, 500_000])),
        Child::from(card("box", [0, 600_000, 1_000_000, 500_000])),
    ];
    let as_timing = |props: &Prop| {
        let mut raw = Node::new(r.component_name("p:CT_SlideTiming"));
        let Prop::Object(o) = props else {
            panic!("a timing is an object");
        };
        raw.props = o.clone();
        Child::from(raw)
    };
    let none = BTreeMap::new();
    let written = r.slide_timing_xml(&entries, &Child::from(back), &none, None);
    assert!(written.is_ok(), "{written:?}");
    assert_eq!(
        written,
        r.slide_timing_xml(&entries, &as_timing(&other), &none, None)
    );
    // An effect that points at another time node by number keeps the timing as it is.
    fn point(value: &mut Prop) -> bool {
        match value {
            Prop::Object(o) => {
                if o.get("presetId") == Some(&Prop::Number(99.0)) {
                    o.insert(
                        "stCondLst".into(),
                        object([(
                            "cond",
                            object([
                                ("delay", Prop::Number(0.0)),
                                ("tn", object([("val", Prop::Number(3.0))])),
                            ]),
                        )]),
                    );
                    return true;
                }
                o.values_mut().any(point)
            }
            Prop::List(items) => items.iter_mut().any(point),
            _ => false,
        }
    }
    let mut pointing = other.clone();
    assert!(point(&mut pointing));
    assert!(r.raise_timing(&pointing, &[], None).is_none());
}

/// A rectangle keyed `key` at `frame` (x, y, width, height, in EMU).
fn card(key: &str, frame: [i64; 4]) -> Node {
    let [x, y, w, h] = frame.map(|v| Prop::String(units::length(v)));
    Node::new("Shape")
        .keyed(key)
        .prop("geometry", "rect".into())
        .prop(
            "frame",
            object([("x", x), ("y", y), ("width", w), ("height", h)]),
        )
}

fn slide(children: Vec<Node>) -> Node {
    let mut s = Node::new("Slide").keyed("s");
    s.children = children.into_iter().map(Child::from).collect();
    s
}

fn no_library(_: &str) -> Option<&'static str> {
    None
}

fn boxed(placed: &Placed) -> &Node {
    let part = placed.part.as_ref().expect("a box is proposed");
    let Child::Node(b) = &part.children[0] else {
        panic!("the part starts with its box")
    };
    b
}

fn text(p: &Node, k: &str) -> String {
    match p.props.get(k) {
        Some(Prop::String(s)) => s.clone(),
        other => panic!("{k}: {other:?}"),
    }
}

const CM: i64 = 360_000;

/// Three equal cards in a row at one gap: a same-track grid first, then a line of growing
/// cards, then a line of stated sizes; nothing once all three are refused.
#[test]
fn r13_offers_a_runs_forms_in_their_order() {
    let row = slide(vec![
        card("a", [CM, 2 * CM, 4 * CM, 3 * CM]),
        card("b", [6 * CM, 2 * CM, 4 * CM, 3 * CM]),
        card("c", [11 * CM, 2 * CM, 4 * CM, 3 * CM]),
    ]);
    let skip = BTreeSet::new();
    let place = |refused: usize| {
        place_boxes(
            &row,
            &skip,
            &BTreeMap::from([("a".to_string(), refused)]),
            &no_library,
        )
    };
    let grid = place(0);
    let b = boxed(&grid);
    assert_eq!(text(b, "display"), "grid");
    assert_eq!(text(b, "gridTemplateColumns"), "repeat(3, 1fr)");
    assert_eq!(text(b, "gap"), "1cm");
    assert_eq!(text(b, "inset"), "2cm auto auto 1cm");
    assert_eq!(
        (text(b, "width"), text(b, "height")),
        ("14cm".into(), "3cm".into())
    );
    assert_eq!(b.children.len(), 3);
    assert_eq!(
        grid.boxes["box-a"],
        Proposed {
            members: vec!["a".into(), "b".into(), "c".into()],
            run: "a".into(),
            form: 0,
            forms: 3,
        }
    );
    let grown = place(1);
    let Child::Node(first) = &boxed(&grown).children[0] else {
        panic!()
    };
    assert_eq!(first.props.get("flexGrow"), Some(&n(1.0)));
    assert!(!first.props.contains_key("frame") && !first.props.contains_key("width"));
    let stated = place(2);
    let b = boxed(&stated);
    assert!(!b.props.contains_key("display"));
    let Child::Node(first) = &b.children[0] else {
        panic!()
    };
    assert_eq!(
        (text(first, "width"), text(first, "height")),
        ("4cm".into(), "3cm".into())
    );
    assert!(place(3).part.is_none());
}

/// A column takes `flexDirection="column"`; cards of different sizes take stated sizes only.
#[test]
fn r13_places_a_column_of_different_cards_by_their_sizes() {
    let column = slide(vec![
        card("a", [CM, CM, 4 * CM, 2 * CM]),
        card("b", [CM, 4 * CM, 6 * CM, CM]),
    ]);
    let placed = place_boxes(&column, &BTreeSet::new(), &BTreeMap::new(), &no_library);
    let b = boxed(&placed);
    assert_eq!(text(b, "flexDirection"), "column");
    assert_eq!(text(b, "gap"), "1cm");
    assert_eq!(placed.boxes["box-a"].forms, 1);
}

/// What breaks a run: an unequal gap, a turned frame, measured text, a member P2 split at.
#[test]
fn r13_runs_only_siblings_on_one_line_at_one_gap() {
    let uneven = slide(vec![
        card("a", [CM, CM, CM, CM]),
        card("b", [3 * CM, CM, CM, CM]),
        card("c", [6 * CM, CM, CM, CM]),
    ]);
    let placed = place_boxes(&uneven, &BTreeSet::new(), &BTreeMap::new(), &no_library);
    assert_eq!(placed.boxes["box-a"].members, ["a", "b"]);
    let mut turned = card("b", [3 * CM, CM, CM, CM]);
    if let Some(Prop::Object(f)) = turned.props.get_mut("frame") {
        f.insert("rotation".into(), "90deg".into());
    }
    let row = slide(vec![card("a", [CM, CM, CM, CM]), turned]);
    assert!(
        place_boxes(&row, &BTreeSet::new(), &BTreeMap::new(), &no_library)
            .part
            .is_none()
    );
    let fitted =
        card("b", [3 * CM, CM, CM, CM]).prop("body", object([("spAutoFit", Prop::Bool(true))]));
    let row = slide(vec![card("a", [CM, CM, CM, CM]), fitted]);
    assert!(
        place_boxes(&row, &BTreeSet::new(), &BTreeMap::new(), &no_library)
            .part
            .is_none()
    );
    let three = slide(vec![
        card("a", [CM, CM, CM, CM]),
        card("b", [3 * CM, CM, CM, CM]),
        card("c", [5 * CM, CM, CM, CM]),
        card("d", [7 * CM, CM, CM, CM]),
    ]);
    let split = place_boxes(
        &three,
        &BTreeSet::from(["b".to_string()]),
        &BTreeMap::new(),
        &no_library,
    );
    assert_eq!(split.boxes.len(), 1);
    assert_eq!(split.boxes["box-c"].members, ["c", "d"]);
}

/// Rows of equal cards sharing their columns at one row gap are one grid; once the grid is
/// refused each row is tried alone.
#[test]
fn r13_joins_aligned_rows_into_a_grid() {
    let grid = slide(vec![
        card("a", [CM, CM, 2 * CM, CM]),
        card("b", [4 * CM, CM, 2 * CM, CM]),
        card("c", [CM, 3 * CM, 2 * CM, CM]),
        card("d", [4 * CM, 3 * CM, 2 * CM, CM]),
    ]);
    let placed = place_boxes(&grid, &BTreeSet::new(), &BTreeMap::new(), &no_library);
    let b = boxed(&placed);
    assert_eq!(text(b, "gridTemplateRows"), "repeat(2, 1fr)");
    assert_eq!(text(b, "gap"), "1cm");
    assert_eq!(b.children.len(), 4);
    let rows = place_boxes(
        &grid,
        &BTreeSet::new(),
        &BTreeMap::from([("a".to_string(), 1)]),
        &no_library,
    );
    assert_eq!(rows.boxes.len(), 2);
    assert_eq!(rows.boxes["box-c"].members, ["c", "d"]);
}

/// A group with nothing but a frame around its children becomes `Box group`, each child at
/// its offset in it; a named group stays a group.
#[test]
fn r13_writes_a_plain_group_as_a_box_group() {
    let mut group = Node::new("Group").keyed("g").prop(
        "frame",
        object([
            ("x", "1cm".into()),
            ("y", "1cm".into()),
            ("width", "5cm".into()),
            ("height", "2cm".into()),
        ]),
    );
    *group.children = vec![
        Child::from(card("a", [CM, CM, 2 * CM, 2 * CM])),
        Child::from(card("b", [4 * CM, 2 * CM, 2 * CM, CM])),
    ];
    let placed = place_boxes(
        &slide(vec![group.clone()]),
        &BTreeSet::new(),
        &BTreeMap::new(),
        &no_library,
    );
    let b = boxed(&placed);
    assert_eq!(b.props.get("group"), Some(&Prop::Bool(true)));
    let Child::Node(second) = &b.children[1] else {
        panic!()
    };
    assert_eq!(text(second, "inset"), "1cm auto auto 3cm");
    assert_eq!(placed.boxes["box-g"].members, ["a", "b", "g"]);
    let named = group.prop("name", "Group 3".into());
    assert!(
        place_boxes(
            &slide(vec![named]),
            &BTreeSet::new(),
            &BTreeMap::new(),
            &no_library
        )
        .part
        .is_none()
    );
}

/// The canonical form: a list of one item in a field that may repeat is the item, a
/// repeated choice's list in the order the writer writes variant props is those props, one
/// out of that order stays a list, and a nested element's conveniences are resolved.
#[test]
fn canonical_props_take_one_form_of_what_writes_the_same() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let axis = |id: f64| object([("axId", object([("val", n(id))]))]);
    let mut plot = BTreeMap::from([
        (
            "choice2".to_string(),
            Prop::List(vec![
                object([("catAx", axis(1.0))]),
                object([("valAx", axis(2.0))]),
            ]),
        ),
        (
            "barChart".to_string(),
            Prop::List(vec![object([(
                "ser",
                Prop::List(vec![object([(
                    "spPr",
                    object([("fill", object([("scheme", "accent1".into())]))]),
                )])]),
            )])]),
        ),
    ]);
    r.canonical_props("c:CT_PlotArea", &mut plot);
    assert_eq!(plot.get("catAx"), Some(&axis(1.0)));
    assert_eq!(plot.get("valAx"), Some(&axis(2.0)));
    assert!(!plot.contains_key("choice2"));
    assert_eq!(
        plot.get("barChart"),
        Some(&object([(
            "ser",
            object([(
                "spPr",
                object([(
                    "solidFill",
                    object([("schemeClr", object([("val", "accent1".into())]))])
                )])
            )])
        )]))
    );
    let mut reversed = BTreeMap::from([(
        "choice2".to_string(),
        Prop::List(vec![
            object([("valAx", axis(2.0))]),
            object([("catAx", axis(1.0))]),
        ]),
    )]);
    let before = reversed.clone();
    r.canonical_props("c:CT_PlotArea", &mut reversed);
    assert_eq!(reversed, before);
}

/// A shape that takes its measured text body from a shared constant is no box target, as
/// one that states it is not: the spread evaluates to the constant's props.
#[test]
fn a_spread_constant_that_measures_text_keeps_the_shape_out_of_a_box() {
    let frame = object([
        ("x", "1pt".into()),
        ("y", "1pt".into()),
        ("width", "10pt".into()),
        ("height", "10pt".into()),
    ]);
    let body = object([("normAutofit", Prop::Bool(true))]);
    let stated = Node::new("Shape")
        .prop("frame", frame.clone())
        .prop("body", body.clone());
    let spread = Node::new("Shape")
        .prop("frame", frame)
        .prop(SPREAD, Prop::List(vec!["fitted".into()]));
    let styles = Styles::from([(
        "fitted".to_string(),
        BTreeMap::from([("body".to_string(), body)]),
    )]);
    assert!(!box_target(&stated));
    assert!(!box_target_with(&spread, &styles));
    assert!(box_target_with(&spread, &Styles::new()));
}

/// The spell-check fold takes the state out of a text body's runs and joins the runs that
/// then state the same properties; runs in two languages stay two.
#[test]
fn the_spell_check_fold_joins_runs_that_state_the_same_properties() {
    let run = |t: &str, rpr: Prop| object([("rPr", rpr), ("t", t.into())]);
    let en = |extra: (&str, Prop)| object([("lang", "en-US".into()), extra]);
    let shape = Node::new("Shape").prop(
        "txBody",
        object([(
            "p",
            Prop::List(vec![object([(
                "r",
                Prop::List(vec![
                    run("a ", en(("dirty", Prop::Bool(false)))),
                    run("b", en(("err", Prop::Bool(true)))),
                    run("c", object([("lang", "de-DE".into())])),
                ]),
            )])]),
        )]),
    );
    let out = Registry::new(&PRESENTATION_COMPONENTS)
        .drop_spell_check(&shape)
        .expect("a candidate");
    let lang = |l: &str| object([("lang", l.into())]);
    assert_eq!(
        out.props.get("txBody"),
        Some(&object([(
            "p",
            Prop::List(vec![object([(
                "r",
                Prop::List(vec![run("a b", lang("en-US")), run("c", lang("de-DE"))]),
            )])]),
        )]))
    );
}
