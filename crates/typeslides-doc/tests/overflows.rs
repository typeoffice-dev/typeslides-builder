//! The overflowing texts of one slide, as a window marks them on it ([`slide_overflows`]).

use crate::common;
use crate::common::plan_deck::written;

use std::sync::Arc;

use typecore_doc::{Built, DocumentFaces, Files};
use typecore_font::AppFonts;
use typeslides_doc::{
    Code, ENTRY, EmuBox, InventoryCache, Overflow, Severity, build, review, slide_overflows,
};

const CM: i64 = 360_000;
/// The inset a text body keeps above and below its lines where it states none, 0.127 cm.
const INSET: i64 = 45_720;
const LONG: &str = "one two three four five six seven eight nine ten eleven twelve";

/// A shape 4 cm by 1 cm at 2 cm from the left and `y` cm from the top, holding `words`, with
/// `frame` and `body` written after the members its frame and its text body state.
fn boxed(key: &str, y: u32, words: &str, frame: &str, body: &str) -> String {
    format!(
        r#"      <Shape key="{key}" geometry="rect" frame={{{{ x: "2cm", y: "{y}cm", width: "4cm", height: "1cm"{frame} }}}} txBody={{{{ bodyPr: {{ wrap: "square"{body} }}, p: [{{ r: [{{ t: "{words}" }}] }}] }}}} />"#
    )
}

fn slide(key: &str, shapes: &[String]) -> String {
    format!(
        "    <Slide layout=\"title-content\" key=\"{key}\">\n{}\n    </Slide>",
        shapes.join("\n")
    )
}

/// What the overflowing texts of a slide are read with, kept from one reading to the next.
struct Reader {
    fonts: Arc<AppFonts>,
    faces: DocumentFaces,
    texts: InventoryCache,
}

impl Reader {
    fn new() -> Self {
        Reader {
            fonts: common::app_fonts(),
            faces: DocumentFaces::default(),
            texts: InventoryCache::default(),
        }
    }

    fn build(&self, files: &Files) -> Built {
        build(files, ENTRY, Some(&self.fonts)).unwrap_or_else(|e| panic!("{e}"))
    }

    fn read(&mut self, built: &Built, files: &Files, at: usize) -> Vec<Overflow> {
        slide_overflows(
            built,
            files,
            Some(&self.fonts),
            &mut self.faces,
            &mut self.texts,
            at,
        )
    }

    /// The overflowing texts of the first slide of `files`.
    fn first(&mut self, files: &Files) -> Vec<Overflow> {
        let built = self.build(files);
        self.read(&built, files, 0)
    }
}

#[test]
fn a_text_runs_past_the_edges_its_anchor_leaves_open() {
    let files = written(
        &slide(
            "a",
            &[
                boxed("top", 2, LONG, "", ""),
                boxed("fits", 5, "one", "", ""),
                boxed("middle", 8, LONG, "", r#", anchor: "ctr""#),
                boxed("bottom", 14, LONG, "", r#", anchor: "b""#),
            ],
        ),
        "{}",
    );
    let found = Reader::new().first(&files);
    let frames: Vec<EmuBox> = found.iter().map(|o| o.frame).collect();
    assert_eq!(
        frames,
        [2, 8, 14].map(|y| EmuBox {
            x: 2 * CM,
            y: y * CM,
            w: 4 * CM,
            h: CM,
        }),
        "the three that take more lines than they hold, in drawing order"
    );
    let past = found[0].past;
    assert!(past > 2 * INSET, "{past}");
    let sides: Vec<(i64, i64, i64)> = found.iter().map(|o| (o.past, o.above, o.below)).collect();
    assert_eq!(
        sides,
        [
            (past, 0, past - INSET),
            (past, past / 2 - INSET, past / 2 - INSET),
            (past, past - INSET, 0),
        ]
    );
    assert!(found.iter().all(|o| o.turn == 0.0));
}

#[test]
fn a_turned_text_keeps_its_frame_and_tells_its_turn() {
    let files = written(
        &slide(
            "a",
            &[
                boxed("still", 2, LONG, "", ""),
                boxed("turned", 2, LONG, ", rotation: 5400000", ""),
            ],
        ),
        "{}",
    );
    let found = Reader::new().first(&files);
    assert_eq!(found.len(), 2, "{found:?}");
    let still = Overflow {
        turn: 0.0,
        ..found[1]
    };
    assert_eq!(found[0], still, "the turn aside, the two are alike");
    assert_eq!(found[1].turn, 90.0);
}

#[test]
fn words_that_run_down_tell_no_edge_they_run_past() {
    let files = written(
        &slide("a", &[boxed("down", 2, LONG, "", r#", vert: "vert""#)]),
        "{}",
    );
    let found = Reader::new().first(&files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].above, found[0].below), (0, 0));
}

#[test]
fn a_reading_tells_what_the_review_finds_on_the_slide() {
    let files = written(
        &[
            slide(
                "a",
                &[boxed("a1", 2, LONG, "", ""), boxed("a2", 8, "one", "", "")],
            ),
            slide(
                "b",
                &[
                    boxed("b1", 2, LONG, "", r#", anchor: "ctr""#),
                    boxed("b2", 8, &LONG.repeat(2), "", ""),
                ],
            ),
        ]
        .join("\n"),
        "{}",
    );
    let mut reader = Reader::new();
    let built = reader.build(&files);
    let told: Vec<i64> = (0..2)
        .flat_map(|at| reader.read(&built, &files, at))
        .map(|o| o.past)
        .collect();
    let found: Vec<i64> = review(&built, &files, Some(&reader.fonts))
        .iter()
        .filter(|d| d.code == Code::LayoutOverflow)
        .map(|d| d.overflow.expect("how far the text runs past"))
        .collect();
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(told, found);
}

#[test]
fn a_finding_the_config_keeps_is_left_out() {
    let keep = |file: &str| {
        format!(
            r#"{{ "review": {{ "kept": [ {{ "code": "layout-overflow", "file": "{file}", "reason": "the source deck's box" }} ] }} }}"#
        )
    };
    let slides = slide("a", &[boxed("long", 2, LONG, "", "")]);
    let kept = written(&slides, &keep("deck.tsx"));
    assert_eq!(Reader::new().first(&kept), []);
    let built = build(&kept, ENTRY, None).unwrap();
    let severities: Vec<Severity> = review(&built, &kept, None)
        .iter()
        .filter(|d| d.code == Code::LayoutOverflow)
        .map(|d| d.severity)
        .collect();
    assert_eq!(severities, [Severity::Info], "the review tells it as kept");
    let other = written(&slides, &keep("slides/plan.tsx"));
    assert_eq!(Reader::new().first(&other).len(), 1);
}

#[test]
fn a_reading_measures_the_changed_text_of_its_slide_alone() {
    let deck = |words: &str, config: &str| {
        let slides: Vec<String> = (0..6)
            .map(|i| {
                let own = match i {
                    3 => words.to_string(),
                    _ => format!("{LONG} on slide {i}"),
                };
                slide(
                    &format!("s{i}"),
                    &[
                        boxed("a", 2, &own, "", ""),
                        boxed("b", 8, &format!("{i} fits"), "", ""),
                    ],
                )
            })
            .collect();
        written(&slides.join("\n"), config)
    };
    // A config that keeps findings has the review read the whole deck; a slide is read alone.
    for config in [
        "{}",
        r#"{ "review": { "kept": [ { "code": "layout-overlap", "file": "deck.tsx", "reason": "as drawn before" } ] } }"#,
    ] {
        let mut reader = Reader::new();
        let files = deck(LONG, config);
        let built = reader.build(&files);
        assert_eq!(reader.read(&built, &files, 3).len(), 1);
        assert_eq!(reader.texts.texts_measured(), 2, "the slide's two texts");
        reader.read(&built, &files, 3);
        assert_eq!(reader.texts.texts_measured(), 2, "nothing changed");
        let files = deck("one", config);
        let built = reader.build(&files);
        assert_eq!(reader.read(&built, &files, 3), []);
        assert_eq!(reader.texts.texts_measured(), 3, "the changed text alone");
        assert_eq!(reader.read(&built, &files, 4).len(), 1);
        assert_eq!(reader.texts.texts_measured(), 5, "another slide's texts");
    }
}
