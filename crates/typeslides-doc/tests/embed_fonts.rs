//! An export that embeds the faces a deck uses: which faces and slots it writes, how the
//! presentation states them, which faces it refuses, and that the package reads back with the
//! faces it wrote.

use crate::common;

use common::{app_fonts, files, fixture_face, font, font_deck_of, lay_out_in_app_fonts, n, theme};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_font::embedded::embedded_face_bytes;
use typecore_model::relationship::{RelKind, RelTarget};
use typecore_ooxml::value::Value;
use typecore_registry::{Child, Node, Prop, object};
use typeslides_doc::{
    DeckModel, EmbedFonts, FaceSource, FontEmbedding, NotEmbeddedReason, Slot, text_resolver,
    write_pptx_embedding,
};
use typeslides_model::deck::Deck;
use typeslides_pptx::Content;

const FAMILY: &str = "DejaVu Sans";
const FOLDER_FACE: &str = "fonts/DejaVuSans.ttf";
const WORDS: &str = "Žluťoučký kůň";

fn built(typeface: &str, deck_files: &Files) -> Built {
    lay_out_in_app_fonts(&font_deck_of(WORDS, typeface, None), deck_files)
}

/// `face` with its OS/2 `fsType` set to `fs_type`.
fn with_fs_type(face: &[u8], fs_type: u16) -> Vec<u8> {
    let mut out = face.to_vec();
    let count = usize::from(u16::from_be_bytes([face[4], face[5]]));
    for i in 0..count {
        let record = &face[12 + 16 * i..28 + 16 * i];
        if &record[..4] == b"OS/2" {
            let at = u32::from_be_bytes(record[8..12].try_into().unwrap()) as usize + 8;
            out[at..at + 2].copy_from_slice(&fs_type.to_be_bytes());
        }
    }
    out
}

/// The exported package read back, with the report.
fn export(built: &Built, deck_files: &Files, mode: EmbedFonts) -> (Vec<u8>, Deck, FontEmbedding) {
    let (exported, report) =
        write_pptx_embedding(built, deck_files, Some(&app_fonts()), mode, None)
            .expect("the deck writes");
    let package = typeslides_pptx::read(&exported.bytes).expect("the package reads");
    let deck = typeslides_pptx::disassemble(&package)
        .expect("the package disassembles")
        .deck;
    (exported.bytes, deck, report)
}

/// The bytes of the part the presentation's relationship `r_id` names.
fn part(deck: &Deck, r_id: &str) -> (String, Vec<u8>) {
    let rel = deck
        .presentation_rels
        .iter()
        .find(|r| r.id == r_id && r.kind == RelKind::Font)
        .expect("a font relationship");
    let RelTarget::Asset(path) = &rel.target else {
        panic!("a font part")
    };
    (path.clone(), deck.assets.load(path).unwrap().to_vec())
}

fn content_types(bytes: &[u8]) -> String {
    let package = typeslides_pptx::read(bytes).unwrap();
    let part = package
        .parts
        .iter()
        .find(|p| p.name == "[Content_Types].xml")
        .expect("content types");
    let Content::Xml(types) = &part.content else {
        panic!("content types are XML")
    };
    String::from_utf8_lossy(types).into_owned()
}

#[test]
fn a_face_of_the_deck_folder_is_embedded_subset_and_reads_back() {
    let deck_files = files([(FOLDER_FACE, fixture_face("DejaVuSans.ttf"))]);
    let (bytes, deck, report) = export(&built(FAMILY, &deck_files), &deck_files, EmbedFonts::Used);
    assert_eq!(report.not_embedded, []);
    assert_eq!(report.embedded.len(), 1);
    let face = &report.embedded[0];
    assert_eq!(
        (face.family.as_str(), face.slot, face.source),
        (FAMILY, Slot::Regular, FaceSource::Deck)
    );
    assert!(face.subset);

    assert_eq!(deck.presentation.embed_true_type_fonts, Some(true));
    assert_eq!(deck.presentation.save_subset_fonts, Some(true));
    let list = deck
        .presentation
        .embedded_font_lst
        .as_deref()
        .expect("a list");
    assert_eq!(list.embedded_font.len(), 1);
    let entry = &list.embedded_font[0];
    assert_eq!(
        entry.font.as_deref().and_then(|f| f.typeface.as_deref()),
        Some(FAMILY)
    );
    assert!(entry.bold.is_none() && entry.italic.is_none() && entry.bold_italic.is_none());
    let r_id = entry
        .regular
        .as_deref()
        .and_then(|r| r.r_id.clone())
        .unwrap();
    let (path, data) = part(&deck, &r_id);
    let sfnt = embedded_face_bytes(&data, &path).expect("the part decodes");
    let parsed = ttf_parser::Face::parse(&sfnt, 0).unwrap();
    for c in WORDS.chars() {
        assert!(parsed.glyph_index(c).is_some_and(|g| g.0 != 0), "{c}");
    }
    assert!(
        parsed.glyph_index('∑').is_none(),
        "a character the deck does not use"
    );
    assert!(
        content_types(&bytes)
            .contains(r#"<Default Extension="fntdata" ContentType="application/x-fontdata"/>"#)
    );

    // The package alone, with no folder face, draws the family in the face it embeds.
    let resolver = text_resolver(&deck, &Files::new(), &app_fonts()).unwrap();
    assert!(resolver.resolve(FAMILY).is_some());
    let none = text_resolver(
        &DeckModel::of(&built(FAMILY, &Files::new())).deck,
        &Files::new(),
        &app_fonts(),
    )
    .unwrap();
    assert!(none.resolve(FAMILY).is_none());
}

#[test]
fn every_character_embeds_the_face_whole() {
    let deck_files = files([(FOLDER_FACE, fixture_face("DejaVuSans.ttf"))]);
    let (_, deck, report) = export(&built(FAMILY, &deck_files), &deck_files, EmbedFonts::All);
    assert!(!report.embedded[0].subset);
    assert_eq!(deck.presentation.embed_true_type_fonts, Some(true));
    assert_eq!(deck.presentation.save_subset_fonts, None);
    let list = deck.presentation.embedded_font_lst.as_deref().unwrap();
    let r_id = list.embedded_font[0]
        .regular
        .as_deref()
        .unwrap()
        .r_id
        .clone()
        .unwrap();
    let (path, data) = part(&deck, &r_id);
    let sfnt = embedded_face_bytes(&data, &path).unwrap();
    assert!(
        ttf_parser::Face::parse(&sfnt, 0)
            .unwrap()
            .glyph_index('∑')
            .is_some()
    );
}

#[test]
fn a_bold_run_without_a_bold_face_embeds_the_regular_face() {
    let deck_files = files([(FOLDER_FACE, fixture_face("DejaVuSans.ttf"))]);
    let mut root = font_deck_of(WORDS, FAMILY, None);
    set_bold(&mut root);
    let built = lay_out_in_app_fonts(&root, &deck_files);
    let (_, _, report) = export(&built, &deck_files, EmbedFonts::Used);
    let slots: Vec<Slot> = report.embedded.iter().map(|e| e.slot).collect();
    assert_eq!(slots, [Slot::Regular]);
}

#[test]
fn a_face_whose_licence_is_restricted_is_reported_and_left_out() {
    let deck_files = files([(
        FOLDER_FACE,
        with_fs_type(&fixture_face("DejaVuSans.ttf"), 0x0002),
    )]);
    let built = built(FAMILY, &deck_files);
    let (exported, report) = write_pptx_embedding(
        &built,
        &deck_files,
        Some(&app_fonts()),
        EmbedFonts::Used,
        None,
    )
    .unwrap();
    assert!(report.embedded.is_empty());
    assert!(matches!(
        report.not_embedded.as_slice(),
        [n] if n.family == FAMILY && matches!(n.reason, NotEmbeddedReason::Refused(_))
    ));
    assert!(
        exported.warnings.iter().any(|w| w.contains("restricted")),
        "{:?}",
        exported.warnings
    );
    let package = typeslides_pptx::read(&exported.bytes).unwrap();
    let deck = typeslides_pptx::disassemble(&package).unwrap().deck;
    assert!(deck.presentation.embedded_font_lst.is_none());
}

#[test]
fn a_substitute_is_not_embedded_under_the_family_it_stands_in_for() {
    // Calibri is measured in Carlito; Carlito named itself is embedded from the app set.
    let (_, _, calibri) = export(
        &built("Calibri", &Files::new()),
        &Files::new(),
        EmbedFonts::Used,
    );
    assert!(calibri.embedded.is_empty());
    assert!(matches!(
        calibri.not_embedded.as_slice(),
        [n] if n.family == "Calibri" && n.reason == NotEmbeddedReason::NotFound
    ));
    let (_, _, carlito) = export(
        &built("Carlito", &Files::new()),
        &Files::new(),
        EmbedFonts::Used,
    );
    assert_eq!(carlito.not_embedded, []);
    assert_eq!(carlito.embedded[0].source, FaceSource::App);
}

/// A slide and a layout show the words of their master in their own theme, so the face an override
/// of theirs names for them is embedded.
#[test]
fn the_face_an_override_gives_the_words_of_a_master_is_embedded() {
    let words = object([(
        "p",
        Prop::List(vec![object([("r", object([("t", WORDS.into())]))])]),
    )]);
    let place = object([
        ("off", object([("x", n(0.0)), ("y", n(0.0))])),
        ("ext", object([("cx", n(914_400.0)), ("cy", n(914_400.0))])),
    ]);
    let shape = Node::new("Shape")
        .keyed("words")
        .prop("spPr", object([("xfrm", place)]))
        .prop("txBody", words);
    let overridden = |part: Node, fonts: Option<&str>| {
        let Some(typeface) = fonts else { return part };
        let scheme = object([
            ("name", "o".into()),
            ("majorFont", font(typeface)),
            ("minorFont", font(typeface)),
        ]);
        part.child(Node::new("ThemeOverride").prop("fontScheme", scheme))
    };
    let families = |of_layout: Option<&str>, of_slide: Option<&str>| -> Vec<String> {
        let deck_files = files([(FOLDER_FACE, fixture_face("DejaVuSans.ttf"))]);
        let master = Node::new("Master")
            .prop("id", "m".into())
            .child(theme())
            .child(overridden(
                Node::new("Layout").prop("id", "l".into()),
                of_layout,
            ))
            .child(shape.clone());
        let slide = Node::new("Slide").prop("layout", "l".into());
        let root = Node::new("Presentation")
            .child(master)
            .child(overridden(slide, of_slide));
        let built = lay_out_in_app_fonts(&root, &deck_files);
        let (_, _, report) = export(&built, &deck_files, EmbedFonts::Used);
        report
            .embedded
            .into_iter()
            .map(|face| face.family)
            .collect()
    };
    assert_eq!(families(None, None), [""; 0]);
    assert_eq!(families(None, Some(FAMILY)), [FAMILY]);
    assert_eq!(families(Some(FAMILY), None), [FAMILY]);
}

/// Makes the run of [`font_deck_of`]'s deck bold.
fn set_bold(root: &mut Node) {
    fn visit(node: &mut Node) {
        if let Some(Prop::Object(body)) = node.props.get_mut("txBody")
            && let Some(Prop::List(paragraphs)) = body.get_mut("p")
        {
            for p in paragraphs {
                let Prop::Object(p) = p else { continue };
                let Some(Prop::List(runs)) = p.get_mut("r") else {
                    continue;
                };
                for r in runs {
                    let Prop::Object(r) = r else { continue };
                    if let Some(Prop::Object(r_pr)) = r.get_mut("rPr") {
                        r_pr.insert("b".into(), Prop::Bool(true));
                    }
                }
            }
        }
        for child in &mut node.children {
            if let Child::Node(child) = child {
                visit(child);
            }
        }
    }
    visit(root);
}

/// PowerPoint 16.114 embedded Verdana's four faces for text in its regular and bold
/// (`testing/powerpoint-probes/embedded-fonts`, `sys-verdana-used`).
#[test]
fn every_face_of_the_family_is_embedded_whichever_slots_the_text_takes() {
    let (_, deck, report) = export(
        &built("Carlito", &Files::new()),
        &Files::new(),
        EmbedFonts::Used,
    );
    let slots: Vec<Slot> = report.embedded.iter().map(|e| e.slot).collect();
    assert_eq!(slots, Slot::ALL);
    let entry = &deck
        .presentation
        .embedded_font_lst
        .as_deref()
        .unwrap()
        .embedded_font[0];
    assert!(entry.regular.is_some() && entry.bold.is_some());
    assert!(entry.italic.is_some() && entry.bold_italic.is_some());
    let font = entry.font.as_deref().unwrap();
    // Carlito's PANOSE says a sans text face of variable pitch: FF_SWISS | VARIABLE_PITCH.
    assert_eq!(font.panose.as_deref().map(str::len), Some(20));
    assert_eq!(
        font.pitch_family.as_ref().map(|p| p.format()),
        Some("34".to_owned())
    );
    assert_eq!(font.charset, Some(0));
}

/// PowerPoint wrote no `panose` for STIX Two Text, whose PANOSE is every digit 0
/// (`testing/powerpoint-probes/embedded-fonts`, `sys-stix-used`).
#[test]
fn a_face_stating_no_panose_has_none_written() {
    let deck_files = files([("fonts/a.ttf", common::test_face())]);
    let (_, deck, report) = export(
        &built("Typecore Test", &deck_files),
        &deck_files,
        EmbedFonts::Used,
    );
    assert_eq!(report.embedded.len(), 1, "{report:?}");
    let entry = &deck
        .presentation
        .embedded_font_lst
        .as_deref()
        .unwrap()
        .embedded_font[0];
    let font = entry.font.as_deref().unwrap();
    assert_eq!(font.panose, None);
    assert_eq!(
        font.pitch_family.as_ref().map(|p| p.format()),
        Some("02".to_owned())
    );
}

/// PowerPoint 16.114 embedded nothing of DIN Alternate, whose only face is bold
/// (`testing/powerpoint-probes/embedded-fonts`, `sys-din-used`).
#[test]
fn a_family_with_no_regular_face_is_not_embedded() {
    let deck_files = files([(
        "fonts/semibold.ttf",
        fixture_face("TypecoreTest-SemiBold.ttf"),
    )]);
    let (_, deck, report) = export(
        &built("Typecore Test SemiBold", &deck_files),
        &deck_files,
        EmbedFonts::Used,
    );
    assert!(report.embedded.is_empty(), "{report:?}");
    assert!(matches!(
        report.not_embedded.as_slice(),
        [n] if n.slot == Slot::Regular && n.reason == NotEmbeddedReason::NotFound
    ));
    assert!(deck.presentation.embedded_font_lst.is_none());
}
