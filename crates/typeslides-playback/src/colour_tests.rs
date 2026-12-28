//! Colour and text format effects: the colour algebra of `p:animClr`, and an element drawn
//! again in the colours and the format a position gives it.

use typecore_color::{Hsl, ResolvedColor, Rgb};
use typecore_draw::{DisplayList, Item, Paint};
use typeslides_model::deck::Deck;
use typeslides_render::{ElementStyle, RenderOptions, render_element, render_slide};

use crate::colour::{ColourBy, ColourSpace, ColourStep, colour};
use crate::paragraph_tests::{text_box, with_fonts};
use crate::tests::{deck, slide_xml, timing};
use crate::{
    At, Frame, NextChange, Played, SlideRedraw, SlideSummary, SlideTimeline, play, play_redrawn,
};

fn rgb(hex: u32) -> ResolvedColor {
    ResolvedColor {
        rgb: Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
        alpha: 1.0,
    }
}

fn toward(to: u32, space: ColourSpace, progress: f64) -> ColourStep {
    ColourStep::Toward {
        from: None,
        to: rgb(to),
        space,
        progress,
    }
}

#[test]
fn rgb_moves_each_channel_and_hsl_turns_the_hue_the_stated_way() {
    let blue = rgb(0x0000FF);
    let half = |space| colour(&[toward(0xFFFF00, space, 0.5)], blue).rgb;
    assert_eq!(
        half(ColourSpace::Rgb { reversed: false }),
        Rgb::new(128, 128, 128)
    );
    // From 240 degrees to 60: clockwise through 330 (magenta and red), the other way through
    // 150 (green and cyan).
    let near =
        |a: Rgb, b: Rgb| a.r.abs_diff(b.r) <= 1 && a.g.abs_diff(b.g) <= 1 && a.b.abs_diff(b.b) <= 1;
    let cw = half(ColourSpace::Hsl { clockwise: true });
    let ccw = half(ColourSpace::Hsl { clockwise: false });
    assert!(near(cw, Rgb::new(255, 0, 128)), "{cw:?}");
    assert!(near(ccw, Rgb::new(0, 255, 128)), "{ccw:?}");
    assert_eq!(
        colour(
            &[toward(0xFFFF00, ColourSpace::Rgb { reversed: false }, 1.0)],
            blue
        ),
        rgb(0xFFFF00)
    );
}

#[test]
fn an_hsl_offset_turns_the_hue_and_keeps_its_ranges() {
    let red = rgb(0xFF0000);
    let by = |h, s, l, progress| ColourStep::By {
        by: ColourBy::Hsl { h, s, l },
        space: ColourSpace::Hsl { clockwise: true },
        progress,
    };
    assert_eq!(
        colour(&[by(1.0 / 3.0, 0.0, 0.0, 1.0)], red).rgb,
        Rgb::new(0, 255, 0)
    );
    assert_eq!(
        colour(&[by(0.0, 0.0, -1.0, 1.0)], red).rgb,
        Rgb::new(0, 0, 0)
    );
    assert_eq!(
        colour(&[by(0.0, -1.0, 0.0, 0.5)], red).rgb,
        Rgb::new(191, 64, 64)
    );
    // A third of a turn backwards, clockwise, goes two thirds forwards: halfway is green, where
    // a third forwards is yellow.
    assert_eq!(
        colour(&[by(-1.0 / 3.0, 0.0, 0.0, 0.5)], red).rgb,
        Rgb::new(0, 255, 0)
    );
    assert_eq!(
        colour(&[by(1.0 / 3.0, 0.0, 0.0, 0.5)], red).rgb,
        Rgb::new(255, 255, 0)
    );
}

/// A rectangle `spid` filled `fill` holding `text` in white.
pub(crate) fn filled(spid: u32, fill: &str, text: &str) -> String {
    let e = 12_700;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="box {spid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{fill}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="4000"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"#,
        200 * e,
        150 * e,
        400 * e,
        200 * e
    )
}

/// An emphasis `preset` on shape 2 of `behaviours`, each a whole behaviour.
pub(crate) fn emphasis(preset: u32, behaviours: &str) -> String {
    format!(
        r#"<p:par><p:cTn id="10" presetID="{preset}" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{behaviours}</p:childTnLst></p:cTn></p:par>"#
    )
}

const TARGET: &str = r#"<p:tgtEl><p:spTgt spid="2"/></p:tgtEl>"#;

pub(crate) fn animclr(id: u32, attr: &str, space: &str, value: &str) -> String {
    format!(
        r#"<p:animClr clrSpc="{space}" dir="cw"><p:cBhvr><p:cTn id="{id}" dur="1000" fill="hold"/>{TARGET}<p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr>{value}</p:animClr>"#
    )
}

fn slide(tree: &str, effect: &str) -> Deck {
    deck(&[slide_xml(
        tree,
        "308080",
        "",
        &timing(&[vec![effect.to_owned()]]),
    )])
}

/// Every solid fill colour of a path in `list`, at any depth.
fn path_fills(list: &DisplayList) -> Vec<Rgb> {
    let mut out = Vec::new();
    for item in &list.items {
        item.visit(&mut |i| {
            if let Item::Path(p) = i
                && let Some(fill) = &p.fill
                && let Paint::Solid(c) = &fill.paint
            {
                out.push(c.rgb);
            }
            Ok(())
        })
        .expect("visits");
    }
    out
}

/// Every solid fill colour of a glyph run in `list`, at any depth.
fn glyph_fills(list: &DisplayList) -> Vec<Rgb> {
    let mut out = Vec::new();
    for item in &list.items {
        item.visit(&mut |i| {
            if let Item::Glyphs(run) = i
                && let Some(fill) = &run.fill
                && let Paint::Solid(c) = &fill.paint
            {
                out.push(c.rgb);
            }
            Ok(())
        })
        .expect("visits");
    }
    out
}

/// `d`'s first slide at `at`, drawn with its colours and format redrawn.
pub(crate) fn redrawn(d: &Deck, at: &At) -> Played {
    let tl = SlideTimeline::read(d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    with_fonts(|text| {
        let options = tl.drawing(&RenderOptions {
            text: Some(text),
            ..RenderOptions::default()
        });
        let rest = Frame::at_rest(render_slide(d, 0, &options).expect("renders"));
        let redraw = SlideRedraw {
            deck: d,
            index: 0,
            options,
        };
        play_redrawn(&rest, &tl, at, &redraw).expect("plays")
    })
}

#[test]
fn a_fill_colour_change_draws_the_fill_between_its_colours() {
    let d = slide(
        &filled(2, "0000FF", "Alpha"),
        &emphasis(
            1,
            &animclr(
                11,
                "fillcolor",
                "rgb",
                r#"<p:to><a:srgbClr val="FFFF00"/></p:to>"#,
            ),
        ),
    );
    let start = redrawn(&d, &At::step(0, 0));
    assert!(path_fills(&start.frame.list).contains(&Rgb::new(0, 0, 255)));
    let half = redrawn(&d, &At::step(1, 500));
    assert!(half.approximated.is_empty(), "{:?}", half.approximated);
    let fills = path_fills(&half.frame.list);
    assert!(fills.contains(&Rgb::new(128, 128, 128)), "{fills:?}");
    assert!(
        !fills.contains(&Rgb::new(0, 0, 255)),
        "the rest fill is replaced"
    );
    assert!(
        glyph_fills(&half.frame.list).contains(&Rgb::new(255, 255, 255)),
        "the text keeps its colour"
    );
}

/// The show leaves a slide by itself once its last step has settled, which a colour on its way
/// holds as any other change does.
#[test]
fn a_step_that_changes_a_colour_lasts_as_long_in_the_show() {
    let to = r#"<p:to><a:srgbClr val="FFFF00"/></p:to>"#;
    let set = format!(
        r#"<p:set><p:cBhvr><p:cTn id="12" dur="1500" fill="hold"/>{TARGET}<p:attrNameLst><p:attrName>stroke.color</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:clrVal><a:srgbClr val="FFFF00"/></p:clrVal></p:to></p:set>"#
    );
    for (behaviours, end) in [
        (animclr(11, "fillcolor", "rgb", to), 1000),
        (animclr(11, "fillcolor", "rgb", to) + &set, 1500),
    ] {
        let d = slide(&filled(2, "0000FF", "Alpha"), &emphasis(1, &behaviours));
        let timeline = SlideTimeline::read(&d, 0).expect("reads");
        assert_eq!(timeline.step_end(1), Some(end), "{behaviours}");
        let summary = SlideSummary::of(&d, 0).expect("a slide");
        assert_eq!(summary.step_ends, [Some(0), Some(end)], "{behaviours}");
    }
}

/// What the playback draws nothing of lasts all the same: the filter PowerPoint writes beside the
/// opacity of its Transparency, and a property nothing is drawn for.
#[test]
fn a_step_lasts_as_long_as_what_nothing_is_drawn_of() {
    let filter = format!(
        r#"<p:animEffect filter="image" prLst="opacity: 0.5"><p:cBhvr><p:cTn id="11" dur="1200"/>{TARGET}</p:cBhvr></p:animEffect>"#
    );
    let property = format!(
        r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="11" dur="1200"/>{TARGET}<p:attrNameLst><p:attrName>style.lineheight</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:fltVal val="1"/></p:val></p:tav><p:tav tm="100000"><p:val><p:fltVal val="2"/></p:val></p:tav></p:tavLst></p:anim>"#
    );
    for behaviour in [filter, property] {
        let d = slide(&filled(2, "0000FF", "Alpha"), &emphasis(9, &behaviour));
        let timeline = SlideTimeline::read(&d, 0).expect("reads");
        assert_eq!(timeline.step_end(1), Some(1200), "{behaviour}");
        let summary = SlideSummary::of(&d, 0).expect("a slide");
        assert_eq!(summary.step_ends, [Some(0), Some(1200)], "{behaviour}");
        // Nothing moves meanwhile: a view draws no frame for it.
        assert_eq!(
            timeline.next_change(&At::step(1, 300)),
            NextChange::Settled,
            "{behaviour}"
        );
    }
}

/// A fill or a line colour change on one paragraph of a shape's text changes nothing and is
/// not reported: PowerPoint 16.114 paints neither the shape nor the letters for it
/// (`testing/powerpoint-probes/text-range-colour`).
#[test]
fn a_fill_or_line_change_on_a_paragraph_changes_nothing() {
    let paragraph = r#"<p:tgtEl><p:spTgt spid="2"><p:txEl><p:pRg st="0" end="0"/></p:txEl></p:spTgt></p:tgtEl>"#;
    for attr in ["fillcolor", "stroke.color"] {
        let behaviour = animclr(11, attr, "rgb", r#"<p:to><a:srgbClr val="FFFF00"/></p:to>"#)
            .replace(TARGET, paragraph);
        let d = slide(&filled(2, "0000FF", "Alpha"), &emphasis(19, &behaviour));
        let start = redrawn(&d, &At::step(0, 0));
        let end = redrawn(&d, &At::step(1, 1000));
        assert!(
            end.approximated.is_empty(),
            "{attr}: {:?}",
            end.approximated
        );
        assert_eq!(
            path_fills(&start.frame.list),
            path_fills(&end.frame.list),
            "{attr}"
        );
        assert_eq!(
            glyph_fills(&start.frame.list),
            glyph_fills(&end.frame.list),
            "{attr}"
        );
    }
}

#[test]
fn a_complementary_colour_turns_the_text_fill_and_line_by_a_third() {
    let by = r#"<p:by><p:hsl h="7200000" s="0" l="0"/></p:by>"#;
    let d = slide(
        &filled(2, "FF0000", "Alpha"),
        &emphasis(
            21,
            &format!(
                "{}{}",
                animclr(11, "fillcolor", "hsl", by),
                animclr(12, "style.color", "hsl", by)
            ),
        ),
    );
    let end = redrawn(&d, &At::step(1, 1000));
    assert!(path_fills(&end.frame.list).contains(&Rgb::new(0, 255, 0)));
    // White has no hue: turning it leaves it white.
    assert!(glyph_fills(&end.frame.list).contains(&Rgb::new(255, 255, 255)));
}

#[test]
fn a_font_colour_by_word_colours_each_word_on_its_time() {
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="3" presetClass="emph" presetSubtype="2" fill="hold" grpId="0" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:iterate type="wd"><p:tmPct val="100000"/></p:iterate><p:childTnLst><p:animClr clrSpc="rgb" dir="cw"><p:cBhvr override="childStyle"><p:cTn id="11" dur="1000" fill="hold"/>{TARGET}<p:attrNameLst><p:attrName>style.color</p:attrName></p:attrNameLst></p:cBhvr><p:to><a:srgbClr val="FF0000"/></p:to></p:animClr></p:childTnLst></p:cTn></p:par>"#
    );
    let d = slide(&text_box(2, &["Alpha bravo"]), &effect);
    let one = redrawn(&d, &At::step(1, 1000));
    let fills = glyph_fills(&one.frame.list);
    assert!(
        fills.contains(&Rgb::new(255, 0, 0)),
        "the first word is red: {fills:?}"
    );
    assert!(
        fills.contains(&Rgb::new(255, 255, 255)),
        "the second word has not begun"
    );
}

#[test]
fn bold_text_is_drawn_again_and_a_play_without_redrawing_reports_it() {
    let set = format!(
        r#"<p:set><p:cBhvr override="childStyle"><p:cTn id="11" dur="500" fill="hold"/>{TARGET}<p:attrNameLst><p:attrName>style.fontWeight</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="bold"/></p:to></p:set>"#
    );
    let d = slide(&filled(2, "0000FF", "Alpha"), &emphasis(5, &set));
    let before = redrawn(&d, &At::step(0, 0));
    let after = redrawn(&d, &At::step(1, 500));
    assert!(after.approximated.is_empty(), "{:?}", after.approximated);
    assert_ne!(
        before.frame.list, after.frame.list,
        "the bold text draws other glyphs"
    );

    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let rest = Frame::at_rest(render_slide(&d, 0, &RenderOptions::default()).expect("renders"));
    let plain = play(&rest, &tl, &At::step(1, 500)).expect("plays");
    assert!(
        !plain.approximated.is_empty(),
        "play alone reports what it does not draw"
    );
}

/// The group keyed `key` in `list`, at any depth.
fn group(list: &DisplayList, key: &str) -> Option<Item> {
    fn find(items: &[Item], key: &str) -> Option<Item> {
        items.iter().find_map(|i| match i {
            Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == key) => Some(i.clone()),
            Item::Group(g) => find(&g.items, key),
            _ => None,
        })
    }
    find(&list.items, key)
}

#[test]
fn an_element_drawn_alone_in_no_style_is_its_group_in_the_slide() {
    let d = slide(&filled(2, "0000FF", "Alpha bravo"), "");
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    with_fonts(|text| {
        let options = RenderOptions {
            text: Some(text),
            text_ranges: true,
            text_units: true,
            ..RenderOptions::default()
        };
        let slide = render_slide(&d, 0, &options).expect("renders");
        let key = tl.targets()["2"].key.clone();
        let alone = render_element(&d, 0, &key, &ElementStyle::default(), &options)
            .expect("renders")
            .expect("draws");
        assert_eq!(alone.list.items.len(), 1);
        assert_eq!(group(&slide.list, &key), group(&alone.list, &key));
        assert_eq!(slide.text_ranges, alone.text_ranges);
    });
}

#[test]
fn colour_steps_that_are_not_numbers_change_nothing_and_huge_ones_stay_in_range() {
    let red = rgb(0xFF0000);
    let by = |h: f64, s: f64, l: f64, progress: f64| ColourStep::By {
        by: ColourBy::Hsl { h, s, l },
        space: ColourSpace::Hsl { clockwise: true },
        progress,
    };
    assert_eq!(colour(&[by(f64::NAN, 0.0, 0.0, 1.0)], red), red);
    assert_eq!(colour(&[by(0.0, 0.0, 0.0, f64::INFINITY)], red), red);
    assert_eq!(
        colour(&[by(0.0, 0.0, 1e300, 1.0)], red).rgb,
        Rgb::new(255, 255, 255)
    );
    let rgb_by = ColourStep::By {
        by: ColourBy::Rgb([1e300, -1e300, f64::NAN]),
        space: ColourSpace::Rgb { reversed: false },
        progress: 1.0,
    };
    assert_eq!(colour(&[rgb_by], red), red);
    let toward = ColourStep::Toward {
        from: None,
        to: rgb(0x0000FF),
        space: ColourSpace::Rgb { reversed: false },
        progress: f64::NAN,
    };
    assert_eq!(colour(&[toward], red), red);
}

#[test]
fn a_font_size_factor_that_is_no_number_is_left_out_and_a_huge_one_held() {
    let size = |to: &str| {
        let anim = format!(
            r#"<p:anim to="{to}" calcmode="lin" valueType="num"><p:cBhvr override="childStyle"><p:cTn id="11" dur="1000" fill="hold"/>{TARGET}<p:attrNameLst><p:attrName>style.fontSize</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"#
        );
        let d = slide(&filled(2, "0000FF", "Alpha"), &emphasis(4, &anim));
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        tl.state(&At::step(1, 1000)).shapes["2"].style.size
    };
    assert_eq!(size("1.5"), Some(1.5));
    assert_eq!(size("1e300"), Some(4000.0));
    // A value that is not a number reads as the size beneath (1, the text's own), and an
    // infinite one is left out.
    assert_eq!(size("NaN"), Some(1.0));
    assert_eq!(size("inf"), None);
    // The huge factor draws: the text is held at 4000 pt.
    let d = slide(
        &filled(2, "0000FF", "Alpha"),
        &emphasis(
            4,
            &format!(
                r#"<p:anim to="1e300" calcmode="lin" valueType="num"><p:cBhvr override="childStyle"><p:cTn id="11" dur="1000" fill="hold"/>{TARGET}<p:attrNameLst><p:attrName>style.fontSize</p:attrName></p:attrNameLst></p:cBhvr></p:anim>"#
            ),
        ),
    );
    redrawn(&d, &At::step(1, 1000));
}

#[test]
fn a_bold_reveal_by_letter_lays_the_text_out_again_letter_by_letter() {
    let effect = format!(
        r#"<p:par><p:cTn id="10" presetID="15" presetClass="emph" presetSubtype="0" grpId="0" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:iterate type="lt"><p:tmAbs val="100"/></p:iterate><p:childTnLst><p:set><p:cBhvr override="childStyle"><p:cTn id="11" dur="indefinite"/>{TARGET}<p:attrNameLst><p:attrName>style.fontWeight</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="bold"/></p:to></p:set></p:childTnLst></p:cTn></p:par>"#
    );
    let d = slide(&filled(2, "0000FF", "abc"), &effect);
    let start = redrawn(&d, &At::step(0, 0));
    let one = redrawn(&d, &At::step(1, 50));
    let two = redrawn(&d, &At::step(1, 150));
    assert!(one.approximated.is_empty(), "{:?}", one.approximated);
    assert_ne!(start.frame.list, one.frame.list, "the first letter is bold");
    assert_ne!(
        one.frame.list, two.frame.list,
        "the second letter is bold too"
    );
}

#[test]
fn a_direction_sets_which_way_round_a_hue_turns_and_which_end_an_rgb_change_starts_from() {
    let red = rgb(0xFF0000);
    let half = |to: u32, space| colour(&[toward(to, space, 0.5)], red).rgb;
    let hsl = |clockwise| ColourSpace::Hsl { clockwise };
    // Between equal hues (red to dark red) the turn is a whole one, forwards whichever way is
    // stated: halfway at cyan's hue.
    let hue = |c: Rgb| Hsl::from_rgb(c).h;
    assert!((hue(half(0x800000, hsl(true))) - 0.5).abs() < 0.005);
    assert!((hue(half(0x800000, hsl(false))) - 0.5).abs() < 0.005);
    // To a grey the hue is held.
    assert!(Hsl::from_rgb(half(0xA6A6A6, hsl(true))).h.abs() < 1e-9);
    // RGB counterclockwise runs from the end: the start shows yellow.
    let reversed = ColourSpace::Rgb { reversed: true };
    assert_eq!(
        colour(&[toward(0xFFFF00, reversed, 0.0)], rgb(0x0000FF)),
        rgb(0xFFFF00)
    );
    assert_eq!(
        colour(&[toward(0xFFFF00, reversed, 1.0)], rgb(0x0000FF)),
        rgb(0x0000FF)
    );
    // An offset of +120 degrees counterclockwise turns -240: halfway at blue.
    let by = ColourStep::By {
        by: ColourBy::Hsl {
            h: 1.0 / 3.0,
            s: 0.0,
            l: 0.0,
        },
        space: hsl(false),
        progress: 0.5,
    };
    assert_eq!(colour(&[by], red).rgb, Rgb::new(0, 0, 255));
}
