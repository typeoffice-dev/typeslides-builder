//! The accessibility diagnostics (`docs/design/agent-authoring.md`, accessibility
//! diagnostics) and the glue of the per-slide checks: `alt-text-missing`,
//! `slide-title-missing`, `slide-title-duplicate`, `reading-order` and
//! `table-header-missing`, and the composition checks of [`super::composition`].
//!
//! Every check of one slide reads that slide's elements only, so its result is kept with
//! the slide's measured texts ([`super::InventoryCache`]) and taken again while the slide
//! and the inputs beside it (the planned intent and the alignment tolerance) are the ones
//! checked last. A result names its elements by location, never by source position: the
//! source positions of a slide's elements move when an edit changes the lines above it.

use std::collections::{BTreeMap, BTreeSet};

use typecore_layout::NodeKind;
use typecore_layout::taffy::{Display, FlexDirection, GridPlacement, Style};
use typecore_model::schema::a;
use typecore_registry::layout::PlanNode;
use typecore_registry::{Code, Diagnostic};
use typeslides_model::graphic_data;
use typeslides_model::schema::p;
use typeslides_registry::Registry;
use typeslides_registry::plan::{PatternIntent, PlanFile};

use super::calls::SlideCalls;
use super::composition;
use super::found::Found;
use super::inventory::{Item, Kind, Rect, Slide};
use crate::DeckModel;
use crate::config::DeckConfig;

/// What a table graphic frame shows of its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TableFacts {
    /// Whether the table's first row is marked as its header (`a:tblPr firstRow`).
    pub first_row: bool,
    /// The rows with text in a cell.
    pub text_rows: usize,
}

/// The facts of a graphic frame that shows a table.
pub(super) fn table_facts(frame: &p::GraphicalObjectFrame) -> Option<TableFacts> {
    let data = frame.graphic.as_deref()?.graphic_data.as_deref()?;
    if data.uri.as_deref() != Some(graphic_data::TABLE) {
        return None;
    }
    let table = data.content.iter().find_map(|c| match c {
        a::GraphicalObjectDataContentChoice::Tbl(t) => Some(t.as_ref()),
        _ => None,
    })?;
    let cell_has_text = |cell: &a::TableCell| {
        cell.tx_body.as_deref().is_some_and(|body| {
            body.p.iter().flat_map(|p| &p.choice).any(|run| match run {
                a::TextParagraphChoiceChoice::R(r) => has_words(r.t.as_deref()),
                a::TextParagraphChoiceChoice::Fld(f) => has_words(f.t.as_deref()),
                a::TextParagraphChoiceChoice::Br(_) | a::TextParagraphChoiceChoice::M(_) => false,
            })
        })
    };
    Some(TableFacts {
        first_row: table
            .tbl_pr
            .as_deref()
            .and_then(|p| p.first_row)
            .unwrap_or(false),
        text_rows: table
            .tr
            .iter()
            .filter(|row| row.tc.iter().any(cell_has_text))
            .count(),
    })
}

fn has_words(text: Option<&str>) -> bool {
    text.is_some_and(|t| !t.trim().is_empty())
}

/// What a slide's checks read beside the slide.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Inputs {
    /// The slide's planned intent.
    pub intent: Option<PatternIntent>,
    /// The deck policy's `alignmentTolerance`, in EMU.
    pub tolerance: Option<i64>,
}

/// The inputs of every slide's checks: the plan file's intents and the policy.
#[derive(Debug, Default)]
pub(super) struct Checks {
    intents: BTreeMap<String, PatternIntent>,
    tolerance: Option<i64>,
    /// The texts are read for fitting them to their boxes: an overflowing text's fitting
    /// size is not searched for.
    pub fitting: bool,
}

impl Checks {
    pub fn new(plan: Option<&PlanFile>, config: &DeckConfig) -> Self {
        Checks {
            intents: plan
                .into_iter()
                .flat_map(|p| &p.slides)
                .filter_map(|s| Some((s.key.clone(), s.intent?)))
                .collect(),
            tolerance: config.policy.alignment_tolerance.map(|t| t.emu() as i64),
            fitting: false,
        }
    }

    /// No inputs beside the texts themselves, which are read for fitting them to their boxes.
    pub fn for_fitting() -> Self {
        Checks {
            fitting: true,
            ..Checks::default()
        }
    }

    pub fn of(&self, slide: &str) -> Inputs {
        Inputs {
            intent: self.intents.get(slide).copied(),
            tolerance: self.tolerance,
        }
    }
}

/// A finding of one slide before it is placed: the element it concerns by location.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Raw {
    pub code: Code,
    /// The location of the element in the slide's shape tree; none for the slide.
    pub at: Option<Vec<usize>>,
    pub message: String,
    pub actual: Option<String>,
    pub expected: Vec<String>,
}

impl Raw {
    pub fn new(code: Code, at: Option<&Item<'_>>, message: String) -> Self {
        Raw {
            code,
            at: at.map(|i| i.location.clone()),
            message,
            actual: None,
            expected: Vec::new(),
        }
    }

    pub fn actual(mut self, actual: impl Into<String>) -> Self {
        self.actual = Some(actual.into());
        self
    }

    pub fn expected<I, S>(mut self, expected: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.expected = expected.into_iter().map(Into::into).collect();
        self
    }
}

/// A slide's title: where it stands and its words with the whitespace normalized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Title {
    pub at: Vec<usize>,
    pub text: String,
}

/// The checks made of one slide.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Checked {
    pub inputs: Inputs,
    pub raw: Vec<Raw>,
    /// The slide's title placeholder, none when it has none.
    pub title: Option<Title>,
    /// Where the elements stand whose place in the written order is not the one they read at.
    pub out_of_order: Vec<Vec<usize>>,
}

/// Every per-slide check of `slide`.
pub(super) fn check(slide: &Slide<'_>, model: &DeckModel, inputs: Inputs) -> Checked {
    let mut raw = Vec::new();
    let title = title_of(slide);
    alt_text(slide, &slide.calls, &mut raw);
    missing_title(slide, title.as_ref(), &mut raw);
    let out_of_order = reading_order(
        slide,
        &slide.calls,
        model.deck.presentation.rtl.unwrap_or(false),
        &mut raw,
    );
    table_header(slide, &mut raw);
    composition::run(slide, inputs, &mut raw);
    Checked {
        inputs,
        raw,
        title,
        out_of_order,
    }
}

/// The codes of one slide's checks.
pub(super) fn local(slide: &Slide<'_>, out: &mut Found) {
    for raw in &slide.checked.raw {
        let item = raw
            .at
            .as_ref()
            .and_then(|at| slide.items.iter().find(|i| &i.location == at));
        let mut d = Diagnostic::new(raw.code, raw.message.clone());
        d.actual.clone_from(&raw.actual);
        d.expected.clone_from(&raw.expected);
        match item {
            Some(item) => out.at(slide, item, d),
            None => out.slide(slide.index, d),
        }
    }
}

/// `slide-title-duplicate` across the slides, each with its index, key and title: the later
/// of two slides whose titles are the same.
pub(super) fn titles<'t>(
    slides: impl Iterator<Item = (usize, &'t str, Option<&'t Title>)>,
    out: &mut Found,
) {
    let mut first: BTreeMap<&str, &str> = BTreeMap::new();
    for (index, key, title) in slides {
        let Some(title) = title.filter(|t| !t.text.is_empty()) else {
            continue;
        };
        match first.get(title.text.as_str()) {
            Some(earlier) => out.element(
                (index, title.at.clone()),
                Diagnostic::new(
                    Code::SlideTitleDuplicate,
                    format!(
                        "slide {key:?}: its title {:?} is the title of slide {earlier:?}",
                        title.text
                    ),
                )
                .actual(title.text.clone()),
            ),
            None => {
                first.insert(&title.text, key);
            }
        }
    }
}

/// Whether a placeholder `type` is a title.
pub(super) fn is_title(item: &Item<'_>) -> bool {
    matches!(item.placeholder.as_ref(), Some((ty, _)) if ty == "title" || ty == "ctrTitle")
}

/// The title placeholder of a slide: the first one in drawing order.
fn title_of(slide: &Slide<'_>) -> Option<Title> {
    let item = slide.items.iter().find(|i| is_title(i))?;
    let mut text = String::new();
    if let Some(body) = &item.text {
        let mut paragraph = None;
        for run in &body.runs {
            if paragraph.is_some_and(|p| p != run.paragraph) || run.break_before {
                text.push(' ');
            }
            paragraph = Some(run.paragraph);
            text.push_str(&run.text);
        }
    }
    Some(Title {
        at: item.location.clone(),
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
    })
}

fn missing_title(slide: &Slide<'_>, title: Option<&Title>, raw: &mut Vec<Raw>) {
    match title {
        None => raw.push(Raw::new(
            Code::SlideTitleMissing,
            None,
            format!(
                "slide {:?}: the slide has no title placeholder (type title or ctrTitle)",
                slide.key
            ),
        )),
        Some(title) if title.text.is_empty() => {
            let item = slide.items.iter().find(|i| i.location == title.at);
            raw.push(Raw::new(
                Code::SlideTitleMissing,
                item,
                format!("slide {:?}: the title placeholder holds no text", slide.key),
            ));
        }
        Some(_) => {}
    }
}

/// What kind of element an alt text is missing from, when the element needs one.
fn needs_alt_text(item: &Item<'_>) -> Option<&'static str> {
    match item.kind {
        Kind::Picture => Some("picture"),
        Kind::Frame => Some(match item.graphic {
            Some(graphic_data::CHART | graphic_data::EXTENDED_CHART) => "chart",
            Some(graphic_data::DIAGRAM) => "diagram",
            Some(graphic_data::TABLE) => "table",
            _ => "graphic frame",
        }),
        Kind::Shape if item.placeholder.is_none() && !item.has_text() => Some("shape"),
        _ => None,
    }
}

/// `alt-text-missing`: a picture, chart, graphic frame, media, OLE object or shape with no
/// text that has neither alt text nor a decorative mark; the picture of a sound the show
/// hides, a narration's among them, is none of them. An element a library component
/// expanded to is reported only when the component takes an alt text prop.
fn alt_text(slide: &Slide<'_>, calls: &SlideCalls, raw: &mut Vec<Raw>) {
    for item in &slide.items {
        let Some(kind) = needs_alt_text(item) else {
            continue;
        };
        if item.has_descr || item.background || item.unseen {
            continue;
        }
        if !author_can_describe(item, calls) {
            continue;
        }
        raw.push(
            Raw::new(
                Code::AltTextMissing,
                Some(item),
                format!(
                    "slide {:?}: a {kind} has neither alt text nor a decorative mark",
                    slide.key
                ),
            )
            .expected(["descr", "decorative"]),
        );
    }
}

/// The library component whose expansion `item` is part of.
fn library_call_of<'c>(item: &Item<'_>, calls: &'c SlideCalls) -> Option<&'c str> {
    let source = item.site?.site.source.as_ref()?;
    calls.last(source)
}

/// Whether the author can give `item` alt text: the component that wrote it takes a prop for
/// it. A library component's expansion is judged by the library component called, any other
/// element by the component written at its site; an element with no written site (an
/// imported one) is the author's to describe.
fn author_can_describe(item: &Item<'_>, calls: &SlideCalls) -> bool {
    let registry = Registry::shared();
    if let Some(name) = library_call_of(item, calls) {
        return registry.takes_alt_text(name);
    }
    item.site
        .and_then(|s| s.site.element.as_ref())
        .is_none_or(|e| registry.takes_alt_text(&e.component))
}

/// `table-header-missing`: a table with text in two rows or more whose first row is not
/// marked as its header.
fn table_header(slide: &Slide<'_>, raw: &mut Vec<Raw>) {
    for item in &slide.items {
        if let Some(table) = item.table.filter(|t| !t.first_row && t.text_rows >= 2) {
            raw.push(
                Raw::new(
                    Code::TableHeaderMissing,
                    Some(item),
                    format!(
                        "slide {:?}: a table of {} rows with text has no header row",
                        slide.key, table.text_rows
                    ),
                )
                .actual("firstRow off")
                .expected(["firstRow on"]),
            );
        }
    }
}

/// The locations of the leaves of `node` a layout may seat in another order than they are
/// written: those of an item placed on a grid line of its own and those of a container laid
/// out in reverse.
fn rearranged(node: &PlanNode, moved: bool, out: &mut BTreeSet<Vec<usize>>) {
    let style = node.style.style();
    match &node.kind {
        NodeKind::Leaf(el) => {
            if moved || explicit_cell(&style) {
                out.insert(el.location.clone());
            }
        }
        NodeKind::Container(children) => {
            let reversed = style.display == Display::Flex
                && matches!(
                    style.flex_direction,
                    FlexDirection::RowReverse | FlexDirection::ColumnReverse
                );
            let here = moved || explicit_cell(&style);
            for child in children {
                rearranged(child, here || reversed, out);
            }
        }
    }
}

fn explicit_cell(style: &Style) -> bool {
    [
        &style.grid_row.start,
        &style.grid_row.end,
        &style.grid_column.start,
        &style.grid_column.end,
    ]
    .into_iter()
    .any(|line| matches!(line, GridPlacement::Line(_)))
}

/// The words an element's text begins with, for a message.
fn excerpt(item: &Item<'_>) -> String {
    let words: String = item
        .text
        .iter()
        .flat_map(|t| &t.runs)
        .map(|r| r.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = words.chars().take(24).collect();
    if words.chars().count() > 24 {
        out.push('…');
    }
    out
}

/// Whether two frames stand in one line of reading: their tops differ by no more than half
/// the lower of their heights.
fn one_line(a: Rect, b: Rect) -> bool {
    (b.y - a.y).abs() * 2 <= a.h.min(b.h)
}

/// The elements of `siblings` in the order a reader takes them: line by line from the top,
/// each line from the left (from the right in a right-to-left deck).
fn visible_order(siblings: &[(usize, Rect)], rtl: bool) -> Vec<usize> {
    let mut by_top: Vec<(usize, Rect)> = siblings.to_vec();
    by_top.sort_by_key(|(n, r)| (r.y, r.x, *n));
    let mut lines: Vec<Vec<(usize, Rect)>> = Vec::new();
    for entry in by_top {
        match lines.last_mut() {
            Some(line) if one_line(line[0].1, entry.1) => line.push(entry),
            _ => lines.push(vec![entry]),
        }
    }
    let mut out = Vec::with_capacity(siblings.len());
    for mut line in lines {
        if rtl {
            line.sort_by_key(|(n, r)| (std::cmp::Reverse(r.right()), *n));
        } else {
            line.sort_by_key(|(n, r)| (r.x, *n));
        }
        out.extend(line.into_iter().map(|(n, _)| n));
    }
    out
}

/// `reading-order`: the text elements a layout may seat in another order than they are
/// written (free-position elements, items on grid lines of their own, items of a container
/// laid out in reverse), listed in the order written and in the order they read, reported
/// where the two first differ. Items filled in order read as written, and the elements a
/// library component expanded to are the component's to order, a call standing for its first
/// element. Answers where every element stands that is not written where it reads.
fn reading_order(
    slide: &Slide<'_>,
    calls: &SlideCalls,
    rtl: bool,
    raw: &mut Vec<Raw>,
) -> Vec<Vec<usize>> {
    let mut out_of_order = Vec::new();
    let mut moved = BTreeSet::new();
    if let Some(root) = slide.plan {
        rearranged(root, false, &mut moved);
    }
    let mut called = BTreeSet::new();
    let mut by_parent: BTreeMap<&[usize], Vec<(usize, Rect)>> = BTreeMap::new();
    for (n, item) in slide.items.iter().enumerate() {
        if !item.has_text() || matches!(item.kind, Kind::Group | Kind::Other) {
            continue;
        }
        // The order a library component writes its elements in is the component's: a call
        // stands for its first element.
        if library_call_of(item, calls).is_some()
            && let Some(element) = item.site.map(|s| &s.site)
            && let Some(source) = element.source.as_ref()
            && !called.insert((source, element.element.as_ref().map(|e| &e.path)))
        {
            continue;
        }
        let free = !slide.laid_out.contains(&item.location);
        if !(free || moved.contains(&item.location)) {
            continue;
        }
        if let Some(frame) = item.frame {
            by_parent.entry(item.parent()).or_default().push((n, frame));
        }
    }
    for siblings in by_parent.values().filter(|s| s.len() > 1) {
        let written: Vec<usize> = siblings.iter().map(|(n, _)| *n).collect();
        let read = visible_order(siblings, rtl);
        let Some(position) = written.iter().zip(&read).position(|(w, r)| w != r) else {
            continue;
        };
        out_of_order.extend(
            written
                .iter()
                .zip(&read)
                .filter(|(w, r)| w != r)
                .map(|(w, _)| slide.items[*w].location.clone()),
        );
        let name = |ns: &[usize]| -> Vec<String> {
            ns.iter()
                .take(6)
                .map(|n| excerpt(&slide.items[*n]))
                .collect()
        };
        raw.push(
            Raw::new(
                Code::ReadingOrder,
                Some(&slide.items[written[position]]),
                format!(
                    "slide {:?}: the text elements are not written in the order they read; at position {} the source has {:?} and the slide reads {:?}",
                    slide.key,
                    position + 1,
                    excerpt(&slide.items[written[position]]),
                    excerpt(&slide.items[read[position]]),
                ),
            )
            .actual(name(&written).join(" | "))
            .expected([name(&read).join(" | ")]),
        );
    }
    out_of_order
}
