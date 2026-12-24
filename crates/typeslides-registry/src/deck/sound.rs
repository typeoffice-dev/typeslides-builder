//! A slide's `Sound` calls lowered as PowerPoint writes a sound it inserts
//! (`docs/design/playback.md` 「소리」): the picture that carries the file, in its place among the
//! slide's shapes, and what plays it in the slide's timing.

use std::collections::BTreeMap;

use typecore_registry::diagnostic::{Code, Problem};
use typecore_registry::node::{Child, Node, Prop};

use super::Builder;
use crate::media_nodes::media_picture_xml;
use crate::narration::{ICON_SIDE, xml_escaped};
use crate::sound::Sound;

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
        let frame = node.props.get("frame").filter(|f| !matches!(f, Prop::Null));
        let centred = if frame.is_none() {
            let (cx, cy) = self.slide_size;
            self.deck_reads.slide_size = Some((cx, cy));
            let (x, y) = ((cx - ICON_SIDE) / 2, (cy - ICON_SIDE) / 2);
            Some((x, y, ICON_SIDE, ICON_SIDE))
        } else {
            None
        };
        let targets = BTreeMap::from([
            ("rIdAudio".to_string(), Prop::String(sound.src.clone())),
            ("rIdMedia".to_string(), Prop::String(sound.src.clone())),
            ("rIdIcon".to_string(), Prop::String(sound.icon.clone())),
        ]);
        let mut named = format!(r#"name="{}""#, xml_escaped(sound.name()));
        if let Some(descr) = &sound.descr {
            named.push_str(&format!(r#" descr="{}""#, xml_escaped(descr)));
        }
        let xml = media_picture_xml(&named, centred, &sound.settings_xml());
        let mut picture = match self.registry.node_from_xml("p:CT_Picture", &xml, &targets) {
            Ok((picture, _)) => picture,
            Err(e) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("slide {slide_key:?}: {e}"),
                );
                return None;
            }
        };
        if let Some(frame) = frame {
            picture.props.insert("frame".to_string(), frame.clone());
        }
        picture.key = Some(key.clone());
        picture.source = node.source.clone();
        picture.path = node.path.clone();
        shapes.push(Child::from(picture));
        Some(Placed {
            call: node.clone(),
            key,
            sound,
        })
    }
}
