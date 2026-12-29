//! A presentation element's values through its view and the slide's inheritance (frame,
//! properties, placeholder, text body, background) equal the resolver's for the element
//! itself, for every slide element of the consistency packages.

use std::fs;
use std::path::Path;

use typecore_model::element::ElementKind;
use typecore_model::resolve::Source;
use typecore_render::RenderError;
use typecore_render::inheritance::Inheritance;
use typeslides_model::deck::Deck;
use typeslides_model::element::presentation;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_render::inheritance::SlideScope;

/// The packages the consistency hashes read.
fn decks() -> Vec<Deck> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = fs::read_to_string(root.join("decks.txt")).expect("the deck list");
    list.lines()
        .map(str::trim)
        .filter(|l| l.ends_with(".pptx"))
        .filter_map(|l| {
            let bytes = fs::read(root.join(l)).expect("a listed deck");
            let package = typeslides_pptx::read(&bytes).ok()?;
            typeslides_pptx::disassemble(&package).ok().map(|r| r.deck)
        })
        .collect()
}

#[derive(Default)]
struct Counts {
    shapes: usize,
    pictures: usize,
    connectors: usize,
    frames: usize,
    inherited_frames: usize,
}

/// Compares every element under `group` and its groups.
fn compare<'a>(scope: Scope<'a>, group: &'a p::GroupShape, counts: &mut Counts) {
    let slide = SlideScope::new(scope.clone());
    for child in &group.choice {
        let (view, placed) = match child {
            p::GroupShapeChoiceChoice::Sp(s) => {
                counts.shapes += 1;
                (presentation::shape_view(s), Placed::Shape(s))
            }
            p::GroupShapeChoiceChoice::Pic(pic) => {
                counts.pictures += 1;
                (presentation::picture_view(pic), Placed::Picture(pic))
            }
            p::GroupShapeChoiceChoice::CxnSp(c) => {
                counts.connectors += 1;
                (presentation::connector_view(c), Placed::Connector(c))
            }
            p::GroupShapeChoiceChoice::GraphicFrame(f) => {
                counts.frames += 1;
                (presentation::frame_view(f), Placed::Frame(f))
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                compare(scope.clone(), g, counts);
                continue;
            }
            _ => continue,
        };
        assert_eq!(
            slide.is_placeholder(&view).expect("a presentation element"),
            placed.placeholder().is_some()
        );
        let frame = slide.frame(&view).expect("a presentation element's frame");
        assert_eq!(frame, scope.transform(placed));
        if frame.is_some_and(|f| f.source != Source::Own) {
            counts.inherited_frames += 1;
        }
        let expected = match placed {
            Placed::Shape(s) => Some(scope.shape_properties(s)),
            Placed::Picture(pic) => Some(scope.picture_properties(pic)),
            Placed::Connector(c) => Some(scope.connector_properties(c)),
            Placed::Frame(_) => None,
        };
        if let Placed::Shape(s) = placed {
            assert_eq!(
                slide.body(&view).expect("its body"),
                scope.body_properties(s)
            );
            assert_eq!(
                slide.uses_background(&view).expect("a shape"),
                s.use_bg_fill == Some(true)
            );
        }
        match expected {
            Some(applied) => assert_eq!(slide.shape(&view).expect("its properties"), applied),
            None => assert!(matches!(
                slide.shape(&view),
                Err(RenderError::ForeignElement(ElementKind::Frame))
            )),
        }
    }
}

#[test]
fn a_slide_elements_values_through_its_view_equal_the_resolvers() {
    let mut counts = Counts::default();
    for deck in decks() {
        for (index, slide) in deck.slides.iter().enumerate() {
            let scope = Scope::slide(&deck, index).expect("the slide resolves");
            if let Some(tree) = slide
                .slide
                .c_sld
                .as_deref()
                .and_then(|c| c.sp_tree.as_deref())
            {
                compare(scope, tree, &mut counts);
            }
        }
    }
    assert!(counts.shapes > 0);
    assert!(counts.pictures > 0);
    assert!(counts.connectors > 0);
    assert!(counts.frames > 0);
    assert!(counts.inherited_frames > 0);
}

#[test]
fn a_view_over_another_element_is_refused() {
    let deck = decks().into_iter().next().expect("a deck");
    let scope = Scope::slide(&deck, 0).expect("the first slide resolves");
    let picture = p::Picture::default();
    let mut view = presentation::picture_view(&picture);
    view.kind = ElementKind::Shape;
    assert!(matches!(
        SlideScope::new(scope).frame(&view),
        Err(RenderError::ForeignElement(ElementKind::Shape))
    ));
}
