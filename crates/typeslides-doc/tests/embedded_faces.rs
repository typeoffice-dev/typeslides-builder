//! A deck's embedded faces measure and draw the text set in their typeface where PowerPoint
//! uses them, and a face that cannot be read or is not used is reported and measured in the
//! app font set instead.

use crate::common;

use common::{app_fonts, eot, files, first_width, font_deck, lay_out_in_app_fonts, test_face};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::{UnreadFace, UnreadReason};
use typecore_registry::{Node, Prop};
use typeslides_doc::{DeckModel, text_resolver};

const TYPEFACE: &str = "Brand Face";
const PART: &str = "fonts/brand.fntdata";

fn deck(part: Vec<u8>) -> Built {
    lay_out_in_app_fonts(&font_deck(TYPEFACE, Some(PART)), &files([(PART, part)]))
}

/// [`font_deck`] embedding [`PART`] with `embedTrueTypeFonts` off.
fn not_enabled() -> Node {
    let mut root = font_deck(TYPEFACE, Some(PART));
    root.props
        .insert("embedTrueTypeFonts".into(), Prop::Bool(false));
    root
}

fn unread(built: &Built, reason: UnreadReason) -> Vec<UnreadFace> {
    let deck_model = DeckModel::of(built);
    vec![UnreadFace {
        typeface: Some(TYPEFACE.to_owned()),
        source: deck_model.deck.presentation_rels[0].id.clone(),
        reason,
    }]
}

#[test]
fn an_embedded_face_measures_the_text_set_in_its_typeface() {
    let wrapped = deck(eot(&test_face()));
    let unreadable = deck(eot(b"not a font"));
    let wrapped_model = DeckModel::of(&wrapped);
    assert!(wrapped_model.layout.unread_faces.is_empty());
    assert_ne!(
        first_width(&wrapped),
        first_width(&unreadable),
        "the embedded face and the app font set's face measure the words apart"
    );
    let unreadable_model = DeckModel::of(&unreadable);
    assert_eq!(
        unreadable_model.layout.unread_faces,
        unread(&unreadable, UnreadReason::Malformed)
    );
}

/// PowerPoint 16.114 drew text in a face embedded as a bare sfnt as it drew it with nothing
/// embedded (TypeCORE's `testing/powerpoint-probes/undrawn-parts`, `font-sfnt`).
#[test]
fn a_face_embedded_as_a_bare_sfnt_is_not_used() {
    let bare = deck(test_face());
    let wrapped = deck(eot(&test_face()));
    let nothing = lay_out_in_app_fonts(&font_deck(TYPEFACE, None), &Files::new());
    let bare_model = DeckModel::of(&bare);
    assert_eq!(
        bare_model.layout.unread_faces,
        unread(&bare, UnreadReason::Bare)
    );
    assert_eq!(first_width(&bare), first_width(&nothing));
    assert_ne!(first_width(&bare), first_width(&wrapped));
}

/// PowerPoint 16.114 drew text in an embedded face only where the presentation states
/// `embedTrueTypeFonts`, whatever its `saveSubsetFonts` (`testing/powerpoint-probes/
/// undrawn-parts`, `font-attrs-*`).
#[test]
fn an_embedded_face_is_used_only_where_the_presentation_states_embed_true_type_fonts() {
    let face = eot(&test_face());
    let deck_files = files([(PART, face.clone())]);
    let off = lay_out_in_app_fonts(&not_enabled(), &deck_files);
    let on = deck(face);
    let nothing = lay_out_in_app_fonts(&font_deck(TYPEFACE, None), &Files::new());
    let off_model = DeckModel::of(&off);
    assert_eq!(
        off_model.layout.unread_faces,
        unread(&off, UnreadReason::NotEnabled)
    );
    assert_eq!(first_width(&off), first_width(&nothing));
    assert_ne!(first_width(&off), first_width(&on));

    // The chain the render draws with is the one the layout measured with.
    let fonts = app_fonts();
    let drawn = |built: &Built| {
        text_resolver(&DeckModel::of(built).deck, &deck_files, &fonts)
            .unwrap_or_else(|e| panic!("{e}"))
            .resolve(TYPEFACE)
            .is_some()
    };
    assert!(drawn(&on), "the embedded face answers to its typeface");
    assert!(!drawn(&off), "no face answers to the typeface");
}
