//! A chart's text: its titles' typed runs, its labels' look, and their placement at a
//! point (SlideGlance 1's chart `rich.rs` tests).

use typecore_color::{ResolvedColor, Rgb};
use typecore_font::{FontStyle, HeuristicTextMeasurer, TextMeasurer};
use typecore_model::resolve::Palette;
use typecore_model::schema::a;
use typecore_text::chart::{
    ChartText, ChartTheme, TextLook, TitleKind, automatic_title_text, body_look,
    paragraph_default_pt, title_text,
};
use typecore_text::drawn::{
    label::Anchor, label::LabelRun, label::height, label::pitch, label::place,
};
use typecore_units::Pt;
use typeslides_model::deck::{Deck, Layout, Master, Slide};
use typeslides_model::read_part;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;

fn deck() -> Deck {
    let tree = r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>"#;
    let master: p::SlideMaster = read_part(
        format!(r#"<p:sldMaster {NS}>{tree}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:sldMaster>"#).as_bytes(),
    )
    .unwrap();
    let layout: p::SlideLayout =
        read_part(format!("<p:sldLayout {NS}>{tree}</p:sldLayout>").as_bytes()).unwrap();
    let slide: p::Slide = read_part(format!("<p:sld {NS}>{tree}</p:sld>").as_bytes()).unwrap();
    let slot = |name: &str, hex: &str| format!(r#"<a:{name}><a:srgbClr val="{hex}"/></a:{name}>"#);
    let scheme: String = [
        ("dk1", "C00000"),
        ("lt1", "FFFFFF"),
        ("dk2", "000000"),
        ("lt2", "FFFFFF"),
        ("accent1", "4472C4"),
        ("accent2", "ED7D31"),
        ("accent3", "A5A5A5"),
        ("accent4", "FFC000"),
        ("accent5", "5B9BD5"),
        ("accent6", "70AD47"),
        ("hlink", "000000"),
        ("folHlink", "000000"),
    ]
    .iter()
    .map(|(n, h)| slot(n, h))
    .collect();
    let theme: a::OfficeStyleSheet = read_part(
        format!(
            r#"<a:theme {NS} name="t"><a:themeElements><a:clrScheme name="c">{scheme}</a:clrScheme><a:fontScheme name="f"><a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Georgia"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#
        )
        .as_bytes(),
    )
    .unwrap();
    Deck {
        masters: vec![Master {
            key: "m".into(),
            master,
            theme,
            layouts: vec![Layout {
                key: "l".into(),
                layout,
                ..Layout::default()
            }],
            ..Master::default()
        }],
        slides: vec![Slide::shared(Slide {
            key: "s".into(),
            layout: "l".into(),
            slide,
            ..Slide::default()
        })],
        ..Deck::default()
    }
}

fn theme() -> ChartTheme {
    ChartTheme {
        minor_face: Some("Georgia".into()),
        minor_ea_face: None,
        text_color: ResolvedColor::opaque(Rgb::new(0xC0, 0, 0)),
        lang: None,
        space_size_pt: None,
    }
}

fn body(xml: &str) -> a::TextBody {
    read_part(
        format!(r#"<a:txBody xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:bodyPr/>{xml}</a:txBody>"#)
            .as_bytes(),
    )
    .unwrap()
}

/// A run's text, its size in pt, whether bold, and its face.
type Look = (String, f64, bool, Option<String>);

/// Runs and their sizes in pt, bold and faces, line by line.
fn looks(rich: Option<&a::TextBody>, props: Option<&a::TextBody>, text: &str) -> Vec<Vec<Look>> {
    let deck = deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let palette = scope.palette().unwrap();
    title_text(
        &scope.theme(),
        &palette,
        &theme(),
        TitleKind::Chart,
        text,
        rich,
        props,
    )
    .unwrap()
    .lines
    .iter()
    .map(|line| {
        line.iter()
            .map(|r| {
                (
                    r.run.text.clone(),
                    r.run.props.font_size.map_or(0.0, Pt::raw),
                    r.run.props.bold == Some(true),
                    r.run.props.font_family.clone(),
                )
            })
            .collect()
    })
    .collect()
}

#[test]
fn each_run_draws_as_its_own_properties_say() {
    let rich = body(
        r#"<a:p><a:r><a:rPr sz="2800" b="0"/><a:t>Big </a:t></a:r><a:r><a:rPr sz="1200" b="1"/><a:t>small</a:t></a:r></a:p>"#,
    );
    let lines = looks(Some(&rich), None, "Big small");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0][0].1, 28.0);
    assert!(!lines[0][0].2 && lines[0][1].2);
}

#[test]
fn a_typed_title_ignores_its_text_properties() {
    let rich = body(r#"<a:p><a:r><a:t>Title</a:t></a:r></a:p>"#);
    let props = body(r#"<a:p><a:pPr><a:defRPr sz="1000"/></a:pPr><a:r><a:t/></a:r></a:p>"#);
    assert_eq!(looks(Some(&rich), Some(&props), "Title")[0][0].1, 18.0);
}

#[test]
fn a_title_edited_as_plain_text_is_not_drawn_with_the_old_runs() {
    let rich = body(r#"<a:p><a:r><a:rPr sz="3000"/><a:t>Old</a:t></a:r></a:p>"#);
    let lines = looks(Some(&rich), None, "New");
    assert_eq!(lines[0][0].0, "New");
    assert_eq!((lines[0][0].1, lines[0][0].2), (10.0, true));
}

#[test]
fn a_title_with_no_typed_body_draws_as_its_text_properties_state() {
    let props = body(r#"<a:p><a:pPr><a:defRPr sz="1400" b="1"/></a:pPr><a:r><a:t/></a:r></a:p>"#);
    let lines = looks(None, Some(&props), "From a cell");
    assert_eq!((lines[0][0].1, lines[0][0].2), (14.0, true));
}

#[test]
fn paragraph_defaults_move_the_face_to_the_theme_and_a_second_line_steps_down() {
    let rich = body(
        r#"<a:p><a:pPr><a:defRPr sz="2000"/></a:pPr><a:r><a:t>One</a:t></a:r></a:p><a:p><a:pPr><a:defRPr sz="2000"/></a:pPr><a:r><a:t>Two</a:t></a:r></a:p>"#,
    );
    let lines = looks(Some(&rich), None, "OneTwo");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0][0].3.as_deref(), Some("Georgia"));
    let plain = body(r#"<a:p><a:r><a:t>One</a:t></a:r><a:r><a:t>Two</a:t></a:r></a:p>"#);
    assert_eq!(
        looks(Some(&plain), None, "OneTwo")[0][0].3.as_deref(),
        Some("Arial")
    );

    let run = |text: &str| LabelRun {
        text: text.into(),
        props: TextLook::title(&theme()).props(),
    };
    let label = vec![vec![run("One")], vec![run("Two")]];
    let m = HeuristicTextMeasurer;
    let size = 18.0 * 4.0 / 3.0;
    assert!(pitch(&m, &label[0], &label[1]) > size * 0.9);
    assert!(height(&m, &label) > 2.0 * size);
}

/// TypeCORE's `testing/powerpoint-probes/chart-plot-area` (`unstated-*`, `space-sizes`): a paragraph
/// stating `a:defRPr` but no size draws bold, the chart title at 1.2 times the chart
/// space's size and an axis title at it, both at 10 pt under a chart space stating none; a
/// paragraph stating nothing draws at 18 pt, not bold.
#[test]
fn paragraph_defaults_take_their_size_from_the_chart_space_and_draw_bold() {
    let deck = deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let palette = scope.palette().unwrap();
    let defaults = body(
        r#"<a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:rPr lang="en-US"/><a:t>T</a:t></a:r></a:p>"#,
    );
    let bare = body(r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>T</a:t></a:r></a:p>"#);
    let look = |kind: TitleKind, space: Option<f64>, rich: &a::TextBody| {
        let theme = ChartTheme {
            space_size_pt: space,
            ..theme()
        };
        let text = title_text(
            &scope.theme(),
            &palette,
            &theme,
            kind,
            "T",
            Some(rich),
            None,
        )
        .unwrap();
        let props = &text.lines[0][0].run.props;
        (
            props.font_size.map_or(0.0, Pt::raw),
            props.bold == Some(true),
        )
    };
    assert_eq!(look(TitleKind::Chart, None, &defaults), (10.0, true));
    assert_eq!(look(TitleKind::Axis, None, &defaults), (10.0, true));
    let chart = look(TitleKind::Chart, Some(14.0), &defaults);
    assert!((chart.0 - 16.8).abs() < 1e-9 && chart.1);
    assert_eq!(look(TitleKind::Axis, Some(14.0), &defaults), (14.0, true));
    assert_eq!(look(TitleKind::Chart, Some(14.0), &bare), (18.0, false));
    assert_eq!(paragraph_default_pt(TitleKind::Axis, Some(24.0)), 24.0);
}

/// `testing/powerpoint-probes/theme-overrides`, `titles`: a paragraph stating defaults, an
/// automatic title and one read from a cell draw bold in the theme's face and the chart's text
/// colour, below what the title states itself; a typed title stating no defaults draws black in
/// Arial.
#[test]
fn a_title_takes_the_charts_text_colour_unless_it_is_typed_without_defaults() {
    let deck = deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let (schemes, palette) = (scope.theme(), scope.palette().unwrap());
    let theme = ChartTheme {
        space_size_pt: Some(20.0),
        ..theme()
    };
    let look = |text: ChartText| {
        let run = &text.lines[0][0];
        let props = &run.run.props;
        let face = props.font_family.clone().unwrap_or_default();
        let size = props.font_size.map_or(0.0, Pt::raw);
        (size, props.bold == Some(true), face, run.color.rgb)
    };
    let titled = |kind, rich: Option<&a::TextBody>, props: Option<&a::TextBody>| {
        look(title_text(&schemes, &palette, &theme, kind, "T", rich, props).unwrap())
    };
    let automatic = |props: Option<&a::TextBody>| {
        look(automatic_title_text(&schemes, &palette, &theme, "T", props).unwrap())
    };
    let own = |size, color| (size, true, "Georgia".to_owned(), color);
    let (red, blue) = (Rgb::new(0xC0, 0, 0), Rgb::new(0, 0, 0xFF));
    let typed = |defaults: &str| {
        body(&format!(
            r#"<a:p><a:pPr>{defaults}</a:pPr><a:r><a:rPr lang="en-US"/><a:t>T</a:t></a:r></a:p>"#
        ))
    };
    let (bare, empty) = (typed(""), typed("<a:defRPr/>"));
    let stated =
        typed(r#"<a:defRPr><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:defRPr>"#);
    let none = |color| (18.0, false, "Arial".to_owned(), color);
    for (kind, size) in [(TitleKind::Chart, 24.0), (TitleKind::Axis, 20.0)] {
        assert_eq!(titled(kind, Some(&bare), None), none(Rgb::new(0, 0, 0)));
        assert_eq!(titled(kind, Some(&empty), None), own(size, red));
        assert_eq!(titled(kind, Some(&stated), None), own(size, blue));
        assert_eq!(titled(kind, None, None), own(size, red));
        assert_eq!(titled(kind, None, Some(&empty)), own(size, red));
        assert_eq!(titled(kind, None, Some(&stated)), own(size, blue));
    }
    assert_eq!(automatic(None), own(24.0, red));
    assert_eq!(automatic(Some(&empty)), own(24.0, red));
    assert_eq!(automatic(Some(&stated)), own(24.0, blue));
}

/// `multi-line` slide 10: a line broken by `a:br` stands as a line of its own.
#[test]
fn a_line_break_starts_a_line() {
    let rich = body(
        r#"<a:p><a:r><a:t>One</a:t></a:r><a:br><a:rPr lang="en-US"/></a:br><a:r><a:t>Two</a:t></a:r></a:p>"#,
    );
    let lines = looks(Some(&rich), None, "OneTwo");
    assert_eq!(lines.len(), 2);
    assert_eq!(
        (lines[0][0].0.as_str(), lines[1][0].0.as_str()),
        ("One", "Two")
    );
}

#[test]
fn a_run_naming_a_theme_face_takes_the_themes() {
    let rich =
        body(r#"<a:p><a:r><a:rPr><a:latin typeface="+mn-lt"/></a:rPr><a:t>T</a:t></a:r></a:p>"#);
    assert_eq!(
        looks(Some(&rich), None, "T")[0][0].3.as_deref(),
        Some("Georgia")
    );
}

/// `chart-text.pptx` slide 2: an axis title turned across its axis broke "Horizontal" into
/// "Horizo" and "ntal" and "Rot -90" into "Rot -" and "90".
#[test]
fn a_wrapped_title_breaks_between_characters_and_after_hyphens() {
    let deck = deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let palette = scope.palette().unwrap();
    let broken = |text: &str, limit: f64| -> Vec<String> {
        let rich = body(&format!("<a:p><a:r><a:t>{text}</a:t></a:r></a:p>"));
        title_text(
            &scope.theme(),
            &palette,
            &theme(),
            TitleKind::Chart,
            text,
            Some(&rich),
            None,
        )
        .unwrap()
        .wrapped(&HeuristicTextMeasurer, limit)
        .lines
        .iter()
        .map(|line| line.iter().map(|r| r.run.text.as_str()).collect())
        .collect()
    };
    assert_eq!(broken("Horizontal", 75.0), ["Horizo", "ntal"]);
    assert_eq!(broken("Rot -90", 61.0), ["Rot -", "90"]);
    assert_eq!(broken("Short", 75.0), ["Short"]);
}

/// Body text with no text properties under a chart space with none draws 10 pt in the
/// theme's minor face and its text colour (PowerPoint under a theme whose `dk1` was C00000
/// and whose minor font was Georgia); what the chart space states comes next, and the
/// element's own text first.
#[test]
fn body_text_takes_its_own_then_the_spaces_then_the_themes_look() {
    let deck = deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let palette: Palette = scope.palette().unwrap();
    let plain = body_look(&scope.theme(), &palette, &theme(), None, None).unwrap();
    assert_eq!(plain.size_pt, 10.0);
    assert_eq!(plain.face.as_deref(), Some("Georgia"));
    assert_eq!(plain.color.rgb, Rgb::new(0xC0, 0, 0));
    let space = body(
        r#"<a:p><a:pPr><a:defRPr sz="1200" b="1" i="1"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr/></a:p>"#,
    );
    let own = body(r#"<a:p><a:pPr><a:defRPr sz="900"/></a:pPr><a:endParaRPr/></a:p>"#);
    let look = body_look(&scope.theme(), &palette, &theme(), Some(&own), Some(&space)).unwrap();
    assert_eq!(look.size_pt, 9.0);
    assert!(look.bold && look.italic);
    assert_eq!(look.color.rgb, Rgb::new(0, 0, 0xFF));
}

/// A line is placed from its point as its anchor says, by the width the measurer gives it.
#[test]
fn a_line_stands_against_its_point_as_its_anchor_says() {
    let m = HeuristicTextMeasurer;
    let line = vec![vec![LabelRun {
        text: "Revenue".into(),
        props: TextLook::title(&theme()).props(),
    }]];
    let w = m.measure_text_width("Revenue", 18.0, FontStyle::default(), Some("Arial"), None);
    for (anchor, left) in [
        (Anchor::Start, 100.0),
        (Anchor::Middle, 100.0 - w / 2.0),
        (Anchor::End, 100.0 - w),
    ] {
        let placed = place(&m, &line, (100.0, 40.0), anchor);
        assert!((placed[0].words.0 - left).abs() < 1e-6, "{anchor:?}");
        assert_eq!(placed[0].baseline, 40.0);
    }
}
