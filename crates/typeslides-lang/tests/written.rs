//! Which elements of a slide two builds have otherwise, as the JSX writes them, and what the slide
//! has otherwise beside them (`docs/design/deck-inputs.md`, 「되돌리기와 되살리기」).

use typecore_doc::Files;
use typecore_registry::Prop;
use typeslides_doc::SlideChange;
use typeslides_lang::{
    ElementChanges, ValueChange, WrittenChange, WrittenElement, slide_changes, written_changes,
};

use crate::common::applied;
use crate::common::two::{PLAN, SLIDE, Two, deck, edited, text};

const TILE: &str = r##"      <KpiTile key="kpi" design="basic" position="absolute" inset="15cm auto auto 24cm" width="6cm" label="매출" value="412억" />
"##;

/// The deck with `lines` before the end of its slide, whose components `names` are imported.
fn with(names: &str, lines: &str) -> Files {
    let slide = SLIDE
        .replacen("Title }", &format!("Title, {names} }}"), 1)
        .replacen("    </Slide>\n", &format!("{lines}    </Slide>\n"), 1);
    let mut files = deck();
    files.insert(PLAN.into(), slide.into());
    files
}

impl Two {
    fn written(&self) -> Vec<WrittenChange> {
        written_changes(&self.now.sources(), &self.then.sources(), &self.slide())
    }

    fn own(&self) -> Option<ElementChanges> {
        slide_changes(&self.now.sources(), &self.then.sources(), &self.slide())
    }
}

/// Each change with the last step of the element's path.
fn told(changes: &[WrittenChange]) -> Vec<(SlideChange, String)> {
    changes
        .iter()
        .map(|change| {
            let side = change.now.as_ref().or(change.then.as_ref());
            let path = side.and_then(|side| side.element.as_deref());
            let last = path.and_then(|path| path.rsplit('/').next());
            (change.change, last.unwrap_or_default().to_string())
        })
        .collect()
}

#[test]
fn an_element_is_told_once_however_many_shapes_it_is_drawn_as() {
    let then = with("KpiTile", TILE);
    // Another word of the tile, and one shape more of it.
    let worded = edited(&then, PLAN, "label=\"매출\"", "label=\"수익\"");
    let longer = edited(
        &then,
        PLAN,
        "value=\"412억\"",
        "value=\"412억\" delta=\"+18%\"",
    );
    for now in [worded, longer] {
        let two = Two::new(then.clone(), now);
        let changes = two.written();
        assert_eq!(
            told(&changes),
            [(SlideChange::Changed, "KpiTile[\"kpi\"]".to_string())]
        );
        let [change] = changes.as_slice() else {
            panic!("{changes:#?}")
        };
        for side in [&change.then, &change.now] {
            let WrittenElement {
                component, places, ..
            } = side.as_ref().expect("both have it");
            assert_eq!(component, "KpiTile");
            // Not one of them stands in another.
            for place in places {
                let inside = |other: &&Vec<usize>| *other != place && other.starts_with(place);
                assert_eq!(places.iter().find(inside), None, "{places:?}");
            }
            assert!(!places.is_empty());
        }
        // What the balloon of it reads is there too.
        let values = two.changes("kpi").values;
        assert_eq!(values.len(), 1, "{values:#?}");
    }
}

#[test]
fn what_a_new_or_a_gone_element_holds_is_told_with_it() {
    let group = r##"      <Group key="more" frame={{ x: "22cm", y: "8cm", width: "8cm", height: "4cm" }}>
        <Shape key="up" geometry="rect" fill="#112233" frame={{ x: "22cm", y: "8cm", width: "3cm", height: "3cm" }} />
        <Shape key="down" geometry="rect" fill="#112233" frame={{ x: "26cm", y: "8cm", width: "3cm", height: "3cm" }} />
      </Group>
"##;
    let mut now = deck();
    now.insert(
        PLAN.into(),
        SLIDE
            .replacen("    </Slide>\n", &format!("{group}    </Slide>\n"), 1)
            .into(),
    );
    let two = Two::new(deck(), now);
    assert_eq!(
        told(&two.written()),
        [(SlideChange::Added, "Group[\"more\"]".to_string())]
    );
    let two = Two::new(two.now.files.clone(), deck());
    assert_eq!(
        told(&two.written()),
        [(SlideChange::Removed, "Group[\"more\"]".to_string())]
    );
    let gone = &two.written()[0];
    assert!(gone.now.is_none() && gone.then.is_some());
}

/// A group is told for its own sake: for its frame written otherwise, and not for the one that
/// follows what it holds.
#[test]
fn a_group_is_not_told_for_what_it_holds() {
    let left = r##"<Shape key="left" geometry="ellipse" fill="#112233" frame={{ x: "12cm""##;
    let two = Two::new(
        deck(),
        edited(&deck(), PLAN, left, &left.replace("12cm", "10cm")),
    );
    assert_eq!(
        told(&two.written()),
        [(SlideChange::Changed, "Shape[\"left\"]".to_string())]
    );
    let frame = r##"<Group key="pair" frame={{ x: "12cm""##;
    let moved = edited(&deck(), PLAN, frame, &frame.replace("12cm", "11cm"));
    let told = told(&Two::new(deck(), moved).written());
    assert!(
        told.contains(&(SlideChange::Changed, "Group[\"pair\"]".to_string())),
        "{told:?}"
    );
}

#[test]
fn the_elements_come_in_the_order_drawn_and_the_gone_ones_last() {
    let shape = r##"      <Shape key="late" geometry="rect" fill="#112233" frame={{ x: "28cm", y: "4cm", width: "3cm", height: "3cm" }} />
"##;
    let logo = SLIDE
        .lines()
        .find(|line| line.contains("key=\"logo\""))
        .expect("the picture");
    let slide = SLIDE
        .replacen("fill=\"#1F4E79\"", "fill=\"#000000\"", 1)
        .replacen(&format!("{logo}\n"), "", 1)
        .replacen("    </Slide>\n", &format!("{shape}    </Slide>\n"), 1);
    let mut now = deck();
    now.insert(PLAN.into(), slide.into());
    assert_eq!(
        told(&Two::new(deck(), now).written()),
        [
            (SlideChange::Changed, "Shape[\"box\"]".to_string()),
            (SlideChange::Added, "Shape[\"late\"]".to_string()),
            (SlideChange::Removed, "Picture[\"logo\"]".to_string()),
        ]
    );
}

/// What each value is of: the last step of its node's path, and its own path.
fn of(values: &[ValueChange]) -> Vec<(String, String)> {
    let last = |node: &str| node.rsplit('/').next().unwrap_or_default().to_string();
    values
        .iter()
        .map(|value| (last(&value.node), value.path.join(".")))
        .collect()
}

#[test]
fn a_slide_tells_its_own_props_and_what_it_holds_beside_its_elements() {
    let two = Two::new(
        deck(),
        edited(&deck(), PLAN, "fill=\"#1F4E79\"", "fill=\"#000000\""),
    );
    assert_eq!(two.own(), None, "only an element differs");

    let notes = "      <Notes><P>먼저 매출을 말한다</P></Notes>\n";
    let mut now = with("Notes", notes);
    now = edited(
        &now,
        PLAN,
        "<Slide layout=\"title-content\" key=\"plan\">",
        "<Slide layout=\"title-content\" key=\"plan\" background=\"#EEF2F7\">",
    );
    now = edited(&now, PLAN, "gap=\"1cm\"", "gap=\"2cm\"");
    let two = Two::new(deck(), now);
    let own = two.own().expect("the slide differs");
    let told = of(&own.values);
    let of_the_slide = |path: &str| ("Slide[\"plan\"]".to_string(), path.to_string());
    assert!(told.contains(&of_the_slide("background")), "{told:?}");
    assert!(
        told.contains(&("Box[\"row\"]".to_string(), "gap".to_string())),
        "{told:?}"
    );
    assert_eq!(told.len(), 3, "{told:?}");
    let new = own
        .values
        .iter()
        .find(|value| value.component == "Notes")
        .expect("the notes are new");
    assert!(new.path.is_empty() && new.then.is_none(), "{new:#?}");
    assert_eq!(
        new.now,
        Some(Prop::String("먼저 매출을 말한다".to_string()))
    );
    // All of it goes back at once, but for the import nothing reads any more.
    let back = own.back.as_ref().expect("the sources state all of it");
    let after = applied(&two.now.files, &back.edits);
    assert_eq!(
        text(&after, PLAN).replacen(", Notes }", " }", 1),
        SLIDE,
        "what the slide holds goes out with its line"
    );
}

#[test]
fn what_a_slide_no_longer_holds_comes_back_with_its_words() {
    let then = with("Notes", "      <Notes><P>먼저 매출을 말한다</P></Notes>\n");
    let two = Two::new(then, deck());
    let own = two.own().expect("the notes are gone");
    let [gone] = own.values.as_slice() else {
        panic!("{:#?}", own.values)
    };
    assert_eq!((gone.component.as_str(), &gone.now), ("Notes", &None));
    let back = gone.back.as_ref().expect("its JSX is there");
    let after = applied(&two.now.files, &back.edits);
    assert!(
        Two::new(two.then.files.clone(), after)
            .diff()
            .slides
            .is_empty(),
        "the slide is as it was"
    );
}
