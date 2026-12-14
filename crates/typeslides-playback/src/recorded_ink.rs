//! A recording's strokes (`docs/design/playback.md` 「녹음한 잉크」): the content parts of a
//! slide's shape tree related to an ink action file (`iact:actions`), each with the time its
//! first stroke was drawn, from the start of the slide's timeline after its transition. A show
//! that plays the recorded times draws a part only from that time on.
//!
//! Bound: the content parts of one slide's own shape tree, each file read once when the slide's
//! strokes are asked for; nothing is kept between slides.

use typecore_model::relationship::RelTarget;
use typecore_ooxml::{Item, Reader};
use typeslides_model::deck::{Deck, INK_ACTION_RELATIONSHIP};
use typeslides_model::schema::p;

/// The recorded content parts of one slide: each part's place in the slide's shape tree and the
/// ms its first stroke starts at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordedInk {
    parts: Vec<(usize, u32)>,
}

impl RecordedInk {
    /// The recorded strokes of the slide at `index` of `deck`; none for a slide that holds no
    /// content part related to an ink action file, or whose files cannot be read.
    #[must_use]
    pub fn of(deck: &Deck, index: usize) -> Self {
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
        let parts = tree
            .choice
            .iter()
            .enumerate()
            .filter_map(|(i, child)| {
                let p::GroupShapeChoiceChoice::ContentPart(part) = child else {
                    return None;
                };
                let rel = part
                    .r_id
                    .as_deref()
                    .and_then(|id| slide.rels.iter().find(|rel| rel.id == id))
                    .filter(|rel| rel.kind == INK_ACTION_RELATIONSHIP)?;
                let RelTarget::Asset(path) = &rel.target else {
                    return None;
                };
                let bytes = deck.assets.load(path).ok()?;
                first_stroke(&bytes).map(|at| (i, at))
            })
            .collect();
        Self { parts }
    }

    /// Whether the slide holds no recorded stroke.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// The places in the slide's shape tree of the parts whose first stroke has not started
    /// `shown` ms into the slide's timeline.
    #[must_use]
    pub fn waiting(&self, shown: u32) -> Vec<usize> {
        self.parts
            .iter()
            .filter(|(_, at)| *at > shown)
            .map(|(i, _)| *i)
            .collect()
    }

    /// The next time after `shown` at which a part's first stroke starts.
    #[must_use]
    pub fn next_change(&self, shown: u32) -> Option<u32> {
        self.parts
            .iter()
            .map(|(_, at)| *at)
            .filter(|at| *at > shown)
            .min()
    }
}

/// The earliest `startTime` of the `add` actions of the ink action file `bytes`, in ms; `None`
/// for a file that holds none or is not one.
fn first_stroke(bytes: &[u8]) -> Option<u32> {
    let mut reader = Reader::new(bytes);
    let root = reader.root().ok()?;
    if root.local != "actions" {
        return None;
    }
    let mut first: Option<u32> = None;
    let mut depth = 0usize;
    loop {
        match reader.next_item().ok()? {
            Item::Start(s) => {
                if depth == 0 && s.local == "action" {
                    let attr = |name: &str| {
                        s.attrs
                            .iter()
                            .find(|a| a.uri.is_empty() && a.local == name)
                            .map(|a| a.value.as_str())
                    };
                    let at = attr("startTime").and_then(|t| t.trim().parse::<f64>().ok());
                    if attr("type") == Some("add")
                        && let Some(at) = at.filter(|t| t.is_finite() && *t >= 0.0)
                    {
                        // Whole ms, within a slide's timeline.
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let at = at.min(f64::from(u32::MAX)) as u32;
                        first = Some(first.map_or(at, |f| f.min(at)));
                    }
                }
                if !s.empty {
                    depth += 1;
                }
            }
            Item::End if depth == 0 => return first,
            Item::End => depth -= 1,
            Item::Text(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_stroke_is_the_earliest_add_action() {
        let file = br#"<?xml version="1.0"?><iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"/><iact:action type="add" startTime="4200"><iact:actionData/></iact:action><iact:action type="add" startTime="2643"><iact:actionData><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML">0 0, 1 1</inkml:trace></iact:actionData></iact:action><iact:action type="remove" startTime="10"/></iact:actions>"#;
        assert_eq!(first_stroke(file), Some(2643));
        assert_eq!(first_stroke(b"<ink/>"), None);
        assert_eq!(
            first_stroke(br#"<iact:actions xmlns:iact="x"></iact:actions>"#),
            None
        );
    }

    #[test]
    fn a_part_waits_until_its_first_stroke() {
        let ink = RecordedInk {
            parts: vec![(2, 2643), (5, 900)],
        };
        assert_eq!(ink.waiting(0), vec![2, 5]);
        assert_eq!(ink.waiting(900), vec![2]);
        assert_eq!(ink.waiting(2643), Vec::<usize>::new());
        assert_eq!(ink.next_change(0), Some(900));
        assert_eq!(ink.next_change(900), Some(2643));
        assert_eq!(ink.next_change(3000), None);
    }
}
