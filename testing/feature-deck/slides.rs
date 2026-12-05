//! The feature deck for the crate tests that read it: its path, and a slide found by its key
//! through the deck's slide list (`slides.tsv`, written by `build.py`), never by its number.
//!
//! A test includes this file as a module (`#[path = "../../../testing/feature-deck/slides.rs"]`),
//! so every crate reads the list one way. Each test uses some of it.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_model::relationship::RelTarget;
use typeslides_model::deck::{Deck, Slide};

/// The feature deck's folder, from the manifest folder of a crate two folders below the
/// repository root.
pub fn folder(manifest_dir: &str) -> PathBuf {
    Path::new(manifest_dir).join("../../testing/feature-deck")
}

/// The built feature deck.
pub fn deck_path(manifest_dir: &str) -> PathBuf {
    folder(manifest_dir).join("feature-deck.pptx")
}

/// The 1-based number of the slide `key` names in the slide list of the deck folder `folder`
/// (a header `section`, `key` and `slide`, then one line per slide).
pub fn slide_number(folder: &Path, key: &str) -> usize {
    let path = folder.join("slides.tsv");
    let list = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    list.lines()
        .skip(1)
        .find_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            match cols[..] {
                [_, listed, number] if listed == key => Some(
                    number
                        .parse()
                        .unwrap_or_else(|e| panic!("{key}: slide {number:?}: {e}")),
                ),
                _ => None,
            }
        })
        .unwrap_or_else(|| panic!("{key} is not in {}", path.display()))
}

/// The feature deck read as a deck.
pub fn deck(manifest_dir: &str) -> Deck {
    let path = deck_path(manifest_dir);
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let package = typeslides_pptx::read(&bytes).unwrap_or_else(|e| panic!("{e}"));
    typeslides_pptx::disassemble(&package)
        .unwrap_or_else(|e| panic!("{e}"))
        .deck
}

/// The index into `deck.charts` of the chart the feature deck's slide `key` shows.
pub fn chart_of(manifest_dir: &str, deck: &Deck, key: &str) -> usize {
    let number = slide_number(&folder(manifest_dir), key);
    deck.slides[number - 1]
        .rels
        .iter()
        .find_map(|r| match r.target {
            RelTarget::Chart(i) => Some(i),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} shows a chart"))
}

/// The feature deck cut down to its slide `key` and the one chart that slide shows, which
/// becomes the deck's first chart; no section, extended chart or diagram is left.
pub fn chart_slide_deck(manifest_dir: &str, key: &str) -> Deck {
    let mut deck = deck(manifest_dir);
    let at = chart_of(manifest_dir, &deck, key);
    let number = slide_number(&folder(manifest_dir), key);
    let mut slide = Arc::unwrap_or_clone(deck.slides.swap_remove(number - 1));
    for rel in &mut slide.rels {
        if rel.target == RelTarget::Chart(at) {
            rel.target = RelTarget::Chart(0);
        }
    }
    deck.slides = vec![Slide::shared(slide)];
    deck.charts = vec![deck.charts.swap_remove(at)];
    deck.extended_charts.clear();
    deck.diagrams.clear();
    deck.sections.clear();
    deck
}
