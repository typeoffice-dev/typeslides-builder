//! What one reading of a slide's timing does again. Something that comes starts a node anew, and with
//! it everything inside it, so nodes inside one another multiply what one event starts, whatever each
//! holds. What a reading does once grows with the file and is not counted.

use typeslides_model::schema::p;

use super::reader::{Reader, children};
use super::{MOST_READINGS, Part};
use crate::ends;

/// The most work one reading of a slide does again, what a later start takes away included: a node
/// with nothing to it started 32768 times over, or 20000 values read 26 times. A unit is about a
/// sixth of a microsecond in a browser, so a reading that does all of it is over within a fifth of
/// a second.
pub(super) const MAX_AGAIN: usize = 1 << 20;

/// A node started: its times, its target, its place among the others.
const START: usize = 32;

/// A condition looked at.
const CONDITION: usize = 4;

/// A behaviour copied for a word or a letter, but for its values.
pub(super) const COPY: usize = 8;

/// How many characters of a text are read in one unit.
pub(super) const CHARS: usize = 16;

/// How many times are looked through in one unit.
pub(super) const LOOKED: usize = 256;

/// The most that reading `parts` takes, over as many readings as the nodes timed by later ones may need,
/// in the units of [`MAX_AGAIN`].
pub(crate) fn reading_weight(parts: &[Part<'_>]) -> usize {
    let mut ahead: Vec<&p::TimeNodeListChoiceChoice> =
        parts.iter().flat_map(|part| part.roots()).collect();
    let mut units = 0_usize;
    while let Some(node) = ahead.pop() {
        units = units.saturating_add(START + stated(node));
        if let Some(ctn) = ends::time_node(node) {
            units = units.saturating_add(looked_at(ctn.st_cond_lst.as_deref()));
            ahead.extend(children(ctn));
            ahead.extend(ctn.sub_tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]));
        }
    }
    units.saturating_mul(MOST_READINGS)
}

impl Reader<'_> {
    /// Counts `units` of work that is there once for each of several others.
    pub(super) fn spend(&mut self, units: usize) {
        self.work = self.work.saturating_add(units);
    }

    /// Counts `units` of work where what is being read has been read before.
    pub(super) fn spend_again(&mut self, units: usize) {
        if self.again {
            self.spend(units);
        }
    }

    /// Whether the reading has done all it does again.
    pub(super) fn spent(&self) -> bool {
        self.work > MAX_AGAIN
    }

    /// Whether `node` starts: always the first time, and again as long as the reading has work left
    /// for what it states.
    pub(super) fn may_start(&mut self, node: &p::TimeNodeListChoiceChoice) -> bool {
        if !self.again {
            return true;
        }
        if !self.spent() {
            self.spend(START + stated(node));
        }
        self.cut |= self.spent();
        !self.spent()
    }
}

/// What looking at `conds` takes.
pub(super) fn looked_at(conds: Option<&p::TLTimeConditionList>) -> usize {
    use p::TLTimeConditionChoiceChoice as On;
    conds.map_or(0, |conds| {
        conds
            .cond
            .iter()
            .map(|cond| {
                CONDITION
                    + match &cond.choice {
                        Some(On::TgtEl(target)) => named(Some(target)),
                        _ => 0,
                    }
            })
            .sum()
    })
}

/// What `node` states of its own for a reading to go through: its end conditions, the values it
/// lists and its texts.
fn stated(node: &p::TimeNodeListChoiceChoice) -> usize {
    use p::TimeNodeListChoiceChoice as N;
    let times = ends::time_node(node).map_or(0, |ctn| {
        looked_at(ctn.end_cond_lst.as_deref()) + text(ctn.tm_filter.as_ref())
    });
    let target = ends::behaviour(node).map_or(0, |c_bhvr| named(c_bhvr.tgt_el.as_deref()));
    let values = match node {
        N::Anim(b) => {
            let list = b.tav_lst.as_deref().map_or(&[][..], |l| &l.tav[..]);
            let listed: usize = list
                .iter()
                .map(|tav| 1 + text(tav.fmla.as_ref()) + variant(tav.val.as_deref()))
                .sum();
            listed + text(b.from.as_ref()) + text(b.to.as_ref()) + text(b.by.as_ref())
        }
        N::Set(b) => variant(b.to.as_deref()),
        N::AnimEffect(b) => text(b.filter.as_ref()),
        N::AnimMotion(b) => text(b.path.as_ref()),
        N::Cmd(b) => text(b.cmd.as_ref()),
        N::Audio(b) => named(b.c_media_node.as_deref().and_then(|m| m.tgt_el.as_deref())),
        N::AnimRot(_)
        | N::AnimScale(_)
        | N::AnimClr(_)
        | N::Par(_)
        | N::Seq(_)
        | N::Excl(_)
        | N::Video(_) => 0,
    };
    times + target + values
}

fn text(text: Option<&String>) -> usize {
    text.map_or(0, |text| text.len() / CHARS)
}

fn variant(value: Option<&p::TLAnimVariant>) -> usize {
    match value.and_then(|value| value.choice.as_ref()) {
        Some(p::TLAnimVariantChoiceChoice::StrVal(s)) => text(s.val.as_ref()),
        _ => 0,
    }
}

/// The names `target` gives what it aims at.
fn named(target: Option<&p::TLTimeTargetElement>) -> usize {
    use p::TLTimeTargetElementChoiceChoice as T;
    match target.and_then(|target| target.choice.as_ref()) {
        Some(T::SpTgt(sp)) => text(sp.spid.as_ref()),
        Some(T::InkTgt(ink)) => text(ink.spid.as_ref()),
        Some(T::SndTgt(sound)) => text(sound.r_embed.as_ref()),
        Some(T::BmkTgt(bookmark)) => text(bookmark.bmk_name.as_ref()),
        Some(T::SldTgt(_)) | None => 0,
    }
}
