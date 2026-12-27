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

/// An entry of the slide list whose part an entry before it lists.
struct Again {
    part: String,
    /// Where the tag of the entry stands in the presentation part.
    at: Range<usize>,
    /// The name of the entry's element and its attributes, without the relationship.
    element: String,
    attributes: Vec<(String, String)>,
    /// The name of the attribute that states the relationship.
    names: String,
    /// Whether the tag closes the element too.
    closed: bool,
}

impl Again {
    /// The tag of the entry with the relationship `id`.
    fn tag(&self, id: &str) -> String {
        let mut tag = BytesStart::new(self.element.as_str());
        for (name, value) in &self.attributes {
            tag.push_attribute((name.as_str(), value.as_str()));
        }
        tag.push_attribute((self.names.as_str(), id));
        let end = if self.closed { "/>" } else { ">" };
        let tag: &str = &tag;
        format!("<{tag}{end}")
    }
}

/// The entries of the slide list of the part `presentation` that list a part again, in their order.
fn entries(parts: &Parts<'_>, presentation: &str) -> Vec<Again> {
    let Some(xml) = parts.get(presentation) else {
        return Vec::new();
    };
    let targets: HashMap<String, String> = parts
        .rels(presentation)
        .into_iter()
        .filter(|r| !r.external && valid_part_name(&r.target))
        .map(|r| (r.id, r.target))
        .collect();
    let mut listed: HashSet<&str> = HashSet::new();
    let mut again = Vec::new();
    // The reader counts from behind a byte order mark.
    let skip = bom(xml);
    let mut reader = Reader::from_reader(xml);
    loop {
        let start = reader.buffer_position();
        let event = reader.read_event();
        let (entry, closed) = match &event {
            Ok(Event::Start(e)) => (e, false),
            Ok(Event::Empty(e)) => (e, true),
            Ok(Event::Eof) | Err(_) => return again,
            _ => continue,
        };
        if entry.local_name().as_ref() != "sldId" {
            continue;
        }
        let mut names = None;
        let mut attributes = Vec::new();
        for a in entry.attributes().with_checks(false).flatten() {
            let Ok(value) = attribute_value(&a) else {
                continue;
            };
            let name = a.key.as_ref().to_string();
            let relationship = a.key.prefix().is_some() && a.key.local_name().as_ref() == "id";
            if relationship && names.is_none() {
                names = Some((name, value.into_owned()));
            } else {
                attributes.push((name, value.into_owned()));
            }
        }
        let Some((names, id)) = names else {
            continue;
        };
        let Some(part) = targets.get(&id).filter(|part| !listed.insert(part)) else {
            continue;
        };
        let (Ok(start), Ok(end)) = (
            usize::try_from(start),
            usize::try_from(reader.buffer_position()),
        ) else {
            return again;
        };
        again.push(Again {
            part: part.clone(),
            at: start + skip..end + skip,
            element: entry.name().as_ref().to_string(),
            attributes,
            names,
            closed,
        });
    }
}

/// The slide parts the part `presentation` lists again, each once with how often it does.
pub(crate) fn survey(parts: &Parts<'_>, presentation: &str) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for Again { part, .. } in entries(parts, presentation) {
        match places.get(&part) {
            Some(&place) => found[place].1 += 1,
            None => {
                places.insert(part.clone(), found.len());
                found.push((part, 1));
            }
        }
    }
    found
}

/// Gives each entry of the slide list that lists a part again a relationship to a part of its own,
/// which is then missing as any other. Returns what was done.
pub(crate) fn name(
    raw: &mut Vec<(String, Vec<u8>)>,
    added: &mut Added<'_>,
) -> Result<Vec<String>, LimitExceeded> {
    let parts = Parts::new(raw);
    let Some(presentation) = parts.presentation() else {
        return Ok(Vec::new());
    };
    let again = entries(&parts, &presentation);
    let Some(xml) = parts.get(&presentation).filter(|_| !again.is_empty()) else {
        return Ok(Vec::new());
    };
    let mut rels = parts.rels(&presentation);
    let known: HashSet<String> = rels.iter().map(|r| r.id.clone()).collect();
    let mut free = (1_u64..)
        .map(|n| format!("rId{n}"))
        .filter(|id| !known.contains(id));
    let mut done = Vec::new();
    let mut edited = Vec::with_capacity(xml.len());
    let mut from = 0;
    for entry in again {
        let Some(id) = free.next() else {
            break;
        };
        let own = added.free("ppt/slides/slide");
        edited.extend_from_slice(&xml[from..entry.at.start]);
        edited.extend_from_slice(entry.tag(&id).as_bytes());
        from = entry.at.end;
        done.push(format!("the slide {} listed again named {own}", entry.part));
        rels.push(RawRel {
            id,
            kind: SLIDE.into(),
            raw: relative(&presentation, &own),
            target: own,
            external: false,
        });
    }
    edited.extend_from_slice(&xml[from..]);
    added.edit(&presentation, edited)?;
    added.edit(&rels_name(&presentation), write_rels(&rels))?;
    added.put(raw)?;
    Ok(done)
}
