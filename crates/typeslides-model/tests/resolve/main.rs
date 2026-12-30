//! The inheritance resolver against decks written as XML parts: each case states a chain
//! and checks the effective value and the stage that set it.

use crate::common;
mod frames;
mod page_masters;
mod pairs;
mod tables_and_fonts;

use common::*;
use typecore_model::resolve::RunFill;
use typecore_model::resolve::Typeface;
use typecore_model::resolve::{Applied, DefaultRule, Source};
use typecore_model::schema::a;
use typecore_ooxml::value::{Emu, FontSize, TextPoint};
use typeslides_model::deck::Deck;
use typeslides_model::read_part;
use typeslides_model::resolve::stage;
use typeslides_model::resolve::{MasterTextStyle, Placed, ResolveError, Scope};
use typeslides_model::schema::p;

/// The first run of the slide's first shape, resolved.
fn first_run(
    deck: &Deck,
) -> (
    typecore_model::resolve::AppliedParagraph<'_>,
    typecore_model::resolve::AppliedRun<'_>,
) {
    let scope = Scope::slide(deck, 0).unwrap();
    let shape = slide_shapes(deck)[0];
    let chain = scope.shape_text(shape);
    let para = &shape.tx_body.as_deref().unwrap().p[0];
    let applied = chain.paragraph(para);
    let r_pr = match &para.choice[0] {
        a::TextParagraphChoiceChoice::R(r) => r.r_pr.as_deref(),
        _ => None,
    };
    let run = chain.run_properties(&applied, r_pr);
    (applied, run)
}

fn value<'a, T: Clone>(v: &Option<Applied<'a, T>>) -> Option<(T, Source<'a>)> {
    v.as_ref().map(|a| (a.value.clone(), a.source))
}

/// A run's Latin face, which every run has.
fn latin<'a>(run: &typecore_model::resolve::AppliedRun<'a>) -> (Typeface<'a>, Source<'a>) {
    (run.latin.value, run.latin.source)
}

const TITLE_PH: &str = r#"<p:ph type="title"/>"#;
const MEASURED: Source<'static> = Source::Default(DefaultRule::Measured);

#[test]
fn alignment_falls_back_to_left_when_the_chain_states_none() {
    let deck = Fixture {
        slide: sp(2, "", "", Some(&body("", "", ONE_RUN))),
        default_text_style: Some(String::new()),
        ..Fixture::default()
    }
    .deck();
    let (para, _) = first_run(&deck);
    assert_eq!(para.algn.value, a::TextAlignType::L);
    assert_eq!(para.algn.source, Source::Default(DefaultRule::Schema));
}

#[test]
fn a_run_takes_its_size_from_the_master_placeholder_through_a_layout_stating_none() {
    let deck = Fixture {
        master: sp(
            2,
            TITLE_PH,
            "",
            Some(&body(
                "",
                r#"<a:lvl1pPr><a:defRPr sz="4400" kern="1200"/></a:lvl1pPr>"#,
                "<a:p/>",
            )),
        ),
        layout: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        slide: sp(2, TITLE_PH, "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let (_, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(4400), stage::master("m"))));
    assert_eq!(value(&run.kern), Some((1200, stage::master("m"))));
}

/// A paragraph's own `a:defRPr` gives a run stating none its size, typeface and language,
/// over the body's list style, and a run's own value wins over it: PowerPoint 16.114 for Mac
/// drew such runs at 32 pt over a list style's 10 pt, in Times New Roman and with `‘ “` in
/// the slot the paragraph's language gives them (TypeCORE's `testing/powerpoint-probes/east-asian-slot`,
/// `paragraph`).
#[test]
fn a_paragraphs_default_run_properties_stand_between_the_run_and_the_list_style() {
    let paragraph = |run: &str| {
        format!(
            r#"<a:p><a:pPr><a:defRPr sz="3200" lang="ko-KR"><a:latin typeface="Times New Roman"/></a:defRPr></a:pPr><a:r>{run}<a:t>x</a:t></a:r></a:p>"#
        )
    };
    let list = r#"<a:lvl1pPr><a:defRPr sz="1000" lang="en-US"><a:latin typeface="Arial"/></a:defRPr></a:lvl1pPr>"#;
    let deck = Fixture {
        slide: sp(2, "", "", Some(&body("", list, &paragraph("<a:rPr/>")))),
        ..Fixture::default()
    }
    .deck();
    let (_, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(3200), Source::Own)));
    assert_eq!(value(&run.lang), Some(("ko-KR", Source::Own)));
    assert_eq!(
        latin(&run),
        (Typeface::Named("Times New Roman"), Source::Own)
    );
    let deck = Fixture {
        slide: sp(
            2,
            "",
            "",
            Some(&body(
                "",
                list,
                &paragraph(r#"<a:rPr sz="1400" lang="en-US"/>"#),
            )),
        ),
        ..Fixture::default()
    }
    .deck();
    let (_, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(1400), Source::Own)));
    assert_eq!(value(&run.lang), Some(("en-US", Source::Own)));
}

#[test]
fn the_layout_outranks_the_master_and_the_shapes_own_list_style_outranks_both() {
    let master = sp(
        2,
        TITLE_PH,
        "",
        Some(&body(
            "",
            r#"<a:lvl1pPr algn="r"><a:defRPr sz="4400" b="1"/></a:lvl1pPr>"#,
            "<a:p/>",
        )),
    );
    let layout = sp(
        2,
        TITLE_PH,
        "",
        Some(&body(
            "",
            r#"<a:lvl1pPr><a:defRPr sz="3200"/></a:lvl1pPr>"#,
            "<a:p/>",
        )),
    );
    let deck = Fixture {
        master: master.clone(),
        layout: layout.clone(),
        slide: sp(
            2,
            TITLE_PH,
            "",
            Some(&body("", r#"<a:lvl1pPr algn="ctr"/>"#, ONE_RUN)),
        ),
        ..Fixture::default()
    }
    .deck();
    let (para, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(3200), stage::layout("l"))));
    assert_eq!(value(&run.b), Some((true, stage::master("m"))));
    assert_eq!(para.algn.value, a::TextAlignType::Ctr);
    assert_eq!(para.algn.source, Source::ListStyle);
}

#[test]
fn a_centred_title_takes_the_master_title_and_its_text_style() {
    let deck = Fixture {
        master: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        tx_styles: r#"<p:titleStyle><a:lvl1pPr algn="ctr"><a:defRPr sz="4000"/></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2800"/></a:lvl1pPr></p:bodyStyle>"#.into(),
        layout: sp(2, r#"<p:ph type="ctrTitle"/>"#, "", Some(&body("", "", "<a:p/>"))),
        slide: sp(2, r#"<p:ph type="ctrTitle"/>"#, "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let (para, run) = first_run(&deck);
    let title = stage::master_text_style("m", MasterTextStyle::Title);
    assert_eq!(value(&run.sz), Some((FontSize(4000), title)));
    assert_eq!(para.algn.source, title);
}

/// A text box and a date, a footer and a slide number take the presentation's default text style
/// and nothing of the master's other style: PowerPoint 16.114 drew them so with both styles
/// stated and with either of them missing (`testing/powerpoint-probes/text-styles`, `other-*`,
/// `placeholder-pairs`, `last`).
#[test]
fn a_shape_that_is_no_title_or_body_takes_the_presentations_default_text_style_alone() {
    const OTHER: &str = r#"<p:otherStyle><a:lvl1pPr algn="just" marL="300000"><a:defRPr sz="1400" i="1"/></a:lvl1pPr></p:otherStyle>"#;
    for ph in [
        "",
        r#"<p:ph type="dt" idx="10"/>"#,
        r#"<p:ph type="ftr" idx="11"/>"#,
        r#"<p:ph type="sldNum" idx="12"/>"#,
    ] {
        let deck = |default: Option<&str>| {
            let held = sp(2, ph, "", Some(&body("", "", ONE_RUN)));
            Fixture {
                master: held.clone(),
                tx_styles: OTHER.into(),
                layout: held.clone(),
                slide: held,
                default_text_style: default.map(str::to_owned),
                ..Fixture::default()
            }
            .deck()
        };
        let stated = deck(Some(
            r#"<a:lvl1pPr algn="r"><a:defRPr sz="1600"/></a:lvl1pPr>"#,
        ));
        let (para, run) = first_run(&stated);
        let default = stage::presentation_default();
        assert_eq!(
            (para.algn.value, para.algn.source),
            (a::TextAlignType::R, default)
        );
        assert_eq!(value(&run.sz), Some((FontSize(1600), default)));
        assert_eq!((para.mar_l, run.i), (None, None), "{ph}");

        let missing = deck(None);
        let (para, run) = first_run(&missing);
        assert_eq!(
            (para.algn.value, para.algn.source),
            (a::TextAlignType::L, MEASURED)
        );
        assert_eq!(value(&run.sz), Some((FontSize(1800), MEASURED)));
        assert_eq!(value(&para.mar_l), Some((Emu(0), MEASURED)));
        assert_eq!(run.i, None, "{ph}");
    }
}

/// A default text style that is stated is the whole style, also when it states a language alone
/// or nothing.
#[test]
fn a_stated_default_text_style_says_by_its_silence_what_it_leaves_out() {
    for stated in ["", r#"<a:defPPr><a:defRPr lang="ko-KR"/></a:defPPr>"#] {
        let deck = Fixture {
            slide: sp(
                2,
                "",
                "",
                Some(&body(
                    "",
                    "",
                    r#"<a:p><a:pPr lvl="1"/><a:r><a:t>x</a:t></a:r></a:p>"#,
                )),
            ),
            default_text_style: Some(stated.into()),
            ..Fixture::default()
        }
        .deck();
        let (para, run) = first_run(&deck);
        assert_eq!(
            latin(&run),
            (Typeface::Named("Arial"), MEASURED),
            "{stated}"
        );
        assert!(
            run.sz.is_none() && run.fill.is_none() && run.kern.is_none(),
            "{stated}"
        );
        assert!(
            para.mar_l.is_none() && para.latin_ln_brk.is_none(),
            "{stated}"
        );
        assert_eq!(para.algn.value, a::TextAlignType::L);
    }
}

/// A body placeholder on every part under a master stating only a title style, and a text box,
/// in a presentation whose default text style is 16 pt.
fn without_body_style(slide: &str) -> Deck {
    let ph = r#"<p:ph type="body" idx="1"/>"#;
    Fixture {
        master: sp(2, ph, "", Some(&body("", "", "<a:p/>"))),
        tx_styles: r#"<p:titleStyle><a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr></p:titleStyle>"#
            .into(),
        layout: sp(2, ph, "", Some(&body("", "", "<a:p/>"))),
        slide: slide.into(),
        default_text_style: Some(r#"<a:lvl1pPr marL="0"><a:defRPr sz="1600"/></a:lvl1pPr><a:lvl2pPr marL="457200"><a:defRPr sz="1300"/></a:lvl2pPr>"#.into()),
        ..Fixture::default()
    }
    .deck()
}

#[test]
fn a_body_placeholder_under_a_master_without_a_body_style_takes_the_built_in_one() {
    let deck = without_body_style(&sp(
        2,
        r#"<p:ph type="body" idx="1"/>"#,
        "",
        Some(&body(
            "",
            "",
            r#"<a:p><a:pPr lvl="1"/><a:r><a:t>x</a:t></a:r></a:p>"#,
        )),
    ));
    let (para, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(2400), MEASURED)));
    assert_eq!(value(&para.mar_l), Some((Emu(685_800), MEASURED)));
    assert_eq!(value(&para.indent), Some((Emu(-228_600), MEASURED)));
    match para.bullet.as_ref().map(|b| (&b.value, b.source)) {
        Some((a::TextParagraphPropertiesChoice4Choice::BuChar(c), MEASURED)) => {
            assert_eq!(c.char.as_deref(), Some("•"))
        }
        other => panic!("expected the built-in bullet, got {other:?}"),
    }
}

#[test]
fn a_text_box_under_a_master_without_a_body_style_keeps_the_presentation_default() {
    let deck = without_body_style(&sp(2, "", "", Some(&body("", "", ONE_RUN))));
    let (para, run) = first_run(&deck);
    assert_eq!(
        value(&run.sz),
        Some((FontSize(1600), stage::presentation_default()))
    );
    assert!(para.bullet.is_none());
}

#[test]
fn a_title_under_a_master_without_a_title_style_takes_the_built_in_one() {
    let deck = Fixture {
        master: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        layout: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        slide: sp(2, TITLE_PH, "", Some(&body("", "", ONE_RUN))),
        default_text_style: Some(r#"<a:lvl1pPr><a:defRPr sz="1600"/></a:lvl1pPr>"#.into()),
        ..Fixture::default()
    }
    .deck();
    let (para, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(4400), MEASURED)));
    assert!(matches!(
        para.bullet.as_ref().map(|b| &b.value),
        Some(a::TextParagraphPropertiesChoice4Choice::BuNone(_))
    ));
}

/// A body placeholder on every part, holding one paragraph at `level`, under a master whose
/// text styles are `tx_styles`, in a presentation whose default text style is 16 and 13 pt.
fn body_under(tx_styles: &str, level: u32) -> Deck {
    let ph = r#"<p:ph type="body" idx="1"/>"#;
    let paragraph = format!(r#"<a:p><a:pPr lvl="{level}"/><a:r><a:t>x</a:t></a:r></a:p>"#);
    Fixture {
        master: sp(2, ph, "", Some(&body("", "", "<a:p/>"))),
        tx_styles: tx_styles.into(),
        layout: sp(2, ph, "", Some(&body("", "", "<a:p/>"))),
        slide: sp(2, ph, "", Some(&body("", "", &paragraph))),
        default_text_style: Some(r#"<a:lvl1pPr marL="0"><a:buChar char="-"/><a:defRPr sz="1600"/></a:lvl1pPr><a:lvl2pPr marL="457200"><a:defRPr sz="1300"/></a:lvl2pPr>"#.into()),
        ..Fixture::default()
    }
    .deck()
}

/// A body style stating some levels stands for the whole style: the levels it leaves out take
/// neither the built-in body style nor the presentation's default text style, as PowerPoint
/// 16.114 drew them (18 pt, no bullet, no margin).
#[test]
fn a_body_style_stating_one_level_leaves_the_others_to_the_schema() {
    let partial = r#"<p:bodyStyle><a:lvl1pPr><a:defRPr sz="3200"/></a:lvl1pPr></p:bodyStyle>"#;
    let deck = body_under(partial, 0);
    let (para, run) = first_run(&deck);
    assert_eq!(value(&run.sz).map(|(v, _)| v), Some(FontSize(3200)));
    assert_eq!(latin(&run), (Typeface::Named("Arial"), MEASURED));
    assert!(run.kern.is_none() && run.fill.is_none());
    assert!(para.latin_ln_brk.is_none());
    assert!(para.bullet.is_none(), "{:?}", para.bullet);
    let deck = body_under(partial, 1);
    let (para, run) = first_run(&deck);
    assert_eq!(run.sz, None);
    assert_eq!(para.mar_l, None);
    assert!(para.bullet.is_none(), "{:?}", para.bullet);
}

/// An empty title or body style is stated: the placeholder takes neither the built-in style
/// nor the presentation's default text style. An empty `p:txStyles` states none, so the
/// built-in styles apply.
#[test]
fn an_empty_style_is_stated_and_an_empty_tx_styles_is_not() {
    let empty = "<p:titleStyle/><p:bodyStyle/><p:otherStyle/>";
    let deck = body_under(empty, 0);
    let (para, run) = first_run(&deck);
    assert_eq!(run.sz, None);
    assert!(para.bullet.is_none(), "{:?}", para.bullet);
    let deck = body_under("", 0);
    let (_, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(2800), MEASURED)));
}

#[test]
fn a_text_box_under_a_master_and_presentation_without_styles_indents_each_level() {
    let deck = Fixture {
        slide: sp(
            2,
            "",
            "",
            Some(&body(
                "",
                "",
                r#"<a:p><a:pPr lvl="2"/><a:r><a:t>x</a:t></a:r></a:p>"#,
            )),
        ),
        ..Fixture::default()
    }
    .deck();
    let (para, _) = first_run(&deck);
    assert_eq!(value(&para.mar_l), Some((Emu(914_400), MEASURED)));
}

#[test]
fn the_master_is_matched_by_type_and_never_by_idx() {
    // SlideGlance 1 corpus `lecture-en` slide 7: a slide body numbered 2 under a master
    // whose date placeholder is numbered 2 takes the master's body style.
    let deck = Fixture {
        master: [
            sp(
                2,
                r#"<p:ph type="dt" idx="2"/>"#,
                "",
                Some(&body(
                    "",
                    r#"<a:lvl1pPr><a:defRPr sz="1200" i="1"/></a:lvl1pPr>"#,
                    "<a:p/>",
                )),
            ),
            sp(
                3,
                r#"<p:ph type="body" idx="1"/>"#,
                "",
                Some(&body(
                    "",
                    r#"<a:lvl1pPr><a:defRPr sz="2800" cap="all" spc="-50"/></a:lvl1pPr>"#,
                    "<a:p/>",
                )),
            ),
        ]
        .concat(),
        layout: sp(2, r#"<p:ph idx="2"/>"#, "", Some(&body("", "", "<a:p/>"))),
        slide: sp(2, r#"<p:ph idx="2"/>"#, "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let (_, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(2800), stage::master("m"))));
    assert_eq!(
        value(&run.cap),
        Some((a::TextCapsType::All, stage::master("m")))
    );
    assert_eq!(value(&run.spc), Some((TextPoint(-50), stage::master("m"))));
    assert_eq!(run.i, None);
}

#[test]
fn a_master_placeholder_inside_a_group_is_paired() {
    let grouped = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}</p:grpSp>"#,
        sp(
            2,
            TITLE_PH,
            "",
            Some(&body(
                "",
                r#"<a:lvl1pPr><a:defRPr sz="5000"/></a:lvl1pPr>"#,
                "<a:p/>"
            ))
        )
    );
    let deck = Fixture {
        master: grouped,
        layout: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        slide: sp(2, TITLE_PH, "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let (_, run) = first_run(&deck);
    assert_eq!(value(&run.sz), Some((FontSize(5000), stage::master("m"))));
}

#[test]
fn a_paired_placeholder_without_a_body_leaves_the_master_text_style() {
    // testing/powerpoint-probes/placeholder-pairs, `bodiless`.
    let tx_styles = r#"<p:titleStyle><a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr></p:titleStyle>"#;
    let default = r#"<a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr>"#;
    let case = |master_body: bool, layout_body: bool| {
        let deck = Fixture {
            master: sp(
                2,
                TITLE_PH,
                "",
                master_body.then(|| body("", "", "<a:p/>")).as_deref(),
            ),
            layout: sp(
                2,
                TITLE_PH,
                "",
                layout_body.then(|| body("", "", "<a:p/>")).as_deref(),
            ),
            slide: sp(2, TITLE_PH, "", Some(&body("", "", ONE_RUN))),
            tx_styles: tx_styles.into(),
            default_text_style: Some(default.into()),
            ..Fixture::default()
        }
        .deck();
        let (_, run) = first_run(&deck);
        run.sz.map(|s| s.value)
    };
    for (master, layout) in [(true, true), (true, false), (false, true), (false, false)] {
        assert_eq!(case(master, layout), Some(FontSize(4000)));
    }
}

fn bullet_case(layout_lvl: &str, master_lvl: &str, own: &str) -> Deck {
    Fixture {
        master: sp(
            2,
            r#"<p:ph type="body" idx="1"/>"#,
            "",
            Some(&body(
                "",
                &format!("<a:lvl1pPr>{master_lvl}</a:lvl1pPr>"),
                "<a:p/>",
            )),
        ),
        layout: sp(
            2,
            r#"<p:ph type="body" idx="1"/>"#,
            "",
            Some(&body(
                "",
                &format!("<a:lvl1pPr>{layout_lvl}</a:lvl1pPr>"),
                "<a:p/>",
            )),
        ),
        slide: sp(
            2,
            r#"<p:ph type="body" idx="1"/>"#,
            "",
            Some(&body(
                "",
                "",
                &format!("<a:p><a:pPr>{own}</a:pPr><a:r><a:t>x</a:t></a:r></a:p>"),
            )),
        ),
        ..Fixture::default()
    }
    .deck()
}

const MASTER_BULLET: &str = r#"<a:buClr><a:srgbClr val="FF0000"/></a:buClr><a:buSzPct val="80000"/><a:buFont typeface="Arial"/><a:buChar char="•"/>"#;

#[test]
fn a_visible_bullet_inherits_colour_size_and_face() {
    let deck = bullet_case("", MASTER_BULLET, "");
    let (para, _) = first_run(&deck);
    assert!(matches!(
        para.bullet.as_ref().unwrap().value,
        a::TextParagraphPropertiesChoice4Choice::BuChar(_)
    ));
    assert!(matches!(
        para.bullet_color.as_ref().unwrap().value,
        a::TextParagraphPropertiesChoiceChoice::BuClr(_)
    ));
    assert!(matches!(
        para.bullet_size.as_ref().unwrap().value,
        a::TextParagraphPropertiesChoice2Choice::BuSzPct(_)
    ));
    assert!(matches!(
        para.bullet_font.as_ref().unwrap().value,
        a::TextParagraphPropertiesChoice3Choice::BuFont(_)
    ));
    assert_eq!(para.bullet_color.unwrap().source, stage::master("m"));
}

#[test]
fn no_bullet_inherits_no_colour_size_or_face() {
    let deck = bullet_case("<a:buNone/>", MASTER_BULLET, "");
    let (para, _) = first_run(&deck);
    assert_eq!(para.bullet.as_ref().unwrap().source, stage::layout("l"));
    assert_eq!(para.bullet_color, None);
    assert_eq!(para.bullet_size, None);
    assert_eq!(para.bullet_font, None);
}

#[test]
fn follow_text_on_the_layout_stops_the_masters_bullet_colour_size_and_face() {
    let deck = bullet_case("<a:buClrTx/><a:buSzTx/><a:buFontTx/>", MASTER_BULLET, "");
    let (para, _) = first_run(&deck);
    assert!(matches!(
        para.bullet_color.as_ref().unwrap().value,
        a::TextParagraphPropertiesChoiceChoice::BuClrTx(_)
    ));
    assert!(matches!(
        para.bullet_size.as_ref().unwrap().value,
        a::TextParagraphPropertiesChoice2Choice::BuSzTx(_)
    ));
    assert!(matches!(
        para.bullet_font.as_ref().unwrap().value,
        a::TextParagraphPropertiesChoice3Choice::BuFontTx(_)
    ));
    assert_eq!(para.bullet_color.unwrap().source, stage::layout("l"));
}

#[test]
fn follow_text_on_the_paragraph_itself_stops_the_whole_chain() {
    let deck = bullet_case("", MASTER_BULLET, "<a:buClrTx/>");
    let (para, _) = first_run(&deck);
    let color = para.bullet_color.unwrap();
    assert!(matches!(
        color.value,
        a::TextParagraphPropertiesChoiceChoice::BuClrTx(_)
    ));
    assert_eq!(color.source, Source::Own);
}

#[test]
fn the_paragraph_level_picks_the_list_level() {
    let deck = Fixture {
        slide: sp(
            2,
            "",
            "",
            Some(&body(
                "",
                r#"<a:lvl1pPr marL="0"/><a:lvl3pPr marL="914400"/>"#,
                r#"<a:p><a:pPr lvl="2"/><a:r><a:t>x</a:t></a:r></a:p>"#,
            )),
        ),
        ..Fixture::default()
    }
    .deck();
    let (para, _) = first_run(&deck);
    assert_eq!(para.level, 2);
    assert_eq!(value(&para.mar_l), Some((Emu(914400), Source::ListStyle)));
}
