//! A package back to the deck the package writer would write it from: the inverse of
//! [`assemble`](crate::assemble).
//!
//! The parts the package writer owns come back as the deck's structure: masters with
//! their themes and layouts, slides in presentation order with the layout each follows,
//! notes, sections, comments and their authors. A part's other relationships come back
//! as its own, keeping their IDs, with a target the deck names: a file of the deck by
//! path (the part name without `ppt/`), an address, a slide by key, a chart, diagram or
//! tag list by index. Keys are part names' stems (`slide3`, `slideLayout2`). What the deck
//! model has no place for (revision information, legacy drawings)
//! is listed, never dropped silently.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_model::parts::{Diagram, ThemeOverride};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::{ReadError, ReadFailure, Unknown, attribute_value};
use typeslides_model::deck::{
    CustomXmlItem, Deck, DocumentFile, HandoutMaster, Layout, Master, Notes, NotesMaster,
    PackageKind, PreservedPart, PreservedRel, Slide,
};
use typeslides_model::theme_variants::ThemeVariantManager;

use crate::assemble::{COMMENT_REL_URI, content_type, rel};
use crate::diagram_drawing;
use crate::{Content, Deferred, Package, Root};
use typecore_package::deferred::DeferredParts;

pub(crate) mod deck_links;
mod deck_reader;
mod dropped;
mod keys;
mod reading;
mod sections;
mod types;

pub(crate) use reading::parse_rels;

pub use deck_reader::*;

mod chart;
mod creation_id;
mod extended_chart;
mod ink;
mod lost_links;
mod lost_parts;
pub(crate) mod numbered_jumps;
mod pointer_links;

/// The relationship type of a SmartArt drawing, which the diagram keeps as its cache.
const DIAGRAM_DRAWING: &str = diagram_drawing::REL;

/// Why a package has no deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisassembleError {
    /// The package names no presentation part, or it is not a typed presentation.
    NoPresentation,
    /// The package lacks a part the deck's structure needs.
    MissingPart(String),
    /// The package holds a part the deck's structure needs, and the part cannot be read.
    UnreadPart { part: String, error: ReadError },
    /// The relationships of a part cannot be read, or lead to more than a deck may hold.
    Relationships {
        part: String,
        failure: ReadFailure,
        message: String,
    },
}

impl fmt::Display for DisassembleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DisassembleError::NoPresentation => write!(f, "the package has no presentation"),
            DisassembleError::MissingPart(name) => write!(f, "the package has no part {name}"),
            DisassembleError::UnreadPart { part, error } => {
                let what = match error.failure {
                    ReadFailure::Malformed => "cannot be read",
                    ReadFailure::TooDeep => "is nested deeper than can be read",
                    ReadFailure::TooLarge => "holds more than can be read",
                };
                write!(f, "{part} {what}: {error}")
            }
            DisassembleError::Relationships { part, message, .. } => {
                write!(f, "{part}: the relationships cannot be read: {message}")
            }
        }
    }
}

impl Error for DisassembleError {}

/// A deck, and what in the package it has no place for.
#[derive(Debug, Clone, PartialEq)]
pub struct Disassembled {
    pub deck: Deck,
    /// Parts and relationships the deck does not carry, one line each.
    pub dropped: Vec<String>,
    /// What the deck leaves out on purpose and the person should know before writing it back,
    /// one line each: a digital signature, which a rewritten package would invalidate.
    pub warnings: Vec<String>,
    /// What the package says that no deck can, put right as it was read, one line each with the
    /// part it stands in: a section list that leaves out a slide or names one twice.
    pub findings: Vec<String>,
    /// Each slide's identifier in the presentation's slide list (`p:sldId@id`), by the slide's
    /// key: the number PowerPoint keeps for the slide while the package is saved again and the
    /// slides are reordered, which the writer gives again from the deck's order.
    pub slide_ids: BTreeMap<String, u32>,
}

/// One relationship as the package records it, with an internal target resolved to a
/// part name.
#[derive(Debug, Clone)]
pub(crate) struct RawRel {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) target: String,
    /// The target as the package writes it.
    pub(crate) raw: String,
    pub(crate) external: bool,
}

impl RawRel {
    /// The bytes of the names it holds.
    fn names(&self) -> usize {
        let Self {
            id,
            kind,
            target,
            raw,
            external: _,
        } = self;
        id.len() + kind.len() + target.len() + raw.len()
    }
}

pub(crate) fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// `target` relative to the folder of `part`, as a part name.
pub(crate) fn resolve(part: &str, target: &str) -> String {
    let dir = part.rsplit_once('/').map_or("", |(d, _)| d);
    let mut segments: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        dir.split('/').filter(|s| !s.is_empty()).collect()
    };
    for s in target.trim_start_matches('/').split('/') {
        match s {
            ".." => {
                segments.pop();
            }
            "." | "" => {}
            s => segments.push(s),
        }
    }
    segments.join("/")
}

/// A part name's stem: `ppt/slides/slide3.xml` → `slide3`.
fn stem(name: &str) -> String {
    let file = name.rsplit_once('/').map_or(name, |(_, f)| f);
    file.rsplit_once('.').map_or(file, |(s, _)| s).to_string()
}

/// The deck path of a file part: its name without `ppt/`.
fn deck_path(name: &str) -> String {
    name.strip_prefix("ppt/").unwrap_or(name).to_string()
}

/// The package being read into a deck, and what was read of it.
///
/// Many relationships may lead to one part. What the deck holds once (a file, a chart, a
/// diagram, a tag list) is read at the first of them. What the deck holds for each (the notes of
/// a slide, the theme of a master) is a copy for each, and the copies after the first are
/// bounded together by [`reading::AGAIN_BYTES`], with what the names of parts take beyond the
/// package's own bytes.
struct Reading<'p> {
    parts: BTreeMap<&'p str, &'p Content>,
    /// The content types of the package's parts.
    types: types::PartTypes<'p>,
    /// The binary parts left in the package, for a package read with them left there.
    deferred: Option<&'p Arc<DeferredParts>>,
    deck: Deck,
    dropped: dropped::Dropped,
    /// What went from each part that names what the package lacks, told when the part is read.
    gone: BTreeMap<String, lost_parts::Gone>,
    /// The files put into the deck, each by its path there and its part's name.
    files: HashSet<(String, String)>,
    /// The parts whose root was copied into the deck, and those whose relationships were read.
    copied: HashSet<String>,
    related: HashSet<String>,
    /// The parts of the package a relationship that was read leads to.
    led: HashSet<String>,
    /// The bytes the deck holds beyond the package's own: parts copied, or whose relationships
    /// were read, after the first time, names held anew, and namespaces declared again.
    again: usize,
    /// How many preserved parts each part of the deck's structure keeps, by its identity.
    preserved: HashMap<String, usize>,
    /// Slide part names → keys.
    slides: BTreeMap<String, String>,
    /// Chart, diagram (by data part) and tag part names → index.
    charts: BTreeMap<String, usize>,
    extended_charts: BTreeMap<String, usize>,
    diagrams: BTreeMap<String, usize>,
    tags: BTreeMap<String, usize>,
    /// Part names of the deck's structure → the identity a preserved part is related by.
    keys: BTreeMap<String, String>,
}
