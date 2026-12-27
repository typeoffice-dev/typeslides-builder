//! A slide's ink as an edit of the deck: the strokes a viewer keeps or changes written as InkML
//! files beside the sources, the content parts naming them written into the slide's source
//! ([`typeslides_author::edit::add_ink`] and its siblings), and the same change in the form a
//! package takes it ([`typeslides_pptx::set_slide_ink`]), so a deck folder, a deck in memory
//! and a PPTX file all take one edit.
//!
//! The slide's module carries the import marker: a content part is written with the imported
//! profile's elements, which an authored module does not import, so a slide written in one is
//! refused ([`InkEditError::Authored`]).
//!
//! Each content part holds the strokes of one keep (PowerPoint keeps a slide show's ink of one
//! slide as one content part); its frame is the box around its points, which is the box the
//! renderer stretches the strokes onto, so the strokes draw where they were drawn
//! (`docs/design/viewer.md` 「잉크 저장」).

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::fmt;

use typecore_author::edit::Patch;
use typecore_author::{ElementRanges, element_at};
use typecore_doc::Built;
use typecore_model::assets::DocumentFiles;
use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};
use typecore_model::ink::{EMU_PER_INK_UNIT, InkTrace, write_inkml};
use typecore_ooxml::write_fragment;
use typecore_registry::profile::is_marked;
use typecore_registry::{Child, Node, Prop};
use typeslides_author::edit::{InkBox, add_ink, effects_after, move_ink, remove_ink};
use typeslides_author::print_value;
use typeslides_model::schema::p;
use typeslides_pptx::{InkFrame, InkPartEdit};
use typeslides_registry::shape_names::{Moved, NameTaken, without_shapes};

use crate::DeckModel;
use crate::timings::{removal, remove_prop, set_prop};

/// The folder the ink files a viewer adds go in.
pub const INK_FOLDER: &str = "ink";

/// One change of a slide's ink.
#[derive(Debug, Clone, PartialEq)]
pub enum InkEdit {
    /// A new content part holding `traces` (points in the slide's EMU).
    Add { traces: Vec<InkTrace> },
    /// The content part naming the ink file `asset` (a deck path) now holds `traces`.
    Replace {
        asset: String,
        traces: Vec<InkTrace>,
    },
    /// The content part naming `asset` is taken out with its file.
    Remove { asset: String },
}

/// What one ink edit writes: the source patches (each file's from its end back), the files
/// written (`Some`) or taken out (`None`), and the same change for the slide's package part.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InkChange {
    pub patches: Vec<Patch>,
    pub files: Vec<(String, Option<Vec<u8>>)>,
    pub package: Vec<InkPartEdit>,
    /// The deck path of each part added, in the order of the edits that added them.
    pub added: Vec<String>,
}

/// Why a slide's ink cannot be written in the sources.
#[derive(Debug, Clone, PartialEq)]
pub enum InkEditError {
    /// The deck has no slide at this index.
    NoSlide(usize),
    /// The slide's element writes other slides too.
    Shared(usize),
    /// The slide has no source position, or its source cannot be read.
    NoSource(usize),
    /// A content part to keep holds no point.
    Empty,
    /// The slide's module is authored, not imported: it does not name the elements a content
    /// part is written with (`docs/design/agent-authoring.md`, lint profiles).
    Authored(usize),
    /// The source does not hold the content part where the edit reaches it.
    Source { slide: usize, message: String },
}

impl fmt::Display for InkEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InkEditError::NoSlide(i) => write!(f, "the deck has no slide {}", i + 1),
            InkEditError::Shared(i) => write!(
                f,
                "slide {} is written by an element that writes other slides too",
                i + 1
            ),
            InkEditError::NoSource(i) => write!(f, "slide {} has no source to write", i + 1),
            InkEditError::Empty => write!(f, "ink to keep holds no point"),
            InkEditError::Authored(i) => write!(
                f,
                "slide {} is written in an authored module, which holds no content part",
                i + 1
            ),
            InkEditError::Source { slide, message } => write!(f, "slide {}: {message}", slide + 1),
        }
    }
}

impl std::error::Error for InkEditError {}

/// The box around every point of `traces`, in EMU rounded to the written unit, so the frame is
/// the box of the points the file holds; an axis along which they do not spread is one unit.
pub fn ink_box(traces: &[InkTrace]) -> Option<InkBox> {
    let round = |v: f64| ((v / EMU_PER_INK_UNIT).round() * EMU_PER_INK_UNIT) as i64;
    let mut points = traces.iter().flat_map(|t| t.points.iter());
    let first = points.next()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
    for p in points {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let (x0, y0, x1, y1) = (round(x0), round(y0), round(x1), round(y1));
    // An axis the points do not spread along is one unit long, as PowerPoint 16.114 writes
    // a straight stroke's frame.
    let unit = EMU_PER_INK_UNIT as i64;
    Some(InkBox {
        x: x0,
        y: y0,
        cx: (x1 - x0).max(unit),
        cy: (y1 - y0).max(unit),
    })
}

fn frame(b: InkBox) -> InkFrame {
    InkFrame {
        x: b.x,
        y: b.y,
        cx: b.cx,
        cy: b.cy,
    }
}

/// The package part an ink file at deck path `asset` is written as.
pub fn ink_part(asset: &str) -> String {
    format!("ppt/{asset}")
}

/// The shape identifiers (`cNvPr@id`) the slide as built holds.
fn shape_ids(slide: &p::Slide) -> BTreeSet<u64> {
    let xml = write_fragment(slide, "p:sld");
    xml.match_indices(":cNvPr ")
        .filter_map(|(at, _)| {
            let tag = &xml[at..xml[at..].find('>').map_or(xml.len(), |e| at + e)];
            let start = tag.find(" id=\"")? + 5;
            let end = tag[start..].find('"')? + start;
            tag[start..end].parse::<u64>().ok()
        })
        .collect()
}

/// What names a content part of `page`, the slide as evaluated: the InkML file its `rId` states.
fn ink_named(node: &Node) -> Option<&str> {
    match node.props.get("rId") {
        Some(Prop::String(asset)) if node.component == "ContentPart" => Some(asset),
        _ => None,
    }
}

/// Adds to `keys` the keys of the content parts in `node` that name a file of `assets`.
fn keys_of_ink<'n>(node: &'n Node, assets: &BTreeSet<&str>, keys: &mut BTreeSet<&'n str>) {
    if ink_named(node).is_some_and(|asset| assets.contains(asset)) {
        keys.extend(node.key.as_deref());
    }
    for child in &node.children {
        if let Child::Node(node) = child {
            keys_of_ink(node, assets, keys);
        }
    }
}

/// The patches, the last in `text` first, after which the slide `page`, written in `text` at the
/// deck path `path`, names none of its content parts of `assets`: they leave with those files.
fn names_taken(
    path: &str,
    text: &str,
    page: &Node,
    assets: &BTreeSet<&str>,
) -> Result<Vec<Patch>, String> {
    let mut gone = BTreeSet::new();
    keys_of_ink(page, assets, &mut gone);
    if gone.is_empty() {
        return Ok(Vec::new());
    }
    let leaves = |node: &Node| ink_named(node).is_some_and(|asset| assets.contains(asset));
    let mut patches = Vec::new();
    for name in without_shapes(page, &gone, &leaves)? {
        match name {
            NameTaken::Element(node) => {
                let element = written(path, text, node)?;
                patches.push(removal(path, text, &element.range));
            }
            NameTaken::Prop(node, prop) => {
                let element = written(path, text, node)?;
                let patch = remove_prop(path, text, &element, prop);
                patches.push(patch.ok_or_else(|| not_here(node))?);
            }
            NameTaken::Value(node, prop, value) => {
                let element = written(path, text, node)?;
                patches.push(set_prop(path, &element, prop, &print_value(&value)));
            }
            NameTaken::Moved(Moved {
                effects,
                prop,
                after,
                parent,
            }) => {
                let effects = effects.into_iter().map(|e| written(path, text, e));
                let effects = effects.collect::<Result<Vec<_>, _>>()?;
                let after = written(path, text, after)?.range;
                let moved = effects_after(path, text, &effects, prop, &after);
                patches.extend(moved.ok_or_else(|| not_here(parent))?);
            }
        }
    }
    // What is added where another patch takes text out is added last.
    patches.sort_by_key(|p| Reverse((p.range.start, p.range.end)));
    Ok(patches)
}

fn not_here(node: &Node) -> String {
    format!("{} is not written in the slide's module", node.path)
}

/// The element of `text`, the slide's module at `path`, that `node` is written as.
fn written(path: &str, text: &str, node: &Node) -> Result<ElementRanges, String> {
    let at = node.source.as_ref().filter(|at| at.file == path);
    element_at(path, text, at.ok_or_else(|| not_here(node))?)
        .map_err(|d| d.first().map(ToString::to_string).unwrap_or_default())?
        .ok_or_else(|| not_here(node))
}

/// The change that applies `edits` in order to the ink of the slide at `slide` of `built`, in
/// `files`, the sources `built` was built from, `root` the tree they were evaluated to. A part
/// added takes the first `ink/inkN.xml` neither `files` nor `taken` (the package's own part
/// names, by deck path) holds. A part taken out leaves with every effect on it.
pub fn slide_ink_edit(
    built: &Built,
    root: &Node,
    files: &dyn DocumentFiles,
    slide: usize,
    edits: &[InkEdit],
    taken: &dyn Fn(&str) -> bool,
) -> Result<InkChange, InkEditError> {
    let sites = &built.sites.units;
    let site = sites.get(slide).ok_or(InkEditError::NoSlide(slide))?;
    let source = site.source.as_ref().ok_or(InkEditError::NoSource(slide))?;
    if sites
        .iter()
        .enumerate()
        .any(|(i, s)| i != slide && s.source.as_ref() == Some(source))
    {
        return Err(InkEditError::Shared(slide));
    }
    let model = DeckModel::of(built)
        .deck
        .slides
        .get(slide)
        .ok_or(InkEditError::NoSlide(slide))?;
    let mut text = files
        .read(&source.file)
        .ok()
        .and_then(|b| String::from_utf8(b.to_vec()).ok())
        .ok_or(InkEditError::NoSource(slide))?;
    if !is_marked(&text) {
        return Err(InkEditError::Authored(slide));
    }
    let original = text.clone();
    let fail = |message: String| InkEditError::Source { slide, message };
    let mut slide_start = {
        let element = element_at(&source.file, &text, source)
            .map_err(|d| fail(d.first().map(ToString::to_string).unwrap_or_default()))?
            .ok_or_else(|| fail(format!("{source}: no slide element starts here")))?;
        element.range.start
    };
    let removed: BTreeSet<&str> = edits
        .iter()
        .filter_map(|edit| match edit {
            InkEdit::Remove { asset } => Some(asset.as_str()),
            InkEdit::Add { .. } | InkEdit::Replace { .. } => None,
        })
        .collect();
    if !removed.is_empty() {
        let page = site.element.as_ref().and_then(|e| root.at(&e.path.0));
        let page = page.ok_or(InkEditError::NoSource(slide))?;
        for patch in names_taken(&source.file, &text, page, &removed).map_err(fail)? {
            // Each lies inside the slide element, which starts where it did.
            if patch.range.start < slide_start {
                let message = String::from("what names the ink stands outside the slide");
                return Err(fail(message));
            }
            text.replace_range(patch.range, &patch.text);
        }
    }
    let mut change = InkChange::default();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut shape_ids_taken = shape_ids(&model.slide);
    for edit in edits {
        let patches = match edit {
            InkEdit::Add { traces } => {
                let b = ink_box(traces).ok_or(InkEditError::Empty)?;
                let asset = (1..)
                    .map(|n| format!("{INK_FOLDER}/ink{n}.xml"))
                    .find(|a| !used.contains(a) && !files.contains(a) && !taken(a))
                    .unwrap_or_default();
                used.insert(asset.clone());
                let shape = next_free(&shape_ids_taken, 1, UNSIGNED_INT_MAX).ok_or_else(|| {
                    InkEditError::Source {
                        slide,
                        message: String::from("the slide holds every shape number"),
                    }
                })?;
                shape_ids_taken.insert(shape);
                let inkml = write_inkml(traces).into_bytes();
                change.files.push((asset.clone(), Some(inkml.clone())));
                change.package.push(InkPartEdit::Add {
                    part: ink_part(&asset),
                    inkml,
                    frame: frame(b),
                    shape,
                });
                change.added.push(asset.clone());
                // The slide element starts where it did: every patch so far lies inside it.
                let effects = traces.iter().any(|t| t.brush.effect.is_some());
                add_ink(&source.file, &text, slide_start, &asset, b, shape, effects)
            }
            InkEdit::Replace { asset, traces } => {
                let b = ink_box(traces).ok_or(InkEditError::Empty)?;
                let inkml = write_inkml(traces).into_bytes();
                change.files.push((asset.clone(), Some(inkml.clone())));
                change.package.push(InkPartEdit::Replace {
                    part: ink_part(asset),
                    inkml,
                    frame: frame(b),
                });
                move_ink(&source.file, &text, asset, b).map(|p| vec![p])
            }
            InkEdit::Remove { asset } => {
                change.files.push((asset.clone(), None));
                change.package.push(InkPartEdit::Remove {
                    part: ink_part(asset),
                });
                remove_ink(&source.file, &text, asset).map(|p| vec![p])
            }
        }
        .map_err(|e| fail(e.0))?;
        for patch in patches {
            // An import written before the slide element moves where it starts.
            if patch.range.end <= slide_start {
                slide_start = slide_start + patch.text.len() - patch.range.len();
            }
            text.replace_range(patch.range.clone(), &patch.text);
        }
    }
    // One patch over the span the edits changed.
    let start = original
        .bytes()
        .zip(text.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    if start < original.len().max(text.len()) {
        let mut start = start;
        while !original.is_char_boundary(start) || !text.is_char_boundary(start) {
            start -= 1;
        }
        let tail = original[start..]
            .bytes()
            .rev()
            .zip(text[start..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let (mut old_end, mut new_end) = (original.len() - tail, text.len() - tail);
        while !original.is_char_boundary(old_end) || !text.is_char_boundary(new_end) {
            old_end += 1;
            new_end += 1;
        }
        change.patches.push(Patch::new(
            &source.file,
            start..old_end,
            &text[start..new_end],
        ));
    }
    Ok(change)
}

#[cfg(test)]
mod tests {
    use typecore_model::ink::{InkBrush, InkPoint};

    use super::*;

    #[test]
    fn a_straight_stroke_s_frame_is_one_unit_across_its_flat_axis() {
        let at = |x: f64, y: f64| InkPoint {
            x,
            y,
            pressure: None,
        };
        let line = InkTrace {
            brush: InkBrush::default(),
            points: vec![at(1_905_120.0, 1_524_240.0), at(7_112_520.0, 1_524_240.0)],
            at: None,
        };
        // PowerPoint 16.114 kept this highlighter stroke as off 1905120 1524240, ext 5207400 360.
        assert_eq!(
            ink_box(&[line]),
            Some(InkBox {
                x: 1_905_120,
                y: 1_524_240,
                cx: 5_207_400,
                cy: 360,
            })
        );
    }
}
