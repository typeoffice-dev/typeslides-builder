//! Where the drawing at rest stands at a position of the show: which of its groups are not shown
//! and where the others were moved. A viewer tests its pointer against the drawing at rest (its
//! boxes and its links), so it takes the pointer back to that drawing through here.

use std::collections::BTreeMap;

use typecore_draw::{Affine, NodeKey, Point};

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
    /// The point of the drawing at rest that stands at `(x, y)` of the slide for what is drawn in
    /// the groups `within`, the outermost first; `None` when one of them is not shown, or is
    /// shown without an area.
    #[must_use]
    pub fn at_rest(&self, within: &[NodeKey], (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let mut at = Point::new(x, y);
        for key in within {
            match self.groups.get(key.as_str()) {
                Some(Some(back)) => at = back.apply(at),
                Some(None) => return None,
                None => {}
            }
        }
        Some((at.x, at.y))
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
            places(&timeline, &rest, &At::step(step, t)).at_rest(&keys(&[of]), point)
        };

        assert_eq!(at(0, 0, &faded, (50.0, 50.0)), None, "not on the slide yet");
        assert_eq!(at(1, 500, &faded, (50.0, 50.0)), Some((50.0, 50.0)));
        assert!(close(at(1, 500, &moved, (50.0, 300.0)), (50.0, 300.0)));
        // A quarter of the slide's 1280 px to the right.
        assert!(close(at(2, 1000, &moved, (370.0, 300.0)), (50.0, 300.0)));
        assert!(close(at(2, 500, &moved, (210.0, 300.0)), (50.0, 300.0)));
        assert_eq!(
            places(&timeline, &rest, &At::step(0, 0)).at_rest(&keys(&["another"]), (1.0, 2.0)),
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
            places(&timeline, &rest, &At::step(step, 0))
                .at_rest(&keys(&[&shape, &paragraph(i)]), (10.0, 10.0))
        };
        assert_eq!(at(0, 0), Some((10.0, 10.0)));
        assert_eq!(at(0, 1), None);
        assert_eq!(at(1, 1), Some((10.0, 10.0)));
    }
}
