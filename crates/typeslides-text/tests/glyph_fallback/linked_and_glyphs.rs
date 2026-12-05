//! Platform-linked faces and the glyph names of a placed line.

use super::*;

/// Face A or the serif copy of it chosen for a run, on a machine holding
/// three copies of C: one declared first under a name no list knows, one
/// named `Malgun Gothic` and one named `Batang`, the heads of the macOS
/// sans and serif lists. The face each cluster of `text` is drawn in:
/// `declared`, `sans`, `serif`, or `own` for the run's face.
fn linked_answers(
    platform: CjkPlatform,
    serif: bool,
    text: &str,
    lang: &str,
) -> Vec<(String, &'static str)> {
    let trio = trio();
    let c_bytes = read("TypecoreTest-FallbackC.otf");
    let copy = || face(&Arc::new(c_bytes.as_ref().clone()));
    let (declared, sans, serif_face) = (copy(), copy(), copy());
    let primary = if serif {
        face(&read("TypecoreTest-FallbackSerif.ttf"))
    } else {
        Arc::clone(&trio.a)
    };
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Fallback Primary", Arc::clone(&primary));
    buffer.insert_arc("Fallback Declared", Arc::clone(&declared));
    buffer.insert_arc("Malgun Gothic", Arc::clone(&sans));
    buffer.insert_arc("Batang", Arc::clone(&serif_face));
    let resolver = typecore_font::standard_resolver_chain(buffer, FontMapping::new(), platform);
    let props = RunProperties {
        font_family: Some("Fallback Primary".to_owned()),
        lang: Some(lang.to_owned()),
        ..RunProperties::default()
    };
    let script_fonts = ScriptFontContext::empty();
    let mut out = Vec::new();
    for part in split_by_script(text) {
        let faced = typecore_font::faced_run_segment(
            &resolver,
            &primary,
            &props,
            part.script,
            &part.text,
            &script_fonts,
            None,
            ShapeOptions::default(),
        );
        for piece in faced.pieces() {
            let which = [
                (&declared, "declared"),
                (&sans, "sans"),
                (&serif_face, "serif"),
            ]
            .into_iter()
            .find(|(held, _)| held.same_face(piece.face))
            .map_or("own", |(_, name)| name);
            out.push((piece.text.to_owned(), which));
        }
    }
    out
}

/// On macOS an East Asian character the run's face lacks is drawn in the
/// platform's linked face ahead of a face the machine declared first:
/// the sans list for a sans run, the serif list for a serif one. Kana,
/// Hangul, and Han under Japanese, Korean, Simplified and Traditional
/// Chinese each go the same way (CJK equality).
#[test]
fn an_east_asian_character_takes_the_platform_linked_face() {
    for (text, lang) in EAST_ASIAN {
        for (serif, expected) in [(false, "sans"), (true, "serif")] {
            assert_eq!(
                linked_answers(CjkPlatform::MacOs, serif, text, lang),
                vec![(text.to_owned(), expected)],
                "{text} in a {lang} run, serif {serif}"
            );
        }
    }
}

/// The list is asked for East Asian characters only: `#`, which the
/// linked faces carry as well, stays with the face declared first. And a
/// platform with no measured list leaves every character to the declared
/// faces.
#[test]
fn the_linked_faces_reach_only_east_asian_characters_on_a_platform_with_a_list() {
    assert_eq!(
        linked_answers(CjkPlatform::MacOs, false, "#", "en-US"),
        vec![("#".to_owned(), "declared")]
    );
    for platform in [CjkPlatform::Windows, CjkPlatform::Linux] {
        for (text, lang) in EAST_ASIAN {
            assert_eq!(
                linked_answers(platform, false, text, lang),
                vec![(text.to_owned(), "declared")],
                "{text} in a {lang} run on {platform:?}"
            );
        }
    }
}

/// A one-run paragraph of `text` in `props` at [`SIZE_PT`], laid on one line, and that
/// line's characters as [`typecore_text::line_glyphs`] places them.
fn placed_line(
    text: &str,
    props: RunProperties,
    measurer: &dyn TextMeasurer,
) -> Vec<typecore_text::LineGlyph> {
    use typecore_font::Kinsoku;
    use typecore_font::text_model::{Paragraph, ParagraphProperties, TextRun};
    use typecore_text::{BlockAnchor, BlockBox, line_glyphs, place_paragraphs};
    use typecore_units::Pt;

    let paragraphs = [Paragraph {
        runs: vec![TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                font_size: Some(Pt::new(SIZE_PT)),
                ..props
            },
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }];
    let placed = place_paragraphs(
        &paragraphs,
        BlockBox {
            width: 4000.0,
            height: 400.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
            spc_first_last_para: false,
            face_lines: false,
        },
        SIZE_PT,
        true,
        0.0,
        1.0,
        false,
        &Kinsoku::default(),
        measurer,
    );
    assert_eq!(placed.len(), 1, "one line");
    line_glyphs(&paragraphs[0], &placed[0].line, SIZE_PT, 1.0, measurer)
}

/// Every character of a placed line names the face that carries it and that face's
/// glyph, as the shaper chose it: a renderer draws them as they are, never looking a
/// character up again in the run's first face, which lacks `#` and `한`.
fn assert_drawn_in(line: &[typecore_text::LineGlyph], faces: &[&Arc<FontFace>]) {
    assert_eq!(line.len(), faces.len());
    for (glyph, face) in line.iter().zip(faces) {
        let drawn = glyph
            .drawn
            .as_ref()
            .unwrap_or_else(|| panic!("{} is drawn", glyph.ch));
        assert!(
            drawn.face.same_face(face),
            "{} is drawn in the face that carries it",
            glyph.ch
        );
        let want = face.glyph_index(glyph.ch).expect("the face carries it").0;
        assert_eq!(
            drawn.glyphs.iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![want],
            "{}",
            glyph.ch
        );
        assert_eq!(drawn.glyphs[0].x, 0.0);
        assert_eq!(glyph.run, 0);
    }
}

#[test]
fn a_placed_lines_characters_name_the_glyphs_and_faces_that_draw_them() {
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let paired = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let faces = [&trio.a, &trio.b, &trio.a, &trio.c, &trio.a];
    assert_drawn_in(
        &placed_line("x#y한z", run_in("Fallback A"), &paired),
        &faces,
    );

    let build = OpentypeTextMeasurer::with_resolver(resolver, Vec::new());
    assert_drawn_in(&placed_line("x#y한z", run_in("Fallback A"), &build), &faces);
}

/// Hangul, kana and a Han character, each in a run of its own language, are drawn in
/// the face that carries them by the same rule (CJK equality): `Hang`, `Jpan`, `Hant`,
/// and `Hans`, whose run draws the one Han character the fixture carries.
#[test]
fn a_cjk_character_names_its_face_alike_in_every_script() {
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let paired = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    for (text, lang) in [
        ("x한", "ko-KR"),
        ("xか", "ja-JP"),
        ("x漢", "zh-TW"),
        ("x漢", "zh-CN"),
    ] {
        let props = RunProperties {
            lang: Some(lang.to_owned()),
            ..run_in("Fallback A")
        };
        assert_drawn_in(&placed_line(text, props, &paired), &[&trio.a, &trio.c]);
    }
}

/// A base letter and a combining mark are one cluster: both glyphs stand on the base
/// character, the mark character names the face and no glyph, and the mark is placed
/// past the base's advance less what the face moves it back by.
#[test]
fn a_clusters_glyphs_stand_on_its_first_character() {
    let trio = trio();
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let paired = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let line = placed_line("e\u{301}x", run_in("Fallback A"), &paired);
    assert_eq!(line.len(), 3);
    let base = line[0].drawn.as_ref().expect("e is drawn");
    assert_eq!(base.glyphs.len(), 2, "the base and the mark: {base:?}");
    assert_eq!(base.glyphs[0].id, trio.a.glyph_index('e').unwrap().0);
    assert_eq!(base.glyphs[1].id, trio.a.glyph_index('\u{301}').unwrap().0);
    let mark = line[1].drawn.as_ref().expect("the mark is drawn");
    assert!(mark.face.same_face(&trio.a));
    assert!(mark.glyphs.is_empty());
    // The glyphs of a cluster stand where the pen leaves them, past the glyphs before
    // them in the cluster, plus their own offsets.
    let shaped = typecore_font::shape(&trio.a, "e\u{301}", ShapeOptions::default());
    assert_eq!(shaped.len(), 2);
    let scale = SIZE_PT * (96.0 / 72.0) / f64::from(trio.a.units_per_em());
    let at = |k: usize| {
        let pen: f64 = shaped[..k]
            .iter()
            .map(|g| typecore_font::glyph_advance_px(g, scale))
            .sum();
        pen + f64::from(shaped[k].x_offset) * scale
    };
    assert!((base.glyphs[0].x - at(0)).abs() < 1e-9);
    assert!((base.glyphs[1].x - at(1)).abs() < 1e-9);
    assert!(
        base.glyphs[1].x > 0.0,
        "the premise: the mark stands past the base"
    );
    // Every cluster's glyphs together advance what its characters advance.
    let drawn: f64 = base.glyphs.iter().map(|g| g.advance).sum();
    assert!((drawn - (line[0].advance + line[1].advance)).abs() < 1e-9);
    assert!((line[2].x - drawn).abs() < 1e-9);
}

/// The advances a measurer answers with its glyphs are its advances.
#[test]
fn a_runs_glyphs_come_with_the_advances_that_place_them() {
    let trio = trio();
    let chain = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let paired = PairedTextMeasurer::new(&chain, &script_fonts, &mapping, CjkPlatform::Other);
    let build = OpentypeTextMeasurer::with_resolver(resolver(&trio, Vec::new()), Vec::new());
    let props = run_in("Fallback A");
    for measurer in [&paired as &dyn TextMeasurer, &build] {
        for text in ["x#y한z", "e\u{301}xか漢", "ก x"] {
            let glyphs =
                measurer.measure_run_glyphs(text, SIZE_PT, FontStyle::default(), &props, None);
            let advances =
                measurer.measure_run_advances(text, SIZE_PT, FontStyle::default(), &props, None);
            assert_eq!(glyphs.advances, advances, "{text}");
            assert_eq!(glyphs.glyphs.len(), text.chars().count(), "{text}");
        }
    }
}

/// A measurer wrapping another (the layout's memo, a vertical body's columns) names the
/// glyphs the one it wraps names.
#[test]
fn a_wrapping_measurer_names_the_glyphs_of_the_one_it_wraps() {
    let trio = trio();
    let props = run_in("Fallback A");
    let build = || OpentypeTextMeasurer::with_resolver(resolver(&trio, Vec::new()), Vec::new());
    let inner = build();
    let want = inner.measure_run_glyphs("x#y한z", SIZE_PT, FontStyle::default(), &props, None);
    assert!(want.glyphs.iter().all(Option::is_some));
    let memo = typecore_font::MemoisingMeasurer::new(Box::new(build()));
    let columns = typecore_font::ColumnMeasurer::new(&inner);
    for wrapper in [&memo as &dyn TextMeasurer, &columns] {
        let got = wrapper.measure_run_glyphs("x#y한z", SIZE_PT, FontStyle::default(), &props, None);
        assert_eq!(got, want);
    }
}
