//! Slides and slide masters a presentation lists and the package lacks, and slides that follow no
//! slide layout of a master, made good as PowerPoint 16.114's repair makes them good
//! (`testing/powerpoint-probes/missing-parts`).
//!
//! PowerPoint asks to repair such a package. A slide without its part stays in its place as an
//! empty slide on the first slide layout of the first master, with the placeholders of that slide
//! layout and no text; its notes are lost with it. A master without its part is made again as the
//! default master with the default theme and without its slide layouts, and so is one that names no
//! theme; a missing notes master is made again as the default one, and the notes stay. A slide
//! whose notes have no part keeps its content without notes. A slide whose slide layout no master
//! lists (its relationship or the part is lost, or the slide layout was one of a master made again)
//! keeps its content on a new, empty slide layout of the first master ([`repair_layers`](crate::repair_layers)). A part cut off halfway counts as missing.

use std::collections::{BTreeSet, HashMap, HashSet};

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_ooxml::{attribute_value, write_fragment};
use typecore_package::limits::{LimitExceeded, Produced, ReadLimits};
use typecore_package::{DECLARATION, RepairDate};
use typeslides_model::deck::Deck;
use typeslides_model::page_master::written_notes_master;
use typeslides_model::read_part;

use crate::assemble::content_type;
use crate::assemble::rel::{NOTES_MASTER, SLIDE};
use crate::default_master::{MasterForm, master_xml, page_master_words};
use crate::disassemble::{RawRel, parse_rels, rels_name};
use crate::merge::{CONTENT_TYPES, edit_content_types, relative, write_rels};
use crate::repair::{SLIDE_LAYOUT, single_relationship, valid_part_name};
use crate::repair_layers::{SLIDE_MASTER, THEME, free_part};
use crate::repair_parts::{GROUP, NAMESPACES};
use crate::repair_text::{RepairLanguage, RepairText};

/// The end of the type of a relationship from a slide to its notes.
const NOTES: &str = "/notesSlide";

/// What a presentation lists and its package lacks.
#[derive(Debug, Default)]
pub(crate) struct Missing {
    /// The slides without a part, in the order of the presentation.
    pub slides: Vec<String>,
    /// The slide masters without a part.
    pub masters: Vec<String>,
    /// The slide masters that name no theme.
    pub bare: Vec<String>,
    /// The notes master without a part.
    pub notes_master: Option<String>,
    /// The slides whose notes have no part, each with that part.
    pub notes: Vec<(String, String)>,
    /// The slides that follow no slide layout a master lists, each with the master whose new
    /// slide layout they follow.
    pub strays: Vec<(String, String)>,
    /// The slides and masters the presentation lists by a relationship it does not have: what each
    /// is, and the relationship.
    pub unnamed: Vec<(&'static str, String)>,
}

impl Missing {
    /// What each lack is, for the question whether to repair.
    pub fn told(&self) -> impl Iterator<Item = String> + '_ {
        let slides = self
            .slides
            .iter()
            .map(|slide| format!("the slide {slide} is missing"));
        let masters = self
            .masters
            .iter()
            .map(|master| format!("the slide master {master} is missing"));
        let bare = self
            .bare
            .iter()
            .map(|master| format!("the slide master {master} names no theme"));
        let notes = self
            .notes_master
            .iter()
            .map(|master| format!("the notes master {master} is missing"));
        let lost_notes = self
            .notes
            .iter()
            .map(|(slide, notes)| format!("the notes {notes} of the slide {slide} are missing"));
        let strays = self
            .strays
            .iter()
            .map(|(slide, _)| format!("the slide {slide} follows no slide layout of a master"));
        let unnamed = self
            .unnamed
            .iter()
            .map(|(what, id)| format!("the {what} {id} the presentation lists has no part"));
        (slides.chain(masters).chain(bare))
            .chain(notes)
            .chain(lost_notes)
            .chain(strays)
            .chain(unnamed)
    }
}

/// The parts of a package by name.
struct Parts<'a>(HashMap<&'a str, &'a [u8]>);

impl<'a> Parts<'a> {
    fn new(raw: &'a [(String, Vec<u8>)]) -> Parts<'a> {
        Parts(
            raw.iter()
                .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
                .collect(),
        )
    }

    fn holds(&self, part: &str) -> bool {
        self.0.contains_key(part)
    }

    fn rels(&self, part: &str) -> Vec<RawRel> {
        self.0
            .get(rels_name(part).as_str())
            .and_then(|bytes| parse_rels(part, bytes).ok())
            .unwrap_or_default()
    }

    /// The part of the first relationship of `part` whose type ends in `kind`.
    fn target(&self, part: &str, kind: &str) -> Option<String> {
        self.rels(part)
            .into_iter()
            .find(|r| !r.external && r.kind.ends_with(kind))
            .map(|r| r.target)
    }

    /// The parts the elements `item` of `part` name, in their order, each once. One whose
    /// relationship the package lacks, or whose name no part may have, is left out.
    fn listed(&self, part: &str, item: &str) -> Vec<String> {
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

    /// The relationships the presentation part `presentation` lists slides and masters by and does
    /// not have, each once, with what each is.
    fn unnamed(&self, presentation: &str) -> Vec<(&'static str, String)> {
        let Some(xml) = self.0.get(presentation) else {
            return Vec::new();
        };
        let mut known: HashSet<String> =
            self.rels(presentation).into_iter().map(|r| r.id).collect();
        let mut unnamed = Vec::new();
        for lost in &LISTS {
            for id in relationship_ids(xml, lost.item) {
                if known.insert(id.clone()) {
                    unnamed.push((lost.what, id));
                }
            }
        }
        unnamed
    }

    /// The presentation part.
    fn presentation(&self) -> Option<String> {
        self.target("", "/officeDocument")
            .filter(|part| self.holds(part))
    }
}

/// A list of the presentation part: its element, what it lists, and the relationship and the names
/// of the parts it lists.
struct List {
    item: &'static str,
    what: &'static str,
    kind: &'static str,
    prefix: &'static str,
}

const LISTS: [List; 3] = [
    List {
        item: "sldMasterId",
        what: "slide master",
        kind: SLIDE_MASTER,
        prefix: "ppt/slideMasters/slideMaster",
    },
    List {
        item: "notesMasterId",
        what: "notes master",
        kind: NOTES_MASTER,
        prefix: "ppt/notesMasters/notesMaster",
    },
    List {
        item: "sldId",
        what: "slide",
        kind: SLIDE,
        prefix: "ppt/slides/slide",
    },
];

/// Gives each slide and master the presentation lists by a relationship it does not have a
/// relationship to a part of its own, which is then missing as any other
/// (`slide-no-rel`, `master-no-rel`). Returns what was done.
pub(crate) fn name(raw: &mut Vec<(String, Vec<u8>)>, unnamed: &[(&str, String)]) -> Vec<String> {
    let parts = Parts::new(raw);
    let Some(presentation) = parts.presentation().filter(|_| !unnamed.is_empty()) else {
        return Vec::new();
    };
    let mut rels = parts.rels(&presentation);
    let mut done = Vec::new();
    for list in &LISTS {
        let mut free = (1_u64..)
            .map(|n| format!("{}{n}.xml", list.prefix))
            .filter(|part| !parts.holds(part));
        for (_, id) in unnamed.iter().filter(|(what, _)| *what == list.what) {
            let Some(part) = free.next() else {
                break;
            };
            done.push(format!("the {} {id} named {part}", list.what));
            rels.push(RawRel {
                id: id.clone(),
                kind: list.kind.into(),
                raw: relative(&presentation, &part),
                target: part,
                external: false,
            });
        }
    }
    let (name, bytes) = (rels_name(&presentation), write_rels(&rels));
    match raw.iter_mut().find(|(part, _)| *part == name) {
        Some((_, old)) => *old = bytes,
        None => raw.push((name, bytes)),
    }
    done
}

/// Whether the XML `xml` comes to its end: one that was cut off does not.
fn ends(xml: &[u8]) -> bool {
    // The end tag of the root as a rule closes the part, so that few parts are read for it.
    let text = xml.trim_ascii_end();
    if text.ends_with(b"</p:sld>") {
        return true;
    }
    let mut reader = Reader::from_reader(xml);
    let mut depth = 0_u64;
    let mut root = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(_)) => {
                depth += 1;
                root = true;
            }
            Ok(Event::End(_)) => depth = depth.saturating_sub(1),
            Ok(Event::Empty(_)) => root = true,
            Ok(Event::Eof) => return root && depth == 0,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
}

/// The size of a slide that states none, in EMU.
const WIDE: (i64, i64) = (12_192_000, 6_858_000);

/// The width and height of the slides of a package, in EMU, to the 576th of an inch PowerPoint
/// keeps them in. A master it makes again is fitted to them, as measured in PowerPoint 16.114
/// (`testing/powerpoint-probes/missing-parts`).
pub(crate) fn slide_size(raw: &[(String, Vec<u8>)]) -> (i64, i64) {
    let parts = Parts::new(raw);
    let Some(xml) = parts
        .presentation()
        .and_then(|part| parts.0.get(part.as_str()).copied())
    else {
        return WIDE;
    };
    let mut reader = Reader::from_reader(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == "sldSz" => {
                let side = |name: &str| {
                    let stated = e.attributes().flatten().find(|a| a.key.as_ref() == name)?;
                    let emu: i64 = attribute_value(&stated).ok()?.parse().ok()?;
                    // The least and the greatest side of a slide (`ST_SlideSizeCoordinate`).
                    let emu = emu.clamp(914_400, 51_206_400);
                    Some((emu * 2 + 1587) / 3175 * 3175 / 2)
                };
                return side("cx").zip(side("cy")).unwrap_or(WIDE);
            }
            Ok(Event::Eof) | Err(_) => return WIDE,
            _ => {}
        }
    }
}

/// The relationships the elements `item` of the part `xml` name (`r:id`), in their order.
fn relationship_ids(xml: &[u8], item: &str) -> Vec<String> {
    let mut reader = Reader::from_reader(xml);
    let mut ids = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == item => {
                let id = e
                    .attributes()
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

/// What the presentation of `raw` lists and the package lacks.
pub(crate) fn survey(raw: &[(String, Vec<u8>)]) -> Missing {
    let parts = Parts::new(raw);
    let Some(presentation) = parts.presentation() else {
        return Missing::default();
    };
    let listed = parts.listed(&presentation, "sldMasterId");
    let (held, gone): (Vec<String>, Vec<String>) =
        listed.iter().cloned().partition(|m| parts.holds(m));
    let (dressed, bare): (Vec<String>, Vec<String>) = held
        .into_iter()
        .partition(|m| parts.target(m, "/theme").is_some());
    let laid: HashSet<String> = dressed
        .iter()
        .flat_map(|master| parts.listed(master, "sldLayoutId"))
        .collect();
    let mut missing = Missing {
        masters: gone,
        bare,
        notes_master: parts
            .listed(&presentation, "notesMasterId")
            .into_iter()
            .find(|m| !parts.holds(m)),
        unnamed: parts.unnamed(&presentation),
        ..Missing::default()
    };
    for slide in parts.listed(&presentation, "sldId") {
        if !parts.0.get(slide.as_str()).is_some_and(|xml| ends(xml)) {
            missing.slides.push(slide);
            continue;
        }
        let notes = parts.target(&slide, NOTES);
        if let Some(notes) = notes.filter(|notes| !parts.holds(notes)) {
            missing.notes.push((slide.clone(), notes));
        }
        let layout = parts.target(&slide, "/slideLayout");
        if layout.is_some_and(|l| laid.contains(&l)) {
            continue;
        }
        // Whatever master the slide layout names, the slide goes to the first one of the deck
        // (`master2-gone`, `masters-gone`).
        if let Some(master) = listed.first() {
            missing.strays.push((slide, master.clone()));
        }
    }
    missing
}

/// Takes from each slide of `lost` the relationship to its notes, whose part the package lacks: the
/// slide stays without notes. Returns what was done.
pub(crate) fn notes(raw: &mut [(String, Vec<u8>)], lost: &[(String, String)]) -> Vec<String> {
    let mut done = Vec::new();
    for (slide, notes) in lost {
        let name = rels_name(slide);
        let Some((_, bytes)) = raw.iter_mut().find(|(part, _)| *part == name) else {
            continue;
        };
        let Ok(mut rels) = parse_rels(slide, bytes) else {
            continue;
        };
        rels.retain(|rel| rel.external || !rel.kind.ends_with(NOTES) || rel.target != *notes);
        *bytes = write_rels(&rels);
        done.push(format!("the slide {slide} kept without its notes {notes}"));
    }
    done
}

/// Parts a repair adds, bounded by what a package may hold.
pub(crate) struct Added<'l> {
    parts: Vec<(String, Vec<u8>)>,
    content_types: Vec<(String, String)>,
    produced: Produced<'l>,
}

impl<'l> Added<'l> {
    pub fn new(limits: &'l ReadLimits) -> Added<'l> {
        Added {
            parts: Vec::new(),
            content_types: Vec::new(),
            produced: Produced::new(limits),
        }
    }

    /// Adds the part `name` with its content type and its relationships part.
    pub fn part(
        &mut self,
        name: &str,
        xml: Vec<u8>,
        content_type: &str,
        rels: Option<Vec<u8>>,
    ) -> Result<(), LimitExceeded> {
        self.content_types
            .push((format!("/{name}"), content_type.to_string()));
        self.parts.push((name.to_string(), xml));
        if let Some(rels) = rels {
            self.parts.push((rels_name(name), rels));
        }
        self.produced.check(&self.parts)
    }

    /// Puts the parts into `raw`, each in place of one of its name, and states their content types.
    pub fn put(self, raw: &mut Vec<(String, Vec<u8>)>) {
        let at: HashMap<String, usize> = raw
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.clone(), i))
            .collect();
        for (name, bytes) in self.parts {
            match at.get(&name) {
                Some(i) => raw[*i].1 = bytes,
                None => raw.push((name, bytes)),
            }
        }
        if self.content_types.is_empty() {
            return;
        }
        let gone: BTreeSet<String> = self.content_types.iter().map(|(p, _)| p.clone()).collect();
        if let Some((_, types)) = raw.iter_mut().find(|(name, _)| name == CONTENT_TYPES)
            && let Ok(edited) = edit_content_types(types, &gone, &[], &self.content_types)
        {
            *types = edited;
        }
    }
}

/// Makes each of `masters` again as the default master, with the default theme and no slide
/// layout. Returns what was done.
pub(crate) fn masters(
    raw: &mut Vec<(String, Vec<u8>)>,
    masters: &[String],
    limits: &ReadLimits,
    language: RepairLanguage,
    today: Option<RepairDate>,
) -> Result<Vec<String>, LimitExceeded> {
    let mut taken: BTreeSet<String> = raw.iter().map(|(name, _)| name.clone()).collect();
    let mut added = Added::new(limits);
    let form = MasterForm {
        language,
        today,
        size: slide_size(raw),
        preserve: false,
        run: "run-attributes",
        marked: false,
    };
    let mut done = Vec::new();
    for master in masters {
        let theme = free_part("ppt/theme/theme", &taken);
        added.part(
            master,
            master_xml(&form, &[]).into_bytes(),
            content_type::SLIDE_MASTER,
            Some(single_relationship(master, THEME, &theme)),
        )?;
        added.part(
            &theme,
            language.default_theme().into_bytes(),
            content_type::THEME,
            None,
        )?;
        done.push(format!(
            "the slide master {master} made again with the theme {theme}"
        ));
        taken.insert(theme);
    }
    added.put(raw);
    Ok(done)
}

/// Makes the notes master `master` again as the default one, with the default theme, as PowerPoint
/// 16.114 does (`notes-master-gone`): the notes of the slides stay. Returns what was done.
pub(crate) fn notes_master(
    raw: &mut Vec<(String, Vec<u8>)>,
    master: &str,
    limits: &ReadLimits,
    language: RepairLanguage,
    today: Option<RepairDate>,
) -> Result<Option<String>, LimitExceeded> {
    let parts = Parts::new(raw);
    // The master is laid out for the sizes the presentation states.
    let deck = Deck {
        presentation: parts
            .presentation()
            .and_then(|part| read_part(parts.0.get(part.as_str())?).ok())
            .unwrap_or_default(),
        ..Deck::default()
    };
    let Ok(made) = written_notes_master(&deck, &page_master_words(language, today)) else {
        return Ok(None);
    };
    let taken: BTreeSet<String> = raw.iter().map(|(name, _)| name.clone()).collect();
    let theme = free_part("ppt/theme/theme", &taken);
    let mut added = Added::new(limits);
    added.part(
        master,
        format!(
            "{DECLARATION}{}",
            write_fragment(&made.master, "p:notesMaster")
        )
        .into_bytes(),
        content_type::NOTES_MASTER,
        Some(single_relationship(master, THEME, &theme)),
    )?;
    added.part(
        &theme,
        language.default_theme().into_bytes(),
        content_type::THEME,
        None,
    )?;
    added.put(raw);
    Ok(Some(format!(
        "the notes master {master} made again with the theme {theme}"
    )))
}

/// Puts an empty slide in the place of each of `slides`. Returns what was done; nothing when no
/// master lists a slide layout they could follow.
pub(crate) fn slides(
    raw: &mut Vec<(String, Vec<u8>)>,
    slides: &[String],
    limits: &ReadLimits,
    language: RepairLanguage,
) -> Result<Vec<String>, LimitExceeded> {
    if slides.is_empty() {
        return Ok(Vec::new());
    }
    let parts = Parts::new(raw);
    let Some((layout, xml)) = parts.presentation().and_then(|presentation| {
        let master = parts
            .listed(&presentation, "sldMasterId")
            .into_iter()
            .next()?;
        let layout = parts.listed(&master, "sldLayoutId").into_iter().next()?;
        let xml = empty_slide(
            parts.0.get(layout.as_str())?,
            language,
            limits.xml_part_bytes,
        );
        Some((layout, xml))
    }) else {
        return Ok(Vec::new());
    };
    let mut added = Added::new(limits);
    let mut done = Vec::new();
    for slide in slides {
        added.part(
            slide,
            xml.clone().into_bytes(),
            content_type::SLIDE,
            Some(single_relationship(slide, SLIDE_LAYOUT, &layout)),
        )?;
        done.push(format!(
            "the slide {slide} made again as an empty slide on {layout}"
        ));
    }
    added.put(raw);
    Ok(done)
}

/// A slide with the placeholders of the slide layout `layout` and no text: the title, the text and
/// the content ones, without the date, the footer and the slide number. Writing stops once it has
/// passed `cap` bytes, what a part may hold.
pub(crate) fn empty_slide(layout: &[u8], language: RepairLanguage, cap: u64) -> String {
    let mut shapes = String::new();
    let mut id = 1;
    let mut reader = Reader::from_reader(layout);
    while shapes.len() as u64 <= cap {
        let ph = match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == "ph" => e,
            Ok(Event::Eof) | Err(_) => break,
            _ => continue,
        };
        let value = |name: &str| {
            ph.attributes()
                .flatten()
                .find(|a| a.key.as_ref() == name)
                .and_then(|a| attribute_value(&a).ok().map(|v| v.into_owned()))
        };
        let kind = value("type").unwrap_or_default();
        let upright = value("orient").as_deref() == Some("vert");
        let name = match kind.as_str() {
            "dt" | "ftr" | "sldNum" | "hdr" => continue,
            "title" if upright => "placeholder-vertical-title",
            "title" | "ctrTitle" => "layout-title",
            "subTitle" => "placeholder-subtitle",
            "body" if upright => "placeholder-vertical-text",
            "body" => "placeholder-text",
            "pic" => "placeholder-picture",
            _ => "placeholder-content",
        };
        let stated: String = ["type", "orient", "sz", "idx"]
            .into_iter()
            .filter_map(|name| {
                Some(format!(
                    " {name}=\"{}\"",
                    quick_xml::escape::escape(value(name)?)
                ))
            })
            .collect();
        id += 1;
        shapes.push_str(&format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{} {}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph{stated}/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp>",
            language.text(name),
            id - 1,
        ));
    }
    format!(
        "{DECLARATION}<p:sld {NAMESPACES}><p:cSld><p:spTree>{GROUP}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
}
