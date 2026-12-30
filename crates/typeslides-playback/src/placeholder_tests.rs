//! The effects of a layout and a master on the text of the placeholders a slide fills, and of the
//! slide on its empty ones (`placeholders.rs`), as PowerPoint 16.114 played them in the movies of
//! `testing/powerpoint-probes/layout-text`.

use std::time::Instant;

use typecore_ooxml::read_fragment;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;

use crate::growth_tests::grows_with_its_size;
use crate::paragraph_tests::rest;
use crate::stage_tests::Running;
use crate::tests::{NS, deck, slide_xml, timing};
use crate::{At, Frame, SlideTimeline};

const CLICK: &str = "clickEffect";
const WITH: &str = "withEffect";
/// The levels of a slide's paragraphs.
const FLAT: &[usize] = &[0, 0, 0];
const NESTED: &[usize] = &[0, 1, 1, 0, 2, 0];

/// A placeholder of `paragraphs`, a line of text of each level; one of a layout or a master
/// (`placed`) states where it stands.
fn placeholder(spid: u32, ph: &str, paragraphs: &[usize], placed: bool) -> String {
    let lines: String = paragraphs
        .iter()
        .map(|level| {
            format!(r#"<a:p><a:pPr lvl="{level}"/><a:r><a:rPr lang="en-US"/><a:t>line</a:t></a:r></a:p>"#)
        })
        .collect();
    let text = if lines.is_empty() {
        r#"<a:p><a:endParaRPr lang="en-US"/></a:p>"#
    } else {
        &lines
    };
    let place = if placed {
        format!(
            r#"<a:xfrm><a:off x="914400" y="{}"/><a:ext cx="6096000" cy="1524000"/></a:xfrm>"#,
            1_600_000 * i64::from(spid - 2)
        )
    } else {
        String::new()
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name=""/><p:cNvSpPr/><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr>{place}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{text}</p:txBody></p:sp>"#
    )
}

const BODY: &str = r#"type="body" idx="1""#;
const TITLE: &str = r#"type="title""#;

/// The body (2) and the title (3) of a layout or a master.
fn templates() -> String {
    placeholder(2, BODY, &[0, 1, 2, 3, 4], true) + &placeholder(3, TITLE, &[0], true)
}

/// A slide of the body 12, its paragraphs of the levels `body`, and the title 13.
fn slide(body: &[usize], timing: &str) -> String {
    let tree = placeholder(12, BODY, body, false) + &placeholder(13, TITLE, &[0], false);
    slide_xml(&tree, "308080", "", timing)
}

/// A part of the kind `sldLayout` or `sldMaster` that plays `timing`.
fn part(kind: &str, timing: &str) -> String {
    format!(
        r#"<p:{kind} {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}</p:spTree></p:cSld>{timing}</p:{kind}>"#,
        templates()
    )
}

/// A slide's timeline and the slide drawn at rest, which holds the boxes of its paragraphs.
struct Played {
    timeline: SlideTimeline,
    rest: Frame,
}

/// The first slide of a deck of `slide`, whose layout plays `layout` and whose master `master`.
fn played(slide: String, layout: &str, master: &str) -> Played {
    let deck = laid_out(slide, layout, master);
    Played {
        timeline: SlideTimeline::read(&deck, 0).expect("reads"),
        rest: rest(&deck, 0, true),
    }
}

impl Played {
    /// The step the target `id` comes in at and how long after its start, to 100 ms.
    fn comes(&self, id: &str) -> (usize, u32) {
        let visible = |step: usize, t: u32| {
            let state = self.timeline.state_in(&self.rest, &At::step(step, t));
            assert!(state.approximated.is_empty(), "{:?}", state.approximated);
            state.shapes.get(id).is_none_or(|s| s.visible)
        };
        let step = (0..self.timeline.steps())
            .find(|step| visible(*step, 5000))
            .expect("it comes in");
        let t = (0..=5000).step_by(100).find(|t| visible(step, *t));
        (step, t.expect("within its step"))
    }

    /// The steps the paragraphs of the slide's body come in at.
    fn steps(&self, paragraphs: &[usize]) -> Vec<usize> {
        (0..paragraphs.len())
            .map(|i| self.comes(&format!("12#p{i}-{i}")).0)
            .collect()
    }
}

/// A deck of `slide` over a layout and a master of the placeholders of [`templates`].
fn laid_out(slide: String, layout: &str, master: &str) -> Deck {
    let mut deck = deck(&[slide]);
    let key = deck.slides[0].layout.clone();
    for m in &mut deck.masters {
        for l in m.layouts.iter_mut().filter(|l| l.key == key) {
            let xml = part("sldLayout", layout);
            let made = read_fragment::<p::SlideLayout>(xml.as_bytes()).expect("a layout");
            (l.layout.c_sld, l.layout.timing) = (made.c_sld, made.timing);
        }
        let xml = part("sldMaster", master);
        let made = read_fragment::<p::SlideMaster>(xml.as_bytes()).expect("a master");
        (m.master.c_sld, m.master.timing) = (made.c_sld, made.timing);
    }
    deck
}

/// The behaviour that brings in `target`, what stands in its `p:spTgt`.
fn shown(spid: u32, target: &str) -> String {
    format!(
        r#"<p:set><p:cBhvr><p:cTn dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}">{target}</p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>"#
    )
}

/// An entrance starting `delay` ms after its group, `attrs` of its node beside its type.
fn entrance(node_type: &str, delay: u32, attrs: &str, change: &str) -> String {
    format!(
        r#"<p:par><p:cTn {attrs} presetID="1" presetClass="entr" fill="hold" nodeType="{node_type}"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst><p:childTnLst>{change}</p:childTnLst></p:cTn></p:par>"#
    )
}

/// The clicks of the entrances of the body's paragraphs, each of its node type in `nodes`.
fn by_paragraph(nodes: &[&str]) -> Vec<Vec<String>> {
    let mut clicks: Vec<Vec<String>> = Vec::new();
    for (i, node_type) in nodes.iter().enumerate() {
        let range = format!(r#"<p:txEl><p:pRg st="{i}" end="{i}"/></p:txEl>"#);
        let attrs = format!(r#"id="{}" grpId="0""#, 10 + i);
        let effect = entrance(node_type, 0, &attrs, &shown(2, &range));
        match clicks.last_mut() {
            Some(click) if *node_type != CLICK => click[0].push_str(&effect),
            _ => clicks.push(vec![effect]),
        }
    }
    clicks
}

/// `clicks` built by paragraph, each level by its node type and delay in `levels`.
fn built(clicks: &[Vec<String>], levels: &[(&str, u32)]) -> String {
    let listed: String = levels
        .iter()
        .enumerate()
        .map(|(i, (node_type, delay))| {
            let effect = entrance(node_type, *delay, "", &shown(2, ""));
            format!(
                r#"<p:tmpl lvl="{}"><p:tnLst>{effect}</p:tnLst></p:tmpl>"#,
                i + 1
            )
        })
        .collect();
    let listed = if listed.is_empty() {
        listed
    } else {
        format!("<p:tmplLst>{listed}</p:tmplLst>")
    };
    let builds = format!(r#"<p:bldP spid="2" grpId="0" build="p">{listed}</p:bldP>"#);
    timing(clicks).replace(
        "</p:timing>",
        &format!("<p:bldLst>{builds}</p:bldLst></p:timing>"),
    )
}

#[test]
fn a_layouts_paragraph_build_gives_each_paragraph_of_the_slide_the_effect_of_its_level() {
    let clicks = |nodes: &[&'static str]| -> Vec<(&'static str, u32)> {
        nodes.iter().map(|node| (*node, 0)).collect()
    };
    let (first, second) = (
        [CLICK, WITH, WITH, WITH, WITH],
        [CLICK, CLICK, WITH, WITH, WITH],
    );
    let all = [CLICK; 5];
    // The layout's own paragraph effects, the ones it lists by level, and the steps the slide's
    // paragraphs come in at.
    let rows = [
        (&first[..], clicks(&first), [1, 1, 1, 2, 2, 3]),
        (&second[..], clicks(&second), [1, 2, 3, 4, 4, 5]),
        (&all[..], clicks(&all), [1, 2, 3, 4, 5, 6]),
        // Without a list of effects by level the first level is clicked through.
        (&all[..], Vec::new(), [1, 1, 1, 2, 2, 3]),
        // A level the list leaves out goes with the paragraph above it.
        (&all[..2], clicks(&all[..2]), [1, 2, 3, 4, 4, 5]),
    ];
    for (nodes, levels, nested) in rows {
        let layout = built(&by_paragraph(nodes), &levels);
        let shown = played(slide(NESTED, ""), &layout, "");
        let unplayed = shown.timeline.unplayed();
        assert!(unplayed.is_empty(), "{unplayed:?}");
        assert_eq!(shown.steps(NESTED), nested, "{nodes:?} {levels:?}");
        assert_eq!(
            shown.timeline.steps(),
            nested[5] + 1,
            "{nodes:?} {levels:?}"
        );
        let shown = played(slide(FLAT, ""), &layout, "");
        assert_eq!(shown.steps(FLAT), [1, 2, 3], "{nodes:?} {levels:?}");
        assert_eq!(shown.timeline.steps(), 4, "{nodes:?} {levels:?}");
    }
}

#[test]
fn a_levels_effect_keeps_its_node_type_and_delay_whatever_the_layouts_own_paragraphs_play() {
    let levels = [
        (CLICK, 0),
        (WITH, 300),
        (WITH, 600),
        (WITH, 900),
        (WITH, 1200),
    ];
    let layout = built(&by_paragraph(&[CLICK; 5]), &levels);
    let shown = played(slide(NESTED, ""), &layout, "");
    let come: Vec<(usize, u32)> = (0..6)
        .map(|i| shown.comes(&format!("12#p{i}-{i}")))
        .collect();
    assert_eq!(come, [(1, 0), (1, 300), (1, 300), (2, 0), (2, 600), (3, 0)]);
}

#[test]
fn a_layouts_paragraph_effects_without_a_build_play_on_the_whole_placeholder() {
    let shown = played(slide(FLAT, ""), &timing(&by_paragraph(&[CLICK; 5])), "");
    assert_eq!(shown.timeline.steps(), 6, "each stays a step");
    assert_eq!(
        shown.comes("12"),
        (1, 0),
        "the first brings all the text in"
    );
}

#[test]
fn a_masters_build_plays_on_the_slide_and_the_effect_before_it_stays_before_it() {
    let title = entrance(CLICK, 0, r#"id="30" grpId="0""#, &shown(3, ""));
    let mut clicks = vec![vec![title]];
    clicks.extend(by_paragraph(&[CLICK, WITH, WITH, WITH, WITH]));
    let levels = [(CLICK, 0), (WITH, 0), (WITH, 0), (WITH, 0), (WITH, 0)];
    let shown = played(slide(NESTED, ""), "", &built(&clicks, &levels));
    assert_eq!(shown.comes("13"), (1, 0));
    assert_eq!(shown.steps(NESTED), [2, 2, 2, 3, 3, 4]);
    let still = slide(NESTED, "").replacen("<p:sld ", r#"<p:sld showMasterPhAnim="0" "#, 1);
    let shown = played(still, "", &built(&clicks, &levels));
    assert_eq!(shown.comes("12#p5-5"), (0, 0));
    assert_eq!(shown.comes("13"), (0, 0));
}

/// The two pair by their index whatever their types, so an effect of a layout's placeholder plays on
/// the slide's of its index and on none of another, one of its type neither.
#[test]
fn a_layouts_effect_plays_on_the_slides_placeholder_of_its_index_alone() {
    let click = |id: u32, spid: u32| {
        let attrs = format!(r#"id="{id}" grpId="0""#);
        vec![entrance(CLICK, 0, &attrs, &shown(spid, ""))]
    };
    let effects = timing(&[click(30, 3), click(31, 2)]);
    let comes = |ph: &str, layout: &str, master: &str| {
        let tree = placeholder(4, ph, &[0], true) + &placeholder(13, TITLE, &[0], false);
        let shown = played(slide_xml(&tree, "308080", "", ""), layout, master);
        assert_eq!(shown.comes("13"), (1, 0), "{ph}");
        shown.comes("4")
    };
    for (ph, step) in [
        (BODY, 2),
        (r#"type="subTitle" idx="1""#, 2),
        (r#"idx="1""#, 2),
        (r#"type="body" idx="5""#, 0),
    ] {
        assert_eq!(comes(ph, &effects, "").0, step, "{ph} on the layout's");
        assert_eq!(comes(ph, "", &effects).0, step, "{ph} on the master's");
    }
}

#[test]
fn an_effect_put_on_an_empty_placeholder_is_no_step_until_the_placeholder_is_filled() {
    let own = |marked: &str| {
        let effect = |id: u32, spid: u32, attrs: &str| {
            entrance(CLICK, 0, &format!(r#"id="{id}" {attrs}"#), &shown(spid, ""))
        };
        timing(&[vec![effect(10, 12, marked)], vec![effect(20, 13, "")]])
    };
    let marked = own(r#"nodePh="1""#);
    let shown = played(slide(&[], &marked), "", "");
    assert_eq!((shown.timeline.steps(), shown.comes("13")), (2, (1, 0)));
    let shown = played(slide(&[], &own("")), "", "");
    assert_eq!((shown.timeline.steps(), shown.comes("13")), (3, (2, 0)));
}

/// `count` groups of effects on the body's first paragraph in a layout, each in a step of its own, and
/// the build of each by paragraph.
fn groups(count: u32) -> String {
    let range = r#"<p:txEl><p:pRg st="0" end="0"/></p:txEl>"#;
    let clicks: Vec<Vec<String>> = (0..count)
        .map(|k| {
            let attrs = format!(r#"id="{}" grpId="{k}""#, 100_000 + k);
            vec![entrance(CLICK, 0, &attrs, &shown(2, range))]
        })
        .collect();
    let builds: String = (0..count)
        .map(|k| format!(r#"<p:bldP spid="2" grpId="{k}" build="p"/>"#))
        .collect();
    timing(&clicks).replace(
        "</p:timing>",
        &format!("<p:bldLst>{builds}</p:bldLst></p:timing>"),
    )
}

#[test]
fn many_builds_of_a_layout_do_not_each_go_through_its_sequence() {
    let few = laid_out(slide(FLAT, ""), &groups(20), "");
    let read = SlideTimeline::read(&few, 0).expect("reads");
    assert_eq!(read.steps(), 1 + 20 * FLAT.len());
    assert!(read.unplayed().is_empty());
    let decks = [1000, 3000].map(|count| laid_out(slide(FLAT, ""), &groups(count), ""));
    grows_with_its_size(|_| {
        decks.each_ref().map(|deck| {
            let from = Instant::now();
            let read = SlideTimeline::read(deck, 0).expect("reads");
            let took = from.elapsed();
            let said: Vec<_> = read
                .unplayed()
                .iter()
                .map(|unplayed| unplayed.what)
                .collect();
            assert_eq!(
                said,
                ["more builds of a layout by paragraph than a slide's text is given"]
            );
            took
        })
    });
}

/// What a slide does not play from its start, on the layout's part and on its own, is no news of what
/// comes on it.
#[test]
fn a_position_does_not_report_again_what_the_builds_of_a_layout_leave_out() {
    let turned = r#"<p:txEl><p:pRg st="1" end="0"/></p:txEl>"#;
    let own = timing(&[vec![entrance(CLICK, 0, r#"id="10""#, &shown(12, turned))]]);
    let mut show = Running::on(&laid_out(slide(FLAT, &own), &groups(1000), ""));
    let known: Vec<_> = show.timeline.unplayed().iter().map(|u| u.what).collect();
    assert_eq!(
        known,
        [
            "more builds of a layout by paragraph than a slide's text is given",
            "a paragraph range out of bounds"
        ]
    );
    show.click();
    show.wait(10);
    assert!(show.timeline.state(&show.place()).approximated.is_empty());
}
