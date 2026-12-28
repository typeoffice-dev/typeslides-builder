//! A recording's strokes (`docs/design/playback.md` 「녹음한 잉크」): the content parts of a
//! slide's shape tree related to an ink action file (`iact:actions`), each `add` action of the
//! file one stroke with the time it was started at, from the start of the slide's timeline after
//! its transition, and the time each of its points was drawn at. A show that plays the recorded
//! times draws each stroke along them.
//!
//! Bound: the content parts of one slide's own shape tree, their files read once within the
//! points a slide's drawing reads ([`InkBudget`]). A position draws again only the
//! strokes under way: a finished one is a copy of its drawing, and the finished ones stand in a
//! group of their own under the ones under way, so that a canvas drawing the list in layers
//! rasterises them again only when another has joined them.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_draw::{DisplayList, DrawError, Group, Item, NodeKey, Opacity};
use typecore_model::ink::{MAX_INKML_BYTES, TimedTrace};
use typecore_model::relationship::RelTarget;
use typecore_ooxml::attribute_value;
use typeslides_model::deck::{Deck, INK_ACTION_RELATIONSHIP};
use typeslides_model::schema::p;
use typeslides_render::{InkBudget, PartStrokes};

/// What the key of the group that draws a part's strokes from the one under way on ends in, under
/// the part's own.
const UNDER_WAY: &str = "under-way";

/// The ink action files' text one slide reads for the times of its strokes, whatever number of parts name
/// however large a file: the points a slide draws take about 10 MB. A part past it stands whole from the
/// slide's start.
const MOST_READ: usize = 16 * 1024 * 1024;

/// The recorded strokes of one slide, drawn at any time of its recording.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RecordedInk {
    parts: Vec<RecordedPart>,
}

/// One content part of recorded strokes.
#[derive(Clone, Debug, PartialEq)]
struct RecordedPart {
    /// The key of the group that draws the part ([`crate::targets`]).
    key: String,
    ink: PartStrokes,
    /// Each stroke the part draws, in the file's order.
    strokes: Vec<RecordedStroke>,
}

/// One recorded stroke: when it is drawn, and its drawing once it is finished.
#[derive(Clone, Debug, PartialEq)]
struct RecordedStroke {
    times: StrokeTimes,
    /// How many points the stroke has.
    points: usize,
    /// The whole stroke; `None` for one a pen with no size draws.
    whole: Option<Item>,
}

/// When a stroke is drawn, in ms from the start of the slide's timeline.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StrokeTimes {
    start: u32,
    /// The ms from the start each point is drawn at, none before the one before it; empty for a
    /// stroke whose file states no times for its points, drawn whole at its start.
    points: Vec<u32>,
}

impl StrokeTimes {
    /// How many of the stroke's `count` points are drawn at `shown`.
    fn drawn(&self, shown: u32, count: usize) -> usize {
        match shown.checked_sub(self.start) {
            None => 0,
            Some(_) if self.points.is_empty() => count,
            Some(into) => self.points.partition_point(|at| *at <= into),
        }
    }

    /// The next time after `shown` at which more of the stroke is drawn.
    fn next(&self, shown: u32) -> Option<u32> {
        let Some(into) = shown.checked_sub(self.start) else {
            return Some(self.start);
        };
        let next = self.points.partition_point(|at| *at <= into);
        self.points
            .get(next)
            .map(|at| self.start.saturating_add(*at))
            .filter(|at| *at > shown)
    }
}

impl RecordedInk {
    /// The recorded strokes of the slide at `index` of `deck`; none for a slide that holds no
    /// content part related to an ink action file, or whose files cannot be read.
    pub(crate) fn of(deck: &Deck, index: usize) -> Self {
        let Some(slide) = deck.slides.get(index) else {
            return Self::default();
        };
        let Some(tree) = slide
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        else {
            return Self::default();
        };
        let mut files: BTreeMap<&str, &str> = BTreeMap::new();
        for rel in &slide.rels {
            if rel.kind == INK_ACTION_RELATIONSHIP
                && let RelTarget::Asset(path) = &rel.target
            {
                files.entry(&rel.id).or_insert(path);
            }
        }
        let mut budget = InkBudget::FULL;
        let mut left = MOST_READ;
        let mut parts = Vec::new();
        for (place, child) in tree.choice.iter().enumerate() {
            let p::GroupShapeChoiceChoice::ContentPart(part) = child else {
                continue;
            };
            let Some(path) = part.r_id.as_deref().and_then(|id| files.get(id)) else {
                continue;
            };
            let Ok(bytes) = deck.assets.load(path) else {
                continue;
            };
            let Some(rest) = left.checked_sub(bytes.len()) else {
                break;
            };
            left = rest;
            let read = budget.read_timed(&bytes);
            parts.extend(RecordedPart::of(
                format!("{}/{place}", slide.key),
                part,
                &bytes,
                read,
                &mut budget,
            ));
        }
        Self { parts }
    }

    /// The keys of the groups that draw the slide's recorded strokes.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|part| part.key.as_str())
    }

    /// The next time after `shown` at which more of a stroke is drawn; `None` once every stroke
    /// is drawn whole.
    pub(crate) fn next(&self, shown: u32) -> Option<u32> {
        self.parts
            .iter()
            .flat_map(|part| &part.strokes)
            .filter_map(|stroke| stroke.times.next(shown))
            .min()
    }

    /// Draws the strokes in `list`, a drawing of the slide, as they stand `shown` ms into its
    /// timeline: one not started is left out and one under way is drawn up to the last of its
    /// points drawn by then. A part all of whose strokes are drawn whole stays as it is.
    pub(crate) fn draw(&self, list: &mut DisplayList, shown: u32) -> Result<(), DrawError> {
        let mut growing: BTreeMap<&str, &RecordedPart> = BTreeMap::new();
        for part in &self.parts {
            if part.strokes.iter().any(|s| s.times.next(shown).is_some()) {
                growing.entry(&part.key).or_insert(part);
            }
        }
        if growing.is_empty() {
            return Ok(());
        }
        redraw(&mut list.items, &mut growing, true, shown)
    }
}

/// Draws the parts `growing` in their groups of `items`, which a position may have wrapped in groups
/// with no key, and takes them out of it. A growing stroke stands over the group of its part in a group
/// of its own where the part is one of the slide's own items (`top`).
fn redraw(
    items: &mut Vec<Item>,
    growing: &mut BTreeMap<&str, &RecordedPart>,
    top: bool,
    shown: u32,
) -> Result<(), DrawError> {
    let mut out = Vec::with_capacity(items.len());
    for mut item in std::mem::take(items) {
        let mut over = None;
        if let Item::Group(group) = &mut item {
            let part = match &group.key {
                Some(key) => growing.remove(key.as_str()),
                None => {
                    redraw(&mut group.items, growing, false, shown)?;
                    None
                }
            };
            if let Some(part) = part {
                over = part.redraw(group, top, shown)?;
            }
        }
        out.push(item);
        out.extend(over.map(Item::Group));
    }
    *items = out;
    Ok(())
}

impl RecordedPart {
    /// The content part `part`, drawn by the group `key`, whose ink action file `bytes` holds the
    /// strokes `read`, their fitted curves drawn within what `budget` has left and taken off it;
    /// `None` for a file that is no ink action file and for a part that draws nothing, or whose
    /// strokes cannot be drawn, which the slide's own drawing reports.
    fn of(
        key: String,
        part: &p::ContentPart,
        bytes: &[u8],
        read: Vec<(usize, TimedTrace)>,
        budget: &mut InkBudget,
    ) -> Option<Self> {
        let actions = actions(bytes)?;
        let mut times = Vec::with_capacity(read.len());
        let mut traces = Vec::with_capacity(read.len());
        // The strokes and the actions that hold them come in the file's order.
        let mut from = 0;
        for (start, stroke) in read {
            while actions.get(from).is_some_and(|a| a.range.end <= start) {
                from += 1;
            }
            // A stroke no `add` action times stands from the slide's start.
            let at = actions
                .get(from)
                .filter(|a| a.range.contains(&start))
                .and_then(|a| a.at);
            times.push(match at {
                Some(start) => StrokeTimes {
                    start,
                    points: stroke.times,
                },
                None => StrokeTimes::default(),
            });
            traces.push(stroke.trace);
        }
        let ink = PartStrokes::new(part, traces, budget)?;
        let whole = ink.whole(budget).ok()?;
        let strokes = ink
            .points()
            .zip(times)
            .zip(whole)
            .map(|((points, times), whole)| RecordedStroke {
                times,
                points,
                whole,
            })
            .collect();
        Some(Self { key, ink, strokes })
    }

    /// Draws the part in its `group`; what stands over it in a group of its own, where `apart` allows it.
    fn redraw(
        &self,
        group: &mut Group,
        apart: bool,
        shown: u32,
    ) -> Result<Option<Group>, DrawError> {
        let (mut finished, over) = self.items(shown)?;
        group.items = Vec::new();
        if apart && !finished.is_empty() && !over.is_empty() && draws_apart(group) {
            let mut top = group.clone();
            top.key = Some(NodeKey::new(format!("{}/{UNDER_WAY}", self.key))?);
            top.items = over;
            group.items = finished;
            return Ok(Some(top));
        }
        finished.extend(over);
        group.items = finished;
        Ok(None)
    }

    /// What the part draws `shown` ms into the slide's timeline: the strokes finished before the
    /// first one that is not, and what is drawn over them.
    fn items(&self, shown: u32) -> Result<(Vec<Item>, Vec<Item>), DrawError> {
        let (mut finished, mut over) = (Vec::new(), Vec::new());
        let mut all = true;
        for (index, stroke) in self.strokes.iter().enumerate() {
            let drawn = stroke.times.drawn(shown, stroke.points);
            all &= drawn >= stroke.points;
            if all {
                finished.extend(stroke.whole.clone());
            } else if drawn >= stroke.points {
                over.extend(stroke.whole.clone());
            } else if drawn > 0 {
                over.extend(self.ink.drawn(index, drawn)?);
            }
        }
        Ok((finished, over))
    }
}

/// Whether two groups like `group` draw what one of them holding the items of both draws: it does
/// nothing to its items as one picture.
fn draws_apart(group: &Group) -> bool {
    group.opacity == Opacity::OPAQUE
        && group.clip.is_none()
        && group.mask.is_none()
        && group.filter.is_none()
}

/// One `iact:action` of an ink action file: where it stands in the file's bytes, and the ms its
/// stroke starts at for an `add` action with a time.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Action {
    range: Range<usize>,
    at: Option<u32>,
}

/// The actions of the ink action file `bytes`, in the file's order; `None` for a file that is
/// not one, or that cannot be read to its end.
fn actions(bytes: &[u8]) -> Option<Vec<Action>> {
    let mut reader = Reader::from_reader(bytes.get(..bytes.len().min(MAX_INKML_BYTES))?);
    let mut found = Vec::new();
    let mut depth = 0usize;
    let mut open: Option<(usize, Option<u32>)> = None;
    loop {
        let before = usize::try_from(reader.buffer_position()).ok()?;
        let event = reader.read_event().ok()?;
        let after = usize::try_from(reader.buffer_position()).ok()?;
        match event {
            Event::Start(e) => {
                if depth == 0 && e.local_name().as_ref() != "actions" {
                    return None;
                }
                if depth == 1 && e.local_name().as_ref() == "action" {
                    open = Some((before, stroke_time(&e)));
                }
                depth += 1;
            }
            Event::Empty(e) => {
                if depth == 0 {
                    return (e.local_name().as_ref() == "actions").then(Vec::new);
                }
                if depth == 1 && e.local_name().as_ref() == "action" {
                    found.push(Action {
                        range: before..after,
                        at: stroke_time(&e),
                    });
                }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1)?;
                if depth == 1
                    && let Some((start, at)) = open.take()
                {
                    found.push(Action {
                        range: start..after,
                        at,
                    });
                }
                if depth == 0 {
                    return Some(found);
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// The ms the stroke of the action `e` starts at: its `startTime` when it adds a stroke.
fn stroke_time(e: &BytesStart<'_>) -> Option<u32> {
    let attr = |name: &str| {
        e.attributes()
            .flatten()
            .find(|a| a.key.local_name().as_ref() == name && a.key.prefix().is_none())
            .and_then(|a| attribute_value(&a).ok().map(Cow::into_owned))
    };
    if attr("type").as_deref() != Some("add") {
        return None;
    }
    let at = attr("startTime")?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|t| t.is_finite() && *t >= 0.0)?;
    // Whole ms, within a slide's timeline.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(at.min(f64::from(u32::MAX)) as u32)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::time::Instant;

    use typecore_model::ink::read_timed_inkml;
    use typecore_model::relationship::Relationship;
    use typecore_model::schema::a;
    use typecore_ooxml::Emu;
    use typeslides_model::deck::Slide;
    use typeslides_render::SLIDE_INK_POINTS;

    use super::*;
    use crate::growth_tests::grows_with_its_size;
    use crate::tests::{deck, slide_xml};

    const FILE: &[u8] = br#"<?xml version="1.0"?><iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"/><iact:action type="add" startTime="4200"><iact:actionData><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML">0 0, 1000 1000</inkml:trace></iact:actionData></iact:action><iact:action type="add" startTime="2643"><iact:actionData><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML">2000 0, 3000 500</inkml:trace></iact:actionData></iact:action><iact:action type="remove" startTime="10"/></iact:actions>"#;

    #[test]
    fn each_add_action_is_a_stroke_with_its_own_time() {
        let found = actions(FILE).unwrap();
        assert_eq!(
            found.iter().map(|a| a.at).collect::<Vec<_>>(),
            vec![Some(4200), Some(2643), None]
        );
        let text = std::str::from_utf8(FILE).unwrap();
        assert!(
            text[found[1].range.clone()]
                .starts_with(r#"<iact:action type="add" startTime="2643">"#)
        );
        assert!(text[found[1].range.clone()].ends_with("</iact:action>"));
        assert_eq!(
            &text[found[2].range.clone()],
            r#"<iact:action type="remove" startTime="10"/>"#
        );
        assert_eq!(actions(b"<ink/>"), None);
        assert_eq!(
            actions(br#"<iact:actions xmlns:iact="x"></iact:actions>"#),
            Some(Vec::new())
        );
    }

    #[test]
    fn a_stroke_grows_point_by_point_along_its_times() {
        let stroke = StrokeTimes {
            start: 1000,
            points: vec![0, 4, 8, 40],
        };
        let drawn = [0, 999, 1000, 1003, 1004, 1039, 1040, 9000].map(|t| stroke.drawn(t, 4));
        assert_eq!(drawn, [0, 0, 1, 1, 2, 3, 4, 4]);
        let next = [0, 999, 1000, 1004, 1008, 1039, 1040, 9000].map(|t| stroke.next(t));
        assert_eq!(
            next,
            [
                Some(1000),
                Some(1000),
                Some(1004),
                Some(1008),
                Some(1040),
                Some(1040),
                None,
                None
            ]
        );
        // One whose file times no point is drawn whole at its start.
        let whole = StrokeTimes {
            start: 1000,
            points: Vec::new(),
        };
        assert_eq!([999, 1000].map(|t| whole.drawn(t, 7)), [0, 7]);
        assert_eq!([999, 1000].map(|t| whole.next(t)), [Some(1000), None]);
        // A time past the longest a slide's timeline holds is its last.
        let far = StrokeTimes {
            start: u32::MAX - 1,
            points: vec![0, 90],
        };
        assert_eq!(far.next(u32::MAX - 1), Some(u32::MAX));
        assert_eq!(far.next(u32::MAX), None);
    }

    /// A content part framed 100 by 100 px.
    fn framed() -> p::ContentPart {
        let side = Some(Emu(952_500));
        p::ContentPart {
            xfrm: Some(Box::new(a::Transform2D {
                ext: Some(Box::new(a::PositiveSize2D {
                    cx: side,
                    cy: side,
                    ..Default::default()
                })),
                ..Default::default()
            })),
            ..Default::default()
        }
    }

    /// The part `framed` holding the file `bytes`, read within `points`.
    fn part(bytes: &[u8], points: usize) -> RecordedPart {
        let read = read_timed_inkml(bytes, points);
        let mut budget = InkBudget::FULL;
        RecordedPart::of("s/0".to_owned(), &framed(), bytes, read, &mut budget).expect("a part")
    }

    #[test]
    fn strokes_take_the_time_of_the_action_that_holds_them_whatever_the_file_leaves_out() {
        // The second action's stroke has no point and the last stroke is in no `add` action.
        let file = br#"<iact:actions xmlns:iact="x" xmlns:k="http://www.w3.org/2003/InkML"><iact:action type="add" startTime="100"><k:trace>0 0, 10 0</k:trace></iact:action><iact:action type="add" startTime="200"><k:trace></k:trace></iact:action><iact:action type="add" startTime="300"><k:trace>0 10, 10 10</k:trace><k:trace>5 5</k:trace></iact:action><iact:action type="other"><k:trace>0 0, 10 10</k:trace></iact:action></iact:actions>"#;
        let part = part(file, 100);
        assert_eq!(
            part.strokes
                .iter()
                .map(|s| s.times.start)
                .collect::<Vec<_>>(),
            [100, 300, 300, 0]
        );
        assert_eq!(
            [0, 100, 299, 300].map(|t| {
                let (finished, over) = part.items(t).unwrap();
                finished.len() + over.len()
            }),
            [1, 2, 2, 4]
        );
    }

    /// An ink action file of two strokes, each of three points 10 ms apart: the first started at
    /// 100 ms, the second at 300 ms.
    const TWO: &[u8] = br##"<iact:actions xmlns:iact="x" xmlns:k="http://www.w3.org/2003/InkML"><k:definitions><k:context xml:id="c"><k:inkSource xml:id="s"><k:traceFormat><k:channel name="X" type="integer" units="cm"/><k:channel name="Y" type="integer" units="cm"/><k:channel name="T" type="integer" units="dev"/></k:traceFormat></k:inkSource></k:context></k:definitions><iact:action type="add" startTime="100"><k:trace contextRef="#c">0 0 0, 900 0 10, 900 900 20</k:trace></iact:action><iact:action type="add" startTime="300"><k:trace contextRef="#c">0 900 0, 400 500 10, 0 100 20</k:trace></iact:action></iact:actions>"##;

    /// A group keyed `key` drawing nothing.
    fn group(key: &str) -> Group {
        Group {
            key: Some(NodeKey::new(key).unwrap()),
            ..Group::new(Vec::new())
        }
    }

    /// What `ink` makes of the slide's `items` at `shown`.
    fn drawn(ink: &RecordedInk, items: &[Group], shown: u32) -> Vec<Item> {
        let mut list = DisplayList::new(100.0, 100.0).unwrap();
        list.items = items.iter().cloned().map(Item::Group).collect();
        ink.draw(&mut list, shown).unwrap();
        list.validate().expect("a valid list");
        list.items
    }

    #[test]
    fn the_finished_strokes_stay_as_they_are_while_the_next_one_grows() {
        let ink = RecordedInk {
            parts: vec![part(TWO, 100)],
        };
        let items = [group("s/0"), group("s/1")];
        let one = drawn(&ink, &items, 120);
        assert_eq!(one.len(), 2, "the finished stroke in the part's group");
        let mut before: Option<Item> = None;
        for shown in [300, 310] {
            let two = drawn(&ink, &items, shown);
            assert_eq!(two.len(), 3, "the growing stroke in a group of its own");
            assert_eq!([&two[0], &two[2]], [&one[0], &one[1]], "at {shown}");
            assert_ne!(before.as_ref(), Some(&two[1]), "it grows at {shown}");
            before = Some(two[1].clone());
        }
        // A group that draws its items as one picture keeps every stroke.
        let faded = Group {
            opacity: Opacity::new(0.5).unwrap(),
            ..group("s/0")
        };
        let one = drawn(&ink, &[faded], 310);
        assert!(matches!(&one[..], [Item::Group(g)] if g.items.len() == 2));
    }

    #[test]
    fn many_parts_growing_do_not_each_go_through_all_items_of_the_slide() {
        let shows = [3000, 9000].map(|count| {
            let made = part(TWO, 100);
            let parts = (0..count).map(|k| {
                let mut part = made.clone();
                part.key = format!("s/{k}");
                part
            });
            let groups: Vec<Group> = (0..count).map(|k| group(&format!("s/{k}"))).collect();
            (
                RecordedInk {
                    parts: parts.collect(),
                },
                groups,
            )
        });
        grows_with_its_size(|_| {
            shows.each_ref().map(|(ink, groups)| {
                let mut list = DisplayList::new(100.0, 100.0).unwrap();
                list.items = groups.iter().cloned().map(Item::Group).collect();
                let from = Instant::now();
                ink.draw(&mut list, 310).unwrap();
                let took = from.elapsed();
                assert_eq!(list.items.len(), 2 * groups.len());
                took
            })
        });
    }

    #[test]
    fn parts_that_name_one_large_file_are_read_up_to_what_a_slide_reads() {
        let mut deck = deck(&[slide_xml("", "308080", "", "")]);
        let mut slide = Slide::clone(&deck.slides[0]);
        slide.rels.push(Relationship {
            id: "rIdInk".to_owned(),
            kind: INK_ACTION_RELATIONSHIP,
            target: RelTarget::Asset("ppt/ink/inkAction1.xml".to_owned()),
        });
        let part = p::ContentPart {
            r_id: Some("rIdInk".to_owned()),
            ..framed()
        };
        let tree = slide.slide.c_sld.as_deref_mut().unwrap();
        let tree = tree.sp_tree.as_deref_mut().unwrap();
        let named = p::GroupShapeChoiceChoice::ContentPart(part.into());
        tree.choice = vec![named; 6];
        deck.slides[0] = slide.shared();
        let mut file = TWO.to_vec();
        file.resize(MOST_READ / 5, b' ');
        deck.assets.insert("ppt/ink/inkAction1.xml".into(), file);
        assert_eq!(RecordedInk::of(&deck, 0).parts.len(), 5);
    }

    #[test]
    fn a_file_past_the_points_a_slide_reads_is_read_to_that_bound_alone() {
        let mut file = String::from(
            r#"<iact:actions xmlns:iact="x" xmlns:k="http://www.w3.org/2003/InkML"><iact:action type="add" startTime="1"><k:trace>0 0, 9 9</k:trace></iact:action><iact:action type="add" startTime="2"><k:trace>0 0"#,
        );
        for i in 1..=SLIDE_INK_POINTS {
            write!(file, ", {} {}", i % 5000, i % 3000).unwrap();
        }
        file.push_str(
            r#"</k:trace></iact:action><iact:action type="add" startTime="3"><k:trace>90000 90000, 91000 91000</k:trace></iact:action></iact:actions>"#,
        );
        let part = part(file.as_bytes(), SLIDE_INK_POINTS);
        assert_eq!(
            part.strokes.iter().map(|s| s.points).collect::<Vec<_>>(),
            [2, SLIDE_INK_POINTS - 2],
            "the read ends inside the second stroke"
        );
    }
}
