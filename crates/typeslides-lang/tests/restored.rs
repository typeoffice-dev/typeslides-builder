//! What puts an element or a slide back as another build of the deck had it
//! (`docs/design/deck-inputs.md`, 「되돌리기와 되살리기」): each value alone and the whole
//! element at once, written as that build wrote it wherever the names it reads still mean the
//! same; an element that is gone, in the place it had; a slide with what it read, and one that is
//! gone, where the slide list had it.

use std::path::Path;

use typecore_doc::{Built, Files, ValueOrigin};
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{DeckDiff, ENTRY, SlideDiff, SourceEdit, read_folder};
use typeslides_lang::{
    BuildSources, ElementChanges, Revival, ValueChange, built, deck_diff_of, element_changes,
    revival, run, slide_restore, slide_revival,
};

use crate::common::applied;

const PLAN: &str = "slides/plan.tsx";
const STYLES: &str = "styles.ts";
const LOGO: &str = "img/logo.png";

const SLIDE: &str = r##"import { Box, Group, P, Picture, R, Shape, Slide, TextBox, Title } from "@typeslides/components";
import { brand } from "../styles";

const CARDS = [
  { key: "one", label: "가", x: "1cm" },
  { key: "two", label: "나", x: "6cm" },
];

export default function Plan() {
  return (
    <Slide layout="title-content" key="plan">
      <Title key="title">계획</Title>
      <Shape key="box" geometry="rect" fill="#1F4E79" frame={{ x: "1cm", y: "4cm", width: "4cm", height: "2cm" }} />
      <Shape key="toned" geometry="rect" fill={brand.tone} frame={{ x: "6cm", y: "4cm", width: "4cm", height: "2cm" }} />
      <Shape
        key="shaded"
        geometry="rect"
        fill={{ scheme: "accent1", lumMod: 75 }}
        frame={{ x: "11cm", y: "4cm", width: "4cm", height: "2cm" }}
      />
      <TextBox key="note" fill={brand.tone} frame={{ x: "1cm", y: "7cm", width: "10cm", height: "4cm" }}>
        <P>매출 <R bold>12%</R> 증가</P>
        <P>신규 고객</P>
      </TextBox>
      {CARDS.map((card) => (
        <TextBox key={card.key} frame={{ x: card.x, y: "12cm", width: "4cm", height: "2cm" }}>{card.label}</TextBox>
      ))}
      <Group key="pair" frame={{ x: "12cm", y: "7cm", width: "8cm", height: "4cm" }}>
        <Shape key="left" geometry="ellipse" fill="#112233" frame={{ x: "12cm", y: "7cm", width: "3cm", height: "3cm" }} />
        <Shape key="right" geometry="ellipse" fill="#445566" frame={{ x: "17cm", y: "7cm", width: "3cm", height: "3cm" }} />
      </Group>
      <Picture key="logo" src="img/logo.png" descr="로고" frame={{ x: "22cm", y: "4cm", width: "3cm", height: "3cm" }} />
      <Box key="row" position="absolute" inset="15cm auto auto 1cm" width="20cm" height="2cm" flexDirection="row" gap="1cm">
        <Shape key="first" geometry="rect" fill="#778899" width="3cm" height="2cm" />
        <Shape key="second" geometry="rect" fill="#99AABB" width="3cm" height="2cm" />
      </Box>
    </Slide>
  );
}
"##;

/// The deck one slide of which every test changes.
fn deck() -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    assert!(files.contains_key(LOGO));
    files.insert(PLAN.into(), SLIDE.into());
    files.insert(
        STYLES.into(),
        "export const brand = {\n  tone: \"#ED7D31\",\n};\n".into(),
    );
    files.insert(
        ENTRY.into(),
        r#"import { Presentation } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Plan from "./slides/plan";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Plan />
  </Presentation>
);
"#
        .into(),
    );
    files
}

fn text<'f>(files: &'f Files, file: &str) -> &'f str {
    str::from_utf8(&files[file]).expect("UTF-8")
}

fn edited(files: &Files, file: &str, from: &str, to: &str) -> Files {
    let mut out = files.clone();
    let source = text(files, file);
    assert_eq!(source.matches(from).count(), 1, "{from:?} in {file}");
    out.insert(file.into(), source.replacen(from, to, 1).into());
    out
}

/// A deck built, with what it was built from.
struct Deck {
    files: Files,
    built: Built,
    tree: Node,
}

impl Deck {
    fn new(files: Files) -> Deck {
        let (built, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
        Deck { files, built, tree }
    }

    fn sources(&self) -> BuildSources<'_> {
        BuildSources {
            files: &self.files,
            built: &self.built,
            tree: &self.tree,
        }
    }

    /// The node keyed `key`.
    fn keyed(&self, key: &str) -> &Node {
        fn find<'n>(node: &'n Node, key: &str) -> Option<&'n Node> {
            if node.key.as_deref() == Some(key) {
                return Some(node);
            }
            node.children.iter().find_map(|child| match child {
                Child::Node(node) => find(node, key),
                Child::Text(_) => None,
            })
        }
        find(&self.tree, key).unwrap_or_else(|| panic!("no node is keyed {key}"))
    }

    fn prop(&self, key: &str, name: &str) -> Option<&Prop> {
        self.keyed(key).props.get(name)
    }

    /// This deck after `edits`.
    fn after(&self, edits: &[SourceEdit]) -> Deck {
        Deck::new(applied(&self.files, edits))
    }
}

/// Two builds of a deck: as a version had it, and as it is now.
struct Two {
    then: Deck,
    now: Deck,
}

impl Two {
    fn new(then: Files, now: Files) -> Two {
        Two {
            then: Deck::new(then),
            now: Deck::new(now),
        }
    }

    fn diff(&self) -> DeckDiff {
        deck_diff_of(&self.then.built, &self.now.sources())
    }

    fn slide(&self) -> SlideDiff {
        let mut diff = self.diff();
        assert_eq!(diff.slides.len(), 1, "{diff:#?}");
        diff.slides.remove(0)
    }

    /// What the element keyed `key` has otherwise.
    fn changes(&self, key: &str) -> ElementChanges {
        let element = self.now.keyed(key).path.to_string();
        element_changes(
            &self.now.sources(),
            &self.then.sources(),
            &self.slide(),
            &element,
        )
        .unwrap_or_else(|| panic!("{key} is not told changed"))
    }

    /// What brings back the element of the version keyed `key`.
    fn revival(&self, key: &str) -> Revival {
        let element = self.then.keyed(key).path.to_string();
        revival(&self.now.sources(), &self.then.sources(), "plan", &element)
            .unwrap_or_else(|e| panic!("{key} does not come back: {e}"))
    }
}

/// The one value a change tells.
fn one(changes: &ElementChanges) -> &ValueChange {
    let [value] = changes.values.as_slice() else {
        panic!("{changes:#?}")
    };
    value
}

fn string(text: &str) -> Option<Prop> {
    Some(Prop::String(text.into()))
}

/// Each change of one element comes back byte for byte, by the value alone and by the element.
#[test]
fn a_changed_value_is_written_as_the_other_build_wrote_it() {
    // The element, what the version wrote, what the deck has now, and the value's path.
    let cases: &[(&str, &str, &str, &[&str])] = &[
        ("box", "fill=\"#1F4E79\"", "fill=\"#000000\"", &["fill"]),
        // A value given another way than the version gave it.
        ("box", "fill=\"#1F4E79\"", "fill={brand.tone}", &["fill"]),
        (
            "toned",
            "key=\"toned\" geometry=\"rect\" fill={brand.tone}",
            "key=\"toned\" geometry=\"rect\" fill=\"#000000\"",
            &["fill"],
        ),
        // One the version did not have, and one the deck no longer has.
        (
            "box",
            "geometry=\"rect\" fill=\"#1F4E79\"",
            "geometry=\"rect\" fill=\"#1F4E79\" name=\"상자\"",
            &["name"],
        ),
        (
            "logo",
            "src=\"img/logo.png\" descr=\"로고\"",
            "src=\"img/logo.png\"",
            &["descr"],
        ),
        (
            "shaded",
            "        geometry=\"rect\"\n        fill={{ scheme: \"accent1\", lumMod: \"75%\" }}\n",
            "        geometry=\"rect\"\n",
            &["fill"],
        ),
        // A part of a value.
        (
            "shaded",
            "frame={{ x: \"11cm\", y",
            "frame={{ x: \"12cm\", y",
            &["frame", "x"],
        ),
        (
            "shaded",
            "scheme: \"accent1\", lumMod: \"75%\"",
            "scheme: \"accent1\"",
            &["fill", "lumMod"],
        ),
        (
            "shaded",
            "scheme: \"accent1\", lumMod: \"75%\"",
            "scheme: \"accent1\", lumMod: \"75%\", lumOff: \"10%\"",
            &["fill", "lumOff"],
        ),
        // Text, and all that stands between the tags where the same nodes are not there.
        ("note", ">12%<", ">15%<", &["children", "0"]),
        ("note", "        <P>신규 고객</P>\n", "", &["children"]),
        ("title", ">계획<", "><R bold>계획</R> 안<", &["children"]),
    ];
    for (key, then, now, path) in cases {
        let two = Two::new(deck(), edited(&deck(), PLAN, then, now));
        let changes = two.changes(key);
        let value = one(&changes);
        assert_eq!(value.path, *path, "{key}: {now}");
        assert_eq!(value.places, 1, "{key}: {now}");
        assert_eq!((changes.order.as_ref(), changes.derived), (None, false));
        for back in [&value.back, &changes.back] {
            let back = back.as_ref().unwrap_or_else(|| panic!("{key}: {now}"));
            assert!(back.files.is_empty());
            assert_eq!(back.edits.len(), 1, "{back:#?}");
            let after = applied(&two.now.files, &back.edits);
            assert_eq!(
                text(&after, PLAN),
                text(&two.then.files, PLAN),
                "{key}: {now}"
            );
        }
    }
}

#[test]
fn a_value_tells_what_it_was_and_what_it_is() {
    let two = Two::new(
        deck(),
        edited(&deck(), PLAN, "fill=\"#1F4E79\"", "fill=\"#000000\""),
    );
    let changes = two.changes("box");
    let value = one(&changes);
    assert_eq!(value.component, "Shape");
    assert_eq!(value.node, two.now.keyed("box").path.to_string());
    assert_eq!(
        (&value.then, &value.now),
        (&string("#1F4E79"), &string("#000000"))
    );
    assert!(matches!(value.origin, ValueOrigin::Literal { uses: 1, .. }));
    assert_eq!(value.within, None);

    // One of a run inside it tells the run's words.
    let two = Two::new(
        deck(),
        edited(&deck(), PLAN, "<R bold>12%</R>", "<R italic>12%</R>"),
    );
    let runs = two.changes("note").values;
    let told: Vec<(&str, Option<&str>)> = runs
        .iter()
        .map(|value| (value.path[0].as_str(), value.within.as_deref()))
        .collect();
    assert_eq!(told, [("bold", Some("12%")), ("italic", Some("12%"))]);
}

/// A prop changed in several of its entries is put back by one change of those entries, and what
/// else the element has otherwise stays.
#[test]
fn the_values_chosen_of_an_element_are_put_back_together() {
    let then = "fill={{ scheme: \"accent1\", lumMod: \"75%\" }}\n        frame={{ x: \"11cm\"";
    let now = "fill={{ scheme: \"accent2\", lumMod: \"50%\" }}\n        frame={{ x: \"12cm\"";
    let two = Two::new(deck(), edited(&deck(), PLAN, then, now));
    let changes = two.changes("shaded");
    let paths: Vec<Vec<String>> = changes.values.iter().map(|v| v.path.clone()).collect();
    assert_eq!(
        paths,
        [["fill", "lumMod"], ["fill", "scheme"], ["frame", "x"]]
    );
    for value in &changes.values {
        let name = &value.path[0];
        let (was, is) = (two.then.prop("shaded", name), two.now.prop("shaded", name));
        assert_eq!((value.prop.0.as_ref(), value.prop.1.as_ref()), (was, is));
    }

    let fill = changes
        .back_of(&two.now.files, |value| value.path[0] == "fill")
        .expect("both entries take their values");
    assert_eq!(fill.edits.len(), 1);
    let after = two.now.after(&fill.edits);
    assert_eq!(
        after.prop("shaded", "fill"),
        two.then.prop("shaded", "fill")
    );
    assert_eq!(
        after.prop("shaded", "frame"),
        two.now.prop("shaded", "frame")
    );
    assert_eq!(changes.back_of(&two.now.files, |_| false), None);
    assert_eq!(changes.back_of(&two.now.files, |_| true), changes.back);
}

#[test]
fn a_value_several_places_read_is_written_once_where_it_stands() {
    let two = Two::new(
        deck(),
        edited(&deck(), STYLES, "tone: \"#ED7D31\"", "tone: \"#00FF00\""),
    );
    for key in ["toned", "note"] {
        let changes = two.changes(key);
        let value = one(&changes);
        assert_eq!(value.places, 2, "{value:#?}");
        let back = changes.back.as_ref().expect("the literal takes the value");
        let after = applied(&two.now.files, &back.edits);
        assert_eq!(after, two.then.files, "{key}");
    }
}

#[test]
fn a_name_that_means_something_else_now_is_not_written_back() {
    // The version read the constant; the deck writes a color there and the constant is another.
    let mut now = edited(
        &deck(),
        PLAN,
        "key=\"toned\" geometry=\"rect\" fill={brand.tone}",
        "key=\"toned\" geometry=\"rect\" fill=\"#000000\"",
    );
    now = edited(&now, STYLES, "tone: \"#ED7D31\"", "tone: \"#00FF00\"");
    let two = Two::new(deck(), now);
    let back = two.changes("toned").back.expect("the value is written");
    let after = two.now.after(&back.edits);
    assert_eq!(after.prop("toned", "fill"), two.then.prop("toned", "fill"));
    assert_eq!(text(&after.files, STYLES), text(&two.now.files, STYLES));
    assert_eq!(after.prop("note", "fill"), two.now.prop("note", "fill"));
}

#[test]
fn a_text_a_list_gives_is_written_in_the_list() {
    let two = Two::new(
        deck(),
        edited(&deck(), PLAN, "label: \"가\"", "label: \"다\""),
    );
    let changes = two.changes("one");
    let value = one(&changes);
    assert_eq!((&value.then, &value.now), (&string("가"), &string("다")));
    let back = value.back.as_ref().expect("the literal takes the text");
    assert_eq!(applied(&two.now.files, &back.edits), two.then.files);
}

#[test]
fn several_values_of_an_element_come_back_as_one_change() {
    let mut now = edited(&deck(), PLAN, "fill=\"#1F4E79\"", "fill=\"#000000\"");
    now = edited(
        &now,
        PLAN,
        "frame={{ x: \"1cm\", y: \"4cm\", width: \"4cm\"",
        "frame={{ x: \"2cm\", y: \"4cm\", width: \"5cm\"",
    );
    let two = Two::new(deck(), now);
    let changes = two.changes("box");
    let paths: Vec<String> = changes.values.iter().map(|v| v.path.join(".")).collect();
    assert_eq!(paths, ["fill", "frame.width", "frame.x"]);
    // Each alone leaves the others.
    let color = changes.values[0].back.as_ref().expect("the color");
    let after = two.now.after(&color.edits);
    assert_eq!(after.prop("box", "fill"), two.then.prop("box", "fill"));
    assert_eq!(after.prop("box", "frame"), two.now.prop("box", "frame"));
    let whole = changes.back.as_ref().expect("all of them");
    assert_eq!(whole.edits.len(), 1);
    assert_eq!(applied(&two.now.files, &whole.edits), two.then.files);
}

#[test]
fn an_element_written_as_another_component_comes_back_with_its_import() {
    let mut now = edited(
        &deck(),
        PLAN,
        "<Picture key=\"logo\" src=\"img/logo.png\" descr=\"로고\" frame",
        "<Shape key=\"logo\" geometry=\"rect\" frame",
    );
    now = edited(&now, PLAN, "P, Picture, R", "P, R");
    now.remove(LOGO);
    let two = Two::new(deck(), now);
    let changes = two.changes("logo");
    let value = one(&changes);
    assert_eq!(
        (&value.then, &value.now),
        (&string("Picture"), &string("Shape"))
    );
    assert!(value.path.is_empty());
    let back = changes.back.as_ref().expect("the element is written again");
    let mut after = applied(&two.now.files, &back.edits);
    assert!(text(&after, PLAN).contains("descr=\"로고\""));
    after.insert(LOGO.into(), two.then.files[LOGO].clone());
    let again = Two::new(deck(), after);
    assert!(again.diff().slides.is_empty(), "{:#?}", again.diff());
}

#[test]
fn an_element_moved_among_the_others_goes_back_after_the_one_it_followed() {
    let slide = SLIDE;
    let line = slide
        .lines()
        .find(|line| line.contains("key=\"box\""))
        .expect("the box");
    let moved = slide.replacen(&format!("{line}\n"), "", 1).replacen(
        "      <Picture",
        &format!("{line}\n      <Picture"),
        1,
    );
    let mut now = deck();
    now.insert(
        PLAN.into(),
        moved
            .replacen("fill=\"#1F4E79\"", "fill=\"#000000\"", 1)
            .into(),
    );
    let two = Two::new(deck(), now);
    let changes = two.changes("box");
    let order = changes.order.as_ref().expect("it moved");
    assert_eq!((order.then, order.now), (1, 7));
    let back = order.back.as_ref().expect("its JSX is a child of its own");
    let after = applied(&two.now.files, &back.edits);
    assert_eq!(
        text(&after, PLAN),
        slide.replacen("fill=\"#1F4E79\"", "fill=\"#000000\"", 1)
    );
    // With the color it had.
    let back = changes.back.as_ref().expect("the value and the place");
    assert_eq!(applied(&two.now.files, &back.edits), two.then.files);
}

#[test]
fn a_value_the_sources_do_not_state_tells_where_it_comes_from() {
    let source = "import { data } from \"@typeslides/components\";\n";
    let mut then = deck();
    then.insert(
        PLAN.into(),
        format!(
            "{source}{}",
            SLIDE
                .replacen(
                    "<Title key=\"title\">계획</Title>",
                    "<Title key=\"title\">{figures.cell(\"A2\")}</Title>",
                    1
                )
                .replacen(
                    "const CARDS",
                    "const figures = data(\"data/plan.csv\");\nconst CARDS",
                    1
                )
                .replacen(
                    "x: \"6cm\", y: \"4cm\", width",
                    "x: \"6cm\", y: `${CARDS.length + 2}cm`, width",
                    1
                )
        )
        .into(),
    );
    then.insert("data/plan.csv".into(), "이름\n계획\n".into());
    let mut now = then.clone();
    now.insert("data/plan.csv".into(), "이름\n목표\n".into());
    now = edited(
        &now,
        PLAN,
        "  { key: \"two\", label: \"나\", x: \"6cm\" },\n",
        "  { key: \"two\", label: \"나\", x: \"6cm\" },\n  { key: \"three\", label: \"다\", x: \"11cm\" },\n",
    );
    let two = Two::new(then, now);
    let title = two.changes("title");
    let value = one(&title);
    assert!(
        matches!(value.origin, ValueOrigin::Data { .. }),
        "{value:#?}"
    );
    assert_eq!((&value.back, &title.back, value.places), (&None, &None, 0));
    let toned = two.changes("toned");
    let value = one(&toned);
    assert_eq!(value.path, ["frame", "y"]);
    assert_eq!(value.origin, ValueOrigin::Computed);
    assert_eq!((&value.back, &toned.back), (&None, &None));
}

#[test]
fn a_place_the_layout_gives_and_a_file_shown_are_told_as_such() {
    let mut now = edited(
        &deck(),
        PLAN,
        "<Shape key=\"first\" geometry=\"rect\" fill=\"#778899\" width=\"3cm\"",
        "<Shape key=\"first\" geometry=\"rect\" fill=\"#778899\" width=\"5cm\"",
    );
    // Another picture under the same name.
    now.insert(LOGO.into(), now["media/photo.png"].clone());
    let two = Two::new(deck(), now);
    let second = two.changes("second");
    let (then, now) = second.placed.expect("the wider one before it moved it");
    assert_eq!(now.x - then.x, 720_000);
    assert_eq!((now.w, now.h), (then.w, then.h));
    assert!(second.values.is_empty() && !second.derived && second.back.is_none());
    let logo = two.changes("logo");
    assert!(logo.values.is_empty() && logo.derived && logo.back.is_none());
}

/// An element that is gone comes back in its place, byte for byte.
#[test]
fn an_element_that_is_gone_comes_back_after_the_one_it_followed() {
    let line = |key: &str| {
        let line = SLIDE
            .lines()
            .find(|line| line.contains(&format!("key=\"{key}\"")));
        format!("{}\n", line.expect("the element's line"))
    };
    // The element, its place among the slide's elements and what it comes back into.
    for (key, place, parent) in [
        ("title", 0, "plan"),
        ("box", 1, "plan"),
        ("logo", 8, "plan"),
        ("left", 0, "pair"),
        ("right", 1, "pair"),
        ("second", 1, "row"),
    ] {
        let two = Two::new(deck(), edited(&deck(), PLAN, &line(key), ""));
        let revival = two.revival(key);
        assert_eq!(revival.place, Some(place), "{key}");
        assert_eq!(revival.parent, two.now.keyed(parent).path.to_string());
        assert_eq!(revival.element, two.then.keyed(key).path.to_string());
        assert!(revival.back.files.is_empty());
        let after = applied(&two.now.files, &revival.back.edits);
        assert_eq!(text(&after, PLAN), SLIDE, "{key}");
    }
}

#[test]
fn an_element_whose_neighbour_is_gone_too_comes_back_at_the_end() {
    let mut now = deck();
    let kept: String = SLIDE
        .split_inclusive('\n')
        .filter(|line| !line.contains("key=\"box\"") && !line.contains("key=\"toned\""))
        .collect();
    now.insert(PLAN.into(), kept.into());
    let two = Two::new(deck(), now);
    let revival = two.revival("toned");
    assert_eq!(revival.place, None);
    let after = two.now.after(&revival.back.edits);
    let slide = after.keyed("plan");
    let last = slide.children.iter().last().expect("the slide's elements");
    assert!(matches!(last, Child::Node(node) if node.key.as_deref() == Some("toned")));
    assert_eq!(after.prop("toned", "fill"), two.then.prop("toned", "fill"));
}

#[test]
fn a_group_gone_with_all_it_held_comes_back_whole_and_one_that_left_some_does_not() {
    let start = SLIDE.find("      <Group").expect("the group");
    let end = SLIDE.find("</Group>\n").expect("its end") + "</Group>\n".len();
    let mut gone = deck();
    gone.insert(
        PLAN.into(),
        format!("{}{}", &SLIDE[..start], &SLIDE[end..]).into(),
    );
    let two = Two::new(deck(), gone);
    let revival = two.revival("right");
    assert_eq!(revival.element, two.then.keyed("pair").path.to_string());
    assert_eq!(applied(&two.now.files, &revival.back.edits), two.then.files);

    // Taken apart, one of the two still there.
    let left = SLIDE
        .lines()
        .find(|line| line.contains("key=\"left\""))
        .expect("the left one")
        .trim();
    let mut apart = deck();
    apart.insert(
        PLAN.into(),
        format!("{}      {left}\n{}", &SLIDE[..start], &SLIDE[end..]).into(),
    );
    let two = Two::new(deck(), apart);
    let revival = two.revival("right");
    assert_eq!(revival.element, two.then.keyed("right").path.to_string());
    assert_eq!(revival.parent, two.now.keyed("plan").path.to_string());
    let after = two.now.after(&revival.back.edits);
    assert_eq!(after.prop("right", "fill"), two.then.prop("right", "fill"));
}

#[test]
fn what_comes_back_names_the_files_the_deck_no_longer_has() {
    let line = SLIDE
        .lines()
        .find(|line| line.contains("key=\"logo\""))
        .expect("the picture");
    let mut now = edited(&deck(), PLAN, &format!("{line}\n"), "");
    now.remove(LOGO);
    let two = Two::new(deck(), now);
    let revival = two.revival("logo");
    assert_eq!(revival.back.files.iter().collect::<Vec<_>>(), [LOGO]);
}

#[test]
fn an_element_of_a_list_comes_back_written_out() {
    let two = Two::new(
        deck(),
        edited(
            &deck(),
            PLAN,
            "  { key: \"two\", label: \"나\", x: \"6cm\" },\n",
            "",
        ),
    );
    // The expression that drew it draws the other one still.
    let revival = two.revival("two");
    let after = two.now.after(&revival.back.edits);
    assert_eq!(after.prop("two", "frame"), two.then.prop("two", "frame"));
    assert_eq!(after.keyed("two").component, "TextBox");
    let slide = after.keyed("plan");
    let keys: Vec<_> = slide
        .children
        .iter()
        .filter_map(|child| match child {
            Child::Node(node) => node.key.as_deref(),
            Child::Text(_) => None,
        })
        .collect();
    let at = |key: &str| keys.iter().position(|k| *k == key);
    assert_eq!(at("two"), at("one").map(|one| one + 1), "{keys:?}");
}

#[test]
fn an_element_the_deck_has_does_not_come_back() {
    let two = Two::new(
        deck(),
        edited(&deck(), PLAN, "fill=\"#1F4E79\"", "fill=\"#000000\""),
    );
    let (now, then) = (two.now.sources(), two.then.sources());
    let element = two.then.keyed("box").path.to_string();
    assert!(revival(&now, &then, "plan", &element).is_err());
    assert!(revival(&now, &then, "plan", "Presentation[0]/Slide[\"none\"]").is_err());
    assert!(revival(&now, &then, "none", &element).is_err());
}

#[test]
fn a_slide_comes_back_as_its_module_was_with_what_it_read() {
    let mut then = edited(
        &deck(),
        PLAN,
        "import { brand } from \"../styles\";",
        "import { brand } from \"../styles\";\nimport { gap } from \"../spacing\";",
    );
    then = edited(&then, PLAN, "gap=\"1cm\"", "gap={gap}");
    then.insert("spacing.ts".into(), "export const gap = \"2cm\";\n".into());
    let mut now = edited(&deck(), PLAN, ">계획<", ">목표<");
    now.remove(LOGO);
    now = edited(
        &now,
        PLAN,
        " src=\"img/logo.png\" descr",
        " src=\"img/corp.png\" descr",
    );
    now.insert("img/corp.png".into(), then[LOGO].clone());
    let two = Two::new(then, now);
    let back = slide_restore(&two.now.sources(), &two.then.sources(), "plan")
        .expect("both have the slide");
    assert_eq!(back.files.iter().collect::<Vec<_>>(), [LOGO, "spacing.ts"]);
    let after = applied(&two.now.files, &back.edits);
    assert_eq!(text(&after, PLAN), text(&two.then.files, PLAN));
}

#[test]
fn a_slide_among_others_of_its_module_leaves_them_alone() {
    let both = |first: &str, second: &str| {
        format!(
            r#"import {{ Slide, Title }} from "@typeslides/components";

export default function Both() {{
  return (
    <>
      <Slide layout="title-content" key="plan">
        <Title key="title">{first}</Title>
      </Slide>
      <Slide layout="title-content" key="goal">
        <Title key="title">{second}</Title>
      </Slide>
    </>
  );
}}
"#
        )
    };
    let with = |module: String| {
        let mut files = deck();
        files.insert(PLAN.into(), module.into());
        Deck::new(files)
    };
    let (then, now) = (with(both("계획", "목표")), with(both("새 계획", "새 목표")));
    let back = slide_restore(&now.sources(), &then.sources(), "plan").expect("its own element");
    let after = applied(&now.files, &back.edits);
    assert_eq!(text(&after, PLAN), both("계획", "새 목표"));
}

/// A deck of five slides, each in a module of its own, whose slide list imports `named` and draws
/// `first` and `second` in two sections.
fn listed(named: &[&str], first: &[&str], second: &[&str]) -> Files {
    let mut files = deck();
    files.remove(PLAN);
    for name in ALL {
        let module = format!(
            r#"import {{ Slide, Title }} from "@typeslides/components";

export default function {name}() {{
  return (
    <Slide layout="title-content" key="{key}">
      <Title key="title">{name}</Title>
    </Slide>
  );
}}
"#,
            key = name.to_lowercase()
        );
        files.insert(module_of(name), module.into());
    }
    let imports: String = named
        .iter()
        .map(|name| format!("import {name} from \"./slides/{}\";\n", name.to_lowercase()))
        .collect();
    let tags = |names: &[&str]| -> String {
        let tags = names.iter().map(|name| format!("      <{name} />\n"));
        tags.collect()
    };
    files.insert(
        ENTRY.into(),
        format!(
            r#"import {{ Presentation, Section }} from "@typeslides/components";
import {{ CorporateMaster }} from "./masters/corporate";
{imports}
export default (
  <Presentation slideSize={{{{ width: "33.867cm", height: "19.05cm" }}}}>
    <CorporateMaster />
    <Section name="가">
{first}    </Section>
    <Section name="나">
{second}    </Section>
  </Presentation>
);
"#,
            first = tags(first),
            second = tags(second),
        )
        .into(),
    );
    files
}

const ALL: [&str; 5] = ["One", "Two", "Three", "Four", "Five"];

fn module_of(name: &str) -> String {
    format!("slides/{}.tsx", name.to_lowercase())
}

#[test]
fn a_slide_that_is_gone_comes_back_where_it_stood() {
    let then = listed(&ALL, &["One", "Two", "Three"], &["Four", "Five"]);
    // After the slide before it, before the one after it where it was its section's first, and
    // in its own section where that has none left.
    for (slide, first, second) in [
        ("two", vec!["One", "Three"], vec!["Four", "Five"]),
        ("one", vec!["Two", "Three"], vec!["Four", "Five"]),
        ("four", vec!["One", "Two", "Three"], vec!["Five"]),
        ("five", vec!["One", "Two", "Three"], vec!["Four"]),
    ] {
        let two = Two::new(then.clone(), listed(&ALL, &first, &second));
        let back = slide_revival(&two.now.sources(), &two.then.sources(), slide)
            .unwrap_or_else(|e| panic!("{slide}: {e}"));
        assert!(back.files.is_empty(), "{slide}: {:?}", back.files);
        let after = applied(&two.now.files, &back.edits);
        assert_eq!(text(&after, ENTRY), text(&then, ENTRY), "{slide}");
    }
    let two = Two::new(then.clone(), listed(&ALL, &["One", "Two", "Three"], &[]));
    let back = slide_revival(&two.now.sources(), &two.then.sources(), "five").expect("comes back");
    let after = applied(&two.now.files, &back.edits);
    assert_eq!(
        text(&after, ENTRY),
        text(&listed(&ALL, &["One", "Two", "Three"], &["Five"]), ENTRY)
    );
}

#[test]
fn a_slide_comes_back_with_the_module_and_the_import_that_are_gone_too() {
    let then = listed(&ALL, &["One", "Two", "Three"], &["Four", "Five"]);
    let left = ["One", "Three", "Four", "Five"];
    let mut now = listed(&left, &["One", "Three"], &["Four", "Five"]);
    now.remove(&module_of("Two"));
    let two = Two::new(then.clone(), now);
    let back = slide_revival(&two.now.sources(), &two.then.sources(), "two").expect("comes back");
    assert_eq!(back.files.iter().collect::<Vec<_>>(), [&module_of("Two")]);
    let after = applied(&two.now.files, &back.edits);
    let imported = ["One", "Three", "Four", "Five", "Two"];
    assert_eq!(
        text(&after, ENTRY),
        text(
            &listed(&imported, &["One", "Two", "Three"], &["Four", "Five"]),
            ENTRY
        )
    );
}

#[test]
fn a_slide_the_deck_has_does_not_come_back() {
    let then = listed(&ALL, &["One", "Two"], &["Three"]);
    let two = Two::new(then.clone(), then);
    let revived = |slide| slide_revival(&two.now.sources(), &two.then.sources(), slide);
    assert!(revived("two").is_err());
    assert!(revived("four").is_err(), "neither deck draws it");
}

#[test]
fn an_element_comes_back_with_the_import_only_it_read() {
    let then = edited(
        &deck(),
        PLAN,
        "import { brand } from \"../styles\";",
        "import { brand } from \"../styles\";\nimport { edge } from \"../edges\";",
    );
    let mut then = edited(
        &then,
        PLAN,
        "key=\"box\" geometry=\"rect\"",
        "key=\"box\" geometry={edge}",
    );
    then.insert("edges.ts".into(), "export const edge = \"rect\";\n".into());
    let now = edited(
        &deck(),
        PLAN,
        "      <Shape key=\"box\" geometry=\"rect\" fill=\"#1F4E79\" frame={{ x: \"1cm\", y: \"4cm\", width: \"4cm\", height: \"2cm\" }} />\n",
        "",
    );
    let two = Two::new(then.clone(), now);
    let element = two.then.keyed("box").path.to_string();
    let Revival { back, .. } =
        revival(&two.now.sources(), &two.then.sources(), "plan", &element).expect("comes back");
    assert_eq!(back.files.iter().collect::<Vec<_>>(), ["edges.ts"]);
    let after = applied(&two.now.files, &back.edits);
    assert_eq!(text(&after, PLAN), text(&then, PLAN));
}
