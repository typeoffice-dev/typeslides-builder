//! Opening and closing the design previews holds a bounded amount
//! (`docs/design/component-model.md`, live editing path, previews): after K rounds that each
//! draw a selected call's designs and let the selection go, the allocations alive are what
//! they were after the first few.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::app_fonts;
use typecore_alloc_count::{Counting, alive, bytes_alive};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_ooxml::write_fragment;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{DeckModel, ENTRY, evaluate, read_folder};
use typeslides_lang::{PreviewCache, PreviewRequest, PreviewSource, SampleDeck, design_preview};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_registry::contract::SampleSpec;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const SUMMARY: &str = "slides/summary.tsx";

fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let text = String::from_utf8(files[SUMMARY].clone()).expect("UTF-8");
    let text = text
        .replacen("import { BulletList,", "import { BulletList, KpiTile,", 1)
        .replacen(
            "      <DateTime key=\"date\" />",
            "      <KpiTile key=\"kpi\" design=\"basic\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"매출\" value=\"412억\" delta=\"+18%\" />\n      <DateTime key=\"date\" />",
            1,
        );
    files.insert(SUMMARY.into(), text.into_bytes());
    files
}

fn path_of(node: &Node, key: &str) -> Option<String> {
    if node.key.as_deref() == Some(key) {
        return Some(node.path.to_string());
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => path_of(n, key),
        Child::Text(_) => None,
    })
}

fn slide_xml(built: &Built) -> String {
    let deck_model = DeckModel::of(built);
    write_fragment(&deck_model.deck.slides[0].slide, "p:sld")
}

#[test]
fn the_allocations_held_stay_level_over_previews_opened_and_closed() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    let path = path_of(&tree, "kpi").expect("the call");
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = app_fonts();
    let mut cache = PreviewCache::<String>::new();
    let element = PreviewSource::Element {
        element: path,
        frame: None,
    };
    let sample = PreviewSource::Sample(SampleSpec::default());
    let none = BTreeMap::new();
    let mut held = Vec::new();
    for round in 0..16 {
        // The selected call is drawn at a setting of its own each round, so a drawing kept
        // beyond the selection shows as growth.
        let size = BTreeMap::from([(
            "valueSize".to_string(),
            Prop::String(format!("{}pt", 12 + round)),
        )]);
        for (source, settings) in [(&element, &size), (&sample, &none)] {
            for design in registry.designs("KpiTile") {
                design_preview(
                    &registry,
                    &SampleDeck {
                        files: &files,
                        tree: &tree,
                        fonts: Some(&fonts),
                    },
                    &PreviewRequest {
                        source,
                        component: "KpiTile",
                        design: design.id,
                        settings,
                        layout: None,
                    },
                    &mut cache,
                    &mut slide_xml,
                )
                .expect("the preview draws");
            }
        }
        cache.release_selection();
        held.push((round, alive(), bytes_alive()));
    }
    // The first rounds fill what is kept (the samples, the fonts' tables); after them the
    // count holds level, and so do the bytes: a drawing kept past the selection is a slide's
    // XML of a few kilobytes a round.
    let settled = held[4];
    let after = &held[5..];
    let worst = after.iter().map(|h| h.1).max().unwrap();
    let most = after.iter().map(|h| h.2).max().unwrap();
    assert!(
        worst.saturating_sub(settled.1) < 64 && most.saturating_sub(settled.2) < 8 * 1024,
        "allocations and bytes alive per round: {held:?}"
    );
}
