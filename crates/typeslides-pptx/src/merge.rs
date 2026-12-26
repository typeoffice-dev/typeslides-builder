//! Writing an edit into a package as it is: the parts an edit changed written again, the
//! parts it added and took out added and taken out, and every other entry copied as stored.
//!
//! An edit is given as two packages the model writer wrote: `base`, the deck as read from the
//! original package, and `edited`, the same deck after the edit. Both come from one writer,
//! so a part the edit did not touch has the same bytes in both. The writer names parts by
//! its own rules, which need not be the original package's, so the parts are matched by
//! walking the relationships from the package root in step: the relationships of one type
//! pair in the order their source part first names them (a presentation's slides in its slide
//! list, a slide's pictures in shape order), and the parts two paired relationships point at
//! are the same part.
//!
//! Each part of `edited` then lands in the original package: unchanged, its original entry
//! is copied; changed, it is written over its original name; new, it gets a free name beside
//! the writer's own. A part of `base` that `edited` no longer reaches is taken out with its
//! relationships part. A relationships part is written again only for a part that is
//! itself written again or new, and `[Content_Types].xml` only when parts are added or taken
//! out. A part whose relationships change while its own bytes do not cannot be written in
//! place without renumbering what it names, and is refused.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;
use std::io::{Cursor, Write};
use typecore_package::Parts;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use sha2::{Digest, Sha256};
use typecore_ooxml::attribute_value;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::disassemble::{RawRel, parse_rels, rels_name};
use crate::{PptxError, signature};
use typecore_package::compound;
use typecore_package::limits::{self, Entries, ReadLimits, UnzipError};
use typecore_package::strict::is_strict;

/// The content types part.
pub(crate) const CONTENT_TYPES: &str = "[Content_Types].xml";

/// Why an edit could not be written into a package.
#[derive(Debug)]
pub enum MergeError {
    /// A package could not be read or written.
    Package(PptxError),
    /// A relationships part or the content types part is not XML that can be read.
    Xml { part: String, message: String },
    /// The part's relationships change while its own bytes do not: it names them by
    /// identifiers the original package's relationships do not keep.
    Relationships(String),
    /// The original package is Strict (ECMA-376 Part 1, the Strict conformance class) and the
    /// edit was written transitional, which a Strict package cannot hold beside its own parts.
    Strict,
}

impl fmt::Display for MergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MergeError::Package(e) => write!(f, "{e}"),
            MergeError::Xml { part, message } => write!(f, "{part}: {message}"),
            MergeError::Strict => write!(
                f,
                "the package is Strict Open XML; an edit cannot be written into it in place"
            ),
            MergeError::Relationships(part) => write!(
                f,
                "{part}: its relationships change while the part does not; it cannot be written in place"
            ),
        }
    }
}

impl std::error::Error for MergeError {}

impl From<UnzipError> for MergeError {
    fn from(e: UnzipError) -> Self {
        MergeError::Package(e.into())
    }
}

impl From<PptxError> for MergeError {
    fn from(e: PptxError) -> Self {
        MergeError::Package(e)
    }
}

/// What [`merge_edit`] did to the original package's parts, by their names in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Merge {
    /// The package written.
    pub bytes: Vec<u8>,
    /// Parts written over their original entries, relationships and content types included.
    pub written: BTreeSet<String>,
    /// Parts the original package did not have.
    pub added: BTreeSet<String>,
    /// Parts of the original package taken out.
    pub removed: BTreeSet<String>,
    /// What writing the edit lost: a digital signature whose signed parts the edit changed.
    pub warnings: Vec<String>,
}

impl Merge {
    /// Every part whose entry differs from the original package's.
    pub fn touched(&self) -> BTreeSet<String> {
        self.written
            .iter()
            .chain(&self.added)
            .chain(&self.removed)
            .cloned()
            .collect()
    }
}

/// What an edit is compared with: the parts the model writer writes from the deck as read,
/// each relationships part whole with the order its source part names its relationships in,
/// every other part by its SHA-256.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Base {
    rels: Parts,
    order: BTreeMap<String, Vec<String>>,
    digests: BTreeMap<String, [u8; 32]>,
}

impl Base {
    /// The base of `parts`.
    pub fn of(parts: &Parts) -> Result<Base, MergeError> {
        let mut base = Base::default();
        for (name, bytes) in parts {
            if name.ends_with(".rels") {
                base.rels.insert(name.clone(), bytes.clone());
            }
            base.digests.insert(name.clone(), digest(bytes));
        }
        let sources: Vec<String> = std::iter::once(String::new())
            .chain(parts.keys().cloned())
            .collect();
        for part in sources {
            if !base.rels.contains_key(&rels_name_of(&part)) {
                continue;
            }
            let ordered = ordered_from_map(parts, &part)?;
            base.order
                .insert(part, ordered.into_iter().map(|r| r.id).collect());
        }
        Ok(base)
    }

    /// The relationships of `part`, in the order it names them.
    fn rels_of(&self, part: &str) -> Result<Vec<RawRel>, MergeError> {
        let mut found = from_map(&self.rels, part)?;
        if let Some(order) = self.order.get(part) {
            let mut at: HashMap<&str, usize> = HashMap::with_capacity(order.len());
            for (i, id) in order.iter().enumerate() {
                at.entry(id).or_insert(i);
            }
            found.sort_by_key(|r| at.get(r.id.as_str()).copied().unwrap_or(usize::MAX));
        }
        Ok(found)
    }

    /// Whether `part` holds `bytes`.
    fn holds(&self, part: &str, bytes: &[u8]) -> bool {
        self.digests.get(part) == Some(&digest(bytes))
    }
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// [`merge_parts`] over two written packages: `base`, the deck read from `original`, and
/// `edited`, both packages [`crate::write`] wrote.
pub fn merge_edit(
    original: &[u8],
    base: &[u8],
    edited: &[u8],
    limits: &ReadLimits,
) -> Result<Merge, MergeError> {
    if base == edited {
        if compound::holds_encrypted_package(original) {
            return Err(MergeError::Package(PptxError::Encrypted));
        }
        return Ok(Merge {
            bytes: original.to_vec(),
            ..Merge::default()
        });
    }
    let base = Base::of(&all_entries(base, limits)?)?;
    merge_parts(original, &base, &all_entries(edited, limits)?, limits)
}

/// `original` with the edit that turned `base` into `edited_parts` written into it, read
/// within `limits`. `base` is the deck read from `original` ([`Base::of`] the parts the model
/// writer writes from it); when every edited part is the base's, `original`'s own bytes come
/// back.
pub fn merge_parts(
    original: &[u8],
    base: &Base,
    edited_parts: &Parts,
    limits: &ReadLimits,
) -> Result<Merge, MergeError> {
    if compound::holds_encrypted_package(original) {
        return Err(MergeError::Package(PptxError::Encrypted));
    }
    let unedited = edited_parts.len() == base.digests.len()
        && edited_parts.iter().all(|(n, b)| base.holds(n, b));
    if unedited {
        return Ok(Merge {
            bytes: original.to_vec(),
            ..Merge::default()
        });
    }
    let mut entries = Entries::open(original, limits)?;
    // A Strict original takes only parts written Strict, as a deck read from it writes them.
    let edited_strict = edited_parts
        .get("_rels/.rels")
        .is_some_and(|r| is_strict(r));
    if entries.get("_rels/.rels")?.is_some_and(|r| is_strict(&r)) && !edited_strict {
        return Err(MergeError::Strict);
    }
    let original_names = entry_names(original, limits)?;
    let in_package: HashSet<&str> = original_names.iter().map(String::as_str).collect();

    // Base part → original part, and edited part → base part.
    let to_original = {
        let mut rels_of = |part: &str| -> Result<Vec<RawRel>, MergeError> {
            let name = rels_name_of(part);
            let found = match entries.get(&name)? {
                Some(b) => rels(&name, &b)?,
                None => Vec::new(),
            };
            let source = if part.is_empty() {
                None
            } else {
                entries.get(part)?
            };
            Ok(in_reference_order(found, source.as_deref()))
        };
        let mut base_rels = |part: &str| base.rels_of(part);
        pair(&mut base_rels, &mut rels_of)?
    };
    let to_base = {
        let mut edited_rels = |part: &str| ordered_from_map(edited_parts, part);
        let mut base_rels = |part: &str| base.rels_of(part);
        pair(&mut edited_rels, &mut base_rels)?
    };
    let reached = reachable(edited_parts)?;

    let mut names = FreeNames::beside(&original_names);
    // Edited part → its name in the original package, and whether its bytes are new.
    let mut placed: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let mut added: BTreeSet<String> = BTreeSet::new();
    let mut rewritten: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (name, bytes) in edited_parts {
        if name == CONTENT_TYPES || name.ends_with(".rels") {
            continue;
        }
        let base_name = to_base.get(name).cloned().or_else(|| {
            (!reached.contains(name) && base.digests.contains_key(name)).then(|| name.clone())
        });
        let in_original = base_name.as_ref().and_then(|b| to_original.get(b));
        let unchanged = base_name.as_ref().is_some_and(|b| base.holds(b, bytes));
        match in_original {
            Some(o) => {
                if !unchanged {
                    rewritten.insert(o.clone(), bytes.clone());
                }
                placed.insert(name.clone(), (o.clone(), !unchanged));
            }
            // A part the writer writes that the original package lacks, left as it lacks it.
            None if unchanged => {}
            None => {
                let o = names.take(name);
                added.insert(o.clone());
                rewritten.insert(o.clone(), bytes.clone());
                placed.insert(name.clone(), (o, true));
            }
        }
    }

    // Original parts the edited deck no longer reaches.
    let kept: BTreeSet<&String> = placed.values().map(|(o, _)| o).collect();
    let reached_in_base: HashSet<&String> = to_base.values().collect();
    let mut removed: BTreeSet<String> = to_original
        .iter()
        .filter(|(b, o)| {
            !kept.contains(o) && !reached_in_base.contains(b) && in_package.contains(o.as_str())
        })
        .map(|(_, o)| o.clone())
        .collect();
    let removed_rels: Vec<String> = removed
        .iter()
        .map(|o| rels_name(o))
        .filter(|r| in_package.contains(r.as_str()))
        .collect();
    removed.extend(removed_rels);

    // Relationships parts.
    let mut sources: Vec<(String, String, bool)> = vec![(String::new(), String::new(), false)];
    sources.extend(
        placed
            .iter()
            .map(|(e, (o, new))| (e.clone(), o.clone(), *new)),
    );
    for (edited_part, original_part, part_new) in sources {
        let edited_rels = from_map(edited_parts, &edited_part)?;
        let original_rels_name = rels_name_of(&original_part);
        let original_rels = match entries.get(&original_rels_name)? {
            Some(b) => rels(&original_rels_name, &b)?,
            None => Vec::new(),
        };
        let mapped: Vec<RawRel> = edited_rels
            .iter()
            .filter_map(|r| {
                // An external target, or one that names no part (a `#` anchor), is kept as
                // written.
                if r.external || !edited_parts.contains_key(&r.target) {
                    return Some(r.clone());
                }
                let (target, _) = placed.get(&r.target)?;
                Some(RawRel {
                    target: target.clone(),
                    raw: relative(&original_part, target),
                    ..r.clone()
                })
            })
            .collect();
        // Each relationship of the edited part takes the identifier of the original one to
        // the same part, so a part written again names what its original named by the same
        // identifiers; a relationship the original lacks keeps its own identifier when free.
        // A part kept as stored keeps its relationships, and gains only those to parts the
        // edit added: where the original's relationships differ from the writer's, the
        // original stands.
        let considered: Vec<&RawRel> = mapped
            .iter()
            .filter(|m| part_new || (!m.external && added.contains(&m.target)))
            .collect();
        let Matched {
            renames,
            fresh,
            taken: taken_original,
        } = match_rels(&considered, &original_rels);
        // The original relationships the edited part does not hold: those to a part taken out
        // go; the others, to parts the deck does not read, stay.
        let source_bytes = match rewritten.get(&original_part) {
            Some(b) => Some(b.clone()),
            None if original_part.is_empty() => None,
            None => entries.get(&original_part)?,
        };
        let mut all: Vec<RawRel> = Vec::new();
        let mut lost: HashSet<&str> = HashSet::new();
        for (i, o) in original_rels.iter().enumerate() {
            if taken_original[i] {
                all.push(o.clone());
                continue;
            }
            let gone = !o.external
                && (removed.contains(&o.target) || (part_new && kept.contains(&o.target)));
            if gone {
                lost.insert(&o.id);
                continue;
            }
            all.push(o.clone());
        }
        // A part kept as stored must not name a relationship it loses.
        if !part_new && source_bytes.as_deref().is_some_and(|b| names_any(b, &lost)) {
            let part = if original_part.is_empty() {
                "_rels/.rels".to_string()
            } else {
                original_part.clone()
            };
            return Err(MergeError::Relationships(part));
        }
        all.extend(fresh);
        if part_new
            && !renames.is_empty()
            && let Some(bytes) = rewritten.get_mut(&original_part)
        {
            *bytes = rename_ids(bytes, &renames);
        }
        if same_rels(&all, &original_rels) {
            continue;
        }
        if all.is_empty() && original_rels.is_empty() {
            continue;
        }
        if !in_package.contains(original_rels_name.as_str()) {
            added.insert(original_rels_name.clone());
        }
        rewritten.insert(original_rels_name, write_rels(&all));
    }

    // Content types.
    if !added.is_empty() || !removed.is_empty() {
        let original_types = entries.get(CONTENT_TYPES)?.ok_or_else(|| MergeError::Xml {
            part: CONTENT_TYPES.to_string(),
            message: "the package has no content types part".to_string(),
        })?;
        let edited_types = edited_parts
            .get(CONTENT_TYPES)
            .ok_or_else(|| MergeError::Xml {
                part: CONTENT_TYPES.to_string(),
                message: "the edited package has no content types part".to_string(),
            })?;
        let edited_types = ContentTypes::read(edited_types)?;
        let mut wanted: Vec<(String, String)> = Vec::new();
        let mut defaults: Vec<(String, String)> = Vec::new();
        let mut added_defaults: HashMap<String, &str> = HashMap::new();
        let original_parsed = ContentTypes::read(&original_types)?;
        for (e, (o, _)) in &placed {
            if !added.contains(o) {
                continue;
            }
            let Some(ct) = edited_types.of(e) else {
                continue;
            };
            let ext = extension(o);
            match original_parsed.defaults.get(&ext) {
                Some(d) if *d == ct => {}
                None if edited_types.defaults.get(&ext).is_some_and(|d| *d == ct)
                    && !added_defaults.contains_key(&ext) =>
                {
                    added_defaults.insert(ext.clone(), ct);
                    defaults.push((ext, ct.to_string()));
                }
                None if added_defaults.get(&ext) == Some(&ct) => {}
                _ => wanted.push((format!("/{o}"), ct.to_string())),
            }
        }
        let gone: BTreeSet<String> = removed.iter().map(|o| format!("/{o}")).collect();
        let types = edit_content_types(&original_types, &gone, &defaults, &wanted)?;
        rewritten.insert(CONTENT_TYPES.to_string(), types);
    }

    let warnings = signature::keep_or_drop(
        &mut entries,
        &original_names,
        &mut rewritten,
        &mut added,
        &mut removed,
    )?;

    let bytes = write_over(original, limits, &rewritten, &added, &removed)?;
    let written = rewritten
        .keys()
        .filter(|p| !added.contains(*p))
        .cloned()
        .collect();
    Ok(Merge {
        bytes,
        written,
        added,
        removed,
        warnings,
    })
}

/// Every entry of a package the model writer wrote, by name.
fn all_entries(bytes: &[u8], limits: &ReadLimits) -> Result<BTreeMap<String, Vec<u8>>, MergeError> {
    Ok(limits::unzip(bytes, limits)?.into_iter().collect())
}

/// The entry names of `bytes`, in ZIP order.
pub(crate) fn entry_names(bytes: &[u8], limits: &ReadLimits) -> Result<Vec<String>, PptxError> {
    let zip_error = |e: zip::result::ZipError| PptxError::Zip(e.to_string());
    let mut archive = limits::open_archive(bytes, limits)?;
    (0..archive.len())
        .map(|i| {
            let entry = archive.by_index_raw(i).map_err(zip_error)?;
            Ok(entry.name().map_err(zip_error)?.into_owned())
        })
        .collect()
}

/// The relationships part of `part`; the package's own for the root (`""`).
fn rels_name_of(part: &str) -> String {
    if part.is_empty() {
        "_rels/.rels".to_string()
    } else {
        rels_name(part)
    }
}

fn rels(name: &str, bytes: &[u8]) -> Result<Vec<RawRel>, MergeError> {
    // A relationships part's targets resolve against its source part's folder: the root's
    // part name is the empty name at the package root.
    let source = source_of(name);
    parse_rels(&source, bytes).map_err(|e| MergeError::Xml {
        part: name.to_string(),
        message: e.to_string(),
    })
}

/// The source part of a relationships part.
fn source_of(rels: &str) -> String {
    let (dir, file) = rels.rsplit_once('/').unwrap_or(("", rels));
    let dir = dir.strip_suffix("_rels").unwrap_or(dir);
    let file = file.strip_suffix(".rels").unwrap_or(file);
    format!("{dir}{file}")
}

fn from_map(map: &BTreeMap<String, Vec<u8>>, part: &str) -> Result<Vec<RawRel>, MergeError> {
    let name = rels_name_of(part);
    match map.get(&name) {
        Some(b) => rels(&name, b),
        None => Ok(Vec::new()),
    }
}

/// Every part a relationship reaches from the package root.
fn reachable(map: &BTreeMap<String, Vec<u8>>) -> Result<BTreeSet<String>, MergeError> {
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([String::new()]);
    while let Some(part) = queue.pop_front() {
        for r in from_map(map, &part)? {
            if !r.external && seen.insert(r.target.clone()) {
                queue.push_back(r.target);
            }
        }
    }
    Ok(seen)
}

/// [`from_map`] in the order the source part first names each relationship.
fn ordered_from_map(
    map: &BTreeMap<String, Vec<u8>>,
    part: &str,
) -> Result<Vec<RawRel>, MergeError> {
    Ok(in_reference_order(
        from_map(map, part)?,
        map.get(part).map(Vec::as_slice),
    ))
}

/// The bytes between each quotation mark of `xml` and the next one, with the place of the first
/// of the two: every attribute value is one of them. Together they are as long as `xml`.
fn between_quotes(xml: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    let mut opened = None;
    let marks = xml.iter().enumerate().filter(|(_, b)| **b == b'"');
    marks.filter_map(move |(at, _)| {
        let from = opened.replace(at)?;
        Some((from, &xml[from + 1..at]))
    })
}

/// `rels` in the order `source` first names each by its identifier, those it does not name
/// after, in their own order. Two writers number relationships each their own way, but name
/// them where the part refers to them: a presentation's slides in its slide list, a slide's
/// pictures in shape order.
fn in_reference_order(rels: Vec<RawRel>, source: Option<&[u8]>) -> Vec<RawRel> {
    let Some(source) = source else {
        return rels;
    };
    let mut first: HashMap<&[u8], Option<usize>> =
        rels.iter().map(|r| (r.id.as_bytes(), None)).collect();
    for (at, value) in between_quotes(source) {
        if let Some(first) = first.get_mut(value) {
            first.get_or_insert(at);
        }
    }
    let places: Vec<usize> = rels
        .iter()
        .map(|r| first[r.id.as_bytes()].unwrap_or(usize::MAX))
        .collect();
    let mut placed: Vec<(usize, RawRel)> = places.into_iter().zip(rels).collect();
    placed.sort_by_key(|(at, _)| *at);
    placed.into_iter().map(|(_, r)| r).collect()
}

type RelsOf<'a> = dyn FnMut(&str) -> Result<Vec<RawRel>, MergeError> + 'a;

/// The parts of package A matched to package B's by walking both relationship graphs from
/// the root in step.
fn pair(a: &mut RelsOf<'_>, b: &mut RelsOf<'_>) -> Result<BTreeMap<String, String>, MergeError> {
    let mut map = BTreeMap::new();
    let mut matched_of_b: HashSet<String> = HashSet::new();
    let mut queue = VecDeque::from([(String::new(), String::new())]);
    while let Some((pa, pb)) = queue.pop_front() {
        let ra: Vec<RawRel> = a(&pa)?.into_iter().filter(|r| !r.external).collect();
        let rb: Vec<RawRel> = b(&pb)?.into_iter().filter(|r| !r.external).collect();
        // The relationships of each type pair in their order.
        let mut of_kind: HashMap<&str, VecDeque<&RawRel>> = HashMap::new();
        for r in &rb {
            of_kind.entry(&r.kind).or_default().push_back(r);
        }
        for r in &ra {
            let Some(s) = of_kind
                .get_mut(r.kind.as_str())
                .and_then(VecDeque::pop_front)
            else {
                continue;
            };
            let (ta, tb) = (&r.target, &s.target);
            if !map.contains_key(ta) && matched_of_b.insert(tb.clone()) {
                map.insert(ta.clone(), tb.clone());
                queue.push_back((ta.clone(), tb.clone()));
            }
        }
    }
    Ok(map)
}

/// How a part's relationships, written again, land on its original ones.
struct Matched {
    /// The identifiers to write as the original's, each pair from the writer's to the
    /// original's.
    renames: Vec<(String, String)>,
    /// The relationships the original lacks, each with the identifier it is written with.
    fresh: Vec<RawRel>,
    /// Which of the original's relationships the part holds still.
    taken: Vec<bool>,
}

/// Each of `written` (targets named as in the original package) matched to the original
/// relationship of the same type to the same part, whose identifier it takes; one the original
/// lacks keeps its own identifier when free, else takes a free one.
fn match_rels(written: &[&RawRel], original: &[RawRel]) -> Matched {
    let mut ids = FreeIds::beside(original);
    // The original's relationships not taken yet, by what they lead to, in their order.
    let mut waiting: HashMap<Lead<'_>, VecDeque<usize>> = HashMap::new();
    for (i, o) in original.iter().enumerate() {
        waiting.entry(lead(o)).or_default().push_back(i);
    }
    let mut out = Matched {
        renames: Vec::new(),
        fresh: Vec::new(),
        taken: vec![false; original.len()],
    };
    for m in written {
        match waiting.get_mut(&lead(m)).and_then(VecDeque::pop_front) {
            Some(i) => {
                out.taken[i] = true;
                if original[i].id != m.id {
                    out.renames.push((m.id.clone(), original[i].id.clone()));
                }
            }
            None => {
                let id = ids.take(&m.id);
                if id != m.id {
                    out.renames.push((m.id.clone(), id.clone()));
                }
                out.fresh.push(RawRel { id, ..(*m).clone() });
            }
        }
    }
    out
}

/// The parts of `original` that writing `written` (a package [`crate::write`] wrote from the
/// deck read from `original`) over it would change if an edit reached each of them: the parts
/// [`merge_edit`] would write with other bytes, once each part's relationship identifiers are
/// those of the original, and the parts one package has and the other lacks. An empty answer
/// means an edit to any part carries every other byte of that part as the original holds it.
pub fn rewrite_differences(
    original: &[u8],
    written: &[u8],
    limits: &ReadLimits,
) -> Result<Vec<String>, MergeError> {
    if compound::holds_encrypted_package(original) {
        return Err(MergeError::Package(PptxError::Encrypted));
    }
    let parts = all_entries(written, limits)?;
    let mut entries = Entries::open(original, limits)?;
    let original_names = entry_names(original, limits)?;
    let to_original = {
        let mut rels_of = |part: &str| -> Result<Vec<RawRel>, MergeError> {
            let name = rels_name_of(part);
            let found = match entries.get(&name)? {
                Some(b) => rels(&name, &b)?,
                None => Vec::new(),
            };
            let source = if part.is_empty() {
                None
            } else {
                entries.get(part)?
            };
            Ok(in_reference_order(found, source.as_deref()))
        };
        let mut written_rels = |part: &str| ordered_from_map(&parts, part);
        pair(&mut written_rels, &mut rels_of)?
    };
    let mut differing = BTreeSet::new();
    let mut reached = BTreeSet::new();
    for (name, bytes) in &parts {
        if name == CONTENT_TYPES || name.ends_with(".rels") {
            continue;
        }
        let Some(o) = to_original.get(name) else {
            differing.insert(name.clone());
            continue;
        };
        reached.insert(o.clone());
        let original_rels_name = rels_name_of(o);
        let original_rels = match entries.get(&original_rels_name)? {
            Some(b) => rels(&original_rels_name, &b)?,
            None => Vec::new(),
        };
        let mapped: Vec<RawRel> = from_map(&parts, name)?
            .into_iter()
            .map(|r| match (r.external, to_original.get(&r.target)) {
                (false, Some(t)) => RawRel {
                    target: t.clone(),
                    ..r
                },
                _ => r,
            })
            .collect();
        let refs: Vec<&RawRel> = mapped.iter().collect();
        let matched = match_rels(&refs, &original_rels);
        let rewritten = rename_ids(bytes, &matched.renames);
        if entries.get(o)?.as_deref() != Some(&rewritten[..]) {
            differing.insert(o.clone());
        }
        if !matched.fresh.is_empty() {
            differing.insert(original_rels_name);
        }
    }
    for name in &original_names {
        let source = source_of(name);
        let is_rels = name.ends_with(".rels");
        let known = if is_rels {
            source.is_empty() || reached.contains(&source)
        } else {
            reached.contains(name)
        };
        if !known && name != CONTENT_TYPES {
            differing.insert(name.clone());
        }
    }
    Ok(differing.into_iter().collect())
}

/// What a relationship leads to: its type, whether it leads out of the package, and the part or
/// the address.
type Lead<'a> = (&'a str, bool, &'a str);

fn lead(r: &RawRel) -> Lead<'_> {
    let to = match r.external {
        true => &r.raw,
        false => &r.target,
    };
    (&r.kind, r.external, to)
}

/// The identifiers of a part's relationships, and the next number to try for a new one.
pub(crate) struct FreeIds {
    used: HashSet<String>,
    next: usize,
}

impl FreeIds {
    /// Those beside `rels`.
    pub(crate) fn beside(rels: &[RawRel]) -> Self {
        FreeIds {
            used: rels.iter().map(|r| r.id.clone()).collect(),
            next: 1,
        }
    }

    /// `wanted` when no relationship has it, else the first free `rId<n>`; taken.
    pub(crate) fn take(&mut self, wanted: &str) -> String {
        let mut id = wanted.to_string();
        while !self.used.insert(id.clone()) {
            id = format!("rId{}", self.next);
            self.next += 1;
        }
        id
    }
}

/// Whether an attribute of `xml` has one of `ids` as its value.
fn names_any(xml: &[u8], ids: &HashSet<&str>) -> bool {
    !ids.is_empty()
        && between_quotes(xml).any(|(at, value)| {
            at.checked_sub(1).is_some_and(|before| xml[before] == b'=')
                && std::str::from_utf8(value).is_ok_and(|value| ids.contains(value))
        })
}

/// `xml` with each attribute value that is the first identifier of a pair written as the
/// second, every pair at once.
pub(crate) fn rename_ids(xml: &[u8], renames: &[(String, String)]) -> Vec<u8> {
    let mut new: HashMap<&[u8], &str> = HashMap::with_capacity(renames.len());
    for (from, to) in renames {
        new.entry(from.as_bytes()).or_insert(to);
    }
    let mut out = Vec::with_capacity(xml.len());
    let mut copied = 0;
    for (at, value) in between_quotes(xml) {
        // A value renamed ends at its closing mark, which opens no other.
        let opens = at > copied && xml[at - 1] == b'=';
        if let Some(to) = opens.then(|| new.get(value)).flatten() {
            out.extend_from_slice(&xml[copied..=at]);
            out.extend_from_slice(to.as_bytes());
            copied = at + 1 + value.len();
        }
    }
    out.extend_from_slice(&xml[copied..]);
    out
}

/// The names of a package's parts, compared without case as packages compare them (ECMA-376
/// Part 2, 6.2.2.3), and the next number to try for each series of names.
struct FreeNames {
    /// The names taken, in lower case.
    taken: HashSet<String>,
    next: HashMap<String, usize>,
}

impl FreeNames {
    /// Those beside `names`.
    fn beside(names: &[String]) -> Self {
        FreeNames {
            taken: names.iter().map(|n| n.to_ascii_lowercase()).collect(),
            next: HashMap::new(),
        }
    }

    /// A name for the new part `name`: its own when free, or its stem with the next free number;
    /// taken.
    fn take(&mut self, name: &str) -> String {
        if self.taken.insert(name.to_ascii_lowercase()) {
            return name.to_string();
        }
        let (dir, file) = match name.rfind('/') {
            Some(at) => name.split_at(at + 1),
            None => ("", name),
        };
        let (stem, extension) = match file.rfind('.') {
            Some(at) => file.split_at(at),
            None => (file, ""),
        };
        let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
        let series = format!("{dir}{stem}{extension}").to_ascii_lowercase();
        let next = self.next.entry(series).or_insert(1);
        loop {
            let name = format!("{dir}{stem}{next}{extension}");
            *next += 1;
            if self.taken.insert(name.to_ascii_lowercase()) {
                return name;
            }
        }
    }
}

/// `target` relative to the folder of `from`.
pub(crate) fn relative(from: &str, target: &str) -> String {
    let from_dir: Vec<&str> = from
        .rsplit_once('/')
        .map_or(Vec::new(), |(d, _)| d.split('/').collect());
    let to: Vec<&str> = target.split('/').collect();
    let (to_dir, file) = to.split_at(to.len().saturating_sub(1));
    let common = from_dir
        .iter()
        .zip(to_dir)
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts: Vec<&str> = vec![".."; from_dir.len() - common];
    parts.extend(&to_dir[common..]);
    parts.extend(file);
    parts.join("/")
}

/// Whether two relationship lists name the same relationships, in any order.
fn same_rels(a: &[RawRel], b: &[RawRel]) -> bool {
    fn named(rels: &[RawRel]) -> HashSet<(&str, Lead<'_>)> {
        rels.iter().map(|r| (r.id.as_str(), lead(r))).collect()
    }
    named(a) == named(b)
}

fn escape(s: &str) -> String {
    quick_xml::escape::escape(s).into_owned()
}

/// A relationships part listing `rels` in order.
pub(crate) fn write_rels(rels: &[RawRel]) -> Vec<u8> {
    let mut out = String::from(typecore_package::DECLARATION);
    out.push_str(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for r in rels {
        out.push_str(&format!(
            "<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{}/>",
            escape(&r.id),
            escape(&r.kind),
            escape(&r.raw),
            if r.external {
                " TargetMode=\"External\""
            } else {
                ""
            }
        ));
    }
    out.push_str("</Relationships>");
    out.into_bytes()
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// A content types part's defaults by extension and overrides by part name.
pub(crate) struct ContentTypes {
    defaults: BTreeMap<String, String>,
    overrides: BTreeMap<String, String>,
}

impl ContentTypes {
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, MergeError> {
        let mut defaults = BTreeMap::new();
        let mut overrides = BTreeMap::new();
        let mut reader = Reader::from_reader(bytes);
        let mut buf = Vec::new();
        loop {
            let event = reader.read_event_into(&mut buf).map_err(ct_error)?;
            match &event {
                Event::Start(e) | Event::Empty(e) => {
                    let get = attributes(e)?;
                    let field = |k: &str| get.get(k).cloned().unwrap_or_default();
                    match e.local_name().as_ref() {
                        "Default" => {
                            defaults.insert(
                                field("Extension").to_ascii_lowercase(),
                                field("ContentType"),
                            );
                        }
                        "Override" => {
                            overrides.insert(field("PartName"), field("ContentType"));
                        }
                        _ => {}
                    }
                }
                Event::Eof => break,
                _ => {}
            }
            buf.clear();
        }
        Ok(ContentTypes {
            defaults,
            overrides,
        })
    }

    /// The content type of the part `name`.
    pub(crate) fn of(&self, name: &str) -> Option<&str> {
        self.overrides
            .get(&format!("/{name}"))
            .or_else(|| self.defaults.get(&extension(name)))
            .map(String::as_str)
    }
}

fn ct_error(e: impl fmt::Display) -> MergeError {
    MergeError::Xml {
        part: CONTENT_TYPES.to_string(),
        message: e.to_string(),
    }
}

fn attributes(e: &BytesStart<'_>) -> Result<BTreeMap<String, String>, MergeError> {
    let mut get = BTreeMap::new();
    for a in e.attributes() {
        let a = a.map_err(ct_error)?;
        let value = attribute_value(&a).map_err(ct_error)?;
        get.insert(a.key.local_name().as_ref().to_owned(), value.into_owned());
    }
    Ok(get)
}

/// `original` with the overrides of the parts `gone` taken out and `defaults` and `overrides`
/// added before its end, every other byte as it was.
pub(crate) fn edit_content_types(
    original: &[u8],
    gone: &BTreeSet<String>,
    defaults: &[(String, String)],
    overrides: &[(String, String)],
) -> Result<Vec<u8>, MergeError> {
    let mut reader = Reader::from_reader(original);
    let mut buf = Vec::new();
    let mut out = Vec::with_capacity(original.len() + 256);
    let mut copied = 0usize;
    loop {
        let start = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        let event = reader.read_event_into(&mut buf).map_err(ct_error)?;
        let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        match &event {
            Event::Empty(e) if e.local_name().as_ref() == "Override" => {
                let get = attributes(e)?;
                if get.get("PartName").is_some_and(|p| gone.contains(p)) {
                    out.extend_from_slice(&original[copied..start]);
                    copied = end;
                }
            }
            Event::End(e) if e.local_name().as_ref() == "Types" => {
                out.extend_from_slice(&original[copied..start]);
                copied = start;
                for (ext, ct) in defaults {
                    out.extend_from_slice(
                        format!(
                            "<Default Extension=\"{}\" ContentType=\"{}\"/>",
                            escape(ext),
                            escape(ct)
                        )
                        .as_bytes(),
                    );
                }
                for (part, ct) in overrides {
                    out.extend_from_slice(
                        format!(
                            "<Override PartName=\"{}\" ContentType=\"{}\"/>",
                            escape(part),
                            escape(ct)
                        )
                        .as_bytes(),
                    );
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    out.extend_from_slice(&original[copied..]);
    Ok(out)
}

/// `package` with each part of `rewritten` written with its new bytes, in the entry's place,
/// compression and time, the parts of `removed` left out, the parts of `added` appended, and
/// every other entry copied as stored.
pub(crate) fn write_over(
    package: &[u8],
    limits: &ReadLimits,
    rewritten: &BTreeMap<String, Vec<u8>>,
    added: &BTreeSet<String>,
    removed: &BTreeSet<String>,
) -> Result<Vec<u8>, PptxError> {
    let zip_error = |e: zip::result::ZipError| PptxError::Zip(e.to_string());
    let mut archive = limits::open_archive(package, limits)?;
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(zip_error)?;
        let name = entry.name().map_err(zip_error)?.into_owned();
        if removed.contains(&name) {
            continue;
        }
        match rewritten.get(&name) {
            Some(bytes) => {
                let mut options =
                    SimpleFileOptions::default().compression_method(entry.compression());
                if let Some(time) = entry.last_modified() {
                    options = options.last_modified_time(time);
                }
                drop(entry);
                out.start_file(name.as_str(), options).map_err(zip_error)?;
                out.write_all(bytes)?;
            }
            None => out.raw_copy_file(entry).map_err(zip_error)?,
        }
    }
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    for name in added {
        if let Some(bytes) = rewritten.get(name) {
            out.start_file(name.as_str(), options).map_err(zip_error)?;
            out.write_all(bytes)?;
        }
    }
    out.set_raw_comment(archive.comment().to_vec().into())
        .map_err(zip_error)?;
    Ok(out.finish().map_err(zip_error)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_targets() {
        assert_eq!(
            relative("ppt/slides/slide1.xml", "ppt/media/media1.m4a"),
            "../media/media1.m4a"
        );
        assert_eq!(
            relative("ppt/presentation.xml", "ppt/slides/slide2.xml"),
            "slides/slide2.xml"
        );
        assert_eq!(relative("", "ppt/presentation.xml"), "ppt/presentation.xml");
    }

    #[test]
    fn free_names_number_past_taken() {
        let taken = ["ppt/media/media1.m4a", "ppt/media/media2.m4a"].map(str::to_string);
        let mut names = FreeNames::beside(&taken);
        for free in ["media3", "media4"] {
            let name = names.take("ppt/media/media1.m4a");
            assert_eq!(name, format!("ppt/media/{free}.m4a"));
        }
        assert_eq!(names.take("ppt/tags/tag1.xml"), "ppt/tags/tag1.xml");
        assert_eq!(names.take("tag1"), "tag1");
        assert_eq!(names.take("tag1"), "tag2");
        let mut names = FreeNames::beside(&["ppt/media/image3.PNG".to_string()]);
        assert_eq!(names.take("ppt/media/image3.png"), "ppt/media/image1.png");
    }

    fn rel(id: &str, target: &str) -> RawRel {
        RawRel {
            id: id.to_string(),
            kind: "kind".to_string(),
            target: target.to_string(),
            raw: target.to_string(),
            external: false,
        }
    }

    #[test]
    fn identifiers_are_renamed_all_at_once_and_only_as_values() {
        let renames = [("a", "b"), ("b", "a"), ("a", "c")];
        let renames = renames.map(|(from, to)| (from.to_string(), to.to_string()));
        let xml = br#"<x r:id="a" n = "a" t="a b"><y r:id="b"/>"a"<z i=""/></x>"#;
        assert_eq!(
            String::from_utf8(rename_ids(xml, &renames)).unwrap(),
            r#"<x r:id="b" n = "a" t="a b"><y r:id="a"/>"a"<z i=""/></x>"#
        );
        assert!(names_any(xml, &HashSet::from(["b"])));
        assert!(!names_any(xml, &HashSet::from(["a b c", "x"])));
    }

    #[test]
    fn relationships_stand_in_the_order_the_part_names_them() {
        let rels = ["rId1", "rId2", "rId3", "rId4"].map(|id| rel(id, id));
        let xml = br#"<x a="rId3"><y b="rId2" c="rId3"/></x>"#;
        let ordered = in_reference_order(rels.to_vec(), Some(xml));
        let ids: Vec<&str> = ordered.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["rId3", "rId2", "rId1", "rId4"]);
    }

    #[test]
    fn a_relationship_takes_the_first_of_the_originals_to_the_same_part() {
        let original = [rel("rId1", "a"), rel("rId2", "b"), rel("rId3", "a")];
        let written = [
            rel("x", "a"),
            rel("y", "a"),
            rel("rId2", "a"),
            rel("z", "c"),
        ];
        let written: Vec<&RawRel> = written.iter().collect();
        let matched = match_rels(&written, &original);
        assert_eq!(matched.taken, [true, false, true]);
        let pairs: Vec<(&str, &str)> = matched
            .renames
            .iter()
            .map(|(from, to)| (from.as_str(), to.as_str()))
            .collect();
        assert_eq!(pairs, [("x", "rId1"), ("y", "rId3"), ("rId2", "rId4")]);
        let fresh: Vec<&str> = matched.fresh.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(fresh, ["rId4", "z"]);
    }

    #[test]
    fn source_of_rels() {
        assert_eq!(source_of("_rels/.rels"), "");
        assert_eq!(
            source_of("ppt/slides/_rels/slide1.xml.rels"),
            "ppt/slides/slide1.xml"
        );
    }

    #[test]
    fn content_types_edit_keeps_other_bytes() {
        let original = br#"<?xml version="1.0"?><Types xmlns="x"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/a.xml" ContentType="t"/><Override PartName="/b.xml" ContentType="u"/></Types>"#;
        let gone: BTreeSet<String> = ["/a.xml".to_string()].into();
        let out = edit_content_types(
            original,
            &gone,
            &[("m4a".into(), "audio/mp4".into())],
            &[("/c.xml".into(), "v".into())],
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            r#"<?xml version="1.0"?><Types xmlns="x"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/b.xml" ContentType="u"/><Default Extension="m4a" ContentType="audio/mp4"/><Override PartName="/c.xml" ContentType="v"/></Types>"#
        );
    }
}
