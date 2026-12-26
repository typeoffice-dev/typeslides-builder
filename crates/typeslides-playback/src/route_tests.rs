//! The show's way through links: custom shows with and without return, and the last slide
//! viewed (`crate::route`).

use typecore_draw::Jump;
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_ooxml::read_fragment;
use typeslides_model::deck::{Deck, SLIDE_RELATIONSHIP};
use typeslides_model::schema::p;
use typeslides_render::CUSTOM_SHOW;

use crate::tests::{deck, slide_xml};
use crate::{
    Input, Position, Route, ShowKind, ShowPlan, ShowSettings, ShowSetup, ShowSlides,
    named_custom_shows,
};

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

/// Six still slides; custom show 0 plays slides 5 and 6, custom show 1 slide 4.
fn six() -> Deck {
    let slides: Vec<String> = (0..6).map(|_| slide_xml("", "308080", "", "")).collect();
    let mut d = deck(&slides);
    for n in 1..=6 {
        d.presentation_rels.push(Relationship {
            id: format!("rIdShow{n}"),
            kind: SLIDE_RELATIONSHIP,
            target: RelTarget::Product(ProductTarget::Unit(format!("slides/slide{n}"))),
        });
    }
    d.presentation.cust_show_lst = Some(Box::new(
        read_fragment::<p::CustomShowList>(
            format!(
                r#"<p:custShowLst {NS}><p:custShow name="CS" id="0"><p:sldLst><p:sld r:id="rIdShow5"/><p:sld r:id="rIdShow6"/></p:sldLst></p:custShow><p:custShow name="CS2" id="1"><p:sldLst><p:sld r:id="rIdShow4"/></p:sldLst></p:custShow></p:custShowLst>"#
            )
            .as_bytes(),
        )
        .expect("the list reads"),
    ));
    d
}

fn at(slide: usize) -> Position {
    Position::Step {
        slide,
        step: 0,
        t: 0,
        shown: 0,
    }
}

fn slide_of(p: &Position) -> Option<usize> {
    match p {
        Position::Step { slide, .. } | Position::Transition { slide, .. } => Some(*slide),
        Position::End => None,
    }
}

#[test]
fn a_custom_show_plays_its_slides_and_returns() {
    let d = six();
    let plan = ShowPlan::new(&d);
    assert_eq!(plan.custom_show(0), Some(&[4, 5][..]));
    let mut route = Route::new();
    let jump = Input::Jump(Jump::Product {
        kind: CUSTOM_SHOW,
        id: 0,
        back: true,
    });
    let first = plan.next_routed(&at(0), &mut route, jump);
    assert_eq!(slide_of(&first), Some(4));
    assert_eq!(route.custom_show(), Some(&[4, 5][..]));
    let second = plan.next_routed(&first, &mut route, Input::Click);
    assert_eq!(slide_of(&second), Some(5));
    // Past the custom show's last slide the show is back on the slide that held the link.
    let back = plan.next_routed(&second, &mut route, Input::Click);
    assert_eq!(back, at(0));
    assert_eq!(route.custom_show(), None);
    // And it goes on in its own order from there.
    let on = plan.next_routed(&back, &mut route, Input::Click);
    assert_eq!(slide_of(&on), Some(1));
}

#[test]
fn a_slide_a_custom_show_lists_twice_plays_twice_in_its_places() {
    // PowerPoint 16.114 plays a show listing slide 1 twice as slide 1, slide 1, then the end
    // (measured); here slides 5, 4, 5, 6 then the end, forward and back.
    let d = repeating();
    let plan = ShowPlan::new(&d);
    let mut route = Route::new();
    let jump = Input::Jump(Jump::Product {
        kind: CUSTOM_SHOW,
        id: 0,
        back: false,
    });
    let first = plan.next_routed(&Position::End, &mut route, jump);
    assert_eq!(
        played(&plan, &mut route, first),
        [Some(4), Some(3), Some(4), Some(5), None]
    );
    let mut route = Route::new();
    let mut here = plan.next_routed(&Position::End, &mut route, jump);
    for _ in 0..3 {
        here = plan.next_routed(&here, &mut route, Input::Jump(Jump::Next));
    }
    assert_eq!(slide_of(&here), Some(5));
    let mut back = Vec::new();
    for _ in 0..4 {
        here = plan.next_routed(&here, &mut route, Input::Back);
        back.push(slide_of(&here));
    }
    assert_eq!(back, [Some(4), Some(3), Some(4), Some(4)]);
}

/// `six` with custom show 0 playing slides 5, 4, 5, 6.
fn repeating() -> Deck {
    listing(&[5, 4, 5, 6])
}

/// `six` with custom show 0 playing `slides` (numbers from 1).
fn listing(slides: &[usize]) -> Deck {
    let mut d = six();
    let entries: String = slides
        .iter()
        .map(|n| format!(r#"<p:sld r:id="rIdShow{n}"/>"#))
        .collect();
    d.presentation.cust_show_lst = Some(Box::new(
        read_fragment::<p::CustomShowList>(
            format!(
                r#"<p:custShowLst {NS}><p:custShow name="CS" id="0"><p:sldLst>{entries}</p:sldLst></p:custShow></p:custShowLst>"#
            )
            .as_bytes(),
        )
        .expect("the list reads"),
    ));
    d
}

/// `d` with its show settings playing custom show 0.
fn playing_show_0(mut d: Deck) -> Deck {
    let mut props = d.presentation_properties.clone().unwrap_or_default();
    let mut show = props.show_pr.as_deref().cloned().unwrap_or_default();
    show.choice_2 = Some(p::ShowPropertiesChoice2Choice::CustShow(Box::new(
        p::CustomShowId {
            id: Some(0),
            ..Default::default()
        },
    )));
    props.show_pr = Some(Box::new(show));
    d.presentation_properties = Some(props);
    d
}

#[test]
fn a_slide_listed_twice_in_a_row_plays_twice_then_the_show_ends() {
    // The measured case: PowerPoint 16.114 plays a show listing slide 1 twice as slide 1, slide
    // 1, then the end screen, from its menu and from the show settings alike.
    let jump = Input::Jump(Jump::Product {
        kind: CUSTOM_SHOW,
        id: 0,
        back: false,
    });
    let linked = ShowPlan::new(&listing(&[1, 1]));
    let mut route = Route::new();
    let first = linked.next_routed(&Position::End, &mut route, jump);
    assert_eq!(played(&linked, &mut route, first), [Some(0), Some(0), None]);
    let set = ShowPlan::new(&playing_show_0(listing(&[1, 1])));
    assert_eq!(set.order(), [0, 0]);
    let mut route = Route::new();
    assert_eq!(
        played(&set, &mut route, set.start()),
        [Some(0), Some(0), None]
    );
    // Back from the second place goes to the first, and stays there.
    let mut route = Route::new();
    let second = set.next_routed(&set.start(), &mut route, Input::Click);
    assert_eq!(route.custom_show(), Some(&[0, 0][..]));
    let back = set.next_routed(&second, &mut route, Input::Back);
    assert_eq!(slide_of(&back), Some(0));
    assert_eq!(set.next_routed(&back, &mut route, Input::Back), back);
    assert_eq!(
        slide_of(&set.next_routed(&back, &mut route, Input::Click)),
        Some(0)
    );
    assert_eq!(
        set.next_routed(&second, &mut route, Input::Click),
        Position::End
    );
}

/// The slides a show plays from `start`, clicking until it ends (at most 20 moves).
fn played(plan: &ShowPlan, route: &mut Route, start: Position) -> Vec<Option<usize>> {
    let mut here = start;
    let mut out = vec![slide_of(&here)];
    for _ in 0..20 {
        if here == Position::End {
            break;
        }
        here = plan.next_routed(&here, route, Input::Click);
        out.push(slide_of(&here));
    }
    out
}

#[test]
fn show_settings_playing_a_show_that_repeats_a_slide_play_it_in_its_places() {
    // PowerPoint 16.114, show settings playing a show that lists slide 1 twice: slide 1, slide
    // 1, then the end (measured).
    let d = playing_show_0(repeating());
    let plan = ShowPlan::new(&d);
    assert_eq!(plan.order(), [4, 3, 4, 5]);
    let mut route = Route::new();
    assert_eq!(
        played(&plan, &mut route, plan.start()),
        [Some(4), Some(3), Some(4), Some(5), None]
    );
    // A jump to a slide plays on from its first place.
    let mut route = Route::new();
    let to = plan.next_routed(&plan.start(), &mut route, Input::Go(3));
    assert_eq!(
        played(&plan, &mut route, to),
        [Some(3), Some(4), Some(5), None]
    );
}

#[test]
fn a_custom_show_without_return_ends_the_show() {
    let d = six();
    let plan = ShowPlan::new(&d);
    let mut route = Route::new();
    let jump = Input::Jump(Jump::Product {
        kind: CUSTOM_SHOW,
        id: 0,
        back: false,
    });
    let first = plan.next_routed(&at(0), &mut route, jump);
    let second = plan.next_routed(&first, &mut route, Input::Click);
    assert_eq!(slide_of(&second), Some(5));
    assert_eq!(
        plan.next_routed(&second, &mut route, Input::Click),
        Position::End
    );
}

#[test]
fn back_in_a_custom_show_follows_its_slides_and_stops_at_its_first() {
    // PowerPoint 16.114 (testing/powerpoint-probes/show-links): from the custom show's second
    // slide back goes to its first, and back from its first stays there.
    let d = six();
    let plan = ShowPlan::new(&d);
    let mut route = Route::new();
    let jump = Input::Jump(Jump::Product {
        kind: CUSTOM_SHOW,
        id: 0,
        back: true,
    });
    let first = plan.next_routed(&at(2), &mut route, jump);
    let second = plan.next_routed(&first, &mut route, Input::Click);
    let again = plan.next_routed(&second, &mut route, Input::Back);
    assert_eq!(slide_of(&again), Some(4));
    let stays = plan.next_routed(&again, &mut route, Input::Back);
    assert_eq!(stays, again);
    assert_eq!(route.custom_show(), Some(&[4, 5][..]));
}

#[test]
fn the_last_slide_viewed_is_where_the_show_was_before() {
    let d = six();
    let plan = ShowPlan::new(&d);
    let mut route = Route::new();
    let last = Input::Jump(Jump::LastViewed);
    assert_eq!(plan.next_routed(&at(0), &mut route, last), at(0));
    let third = plan.next_routed(&at(0), &mut route, Input::Go(2));
    assert_eq!(route.last_viewed(), Some(0));
    let again = plan.next_routed(&third, &mut route, last);
    assert_eq!(slide_of(&again), Some(0));
    // The jump back is a move of its own: the last slide viewed is now the third.
    assert_eq!(route.last_viewed(), Some(2));
    assert_eq!(
        slide_of(&plan.next_routed(&again, &mut route, last)),
        Some(2)
    );
}

#[test]
fn a_custom_show_link_to_a_show_the_deck_lacks_stays() {
    let d = six();
    let plan = ShowPlan::new(&d);
    let mut route = Route::new();
    let jump = Input::Jump(Jump::Product {
        kind: CUSTOM_SHOW,
        id: 7,
        back: true,
    });
    assert_eq!(plan.next_routed(&at(1), &mut route, jump), at(1));
    assert_eq!(plan.next(&at(1), jump), at(1));
    // Without a route the plan still goes to a custom show's first slide.
    let plain = plan.next(
        &at(1),
        Input::Jump(Jump::Product {
            kind: CUSTOM_SHOW,
            id: 1,
            back: true,
        }),
    );
    assert_eq!(slide_of(&plain), Some(3));
}

#[test]
fn an_edit_to_the_custom_shows_is_read_again() {
    let mut d = six();
    let mut plan = ShowPlan::new(&d);
    if let Some(list) = d.presentation.cust_show_lst.as_deref_mut() {
        list.cust_show.truncate(1);
    }
    plan.update_settings(&d);
    assert_eq!(plan.custom_show(1), None);
    assert_eq!(plan.custom_show(0), Some(&[4, 5][..]));
}

fn with_show(d: &mut Deck, show: &str) {
    let xml = format!(r#"<p:presentationPr {NS}>{show}</p:presentationPr>"#);
    d.presentation_properties = Some(
        read_fragment::<p::PresentationProperties>(xml.as_bytes()).expect("the properties read"),
    );
}

#[test]
fn the_pen_and_laser_colours_and_the_scroll_bar_are_read() {
    let mut d = six();
    assert!(ShowSettings::of(&d).pen(&d, 0).is_none());
    assert!(ShowSettings::of(&d).scrollbar());
    with_show(
        &mut d,
        r#"<p:showPr><p:browse showScrollbar="0"/><p:sldAll/><p:penClr><a:srgbClr val="00B050"/></p:penClr><p:extLst><p:ext uri="{EC167BDD-8182-4AB7-AECC-EB403E3ABB37}"><p14:laserClr><a:schemeClr val="accent1"/></p14:laserClr></p:ext></p:extLst></p:showPr>"#,
    );
    let settings = ShowSettings::of(&d);
    let pen = settings.pen(&d, 0).expect("stated").expect("resolves");
    assert_eq!((pen.rgb.r, pen.rgb.g, pen.rgb.b), (0x00, 0xB0, 0x50));
    // A scheme colour resolves through the slide's theme.
    assert!(settings.laser(&d, 0).expect("stated").is_ok());
    assert!(!settings.scrollbar());
}

#[test]
fn the_media_controls_and_the_narrations_are_read() {
    let mut d = six();
    assert!(ShowSettings::of(&d).media_controls());
    assert!(
        ShowSettings::of(&d).narrations(),
        "without show settings, narrations play"
    );
    with_show(
        &mut d,
        r#"<p:showPr showNarration="1"><p:sldAll/><p:extLst><p:ext uri="{2FDB2607-1784-4EEB-B798-7EB5836EED8A}"><p14:showMediaCtrls val="0"/></p:ext></p:extLst></p:showPr>"#,
    );
    let settings = ShowSettings::of(&d);
    assert!(!settings.media_controls());
    assert!(settings.narrations());
    with_show(&mut d, r#"<p:showPr><p:sldAll/></p:showPr>"#);
    assert!(
        ShowSettings::of(&d).media_controls(),
        "unstated, the controls show"
    );
    assert!(
        !ShowSettings::of(&d).narrations(),
        "stated settings without showNarration play none"
    );
}

#[test]
fn the_settings_in_force_are_read_with_their_defaults() {
    let mut d = six();
    let unstated = ShowSetup::of(&d);
    assert!(!unstated.stated);
    assert_eq!(unstated.kind, ShowKind::Present);
    assert!(!unstated.looping);
    assert!(unstated.narrations && unstated.animations && unstated.use_timings);
    assert!(unstated.media_controls);
    assert_eq!(unstated.slides, ShowSlides::All);
    with_show(
        &mut d,
        r#"<p:showPr loop="1" showAnimation="0" useTimings="0"><p:kiosk restart="300000"/><p:sldRg st="2" end="4"/></p:showPr>"#,
    );
    let stated = ShowSetup::of(&d);
    assert!(stated.stated);
    assert_eq!(
        stated.kind,
        ShowKind::Kiosk {
            restart: Some(300_000)
        }
    );
    assert!(stated.looping);
    assert!(
        !stated.narrations,
        "stated settings without showNarration play none"
    );
    assert!(!stated.animations && !stated.use_timings);
    assert!(stated.media_controls);
    assert_eq!(stated.slides, ShowSlides::Range { start: 2, end: 4 });
    with_show(
        &mut d,
        r#"<p:showPr><p:browse/><p:custShow id="1"/></p:showPr>"#,
    );
    let browse = ShowSetup::of(&d);
    assert_eq!(browse.kind, ShowKind::Browse);
    assert_eq!(browse.slides, ShowSlides::Custom(1));
}

#[test]
fn the_custom_shows_are_named_with_the_slides_they_list() {
    let mut none = six();
    none.presentation.cust_show_lst = None;
    assert_eq!(named_custom_shows(&none), []);
    let named = |name: &str, slides: &[usize]| (name.to_owned(), slides.to_vec());
    assert_eq!(
        named_custom_shows(&six()),
        [named("CS", &[4, 5]), named("CS2", &[3])]
    );
    // The order and the repeats are the list's.
    assert_eq!(
        named_custom_shows(&repeating()),
        [named("CS", &[4, 3, 4, 5])]
    );
}
