//! Digital signatures of a package (ECMA-376 Part 2, clause 12): which parts a signature signs,
//! and whether each still holds the bytes it signed.
//!
//! A package signature is an XML signature part related from the package's signature origin
//! part. Its package object lists a reference for each signed part: the part name, the digest
//! method and the digest of the part's bytes. A relationships part is signed through the
//! relationship transform, which keeps the relationships the reference selects (by identifier or
//! type), sorts them by identifier and writes them in canonical XML; the digest is of that form,
//! so the part's other relationships may change without breaking the signature.
//!
//! A signature stays valid while every part it signs keeps the digest it signed. Writing a
//! package keeps its signatures when that holds and drops them otherwise, as PowerPoint removes
//! the signatures of a presentation whose signed content changed.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, Writer};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};
use typecore_ooxml::attribute_value;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;

use crate::disassemble::{RawRel, parse_rels, rels_name};
use typecore_package::limits::{Entries, UnzipError};

/// The relationship types of the signature origin and of a signature.
pub(crate) const ORIGIN: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin";
pub(crate) const SIGNATURE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/signature";
/// The relationship transform's algorithm.
const RELATIONSHIP_TRANSFORM: &str =
    "http://schemas.openxmlformats.org/package/2006/RelationshipTransform";
const RELATIONSHIPS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// The relationships a relationship transform selects: identifiers and types.
type Selection = (Vec<String>, Vec<String>);

/// One part a signature signs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SignedPart {
    /// The part name, without its leading slash.
    pub part: String,
    pub method: Method,
    pub digest: Vec<u8>,
    /// For a relationships part, the relationships the transform selects: identifiers and
    /// types. `None` signs the part's bytes as they are.
    pub selection: Option<Selection>,
}

/// A digest method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Method {
    fn of(uri: &str) -> Option<Method> {
        match uri.rsplit('#').next()? {
            "sha1" => Some(Method::Sha1),
            "sha256" => Some(Method::Sha256),
            "sha384" => Some(Method::Sha384),
            "sha512" => Some(Method::Sha512),
            _ => None,
        }
    }

    fn digest(self, bytes: &[u8]) -> Vec<u8> {
        match self {
            Method::Sha1 => Sha1::digest(bytes).to_vec(),
            Method::Sha256 => Sha256::digest(bytes).to_vec(),
            Method::Sha384 => Sha384::digest(bytes).to_vec(),
            Method::Sha512 => Sha512::digest(bytes).to_vec(),
        }
    }
}

fn attribute(e: &BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .and_then(|a| attribute_value(&a).ok().map(|v| v.into_owned()))
}

/// The parts the signature part `xml` signs, from the references of its package object. A
/// reference whose digest method is not one of SHA-1 and SHA-2 cannot be checked; it is listed
/// with no method, which [`holds`] never takes as valid. `None` when the part is not a
/// signature.
pub(crate) fn signed_parts(xml: &[u8]) -> Option<Vec<SignedPart>> {
    let mut reader = Reader::from_reader(xml);
    let mut out = Vec::new();
    let mut in_manifest = false;
    let mut current: Option<(String, Option<Method>, Option<Selection>)> = None;
    let mut in_digest = false;
    let mut digest_text = String::new();
    let mut transform_relationships = false;
    let mut is_signature = false;
    loop {
        let event = reader.read_event().ok()?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(event, Event::Empty(_));
                match e.local_name().as_ref() {
                    "Signature" => is_signature = true,
                    "Manifest" => in_manifest = !empty,
                    "Reference" if in_manifest => {
                        let uri = attribute(e, "URI").unwrap_or_default();
                        let part = uri
                            .split('?')
                            .next()
                            .unwrap_or_default()
                            .trim_start_matches('/')
                            .to_string();
                        current = Some((part, None, None));
                    }
                    "Transform" => {
                        transform_relationships =
                            attribute(e, "Algorithm").as_deref() == Some(RELATIONSHIP_TRANSFORM);
                        if transform_relationships && let Some((_, _, selection)) = current.as_mut()
                        {
                            selection.get_or_insert_with(|| (Vec::new(), Vec::new()));
                        }
                        if empty {
                            transform_relationships = false;
                        }
                    }
                    "RelationshipReference" if transform_relationships => {
                        if let (Some((_, _, Some((ids, _)))), Some(id)) =
                            (current.as_mut(), attribute(e, "SourceId"))
                        {
                            ids.push(id);
                        }
                    }
                    "RelationshipsGroupReference" if transform_relationships => {
                        if let (Some((_, _, Some((_, types)))), Some(ty)) =
                            (current.as_mut(), attribute(e, "SourceType"))
                        {
                            types.push(ty);
                        }
                    }
                    "DigestMethod" => {
                        if let Some((_, method, _)) = current.as_mut() {
                            *method = attribute(e, "Algorithm").as_deref().and_then(Method::of);
                        }
                    }
                    "DigestValue" if current.is_some() && !empty => {
                        in_digest = true;
                        digest_text.clear();
                    }
                    _ => {}
                }
            }
            Event::Text(t) if in_digest => {
                digest_text.push_str(&t.into_inner());
            }
            Event::End(e) => match e.local_name().as_ref() {
                "Manifest" => in_manifest = false,
                "Transform" => transform_relationships = false,
                "DigestValue" => in_digest = false,
                "Reference" if in_manifest => {
                    if let Some((part, method, selection)) = current.take() {
                        let digest: String =
                            digest_text.chars().filter(|c| !c.is_whitespace()).collect();
                        out.push(SignedPart {
                            part,
                            method: method.unwrap_or(Method::Sha1),
                            digest: match (method, BASE64.decode(digest)) {
                                (Some(_), Ok(d)) => d,
                                _ => Vec::new(),
                            },
                            selection,
                        });
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    is_signature.then_some(out)
}

/// Whether `bytes`, the part's bytes now, still have the digest `signed` states.
pub(crate) fn holds(signed: &SignedPart, bytes: &[u8]) -> bool {
    if signed.digest.is_empty() {
        return false;
    }
    let data = match &signed.selection {
        Some((ids, types)) => match relationship_transform(bytes, ids, types) {
            Some(d) => d,
            None => return false,
        },
        None => bytes.to_vec(),
    };
    signed.method.digest(&data) == signed.digest
}

/// The relationship transform (ECMA-376 Part 2, 13.2.4.24) of a relationships part, in
/// canonical XML: the relationships with one of `ids` or one of `types`, sorted by identifier,
/// each with its target mode stated.
fn relationship_transform(bytes: &[u8], ids: &[String], types: &[String]) -> Option<Vec<u8>> {
    let mut reader = Reader::from_reader(bytes);
    let mut selected: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "Relationship" => {
                let id = attribute(&e, "Id")?;
                let ty = attribute(&e, "Type").unwrap_or_default();
                if !ids.contains(&id) && !types.contains(&ty) {
                    continue;
                }
                let target = attribute(&e, "Target").unwrap_or_default();
                let mode = attribute(&e, "TargetMode").unwrap_or_else(|| "Internal".into());
                selected.insert(id, (target, mode, ty));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut out = format!("<Relationships xmlns=\"{RELATIONSHIPS_NS}\">");
    for (id, (target, mode, ty)) in &selected {
        out.push_str(&format!(
            "<Relationship Id=\"{}\" Target=\"{}\" TargetMode=\"{}\" Type=\"{}\"></Relationship>",
            canonical(id),
            canonical(target),
            canonical(mode),
            canonical(ty)
        ));
    }
    out.push_str("</Relationships>");
    Some(out.into_bytes())
}

/// An attribute value as canonical XML writes it.
fn canonical(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
    out
}

/// The signatures of the package `parts` (name to bytes) that the parts no longer hold are taken
/// out: each such signature part, and, when no signature is left, the signature origin, its
/// relationships part and the package's relationship to it; the content types part loses their
/// overrides. Gives a warning for each signature taken out, naming the parts that changed.
/// The edit of a package the writer is about to write over `entries`, its signatures kept or
/// dropped: `rewritten`, `added` and `removed` are what the edit writes, adds and takes out
/// among the package's parts (`names`), and become what writing them leaves of each signature,
/// a broken one dropped with its origin, relationships and content types. Returns a warning for
/// each signature dropped.
pub(crate) fn keep_or_drop(
    entries: &mut Entries<'_>,
    names: &[String],
    rewritten: &mut BTreeMap<String, Vec<u8>>,
    added: &mut BTreeSet<String>,
    removed: &mut BTreeSet<String>,
) -> Result<Vec<String>, UnzipError> {
    let signed = entries
        .get("_rels/.rels")?
        .is_some_and(|r| String::from_utf8_lossy(&r).contains(ORIGIN));
    if !signed {
        return Ok(Vec::new());
    }
    let mut parts: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for name in names {
        if removed.contains(name) || rewritten.contains_key(name) {
            continue;
        }
        if let Some(b) = entries.get(name)? {
            parts.insert(name.clone(), b);
        }
    }
    parts.extend(rewritten.iter().map(|(k, v)| (k.clone(), v.clone())));
    let before = parts.clone();
    let warnings = drop_broken(&mut parts);
    for (name, bytes) in &before {
        match parts.get(name) {
            None => {
                rewritten.remove(name);
                if added.remove(name) {
                    continue;
                }
                removed.insert(name.clone());
            }
            Some(now) if now != bytes => {
                rewritten.insert(name.clone(), now.clone());
            }
            Some(_) => {}
        }
    }
    Ok(warnings)
}

pub(crate) fn drop_broken(parts: &mut BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let Some(root) = parts.get("_rels/.rels") else {
        return Vec::new();
    };
    let Ok(root_rels) = parse_rels("", root) else {
        return Vec::new();
    };
    let mut warnings = Vec::new();
    let mut removed: Vec<String> = Vec::new();
    let mut root_dropped: Vec<String> = Vec::new();
    for origin in root_rels.iter().filter(|r| r.kind == ORIGIN && !r.external) {
        let origin_rels_name = rels_name(&origin.target);
        let signatures: Vec<RawRel> = parts
            .get(&origin_rels_name)
            .and_then(|b| parse_rels(&origin.target, b).ok())
            .unwrap_or_default();
        let mut kept = 0;
        let mut broken_ids = Vec::new();
        for s in signatures
            .iter()
            .filter(|s| s.kind == SIGNATURE && !s.external)
        {
            let changed: Vec<String> = match parts.get(&s.target).and_then(|b| signed_parts(b)) {
                Some(signed) => signed
                    .iter()
                    .filter(|p| !parts.get(&p.part).is_some_and(|b| holds(p, b)))
                    .map(|p| p.part.clone())
                    .collect(),
                None => vec![s.target.clone()],
            };
            if changed.is_empty() {
                kept += 1;
                continue;
            }
            warnings.push(format!(
                "the package: its digital signature ({}) is not written, since parts it signs \
                 changed ({})",
                s.target,
                changed.join(", ")
            ));
            removed.push(s.target.clone());
            removed.push(rels_name(&s.target));
            broken_ids.push(s.id.clone());
        }
        if kept == 0 {
            removed.push(origin.target.clone());
            removed.push(origin_rels_name);
            root_dropped.push(origin.id.clone());
        } else if !broken_ids.is_empty()
            && let Some(bytes) = parts.get(&rels_name(&origin.target))
        {
            let edited = without_elements(bytes, "Relationship", "Id", &broken_ids);
            parts.insert(rels_name(&origin.target), edited);
        }
    }
    if removed.is_empty() {
        return warnings;
    }
    for name in &removed {
        parts.remove(name);
    }
    if !root_dropped.is_empty()
        && let Some(bytes) = parts.get("_rels/.rels")
    {
        let edited = without_elements(bytes, "Relationship", "Id", &root_dropped);
        parts.insert("_rels/.rels".into(), edited);
    }
    if let Some(bytes) = parts.get("[Content_Types].xml") {
        let names: Vec<String> = removed.iter().map(|n| format!("/{n}")).collect();
        let edited = without_elements(bytes, "Override", "PartName", &names);
        parts.insert("[Content_Types].xml".into(), edited);
    }
    warnings
}

/// `xml` without the elements named `local` whose attribute `key` is one of `values`.
fn without_elements(xml: &[u8], local: &str, key: &str, values: &[String]) -> Vec<u8> {
    let mut reader = Reader::from_reader(xml);
    let mut writer = Writer::new(Cursor::new(Vec::with_capacity(xml.len())));
    let mut skipping = 0usize;
    loop {
        let Ok(event) = reader.read_event() else {
            return xml.to_vec();
        };
        match event {
            Event::Eof => break,
            Event::Empty(ref e)
                if e.local_name().as_ref() == local
                    && attribute(e, key).is_some_and(|v| values.contains(&v)) => {}
            Event::Start(ref e)
                if skipping > 0
                    || (e.local_name().as_ref() == local
                        && attribute(e, key).is_some_and(|v| values.contains(&v))) =>
            {
                skipping += 1;
            }
            Event::End(_) if skipping > 0 => skipping -= 1,
            _ if skipping > 0 => {}
            other => {
                if writer.write_event(other).is_err() {
                    return xml.to_vec();
                }
            }
        }
    }
    writer.into_inner().into_inner()
}
