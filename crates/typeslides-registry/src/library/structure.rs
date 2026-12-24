//! The components that read the deck structure: the agenda of the deck's sections, a
//! footnote's mark, the footnotes of a slide and of the deck, and a reference to a slide
//! (`docs/design/deck-inputs.md`, 「덱 구조를 읽는 컴포넌트」). Each reads the structure
//! through its call, which notes what it read.

use std::collections::BTreeMap;
use std::ops::Range;

use super::{Call, Expanded, Scope, deep_merge, js, node, num, obj, read_structure, text};
use crate::lint::FILLS;
use crate::structure::{Answer, DeckStructure, FootnoteId, StructureRead, footnote_text};
use typecore_registry::node::{Child, Node, Prop};
use typecore_registry::{Code, Diagnostic};

/// The bullet's hang of a numbered agenda, in EMU, as a bulleted list hangs it.
const HANG: f64 = 228_600.0;

/// A footnote mark's baseline: raised as PowerPoint's superscript raises it.
const SUPERSCRIPT: &str = "30%";

/// The text props a structure component hands to every run it writes.
const TEXT_PROPS: &[&str] = &["size", "color"];

/// The call's text props, taken out of it.
fn text_props(call: &mut Call<'_>) -> BTreeMap<String, Prop> {
    TEXT_PROPS
        .iter()
        .filter_map(|k| call.take(k).map(|v| ((*k).to_string(), v)))
        .collect()
}

fn run(props: BTreeMap<String, Prop>, value: &str) -> Child {
    Child::from(node("R", props, vec![Child::Text(value.to_string())]))
}

/// A footnote's number as a raised run of `props`.
fn mark(props: BTreeMap<String, Prop>, number: &str) -> Node {
    let raised = BTreeMap::from([("rPr".to_string(), obj([("baseline", text(SUPERSCRIPT))]))]);
    node(
        "R",
        deep_merge(props, raised),
        vec![Child::Text(number.to_string())],
    )
}

/// How the run a call writes looks: the run's own props the call states, what remains of its
/// props once its own are taken.
fn look(call: Call<'_>) -> Result<BTreeMap<String, Prop>, String> {
    match call.props.get("rPr") {
        None | Some(Prop::Null | Prop::Object(_)) => Ok(call.props),
        Some(_) => Err("rPr is an object of a run's schema props".into()),
    }
}

/// `look` in the solid color `color`, whatever fill it states.
fn colored(mut look: BTreeMap<String, Prop>, color: &str) -> BTreeMap<String, Prop> {
    look.remove("fill");
    if let Some(Prop::Object(schema)) = look.get_mut("rPr") {
        schema.retain(|name, _| !FILLS.contains(&name.as_str()));
    }
    look.insert("color".to_string(), text(color));
    look
}

/// A paragraph of a footnote list: the raised number, then the text.
fn footnote_line(props: &BTreeMap<String, Prop>, number: u32, value: &str) -> Child {
    Child::from(node(
        "P",
        BTreeMap::new(),
        vec![
            Child::from(mark(props.clone(), &number.to_string())),
            run(props.clone(), &format!(" {value}")),
        ],
    ))
}

/// A text box of the call's remaining props holding `paragraphs`.
fn text_box(call: Call<'_>, paragraphs: Vec<Child>) -> Expanded {
    Ok(node("TextBox", call.props, paragraphs))
}

/// The deck's section names, one paragraph each; `highlight` (`"current"` by default, the
/// section the call's slide is in; a section's name; or `"none"`) is set bold, `numbered`
/// numbers the paragraphs and `pageNumbers` writes each section's first slide number after a
/// tab.
pub(super) fn agenda(mut call: Call<'_>) -> Expanded {
    let highlight = match call.take("highlight") {
        None => "current".to_string(),
        Some(Prop::String(s)) => s,
        Some(_) => return Err("highlight is \"current\", \"none\" or a section's name".into()),
    };
    let numbered = call.take("numbered").is_some_and(|p| js::truthy(&p));
    let page_numbers = call.take("pageNumbers").is_some_and(|p| js::truthy(&p));
    let props = text_props(&mut call);
    // The first slide numbers are read only where they are written, so a slide put before
    // a section leaves an agenda without them as it was.
    let sections: Vec<(String, Option<u32>)> = if page_numbers {
        match call.structure(StructureRead::Sections) {
            Answer::Sections(sections) => sections,
            _ => Vec::new(),
        }
    } else {
        match call.structure(StructureRead::SectionNames) {
            Answer::Names(names) => names.into_iter().map(|n| (n, None)).collect(),
            _ => Vec::new(),
        }
    };
    let current = match highlight.as_str() {
        "none" => None,
        "current" => match call.here() {
            Some(here) => match call.structure(StructureRead::SectionOf(here.to_string())) {
                Answer::Section(section) => section,
                _ => None,
            },
            None => None,
        },
        name => sections.iter().position(|(n, _)| n == name),
    };
    let paragraphs = sections
        .iter()
        .enumerate()
        .map(|(i, (name, first))| {
            let mut run_props = props.clone();
            if current == Some(i) {
                run_props.insert("bold".to_string(), Prop::Bool(true));
            }
            let mut runs = vec![run(run_props.clone(), name)];
            if page_numbers && let Some(n) = first {
                runs.push(run(run_props, &format!("\t{n}")));
            }
            let mut paragraph = BTreeMap::new();
            if numbered {
                paragraph.insert(
                    "bullet".to_string(),
                    obj([("autoNumber", text("arabicPeriod"))]),
                );
                paragraph.insert("marginLeft".to_string(), num(HANG));
                paragraph.insert("indent".to_string(), num(-HANG));
            }
            Child::from(node("P", paragraph, runs))
        })
        .collect();
    text_box(call, paragraphs)
}

/// An `agenda-highlight-unknown` warning at an `Agenda` call in a deck whose `highlight`
/// is neither `"current"`, `"none"` nor the name of a section; `expected` is the deck's
/// section names. The section names are read through the expansion's noted reads, so a
/// kept expansion is taken again, and the warning made again, when a section is renamed.
pub(super) fn agenda_notes(call: &Node, scope: Scope<'_>) -> Option<Diagnostic> {
    let Some(Prop::String(highlight)) = call.props.get("highlight") else {
        return None;
    };
    if !scope.structure.is_some_and(|s| s.deck) || matches!(highlight.as_str(), "current" | "none")
    {
        return None;
    }
    let Answer::Names(names) =
        read_structure(scope.structure, scope.reads, StructureRead::SectionNames)
    else {
        return None;
    };
    if names.contains(highlight) {
        return None;
    }
    Some(
        Diagnostic::new(
            Code::AgendaHighlightUnknown,
            format!("<Agenda> highlight {highlight:?} is no section of the deck"),
        )
        .prop("highlight")
        .actual(highlight.as_str())
        .expected(names)
        .at(call),
    )
}

/// What names the footnote `call` writes: its `id`, or its text when it has none; `None`
/// for a call with neither.
pub(crate) fn footnote_id(call: &Node) -> Option<FootnoteId> {
    match call.props.get("id") {
        Some(Prop::String(id)) => Some(FootnoteId::Id(id.clone())),
        Some(_) => None,
        None => Some(FootnoteId::Text(footnote_text(call))).filter(|id| match id {
            FootnoteId::Text(t) => !t.is_empty(),
            FootnoteId::Id(_) => true,
        }),
    }
}

/// A footnote's mark: its number, raised, as a run that looks as the call states. Its `id`
/// (or, with none, its text) names it, and a footnote of the same name has the same number.
/// Expanded outside a deck, the mark is `*`.
pub(super) fn footnote(mut call: Call<'_>) -> Expanded {
    let value = footnote_text(&node("Footnote", BTreeMap::new(), call.children.to_vec()));
    let id = match call.take("id") {
        Some(Prop::String(id)) => FootnoteId::Id(id),
        Some(_) => return Err("id is a string".into()),
        None if value.is_empty() => return Err("holds its footnote's text".into()),
        None => FootnoteId::Text(value),
    };
    let number = match call.structure(StructureRead::Footnote(id)) {
        Answer::Footnote(Some(number)) => number.to_string(),
        _ => OUTSIDE.to_string(),
    };
    Ok(mark(look(call)?, &number))
}

/// What a footnote's mark and a slide reference's number show outside a deck.
const OUTSIDE: &str = "*";

/// The footnotes on the call's slide, each its number and text, in number order.
pub(super) fn footnotes(mut call: Call<'_>) -> Expanded {
    let props = text_props(&mut call);
    let notes = match call.here() {
        Some(here) => match call.structure(StructureRead::FootnotesOf(here.to_string())) {
            Answer::Footnotes(notes) => notes,
            _ => Vec::new(),
        },
        None => Vec::new(),
    };
    let paragraphs = notes
        .iter()
        .map(|(n, value)| footnote_line(&props, *n, value))
        .collect();
    text_box(call, paragraphs)
}

/// Every footnote of the deck in number order, under `title` when it has one.
pub(super) fn source_list(mut call: Call<'_>) -> Expanded {
    let title = match call.take("title") {
        None => None,
        Some(Prop::String(s)) => Some(s),
        Some(_) => return Err("title is a string".into()),
    };
    let props = text_props(&mut call);
    let Answer::Footnotes(notes) = call.structure(StructureRead::AllFootnotes) else {
        return Err("the deck structure answers no footnotes".into());
    };
    let mut paragraphs = Vec::new();
    if let Some(title) = title {
        let mut heading = props.clone();
        heading.insert("bold".to_string(), Prop::Bool(true));
        paragraphs.push(Child::from(node(
            "P",
            BTreeMap::new(),
            vec![run(heading, &title)],
        )));
    }
    paragraphs.extend(
        notes
            .iter()
            .map(|(n, value)| footnote_line(&props, *n, value)),
    );
    text_box(call, paragraphs)
}

/// What a number a structure component writes counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Numbered {
    /// The footnote of this number.
    Footnote(u32),
    /// The first slide of the section of this index.
    Section(usize),
}

/// A number of the deck structure among the words a structure component writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenNumber {
    /// The paragraph it stands in.
    pub paragraph: usize,
    /// Its characters there.
    pub chars: Range<usize>,
    /// What it counts.
    pub of: Numbered,
}

/// A section's name among the words a structure component writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenName {
    /// The index of the section.
    pub section: usize,
    /// The paragraph its name stands in.
    pub paragraph: usize,
    /// Its characters there.
    pub chars: Range<usize>,
}

/// The names of the sections among the words `call` writes in a deck of `structure`, in reading
/// order: an `Agenda`'s, whose source is the `Section` that states the name. None for another
/// component.
pub fn written_names(call: &Node, structure: &DeckStructure) -> Vec<WrittenName> {
    if call.component != "Agenda" {
        return Vec::new();
    }
    structure
        .sections
        .iter()
        .enumerate()
        .map(|(i, section)| WrittenName {
            section: i,
            paragraph: i,
            chars: 0..section.name.chars().count(),
        })
        .collect()
}

/// The numbers among the words `call` writes where it stands on the slide `here` of a deck of
/// `structure`, in reading order: the footnotes' of a `Footnotes` and a `SourceList`, the slide
/// numbers of an `Agenda` that writes them. None for another component.
pub fn written_numbers(
    call: &Node,
    structure: &DeckStructure,
    here: Option<&str>,
) -> Vec<WrittenNumber> {
    let stated = |name: &str| call.props.get(name).filter(|p| **p != Prop::Null);
    // A list's paragraphs stand under the `before` ones it writes over them.
    let listed = |read: StructureRead, before: usize| match structure.answer(&read) {
        Answer::Footnotes(notes) => notes
            .iter()
            .enumerate()
            .map(|(i, (number, _))| WrittenNumber {
                paragraph: before + i,
                chars: 0..number.to_string().len(),
                of: Numbered::Footnote(*number),
            })
            .collect(),
        _ => Vec::new(),
    };
    match call.component.as_str() {
        "Footnotes" => here.map_or_else(Vec::new, |here| {
            listed(StructureRead::FootnotesOf(here.to_string()), 0)
        }),
        "SourceList" => listed(
            StructureRead::AllFootnotes,
            usize::from(stated("title").is_some()),
        ),
        "Agenda" if stated("pageNumbers").is_some_and(js::truthy) => {
            let Answer::Sections(sections) = structure.answer(&StructureRead::Sections) else {
                return Vec::new();
            };
            sections
                .iter()
                .enumerate()
                .filter_map(|(i, (name, first))| {
                    // The number stands after the name and a tab.
                    let start = name.chars().count() + 1;
                    let number = first.as_ref()?.to_string();
                    Some(WrittenNumber {
                        paragraph: i,
                        chars: start..start + number.len(),
                        of: Numbered::Section(i),
                    })
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The color of what stands in place of a reference to no slide.
const NO_SLIDE_COLOR: &str = "#C42B1C";

/// The number and title of the slide of `to`, in `format` (`{n}` and `{title}` replaced,
/// `"{n}"` by default), as a run that looks as the call states and jumps to that slide. A key
/// no slide of the deck has
/// (reported `reference-dangling` by the structure's checks) writes in red, in the deck's
/// language, that there is no such slide; a call outside a deck writes `*` for the number and
/// no title. Neither jumps.
pub(super) fn slide_ref(mut call: Call<'_>) -> Expanded {
    let to = match call.take("to") {
        Some(Prop::String(to)) => to,
        Some(_) => return Err("to is a slide's key".into()),
        None => return Err("needs to, a slide's key".into()),
    };
    let format = match call.take("format") {
        None => "{n}".to_string(),
        Some(Prop::String(f)) => f,
        Some(_) => return Err("format is a string".into()),
    };
    let shown = |number: &str, title: &str| format.replace("{n}", number).replace("{title}", title);
    let (props, shown) = match call.structure(StructureRead::Slide(to.clone())) {
        Answer::Slide(Some((number, title))) => {
            let mut props = look(call)?;
            props.insert("href".to_string(), text(&format!("slide:{to}")));
            (props, shown(&number.to_string(), &title))
        }
        _ => match call.structure(StructureRead::NoSlide) {
            Answer::Words(Some(words)) => (colored(look(call)?, NO_SLIDE_COLOR), words.to_string()),
            _ => (look(call)?, shown(OUTSIDE, "")),
        },
    };
    Ok(node("R", props, vec![Child::Text(shown)]))
}
