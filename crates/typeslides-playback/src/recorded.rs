//! What a slide was recorded with (`docs/design/playback.md`, 「기록한 클릭 시간」): the clicks,
//! the inputs on its shapes and the media events of its event list, else the click times of its
//! `TIMING` tag.

use std::collections::BTreeSet;

use typecore_model::relationship::{ProductTarget, RelTarget};
use typeslides_model::deck::{Deck, Slide, TAGS_RELATIONSHIP};
use typeslides_model::schema::p;
use typeslides_model::schema::p14::{ShowEventRecordListChoiceChoice, TriggerEventRecord};

use crate::clock::MediaCall;
use crate::course::{Awaited, Came};
use crate::input::{Fired, TriggerEvent};
use crate::laser::time_offset;
use crate::targets::ids_in;
use crate::timeline::Unplayed;

/// The tag a recording keeps a slide's click times in.
const TIMING_TAG: &str = "TIMING";

/// What was recorded with a slide, times in ms after its transition ended.
#[derive(Debug, Default)]
pub(crate) struct Recorded {
    /// The next clicks, the steps back and the inputs on shapes, in time order.
    pub inputs: Vec<Came>,
    /// The media events: time, the media object's `p:cNvPr@id` and the call, in time order.
    pub media: Vec<(u32, String, MediaCall)>,
    /// What of the records the plan reads and does not play.
    pub unplayed: Vec<Unplayed>,
}

impl Recorded {
    /// What was recorded with `slide` of `deck`: its event list's next clicks where it holds any,
    /// else its `TIMING` tag's.
    pub(crate) fn of(deck: &Deck, slide: &Slide) -> Self {
        let mut out = event_list(slide).unwrap_or_default();
        let tagged = match tagged_clicks(deck, slide) {
            Ok(times) => times,
            Err(what) => {
                out.report(what);
                return out;
            }
        };
        if tagged.is_empty() {
            return out;
        }
        if out.inputs.iter().any(|came| came.what == Awaited::Next) {
            out.report(
                "a slide recording its clicks both in an event list and in a TIMING tag: the \
                 event list's are played",
            );
            return out;
        }
        out.inputs.extend(tagged.into_iter().map(|at| Came {
            at,
            what: Awaited::Next,
        }));
        out.inputs.sort_by_key(|came| came.at);
        out
    }

    fn report(&mut self, what: &'static str) {
        let unplayed = Unplayed { target: None, what };
        if !self.unplayed.contains(&unplayed) {
            self.unplayed.push(unplayed);
        }
    }
}

/// The click times the slide's `TIMING` tag records, in ms after its transition ended; none
/// when it holds no such tag, and the reason when its value is not a list of seconds.
fn tagged_clicks(deck: &Deck, slide: &Slide) -> Result<Vec<u32>, &'static str> {
    let Some(r_id) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.cust_data_lst.as_deref())
        .and_then(|l| l.tags.as_deref())
        .and_then(|t| t.r_id.as_deref())
    else {
        return Ok(Vec::new());
    };
    let tags = slide
        .rels
        .iter()
        .find(|r| r.id == r_id && r.kind == TAGS_RELATIONSHIP)
        .and_then(|r| match r.target {
            RelTarget::Product(ProductTarget::Part(i)) => deck.tags.get(i),
            _ => None,
        });
    let Some(value) = tags.and_then(|l| {
        l.tag
            .iter()
            .find(|t| t.name.as_deref() == Some(TIMING_TAG))
            .and_then(|t| t.val.as_deref())
    }) else {
        return Ok(Vec::new());
    };
    timing_tag(value).ok_or("a TIMING tag whose value is not a list of seconds")
}

/// What a slide's recorded event list (`p14:showEvtLst` in its extension list, [MS-PPTX]
/// 2.3.3.16, 2.3.3.31) holds; `None` for a slide without one. A record of a trigger event is the
/// show's own input at its time ([`input`]) and a media record calls its object at its time, as
/// PowerPoint 16.114's movie replayed them (`testing/powerpoint-probes/narration`,
/// `testing/powerpoint-probes/recorded-triggers`); a null record marks a time and starts nothing.
fn event_list(slide: &Slide) -> Option<Recorded> {
    use ShowEventRecordListChoiceChoice as E;
    let list = slide
        .slide
        .ext_lst
        .as_deref()?
        .ext
        .iter()
        .find_map(|e| e.show_evt_lst.as_deref())?;
    let tree = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref());
    let own = tree.map(ids_in).unwrap_or_default();
    let mut out = Recorded::default();
    for record in &list.choice {
        match record {
            E::TriggerEvt(record) => match input(record, &own) {
                Ok(came) => out.inputs.extend(came),
                Err(what) => out.report(what),
            },
            E::NullEvt(_) => {}
            E::PlayEvt(r) | E::StopEvt(r) | E::PauseEvt(r) | E::ResumeEvt(r) => {
                let call = match record {
                    E::PlayEvt(_) => MediaCall::PlayFrom(0.0),
                    E::StopEvt(_) => MediaCall::End,
                    E::PauseEvt(_) => MediaCall::Pause,
                    _ => MediaCall::Resume,
                };
                match (r.time.as_deref().and_then(time_offset), r.obj_id) {
                    (Some(at), Some(id)) => out.media.push((ms_of(at), id.to_string(), call)),
                    _ => out.report("a recorded media event whose time or object does not read"),
                }
            }
            E::SeekEvt(r) => {
                let to = r.seek.as_deref().and_then(time_offset);
                match (r.time.as_deref().and_then(time_offset), r.obj_id, to) {
                    (Some(at), Some(id), Some(to)) => {
                        let call = MediaCall::Seek(to);
                        out.media.push((ms_of(at), id.to_string(), call));
                    }
                    _ => out.report("a recorded media event whose time or object does not read"),
                }
            }
        }
    }
    out.inputs.sort_by_key(|came| came.at);
    out.media.sort_by_key(|(at, _, _)| *at);
    Some(out)
}

/// The input a record of a trigger event (`p14:triggerEvt`) replays: the next click, a step back,
/// a click on a shape or the pointer moving onto one; `Ok(None)` for one the movie of PowerPoint
/// 16.114 left out: a next click or a step back whose `objId` names nothing on the slide, a
/// double click and the pointer leaving a shape (`testing/powerpoint-probes/time-dials`). `own` is
/// the ids on the slide.
fn input(record: &TriggerEventRecord, own: &BTreeSet<i64>) -> Result<Option<Came>, &'static str> {
    use p::TLTriggerEvent as Evt;
    let at = record.time.as_deref().and_then(time_offset);
    let (Some(evt), Some(at), Some(id)) = (&record.type_, at, record.obj_id) else {
        return Err("a recorded input whose event, time or shape does not read");
    };
    let at = ms_of(at);
    let own = own.contains(&id);
    let on = |event: TriggerEvent| {
        Some(Awaited::On(Fired {
            spid: id.to_string(),
            event,
        }))
    };
    let what = match evt {
        Evt::OnNext => own.then_some(Awaited::Next),
        Evt::OnPrev => own.then_some(Awaited::Previous),
        Evt::OnClick => on(TriggerEvent::Click),
        Evt::OnMouseOver => on(TriggerEvent::PointerOver),
        Evt::OnDblClick | Evt::OnMouseOut => None,
        _ => return Err("a recorded event that is no input of the show"),
    };
    Ok(what.map(|what| Came { at, what }))
}

/// A recorded time in whole ms, within `u32`.
fn ms_of(at: f64) -> u32 {
    at.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The click times a `TIMING` value (`|3.1|3`: seconds since the slide's start, then since the
/// click before) records, in ms since the slide's start; `None` when it is not that form.
pub(crate) fn timing_tag(value: &str) -> Option<Vec<u32>> {
    let mut cells = value.split('|');
    if !cells.next()?.is_empty() {
        return None;
    }
    let mut at = 0u32;
    cells
        .map(|cell| {
            at = at.checked_add(seconds_ms(cell.trim())?)?;
            Some(at)
        })
        .collect()
}

/// A decimal count of seconds in ms, rounded half up at the fourth decimal.
fn seconds_ms(cell: &str) -> Option<u32> {
    let (whole, fraction) = cell.split_once('.').unwrap_or((cell, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(fraction) {
        return None;
    }
    let whole: u32 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let mut ms = 0u32;
    let mut scale = 100u32;
    for b in fraction.bytes().take(3) {
        ms += u32::from(b - b'0') * scale;
        scale /= 10;
    }
    if fraction.as_bytes().get(3).is_some_and(|&b| b >= b'5') {
        ms += 1;
    }
    whole.checked_mul(1000)?.checked_add(ms)
}
