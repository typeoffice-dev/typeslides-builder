//! The timing tree's containers read into steps: the sequences, the click steps, the groups and
//! the effects, each node timed from the start of its strand (its step, its trigger sequence's
//! click, or the slide for what plays beside the sequences).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_model::resolve::Palette;
use typeslides_model::schema::p;

use super::conditions::{Standing, Stops, Strand, delay_of, never_comes};
use super::given::Given;
use super::iterate::Turns;
use super::kept::{GivenState, Left, Looked, Memo};
use super::started::{Play, Started};
use super::starts::{fill_of, repeats_of, simple_ms, starts_with_slide, stays_with_parent};
use super::{Behaviour, Level, Part, Place, Span, Step, Timeline, Trigger, Unplayed, spans};
use crate::course::{Awaited, Came, Course, Run};
use crate::ends::{self, NodeTime, NodeTimes};
use crate::targets::ShapeText;
use crate::time::{Fill, Reverse, TimeFilter, Timing};

pub(super) fn children(ctn: &p::TLCommonTimeNodeData) -> &[p::TimeNodeListChoiceChoice] {
    ctn.child_tn_lst
        .as_deref()
        .map_or(&[][..], |l| &l.choice[..])
}

/// How a container plays its children.
#[derive(Clone, Copy, Debug)]
pub(super) enum Kind<'n> {
    /// `p:par`: side by side.
    Parallel,
    /// `p:seq`: one after another.
    Sequence(&'n p::TLTimeNodeSequence),
    /// `p:excl`: one at a time.
    Exclusive,
    /// The `p:par` a click starts: its children side by side, played forwards only.
    Click,
}

/// What moving on from a step of a sequence does to it (`p:seq@nextAc`, `p:seq@concurrent`), as
/// PowerPoint 16.114 did (`testing/powerpoint-probes/time-dials`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leaving {
    /// `nextAc="seek"`: it takes the step to its end.
    Ends,
    /// `concurrent="1"` alone: the step plays on beside the next one.
    PlaysOn,
    /// Neither: the step stops where it stands.
    Stops,
}

impl Leaving {
    pub(super) fn of(seq: &p::TLTimeNodeSequence) -> Self {
        if seq.next_ac == Some(p::TLNextActionType::Seek) {
            Self::Ends
        } else if seq.concurrent == Some(true) {
            Self::PlaysOn
        } else {
            Self::Stops
        }
    }
}

/// Stops `behaviours` at `at` where they stand, `fill` keeping or removing what they changed.
pub(super) fn stop(behaviours: &mut [Behaviour], at: f64, fill: Fill) {
    let stopped = Arc::new(Timing {
        cut: Some(at),
        fill,
        ..Timing::open(0.0)
    });
    for b in behaviours {
        b.time.put_in(&stopped);
    }
}

/// Puts the after effects `carried` from the step before it at the start of `step`.
fn carry(step: &mut Arc<Step>, carried: Vec<Behaviour>) {
    if !carried.is_empty() {
        Arc::make_mut(step).behaviours.splice(0..0, carried);
    }
}

/// Plays `other` with `step`.
pub(super) fn join(step: &mut Arc<Step>, other: Arc<Step>) {
    if step.plays_nothing() && other.end.is_none_or(|end| end >= 0.0) {
        *step = other;
    } else {
        Arc::make_mut(step).join(&other);
    }
}

/// What a container's children came to.
#[derive(Default)]
pub(super) struct Children {
    /// The end of each child that started, `None` for one that does not end by itself.
    pub(super) ends: Vec<Option<f64>>,
    /// Whether the container stays open for a child something may still start.
    pub(super) open: bool,
}

/// How far the names the nodes of a container give their targets have been read. A container that
/// plays its children in the order they start reads them once in document order first, so a
/// child that has not started still hides the shape it brings in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Names {
    ToRead,
    Reading,
    Read,
}

/// What an effect node tells the behaviours under it.
#[derive(Clone, Default)]
pub(super) struct Context {
    /// The effect's class (`presetClass`), from the nearest node stating one.
    pub(super) class: Option<p::TLTimeNodePresetClassType>,
}

pub(super) struct Reader<'t> {
    pub(super) order: usize,
    /// The behaviour copies the slide's iterates have made so far.
    pub(super) copies: usize,
    /// The after effects of the step being read that start on the next click
    /// (`masterRel="nextClick"`), which that click's step plays from its start.
    pub(super) next_click: Vec<Behaviour>,
    /// The names the effects give their targets.
    pub(super) given: Given,
    /// Of the targets whose first effect the strand being read holds, how many times an effect had
    /// named its target before it.
    pub(super) first_at: BTreeMap<String, usize>,
    /// How many times an effect has named its target.
    named_targets: usize,
    pub(super) unplayed: Vec<Unplayed>,
    /// The containers of the step being read.
    pub(super) read: Vec<spans::Read>,
    /// The containers of the steps read, by `p:cTn@id`.
    pub(super) spans: BTreeMap<i64, Span>,
    /// The texts asked so far, by shape.
    pub(super) texts: BTreeMap<String, Option<ShapeText>>,
    pub(super) text: &'t mut dyn FnMut(&str) -> Option<ShapeText>,
    pub(super) palette: Option<&'t Palette>,

    /// The part being read, from 0: the master, the layout, the slide.
    pub(super) part: usize,
    /// The part's root nodes.
    pub(super) roots: &'t [p::TimeNodeListChoiceChoice],
    /// What the slide knows the part's shapes by; `None` for the slide itself.
    pub(super) names: Option<&'t BTreeMap<String, String>>,
    /// Whose the part is.
    pub(super) level: Level,
    /// The part's media nodes (`p:cTn@id`) and the shape whose media each plays.
    pub(super) media: BTreeMap<i64, String>,
    /// The ids of the time nodes of the part read last.
    pub(super) ids: Option<(usize, BTreeSet<i64>)>,

    /// The strand being read and when it started on the slide's clock.
    pub(super) strand: Strand,
    pub(super) start: Option<f64>,
    /// Nothing that came from this time on the slide's clock on is heard.
    pub(super) until: Option<u32>,
    /// When each thing its nodes wait for came on the slide.
    pub(super) came: BTreeMap<&'t Awaited, Vec<u32>>,
    /// What its nodes wait for.
    pub(super) awaits: BTreeSet<Awaited>,
    /// Whether the strand being read holds a container open for a child that has not started.
    pub(super) open: bool,
    pub(super) names_read: Names,
    /// Whether what is being read has been read before: it starts again with something that came.
    pub(super) again: bool,
    /// The work done again so far, none of it given back; past
    /// [`MAX_AGAIN`](super::again::MAX_AGAIN) nothing starts again.
    pub(super) work: usize,
    /// Whether a node did not start again for it.
    pub(super) cut: bool,
    /// What of it the readings before this one did.
    before: usize,

    /// Where the reading before this one found the slide's nodes, by which a node is timed that
    /// waits for one this reading has not come to.
    pub(super) standing: Standing,
    /// The calls of it that stop the sounds.
    pub(super) stops: Arc<Stops>,
    /// Where this one finds them, by which the strands after a node are timed.
    pub(super) found: Standing,
    /// The nodes that play from the slide's start for as long as it is shown: each part's root
    /// and main sequence.
    pub(super) lasting: BTreeSet<(usize, i64)>,
    /// Whether a node was timed by one its strand had not come to.
    pub(super) missed: bool,
    /// Whether a node is timed by one of another strand.
    pub(super) linked: bool,

    /// Whether nothing has come on the slide: what it is read for before a show runs.
    pub(super) at_rest: bool,
    /// The strands as they were read before.
    pub(super) memo: &'t mut Memo,
    /// The place in reading order of the strand being read; `None` before the first.
    pub(super) nth: Option<usize>,
    /// The names given before it.
    pub(super) state: GivenState,
    /// What its reading took from outside it.
    pub(super) looked: Looked,
    /// Whether something of it was refused for how many copies the slide holds.
    pub(super) refused: bool,
    /// The most copies held at once while it was read.
    pub(super) most_copies: usize,
}

/// What one reading of the slide's parts found, but for the timeline.
pub(super) struct Found {
    pub texts: BTreeMap<String, Option<ShapeText>>,
    pub standing: Standing,
    /// Whether another reading that knows where the nodes stand may time some of them anew.
    pub again: bool,
    /// The work this reading and those before it did again.
    pub work: usize,
}

impl<'t> Reader<'t> {
    /// A reader that has read nothing, asking `text` for the texts of the shapes effects play
    /// word by word or letter by letter and resolving colours in `palette`. `events` came on the
    /// slide, or nothing has for `None`; `before` is what the reading before this one found, and
    /// `memo` what it and those of other positions kept.
    pub(super) fn new(
        text: &'t mut dyn FnMut(&str) -> Option<ShapeText>,
        palette: Option<&'t Palette>,
        events: Option<&'t [Came]>,
        before: Found,
        memo: &'t mut Memo,
    ) -> Self {
        let mut came: BTreeMap<&Awaited, Vec<u32>> = BTreeMap::new();
        for event in events.unwrap_or_default() {
            came.entry(&event.what).or_default().push(event.at);
        }
        Self {
            order: 0,
            copies: 0,
            next_click: Vec::new(),
            given: Given::default(),
            first_at: BTreeMap::new(),
            named_targets: 0,
            unplayed: Vec::new(),
            read: Vec::new(),
            spans: BTreeMap::new(),
            texts: before.texts,
            text,
            palette,
            part: 0,
            roots: &[],
            names: None,
            level: Level::Slide,
            media: BTreeMap::new(),
            ids: None,
            strand: Strand::Slide,
            start: Some(0.0),
            until: None,
            came,
            awaits: BTreeSet::new(),
            open: false,
            names_read: Names::ToRead,
            again: false,
            work: 0,
            cut: false,
            before: before.work,
            stops: memo.stops(Stops::of(&before.standing)),
            standing: before.standing,
            found: Standing::default(),
            lasting: BTreeSet::new(),
            missed: false,
            linked: false,
            at_rest: events.is_none(),
            memo,
            nth: None,
            state: GivenState::default(),
            looked: Looked::default(),
            refused: false,
            most_copies: 0,
        }
    }

    /// Starts reading `part`, the `index`-th of the slide.
    pub(super) fn enter(&mut self, index: usize, part: &Part<'t>) {
        self.part = index;
        self.roots = part.roots();
        self.names = part.names;
        self.level = part.level;
        self.media = BTreeMap::new();
        for root in self.roots {
            for child in ends::container(root).map_or(&[][..], children) {
                if let Some((id, spid)) = media_node(child)
                    && let Some(spid) = self.named(&spid)
                {
                    self.media.insert(id, spid);
                }
            }
        }
    }

    /// Ends the reading: what the next one starts from, and this reader's own findings.
    pub(super) fn found(&mut self) -> Found {
        if self.cut {
            self.unplayed(None, "effects started more often than a slide plays them");
        }
        let standing = std::mem::take(&mut self.found);
        Found {
            texts: std::mem::take(&mut self.texts),
            again: self.missed && standing != self.standing,
            work: self.before.saturating_add(self.work),
            standing,
        }
    }
}

impl Reader<'_> {
    pub(super) fn unplayed(&mut self, target: Option<&str>, what: &'static str) {
        self.unplayed.push(Unplayed {
            target: target.map(str::to_owned),
            what,
        });
    }

    /// Keeps the effect being read as the first on `target` where none was before it.
    pub(super) fn first_effect(&mut self, target: &str, entering: bool) {
        let after = self.named_targets;
        self.named_targets += 1;
        if !self.given.entering.contains(target) {
            self.given.entering.insert(target.to_owned(), entering);
            self.first_at.insert(target.to_owned(), after);
        }
    }

    /// The place of the behaviour just counted in the timing tree.
    pub(super) fn place(&self) -> Place {
        Place {
            strand: self.nth.unwrap_or_default(),
            order: self.order,
        }
    }

    /// Whether nothing but the names the nodes give their targets is being read.
    fn names_only(&self) -> bool {
        self.names_read == Names::Reading
    }

    /// The main sequence of the part being read: a first child that starts with the slide goes
    /// into step 0, every other one is a step after those of the parts read before.
    pub(super) fn main_sequence(
        &mut self,
        seq: &p::TLTimeNodeSequence,
        ctn: &p::TLCommonTimeNodeData,
        course: Option<&Course>,
        out: &mut Timeline,
    ) {
        let leaving = Leaving::of(seq);
        out.leaves_steps |= leaving != Leaving::Ends;
        out.skips_timed |= seq.prev_ac == Some(p::TLPreviousActionType::SkipTimed);
        self.lasting.extend(ctn.id.map(|id| (self.part, id)));
        self.next_click.clear();
        for (index, child) in children(ctn).iter().enumerate() {
            let carried = std::mem::take(&mut self.next_click);
            let auto = index == 0 && starts_with_slide(child, ctn.id);
            let k = if auto { 0 } else { out.steps.len() };
            let run = match course {
                Some(course) => course.steps.get(k).copied(),
                None => (k == 0).then(|| Run::from(0)),
            };
            let after = if auto { None } else { self.follows(child) };
            let mut step = self.strand(child, Strand::Step(k), run, (leaving, after));
            carry(&mut step, carried);
            if auto {
                join(&mut out.steps[0], step);
            } else {
                out.steps.push(step);
            }
        }
        // An after effect waiting for a click after the last one never plays.
        self.next_click.clear();
    }

    /// A trigger sequence of the part being read.
    pub(super) fn trigger_sequence(
        &mut self,
        seq: &p::TLTimeNodeSequence,
        ctn: &p::TLCommonTimeNodeData,
        course: Option<&Course>,
        out: &mut Timeline,
    ) {
        let conds = ctn.st_cond_lst.as_deref().map_or(&[][..], |l| &l.cond[..]);
        let Some(fired) = conds.iter().find_map(|cond| self.event_of(cond)) else {
            if conds
                .iter()
                .any(|cond| never_comes(cond) || delay_of(cond).is_none())
            {
                // It never starts, and the shapes it would bring in stay hidden.
                let awaits = std::mem::take(&mut self.awaits);
                let unplayed = self.unplayed.len();
                let nodes: Vec<&p::TimeNodeListChoiceChoice> = children(ctn).iter().collect();
                self.read_names(&nodes, 0.0, &Context::default());
                self.names_read = Names::ToRead;
                self.awaits = awaits;
                self.unplayed.truncate(unplayed);
                return;
            }
            // A sequence of the layout or the master on a shape the slide does not draw is none
            // of the slide's.
            if self.names.is_none() || !conds.iter().any(names_shape) {
                self.unplayed(
                    None,
                    "a trigger sequence started by something other than an event on a shape",
                );
            }
            return;
        };
        let leaving = Leaving::of(seq);
        out.leaves_steps |= leaving != Leaving::Ends;
        let sequence = out.triggers.len();
        self.next_click.clear();
        let mut clicks: Vec<Arc<Step>> = Vec::new();
        for (c, child) in children(ctn).iter().enumerate() {
            let carried = std::mem::take(&mut self.next_click);
            let run = course.and_then(|course| course.clicks(sequence).get(c).copied());
            let after = if c > 0 { self.follows(child) } else { None };
            let mut click = self.strand(child, Strand::Click(sequence, c), run, (leaving, after));
            carry(&mut click, carried);
            clicks.push(click);
        }
        self.next_click.clear();
        out.triggers.push(Trigger {
            shape: fired.spid,
            event: fired.event,
            restart: ctn.restart.clone(),
            clicks,
        });
    }

    /// How long after the end of the step before it the step `child` starts by itself; `None` for
    /// one that waits for a click. PowerPoint 16.114 started a later step that stated a delay
    /// alone that long after the step before it had ended, in the main and in a trigger
    /// sequence (`testing/powerpoint-probes/time-dials`).
    fn follows(&self, child: &p::TimeNodeListChoiceChoice) -> Option<f64> {
        let conds = ends::time_node(child)?.st_cond_lst.as_deref()?;
        conds
            .cond
            .iter()
            .filter(|cond| cond.evt.is_none() && cond.choice.is_none())
            .filter_map(delay_of)
            .reduce(f64::min)
    }

    /// One child of a sequence, read as a step that started as `run` says (`None` for one that has
    /// not started, or of which nothing is known).
    ///
    /// What a step already moved on from leaves depends on its sequence ([`Leaving`]) and on
    /// whether it had an end when the click came: PowerPoint 16.114 took every effect of one that
    /// had to its end, and played one that had none on through the steps after it, the click
    /// ending the effects that waited for it (`testing/powerpoint-probes/time-dials`).
    fn strand(
        &mut self,
        child: &p::TimeNodeListChoiceChoice,
        strand: Strand,
        run: Option<Run>,
        (leaving, after): (Leaving, Option<f64>),
    ) -> Arc<Step> {
        self.next_strand();
        self.strand = strand;
        self.start = run.and_then(|run| run.start).map(|start| start as f64);
        let mut left = Left {
            after,
            ..Left::default()
        };
        let Some(passed) = run.and_then(|run| run.passed) else {
            let step = self.step(child);
            return self.left(step, left);
        };
        if leaving != Leaving::PlaysOn {
            let copies = self.copies;
            self.until = Some(passed);
            let step = self.step(child);
            self.until = None;
            if leaving == Leaving::Stops
                && let Some(at) = run.and_then(|run| run.since(passed))
            {
                let fill = ends::time_node(child).map_or(Fill::Hold, fill_of);
                left.stopped = Some((at, fill));
            }
            if step.end.is_some() || left.stopped.is_some() {
                return self.left(step, left);
            }
            self.copies = copies;
            self.next_click.clear();
        }
        let step = self.step(child);
        left.runs_on = true;
        self.left(step, left)
    }

    /// `step`, the strand being read, as its sequence leaves it.
    fn left(&mut self, step: Arc<Step>, left: Left) -> Arc<Step> {
        self.memo.left(self.nth.unwrap_or_default(), step, left)
    }

    /// One child of a sequence, read as a step that starts at 0.
    fn step(&mut self, child: &p::TimeNodeListChoiceChoice) -> Arc<Step> {
        self.strand_read(|reader, times, out| {
            let context = Context::default();
            // The step's own start is the click; its content is timed from it.
            let end = if let p::TimeNodeListChoiceChoice::Par(par) = child {
                par.c_tn.as_deref().and_then(|ctn| {
                    reader.container(ctn, (0.0, 0.0), Kind::Click, times, out, &context)
                })
            } else {
                reader
                    .started(child, (0.0, 0.0), times, out, &context)
                    .and_then(|time| time.end)
            };
            reader.open && end.is_none()
        })
    }

    /// The children `nodes` of the root that stand beside the sequences, which play from the
    /// slide's start and wait for as long as it is shown.
    pub(super) fn beside(&mut self, nodes: &[&p::TimeNodeListChoiceChoice]) -> Arc<Step> {
        self.next_strand();
        self.strand = Strand::Slide;
        self.start = Some(0.0);
        self.strand_read(|reader, times, out| {
            let context = Context::default();
            let read = if nodes.iter().any(|node| reader.node_waits(node)) {
                reader.play_out(nodes, (0.0, None), Kind::Parallel, times, out, &context)
            } else {
                reader.in_order(nodes, 0.0, times, out, &context)
            };
            read.open || (reader.open && read.ends.contains(&None))
        })
    }

    /// A time node of a container that starts at `parent`, and when it starts and ends; `None`
    /// for one that has not started.
    pub(super) fn node(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        parent: f64,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Option<NodeTime> {
        let conds = ends::time_node(node).and_then(|ctn| ctn.st_cond_lst.as_deref());
        let begin = self
            .asks(conds, parent, times)
            .iter()
            .map(|ask| ask.at)
            .reduce(f64::min)
            .or_else(|| self.names_only().then_some(parent))?;
        self.started(node, (parent, begin), times, out, context)
    }

    /// The time node `node`, started at `begin` in a container that starts at `parent`, and when
    /// it starts and ends; `None` for one its container does not count, and for one that starts
    /// again when the reading has done all it does again.
    pub(super) fn started(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        (parent, begin): (f64, f64),
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Option<NodeTime> {
        use p::TimeNodeListChoiceChoice as N;
        if !self.may_start(node) {
            return None;
        }
        let kind = match node {
            N::Par(_) => Kind::Parallel,
            N::Seq(seq) => Kind::Sequence(seq),
            N::Excl(_) => Kind::Exclusive,
            // An effect's sound starts with its node; a media node aimed at a shape states how
            // its media plays (`sound`), and the commands play it.
            N::Audio(audio) => {
                self.effect_sound(audio, parent, times, out);
                return None;
            }
            N::Video(_) => return None,
            _ => return self.behaviour(node, (parent, begin), times, out, context),
        };
        let ctn = ends::container(node)?;
        let end = self.container(ctn, (parent, begin), kind, times, out, context);
        Some(NodeTime { begin, end })
    }

    /// The time `ctn` states for a node that starts at `begin` in a container that starts at
    /// `parent`. `target` is the shape the node changes.
    pub(super) fn timing(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        (parent, begin): (f64, f64),
        times: &NodeTimes,
        target: Option<&str>,
    ) -> Timing {
        let cut = self.end_by(ctn, (parent, begin), times);
        let filter = ctn.tm_filter.as_deref().and_then(|text| {
            let filter = TimeFilter::parse(text);
            if filter.is_none() {
                self.unplayed(target, "a time filter (tmFilter) that does not read");
            }
            filter
        });
        let (repeat, repeat_dur) = repeats_of(ctn);
        Timing {
            begin,
            simple: simple_ms(ctn.dur.as_ref()),
            repeat,
            repeat_dur,
            reverse: (ctn.auto_rev == Some(true)).then_some(Reverse::Back),
            accel: ctn.accel.map_or(0.0, |a| a.0 as f64 / 100_000.0),
            decel: ctn.decel.map_or(0.0, |d| d.0 as f64 / 100_000.0),
            speed: ctn.spd.map_or(1.0, |s| s.0 as f64 / 100_000.0),
            fill: fill_of(ctn),
            cut,
            filter,
            bounce: None,
            skip: None,
        }
    }

    /// A container starting at `begin`, its own container at `parent`: its children are read
    /// into `out`, and its end is returned.
    ///
    /// A container that states no more than its start hands its children its own container's
    /// time. One that repeats, reverses, changes the pace, ends at a time of its own or takes its
    /// children's values with it, or whose end takes a child's, has a clock of its own, which its
    /// children read.
    fn container(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        (parent, begin): (f64, f64),
        kind: Kind,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Option<f64> {
        let mut context = context.clone();
        if let Some(class) = &ctn.preset_class {
            context.class = Some(class.clone());
        }
        let mut timing = self.timing(ctn, (parent, begin), times, None);
        if matches!(kind, Kind::Click) {
            timing.reverse = timing.reverse.map(|_| Reverse::Blank);
        } else if stays_with_parent(ctn) {
            timing.fill = Fill::WithParent;
        }
        let own_clock = !timing.only_starts()
            || ctn.end_sync.is_some()
            || children(ctn)
                .iter()
                .any(|child| ends::container(child).is_some_and(stays_with_parent));
        let named_before = self.named_targets;
        let first = out.len();
        let start = if own_clock {
            times.enter(begin);
            0.0
        } else {
            begin
        };
        let read = self.children(ctn, start, kind, times, out, &context);
        if read.open {
            self.open = true;
        }
        let ends = read.ends;
        // One play lasts until the last child ends.
        let last = ends
            .iter()
            .try_fold(start, |last, end| end.map(|e| last.max(e)))
            .filter(|_| !read.open);
        let mut play = last.map(|last| last - start);
        // A container of no length of its own plays as long as its p:endSync says, else as its
        // children last.
        if let Some(sync) = ctn.end_sync.as_deref()
            && timing.simple.is_none()
        {
            let (end, unread) = ends::synced(sync, &ends, times);
            if let Some(what) = unread {
                self.unplayed(None, what);
            }
            play = end.or(play);
        }
        let turns = match ctn.iterate.as_deref() {
            Some(iterate) => self.iterate(iterate, play, &mut timing, out, first, named_before),
            None => Turns::once(play),
        };
        play = turns.play;
        timing.simple = timing.simple.or(play);
        self.keep(ctn, &timing, turns, own_clock);
        let end = if own_clock {
            times.leave(&timing);
            let end = timing.end();
            let timing = Arc::new(timing);
            for b in &mut out[first..] {
                b.time.put_in(&timing);
            }
            end
        } else {
            play.map(|play| begin + play)
        };
        times.note(ctn.id, NodeTime { begin, end });
        if let Some(after) = ctn.sub_tn_lst.as_deref() {
            for node in &after.choice {
                self.after_effect(node, begin, times, out, &context);
            }
        }
        end
    }

    /// The children of the container `ctn`, which starts at `start` in the time they are read
    /// in, read into `out`.
    fn children(
        &mut self,
        ctn: &p::TLCommonTimeNodeData,
        start: f64,
        kind: Kind,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Children {
        let nodes: Vec<&p::TimeNodeListChoiceChoice> = children(ctn).iter().collect();
        if self.names_only() {
            return self.in_order(&nodes, start, times, out, context);
        }
        if let Kind::Sequence(seq) = kind {
            return self.play_through(seq, &nodes, start, times, out, context);
        }
        let plays_out =
            matches!(kind, Kind::Exclusive) || nodes.iter().any(|node| self.node_waits(node));
        if !plays_out {
            return self.in_order(&nodes, start, times, out, context);
        }
        // A container that states its length waits for its children until it is over.
        let lasts = match &ctn.dur {
            Some(p::TLTime::Integer(ms)) => start + *ms as f64,
            Some(p::TLTime::TLTimeIndefinite(_)) => f64::INFINITY,
            Some(p::TLTime::Unknown(_)) | None => f64::NEG_INFINITY,
        };
        self.play_out(&nodes, (start, Some(lasts)), kind, times, out, context)
    }

    /// The nodes of a container that starts at `start` read in document order, each started when
    /// its conditions say.
    fn in_order(
        &mut self,
        nodes: &[&p::TimeNodeListChoiceChoice],
        start: f64,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Children {
        let mut read = Children::default();
        for node in nodes {
            if let Some(time) = self.node(node, start, times, out, context) {
                read.ends.push(time.end.filter(|e| e.is_finite()));
            }
        }
        read
    }

    /// The nodes of a container played out in the order they start, for one some of whose
    /// children wait for something to come, or which plays one at a time (`p:excl`). The
    /// container starts at `start` and stays open until `lasts` whatever plays in it, for good
    /// where that is `None`.
    ///
    /// PowerPoint 16.114 (`testing/powerpoint-probes/time-dials`): a container that states no
    /// length ends with the last child that plays, and what comes after that starts nothing in
    /// it; one in which nothing has played yet stays open. A child something starts while it
    /// plays starts anew, but for `restart="whenNotActive"`, and one of `restart="never"` plays
    /// once. In a `p:excl` the start of a child stops the one that plays where it stands, and it
    /// does not go on when the later one ends; of two that start together the later one plays.
    fn play_out(
        &mut self,
        nodes: &[&p::TimeNodeListChoiceChoice],
        (start, lasts): (f64, Option<f64>),
        kind: Kind,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) -> Children {
        let names_before = self.names_read;
        if names_before == Names::ToRead {
            self.read_names(nodes, start, context);
            self.names_read = Names::Read;
        }
        let mut asks = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            let conds = ends::time_node(node).and_then(|ctn| ctn.st_cond_lst.as_deref());
            asks.extend(
                self.asks(conds, start, times)
                    .into_iter()
                    .map(|ask| (ask, i)),
            );
        }
        asks.sort_by(|(a, i), (b, j)| a.at.total_cmp(&b.at).then(i.cmp(j)));
        let mut plays = Started::among(nodes.len());
        let mut copies = vec![0; nodes.len()];
        let last_timed = asks.iter().rposition(|(ask, _)| ask.timed);
        let mut asked = vec![false; nodes.len()];
        let again = self.again;
        for (k, (ask, i)) in asks.iter().enumerate() {
            let (at, i) = (ask.at, *i);
            let asked_again = std::mem::replace(&mut asked[i], true);
            if (again || asked_again) && self.spent() {
                self.cut = true;
                continue;
            }
            let open = lasts.is_none_or(|until| ask.came < until)
                || plays.is_empty()
                || plays.any_plays_at(ask.came)
                || last_timed.is_some_and(|last| k <= last);
            if !open {
                continue;
            }
            let restart = ends::time_node(nodes[i]).and_then(|ctn| ctn.restart.as_ref());
            if let Some(play) = plays.of(i) {
                match restart {
                    Some(p::TLTimeNodeRestartType::Never) => continue,
                    Some(p::TLTimeNodeRestartType::WhenNotActive) if play.plays_at(at) => continue,
                    _ => {}
                }
            }
            // What a child started again changed before is gone, and its copies with it.
            let held = std::mem::take(&mut copies[i]);
            self.copies -= held;
            let copied = self.copies;
            let mut behaviours = Vec::new();
            self.again = again || asked_again;
            let started = self.started(nodes[i], (start, at), times, &mut behaviours, context);
            self.again = again;
            if plays.of(i).is_some() && self.spent() {
                self.cut = true;
                // The new start was cut short: the child goes on from the last one read whole.
                self.copies = copied + held;
                copies[i] = held;
                continue;
            }
            copies[i] = self.copies - copied;
            let Some(time) = started else {
                // An effect's sound, which its container does not wait for.
                out.append(&mut behaviours);
                continue;
            };
            if matches!(kind, Kind::Exclusive) {
                plays.stop_before(i, at);
            }
            let fill = ends::time_node(nodes[i]).map_or(Fill::Hold, fill_of);
            plays.start(
                i,
                Play {
                    time,
                    fill,
                    behaviours,
                },
            );
        }
        self.names_read = names_before;
        let waiting = nodes
            .iter()
            .enumerate()
            .any(|(i, node)| plays.of(i).is_none() && self.node_waits(node));
        let none = plays.is_empty();
        let mut ends = Vec::new();
        for play in plays.in_order() {
            ends.push(play.time.end.filter(|e| e.is_finite()));
            out.extend(play.behaviours);
        }
        let stays = lasts.is_none_or(|until| until == f64::INFINITY)
            && nodes.iter().any(|node| self.node_waits(node));
        Children {
            open: stays || (none && waiting),
            ends,
        }
    }

    /// Reads the nodes of a container that starts at `start` once in document order for the names
    /// they give their targets, and leaves everything else as it was.
    pub(super) fn read_names(
        &mut self,
        nodes: &[&p::TimeNodeListChoiceChoice],
        start: f64,
        context: &Context,
    ) {
        self.names_read = Names::Reading;
        let before = (self.order, self.copies, self.next_click.len(), self.missed);
        let kept = self.read.len();
        let mut times = NodeTimes::default();
        let mut named = Vec::new();
        for node in nodes {
            self.node(node, start, &mut times, &mut named, context);
        }
        let (order, copies, next_click, missed) = before;
        (self.order, self.copies, self.missed) = (order, copies, missed);
        self.next_click.truncate(next_click);
        self.read.truncate(kept);
    }

    /// A node of an effect's `p:subTnLst` (its sound, or an after effect: hide after the effect,
    /// hide or dim on the next click), the effect beginning at `begin`. One timed from the effect
    /// (`masterRel="sameClick"`, PowerPoint's for 「애니메이션 후 숨기기」, starting when the
    /// effect ends) plays in the effect's step; one waiting for the next click
    /// (`masterRel="nextClick"`) plays from the start of the step that click starts. PowerPoint
    /// 16.114 played no after effect of another `masterRel` (`lastClick`) or of none
    /// (`testing/powerpoint-probes/time-dials`).
    fn after_effect(
        &mut self,
        node: &p::TimeNodeListChoiceChoice,
        begin: f64,
        times: &mut NodeTimes,
        out: &mut Vec<Behaviour>,
        context: &Context,
    ) {
        match (node, ends::master_rel(node)) {
            (_, Some(p::TLTimeNodeMasterRelation::NextClick)) => {
                let mut later = Vec::new();
                self.node(node, 0.0, &mut NodeTimes::default(), &mut later, context);
                self.next_click.extend(later);
            }
            (p::TimeNodeListChoiceChoice::Audio(_), _)
            | (_, Some(p::TLTimeNodeMasterRelation::SameClick)) => {
                self.node(node, begin, times, out, context);
            }
            _ => {}
        }
    }
}

/// The shape a media node draws only while it plays (`showWhenStopped="0"`, ECMA-376 Part 1,
/// 19.5.7).
pub(super) fn hidden_when_stopped(node: &p::TimeNodeListChoiceChoice) -> Option<String> {
    let media = match node {
        p::TimeNodeListChoiceChoice::Audio(a) => a.c_media_node.as_deref()?,
        p::TimeNodeListChoiceChoice::Video(v) => v.c_media_node.as_deref()?,
        _ => return None,
    };
    if media.show_when_stopped != Some(false) {
        return None;
    }
    match media.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

/// Whether the condition waits for an event on a shape or on a bookmark of its media.
fn names_shape(cond: &p::TLTimeCondition) -> bool {
    use p::TLTimeTargetElementChoiceChoice as T;
    match &cond.choice {
        Some(p::TLTimeConditionChoiceChoice::TgtEl(target)) => {
            matches!(target.choice, Some(T::SpTgt(_) | T::BmkTgt(_)))
        }
        _ => false,
    }
}

/// The time node id and the shape of a media node aimed at one.
fn media_node(node: &p::TimeNodeListChoiceChoice) -> Option<(i64, String)> {
    let media = match node {
        p::TimeNodeListChoiceChoice::Audio(a) => a.c_media_node.as_deref()?,
        p::TimeNodeListChoiceChoice::Video(v) => v.c_media_node.as_deref()?,
        _ => return None,
    };
    let p::TLTimeTargetElementChoiceChoice::SpTgt(sp) = media.tgt_el.as_deref()?.choice.as_ref()?
    else {
        return None;
    };
    Some((media.c_tn.as_deref()?.id?, sp.spid.clone()?))
}
