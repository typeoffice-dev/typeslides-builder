//! A drawing the server asks the host for takes the faces the build parsed: render requests
//! on a deck with fonts of its own parse none of them again, whether the deck is unchanged or
//! edited between them (`docs/design/agent-authoring.md`, processing order).

use crate::common;
use crate::lsp_client;

use lsp_client::{Client, quarterly};
use serde_json::json;
use typecore_doc::Files;
use typecore_doc::face_parses;
use typecore_lsp::Options;
use typeslides_doc::{ENTRY, build};

const PLAN: &str = "slides/plan.tsx";

/// The quarterly deck with a face in its `fonts/` and a face it embeds.
fn deck_with_two_faces() -> Files {
    let fixture = common::typecore::fixture_face;
    let mut files = quarterly();
    files.insert(
        "fonts/TypecoreTest-Regular.ttf".into(),
        fixture("TypecoreTest-Regular.ttf"),
    );
    files.insert(
        "fonts/brand.fntdata".into(),
        common::eot(&fixture("TypecoreTest-FallbackA.ttf")),
    );
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
    let opening = r#"tags={{ owner: "finance" }}>"#;
    assert!(deck.contains(opening));
    let embedded = r#"tags={{ owner: "finance" }} embedTrueTypeFonts={true} embeddedFontLst={{ embeddedFont: [{ font: { typeface: "Brand Face" }, regular: { rId: "fonts/brand.fntdata" } }] }}>"#;
    files.insert(ENTRY.into(), deck.replace(opening, embedded).into_bytes());
    files
}

fn render(c: &mut Client) {
    let drawn = c
        .request(
            "typeslides/render",
            json!({ "slide": "plan", "format": "svg" }),
        )
        .expect("the slide is drawn");
    assert_eq!(drawn["format"], "svg");
}

#[test]
fn render_requests_take_the_faces_the_build_parsed() {
    let files = deck_with_two_faces();
    // The deck holds two faces for a reading that keeps none: the test's own build parses both.
    let before = face_parses();
    build(&files, ENTRY, Some(&common::app_fonts())).expect("the deck builds");
    assert_eq!(face_parses() - before, 2, "the deck holds two faces");

    let options = Options {
        fonts: Some(common::app_fonts()),
        ..Options::default()
    };
    let mut c = Client::start_with(files, json!({}), options);
    c.open(PLAN);
    c.built();
    for _ in 0..5 {
        render(&mut c);
    }
    assert_eq!(
        *c.host.parses.lock().unwrap(),
        [0; 5],
        "five renders of the unchanged deck parse no face"
    );

    // An edit builds again and the next renders still take the kept faces.
    let from = "다음 분기 계획";
    let at = c
        .text(PLAN)
        .find(from)
        .expect("the plan slide has the text");
    c.change(PLAN, at..at + from.len(), "다음 계획");
    c.built();
    for _ in 0..3 {
        render(&mut c);
    }
    assert_eq!(
        *c.host.parses.lock().unwrap(),
        [0; 8],
        "renders after an edit parse no face"
    );
    c.shutdown();
}
