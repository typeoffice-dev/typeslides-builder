//! An equation in a text box laid out at the size it is typeset to.
//!
//! No component authors an equation, so each deck is built with a text box and its first
//! paragraph is given an `a14:m` the way a PPTX carries one, before the layout runs.

use crate::common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::{app_fonts, theme};
use typecore_doc::Built;
use typecore_font::AppFonts;
use typecore_layout::Frame;
use typecore_model::schema::{a, a14};
use typecore_registry::{Child, Node};
use typeslides_doc::{DeckModel, lay_out};
use typeslides_model::read_part;
use typeslides_model::schema::p;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

/// A fraction of two runs, `a` over `b`.
const FRACTION: &str = concat!(
    r#"<a14:m xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" "#,
    r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
    r#"<m:oMath><m:f><m:num><m:r><m:t>a</m:t></m:r></m:num>"#,
    r#"<m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath></a14:m>"#,
);

/// A slide holding one text box of `x =` at its own size, in a `Box` so it is laid out.
fn deck() -> Node {
    Node::new("Presentation")
        .child(
            Node::new("Master")
                .prop("id", "m".into())
                .child(theme())
                .child(Node::new("Layout").prop("id", "l".into())),
        )
        .child(
            Node::new("Slide")
                .prop("layout", "l".into())
                .prop("alignItems", "start".into())
                .child(
                    Node::new("Box").child(
                        Node::new("Shape")
                            .keyed("t")
                            .child(Node::new("P").child(Child::Text("x = ".into()))),
                    ),
                ),
        )
}

/// The deck laid out in `fonts`, its text box's paragraph followed by `equation` when one
/// is given, or holding it alone where `alone` says so.
fn laid_with(equation: Option<&str>, alone: bool, fonts: Option<&Arc<AppFonts>>) -> Built {
    let files = BTreeMap::new();
    let mut built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &deck(), &files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    if let Some(markup) = equation {
        let math: a14::TextMath = read_part(markup.as_bytes()).expect("the equation reads");
        let tree = Arc::make_mut(&mut built.deck.slides[0])
            .slide
            .c_sld
            .as_deref_mut()
            .and_then(|c| c.sp_tree.as_deref_mut())
            .expect("the slide has a shape tree");
        let Some(p::GroupShapeChoiceChoice::Sp(shape)) = tree.choice.first_mut() else {
            panic!("the slide's first entry is the text box");
        };
        let body = shape
            .tx_body
            .as_deref_mut()
            .expect("the text box has a body");
        let paragraph = &mut body.p[0].choice;
        if alone {
            paragraph.clear();
        }
        paragraph.push(a::TextParagraphChoiceChoice::M(Box::new(math)));
    }
    lay_out(built, &files, fonts).unwrap_or_else(|e| panic!("{e}"))
}

fn laid(equation: Option<&str>, fonts: Option<&Arc<AppFonts>>) -> Built {
    laid_with(equation, false, fonts)
}

/// The text box's frame.
fn frame(built: &Built) -> Frame {
    let deck_model = DeckModel::of(built);
    let slide = deck_model
        .layout
        .parts
        .last()
        .expect("the slide was laid out");
    slide.elements[0].frame
}

fn assert_equation_takes_its_room(fonts: Option<&Arc<AppFonts>>) {
    let text = frame(&laid(None, fonts));
    let equation = frame(&laid(Some(FRACTION), fonts));
    println!("text {text:?}\nequation {equation:?}");
    assert!(
        equation.cx > text.cx,
        "the fraction widens its box: {} against {}",
        equation.cx,
        text.cx
    );
    assert!(
        equation.cy > text.cy,
        "the fraction makes its line taller: {} against {}",
        equation.cy,
        text.cy
    );
}

#[test]
fn an_equation_widens_its_box_and_heightens_its_line_in_the_app_fonts() {
    assert_equation_takes_its_room(Some(&app_fonts()));
}

#[test]
fn an_equation_is_set_in_the_face_the_chain_answers_for_cambria_math() {
    let fonts = app_fonts();
    let cambria = |built: &Built| {
        DeckModel::of(built)
            .layout
            .substitutions
            .iter()
            .find(|s| s.requested == "Cambria Math")
            .and_then(|s| s.used.clone())
    };
    let equation = laid(Some(FRACTION), Some(&fonts));
    assert!(!DeckModel::of(&equation).layout.estimated);
    assert_eq!(cambria(&equation).as_deref(), Some("STIX Two Math"));
    // The face is looked up for an equation only, so a deck holding none reports nothing.
    assert_eq!(cambria(&laid(None, Some(&fonts))), None);
}

#[test]
fn an_equation_widens_its_box_and_heightens_its_line_by_estimate() {
    assert_equation_takes_its_room(None);
}

#[test]
fn an_equation_alone_in_its_paragraph_is_displayed_and_one_beside_text_is_inline() {
    // PowerPoint sets a fraction alone in its paragraph in display style and one beside a
    // text run in text style, its numerator and denominator at script size.
    let displayed = frame(&laid_with(Some(FRACTION), true, None));
    let inline = frame(&laid(Some(FRACTION), None));
    println!("displayed {displayed:?}\ninline {inline:?}");
    assert!(
        displayed.cy > inline.cy,
        "the displayed fraction is the taller: {} against {}",
        displayed.cy,
        inline.cy
    );
}
