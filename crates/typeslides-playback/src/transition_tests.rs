//! Transitions drawn by the rules measured on PowerPoint 16.114's movie of the playback
//! transition deck (`testing/vrt/cases/playback-transitions`).

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_ooxml::read_fragment;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;

use crate::planes_tests::{self, boxed};
use crate::tests::{black_then_white, deck, raster, rest, share_of_b, slide_xml};
use crate::transition::Toward;
use crate::{
    MediaSource, SlidePicture, SlideSound, SlideSummary, SlideTimeline, Transition, TransitionKind,
    TransitionSound, advances_after, has_motion, transition, transition_into,
};

/// The share of the incoming (white) slide over the outgoing (black) one at points given as
/// shares of the slide, the transition `body` drawn at `ms`.
fn shares(body: &str, ms: u32, points: &[(f64, f64)]) -> Vec<f64> {
    let (a, b, t) = black_then_white(body);
    let played = transition(&a, &b, &t, ms).expect("composes");
    played.frame.list.validate().expect("a valid list");
    let (pixels, w, h) = raster(&played);
    points
        .iter()
        .map(|&(x, y)| share_of_b(&pixels, w, x * f64::from(w), y * f64::from(h)))
        .collect()
}

#[test]
fn a_zoom_in_closes_a_window_on_the_outgoing_slide_unscaled() {
    let zoom = r#"<p:zoom dir="in"/>"#;
    assert!(!black_then_white(zoom).2.approximated());
    // At a quarter the window is half the slide's size about the centre: the outgoing slide at
    // the centre, the incoming one a tenth of the way in from the side and from the top.
    let quarter = shares(zoom, 250, &[(0.5, 0.5), (0.1, 0.5), (0.5, 0.1)]);
    assert!(
        quarter[0] < 0.02 && quarter[1] > 0.98 && quarter[2] > 0.98,
        "{quarter:?}"
    );
    // It closes by the middle, and the incoming slide holds.
    let late = shares(zoom, 520, &[(0.5, 0.5)]);
    assert!(late[0] > 0.98, "{late:?}");
}

#[test]
fn a_zoom_and_a_warp_that_state_no_way_go_outwards() {
    for name in ["p:zoom", "p14:warp"] {
        let kind = |dir: &str| black_then_white(&format!("<{name}{dir}/>")).2.kind;
        assert_eq!(kind(""), kind(r#" dir="out""#), "{name}");
        assert_ne!(kind(""), kind(r#" dir="in""#), "{name}");
    }
}

#[test]
fn a_zoom_out_opens_a_window_on_the_incoming_slide_over_the_second_half() {
    let zoom = r#"<p:zoom dir="out"/>"#;
    let early = shares(zoom, 490, &[(0.5, 0.5)]);
    assert!(early[0] < 0.02, "{early:?}");
    let late = shares(zoom, 750, &[(0.5, 0.5), (0.1, 0.5), (0.5, 0.1)]);
    assert!(
        late[0] > 0.98 && late[1] < 0.02 && late[2] < 0.02,
        "{late:?}"
    );
    let end = shares(zoom, 999, &[(0.001, 0.001)]);
    assert!(end[0] > 0.9, "open past the corners: {end:?}");
}

#[test]
fn the_measured_curves_and_the_fitted_models_report_as_measured() {
    for body in [
        r#"<p:pull dir="r"/>"#,
        r#"<p:pull dir="u"/>"#,
        r#"<p:pull dir="rd"/>"#,
        r#"<p:cover dir="l"/>"#,
        r#"<p:comb/>"#,
        r#"<p:blinds/>"#,
        r#"<p:checker/>"#,
        r#"<p:newsflash/>"#,
    ] {
        assert!(!black_then_white(body).2.approximated(), "{body}");
    }
}

#[test]
fn a_combs_bands_move_off_an_incoming_slide_that_stands_still() {
    // Half way the middle band has gone 0.288 of the width to the left: the incoming slide's box,
    // from a quarter to three quarters of the width, shows from there to its own right side.
    let shown = boxed(r#"<p:comb/>"#);
    let found = planes_tests::shares(&shown, 500, &[(0.73, 0.5), (0.7, 0.5), (0.97, 0.5)]);
    assert!(
        found[0] > 0.98 && found[1] < 0.02 && found[2] < 0.02,
        "{found:?}"
    );
    // No line between two bands that have not moved.
    let still = shares(r#"<p:comb/>"#, 10, &[(0.5, 1.0 / 7.0), (0.5, 3.0 / 7.0)]);
    assert!(still.iter().all(|&s| s < 0.02), "{still:?}");
}

#[test]
fn a_newsflash_grows_and_turns_the_incoming_slide_at_one_speed() {
    let flash = r#"<p:newsflash/>"#;
    // Half way it is half its size about the centre, turned by 3.5 radians (200.5 degrees), and
    // an eighth of the outgoing slide shows through it.
    let half = shares(flash, 500, &[(0.5, 0.5), (0.03, 0.5), (0.5, 0.05)]);
    assert!((half[0] - 0.875).abs() < 0.02, "{half:?}");
    assert!(half[1] < 0.02 && half[2] < 0.02, "{half:?}");
    // Its long side leans down to the right: the point near its end there is covered, the
    // mirrored one is not.
    let sides = shares(flash, 500, &[(0.72, 0.64), (0.72, 0.36)]);
    assert!(sides[0] > 0.8 && sides[1] < 0.02, "{sides:?}");
    // Past nine tenths nothing of the outgoing slide shows through.
    let late = shares(flash, 950, &[(0.5, 0.5)]);
    assert!(late[0] > 0.99, "{late:?}");
}

#[test]
fn a_show_that_comes_from_no_slide_fades_its_first_slide_in_from_black() {
    let (_, b, t) = black_then_white("<p:fade/>");
    let black = crate::Frame::black(&b).expect("a black picture");
    assert_eq!(black.list.bounds(), b.list.bounds(), "the slide's size");
    for (ms, low, high) in [(0, 0.0, 0.02), (500, 0.3, 0.7), (1000, 0.98, 1.0)] {
        let played = transition(&black, &b, &t, ms).expect("composes");
        let (pixels, w, h) = raster(&played);
        let share = share_of_b(&pixels, w, f64::from(w) / 2.0, f64::from(h) / 2.0);
        assert!(
            (low..=high).contains(&share),
            "at {ms} ms the white slide shows {share} over black"
        );
    }
}

#[test]
fn a_slide_moving_over_the_other_is_drawn_in_less_light() {
    // The white slide covers three quarters of the black one at 0.6 of the length.
    let cover = shares(r#"<p:cover dir="l"/>"#, 600, &[(0.9, 0.5), (0.1, 0.5)]);
    assert!(
        (cover[0] - 0.98).abs() < 0.006 && cover[1] < 0.01,
        "{cover:?}"
    );
    // Uncovered, the white slide has all of its light.
    let pull = shares(r#"<p:pull dir="l"/>"#, 600, &[(0.9, 0.5)]);
    assert!(pull[0] > 0.995, "{pull:?}");
}

/// The slide's width over its height in the test deck.
fn aspect() -> f64 {
    let (a, _, _) = black_then_white("<p:circle/>");
    let b = a.list.bounds();
    b.width / b.height
}

#[test]
fn the_soft_shapes_ramp_by_their_measure() {
    let wide = aspect();
    // Half way, a circle's edge is half shown where its distance from the centre is half the
    // half diagonal, the slide round on the slide.
    let reach = libm::hypot(wide, 1.0) / 2.0;
    let x = 0.5 * reach / wide;
    let circle = shares(
        "<p:circle/>",
        500,
        &[(0.5, 0.5), (0.5 + x, 0.5), (0.98, 0.5)],
    );
    assert!(circle[0] > 0.98, "{circle:?}");
    assert!((circle[1] - 0.5).abs() < 0.06, "{circle:?}");
    assert!(circle[2] < 0.3, "{circle:?}");
    // The edge runs linearly in time: a quarter of the way it is 0.35 shown a fifth of the
    // half diagonal out ((4/3 · 0.25 - 0.2) · 3 = 0.4 of the ramp).
    let early = shares("<p:circle/>", 250, &[(0.5 + 0.2 * reach / wide, 0.5)]);
    assert!((early[0] - 0.345).abs() < 0.06, "{early:?}");
    // A wheel of one spoke has shown a quarter turn clockwise from the top, not the left.
    let wheel = shares(r#"<p:wheel spokes="1"/>"#, 500, &[(0.8, 0.5), (0.2, 0.5)]);
    assert!(wheel[0] > 0.98 && wheel[1] < 0.02, "{wheel:?}");
    let reverse = shares(
        r#"<p14:wheelReverse spokes="1"/>"#,
        500,
        &[(0.8, 0.5), (0.2, 0.5)],
    );
    assert!(reverse[0] < 0.02 && reverse[1] > 0.98, "{reverse:?}");
    // The split from the centre line out shows its middle first, the band as wide as half.
    let split = shares(
        r#"<p:split orient="horz" dir="out"/>"#,
        500,
        &[(0.5, 0.5), (0.5, 0.25), (0.5, 0.02)],
    );
    assert!(
        split[0] > 0.98 && (split[1] - 0.5).abs() < 0.06 && split[2] < 0.02,
        "{split:?}"
    );
    for body in ["<p:circle/>", "<p:diamond/>", r#"<p:strips dir="rd"/>"#] {
        assert!(!black_then_white(body).2.approximated(), "{body}");
    }
}

#[test]
fn blinds_turn_their_slats_from_the_middle() {
    let blinds = r#"<p:blinds dir="horz"/>"#;
    let start = shares(blinds, 0, &[(0.3, 0.5), (0.3, 0.02)]);
    assert!(start.iter().all(|s| *s < 0.02), "{start:?}");
    // Half way the middle slats have turned to the incoming slide; the top one not yet.
    let half = shares(blinds, 500, &[(0.3, 0.5), (0.3, 0.02)]);
    assert!(half[0] > 0.9 && half[1] < 0.1, "{half:?}");
    let end = shares(blinds, 1000, &[(0.3, 0.5), (0.3, 0.02), (0.3, 0.98)]);
    assert!(end.iter().all(|s| *s > 0.98), "{end:?}");
}

#[test]
fn the_frames_of_a_3d_transition_draw_each_slide_once() {
    let (a, b, t) = black_then_white(r#"<p:blinds dir="vert"/>"#);
    let (mut drawn, mut reused) = (0, 0);
    for ms in (100..=900).step_by(100) {
        let played = transition(&a, &b, &t, ms).expect("composes");
        let r = typecore_raster::render(&played.frame.list, &played.frame.faces, 0.25)
            .expect("rasters");
        drawn += r.warped().0;
        reused += r.warped().1;
    }
    // The outgoing and the incoming slide, each drawn once; every later frame reuses them.
    assert!(drawn <= 2, "{drawn} drawn, {reused} reused");
    assert!(reused >= 9, "{drawn} drawn, {reused} reused");
}

#[test]
fn a_checker_turns_each_cell_at_its_delay() {
    let checker = r#"<p:checker/>"#;
    // The bottom left cell turns among the first, the top right among the last.
    let (first, last) = ((0.5 / 7.0, 4.5 / 5.0), (6.5 / 7.0, 0.5 / 5.0));
    let early = shares(checker, 100, &[first, last]);
    assert!(early.iter().all(|s| *s < 0.02), "{early:?}");
    let between = shares(checker, 600, &[first, last]);
    assert!(between[0] > 0.98 && between[1] < 0.02, "{between:?}");
    let (a, b, t) = black_then_white(checker);
    let played = transition(&a, &b, &t, 650).expect("composes");
    let r =
        typecore_raster::render(&played.frame.list, &played.frame.faces, 0.25).expect("rasters");
    let (drawn, reused) = r.warped();
    assert!(drawn + reused > 0, "the cells are laid on warps");
}

/// The middle cell of the checker across turns edge on at `(d + PI / 8) / S` of the
/// transition: its delay `d` is its share across, 0.5, plus 0.52 times its draw of the cells'
/// sequence, 0.8022, so it shows the incoming slide from 568 ms of a second on.
#[test]
fn the_middle_checker_cell_shows_the_incoming_slide_at_its_delay() {
    let checker = r#"<p:checker/>"#;
    // A point on the card, a little right of the line it turns about.
    let on_card = (0.51, 0.5);
    let before = shares(checker, 530, &[on_card]);
    assert!(before[0] < 0.02, "{before:?}");
    let after = shares(checker, 610, &[on_card]);
    assert!(after[0] > 0.5, "{after:?}");
}

/// The middle blinds slats start turning at once: by 250 ms of a second a middle slat has
/// turned past 30 degrees and the side after its front, the incoming slide, shows.
#[test]
fn the_middle_blinds_slats_start_at_once() {
    let blinds = r#"<p:blinds dir="horz"/>"#;
    let band: Vec<(f64, f64)> = (0..16)
        .map(|k| (0.3, (6.0 + f64::from(k) / 8.0) / 14.0))
        .collect();
    let early = shares(blinds, 250, &band);
    assert!(early.iter().any(|s| *s > 0.1), "{early:?}");
}

#[test]
fn a_random_transition_is_one_of_powerpoints_picks_seeded_by_the_slide() {
    use crate::{TransitionKind, random_pick};
    // The same key picks the same transition on every run.
    assert_eq!(
        random_pick("ppt/slides/slide3.xml"),
        random_pick("ppt/slides/slide3.xml")
    );
    // Over many keys the kinds come out about as often as PowerPoint drew them in 360 random
    // transitions: cover 64 times, the dissolve 17, the strips never.
    let mut cover = 0;
    let mut dissolve = 0;
    let n = 36_000;
    for i in 0..n {
        match random_pick(&format!("slide{i}")) {
            TransitionKind::Cover(_) => cover += 1,
            TransitionKind::Dissolve => dissolve += 1,
            TransitionKind::Cut { .. }
            | TransitionKind::Blinds { .. }
            | TransitionKind::Checker { .. }
            | TransitionKind::Fade {
                through_black: true,
            }
            | TransitionKind::Pull(_)
            | TransitionKind::RandomBar { .. }
            | TransitionKind::Wipe(_)
            | TransitionKind::Zoom { .. }
            | TransitionKind::Split { .. }
            | TransitionKind::Wheel(1..=4) => {}
            other => panic!("{other:?} is not among PowerPoint's picks"),
        }
    }
    assert!((5_900..6_900).contains(&cover), "{cover}");
    assert!((1_450..1_950).contains(&dissolve), "{dissolve}");
    // The slide reports that the pick is its own, not PowerPoint's.
    let (a, b, t) = black_then_white("<p:random/>");
    assert!(t.random);
    let played = transition(&a, &b, &t, 500).expect("composes");
    assert!(
        played
            .approximated
            .iter()
            .any(|u| u.what.starts_with("p:random")),
        "{:?}",
        played.approximated
    );
}

#[test]
fn a_cut_through_black_holds_the_slide_before_for_half_its_length() {
    // Read from PowerPoint 16.114's movie at lengths of 100 to 2000 ms: the slide before for the
    // first half, black for the second, then the slide.
    let d = deck(&[
        slide_xml("", "FFFFFF", "", ""),
        slide_xml(
            "",
            "FF0000",
            r#"<p:transition spd="slow" p14:dur="1000"><p:cut thruBlk="1"/></p:transition>"#,
            "",
        ),
    ]);
    let t = Transition::of(d.slides[1].slide.transition.as_deref(), &d.slides[1].key)
        .expect("a transition");
    assert_eq!(t.duration, 1000);
    assert!(!t.approximated());
    for (ms, colour) in [
        (0, [255, 255, 255]),
        (490, [255, 255, 255]),
        (510, [0, 0, 0]),
        (990, [0, 0, 0]),
        (1000, [255, 0, 0]),
    ] {
        let played = transition(&rest(&d, 0), &rest(&d, 1), &t, ms).expect("composes");
        assert_eq!(raster(&played).0[..3], colour, "{ms}");
    }
}

/// Two slides, the second stating `own`, over a layout that states `above`, under a master that
/// states `top`.
fn over_layout(own: &str, above: Option<&str>, top: Option<&str>) -> Deck {
    let mut d = deck(&[
        slide_xml("", "000000", "", ""),
        slide_xml("", "FFFFFF", own, ""),
    ]);
    let key = d.slides[1].layout.clone();
    let stated = |xml: Option<&str>| {
        xml.map(|xml| {
            let t = read_fragment::<p::SlideTransition>(xml.as_bytes()).expect("a transition");
            Box::new(t)
        })
    };
    for master in &mut d.masters {
        master.master.transition = stated(top);
    }
    for layout in d.masters.iter_mut().flat_map(|m| &mut m.layouts) {
        if layout.key == key {
            layout.layout.transition = stated(above);
            layout.rels.push(Relationship {
                id: "rIdChime".into(),
                kind: RelKind::Audio,
                target: RelTarget::Asset("ppt/media/chime.wav".into()),
            });
        }
    }
    d
}

#[test]
fn a_transition_of_the_layout_or_the_master_marks_the_slide_but_gives_it_no_time() {
    const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
    let above = format!(r#"<p:transition {NS} advTm="800"><p:push dir="u"/></p:transition>"#);
    let bare = r#"<p:transition advTm="1500"/>"#;
    for (own, layout, master, marked, after) in [
        ("", Some(above.as_str()), None, true, None),
        ("", None, Some(above.as_str()), true, None),
        (
            bare,
            Some(above.as_str()),
            Some(above.as_str()),
            false,
            Some(1500),
        ),
        ("", None, None, false, None),
    ] {
        let d = over_layout(own, layout, master);
        let slide = &d.slides[1];
        assert_eq!(has_motion(&d, slide), marked, "{own} {layout:?} {master:?}");
        assert_eq!(
            advances_after(&slide.slide),
            after,
            "{own} {layout:?} {master:?}"
        );
    }
}

#[test]
fn a_slide_without_a_transition_comes_in_by_its_layouts_or_its_masters() {
    const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    let above = format!(
        r#"<p:transition {NS} spd="slow" advClick="0" advTm="800"><p:push dir="u"/><p:sndAc><p:stSnd><p:snd r:embed="rIdChime" name="chime.wav"/></p:stSnd></p:sndAc></p:transition>"#
    );
    let top = format!(r#"<p:transition {NS} spd="med"><p:wipe dir="r"/></p:transition>"#);
    let d = over_layout("", Some(&above), Some(&top));
    let summary = SlideSummary::of(&d, 1).expect("a slide");
    let push = Transition::of(
        d.masters[0].layouts[0].layout.transition.as_deref(),
        &d.slides[1].key,
    );
    assert!(push.is_some_and(|t| t.kind == TransitionKind::Push(Toward::Up)));
    assert_eq!(summary.transition, push);
    assert_eq!(summary.advance_after, Some(800));
    assert!(!summary.advance_on_click);
    let chime = SlideSound::read(&d, 1).transition;
    assert!(
        matches!(&chime, Some(TransitionSound::Start(s)) if s.source == MediaSource::Embedded("ppt/media/chime.wav".into())),
        "{chime:?}"
    );
    let rests = [rest(&d, 0), rest(&d, 1)];
    let timelines = [0, 1].map(|i| SlideTimeline::read(&d, i).expect("reads"));
    let picture = |i: usize| SlidePicture {
        rest: &rests[i],
        timeline: &timelines[i],
    };
    assert!(transition_into(&d, 1, picture(0), picture(1), 500).is_ok());
    // A slide that has a p:transition keeps to it, also where it names no transition.
    let bare = r#"<p:transition advClick="0" advTm="1500"/>"#;
    let d = over_layout(bare, Some(&above), Some(&top));
    let summary = SlideSummary::of(&d, 1).expect("a slide");
    assert_eq!(summary.transition, None);
    assert_eq!(summary.advance_after, Some(1500));
    assert_eq!(SlideSound::read(&d, 1).transition, None);
    // Without one on the slide and on its layout the master's plays.
    let d = over_layout("", None, Some(&top));
    let summary = SlideSummary::of(&d, 1).expect("a slide");
    let wipe = summary.transition.expect("the master's transition");
    assert_eq!(
        (wipe.kind, wipe.duration),
        (TransitionKind::Wipe(Toward::Right), 750)
    );
    assert_eq!(summary.advance_after, None);
    assert!(summary.advance_on_click);
}

#[test]
fn a_flash_whites_out_and_its_light_goes_back_over_the_incoming_slide() {
    let flash = "<p14:flash/>";
    assert!(!black_then_white(flash).2.approximated());
    // Black shows the added light alone, (0.05 - 0.0133) / 0.186, while it comes.
    let coming = shares(flash, 50, &[(0.5, 0.5)]);
    assert!((coming[0] - 0.1973).abs() < 0.02, "{coming:?}");
    // From 0.108 to 0.148 all is white, over the black slide too.
    let white = shares(flash, 130, &[(0.5, 0.5)]);
    assert!(white[0] > 0.99, "{white:?}");
    // The black slide still stands at a fifth, under 0.93 of the light.
    let going = shares(flash, 200, &[(0.5, 0.5)]);
    assert!((going[0] - 0.9302).abs() < 0.02, "{going:?}");
}
