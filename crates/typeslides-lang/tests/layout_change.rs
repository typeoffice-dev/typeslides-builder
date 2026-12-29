//! Changing a slide's layout (`docs/design/component-model.md`, 「슬라이드 레이아웃」): over
//! every pair of the example master's layouts, each placeholder's pair and the treatments of
//! the ones left without one are the fixture's; the three treatments write what they say,
//! and the changed deck builds.

use std::fmt::Write;
use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::Files;
use typecore_lang::ast::lower;
use typecore_registry::{Child, Node};
use typeslides_doc::{Code, ENTRY, build, evaluate, read_folder};
use typeslides_lang::{
    LayoutChangePlan, LayoutChoice, PlaceholderChange, Treatment, layout_change_edits,
    layout_change_plan,
};

use crate::common;
use common::applied;

/// The example master's layouts, each with a slide that fills every placeholder it has.
const SLIDES: &[(&str, &str)] = &[
    (
        "title",
        r#"<CenteredTitle>Cover</CenteredTitle>
      <Subtitle>Quarterly results</Subtitle>"#,
    ),
    (
        "obj",
        r#"<Title>Content</Title>
      <Placeholder key="body" type="body" idx={1}><P>First point</P><P>Second point</P></Placeholder>
      <DateTime key="date" />
      <Footer key="footer">Footer</Footer>
      <SlideNumber key="number" />"#,
    ),
    (
        "twoObj",
        r#"<Title>Two</Title>
      <Placeholder key="left" type="body" idx={1}><P>Left</P></Placeholder>
      <Placeholder key="right" type="body" idx={2}><P>Right</P></Placeholder>"#,
    ),
    (
        "secHead",
        r#"<Title>Section</Title>
      <Placeholder key="body" type="body" idx={1}><P>What follows</P></Placeholder>"#,
    ),
    ("titleOnly", r#"<Title>Only a title</Title>"#),
    ("blank", ""),
    (
        "picTx",
        r#"<Title>Picture</Title>
      <Picture key="picture" placeholder={{ type: "pic", idx: 1 }} src="_shared/media/sample.png" nvPicPr={{ cNvPr: { descr: "A sample" } }} />"#,
    ),
];

/// The deck of the example master with the slides of [`SLIDES`].
fn deck() -> Files {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
    let shared = read_folder(&package.join("catalog/examples/_shared")).expect("the master");
    let mut files: Files = shared
        .into_iter()
        .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
        .collect();
    let mut deck = String::from(
        "import { CenteredTitle, DateTime, Footer, P, Picture, Placeholder, Presentation, Slide, SlideNumber, Subtitle, Title } from \"@typeslides/components\";\nimport { ExampleMaster } from \"./_shared/master\";\n\nexport default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <ExampleMaster />\n",
    );
    for (layout, body) in SLIDES {
        writeln!(
            deck,
            "    <Slide layout=\"{layout}\" key=\"{layout}\">\n      {body}\n    </Slide>"
        )
        .unwrap();
    }
    deck.push_str("  </Presentation>\n);\n");
    files.insert(ENTRY.into(), deck.into_bytes());
    files
}

fn tree(files: &Files) -> Node {
    evaluate(files, ENTRY).expect("the deck evaluates").root
}

/// The element path of the slide keyed `key`.
fn slide_path(root: &Node, key: &str) -> String {
    fn find(node: &Node, key: &str) -> Option<String> {
        if node.component == "Slide" && node.key.as_deref() == Some(key) {
            return Some(node.path.to_string());
        }
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => find(n, key),
            Child::Text(_) => None,
        })
    }
    find(root, key).expect("the slide")
}

fn plan(files: &Files, slide: &str, layout: &str) -> LayoutChangePlan {
    let built = build(files, ENTRY, None).expect("the deck builds");
    let root = tree(files);
    layout_change_plan(&built, &root, &slide_path(&root, slide), layout).expect("the plan")
}

/// One line per placeholder: its stated type and idx, then its pair or its treatments.
fn described(plan: &LayoutChangePlan) -> String {
    let mut out = String::new();
    for c in &plan.placeholders {
        let at = c.element.rsplit('/').next().unwrap_or_default();
        let idx = c
            .placeholder
            .idx
            .map(|i| format!(" {i}"))
            .unwrap_or_default();
        write!(out, "  {at} {}{idx} -> ", c.placeholder.type_).unwrap();
        match &c.paired {
            Some(p) => {
                let idx = p.idx.map(|i| format!(" {i}")).unwrap_or_default();
                writeln!(out, "{}{idx}", p.type_).unwrap();
            }
            None => {
                let ts: Vec<String> = c
                    .treatments
                    .iter()
                    .map(|t| match t {
                        Treatment::Keep { frame } => format!(
                            "keep {}x{}+{}+{}",
                            frame.width, frame.height, frame.x, frame.y
                        ),
                        Treatment::Move { to } => match to.idx {
                            Some(i) => format!("move {} {i}", to.type_),
                            None => format!("move {}", to.type_),
                        },
                        Treatment::Notes { paragraphs } => format!("notes {}", paragraphs.len()),
                    })
                    .collect();
                writeln!(out, "unpaired: {}", ts.join(", ")).unwrap();
            }
        }
    }
    out
}

#[test]
fn every_pair_of_the_example_layouts_pairs_as_the_fixture_says() {
    let files = deck();
    let mut out = String::new();
    for (from, _) in SLIDES {
        for (to, _) in SLIDES.iter().filter(|(to, _)| to != from) {
            writeln!(out, "{from} -> {to}").unwrap();
            out.push_str(&described(&plan(&files, from, to)));
        }
    }
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/layout_change/pairs.txt");
    let expected = std::fs::read_to_string(&fixture).unwrap_or_default();
    assert!(
        out == expected,
        "the pairs differ from {}:\n{out}",
        fixture.display()
    );
}

/// `files` with the layout change of `slide` to `layout` applied with `choices`.
fn changed(files: &Files, slide: &str, layout: &str, choices: &[LayoutChoice]) -> Files {
    let plan = plan(files, slide, layout);
    let root = tree(files);
    let edits = layout_change_edits(&root, &plan, choices).expect("the edits");
    let edits = lower(&SLIDES_LANG, files, Some(&root), &edits).expect("the edits lower");
    applied(files, &edits)
}

fn entry(files: &Files) -> String {
    String::from_utf8(files[ENTRY].clone()).expect("UTF-8")
}

/// The diagnostics of `code` in the build of `files`.
fn count(files: &Files, code: Code) -> usize {
    build(files, ENTRY, None)
        .expect("the deck builds")
        .diagnostics
        .iter()
        .filter(|d| d.code == code)
        .count()
}

#[test]
fn a_placeholder_kept_by_default_writes_its_applied_position_as_its_frame() {
    let files = deck();
    // twoObj -> obj: the right body (idx 2) pairs with nothing on obj.
    let out = changed(&files, "twoObj", "obj", &[]);
    let text = entry(&out);
    assert!(
        text.contains("<Slide layout=\"obj\" key=\"twoObj\">"),
        "{text}"
    );
    assert!(
        text.contains(
            "<Placeholder frame={{ x: \"17.2cm\", y: \"4.45cm\", width: \"15.4cm\", height: \"12.6cm\" }} key=\"right\" type=\"body\" idx={2}>"
        ),
        "{text}"
    );
    // The model pairs the right body with obj's body by type; its frame keeps it in place.
    assert_eq!(count(&out, Code::PlaceholderUnpaired), 0);
}

#[test]
fn a_placeholder_whose_pair_is_taken_is_offered_no_move() {
    // twoObj -> secHead: the left body takes secHead's body, so the right body has nowhere
    // to move.
    let files = deck();
    let plan = plan(&files, "twoObj", "secHead");
    let right = plan
        .placeholders
        .iter()
        .find(|c| c.element.ends_with("Placeholder[\"right\"]"))
        .expect("the right body");
    assert!(right.paired.is_none());
    assert!(
        !right
            .treatments
            .iter()
            .any(|t| matches!(t, Treatment::Move { .. })),
        "{:?}",
        right.treatments
    );
}

#[test]
fn text_sent_to_the_notes_leaves_the_slide_for_its_notes() {
    // obj -> titleOnly: the body has no pair; its two paragraphs go to new notes.
    let files = deck();
    let plan = plan(&files, "obj", "titleOnly");
    let body = plan
        .placeholders
        .iter()
        .find(|c| c.element.ends_with("Placeholder[\"body\"]"))
        .expect("the body");
    assert_eq!(body.paired, None);
    let choice = LayoutChoice {
        element: body.element.clone(),
        treatment: Treatment::Notes {
            paragraphs: vec!["First point".into(), "Second point".into()],
        },
    };
    let out = changed(&files, "obj", "titleOnly", &[choice]);
    let text = entry(&out);
    assert!(!text.contains("<P>First point</P>"), "{text}");
    assert!(
        text.contains("<Notes><P>{\"First point\"}</P><P>{\"Second point\"}</P></Notes>"),
        "{text}"
    );
    assert!(text.contains(", Notes }"), "Notes is imported: {text}");
    build(&out, ENTRY, None).expect("the deck builds");
}

/// The move of the placeholder `element_end` names to the placeholder of `type_` in the plan.
fn move_to(plan: &LayoutChangePlan, element_end: &str, type_: &str) -> LayoutChoice {
    let change = plan
        .placeholders
        .iter()
        .find(|c| c.element.ends_with(element_end))
        .expect("the placeholder");
    let treatment = change
        .treatments
        .iter()
        .find(|t| matches!(t, Treatment::Move { to } if to.type_ == type_))
        .cloned()
        .unwrap_or_else(|| panic!("no move to {type_}: {:?}", change.treatments));
    LayoutChoice {
        element: change.element.clone(),
        treatment,
    }
}

#[test]
fn a_move_writes_the_new_type_and_idx() {
    // A subtitle on a title-only slide: the obj layout has no subtitle, and its body is free.
    let mut files = deck();
    let text = entry(&files).replacen(
        "<Title>Only a title</Title>",
        "<Title>Only a title</Title>\n      <Placeholder key=\"extra\" type=\"subTitle\" idx={4}><P>Extra</P></Placeholder>",
        1,
    );
    files.insert(ENTRY.into(), text.into_bytes());
    let plan = plan(&files, "titleOnly", "obj");
    let kept = count(
        &changed(&files, "titleOnly", "obj", &[]),
        Code::PlaceholderUnpaired,
    );
    let choice = move_to(&plan, "Placeholder[\"extra\"]", "body");
    let out = changed(&files, "titleOnly", "obj", &[choice]);
    let text = entry(&out);
    assert!(
        text.contains("<Placeholder key=\"extra\" type=\"body\" idx={1}><P>Extra</P>"),
        "{text}"
    );
    assert_eq!(count(&out, Code::PlaceholderUnpaired), kept - 1);
}

#[test]
fn a_title_moved_to_a_centred_title_is_written_as_one() {
    let files = deck();
    let plan = plan(&files, "obj", "title");
    let kept = count(
        &changed(&files, "obj", "title", &[]),
        Code::PlaceholderUnpaired,
    );
    let choice = move_to(&plan, "Title[0]", "ctrTitle");
    let out = changed(&files, "obj", "title", &[choice]);
    let text = entry(&out);
    assert!(
        text.contains("<CenteredTitle>Content</CenteredTitle>"),
        "{text}"
    );
    assert_eq!(count(&out, Code::PlaceholderUnpaired), kept - 1);
}

/// The deck with a sound on the slide `titleOnly`, which follows the layout `obj` there and fills a
/// placeholder of media that one lacks: `obj` holds any content, and `secHead` holds media.
fn sounding() -> Files {
    let mut files = deck();
    let mut write = |file: &str, pairs: &[(&str, &str)]| {
        let mut text = String::from_utf8(files[file].clone()).expect("UTF-8");
        for (from, to) in pairs {
            assert!(text.contains(from), "{file}: {from}");
            text = text.replacen(from, to, 1);
        }
        files.insert(file.into(), text.into_bytes());
    };
    write(
        "_shared/master.tsx",
        &[
            (
                "<Shape key=\"body\" placeholder={{ type: \"body\", idx: 1 }} />",
                "<Shape key=\"body\" placeholder={{ idx: 1 }} frame={left} />",
            ),
            (
                "<Shape key=\"body\" placeholder={{ type: \"body\", idx: 1 }}\n",
                "<Shape key=\"body\" placeholder={{ type: \"media\", idx: 2 }}\n",
            ),
        ],
    );
    write(
        ENTRY,
        &[
            ("SlideNumber, ", "SlideNumber, Sound, "),
            (
                "<Slide layout=\"titleOnly\" key=\"titleOnly\">",
                "<Slide layout=\"obj\" key=\"titleOnly\">\n      <Sound key=\"rain\" src=\"_shared/media/sample.wav\" icon=\"_shared/media/sample.png\" placeholder={{ type: \"media\", idx: 2 }} frame={{ x: \"20cm\", y: \"5cm\", width: \"2cm\", height: \"2cm\" }} />",
            ),
        ],
    );
    files
}

#[test]
fn a_sound_goes_to_a_placeholder_of_media_or_of_any_content_and_to_no_other() {
    let files = sounding();
    let sound = |layout: &str| {
        let plan = plan(&files, "titleOnly", layout);
        let named = "Sound[\"rain\"]";
        let of = |c: &PlaceholderChange| c.element.ends_with(named);
        let change = plan.placeholders.into_iter().find(of).expect("the sound");
        let moves = change.treatments.iter().filter_map(|t| match t {
            Treatment::Move { to } => Some(to.type_.clone()),
            _ => None,
        });
        (change.paired.map(|to| to.type_), moves.collect::<Vec<_>>())
    };
    assert_eq!(sound("secHead"), (Some("media".into()), Vec::new()));
    assert_eq!(sound("obj"), (None, vec!["obj".to_string()]));
    assert_eq!(sound("picTx"), (None, Vec::new()));

    // Its icon stands where it stood.
    let plan = plan(&files, "titleOnly", "obj");
    let choice = move_to(&plan, "Sound[\"rain\"]", "obj");
    let out = changed(&files, "titleOnly", "obj", &[choice]);
    let text = entry(&out);
    assert!(
        text.contains("placeholder={{ type: \"obj\", idx: 1 }} frame={{ x: \"20cm\", y: \"5cm\","),
        "{text}"
    );
}

#[test]
fn a_treatment_the_plan_does_not_offer_is_refused() {
    let files = deck();
    let plan = plan(&files, "twoObj", "obj");
    let root = tree(&files);
    let right = plan
        .placeholders
        .iter()
        .find(|c| c.paired.is_none())
        .expect("one unpaired");
    let choice = LayoutChoice {
        element: right.element.clone(),
        treatment: Treatment::Notes {
            paragraphs: vec!["Not this".into()],
        },
    };
    let err = layout_change_edits(&root, &plan, &[choice]).expect_err("refused");
    assert!(
        err.to_string().contains("offers no such treatment"),
        "{err}"
    );
}
