//! The newer copies of shapes ([MS-ODRAW] 2.3.4.41 `metroBlob`): beside a shape of the older
//! format PowerPoint 2007 and later put a package that holds the same shape as a presentation
//! part writes it, for what the older format has no property for.
//!
//! PowerPoint 16.114 reads both (`testing/powerpoint-probes/binary-ppt`): the place, the text and
//! what a click does come from the older shape, how the shape looks from the copy. A table or a
//! diagram the older format cannot state is a picture there, and the copy's graphic frame stands
//! in the picture's place.

pub(crate) mod pages;
pub(crate) mod styles;
mod whole;
pub(crate) mod words;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use sha1::{Digest, Sha1};
use typecore_model::schema::a;
use typecore_ooxml::write_fragment;
use typecore_package::limits::{
    Inflated, Limit, LimitExceeded, ReadLimits, UnzipError, unzip_after,
};
use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::held::Held;
use super::xml::{REL_HYPERLINK, REL_IMAGE, Rels};
use crate::assemble::content_type;
use crate::diagram_drawing;
use crate::disassemble::{RawRel, parse_rels, rels_name};
use crate::merge::rename_ids;
use words::Words;

/// The most entries of one copy's package: PowerPoint writes a dozen.
const ENTRIES: u64 = 256;

/// The most relationships one part of a copy states: a shape names a picture or a diagram's parts.
const RELATIONSHIPS: u64 = 256;

/// How far the parts of a copy are followed: a diagram's drawing names its pictures.
const DEPTH: usize = 2;

/// What a copy is called where a limit names what passed it.
const NAME: &str = "PowerPoint Document";

/// The types of the relationships what a copy holds may have in the package, a strict file's
/// among them by the name they end with.
const KINDS: [&str; 7] = [
    REL_IMAGE,
    REL_HYPERLINK,
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramLayout",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramQuickStyle",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramColors",
    diagram_drawing::REL,
];

/// What the types of the relationships of a strict file begin with.
const STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships/";

/// What a copy has to be told of the older shape beside it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Older<'a> {
    /// The place, as its `a:xfrm`.
    pub place: &'a str,
    /// Whether the older format holds a picture of the shape.
    pub pictured: bool,
    /// What a field for the number of the slide shows on this page.
    pub number: &'a str,
}

/// How a shape of the older format looks by its newer copy.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Copy {
    /// The shape's `p:spPr` with the place it was given, the fill of a picture, and how the text
    /// looks.
    Look {
        properties: String,
        picture: Option<String>,
        words: Option<Words>,
    },
    /// A shape with its text, which the older format holds as a picture.
    Shape { properties: String, text: String },
    /// A table or a diagram, which the older format holds as a picture: the frame's `a:graphic`.
    Frame(String),
    /// Check sums of the older description alone: the older format holds the shape whole.
    Sums,
}

/// Gives the slide number fields of `text` the number `shown`: a copy holds blanks for letters.
fn number_fields(text: &mut a::TextBody, shown: &str) {
    for piece in text
        .p
        .iter_mut()
        .flat_map(|paragraph| &mut paragraph.choice)
    {
        if let a::TextParagraphChoiceChoice::Fld(field) = piece
            && field.type_.as_deref() == Some("slidenum")
        {
            field.t = Some(shown.to_string());
        }
    }
}

/// What the copies add to the package.
#[derive(Debug, Default)]
pub(crate) struct Added {
    pub parts: Vec<(String, Vec<u8>)>,
    /// The parts that state a content type of their own, with it.
    pub content_types: Vec<(String, String)>,
    /// The part each content went to, by its digest.
    known: HashMap<[u8; 20], String>,
}

/// The newer copies of a presentation. What they unpack to draws on what the conversion holds, and
/// what is read of them as XML runs on over all of them against the limit of a package.
#[derive(Debug, Default)]
pub(crate) struct Copies {
    held: Rc<Held>,
    unpacked: Cell<Inflated>,
    added: RefCell<Added>,
    exceeded: RefCell<Option<LimitExceeded>>,
}

/// One copy's package.
struct Opened<'a> {
    copies: &'a Copies,
    parts: BTreeMap<String, Vec<u8>>,
    /// The part of the presentation's package each part went to, by its name and what it is there.
    taken: RefCell<BTreeMap<(String, &'static str), String>>,
}

/// The relationships `xml` names, by the attributes of the relationships' namespace.
fn named(xml: &str) -> BTreeSet<&str> {
    xml.split(" r:")
        .skip(1)
        .filter_map(|rest| {
            let (attribute, rest) = rest.split_once("=\"")?;
            let (id, _) = rest.split_once('"')?;
            let whole = attribute.bytes().all(|b| b.is_ascii_alphabetic());
            (whole && !id.is_empty()).then_some(id)
        })
        .collect()
}

impl Opened<'_> {
    /// The relationships of `part`.
    fn rels(&self, part: &str) -> Vec<RawRel> {
        self.parts
            .get(&rels_name(part))
            .and_then(|bytes| parse_rels(part, bytes).ok())
            .unwrap_or_default()
    }

    /// The part `part`, to be read as XML whatever it is called.
    fn xml(&self, part: String) -> Option<(String, &[u8])> {
        let bytes = self.parts.get(&part)?;
        self.copies.read_as_xml(&part, bytes)?;
        Some((part, bytes))
    }

    /// The part the package leads to by a relationship of `kind`.
    fn main(&self, kind: &str) -> Option<(String, &[u8])> {
        let part = self
            .rels("")
            .into_iter()
            .find(|r| !r.external && r.kind.ends_with(kind))?
            .target;
        self.xml(part)
    }

    /// The theme of a theme's package, which its theme manager names.
    fn theme(&self) -> Option<(String, &[u8])> {
        let (manager, _) = self.main("/officeDocument")?;
        let part = self
            .rels(&manager)
            .into_iter()
            .find(|r| !r.external && r.kind.ends_with("/theme"))?
            .target;
        self.xml(part)
    }
}

/// The type in the package of a relationship a copy states as `kind`; none for one that nothing a
/// copy holds has.
fn linked_kind(kind: &str) -> Option<&'static str> {
    KINDS.into_iter().find(|known| {
        *known == kind
            || kind
                .strip_prefix(STRICT)
                .is_some_and(|name| known.rsplit('/').next() == Some(name))
    })
}

/// The name and the content type a diagram's part takes, by its relationship.
fn diagram_part(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind.rsplit('/').next()? {
        "diagramData" => ("data", content_type::DIAGRAM_DATA),
        "diagramLayout" => ("layout", content_type::DIAGRAM_LAYOUT),
        "diagramQuickStyle" => ("quickStyle", content_type::DIAGRAM_STYLE),
        "diagramColors" => ("colors", content_type::DIAGRAM_COLORS),
        "diagramDrawing" => ("drawing", diagram_drawing::CONTENT_TYPE),
        _ => return None,
    })
}

/// The extension a picture part `name` has, when it is one a package's pictures have.
fn picture_extension(name: &str) -> Option<&'static str> {
    let (_, extension) = name.rsplit_once('.')?;
    [
        "png", "jpeg", "jpg", "gif", "bmp", "tiff", "tif", "emf", "wmf", "svg", "wdp",
    ]
    .into_iter()
    .find(|known| extension.eq_ignore_ascii_case(known))
}

impl Copies {
    pub fn new(held: Rc<Held>) -> Copies {
        Copies {
            held,
            ..Copies::default()
        }
    }

    /// The `p:bg` of a page whose background has the copy `data`.
    pub fn background(&self, data: &[u8], rels: &mut Rels) -> Option<String> {
        let opened = self.open(data)?;
        let (part, xml) = opened.main("/shapeXml")?;
        let background: p::Background = read_part(xml).ok()?;
        background.choice.as_ref()?;
        self.linked(&opened, &part, write_fragment(&background, "p:bg"), rels)
    }

    /// How the shape whose copy is `data` looks where the older one stands, with the parts it names
    /// added to the package. None when the copy holds no shape a page can hold; the older shape
    /// stands then.
    pub fn shape(&self, data: &[u8], older: &Older<'_>, rels: &mut Rels) -> Option<Copy> {
        let Older {
            place, pictured, ..
        } = *older;
        let opened = self.open(data)?;
        if let Some((part, xml)) = opened.main("/graphicFrameDoc") {
            if !pictured {
                return None;
            }
            let frame: p::GraphicalObjectFrame = read_part(xml).ok()?;
            let graphic = write_fragment(&*frame.graphic?, "a:graphic");
            return self.linked(&opened, &part, graphic, rels).map(Copy::Frame);
        }
        if let Some((part, xml)) = opened.main("/pictureXml") {
            let picture: p::Picture = read_part(xml).ok()?;
            let fill = write_fragment(&*picture.blip_fill?, "p:blipFill");
            let properties = placed(*picture.sp_pr?, place);
            return Some(Copy::Look {
                properties: self.linked(&opened, &part, properties, rels)?,
                picture: Some(self.linked(&opened, &part, fill, rels)?),
                words: None,
            });
        }
        if let Some((part, xml)) = opened.main("/connectorXml") {
            let connector: p::Connector = read_part(xml).ok()?;
            let properties = placed(*connector.sp_pr?, place);
            return Some(Copy::Look {
                properties: self.linked(&opened, &part, properties, rels)?,
                picture: None,
                words: None,
            });
        }
        let Some((part, xml)) = opened.main("/shapeXml") else {
            let named = opened.rels("");
            let sums = !named.is_empty() && named.iter().all(|r| r.kind.ends_with("/downRev"));
            return sums.then_some(Copy::Sums);
        };
        let shape: p::Shape = read_part(xml).ok()?;
        let properties = self.linked(&opened, &part, placed(*shape.sp_pr?, place), rels)?;
        if !pictured {
            let mut linked = |xml: String| {
                if named(&xml).is_empty() {
                    return Some(xml);
                }
                self.linked(&opened, &part, xml, rels)
            };
            let words = (shape.tx_body.as_deref()).and_then(|text| Words::of(text, &mut linked));
            return Some(Copy::Look {
                properties,
                picture: None,
                words,
            });
        }
        let text = shape
            .tx_body
            .map(|mut text| {
                number_fields(&mut text, older.number);
                write_fragment(&*text, "p:txBody")
            })
            .unwrap_or_default();
        Some(Copy::Shape {
            properties,
            text: self.linked(&opened, &part, text, rels)?,
        })
    }

    /// What the copies added.
    pub fn take(self) -> Result<Added, LimitExceeded> {
        match self.exceeded.into_inner() {
            Some(limit) => Err(limit),
            None => Ok(self.added.into_inner()),
        }
    }

    /// What `outcome` holds; none once a limit was passed, which the first one refused states.
    fn within<T>(&self, outcome: Result<T, LimitExceeded>) -> Option<T> {
        outcome
            .map_err(|limit| {
                self.exceeded.borrow_mut().get_or_insert(limit);
            })
            .ok()
    }

    /// Counts `bytes`, the part `name`, as one that is about to be read as XML; none past what may
    /// be.
    fn read_as_xml(&self, name: &str, bytes: &[u8]) -> Option<()> {
        let mut unpacked = self.unpacked.get();
        let counted = unpacked.read_as_xml(name, bytes, self.held.limits());
        self.unpacked.set(unpacked);
        self.within(counted)
    }

    /// The package `data`; none when it is not one, or once a limit was passed. What it inflates to
    /// counts, one that cannot be read included.
    fn open(&self, data: &[u8]) -> Option<Opened<'_>> {
        if self.exceeded.borrow().is_some() {
            return None;
        }
        let mut unpacked = self.unpacked.get();
        let before = unpacked.bytes();
        let limits = ReadLimits {
            total_bytes: before.saturating_add(self.held.left()),
            entries: self.held.limits().entries.min(ENTRIES),
            relationships: self.held.limits().relationships.min(RELATIONSHIPS),
            ..*self.held.limits()
        };
        let read = unzip_after(data, &limits, &mut unpacked);
        self.unpacked.set(unpacked);
        self.within(self.held.take(NAME, unpacked.bytes() - before))?;
        match read {
            Ok(parts) => Some(Opened {
                copies: self,
                parts: parts.into_iter().collect(),
                taken: RefCell::default(),
            }),
            // More relationships than a part of a copy states: no copy PowerPoint made.
            Err(UnzipError::Limit(limit)) if limit.limit == Limit::Relationships => None,
            Err(UnzipError::Limit(limit)) => {
                let bound = match limit.limit {
                    Limit::TotalBytes => self.held.limits().loaded_bytes,
                    _ => limit.bound,
                };
                self.within(Err(LimitExceeded { bound, ..limit }))
            }
            Err(UnzipError::Zip(_) | UnzipError::Io(_)) => None,
        }
    }

    /// `xml` of the part `part` with the relationships it names made those of `rels`, and their
    /// parts taken into the package. None when it names one that is absent or of a kind no shape
    /// has.
    fn linked(
        &self,
        opened: &Opened<'_>,
        part: &str,
        xml: String,
        rels: &mut Rels,
    ) -> Option<String> {
        let mut renames: Vec<(String, String)> = Vec::new();
        let mut data = None;
        let mut named = named(&xml);
        let diagram = xml.contains("/drawingml/2006/diagram");
        for rel in opened.rels(part) {
            // The drawing of a diagram is named by its data alone.
            let drawing = diagram && rel.kind.ends_with("/diagramDrawing");
            if !named.remove(rel.id.as_str()) && !drawing {
                continue;
            }
            // The data name the drawing by its relationship, so they are taken after it.
            if rel.kind.ends_with("/diagramData") {
                data = Some(rel);
                continue;
            }
            renames.push((
                rel.id.clone(),
                self.added_rel(opened, &rel, &[], rels, DEPTH)?,
            ));
        }
        // One left over would lead to whatever the page has under the same identifier.
        if !named.is_empty() {
            return None;
        }
        if let Some(rel) = data {
            let id = self.added_rel(opened, &rel, &renames, rels, DEPTH)?;
            renames.push((rel.id, id));
        }
        String::from_utf8(rename_ids(xml.as_bytes(), &renames)).ok()
    }

    /// The identifier in `rels` of what `rel` leads to.
    fn added_rel(
        &self,
        opened: &Opened<'_>,
        rel: &RawRel,
        renames: &[(String, String)],
        rels: &mut Rels,
        depth: usize,
    ) -> Option<String> {
        let kind = linked_kind(&rel.kind)?;
        if rel.external {
            return matches!(kind, REL_HYPERLINK | REL_IMAGE)
                .then(|| rels.add(kind, &rel.target, true));
        }
        // A part is taken once, however many relationships lead to it.
        let named = (rel.target.clone(), kind);
        let taken = opened.taken.borrow().get(&named).cloned();
        let part = match taken.filter(|_| renames.is_empty()) {
            Some(part) => part,
            None => {
                let part = self.added_part(opened, &rel.target, kind, renames, depth)?;
                opened.taken.borrow_mut().insert(named, part.clone());
                part
            }
        };
        let target = format!("../{}", part.strip_prefix("ppt/")?);
        Some(rels.add(kind, &target, false))
    }

    /// The part of the package that holds the part `target` of a copy, which a relationship of
    /// `kind` leads to, with the parts that one names.
    fn added_part(
        &self,
        opened: &Opened<'_>,
        target: &str,
        kind: &str,
        renames: &[(String, String)],
        depth: usize,
    ) -> Option<String> {
        let bytes = opened.parts.get(target)?;
        if kind == REL_IMAGE {
            let extension = picture_extension(target)?;
            let digest: [u8; 20] = Sha1::digest(bytes).into();
            if let Some(part) = self.added.borrow().known.get(&digest) {
                return Some(part.clone());
            }
            let part = self.push(|n| format!("ppt/media/copy{n}.{extension}"), bytes.clone())?;
            self.added.borrow_mut().known.insert(digest, part.clone());
            return Some(part);
        }
        let (name, content_type) = diagram_part(kind)?;
        let mut own = Rels::default();
        let mut inner = Vec::new();
        for r in opened.rels(target) {
            let id = self.added_rel(opened, &r, &[], &mut own, depth.checked_sub(1)?)?;
            inner.push((r.id, id));
        }
        inner.extend_from_slice(renames);
        let part = self.push(
            |n| format!("ppt/diagrams/{name}{n}.xml"),
            rename_ids(bytes, &inner),
        )?;
        if !own.entries.is_empty() {
            let rels = rels_name(&part);
            self.push(|_| rels.clone(), own.xml().into_bytes())?;
        }
        self.added
            .borrow_mut()
            .content_types
            .push((part.clone(), content_type.to_string()));
        Some(part)
    }

    /// Adds a part with the content `bytes`, named by its number among the added parts.
    fn push(&self, name: impl Fn(usize) -> String, bytes: Vec<u8>) -> Option<String> {
        let mut added = self.added.borrow_mut();
        let name = name(added.parts.len() + 1);
        self.within(self.held.take(&name, bytes.len() as u64))?;
        let entries = self.held.limits().entries;
        if added.parts.len() as u64 >= entries {
            return self.within(Err(LimitExceeded {
                limit: Limit::Entries,
                part: Some(name),
                bound: entries,
            }));
        }
        added.parts.push((name.clone(), bytes));
        Some(name)
    }
}

/// The shape properties `properties` at `place`, the `a:xfrm` of the older shape.
fn placed(mut properties: a::ShapeProperties, place: &str) -> String {
    properties.xfrm = None;
    let xml = write_fragment(&properties, "p:spPr");
    match xml.find('>') {
        Some(at) if xml[..at].ends_with('/') => {
            format!("{}>{place}</p:spPr>", &xml[..at - 1])
        }
        Some(at) => format!("{}{place}{}", &xml[..=at], &xml[at + 1..]),
        None => xml,
    }
}

#[cfg(test)]
mod tests;
