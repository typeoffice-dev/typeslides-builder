//! The element difference between two builds (`docs/design/deck-inputs.md`, 「두 빌드의 요소
//! 차이」): slides are paired by key, the shape-tree elements of a slide by key and then by
//! creation ID, and each pair is compared in tier B's canonical form, element by element. A
//! slide whose hash is the same in both builds is not read, so the work grows with the slides
//! that differ.
//!
//! An element's paths are relative to the element (`spPr/xfrm/off@x`, `txBody/p[1]/r/t#text`);
//! a chart, extended chart or diagram the element shows is compared as part of it, under
//! `chart/`, `chartex/` and `diagram/`, and each part a chart or a diagram relates under the
//! name of its root element there (`chart/themeOverride/clrScheme/...`). A chart's workbook
//! and a diagram's drawing are not compared: the chart's own part holds the values it draws,
//! and the drawing is laid out from the diagram's data and definitions. A shape number another
//! element refers to (a connector's ends) is compared as the element it numbers, so numbers
//! moving with the elements around them make no difference.

mod hash;

pub(crate) use hash::{HashBasis, same_drawn, slide_hash};
pub(super) use hash::{Hashing, target};
use typecore_doc::Built;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use typecore_model::assets::AssetId;
use typecore_model::ids::ELEMENT_CREATION_ID_URI;
use typecore_model::parts::{Chart, Diagram, ExtendedChart, ThemeOverride};
use typecore_model::relationship::{ProductTarget, RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::{Choice, Element as _, Writer};
use typecore_registry::Source;
use typecore_registry::sites::{ShapeSite, Sites};
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::references::SHAPE_REFERENCES;
use typeslides_model::schema::{p, p188};
use typeslides_registry::kinds::SLIDE;

use super::canonical::{Element, canonicalise, read_element};
use super::xml::{compare_own, plain_segments};
use crate::{DeckModel, EmuBox};
use typecore_doc::{Difference, FieldPath, ValueOrigin};

/// What changed from one build of a deck to another.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DeckDiff {
    /// The slide keys of each build in order, when the orders differ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<SlideOrder>,
    /// Every slide with a difference: the second build's in its order, then those only the
    /// first build has, in its order.
    pub slides: Vec<SlideDiff>,
    /// How many slides both builds have were compared: those whose hashes differ.
    pub compared: usize,
}

/// The slide keys of the two builds, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SlideOrder {
    pub before: Vec<String>,
    pub after: Vec<String>,
}

/// What changed on one slide.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct SlideDiff {
    /// The slide's key.
    pub slide: String,
    pub change: SlideChange,
    /// The elements only the second build has.
    pub added: Vec<ElementName>,
    /// The elements only the first build has.
    pub removed: Vec<ElementName>,
    /// The elements both builds have that differ or moved.
    pub changed: Vec<ElementDiff>,
    /// What differs outside the slide's elements: its own properties, background,
    /// transition and timing, its theme override under `themeOverride/`, its comments under
    /// `comments/` and `legacyComments/`, and its notes under `notes/`; paths relative to the
    /// slide.
    pub fields: Vec<FieldChange>,
}

impl SlideDiff {
    /// Whether anything on the slide differs.
    fn differs(&self) -> bool {
        !(self.added.is_empty()
            && self.removed.is_empty()
            && self.changed.is_empty()
            && self.fields.is_empty())
    }
}

/// Whether a slide is in both builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SlideChange {
    /// Only the second build has it.
    Added,
    /// Only the first build has it.
    Removed,
    /// Both have it.
    Changed,
}

/// A shape-tree element of a slide, as one build has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ElementName {
    /// Its JSX key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Its `a16:creationId`, the identifier made from its provenance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Its element path in the evaluated tree; an element a library call expanded to has the
    /// call's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    /// Where it was written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// The component it was written as, or the element's local name (`sp`, `pic`) where no
    /// source states it.
    pub component: String,
    /// Its place in the shape tree: indices into the tree's children, then a group's.
    pub location: Vec<usize>,
}

/// One element both builds have, and how it differs.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ElementDiff {
    pub before: ElementName,
    pub after: ElementName,
    /// Where it moved, when its group or its order among the elements both builds have
    /// beside it changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved: Option<Moved>,
    /// What differs, by path relative to the element.
    pub fields: Vec<FieldChange>,
}

/// An element's move: the group it stands in on each side (none for the shape tree itself),
/// by its location, and its index there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Moved {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_before: Option<Vec<usize>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_after: Option<Vec<usize>>,
    pub index_before: usize,
    pub index_after: usize,
}

/// One field that differs: its path, the value of the first build and the value of the
/// second, and where the second build's value came from, when the sources were read.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FieldChange {
    #[serde(flatten)]
    pub difference: Difference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<ValueOrigin>,
}

/// The element difference from `a` to `b`: for each slide key both builds have, the
/// elements added, removed and changed; the slides only one has, with all their elements;
/// and the slide order where it differs. A slide whose hash is the same in both is not
/// compared.
pub fn deck_diff(a: &Built, b: &Built) -> DeckDiff {
    let (a_model, b_model) = (DeckModel::of(a), DeckModel::of(b));
    let keys = |model: &DeckModel| -> Vec<String> {
        model.deck.slides.iter().map(|s| s.key.clone()).collect()
    };
    let (before, after) = (keys(a_model), keys(b_model));
    let order = (before != after).then(|| SlideOrder {
        before: before.clone(),
        after: after.clone(),
    });
    let index_of = |keys: &[String]| -> BTreeMap<String, usize> {
        keys.iter()
            .enumerate()
            .map(|(i, k)| (k.clone(), i))
            .collect()
    };
    let in_a = index_of(&before);
    let in_b: BTreeSet<&String> = after.iter().collect();
    let mut slides = Vec::new();
    let mut compared = 0;
    for (j, key) in after.iter().enumerate() {
        match in_a.get(key) {
            Some(&i) => {
                if same_hash((a, i), (b, j)) {
                    continue;
                }
                compared += 1;
                let diff = slide_diff((a, a_model, i), (b, b_model, j));
                slides.extend(diff.differs().then_some(diff));
            }
            None => slides.push(one_sided((b, b_model, j), SlideChange::Added)),
        }
    }
    for (i, key) in before.iter().enumerate() {
        if !in_b.contains(key) {
            slides.push(one_sided((a, a_model, i), SlideChange::Removed));
        }
    }
    DeckDiff {
        order,
        slides,
        compared,
    }
}

/// What [`deck_diff`] tells of the slide keyed `slide` alone, reading no other slide; none where
/// neither build has it, or nothing on it differs.
pub fn slide_difference(a: &Built, b: &Built, slide: &str) -> Option<SlideDiff> {
    let (a_model, b_model) = (DeckModel::of(a), DeckModel::of(b));
    let at = |built: &Built| built.parts.position(SLIDE, slide);
    match (at(a), at(b)) {
        (Some(i), Some(j)) if same_hash((a, i), (b, j)) => None,
        (Some(i), Some(j)) => {
            let diff = slide_diff((a, a_model, i), (b, b_model, j));
            diff.differs().then_some(diff)
        }
        (None, Some(j)) => Some(one_sided((b, b_model, j), SlideChange::Added)),
        (Some(i), None) => Some(one_sided((a, a_model, i), SlideChange::Removed)),
        (None, None) => None,
    }
}

/// Whether two slides are the same slide by the hashes of what was built of them.
fn same_hash((a, i): (&Built, usize), (b, j): (&Built, usize)) -> bool {
    a.parts.hash_at(i).is_some() && a.parts.hash_at(i) == b.parts.hash_at(j)
}

/// A slide only one of the builds has, with all its elements.
fn one_sided((built, model, slide): (&Built, &DeckModel, usize), change: SlideChange) -> SlideDiff {
    let names = entries_in(&model.deck, &built.sites, slide);
    let names = names.into_iter().map(|entry| entry.name).collect();
    let (added, removed) = match change {
        SlideChange::Removed => (Vec::new(), names),
        SlideChange::Added | SlideChange::Changed => (names, Vec::new()),
    };
    SlideDiff {
        slide: model.deck.slides[slide].key.clone(),
        change,
        added,
        removed,
        changed: Vec::new(),
        fields: Vec::new(),
    }
}

/// The elements of the slide keyed `slide` that `a` and `b` both have, paired as [`deck_diff`]
/// pairs them, in `b`'s order; none where one of the builds does not have the slide.
pub fn paired_elements(a: &Built, b: &Built, slide: &str) -> Vec<(ElementName, ElementName)> {
    fn entries<'d>(built: &'d Built, slide: &str) -> Vec<Entry<'d>> {
        let deck = &DeckModel::of(built).deck;
        let index = deck.slides.iter().position(|s| s.key == slide);
        index.map_or_else(Vec::new, |index| entries_in(deck, &built.sites, index))
    }
    let (a, b) = (entries(a, slide), entries(b, slide));
    pair(&a, &b)
        .into_iter()
        .map(|(x, y)| (a[x].name.clone(), b[y].name.clone()))
        .collect()
}

/// The key of each element of `built`'s slides that has a key and a creation ID, by the ID: the
/// keys a returned PPTX's elements take ([`crate::import_against`]).
pub(crate) fn creation_keys(built: &Built) -> BTreeMap<String, String> {
    let deck = &DeckModel::of(built).deck;
    (0..deck.slides.len())
        .flat_map(|s| entries_in(deck, &built.sites, s))
        .filter_map(|e| Some((e.name.id?, e.name.key?)))
        .collect()
}

/// The frame the element at `location` of the shape tree of slide `slide` states
/// (`a:xfrm`, a group's `a:xfrm` in the group's own space), in EMU.
pub fn element_frame(model: &DeckModel, slide: usize, location: &[usize]) -> Option<EmuBox> {
    let (last, groups) = location.split_last()?;
    let mut group = tree(&model.deck, slide)?;
    for i in groups {
        match group.choice.get(*i)? {
            p::GroupShapeChoiceChoice::GrpSp(g) => group = g,
            _ => return None,
        }
    }
    let frame = |off: Option<&a::Point2D>, ext: Option<&a::PositiveSize2D>| {
        let (off, ext) = (off?, ext?);
        Some(EmuBox {
            x: off.x?.0,
            y: off.y?.0,
            w: ext.cx?.0,
            h: ext.cy?.0,
        })
    };
    let xfrm =
        |x: Option<&a::Transform2D>| x.and_then(|x| frame(x.off.as_deref(), x.ext.as_deref()));
    match group.choice.get(*last)? {
        p::GroupShapeChoiceChoice::Sp(s) => xfrm(s.sp_pr.as_deref()?.xfrm.as_deref()),
        p::GroupShapeChoiceChoice::Pic(pic) => xfrm(pic.sp_pr.as_deref()?.xfrm.as_deref()),
        p::GroupShapeChoiceChoice::CxnSp(c) => xfrm(c.sp_pr.as_deref()?.xfrm.as_deref()),
        p::GroupShapeChoiceChoice::GraphicFrame(f) => xfrm(f.xfrm.as_deref()),
        p::GroupShapeChoiceChoice::GrpSp(g) => {
            let x = g.grp_sp_pr.as_deref()?.xfrm.as_deref()?;
            frame(x.off.as_deref(), x.ext.as_deref())
        }
        p::GroupShapeChoiceChoice::ContentPart(_) | p::GroupShapeChoiceChoice::ContentPart14(_) => {
            None
        }
    }
}

/// A shape-tree element of a slide with what names it.
pub(crate) struct Entry<'d> {
    pub(crate) element: &'d p::GroupShapeChoiceChoice,
    /// The index among the entries of the group it stands in, if any.
    pub(crate) parent: Option<usize>,
    pub(crate) name: ElementName,
}

/// The shape tree of a slide.
fn tree(deck: &Deck, slide: usize) -> Option<&p::GroupShape> {
    deck.slides
        .get(slide)?
        .slide
        .c_sld
        .as_deref()?
        .sp_tree
        .as_deref()
}

/// Every element of the shape tree of slide `slide`, groups before their members, each named
/// by the site the build recorded at its location. The sites are taken only where every group
/// holds as many as the model does: alternate content counts as an entry among the sites and
/// is kept whole in the model, so the locations would name other elements.
pub(crate) fn entries_in<'d>(deck: &'d Deck, sites: &'d Sites, slide: usize) -> Vec<Entry<'d>> {
    let Some(tree) = tree(deck, slide) else {
        return Vec::new();
    };
    let sites: BTreeMap<&[usize], &ShapeSite> = sites
        .unit_run(slide)
        .iter()
        .map(|s| (s.location.as_slice(), s))
        .collect();
    let trusted = counts_agree(tree, &mut Vec::new(), &sites);
    let mut out = Vec::new();
    walk(
        tree,
        &mut Vec::new(),
        None,
        trusted.then_some(&sites),
        &mut out,
    );
    out
}

/// Whether the sites hold exactly one site for each element of `group` at `at`, its groups'
/// members included.
fn counts_agree(
    group: &p::GroupShape,
    at: &mut Vec<usize>,
    sites: &BTreeMap<&[usize], &ShapeSite>,
) -> bool {
    let held = sites
        .keys()
        .filter(|l| l.len() == at.len() + 1 && l.starts_with(at))
        .count();
    if held != group.choice.len() {
        return false;
    }
    group.choice.iter().enumerate().all(|(i, child)| {
        at.push(i);
        let agree = match child {
            p::GroupShapeChoiceChoice::GrpSp(g) => counts_agree(g, at, sites),
            _ => true,
        };
        at.pop();
        agree
    })
}

fn walk<'d>(
    group: &'d p::GroupShape,
    at: &mut Vec<usize>,
    parent: Option<usize>,
    sites: Option<&BTreeMap<&[usize], &ShapeSite>>,
    out: &mut Vec<Entry<'d>>,
) {
    for (i, child) in group.choice.iter().enumerate() {
        at.push(i);
        let site = sites.and_then(|s| s.get(at.as_slice()));
        let name = ElementName {
            key: site.and_then(|s| s.site.element.as_ref()?.key.clone()),
            id: c_nv_pr(child).and_then(creation_id),
            element: site.and_then(|s| Some(s.site.element.as_ref()?.path.to_string())),
            source: site.and_then(|s| s.site.source.clone()),
            component: site.map_or_else(|| local_name(child).to_string(), |s| s.component.clone()),
            location: at.clone(),
        };
        out.push(Entry {
            element: child,
            parent,
            name,
        });
        if let p::GroupShapeChoiceChoice::GrpSp(g) = child {
            let me = out.len() - 1;
            walk(g, at, Some(me), sites, out);
        }
        at.pop();
    }
}

/// The local name of a shape-tree element.
fn local_name(child: &p::GroupShapeChoiceChoice) -> &'static str {
    match child {
        p::GroupShapeChoiceChoice::Sp(_) => "sp",
        p::GroupShapeChoiceChoice::GrpSp(_) => "grpSp",
        p::GroupShapeChoiceChoice::GraphicFrame(_) => "graphicFrame",
        p::GroupShapeChoiceChoice::CxnSp(_) => "cxnSp",
        p::GroupShapeChoiceChoice::Pic(_) => "pic",
        p::GroupShapeChoiceChoice::ContentPart(_) | p::GroupShapeChoiceChoice::ContentPart14(_) => {
            "contentPart"
        }
    }
}

/// The `p:cNvPr` of a shape-tree element, where it has one.
pub(crate) fn c_nv_pr(child: &p::GroupShapeChoiceChoice) -> Option<&a::NonVisualDrawingProps> {
    match child {
        p::GroupShapeChoiceChoice::Sp(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::GrpSp(g) => g.nv_grp_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::GraphicFrame(f) => {
            f.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref()
        }
        p::GroupShapeChoiceChoice::CxnSp(c) => c.nv_cxn_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::Pic(pic) => pic.nv_pic_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::ContentPart(_) | p::GroupShapeChoiceChoice::ContentPart14(_) => {
            None
        }
    }
}

/// The `a16:creationId` a `p:cNvPr` holds.
pub(crate) fn creation_id(c_nv_pr: &a::NonVisualDrawingProps) -> Option<String> {
    c_nv_pr
        .ext_lst
        .as_deref()?
        .ext
        .iter()
        .filter(|e| e.uri.as_deref() == Some(ELEMENT_CREATION_ID_URI))
        .find_map(|e| e.creation_id.as_deref()?.id.clone())
}

/// The name a shape number of a slide stands for in a comparison: its element's key, else
/// its creation ID, else its location.
fn number_names(entries: &[Entry<'_>]) -> BTreeMap<String, String> {
    entries
        .iter()
        .filter_map(|e| {
            let number = c_nv_pr(e.element)?.id?;
            let name = match (&e.name.key, &e.name.id) {
                (Some(key), _) => format!("key:{key}"),
                (None, Some(id)) => format!("id:{id}"),
                (None, None) => format!(
                    "at:{}",
                    e.name
                        .location
                        .iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join(".")
                ),
            };
            Some((number.to_string(), name))
        })
        .collect()
}

/// One side of a slide comparison.
struct Side<'d> {
    deck: &'d Deck,
    rels: &'d [Relationship],
    numbers: BTreeMap<String, String>,
}

fn slide_diff(
    (a, a_model, i): (&Built, &DeckModel, usize),
    (b, b_model, j): (&Built, &DeckModel, usize),
) -> SlideDiff {
    let (ea, eb) = (
        entries_in(&a_model.deck, &a.sites, i),
        entries_in(&b_model.deck, &b.sites, j),
    );
    let left = Side {
        deck: &a_model.deck,
        rels: &a_model.deck.slides[i].rels,
        numbers: number_names(&ea),
    };
    let right = Side {
        deck: &b_model.deck,
        rels: &b_model.deck.slides[j].rels,
        numbers: number_names(&eb),
    };
    let pairs = pair(&ea, &eb);
    let paired_a: BTreeMap<usize, usize> = pairs.iter().copied().collect();
    let paired_b: BTreeMap<usize, usize> = pairs.iter().map(|(x, y)| (*y, *x)).collect();
    let moved = moves(&ea, &eb, &pairs);
    let mut changed = Vec::new();
    for &(x, y) in &pairs {
        let mut differences = Vec::new();
        compare_entries(
            &left,
            ea[x].element,
            &right,
            eb[y].element,
            &mut differences,
        );
        let mv = moved.get(&y).cloned();
        if !differences.is_empty() || mv.is_some() {
            changed.push(ElementDiff {
                before: ea[x].name.clone(),
                after: eb[y].name.clone(),
                moved: mv,
                fields: differences
                    .into_iter()
                    .map(|difference| FieldChange {
                        difference,
                        origin: None,
                    })
                    .collect(),
            });
        }
    }
    let mut fields = Vec::new();
    compare_slides(
        &left,
        &a_model.deck.slides[i],
        &right,
        &b_model.deck.slides[j],
        &mut fields,
    );
    SlideDiff {
        slide: b_model.deck.slides[j].key.clone(),
        change: SlideChange::Changed,
        added: (0..eb.len())
            .filter(|y| !paired_b.contains_key(y))
            .map(|y| eb[y].name.clone())
            .collect(),
        removed: (0..ea.len())
            .filter(|x| !paired_a.contains_key(x))
            .map(|x| ea[x].name.clone())
            .collect(),
        changed,
        fields: fields
            .into_iter()
            .map(|difference| FieldChange {
                difference,
                origin: None,
            })
            .collect(),
    }
}

/// What names an element in one pairing stage.
type Namer = fn(&Entry<'_>) -> Option<String>;

/// The elements of `a` and `b` that are one element: first those of one key, each key held
/// once on its side, then those of one creation ID among the rest, then those of one shape
/// number (`p:cNvPr@id`) where one of the two has no creation ID: an imported module's element
/// is named by its shape number (`docs/design/model.md`, 「식별자」), which PowerPoint keeps.
/// Two elements that both have creation IDs, and different ones, are two elements whatever
/// their numbers.
fn pair(a: &[Entry<'_>], b: &[Entry<'_>]) -> Vec<(usize, usize)> {
    fn once(
        entries: &[Entry<'_>],
        name: impl Fn(&Entry<'_>) -> Option<String>,
        taken: &BTreeSet<usize>,
    ) -> BTreeMap<String, usize> {
        let mut seen: BTreeMap<String, Option<usize>> = BTreeMap::new();
        for (i, e) in entries.iter().enumerate() {
            if taken.contains(&i) {
                continue;
            }
            if let Some(n) = name(e) {
                seen.entry(n).and_modify(|v| *v = None).or_insert(Some(i));
            }
        }
        seen.into_iter()
            .filter_map(|(n, i)| Some((n, i?)))
            .collect()
    }
    let mut pairs = Vec::new();
    let (mut ta, mut tb) = (BTreeSet::new(), BTreeSet::new());
    let stages: [(Namer, bool); 3] = [
        (|e| e.name.key.clone(), false),
        (|e| e.name.id.clone(), false),
        (|e| Some(c_nv_pr(e.element)?.id?.to_string()), true),
    ];
    for (name, numbered) in stages {
        let left = once(a, name, &ta);
        let right = once(b, name, &tb);
        for (n, x) in &left {
            if let Some(&y) = right.get(n)
                && (!numbered || a[*x].name.id.is_none() || b[y].name.id.is_none())
            {
                pairs.push((*x, y));
                ta.insert(*x);
                tb.insert(y);
            }
        }
    }
    pairs.sort_by_key(|(_, y)| *y);
    pairs
}

/// The move of each element of `b` paired with one of `a` (by its index in `b`): into
/// another group, or out of order among the paired elements of its group. The order kept is
/// the longest run of paired siblings whose order both builds share; the others moved.
fn moves(a: &[Entry<'_>], b: &[Entry<'_>], pairs: &[(usize, usize)]) -> BTreeMap<usize, Moved> {
    let in_a: BTreeMap<usize, usize> = pairs.iter().map(|(x, y)| (*y, *x)).collect();
    let in_b: BTreeMap<usize, usize> = pairs.iter().copied().collect();
    let index = |entries: &[Entry<'_>], i: usize| entries[i].name.location.last().copied();
    let group = |entries: &[Entry<'_>], i: usize| {
        entries[i].parent.map(|g| entries[g].name.location.clone())
    };
    let mut out = BTreeMap::new();
    // The paired elements of each group of `b` whose group is the same element in `a`.
    let mut siblings: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
    for (&y, &x) in &in_a {
        let same_group = match (a[x].parent, b[y].parent) {
            (None, None) => true,
            (Some(ga), Some(gb)) => in_b.get(&ga) == Some(&gb),
            _ => false,
        };
        if same_group {
            siblings.entry(b[y].parent).or_default().push(y);
        } else if let (Some(ib), Some(ia)) = (index(b, y), index(a, x)) {
            out.insert(
                y,
                Moved {
                    parent_before: group(a, x),
                    parent_after: group(b, y),
                    index_before: ia,
                    index_after: ib,
                },
            );
        }
    }
    for members in siblings.values() {
        // In `b`'s order, the indices the elements had in `a`.
        let mut ordered = members.clone();
        ordered.sort_by_key(|y| index(b, *y));
        let before: Vec<usize> = ordered
            .iter()
            .map(|y| index(a, in_a[y]).unwrap_or(0))
            .collect();
        let kept = increasing_run(&before);
        for (k, y) in ordered.iter().enumerate() {
            if !kept.contains(&k) {
                let x = in_a[y];
                out.insert(
                    *y,
                    Moved {
                        parent_before: group(a, x),
                        parent_after: group(b, *y),
                        index_before: index(a, x).unwrap_or(0),
                        index_after: index(b, *y).unwrap_or(0),
                    },
                );
            }
        }
    }
    out
}

/// The positions of a longest strictly increasing subsequence of `values`.
fn increasing_run(values: &[usize]) -> BTreeSet<usize> {
    let n = values.len();
    let mut length = vec![1usize; n];
    let mut previous = vec![None; n];
    for i in 0..n {
        for j in 0..i {
            if values[j] < values[i] && length[j] + 1 > length[i] {
                length[i] = length[j] + 1;
                previous[i] = Some(j);
            }
        }
    }
    let mut out = BTreeSet::new();
    let mut at = (0..n).max_by_key(|&i| (length[i], Reverse(i)));
    while let Some(i) = at {
        out.insert(i);
        at = previous[i];
    }
    out
}

/// Compares two elements in their canonical form; a group without its members, which are
/// elements of their own.
fn compare_entries(
    left: &Side<'_>,
    l: &p::GroupShapeChoiceChoice,
    right: &Side<'_>,
    r: &p::GroupShapeChoiceChoice,
    out: &mut Vec<Difference>,
) {
    let (Some((le, lt)), Some((re, rt))) = (canonical(left, l), canonical(right, r)) else {
        return;
    };
    compare_plain("", &le, &re, out);
    compare_parts(&lt, &rt, out);
}

/// The canonical form of a part beside the one it belongs to, with the path its fields are told
/// under.
type Part = (&'static str, Element);

/// Compares the parts of two sides, those of one path with each other.
fn compare_parts(left: &[Part], right: &[Part], out: &mut Vec<Difference>) {
    let absent = || "absent".to_string();
    for (path, l) in left {
        match right.iter().find(|(p, _)| p == path) {
            Some((_, r)) => compare_plain(path, l, r, out),
            None => out.push(Difference {
                path: FieldPath::new(*path),
                left: l.name.clone(),
                right: absent(),
            }),
        }
    }
    for (path, r) in right {
        if !left.iter().any(|(p, _)| p == path) {
            out.push(Difference {
                path: FieldPath::new(*path),
                left: absent(),
                right: r.name.clone(),
            });
        }
    }
}

/// Adds to `out` the part `write` writes, whose relationships are `rels`, under `path`; a second
/// one of a path is left out.
fn add_part(
    out: &mut Vec<Part>,
    deck: &Deck,
    path: &'static str,
    rels: &[Relationship],
    write: impl FnOnce(&mut Writer),
) {
    if out.iter().any(|(p, _)| *p == path) {
        return;
    }
    let mut w = Writer::default();
    write(&mut w);
    let side = Side {
        deck,
        rels,
        numbers: BTreeMap::new(),
    };
    out.extend(canonical_xml(&side, &w.finish()).map(|part| (path, part)));
}

/// Adds to `out` the theme override `own` under `path`, where there is one.
fn add_override(out: &mut Vec<Part>, deck: &Deck, path: &'static str, own: Option<&ThemeOverride>) {
    if let Some(ThemeOverride { styles, rels }) = own {
        add_part(out, deck, path, rels, |w| {
            styles.write(w, "a:themeOverride")
        });
    }
}

/// The canonical form of a shape-tree element ([`canonical_xml`]), a group written without
/// its members, with the canonical form of each part it shows.
fn canonical(side: &Side<'_>, child: &p::GroupShapeChoiceChoice) -> Option<(Element, Vec<Part>)> {
    let mut w = Writer::default();
    match child {
        p::GroupShapeChoiceChoice::GrpSp(g) => {
            let mut alone = (**g).clone();
            alone.choice.clear();
            p::GroupShapeChoiceChoice::GrpSp(Box::new(alone)).write(&mut w);
        }
        other => other.write(&mut w),
    }
    let xml = w.finish();
    let doc = roxmltree::Document::parse(&xml).ok()?;
    let mut e = read_element(doc.root_element());
    let parts = shown(side, &e);
    finish(&mut e, side);
    Some((e, parts))
}

/// The canonical form of a part's XML: each shape number named by the element it numbers,
/// tier B's canonical form, and each relationship named by what it targets.
fn canonical_xml(side: &Side<'_>, xml: &str) -> Option<Element> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let mut e = read_element(doc.root_element());
    finish(&mut e, side);
    Some(e)
}

fn finish(e: &mut Element, side: &Side<'_>) {
    name_numbers(e, &side.numbers);
    canonicalise(e);
    name_relationships(e, side);
}

/// Writes each shape number (`cNvPr@id` and the shape references) as the name of the element
/// it numbers, where the slide has one.
fn name_numbers(e: &mut Element, names: &BTreeMap<String, String>) {
    if e.name == "cNvPr"
        && let Some(id) = e.attributes.get_mut("id")
        && let Some(n) = names.get(id)
    {
        *id = n.clone();
    }
    for (element, attribute) in SHAPE_REFERENCES {
        let local = element.rsplit(':').next().unwrap_or(element);
        if e.name == local
            && let Some(v) = e.attributes.get_mut(*attribute)
            && let Some(n) = names.get(v.as_str())
        {
            *v = n.clone();
        }
    }
    for c in &mut e.children {
        name_numbers(c, names);
    }
}

/// Writes each relationship ID (`r:embed`, `r:id`, ...) as what it targets: a file by its
/// path and content, of which the content alone is compared ([`one_file`]), another slide by
/// its key, an address as written, a part the element shows by its kind (compared as part of
/// the element).
fn name_relationships(e: &mut Element, side: &Side<'_>) {
    for (name, value) in e.attributes.iter_mut() {
        if !name.starts_with("r:") {
            continue;
        }
        if let Some(rel) = side.rels.iter().find(|r| r.id == *value) {
            *value = match &rel.target {
                RelTarget::Asset(path) => match side.deck.assets.id(path) {
                    Some(id) => format!("{path} {id}"),
                    None => path.clone(),
                },
                RelTarget::External(url) | RelTarget::Internal(url) => url.clone(),
                RelTarget::Product(ProductTarget::Unit(key)) => format!("slide:{key}"),
                RelTarget::Chart(_) => "chart".into(),
                RelTarget::ExtendedChart(_) => "chartex".into(),
                RelTarget::Diagram(_) => "diagram".into(),
                RelTarget::Workbook => "workbook".into(),
                RelTarget::Product(ProductTarget::Part(i)) => {
                    format!("tags {:?}", side.deck.tags.get(*i))
                }
            };
        }
    }
    for c in &mut e.children {
        name_relationships(c, side);
    }
}

/// The canonical form of each part an element shows through the relationships it names
/// (`raw` is the element as written, its relationship IDs not yet named): a chart, an extended
/// chart and a diagram, each with the parts it relates, the first of its kind.
fn shown(side: &Side<'_>, raw: &Element) -> Vec<Part> {
    fn ids<'e>(e: &'e Element, out: &mut Vec<&'e str>) {
        out.extend(
            e.attributes
                .iter()
                .filter(|(name, _)| name.starts_with("r:"))
                .map(|(_, v)| v.as_str()),
        );
        for c in &e.children {
            ids(c, out);
        }
    }
    let mut named = Vec::new();
    ids(raw, &mut named);
    let deck = side.deck;
    let targets = || {
        let related = named
            .iter()
            .filter_map(|id| side.rels.iter().find(|r| r.id == *id));
        related.map(|rel| (rel.kind, &rel.target))
    };
    let mut out = Vec::new();
    let chart = targets().find_map(|(_, to)| match to {
        RelTarget::Chart(i) => deck.charts.get(*i),
        _ => None,
    });
    if let Some(chart) = chart {
        add_chart(&mut out, deck, chart);
    }
    let extended = targets().find_map(|(_, to)| match to {
        RelTarget::ExtendedChart(i) => deck.extended_charts.get(*i),
        _ => None,
    });
    if let Some(chart) = extended {
        add_extended_chart(&mut out, deck, chart);
    }
    let diagram = targets().find_map(|(kind, to)| match to {
        RelTarget::Diagram(i) if kind == RelKind::DiagramData => deck.diagrams.get(*i),
        _ => None,
    });
    if let Some(diagram) = diagram {
        add_diagram(&mut out, deck, diagram);
    }
    out
}

fn add_chart(out: &mut Vec<Part>, deck: &Deck, chart: &Chart) {
    add_part(out, deck, "chart", &chart.rels, |w| {
        chart.chart.write(w, "c:chartSpace");
    });
    if let Some(style) = &chart.style {
        add_part(out, deck, "chart/chartStyle", &[], |w| {
            style.write(w, "cs:chartStyle");
        });
    }
    if let Some(colors) = &chart.colors {
        add_part(out, deck, "chart/colorStyle", &[], |w| {
            colors.write(w, "cs:colorStyle");
        });
    }
    if let Some(shapes) = &chart.user_shapes {
        add_part(out, deck, "chart/userShapes", &shapes.rels, |w| {
            shapes.drawing.write(w, "c:userShapes");
        });
    }
    let own = chart.theme_override.as_ref();
    add_override(out, deck, "chart/themeOverride", own);
}

fn add_extended_chart(out: &mut Vec<Part>, deck: &Deck, chart: &ExtendedChart) {
    add_part(out, deck, "chartex", &chart.rels, |w| {
        chart.chart.write(w, "cx:chartSpace");
    });
    if let Some(style) = &chart.style {
        add_part(out, deck, "chartex/chartStyle", &[], |w| {
            style.write(w, "cs:chartStyle");
        });
    }
    if let Some(colors) = &chart.colors {
        add_part(out, deck, "chartex/colorStyle", &[], |w| {
            colors.write(w, "cs:colorStyle");
        });
    }
    let own = chart.theme_override.as_ref();
    add_override(out, deck, "chartex/themeOverride", own);
}

fn add_diagram(out: &mut Vec<Part>, deck: &Deck, diagram: &Diagram) {
    add_part(out, deck, "diagram", &diagram.data_rels, |w| {
        diagram.data.write(w, "dgm:dataModel");
    });
    if let Some(layout) = &diagram.layout {
        add_part(out, deck, "diagram/layoutDef", &[], |w| {
            layout.write(w, "dgm:layoutDef");
        });
    }
    if let Some(style) = &diagram.style {
        add_part(out, deck, "diagram/styleDef", &[], |w| {
            style.write(w, "dgm:styleDef");
        });
    }
    if let Some(colors) = &diagram.colors {
        add_part(out, deck, "diagram/colorsDef", &[], |w| {
            colors.write(w, "dgm:colorsDef");
        });
    }
}

/// The canonical form of each part of a slide beside the slide's own: its theme override, its
/// comments of both kinds and its notes page with that page's theme override.
fn beside(deck: &Deck, slide: &Slide) -> Vec<Part> {
    let mut out = Vec::new();
    add_override(
        &mut out,
        deck,
        "themeOverride",
        slide.theme_override.as_ref(),
    );
    if !slide.comments.is_empty() {
        let list = p188::CommentList {
            cm: slide.comments.clone(),
            ..Default::default()
        };
        add_part(&mut out, deck, "comments", &slide.comment_rels, |w| {
            list.write(w, "p188:cmLst");
        });
    }
    if !slide.legacy_comments.is_empty() {
        let list = p::CommentList {
            cm: slide.legacy_comments.clone(),
            ..Default::default()
        };
        add_part(&mut out, deck, "legacyComments", &[], |w| {
            list.write(w, "p:cmLst");
        });
    }
    if let Some(notes) = &slide.notes {
        add_part(&mut out, deck, "notes", &notes.rels, |w| {
            notes.notes.write(w, "p:notes");
        });
        let own = notes.theme_override.as_ref();
        add_override(&mut out, deck, "notes/themeOverride", own);
    }
    out
}

/// Whether the two values of `told` name one file by two paths ([`name_relationships`]), which is
/// no difference: PowerPoint names the files of a deck anew when it saves it.
fn one_file(told: &Difference) -> bool {
    let content = |value: &str| -> Option<String> {
        let (_, id) = value.rsplit_once(' ')?;
        let whole =
            id.len() == 2 * size_of::<AssetId>() && id.bytes().all(|b| b.is_ascii_hexdigit());
        whole.then(|| id.to_owned())
    };
    let attribute = told.path.0.rsplit_once('@').map(|(_, name)| name);
    attribute.is_some_and(|name| name.starts_with("r:"))
        && content(&told.left).is_some_and(|left| content(&told.right) == Some(left))
}

/// Compares two canonical elements at `path` (relative, empty for the element itself).
fn compare_plain(path: &str, l: &Element, r: &Element, out: &mut Vec<Difference>) {
    let mut own = Vec::new();
    compare_own(path, l, r, &mut own);
    out.extend(own.into_iter().filter(|told| !one_file(told)));
    let join = |segment: &str| {
        if path.is_empty() {
            segment.to_string()
        } else {
            format!("{path}/{segment}")
        }
    };
    let ls = plain_segments(l);
    let rs = plain_segments(r);
    let mut segments: Vec<&String> = ls.iter().collect();
    for s in &rs {
        if !segments.contains(&s) {
            segments.push(s);
        }
    }
    for segment in segments {
        let le = ls.iter().position(|s| s == segment).map(|i| &l.children[i]);
        let re = rs.iter().position(|s| s == segment).map(|i| &r.children[i]);
        match (le, re) {
            (Some(le), Some(re)) => compare_plain(&join(segment), le, re, out),
            (le, re) => out.push(Difference {
                path: FieldPath::new(join(segment)),
                left: le.map_or("absent".into(), |e| e.name.clone()),
                right: re.map_or("absent".into(), |e| e.name.clone()),
            }),
        }
    }
}

/// Compares what two slides hold outside their elements: the slide part without its shape
/// tree's entries, and the parts [`beside`] it.
fn compare_slides(
    left: &Side<'_>,
    l: &Slide,
    right: &Side<'_>,
    r: &Slide,
    out: &mut Vec<Difference>,
) {
    let alone = |slide: &p::Slide| {
        let mut s = slide.clone();
        if let Some(tree) = s.c_sld.as_mut().and_then(|c| c.sp_tree.as_mut()) {
            tree.choice.clear();
        }
        let mut w = Writer::default();
        s.write(&mut w, "p:sld");
        w.finish()
    };
    if let (Some(le), Some(re)) = (
        canonical_xml(left, &alone(&l.slide)),
        canonical_xml(right, &alone(&r.slide)),
    ) {
        compare_plain("", &le, &re, out);
    }
    if l.layout != r.layout {
        out.push(Difference {
            path: FieldPath::new("layout"),
            left: l.layout.clone(),
            right: r.layout.clone(),
        });
    }
    compare_parts(&beside(left.deck, l), &beside(right.deck, r), out);
}
