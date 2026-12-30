//! What a copy writes for PowerPoint: the chosen elements as the drawing package it takes from
//! another program.
//!
//! PowerPoint 16.114 pastes a drawing package ([`DRAWING`], a table alone as [`TABLE`]) another
//! program wrote as its own elements, and pastes nothing of a slides package it did not write
//! itself (`testing/powerpoint-probes/clipboard`). The elements are written as PowerPoint writes
//! those it copies: apart from their slide (`Scope::apart`), in the slide's coordinates, inside a
//! canvas as large as they are, beside the parts they name and the slide's colors and fonts.
//!
//! A video or a sound is written as its poster picture and an embedded object as the picture it
//! shows, since a drawing holds neither; a jump to a slide names it by its number.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;
use std::mem;

use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::value::Emu;
use typecore_ooxml::{ReadError, write_fragment};
use typecore_package::limits::ReadLimits;
use typecore_package::package_parts;
use typeslides_model::canvas;
use typeslides_model::deck::{Deck, Layout, Master, SLIDE_RELATIONSHIP, Slide};
use typeslides_model::graphic_data;
use typeslides_model::resolve::{Scope, Taken};
use typeslides_model::schema::p;

use super::{
    ClipError, DECLARATION, DRAWING, DRAWING_REL, Entries, LOCKED_CANVAS, TABLE, escape, placed,
    relationships, rels_of, zip_entries,
};
use crate::assemble::{AssembleError, assemble_with, content_type, rel};
use crate::disassemble::{RawRel, numbered_jumps, rels_name};

/// The page elements are copied from: a slide, a layout, a master or a notes page.
#[derive(Debug, Clone)]
pub struct ClipPage<'a> {
    /// What the page inherits, in the deck it stands in.
    pub scope: Scope<'a>,
    /// The page's shape tree.
    pub tree: &'a p::GroupShape,
    /// The relationships the tree names.
    pub rels: &'a [Relationship],
}

/// A package a copy writes, with the pasteboard type it goes under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenClip {
    /// [`DRAWING`] or [`TABLE`].
    pub format: &'static str,
    pub package: Vec<u8>,
}

/// Why elements cannot be written as a clip.
#[derive(Debug)]
pub enum WriteClipError {
    /// No element stands at this place of the page's shape tree.
    NoElement(Vec<usize>),
    /// A value taken from the layout or the master does not read back.
    Taken(ReadError),
    /// The parts the elements name cannot be assembled.
    Parts(AssembleError),
    /// The package cannot be written.
    Package(ClipError),
}

impl fmt::Display for WriteClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteClipError::NoElement(path) => write!(f, "no element stands at {path:?}"),
            WriteClipError::Taken(e) => write!(f, "a value of the layout or master: {e}"),
            WriteClipError::Parts(e) => write!(f, "{e}"),
            WriteClipError::Package(e) => write!(f, "{e}"),
        }
    }
}

impl Error for WriteClipError {}

/// The drawing part of a package written here.
const DRAWING_PART: &str = "clipboard/drawings/drawing1.xml";
/// The theme part of a package written here.
const THEME_PART: &str = "clipboard/theme/theme1.xml";
/// The content type of a drawing part.
const DRAWING_TYPE: &str = "application/vnd.openxmlformats-officedocument.drawing+xml";
/// The slide the assembler gives the parts of the chosen elements.
const ASSEMBLED: &str = "ppt/slides/slide1.xml";

/// Writes the elements at `chosen` (each its place in the shape tree of `page`, group by group)
/// as the package a copy puts on the pasteboard for PowerPoint. A table alone is written as a
/// table, everything else as a drawing.
///
/// What is assembled is the elements and the parts they name, so the cost follows the elements,
/// not the deck.
///
/// # Errors
///
/// [`WriteClipError`] when an element is not there, or a part does not assemble.
pub fn write_clip(
    page: &ClipPage<'_>,
    chosen: &[Vec<usize>],
    limits: &ReadLimits,
) -> Result<WrittenClip, WriteClipError> {
    let deck = page.scope.deck();
    let mut taken = Taken::beside(page.rels);
    let mut elements = Vec::with_capacity(chosen.len());
    for path in chosen {
        elements.push(page.element(path, &mut taken)?);
    }
    elements.iter_mut().for_each(shown_as_pictures);
    let (format, graphic) = drawing(elements);
    let formats = page
        .theme_formats(&mut taken)
        .map_err(WriteClipError::Taken)?;
    let theme = page.theme(formats.as_ref());

    // The relationships named, each jump to a slide by the slide's number.
    let xml = write_fragment(&graphic, "a:graphic");
    let mut rels: Vec<Relationship> = page.rels.to_vec();
    rels.append(&mut taken.rels);
    let numbers: BTreeMap<&str, usize> = rels
        .iter()
        .filter(|rel| rel.kind == SLIDE_RELATIONSHIP)
        .filter_map(|rel| match &rel.target {
            RelTarget::Product(ProductTarget::Unit(key)) => {
                let at = deck.slides.iter().position(|slide| slide.key == *key)?;
                Some((rel.id.as_str(), at + 1))
            }
            _ => None,
        })
        .collect();
    let xml = numbered_jumps::numbered(&xml, |id| numbers.get(id).copied());
    let of_theme = named(&theme);
    let mut names = named(&xml);
    names.extend(of_theme.iter().cloned());
    rels.retain(|rel| names.contains(&rel.id));

    let mut parts = assembled(deck, rels, limits)?;
    let own = mem::take(&mut parts.rels);
    let mut out = parts.entries;
    let relate = |rels: &[&RawRel], theme: bool| {
        let mut all: Vec<(&str, &str, String, bool)> = rels
            .iter()
            .map(|rel| {
                let target = match rel.external {
                    true => rel.target.clone(),
                    false => format!("/{}", moved(&rel.target)),
                };
                (rel.id.as_str(), rel.kind.as_str(), target, rel.external)
            })
            .collect();
        let id = super::unused_id(&own);
        if theme {
            all.push((&id, rel::THEME, "../theme/theme1.xml".to_owned(), false));
        }
        let all: Vec<(&str, &str, &str, bool)> = all
            .iter()
            .map(|(id, kind, target, external)| (*id, *kind, target.as_str(), *external))
            .collect();
        relationships(&all)
    };
    let (theme_rels, drawing_rels): (Vec<&RawRel>, Vec<&RawRel>) =
        own.iter().partition(|rel| of_theme.contains(&rel.id));
    out.insert(rels_name(DRAWING_PART), relate(&drawing_rels, true));
    if !theme_rels.is_empty() {
        out.insert(rels_name(THEME_PART), relate(&theme_rels, false));
    }
    out.insert(
        DRAWING_PART.to_owned(),
        format!("{DECLARATION}{xml}").into_bytes(),
    );
    out.insert(
        THEME_PART.to_owned(),
        format!("{DECLARATION}{theme}").into_bytes(),
    );
    out.insert(
        "_rels/.rels".to_owned(),
        relationships(&[("rId1", DRAWING_REL, DRAWING_PART, false)]),
    );
    parts.overrides.extend([
        (DRAWING_PART.to_owned(), DRAWING_TYPE.to_owned()),
        (THEME_PART.to_owned(), content_type::THEME.to_owned()),
    ]);
    out.insert(
        "[Content_Types].xml".to_owned(),
        types(&parts.defaults, &parts.overrides),
    );
    Ok(WrittenClip {
        format,
        package: zip_entries(&out).map_err(WriteClipError::Package)?,
    })
}

impl ClipPage<'_> {
    /// The element at `path`, apart from the page and out of the groups that hold it.
    fn element(
        &self,
        path: &[usize],
        taken: &mut Taken,
    ) -> Result<p::GroupShapeChoiceChoice, WriteClipError> {
        let missing = || WriteClipError::NoElement(path.to_vec());
        let (last, holders) = path.split_last().ok_or_else(missing)?;
        let mut within = self.tree;
        let mut groups = Vec::with_capacity(holders.len());
        for at in holders {
            let Some(p::GroupShapeChoiceChoice::GrpSp(group)) = within.choice.get(*at) else {
                return Err(missing());
            };
            within = group;
            groups.push(within);
        }
        let element = within.choice.get(*last).ok_or_else(missing)?;
        let mut element = self
            .scope
            .apart(element, taken)
            .map_err(WriteClipError::Taken)?;
        for group in groups.iter().rev() {
            filled_by(&mut element, group);
            placed::out_of(&mut element, group);
        }
        Ok(element)
    }

    /// The format scheme the page takes, the pictures of its fills among `taken`.
    fn theme_formats(&self, taken: &mut Taken) -> Result<Option<a::StyleMatrix>, ReadError> {
        self.scope
            .format_scheme()
            .map(|formats| self.scope.taking_theme(formats, "a:fmtScheme", taken))
            .transpose()
    }

    /// The colors, fonts and formats the page takes, as the clip's theme.
    fn theme(&self, formats: Option<&a::StyleMatrix>) -> String {
        let sheet = a::ClipboardStyleSheet {
            theme_elements: Some(Box::new(a::BaseStyles {
                clr_scheme: self.scope.color_scheme().cloned().map(Box::new),
                font_scheme: self.scope.font_scheme().cloned().map(Box::new),
                fmt_scheme: formats.cloned().map(Box::new),
                ..a::BaseStyles::default()
            })),
            clr_map: self
                .scope
                .color_map()
                .map(|map| Box::new(map.value.clone())),
            ..a::ClipboardStyleSheet::default()
        };
        write_fragment(&sheet, "a:clipboardTheme")
    }
}

/// Gives a shape filled as its group is (`a:grpFill`) the fill of `group`, which it is copied out
/// of. A group that is filled as its own group is passes the word on to that one.
fn filled_by(element: &mut p::GroupShapeChoiceChoice, group: &p::GroupShape) {
    let p::GroupShapeChoiceChoice::Sp(shape) = element else {
        return;
    };
    let Some(props) = shape.sp_pr.as_deref_mut() else {
        return;
    };
    if !matches!(
        props.choice_2,
        Some(a::ShapePropertiesChoice2Choice::GrpFill(_))
    ) {
        return;
    }
    type From = a::GroupShapePropertiesChoiceChoice;
    type To = a::ShapePropertiesChoice2Choice;
    let fill = group
        .grp_sp_pr
        .as_deref()
        .and_then(|props| props.choice.clone());
    props.choice_2 = Some(match fill {
        Some(From::NoFill(fill)) => To::NoFill(fill),
        Some(From::SolidFill(fill)) => To::SolidFill(fill),
        Some(From::GradFill(fill)) => To::GradFill(fill),
        Some(From::BlipFill(fill)) => To::BlipFill(fill),
        Some(From::PattFill(fill)) => To::PattFill(fill),
        Some(From::GrpFill(fill)) => To::GrpFill(fill),
        None => To::NoFill(Box::default()),
    });
}

/// Puts the picture an embedded object shows in place of its frame, among the members of a group
/// too: a drawing holds no embedded object.
fn shown_as_pictures(element: &mut p::GroupShapeChoiceChoice) {
    match element {
        p::GroupShapeChoiceChoice::GrpSp(group) => {
            group.choice.iter_mut().for_each(shown_as_pictures);
        }
        p::GroupShapeChoiceChoice::GraphicFrame(frame) => {
            if let Some(picture) = object_picture(frame) {
                *element = p::GroupShapeChoiceChoice::Pic(Box::new(picture));
            }
        }
        _ => {}
    }
}

/// The picture the embedded object of `frame` shows, in the frame's place.
fn object_picture(frame: &p::GraphicalObjectFrame) -> Option<p::Picture> {
    let data = frame.graphic.as_deref()?.graphic_data.as_deref()?;
    let object = data.content.iter().find_map(|content| match content {
        a::GraphicalObjectDataContentChoice::OleObj(object) => object.get::<p::OleObject>(),
        _ => None,
    })?;
    let mut picture = p::Picture::clone(object.pic.as_deref()?);
    let nv = frame.nv_graphic_frame_pr.as_deref();
    picture.nv_pic_pr.get_or_insert_default().c_nv_pr = nv.and_then(|nv| nv.c_nv_pr.clone());
    picture.sp_pr.get_or_insert_default().xfrm = frame.xfrm.clone();
    Some(picture)
}

/// The drawing of `elements`, with the pasteboard type it goes under.
fn drawing(mut elements: Vec<p::GroupShapeChoiceChoice>) -> (&'static str, a::GraphicalObject) {
    if let [p::GroupShapeChoiceChoice::GraphicFrame(frame)] = elements.as_slice()
        && let Some(graphic) = frame.graphic.as_deref()
        && graphic
            .graphic_data
            .as_deref()
            .is_some_and(|data| data.uri.as_deref() == Some(graphic_data::TABLE))
    {
        return (TABLE, graphic.clone());
    }
    let (off, ext) = placed::around(&mut elements).unzip();
    let canvas = a::GvmlGroupShape {
        nv_grp_sp_pr: Some(Box::new(a::GvmlGroupShapeNonVisual {
            c_nv_pr: Some(Box::new(a::NonVisualDrawingProps {
                id: Some(0),
                name: Some(String::new()),
                ..a::NonVisualDrawingProps::default()
            })),
            c_nv_grp_sp_pr: Some(Box::default()),
            ..a::GvmlGroupShapeNonVisual::default()
        })),
        grp_sp_pr: Some(Box::new(a::GroupShapeProperties {
            xfrm: Some(Box::new(a::GroupTransform2D {
                off: Some(Box::new(a::Point2D {
                    x: Some(Emu(0)),
                    y: Some(Emu(0)),
                    ..a::Point2D::default()
                })),
                ext: ext.clone().map(Box::new),
                ch_off: off.map(Box::new),
                ch_ext: ext.map(Box::new),
                ..a::GroupTransform2D::default()
            })),
            ..a::GroupShapeProperties::default()
        })),
        choice: canvas::mirrored(elements),
        ..a::GvmlGroupShape::default()
    };
    let graphic = a::GraphicalObject {
        graphic_data: Some(Box::new(a::GraphicalObjectData {
            uri: Some(LOCKED_CANVAS.to_owned()),
            content: vec![a::GraphicalObjectDataContentChoice::LockedCanvas(Box::new(
                canvas,
            ))],
            ..a::GraphicalObjectData::default()
        })),
        ..a::GraphicalObject::default()
    };
    (DRAWING, graphic)
}

/// The relationship ids `xml` names.
fn named(xml: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = xml;
    while let Some(at) = rest.find(" r:") {
        rest = &rest[at + 3..];
        let Some((_, value)) = rest.split_once("=\"") else {
            break;
        };
        let Some((id, after)) = value.split_once('"') else {
            break;
        };
        if !id.is_empty() {
            out.insert(id.to_owned());
        }
        rest = after;
    }
    out
}

/// The parts the chosen elements name, moved into the clip's folder.
struct Assembled {
    entries: Entries,
    /// The relationships of the elements, their targets the parts as assembled.
    rels: Vec<RawRel>,
    /// The content type of each extension and of each part, by its name in the clip.
    defaults: BTreeMap<String, String>,
    overrides: BTreeMap<String, String>,
}

/// Assembles the parts `rels` name, and those they name, with the assembler of a whole deck: a
/// deck of one empty slide that relates them. The charts, diagrams and files of `deck` they do
/// not name are not read.
fn assembled(
    deck: &Deck,
    mut rels: Vec<Relationship>,
    limits: &ReadLimits,
) -> Result<Assembled, WriteClipError> {
    let mut alone = Deck {
        masters: vec![Master {
            key: "clip".to_owned(),
            layouts: vec![Layout {
                key: "clip-layout".to_owned(),
                ..Layout::default()
            }],
            ..Master::default()
        }],
        assets: deck.assets.clone(),
        ..Deck::default()
    };
    for rel in &mut rels {
        match &mut rel.target {
            RelTarget::Chart(at) => {
                if let Some(chart) = deck.charts.get(*at) {
                    *at = held_at(&mut alone.charts, chart);
                }
            }
            RelTarget::ExtendedChart(at) => {
                if let Some(chart) = deck.extended_charts.get(*at) {
                    *at = held_at(&mut alone.extended_charts, chart);
                }
            }
            RelTarget::Diagram(at) => {
                if let Some(diagram) = deck.diagrams.get(*at) {
                    *at = held_at(&mut alone.diagrams, diagram);
                }
            }
            _ => {}
        }
    }
    alone.slides.push(
        Slide {
            key: "clip-slide".to_owned(),
            layout: "clip-layout".to_owned(),
            rels,
            ..Slide::default()
        }
        .shared(),
    );
    let package = assemble_with(&alone, limits).map_err(WriteClipError::Parts)?;
    let parts: Entries = package_parts(&package);
    let own: Vec<RawRel> = rels_of(&parts, ASSEMBLED)
        .map_err(WriteClipError::Package)?
        .into_iter()
        .filter(|rel| rel.kind != rel::SLIDE_LAYOUT)
        .collect();
    let (defaults, types) =
        super::declared_types(parts.get("[Content_Types].xml")).map_err(WriteClipError::Package)?;

    let mut entries = Entries::new();
    let mut overrides = BTreeMap::new();
    let mut waiting: VecDeque<String> = targets(&own).collect();
    while let Some(name) = waiting.pop_front() {
        let Some(bytes) = parts.get(&name) else {
            continue;
        };
        if entries.insert(moved(&name), bytes.clone()).is_some() {
            continue;
        }
        if let Some(ty) = types.get(&name) {
            overrides.insert(moved(&name), ty.clone());
        }
        if let Some(bytes) = parts.get(&rels_name(&name)) {
            // A part names its parts by their place beside it, which the move keeps.
            entries.insert(moved(&rels_name(&name)), bytes.clone());
            waiting.extend(targets(
                &rels_of(&parts, &name).map_err(WriteClipError::Package)?,
            ));
        }
    }
    let used: BTreeSet<&str> = entries
        .keys()
        .filter_map(|name| name.rsplit_once('.'))
        .map(|(_, extension)| extension)
        .collect();
    let defaults = defaults
        .into_iter()
        .filter(|(extension, _)| {
            used.contains(extension.as_str()) || extension == "xml" || extension == "rels"
        })
        .collect();
    Ok(Assembled {
        entries,
        rels: own,
        defaults,
        overrides,
    })
}

/// The place of `held` among `list`, put there when it is not.
fn held_at<T: Clone + PartialEq>(list: &mut Vec<T>, held: &T) -> usize {
    list.iter()
        .position(|other| other == held)
        .unwrap_or_else(|| {
            list.push(held.clone());
            list.len() - 1
        })
}

fn targets(rels: &[RawRel]) -> impl Iterator<Item = String> + '_ {
    rels.iter()
        .filter(|rel| !rel.external)
        .map(|rel| rel.target.trim_start_matches('/').to_owned())
}

/// The name in the clip of the part `name` of a presentation.
fn moved(name: &str) -> String {
    let name = name.trim_start_matches('/');
    match name.strip_prefix("ppt/") {
        Some(rest) => format!("clipboard/{rest}"),
        None => name.to_owned(),
    }
}

/// The content types part of a clip.
fn types(defaults: &BTreeMap<String, String>, overrides: &BTreeMap<String, String>) -> Vec<u8> {
    let mut all = BTreeMap::from([
        ("rels".to_owned(), content_type::RELATIONSHIPS.to_owned()),
        ("xml".to_owned(), content_type::XML.to_owned()),
    ]);
    all.extend(defaults.clone());
    let defaults = all.iter().map(|(extension, ty)| {
        format!(
            r#"<Default Extension="{}" ContentType="{}"/>"#,
            escape(extension),
            escape(ty)
        )
    });
    let overrides = overrides.iter().map(|(name, ty)| {
        format!(
            r#"<Override PartName="/{}" ContentType="{}"/>"#,
            escape(name),
            escape(ty)
        )
    });
    let entries: String = defaults.chain(overrides).collect();
    format!(
        "{DECLARATION}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">{entries}</Types>"
    )
    .into_bytes()
}
