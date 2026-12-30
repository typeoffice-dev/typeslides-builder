//! Changing a slide's layout (`docs/design/component-model.md`, 「슬라이드 레이아웃」): the
//! `layout` prop is the swap, and each placeholder on the slide goes with the one of the new
//! layout the build gives it ([`LayoutSlots::assign`]). A pair only inherits position and format;
//! it moves no content, so a placeholder the new layout has none of its index or its type for
//! needs a treatment: kept where it stands now with its applied position written as `frame` (the
//! default), moved to a free placeholder of the new layout that takes its content, or, for text,
//! appended to the speaker notes.

mod edits;

pub use edits::layout_change_edits;

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_doc::Built;
use typecore_lang::ast::node_at;
use typecore_lang::{AuthoringUnit, QueryError, Rect, authoring_unit};
use typecore_ooxml::Value as _;
use typecore_registry::{Node, Profile, Source};
use typeslides_doc::{DeckModel, DocumentFiles, body_text, module_profiles};
use typeslides_model::deck::{Deck, Layout};
use typeslides_model::placeholders::{self, LayoutSlot, LayoutSlots, Sought, index};
use typeslides_model::resolve::{Placed, Scope, each_placeholder, placeholder_type};
use typeslides_model::schema::p;
use typeslides_registry::placeholders::{PlaceholderForm, StatedPlaceholder};

use crate::describe::frame_of;

/// What a placeholder holds, or what a layout placeholder takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceholderContent {
    /// A slide's title, centred or not.
    Title,
    /// Body text and a subtitle.
    Text,
    Picture,
    Chart,
    Table,
    Diagram,
    Date,
    Footer,
    SlideNumber,
    Header,
    /// Media, an embedded object, or another graphic frame.
    Other,
}

impl From<placeholders::PlaceholderContent> for PlaceholderContent {
    fn from(content: placeholders::PlaceholderContent) -> Self {
        use placeholders::PlaceholderContent as C;
        match content {
            C::Title => Self::Title,
            C::Text => Self::Text,
            C::Picture => Self::Picture,
            C::Chart => Self::Chart,
            C::Table => Self::Table,
            C::Diagram => Self::Diagram,
            C::Date => Self::Date,
            C::Footer => Self::Footer,
            C::SlideNumber => Self::SlideNumber,
            C::Header => Self::Header,
            C::Other => Self::Other,
        }
    }
}

/// A placeholder by its `type` (`obj` when absent) and its `idx`, none for the schema's default 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PlaceholderRef {
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idx: Option<i64>,
}

impl PlaceholderRef {
    fn new(ty: &p::PlaceholderType, idx: i64) -> Self {
        PlaceholderRef {
            type_: ty.format(),
            idx: (idx != 0).then_some(idx),
        }
    }
}

impl From<&LayoutSlot> for PlaceholderRef {
    fn from(slot: &LayoutSlot) -> Self {
        PlaceholderRef::new(&slot.ty, slot.idx)
    }
}

/// What becomes of a placeholder the new layout does not pair with one that takes its
/// content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "treatment", rename_all = "kebab-case")]
pub enum Treatment {
    /// It stays where it stands now: its applied position is written as its `frame`, so it
    /// draws as it did with nothing to inherit (`placeholder-unpaired` names it).
    Keep { frame: Rect },
    /// It becomes the new layout's placeholder `to`, a free one that takes its content.
    Move { to: PlaceholderRef },
    /// Its text goes to the end of the slide's speaker notes, one paragraph per paragraph,
    /// and the placeholder is taken out.
    Notes { paragraphs: Vec<String> },
}

/// One placeholder of the slide and its pair in the new layout.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PlaceholderChange {
    /// The element that writes the placeholder.
    pub element: String,
    /// The placeholder as the element states it, or as a component it calls draws it.
    pub placeholder: PlaceholderRef,
    pub holds: PlaceholderContent,
    /// Whether it is a shape with no text: there is no content to find a place for.
    pub empty: bool,
    /// The new layout's placeholder it goes with.
    pub paired: Option<PlaceholderRef>,
    /// Whether the change writes the index of `paired` on the element: a module marked imported
    /// keeps the index it states, by which PowerPoint pairs the two, and the build gives an
    /// authored one its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub writes_index: bool,
    /// What can become of it when it is not paired, the default first; none when paired, and none
    /// for one no edit of the slide reaches alone: a component draws it.
    pub treatments: Vec<Treatment>,
}

/// What changing a slide's layout does to its placeholders.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct LayoutChangePlan {
    /// The `Slide` element.
    pub slide: String,
    pub from: String,
    pub to: String,
    pub placeholders: Vec<PlaceholderChange>,
}

/// The treatment chosen for one placeholder of a plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LayoutChoice {
    pub element: String,
    #[serde(flatten)]
    pub treatment: Treatment,
}

/// Whether `picture` is what a sound or a video is drawn as.
fn carries_media(picture: &p::Picture) -> bool {
    let properties = picture
        .nv_pic_pr
        .as_deref()
        .and_then(|nv| nv.nv_pr.as_deref());
    properties.is_some_and(|properties| properties.choice.is_some())
}

/// What a slide's placeholder of the type `ty` drawn as `node` holds: a shape what its type is
/// for, a picture or graphic frame what it shows.
fn holds(node: Placed<'_>, ty: &p::PlaceholderType) -> placeholders::PlaceholderContent {
    use placeholders::PlaceholderContent as C;
    match node {
        Placed::Shape(_) => C::of(ty),
        Placed::Picture(picture) if carries_media(picture) => C::Other,
        Placed::Picture(_) => C::Picture,
        Placed::Frame(f) => {
            let graphic = f.graphic.as_deref();
            let data = graphic.and_then(|g| g.graphic_data.as_deref());
            C::of_graphic(data.and_then(|d| d.uri.as_deref()))
        }
        Placed::Connector(_) => C::Other,
    }
}

/// A placeholder of the slide, as it is drawn and as its element states it.
struct Found<'a> {
    node: Placed<'a>,
    ty: p::PlaceholderType,
    /// The index it is drawn with.
    drawn: i64,
    /// The index it is written with: the one its element states, or the drawn one where a
    /// component draws it.
    written: i64,
    element: String,
    holds: placeholders::PlaceholderContent,
    /// The form its element states it in, where an edit of the element reaches it alone.
    own: Option<PlaceholderForm>,
    /// Whether the build gives it the index of the placeholder it goes with.
    paired_by_build: bool,
}

impl Found<'_> {
    /// Whether an edit can write another placeholder on its element.
    fn rewritable(&self) -> bool {
        self.own.is_some_and(|form| form != PlaceholderForm::Schema)
    }

    /// It, as it looks for the placeholder of a new layout. One that finds none is kept where it
    /// stands with a `frame` of its own, so it looks as one that has a box; one no edit reaches
    /// looks as the build finds it.
    fn sought(&self) -> Sought {
        Sought {
            ty: self.ty.clone(),
            idx: Some(self.written),
            holds: Some(self.holds),
            placed: self.own.is_some() || self.node.xfrm().is_some(),
            stated: !self.paired_by_build && !self.rewritable(),
        }
    }

    /// What can become of it where it has no pair, `free` the placeholders of the layout that are
    /// none's pair and `text` the words it holds.
    fn treatments(
        &self,
        scope: &Scope<'_>,
        unit: AuthoringUnit,
        free: &[&LayoutSlot],
        text: Option<String>,
    ) -> Vec<Treatment> {
        use placeholders::PlaceholderContent as C;
        let mut out = Vec::new();
        if self.own.is_none() {
            return out;
        }
        out.extend(scope.transform(self.node).map(|applied| Treatment::Keep {
            frame: frame_of(applied.value, unit),
        }));
        if self.rewritable() {
            let takes = free.iter().filter(|slot| self.holds.goes_into(&slot.ty));
            out.extend(takes.map(|slot| Treatment::Move { to: (*slot).into() }));
        }
        if let (C::Title | C::Text, Some(text)) = (self.holds, text) {
            out.push(Treatment::Notes {
                paragraphs: text.split('\n').map(str::to_string).collect(),
            });
        }
        out
    }

    /// The text of a shape; none for a picture and a frame.
    fn text(&self) -> Option<String> {
        match self.node {
            Placed::Shape(shape) => {
                Some(shape.tx_body.as_deref().map(body_text).unwrap_or_default())
            }
            Placed::Picture(_) | Placed::Frame(_) | Placed::Connector(_) => None,
        }
    }
}

/// Whether the element written at `inner` stands inside the one written at `outer`.
fn stands_in(inner: &Source, outer: &Source) -> bool {
    inner.file == outer.file
        && (outer.line, outer.column) <= (inner.line, inner.column)
        && (inner.end_line, inner.end_column) <= (outer.end_line, outer.end_column)
}

/// The slide layout keyed `key`.
fn layout_keyed<'d>(deck: &'d Deck, key: &str) -> Result<&'d Layout, QueryError> {
    let layouts = || deck.masters.iter().flat_map(|m| &m.layouts);
    layouts().find(|l| l.key == key).ok_or_else(|| {
        let keys: Vec<&str> = layouts().map(|l| l.key.as_str()).collect();
        QueryError::edit(format!(
            "no master has layout {key:?}: the layouts are {}",
            keys.join(", ")
        ))
    })
}

/// The placeholders of one slide, read once for the plans of as many layouts as are asked about.
pub struct SlidePlaceholders<'a> {
    deck: &'a Deck,
    /// The slide's place in the deck and its `Slide` element.
    at: usize,
    slide: String,
    unit: AuthoringUnit,
    /// Its placeholders in document order.
    found: Vec<Found<'a>>,
}

impl<'a> SlidePlaceholders<'a> {
    /// Those of the slide the `Slide` element `slide` of `tree` writes, in the deck of `files`
    /// built as `built`. The modules read of `files` are those the slide's elements stand in.
    pub fn of(
        built: &'a Built,
        files: &dyn DocumentFiles,
        tree: &Node,
        slide: &str,
    ) -> Result<Self, QueryError> {
        let mut units = built.sites.units.iter();
        let at = units.position(|site| {
            let element = site.element.as_ref();
            element.is_some_and(|e| e.path.to_string() == slide)
        });
        let at = at.ok_or_else(|| QueryError::NoElement {
            element: slide.to_string(),
        })?;
        let deck = &DeckModel::of(built).deck;
        let mut read = SlidePlaceholders {
            deck,
            at,
            slide: slide.to_string(),
            unit: authoring_unit(tree),
            found: Vec::new(),
        };
        let c_sld = deck.slides[at].slide.c_sld.as_deref();
        if let Some(shapes) = c_sld.and_then(|c| c.sp_tree.as_deref()) {
            read.found = found_among(built, files, node_at(tree, slide), at, shapes);
        }
        Ok(read)
    }

    /// What changing the slide to the layout `layout` does to each placeholder: its pair, and for
    /// one without a pair the treatments it can have. On the layout the slide follows already the
    /// plan tells the placeholders that layout lacks and what can be done about each.
    pub fn plan(&self, layout: &str) -> Result<LayoutChangePlan, QueryError> {
        let from = &self.deck.slides[self.at].layout;
        let stays = from == layout;
        let slots = LayoutSlots::of(&layout_keyed(self.deck, layout)?.layout);
        let mut pairs: Vec<Option<&LayoutSlot>> = if stays {
            let drawn = self.found.iter().map(|f| slots.pair(Some(f.drawn)));
            drawn.collect()
        } else {
            let sought: Vec<Sought> = self.found.iter().map(Found::sought).collect();
            slots.assign(&sought)
        };
        // Placeholders that go with one placeholder of the layout draw over each other: the first
        // of them keeps it, and the others are treated as unpaired.
        let mut taken = BTreeSet::new();
        for pair in &mut pairs {
            *pair = pair.filter(|slot| taken.insert(slot.idx));
        }
        let free: Vec<&LayoutSlot> = slots.iter().filter(|s| !taken.contains(&s.idx)).collect();
        let scope =
            Scope::slide(self.deck, self.at).map_err(|e| QueryError::edit(e.to_string()))?;
        let placeholders = self.found.iter().zip(pairs).map(|(of, pair)| {
            let text = of.text();
            let empty = text.as_ref().is_some_and(|text| text.trim().is_empty());
            PlaceholderChange {
                element: of.element.clone(),
                placeholder: PlaceholderRef::new(&of.ty, of.written),
                holds: of.holds.into(),
                empty,
                paired: pair.map(PlaceholderRef::from),
                writes_index: !stays
                    && !of.paired_by_build
                    && of.rewritable()
                    && pair.is_some_and(|slot| slot.idx != of.written),
                treatments: match pair {
                    Some(_) => Vec::new(),
                    None => of.treatments(&scope, self.unit, &free, text.filter(|_| !empty)),
                },
            }
        });
        Ok(LayoutChangePlan {
            slide: self.slide.clone(),
            from: from.clone(),
            to: layout.to_string(),
            placeholders: placeholders.collect(),
        })
    }
}

/// The plan of changing one slide to one layout ([`SlidePlaceholders::plan`]).
pub fn layout_change_plan(
    built: &Built,
    files: &dyn DocumentFiles,
    tree: &Node,
    slide: &str,
    layout: &str,
) -> Result<LayoutChangePlan, QueryError> {
    SlidePlaceholders::of(built, files, tree, slide)?.plan(layout)
}

/// The placeholders among `shapes`, the elements of the slide at `at`, which the element `slide`
/// writes.
fn found_among<'a>(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: Option<&Node>,
    at: usize,
    shapes: &'a p::GroupShape,
) -> Vec<Found<'a>> {
    let within = slide.and_then(|slide| slide.source.as_ref());
    let sources = built.sites.unit_run(at).iter();
    let sources = sources.filter_map(|site| site.site.source.as_ref());
    let modules: BTreeSet<&str> = sources.chain(within).map(|s| s.file.as_str()).collect();
    let profiles = module_profiles(files, modules);
    let authored = |source: Option<&Source>| profiles.at(source) == Some(Profile::Authored);
    let mut found = Vec::new();
    each_placeholder(shapes, &mut |place, node| {
        let site = built.sites.unit_shape_at(at, place).map(|s| &s.site);
        let Some((ph, site)) = node.placeholder().zip(site) else {
            return;
        };
        let Some(element) = site.element.as_ref().map(|e| e.path.to_string()) else {
            return;
        };
        let source = site.source.as_ref();
        let stated = slide
            .and_then(|slide| node_at(slide, &element))
            .and_then(StatedPlaceholder::of);
        let alone = source.zip(within).is_some_and(|(source, slide)| {
            stands_in(source, slide) && built.sites.unit_written_at(at, source) == 1
        });
        let ty = placeholder_type(ph);
        found.push(Found {
            node,
            drawn: index(ph.idx),
            written: index(stated.map_or(ph.idx, |stated| stated.idx)),
            element,
            holds: holds(node, &ty),
            ty,
            own: stated.map(|stated| stated.form).filter(|_| alone),
            paired_by_build: authored(within)
                && authored(source)
                && stated.is_none_or(|stated| stated.form != PlaceholderForm::Schema),
        });
    });
    found
}
