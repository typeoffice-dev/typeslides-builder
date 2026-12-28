//! The build of a presentation that follows an edit ([`patched`]): the last build with the
//! slides the edit wrote built, linted, laid out and hashed again. It meets no other slide, so
//! one typed letter costs what its slide costs, whatever the deck holds.
//!
//! What it gives is what a build of the whole deck gives. Where an edit reaches further, or the
//! place of what it changes among the deck's findings cannot be told, it gives nothing and the
//! whole deck is built (`typeslides_registry::patch_deck_stepping`, [`LayoutMemo::lay_out_again`]
//! and [`LintMemo::anew`] state where).

use std::sync::Arc;

use typecore_doc::{BuildRequest, Built, ModuleIndexes};
use typecore_registry::steps::yield_now;
use typecore_registry::{BuildPhase, Diagnostic};
use typeslides_author::presentation;
use typeslides_registry::anew::Swap;
use typeslides_registry::kinds::SLIDE;
use typeslides_registry::{DeckPatch, LastBuild, Registry, patch_deck_stepping};

use crate::layout::LayoutInfo;
use crate::same::slide_hash;
use crate::slides_memo::SlidesMemo;
use crate::{DeckModel, deck_built};

/// The build `request` asks for, where it follows an edit: the build before it with the slides
/// and the masters that stand otherwise under the root's changed children built again. `standing`
/// is the layout of the build `memo` was left by; what is kept stands by `request.before` only
/// where that is its layout.
///
/// Run in steps (`typecore_registry::steps`): it yields after each slide a stage of it builds.
pub(crate) async fn patched(
    request: &mut BuildRequest<'_>,
    memo: &mut SlidesMemo,
    standing: Option<Arc<LayoutInfo>>,
) -> Option<Built> {
    let (anew, edited, before) = (request.renewed?, request.unchanged?, request.before?);
    let model = DeckModel::of(before);
    let SlidesMemo {
        slides,
        lints,
        layout,
        checked,
        ..
    } = memo;
    let checked = checked.as_ref()?;
    let config = checked.config.as_ref().ok()?;
    let variables = config.variables.as_ref();
    if request.preview.is_some()
        || !request.evaluated.diagnostics.is_empty()
        || !standing.is_some_and(|layout| Arc::ptr_eq(&layout, &model.layout))
        || variables.is_some_and(|module| edited.contains(module))
    {
        return None;
    }
    let profiles = &checked.profiles;
    let mut findings = lints.modules().anew(request.files, profiles, edited)?;
    let root = &request.evaluated.root;
    let last = LastBuild {
        deck: &model.deck,
        layout: &before.plan,
        sites: &before.sites,
        comments: &model.comments,
    };
    let registry = Registry::shared();
    let patch = patch_deck_stepping(registry, root, anew, edited, profiles, slides, &last).await?;
    let DeckPatch {
        slides: changed,
        masters,
        mut deck,
        layout: plan,
        sites,
        comments,
        comment_index,
        tally,
        findings: found,
        kept,
    } = patch;
    let children = kept.children();
    let count = root.children.len();
    let mut linted = lints.anew(count, children, &deck, profiles, config, slides.builds())?;
    findings.append(&mut linted.findings);
    findings.extend(found);
    let diagnostics = with_findings(&before.diagnostics, findings)?;
    if let Some(progress) = request.progress {
        progress.set_phase(BuildPhase::LayingOut);
    }
    let order = &sites.parts.table.order;
    let relaid = layout
        .lay_out_again(
            &mut deck,
            (&plan, order),
            (&changed, &masters),
            &model.layout,
            request.files,
            request.fonts,
            &mut *request.faces,
        )
        .await?;
    let mut hashes = Vec::with_capacity(relaid.fresh.len());
    for &s in &relaid.fresh {
        let laid_by = plan.part(order, SLIDE, &deck.slides[s].key);
        hashes.push((s, slide_hash(&deck, s, laid_by.map(|p| &**p))));
        yield_now().await;
    }
    // Released before the deck is shared, so no copy keeps what the store let go.
    if let Some((source, budget)) = request.assets {
        deck.assets.attach_source(Arc::clone(source));
        deck.assets.release_to(*budget);
    }
    // Everything that may give up or be let go is behind: the memo takes the build whole.
    slides.keep_patch(root, kept);
    lints.keep(linted);
    let parts = before.parts.rehashed_at(&hashes);
    Some(deck_built(
        Arc::new(deck),
        layout.keep(relaid),
        comments,
        comment_index,
        tally,
        diagnostics,
        Arc::new(sites),
        plan,
        Vec::new(),
        Vec::new(),
        parts,
        Arc::new(ModuleIndexes::new(presentation())),
    ))
}

/// `last`, the last build's findings, with each run of `swaps` as it is now where it stood.
/// `None` where a place cannot be told, or a run holds an error now, which keeps the deck from
/// being built.
fn with_findings(
    last: &[Arc<Diagnostic>],
    swaps: Vec<Swap<Diagnostic>>,
) -> Option<Vec<Arc<Diagnostic>>> {
    if swaps
        .iter()
        .any(|swap| swap.is.iter().any(Diagnostic::is_error))
    {
        return None;
    }
    let mut findings = last.to_vec();
    let placed = swaps.into_iter().all(|swap| swap.put(&mut findings));
    placed.then_some(findings)
}
