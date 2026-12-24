//! Drawings through a [`LayoutMemo`] kept across them are the drawings made without one: every
//! slide of the feature deck and the quarterly deck drawn twice through one memo, and a
//! composition typed key by key into the words of every text element of them, each key's
//! element drawn alone ([`render_composing`]) with and without the memo.

use crate::common;

use std::path::Path;

use typecore_doc::Files;
use typecore_font::{CjkPlatform, DrawingFonts, default_font_mapping};
use typecore_render::RenderError;
use typecore_text::LayoutMemo;
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_doc::{DeckModel, ENTRY, build, read_folder, text_resolver};
use typeslides_render::{
    Composed, Composing, RenderOptions, Rendered, SlideDrawing, TextFonts, draw_slide,
    render_composing,
};

/// The keys of a composition, one Hangul syllable pair and a Latin word after it.
const EVENTS: [&str; 8] = [
    "ㅎ",
    "하",
    "한",
    "한ㄱ",
    "한그",
    "한글",
    "한글 w",
    "한글 word",
];

fn folder(path: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("the deck reads")
}

/// Every slide of the deck in `files` drawn without a memo, and twice through one memo kept
/// across the slides; then, for every element of the slides that draws words, a composition
/// typed at the middle of its first paragraph, each key drawn both ways. The drawings, and
/// the fonts they record, must be the same; answers how many compositions were drawn and the
/// lines the memo took over.
fn holds(files: &Files) -> (usize, u64) {
    let fonts = common::app_fonts();
    let built = build(files, ENTRY, Some(&fonts)).expect("the deck builds");
    let deck_model = DeckModel::of(&built);
    let deck = &deck_model.deck;
    let resolver = text_resolver(deck, files, &fonts).expect("the chain builds");
    let mapping = default_font_mapping();
    let plain = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        text_geometry: true,
        edit_geometry: true,
        ..RenderOptions::default()
    };
    let memo = LayoutMemo::default();
    let remembering = RenderOptions {
        text_memo: Some(&memo),
        ..plain
    };
    let mut composed = 0;
    for index in 0..deck.slides.len() {
        let alone = drawn(draw_slide(deck, index, &plain));
        for round in 0..2 {
            let through = drawn(draw_slide(deck, index, &remembering));
            assert!(
                through == alone,
                "slide {index} drawn through the memo (round {round}) differs: {}",
                parted(through.as_ref(), alone.as_ref())
            );
        }
        let Some((rendered, _)) = &alone else {
            continue;
        };
        for placed in &rendered.text {
            let length = placed
                .boxes
                .iter()
                .filter(|b| b.paragraph == 0)
                .map(|b| b.offset + 1)
                .max()
                .unwrap_or(0);
            let at = TextPos::new(0, length / 2);
            for (text, refit) in EVENTS.iter().flat_map(|t| [(*t, false), (*t, true)]) {
                let edits = [Composed {
                    range: TextSpan { start: at, end: at },
                    text,
                }];
                // Refitting fits the words of a body that shrinks to fit again, as the build
                // fits a layout's items.
                let composing = Composing {
                    key: &placed.key,
                    cell: placed.cell,
                    edits: &edits,
                    refit,
                    crop: None,
                };
                let draw = |options: &RenderOptions<'_>| {
                    DrawingFonts::recording(|| {
                        render_composing(deck, index, &composing, options)
                            .map_err(|e| format!("{e:?}"))
                    })
                };
                let (a, a_fonts) = draw(&plain);
                let (b, b_fonts) = draw(&remembering);
                assert!(
                    a == b,
                    "slide {index}, {} {:?}: the composition {text:?} (refit {refit}) drawn through the memo differs",
                    placed.key,
                    placed.cell
                );
                assert_eq!(
                    a_fonts, b_fonts,
                    "slide {index}, {}: the fonts recorded",
                    placed.key
                );
                composed += 1;
            }
        }
    }
    (composed, memo.work().wrap.lines_reused)
}

/// What two drawings of a slide differ in.
fn parted(a: Option<&(Rendered, DrawingFonts)>, b: Option<&(Rendered, DrawingFonts)>) -> String {
    let (Some((a, af)), Some((b, bf))) = (a, b) else {
        return "one waits for a face".to_owned();
    };
    let mut out = Vec::new();
    if af != bf {
        out.push(format!("fonts {af:?} against {bf:?}"));
    }
    if a.list != b.list {
        let at = a
            .list
            .items
            .iter()
            .zip(&b.list.items)
            .position(|(x, y)| x != y);
        out.push(format!(
            "list ({} items against {}, first differing {at:?}; faces {:?} against {:?})",
            a.list.items.len(),
            b.list.items.len(),
            a.list.faces(),
            b.list.faces()
        ));
    }
    if a.faces != b.faces {
        out.push("faces".to_owned());
    }
    if a.text != b.text {
        out.push("text".to_owned());
    }
    if a.not_drawn != b.not_drawn || a.approximated != b.approximated {
        out.push(format!("notes {:?} against {:?}", a.not_drawn, b.not_drawn));
    }
    out.join("; ")
}

/// A drawing's picture and recorded fonts, `None` for a slide waiting for a face.
fn drawn(drawing: Result<SlideDrawing, RenderError>) -> Option<(Rendered, DrawingFonts)> {
    match drawing.expect("the slide draws") {
        SlideDrawing::Drawn { rendered, fonts } => Some((*rendered, fonts)),
        SlideDrawing::Waiting(_) => None,
    }
}

#[test]
fn the_feature_deck_draws_and_composes_through_a_memo_as_without_one() {
    let (composed, reused) = holds(&folder("../../testing/feature-deck/deck"));
    assert!(composed > 100, "{composed} compositions drawn");
    assert!(reused > 0, "the memo took lines over");
}

#[test]
fn the_quarterly_deck_draws_and_composes_through_a_memo_as_without_one() {
    let (composed, _) = holds(&folder("../../testing/decks/quarterly"));
    assert!(composed > 10, "{composed} compositions drawn");
}

/// A deck of one slide holding one text box keyed `words` whose paragraphs are `paragraphs`,
/// in a theme naming Liberation Sans, so Hangul is drawn in a face the theme does not name.
fn boxed(paragraphs: &[&str]) -> Files {
    let ps: String = paragraphs
        .iter()
        .map(|p| format!("        <P>{p}</P>\n"))
        .collect();
    let deck = format!(
        r#"import {{ Layout, Master, P, Presentation, Slide, TextBox, Theme }} from "@typeslides/components";

export default (
  <Presentation slideSize={{{{ width: "33.867cm", height: "19.05cm" }}}}>
    <Master id="plain">
      <Theme name="Words" themeElements={{{{
        clrScheme: {{
          name: "Words",
          dk1: {{ srgbClr: {{ val: "1A1A1A" }} }}, lt1: {{ srgbClr: {{ val: "FFFFFF" }} }},
          dk2: {{ srgbClr: {{ val: "1F4E79" }} }}, lt2: {{ srgbClr: {{ val: "EDEFF2" }} }},
          accent1: {{ srgbClr: {{ val: "1F4E79" }} }}, accent2: {{ srgbClr: {{ val: "ED7D31" }} }},
          accent3: {{ srgbClr: {{ val: "A5A5A5" }} }}, accent4: {{ srgbClr: {{ val: "FFC000" }} }},
          accent5: {{ srgbClr: {{ val: "5B9BD5" }} }}, accent6: {{ srgbClr: {{ val: "70AD47" }} }},
          hlink: {{ srgbClr: {{ val: "0563C1" }} }}, folHlink: {{ srgbClr: {{ val: "954F72" }} }},
        }},
        fontScheme: {{
          name: "Words",
          majorFont: {{ latin: {{ typeface: "Liberation Sans" }}, ea: {{ typeface: "" }}, cs: {{ typeface: "" }} }},
          minorFont: {{ latin: {{ typeface: "Liberation Sans" }}, ea: {{ typeface: "" }}, cs: {{ typeface: "" }} }},
        }},
        fmtScheme: {{
          name: "Words",
          fillStyleLst: {{ solidFill: [{{ schemeClr: {{ val: "phClr" }} }}, {{ schemeClr: {{ val: "phClr" }} }}, {{ schemeClr: {{ val: "phClr" }} }}] }},
          lnStyleLst: {{ ln: [
            {{ w: "0.5pt", solidFill: {{ schemeClr: {{ val: "phClr" }} }} }},
            {{ w: "1pt", solidFill: {{ schemeClr: {{ val: "phClr" }} }} }},
            {{ w: "1.5pt", solidFill: {{ schemeClr: {{ val: "phClr" }} }} }},
          ] }},
          effectStyleLst: {{ effectStyle: [{{ effectLst: true }}, {{ effectLst: true }}, {{ effectLst: true }}] }},
          bgFillStyleLst: {{ solidFill: [{{ schemeClr: {{ val: "phClr" }} }}, {{ schemeClr: {{ val: "phClr" }} }}, {{ schemeClr: {{ val: "phClr" }} }}] }},
        }},
      }}}} />
      <Layout id="blank" name="Blank" type="blank" />
    </Master>
    <Slide layout="blank" key="s">
      <TextBox key="words" frame={{{{ x: "1cm", y: "1cm", width: "20cm", height: "10cm" }}}}>
{ps}      </TextBox>
    </Slide>
  </Presentation>
);
"#
    );
    Files::from([("deck.tsx".to_owned(), deck.into_bytes())])
}

/// The words of a body whose first paragraph found the faces of the Hangul the second one
/// draws, after the first paragraph is written over in Latin or taken away: drawn through a
/// memo that drew the body before, they record the faces the second paragraph is drawn in,
/// as a drawing without the memo does, though the second paragraph's lines are the memo's.
#[test]
fn a_paragraph_whose_faces_another_found_first_records_them_through_a_memo() {
    let files = boxed(&["Latin words 한글 편집 입력 more", "한글 편집"]);
    let fonts = common::app_fonts();
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let deck_model = DeckModel::of(&built);
    let deck = &deck_model.deck;
    let resolver = text_resolver(deck, &files, &fonts).expect("the chain builds");
    let mapping = default_font_mapping();
    let plain = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        text_geometry: true,
        ..RenderOptions::default()
    };
    let first = "Latin words 한글 편집 입력 more".chars().count();
    let edits_of = [
        // The first paragraph written over in Latin.
        (
            TextSpan {
                start: TextPos::new(0, 0),
                end: TextPos::new(0, first),
            },
            "Only Latin here",
        ),
        // The first paragraph taken away, its break with it.
        (
            TextSpan {
                start: TextPos::new(0, 0),
                end: TextPos::new(1, 0),
            },
            "",
        ),
    ];
    for (range, text) in edits_of {
        let memo = LayoutMemo::default();
        let remembering = RenderOptions {
            text_memo: Some(&memo),
            ..plain
        };
        // The memo learns the body as it stands.
        drawn(draw_slide(deck, 0, &remembering));
        let edits = [Composed { range, text }];
        let composing = Composing {
            key: "s/0",
            cell: None,
            edits: &edits,
            refit: false,
            crop: None,
        };
        let draw = |options: &RenderOptions<'_>| {
            DrawingFonts::recording(|| {
                render_composing(deck, 0, &composing, options).map_err(|e| format!("{e:?}"))
            })
        };
        let (a, a_fonts) = draw(&plain);
        let (b, b_fonts) = draw(&remembering);
        assert!(a == b, "{text:?}: the drawing through the memo differs");
        assert!(
            a_fonts.installed.named.contains("notosanskr"),
            "the second paragraph's Hangul asks for a face the theme does not name: {a_fonts:?}"
        );
        assert_eq!(a_fonts, b_fonts, "{text:?}: the fonts recorded");
        assert!(memo.work().wrap.lines_reused > 0 || memo.work().wrap.wraps > 0);
    }
}
