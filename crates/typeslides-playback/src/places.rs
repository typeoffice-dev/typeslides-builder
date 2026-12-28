//! Where the drawing at rest stands at a position of the show: which of its groups are not shown
//! and where the others were moved. A viewer tests its pointer against the drawing at rest (its
//! boxes and its links), so it takes the pointer back to that drawing through here.

use std::collections::BTreeMap;

use typecore_draw::{Affine, Point};

use crate::SlideTimeline;
use crate::apply::placed;
use crate::state::At;
use crate::targets::DrawnParts;

/// The groups of a slide's drawing that a position hides or moves, by key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    /// The way back from a group's place to where it is drawn at rest; `None` for one not shown,
    /// which holds no point.
    groups: BTreeMap<String, Option<Affine>>,
}

impl Places {
    /// The point `(x, y)` of the space the group `key` is drawn in, taken back to the space it is
    /// drawn in at rest; `None` when it is not shown, or is shown without an area. A point of the
    /// slide goes back through each group something is drawn in, the outermost first.
    #[must_use]
    pub fn back(&self, key: &str, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        match self.groups.get(key) {
            Some(back) => {
                let at = (*back)?.apply(Point::new(x, y));
                Some((at.x, at.y))
            }
            None => Some((x, y)),
        }
    }

    /// The way back from the point `at` of the slide to one element after another.
    #[must_use]
    pub fn way_from(&self, at: (f64, f64)) -> WayBack<'_, '_> {
        WayBack {
            places: self,
            at,
            last: "",
            groups: Vec::new(),
        }
    }
}

/// A point of the slide taken back to where one element after another is drawn at rest. The groups
/// an element is drawn in are named by the start of its key, up to each `.`; for elements in the
/// order of their keys each group is gone through once, however many elements stand in it.
#[derive(Clone, Debug)]
pub struct WayBack<'p, 'k> {
    places: &'p Places,
    at: (f64, f64),
    /// The element asked last.
    last: &'k str,
    /// The groups it is drawn in and itself: where the key of each ends in its own, and the point
    /// behind it.
    groups: Vec<(usize, Option<(f64, f64)>)>,
}

impl<'k> WayBack<'_, 'k> {
    /// The point where the element `key` is drawn at rest; `None` when it is not shown.
    pub fn to(&mut self, key: &'k str) -> Option<(f64, f64)> {
        let pairs = self.last.bytes().zip(key.bytes());
        let same = pairs.take_while(|(a, b)| a == b).count();
        let ends = |end: usize| matches!(key.as_bytes().get(end), None | Some(b'.'));
        while let Some((end, _)) = self.groups.last()
            && !(*end <= same && ends(*end))
        {
            self.groups.pop();
        }
        self.last = key;
        let (mut from, mut at) = match self.groups.last() {
            Some((end, at)) => (*end + 1, *at),
            None => (0, Some(self.at)),
        };
        while from <= key.len() {
            let end = key[from..].find('.').map_or(key.len(), |i| from + i);
            at = at.and_then(|at| self.places.back(&key[..end], at));
            self.groups.push((end, at));
            from = end + 1;
        }
        at
    }
}

impl SlideTimeline {
    /// Where the slide's drawing at rest, whose paragraphs and chart parts are `parts`, stands at
    /// `at`. A group no effect touches is where it rests and is not listed. What a filter covers
    /// (`p:animEffect`) and an opacity are no part of it: a shape on its way in stands where it
    /// comes to rest.
    #[must_use]
    pub fn places(&self, parts: DrawnParts<'_>, at: &At) -> Places {
        let timeline = self.timing.at(at.course.as_ref());
        let (targets, missing) = self.targets_in(&timeline, parts);
        let state = self.state_over(&timeline, &targets, missing, at);
        let mut places = Places::default();
        for (id, shape) in &state.shapes {
            let Some(target) = targets.get(id) else {
                continue;
            };
            let back = match shape.visible {
                true => placed(shape, target.rest).inverse(),
                false => None,
            };
            for key in [&target.key].into_iter().chain(&target.parts) {
                places.groups.insert(key.clone(), back);
            }
        }
        places
    }
}

#[cfg(test)]
mod tests {
    use typecore_draw::NodeKey;
    use typeslides_render::paragraph_key;

    use super::*;
    use crate::Frame;
    use crate::paragraph_tests::{rest as drawn, text_box};
    use crate::tests::{deck, effect, fade, rect, show_to, slide_xml, timing};

    fn keys(within: &[&str]) -> Vec<NodeKey> {
        within
            .iter()
            .map(|k| NodeKey::new(*k).expect("a key"))
            .collect()
    }

    /// The point of the drawing at rest that stands at `at` of the slide for what is drawn in the
    /// groups `within`, the outermost first.
    fn at_rest(places: &Places, within: &[NodeKey], at: (f64, f64)) -> Option<(f64, f64)> {
        within
            .iter()
            .try_fold(at, |at, key| places.back(key.as_str(), at))
    }

    fn close(found: Option<(f64, f64)>, (x, y): (f64, f64)) -> bool {
        found.is_some_and(|(a, b)| (a - x).abs() < 1e-6 && (b - y).abs() < 1e-6)
    }

    fn places(timeline: &SlideTimeline, rest: &Frame, at: &At) -> Places {
        timeline.places(rest.parts(), at)
    }

    #[test]
    fn a_shape_not_shown_holds_no_point_and_a_moved_one_holds_the_points_it_moved_to() {
        let path = r#"<p:animMotion origin="layout" path="M 0 0 L 0.25 0 E" pathEditMode="relative"><p:cBhvr><p:cTn id="21" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="3"/></p:tgtEl><p:attrNameLst><p:attrName>ppt_x</p:attrName><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>"#;
        let boxes = [
            rect(2, (0, 0, 90, 90), "FF0000"),
            rect(3, (0, 180, 90, 90), "00FF00"),
        ];
        let clicks = [
            vec![fade(10, 2, 1000)],
            vec![effect(20, 0, "path", "clickEffect", path)],
        ];
        let d = deck(&[slide_xml(&boxes.concat(), "FFFFFF", "", &timing(&clicks))]);
        let timeline = SlideTimeline::read(&d, 0).expect("the slide's timeline");
        let rest = crate::tests::rest(&d, 0);
        let key = |spid: &str| timeline.targets()[spid].key.clone();
        let (faded, moved) = (key("2"), key("3"));
        let at = |step, t, of: &str, point| {
            at_rest(
                &places(&timeline, &rest, &At::step(step, t)),
                &keys(&[of]),
                point,
            )
        };

        assert_eq!(at(0, 0, &faded, (50.0, 50.0)), None, "not on the slide yet");
        assert_eq!(at(1, 500, &faded, (50.0, 50.0)), Some((50.0, 50.0)));
        assert!(close(at(1, 500, &moved, (50.0, 300.0)), (50.0, 300.0)));
        // A quarter of the slide's 1280 px to the right.
        assert!(close(at(2, 1000, &moved, (370.0, 300.0)), (50.0, 300.0)));
        assert!(close(at(2, 500, &moved, (210.0, 300.0)), (50.0, 300.0)));
        assert_eq!(
            at_rest(
                &places(&timeline, &rest, &At::step(0, 0)),
                &keys(&["another"]),
                (1.0, 2.0)
            ),
            Some((1.0, 2.0)),
            "a group no effect touches stands where it is drawn"
        );
    }

    #[test]
    fn a_paragraph_not_shown_holds_no_point_while_its_shape_does() {
        let second = r#"<p:tgtEl><p:spTgt spid="2"><p:txEl><p:pRg st="1" end="1"/></p:txEl></p:spTgt></p:tgtEl>"#;
        let build = effect(10, 1, "entr", "clickEffect", &show_to(11, second));
        let d = deck(&[slide_xml(
            &text_box(2, &["one", "two"]),
            "000000",
            "",
            &timing(&[vec![build]]),
        )]);
        let timeline = SlideTimeline::read(&d, 0).expect("the slide's timeline");
        let rest = drawn(&d, 0, true);
        let shape = timeline.targets()["2"].key.clone();
        let paragraph = |i| paragraph_key(&shape, i);
        let at = |step, i| {
            let places = places(&timeline, &rest, &At::step(step, 0));
            at_rest(&places, &keys(&[&shape, &paragraph(i)]), (10.0, 10.0))
        };
        assert_eq!(at(0, 0), Some((10.0, 10.0)));
        assert_eq!(at(0, 1), None);
        assert_eq!(at(1, 1), Some((10.0, 10.0)));
    }

    #[test]
    fn the_way_back_to_elements_goes_through_the_groups_they_share_once() {
        let mut places = Places::default();
        for (key, x) in [("s/1", 1.0), ("s/1.0", 10.0), ("s/10", 100.0)] {
            let back = Some(Affine::translate(x, 0.0));
            places.groups.insert(key.to_owned(), back);
        }
        places.groups.insert("s/2".to_owned(), None);
        let mut way = places.way_from((0.0, 0.0));
        for (key, x) in [
            ("s/0", Some(0.0)),
            ("s/1.0", Some(11.0)),
            ("s/1.0.4", Some(11.0)),
            ("s/1.1", Some(1.0)),
            ("s/1", Some(1.0)),
            ("s/10", Some(100.0)),
            ("s/2.0", None),
            ("s/2", None),
            ("s/3", Some(0.0)),
        ] {
            assert_eq!(way.to(key), x.map(|x| (x, 0.0)), "{key}");
            assert_eq!(
                places.way_from((0.0, 0.0)).to(key),
                x.map(|x| (x, 0.0)),
                "{key}"
            );
        }
    }
}
