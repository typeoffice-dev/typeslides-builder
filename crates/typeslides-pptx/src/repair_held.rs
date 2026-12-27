//! The package under repair: the parts it holds, by name, and those the repair writes.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::mem;

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_ooxml::attribute_value;
use typecore_package::limits::{Inflated, Limit, LimitExceeded, ReadLimits, bound_of};

use crate::disassemble::{RawRel, parse_rels, rels_name};
use crate::merge::{CONTENT_TYPES, edit_content_types};
use crate::repair::valid_part_name;

/// The parts of a package by name.
pub(crate) struct Parts<'a>(HashMap<&'a str, &'a [u8]>);

impl<'a> Parts<'a> {
    pub fn new(raw: &'a [(String, Vec<u8>)]) -> Parts<'a> {
        Parts(
            raw.iter()
                .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
                .collect(),
        )
    }

    pub fn holds(&self, part: &str) -> bool {
        self.0.contains_key(part)
    }

    pub fn get(&self, part: &str) -> Option<&'a [u8]> {
        self.0.get(part).copied()
    }

    /// The parts, in no order.
    pub fn iter(&self) -> impl Iterator<Item = (&'a str, &'a [u8])> {
        self.0.iter().map(|(name, bytes)| (*name, *bytes))
    }

    pub fn rels(&self, part: &str) -> Vec<RawRel> {
        self.0
            .get(rels_name(part).as_str())
            .and_then(|bytes| parse_rels(part, bytes).ok())
            .unwrap_or_default()
    }

    /// The parts of the package the relationships of `part` whose types end in `kind` lead to.
    pub fn targets(&self, part: &str, kind: &str) -> impl Iterator<Item = String> {
        self.rels(part)
            .into_iter()
            .filter(move |r| !r.external && r.kind.ends_with(kind))
            .map(|r| r.target)
    }

    /// The part of the first relationship of `part` whose type ends in `kind`.
    pub fn target(&self, part: &str, kind: &str) -> Option<String> {
        self.targets(part, kind).next()
    }

    /// The parts the elements `item` of `part` name, in their order, each once. One whose
    /// relationship the package lacks, or whose name no part may have, is left out.
    pub fn listed(&self, part: &str, item: &str) -> Vec<String> {
        let Some(xml) = self.0.get(part) else {
            return Vec::new();
        };
        let targets: HashMap<String, String> = self
            .rels(part)
            .into_iter()
            .filter(|r| !r.external && valid_part_name(&r.target))
            .map(|r| (r.id, r.target))
            .collect();
        let mut seen = HashSet::new();
        relationship_ids(xml, item)
            .iter()
            .filter_map(|id| targets.get(id))
            .filter(|target| seen.insert(target.as_str()))
            .cloned()
            .collect()
    }

    /// The presentation part.
    pub fn presentation(&self) -> Option<String> {
        self.target("", "/officeDocument")
            .filter(|part| self.holds(part))
    }
}

/// The relationships the elements `item` of the part `xml` name (`r:id`), in their order.
pub(crate) fn relationship_ids(xml: &[u8], item: &str) -> Vec<String> {
    let mut reader = Reader::from_reader(xml);
    let mut ids = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == item => {
                let id = e
                    .attributes()
                    .with_checks(false)
                    .flatten()
                    .find(|a| a.key.prefix().is_some() && a.key.local_name().as_ref() == "id");
                if let Some(Ok(id)) = id.as_ref().map(attribute_value) {
                    ids.push(id.into_owned());
                }
            }
            Ok(Event::Eof) | Err(_) => return ids,
            _ => {}
        }
    }
}

/// What a repair writes: parts in place of those of the package and beside them. It counts together
/// with what the package holds against what a package may hold, over every step of the repair.
pub(crate) struct Added<'l> {
    limits: &'l ReadLimits,
    /// What each part of the package counts, those written included; none of a name kept for a
    /// part to come.
    held: HashMap<String, Option<Inflated>>,
    entries: u64,
    total: Inflated,
    parts: Vec<(String, Vec<u8>)>,
    /// Where each of the parts written stands among them.
    places: HashMap<String, usize>,
    content_types: Vec<(String, String)>,
    /// Where the search for a free name of each kind goes on.
    next: HashMap<&'static str, u32>,
}

impl<'l> Added<'l> {
    /// What is written beside the parts `raw` of a package, within `limits`.
    pub fn new(raw: &[(String, Vec<u8>)], limits: &'l ReadLimits) -> Added<'l> {
        let mut total = Inflated::default();
        let mut held = HashMap::with_capacity(raw.len());
        for (name, bytes) in raw {
            let part = Inflated::of(name, bytes);
            total.join(part);
            held.insert(name.clone(), Some(part));
        }
        Added {
            limits,
            entries: held.len() as u64,
            held,
            total,
            parts: Vec::new(),
            places: HashMap::new(),
            content_types: Vec::new(),
            next: HashMap::new(),
        }
    }

    /// Counts the part `name`, which holds `bytes`, in place of the one of its name; refuses it past
    /// what the package may hold.
    fn count(&mut self, name: &str, bytes: &[u8]) -> Result<(), LimitExceeded> {
        let (mut total, new) = self.others(name);
        let entries = self.entries + u64::from(new);
        self.has_room(name, u64::from(new))?;
        let part = Inflated::of(name, bytes);
        total.hold(name, part, self.limits)?;
        (self.total, self.entries) = (total, entries);
        self.held.insert(name.to_string(), Some(part));
        Ok(())
    }

    /// Refuses `more` parts for `name` past the entries the package may hold.
    pub fn has_room(&self, name: &str, more: u64) -> Result<(), LimitExceeded> {
        if self.entries.saturating_add(more) <= self.limits.entries {
            return Ok(());
        }
        Err(LimitExceeded {
            limit: Limit::Entries,
            part: Some(name.to_string()),
            bound: self.limits.entries,
        })
    }

    /// What the parts beside the one named `name` hold, and whether there is none of the name.
    fn others(&self, name: &str) -> (Inflated, bool) {
        let mut others = self.total;
        let before = self.held.get(name).copied().flatten();
        if let Some(before) = before {
            others.remove(before);
        }
        (others, before.is_none())
    }

    /// The most bytes the part `name` may hold.
    pub fn most(&self, name: &str) -> u64 {
        bound_of(name, self.limits, &self.others(name).0).0
    }

    /// Writes the part `name`, which keeps its content type.
    pub fn edit(&mut self, name: &str, bytes: Vec<u8>) -> Result<(), LimitExceeded> {
        self.count(name, &bytes)?;
        match self.places.get(name) {
            Some(place) => self.parts[*place].1 = bytes,
            None => {
                self.places.insert(name.to_string(), self.parts.len());
                self.parts.push((name.to_string(), bytes));
            }
        }
        Ok(())
    }

    /// Adds the part `name` with its content type and its relationships part.
    pub fn part(
        &mut self,
        name: &str,
        xml: Vec<u8>,
        content_type: &str,
        rels: Option<Vec<u8>>,
    ) -> Result<(), LimitExceeded> {
        self.edit(name, xml)?;
        if let Some(rels) = rels {
            self.edit(&rels_name(name), rels)?;
        }
        self.content_types
            .push((format!("/{name}"), content_type.to_string()));
        Ok(())
    }

    /// Keeps the name of the part `name`, which is to be added, from being taken as a free one.
    pub fn reserve(&mut self, name: &str) {
        self.held.entry(name.to_string()).or_default();
    }

    /// The name `<prefix><n>.xml` with the smallest `n` no part has, taken.
    pub fn free(&mut self, prefix: &'static str) -> String {
        let next = self.next.entry(prefix).or_insert(1);
        let name = loop {
            let name = format!("{prefix}{next}.xml");
            *next += 1;
            if !self.held.contains_key(&name) {
                break name;
            }
        };
        self.reserve(&name);
        name
    }

    /// Puts the parts written into `raw`, each in place of the one of its name, and states the
    /// content types of those added.
    pub fn put(&mut self, raw: &mut Vec<(String, Vec<u8>)>) -> Result<(), LimitExceeded> {
        let mut places = mem::take(&mut self.places);
        let mut parts: Vec<Option<(String, Vec<u8>)>> =
            mem::take(&mut self.parts).into_iter().map(Some).collect();
        // Of two parts of one name the last one is read.
        for (name, bytes) in raw.iter_mut().rev() {
            let written = places.remove(name).and_then(|place| parts[place].take());
            if let Some((_, written)) = written {
                *bytes = written;
            }
        }
        raw.extend(parts.into_iter().flatten());
        let types = mem::take(&mut self.content_types);
        self.state(raw, &types)
    }

    /// States the content type of each part of `types` in the package `raw`, in place of what it
    /// states.
    pub fn state(
        &mut self,
        raw: &mut [(String, Vec<u8>)],
        types: &[(String, String)],
    ) -> Result<(), LimitExceeded> {
        if types.is_empty() {
            return Ok(());
        }
        let gone: BTreeSet<String> = types.iter().map(|(part, _)| part.clone()).collect();
        if let Some((_, stated)) = raw.iter_mut().find(|(name, _)| name == CONTENT_TYPES)
            && let Ok(edited) = edit_content_types(stated, &gone, &[], types)
        {
            self.count(CONTENT_TYPES, &edited)?;
            *stated = edited;
        }
        Ok(())
    }
}
