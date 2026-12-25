//! The slides that show a kit in a gallery: its cover (`kit.json`, `cover`) and one block in its
//! look, each drawn on the kit's own master in a scratch deck that holds the kit alone.
//!
//! One edit: none. Nothing of a deck is read or built.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_font::AppFonts;
use typecore_lang::QueryError;
use typeslides_doc::{ENTRY, evaluate};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, Level, SampleSpec};
use typeslides_registry::kits::design_id;

use super::InstalledKit;
use super::install::scratch_deck;
use crate::previews::{PreviewCache, PreviewRequest, PreviewSource, SampleDeck, design_preview};

/// The component and the design, as a call names it, of the kit's cover and of the first block
/// it draws: a default design before the others. A design that failed its checks shows nothing.
fn shown(kit: &InstalledKit) -> Vec<(String, String)> {
    let Some(record) = &kit.kit.record else {
        return Vec::new();
    };
    let cover = record
        .cover
        .iter()
        .map(|cover| (cover.component.as_str(), cover.design.as_str()));
    let defaults = record
        .defaults
        .iter()
        .map(|(c, d)| (c.as_str(), d.as_str()));
    let others = kit
        .kit
        .designs
        .values()
        .map(|d| (d.component.as_str(), d.id.as_str()));
    let is_block = |component: &str| {
        Registry::shared()
            .contract(component)
            .is_some_and(|contract| contract.level == Level::Block)
    };
    let passes = |(component, design): &(&str, &str)| kit.passes(component, design);
    let block = defaults
        .chain(others)
        .find(|named| is_block(named.0) && passes(named));
    cover
        .filter(passes)
        .chain(block)
        .map(|(component, design)| (component.to_owned(), design_id(&record.name, design)))
        .collect()
}

/// Draws the slides that show `kit` through `draw`: the kit's cover, then a block in its look
/// alone on a slide ([`preview_frame`](crate::preview_frame) tells where it stands). `sample`
/// gives what a call of a component, drawn by a design, holds.
///
/// # Errors
///
/// A kit whose record does not read, and a sample that does not build.
pub fn kit_cover<R: Clone>(
    registry: &Registry,
    kit: &InstalledKit,
    fonts: Option<&Arc<AppFonts>>,
    sample: &dyn Fn(&DeckComponents, &str, &str) -> Result<SampleSpec, QueryError>,
    draw: &mut dyn FnMut(&Built) -> R,
) -> Result<Vec<R>, QueryError> {
    let files = scratch_deck(kit)
        .ok_or_else(|| QueryError::edit("the kit's record does not read".to_owned()))?;
    let evaluated = evaluate(&files, ENTRY).map_err(|e| QueryError::edit(e.to_string()))?;
    let deck = SampleDeck {
        files: &files,
        tree: &evaluated.root,
        fonts,
    };
    let components = DeckComponents::of_files(registry, &files);
    let settings = BTreeMap::new();
    let mut cache = PreviewCache::default();
    shown(kit)
        .iter()
        .map(|(component, design)| {
            let source = PreviewSource::Sample(sample(&components, component, design)?);
            let request = PreviewRequest {
                source: &source,
                component,
                design,
                settings: &settings,
                layout: None,
            };
            design_preview(registry, &deck, &request, &mut cache, draw).map(|p| p.drawn)
        })
        .collect()
}
