//! Per-glyph fallback: a character the face chosen for its run lacks is
//! measured in the first loaded face that carries it.
//!
//! The faces are TypeCORE's `testing/fixtures/fonts/TypecoreTest-Fallback{A,B,C}`
//! (`make-fallback-trio.py`): A carries `xyze`, a space and a combining
//! acute; B carries `#` alone; C carries `#`, `한`, `か`, `漢`, `xyz` and a
//! space. Three faces rather than two, so the order they are asked in is
//! visible: `#` is in B and C, and a list asking B first measures it in
//! B. No face carries Thai `ก`, which is the `.notdef` floor.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_font::decoration::DecorationMetrics;
use typecore_font::text_model::RunProperties;
use typecore_font::{
    BufferFontResolver, CjkPlatform, FallbackFaces, FontFace, FontMapping, FontReport,
    FontResolver, FontStyle, GlyphLinkStyle, LastResortResolver, LinkedFaces, OpentypeTextMeasurer,
    PairedTextMeasurer, Script, ScriptFontContext, ShapeOptions, TextMeasurer, faced_segment,
    shaped_advance_px, snap_advance_px, split_by_script,
};
use unicode_segmentation::UnicodeSegmentation;

mod linked_and_glyphs;
mod placed_lines;
#[path = "../../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

const SIZE_PT: f64 = 24.0;

fn read(file: &str) -> Arc<Vec<u8>> {
    Arc::new(typecore::fixture_face(file))
}

fn face(bytes: &Arc<Vec<u8>>) -> Arc<FontFace> {
    Arc::new(FontFace::from_shared(Arc::clone(bytes), 0).expect("the fixture parses"))
}

struct Trio {
    a: Arc<FontFace>,
    b: Arc<FontFace>,
    c: Arc<FontFace>,
}

fn trio() -> Trio {
    Trio {
        a: face(&read("TypecoreTest-FallbackA.ttf")),
        b: face(&read("TypecoreTest-FallbackB.ttf")),
        c: face(&read("TypecoreTest-FallbackC.otf")),
    }
}

/// The three faces registered in the order A, B, C under their own
/// family names, and a chain ending in `chain_end`.
fn resolver(trio: &Trio, chain_end: Vec<Arc<FontFace>>) -> LastResortResolver<BufferFontResolver> {
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Fallback A", Arc::clone(&trio.a));
    buffer.insert_arc("Fallback B", Arc::clone(&trio.b));
    buffer.insert_arc("Fallback C", Arc::clone(&trio.c));
    LastResortResolver::new(buffer, chain_end, Arc::new(FontReport::new()))
}

fn run_in(family: &str) -> RunProperties {
    RunProperties {
        font_family: Some(family.to_owned()),
        ..RunProperties::default()
    }
}

/// `text` in `face`, shaped, in px at [`SIZE_PT`].
fn advance(face: &FontFace, text: &str) -> f64 {
    shaped_advance_px(face, text, ShapeOptions::default(), SIZE_PT)
}

fn premises(trio: &Trio) {
    for ch in ['#', '한'] {
        assert!(trio.a.glyph_index(ch).is_none(), "A carries {ch}");
    }
    assert!(trio.b.glyph_index('#').is_some(), "B lacks #");
    assert!(trio.b.glyph_index('한').is_none(), "B carries 한");
    for ch in ['#', '한', 'か', '漢'] {
        assert!(trio.c.glyph_index(ch).is_some(), "C lacks {ch}");
    }
    assert!(
        (advance(&trio.b, "#") - advance(&trio.c, "#")).abs() > 0.5,
        "B and C draw # alike, so which of them answered cannot be seen"
    );
}

/// What the run `x#y한z` in face A measures to when every character is
/// measured in the face that carries it: `#` in B, the first declared
/// face carrying it, and `한` in C.
fn expected(trio: &Trio) -> f64 {
    advance(&trio.a, "x")
        + advance(&trio.b, "#")
        + advance(&trio.a, "y")
        + advance(&trio.c, "한")
        + advance(&trio.a, "z")
}

/// The measurer paired to the renderer measures each character in the
/// face that carries it, B before C for `#` because B was declared
/// first.
#[test]
fn the_paired_measurer_measures_a_character_in_the_face_that_carries_it() {
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let measured = measurer.measure_run_width(
        "x#y한z",
        SIZE_PT,
        FontStyle::default(),
        &run_in("Fallback A"),
        None,
    );
    let want = expected(&trio);
    assert!(
        (measured - want).abs() < 1e-6,
        "measured {measured}, the faces that carry the characters give {want}"
    );
}

/// The measurer a build lays out with makes the same choice character by
/// character.
#[test]
fn the_build_measurer_measures_a_character_in_the_face_that_carries_it() {
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let measurer = OpentypeTextMeasurer::with_resolver(resolver, Vec::new());
    let measured = measurer.measure_text_width(
        "x#y한z",
        SIZE_PT,
        FontStyle::default(),
        Some("Fallback A"),
        None,
    );
    let want = expected(&trio);
    assert!(
        (measured - want).abs() < 1e-6,
        "measured {measured}, the faces that carry the characters give {want}"
    );
}

/// The faces the chain ends in are asked after the declared ones: with
/// only A and B declared and C at the chain's end, `#` still comes from
/// B and `한` from C.
#[test]
fn the_chain_end_answers_what_no_declared_face_carries() {
    let trio = trio();
    premises(&trio);
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Fallback A", Arc::clone(&trio.a));
    buffer.insert_arc("Fallback B", Arc::clone(&trio.b));
    let resolver = LastResortResolver::new(
        buffer,
        vec![Arc::clone(&trio.c)],
        Arc::new(FontReport::new()),
    );
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let measured = measurer.measure_run_width(
        "x#y한z",
        SIZE_PT,
        FontStyle::default(),
        &run_in("Fallback A"),
        None,
    );
    let want = expected(&trio);
    assert!(
        (measured - want).abs() < 1e-6,
        "measured {measured}, want {want}"
    );
}

/// A character no face carries stays with the chosen face and measures
/// that face's `.notdef` advance, and the segment names it.
#[test]
fn a_character_no_face_carries_keeps_the_notdef_floor() {
    let trio = trio();
    let list = || {
        FallbackFaces::from_faces(
            Vec::new(),
            LinkedFaces::default(),
            vec![
                Arc::clone(&trio.a),
                Arc::clone(&trio.b),
                Arc::clone(&trio.c),
            ],
            Vec::new(),
            FontStyle::default(),
            None,
        )
    };
    let faced = faced_segment(
        &trio.a,
        "x\u{0E01}z",
        ShapeOptions::default(),
        &BufferFontResolver::new(),
        list,
    );
    assert!(
        faced.is_single_face(),
        "the floor stays with the chosen face"
    );
    assert_eq!(faced.uncovered().collect::<Vec<_>>(), vec!["\u{0E01}"]);
    let notdef = snap_advance_px(
        trio.a.missing_glyph_advance() * SIZE_PT * (96.0 / 72.0) / f64::from(trio.a.units_per_em()),
    );
    let want = advance(&trio.a, "x") + notdef + advance(&trio.a, "z");
    assert!((faced.advance_px(SIZE_PT) - want).abs() < 1e-6);
}

/// A segment its face carries whole is one piece holding the glyphs the
/// face shapes for it, and the list is never built.
#[test]
fn a_segment_its_face_carries_is_never_split() {
    let trio = trio();
    let faced = faced_segment(
        &trio.a,
        "xyz",
        ShapeOptions::default(),
        &BufferFontResolver::new(),
        || panic!("the fallback list was built for a segment its face carries"),
    );
    assert!(faced.is_single_face());
    let piece = faced.pieces().next().expect("one piece");
    assert!(piece.face.same_face(&trio.a));
    assert_eq!(
        piece.glyphs,
        typecore_font::shape(&trio.a, "xyz", ShapeOptions::default()).as_slice()
    );
}

/// A resolver that finds the theme's faces by name without declaring
/// them, as a machine holds the faces a theme names: `resolve` answers
/// them, `declared_faces` and `chain_end` are the inner
/// resolver's.
struct ThemeOnMachine {
    inner: LastResortResolver<BufferFontResolver>,
    theme: BTreeMap<String, Arc<FontFace>>,
}

impl FontResolver for ThemeOnMachine {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        self.theme
            .get(name)
            .cloned()
            .or_else(|| self.inner.resolve(name))
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.declared_faces()
    }

    fn chain_end(&self) -> Option<&typecore_font::FaceList> {
        self.inner.chain_end()
    }

    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        self.inner.linked_names(style, script)
    }

    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        self.inner.resolve_linked(name)
    }
}

/// Where C stands besides the theme's faces in [`theme_setup`].
#[derive(Clone, Copy)]
enum AlsoC {
    Nowhere,
    Declared,
    ChainEnd,
}

/// The four theme faces, each a copy of C's bytes of its own so that
/// which one answered can be told apart, found on the machine under the
/// names a theme gives them, and the theme naming them for the four
/// scripts. A is declared; C itself is declared, at the chain's end, or
/// nowhere, as `also` says.
fn theme_setup(
    trio: &Trio,
    also: AlsoC,
) -> (
    ThemeOnMachine,
    ScriptFontContext,
    BTreeMap<&'static str, Arc<FontFace>>,
) {
    let c_bytes = read("TypecoreTest-FallbackC.otf");
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Fallback A", Arc::clone(&trio.a));
    if matches!(also, AlsoC::Declared) {
        buffer.insert_arc("Fallback C", Arc::clone(&trio.c));
    }
    let chain_end = match also {
        AlsoC::ChainEnd => vec![Arc::clone(&trio.c)],
        AlsoC::Nowhere | AlsoC::Declared => Vec::new(),
    };
    let mut faces = BTreeMap::new();
    let mut theme = BTreeMap::new();
    let mut major = BTreeMap::new();
    for code in ["Hang", "Hans", "Hant", "Jpan"] {
        let copy = face(&Arc::new(c_bytes.as_ref().clone()));
        let family = format!("Theme {code}");
        theme.insert(family.clone(), Arc::clone(&copy));
        major.insert(code.to_owned(), family);
        faces.insert(code, copy);
    }
    let resolver = ThemeOnMachine {
        inner: LastResortResolver::new(buffer, chain_end, Arc::new(FontReport::new())),
        theme,
    };
    (
        resolver,
        ScriptFontContext::new(major, BTreeMap::new()),
        faces,
    )
}

/// The face each cluster of `text`, in a run declaring `lang`, is drawn
/// in when face A was chosen for it: the theme code whose face it is,
/// `C` for C itself.
fn theme_answers(text: &str, lang: &str, also: AlsoC) -> Vec<(String, &'static str)> {
    let trio = trio();
    let (resolver, script_fonts, faces) = theme_setup(&trio, also);
    let props = RunProperties {
        font_family: Some("Fallback A".to_owned()),
        lang: Some(lang.to_owned()),
        ..RunProperties::default()
    };
    let theme = script_fonts.fallback_for_run(text, Some(lang), None);
    let mut out = Vec::new();
    for part in split_by_script(text) {
        let faced = typecore_font::faced_run_segment(
            &resolver,
            &trio.a,
            &props,
            part.script,
            &part.text,
            &script_fonts,
            theme,
            ShapeOptions::default(),
        );
        for piece in faced.pieces() {
            let code = if piece.face.same_face(&trio.c) {
                "C"
            } else {
                faces
                    .iter()
                    .find(|(_, face)| face.same_face(piece.face))
                    .map_or("A", |(code, _)| *code)
            };
            out.push((piece.text.to_owned(), code));
        }
    }
    out
}

/// Every East Asian cluster the tests ask about, with the language of
/// its run: kana, Hangul, and Han under each of the four languages.
const EAST_ASIAN: [(&str, &str); 6] = [
    ("か", "en-US"),
    ("한", "en-US"),
    ("漢", "ja-JP"),
    ("漢", "ko-KR"),
    ("漢", "zh-CN"),
    ("漢", "zh-TW"),
];

/// A face the deck declared answers ahead of every theme entry, for
/// every East Asian script alike. PowerPoint drew kanji, kana and
/// Hangul the run's face lacked in a face of the machine (Malgun
/// Gothic) under a theme whose four entries all carried them, whatever
/// the run's language.
#[test]
fn a_declared_face_answers_before_every_theme_entry() {
    for (text, lang) in EAST_ASIAN {
        assert_eq!(
            theme_answers(text, lang, AlsoC::Declared),
            vec![(text.to_owned(), "C")],
            "{text} in a {lang} run"
        );
    }
}

/// The faces the chain ends in answer ahead of every theme entry too:
/// they stand in for the machine's faces.
#[test]
fn the_chain_end_answers_before_every_theme_entry() {
    for (text, lang) in EAST_ASIAN {
        assert_eq!(
            theme_answers(text, lang, AlsoC::ChainEnd),
            vec![(text.to_owned(), "C")],
            "{text} in a {lang} run"
        );
    }
}

/// Where no declared face and no face of the chain's end carries a
/// cluster, the theme entry of its own script draws it rather than the
/// `.notdef` box, for every East Asian script alike: kana `Jpan`,
/// Hangul `Hang`, and Han the entry the run's language names, `Jpan`
/// for Japanese, `Hang` for Korean, `Hans` for Simplified and `Hant`
/// for Traditional Chinese.
#[test]
fn each_east_asian_script_falls_to_its_own_theme_entry_before_notdef() {
    let want = ["Jpan", "Hang", "Jpan", "Hang", "Hans", "Hant"];
    for ((text, lang), code) in EAST_ASIAN.into_iter().zip(want) {
        assert_eq!(
            theme_answers(text, lang, AlsoC::Nowhere),
            vec![(text.to_owned(), code)],
            "{text} in a {lang} run"
        );
    }
}

/// A run mixing kana and Hangul, whose theme entry is the Korean one,
/// still draws its kana from the Japanese entry: the cluster's own
/// script comes before the run's.
#[test]
fn a_clusters_own_script_comes_before_the_runs_entry() {
    assert_eq!(
        theme_answers("か한", "ko-KR", AlsoC::Nowhere),
        vec![("か".to_owned(), "Jpan"), ("한".to_owned(), "Hang")]
    );
}
