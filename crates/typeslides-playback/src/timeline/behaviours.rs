//! The behaviours of an effect read into what each changes: its time, its target and its
//! values.

use std::collections::BTreeMap;

use typecore_color::ResolvedColor;
use typecore_model::schema::a;
use typecore_ooxml::value::{Angle, AnimateValueTime, Percent};
use typeslides_model::schema::p;

use super::iterate::MAX_COPIES;
use super::reader::{Context, Reader};
use super::starts::{begin_of, fill_of, simple_ms};
use super::{Action, Behaviour, Calc, Key, Pair, Property, TextRange, UnitTarget, Value};
use crate::clock::MediaCall;
use crate::colour::{ColourBy, ColourSpace};
use crate::ends::{self, EndBy};
use crate::filter::FilterSpec;
use crate::formula::Formula;
use crate::graphic::GraphicTarget;
use crate::path::motion_points;
use crate::time::{Fill, Repeat, TimeFilter, Timing};

impl Reader<'_> {
    /// The time and target of a behaviour's `p:cBhvr`, and its effect class; `None` (with the
    /// reason reported) when it targets something the playback does not draw.
    fn behaviour(
        &mut self,
        c_bhvr: Option<&p::TLCommonBehaviorData>,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        context: &Context,
    ) -> Option<(Timing, String, usize)> {
        let c_bhvr = c_bhvr?;
        let ctn = c_bhvr.c_tn.as_deref()?;
        let target = match c_bhvr.tgt_el.as_deref().and_then(|t| t.choice.as_ref()) {
            Some(p::TLTimeTargetElementChoiceChoice::SpTgt(sp)) => {
                let spid = sp.spid.clone()?;
                match &sp.choice {
                    None => spid,
                    Some(p::TLShapeTargetElementChoiceChoice::TxEl(text)) => {
                        match text.choice.as_ref() {
                            Some(p::TLTextTargetElementChoiceChoice::PRg(range)) => {
                                let (Some(first), Some(last)) = (
                                    range.st.and_then(|v| usize::try_from(v).ok()),
                                    range.end.and_then(|v| usize::try_from(v).ok()),
                                ) else {
                                    self.unplayed(Some(&spid), "a paragraph range out of bounds");
                                    return None;
                                };
                                if last < first {
                                    self.unplayed(Some(&spid), "a paragraph range out of bounds");
                                    return None;
                                }
                                // The text a format change on the range is drawn over.
                                self.text_of(&spid);
                                let range = TextRange {
                                    shape: spid,
                                    first,
                                    last,
                                };
                                let id = range.id();
                                self.ranges.insert(id.clone(), range);
                                id
                            }
                            Some(p::TLTextTargetElementChoiceChoice::CharRg(range)) => {
                                let (Some(first), Some(end)) = (
                                    range.st.and_then(|v| usize::try_from(v).ok()),
                                    range.end.and_then(|v| usize::try_from(v).ok()),
                                ) else {
                                    self.unplayed(Some(&spid), "a character range out of bounds");
                                    return None;
                                };
                                // The id comes from the range's bounds, so a range named again
                                // is the same target and its letters are counted once.
                                let id = format!("{spid}#c{first}-{end}");
                                if !self.units.contains_key(&id) {
                                    let Some(count) = self.letters_count(&spid, first..end) else {
                                        self.unplayed(
                                            Some(&spid),
                                            "a character range out of bounds",
                                        );
                                        return None;
                                    };
                                    // Each letter is a target of its own: a range counts against
                                    // the budget iterated effects copy into.
                                    if self.copies.saturating_add(count) > MAX_COPIES {
                                        self.unplayed(
                                            Some(&spid),
                                            "a character range over more letters than the playback draws apart",
                                        );
                                        return None;
                                    }
                                    self.copies += count;
                                    let units = self.letters_in(&spid, first..end)?;
                                    self.units
                                        .insert(id.clone(), UnitTarget { shape: spid, units });
                                }
                                id
                            }
                            None => spid,
                        }
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::Bg(_)) => {
                        self.unplayed(Some(&spid), "a shape's background (p:bg target)");
                        return None;
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::GraphicEl(element)) => {
                        match element.choice.as_ref() {
                            Some(a::AnimationElementChoiceChoiceChoice::Chart(chart)) => {
                                let Some(part) = GraphicTarget::read(&spid, chart) else {
                                    self.unplayed(Some(&spid), "a chart part naming no build step");
                                    return None;
                                };
                                let id = part.id();
                                self.graphics.insert(id.clone(), part);
                                id
                            }
                            // PowerPoint 16.114 plays a SmartArt built by element as the diagram
                            // at rest (`testing/powerpoint-probes/timing-tree`).
                            Some(a::AnimationElementChoiceChoiceChoice::Dgm(_)) => {
                                self.unplayed(
                                    Some(&spid),
                                    "a SmartArt element build, drawn as the diagram at rest as \
                                     PowerPoint 16.114 plays it",
                                );
                                return None;
                            }
                            None => {
                                self.unplayed(Some(&spid), "a p:graphicEl naming no part");
                                return None;
                            }
                        }
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::SubSp(_)) => {
                        self.unplayed(Some(&spid), "a part of an embedded object (p:subSp)");
                        return None;
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::OleChartEl(_)) => {
                        self.unplayed(
                            Some(&spid),
                            "a part of an embedded OLE chart (p:oleChartEl)",
                        );
                        return None;
                    }
                }
            }
            // Ink is a shape of the slide: its behaviours play on its drawing.
            Some(p::TLTimeTargetElementChoiceChoice::InkTgt(ink)) => ink.spid.clone()?,
            Some(p::TLTimeTargetElementChoiceChoice::SndTgt(_)) => {
                // Sound plays with media (plan 06 G3, plan 04 V20).
                self.unplayed(None, "a sound (p:sndTgt)");
                return None;
            }
            Some(p::TLTimeTargetElementChoiceChoice::BmkTgt(b)) => {
                // A media bookmark plays with media (plan 06 G3, plan 04 V20).
                let spid = b.spid.map(|id| id.to_string());
                self.unplayed(spid.as_deref(), "a media bookmark (p14:bmkTgt)");
                return None;
            }
            Some(p::TLTimeTargetElementChoiceChoice::SldTgt(_)) => {
                self.unplayed(None, "the slide itself (p:sldTgt)");
                return None;
            }
            None => return None,
        };
        let begin = begin_of(ctn.st_cond_lst.as_deref(), parent, ids)?;
        let simple = simple_ms(ctn.dur.as_ref());
        let fill = fill_of(
            ctn.fill.as_ref(),
            simple.is_some() || ctn.repeat_count.is_some() || ctn.repeat_dur.is_some(),
        );
        let (ended, unread) = ends::end_by(ctn.end_cond_lst.as_deref(), parent, ids);
        if let Some(what) = unread {
            self.unplayed(Some(target.as_str()), what);
        }
        // A node repeating until the next click stops where the click finds it, a time the
        // position does not hold; it rests where its first play ends.
        if matches!(ended, EndBy::NextClick)
            && (ctn.repeat_count.is_some() || ctn.repeat_dur.is_some())
        {
            self.unplayed(
                Some(target.as_str()),
                "a node repeating until the next click, held where its first play ends once the \
                 click comes",
            );
        }
        let cut = match (cut, ended.at()) {
            (Some(c), Some(e)) if c.0 <= e => Some(c),
            (_, Some(e)) => Some((e, fill)),
            (c, None) => c,
        };
        let filter = match ctn.tm_filter.as_deref() {
            Some(text) => {
                let filter = TimeFilter::parse(text);
                if filter.is_none() {
                    self.unplayed(
                        Some(target.as_str()),
                        "a time filter (tmFilter) that does not read",
                    );
                }
                filter
            }
            None => None,
        };
        let timing = Timing {
            begin,
            simple,
            repeat: match &ctn.repeat_count {
                Some(p::TLTime::Integer(n)) => Repeat::Count(*n as f64 / 1000.0),
                Some(p::TLTime::TLTimeIndefinite(_)) => Repeat::Indefinite,
                _ => Repeat::Count(1.0),
            },
            repeat_dur: match &ctn.repeat_dur {
                Some(p::TLTime::Integer(n)) => Some(*n as f64),
                _ => None,
            },
            auto_rev: ctn.auto_rev.unwrap_or(false),
            accel: ctn.accel.map_or(0.0, |a| a.0 as f64 / 100_000.0),
            decel: ctn.decel.map_or(0.0, |d| d.0 as f64 / 100_000.0),
            speed: ctn.spd.map_or(1.0, |s| s.0 as f64 / 100_000.0),
            fill,
            cut,
            warp: None,
            looped: None,
            filter,
            bend: None,
        };
        if let Some(id) = ctn.id {
            ids.insert(id, (begin, timing.end()));
        }
        let entering = context.class == Some(p::TLTimeNodePresetClassType::Entr);
        if context.class.is_some() {
            self.first_effects.entry(target.clone()).or_insert(entering);
        }
        self.order += 1;
        Some((timing, target, self.order))
    }

    fn push(
        &mut self,
        out: &mut Vec<Behaviour>,
        at: Option<(Timing, String, usize)>,
        action: Action,
    ) {
        if let Some((timing, target, order)) = at {
            out.push(Behaviour {
                timing,
                target,
                action,
                order,
            });
        }
    }

    pub(super) fn set(
        &mut self,
        b: &p::TLSetBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let Some(property) = self.property(b.c_bhvr.as_deref(), at.as_ref()) else {
            return;
        };
        if property == Property::Visibility
            && context.class.is_none()
            && let Some((_, target, _)) = &at
        {
            // An effect of no class that first shows its target is an entrance.
            let shows =
                matches!(self.variant(b.to.as_deref()), Some(Value::Text(t)) if t == "visible");
            self.first_effects.entry(target.clone()).or_insert(shows);
        }
        let Some(value) = self.variant(b.to.as_deref()) else {
            return;
        };
        self.push(out, at, Action::Set { property, value });
    }

    pub(super) fn anim(
        &mut self,
        b: &p::TLAnimateBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let Some(property) = self.property(b.c_bhvr.as_deref(), at.as_ref()) else {
            return;
        };
        let calc = match &b.calcmode {
            Some(p::TLAnimateBehaviorCalcMode::Discrete) => Calc::Discrete,
            Some(p::TLAnimateBehaviorCalcMode::Fmla) => Calc::Formula,
            Some(_) | None => Calc::Linear,
        };
        let mut keys = Vec::new();
        for tav in b.tav_lst.as_deref().map_or(&[][..], |l| &l.tav[..]) {
            let at = match tav.tm {
                Some(AnimateValueTime::Percent(v)) => v as f64 / 100_000.0,
                _ => {
                    if keys.is_empty() {
                        0.0
                    } else {
                        1.0
                    }
                }
            };
            let Some(value) = self.variant(tav.val.as_deref()) else {
                continue;
            };
            let formula = tav.fmla.as_deref().and_then(|f| Formula::parse(f).ok());
            keys.push(Key { at, value, formula });
        }
        let attr_value = |s: &Option<String>| s.as_deref().map(text_value);
        let sum_by = keys.is_empty() && b.by.is_some() && b.from.is_none() && b.to.is_none();
        if keys.is_empty() {
            match (attr_value(&b.from), attr_value(&b.to), attr_value(&b.by)) {
                (from, Some(to), _) => {
                    keys.push(Key {
                        at: 0.0,
                        value: from.unwrap_or(Value::Number(f64::NAN)),
                        formula: None,
                    });
                    keys.push(Key {
                        at: 1.0,
                        value: to,
                        formula: None,
                    });
                }
                (_, None, Some(by)) => {
                    keys.push(Key {
                        at: 0.0,
                        value: Value::Number(0.0),
                        formula: None,
                    });
                    keys.push(Key {
                        at: 1.0,
                        value: by,
                        formula: None,
                    });
                }
                _ => {
                    let target = at.as_ref().map(|a| a.1.clone());
                    self.unplayed(target.as_deref(), "a p:anim with no values");
                    return;
                }
            }
        }
        let sum = sum_by
            || b.c_bhvr
                .as_deref()
                .and_then(|c| c.additive.as_ref())
                .is_some_and(|a| *a == p::TLBehaviorAdditiveType::Sum);
        self.push(
            out,
            at,
            Action::Animate {
                property,
                calc,
                keys,
                sum,
            },
        );
    }

    pub(super) fn command(
        &mut self,
        b: &p::TLCommandBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let call = match (b.type_.as_ref(), b.cmd.as_deref()) {
            (Some(p::TLCommandType::Call) | None, Some(cmd)) => MediaCall::parse(cmd),
            _ => None,
        };
        // 「이전 소리 중지」: the event that stops the effect sounds playing, on the slide.
        if matches!(b.type_, Some(p::TLCommandType::Evt))
            && b.cmd
                .as_deref()
                .is_some_and(|c| c.trim().eq_ignore_ascii_case("onstopaudio"))
        {
            let conds = b
                .c_bhvr
                .as_deref()
                .and_then(|c| c.c_tn.as_deref())
                .and_then(|c| c.st_cond_lst.as_deref());
            if let Some(begin) = begin_of(conds, parent, ids) {
                self.sound_call(begin, String::new(), MediaCall::StopSounds, out);
            }
            return;
        }
        let Some(call) = call else {
            let target = b.c_bhvr.as_deref().and_then(shape_target);
            self.unplayed(
                target.as_deref(),
                "p:cmd other than a media call (an OLE verb or an event)",
            );
            return;
        };
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        self.push(out, at, Action::Command(call));
    }

    /// An effect's sound (`p:audio` aimed at a sound of the slide, `p:sndTgt`), which PowerPoint
    /// writes in the effect's `p:subTnLst` to start when the effect's node begins: it plays its
    /// file once from that time (PowerPoint 16.114's movie, measured: the sound starts as the
    /// effect starts, before the shape it brings in appears). A media node aimed at a shape
    /// plays through the commands instead.
    pub(super) fn effect_sound(
        &mut self,
        audio: &p::TLMediaNodeAudio,
        parent: f64,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
    ) {
        let Some(node) = audio.c_media_node.as_deref() else {
            return;
        };
        let Some(p::TLTimeTargetElementChoiceChoice::SndTgt(sound)) =
            node.tgt_el.as_deref().and_then(|t| t.choice.as_ref())
        else {
            return;
        };
        let Some(rel) = sound.r_embed.clone() else {
            self.unplayed(None, "a sound (p:sndTgt) naming no relationship");
            return;
        };
        let conds = node.c_tn.as_deref().and_then(|c| c.st_cond_lst.as_deref());
        if let Some(begin) = begin_of(conds, parent, ids) {
            self.sound_call(begin, rel, MediaCall::Sound, out);
        }
    }

    /// A call to the slide's sounds at `begin`: `MediaCall::Sound` of the sound whose
    /// relationship is `rel`, or `MediaCall::StopSounds`. It draws nothing and holds no step.
    fn sound_call(&mut self, begin: f64, rel: String, call: MediaCall, out: &mut Vec<Behaviour>) {
        self.order += 1;
        out.push(Behaviour {
            timing: Timing::once(begin, 1.0),
            target: rel,
            action: Action::Command(call),
            order: self.order,
        });
    }

    pub(super) fn effect(
        &mut self,
        b: &p::TLAnimateEffectBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let target = at.as_ref().map(|a| a.1.clone());
        // PowerPoint 16.114 draws nothing for the `image` filter, with or without a property
        // list: its Transparency emphasis writes it beside the `style.opacity` set that does
        // the fading (`testing/vrt/cases/playback-motion`).
        if b.filter.as_deref().is_some_and(|f| f.trim() == "image") {
            return;
        }
        let filter = b.filter.as_deref().and_then(FilterSpec::parse);
        if b.pr_lst.is_some() {
            self.unplayed(target.as_deref(), "p:animEffect's property list (prLst)");
        }
        let entering = match &b.transition {
            Some(p::TLAnimateEffectTransition::In) | None => true,
            Some(p::TLAnimateEffectTransition::Out) => false,
            Some(_) => {
                self.unplayed(target.as_deref(), "p:animEffect with transition=\"none\"");
                return;
            }
        };
        let Some(filter) = filter else {
            self.unplayed(
                target.as_deref(),
                "a p:animEffect filter the playback does not draw",
            );
            return;
        };
        self.push(out, at, Action::Filter { filter, entering });
    }

    pub(super) fn motion(
        &mut self,
        b: &p::TLAnimateMotionBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let target = at.as_ref().map(|a| a.1.clone());
        // `rAng` and `p:rCtr` are the editor's record of a path turned on the slide; the path's
        // points are already written turned, and PowerPoint 16.114 moves the shape along them
        // alone (`testing/vrt/cases/playback-motion`).
        let from_slide = b.origin == Some(p::TLAnimateMotionBehaviorOrigin::Parent);
        let point = |p: &Option<Box<p::TLPoint>>| {
            p.as_deref().map(|p| Pair {
                x: p.x.map_or(0.0, |v| v.0 as f64 / 100_000.0),
                y: p.y.map_or(0.0, |v| v.0 as f64 / 100_000.0),
            })
        };
        let points = match b.path.as_deref() {
            Some(path) => match motion_points(path) {
                Some(points) => points,
                None => {
                    self.unplayed(target.as_deref(), "a motion path that does not read");
                    return;
                }
            },
            None => {
                let from = point(&b.from).unwrap_or(Pair { x: 0.0, y: 0.0 });
                match (point(&b.to), point(&b.by)) {
                    (Some(to), _) => vec![from, to],
                    (None, Some(by)) => vec![
                        from,
                        Pair {
                            x: from.x + by.x,
                            y: from.y + by.y,
                        },
                    ],
                    (None, None) => return,
                }
            }
        };
        self.push(
            out,
            at,
            Action::Motion {
                path: points,
                from_slide,
            },
        );
    }

    pub(super) fn rotate(
        &mut self,
        b: &p::TLAnimateRotationBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let deg = |a: Option<Angle>| a.map(|a| a.0 as f64 / 60_000.0);
        self.push(
            out,
            at,
            Action::Rotate {
                from: deg(b.from),
                to: deg(b.to),
                by: deg(b.by),
            },
        );
    }

    pub(super) fn scale(
        &mut self,
        b: &p::TLAnimateScaleBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        // PowerPoint 16.114 stretches a shape's text with the shape whether `zoomContents` is
        // set or not (`testing/vrt/cases/playback-motion`), as the stretch here does.
        let factor = |p: &Option<Box<p::TLPoint>>| {
            p.as_deref().map(|p| Pair {
                x: p.x.map_or(100_000.0, |v| v.0 as f64) / 100_000.0,
                y: p.y.map_or(100_000.0, |v| v.0 as f64) / 100_000.0,
            })
        };
        self.push(
            out,
            at,
            Action::Scale {
                from: factor(&b.from),
                to: factor(&b.to),
                by: factor(&b.by),
            },
        );
    }

    pub(super) fn colour(
        &mut self,
        b: &p::TLAnimateColorBehavior,
        parent: f64,
        cut: Option<(f64, Fill)>,
        ids: &mut BTreeMap<i64, (f64, Option<f64>)>,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        let at = self.behaviour(b.c_bhvr.as_deref(), parent, cut, ids, context);
        let Some(property) = self.property(b.c_bhvr.as_deref(), at.as_ref()) else {
            return;
        };
        let target = at.as_ref().map(|a| a.1.clone());
        if !matches!(
            property,
            Property::FillColour | Property::LineColour | Property::TextColour
        ) {
            self.unplayed(
                target.as_deref(),
                "p:animClr of a property that is not a colour",
            );
            return;
        }
        let space = match b.clr_spc {
            Some(p::TLAnimateColorSpace::Hsl) => ColourSpace::Hsl {
                clockwise: b.dir != Some(p::TLAnimateColorDirection::Ccw),
            },
            _ => ColourSpace::Rgb {
                reversed: b.dir == Some(p::TLAnimateColorDirection::Ccw),
            },
        };
        let percent = |v: Option<Percent>| v.map_or(0.0, |v| v.0 as f64 / 100_000.0);
        let by = b.by.as_deref().and_then(|by| match by.choice.as_ref()? {
            p::TLByAnimateColorTransformChoiceChoice::Rgb(rgb) => Some(ColourBy::Rgb([
                percent(rgb.r),
                percent(rgb.g),
                percent(rgb.b),
            ])),
            p::TLByAnimateColorTransformChoiceChoice::Hsl(hsl) => Some(ColourBy::Hsl {
                h: hsl.h.map_or(0.0, |a| a.0 as f64 / 21_600_000.0),
                s: percent(hsl.s),
                l: percent(hsl.l),
            }),
        });
        let from = self.colour_of(b.from.as_deref());
        let to = self.colour_of(b.to.as_deref());
        if to.is_none() && by.is_none() {
            self.unplayed(target.as_deref(), "a p:animClr with no colour to move to");
            return;
        }
        self.push(
            out,
            at,
            Action::Colour {
                property,
                space,
                from,
                to,
                by,
            },
        );
    }

    /// The one property a behaviour's attribute list names that the playback draws; `None`,
    /// reported, for another.
    fn property(
        &mut self,
        c_bhvr: Option<&p::TLCommonBehaviorData>,
        at: Option<&(Timing, String, usize)>,
    ) -> Option<Property> {
        at?;
        let names = c_bhvr
            .and_then(|c| c.attr_name_lst.as_deref())
            .map_or(&[][..], |l| &l.attr_name[..]);
        let target = at.map(|a| a.1.as_str());
        match names.iter().find_map(|n| Property::named(n)) {
            Some(p) => Some(p),
            None => {
                self.unplayed(
                    target,
                    "an animated property the playback does not draw (colour, text style)",
                );
                None
            }
        }
    }

    /// A value of `p:to` or `p:val`, a colour resolved in the slide's palette.
    fn variant(&self, v: Option<&p::TLAnimVariant>) -> Option<Value> {
        Some(match v?.choice.as_ref()? {
            p::TLAnimVariantChoiceChoice::BoolVal(b) => {
                Value::Number(if b.val? { 1.0 } else { 0.0 })
            }
            p::TLAnimVariantChoiceChoice::IntVal(i) => Value::Number(i.val? as f64),
            p::TLAnimVariantChoiceChoice::FltVal(f) => Value::Number(f.val?.0),
            p::TLAnimVariantChoiceChoice::StrVal(s) => text_value(s.val.as_deref()?),
            p::TLAnimVariantChoiceChoice::ClrVal(c) => {
                Value::Colour(self.palette?.resolve(c.choice.as_ref()?).ok()?)
            }
        })
    }

    /// A colour of `p:from` or `p:to`, resolved in the slide's palette.
    fn colour_of(&self, c: Option<&a::Color3>) -> Option<ResolvedColor> {
        self.palette?.resolve(c?.choice.as_ref()?).ok()
    }
}

/// The shape a behaviour's target names.
fn shape_target(c_bhvr: &p::TLCommonBehaviorData) -> Option<String> {
    match c_bhvr.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

/// A string value: a number, a formula, or a word (`visible`, `hidden`).
fn text_value(s: &str) -> Value {
    if let Ok(n) = s.trim().parse::<f64>() {
        return Value::Number(n);
    }
    match Formula::parse(s) {
        Ok(f) => Value::Formula(f),
        Err(_) => Value::Text(s.trim().to_owned()),
    }
}
