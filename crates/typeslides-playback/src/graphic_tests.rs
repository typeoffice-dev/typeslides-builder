//! Chart builds (`p:graphicEl`/`a:chart`): the slides of the playback VRT deck
//! `testing/vrt/cases/playback-graphics`, whose movie PowerPoint 16.114 exported, drawn from the
//! slide at rest the render draws with its chart parts apart.

use std::path::PathBuf;
use std::sync::Arc;

use typecore_draw::{DisplayList, Item};
use typecore_font::default_font_mapping;
use typecore_font::{AppFonts, CjkPlatform, DirectorySource, FontReport, deck_resolver};
use typeslides_model::deck::Deck;
use typeslides_render::{ChartPart, RenderOptions, TextFonts, render_slide};

use crate::tests::holds;
use crate::{At, Frame, SlideTimeline, play};

fn app_font_dir() -> PathBuf {
    typecore_font::env::FONTS.get().map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    )
}

/// The chart build deck of the playback VRT.
fn graphics_deck() -> Deck {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/vrt/cases/playback-graphics/deck.pptx"
    );
    let bytes = std::fs::read(path).expect("the deck reads");
    typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).expect("a package"))
        .expect("a deck")
        .deck
}

/// The slide at `index` at rest with the app font set, its chart parts apart when `parts`.
fn rest(deck: &Deck, index: usize, parts: bool) -> Frame {
    let app = AppFonts::checked(DirectorySource::new(app_font_dir()))
        .expect("the app font set reads a face; run TypeCORE's scripts/fetch-fonts.py");
    let report = Arc::new(FontReport::new());
    let resolver = deck_resolver(&[], &Arc::new(app), &report).expect("no deck faces to parse");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: &resolver,
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        graphic_parts: parts,
        ..RenderOptions::default()
    };
    Frame::at_rest(render_slide(deck, index, &options).expect("renders"))
}

/// Every group key of `list` holding `needle`.
fn keys_with(list: &DisplayList, needle: &str) -> Vec<String> {
    let mut found = Vec::new();
    for item in &list.items {
        item.visit(&mut |i| {
            if let Item::Group(g) = i
                && let Some(k) = &g.key
                && k.as_str().contains(needle)
            {
                found.push(k.as_str().to_owned());
            }
            Ok(())
        })
        .expect("visits");
    }
    found
}

#[test]
fn chart_parts_are_off_by_default_and_keyed_when_asked() {
    let deck = graphics_deck();
    let off = rest(&deck, 0, false);
    assert!(off.graphic_parts.is_empty());
    assert!(
        keys_with(&off.list, "#s").is_empty(),
        "no point group when off"
    );
    assert!(
        keys_with(&off.list, "#bg").is_empty(),
        "no background run when off"
    );
    let on = rest(&deck, 0, true);
    let chart = "slide1/0";
    // Three series of four columns, each column and nothing else in its group.
    for s in 0..3 {
        for c in 0..4 {
            assert!(holds(&on.list, &format!("{chart}#s{s}c{c}")), "s{s}c{c}");
        }
    }
    assert!(
        on.graphic_parts
            .iter()
            .any(|p| p.part == ChartPart::Background),
        "the axes, gridlines and legend are a background run"
    );
}

#[test]
fn a_chart_built_by_series_shows_its_background_then_each_series() {
    let deck = graphics_deck();
    let rest = rest(&deck, 0, true);
    let timeline = SlideTimeline::read(&deck, 0).expect("the slide reads");
    assert!(timeline.draws_graphic_parts());
    let chart = "slide1/0";
    let drawn = |step: usize| {
        let at = At::step(step, timeline.step_end(step).unwrap_or(0));
        let played = play(&rest, &timeline, &at).expect("plays");
        assert!(played.approximated.is_empty(), "{:?}", played.approximated);
        played.frame.list
    };
    let start = drawn(0);
    assert!(
        !holds(&start, &format!("{chart}#bg0")),
        "the whole chart starts hidden"
    );
    assert!(!holds(&start, &format!("{chart}#s0c0")));
    let background = drawn(1);
    assert!(holds(&background, &format!("{chart}#bg0")));
    assert!(!holds(&background, &format!("{chart}#s0c0")));
    let first = drawn(2);
    assert!((0..4).all(|c| holds(&first, &format!("{chart}#s0c{c}"))));
    assert!((0..4).all(|c| !holds(&first, &format!("{chart}#s1c{c}"))));
    let all = drawn(4);
    assert!((0..3).all(|s| (0..4).all(|c| holds(&all, &format!("{chart}#s{s}c{c}")))));
}

#[test]
fn a_chart_built_by_category_shows_each_category_across_its_series() {
    let deck = graphics_deck();
    let rest = rest(&deck, 1, true);
    let timeline = SlideTimeline::read(&deck, 1).expect("the slide reads");
    let chart = "slide2/0";
    let at = At::step(2, timeline.step_end(2).unwrap_or(0));
    let list = play(&rest, &timeline, &at).expect("plays").frame.list;
    assert!((0..3).all(|s| holds(&list, &format!("{chart}#s{s}c0"))));
    assert!((0..3).all(|s| !holds(&list, &format!("{chart}#s{s}c1"))));
}

#[test]
fn a_chart_drawn_without_its_parts_reports_its_build() {
    let deck = graphics_deck();
    let rest = rest(&deck, 0, false);
    let timeline = SlideTimeline::read(&deck, 0).expect("the slide reads");
    let played = play(&rest, &timeline, &At::step(2, 1000)).expect("plays");
    assert!(
        played
            .approximated
            .iter()
            .any(|u| u.what.contains("a part of a chart")),
        "{:?}",
        played.approximated
    );
}

#[test]
fn a_smartart_built_by_element_plays_as_the_diagram_at_rest() {
    // PowerPoint 16.114's own save of the diagram build deck (make_deck.py --diagrams): its
    // movie shows the whole diagram from the slide's start at every step.
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/powerpoint-probes/timing-tree/saved-diagrams.pptx"
    );
    let bytes = std::fs::read(path).expect("the deck reads");
    let deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).expect("a package"))
        .expect("a deck")
        .deck;
    let rest = rest(&deck, 0, true);
    let timeline = SlideTimeline::read(&deck, 0).expect("the slide reads");
    assert!(
        timeline
            .unplayed()
            .iter()
            .any(|u| u.what.contains("SmartArt element build")),
        "{:?}",
        timeline.unplayed()
    );
    for step in 0..timeline.steps() {
        let played = play(&rest, &timeline, &At::step(step, 0)).expect("plays");
        assert_eq!(
            played.frame.list, rest.list,
            "step {step} draws the diagram at rest"
        );
    }
}
