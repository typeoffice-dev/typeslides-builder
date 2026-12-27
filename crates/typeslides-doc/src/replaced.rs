//! What a build of a presentation replaced of the build before it ([`hold_replaced`]).

use typecore_doc::Built;
use typecore_registry::Replaced;
use typeslides_registry::kinds::SLIDE;

use crate::DeckModel;

/// The slides whose plans are found one by one; past them every plan's place is looked at,
/// which costs less than finding so many.
const FEW: usize = 32;

/// Holds in `replaced` a share of each slide of `was` that `is`, the build after it, does not
/// hold, with the sites of its shapes, its plan and what laying it out found. `fresh` names the
/// slides of `is` that are not the ones `was` holds at their places
/// ([`Memo::fresh_slides`](crate::Memo::fresh_slides)).
pub(crate) fn hold_replaced(was: &Built, is: &Built, fresh: &[usize], replaced: &mut Replaced) {
    let (old, new) = (DeckModel::of(was), DeckModel::of(is));
    let (old_sites, new_sites) = (&was.sites.parts, &is.sites.parts);
    replaced.list(&old.deck.slides, &new.deck.slides, Some(fresh));
    replaced.list(&old_sites.units, &new_sites.units, Some(fresh));
    let order = &new_sites.table.order;
    let plan = |&at: &usize| {
        let slide = new.deck.slides.get(at)?;
        is.plan.place(order, SLIDE, &slide.key)
    };
    let few = fresh.len() <= FEW;
    let plans = few.then(|| fresh.iter().filter_map(plan).collect::<Vec<_>>());
    replaced.list(&was.plan.parts, &is.plan.parts, plans.as_deref());
    replaced.list(&old.layout.parts, &new.layout.parts, plans.as_deref());
}
