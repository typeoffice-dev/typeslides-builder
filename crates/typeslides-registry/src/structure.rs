//! The deck structure: the sections, slides and footnotes of an evaluated deck, which the
//! structure components (`Agenda`, `Footnote`, `Footnotes`, `SourceList`, `SlideRef`) read
//! when they expand (`docs/design/deck-inputs.md`, 「덱 구조를 읽는 컴포넌트」).
//!
//! The builder makes it from the evaluated tree before the library components expand: the
//! sections and slides from the tree's top, and each slide's footnotes, title text and
//! footnote lists from the slide's subtree. A memoized build gathers what a root grandchild
//! holds ([`Facts`]) once and takes it again while that grandchild is the one the build
//! before expanded. An expansion that reads the structure notes each value it read
//! ([`StructureReads`]); its result is taken again while every value it read is the same in
//! the new structure.

use std::sync::Arc;

use serde::Serialize;

pub use crate::library::{Numbered, WrittenName, WrittenNumber, written_names, written_numbers};

use crate::Registry;
use typecore_model::language::{Catalog, Language};
use typecore_registry::diagnostic::nearest;
use typecore_registry::node::{
    Child, Children, ElementPath, FastBuild, Node, PathMap, Prop, Shared, Source,
};
use typecore_registry::steps::yield_now;
use typecore_registry::{Code, Diagnostic};

/// A slide's key: its JSX key, or `slide<n>` from its index for a slide with none.
pub type SlideKey = String;

/// What the structure components write of their own, in the language the deck declares for its
/// text.
static CATALOG: Catalog = Catalog::new(
    &[include_str!("../strings/en/structure.ftl")],
    &[include_str!("../strings/ko/structure.ftl")],
);

/// What a deck of `language` shows where a reference names a slide it does not have.
pub fn no_slide_text(language: Language) -> &'static str {
    CATALOG
        .text(language, "structure-no-slide")
        .unwrap_or_default()
}

/// The deck structure of one evaluated deck.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DeckStructure {
    /// The sections in deck order.
    pub sections: Vec<SectionEntry>,
    /// The slides in deck order.
    pub slides: Vec<SlideEntry>,
    /// The footnotes in deck order: slide order, and tree order within a slide.
    pub footnotes: Vec<FootnoteEntry>,
    /// Whether the deck holds a `SourceList`.
    pub source_list: bool,
    /// Whether this is the structure of a deck: a call expanded outside one (a design
    /// preview) reads an empty structure that is not.
    pub deck: bool,
    /// The language the deck declares for its text
    /// (`p:defaultTextStyle/a:defPPr/a:defRPr@lang`), English when it declares none the
    /// builder holds words in.
    #[serde(skip)]
    pub language: Language,
    /// Each slide's index by its element path.
    #[serde(skip)]
    at: PathMap<usize>,
}

/// One section.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SectionEntry {
    pub name: String,
    /// Where the `Section` element was written: `literal_of` finds the `name` literal from
    /// that element.
    pub source: Option<Source>,
    /// The keys of its slides, in order.
    pub slides: Vec<SlideKey>,
}

/// One slide.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SlideEntry {
    pub key: SlideKey,
    /// Its number: the deck's first slide number plus its index, hidden slides counted.
    pub number: u32,
    pub hidden: bool,
    /// The index of its section, `None` in a deck with no sections.
    pub section: Option<usize>,
    /// The text of its first title placeholder, `None` for a slide with none.
    pub title: Option<String>,
    /// The numbers of the footnotes that stand on it, in the order they first stand there.
    pub footnotes: Vec<u32>,
    /// Whether it holds a `Footnotes`.
    pub footnote_list: bool,
    /// How many `Agenda`s stand on it.
    pub agendas: usize,
}

/// One footnote: every `Footnote` of an identity, in deck order of the first.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FootnoteEntry {
    /// The `id` given, `None` for a footnote named by its text.
    pub id: Option<String>,
    /// The text of the first `Footnote` of the identity that states one, empty where none does.
    pub text: String,
    /// The key of the slide it first stands on.
    pub slide: SlideKey,
    pub number: u32,
}

impl FootnoteEntry {
    fn is(&self, id: &FootnoteId) -> bool {
        match id {
            FootnoteId::Id(i) => self.id.as_deref() == Some(i),
            FootnoteId::Text(t) => self.id.is_none() && self.text == *t,
        }
    }

    /// What names it.
    pub fn named(&self) -> FootnoteId {
        match &self.id {
            Some(id) => FootnoteId::Id(id.clone()),
            None => FootnoteId::Text(self.text.clone()),
        }
    }
}

/// What names a footnote: its `id`, or its text when it has none.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum FootnoteId {
    Id(String),
    Text(String),
}

impl FootnoteId {
    /// What names the footnote the `Footnote` `node` writes.
    pub fn of(node: &Node) -> FootnoteId {
        match node.props.get("id") {
            Some(Prop::String(id)) => FootnoteId::Id(id.clone()),
            _ => FootnoteId::Text(footnote_text(node)),
        }
    }
}

/// What a subtree holds that the deck structure reads, apart from where it was written.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Facts {
    /// Each `Footnote`'s identity and text, in tree order.
    footnotes: Vec<(FootnoteId, String)>,
    /// Whether it holds a `Footnotes`.
    footnote_list: bool,
    /// Whether it holds a `SourceList`.
    source_list: bool,
    /// How many `Agenda`s it holds.
    agendas: usize,
    /// The text of its first title placeholder.
    title: Option<String>,
    /// The slide keys its `SlideRef`s refer to, in tree order.
    refs: Vec<String>,
}

/// The parts of a slide that are not on it: their footnotes and titles are not the slide's.
const OFF_SLIDE: &[&str] = &["Notes", "Comment", "LegacyComment", "ThemeOverride"];

impl Facts {
    /// What `node`'s subtree holds.
    pub(crate) fn of(node: &Node) -> Facts {
        let mut facts = Facts::default();
        facts.gather(node);
        facts
    }

    fn gather(&mut self, node: &Node) {
        match node.component.as_str() {
            c if OFF_SLIDE.contains(&c) => return,
            "Footnote" => {
                self.footnotes
                    .push((FootnoteId::of(node), footnote_text(node)));
                return;
            }
            "SlideRef" => {
                if let Some(Prop::String(to)) = node.props.get("to") {
                    self.refs.push(to.clone());
                }
                return;
            }
            "Footnotes" => self.footnote_list = true,
            "SourceList" => self.source_list = true,
            "Agenda" => self.agendas += 1,
            _ => {}
        }
        if self.title.is_none() && is_title(node) {
            self.title = Some(title_text(node));
        }
        for child in &node.children {
            if let Child::Node(n) = child {
                self.gather(n);
            }
        }
    }

    /// `other` after these, as one subtree holds both in that order.
    fn extend(&mut self, other: &Facts) {
        self.footnotes.extend(other.footnotes.iter().cloned());
        self.footnote_list |= other.footnote_list;
        self.source_list |= other.source_list;
        self.agendas += other.agendas;
        self.refs.extend(other.refs.iter().cloned());
        if self.title.is_none() {
            self.title.clone_from(&other.title);
        }
    }
}

/// The `Footnote`s of `node`'s subtree that the deck structure numbers, in tree order: one in a
/// slide's notes or in a comment is not on the slide.
pub fn footnotes_in(node: &Node) -> Vec<&Node> {
    on_slide(node, "Footnote")
}

/// The `Agenda`s of `node`'s subtree that the deck structure counts, in tree order: one in a
/// slide's notes or in a comment is not on the slide.
pub fn agendas_in(node: &Node) -> Vec<&Node> {
    on_slide(node, "Agenda")
}

/// The elements of `component`, which holds none of its own, in `node`'s subtree, in tree order,
/// without those of the parts that are not on the slide.
fn on_slide<'n>(node: &'n Node, component: &str) -> Vec<&'n Node> {
    fn walk<'n>(node: &'n Node, component: &str, out: &mut Vec<&'n Node>) {
        match node.component.as_str() {
            c if OFF_SLIDE.contains(&c) => {}
            c if c == component => out.push(node),
            _ => {
                for child in &node.children {
                    if let Child::Node(n) = child {
                        walk(n, component, out);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(node, component, &mut out);
    out
}

/// A footnote's text: its text children joined, runs of white space as one space.
pub fn footnote_text(node: &Node) -> String {
    let mut text = String::new();
    for child in &node.children {
        if let Child::Text(t) = child {
            text.push_str(t);
        }
    }
    collapse(&text)
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `node` writes a title placeholder: `Title`, `CenteredTitle`, or a placeholder of
/// type `title` or `ctrTitle`.
fn is_title(node: &Node) -> bool {
    let titled =
        |p: Option<&Prop>| matches!(p, Some(Prop::String(t)) if t == "title" || t == "ctrTitle");
    match node.component.as_str() {
        "Title" | "CenteredTitle" => true,
        "Placeholder" => titled(node.props.get("type")),
        _ => match node.props.get("placeholder") {
            Some(Prop::Object(ph)) => titled(ph.get("type")),
            _ => false,
        },
    }
}

/// A title's text: its text, a paragraph or line break as one space, runs of white space as
/// one space; a footnote's text and a slide reference's are not shown in it.
fn title_text(node: &Node) -> String {
    fn walk(node: &Node, out: &mut String) {
        for child in &node.children {
            match child {
                Child::Text(t) => out.push_str(t),
                Child::Node(n) if n.component == "Footnote" || n.component == "SlideRef" => {}
                Child::Node(n) => {
                    if n.component == "P" || n.component == "Br" {
                        out.push(' ');
                    }
                    walk(n, out);
                }
            }
        }
    }
    let mut out = String::new();
    walk(node, &mut out);
    collapse(&out)
}

/// What the checks over the deck structure read, by slide: whether its footnotes want a
/// list, and whether a `SlideRef` on it refers to a key ([`Checks::findings`]).
pub(crate) struct Checks<'n> {
    slides: Vec<(&'n Node, bool, Vec<String>)>,
}

impl DeckStructure {
    /// The structure of a deck with no sections, slides or footnotes.
    pub const EMPTY: DeckStructure = DeckStructure {
        sections: Vec::new(),
        slides: Vec::new(),
        footnotes: Vec::new(),
        source_list: false,
        deck: false,
        language: Language::English,
        at: PathMap::with_hasher(FastBuild::new()),
    };

    /// The structure of the deck `root`, every root grandchild's facts gathered afresh.
    pub fn of(registry: &Registry, root: &Node) -> DeckStructure {
        Self::gathered(registry, root, &mut Facts::of).0
    }

    /// The structure of the deck `root`, with `facts_of` answering each grandchild of the
    /// root (a sectioned deck's slides, an unsectioned deck's slide contents); and the slides
    /// with what the structure's checks read, for [`Checks::findings`].
    pub(crate) fn gathered<'n>(
        registry: &Registry,
        root: &'n Node,
        facts_of: &mut dyn FnMut(&'n Node) -> Facts,
    ) -> (DeckStructure, Checks<'n>) {
        Self::gathered_by(registry, root, facts_of, &mut |_| None)
    }

    /// [`DeckStructure::gathered`], with `child_facts` answering, where it can, a child of
    /// the root with the facts of each of its element children in order, in place of asking
    /// `facts_of` for each.
    pub(crate) fn gathered_by<'n>(
        registry: &Registry,
        root: &'n Node,
        facts_of: &mut dyn FnMut(&'n Node) -> Facts,
        child_facts: &mut dyn FnMut(&'n Node) -> Option<Arc<Vec<Facts>>>,
    ) -> (DeckStructure, Checks<'n>) {
        Self::gathered_noting(registry, root, facts_of, child_facts, &mut Vec::new())
    }

    /// [`DeckStructure::gathered_by`], noting what each slide holds into `noted`, by index.
    fn gathered_noting<'n>(
        registry: &Registry,
        root: &'n Node,
        facts_of: &mut dyn FnMut(&'n Node) -> Facts,
        child_facts: &mut dyn FnMut(&'n Node) -> Option<Arc<Vec<Facts>>>,
        noted: &mut Vec<Facts>,
    ) -> (DeckStructure, Checks<'n>) {
        let mut out = DeckStructure::default();
        let mut checks = Checks { slides: Vec::new() };
        if root.component != "Presentation" {
            return (out, checks);
        }
        out.deck = true;
        out.language = declared_language(root);
        let first = match root.props.get("firstSlideNum") {
            Some(Prop::Number(n)) if n.is_finite() && *n >= 0.0 => *n as u32,
            _ => 1,
        };
        let mut slides: Vec<(&Node, Option<usize>, Facts)> = Vec::new();
        for child in &root.children {
            let Child::Node(n) = child else { continue };
            match registry.slot_for("Presentation", child).map(|s| s.name) {
                Some("slides") => {
                    let mut facts = Facts::default();
                    match child_facts(n) {
                        Some(each) => each.iter().for_each(|f| facts.extend(f)),
                        None => {
                            for c in &n.children {
                                if let Child::Node(g) = c {
                                    facts.extend(&facts_of(g));
                                }
                            }
                        }
                    }
                    slides.push((n, None, facts));
                }
                Some("sections") => {
                    let name = match n.props.get("name") {
                        Some(Prop::String(s)) => s.clone(),
                        _ => String::new(),
                    };
                    out.sections.push(SectionEntry {
                        name,
                        source: n.source.clone(),
                        slides: Vec::new(),
                    });
                    let section = out.sections.len() - 1;
                    let each = child_facts(n);
                    let mut each = each.as_ref().map(|e| e.iter().cloned());
                    for c in &n.children {
                        let Child::Node(s) = c else { continue };
                        let kept = each.as_mut().and_then(Iterator::next);
                        if registry.slot_for("Section", c).is_some() {
                            let facts = kept.unwrap_or_else(|| facts_of(s));
                            slides.push((s, Some(section), facts));
                        }
                    }
                }
                _ => {}
            }
        }
        noted.extend(slides.iter().map(|(_, _, f)| f.clone()));
        for (index, (node, section, facts)) in slides.into_iter().enumerate() {
            let key = node
                .key
                .clone()
                .unwrap_or_else(|| format!("slide{}", index + 1));
            let hidden = matches!(node.props.get("hidden"), Some(Prop::Bool(true)))
                || matches!(node.props.get("show"), Some(Prop::Bool(false)));
            let mut numbers = Vec::new();
            for (id, text) in &facts.footnotes {
                let number = match out.footnotes.iter_mut().find(|f| f.is(id)) {
                    Some(f) => {
                        if f.text.is_empty() {
                            f.text.clone_from(text);
                        }
                        f.number
                    }
                    None => {
                        let number = out.footnotes.len() as u32 + 1;
                        out.footnotes.push(FootnoteEntry {
                            id: match id {
                                FootnoteId::Id(i) => Some(i.clone()),
                                FootnoteId::Text(_) => None,
                            },
                            text: text.clone(),
                            slide: key.clone(),
                            number,
                        });
                        number
                    }
                };
                if !numbers.contains(&number) {
                    numbers.push(number);
                }
            }
            out.source_list |= facts.source_list;
            if let Some(section) = section {
                out.sections[section].slides.push(key.clone());
            }
            checks.slides.push((
                node,
                !numbers.is_empty() && !facts.footnote_list,
                facts.refs,
            ));
            out.at.entry(node.path.clone()).or_insert(index);
            out.slides.push(SlideEntry {
                key,
                number: first.saturating_add(index as u32),
                hidden,
                section,
                title: facts.title,
                footnotes: numbers,
                footnote_list: facts.footnote_list,
                agendas: facts.agendas,
            });
        }
        (out, checks)
    }

    /// The key of the slide at `path`.
    pub fn key_at(&self, path: &ElementPath) -> Option<&str> {
        self.at.get(path).map(|&i| self.slides[i].key.as_str())
    }

    /// The slide of `key`.
    pub fn slide(&self, key: &str) -> Option<&SlideEntry> {
        self.slides.iter().find(|s| s.key == key)
    }

    /// The footnote of `id`.
    pub fn footnote(&self, id: &FootnoteId) -> Option<&FootnoteEntry> {
        self.footnotes.iter().find(|f| f.is(id))
    }

    /// What `read` answers in this structure.
    pub fn answer(&self, read: &StructureRead) -> Answer {
        match read {
            StructureRead::SectionNames => {
                Answer::Names(self.sections.iter().map(|s| s.name.clone()).collect())
            }
            StructureRead::Sections => Answer::Sections(
                self.sections
                    .iter()
                    .map(|s| {
                        let first = s
                            .slides
                            .first()
                            .and_then(|k| self.slide(k))
                            .map(|e| e.number);
                        (s.name.clone(), first)
                    })
                    .collect(),
            ),
            StructureRead::SectionOf(key) => {
                Answer::Section(self.slide(key).and_then(|s| s.section))
            }
            StructureRead::Slide(key) => Answer::Slide(
                self.slide(key)
                    .map(|s| (s.number, s.title.clone().unwrap_or_default())),
            ),
            StructureRead::NoSlide => {
                Answer::Words(self.deck.then(|| no_slide_text(self.language)))
            }
            StructureRead::Footnote(id) => Answer::Footnote(self.footnote(id).map(|f| f.number)),
            StructureRead::FootnotesOf(key) => Answer::Footnotes(
                self.slide(key)
                    .map(|s| {
                        s.footnotes
                            .iter()
                            .filter_map(|n| self.footnotes.get(*n as usize - 1))
                            .map(|f| (f.number, f.text.clone()))
                            .collect()
                    })
                    .unwrap_or_default(),
            ),
            StructureRead::AllFootnotes => Answer::Footnotes(
                self.footnotes
                    .iter()
                    .map(|f| (f.number, f.text.clone()))
                    .collect(),
            ),
        }
    }
}

impl Checks<'_> {
    /// By slide: a `reference-dangling` error at each `SlideRef` whose `to` is no slide's
    /// key, and a `footnote-unplaced` warning at a slide with footnotes and no `Footnotes`
    /// when the deck holds no `SourceList`. The deck is built with every one of them: what
    /// stands in the reference's place says there is no such slide.
    pub(crate) fn findings(&self, structure: &DeckStructure) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let keys: Vec<&str> = structure.slides.iter().map(|s| s.key.as_str()).collect();
        for ((node, unplaced, refs), slide) in self.slides.iter().zip(&structure.slides) {
            // The slide's tree is walked only when one of its references dangles.
            if refs.iter().any(|to| !keys.contains(&to.as_str())) {
                dangling(node, &keys, &mut out);
            }
            if *unplaced && !structure.source_list {
                out.push(
                    Diagnostic::new(
                        Code::FootnoteUnplaced,
                        format!(
                            "slide {:?}: its footnotes {:?} are shown nowhere; add a Footnotes to the slide or a SourceList to the deck",
                            slide.key, slide.footnotes
                        ),
                    )
                    .at(*node),
                );
            }
        }
        out
    }
}

/// A deck structure kept from the build that gathered it, with what its checks found and what
/// it was gathered from, for the next build to update where only slides changed whose place in
/// the structure stays: the same key, visibility, footnotes, lists and references, a title
/// apart.
///
/// Bound: one entry per child of the last tree's root and per slide.
#[derive(Debug, Clone)]
pub(crate) struct StructureMemo {
    pub(crate) structure: DeckStructure,
    /// What the structure's checks found.
    pub(crate) findings: Vec<Diagnostic>,
    /// The root's children the structure was gathered from.
    children: Children,
    /// The root's `firstSlideNum`.
    first: Option<Prop>,
    /// For each of the root's children, the slide index of it (a slide) or of each of its
    /// children (a section; `None` for a child that is no slide).
    slots: Vec<Vec<Option<usize>>>,
    /// What each slide holds, by index.
    facts: Vec<Facts>,
    /// Whether the structure answers every read as the last build's did: it was updated, no
    /// value changing.
    pub(crate) same: bool,
}

impl StructureMemo {
    /// Gathers the structure of `root` afresh ([`DeckStructure::gathered_by`]).
    pub(crate) fn gathered<'n>(
        registry: &Registry,
        root: &'n Node,
        facts_of: &mut dyn FnMut(&'n Node) -> Facts,
        child_facts: &mut dyn FnMut(&'n Node) -> Option<Arc<Vec<Facts>>>,
    ) -> StructureMemo {
        let mut facts = Vec::new();
        let (structure, checks) =
            DeckStructure::gathered_noting(registry, root, facts_of, child_facts, &mut facts);
        let findings = checks.findings(&structure);
        let mut slots = Vec::with_capacity(root.children.len());
        let mut next = 0;
        for child in root.children.iter() {
            let Child::Node(n) = child else {
                slots.push(Vec::new());
                continue;
            };
            match registry.slot_for("Presentation", child).map(|s| s.name) {
                Some("slides") => {
                    slots.push(vec![Some(next)]);
                    next += 1;
                }
                Some("sections") => {
                    let mut inner = Vec::new();
                    for c in n.children.iter() {
                        if matches!(c, Child::Node(_)) && registry.slot_for("Section", c).is_some()
                        {
                            inner.push(Some(next));
                            next += 1;
                        } else {
                            inner.push(None);
                        }
                    }
                    slots.push(inner);
                }
                _ => slots.push(Vec::new()),
            }
        }
        StructureMemo {
            structure,
            findings,
            children: root.children.clone(),
            first: root.props.get("firstSlideNum").cloned(),
            slots,
            facts,
            same: false,
        }
    }

    /// This structure updated to `root`, where `root` differs from the tree it was gathered
    /// from only by slides that keep their place in it; `None` where it does not. It yields
    /// after each slide it reads (`typecore_registry::steps`).
    pub(crate) async fn updated(
        mut self,
        registry: &Registry,
        root: &Node,
    ) -> Option<StructureMemo> {
        if root.component != "Presentation"
            || root.children.len() != self.children.len()
            || root.props.get("firstSlideNum") != self.first.as_ref()
            || declared_language(root) != self.structure.language
        {
            return None;
        }
        self.same = true;
        for at in 0..root.children.len() {
            let rewritten = self.rewritten(registry, at, &root.children[at])?;
            for slide in rewritten {
                self.take(slide);
                yield_now().await;
            }
        }
        self.children = root.children.clone();
        Some(self)
    }

    /// The slides that stand otherwise under `now`, the root's child at `at`, than in the tree
    /// the structure was gathered from, each with what it holds now: `None` where one does not
    /// keep its place in the structure ([`StructureMemo::keeps_place`]), or where the child
    /// changed what else the structure reads of it.
    pub(crate) fn rewritten(
        &self,
        registry: &Registry,
        at: usize,
        now: &Child,
    ) -> Option<Vec<Rewritten>> {
        let (was, now_node) = match (self.children.get(at)?, now) {
            (Child::Node(a), Child::Node(b)) if Shared::ptr_eq(a, b) => return Some(Vec::new()),
            (Child::Text(a), Child::Text(b)) if a == b => return Some(Vec::new()),
            (Child::Node(a), Child::Node(b)) if a.component == b.component => (a, b),
            _ => return None,
        };
        let mut out = Vec::new();
        match registry.slot_for("Presentation", now).map(|s| s.name) {
            Some("slides") => {
                let index = self.slots.get(at)?.first().copied().flatten()?;
                let facts = slide_facts(now_node);
                self.keeps_place(index, was, now_node, &facts)?;
                out.push(Rewritten { index, facts });
            }
            Some("sections") => {
                if was.props != now_node.props
                    || was.source != now_node.source
                    || was.children.len() != now_node.children.len()
                {
                    return None;
                }
                for (i, (x, y)) in was
                    .children
                    .iter()
                    .zip(now_node.children.iter())
                    .enumerate()
                {
                    match (x, y) {
                        (Child::Node(x), Child::Node(y)) if Shared::ptr_eq(x, y) => {}
                        (Child::Text(x), Child::Text(y)) if x == y => {}
                        (Child::Node(x), Child::Node(y)) => {
                            let index = (*self.slots.get(at)?.get(i)?)?;
                            let facts = Facts::of(y);
                            self.keeps_place(index, x, y, &facts)?;
                            out.push(Rewritten { index, facts });
                        }
                        _ => return None,
                    }
                }
            }
            _ if was.component == "Slide" || was.component == "Section" => return None,
            _ => {}
        }
        Some(out)
    }

    /// Whether `now`, written where `was` was as the slide at `index` and holding `facts`,
    /// leaves every value of the structure but its own title as it stands: the same key, path
    /// and visibility, the same lists, footnotes and references. A slide with footnotes or
    /// references of its own keeps its place only while the structure's checks found nothing:
    /// a finding stands where its element does.
    fn keeps_place(&self, index: usize, was: &Node, now: &Node, facts: &Facts) -> Option<()> {
        let held = self.facts.get(index)?;
        let hidden = |n: &Node| {
            matches!(n.props.get("hidden"), Some(Prop::Bool(true)))
                || matches!(n.props.get("show"), Some(Prop::Bool(false)))
        };
        let quiet = held.footnotes.is_empty() && held.refs.is_empty();
        (was.key == now.key
            && was.path == now.path
            && hidden(was) == hidden(now)
            && held.footnotes == facts.footnotes
            && held.refs == facts.refs
            && (quiet || self.findings.is_empty())
            && held.footnote_list == facts.footnote_list
            && held.source_list == facts.source_list
            && held.agendas == facts.agendas)
            .then_some(())
    }

    /// Takes a slide that keeps its place in the structure with what it holds now.
    fn take(&mut self, slide: Rewritten) {
        let Rewritten { index, facts } = slide;
        if self.facts[index].title != facts.title {
            self.same = false;
        }
        self.structure.slides[index].title.clone_from(&facts.title);
        self.facts[index] = facts;
    }

    /// Makes `slides`, those [`StructureMemo::rewritten`] answered for the children `root`
    /// holds otherwise, part of the structure, which stands for `root` from now on.
    pub(crate) fn commit(&mut self, root: &Node, slides: Vec<Rewritten>) {
        for slide in slides {
            self.take(slide);
        }
        self.children = root.children.clone();
    }

    /// The index of the slide that stands at `place` in the root's child at `at`, a section, or
    /// that is this child, at place 0.
    pub(crate) fn slide_at(&self, at: usize, place: usize) -> Option<usize> {
        self.slots.get(at)?.get(place).copied().flatten()
    }

    /// Whether the slide `slide` holds now changed its title, which the structure answers with.
    pub(crate) fn retitled(&self, slide: &Rewritten) -> bool {
        self.facts[slide.index].title != slide.facts.title
    }
}

/// A slide of the deck written otherwise in its place: its index, and what it holds now.
#[derive(Debug, Clone)]
pub(crate) struct Rewritten {
    pub(crate) index: usize,
    pub(crate) facts: Facts,
}

/// The language the deck `root` declares for its text, as the built deck's default text style
/// states it ([`typeslides_model::names::deck_language`]).
fn declared_language(root: &Node) -> Language {
    let at = |p: &Prop, key: &str| match p {
        Prop::Object(o) => o.get(key).cloned(),
        _ => None,
    };
    let lang = root
        .props
        .get("defaultTextStyle")
        .and_then(|style| at(style, "defPPr"))
        .and_then(|paragraph| at(&paragraph, "defRPr"))
        .and_then(|run| at(&run, "lang"));
    match lang {
        Some(Prop::String(tag)) => Language::from_tag(&tag).unwrap_or_default(),
        _ => Language::default(),
    }
}

/// What a slide of the root holds: the facts of its children, in order.
fn slide_facts(slide: &Node) -> Facts {
    let mut facts = Facts::default();
    for c in slide.children.iter() {
        if let Child::Node(g) = c {
            facts.extend(&Facts::of(g));
        }
    }
    facts
}

/// A `reference-dangling` error at each `SlideRef` of `node`'s tree whose `to` is none of
/// `keys`, in tree order.
fn dangling(node: &Node, keys: &[&str], out: &mut Vec<Diagnostic>) {
    if OFF_SLIDE.contains(&node.component.as_str()) {
        return;
    }
    if node.component == "SlideRef" {
        if let Some(Prop::String(to)) = node.props.get("to")
            && !keys.contains(&to.as_str())
        {
            out.push(
                Diagnostic::new(
                    Code::ReferenceDangling,
                    format!("<SlideRef> no slide has the key {to:?}"),
                )
                .prop("to")
                .actual(to.as_str())
                .expected(nearest(to, keys.iter().copied(), 5))
                .at(node),
            );
        }
        return;
    }
    for child in &node.children {
        if let Child::Node(n) = child {
            dangling(n, keys, out);
        }
    }
}

/// One value of the deck structure an expansion read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum StructureRead {
    /// The sections' names.
    SectionNames,
    /// The sections' names, each with its first slide's number.
    Sections,
    /// The section index of the slide of a key.
    SectionOf(SlideKey),
    /// The number and title of the slide of a key.
    Slide(SlideKey),
    /// What stands where a reference names a slide the deck does not have.
    NoSlide,
    /// The number of a footnote.
    Footnote(FootnoteId),
    /// The numbers and texts of the footnotes on the slide of a key.
    FootnotesOf(SlideKey),
    /// The numbers and texts of every footnote.
    AllFootnotes,
}

/// What a [`StructureRead`] answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Answer {
    Names(Vec<String>),
    Sections(Vec<(String, Option<u32>)>),
    Section(Option<usize>),
    Slide(Option<(u32, String)>),
    /// Words in the deck's language, `None` outside a deck.
    Words(Option<&'static str>),
    Footnote(Option<u32>),
    Footnotes(Vec<(u32, String)>),
}

/// The values of the deck structure an expansion read, each with what it answered, and the
/// key of the slide it stood on when a read named that slide.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StructureReads {
    here: Option<SlideKey>,
    reads: Vec<(StructureRead, Answer)>,
}

impl StructureReads {
    /// Reads `read` in `structure`, noting it.
    pub(crate) fn read(&mut self, structure: &DeckStructure, read: StructureRead) -> Answer {
        let answer = structure.answer(&read);
        if !self.reads.iter().any(|(r, _)| *r == read) {
            self.reads.push((read, answer.clone()));
        }
        answer
    }

    /// Notes that a read named the slide `here` the expansion stands on: the result is taken
    /// again only on the slide of that key.
    pub(crate) fn stood_on(&mut self, here: &str) {
        self.here = Some(here.to_string());
    }

    /// Whether nothing was read.
    pub fn is_empty(&self) -> bool {
        self.reads.is_empty()
    }

    /// The values read, each with what it answered.
    pub fn reads(&self) -> &[(StructureRead, Answer)] {
        &self.reads
    }

    /// Whether every value read answers the same in `structure`, on the slide `here`.
    pub fn hold_in(&self, structure: &DeckStructure, here: Option<&str>) -> bool {
        self.here.as_deref().is_none_or(|h| here == Some(h))
            && self
                .reads
                .iter()
                .all(|(read, answer)| structure.answer(read) == *answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_in_place_of_no_slide_has_words_in_every_language() {
        for language in Language::ALL {
            assert_eq!(CATALOG.keys(language), ["structure-no-slide"]);
            assert!(!no_slide_text(language).is_empty(), "{language:?}");
        }
        assert_eq!(no_slide_text(Language::Korean), "#참조 없음");
    }
}
