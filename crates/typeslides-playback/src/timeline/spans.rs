//! When the containers of a slide's timing play and how their passes follow each other, kept from
//! the reading for what is drawn along a time axis (`docs/design/playback.md`, 「시작 묶음과
//! 클립」).

use std::collections::BTreeMap;

use typeslides_model::plays::Plays;
use typeslides_model::schema::p;

use super::iterate::Turns;
use super::reader::Reader;
use crate::clips::Length;
use crate::clock::CallPlace;
use crate::ends::NodeTime;
use crate::time::Timing;

/// A container of the slide's own timing as it was read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Span {
    /// The step or the trigger click it plays in.
    pub place: CallPlace,
    /// When it starts and ends, from the start of that step or click.
    pub time: NodeTime,
    /// Its own time in the container it stands in, one pass its `simple` length.
    pub own: Timing,
    /// The share of a pass the gaps between words or letters take that are stated in ms.
    pub gaps: f64,
    /// How long after its start PowerPoint counts it as ended; `None` for one that plays until
    /// something else ends it.
    pub counted: Option<Length>,
}

/// A container read, before the times of its step are settled.
pub(super) struct Read {
    id: i64,
    own: Timing,
    gaps: f64,
    counted: Option<Length>,
}

impl Reader<'_> {
    /// Keeps the container `ctn`, whose own time is `own` and one of whose passes plays `turns`.
    pub(super) fn keep(&mut self, ctn: &p::TLCommonTimeNodeData, own: &Timing, turns: Turns) {
        let Some(id) = ctn.id else {
            return;
        };
        let count = match &ctn.repeat_count {
            Some(p::TLTime::Integer(n)) => Some(*n as f64 / 1000.0),
            Some(p::TLTime::TLTimeIndefinite(_)) => None,
            Some(p::TLTime::Unknown(_)) | None => Some(1.0),
        };
        let plays = Plays {
            back: ctn.auto_rev == Some(true),
            count,
        };
        let counted = own.simple.zip(plays.passes()).map(|(pass, passes)| Length {
            ms: (pass - turns.breaks) * passes,
            stated: (turns.stated - turns.breaks).max(0.0) * passes,
        });
        self.read.push(Read {
            id,
            own: own.clone(),
            gaps: match own.simple {
                Some(pass) if pass > 0.0 => turns.stated / pass,
                _ => 0.0,
            },
            counted,
        });
    }

    /// Settles the containers kept of the strand just read, whose nodes `times` timed. Those of
    /// the layout and the master are none of the slide's own.
    pub(super) fn settle(&mut self, times: &BTreeMap<i64, NodeTime>) {
        let read = std::mem::take(&mut self.read);
        if self.names.is_some() {
            return;
        }
        let place = self.strand.place();
        for read in read {
            let Read {
                id,
                own,
                gaps,
                counted,
            } = read;
            let Some(&time) = times.get(&id) else {
                continue;
            };
            self.spans.insert(
                id,
                Span {
                    place,
                    time,
                    own,
                    gaps,
                    counted,
                },
            );
        }
    }
}
