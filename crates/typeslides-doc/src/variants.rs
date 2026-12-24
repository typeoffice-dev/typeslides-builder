//! The presentation's document variants (`docs/design/deck-inputs.md`, 「문서 변형」): what the
//! presentation gives the shared variant builds ([`PRESENTATION_VARIANTS`]), the report of a
//! deck's variants and the file name a selection's export is written under.

use typecore_doc::variants::{ProductVariants, VariantsReport};
use typecore_registry::variants::{VariantChoices, VariantSelection};
use typeslides_author::{RUNTIME_SOURCE, presentation};
use typeslides_registry::variants::{SizeOption, select_holding};

use crate::{CONFIG, DocumentFiles};

/// What the presentation gives the variant builds: the deck config, the presentation's
/// components, the run component a translation's text is wrapped in, the props whose size
/// value places an element, and the size option's scaling of the frames.
pub static PRESENTATION_VARIANTS: ProductVariants<SizeOption> = ProductVariants {
    config: CONFIG,
    author: presentation,
    run_binding: "__TypeSlidesVariantRun",
    run_component: "R",
    run_source: RUNTIME_SOURCE,
    place_props: &["frame", "from", "to", "inset", "width", "height"],
    select: select_holding,
};

/// The variants report of a deck's files: the deck config's finding when it does not read.
pub fn variants_report(files: &dyn DocumentFiles) -> VariantsReport {
    match crate::deck_config(files) {
        Ok(config) => typecore_doc::variants::variants_report(
            files,
            &PRESENTATION_VARIANTS,
            config.variants.as_ref(),
        ),
        Err(d) => VariantsReport {
            axes: Vec::new(),
            diagnostics: vec![*d],
        },
    }
}

/// The file name a selection's export is written under: `<deck> (<label> · …).pptx`, the deck's
/// name alone for the defaults.
pub fn export_name(deck: &str, choices: &VariantChoices, selection: &VariantSelection) -> String {
    let labels: Vec<&str> = selection
        .chosen()
        .into_iter()
        .filter_map(|(axis, id)| {
            choices
                .options(axis)
                .into_iter()
                .find(|(i, _)| *i == id)
                .map(|(_, label)| label)
        })
        .collect();
    if labels.is_empty() {
        format!("{deck}.pptx")
    } else {
        format!("{deck} ({}).pptx", labels.join(" · "))
    }
}
