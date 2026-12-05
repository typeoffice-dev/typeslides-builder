//! The elements a kept finding concerns (`docs/design/agent-authoring.md`, deck policy and
//! when a render is needed): a finding the deck config keeps (`review.kept`) is lowered to
//! information, and the element it was found at is still one an author has to see drawn,
//! so the layout report gives it the `kept-warning` render reason.

use std::collections::BTreeSet;

use super::found::Finding;
use super::inventory::Slide;
use crate::config::DeckConfig;

/// The elements of `slides`, as their positions `(slide, item)` among them, that a finding of `found`
/// kept by `config` concerns: the element a finding was found at, and for an overlap both
/// elements of the pair.
///
/// A finding names its elements by where its pass found it, never by the element path of
/// its diagnostic, which the elements of one library call share and an element the build
/// recorded no site for lacks; a finding with no element (a deck's font, a slide's rhythm)
/// concerns none.
pub(super) fn elements(
    slides: &[Slide<'_>],
    found: &[Finding],
    config: &DeckConfig,
) -> BTreeSet<(usize, usize)> {
    let mut out = BTreeSet::new();
    for finding in found {
        if !config
            .review
            .kept
            .iter()
            .any(|k| k.keeps(&finding.diagnostic))
        {
            continue;
        }
        for (index, location) in &finding.at {
            let Some(s) = slides.iter().position(|slide| slide.index == *index) else {
                continue;
            };
            if let Some(i) = slides[s]
                .items
                .iter()
                .position(|item| &item.location == location)
            {
                out.insert((s, i));
            }
        }
    }
    out
}
