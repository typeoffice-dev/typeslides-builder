//! Table cells, the table style's text style and the font references.

use super::*;
use typeslides_model::resolve::stage;

fn table_cell_run<'a>(
    deck: &'a Deck,
    region: Option<&'a a::TableStyleTextStyle>,
    cell: &'a a::TextBody,
) -> typecore_model::resolve::AppliedRun<'a> {
    let scope = Scope::slide(deck, 0).unwrap();
    let chain = scope.cell_text(Some(cell), region.as_slice());
    let para = chain.paragraph(&cell.p[0]);
    chain.run_properties(&para, None)
}

fn text_body(xml: &str) -> a::TextBody {
    read_part(format!("<a:txBody {NS}>{xml}</a:txBody>").as_bytes()).unwrap()
}

#[test]
fn a_table_cell_takes_the_other_style_and_the_presentation_default() {
    let deck = Fixture {
        tx_styles: r#"<p:otherStyle><a:lvl1pPr><a:defRPr sz="1400"/></a:lvl1pPr></p:otherStyle>"#.into(),
        default_text_style: Some(r#"<a:lvl1pPr><a:defRPr sz="1800"><a:latin typeface="Georgia"/></a:defRPr></a:lvl1pPr>"#.into()),
        ..Fixture::default()
    }
    .deck();
    let cell = text_body(&body("", "", ONE_RUN));
    let run = table_cell_run(&deck, None, &cell);
    let other = stage::master_text_style("m", MasterTextStyle::Other);
    assert_eq!(value(&run.sz), Some((FontSize(1400), other)));
    assert_eq!(
        value(&run.latin),
        Some((Typeface::Named("Georgia"), stage::presentation_default()))
    );
}

#[test]
fn the_table_styles_text_style_outranks_the_other_style() {
    let deck = Fixture {
        tx_styles: r#"<p:otherStyle><a:lvl1pPr><a:defRPr><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Georgia"/></a:defRPr></a:lvl1pPr></p:otherStyle>"#.into(),
        ..Fixture::default()
    }
    .deck();
    let region: a::TableStyleTextStyle = read_part(
        format!(r#"<a:tcTxStyle {NS} b="on"><a:fontRef idx="minor"/><a:schemeClr val="lt1"/></a:tcTxStyle>"#).as_bytes(),
    )
    .unwrap();
    let cell = text_body(&body("", "", ONE_RUN));
    let run = table_cell_run(&deck, Some(&region), &cell);
    assert_eq!(value(&run.b), Some((true, Source::TableStyle)));
    assert_eq!(
        value(&run.latin),
        Some((Typeface::Named("Calibri"), Source::TableStyle))
    );
    let fill = run.fill.unwrap();
    assert_eq!(fill.source, Source::TableStyle);
    assert!(matches!(
        fill.value,
        RunFill::Color(a::Color {
            choice: Some(a::ColorChoiceChoice::SchemeClr(_)),
            ..
        })
    ));
}

#[test]
fn without_the_presentation_style_a_shape_breaks_words_and_a_cell_keeps_them_whole() {
    let deck = Fixture {
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let (para, _) = first_run(&deck);
    assert_eq!(value(&para.latin_ln_brk), Some((true, MEASURED)));

    let cell = text_body(&body("", "", ONE_RUN));
    let scope = Scope::slide(&deck, 0).unwrap();
    let chain = scope.cell_text(Some(&cell), &[]);
    assert_eq!(chain.paragraph(&cell.p[0]).latin_ln_brk, None);

    let with_style = Fixture {
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        default_text_style: Some(r#"<a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr>"#.into()),
        ..Fixture::default()
    }
    .deck();
    assert_eq!(first_run(&with_style).0.latin_ln_brk, None);
}

#[test]
fn a_run_no_stage_kerns_kerns_from_12_pt_only_without_the_presentation_style() {
    let without = Fixture {
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    assert_eq!(value(&first_run(&without).1.kern), Some((1200, MEASURED)));

    let with = Fixture {
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        default_text_style: Some(r#"<a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr>"#.into()),
        ..Fixture::default()
    }
    .deck();
    assert_eq!(first_run(&with).1.kern, None);
}

#[test]
fn a_run_no_stage_names_a_latin_face_for_takes_the_theme_minor_font() {
    let deck = Fixture {
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    assert_eq!(
        value(&first_run(&deck).1.latin),
        Some((Typeface::Named("Calibri"), MEASURED))
    );

    let cell = text_body(&body("", "", ONE_RUN));
    assert_eq!(table_cell_run(&deck, None, &cell).latin, None);
}

#[test]
fn theme_tokens_resolve_and_an_empty_east_asian_slot_is_per_script() {
    let deck = Fixture {
        tx_styles: r#"<p:otherStyle><a:lvl1pPr><a:defRPr><a:latin typeface="+mj-lt"/><a:ea typeface="+mn-ea"/></a:defRPr></a:lvl1pPr></p:otherStyle>"#.into(),
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let (_, run) = first_run(&deck);
    assert_eq!(run.latin.unwrap().value, Typeface::Named("Calibri Light"));
    assert!(matches!(run.ea.unwrap().value, Typeface::ThemeScripts(_)));
}

#[test]
fn a_vietnamese_run_takes_the_themes_viet_entry_for_the_latin_slot() {
    let deck = Fixture {
        tx_styles: r#"<p:otherStyle><a:lvl1pPr><a:defRPr><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:otherStyle>"#.into(),
        slide: sp(2, "", "", Some(&body("", "", r#"<a:p><a:r><a:rPr lang="vi-VN"/><a:t>x</a:t></a:r></a:p>"#))),
        ..Fixture::default()
    }
    .deck();
    assert_eq!(
        first_run(&deck).1.latin.unwrap().value,
        Typeface::Named("Times New Roman")
    );
}

#[test]
fn the_font_reference_outranks_the_layout_for_face_and_colour() {
    let slide = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="t"/><p:cNvSpPr/><p:nvPr>{TITLE_PH}</p:nvPr></p:nvSpPr><p:spPr/><p:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="major"><a:schemeClr val="lt1"/></a:fontRef></p:style><p:txBody>{}</p:txBody></p:sp>"#,
        body("", "", ONE_RUN)
    );
    let deck = Fixture {
        master: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        layout: sp(2, TITLE_PH, "", Some(&body("", r#"<a:lvl1pPr><a:defRPr sz="3600"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="Georgia"/></a:defRPr></a:lvl1pPr>"#, "<a:p/>"))),
        slide,
        ..Fixture::default()
    }
    .deck();
    let (_, run) = first_run(&deck);
    assert_eq!(
        value(&run.latin),
        Some((Typeface::Named("Calibri Light"), Source::FontRef))
    );
    assert_eq!(run.fill.as_ref().unwrap().source, Source::FontRef);
    assert_eq!(value(&run.sz), Some((FontSize(3600), stage::layout("l"))));
}

/// The master's other style does not decide a text box's `latinLnBrk`: PowerPoint 16.113.4
/// for Mac broke words in text boxes of a deck whose other style states `0` and that carries
/// no default text style, and kept them whole for the shape's own `0` and a default text
/// style's `0` (`testing/powerpoint-probes/ppt-findings`, `latin-breaks-*`).
#[test]
fn a_text_boxs_word_breaking_skips_the_masters_other_style() {
    const OTHER_0: &str = r#"<p:otherStyle><a:lvl1pPr latinLnBrk="0"/></p:otherStyle>"#;
    let deck = |own: &str, default: Option<&str>| {
        Fixture {
            tx_styles: OTHER_0.into(),
            slide: sp(
                2,
                "",
                "",
                Some(&body(
                    "",
                    "",
                    &format!(r#"<a:p><a:pPr{own}/><a:r><a:t>x</a:t></a:r></a:p>"#),
                )),
            ),
            default_text_style: default.map(str::to_owned),
            ..Fixture::default()
        }
        .deck()
    };
    let unstated = deck("", None);
    assert_eq!(
        value(&first_run(&unstated).0.latin_ln_brk),
        Some((true, MEASURED))
    );
    let own = deck(r#" latinLnBrk="0""#, None);
    assert_eq!(
        value(&first_run(&own).0.latin_ln_brk),
        Some((false, Source::Own))
    );
    let default_0 = deck("", Some(r#"<a:lvl1pPr latinLnBrk="0"/>"#));
    assert_eq!(
        value(&first_run(&default_0).0.latin_ln_brk),
        Some((false, stage::presentation_default()))
    );
}
