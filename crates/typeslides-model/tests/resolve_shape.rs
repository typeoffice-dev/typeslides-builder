//! Shape properties through placeholders and the theme's formats; the color map, the
//! background and the master-shape switch through the parts.

use crate::common;

use common::*;
use std::sync::Arc;
use typecore_model::parts::ThemeOverride;
use typecore_model::resolve::{Effects, Fill};
use typecore_model::resolve::{Source, group_fill};
use typecore_model::schema::a;
use typeslides_model::deck::Deck;
use typeslides_model::element::presentation;
use typeslides_model::resolve::stage;
use typeslides_model::resolve::{Background, Scope};
use typeslides_model::schema::p;

const FMT: &str = concat!(
    r#"<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:fillStyleLst>"#,
    r#"<a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="dash"/></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>"#,
    r#"<a:effectStyleLst><a:effectStyle><a:effectLst><a:outerShdw blurRad="1"/></a:effectLst></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>"#,
    r#"<a:bgFillStyleLst><a:solidFill><a:srgbClr val="111111"/></a:solidFill><a:solidFill><a:srgbClr val="222222"/></a:solidFill><a:solidFill><a:srgbClr val="333333"/></a:solidFill></a:bgFillStyleLst>"#,
);

const STYLE: &str = r#"<p:style><a:lnRef idx="1"><a:schemeClr val="accent2"/></a:lnRef><a:fillRef idx="2"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="1"><a:schemeClr val="accent3"/></a:effectRef><a:fontRef idx="minor"/></p:style>"#;

const BODY_PH: &str = r#"<p:ph type="body" idx="1"/>"#;

/// A shape with a `p:style` after its `p:spPr`.
fn styled(id: u32, ph: &str, sp_pr: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="s{id}"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{sp_pr}</p:spPr>{STYLE}</p:sp>"#
    )
}

fn first(deck: &Deck) -> &p::Shape {
    slide_shapes(deck)[0]
}

fn solid_hex(fill: Fill<'_>) -> Option<String> {
    let Fill::Solid(s) = fill else { return None };
    match s.choice.as_ref()? {
        a::SolidColorFillPropertiesChoiceChoice::SrgbClr(c) => c.val.clone(),
        _ => Some("scheme".into()),
    }
}

#[test]
fn a_placeholder_takes_its_geometry_and_fill_from_its_layout_and_master() {
    let deck = Fixture {
        master: sp(
            2,
            BODY_PH,
            r#"<a:solidFill><a:srgbClr val="AA0000"/></a:solidFill>"#,
            None,
        ),
        layout: sp(
            2,
            BODY_PH,
            r#"<a:prstGeom prst="roundRect"><a:avLst/></a:prstGeom>"#,
            None,
        ),
        slide: sp(2, BODY_PH, "", None),
        fmt_scheme: Some(FMT.into()),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let applied = scope.shape_properties(first(&deck));
    let geometry = applied.geometry.unwrap();
    assert_eq!(geometry.source, stage::layout("l"));
    assert!(matches!(
        geometry.value,
        a::ShapePropertiesChoiceChoice::PrstGeom(_)
    ));
    let fill = applied.fill.unwrap();
    assert_eq!(fill.source, stage::master("m"));
    assert_eq!(solid_hex(fill.value.value).as_deref(), Some("AA0000"));
}

#[test]
fn a_style_reference_fills_lines_and_effects_from_the_theme_formats() {
    let deck = Fixture {
        slide: styled(2, "", r#"<a:ln w="25400"/>"#),
        fmt_scheme: Some(FMT.into()),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let applied = scope.shape_properties(first(&deck));

    let fill = applied.fill.unwrap();
    assert_eq!(fill.source, Source::Theme("m"));
    assert_eq!(solid_hex(fill.value.value).as_deref(), Some("00FF00"));
    assert!(matches!(
        fill.value.placeholder_color,
        Some(a::StyleMatrixReferenceChoiceChoice::SchemeClr(_))
    ));

    // The width is the shape's own; the fill and the dash are the theme line style's.
    let line = applied.line;
    assert_eq!(
        line.width.map(|w| (w.value, w.source)),
        Some((25_400, Source::Own))
    );
    let line_fill = line.fill.unwrap();
    assert_eq!(line_fill.source, Source::Theme("m"));
    assert!(line_fill.value.placeholder_color.is_some());
    assert_eq!(line.dash.unwrap().source, Source::Theme("m"));

    let effects = applied.effects.unwrap();
    assert_eq!(effects.source, Source::Theme("m"));
    let Effects::List(list) = effects.value.value else {
        panic!("an effect list")
    };
    assert!(list.outer_shdw.is_some());
}

#[test]
fn a_fill_reference_past_1000_takes_a_background_fill() {
    let deck = Fixture {
        layout_bg: r#"<p:bg><p:bgRef idx="1002"><a:schemeClr val="bg1"/></p:bgRef></p:bg>"#.into(),
        master_bg: r#"<p:bg><p:bgPr><a:solidFill><a:srgbClr val="ABCDEF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#.into(),
        fmt_scheme: Some(FMT.into()),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let bg = scope.background().unwrap();
    // The fill is the theme's, whichever part refers to it.
    assert_eq!(bg.source, Source::Theme("m"));
    let Background::Themed(themed) = bg.value else {
        panic!("a themed background")
    };
    assert_eq!(solid_hex(themed.value).as_deref(), Some("222222"));
    // The master's own background, seen from the master.
    let master = Scope::master(&deck, 0).unwrap().background().unwrap();
    assert_eq!(master.source, Source::Own);
    assert!(matches!(master.value, Background::Properties(_)));
}

#[test]
fn the_color_map_is_the_nearest_override_then_the_masters() {
    const OVERRIDE: &str = r#"<p:clrMapOvr><a:overrideClrMapping bg1="dk1" tx1="lt1" bg2="dk2" tx2="lt2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:clrMapOvr>"#;
    const MASTER_MAPPING: &str = r#"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>"#;
    let map = |slide: &str, layout: &str| {
        let deck = Fixture {
            slide_after: slide.into(),
            layout_after: layout.into(),
            ..Fixture::default()
        }
        .deck();
        let scope = Scope::slide(&deck, 0).unwrap();
        let m = scope.color_map().unwrap();
        (format!("{:?}", m.source), format!("{:?}", m.value.bg1))
    };
    assert_eq!(map(OVERRIDE, ""), ("Own".into(), "Some(Dk1)".into()));
    assert_eq!(
        map(MASTER_MAPPING, OVERRIDE),
        (format!("{:?}", stage::layout("l")), "Some(Dk1)".into())
    );
    assert_eq!(
        map(MASTER_MAPPING, ""),
        (format!("{:?}", stage::master("m")), "Some(Lt1)".into())
    );
}

#[test]
fn master_shapes_show_unless_the_slide_or_its_layout_says_not() {
    let shows = |slide: &str, layout: &str| {
        let deck = Fixture {
            slide_attrs: slide.into(),
            layout_attrs: layout.into(),
            ..Fixture::default()
        }
        .deck();
        let v = Scope::slide(&deck, 0).unwrap().shows_master_shapes();
        (v.value, format!("{:?}", v.source))
    };
    assert_eq!(shows("", ""), (true, "Default(Schema)".into()));
    assert_eq!(
        shows("", r#"showMasterSp="0""#),
        (false, format!("{:?}", stage::layout("l")))
    );
    assert_eq!(
        shows(r#"showMasterSp="1""#, r#"showMasterSp="0""#),
        (true, "Own".into())
    );
}

fn theme_override(major: &str, accent1: &str) -> ThemeOverride {
    let styles = typeslides_model::read_part(
        format!(
            r#"<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:clrScheme name="o"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="000000"/></a:dk2><a:lt2><a:srgbClr val="FFFFFF"/></a:lt2><a:accent1><a:srgbClr val="{accent1}"/></a:accent1><a:accent2><a:srgbClr val="000000"/></a:accent2><a:accent3><a:srgbClr val="000000"/></a:accent3><a:accent4><a:srgbClr val="000000"/></a:accent4><a:accent5><a:srgbClr val="000000"/></a:accent5><a:accent6><a:srgbClr val="000000"/></a:accent6><a:hlink><a:srgbClr val="000000"/></a:hlink><a:folHlink><a:srgbClr val="000000"/></a:folHlink></a:clrScheme><a:fontScheme name="o"><a:majorFont><a:latin typeface="{major}"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Georgia"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme></a:themeOverride>"#
        )
        .as_bytes(),
    )
    .unwrap();
    ThemeOverride {
        styles,
        rels: Vec::new(),
    }
}

fn major_and_accent(scope: &Scope<'_>) -> (Option<String>, Option<String>) {
    let major = scope
        .font_scheme()
        .and_then(|f| f.major_font.as_deref())
        .and_then(|f| f.latin.as_deref())
        .and_then(|l| l.typeface.clone());
    let accent = scope
        .color_scheme()
        .and_then(|c| c.accent1.as_deref())
        .and_then(|c| match c.choice.as_ref()? {
            a::Color2ChoiceChoice::SrgbClr(s) => s.val.clone(),
            _ => None,
        });
    (major, accent)
}

#[test]
fn a_slides_theme_override_comes_before_its_layouts_and_the_masters_theme() {
    let mut deck = Fixture::default().deck();
    let master = major_and_accent(&Scope::slide(&deck, 0).unwrap());
    assert_eq!(master.0.as_deref(), Some("Calibri Light"));

    deck.masters[0].layouts[0].theme_override = Some(theme_override("Impact", "111111"));
    assert_eq!(
        major_and_accent(&Scope::slide(&deck, 0).unwrap()),
        (Some("Impact".into()), Some("111111".into()))
    );
    // The layout sees its own override; the master never does.
    assert_eq!(
        major_and_accent(&Scope::layout(&deck, 0, 0).unwrap())
            .0
            .as_deref(),
        Some("Impact")
    );
    assert_eq!(major_and_accent(&Scope::master(&deck, 0).unwrap()), master);

    Arc::make_mut(&mut deck.slides[0]).theme_override = Some(theme_override("Verdana", "222222"));
    assert_eq!(
        major_and_accent(&Scope::slide(&deck, 0).unwrap()),
        (Some("Verdana".into()), Some("222222".into()))
    );
}

/// The shape tree's direct children of the first slide.
fn slide_tree(deck: &Deck) -> &p::GroupShape {
    deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap()
}

/// The style of a picture stands over the shape properties of the placeholder it pairs with
/// (PowerPoint 16.114, `testing/powerpoint-probes/theme-overrides`, `order`).
#[test]
fn a_picture_takes_its_fill_line_and_effects_from_its_style() {
    const PIC_PH: &str = r#"<p:ph type="pic" idx="3"/>"#;
    let picture = format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="4" name="p"/><p:cNvPicPr/><p:nvPr>{PIC_PH}</p:nvPr></p:nvPicPr><p:blipFill/><p:spPr><a:ln w="9525"/></p:spPr>{STYLE}</p:pic>"#
    );
    let deck = Fixture {
        layout: sp(
            3,
            PIC_PH,
            r#"<a:solidFill><a:srgbClr val="BB0000"/></a:solidFill>"#,
            None,
        ),
        slide: picture,
        fmt_scheme: Some(FMT.into()),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let p::GroupShapeChoiceChoice::Pic(pic) = &slide_tree(&deck).choice[0] else {
        panic!("a picture")
    };
    let applied = scope.picture_properties(pic);
    let fill = applied.fill.unwrap();
    assert_eq!(fill.source, Source::Theme("m"));
    assert_eq!(solid_hex(fill.value.value).as_deref(), Some("00FF00"));
    assert_eq!(
        applied.line.width.map(|w| (w.value, w.source)),
        Some((9_525, Source::Own))
    );
    let line_fill = applied.line.fill.unwrap();
    assert_eq!(line_fill.source, Source::Theme("m"));
    assert!(matches!(
        line_fill.value.placeholder_color,
        Some(a::StyleMatrixReferenceChoiceChoice::SchemeClr(_))
    ));
    let effects = applied.effects.unwrap();
    assert_eq!(effects.source, Source::Theme("m"));
    let Effects::List(list) = effects.value.value else {
        panic!("an effect list")
    };
    assert!(list.outer_shdw.is_some());
}

#[test]
fn a_connector_takes_its_line_from_its_style_and_keeps_its_own_arrow_ends() {
    let connector = format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="5" name="c"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom><a:ln><a:tailEnd type="triangle"/></a:ln></p:spPr>{STYLE}</p:cxnSp>"#
    );
    let deck = Fixture {
        slide: connector,
        fmt_scheme: Some(FMT.into()),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let p::GroupShapeChoiceChoice::CxnSp(cxn) = &slide_tree(&deck).choice[0] else {
        panic!("a connector")
    };
    let applied = scope.connector_properties(cxn);
    assert!(matches!(
        applied.geometry.map(|g| g.value),
        Some(a::ShapePropertiesChoiceChoice::PrstGeom(_))
    ));
    let line = applied.line;
    // `lnRef idx="1"`: the first line style's width and dash.
    assert_eq!(
        line.width.map(|w| (w.value, w.source)),
        Some((6_350, Source::Theme("m")))
    );
    assert_eq!(line.dash.unwrap().source, Source::Theme("m"));
    assert!(line.fill.unwrap().value.placeholder_color.is_some());
    assert_eq!(line.tail_end.unwrap().source, Source::Own);
    assert!(line.head_end.is_none());
    assert_eq!(applied.effects.unwrap().source, Source::Theme("m"));
}

/// A group whose fill is a solid fill, holding a group that fills from it, holding a
/// shape that fills from that.
#[test]
fn a_group_fill_is_the_nearest_enclosing_group_that_states_a_fill() {
    let group = |id: u32, grp_sp_pr: &str, children: &str| {
        format!(
            r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{id}" name="g{id}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{grp_sp_pr}</p:grpSpPr>{children}</p:grpSp>"#
        )
    };
    let leaf = sp(9, "", "<a:grpFill/>", None);
    let inner = group(8, "<a:grpFill/>", &leaf);
    let outer = group(
        7,
        r#"<a:solidFill><a:srgbClr val="00AA00"/></a:solidFill>"#,
        &inner,
    );
    let deck = Fixture {
        slide: outer,
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let root = slide_tree(&deck);
    let p::GroupShapeChoiceChoice::GrpSp(outer) = &root.choice[0] else {
        panic!("a group")
    };
    let p::GroupShapeChoiceChoice::GrpSp(inner) = &outer.choice[0] else {
        panic!("a group")
    };
    let p::GroupShapeChoiceChoice::Sp(leaf) = &inner.choice[0] else {
        panic!("a shape")
    };
    let own = scope.shape_properties(leaf).fill.unwrap();
    assert_eq!(own.value.value, Fill::Group);
    let ancestors = [
        presentation::group_view(inner),
        presentation::group_view(outer),
        presentation::group_view(root),
    ];
    let fill = group_fill(&ancestors).unwrap();
    assert_eq!(fill.source, Source::Group);
    assert_eq!(solid_hex(fill.value.value).as_deref(), Some("00AA00"));
    // The inner group alone states only `a:grpFill`, and the root states nothing.
    assert!(group_fill(&[ancestors[0], ancestors[2]]).is_none());
}
