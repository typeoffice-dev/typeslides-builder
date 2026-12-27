//! Damaged packages repaired as PowerPoint 16.114 repairs them.
//!
//! PowerPoint asks before it repairs a package whose ZIP has lost its end record or part of its
//! central directory, whose parts lack the content types their relationships require, or whose
//! master names a slide layout the package does not hold (measured on copies of a corpus deck
//! damaged each of these ways). Its repair keeps every part it can
//! read: the entries are found again from their local headers, a part takes the content type its
//! relationship requires, and a missing slide layout is made again as a title and text layout
//! with no name, whose slides follow a new layout with no shape. A slide that holds a graphic frame of a kind PowerPoint does not read (a graphic data
//! URI outside its table) is asked about the same way; its repair leaves the slide empty on the first
//! layout of its master, as PowerPoint's does (measured on 16.114 with a probe deck of one such frame).
//! A connector that states a custom geometry is asked about in a slide, a layout and a master
//! ([`repair_layers`] for the last two and for a missing slide layout). Slides and masters the
//! presentation lists and the package lacks are made good by [`repair_missing`], a slide it lists
//! more than once by [`repair_again`].
//! Reading asks the same question: a damaged package is refused as
//! [`PptxError::NeedsRepair`](crate::PptxError::NeedsRepair) unless [`Unlocking::repair`](typecore_package::Unlocking) answers it.

use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use typecore_ooxml::attribute_value;

use crate::assemble::content_type;
use crate::disassemble::{RawRel, parse_rels, rels_name};
use crate::merge::{CONTENT_TYPES, ContentTypes, relative, write_rels};
use crate::repair_again;
use crate::repair_held::{Added, Parts};
use crate::repair_layers;
use crate::repair_missing::{self, Missing, empty_slide};
use crate::repair_text::RepairLanguage;
use typecore_package::RepairDate;
use typecore_package::limits::{LimitExceeded, NAME_BYTES, ReadLimits};

/// The relationship types whose targets must take one content type, with it.
const REQUIRED: [(&str, &str); 11] = [
    ("/slide", content_type::SLIDE),
    ("/slideLayout", content_type::SLIDE_LAYOUT),
    ("/slideMaster", content_type::SLIDE_MASTER),
    ("/theme", content_type::THEME),
    ("/notesSlide", content_type::NOTES_SLIDE),
    ("/notesMaster", content_type::NOTES_MASTER),
    ("/handoutMaster", content_type::HANDOUT_MASTER),
    ("/presProps", content_type::PRESENTATION_PROPERTIES),
    ("/viewProps", content_type::VIEW_PROPERTIES),
    ("/tableStyles", content_type::TABLE_STYLES),
    ("/extended-properties", content_type::EXTENDED_PROPERTIES),
];

/// The graphic data URIs of Open XML that PowerPoint reads a graphic frame of: charts, their
/// drawings, diagrams, locked canvases, pictures, tables, the presentation drawing and the
/// embedded object of a slide.
const FRAME_URIS: [&str; 10] = [
    "http://schemas.openxmlformats.org/drawingml/2006/chart",
    "http://schemas.openxmlformats.org/drawingml/2006/3/chartdr",
    "http://schemas.openxmlformats.org/drawingml/2006/chartDrawing",
    "http://schemas.openxmlformats.org/drawingml/2006/diagram",
    "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas",
    "http://schemas.openxmlformats.org/drawingml/2006/picture",
    "http://schemas.openxmlformats.org/drawingml/2006/presentationDrawing",
    "http://schemas.openxmlformats.org/drawingml/2006/table",
    "http://schemas.openxmlformats.org/drawingml/2006/compatibility",
    "http://schemas.openxmlformats.org/presentationml/2006/ole",
];

/// The namespace of Microsoft Office's own extensions (3D models, extended charts, slide zoom):
/// a graphic data URI in it is taken as read, since the table of what PowerPoint reads there is
/// longer than any list written here.
const OFFICE_URIS: &str = "http://schemas.microsoft.com/office/";

/// The namespace of the strict form of Open XML, whose graphic data URIs name the same kinds as
/// the transitional ones do (`.../ooxml/drawingml/table` for `.../drawingml/2006/table`).
const STRICT_URIS: &str = "http://purl.oclc.org/ooxml/";

/// How a connector with a custom geometry is reported.
const CONNECTOR_GEOMETRY: &str = "a connector with a custom geometry";

/// Whether PowerPoint reads a graphic frame whose graphic data URI is `uri`.
fn reads_frame(uri: &str) -> bool {
    FRAME_URIS.contains(&uri) || uri.starts_with(OFFICE_URIS) || uri.starts_with(STRICT_URIS)
}

/// The slide parts of `raw` that hold what PowerPoint does not read, each with the first such
/// thing: a graphic frame of a kind it does not read, or a connector with a custom geometry.
pub(crate) fn unknown_frames(raw: &[(String, Vec<u8>)]) -> Vec<(String, String)> {
    raw.iter()
        .filter(|(name, _)| name.starts_with("ppt/slides/") && name.ends_with(".xml"))
        .filter(|(name, _)| !name.contains("/_rels/"))
        .filter_map(|(name, bytes)| Some((name.clone(), unknown_frame_in(bytes)?)))
        .collect()
}

/// What in the slide `xml` PowerPoint does not read, first found: the URI of a graphic data it
/// does not read, or a connector (`p:cxnSp`) whose shape properties state a custom geometry
/// (PowerPoint 16.114 asked to repair a deck with one whether its path was valid or not,
/// `testing/powerpoint-probes/path-validity`).
fn unknown_frame_in(xml: &[u8]) -> Option<String> {
    let mut reader = Reader::from_reader(xml);
    let mut in_connector = false;
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) if e.local_name().as_ref() == "cxnSp" => in_connector = true,
            Event::End(e) if e.local_name().as_ref() == "cxnSp" => in_connector = false,
            Event::Start(e) | Event::Empty(e)
                if in_connector && e.local_name().as_ref() == "custGeom" =>
            {
                return Some(String::from(CONNECTOR_GEOMETRY));
            }
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "graphicData" => {
                let uri = e
                    .attributes()
                    .with_checks(false)
                    .flatten()
                    .find(|a| a.key.local_name().as_ref() == "uri")
                    .and_then(|a| attribute_value(&a).ok().map(|v| v.into_owned()))?;
                if !reads_frame(&uri) {
                    return Some(format!("a graphic frame of the kind {uri}"));
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// Whether the part `xml` holds a connector (`p:cxnSp`) whose shape properties state a custom
/// geometry.
pub(crate) fn connector_geometry_in(xml: &[u8]) -> bool {
    if !xml.windows(8).any(|w| w == b"custGeom") {
        return false;
    }
    let mut reader = Reader::from_reader(xml);
    let mut in_connector = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if e.local_name().as_ref() == "cxnSp" => in_connector = true,
            Ok(Event::End(e)) if e.local_name().as_ref() == "cxnSp" => in_connector = false,
            Ok(Event::Start(e) | Event::Empty(e))
                if in_connector && e.local_name().as_ref() == "custGeom" =>
            {
                return true;
            }
            Ok(Event::Eof) | Err(_) => return false,
            _ => {}
        }
    }
}

/// What makes PowerPoint ask to repair the parts `raw`, read as a package: each part a
/// relationship requires a content type of that holds another, each slide layout a master
/// names that the package does not hold, each slide with a graphic frame of a kind it does
/// not read, and what the presentation lists and the package lacks. Empty when nothing does.
pub(crate) fn damage(raw: &[(String, Vec<u8>)]) -> Vec<String> {
    let (wrong_types, missing_layouts) = survey(raw);
    wrong_types
        .iter()
        .map(|(part, want)| format!("{part} is not given the content type {want}"))
        .chain(
            missing_layouts
                .iter()
                .map(|(_, layout)| format!("the slide layout {layout} is missing")),
        )
        .chain(
            unknown_frames(raw)
                .into_iter()
                .map(|(slide, what)| format!("{slide} holds {what}")),
        )
        .chain(repair_layers::damage(raw))
        .chain(repair_missing::survey(raw).told())
        .collect()
}

/// The parts a relationship requires another content type of, with the one it requires, and
/// the slide layouts masters name that the package lacks, with the master that names each.
type Survey = (Vec<(String, &'static str)>, Vec<(Rc<str>, String)>);

fn survey(raw: &[(String, Vec<u8>)]) -> Survey {
    let parts: BTreeMap<&str, &[u8]> = raw
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let Some(types) = parts
        .get(CONTENT_TYPES)
        .and_then(|b| ContentTypes::read(b).ok())
    else {
        return (Vec::new(), Vec::new());
    };
    let mut wrong: BTreeMap<String, &'static str> = BTreeMap::new();
    let mut missing: Vec<(Rc<str>, String)> = Vec::new();
    for (name, bytes) in &parts {
        let Some(source) = name
            .strip_suffix(".rels")
            .and_then(|n| n.rsplit_once("_rels/"))
            .map(|(dir, file)| format!("{dir}{file}"))
        else {
            continue;
        };
        let Ok(rels) = parse_rels(&source, bytes) else {
            continue;
        };
        let source: Rc<str> = source.into();
        for rel in rels.iter().filter(|r| !r.external) {
            let Some((_, want)) = REQUIRED.iter().find(|(t, _)| rel.kind.ends_with(t)) else {
                continue;
            };
            if !parts.contains_key(rel.target.as_str()) {
                if rel.kind.ends_with("/slideLayout")
                    && types.of(&source) == Some(content_type::SLIDE_MASTER)
                {
                    missing.push((Rc::clone(&source), rel.target.clone()));
                }
                continue;
            }
            if types.of(&rel.target) != Some(*want) {
                wrong.insert(rel.target.clone(), want);
            }
        }
    }
    (wrong.into_iter().collect(), missing)
}

/// The parts `raw` repaired as PowerPoint repairs them: each part given the content type its
/// relationship requires, each missing slide layout, master and slide made again, all within
/// `limits` with what the package holds. Returns what was repaired.
pub(crate) fn repair(
    raw: &mut Vec<(String, Vec<u8>)>,
    limits: &ReadLimits,
    language: RepairLanguage,
    today: Option<RepairDate>,
) -> Result<Vec<String>, LimitExceeded> {
    let mut added = Added::new(raw, limits);
    let unnamed = repair_missing::survey(raw).unnamed;
    let mut named = repair_missing::name(raw, &unnamed, &mut added)?;
    named.extend(repair_again::name(raw, &mut added)?);
    let Missing {
        slides,
        mut masters,
        bare,
        notes_master,
        notes,
        strays,
        first_master,
        again: _,
        unnamed: _,
    } = repair_missing::survey(raw);
    masters.extend(bare);
    named.extend(repair_missing::masters(
        raw, &masters, &mut added, language, today,
    )?);
    if let Some(master) = notes_master {
        named.extend(repair_missing::notes_master(
            raw, &master, &mut added, language, today,
        )?);
    }
    named.extend(repair_missing::notes(raw, &notes, &mut added)?);
    let emptied = empty_unreadable_slides(raw, &mut added, language)?;
    let (wrong_types, missing_layouts) = survey(raw);
    let lost = repair_layers::Lost {
        layouts: &missing_layouts,
        strays: &strays,
        first_master: first_master.as_deref(),
    };
    let layers = repair_layers::repair(raw, &lost, &mut added, language, today)?;
    let slides = repair_missing::slides(raw, &slides, &mut added, language)?;
    let overrides: Vec<(String, String)> = wrong_types
        .iter()
        .map(|(part, want)| (format!("/{part}"), (*want).to_string()))
        .collect();
    added.state(raw, &overrides)?;
    Ok(wrong_types
        .iter()
        .map(|(part, want)| format!("{part} given the content type {want}"))
        .chain(named)
        .chain(emptied)
        .chain(layers)
        .chain(slides)
        .collect())
}

/// Whether `name` can be the name of a part: no longer than a package that is read may name one, no
/// control character and none of the characters a part name's path may not hold (the quote, the
/// angle brackets, the backslash, `^`, the grave accent, the braces, the bar, `#` and `?`).
pub(crate) fn valid_part_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() as u64 <= NAME_BYTES
        && !name.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}' | '#' | '?'
                )
        })
}

/// A relationships part that holds one relationship, of `kind`, from `part` to `target`.
pub(crate) fn single_relationship(part: &str, kind: &str, target: &str) -> Vec<u8> {
    write_rels(&[RawRel {
        id: "rId1".into(),
        kind: kind.into(),
        target: target.into(),
        raw: relative(part, target),
        external: false,
    }])
}

pub(crate) const SLIDE_LAYOUT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout";

/// A slide to make empty, with the layout it takes.
struct Emptied {
    slide: String,
    what: String,
    layout: String,
}

/// The slides that hold a graphic frame PowerPoint does not read, each with the layout its
/// emptied form takes: the first layout its master lists, else its own layout, and no slide
/// whose layout cannot be told or whose name is no part name. The parts are indexed once and
/// each master and layout is resolved once however many slides stand on it; returns how many
/// masters were resolved besides the slides.
fn plan_empty_slides(raw: &[(String, Vec<u8>)]) -> (Vec<Emptied>, usize) {
    let unknown = unknown_frames(raw);
    if unknown.is_empty() {
        return (Vec::new(), 0);
    }
    let parts: HashMap<&str, &[u8]> = raw
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let target_of = |part: &str, kind: &str| -> Option<String> {
        let rels = parse_rels(part, parts.get(rels_name(part).as_str())?).ok()?;
        rels.into_iter()
            .find(|r| !r.external && r.kind.ends_with(kind))
            .map(|r| r.target)
    };
    let mut master_of: HashMap<String, Option<String>> = HashMap::new();
    let mut first_of: HashMap<String, Option<String>> = HashMap::new();
    let mut resolved = 0;
    let mut plan = Vec::new();
    for (slide, what) in unknown {
        let Some(own) = target_of(&slide, "/slideLayout") else {
            continue;
        };
        let master = master_of
            .entry(own.clone())
            .or_insert_with(|| target_of(&own, "/slideMaster"))
            .clone();
        let first = master.and_then(|master| {
            first_of
                .entry(master.clone())
                .or_insert_with(|| {
                    resolved += 1;
                    first_layout_of(&parts, &master)
                })
                .clone()
        });
        let Some(layout) = first
            .into_iter()
            .chain(Some(own))
            .find(|l| valid_part_name(l) && parts.contains_key(l.as_str()))
        else {
            continue;
        };
        plan.push(Emptied {
            slide,
            what,
            layout,
        });
    }
    (plan, resolved)
}

/// Makes each slide that holds a graphic frame PowerPoint does not read an empty slide (the
/// placeholders of its slide layout with no text) on the first layout of its master, with no
/// relationship but that layout's, as PowerPoint's repair leaves it: the other slides stay.
/// Returns what was done.
fn empty_unreadable_slides(
    raw: &mut Vec<(String, Vec<u8>)>,
    added: &mut Added<'_>,
    language: RepairLanguage,
) -> Result<Vec<String>, LimitExceeded> {
    let (plan, _) = plan_empty_slides(raw);
    if plan.is_empty() {
        return Ok(Vec::new());
    }
    let parts = Parts::new(raw);
    // The empty slide on each slide layout, made with the first slide that follows it.
    let mut empty: HashMap<String, Vec<u8>> = HashMap::new();
    let mut done = Vec::new();
    for Emptied {
        slide,
        what,
        layout,
    } in plan
    {
        let Some(own) = parts.get(&layout) else {
            continue;
        };
        let relationship = single_relationship(&slide, SLIDE_LAYOUT, &layout);
        let xml = empty
            .entry(layout)
            .or_insert_with(|| empty_slide(own, language, added.most(&slide)).into_bytes());
        added.part(&slide, xml.clone(), content_type::SLIDE, Some(relationship))?;
        done.push(format!("the slide {slide} made empty: it held {what}"));
    }
    added.put(raw)?;
    Ok(done)
}

/// The first slide layout the master `master` lists, as a part name: its first layout entry's
/// relationship, found in the master's bytes without copying them.
fn first_layout_of(parts: &HashMap<&str, &[u8]>, master: &str) -> Option<String> {
    let xml = *parts.get(master)?;
    let entry = find(xml, b"<p:sldLayoutId ")?;
    let tag = &xml[entry..xml.len().min(entry + 512)];
    let at = find(tag, b"r:id=\"")? + 6;
    let id = std::str::from_utf8(&tag[at..at + tag[at..].iter().position(|b| *b == b'"')?]).ok()?;
    let rels = parse_rels(master, parts.get(rels_name(master).as_str())?).ok()?;
    rels.into_iter()
        .find(|r| r.id == id)
        .map(|r| r.target)
        .filter(|t| parts.contains_key(t.as_str()))
}

/// Where `needle` first stands in `hay`.
fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: &str = "<p:sld xmlns:a=\"a\" xmlns:p=\"p\"><p:cSld><p:spTree><p:graphicFrame><a:graphic><a:graphicData uri=\"urn:unknown\"/></a:graphic></p:graphicFrame></p:spTree></p:cSld></p:sld>";

    fn rels(items: &[(&str, &str, &str)]) -> Vec<u8> {
        let list: String = items
            .iter()
            .map(|(id, kind, target)| {
                let target = target
                    .replace('&', "&amp;")
                    .replace('"', "&quot;")
                    .replace('<', "&lt;");
                format!("<Relationship Id=\"{id}\" Type=\"http://x/relationships/{kind}\" Target=\"{target}\"/>")
            })
            .collect();
        format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{list}</Relationships>").into_bytes()
    }

    /// A package of `slides` slides, each with an unreadable frame, on the layout `own` of one master
    /// that lists the layouts `layouts` in order.
    fn deck(slides: usize, own: &str, layouts: &[&str]) -> Vec<(String, Vec<u8>)> {
        let mut raw = Vec::new();
        for i in 1..=slides {
            raw.push((
                format!("ppt/slides/slide{i}.xml"),
                FRAME.as_bytes().to_vec(),
            ));
            raw.push((
                format!("ppt/slides/_rels/slide{i}.xml.rels"),
                rels(&[("rId1", "slideLayout", &format!("../slideLayouts/{own}"))]),
            ));
        }
        let ids: String = (1..=layouts.len())
            .map(|i| format!("<p:sldLayoutId id=\"{i}\" r:id=\"rId{i}\"/>"))
            .collect();
        raw.push((
            "ppt/slideMasters/slideMaster1.xml".into(),
            format!("<p:sldMaster><p:sldLayoutIdLst>{ids}</p:sldLayoutIdLst></p:sldMaster>")
                .into_bytes(),
        ));
        let listed: Vec<(String, String)> = layouts
            .iter()
            .enumerate()
            .map(|(i, l)| (format!("rId{}", i + 1), format!("../slideLayouts/{l}")))
            .collect();
        let listed: Vec<(&str, &str, &str)> = listed
            .iter()
            .map(|(id, t)| (id.as_str(), "slideLayout", t.as_str()))
            .collect();
        raw.push((
            "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
            rels(&listed),
        ));
        for l in layouts.iter().chain(Some(&own)) {
            raw.push((format!("ppt/slideLayouts/{l}"), b"<p:sldLayout/>".to_vec()));
            raw.push((
                format!("ppt/slideLayouts/_rels/{l}.rels"),
                rels(&[("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]),
            ));
        }
        raw
    }

    fn rels_of(raw: &[(String, Vec<u8>)], part: &str) -> Vec<RawRel> {
        let (_, bytes) = raw
            .iter()
            .find(|(n, _)| *n == rels_name(part))
            .expect("the relationships part");
        parse_rels(part, bytes).expect("a well-formed relationships part")
    }

    /// Makes the slides of `raw` that cannot be read empty.
    fn emptied(raw: &mut Vec<(String, Vec<u8>)>) -> Vec<String> {
        let limits = ReadLimits::default();
        let mut added = Added::new(raw, &limits);
        empty_unreadable_slides(raw, &mut added, RepairLanguage::default()).unwrap()
    }

    #[test]
    fn many_slides_on_one_master_resolve_it_once() {
        let raw = deck(300, "own.xml", &["first.xml", "second.xml", "own.xml"]);
        let (plan, resolved) = plan_empty_slides(&raw);
        assert_eq!(plan.len(), 300);
        assert!(
            plan.iter()
                .all(|p| p.layout == "ppt/slideLayouts/first.xml")
        );
        assert_eq!(resolved, 1, "the master was resolved once, not per slide");
    }

    #[test]
    fn a_layout_name_with_xml_characters_stays_one_well_formed_relationship() {
        let name = "a&b'c.xml";
        let mut raw = deck(2, "own.xml", &[name, "own.xml"]);
        let made = emptied(&mut raw);
        assert_eq!(made.len(), 2);
        for slide in ["ppt/slides/slide1.xml", "ppt/slides/slide2.xml"] {
            let found = rels_of(&raw, slide);
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].target, format!("ppt/slideLayouts/{name}"));
        }
    }

    #[test]
    fn a_layout_name_that_is_no_part_name_is_not_taken() {
        let name = "a\"b<c.xml";
        let mut raw = deck(1, "own.xml", &[name, "own.xml"]);
        emptied(&mut raw);
        let found = rels_of(&raw, "ppt/slides/slide1.xml");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].target, "ppt/slideLayouts/own.xml");
        assert!(!valid_part_name("ppt/a\"b.xml") && !valid_part_name("ppt/a<b.xml"));
        assert!(valid_part_name("ppt/slides/a&b'c d.xml"));
    }
}
