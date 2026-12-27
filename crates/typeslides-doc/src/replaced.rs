//! What a build of a presentation replaced of the build before it ([`hold_replaced`]).

use typecore_doc::Built;
use typecore_registry::Replaced;
use typeslides_registry::kinds::SLIDE;

use crate::DeckModel;

/// The slides whose places are found one by one; past them every place is looked at, which
/// costs less than finding so many.
const FEW: usize = 32;

/// Holds in `replaced` a share of each slide of `was` that `is`, the build after it, does not
/// hold, with the sites of its shapes, its plan and what laying it out found. `fresh` names the
/// slides of `is` that are not the ones `was` holds at their places
/// ([`Memo::fresh_slides`](crate::Memo::fresh_slides)).
pub(crate) fn hold_replaced(was: &Built, is: &Built, fresh: &[usize], replaced: &mut Replaced) {
    let (old, new) = (DeckModel::of(was), DeckModel::of(is));
    replaced.list(&old.deck.slides, &new.deck.slides, Some(fresh));
    let order = &is.sites.parts.table.order;
    let places = |place: &dyn Fn(&str) -> Option<usize>| -> Option<Vec<usize>> {
        let slides = fresh.iter().filter_map(|&at| new.deck.slides.get(at));
        (fresh.len() <= FEW).then(|| slides.filter_map(|slide| place(&slide.key)).collect())
    };
    let units = places(&|key| order.position(SLIDE, key));
    let (was_units, is_units) = (&was.sites.parts.units, &is.sites.parts.units);
    replaced.list(was_units, is_units, units.as_deref());
    let planned = places(&|key| is.plan.place(order, SLIDE, key));
    replaced.list(&was.plan.parts, &is.plan.parts, planned.as_deref());
    replaced.list(&old.layout.parts, &new.layout.parts, planned.as_deref());
}
