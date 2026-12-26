//! Effects on a shape's background (`p:spTgt`, `p:bg`): the fill and the line of a shape that
//! PowerPoint brings in before the paragraphs of a build.

use typecore_color::Rgb;
use typecore_draw::{DisplayList, Item, Paint};
use typecore_render::renderer::copied_key;
use typeslides_model::deck::Deck;
use typeslides_render::{RenderOptions, background_key, paragraph_key, render_slide};

use crate::paragraph_tests::with_fonts;
use crate::tests::{deck, effect, holds, raster, rect, show_to, slide_xml, timing};
use crate::{At, Frame, Played, SlideRedraw, SlideTimeline, last_position, play, play_redrawn};

const BACKGROUND: &str = r#"<p:tgtEl><p:spTgt spid="2"><p:bg/></p:spTgt></p:tgtEl>"#;
const FIRST: &str =
    r#"<p:tgtEl><p:spTgt spid="2"><p:txEl><p:pRg st="0" end="0"/></p:txEl></p:spTgt></p:tgtEl>"#;

/// A box 400 by 200 pt, 200 pt from the slide's left and 150 from its top, filled `FFCC00` and
/// outlined `2040FF`, holding two green paragraphs.
fn labelled() -> String {
    let e = 12_700;
    let paragraph = |text: &str| {
        format!(
            r#"<a:p><a:r><a:rPr lang="en-US" sz="4000"><a:solidFill><a:srgbClr val="20C020"/></a:solidFill></a:rPr><a:t>{text}</a:t></a:r></a:p>"#
        )
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="box 2"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFCC00"/></a:solidFill><a:ln w="101600"><a:solidFill><a:srgbClr val="2040FF"/></a:solidFill></a:ln></p:spPr><p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/>{}{}</p:txBody></p:sp>"#,
        200 * e,
        150 * e,
        400 * e,
        200 * e,
        paragraph("Alpha"),
        paragraph("Bravo")
    )
}

/// The fade entrance of what `target` names.
fn fade_in(id: u32, target: &str) -> String {
    effect(
        id,
        10,
        "entr",
        "clickEffect",
        &format!(
            r#"{}<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{}" dur="1000"/>{target}</p:cBhvr></p:animEffect>"#,
            show_to(id + 1, target),
            id + 2
        ),
    )
}

fn slide(clicks: &[Vec<String>]) -> (Deck, SlideTimeline) {
    slide_of(&labelled(), clicks)
}

fn slide_of(tree: &str, clicks: &[Vec<String>]) -> (Deck, SlideTimeline) {
    let d = deck(&[slide_xml(tree, "308080", "", &timing(clicks))]);
    let timeline = SlideTimeline::read(&d, 0).expect("reads");
    (d, timeline)
}

/// The first slide of `d` at rest and what `draw` makes of it, both with the options `timeline`
/// asks for.
fn drawn<T>(
    d: &Deck,
    timeline: &SlideTimeline,
    draw: impl FnOnce(&Frame, &RenderOptions<'_>) -> T,
) -> T {
    with_fonts(|text| {
        let options = timeline.drawing(&RenderOptions {
            text: Some(text),
            ..RenderOptions::default()
        });
        let rest = Frame::at_rest(render_slide(d, 0, &options).expect("renders"));
        draw(&rest, &options)
    })
}

/// The colours a path of `list` is filled in.
fn fills(list: &DisplayList) -> Vec<Rgb> {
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

#[test]
fn a_shape_comes_before_its_words_where_a_build_brings_its_background_in() {
    let (d, timeline) = slide(&[vec![fade_in(10, BACKGROUND)], vec![fade_in(20, FIRST)]]);
    assert!(timeline.unplayed().is_empty(), "{:?}", timeline.unplayed());
    assert!(timeline.draws_graphic_parts() && timeline.draws_text_ranges());
    let shape = timeline.targets()["2"].key.clone();
    let background = background_key(&shape);
    let (first, second) = (paragraph_key(&shape, 0), paragraph_key(&shape, 1));
    drawn(&d, &timeline, |rest, _| {
        let at = |step: usize, t: u32| -> Played {
            let played = play(rest, &timeline, &At::step(step, t)).expect("plays");
            assert!(played.approximated.is_empty(), "{:?}", played.approximated);
            assert!(played.skipped.is_empty(), "{:?}", played.skipped);
            played
        };
        let shown = |played: &Played| {
            [&background, &first, &second].map(|key| holds(&played.frame.list, key))
        };
        // The paragraph no effect names stands from the start.
        assert_eq!(shown(&at(0, 0)), [false, false, true]);
        assert_eq!(shown(&at(1, 1000)), [true, false, true]);
        assert_eq!(shown(&at(2, 1000)), [true, true, true]);
        // Halfway through its fade the fill lets half of the slide through, and the words beside
        // it, drawn over it, are whole.
        let (pixels, width, _) = raster(&at(1, 500));
        let pixel = |x: usize, y: usize| {
            let at = (y * width as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        };
        let filled = pixel(700, 220);
        let mixed = [0x30_u8, 0x80, 0x80].iter().zip([0xFF_u8, 0xCC, 0x00]);
        for (got, (under, over)) in filled.iter().zip(mixed) {
            assert!(got.abs_diff(under.midpoint(over)) <= 2, "{filled:?}");
        }
        let whole = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] == 0x20 && p[1] == 0xC0 && p[2] == 0x20)
            .count();
        assert!(whole > 100, "{whole} pixels of the second paragraph");
    });
}

#[test]
fn a_shape_drawn_with_its_background_apart_is_the_shape() {
    let (d, timeline) = slide(&[vec![fade_in(10, BACKGROUND)]]);
    let picture = |parts: bool| {
        with_fonts(|text| {
            let options = RenderOptions {
                text: Some(text),
                graphic_parts: parts,
                ..RenderOptions::default()
            };
            let rest = Frame::at_rest(render_slide(&d, 0, &options).expect("renders"));
            let shape = &timeline.targets()["2"].key;
            assert_eq!(holds(&rest.list, &background_key(shape)), parts);
            raster(&Played {
                frame: rest,
                skipped: Vec::new(),
                approximated: Vec::new(),
            })
        })
    };
    assert!(picture(true) == picture(false));
}

#[test]
fn a_colour_change_of_the_background_leaves_the_words() {
    let change = format!(
        r#"<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr><p:cTn id="11" dur="1000" fill="hold"/>{BACKGROUND}<p:attrNameLst><p:attrName>fillcolor</p:attrName></p:attrNameLst></p:cBhvr><p:to><a:srgbClr val="FF0000"/></p:to></p:animClr>"#
    );
    let (d, timeline) = slide(&[vec![effect(10, 1, "emph", "clickEffect", &change)]]);
    assert!(timeline.unplayed().is_empty(), "{:?}", timeline.unplayed());
    drawn(&d, &timeline, |rest, options| {
        let redraw = SlideRedraw {
            deck: &d,
            index: 0,
            options: *options,
        };
        let played =
            play_redrawn(rest, &timeline, &last_position(&timeline), &redraw).expect("plays");
        assert!(played.approximated.is_empty(), "{:?}", played.approximated);
        let fills = fills(&played.frame.list);
        assert!(fills.contains(&Rgb::new(255, 0, 0)), "{fills:?}");
        assert!(!fills.contains(&Rgb::new(0xFF, 0xCC, 0)), "{fills:?}");
    });
}

/// The emphasis `behaviour` makes of the background: `at` its time node, `target` its target.
fn emphasis(behaviour: impl Fn(&str, &str) -> String) -> Vec<String> {
    let at = r#"<p:cTn id="11" dur="1000" fill="hold"/>"#;
    vec![effect(
        10,
        1,
        "emph",
        "clickEffect",
        &behaviour(at, BACKGROUND),
    )]
}

#[test]
fn a_shape_with_no_fill_and_no_line_keeps_its_words() {
    let filled = r#"<a:solidFill><a:srgbClr val="FFCC00"/></a:solidFill>"#;
    let from = labelled();
    let (before, after) = from.split_once(filled).expect("a fill");
    let line = after.find("<a:ln").expect("a line")..after.find("</a:ln>").expect("its end");
    let mut after = after.to_owned();
    after.replace_range(line, "<a:ln><a:noFill/>");
    let bare = format!("{before}<a:noFill/>{after}");
    let turned = emphasis(|at, target| {
        format!(
            r#"<p:animRot by="5400000"><p:cBhvr>{at}{target}<p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#
        )
    });
    let coloured = emphasis(|at, target| {
        format!(
            r#"<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr>{at}{target}<p:attrNameLst><p:attrName>style.color</p:attrName></p:attrNameLst></p:cBhvr><p:to><a:srgbClr val="FF0000"/></p:to></p:animClr>"#
        )
    });
    for clicks in [vec![fade_in(10, BACKGROUND)], turned, coloured] {
        let (d, timeline) = slide_of(&bare, &[clicks]);
        assert!(timeline.unplayed().is_empty(), "{:?}", timeline.unplayed());
        drawn(&d, &timeline, |rest, options| {
            let redraw = SlideRedraw {
                deck: &d,
                index: 0,
                options: *options,
            };
            let still = raster(&Played {
                frame: rest.clone(),
                skipped: Vec::new(),
                approximated: Vec::new(),
            });
            for at in [At::step(0, 0), At::step(1, 400), last_position(&timeline)] {
                let played = play_redrawn(rest, &timeline, &at, &redraw).expect("plays");
                assert!(played.approximated.is_empty(), "{:?}", played.approximated);
                assert!(played.skipped.is_empty(), "{:?}", played.skipped);
                assert!(raster(&played) == still, "the words changed at {at:?}");
            }
        });
    }
}

/// How many groups of `list` are keyed `key` or as a copy of it.
fn groups(list: &DisplayList, key: &str) -> usize {
    let mut found = 0;
    for item in &list.items {
        item.visit(&mut |i| {
            if let Item::Group(g) = i
                && g.key
                    .as_ref()
                    .is_some_and(|k| copied_key(k.as_str()) == key)
            {
                found += 1;
            }
            Ok(())
        })
        .expect("visits");
    }
    found
}

#[test]
fn a_hidden_background_leaves_no_shadow_of_the_shape() {
    let shadow = r#"<a:effectLst><a:outerShdw blurRad="0" dist="635000" dir="0"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst>"#;
    let scene = r#"<a:scene3d><a:camera prst="perspectiveRelaxed"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="254000"/>"#;
    let (empty, _) = slide_of("", &[]);
    for beside in [shadow.to_owned(), format!("{shadow}{scene}")] {
        let shape = rect(2, (200, 150, 400, 200), "FFCC00")
            .replace("</p:spPr>", &format!("{beside}</p:spPr>"));
        let (d, timeline) = slide_of(&shape, &[vec![fade_in(10, BACKGROUND)]]);
        let nothing = with_fonts(|text| {
            let options = RenderOptions {
                text: Some(text),
                ..RenderOptions::default()
            };
            Frame::at_rest(render_slide(&empty, 0, &options).expect("renders"))
        });
        drawn(&d, &timeline, |rest, _| {
            let key = background_key(&timeline.targets()["2"].key);
            assert!(
                groups(&rest.list, &key) >= 1,
                "{beside}: no background drawn"
            );
            let played = play(rest, &timeline, &At::step(0, 0)).expect("plays");
            assert_eq!(groups(&played.frame.list, &key), 0, "{beside}");
            let still = Played {
                frame: nothing,
                skipped: Vec::new(),
                approximated: Vec::new(),
            };
            assert!(raster(&played) == raster(&still), "{beside}");
        });
    }
}

/// A black shadow 60 pt to the right.
const SHADOW: &str = r#"<a:effectLst><a:outerShdw blurRad="0" dist="762000" dir="0" algn="ctr"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst>"#;

/// How many pixels of `picture` are of the colour `rgb`.
fn count((pixels, _, _): &(Vec<u8>, u32, u32), rgb: [u8; 3]) -> usize {
    let pixels = pixels.as_chunks::<4>().0.iter();
    pixels.filter(|p| p[..3] == rgb).count()
}

#[test]
fn a_fill_halfway_in_shows_none_of_its_shadow_through_it() {
    let shape =
        rect(2, (200, 150, 400, 200), "FFCC00").replace("</p:spPr>", &format!("{SHADOW}</p:spPr>"));
    let (d, timeline) = slide_of(&shape, &[vec![fade_in(10, BACKGROUND)]]);
    drawn(&d, &timeline, |rest, _| {
        let (pixels, width, _) = raster(&play(rest, &timeline, &At::step(1, 500)).expect("plays"));
        let pixel = |x: usize, y: usize| {
            let at = (y * width as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        };
        // Inside the fill over the shadow, and in the shadow beside it.
        for ((x, y), over) in [((560, 220), [0xFF_u8, 0xCC, 0]), ((840, 300), [0, 0, 0])] {
            let got = pixel(x, y);
            for (got, (under, over)) in got.iter().zip([0x30_u8, 0x80, 0x80].iter().zip(over)) {
                assert!(
                    got.abs_diff(under.midpoint(over)) <= 2,
                    "{x}, {y}: {:?}",
                    pixel(x, y)
                );
            }
        }
    });
}

#[test]
fn the_shadow_of_bare_words_comes_with_the_background() {
    let filled = r#"<a:solidFill><a:srgbClr val="FFCC00"/></a:solidFill>"#;
    let from = labelled();
    let (before, after) = from.split_once(filled).expect("a fill");
    let (_, after) = after.split_once("</a:ln>").expect("a line");
    let after = after.replacen("</p:spPr>", &format!("{SHADOW}</p:spPr>"), 1);
    let bare = format!("{before}<a:noFill/><a:ln><a:noFill/></a:ln>{after}");
    let (d, timeline) = slide_of(&bare, &[vec![fade_in(10, BACKGROUND)]]);
    drawn(&d, &timeline, |rest, _| {
        let at = |step: usize, t: u32| {
            raster(&play(rest, &timeline, &At::step(step, t)).expect("plays"))
        };
        let (absent, there) = (at(0, 0), at(1, 1000));
        let (words, shadow) = ([0x20, 0xC0, 0x20], [0, 0, 0]);
        assert!(count(&absent, words) > 100, "the words stand");
        assert_eq!(count(&absent, words), count(&there, words));
        assert_eq!(count(&absent, shadow), 0);
        assert!(count(&there, shadow) > 100, "their shadow came");
    });
}

#[test]
fn a_background_of_what_has_none_is_reported_and_the_rest_plays() {
    let at = r#"<a:off x="0" y="0"/><a:ext cx="7620000" cy="5080000"/>"#;
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm>{at}<a:chOff x="0" y="0"/><a:chExt cx="7620000" cy="5080000"/></a:xfrm></p:grpSpPr>{}</p:grpSp>"#,
        rect(3, (200, 150, 400, 200), "FFCC00")
    );
    let tree = format!("{group}{}", rect(4, (20, 20, 100, 60), "FFFFFF"));
    let other = r#"<p:tgtEl><p:spTgt spid="4"/></p:tgtEl>"#;
    let (d, timeline) = slide_of(
        &tree,
        &[vec![fade_in(10, BACKGROUND)], vec![fade_in(20, other)]],
    );
    drawn(&d, &timeline, |rest, _| {
        assert!(holds(&rest.list, &timeline.targets()["3"].key), "at rest");
        let played = play(rest, &timeline, &At::step(1, 1000)).expect("plays");
        assert!(
            played
                .approximated
                .iter()
                .any(|u| u.target.as_deref() == Some("2")),
            "{:?}",
            played.approximated
        );
        assert!(holds(&played.frame.list, &timeline.targets()["3"].key));
        assert!(!holds(&played.frame.list, &timeline.targets()["4"].key));
    });
    // A shape the slide does not hold: nothing plays on it and nothing fails.
    let absent = BACKGROUND.replace(r#"spid="2""#, r#"spid="4294967295""#);
    let (d, timeline) = slide(&[vec![fade_in(10, &absent)]]);
    drawn(&d, &timeline, |rest, _| {
        let played = play(rest, &timeline, &At::step(0, 0)).expect("plays");
        assert!(holds(&played.frame.list, &timeline.targets()["2"].key));
    });
}

#[test]
fn a_background_its_drawing_does_not_hold_apart_is_reported() {
    let (d, timeline) = slide(&[vec![fade_in(10, BACKGROUND)]]);
    let whole = Frame::at_rest(render_slide(&d, 0, &RenderOptions::default()).expect("renders"));
    let played = play(&whole, &timeline, &At::step(1, 500)).expect("plays");
    let reported = played.approximated.iter();
    assert!(
        reported
            .clone()
            .any(|u| u.target.as_deref() == Some("2")
                && u.what.contains("the background of a shape")),
        "{:?}",
        played.approximated
    );
}
