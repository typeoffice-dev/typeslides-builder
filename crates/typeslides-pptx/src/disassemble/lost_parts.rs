//! What the parts of a package name and the package lacks, taken out of them as it is read.
//!
//! A reference to a relationship its part lacks, or to a part the package lacks, names nothing in
//! the deck. It is left out where the element stands without it, as a picture does without its
//! image, and takes the element along where the schema requires it ([`cut`]). What else the part
//! holds stays, and the reader lists what went.
//!
//! PowerPoint 16.114 asks to repair such a package, empties the slide of a chart, a sound or a video
//! and does not open one that lacks the file of a font; it opens one that lacks a definition of a
//! SmartArt without a question, taking the definition the data model names from its own
//! (`testing/powerpoint-probes/missing-targets`).

mod cut;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use typecore_package::DrawingRoot;
use typeslides_model::schema::p;
use typeslides_model::timing_shapes::{is_empty, without_media, without_shapes};

use super::numbered_jumps::{LINKS, attribute, unescape};
use super::reading::{AGAIN_BYTES, Reference, file_kind, parse_rels, past_bound, references};
use super::types::PartTypes;
use super::{DisassembleError, RawRel, rels_name};
use crate::assemble::rel;
use crate::check::binding;
use crate::diagram_drawing::{REL as DIAGRAM_DRAWING, reference};
use crate::{Content, Package, ReadFailure, Root};
use cut::{Kept, NAMED, Verdict, cut, shown};

/// What the typed parts of a package are without what the package lacks.
#[derive(Default)]
pub(super) struct Lost {
    /// The parts that name something lost, by name, as they are without it.
    pub(super) parts: BTreeMap<String, Content>,
    /// What went from each of them.
    pub(super) gone: BTreeMap<String, Gone>,
    /// The bytes they hold beyond the package.
    pub(super) again: usize,
}

/// What went from a part.
#[derive(Debug, Default)]
pub(super) struct Gone {
    /// One line for each element, and for each attribute no other line tells.
    pub(super) lines: Vec<String>,
    /// The relationships nothing that stays names, which went with what named them.
    pub(super) ids: HashSet<String>,
}

/// The elements the package writer makes from the deck's structure: a slide, a master or a slide
/// layout that is lost is refused by its name, and a comment is held by its slide.
const STRUCTURE: [&str; 6] = [
    "p:sldId",
    "p:sldMasterId",
    "p:sldLayoutId",
    "p:notesMasterId",
    "p:handoutMasterId",
    "p188:commentRel",
];

/// The relationship each reference to a part the deck reads is to be, by element and attribute.
const READ: [(&str, &str, &str); 8] = [
    ("c:chart", "r:id", rel::CHART),
    ("cx:chart", "r:id", rel::CHART_EX),
    ("p:tags", "r:id", rel::TAGS),
    ("p:sld", "r:id", rel::SLIDE),
    (DIAGRAM, "r:dm", rel::DIAGRAM_DATA),
    (DIAGRAM, "r:lo", rel::DIAGRAM_LAYOUT),
    (DIAGRAM, "r:qs", rel::DIAGRAM_STYLE),
    (DIAGRAM, "r:cs", rel::DIAGRAM_COLORS),
];

/// The element that names the parts of a diagram. It stands without its definitions.
const DIAGRAM: &str = "dgm:relIds";

/// The most characters of a part's name a line shows, and of a type: many elements may name one.
const TARGET: usize = 200;

/// The parts of a package, as far as a reference may lead to one.
struct Held<'p> {
    parts: BTreeMap<&'p str, &'p Content>,
    types: &'p PartTypes<'p>,
    /// Whether a binary part is left in the package.
    deferred: &'p dyn Fn(&str) -> bool,
    /// The parts of the slides the presentation lists.
    slides: HashSet<String>,
}

/// A relationship of a part, and where it leads: found once, however many elements name it.
struct Led<'r> {
    rel: &'r RawRel,
    /// It leads to a part the package lacks.
    is_lacking: bool,
    /// A part of the deck may hold it under its own identifier.
    is_carried: bool,
}

/// The typed parts of `package` that name what it lacks, each as it is without that. `types` are
/// the content types of its parts, and `deferred` answers whether it holds a binary part that is
/// left in it. Refuses a package the parts would hold too much beyond.
pub(super) fn without_lost_parts(
    package: &Package,
    types: &PartTypes<'_>,
    deferred: &dyn Fn(&str) -> bool,
) -> Result<Lost, DisassembleError> {
    let parts = package.parts.iter();
    let mut held = Held {
        parts: parts.map(|p| (p.name.as_str(), &p.content)).collect(),
        types,
        deferred,
        slides: HashSet::new(),
    };
    held.slides = held.listed_slides();
    let mut lost = Lost::default();
    for (name, content) in &held.parts {
        let Content::Typed { prolog, root } = content else {
            continue;
        };
        if let Some((root, gone)) = held.without_lost(name, root, &mut lost.again)? {
            let prolog = prolog.clone();
            let content = Content::Typed { prolog, root };
            lost.parts.insert((*name).to_string(), content);
            lost.gone.insert((*name).to_string(), gone);
        }
    }
    Ok(lost)
}

impl Held<'_> {
    /// The parts of the slides a presentation of the package lists.
    fn listed_slides(&self) -> HashSet<String> {
        let mut slides = HashSet::new();
        for (name, content) in &self.parts {
            let Content::Typed { root, .. } = content else {
                continue;
            };
            let Root::Presentation(presentation) = root else {
                continue;
            };
            let Some(rels) = self.relationships(name) else {
                continue;
            };
            let listed = presentation.sld_id_lst.iter().flat_map(|l| &l.sld_id);
            let ids: HashSet<&str> = listed.filter_map(|s| s.r_id.as_deref()).collect();
            let named = rels.into_iter().filter(|r| ids.contains(r.id.as_str()));
            slides.extend(named.map(|r| r.target));
        }
        slides
    }

    /// The relationships of the part `name`, none for one without any; `None` when they do not
    /// read, which reading the part reports.
    fn relationships(&self, name: &str) -> Option<Vec<RawRel>> {
        match self.parts.get(rels_name(name).as_str()) {
            Some(Content::Xml(bytes)) => parse_rels(name, bytes).ok(),
            _ => Some(Vec::new()),
        }
    }

    /// The part `name`, whose root is `root`, without what the package lacks, and what went;
    /// `None` when it names nothing lost. Counts in `again` the bytes it holds beyond the package.
    fn without_lost(
        &self,
        name: &str,
        root: &Root,
        again: &mut usize,
    ) -> Result<Option<(Root, Gone)>, DisassembleError> {
        let (Some(rels), Some(of)) = (self.relationships(name), binding(root.ct())) else {
            return Ok(None);
        };
        let mut by_id: HashMap<&str, Led<'_>> = HashMap::with_capacity(rels.len());
        for r in &rels {
            by_id.entry(&r.id).or_insert_with(|| self.led(r));
        }
        let xml = root.write();
        let named = references(&xml);
        let judge = |r: &Reference<'_>, required: bool| self.judge(&by_id, r, required);
        if named.iter().all(|r| judge(r, true) == Verdict::Stays) {
            return Ok(None);
        }
        let kept = match cut(&xml, of, &named, &judge, AGAIN_BYTES - *again) {
            Ok(kept) => kept,
            Err(ReadFailure::TooLarge) => return Err(past_bound(name)),
            Err(ReadFailure::Malformed | ReadFailure::TooDeep) => return Ok(None),
        };
        *again += kept.again;
        let read = Root::read(root.qname(), kept.xml.as_bytes()).and_then(Result::ok);
        let Some(mut stays) = read.filter(|_| kept.xml != xml) else {
            return Ok(None);
        };
        settle_timing(&mut stays, &xml, &kept);
        let left = references(&kept.xml);
        let mut ids: HashSet<String> = named.iter().map(|r| unescape(r.value)).collect();
        ids.extend(self.drawings_lost(&by_id, &named, &left));
        // What a reference that went alone leads to is told as a relationship the deck does not
        // hold.
        let alone = kept.alone.iter().map(String::as_str);
        for value in left.iter().map(|r| r.value).chain(alone) {
            ids.remove(&unescape(value));
        }
        let mut lines = kept.lines;
        // A part an element that went led to is named in no line of its own yet.
        let told: HashSet<String> = named
            .iter()
            .filter(|r| matches!(judge(r, true), Verdict::Takes(_)))
            .map(|r| unescape(r.value))
            .collect();
        let told = rels.iter().filter(|r| told.contains(&r.id));
        let told: HashSet<&str> = told.map(|r| r.target.as_str()).collect();
        let leads = |r: &RawRel| Self::is_inside(r) && self.holds(&r.target);
        let with = rels.iter().filter(|r| ids.contains(&r.id) && leads(r));
        let with: BTreeSet<&str> = with.map(|r| r.target.as_str()).collect();
        for target in with.into_iter().filter(|target| !told.contains(target)) {
            lines.push(format!(
                "a relationship to {target}, which only what is left out names"
            ));
        }
        Ok(Some((stays, Gone { lines, ids })))
    }

    /// The relationships of `rels` to the drawings of the diagrams that went: `named` are the
    /// references of the part, and `left` those that stay. A data model names its drawing, so a
    /// drawing none of the diagrams that stay names is of one that went.
    fn drawings_lost(
        &self,
        rels: &HashMap<&str, Led<'_>>,
        named: &[Reference<'_>],
        left: &[Reference<'_>],
    ) -> Vec<String> {
        let models = |of: &[Reference<'_>]| -> HashSet<String> {
            of.iter()
                .filter(|r| (r.element, r.name) == (DIAGRAM, "r:dm"))
                .map(|r| unescape(r.value))
                .collect()
        };
        let stay = models(left);
        if models(named).is_subset(&stay) {
            return Vec::new();
        }
        let part = |id: &String| Some(rels.get(id.as_str())?.rel.target.as_str());
        let models: HashSet<&str> = stay.iter().filter_map(part).collect();
        let drawing = |name: &str| match self.parts.get(name)? {
            Content::Typed {
                root: Root::Drawing(DrawingRoot::DiagramData(data)),
                ..
            } => reference(data),
            _ => None,
        };
        let drawn: HashSet<&str> = models.into_iter().filter_map(drawing).collect();
        let drawings = rels.values().map(|led| led.rel);
        drawings
            .filter(|r| r.kind == DIAGRAM_DRAWING && !drawn.contains(r.id.as_str()))
            .map(|r| r.id.clone())
            .collect()
    }

    /// What becomes of `reference` in a part whose relationships are `rels`; the schema requires it
    /// of its element where `required`.
    fn judge(
        &self,
        rels: &HashMap<&str, Led<'_>>,
        reference: &Reference<'_>,
        required: bool,
    ) -> Verdict {
        let id = unescape(reference.value);
        let element = reference.element;
        if id.is_empty() || STRUCTURE.contains(&element) {
            return Verdict::Stays;
        }
        let led = rels.get(id.as_str());
        if element == DIAGRAM && reference.name != "r:dm" {
            let kind = kind_of(element, reference.name);
            return match led.filter(|led| kind != Some(led.rel.kind.as_str())) {
                Some(led) => Verdict::Takes(of_another_type(led.rel)),
                None => Verdict::Stays,
            };
        }
        let Some(led) = led else {
            // A link that leads nowhere is told as one.
            let is_link = LINKS.iter().any(|link| link[1..].trim_end() == element);
            let id = shown(&id, NAMED);
            let names = || format!("the relationship {id:?}, which the part lacks");
            return match (is_link, required) {
                (true, _) => Verdict::Stays,
                (false, true) => Verdict::Takes(names()),
                (false, false) => Verdict::Goes(Some(names())),
            };
        };
        match required {
            true => self
                .refusal(element, reference.name, led)
                .map_or(Verdict::Stays, Verdict::Takes),
            // The relationship is told as one that leads to no part.
            false if led.is_lacking => Verdict::Goes(None),
            false => Verdict::Stays,
        }
    }

    /// What the relationship `led` names, when the deck can hold nothing for it that `element` can
    /// name by `attribute`.
    fn refusal(&self, element: &str, attribute: &str, led: &Led<'_>) -> Option<String> {
        let rel = led.rel;
        let target = || shown(&rel.target, TARGET);
        let kind = kind_of(element, attribute);
        match kind {
            Some(kind) if rel.kind != kind => return Some(of_another_type(rel)),
            Some(_) if rel.external => {
                return Some(format!("{}, which is outside the package", target()));
            }
            None if !led.is_carried => return Some(of_another_type(rel)),
            _ if led.is_lacking => return Some(format!("{}, which the package lacks", target())),
            _ => {}
        }
        let root = match self.parts.get(rel.target.as_str()) {
            Some(Content::Typed { root, .. }) => Some(root),
            _ => None,
        };
        let reads = match kind {
            Some(rel::CHART) => matches!(root, Some(Root::Drawing(DrawingRoot::Chart(_)))),
            Some(rel::CHART_EX) => {
                matches!(root, Some(Root::Drawing(DrawingRoot::ExtendedChart(_))))
            }
            Some(rel::DIAGRAM_DATA) => {
                matches!(root, Some(Root::Drawing(DrawingRoot::DiagramData(_))))
            }
            Some(rel::TAGS) => matches!(root, Some(Root::UserDefinedTags(_))),
            Some(rel::SLIDE) if !self.slides.contains(&rel.target) => {
                return Some(format!(
                    "{}, which is no slide of the presentation",
                    target()
                ));
            }
            _ => true,
        };
        (!reads).then(|| format!("{}, which cannot be read", target()))
    }

    /// Whether `rel` leads to a part of the package, held or not. A target that starts with `#` is a
    /// place in the part itself.
    fn is_inside(rel: &RawRel) -> bool {
        !rel.external && !rel.raw.starts_with('#')
    }

    /// Where `rel` leads.
    fn led<'r>(&self, rel: &'r RawRel) -> Led<'r> {
        let relates = [rel::HYPERLINK, rel::CHART_USER_SHAPES];
        Led {
            rel,
            is_lacking: Self::is_inside(rel) && !self.holds(&rel.target),
            is_carried: file_kind(self.types, rel).is_some()
                || relates.contains(&rel.kind.as_str()),
        }
    }

    /// Whether the package holds the part `name`.
    fn holds(&self, name: &str) -> bool {
        self.parts.contains_key(name) || (self.deferred)(name)
    }
}

/// The relationship the reference `attribute` of `element` is to be, for one to a part the deck
/// reads.
fn kind_of(element: &str, attribute: &str) -> Option<&'static str> {
    let mut rows = READ.iter();
    rows.find(|(e, a, _)| (*e, *a) == (element, attribute))
        .map(|(_, _, kind)| *kind)
}

/// What `rel` names, for an element that needs a relationship of another type.
fn of_another_type(rel: &RawRel) -> String {
    let (target, kind) = (shown(&rel.target, TARGET), shown(&rel.kind, TARGET));
    format!("{target} by a relationship of type {kind}")
}

/// Takes out of the timing of `root` what plays on the shapes that went from `xml`, and the sounds
/// and videos of those that stay without.
fn settle_timing(root: &mut Root, xml: &str, kept: &Kept) {
    let timing: &mut Option<Box<p::SlideTiming>> = match root {
        Root::Slide(slide) => &mut slide.timing,
        Root::SlideLayout(layout) => &mut layout.timing,
        Root::SlideMaster(master) => &mut master.timing,
        _ => return,
    };
    let Some(plays) = timing.as_deref_mut() else {
        return;
    };
    let (were, stay) = (shapes(xml), shapes(&kept.xml));
    let gone: BTreeSet<&str> = were.difference(&stay).map(String::as_str).collect();
    let silent: BTreeSet<&str> = kept.silent.iter().map(String::as_str).collect();
    let fewer = without_shapes(plays, &gone) | without_media(plays, &silent);
    if fewer && is_empty(plays) {
        *timing = None;
    }
}

/// The numbers of the shapes of `xml`.
fn shapes(xml: &str) -> BTreeSet<String> {
    let tags = xml.split('<').filter_map(|tag| tag.split('>').next());
    tags.filter(|tag| {
        let name = tag.split(char::is_whitespace).next();
        name.is_some_and(|name| name.ends_with(":cNvPr"))
    })
    .filter_map(|tag| attribute(tag, "id"))
    .collect()
}
