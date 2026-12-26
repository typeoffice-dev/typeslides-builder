//! The behaviours of an effect read into what each changes: its time, its target and its
//! values.

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::resolve::SchemaColor;
use typecore_model::schema::a;
use typecore_ooxml::value::{Angle, AnimateValueTime, Percent};
use typeslides_model::schema::p;

use super::iterate::MAX_COPIES;
use super::reader::{Context, Reader};
use super::work::{Copies, weight};
use super::{Action, Behaviour, Calc, Key, Pair, Property, TextRange, UnitTarget, Value};
use crate::clock::MediaCall;
use crate::colour::{ColourBy, ColourSpace};
use crate::ends::{self, NodeTime, NodeTimes};
use crate::filter::FilterSpec;
use crate::formula::Formula;
use crate::graphic::GraphicTarget;
use crate::path::motion_points;
use crate::time::{Nested, Timing};

impl Reader<'_> {
    /// A node that changes something, started at `begin` in a container that starts at `parent`:
    /// what it changes goes to `out`, what of it the playback does not draw is reported. Returns
    /// when it starts and ends, which its container counts either way.
    pub(super) fn behaviour(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        (parent, begin): (f64, f64),
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Option<NodeTime> {
        use p::TimeNodeListChoiceChoice as N;
        let c_bhvr = ends::behaviour(node)?;
        let ctn = c_bhvr.c_tn.as_deref()?;
        let named = shape_target(c_bhvr).and_then(|spid| self.named(&spid));
        let mut timing = self.timing(ctn, (parent, begin), times, named.as_deref());
        timing.bounce_over(bounce_of(node));
        let time = NodeTime {
            begin,
            end: timing.end(),
        };
        times.note(ctn.id, time);
        if let N::Cmd(b) = node {
            // 「이전 소리 중지」: the event that stops the effect sounds playing, on the slide.
            if matches!(b.type_, Some(p::TLCommandType::Evt))
                && b.cmd
                    .as_deref()
                    .is_some_and(|c| c.trim().eq_ignore_ascii_case("onstopaudio"))
            {
                self.sound_call(begin, String::new(), MediaCall::StopSounds, out);
                return Some(time);
            }
            // Any other event tells a shape something and draws nothing; the effects beside it
            // play on (PowerPoint 16.114, `testing/powerpoint-probes/time-dials`).
            if matches!(b.type_, Some(p::TLCommandType::Evt)) {
                return Some(time);
            }
            if media_call(b).is_none() {
                self.unplayed(
                    named.as_deref(),
                    "p:cmd with an OLE verb, which the object's own program carries out",
                );
                return Some(time);
            }
        }
        let Some(target) = self.target(c_bhvr) else {
            return Some(time);
        };
        if context.class.is_some() {
            let entering = context.class == Some(p::TLTimeNodePresetClassType::Entr);
            self.first_effect(&target, entering);
        }
        let action = match node {
            N::Set(b) => self.set(b, &target, context),
            N::Anim(b) => self.anim(b, &target),
            N::AnimEffect(b) => filtered(b),
            N::AnimMotion(b) => self.motion(b, &target),
            N::AnimRot(b) => Some(rotate(b)),
            N::AnimScale(b) => Some(scale(b)),
            N::AnimClr(b) => self.colour(b, &target),
            N::Cmd(b) => media_call(b).map(Action::Command),
            N::Par(_) | N::Seq(_) | N::Excl(_) | N::Audio(_) | N::Video(_) => None,
        };
        self.order += 1;
        let behaviour = Behaviour {
            time: Nested::new(timing),
            target,
            action: action.unwrap_or(Action::Nothing),
            order: self.order,
        };
        self.spend_again(weight(&behaviour));
        out.push(behaviour);
        Some(time)
    }

    /// What a behaviour's `p:tgtEl` names, by the id the playback draws it under; `None`,
    /// reported, for something it does not draw.
    fn target(&mut self, c_bhvr: &p::TLCommonBehaviorData) -> Option<String> {
        let target = match c_bhvr.tgt_el.as_deref().and_then(|t| t.choice.as_ref()) {
            Some(p::TLTimeTargetElementChoiceChoice::SpTgt(sp)) => {
                let spid = self.named(sp.spid.as_deref()?)?;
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
                                // `end` is not in the range, and one that ends before it starts
                                // names the whole text as one piece; one that covers no letter
                                // plays nothing (PowerPoint 16.114,
                                // `testing/powerpoint-probes/time-dials`).
                                let by_line = first <= end;
                                let chars = if by_line { first..end } else { 0..usize::MAX };
                                // The id comes from the range's bounds, so a range named again
                                // is the same target and its letters are counted once.
                                let id = format!("{spid}#c{first}-{end}");
                                if !self.units.contains_key(&id) {
                                    let count = self.letters_count(&spid, chars.clone())?;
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
                                    let units = self.letters_in(&spid, chars)?;
                                    let target = UnitTarget {
                                        shape: spid,
                                        units,
                                        by_line,
                                        named: Copies::default(),
                                    };
                                    self.units.insert(id.clone(), target);
                                }
                                id
                            }
                            None => spid,
                        }
                    }
                    Some(p::TLShapeTargetElementChoiceChoice::Bg(_)) => {
                        let part = GraphicTarget::background(&spid);
                        let id = part.id();
                        self.graphics.insert(id.clone(), part);
                        id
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
                    // PowerPoint 16.114 shows a legacy diagram from the slide's start and plays none
                    // of the effects on its nodes (`testing/powerpoint-probes/embedded-parts`).
                    Some(p::TLShapeTargetElementChoiceChoice::SubSp(_)) => {
                        self.unplayed(
                            Some(&spid),
                            "a node of a legacy diagram (p:subSp), drawn as the diagram at rest as \
                             PowerPoint 16.114 plays it",
                        );
                        return None;
                    }
                    // PowerPoint 16.114 plays an effect on a series, a category or an element of
                    // an embedded chart on the whole object, once for each part
                    // (`testing/powerpoint-probes/embedded-parts`).
                    Some(p::TLShapeTargetElementChoiceChoice::OleChartEl(_)) => spid,
                }
            }
            // Ink is a shape of the slide: its behaviours play on its drawing.
            Some(p::TLTimeTargetElementChoiceChoice::InkTgt(ink)) => {
                self.named(ink.spid.as_deref()?)?
            }
            Some(p::TLTimeTargetElementChoiceChoice::SndTgt(_)) => {
                // PowerPoint 16.114 offers to repair a file with a command aimed at an effect's
                // sound (`testing/powerpoint-probes/time-dials`).
                self.unplayed(None, "a sound (p:sndTgt)");
                return None;
            }
            Some(p::TLTimeTargetElementChoiceChoice::BmkTgt(b)) => {
                // A bookmark starts and ends what waits for it; nothing plays on one.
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
        Some(target)
    }

    fn set(&mut self, b: &p::TLSetBehavior, target: &str, context: &Context) -> Option<Action> {
        let property = self.property(b.c_bhvr.as_deref(), target)?;
        let value = self.variant(b.to.as_deref());
        if property == Property::Visibility && context.class.is_none() {
            // An effect of no class that first shows its target is an entrance.
            let shows = matches!(&value, Some(Value::Text(t)) if t == "visible");
            self.first_effect(target, shows);
        }
        Some(Action::Set {
            property,
            value: value?,
        })
    }

    fn anim(&mut self, b: &p::TLAnimateBehavior, target: &str) -> Option<Action> {
        let property = self.property(b.c_bhvr.as_deref(), target)?;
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
        let attr_value = |s: &Option<String>| s.as_deref().map(stated_value);
        let sum_by = keys.is_empty() && b.by.is_some() && b.from.is_none() && b.to.is_none();
        if keys.is_empty() {
            let ends = (attr_value(&b.from), attr_value(&b.to), attr_value(&b.by));
            let unread = |v: &Option<Value>| matches!(v, Some(Value::Text(_)));
            if property.is_number() && [&ends.0, &ends.1, &ends.2].into_iter().any(unread) {
                // PowerPoint 16.114 plays nothing of a behaviour one of whose values does not
                // read, whatever the others say (`testing/powerpoint-probes/time-dials`).
                return None;
            }
            match ends {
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
                (Some(from), None, Some(by)) if property.is_number() => {
                    // It ends as far on from where it starts.
                    let end = match (&from, &by) {
                        (Value::Number(from), Value::Number(by)) => Value::Number(from + by),
                        _ => text_value(&format!(
                            "({})+({})",
                            b.from.as_deref().unwrap_or_default(),
                            b.by.as_deref().unwrap_or_default()
                        )),
                    };
                    for (at, value) in [(0.0, from), (1.0, end)] {
                        keys.push(Key {
                            at,
                            value,
                            formula: None,
                        });
                    }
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
                    self.unplayed(Some(target), "a p:anim with no values");
                    return None;
                }
            }
        }
        let sum = sum_by
            || b.c_bhvr
                .as_deref()
                .and_then(|c| c.additive.as_ref())
                .is_some_and(|a| *a == p::TLBehaviorAdditiveType::Sum);
        Some(Action::Animate {
            property,
            calc,
            keys,
            sum,
        })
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
        times: &NodeTimes,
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
        let sound = self.level.sound(&rel);
        let conds = node.c_tn.as_deref().and_then(|c| c.st_cond_lst.as_deref());
        for ask in self.asks(conds, parent, times) {
            self.sound_call(ask.at, sound.clone(), MediaCall::Sound, out);
        }
    }

    /// A call to the slide's sounds at `begin`: `MediaCall::Sound` of the sound `sound`
    /// ([`Level::sound`](super::Level::sound)), or `MediaCall::StopSounds`. It draws nothing and
    /// holds no step.
    fn sound_call(&mut self, begin: f64, sound: String, call: MediaCall, out: &mut Vec<Behaviour>) {
        self.order += 1;
        out.push(Behaviour {
            time: Nested::new(Timing::once(begin, 1.0)),
            target: sound,
            action: Action::Command(call),
            order: self.order,
        });
    }

    fn motion(&mut self, b: &p::TLAnimateMotionBehavior, target: &str) -> Option<Action> {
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
                    self.unplayed(Some(target), "a motion path that does not read");
                    return None;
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
                    (None, None) => return None,
                }
            }
        };
        Some(Action::Motion {
            path: points,
            from_slide,
        })
    }

    fn colour(&mut self, b: &p::TLAnimateColorBehavior, target: &str) -> Option<Action> {
        let property = self.property(b.c_bhvr.as_deref(), target)?;
        if !matches!(
            property,
            Property::FillColour | Property::LineColour | Property::TextColour | Property::Colours
        ) {
            self.unplayed(Some(target), "p:animClr of a property that is not a colour");
            return None;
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
        // A move of all the shape's colours (`ppt_c`, PowerPoint's 「어둡게」) that states no
        // start starts from black (PowerPoint 16.114, `testing/powerpoint-probes/time-dials`).
        let from = self.colour_of(b.from.as_deref()).or_else(|| {
            let black = ResolvedColor::new(Rgb::new(0, 0, 0), 1.0);
            (property == Property::Colours).then_some(black)
        });
        let to = self.colour_of(b.to.as_deref());
        if to.is_none() && by.is_none() {
            self.unplayed(Some(target), "a p:animClr with no colour to move to");
            return None;
        }
        Some(Action::Colour {
            property,
            space,
            from,
            to,
            by,
        })
    }

    /// The property a behaviour changes, the first its attribute list names ([MS-OI29500]
    /// 2.1.1138); `None`, reported, for one the playback does not draw.
    fn property(
        &mut self,
        c_bhvr: Option<&p::TLCommonBehaviorData>,
        target: &str,
    ) -> Option<Property> {
        let names = c_bhvr
            .and_then(|c| c.attr_name_lst.as_deref())
            .map_or(&[][..], |l| &l.attr_name[..]);
        match names.first().and_then(|n| Property::named(n)) {
            Some(p) => Some(p),
            None => {
                self.unplayed(
                    Some(target),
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
                Value::Colour(self.resolved(c.choice.as_ref()?)?)
            }
        })
    }

    /// A colour of `p:from` or `p:to`, resolved in the slide's palette.
    fn colour_of(&self, c: Option<&a::Color3>) -> Option<ResolvedColor> {
        self.resolved(c?.choice.as_ref()?)
    }

    /// `colour` in the slide's palette; black in a timeline read without one, which is asked for
    /// its times alone and keeps the changes of a colour for theirs.
    fn resolved<'c>(&self, colour: impl Into<SchemaColor<'c>>) -> Option<ResolvedColor> {
        match self.palette {
            Some(palette) => palette.resolve(colour).ok(),
            None => Some(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0)),
        }
    }
}

/// The filter an effect draws its target through; `None` for one PowerPoint shows the target whole
/// for. One leaving (`transition="out"`) hides the target as it runs; any other shows it, one of no
/// direction (`none`, or none stated) alike and whatever the effect's class. Its property list
/// (`prLst`) changes nothing: PowerPoint 16.114 drew a fade, a wipe and a dissolve the same with an
/// `opacity` of 0.5, of 0 and with none (`testing/powerpoint-probes/time-dials`).
fn filtered(b: &p::TLAnimateEffectBehavior) -> Option<Action> {
    Some(Action::Filter {
        filter: b.filter.as_deref().and_then(FilterSpec::first)?,
        entering: b.transition != Some(p::TLAnimateEffectTransition::Out),
    })
}

/// The share of its length a behaviour bounces over at its end (`p14:bounceEnd`).
fn bounce_of(node: &p::TimeNodeListChoiceChoice) -> f64 {
    use p::TimeNodeListChoiceChoice as N;
    let share = match node {
        N::Anim(b) => b.bounce_end,
        N::AnimMotion(b) => b.bounce_end,
        N::AnimRot(b) => b.bounce_end,
        N::AnimScale(b) => b.bounce_end,
        _ => None,
    };
    share.map_or(0.0, |share| share as f64 / 100_000.0)
}

/// A turn (`p:animRot`).
fn rotate(b: &p::TLAnimateRotationBehavior) -> Action {
    let deg = |a: Option<Angle>| a.map(|a| a.0 as f64 / 60_000.0);
    Action::Rotate {
        from: deg(b.from),
        to: deg(b.to),
        by: deg(b.by),
    }
}

/// A stretch (`p:animScale`). PowerPoint 16.114 stretches a shape's text with the shape whether
/// `zoomContents` is set or not (`testing/vrt/cases/playback-motion`), as the stretch here does.
fn scale(b: &p::TLAnimateScaleBehavior) -> Action {
    let factor = |p: &Option<Box<p::TLPoint>>| {
        p.as_deref().map(|p| Pair {
            x: p.x.map_or(100_000.0, |v| v.0 as f64) / 100_000.0,
            y: p.y.map_or(100_000.0, |v| v.0 as f64) / 100_000.0,
        })
    };
    Action::Scale {
        from: factor(&b.from),
        to: factor(&b.to),
        by: factor(&b.by),
    }
}

/// The media call a `p:cmd` makes; `None` for an OLE verb or an event.
fn media_call(b: &p::TLCommandBehavior) -> Option<MediaCall> {
    match (b.type_.as_ref(), b.cmd.as_deref()) {
        (Some(p::TLCommandType::Call) | None, Some(cmd)) => MediaCall::parse(cmd),
        _ => None,
    }
}

/// The shape a behaviour's target names.
fn shape_target(c_bhvr: &p::TLCommonBehaviorData) -> Option<String> {
    match c_bhvr.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

/// A value a `p:anim` states in `from`, `to` or `by`: a number, or a formula, which stands in
/// brackets as a whole there (`(#ppt_w/2)`). Any other text is a word.
fn stated_value(s: &str) -> Value {
    let s = s.trim();
    let bracketed = s.starts_with('(') && s.ends_with(')');
    match text_value(s) {
        Value::Formula(_) if !bracketed => Value::Text(s.to_owned()),
        value => value,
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
