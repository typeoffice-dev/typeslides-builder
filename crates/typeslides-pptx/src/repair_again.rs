//! A slide part the presentation lists more than once, made good as PowerPoint 16.114's repair
//! makes it good (`testing/powerpoint-probes/sections`, `part-twice`).
//!
//! PowerPoint asks to repair such a package. The first entry of the slide list keeps the slide;
//! every later one keeps its place and its identifier as an empty slide, as a slide without a part
//! does ([`repair_missing`](crate::repair_missing)). Here each later entry takes a relationship to
//! a part of its own, which the package then lacks.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_ooxml::attribute_value;
use typecore_package::limits::LimitExceeded;

use crate::assemble::rel::SLIDE;
use crate::disassemble::{RawRel, rels_name};
use crate::ink::bom;
use crate::merge::{relative, write_rels};
use crate::repair::valid_part_name;
use crate::repair_held::{Added, Parts};

/// The relationship the entry `entry` of the slide list names: the attribute's name and its value.
fn relationship(entry: &BytesStart<'_>) -> Option<(String, String)> {
    entry
        .attributes()
        .with_checks(false)
        .flatten()
        .filter(|a| a.key.prefix().is_some() && a.key.local_name().as_ref() == "id")
        .find_map(|a| {
            let id = attribute_value(&a).ok()?.into_owned();
            Some((a.key.as_ref().to_string(), id))
        })
}

/// The tag of `entry`, which closes the element too when `closed`, with the relationship `id` in
/// place of the one its attribute `named` states.
fn renamed(entry: &BytesStart<'_>, closed: bool, named: &str, id: &str) -> String {
    let name = entry.name();
    let mut tag = BytesStart::new(name.as_ref());
    for a in entry.attributes().with_checks(false).flatten() {
        let key = a.key.as_ref();
        if key == named {
            continue;
        }
        if let Ok(value) = attribute_value(&a) {
            tag.push_attribute((key, &*value));
        }
    }
    tag.push_attribute((named, id));
    let tag: &str = &tag;
    format!("<{tag}{}", if closed { "/>" } else { ">" })
}

/// The slide parts the relationships of the part `presentation` lead to, by their identifiers.
fn targets(parts: &Parts<'_>, presentation: &str) -> HashMap<String, String> {
    parts
        .rels(presentation)
        .into_iter()
        .filter(|r| !r.external && valid_part_name(&r.target))
        .map(|r| (r.id, r.target))
        .collect()
}

/// An entry of the slide list whose part an entry before it lists.
struct Again<'x, 't> {
    part: &'t str,
    entry: &'x BytesStart<'x>,
    closed: bool,
    /// The name of the attribute that states its relationship.
    named: String,
    /// Where its tag stands in the presentation part.
    at: Range<usize>,
}

/// Shows `visit` each entry of the slide list in the presentation part `xml` that lists one of
/// `targets` again, in their order. An entry is looked at and let go: a list may hold hundreds of
/// thousands of them.
fn entries<'t>(
    xml: &[u8],
    targets: &'t HashMap<String, String>,
    mut visit: impl FnMut(Again<'_, 't>),
) {
    let mut listed: HashSet<&str> = HashSet::new();
    // The reader counts from behind a byte order mark.
    let skip = bom(xml);
    let mut reader = Reader::from_reader(xml);
    loop {
        let start = reader.buffer_position();
        let event = reader.read_event();
        let (entry, closed) = match &event {
            Ok(Event::Start(e)) => (e, false),
            Ok(Event::Empty(e)) => (e, true),
            Ok(Event::Eof) | Err(_) => return,
            _ => continue,
        };
        if entry.local_name().as_ref() != "sldId" {
            continue;
        }
        let Some((named, id)) = relationship(entry) else {
            continue;
        };
        let Some(part) = targets.get(&id).filter(|part| !listed.insert(part)) else {
            continue;
        };
        let (Ok(start), Ok(end)) = (
            usize::try_from(start),
            usize::try_from(reader.buffer_position()),
        ) else {
            return;
        };
        visit(Again {
            part,
            entry,
            closed,
            named,
            at: start + skip..end + skip,
        });
    }
}

/// The slide parts the part `presentation` lists again, each once with how often it does, in the
/// order of their first repeat.
pub(crate) fn survey(parts: &Parts<'_>, presentation: &str) -> Vec<(String, usize)> {
    let Some(xml) = parts.get(presentation) else {
        return Vec::new();
    };
    let targets = targets(parts, presentation);
    let mut found: Vec<(&str, usize)> = Vec::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    entries(xml, &targets, |again| {
        let place = *places.entry(again.part).or_insert_with(|| {
            found.push((again.part, 0));
            found.len() - 1
        });
        found[place].1 += 1;
    });
    let named = |(part, times): (&str, usize)| (part.to_string(), times);
    found.into_iter().map(named).collect()
}

/// The parts an empty slide takes: itself and its relationships.
const PARTS: u64 = 2;

/// Gives each entry of the slide list that lists a part again a relationship to a part of its own,
/// which is then missing as any other. Returns what was done, once for each part listed again.
/// More entries than the package has room for as slides are refused before any is made.
pub(crate) fn name(
    raw: &mut Vec<(String, Vec<u8>)>,
    added: &mut Added<'_>,
) -> Result<Vec<String>, LimitExceeded> {
    let parts = Parts::new(raw);
    let Some(presentation) = parts.presentation() else {
        return Ok(Vec::new());
    };
    let again = survey(&parts, &presentation);
    let Some(xml) = parts.get(&presentation).filter(|_| !again.is_empty()) else {
        return Ok(Vec::new());
    };
    let times: usize = again.iter().map(|(_, times)| times).sum();
    added.has_room(&presentation, PARTS.saturating_mul(times as u64))?;
    let targets = targets(&parts, &presentation);
    let mut rels = parts.rels(&presentation);
    let known: HashSet<String> = rels.iter().map(|r| r.id.clone()).collect();
    let mut free = (1_u64..)
        .map(|n| format!("rId{n}"))
        .filter(|id| !known.contains(id));
    let mut edited = Vec::with_capacity(xml.len());
    let mut from = 0;
    entries(xml, &targets, |again| {
        let Some(id) = free.next() else {
            return;
        };
        let own = added.free("ppt/slides/slide");
        edited.extend_from_slice(&xml[from..again.at.start]);
        let tag = renamed(again.entry, again.closed, &again.named, &id);
        edited.extend_from_slice(tag.as_bytes());
        from = again.at.end;
        rels.push(RawRel {
            id,
            kind: SLIDE.into(),
            raw: relative(&presentation, &own),
            target: own,
            external: false,
        });
    });
    edited.extend_from_slice(&xml[from..]);
    added.edit(&presentation, edited)?;
    added.edit(&rels_name(&presentation), write_rels(&rels))?;
    added.put(raw)?;
    let done = |(part, times)| {
        format!("the slide {part} listed again, {times} times, each a slide of its own")
    };
    Ok(again.into_iter().map(done).collect())
}
