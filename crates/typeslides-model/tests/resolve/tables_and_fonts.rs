//! Table cells, the table style's text style and the font references.

use super::*;
use typecore_model::parts::Chart;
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

/// The scheme color a run is filled with.
fn scheme_color(run: &typecore_model::resolve::AppliedRun<'_>) -> Option<a::SchemeColorVal> {
    match &run.fill.as_ref()?.value {
        RunFill::Color(a::Color {
            choice: Some(a::ColorChoiceChoice::SchemeClr(slot)),
            ..
        }) => slot.val.clone(),
        _ => None,
    }
}

/// The words of a cell take the master's other style, but the theme's minor font in `tx1`
/// whatever face and color it states, and nothing of the presentation's default text style
/// (PowerPoint 16.114, `testing/powerpoint-probes/text-styles`, `cell-*`, `styled-*`).
#[test]
fn a_table_cell_takes_the_other_style_in_the_themes_minor_font() {
    let deck = Fixture {
        tx_styles: r#"<p:otherStyle><a:lvl1pPr algn="r"><a:defRPr sz="1400"><a:solidFill><a:schemeClr val="accent2"/></a:solidFill><a:latin typeface="Courier New"/></a:defRPr></a:lvl1pPr></p:otherStyle>"#.into(),
        default_text_style: Some(r#"<a:lvl1pPr><a:defRPr sz="1600" b="1"><a:latin typeface="Georgia"/></a:defRPr></a:lvl1pPr>"#.into()),
        ..Fixture::default()
    }
    .deck();
    let cell = text_body(&body("", "", ONE_RUN));
    let run = table_cell_run(&deck, None, &cell);
    let other = stage::master_text_style("m", MasterTextStyle::Other);
    assert_eq!(value(&run.sz), Some((FontSize(1400), other)));
    assert_eq!(run.b, None);
    assert_eq!(latin(&run), (Typeface::Named("Calibri"), MEASURED));
    assert_eq!(run.fill.as_ref().map(|f| f.source), Some(MEASURED));
    assert_eq!(scheme_color(&run), Some(a::SchemeColorVal::Tx1));
}

/// A master without an other style gives its cells the built-in one; one that states it, however
/// little, gives them that alone.
#[test]
fn a_cell_takes_the_built_in_other_style_only_where_the_master_states_none() {
    let cell = text_body(&body(
        "",
        "",
        r#"<a:p><a:pPr lvl="1"/><a:r><a:t>x</a:t></a:r></a:p>"#,
    ));
    let deck = |tx_styles: &str| {
        Fixture {
            tx_styles: tx_styles.into(),
            default_text_style: Some(
                r#"<a:lvl2pPr marL="9"><a:defRPr sz="1300"/></a:lvl2pPr>"#.into(),
            ),
            ..Fixture::default()
        }
        .deck()
    };
    let missing = deck("<p:titleStyle/>");
    let chain = Scope::slide(&missing, 0)
        .unwrap()
        .cell_text(Some(&cell), &[]);
    let para = chain.paragraph(&cell.p[0]);
    let run = chain.run_properties(&para, None);
    assert_eq!(value(&run.sz), Some((FontSize(1800), MEASURED)));
    assert_eq!(value(&para.mar_l), Some((Emu(457_200), MEASURED)));

    let empty = deck("<p:otherStyle/>");
    let chain = Scope::slide(&empty, 0).unwrap().cell_text(Some(&cell), &[]);
    let para = chain.paragraph(&cell.p[0]);
    let run = chain.run_properties(&para, None);
    assert!(run.sz.is_none() && run.kern.is_none() && para.mar_l.is_none());
    assert_eq!(latin(&run), (Typeface::Named("Calibri"), MEASURED));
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
        latin(&run),
        (Typeface::Named("Calibri"), Source::TableStyle)
    );
    assert_eq!(
        run.fill.as_ref().map(|f| f.source),
        Some(Source::TableStyle)
    );
    assert_eq!(scheme_color(&run), Some(a::SchemeColorVal::Lt1));
}

/// Whether the words of a shape and of a cell break inside a word and from which size they kern
/// is what the style each of them ends in says: the presentation's default text style for the
/// one, the master's other style for the other, the built-in levels where it is missing
/// (PowerPoint 16.114, `testing/powerpoint-probes/text-styles`, `words-*`, `breaks-*`).
#[test]
fn a_shape_and_a_cell_break_and_kern_words_by_the_style_each_ends_in() {
    const STATED: &str = r#"<a:lvl1pPr><a:defRPr sz="2000"/></a:lvl1pPr>"#;
    const BREAKING: &str = r#"<a:lvl1pPr latinLnBrk="1"><a:defRPr kern="900"/></a:lvl1pPr>"#;
    const WHOLE: &str = r#"<a:lvl1pPr latinLnBrk="0"><a:defRPr kern="0"/></a:lvl1pPr>"#;
    let cell = text_body(&body("", "", ONE_RUN));
    // What a style, stated or missing, says of breaks and kerning.
    let said = |style: Option<&str>, at: Source<'static>| match style {
        None => (Some((true, MEASURED)), Some((1200, MEASURED))),
        Some(STATED) => (None, None),
        Some(BREAKING) => (Some((true, at)), Some((900, at))),
        Some(_) => (Some((false, at)), Some((0, at))),
    };
    let styles = [None, Some(STATED), Some(BREAKING), Some(WHOLE)];
    for default in styles {
        for other in styles {
            let deck = Fixture {
                tx_styles: other.map_or(String::new(), |s| {
                    format!("<p:otherStyle>{s}</p:otherStyle>")
                }),
                slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
                default_text_style: default.map(str::to_owned),
                ..Fixture::default()
            }
            .deck();
            let (para, run) = first_run(&deck);
            assert_eq!(
                (value(&para.latin_ln_brk), value(&run.kern)),
                said(default, stage::presentation_default()),
                "a shape under {default:?} and {other:?}"
            );
            let chain = Scope::slide(&deck, 0).unwrap().cell_text(Some(&cell), &[]);
            let para = chain.paragraph(&cell.p[0]);
            let run = chain.run_properties(&para, None);
            assert_eq!(
                (value(&para.latin_ln_brk), value(&run.kern)),
                said(other, stage::master_text_style("m", MasterTextStyle::Other)),
                "a cell under {default:?} and {other:?}"
            );
        }
    }
}

/// The words of a shape over a chart break at any character and are not kerned, whatever the
/// presentation's default text style says (PowerPoint 16.114,
/// `testing/powerpoint-probes/theme-overrides`, `words-breaks`).
#[test]
fn words_over_a_chart_break_anywhere_and_are_not_kerned() {
    let deck = Fixture {
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        default_text_style: Some(
            r#"<a:lvl1pPr latinLnBrk="0"><a:defRPr kern="1200"/></a:lvl1pPr>"#.into(),
        ),
        ..Fixture::default()
    }
    .deck();
    let chart = Chart::default();
    let scope = Scope::slide(&deck, 0).unwrap().over_chart(&chart);
    let shape = slide_shapes(&deck)[0];
    let chain = scope.shape_text(shape);
    let para = chain.paragraph(&shape.tx_body.as_deref().unwrap().p[0]);
    let run = chain.run_properties(&para, None);
    assert_eq!(value(&para.latin_ln_brk), Some((true, MEASURED)));
    assert_eq!(value(&run.kern), None);
}

/// The words of a SmartArt and of a locked canvas take nothing of the presentation's default text
/// style nor of the master's other style, as a layout measures them and as a drawing holds them:
/// what they leave unsaid is plain, and a Latin word is kept whole (PowerPoint 16.114,
/// `testing/powerpoint-probes/text-styles`, `diagram` and `canvas`).
#[test]
fn words_of_a_smartart_or_a_canvas_take_no_text_style_of_the_deck() {
    const LOOK: &str = r#"<a:lvl1pPr marL="300000" algn="ctr" latinLnBrk="1"><a:defRPr sz="900" b="1" u="sng" kern="900"><a:solidFill><a:schemeClr val="accent3"/></a:solidFill><a:latin typeface="Impact"/></a:defRPr></a:lvl1pPr>"#;
    let node = text_body(&body("", "", ONE_RUN));
    for look in [None, Some(LOOK)] {
        let deck = Fixture {
            tx_styles: look.map_or(String::new(), |s| {
                format!("<p:otherStyle>{s}</p:otherStyle>")
            }),
            slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
            default_text_style: look.map(str::to_owned),
            ..Fixture::default()
        }
        .deck();
        let slide = Scope::slide(&deck, 0).unwrap();
        let shape = slide_shapes(&deck)[0];
        let drawn = slide.clone().in_frame();
        for (chain, body) in [
            (
                drawn.shape_text(shape),
                shape.tx_body.as_deref().expect("words"),
            ),
            (slide.diagram_text(&node), &node),
        ] {
            let para = chain.paragraph(&body.p[0]);
            let run = chain.run_properties(&para, None);
            assert_eq!(value(&para.latin_ln_brk), None, "{look:?}");
            assert_eq!(para.algn.source, Source::Default(DefaultRule::Schema));
            assert_eq!(value(&para.mar_l), None, "{look:?}");
            assert_eq!(value(&run.kern), None, "{look:?}");
            assert_eq!(value(&run.b), None, "{look:?}");
            assert_eq!(value(&run.u), None, "{look:?}");
            assert!(run.fill.is_none(), "{look:?}: {:?}", run.fill);
            assert_eq!(value(&run.sz), None, "{look:?}");
            assert_eq!(latin(&run), (Typeface::Named("Arial"), MEASURED));
        }
    }
}

/// A shape's own `latinLnBrk` outranks the default text style's.
#[test]
fn a_paragraphs_own_word_breaking_outranks_the_default_text_style() {
    let deck = Fixture {
        slide: sp(
            2,
            "",
            "",
            Some(&body(
                "",
                "",
                r#"<a:p><a:pPr latinLnBrk="0"/><a:r><a:t>x</a:t></a:r></a:p>"#,
            )),
        ),
        ..Fixture::default()
    }
    .deck();
    assert_eq!(
        value(&first_run(&deck).0.latin_ln_brk),
        Some((false, Source::Own))
    );
}

#[test]
fn theme_tokens_resolve_and_an_empty_east_asian_slot_is_per_script() {
    let deck = Fixture {
        default_text_style: Some(r#"<a:lvl1pPr><a:defRPr><a:latin typeface="+mj-lt"/><a:ea typeface="+mn-ea"/></a:defRPr></a:lvl1pPr>"#.into()),
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let (_, run) = first_run(&deck);
    assert_eq!(run.latin.value, Typeface::Named("Calibri Light"));
    assert!(matches!(run.ea.unwrap().value, Typeface::ThemeScripts(_)));
}

#[test]
fn a_vietnamese_run_takes_the_themes_viet_entry_for_the_latin_slot() {
    let deck = Fixture {
        default_text_style: Some(
            r#"<a:lvl1pPr><a:defRPr><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr>"#.into(),
        ),
        slide: sp(
            2,
            "",
            "",
            Some(&body(
                "",
                "",
                r#"<a:p><a:r><a:rPr lang="vi-VN"/><a:t>x</a:t></a:r></a:p>"#,
            )),
        ),
        ..Fixture::default()
    }
    .deck();
    assert_eq!(
        first_run(&deck).1.latin.value,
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
        latin(&run),
        (Typeface::Named("Calibri Light"), Source::FontRef)
    );
    assert_eq!(run.fill.as_ref().unwrap().source, Source::FontRef);
    assert_eq!(value(&run.sz), Some((FontSize(3600), stage::layout("l"))));
}
