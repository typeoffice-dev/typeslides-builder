//! What a selection of the presentation's variants (`docs/design/deck-inputs.md`,
//! 「문서 변형」) does to the evaluated tree: its `Variant`s resolved ([`resolve`]) and, for a
//! size option, the presentation's slide size set and the free frames, the frames of the
//! top-level `Box`es and the placeholders of the masters and slide layouts scaled to it.
//! A size option's `contain` fit is PowerPoint's 「맞춤 확인」 and its `cover` fit is
//! 「최대화」.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_registry::node::{Child, Node, Prop, Source};
use typecore_registry::variants::{PageSetting, Selected, holds_variant, resolve};
use typecore_units::authored::length_emu;

use crate::convenience::free_end;

/// How a size option fits the pages into its size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Fit {
    /// The whole page fits, scaled by the smaller ratio.
    #[default]
    Contain,
    /// The page fills the size, scaled by the larger ratio.
    Cover,
}

/// One option of the `size` axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SizeOption {
    pub id: String,
    /// The option's name, as an exported file and a picker show it.
    pub label: String,
    /// The page width, a length with its unit.
    pub width: String,
    /// The page height, a length with its unit.
    pub height: String,
    #[serde(default)]
    pub fit: Fit,
}

/// A size option resolved: the page size in EMU and how the pages fit it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSize {
    pub width: f64,
    pub height: f64,
    pub fit: Fit,
}

impl SizeOption {
    /// The option's size in EMU; none when a side is not a length.
    pub fn resolved(&self) -> Option<PageSize> {
        Some(PageSize {
            width: length_emu(&self.width)?,
            height: length_emu(&self.height)?,
            fit: self.fit,
        })
    }
}

impl PageSetting for SizeOption {
    fn id(&self) -> &str {
        &self.id
    }

    fn label(&self) -> &str {
        &self.label
    }

    fn problem(&self) -> Option<String> {
        self.resolved().is_none().then(|| {
            format!(
                "the size option {:?} gives {:?} by {:?}: a size is two lengths with their units",
                self.id, self.width, self.height
            )
        })
    }
}

/// The tree `root` with the selection applied: each `Variant` replaced by its children where
/// its `only` and `except` meet the selection and left out where they do not, and, for a size
/// option, the slide size set and the frames scaled. A tree the selection changes nothing in
/// comes back as it is.
pub fn select(root: Node, selected: &Selected<SizeOption>) -> Node {
    let holds = holds_variant(&root);
    select_holding(root, selected, holds)
}

/// [`select`], told whether a `Variant` stands anywhere in the tree ([`holds_variant`]).
pub fn select_holding(root: Node, selected: &Selected<SizeOption>, holds: bool) -> Node {
    let resize = selected
        .size
        .as_ref()
        .and_then(SizeOption::resolved)
        .and_then(|size| Resize::of(&root, size));
    if resize.is_none() && !holds {
        return root;
    }
    let mut out = resolve(root, &selected.selection);
    if let Some(resize) = resize {
        resize.root(&mut out, &selected.framed);
    }
    out
}

/// The size change a size option makes: the scale, and the offsets that put what is left over
/// in the middle.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Resize {
    scale: f64,
    dx: f64,
    dy: f64,
    width: f64,
    height: f64,
}

/// The parts whose shapes are placed on the slide: the notes pages have their own size.
const PLACED: &[&str] = &["Master", "Layout", "Slide"];

/// The props that write a top-level `Box`'s place on its slide.
const BOX_PLACE: &[&str] = &["inset", "width", "height"];

impl Resize {
    /// The change from the presentation's slide size to `size`; none when the presentation
    /// states no size it can be read from.
    fn of(root: &Node, size: PageSize) -> Option<Resize> {
        let (width, height) = slide_size(root)?;
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let (sx, sy) = (size.width / width, size.height / height);
        let scale = match size.fit {
            Fit::Contain => sx.min(sy),
            Fit::Cover => sx.max(sy),
        };
        Some(Resize {
            scale,
            dx: (size.width - width * scale) / 2.0,
            dy: (size.height - height * scale) / 2.0,
            width: size.width,
            height: size.height,
        })
    }

    fn root(&self, root: &mut Node, framed: &BTreeSet<(String, u32, u32)>) {
        set_slide_size(root, self.width, self.height);
        self.through(root, framed);
    }

    /// Scales the frames of the parts under `node` (sections hold slides).
    fn through(&self, node: &mut Node, framed: &BTreeSet<(String, u32, u32)>) {
        for child in &mut node.children {
            if let Child::Node(n) = child {
                if PLACED.contains(&n.component.as_str()) {
                    self.part(n, framed);
                } else if n.component == "Section" {
                    self.through(n, framed);
                }
            }
        }
    }

    /// Scales a part's shapes: every free frame (a group's children included, which a group
    /// places in its own frame) and the place of each `Box` standing on the part itself; what
    /// a `Box` holds is laid out again in its new size.
    fn part(&self, part: &mut Node, framed: &BTreeSet<(String, u32, u32)>) {
        for child in &mut part.children {
            if let Child::Node(n) = child {
                if PLACED.contains(&n.component.as_str()) {
                    self.part(n, framed);
                } else if n.component == typecore_registry::layout::BOX {
                    if !is_framed(n, framed) {
                        self.place_box(n);
                    }
                } else {
                    self.frames(n, framed);
                }
            }
        }
    }

    fn frames(&self, node: &mut Node, framed: &BTreeSet<(String, u32, u32)>) {
        if node.component == typecore_registry::layout::BOX {
            return;
        }
        if !is_framed(node, framed) {
            if let Some(Prop::Object(frame)) = node.props.get_mut("frame") {
                self.point(frame);
                for side in ["width", "height"] {
                    if let Some(v) = frame.get_mut(side) {
                        *v = self.length(v, 0.0);
                    }
                }
            }
            // The points a connector without a frame ends at.
            for end in ["from", "to"] {
                if let Some(end) = node.props.get_mut(end)
                    && free_end(end).is_some()
                    && let Prop::Object(point) = end
                {
                    self.point(point);
                }
            }
        }
        for child in &mut node.children {
            if let Child::Node(n) = child {
                self.frames(n, framed);
            }
        }
    }

    /// The place (`x`, `y`) `at` states.
    fn point(&self, at: &mut BTreeMap<String, Prop>) {
        for (side, offset) in [("x", self.dx), ("y", self.dy)] {
            if let Some(v) = at.get_mut(side) {
                *v = self.length(v, offset);
            }
        }
    }

    /// A top-level `Box`'s `inset` (top, right, bottom, left), `width` and `height`.
    fn place_box(&self, node: &mut Node) {
        for prop in BOX_PLACE {
            let Some(value) = node.props.get_mut(*prop) else {
                continue;
            };
            *value = match (*prop, &*value) {
                ("inset", Prop::String(s)) => {
                    // CSS's one to four sides, as top, right, bottom and left.
                    let given: Vec<&str> = s.split_whitespace().collect();
                    let sides = match given.as_slice() {
                        [a] => [*a, *a, *a, *a],
                        [a, b] => [*a, *b, *a, *b],
                        [a, b, c] => [*a, *b, *c, *b],
                        [a, b, c, d] => [*a, *b, *c, *d],
                        _ => continue,
                    };
                    let offsets = [self.dy, self.dx, self.dy, self.dx];
                    Prop::String(
                        sides
                            .iter()
                            .zip(offsets)
                            .map(|(side, offset)| match length_emu(side) {
                                Some(emu) => format!("{}emu", rounded(emu * self.scale + offset)),
                                None => (*side).to_string(),
                            })
                            .collect::<Vec<_>>()
                            .join(" "),
                    )
                }
                (_, v) => self.length(v, 0.0),
            };
        }
    }

    /// A length scaled and moved by `offset`: a bare number is EMU, a length with its unit is
    /// written back in EMU, anything else (`auto`, a percent) is left.
    fn length(&self, value: &Prop, offset: f64) -> Prop {
        match value {
            Prop::Number(n) => emu(n * self.scale + offset),
            Prop::String(s) => match length_emu(s) {
                Some(e) => emu(e * self.scale + offset),
                None => value.clone(),
            },
            other => other.clone(),
        }
    }
}

/// Whether a value of the size option wrote the node's frame.
fn is_framed(node: &Node, framed: &BTreeSet<(String, u32, u32)>) -> bool {
    node.source
        .as_ref()
        .is_some_and(|s| framed.contains(&(s.file.clone(), s.line, s.column)))
}

/// The nearest whole EMU, an exact half to the even one.
fn rounded(x: f64) -> f64 {
    x.round_ties_even()
}

/// A length in whole EMU, written with its unit as an author writes one.
fn emu(x: f64) -> Prop {
    Prop::String(format!("{}emu", rounded(x)))
}

/// The slide size of a presentation that states none, in EMU: 13.333 by 7.5 inches.
pub const DEFAULT_SLIDE_SIZE: (f64, f64) = (12_192_000.0, 6_858_000.0);

/// The slide size the presentation states in EMU, from `slideSize` or `sldSz`.
pub fn slide_size(root: &Node) -> Option<(f64, f64)> {
    let length = |p: Option<&Prop>| match p? {
        Prop::Number(n) => Some(*n),
        Prop::String(s) => length_emu(s),
        _ => None,
    };
    if let Some(Prop::Object(size)) = root.props.get("slideSize") {
        return Some((length(size.get("width"))?, length(size.get("height"))?));
    }
    if let Some(Prop::Object(size)) = root.props.get("sldSz") {
        return Some((length(size.get("cx"))?, length(size.get("cy"))?));
    }
    None
}

/// Sets the presentation's slide size where it states one, a raw `sldSz` losing its `type`,
/// which names the size it had.
fn set_slide_size(root: &mut Node, width: f64, height: f64) {
    if let Some(Prop::Object(size)) = root.props.get_mut("slideSize") {
        size.insert("width".into(), emu(width));
        size.insert("height".into(), emu(height));
    } else if let Some(Prop::Object(size)) = root.props.get_mut("sldSz") {
        size.insert("cx".into(), emu(width));
        size.insert("cy".into(), emu(height));
        size.remove("type");
    }
}

/// Where a node was written, as the size option's framed elements are named.
pub fn written_at(source: &Source) -> (String, u32, u32) {
    (source.file.clone(), source.line, source.column)
}

#[cfg(test)]
mod tests;
