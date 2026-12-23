//! The measured time of drawing every slide of the package decks in `decks.txt`, printed, not
//! asserted: the renderer alone (no hashing, no backend), with the app font set of
//! `$TYPECORE_FONTS`. Run it alone on a quiet machine, in release:
//! `RENDER_ROUNDS=9 cargo test --release --test all render_time:: -- --ignored --nocapture`.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use typecore_doc::Files;
use typecore_font::{AppFonts, CjkPlatform, DirectorySource, default_font_mapping};
use typeslides_render::{RenderOptions, TextFonts, render_slide};
use typeslides_doc::text_resolver;

#[test]
#[ignore = "a measurement: it prints times and asserts nothing"]
fn drawing_every_slide_of_the_package_decks_takes() {
    let dir = typecore_font::env::FONTS.get().expect("TYPECORE_FONTS names the font set");
    let fonts = Arc::new(AppFonts::checked(DirectorySource::new(dir)).expect("the font set reads"));
    let rounds: usize = std::env::var("RENDER_ROUNDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(7);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = std::fs::read_to_string(root.join("decks.txt")).expect("the deck list reads");
    let mut decks = Vec::new();
    for line in list.lines().filter(|l| l.ends_with(".pptx")) {
        let bytes = std::fs::read(root.join(line)).expect("a listed deck reads");
        let package = typeslides_pptx::read(&bytes).expect("a listed deck is a package");
        let read = typeslides_pptx::disassemble(&package).expect("a listed deck disassembles");
        decks.push((line.to_owned(), read.deck));
    }
    let mapping = default_font_mapping();
    let mut totals: Vec<Duration> = Vec::new();
    let mut items = 0usize;
    for round in 0..rounds {
        let mut total = Duration::ZERO;
        items = 0;
        for (name, deck) in &decks {
            let resolver = text_resolver(deck, &Files::new(), &fonts)
                .expect("the deck's faces resolve");
            let options = RenderOptions {
                text: Some(TextFonts {
                    resolver: &resolver,
                    mapping: &mapping,
                    platform: CjkPlatform::MacOs,
                }),
                ..RenderOptions::default()
            };
            let started = Instant::now();
            for index in 0..deck.slides.len() {
                let rendered = render_slide(deck, index, &options)
                    .unwrap_or_else(|e| panic!("{name} slide {}: {e}", index + 1));
                items += rendered.list.items.len();
            }
            total += started.elapsed();
        }
        if round > 0 {
            totals.push(total);
        }
    }
    totals.sort();
    let median = totals[totals.len() / 2];
    println!(
        "render: {} decks, {} display items a round; median {:.1}ms (from {:.1}ms to {:.1}ms) over {} rounds after the first",
        decks.len(),
        items,
        median.as_secs_f64() * 1000.0,
        totals[0].as_secs_f64() * 1000.0,
        totals[totals.len() - 1].as_secs_f64() * 1000.0,
        totals.len()
    );
}
