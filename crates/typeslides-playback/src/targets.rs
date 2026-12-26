//! The shapes a slide's effects target: the key of the group that draws each one, made as
//! `typeslides-render` makes it (`<slide key>/<index>`, a group's children `<key>.<index>`,
//! every child counted, hidden ones too), and the box it rests in on the slide, which the
//! formulas read as `#ppt_x`, `#ppt_y`, `#ppt_w`, `#ppt_h` and `#ppt_r`.

use std::collections::BTreeMap;
use std::ops::{Bound, Range};

use typecore_draw::{Point, Rect};
use typecore_model::schema::a;
use typecore_text::units::{TextUnit, paragraph_chars, units};
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::effects::target_shape;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_render::{GraphicPartBox, TextRangeBox, TextUnitPlace};
use typeslides_text::applied::shape_text_body;

use crate::timeline::{TextRange, UnitTarget};

/// EMU per px at 96 dpi.
pub(crate) const EMU_PER_PX: f64 = 9525.0;

/// Where a shape rests on the slide, in slide px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    /// The centre.
    pub cx: f64,
    pub cy: f64,
    /// The unturned size.
    pub w: f64,
    pub h: f64,
    /// The turn, in degrees clockwise.
    pub rot: f64,
}

/// A shape, or a range of a shape's paragraphs, an effect can target.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The key of the group that draws it: the shape's, or a range's first paragraph's.
    pub key: String,
    /// The keys of the other groups that draw it: a range's further paragraphs.
    pub parts: Vec<String>,
    pub rest: Rest,
}

/// What a drawing of a slide holds in groups of their own beside its shapes, which an effect on a
/// part of a shape moves.
#[derive(Clone, Copy, Debug)]
pub struct DrawnParts<'b> {
    /// Its paragraphs, words and letters (`RenderOptions::text_ranges`, `text_units`).
    pub text: &'b [TextRangeBox],
    /// The points and the background runs of its charts (`RenderOptions::graphic_parts`).
    pub graphic: &'b [GraphicPartBox],
}

/// Every shape of the slide at `index`, by `p:cNvPr@id`.
pub(crate) fn targets(deck: &Deck, index: usize) -> BTreeMap<String, Target> {
    let mut out = BTreeMap::new();
    let Some(slide) = deck.slides.get(index) else {
        return out;
    };
    let Ok(scope) = Scope::slide(deck, index) else {
        return out;
    };
    let Some(tree) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return out;
    };
    walk(
        &scope,
        tree,
        &format!("{}/", slide.key),
        &Space::IDENTITY,
        &mut out,
    );
    out
}

/// The map from a group's child space to the slide: a scale and an offset per axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Space {
    sx: f64,
    sy: f64,
    dx: f64,
    dy: f64,
}

impl Space {
    const IDENTITY: Self = Self {
        sx: 1.0,
        sy: 1.0,
        dx: 0.0,
        dy: 0.0,
    };

    fn x(self, emu: f64) -> f64 {
        self.dx + self.sx * emu
    }

    fn y(self, emu: f64) -> f64 {
        self.dy + self.sy * emu
    }

    /// The space inside a group stated by `xfrm`, in this space. A group's own turn is not
    /// carried to its children's boxes.
    fn inside(self, xfrm: &a::GroupTransform2D) -> Self {
        let pair = |p: Option<&a::Point2D>| {
            p.map_or((0.0, 0.0), |p| {
                (emu(p.x.map(|v| v.0)), emu(p.y.map(|v| v.0)))
            })
        };
        let size = |s: Option<&a::PositiveSize2D>| {
            s.map_or((0.0, 0.0), |s| {
                (emu(s.cx.map(|v| v.0)), emu(s.cy.map(|v| v.0)))
            })
        };
        let (ox, oy) = pair(xfrm.off.as_deref());
        let (ex, ey) = size(xfrm.ext.as_deref());
        let (cox, coy) = pair(xfrm.ch_off.as_deref());
        let (cex, cey) = size(xfrm.ch_ext.as_deref());
        let kx = if cex > 0.0 { ex / cex } else { 1.0 };
        let ky = if cey > 0.0 { ey / cey } else { 1.0 };
        Self {
            sx: self.sx * kx,
            sy: self.sy * ky,
            dx: self.x(ox - cox * kx),
            dy: self.y(oy - coy * ky),
        }
    }
}

fn emu(v: Option<i64>) -> f64 {
    v.map_or(0.0, |v| v as f64)
}

fn walk(
    scope: &Scope<'_>,
    group: &p::GroupShape,
    prefix: &str,
    space: &Space,
    out: &mut BTreeMap<String, Target>,
) {
    for (index, child) in group.choice.iter().enumerate() {
        let key = format!("{prefix}{index}");
        let (id, placed) = match child {
            p::GroupShapeChoiceChoice::Sp(s) => (
                s.nv_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                Some(Placed::Shape(s)),
            ),
            p::GroupShapeChoiceChoice::Pic(s) => (
                s.nv_pic_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                Some(Placed::Picture(s)),
            ),
            p::GroupShapeChoiceChoice::GraphicFrame(s) => (
                s.nv_graphic_frame_pr
                    .as_deref()
                    .and_then(|n| n.c_nv_pr.as_deref()),
                Some(Placed::Frame(s)),
            ),
            p::GroupShapeChoiceChoice::CxnSp(s) => (
                s.nv_cxn_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()),
                Some(Placed::Connector(s)),
            ),
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                let id = g.nv_grp_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref());
                let xfrm = g.grp_sp_pr.as_deref().and_then(|s| s.xfrm.as_deref());
                if let (Some(id), Some(xfrm)) = (id.and_then(|c| c.id), xfrm) {
                    out.insert(
                        id.to_string(),
                        Target {
                            key: key.clone(),
                            parts: Vec::new(),
                            rest: rest(
                                space,
                                xfrm.off.as_deref(),
                                xfrm.ext.as_deref(),
                                xfrm.rot.map(|r| r.0),
                            ),
                        },
                    );
                }
                let inner = xfrm.map_or(*space, |x| space.inside(x));
                walk(scope, g, &format!("{key}."), &inner, out);
                continue;
            }
            // Ink (`p:contentPart`) is drawn and animated as a shape: a behaviour targets it by
            // its id through `p:spTgt` or `p:inkTgt`. Its place is its own `p14:xfrm`.
            p::GroupShapeChoiceChoice::ContentPart(c) => {
                let id = c
                    .nv_content_part_pr
                    .as_deref()
                    .and_then(|n| n.c_nv_pr.as_deref())
                    .and_then(|c| c.id);
                if let (Some(id), Some(xfrm)) = (id, c.xfrm.as_deref()) {
                    out.insert(
                        id.to_string(),
                        Target {
                            key,
                            parts: Vec::new(),
                            rest: rest(
                                space,
                                xfrm.off.as_deref(),
                                xfrm.ext.as_deref(),
                                xfrm.rot.map(|r| r.0),
                            ),
                        },
                    );
                }
                continue;
            }
            // PowerPoint draws nothing for a `p14:contentPart`, so nothing of it plays.
            p::GroupShapeChoiceChoice::ContentPart14(_) => (None, None),
        };
        let (Some(id), Some(placed)) = (id.and_then(|c| c.id), placed) else {
            continue;
        };
        let Some(xfrm) = scope.transform(placed) else {
            continue;
        };
        let xfrm = xfrm.value;
        out.insert(
            id.to_string(),
            Target {
                key,
                parts: Vec::new(),
                rest: rest(
                    space,
                    xfrm.off.as_deref(),
                    xfrm.ext.as_deref(),
                    xfrm.rot.map(|r| r.0),
                ),
            },
        );
    }
}

fn rest(
    space: &Space,
    off: Option<&a::Point2D>,
    ext: Option<&a::PositiveSize2D>,
    rot: Option<i64>,
) -> Rest {
    let (x, y) = off.map_or((0.0, 0.0), |o| {
        (emu(o.x.map(|v| v.0)), emu(o.y.map(|v| v.0)))
    });
    let (w, h) = ext.map_or((0.0, 0.0), |e| {
        (emu(e.cx.map(|v| v.0)), emu(e.cy.map(|v| v.0)))
    });
    let (left, top) = (space.x(x), space.y(y));
    let (right, bottom) = (space.x(x + w), space.y(y + h));
    Rest {
        cx: (left + right) / 2.0 / EMU_PER_PX,
        cy: (top + bottom) / 2.0 / EMU_PER_PX,
        w: (right - left).abs() / EMU_PER_PX,
        h: (bottom - top).abs() / EMU_PER_PX,
        rot: rot.map_or(0.0, |r| r as f64 / 60_000.0),
    }
}

/// The boxes of a drawing's paragraph, word and letter groups, looked up by place: built once
/// for a position, so finding a target's groups costs a lookup per unit and not a scan of every
/// box (a text box of thousands of letters draws thousands of boxes).
pub(crate) struct BoxIndex<'b> {
    paragraphs: BTreeMap<(&'b str, usize), &'b TextRangeBox>,
    units: BTreeMap<(&'b str, usize, TextUnit, usize), Vec<&'b TextRangeBox>>,
}

impl<'b> BoxIndex<'b> {
    pub(crate) fn of(boxes: &'b [TextRangeBox]) -> Self {
        let mut paragraphs = BTreeMap::new();
        let mut units: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for b in boxes {
            match b.unit {
                None => {
                    paragraphs.insert((b.shape.as_str(), b.paragraph), b);
                }
                Some(TextUnitPlace { unit, index, .. }) => units
                    .entry((b.shape.as_str(), b.paragraph, unit, index))
                    .or_default()
                    .push(b),
            }
        }
        Self { paragraphs, units }
    }
}

/// The target `range` names, drawn by the paragraph groups of `boxes` it covers, in the shape
/// `shape` targets; `None` when the drawing holds none of its paragraphs.
pub(crate) fn range_target(
    range: &TextRange,
    shape: &Target,
    boxes: &BoxIndex<'_>,
) -> Option<Target> {
    if range.last < range.first {
        return None;
    }
    let key = shape.key.as_str();
    let covered = boxes
        .paragraphs
        .range((key, range.first)..=(key, range.last))
        .map(|(_, b)| *b);
    joined(covered)
}

/// The target drawn by `covered`, the first one's group its key, their boxes joined.
fn joined<'b>(mut covered: impl Iterator<Item = &'b TextRangeBox>) -> Option<Target> {
    let first = covered.next()?;
    let mut frame = first.frame;
    let mut parts = Vec::new();
    for b in covered {
        frame = frame.union(b.frame);
        parts.push(b.key.clone());
    }
    Some(Target {
        key: first.key.clone(),
        parts,
        rest: placed(frame, first),
    })
}

/// Where `frame`, in the layout px of the body `at` was drawn in, rests on the slide.
fn placed(frame: Rect, at: &TextRangeBox) -> Rest {
    let to_slide = at.to_page;
    let centre = to_slide.apply(Point::new(
        frame.x + frame.width / 2.0,
        frame.y + frame.height / 2.0,
    ));
    let (sx, sy) = to_slide.axis_scales();
    let [a, b, ..] = to_slide.matrix();
    Rest {
        cx: centre.x,
        cy: centre.y,
        w: frame.width * sx,
        h: frame.height * sy,
        rot: libm::atan2(b, a).to_degrees(),
    }
}

/// A shape's text as an effect played unit by unit counts it ([`typecore_text::units`]): by
/// paragraph, how many characters, and the characters of each word and each letter.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ShapeText {
    pub paragraphs: Vec<ParagraphUnits>,
}

impl ShapeText {
    /// How much there is to go through for its letters: one for each, and one for each paragraph.
    pub fn length(&self) -> usize {
        let letters = |p: &ParagraphUnits| p.letters.len() + 1;
        self.paragraphs.iter().map(letters).sum()
    }
}

/// One paragraph's units.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ParagraphUnits {
    /// The list level (`a:pPr@lvl`), from 0.
    pub level: usize,
    pub chars: usize,
    /// Each word's characters, in order.
    pub words: Vec<Range<usize>>,
    /// Each letter's characters, in order.
    pub letters: Vec<Range<usize>>,
}

impl ParagraphUnits {
    /// How many units of `unit` the paragraph holds.
    pub fn count(&self, unit: TextUnit) -> usize {
        self.of(unit).len()
    }

    /// The characters of each unit of `unit`, in order.
    pub fn of(&self, unit: TextUnit) -> &[Range<usize>] {
        match unit {
            TextUnit::Word => &self.words,
            TextUnit::Letter => &self.letters,
        }
    }
}

/// The text of the shape `spid` names on the slide at `index`, one of its own or one of its
/// layout's or master's it draws ([`Inherited`]), counted into units; `None` for a shape that is
/// not on the slide or holds no text body.
pub(crate) fn shape_text(deck: &Deck, index: usize, spid: &str) -> Option<ShapeText> {
    let slide = deck.slides.get(index)?;
    let (scope, c_sld, id) = match spid.split_once(':') {
        None => (Scope::slide(deck, index).ok()?, &slide.slide.c_sld, spid),
        Some((part, id)) => {
            let (m, l) = made_from(deck, slide)?;
            let master = &deck.masters[m];
            match part {
                LAYOUT => {
                    let scope = Scope::layout(deck, m, l).ok()?;
                    (scope, &master.layouts[l].layout.c_sld, id)
                }
                _ => (Scope::master(deck, m).ok()?, &master.master.c_sld, id),
            }
        }
    };
    let shape = target_shape(c_sld.as_deref()?.sp_tree.as_deref()?, id)?;
    let body = shape_text_body(&scope, shape).ok()??;
    let written = shape.tx_body.as_deref().map_or(&[][..], |b| &b.p[..]);
    let level = |index: usize| {
        let level = written.get(index)?.p_pr.as_deref()?.lvl?;
        usize::try_from(level).ok()
    };
    Some(ShapeText {
        paragraphs: body
            .paragraphs
            .iter()
            .enumerate()
            .map(|(index, p)| {
                let (text, each) = paragraph_chars(p);
                ParagraphUnits {
                    level: level(index).unwrap_or(0),
                    chars: text.len(),
                    words: units(&text, &each, TextUnit::Word),
                    letters: units(&text, &each, TextUnit::Letter),
                }
            })
            .collect(),
    })
}

/// The `p:cNvPr@id` of a shape tree's child.
fn id_of(child: &p::GroupShapeChoiceChoice) -> Option<i64> {
    let c_nv_pr = match child {
        p::GroupShapeChoiceChoice::Sp(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref()?,
        p::GroupShapeChoiceChoice::Pic(s) => s.nv_pic_pr.as_deref()?.c_nv_pr.as_deref()?,
        p::GroupShapeChoiceChoice::GraphicFrame(s) => {
            s.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref()?
        }
        p::GroupShapeChoiceChoice::CxnSp(s) => s.nv_cxn_sp_pr.as_deref()?.c_nv_pr.as_deref()?,
        p::GroupShapeChoiceChoice::GrpSp(g) => g.nv_grp_sp_pr.as_deref()?.c_nv_pr.as_deref()?,
        p::GroupShapeChoiceChoice::ContentPart(c) => {
            c.nv_content_part_pr.as_deref()?.c_nv_pr.as_deref()?
        }
        p::GroupShapeChoiceChoice::ContentPart14(_) => return None,
    };
    c_nv_pr.id
}

/// Whether `id` names something in `group` or in a group inside it.
pub(crate) fn holds(group: &p::GroupShape, id: i64) -> bool {
    group.choice.iter().any(|child| {
        id_of(child) == Some(id)
            || matches!(child, p::GroupShapeChoiceChoice::GrpSp(g) if holds(g, id))
    })
}

/// The boxes of the word or letter groups of `boxes` the units `unit` names cover in the shape
/// `shape` targets.
fn covered<'b>(
    unit: &'b UnitTarget,
    shape: &'b Target,
    boxes: &'b BoxIndex<'_>,
) -> impl Iterator<Item = &'b TextRangeBox> {
    let key = shape.key.as_str();
    unit.each()
        .filter_map(move |(paragraph, kind, index)| boxes.units.get(&(key, paragraph, kind, index)))
        .flatten()
        .copied()
}

/// The target of all the units `unit` names as one piece; `None` when the drawing holds none.
pub(crate) fn unit_target(
    unit: &UnitTarget,
    shape: &Target,
    boxes: &BoxIndex<'_>,
) -> Option<Target> {
    joined(covered(unit, shape, boxes))
}

/// The targets of the units `unit` names: one, or one a line; none when the drawing holds none.
pub(crate) fn unit_targets(unit: &UnitTarget, shape: &Target, boxes: &BoxIndex<'_>) -> Vec<Target> {
    if !unit.by_line {
        return unit_target(unit, shape, boxes).into_iter().collect();
    }
    let covered: Vec<&TextRangeBox> = covered(unit, shape, boxes).collect();
    // The boxes of a line's letters stand on one level.
    let on_a_line = |a: &&TextRangeBox, b: &&TextRangeBox| {
        a.paragraph == b.paragraph && a.frame.y == b.frame.y && a.frame.height == b.frame.height
    };
    covered
        .chunk_by(on_a_line)
        .filter_map(|line| joined(line.iter().copied()))
        .collect()
}

/// The id of the piece `n`, from 1, a target `id` of several lines has besides its first.
pub(crate) fn piece_id(id: &str, n: usize) -> String {
    format!("{id}/{n}")
}

/// The targets the id `id` names, by their own ids: one, or one a line.
pub(crate) fn pieces<'t>(
    targets: &'t BTreeMap<String, Target>,
    id: &str,
) -> impl Iterator<Item = (&'t str, &'t Target)> {
    // `/` stands before every character an id goes on with, so the pieces follow the first.
    targets
        .range::<str, _>((Bound::Included(id), Bound::Unbounded))
        .take_while(move |(k, _)| {
            k.strip_prefix(id)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
        .map(|(id, target)| (id.as_str(), target))
}

/// Whether `id` is one [`piece_id`] made.
pub(crate) fn is_piece(id: &str) -> bool {
    id.contains('/')
}

/// What the slide's names for the shapes of its layout and of its master start with.
const LAYOUT: &str = "layout";
const MASTER: &str = "master";

/// Whether the slide's name `id` for a shape names one of its own.
pub(crate) fn drawn_by_slide(id: &str) -> bool {
    !id.contains(':')
}

/// The master and the layout `slide` is made from, by their places in `deck`; `None` when it
/// names no layout of the deck.
pub(crate) fn made_from(deck: &Deck, slide: &Slide) -> Option<(usize, usize)> {
    deck.masters.iter().enumerate().find_map(|(m, master)| {
        let l = master.layouts.iter().position(|l| l.key == slide.layout)?;
        Some((m, l))
    })
}

/// The timings of the master and of the layout `slide` is made from.
pub(crate) fn timings_above<'d>(
    deck: &'d Deck,
    slide: &Slide,
) -> (Option<&'d p::SlideTiming>, Option<&'d p::SlideTiming>) {
    let Some((m, l)) = made_from(deck, slide) else {
        return (None, None);
    };
    let master = &deck.masters[m];
    (
        master.master.timing.as_deref(),
        master.layouts[l].layout.timing.as_deref(),
    )
}

/// What the slide at `index` shows of its layout's and its master's own shapes, for the effects
/// their timings play on it: the shapes drawn on the slide, keyed `layout:<id>` and
/// `master:<id>`, and for each part the slide's target each of its shape ids stands for (its own
/// key for a shape the part draws, the slide's placeholder for a placeholder the slide fills).
#[derive(Default)]
pub(crate) struct Inherited {
    pub targets: BTreeMap<String, Target>,
    pub layout: BTreeMap<String, String>,
    pub master: BTreeMap<String, String>,
}

/// The `p:ph` of a shape tree's child, and its `p:cNvPr@id`.
fn placeholder_of(child: &p::GroupShapeChoiceChoice) -> Option<(i64, &p::Placeholder)> {
    let nv_pr = match child {
        p::GroupShapeChoiceChoice::Sp(s) => s.nv_sp_pr.as_deref()?.nv_pr.as_deref()?,
        p::GroupShapeChoiceChoice::Pic(s) => s.nv_pic_pr.as_deref()?.nv_pr.as_deref()?,
        p::GroupShapeChoiceChoice::GraphicFrame(s) => {
            s.nv_graphic_frame_pr.as_deref()?.nv_pr.as_deref()?
        }
        _ => return None,
    };
    Some((id_of(child)?, nv_pr.ph.as_deref()?))
}

/// The id of the slide's placeholder standing for `ph`: the one of the same index, else the one
/// of the same type.
fn slide_placeholder(slide: &p::GroupShape, ph: &p::Placeholder) -> Option<i64> {
    let placeholders: Vec<(i64, &p::Placeholder)> =
        slide.choice.iter().filter_map(placeholder_of).collect();
    placeholders
        .iter()
        .find(|(_, own)| ph.idx.is_some() && own.idx == ph.idx)
        .or_else(|| {
            placeholders
                .iter()
                .find(|(_, own)| own.type_.is_some() && own.type_ == ph.type_)
        })
        .map(|(id, _)| *id)
}

/// What the slide at `index` shows of its layout and master ([`Inherited`]); `None` when the
/// slide names no layout of the deck.
pub(crate) fn inherited(deck: &Deck, index: usize) -> Option<Inherited> {
    let slide = deck.slides.get(index)?;
    let (m, l) = made_from(deck, slide)?;
    let master = &deck.masters[m];
    let layout = &master.layouts[l];
    let own_tree = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref());
    let empty = p::GroupShape::default();
    let own_tree = own_tree.unwrap_or(&empty);
    let shows_master = slide.slide.show_master_sp.unwrap_or(true);
    let placeholders_animate = slide.slide.show_master_ph_anim.unwrap_or(true);
    let mut out = Inherited::default();
    let parts = [
        (
            LAYOUT,
            shows_master,
            Scope::layout(deck, m, l).ok(),
            layout.layout.c_sld.as_deref(),
            &layout.key,
        ),
        (
            MASTER,
            shows_master && layout.layout.show_master_sp.unwrap_or(true),
            Scope::master(deck, m).ok(),
            master.master.c_sld.as_deref(),
            &master.key,
        ),
    ];
    for (name, shown, scope, c_sld, key) in parts {
        let (Some(scope), Some(tree)) = (scope, c_sld.and_then(|c| c.sp_tree.as_deref())) else {
            continue;
        };
        let mut drawn = BTreeMap::new();
        if shown {
            walk(
                &scope,
                tree,
                &format!("{key}/"),
                &Space::IDENTITY,
                &mut drawn,
            );
        }
        let map = if name == LAYOUT {
            &mut out.layout
        } else {
            &mut out.master
        };
        let placeholders: BTreeMap<String, &p::Placeholder> = tree
            .choice
            .iter()
            .filter_map(placeholder_of)
            .map(|(id, ph)| (id.to_string(), ph))
            .collect();
        for (id, ph) in &placeholders {
            if placeholders_animate && let Some(own) = slide_placeholder(own_tree, ph) {
                map.insert(id.clone(), own.to_string());
            }
        }
        // A placeholder of a layout or a master is a template, never drawn on the slide.
        for (id, target) in drawn {
            if placeholders.contains_key(&id) {
                continue;
            }
            let named = format!("{name}:{id}");
            map.insert(id, named.clone());
            out.targets.insert(named, target);
        }
    }
    Some(out)
}
