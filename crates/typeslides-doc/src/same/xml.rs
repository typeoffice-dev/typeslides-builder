//! The tiers that compare assembled parts: their bytes, or their XML in canonical form, with
//! paths that name slides, layouts and masters by key and shape-tree elements by JSX key.

use crate::{DeckError, DeckModel};
use std::collections::{BTreeMap, HashMap, HashSet};

use typecore_doc::Built;
use typeslides_model::deck::Deck;
use typeslides_pptx::{Content, Package};
use typeslides_registry::layout::PartRef;
use typeslides_registry::sited_parts;

use super::canonical::{Element, canonicalise, read_element};
use typecore_doc::DocError;
use typecore_doc::{Difference, FieldPath};

/// A part of an assembled deck: its name in the package and the part the sites name it by,
/// for a shape tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Named {
    part: String,
    site: Option<PartRef>,
}

/// An assembled deck's parts by the path each is named by, with the keys its shape-tree
/// elements were written with.
pub(super) struct Parts {
    /// Each part by its path: `slide:<key>`, `layout:<key>`, `master:<key>`,
    /// `slide:<key>/notes`, a part one of those relates as `<path>/<folder>[<n>]`, a `/rels`
    /// after any of them, or `part:<name>` for the rest.
    by_path: BTreeMap<String, Named>,
    /// The paths in package order.
    order: Vec<String>,
    bytes: BTreeMap<String, Vec<u8>>,
    /// The JSX key of each keyed shape-tree element, by its part and location.
    keys: BTreeMap<(PartRef, Vec<usize>), String>,
}

impl Parts {
    pub(super) fn of(built: &Built) -> Result<Parts, DocError> {
        let deck_model = DeckModel::of(built);
        let package = typeslides_pptx::assemble(&deck_model.deck)
            .map_err(|e| DocError::from(DeckError::Assemble(e)))?;
        let keys = sited_parts(&built.sites, &deck_model.deck)
            .filter_map(|(part, s)| {
                let key = s.site.element.as_ref()?.key.clone()?;
                Some(((part, s.location.clone()), key))
            })
            .collect();
        let bytes: BTreeMap<String, Vec<u8>> = package
            .parts
            .iter()
            .map(|p| (p.name.clone(), part_bytes(&p.content)))
            .collect();
        let named = part_paths(&deck_model.deck, &package, &bytes);
        let mut by_path = BTreeMap::new();
        let mut order = Vec::new();
        for p in &package.parts {
            let (path, site) = named[&p.name].clone();
            order.push(path.clone());
            by_path.insert(
                path,
                Named {
                    part: p.name.clone(),
                    site,
                },
            );
        }
        Ok(Parts {
            by_path,
            order,
            bytes,
            keys,
        })
    }

    /// The paths of the parts, in package order.
    pub(super) fn paths(&self) -> impl Iterator<Item = &String> {
        self.order.iter()
    }

    /// The bytes of the part at `path`.
    pub(super) fn at(&self, path: &str) -> Option<&Vec<u8>> {
        self.bytes.get(&self.by_path.get(path)?.part)
    }

    /// The part the sites name the part at `path` by.
    pub(super) fn site(&self, path: &str) -> Option<PartRef> {
        self.by_path.get(path)?.site
    }

    fn key(&self, part: Option<PartRef>, location: &[usize]) -> Option<&str> {
        self.keys
            .get(&(part?, location.to_vec()))
            .map(String::as_str)
    }
}

pub(super) fn part_bytes(content: &Content) -> Vec<u8> {
    match content {
        Content::Typed { prolog, root } => format!("{prolog}{}", root.write()).into_bytes(),
        Content::Xml(bytes) | Content::Binary(bytes) => bytes.clone(),
    }
}

/// The path and the sites' name of each part of `package`, assembled from `deck`, by part
/// name. Masters, layouts and slides are numbered in deck order and named by key, so a
/// slide moved in the deck keeps its path; notes slides are numbered in the order of the
/// slides that have notes. A part a slide, a layout or a master relates, directly or through
/// the parts it relates (a chart's workbook, a diagram's drawing), is named under the first
/// of them in deck order that reaches it, by its folder and its rank among the parts of that
/// folder it reaches (`slide:plan/diagrams[2]`).
fn part_paths(
    deck: &Deck,
    package: &Package,
    bytes: &BTreeMap<String, Vec<u8>>,
) -> BTreeMap<String, (String, Option<PartRef>)> {
    let mut named: BTreeMap<String, (String, Option<PartRef>)> = BTreeMap::new();
    // The parts that own the parts they relate, in deck order: slides, then layouts and
    // masters.
    let mut owners: Vec<(String, String)> = Vec::new();
    let mut notes_number = 0;
    for (s, slide) in deck.slides.iter().enumerate() {
        let part = format!("ppt/slides/slide{}.xml", s + 1);
        let path = format!("slide:{}", slide.key);
        named.insert(part.clone(), (path.clone(), Some(PartRef::Slide(s))));
        owners.push((part, path));
        if slide.notes.is_some() {
            notes_number += 1;
            named.insert(
                format!("ppt/notesSlides/notesSlide{notes_number}.xml"),
                (format!("slide:{}/notes", slide.key), None),
            );
        }
    }
    let mut layout_number = 0;
    for (m, master) in deck.masters.iter().enumerate() {
        for (l, layout) in master.layouts.iter().enumerate() {
            layout_number += 1;
            let part = format!("ppt/slideLayouts/slideLayout{layout_number}.xml");
            let path = format!("layout:{}", layout.key);
            let site = PartRef::Layout {
                master: m,
                layout: l,
            };
            named.insert(part.clone(), (path.clone(), Some(site)));
            owners.push((part, path));
        }
    }
    for (m, master) in deck.masters.iter().enumerate() {
        let part = format!("ppt/slideMasters/slideMaster{}.xml", m + 1);
        let path = format!("master:{}", master.key);
        named.insert(part.clone(), (path.clone(), Some(PartRef::Master(m))));
        owners.push((part, path));
    }
    for (part, owner) in &owners {
        let mut ranks: BTreeMap<String, usize> = BTreeMap::new();
        let mut queue = vec![part.clone()];
        while !queue.is_empty() {
            let from = queue.remove(0);
            for target in rels_targets(bytes, &from) {
                if named.contains_key(&target) || !bytes.contains_key(&target) {
                    continue;
                }
                let folder = target
                    .rsplit_once('/')
                    .and_then(|(dir, _)| dir.rsplit('/').next())
                    .unwrap_or("")
                    .to_string();
                let rank = ranks.entry(folder.clone()).or_insert(0);
                named.insert(target.clone(), (format!("{owner}/{folder}[{rank}]"), None));
                *rank += 1;
                queue.push(target);
            }
        }
    }
    let mut out = BTreeMap::new();
    for p in &package.parts {
        let entry = match named.get(&p.name) {
            Some(e) => e.clone(),
            None => match rels_source(&p.name).and_then(|s| named.get(&s)) {
                Some((path, _)) => (format!("{path}/rels"), None),
                None => (format!("part:{}", p.name), None),
            },
        };
        out.insert(p.name.clone(), entry);
    }
    out
}

/// The path segment of a shape-tree element: `shape:<key>`, or `shape:#` and its location
/// (`shape:#2.0`) for an element with no key.
pub(super) fn shape_segment(key: Option<&str>, location: &[usize]) -> String {
    match key {
        Some(key) => format!("shape:{key}"),
        None => format!(
            "shape:#{}",
            location
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(".")
        ),
    }
}

/// The path of a part the sites name: `master:<key>`, `layout:<key>`, `slide:<key>`,
/// `notesMaster` or `handoutMaster`.
pub(super) fn site_part_path(deck: &Deck, part: PartRef) -> Option<String> {
    Some(match part {
        PartRef::Master(m) => format!("master:{}", deck.masters.get(m)?.key),
        PartRef::Layout { master, layout } => {
            format!(
                "layout:{}",
                deck.masters.get(master)?.layouts.get(layout)?.key
            )
        }
        PartRef::Slide(s) => format!("slide:{}", deck.slides.get(s)?.key),
        PartRef::NotesMaster => {
            deck.notes_master.as_ref()?;
            "notesMaster".to_owned()
        }
        PartRef::HandoutMaster => {
            deck.handout_master.as_ref()?;
            "handoutMaster".to_owned()
        }
    })
}

/// The parts the relationships part of `part` targets inside the package, as part names.
fn rels_targets(bytes: &BTreeMap<String, Vec<u8>>, part: &str) -> Vec<String> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let rels = if dir.is_empty() {
        format!("_rels/{file}.rels")
    } else {
        format!("{dir}/_rels/{file}.rels")
    };
    let Some(xml) = bytes
        .get(rels.as_str())
        .and_then(|b| std::str::from_utf8(b).ok())
    else {
        return Vec::new();
    };
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return Vec::new();
    };
    doc.descendants()
        .filter(|n| n.tag_name().name() == "Relationship")
        .filter(|n| n.attribute("TargetMode") != Some("External"))
        .filter_map(|n| n.attribute("Target"))
        .map(|target| resolve(dir, target))
        .collect()
}

/// `target` resolved against the folder `dir`, with `..` and `.` taken out.
fn resolve(dir: &str, target: &str) -> String {
    let mut segments: Vec<&str> = if target.starts_with('/') || dir.is_empty() {
        Vec::new()
    } else {
        dir.split('/').collect()
    };
    for segment in target.trim_start_matches('/').split('/') {
        match segment {
            ".." => {
                segments.pop();
            }
            "." | "" => {}
            s => segments.push(s),
        }
    }
    segments.join("/")
}

/// The part a relationships part belongs to: `ppt/slides/_rels/slide1.xml.rels` belongs
/// to `ppt/slides/slide1.xml`.
fn rels_source(name: &str) -> Option<String> {
    let stem = name.strip_suffix(".rels")?;
    let (dir, file) = stem.rsplit_once("/_rels/")?;
    Some(format!("{dir}/{file}"))
}

/// Compares two XML parts in their canonical form, adding a difference for every attribute,
/// text and child that is not the same.
pub(super) fn compare_xml(
    path: &str,
    left: &str,
    right: &str,
    left_parts: &Parts,
    right_parts: &Parts,
    out: &mut Vec<Difference>,
) {
    let read = |xml: &str| {
        roxmltree::Document::parse(xml).map(|d| {
            let mut e = read_element(d.root_element());
            canonicalise(&mut e);
            e
        })
    };
    match (read(left), read(right)) {
        (Ok(l), Ok(r)) => {
            let walk = Walk {
                left_part: left_parts.site(path),
                right_part: right_parts.site(path),
                root: path,
                left: left_parts,
                right: right_parts,
            };
            walk.element(path, &l, &r, None, out);
        }
        (l, r) => {
            if l != r || left != right {
                out.push(Difference {
                    path: FieldPath::new(path),
                    left: left.chars().take(80).collect(),
                    right: right.chars().take(80).collect(),
                })
            }
        }
    }
}

/// The walk over two parts' element trees, naming shape-tree elements by their keys.
struct Walk<'p> {
    /// The part each side's sites name the part by: a slide moved in the deck has another
    /// index on each side.
    left_part: Option<PartRef>,
    right_part: Option<PartRef>,
    /// The part's path, which a top-level shape-tree element's path starts from.
    root: &'p str,
    left: &'p Parts,
    right: &'p Parts,
}

/// Elements of a shape tree that are no entry of it: its own properties.
const SHAPE_TREE_PROPERTIES: &[&str] = &["nvGrpSpPr", "grpSpPr", "extLst"];

/// A child of an element as the walk names it.
struct NamedChild<'e> {
    /// Its path segment: `shape:<key>` for a shape-tree entry, else its local name, with its
    /// index among the siblings of that name where the name repeats.
    segment: String,
    /// Its location, for a shape-tree entry.
    location: Option<Vec<usize>>,
    element: &'e Element,
}

/// The text an element holds, leaving out the whitespace between its child elements.
fn own_text(e: &Element) -> &str {
    if !e.children.is_empty() && e.text.trim().is_empty() {
        ""
    } else {
        &e.text
    }
}

/// Adds a difference for each attribute of `l` and `r`, both at `path`, that is not the
/// same, and for their own text.
pub(super) fn compare_own(path: &str, l: &Element, r: &Element, out: &mut Vec<Difference>) {
    for (attr, lv) in &l.attributes {
        match r.attributes.get(attr) {
            Some(rv) if rv == lv => {}
            rv => out.push(Difference {
                path: FieldPath::new(format!("{path}@{attr}")),
                left: lv.clone(),
                right: rv.cloned().unwrap_or_default(),
            }),
        }
    }
    for (attr, rv) in &r.attributes {
        if !l.attributes.contains_key(attr) {
            out.push(Difference {
                path: FieldPath::new(format!("{path}@{attr}")),
                left: String::new(),
                right: rv.clone(),
            });
        }
    }
    if own_text(l) != own_text(r) {
        out.push(Difference {
            path: FieldPath::new(format!("{path}#text")),
            left: own_text(l).to_string(),
            right: own_text(r).to_string(),
        });
    }
}

/// The path segment of each child of `e`: its local name, with its index among the siblings
/// of that name where the name repeats.
pub(super) fn plain_segments(e: &Element) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &e.children {
        *counts.entry(c.name.as_str()).or_insert(0) += 1;
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    e.children
        .iter()
        .map(|c| {
            let n = seen.entry(c.name.as_str()).or_insert(0);
            let segment = if counts[c.name.as_str()] > 1 {
                format!("{}[{n}]", c.name)
            } else {
                c.name.clone()
            };
            *n += 1;
            segment
        })
        .collect()
}

/// The first of `children` at each path segment.
fn by_segment<'c, 'e>(children: &'c [NamedChild<'e>]) -> HashMap<&'c str, &'c NamedChild<'e>> {
    let mut first = HashMap::new();
    for child in children {
        first.entry(child.segment.as_str()).or_insert(child);
    }
    first
}

impl Walk<'_> {
    /// Compares `l` and `r`, both at `path`. `location` is the element's shape-tree location
    /// when it is a shape-tree entry (a group's members are entries too).
    fn element(
        &self,
        path: &str,
        l: &Element,
        r: &Element,
        location: Option<&[usize]>,
        out: &mut Vec<Difference>,
    ) {
        compare_own(path, l, r, out);
        // The entries of the shape tree, or of a group that is an entry, are shapes.
        let tree = match (l.name.as_str(), location) {
            ("spTree", _) => Some((self.root, Vec::new())),
            ("grpSp", Some(here)) => Some((path, here.to_vec())),
            _ => None,
        };
        let lc = self.children(l, tree.as_ref().map(|(_, at)| at.as_slice()));
        let rc = self.children(r, tree.as_ref().map(|(_, at)| at.as_slice()));
        let (left, right) = (by_segment(&lc), by_segment(&rc));
        let mut met = HashSet::new();
        for child in lc.iter().chain(&rc) {
            let segment = child.segment.as_str();
            if !met.insert(segment) {
                continue;
            }
            let le = left.get(segment).copied();
            let re = right.get(segment).copied();
            let entry = le.or(re).and_then(|c| c.location.clone());
            let base = match (&tree, &entry) {
                (Some((base, _)), Some(_)) => *base,
                _ => path,
            };
            let child_path = format!("{base}/{segment}");
            match (le, re) {
                (Some(le), Some(re)) => {
                    self.element(&child_path, le.element, re.element, entry.as_deref(), out)
                }
                (le, re) => out.push(Difference {
                    path: FieldPath::new(child_path),
                    left: le.map_or("absent".into(), |c| c.element.name.clone()),
                    right: re.map_or("absent".into(), |c| c.element.name.clone()),
                }),
            }
        }
    }

    /// The children of `e` as the walk names them; `tree` is the location of the shape tree
    /// or group `e` is, whose entries are shapes.
    fn children<'e>(&self, e: &'e Element, tree: Option<&[usize]>) -> Vec<NamedChild<'e>> {
        let mut entry = 0;
        e.children
            .iter()
            .zip(plain_segments(e))
            .map(|(c, segment)| {
                if let Some(at) = tree
                    && !SHAPE_TREE_PROPERTIES.contains(&c.name.as_str())
                {
                    let mut location = at.to_vec();
                    location.push(entry);
                    entry += 1;
                    let key = self
                        .left
                        .key(self.left_part, &location)
                        .or_else(|| self.right.key(self.right_part, &location));
                    let segment = shape_segment(key, &location);
                    return NamedChild {
                        segment,
                        location: Some(location),
                        element: c,
                    };
                }
                NamedChild {
                    segment,
                    location: None,
                    element: c,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_resolves_against_its_part_folder() {
        assert_eq!(
            resolve("ppt/slides", "../charts/chart1.xml"),
            "ppt/charts/chart1.xml"
        );
        assert_eq!(
            resolve("ppt/slides", "./media/a.png"),
            "ppt/slides/media/a.png"
        );
        assert_eq!(resolve("ppt/slides", "/ppt/media/a.png"), "ppt/media/a.png");
        assert_eq!(resolve("", "ppt/presentation.xml"), "ppt/presentation.xml");
    }
}
