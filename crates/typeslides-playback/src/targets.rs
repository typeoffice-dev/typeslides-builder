//! The shapes a slide's effects target: the key of the group that draws each one, made as
//! `typeslides-render` makes it (`<slide key>/<index>`, a group's children `<key>.<index>`,
//! every child counted, hidden ones too), and the box it rests in on the slide, which the
//! formulas read as `#ppt_x`, `#ppt_y`, `#ppt_w`, `#ppt_h` and `#ppt_r`.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Bound, Range};

use typecore_draw::{Point, Rect};
use typecore_model::schema::a;
use typecore_ooxml::value::Value;
use typecore_text::units::{TextUnit, paragraph_chars, units};
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_render::{GraphicPartBox, TextRangeBox, TextUnitPlace};
use typeslides_text::applied::shape_text_body;

use crate::graphic::{GraphicTarget, PartIndex};
use crate::timeline::{Copies, TextRange, UnitTarget};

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

/// The most groups the targets of one position are drawn by, those of each target counted: four
/// times the letters the effects of a slide are copied for. The busiest slide of the decks measured
/// names 9 ranges of paragraphs, 3 of characters and 14 parts of charts.
pub(crate) const MAX_GROUPS: usize = 1 << 17;

/// What is left of an amount.
struct Left {
    units: usize,
    /// Whether more was asked for than there was.
    spent: bool,
}

impl Left {
    fn of(units: usize) -> Self {
        Self {
            units,
            spent: false,
        }
    }

    /// Takes `units`; `false` when there are not as many left, and from then on.
    fn take(&mut self, units: usize) -> bool {
        match self.units.checked_sub(units).filter(|_| !self.spent) {
            Some(left) => self.units = left,
            None => self.spent = true,
        }
        !self.spent
    }
}

/// The groups the paragraphs, words and letters of a slide's texts and the parts of its charts are
/// drawn in, looked up by place: built once for a position, so finding a target's groups costs a
/// lookup per unit and not a scan of every box (a text box of thousands of letters draws thousands
/// of boxes).
///
/// The targets of the position are found out of one amount ([`MAX_GROUPS`]): ranges that lie one
/// over another each cover the paragraphs they share.
pub(crate) struct Groups<'b> {
    paragraphs: BTreeMap<(&'b str, usize), &'b TextRangeBox>,
    units: BTreeMap<(&'b str, usize, TextUnit, usize), Vec<&'b TextRangeBox>>,
    parts: PartIndex<'b>,
    left: Left,
    /// What the effects on the ranges of characters found so far play on, line by line.
    played: Copies,
}

/// The targets the units an effect names are drawn as ([`Groups::units`]).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Pieces {
    /// One, or one a line; none where the drawing holds none of the units.
    pub targets: Vec<Target>,
    /// Whether the units of several lines are one target because the effects on each line would be
    /// more than the playback copies.
    pub as_one: bool,
}

impl<'b> Groups<'b> {
    /// The groups the slide at rest draws `parts` in.
    pub(crate) fn of(parts: DrawnParts<'b>) -> Self {
        let mut paragraphs = BTreeMap::new();
        let mut units: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for b in parts.text {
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
        Self {
            paragraphs,
            units,
            parts: PartIndex::of(parts.graphic),
            left: Left::of(MAX_GROUPS),
            played: Copies::default(),
        }
    }

    /// Whether the targets asked for are drawn by more groups than a position's may be: none is
    /// found from then on.
    pub(crate) fn spent(&self) -> bool {
        self.left.spent
    }

    /// The target `range` names in `text`, the text of the shape `shape` targets, drawn by the
    /// paragraph groups it covers; `None` when the drawing holds none of its paragraphs.
    pub(crate) fn range(&mut self, range: &TextRange, shape: &Target) -> Option<Target> {
        if range.last < range.first {
            return None;
        }
        let key = shape.key.as_str();
        let covered = self
            .paragraphs
            .range((key, range.first)..=(key, range.last))
            .map(|(_, b)| *b);
        joined(&counted(covered, &mut self.left))
    }

    /// The targets `target` names, drawn by the word or letter groups it covers in the shape `shape`
    /// targets: one a line where each line plays about its own middle, else one.
    pub(crate) fn units(&mut self, target: &UnitTarget, shape: &Target) -> Pieces {
        let named = target.units.iter().map(|(_, _, indices)| indices.len());
        if !self.left.take(named.sum()) {
            return Pieces::default();
        }
        let key = shape.key.as_str();
        let covered = target
            .each()
            .filter_map(|(paragraph, kind, index)| self.units.get(&(key, paragraph, kind, index)))
            .flatten()
            .copied();
        let covered = counted(covered, &mut self.left);
        let as_one = |as_one| Pieces {
            targets: joined(&covered).into_iter().collect(),
            as_one,
        };
        let lines = covered.chunk_by(on_a_line).count();
        if !target.by_line || lines < 2 {
            return as_one(false);
        }
        let Some(played) = self.played.on_each(target.named, lines) else {
            return as_one(true);
        };
        self.played = played;
        Pieces {
            targets: covered.chunk_by(on_a_line).filter_map(joined).collect(),
            as_one: false,
        }
    }

    /// The target `part` names in the frame `shape` targets, drawn by the groups of the chart's
    /// points or of its background; `None` when the drawing keys none of it.
    pub(crate) fn part(&mut self, part: &GraphicTarget, shape: &Target) -> Option<Target> {
        let covered = self.parts.named(&shape.key, part);
        if !self.left.take(covered.len()) {
            return None;
        }
        let (first, others) = covered.split_first()?;
        Some(Target {
            key: first.key.clone(),
            parts: others.iter().map(|b| b.key.clone()).collect(),
            rest: shape.rest,
        })
    }
}

/// Whether the letters drawn in `a` and in `b` stand on one line: its boxes stand on one level.
fn on_a_line(a: &&TextRangeBox, b: &&TextRangeBox) -> bool {
    a.paragraph == b.paragraph && a.frame.y == b.frame.y && a.frame.height == b.frame.height
}

/// The groups `covered`, each taken off what is `left`; none when that is spent before the last.
fn counted<'b>(
    covered: impl Iterator<Item = &'b TextRangeBox>,
    left: &mut Left,
) -> Vec<&'b TextRangeBox> {
    let covered = covered.take_while(|_| left.take(1)).collect();
    match left.spent {
        true => Vec::new(),
        false => covered,
    }
}

/// The target drawn by `covered`, the first one's group its key, their boxes joined.
fn joined(covered: &[&TextRangeBox]) -> Option<Target> {
    let (first, others) = covered.split_first()?;
    let frame = others.iter().fold(first.frame, |all, b| all.union(b.frame));
    Some(Target {
        key: first.key.clone(),
        parts: others.iter().map(|b| b.key.clone()).collect(),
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

/// Whose shape tree holds a shape a slide draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Holder {
    Slide,
    Layout,
    Master,
}

/// The shapes of one part by `p:cNvPr@id`, the first of each, and what their texts resolve in.
struct Shapes<'d> {
    scope: Scope<'d>,
    by_id: BTreeMap<i64, &'d p::Shape>,
}

impl<'d> Shapes<'d> {
    fn of(deck: &'d Deck, index: usize, holder: Holder) -> Option<Self> {
        let slide = deck.slides.get(index)?;
        let (scope, c_sld) = match holder {
            Holder::Slide => (Scope::slide(deck, index).ok()?, &slide.slide.c_sld),
            Holder::Layout | Holder::Master => {
                let (m, l) = made_from(deck, slide)?;
                let master = &deck.masters[m];
                if holder == Holder::Layout {
                    let scope = Scope::layout(deck, m, l).ok()?;
                    (scope, &master.layouts[l].layout.c_sld)
                } else {
                    (Scope::master(deck, m).ok()?, &master.master.c_sld)
                }
            }
        };
        let mut by_id = BTreeMap::new();
        shapes_in(c_sld.as_deref()?.sp_tree.as_deref()?, &mut by_id);
        Some(Self { scope, by_id })
    }
}

/// Puts the shapes of `group` and of the groups inside it into `out`, each id's first.
fn shapes_in<'d>(group: &'d p::GroupShape, out: &mut BTreeMap<i64, &'d p::Shape>) {
    for child in &group.choice {
        match child {
            p::GroupShapeChoiceChoice::Sp(shape) => {
                if let Some(id) = id_of(child) {
                    out.entry(id).or_insert(shape);
                }
            }
            p::GroupShapeChoiceChoice::GrpSp(group) => shapes_in(group, out),
            _ => {}
        }
    }
}

/// The texts of the shapes a slide draws, its own and those of its layout and its master
/// ([`Inherited`]), counted into units: each shape is found by its id, not looked for among the
/// others.
pub(crate) struct Texts<'d> {
    deck: &'d Deck,
    index: usize,
    shapes: BTreeMap<Holder, Option<Shapes<'d>>>,
}

impl<'d> Texts<'d> {
    /// The texts on the slide at `index` of `deck`.
    pub(crate) fn new(deck: &'d Deck, index: usize) -> Self {
        Self {
            deck,
            index,
            shapes: BTreeMap::new(),
        }
    }

    /// The text of the shape the slide knows by `spid`; `None` for one that is not on the slide or
    /// holds no text body.
    pub(crate) fn of(&mut self, spid: &str) -> Option<ShapeText> {
        let (holder, id) = match spid.split_once(':') {
            None => (Holder::Slide, spid),
            Some((LAYOUT, id)) => (Holder::Layout, id),
            Some((_, id)) => (Holder::Master, id),
        };
        let id: i64 = id.parse().ok()?;
        let shapes = self
            .shapes
            .entry(holder)
            .or_insert_with(|| Shapes::of(self.deck, self.index, holder));
        let shapes = shapes.as_ref()?;
        shape_text(&shapes.scope, shapes.by_id.get(&id)?)
    }
}

/// The text of `shape`, which resolves in `scope`, counted into units.
fn shape_text(scope: &Scope<'_>, shape: &p::Shape) -> Option<ShapeText> {
    let body = shape_text_body(scope, shape).ok()??;
    let written = shape.tx_body.as_deref().map_or(&[][..], |b| &b.p[..]);
    let level = |index: usize| {
        let level = written.get(index)?.p_pr.as_deref()?.lvl?;
        usize::try_from(level).ok()
    };
    let paragraphs = body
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
        .collect();
    Some(ShapeText { paragraphs })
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

/// The ids of everything in `group` and in the groups inside it.
pub(crate) fn ids_in(group: &p::GroupShape) -> BTreeSet<i64> {
    fn walk(group: &p::GroupShape, out: &mut BTreeSet<i64>) {
        for child in &group.choice {
            out.extend(id_of(child));
            if let p::GroupShapeChoiceChoice::GrpSp(group) = child {
                walk(group, out);
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(group, &mut out);
    out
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

/// The placeholders of a slide by what those of its layout and master are matched with: the first
/// one of each index and the first one of each type.
struct Filled {
    by_index: BTreeMap<i64, i64>,
    by_type: BTreeMap<String, i64>,
}

impl Filled {
    fn of(slide: &p::GroupShape) -> Self {
        let mut out = Self {
            by_index: BTreeMap::new(),
            by_type: BTreeMap::new(),
        };
        for (id, own) in slide.choice.iter().filter_map(placeholder_of) {
            if let Some(index) = own.idx {
                out.by_index.entry(index).or_insert(id);
            }
            if let Some(kind) = &own.type_ {
                out.by_type.entry(kind.format()).or_insert(id);
            }
        }
        out
    }

    /// The id of the slide's placeholder standing for `ph`: the one of the same index, else the one
    /// of the same type.
    fn standing_for(&self, ph: &p::Placeholder) -> Option<i64> {
        ph.idx
            .and_then(|index| self.by_index.get(&index))
            .or_else(|| self.by_type.get(&ph.type_.as_ref()?.format()))
            .copied()
    }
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
    let filled = Filled::of(own_tree);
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
            if placeholders_animate && let Some(own) = filled.standing_for(ph) {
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
