//! A slide's `Sound` calls lowered as PowerPoint writes a sound it inserts
//! (`docs/design/playback.md` 「소리」): the picture that carries the file, in its place among the
//! slide's shapes, and what plays it in the slide's timing.

use typecore_registry::diagnostic::{Code, Problem};
use typecore_registry::node::{Child, Node, Prop};

use super::Builder;
use super::narration::Narrated;
use crate::narration::ICON_SIDE;
use crate::sound::{Sound, add_sounds};

/// A sound whose picture stands among the slide's shapes: its call, the key of the picture and
/// what it plays.
pub(super) struct Placed {
    pub(super) call: Node,
    pub(super) key: String,
    pub(super) sound: Sound,
}

impl Builder<'_> {
    /// Lowers the `Sound` call `node`, the `index`th of the slide `slide_key`: its picture is
    /// pushed onto `shapes`, at the slide's centre where the call states no frame. `None`, with a
    /// finding, for a call that cannot be lowered.
    pub(super) fn sound(
        &mut self,
        node: &Node,
        slide_key: &str,
        index: usize,
        shapes: &mut Vec<Child>,
    ) -> Option<Placed> {
        let sound = match Sound::read(node) {
            Ok(sound) => sound,
            Err((prop, why)) => {
                let code = if node.props.contains_key(prop) {
                    Code::ValueInvalid
                } else {
                    Code::RequiredMissing
                };
                let message = format!("slide {slide_key:?}: a Sound's {prop} {why}");
                self.writer
                    .report(Problem::new(code, message).prop(prop).at(node));
                return None;
            }
        };
        let key = node
            .key
            .clone()
            .unwrap_or_else(|| format!("sound-{slide_key}-{}", index + 1));
        let framed = node
            .props
            .get("frame")
            .is_some_and(|f| !matches!(f, Prop::Null));
        let centred = if framed {
            None
        } else {
            let (cx, cy) = self.slide_size;
            self.deck_reads.slide_size = Some((cx, cy));
            let (x, y) = ((cx - ICON_SIDE) / 2, (cy - ICON_SIDE) / 2);
            Some((x, y, ICON_SIDE, ICON_SIDE))
        };
        let picture = match sound.picture(self.registry, node, &key, centred) {
            Ok(picture) => picture,
            Err(e) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("slide {slide_key:?}: {e}"),
                );
                return None;
            }
        };
        shapes.push(Child::from(picture));
        Some(Placed {
            call: node.clone(),
            key,
            sound,
        })
    }

    /// `timing` of the slide `slide_key` with what plays `sounds` and then its narration, as
    /// [`Builder::timing_with`] adds to one: all of it at once, so that nodes taken out of a timing
    /// and put back have the numbers they had. A sound the timing cannot hold is left out, with a
    /// finding at its call.
    pub(super) fn timing_with_media(
        &mut self,
        sounds: &[Placed],
        narration: Option<(&Node, &Narrated)>,
        slide_key: &str,
        timing: Option<Node>,
        component: &str,
        as_written: bool,
    ) -> Option<Node> {
        let Some(first) = narration
            .map(|(call, _)| call)
            .or(sounds.first().map(|placed| &placed.call))
        else {
            return timing;
        };
        let before = timing.clone();
        let mut refused = Vec::new();
        let made = self.timing_with(first, timing, component, as_written, |timing, shapes| {
            let keyed = sounds
                .iter()
                .map(|placed| (placed.key.as_str(), &placed.sound));
            refused = add_sounds(keyed, timing, shapes)?;
            // The narration goes in last, as a recording over a slide that has sounds does.
            narration.map_or(Ok(()), |(_, narrated)| narrated.add_to(timing, shapes))
        });
        for (at, why) in &refused {
            let placed = &sounds[*at];
            self.finding(
                Code::ValueInvalid,
                &placed.call,
                format!("slide {slide_key:?}: the sound {:?}: {why}", placed.key),
            );
        }
        if narration.is_none() && refused.len() == sounds.len() {
            before
        } else {
            made
        }
    }
}
