//! What PowerPoint writes to the clipboard, read as the package the deck reader takes, and what
//! a copy writes there for PowerPoint ([`write_clip`]).
//!
//! PowerPoint 16.114 writes three package formats when it copies
//! (`testing/powerpoint-probes/clipboard`):
//!
//! - slides: a whole package ([`SLIDES_PACKAGE`]) whose presentation part sits under
//!   `clipboard/` rather than `ppt/`, holding the copied slides with their layouts, masters
//!   and themes;
//! - shapes: a drawing package ([`DRAWING`]) whose drawing part (`a:graphic`) holds a locked
//!   canvas (`lc:lockedCanvas`) of DrawingML elements mirroring the presentation ones, beside
//!   the parts they refer to (pictures, charts with their workbooks, diagrams) and the
//!   source's colors and fonts (`a:clipboardTheme`);
//! - a table: a drawing package ([`TABLE`]) whose drawing part holds the table (`a:tbl`)
//!   alone, with no frame.
//!
//! [`read_clip`] tells them apart by the package's root relationship and gives each as a
//! presentation package with its parts under `ppt/`: the slides package renamed, a drawing
//! package as a deck whose first slide holds the elements as PowerPoint pastes them, with a blank
//! slide for each one of its source they jump to ([`Clip::jumps`]).
//! The clip's own coordinates are kept; PowerPoint centres a clip from another program on
//! the slide it pastes into, which is the inserting editor's placement, not the clip's
//! content.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Cursor, Write};

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_model::schema::a;
use typecore_ooxml::attribute_value;
use typecore_ooxml::value::Emu;
use typeslides_model::canvas;
use typeslides_model::names::unname_copied;
use typeslides_model::read_part;
use typeslides_model::schema::p;

use crate::assemble::{content_type, rel};
use crate::disassemble::{RawRel, numbered_jumps, parse_rels, rels_name};
use typecore_package::limits::{self, LimitExceeded, ReadLimits, UnzipError};

mod group_box;
mod placed;
mod write;

pub use write::{ClipPage, WriteClipError, WrittenClip, write_clip};

/// The macOS pasteboard type of the slides package PowerPoint writes when it copies slides.
/// Windows names the same bytes `PowerPoint 14.0 Slides Package`.
pub const SLIDES_PACKAGE: &str = "com.microsoft.PowerPoint-14.0-Slides-Package";
/// The macOS pasteboard type of the drawing package PowerPoint writes when it copies shapes
/// (`Art::GVML ClipFormat` on Windows).
pub const DRAWING: &str = "com.microsoft.Art--GVML-ClipFormat";
/// The macOS pasteboard type of the drawing package PowerPoint writes when it copies a table
/// (`Art::Table ClipFormat` on Windows).
pub const TABLE: &str = "com.microsoft.Art--Table-ClipFormat";

/// The relationship from a drawing package's root to its drawing part.
const DRAWING_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing";
/// The `a:graphicData` URI of a locked canvas.
const LOCKED_CANVAS: &str = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas";
/// The `a:graphicData` URI of a table.
const TABLE_DATA: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";

/// What a clip holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipKind {
    /// Whole slides with their layouts, masters and themes.
    Slides,
    /// Shapes, as the elements of the clip's one slide.
    Shapes,
    /// A table, as the clip's one slide's one graphic frame.
    Table,
}

/// A clip read as a presentation package.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub kind: ClipKind,
    /// The presentation package: for shapes and a table, the first of its slides holds them, on
    /// a blank layout whose master's theme takes the clip's colors and fonts.
    pub package: Vec<u8>,
    /// The slides of the presentation the clip was copied from its elements jump to, by their
    /// numbers there. A blank slide stands for each in the package, in this order after the slide
    /// of the elements, and the jumps name those. Empty for slides.
    pub jumps: Vec<i64>,
    /// What the clip holds that the package leaves out, one line each.
    pub findings: Vec<String>,
}

/// Why a clip cannot be read.
#[derive(Debug)]
pub enum ClipError {
    /// The bytes are not a readable ZIP package.
    Zip(String),
    /// The package is not one of the clipboard packages PowerPoint writes.
    NotAClip(String),
    /// A part the clip's kind needs is missing or does not read.
    Part { part: String, message: String },
    /// The package passes one of the [`ReadLimits`] it was read with.
    Limit(LimitExceeded),
}

impl fmt::Display for ClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClipError::Zip(m) => write!(f, "zip: {m}"),
            ClipError::NotAClip(m) => write!(f, "not a PowerPoint clipboard package: {m}"),
            ClipError::Part { part, message } => write!(f, "{part}: {message}"),
            ClipError::Limit(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ClipError {}

/// Reads a clipboard package PowerPoint wrote ([`SLIDES_PACKAGE`], [`DRAWING`] or [`TABLE`]),
/// telling which by its root relationship and its drawing's content, within the default
/// [`ReadLimits`].
pub fn read_clip(bytes: &[u8]) -> Result<Clip, ClipError> {
    read_clip_with(bytes, &ReadLimits::default())
}

/// As [`read_clip`], within `limits`: a package past one is refused as [`ClipError::Limit`].
pub fn read_clip_with(bytes: &[u8], limits: &ReadLimits) -> Result<Clip, ClipError> {
    read_clip_into(bytes, limits, None)
}

/// As [`read_clip_with`], for a paste into a presentation of `slides` slides (none: of any
/// number): a jump of the elements to a later one goes nowhere, as PowerPoint 16.114 pastes it.
pub fn read_clip_into(
    bytes: &[u8],
    limits: &ReadLimits,
    slides: Option<usize>,
) -> Result<Clip, ClipError> {
    let entries = unzip(bytes, limits)?;
    let root_rels = rels_of(&entries, "")?;
    if let Some(main) = root_rels
        .iter()
        .find(|r| r.kind == rel::OFFICE_DOCUMENT && !r.external)
    {
        let folder = main.target.split_once('/').map_or("", |(f, _)| f);
        return Ok(Clip {
            kind: ClipKind::Slides,
            package: zip_entries(&renamed(entries.clone(), folder))?,
            jumps: Vec::new(),
            findings: Vec::new(),
        });
    }
    let drawing = root_rels
        .iter()
        .find(|r| r.kind == DRAWING_REL && !r.external)
        .ok_or_else(|| {
            ClipError::NotAClip("the package relates neither a presentation nor a drawing".into())
        })?;
    drawing_clip(&entries, &drawing.target, slides)
}

/// The `p:sldId@id` of a presentation's first slide.
const FIRST_SLIDE_ID: u32 = 256;

/// The most slides of its source the elements of a clip jump to. A blank slide is read for each,
/// and a jump to a further one goes nowhere.
const JUMPS: usize = 64;

/// A drawing package as a presentation package: the slide of its elements, and a blank one for
/// each slide they jump to.
fn drawing_clip(
    entries: &Entries,
    drawing: &str,
    slides: Option<usize>,
) -> Result<Clip, ClipError> {
    let part_error = |part: &str, message: String| ClipError::Part {
        part: part.to_string(),
        message,
    };
    let xml = entries
        .get(drawing)
        .ok_or_else(|| part_error(drawing, "missing".into()))?;
    let graphic: a::GraphicalObject =
        read_part(xml).map_err(|e| part_error(drawing, e.to_string()))?;
    let data = graphic
        .graphic_data
        .as_deref()
        .ok_or_else(|| part_error(drawing, "the graphic holds no graphic data".into()))?;
    let drawing_rels = rels_of(entries, drawing)?;
    // A deck's master needs colors and fonts; PowerPoint writes its source's into every clip.
    let theme_part = drawing_rels
        .iter()
        .find(|r| r.kind == rel::THEME && !r.external)
        .map(|r| r.target.clone())
        .ok_or_else(|| part_error(drawing, "the drawing relates no theme".into()))?;
    let theme_xml = entries
        .get(&theme_part)
        .ok_or_else(|| part_error(&theme_part, "missing".into()))?;
    let theme: a::ClipboardStyleSheet =
        read_part(theme_xml).map_err(|e| part_error(&theme_part, e.to_string()))?;
    let (Some(theme_elements), Some(clr_map)) =
        (theme.theme_elements.as_deref(), theme.clr_map.as_deref())
    else {
        return Err(part_error(
            &theme_part,
            "the theme states no colors and fonts or no color mapping".into(),
        ));
    };
    // The clip names its source's colors and fonts but not its theme; the color scheme's
    // name stands for it.
    let theme_sheet = a::OfficeStyleSheet {
        name: theme_elements
            .clr_scheme
            .as_deref()
            .and_then(|c| c.name.clone()),
        theme_elements: Some(Box::new(theme_elements.clone())),
        ..a::OfficeStyleSheet::default()
    };
    let clr_map = typecore_ooxml::write_fragment(clr_map, "p:clrMap");
    let mut findings = Vec::new();
    let (kind, mut elements) = match data.uri.as_deref() {
        Some(LOCKED_CANVAS) => {
            let canvas = data
                .content
                .iter()
                .find_map(|c| match c {
                    a::GraphicalObjectDataContentChoice::LockedCanvas(g) => Some(g),
                    _ => None,
                })
                .ok_or_else(|| part_error(drawing, "the canvas data holds no canvas".into()))?;
            (ClipKind::Shapes, canvas::elements(canvas))
        }
        Some(TABLE_DATA) => (ClipKind::Table, vec![table_frame(graphic.clone())]),
        other => {
            return Err(ClipError::NotAClip(format!(
                "the drawing shows {}, neither a canvas nor a table",
                other.unwrap_or("nothing")
            )));
        }
    };
    let declared = declared_ids(&elements);
    drop_outside_references(&mut elements, &declared, &mut findings);
    group_box::fit(&mut elements);
    // PowerPoint 16.114 names a pasted element by its number there, but for a text box, which
    // keeps the number it had. Here a name nobody wrote stays behind.
    let mut tree = p::GroupShape {
        choice: elements,
        ..p::GroupShape::default()
    };
    unname_copied(&mut tree);

    let root = drawing.split_once('/').map_or("", |(f, _)| f);
    // The drawing's other parts keep their places, under `ppt/` in place of the clip's folder.
    let mut out: Entries = Entries::new();
    for (name, bytes) in entries.iter() {
        let structure = name == "[Content_Types].xml"
            || name == "_rels/.rels"
            || name == drawing
            || *name == rels_name(drawing)
            || *name == theme_part;
        if !structure {
            out.insert(moved(name, root), bytes.clone());
        }
    }
    let slide_rels: Vec<RawRel> = drawing_rels
        .into_iter()
        .filter(|r| r.kind != rel::THEME)
        .map(|r| RawRel {
            target: if r.external {
                r.target
            } else {
                format!("/{}", moved(&r.target, root))
            },
            ..r
        })
        .collect();
    let layout_id = unused_id(&slide_rels);
    let slide = p::Slide {
        c_sld: Some(Box::new(p::CommonSlideData {
            sp_tree: Some(Box::new(p::GroupShape {
                nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
                    c_nv_pr: Some(Box::new(a::NonVisualDrawingProps {
                        id: Some(1),
                        name: Some(String::new()),
                        ..a::NonVisualDrawingProps::default()
                    })),
                    c_nv_grp_sp_pr: Some(Box::default()),
                    nv_pr: Some(Box::default()),
                    ..p::GroupShapeNonVisual::default()
                })),
                grp_sp_pr: Some(Box::default()),
                choice: tree.choice,
                ..p::GroupShape::default()
            })),
            ..p::CommonSlideData::default()
        })),
        clr_map_ovr: Some(Box::new(a::ColorMappingOverride {
            choice: Some(a::ColorMappingOverrideChoiceChoice::MasterClrMapping(
                Box::default(),
            )),
            ..a::ColorMappingOverride::default()
        })),
        ..p::Slide::default()
    };
    let mut slide_rel_xml: Vec<(String, String, String, bool)> = slide_rels
        .iter()
        .map(|r| (r.id.clone(), r.kind.clone(), r.target.clone(), r.external))
        .collect();
    slide_rel_xml.push((
        layout_id,
        rel::SLIDE_LAYOUT.into(),
        "../slideLayouts/slideLayout1.xml".into(),
        false,
    ));
    let (slide_xml, jumps) = numbered_jumps::apart(
        &typecore_ooxml::write_fragment(&slide, "p:sld"),
        2,
        JUMPS,
        |number| {
            usize::try_from(number).is_ok_and(|n| n > 0 && slides.is_none_or(|slides| n <= slides))
        },
    );
    // The slide of the elements, then one for each slide they jump to.
    let slides: Vec<(String, String)> = (1..=jumps.len() + 1)
        .map(|n| (format!("rIdSlide{n}"), format!("slides/slide{n}.xml")))
        .collect();
    let slide_ids: String = slides
        .iter()
        .zip(FIRST_SLIDE_ID..)
        .map(|((r_id, _), id)| format!(r#"<p:sldId id="{id}" r:id="{r_id}"/>"#))
        .collect();
    out.insert(
        "ppt/presentation.xml".into(),
        format!(
            "{DECLARATION}{}",
            PRESENTATION.replace("{slides}", &slide_ids)
        )
        .into_bytes(),
    );
    let mut presentation_rels = vec![
        (
            "rId1",
            rel::SLIDE_MASTER,
            "slideMasters/slideMaster1.xml",
            false,
        ),
        ("rId3", rel::THEME, "theme/theme1.xml", false),
    ];
    presentation_rels.extend(
        slides
            .iter()
            .map(|(id, path)| (id.as_str(), rel::SLIDE, path.as_str(), false)),
    );
    out.insert(
        "ppt/_rels/presentation.xml.rels".into(),
        relationships(&presentation_rels),
    );
    out.insert(
        "ppt/slideMasters/slideMaster1.xml".into(),
        format!("{DECLARATION}{}", MASTER.replace("{clrMap}", &clr_map)).into_bytes(),
    );
    out.insert(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
        relationships(&[
            (
                "rId1",
                rel::SLIDE_LAYOUT,
                "../slideLayouts/slideLayout1.xml",
                false,
            ),
            ("rId2", rel::THEME, "../theme/theme1.xml", false),
        ]),
    );
    out.insert(
        "ppt/slideLayouts/slideLayout1.xml".into(),
        format!("{DECLARATION}{LAYOUT}").into_bytes(),
    );
    out.insert(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),
        relationships(&[(
            "rId1",
            rel::SLIDE_MASTER,
            "../slideMasters/slideMaster1.xml",
            false,
        )]),
    );
    out.insert(
        "ppt/theme/theme1.xml".into(),
        format!(
            "{DECLARATION}{}",
            typecore_ooxml::write_fragment(&theme_sheet, "a:theme")
        )
        .into_bytes(),
    );
    out.insert(
        "ppt/slides/slide1.xml".into(),
        format!("{DECLARATION}{slide_xml}").into_bytes(),
    );
    let rel_refs: Vec<(&str, &str, &str, bool)> = slide_rel_xml
        .iter()
        .map(|(i, k, t, e)| (i.as_str(), k.as_str(), t.as_str(), *e))
        .collect();
    out.insert(
        "ppt/slides/_rels/slide1.xml.rels".into(),
        relationships(&rel_refs),
    );
    for (_, path) in &slides[1..] {
        let part = format!("ppt/{path}");
        out.insert(
            rels_name(&part),
            relationships(&[(
                "rId1",
                rel::SLIDE_LAYOUT,
                "../slideLayouts/slideLayout1.xml",
                false,
            )]),
        );
        out.insert(part, format!("{DECLARATION}{BLANK}").into_bytes());
    }
    out.insert(
        "_rels/.rels".into(),
        relationships(&[("rId1", rel::OFFICE_DOCUMENT, "ppt/presentation.xml", false)]),
    );
    let types = content_types(entries.get("[Content_Types].xml"), &out)?;
    out.insert("[Content_Types].xml".into(), types);
    Ok(Clip {
        kind,
        package: zip_entries(&out)?,
        jumps,
        findings,
    })
}

/// The frame a table clip's table is pasted in: at the origin, as wide as its columns and as
/// tall as its rows, locked against grouping as PowerPoint pastes it. PowerPoint places the
/// frame and lays the rows out again on paste.
fn table_frame(graphic: a::GraphicalObject) -> p::GroupShapeChoiceChoice {
    let table = graphic
        .graphic_data
        .as_deref()
        .into_iter()
        .flat_map(|d| &d.content)
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::Tbl(t) => Some(&**t),
            _ => None,
        });
    let width: i64 = table.and_then(|t| t.tbl_grid.as_deref()).map_or(0, |g| {
        g.grid_col.iter().map(|c| c.w.map_or(0, |w| w.0)).sum()
    });
    let height: i64 = table.map_or(0, |t| t.tr.iter().map(|r| r.h.map_or(0, |h| h.0)).sum());
    p::GroupShapeChoiceChoice::GraphicFrame(Box::new(p::GraphicalObjectFrame {
        nv_graphic_frame_pr: Some(Box::new(p::GraphicalObjectFrameNonVisual {
            c_nv_pr: Some(Box::new(a::NonVisualDrawingProps {
                id: Some(2),
                name: Some(String::new()),
                ..a::NonVisualDrawingProps::default()
            })),
            c_nv_graphic_frame_pr: Some(Box::new(a::NonVisualGraphicFrameProperties {
                graphic_frame_locks: Some(Box::new(a::GraphicalObjectFrameLocking {
                    no_grp: Some(true),
                    ..a::GraphicalObjectFrameLocking::default()
                })),
                ..a::NonVisualGraphicFrameProperties::default()
            })),
            nv_pr: Some(Box::default()),
            ..p::GraphicalObjectFrameNonVisual::default()
        })),
        xfrm: Some(Box::new(a::Transform2D {
            off: Some(Box::new(a::Point2D {
                x: Some(Emu(0)),
                y: Some(Emu(0)),
                ..a::Point2D::default()
            })),
            ext: Some(Box::new(a::PositiveSize2D {
                cx: Some(Emu(width)),
                cy: Some(Emu(height)),
                ..a::PositiveSize2D::default()
            })),
            ..a::Transform2D::default()
        })),
        graphic: Some(Box::new(graphic)),
        ..p::GraphicalObjectFrame::default()
    }))
}

/// The shape numbers the elements declare, groups' members included.
fn declared_ids(elements: &[p::GroupShapeChoiceChoice]) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    for element in elements {
        let id = match element {
            p::GroupShapeChoiceChoice::Sp(s) => {
                s.nv_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::Pic(s) => {
                s.nv_pic_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::CxnSp(s) => {
                s.nv_cxn_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::GraphicFrame(s) => s
                .nv_graphic_frame_pr
                .as_deref()
                .and_then(|n| n.c_nv_pr.as_deref()),
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                out.extend(declared_ids(&g.choice));
                g.nv_grp_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            _ => None,
        };
        out.extend(id.and_then(|c| c.id));
    }
    out
}

/// Takes out a connector's glue to a shape the clip does not hold, as PowerPoint's paste
/// does: the shape it names by number is not pasted with it, and in the slide it lands on
/// the number may name another shape.
fn drop_outside_references(
    elements: &mut [p::GroupShapeChoiceChoice],
    declared: &BTreeSet<i64>,
    findings: &mut Vec<String>,
) {
    for element in elements {
        match element {
            p::GroupShapeChoiceChoice::CxnSp(c) => {
                let Some(nv) = c.nv_cxn_sp_pr.as_deref_mut() else {
                    continue;
                };
                let name = nv
                    .c_nv_pr
                    .as_deref()
                    .and_then(|c| c.name.clone())
                    .unwrap_or_default();
                let Some(props) = nv.c_nv_cxn_sp_pr.as_deref_mut() else {
                    continue;
                };
                for (end, glue) in [("start", &mut props.st_cxn), ("end", &mut props.end_cxn)] {
                    let outside = glue
                        .as_deref()
                        .is_some_and(|g| g.id.is_none_or(|id| !declared.contains(&id)));
                    if outside {
                        let id = glue.as_deref().and_then(|g| g.id).unwrap_or_default();
                        findings.push(format!(
                            "connector \"{name}\": its {end} was glued to shape {id}, which \
                             the clip does not hold; the glue is left out, as PowerPoint's \
                             paste leaves it out"
                        ));
                        *glue = None;
                    }
                }
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                drop_outside_references(&mut g.choice, declared, findings);
            }
            _ => {}
        }
    }
}

/// A relationship id none of `rels` uses.
fn unused_id(rels: &[RawRel]) -> String {
    let used: BTreeSet<&str> = rels.iter().map(|r| r.id.as_str()).collect();
    (1..)
        .map(|n| format!("rId{n}"))
        .find(|id| !used.contains(id.as_str()))
        .unwrap_or_default()
}

type Entries = BTreeMap<String, Vec<u8>>;

fn unzip(bytes: &[u8], limits: &ReadLimits) -> Result<Entries, ClipError> {
    let entries = limits::unzip(bytes, limits).map_err(|e| match e {
        UnzipError::Zip(m) => ClipError::Zip(m),
        UnzipError::Io(e) => ClipError::Zip(e.to_string()),
        UnzipError::Limit(e) => ClipError::Limit(e),
    })?;
    Ok(entries.into_iter().collect())
}

fn zip_entries(entries: &Entries) -> Result<Vec<u8>, ClipError> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    // The content types part first, as a package writer puts it.
    let order = entries
        .iter()
        .filter(|(n, _)| *n == "[Content_Types].xml")
        .chain(entries.iter().filter(|(n, _)| *n != "[Content_Types].xml"));
    for (name, bytes) in order {
        zip.start_file(name.as_str(), options)
            .map_err(|e| ClipError::Zip(e.to_string()))?;
        zip.write_all(bytes)
            .map_err(|e| ClipError::Zip(e.to_string()))?;
    }
    let out = zip.finish().map_err(|e| ClipError::Zip(e.to_string()))?;
    Ok(out.into_inner())
}

fn rels_of(entries: &Entries, part: &str) -> Result<Vec<RawRel>, ClipError> {
    match entries.get(&rels_name(part)) {
        Some(bytes) => parse_rels(part, bytes).map_err(|e| ClipError::Part {
            part: rels_name(part),
            message: e.to_string(),
        }),
        None => Ok(Vec::new()),
    }
}

/// `name` with the clip's folder `root` read as `ppt`.
fn moved(name: &str, root: &str) -> String {
    match name.strip_prefix(root).and_then(|r| r.strip_prefix('/')) {
        Some(rest) if !root.is_empty() => format!("ppt/{rest}"),
        _ => name.to_string(),
    }
}

/// A slides package with its presentation's folder `root` renamed `ppt`: the part names, the
/// root relationship and the content types' part names. Every other relationship is relative
/// to its part's own folder, which keeps its depth.
fn renamed(entries: Entries, root: &str) -> Entries {
    if root.is_empty() || root == "ppt" {
        return entries;
    }
    let from = format!("\"{root}/");
    let from_abs = format!("\"/{root}/");
    entries
        .into_iter()
        .map(|(name, bytes)| {
            let bytes = if name == "_rels/.rels" || name == "[Content_Types].xml" {
                String::from_utf8_lossy(&bytes)
                    .replace(&from, "\"ppt/")
                    .replace(&from_abs, "\"/ppt/")
                    .into_bytes()
            } else {
                bytes
            };
            (moved(&name, root), bytes)
        })
        .collect()
}

/// Content types by the extension or the part they are declared for.
type Types = BTreeMap<String, String>;

/// The content types a content types part declares: by extension, and by part name without a
/// leading slash. None of either without the part.
fn declared_types(part: Option<&Vec<u8>>) -> Result<(Types, Types), ClipError> {
    let (mut defaults, mut overrides) = (Types::new(), Types::new());
    let Some(bytes) = part else {
        return Ok((defaults, overrides));
    };
    let error = |message: String| ClipError::Part {
        part: "[Content_Types].xml".into(),
        message,
    };
    let mut reader = Reader::from_reader(bytes.as_slice());
    let mut buf = Vec::new();
    loop {
        match reader
            .read_event_into(&mut buf)
            .map_err(|e| error(e.to_string()))?
        {
            Event::Start(e) | Event::Empty(e) => {
                let mut get = BTreeMap::new();
                for at in e.attributes() {
                    let at = at.map_err(|e| error(e.to_string()))?;
                    let value = attribute_value(&at).map_err(|e| error(e.to_string()))?;
                    get.insert(at.key.local_name().as_ref().to_owned(), value.into_owned());
                }
                let mut field = |k: &str| get.remove(k).unwrap_or_default();
                match e.local_name().as_ref() {
                    "Default" => {
                        defaults.insert(field("Extension"), field("ContentType"));
                    }
                    "Override" => {
                        let name = field("PartName").trim_start_matches('/').to_owned();
                        overrides.insert(name, field("ContentType"));
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok((defaults, overrides))
}

/// The content types of the package `parts` makes: the clip's defaults (pictures, workbooks),
/// an override for every part of a known type that the clip's own overrides name (moved under
/// `ppt/`), and the presentation's own parts.
fn content_types(clip: Option<&Vec<u8>>, parts: &Entries) -> Result<Vec<u8>, ClipError> {
    let mut defaults: BTreeMap<String, String> = BTreeMap::from([
        ("rels".to_string(), content_type::RELATIONSHIPS.to_string()),
        ("xml".to_string(), content_type::XML.to_string()),
    ]);
    let (stated, of_parts) = declared_types(clip)?;
    defaults.extend(stated);
    let mut overrides: BTreeMap<String, String> = of_parts
        .into_iter()
        .filter_map(|(name, ty)| {
            let root = name.split_once('/').map_or("", |(f, _)| f);
            let moved = moved(&name, root);
            parts
                .contains_key(&moved)
                .then(|| (format!("/{moved}"), ty))
        })
        .collect();
    // Every slide of the package is the reader's own: the one of the elements, and those their
    // jumps go to.
    for name in parts
        .keys()
        .filter(|name| name.starts_with("ppt/slides/slide"))
    {
        overrides.insert(format!("/{name}"), content_type::SLIDE.into());
    }
    for (name, ty) in [
        ("/ppt/presentation.xml", content_type::PRESENTATION),
        (
            "/ppt/slideMasters/slideMaster1.xml",
            content_type::SLIDE_MASTER,
        ),
        (
            "/ppt/slideLayouts/slideLayout1.xml",
            content_type::SLIDE_LAYOUT,
        ),
        ("/ppt/theme/theme1.xml", content_type::THEME),
    ] {
        overrides.insert(name.into(), ty.into());
    }
    let mut xml = format!(
        "{DECLARATION}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">"
    );
    for (ext, ty) in &defaults {
        xml.push_str(&format!(
            "<Default Extension=\"{}\" ContentType=\"{}\"/>",
            escape(ext),
            escape(ty)
        ));
    }
    for (name, ty) in &overrides {
        xml.push_str(&format!(
            "<Override PartName=\"{}\" ContentType=\"{}\"/>",
            escape(name),
            escape(ty)
        ));
    }
    xml.push_str("</Types>");
    Ok(xml.into_bytes())
}

/// A relationships part of `(id, type, target, external)` entries.
fn relationships(rels: &[(&str, &str, &str, bool)]) -> Vec<u8> {
    let mut xml = format!(
        "{DECLARATION}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">"
    );
    for (id, kind, target, external) in rels {
        xml.push_str(&format!(
            "<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{}/>",
            escape(id),
            escape(kind),
            escape(target),
            if *external {
                " TargetMode=\"External\""
            } else {
                ""
            }
        ));
    }
    xml.push_str("</Relationships>");
    xml.into_bytes()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n";

/// The presentation of a clip's slides (`{slides}`): the slide size PowerPoint gives a new deck,
/// which the clip does not state.
const PRESENTATION: &str = "<p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{slides}</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>";

/// The master of a clip's slides: no shapes, the clip's color mapping.
const MASTER: &str = "<p:sldMaster xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>{clrMap}<p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst></p:sldMaster>";

/// A slide that stands for one the elements of a clip jump to.
const BLANK: &str = "<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>";

/// The blank layout of a clip's slides.
const LAYOUT: &str = "<p:sldLayout xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" type=\"blank\"><p:cSld name=\"Blank\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>";
