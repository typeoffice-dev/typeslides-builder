//! The faces a placed line's characters advance in, and runs drawn in two faces.

use super::*;

/// The characters of a placed line stand where they are drawn: each
/// advances by its width in the face that carries it, so a caret after
/// `#` sits at A's `x` plus B's `#`, and the next character starts there.
#[test]
fn a_placed_lines_characters_advance_in_the_faces_that_carry_them() {
    use typecore_font::Kinsoku;
    use typecore_font::text_model::{Paragraph, ParagraphProperties, TextRun};
    use typecore_text::{BlockAnchor, BlockBox, line_glyphs, place_paragraphs};
    use typecore_units::Pt;

    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let paragraph = Paragraph {
        runs: vec![TextRun {
            text: "x#y한z".to_owned(),
            properties: RunProperties {
                font_size: Some(Pt::new(SIZE_PT)),
                ..run_in("Fallback A")
            },
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    };
    let paragraphs = [paragraph];
    let placed = place_paragraphs(
        &paragraphs,
        BlockBox {
            width: 2000.0,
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
        &measurer,
    );
    assert_eq!(placed.len(), 1, "one line");
    let glyphs = line_glyphs(&paragraphs[0], &placed[0].line, SIZE_PT, 1.0, &measurer);
    let widths = [
        advance(&trio.a, "x"),
        advance(&trio.b, "#"),
        advance(&trio.a, "y"),
        advance(&trio.c, "한"),
        advance(&trio.a, "z"),
    ];
    assert_eq!(glyphs.len(), widths.len());
    let mut x = 0.0;
    for (glyph, width) in glyphs.iter().zip(widths) {
        assert!(
            (glyph.x - x).abs() < 1e-6 && (glyph.advance - width).abs() < 1e-6,
            "character {} at {} advancing {}, want {x} advancing {width}",
            glyph.offset,
            glyph.x,
            glyph.advance
        );
        x += width;
    }
}

/// A small generator, seeded, so a failing string can be read back.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

/// Every piece of every mixed run: the pieces are contiguous, cover the
/// text and fall on grapheme boundaries; neighbours differ in face; each
/// piece's face carries its characters unless none does; the pieces'
/// advances sum to what the paired measurer measures the run at; and
/// the answer is the same when asked twice.
#[test]
fn every_mixed_run_splits_into_pieces_that_sum_to_its_width() {
    let trio = trio();
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let props = run_in("Fallback A");
    let alphabet = [
        "x", "y", "z", " ", "e", "\u{0301}", "#", "한", "か", "漢", "\u{0E01}", "\u{200D}",
    ];
    let mut random = Lcg(0x5EED);
    let mut checked = 0;
    for _ in 0..400 {
        let length = 1 + (random.next() % 12) as usize;
        let text: String = (0..length)
            .map(|_| alphabet[(random.next() % alphabet.len() as u64) as usize])
            .collect();
        let theme = script_fonts.fallback_for_run(&text, None, None);
        let mut summed = 0.0;
        for part in split_by_script(&text) {
            let Some(primary) = resolver.resolve("Fallback A") else {
                panic!("A resolves");
            };
            let faced = |text: &str| {
                typecore_font::faced_run_segment(
                    &resolver,
                    &primary,
                    &props,
                    part.script,
                    text,
                    &script_fonts,
                    theme,
                    ShapeOptions::default(),
                )
            };
            let first = faced(&part.text);
            let again = faced(&part.text);
            let boundaries: Vec<usize> = part
                .text
                .grapheme_indices(true)
                .map(|(at, _)| at)
                .chain(std::iter::once(part.text.len()))
                .collect();
            let pieces: Vec<_> = first.pieces_in_text_order().collect();
            let mut at = 0;
            for (index, piece) in pieces.iter().enumerate() {
                assert_eq!(piece.offset, at, "{text:?}: a gap or an overlap");
                assert!(
                    boundaries.contains(&piece.offset),
                    "{text:?}: a piece starts inside a cluster"
                );
                at += piece.text.len();
                if let Some(next) = pieces.get(index + 1) {
                    assert!(
                        !piece.face.same_face(next.face),
                        "{text:?}: two neighbouring pieces share a face"
                    );
                }
                let uncovered: Vec<&str> = first.uncovered().collect();
                for cluster in piece.text.graphemes(true) {
                    let drawn = cluster
                        .chars()
                        .filter(|ch| !matches!(ch, '\u{200D}'))
                        .all(|ch| piece.face.glyph_index(ch).is_some());
                    assert!(
                        drawn || uncovered.contains(&cluster),
                        "{text:?}: {cluster:?} is in a face that lacks it and is not named uncovered"
                    );
                }
            }
            assert_eq!(at, part.text.len(), "{text:?}: the pieces stop short");
            let views_again: Vec<_> = again.pieces_in_text_order().collect();
            assert_eq!(
                pieces.len(),
                views_again.len(),
                "{text:?}: asked twice, answered twice"
            );
            for (one, two) in pieces.iter().zip(&views_again) {
                assert!(one.face.same_face(two.face) && one.glyphs == two.glyphs);
            }
            summed += pieces
                .iter()
                .map(|piece| piece.advance_px(SIZE_PT))
                .sum::<f64>();
            checked += 1;
        }
        let measured =
            measurer.measure_run_width(&text, SIZE_PT, FontStyle::default(), &props, None);
        assert!(
            (measured - summed).abs() < 1e-9,
            "{text:?}: the pieces sum to {summed}, the measurer says {measured}"
        );
    }
    assert!(checked > 400, "the generator produced {checked} segments");
}

/// A run drawn in more than one face counts every face it draws in: a
/// Hangul, kana or Han letter face A lacks is drawn in C, so the run's
/// shares are A's and C's and its line takes the largest parts of the two,
/// for the four CJK scripts alike (CJK equality: `漢` stands for both
/// Chinese scripts, as one character serves `Hans` and `Hant`); a run A
/// carries whole counts A alone, and an equation's run its families'
/// ratio. The line's ratio and the block's first one read it, the
/// paragraph mark adding A, the run's Latin face; spaces and a line break
/// draw nothing and add no face.
#[test]
fn a_run_drawn_in_two_faces_counts_both_faces() {
    use typecore_font::text_model::{Paragraph, ParagraphProperties, TextRun};
    use typecore_text::text_block::{
        default_ascender_ratio_of, line_ascender_ratio, segment_ascender_ratio,
    };
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let props = run_in("Fallback A");
    let own = measurer.get_ascender_ratio(Some("Fallback A"), None);
    let a = DecorationMetrics::of_face(&trio.a).ascender_share();
    let c = DecorationMetrics::of_face(&trio.c).ascender_share();
    let both = line_ascender_ratio([a, c]).expect("two faces");
    assert!(
        (both - own).abs() > 1e-4,
        "the premise: A and C together set another ratio than A alone ({both} and {own})"
    );
    assert!((a - own).abs() < 1e-12, "A's share is its ratio");
    for letter in ['한', 'か', '漢'] {
        let text = format!("x{letter}y");
        assert_eq!(
            measurer.drawn_ascender_shares(&text, &props),
            vec![a, c],
            "{text}"
        );
        let line = [(text.clone(), props.clone())];
        assert!(
            (segment_ascender_ratio(&line, Some(&props), 1.0, &measurer) - both).abs() < 1e-12,
            "{text}"
        );
        let spaced = [(format!(" {text} \n"), props.clone())];
        assert!(
            (segment_ascender_ratio(&spaced, None, 1.0, &measurer) - both).abs() < 1e-12,
            "{text} between spaces"
        );
        let para = Paragraph {
            runs: vec![TextRun {
                text: text.clone(),
                properties: props.clone(),
                field_type: None,
            }],
            properties: ParagraphProperties::default(),
            end_para_run_properties: None,
        };
        assert!(
            (default_ascender_ratio_of(&[para], &measurer) - both).abs() < 1e-12,
            "{text}"
        );
    }
    assert_eq!(measurer.drawn_ascender_shares("xyz", &props), vec![a]);
    let line = [("xyz".to_owned(), props.clone())];
    assert!((segment_ascender_ratio(&line, Some(&props), 1.0, &measurer) - own).abs() < 1e-12);
    let equation = RunProperties {
        math: Some("<m:oMath/>".to_owned()),
        ..run_in("Fallback A")
    };
    assert_eq!(measurer.drawn_ascender_shares("x한y", &equation), vec![own]);
}

/// A highlight reaches as far as every face a run is drawn in: a Hangul,
/// kana or Han letter face A lacks is drawn in C, so the run's drawn
/// figures are A's and C's, in that order, for the four CJK scripts alike
/// (CJK equality: `漢` stands for both Chinese scripts, as one character
/// serves `Hans` and `Hant`), and a run A carries whole is A's alone.
#[test]
fn a_run_reaches_as_far_as_every_face_it_is_drawn_in() {
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let a = DecorationMetrics::of_face(&trio.a);
    let c = DecorationMetrics::of_face(&trio.c);
    assert_ne!(
        (a.highlight_above, a.highlight_below),
        (c.highlight_above, c.highlight_below),
        "the premise: A and C reach differently"
    );
    for letter in ['한', 'か', '漢'] {
        let text = format!("x{letter}y");
        let drawn = measurer.drawn_decoration_metrics(&text, &run_in("Fallback A"));
        assert_eq!(drawn, vec![a, c], "{text}");
    }
    assert_eq!(
        measurer.drawn_decoration_metrics("xyz", &run_in("Fallback A")),
        vec![a]
    );
}
