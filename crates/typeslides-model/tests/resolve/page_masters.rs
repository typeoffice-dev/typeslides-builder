//! The text styles of notes pages, the notes master and the handout master.

use super::*;
use std::sync::Arc;
use typeslides_model::deck::{HandoutMaster, Notes, NotesMaster};
use typeslides_model::read_part;

/// The placeholders of a notes page that take the notes style.
const NOTES: [&str; 2] = [r#"<p:ph type="body" idx="1"/>"#, r#"<p:ph type="sldImg"/>"#];
/// Those that take the presentation's default text style, and a shape that is no placeholder.
const OTHERS: [&str; 5] = [
    r#"<p:ph type="hdr" sz="quarter"/>"#,
    r#"<p:ph type="dt" idx="1"/>"#,
    r#"<p:ph type="ftr" sz="quarter" idx="4"/>"#,
    r#"<p:ph type="sldNum" sz="quarter" idx="5"/>"#,
    "",
];

fn holding(shapes: &[&str]) -> String {
    let shapes: String = shapes
        .iter()
        .zip(2..)
        .map(|(ph, id)| sp(id, ph, "", Some(&body("", "", ONE_RUN))))
        .collect();
    tree(&shapes)
}

/// A slide with a notes page, whose notes master states `notes_style` (`None`: no element), in a
/// presentation whose default text style is right aligned and 16 pt. The page and the master
/// hold the same shapes.
fn with_notes(notes_style: Option<&str>) -> Deck {
    let mut deck = Fixture {
        default_text_style: Some(r#"<a:lvl1pPr algn="r"><a:defRPr sz="1600"/></a:lvl1pPr>"#.into()),
        ..Fixture::default()
    }
    .deck();
    let shapes = holding(&[NOTES.as_slice(), OTHERS.as_slice()].concat());
    let style = notes_style.map_or(String::new(), |s| {
        format!("<p:notesStyle>{s}</p:notesStyle>")
    });
    deck.notes_master = Some(NotesMaster {
        master: read_part(
            format!("<p:notesMaster {NS}>{shapes}{style}</p:notesMaster>").as_bytes(),
        )
        .unwrap(),
        theme: deck.masters[0].theme.clone(),
        ..NotesMaster::default()
    });
    Arc::make_mut(&mut deck.slides[0]).notes = Some(Notes {
        notes: read_part(format!("<p:notes {NS}>{shapes}</p:notes>").as_bytes()).unwrap(),
        ..Notes::default()
    });
    deck
}

/// The size, the alignment and the Latin face of the first run of each shape of `scope`'s part,
/// whose shape tree is `held`.
type Read<'a> = (
    Option<(FontSize, Source<'a>)>,
    (a::TextAlignType, Source<'a>),
    (Typeface<'a>, Source<'a>),
);

fn read<'a>(scope: &Scope<'a>, held: &'a p::CommonSlideData) -> Vec<Read<'a>> {
    shapes_in(held.sp_tree.as_deref().unwrap())
        .into_iter()
        .map(|shape| {
            let chain = scope.shape_text(shape);
            let para = chain.paragraph(&shape.tx_body.as_deref().unwrap().p[0]);
            let run = chain.run_properties(&para, None);
            (
                value(&run.sz),
                (para.algn.value.clone(), para.algn.source),
                latin(&run),
            )
        })
        .collect()
}

/// The notes and the slide image take the notes master's `p:notesStyle`; the header, the date,
/// the footer, the slide number and a shape of the page or the master take the presentation's
/// default text style, as PowerPoint 16.114 drew them
/// (`testing/powerpoint-probes/text-styles`, `notes*`).
#[test]
fn the_notes_take_the_notes_style_and_everything_else_the_default_text_style() {
    let schema = Source::Default(DefaultRule::Schema);
    let own = stage::master_text_style("notesMaster", MasterTextStyle::Body);
    let default = stage::presentation_default();
    for (style, notes) in [
        (
            Some(
                r#"<a:lvl1pPr algn="ctr"><a:defRPr sz="1100"><a:latin typeface="Georgia"/></a:defRPr></a:lvl1pPr>"#,
            ),
            (
                Some((FontSize(1100), own)),
                (a::TextAlignType::Ctr, own),
                (Typeface::Named("Georgia"), own),
            ),
        ),
        (
            Some(""),
            (
                None,
                (a::TextAlignType::L, schema),
                (Typeface::Named("Arial"), MEASURED),
            ),
        ),
        (
            None,
            (
                Some((FontSize(1200), MEASURED)),
                (a::TextAlignType::L, MEASURED),
                (Typeface::Named("Calibri"), MEASURED),
            ),
        ),
    ] {
        let other = (
            Some((FontSize(1600), default)),
            (a::TextAlignType::R, default),
            (Typeface::Named("Arial"), MEASURED),
        );
        let expected: Vec<Read<'_>> = NOTES
            .iter()
            .map(|_| notes.clone())
            .chain(OTHERS.iter().map(|_| other.clone()))
            .collect();
        let deck = with_notes(style);
        let page = deck.slides[0].notes.as_ref().unwrap();
        let on_page = read(
            &Scope::notes(&deck, 0).unwrap(),
            page.notes.c_sld.as_deref().unwrap(),
        );
        assert_eq!(on_page, expected, "the page under {style:?}");
        let master = deck.notes_master.as_ref().unwrap();
        let on_master = read(
            &Scope::notes_master(&deck).unwrap(),
            master.master.c_sld.as_deref().unwrap(),
        );
        assert_eq!(on_master, expected, "the master under {style:?}");
    }
}

/// A handout master has no text style of its own.
#[test]
fn everything_on_a_handout_master_takes_the_default_text_style() {
    let mut deck = with_notes(None);
    deck.handout_master = Some(HandoutMaster {
        master: read_part(
            format!(
                "<p:handoutMaster {NS}>{}</p:handoutMaster>",
                holding(&OTHERS)
            )
            .as_bytes(),
        )
        .unwrap(),
        theme: deck.masters[0].theme.clone(),
        ..HandoutMaster::default()
    });
    let master = deck.handout_master.as_ref().unwrap();
    let read = read(
        &Scope::handout_master(&deck).unwrap(),
        master.master.c_sld.as_deref().unwrap(),
    );
    assert_eq!(read.len(), OTHERS.len());
    for (sz, (algn, _), _) in read {
        assert_eq!(sz, Some((FontSize(1600), stage::presentation_default())));
        assert_eq!(algn, a::TextAlignType::R);
    }
}
