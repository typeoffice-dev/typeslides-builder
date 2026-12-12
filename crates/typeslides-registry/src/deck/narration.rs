//! A slide's `Narration` lowered as PowerPoint for Mac saves a recorded narration
//! (`docs/design/playback.md` 「내레이션」): the picture that carries the recording in the
//! slide's lower right corner, the step-0 effect that plays it from the start and the narration
//! audio node, the recorded time as the transition's `advTm` and the recorded clicks as the
//! slide's `TIMING` tag. The slide's own timing, transition and tags take them beside what
//! they already hold.

use std::collections::BTreeMap;

use typecore_ooxml::write_fragment;
use typecore_registry::diagnostic::Code;
use typecore_registry::node::{Child, Node, Prop};
use typeslides_model::schema::p;

use super::Builder;
use crate::narration::{ICON, VOLUME, add_narration, picture_xml};

/// The volume a `Narration` plays at without one: PowerPoint's recording, 80000 of 100000.
const DEFAULT_VOLUME: f64 = 0.8;

/// What a slide's narration adds to its timing once the timing is made.
pub(super) struct Narrated {
    /// The key of the picture the narration plays.
    key: String,
    /// Its volume, 100000 the file's own.
    volume: i64,
    muted: bool,
}

impl Builder<'_> {
    /// Lowers the slide `slide_key`'s `Narration` call `node`: its picture is pushed onto
    /// `shapes`, and the recorded time and clicks are written into the slide's `props`
    /// (`transition`, the `TIMING` tag). `None`, with a finding, for a call that cannot be
    /// lowered.
    pub(super) fn narration(
        &mut self,
        node: &Node,
        slide_key: &str,
        props: &mut BTreeMap<String, Prop>,
        shapes: &mut Vec<Child>,
    ) -> Option<Narrated> {
        let src = match node.props.get("src") {
            Some(Prop::String(s)) if !s.is_empty() => s.clone(),
            _ => {
                self.finding(
                    Code::RequiredMissing,
                    node,
                    format!("slide {slide_key:?}: a Narration names its recording in src"),
                );
                return None;
            }
        };
        let seconds = |p: Option<&Prop>| match p {
            Some(Prop::Number(n)) if *n >= 0.0 => Some(*n),
            _ => None,
        };
        let recorded = match node.props.get("recorded") {
            None | Some(Prop::Null) => None,
            p => {
                match seconds(p) {
                    Some(s) => Some(s),
                    None => {
                        self.finding(
                        Code::ValueInvalid,
                        node,
                        format!("slide {slide_key:?}: a Narration states its recorded time in seconds"),
                    );
                        return None;
                    }
                }
            }
        };
        let clicks: Vec<f64> = match node.props.get("clicks") {
            None | Some(Prop::Null) => Vec::new(),
            Some(Prop::List(items)) => {
                let read: Option<Vec<f64>> = items.iter().map(|c| seconds(Some(c))).collect();
                let ordered = read
                    .as_ref()
                    .is_some_and(|c| c.windows(2).all(|w| w[0] <= w[1]));
                match (read, ordered) {
                    (Some(c), true) => c,
                    _ => {
                        self.finding(
                            Code::ValueInvalid,
                            node,
                            format!(
                                "slide {slide_key:?}: a Narration's clicks are seconds from the slide's start, in order"
                            ),
                        );
                        return None;
                    }
                }
            }
            Some(_) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("slide {slide_key:?}: a Narration's clicks are a list of seconds"),
                );
                return None;
            }
        };
        let volume = match node.props.get("volume") {
            None | Some(Prop::Null) => DEFAULT_VOLUME,
            Some(Prop::Number(v)) if (0.0..=1.0).contains(v) => *v,
            Some(_) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("slide {slide_key:?}: a Narration's volume is from 0 to 1"),
                );
                return None;
            }
        };
        let muted = matches!(node.props.get("muted"), Some(Prop::Bool(true)));
        let icon = match node.props.get("icon") {
            Some(Prop::String(s)) if !s.is_empty() => s.clone(),
            _ => ICON.to_string(),
        };
        let key = node
            .key
            .clone()
            .unwrap_or_else(|| format!("narration-{slide_key}"));
        let (cx, cy) = self.slide_size;
        let targets = BTreeMap::from([
            ("rIdAudio".to_string(), Prop::String(src.clone())),
            ("rIdMedia".to_string(), Prop::String(src)),
            ("rIdIcon".to_string(), Prop::String(icon)),
        ]);
        let mut picture =
            match self
                .registry
                .node_from_xml("p:CT_Picture", &picture_xml(None, cx, cy), &targets)
            {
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
        picture.key = Some(key.clone());
        picture.source = node.source.clone();
        picture.path = node.path.clone();
        shapes.push(Child::from(picture));
        if let Some(recorded) = recorded {
            write_advance(props, recorded);
        }
        write_clicks(props, &clicks);
        // Rounded to PowerPoint's whole thousandths of the file's volume; within 0 and 100000.
        #[allow(clippy::cast_possible_truncation)]
        let volume = (volume * 100_000.0).round() as i64;
        Some(Narrated {
            key,
            volume: if volume == 80_000 { VOLUME } else { volume },
            muted,
        })
    }

    /// `timing`, made when the slide has none, with the narration `narrated` plays added: the
    /// step-0 effect that plays it from the start and its audio node.
    pub(super) fn narration_timing(
        &mut self,
        node: &Node,
        timing: Option<Node>,
        narrated: &Narrated,
        component: &str,
    ) -> Option<Node> {
        let mut model: p::SlideTiming = match &timing {
            Some(t) => self.settings(t, "p:CT_SlideTiming", "p:timing"),
            None => p::SlideTiming::default(),
        };
        if let Err(e) = add_narration(&mut model, &narrated.key, narrated.volume, narrated.muted) {
            self.finding(Code::ValueInvalid, node, e);
            return timing;
        }
        let xml = write_fragment(&model, "p:timing");
        match self
            .registry
            .node_from_xml("p:CT_SlideTiming", &xml, &BTreeMap::new())
        {
            Ok((mut written, _)) => {
                written.component = component.to_string();
                if let Some(t) = &timing {
                    written.source = t.source.clone();
                    written.path = t.path.clone();
                }
                Some(written)
            }
            Err(e) => {
                self.finding(Code::ValueInvalid, node, e);
                timing
            }
        }
    }
}

/// The slide's transition advancing after `recorded` seconds: on its `transition` prop, made
/// as PowerPoint's recorded transition (slow, `p14:dur` 2000) where it has none.
fn write_advance(props: &mut BTreeMap<String, Prop>, recorded: f64) {
    // Whole milliseconds, as `advTm` counts them.
    #[allow(clippy::cast_possible_truncation)]
    let ms = (recorded * 1000.0).round() as i64;
    let transition = props.entry("transition".to_string()).or_insert_with(|| {
        Prop::Object(BTreeMap::from([
            ("dur".to_string(), Prop::String("2000".to_string())),
            ("spd".to_string(), Prop::String("slow".to_string())),
        ]))
    });
    if let Prop::Object(t) = transition {
        t.insert("advTm".to_string(), Prop::String(ms.to_string()));
    }
}

/// The slide's `TIMING` tag for `clicks`, seconds from the slide's start: on its `tags` prop
/// where it writes one, else on its own tag list (`cSld.custDataLst.tags.rId`). No clicks
/// write no tag.
fn write_clicks(props: &mut BTreeMap<String, Prop>, clicks: &[f64]) {
    if clicks.is_empty() {
        return;
    }
    let value = timing_value(clicks);
    if let Some(Prop::Object(tags)) = props.get_mut("tags") {
        tags.insert("TIMING".to_string(), Prop::String(value));
        return;
    }
    let mut at = props;
    for name in ["cSld", "custDataLst", "tags", "rId"] {
        let next = at
            .entry(name.to_string())
            .or_insert_with(|| Prop::Object(BTreeMap::new()));
        let Prop::Object(inner) = next else {
            return;
        };
        at = inner;
    }
    at.insert("TIMING".to_string(), Prop::String(value));
}

/// The `TIMING` tag's value: `|` before each click's seconds since the click before it (the
/// first since the slide's start), as PowerPoint writes them.
pub(crate) fn timing_value(clicks: &[f64]) -> String {
    let mut out = String::new();
    let mut before = 0.0;
    for c in clicks {
        let gap = ((c - before) * 1000.0).round() / 1000.0;
        out.push('|');
        out.push_str(&format_seconds(gap));
        before = *c;
    }
    out
}

/// Seconds as the shortest decimal PowerPoint writes: no trailing zeros, no point for a whole
/// number.
fn format_seconds(s: f64) -> String {
    let text = format!("{s:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.to_string()
}

#[cfg(test)]
mod tests {
    use super::timing_value;

    #[test]
    fn the_timing_tag_counts_seconds_since_the_click_before() {
        assert_eq!(timing_value(&[3.1, 6.1]), "|3.1|3");
        assert_eq!(timing_value(&[0.5]), "|0.5");
        assert_eq!(timing_value(&[1.5, 3.1]), "|1.5|1.6");
    }
}
