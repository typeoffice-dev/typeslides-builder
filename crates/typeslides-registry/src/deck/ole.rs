//! OLE objects lifted out of a shape tree into the graphic frames that show them.

use super::*;

/// The URI of the graphic data that shows an OLE object.
const OLE_URI: &str = "http://schemas.openxmlformats.org/presentationml/2006/ole";

impl Builder<'_> {
    /// An OLE object: `src` (the embedded file), `preview` (the picture shown for it) and
    /// its own props (`progId`, …) make `p:oleObj`, written as PowerPoint writes an
    /// embedded object without its VML form, `p:embed` beside the preview picture; the
    /// frame props other than `name` go to the graphic frame that shows it.
    /// A child of the object is refused: lifted, the object is written from its props.
    pub(super) fn ole_object(&mut self, node: &Node) -> Node {
        for child in &node.children {
            match child {
                Child::Node(n) => self.writer.child_not_allowed(
                    "OleObject",
                    n,
                    node.source.as_ref(),
                    format!(
                        "an OleObject in a shape tree is written from its props, not from a {} child",
                        n.component
                    ),
                ),
                Child::Text(t) if !t.trim().is_empty() => self.finding(
                    Code::TextNotAllowed,
                    node,
                    format!("an OleObject holds no text: {t:?}"),
                ),
                Child::Text(_) => {}
            }
        }
        let mut props = node.props.clone();
        let mut frame_props = BTreeMap::new();
        // `name` is the object's own (`p:oleObj@name`); the frame's goes in `graphicFrame`.
        for k in FRAME_PROPS.iter().filter(|k| **k != "name") {
            if let Some(v) = props.remove(*k) {
                frame_props.insert((*k).to_string(), v);
            }
        }
        if let Some(src) = props.remove("src") {
            if props.contains_key("rId") {
                self.finding(
                    Code::PropConflict,
                    node,
                    "OleObject: src and rId both name the embedded file; give one".into(),
                );
            } else {
                props.insert("rId".into(), src);
            }
        }
        if !props.contains_key("embed") && !props.contains_key("link") {
            props.insert("embed".into(), Prop::Bool(true));
        }
        if let Some(preview) = props.remove("preview") {
            if props.contains_key("pic") {
                self.finding(
                    Code::PropConflict,
                    node,
                    "OleObject: preview and pic both give the picture shown; give one".into(),
                );
            } else {
                // The picture stands where the frame does.
                let mut pic = BTreeMap::from([
                    ("src".to_string(), preview),
                    ("geometry".to_string(), "rect".into()),
                ]);
                if let Some(frame) = frame_props.get("frame") {
                    pic.insert("frame".into(), frame.clone());
                }
                props.insert("pic".into(), Prop::Object(pic));
            }
        }
        // The VML form shows the shape `spid` names in the picture's place.
        if !props.contains_key("pic") && !props.contains_key("spid") {
            self.finding(
                Code::RequiredMissing,
                node,
                "an OleObject needs its preview, the picture the slide shows for the file; \
                 PowerPoint asks to repair a deck holding an object without one"
                    .into(),
            );
        }
        self.graphic_frame(node, frame_props, OLE_URI, "p:oleObj", Prop::Object(props))
    }
}
