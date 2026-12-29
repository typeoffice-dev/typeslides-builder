//! Notes pages drawn from decks written as XML: the page PowerPoint prints
//! and the text page (SlideGlance 1's `notes_page.rs` tests and
//! `tests/notes.rs`, their SVG assertions rewritten on items).

mod master;
mod page;
mod pane;
mod text;
mod view;

use std::sync::Arc;
use typecore_draw::{Affine, GlyphRun, Item};
use typecore_model::schema::a;
use typeslides_model::deck::{Deck, Notes, NotesMaster};
use typeslides_model::read_part;
use typeslides_model::schema::p;

use crate::slide::Rendered;
use typecore_ooxml::value::Emu;

use crate::slide::drawer_tests::text::walk;
use crate::test_support::{Fixture, NS, rect_shape};

/// A shape tree holding `shapes`, inside `p:cSld`.
fn tree(shapes: &str) -> String {
    format!(
        r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>"#
    )
}

/// A placeholder of `ty` with `idx`, its `p:spPr` holding `sp_pr` and its
/// text body `body` (empty for none).
pub(super) fn placeholder(id: u32, ty: &str, idx: u32, sp_pr: &str, body: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="p{id}"/><p:cNvSpPr/><p:nvPr><p:ph type="{ty}" idx="{idx}"/></p:nvPr></p:nvSpPr><p:spPr>{sp_pr}</p:spPr>{body}</p:sp>"#
    )
}

/// An `a:xfrm` at `(x, y)` of `w` by `h` px with a rectangle geometry.
pub(super) fn boxed((x, y, w, h): (i64, i64, i64, i64)) -> String {
    let e = 9525;
    format!(
        r#"<a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
        x * e,
        y * e,
        w * e,
        h * e
    )
}

/// A text body of `paragraphs`, each one run in Arial.
pub(super) fn body_of(paragraphs: &[&str]) -> String {
    let p: String = paragraphs
        .iter()
        .map(|t| {
            format!(
                r#"<a:p><a:r><a:rPr lang="en-US"><a:latin typeface="Arial"/></a:rPr><a:t>{t}</a:t></a:r></a:p>"#
            )
        })
        .collect();
    format!("<p:txBody><a:bodyPr/><a:lstStyle/>{p}</p:txBody>")
}

/// The notes master's own shapes for every test: a grey band that is not a
/// placeholder, the slide image framed in red, the body and the number.
pub(super) fn master_shapes() -> String {
    let red = r#"<a:ln w="25400"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill></a:ln>"#;
    [
        rect_shape(
            9,
            (0, 0, 720, 20),
            "",
            r#"<a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill>"#,
        ),
        placeholder(
            2,
            "sldImg",
            2,
            &format!("{}{red}", boxed((96, 72, 528, 297))),
            "",
        ),
        // A notes master's body holds a text body, which is what lets the page's body
        // take `p:notesStyle`.
        placeholder(
            3,
            "body",
            3,
            &boxed((72, 400, 576, 480)),
            "<p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>",
        ),
        placeholder(
            4,
            "sldNum",
            5,
            &boxed((400, 900, 300, 30)),
            &body_of(&["1"]),
        ),
    ]
    .concat()
}

/// The fixture deck with a notes master holding `master` (its `p:notesStyle`
/// `style`) and, where `page` is given, the slide's notes page holding it.
pub(super) fn deck(master: &str, style: &str, page: Option<&str>) -> Deck {
    deck_of(Fixture::default(), master, style, page)
}

/// [`deck`] over the deck `fixture` makes.
pub(super) fn deck_of(fixture: Fixture, master: &str, style: &str, page: Option<&str>) -> Deck {
    let mut deck = fixture.deck();
    let notes_master: p::NotesMaster = read_part(
        format!(
            r#"<p:notesMaster {NS}>{}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>{style}</p:notesMaster>"#,
            tree(master)
        )
        .as_bytes(),
    )
    .expect("a notes master");
    deck.notes_master = Some(NotesMaster {
        master: notes_master,
        rels: Vec::new(),
        theme: deck.masters[0].theme.clone(),
        theme_rels: Vec::new(),
    });
    if let Some(page) = page {
        let notes: p::NotesSlide =
            read_part(format!("<p:notes {NS}>{}</p:notes>", tree(page)).as_bytes())
                .expect("a notes page");
        Arc::make_mut(&mut deck.slides[0]).notes = Some(Notes {
            notes,
            rels: Vec::new(),
            theme_override: None,
        });
    }
    deck.presentation.notes_sz = Some(Box::new(a::PositiveSize2D {
        cx: Some(Emu(6_858_000)),
        cy: Some(Emu(9_144_000)),
        ..a::PositiveSize2D::default()
    }));
    deck
}

/// Every glyph run of a page with its map to the page.
pub(super) fn runs(page: &Rendered) -> Vec<(Affine, &GlyphRun)> {
    let mut out = Vec::new();
    walk(&page.list.items, Affine::IDENTITY, &mut out);
    out.into_iter()
        .filter_map(|(at, i)| match i {
            Item::Glyphs(run) => Some((at, run)),
            _ => None,
        })
        .collect()
}

/// The keys of a page's top-level groups.
pub(super) fn keys(page: &Rendered) -> Vec<String> {
    page.list
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Group(g) => g.key.as_ref().map(|k| k.as_str().to_owned()),
            _ => None,
        })
        .collect()
}
