//! A shape that states no text body takes a caret only where it is composed: a drawing of the
//! slide, an edit mode's included, records no body for it (it costs a slide's drawing nothing),
//! and a composition of it with no edits records one empty paragraph in the styles and the insets
//! the shape inherits, its first typed letter's place; an input method's composition typed into
//! it is drawn in it.

use crate::common;

use typecore_doc::Files;
use typecore_font::{CjkPlatform, default_font_mapping};
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_doc::{DeckModel, ENTRY, build, text_resolver};
use typeslides_render::{
    Composed, Composing, RenderOptions, Rendered, SlideDrawing, TextFonts, draw_slide,
    render_composing,
};

/// The drawing key of the bare shape: the slide's second element.
const BARE: &str = "s/1";

fn deck_with_a_bare_shape(paragraphs: &[&str]) -> Files {
    let ps: String = paragraphs
        .iter()
        .map(|p| format!("        <P>{p}</P>\n"))
        .collect();
    let deck = format!(
        r#"import {{ Layout, Master, P, Presentation, Shape, Slide, TextBox, Theme }} from "@typeslides/components";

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
      <Shape key="bare" geometry="rect" frame={{{{ x: "22cm", y: "1cm", width: "8cm", height: "4cm" }}}} />
    </Slide>
  </Presentation>
);
"#
    );
    Files::from([("deck.tsx".to_owned(), deck.into_bytes())])
}

#[test]
fn a_shape_with_no_body_takes_a_caret_where_it_is_composed() {
    let files = deck_with_a_bare_shape(&["Words"]);
    let fonts = common::app_fonts();
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let deck_model = DeckModel::of(&built);
    let deck = &deck_model.deck;
    let resolver = text_resolver(deck, &files, &fonts).expect("the chain builds");
    let mapping = default_font_mapping();
    let viewing = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    let editing = RenderOptions {
        text_geometry: true,
        edit_geometry: true,
        ..viewing
    };
    // The slide's drawing records no body for the bare shape, in edit mode either.
    let recorded = drawn(draw_slide(deck, 0, &editing).expect("the slide draws"));
    assert!(recorded.text.iter().all(|t| t.key != BARE));
    assert!(
        recorded.text.iter().any(|t| t.key != BARE),
        "the words record theirs"
    );
    // Composed with no edits, it records its empty body and the caret at its start.
    let compose = |edits: &[Composed<'_>]| {
        let composing = Composing {
            key: BARE,
            cell: None,
            edits,
            refit: false,
            crop: None,
        };
        render_composing(deck, 0, &composing, &editing)
            .expect("the composition draws")
            .expect("the bare shape is on the slide")
    };
    let empty = compose(&[]);
    let bare = empty
        .text
        .iter()
        .find(|t| t.key == BARE)
        .expect("the composition records the bare shape's body");
    assert!(bare.boxes.is_empty(), "the empty body draws no character");
    let caret = bare
        .body
        .caret(TextPos::new(0, 0))
        .expect("the empty body has a caret at its start");
    assert!(caret.to.y - caret.from.y > 0.0, "{caret:?}");
    // A composition typed into the bare shape is drawn in it.
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 0),
            end: TextPos::new(0, 0),
        },
        text: "가",
    }];
    let composed = compose(&edits);
    let placed = composed
        .text
        .iter()
        .find(|t| t.key == BARE)
        .expect("the composition records the bare shape's words");
    assert_eq!(placed.boxes.len(), 1, "the composed letter is drawn");
}

/// The drawing of a slide whose faces are all there.
fn drawn(drawing: SlideDrawing) -> Rendered {
    match drawing {
        SlideDrawing::Drawn { rendered, .. } => *rendered,
        SlideDrawing::Waiting(_) => panic!("the app font set draws the slide"),
    }
}
