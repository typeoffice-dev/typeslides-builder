//! Writing a [`Deck`] as a package: part names, relationships, content types and the IDs
//! the presentation and the masters list.
//!
//! Every part is named before anything is written, so a relationship can point at any
//! part. Masters are numbered in deck order and their layouts after them in the same
//! order; a file the parts refer to becomes one media, embedding or font part however
//! many parts refer to it, named in the order the parts first refer to it. A deck always
//! gives the same part names, relationship IDs and list IDs.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use typecore_model::assets::{AssetError, AssetId};
use typecore_model::geometry::refused_adjust_lists;
use typecore_model::ids::guid;
use typecore_model::language::Language;
use typecore_model::parts::{ThemeOverride, Workbook};
use typecore_model::schema::a;
use typecore_ooxml::value::Emu;
use typeslides_model::deck::{Deck, DocumentFile};
use typeslides_model::names::{deck_language, name_unnamed, name_unnamed_on_notes_master};
use typeslides_model::references::unlinked_slide_jumps;
use typeslides_model::schema::{p, p14, p188};
pub(crate) use typeslides_model::slide_ids::CREATION_ID_URI;
use typeslides_model::slide_ids::{FIRST_SLIDE_ID, slide_anchor, written_creation_id};
use typeslides_model::theme_variants::ThemeVariantManager;

use typecore_package::ReadLimits;

use crate::diagram_drawing;
use crate::{Content, Package, Part, Root};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_package::DECLARATION;

mod builder;
pub(crate) mod chart_ranges;
mod entry;
mod error;
mod files;
mod masters_phase;
mod names;
mod presentation_phase;
mod rels;
mod slides_phase;
mod state;
mod write_phase;

use builder::*;
pub use entry::*;
pub use error::*;
use files::*;
use names::*;
use rels::*;
use state::*;

mod chart;
mod extended_chart;

/// Relationship types, as the Open XML SDK part descriptions give them.
pub mod rel;

/// Content types, as the Open XML SDK part descriptions give them; the presentation's is
/// the main document type of a `.pptx`.
pub mod content_type;

/// The theme variant manager's part name, as PowerPoint's own themes name it.
const THEME_VARIANT_MANAGER_PART: &str = "themeVariants/themeVariantManager.xml";

/// The content type of a file part, by extension.
fn file_content_type(extension: &str) -> Option<&'static str> {
    Some(match extension {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "svg" => "image/svg+xml",
        "emf" => "image/x-emf",
        "wmf" => "image/x-wmf",
        "webp" => "image/webp",
        // An HD Photo picture layer, MS-ODRAWXML 2.1.4.
        "wdp" | "hdp" | "jxr" => "image/vnd.ms-photo",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "wmv" => "video/x-ms-wmv",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        // The type PowerPoint 16.114 writes for a WAVE file when it saves a deck (measured).
        "wav" => "audio/x-wav",
        // A media caption track, MS-PPTX 2.1.3.
        "vtt" => "text/vtt",
        "xlsx" => content_type::XLSX,
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "bin" => "application/vnd.openxmlformats-officedocument.oleObject",
        // Embedded Office 97-2003 documents, as PowerPoint types them.
        "doc" => "application/msword",
        "xls" => "application/vnd.ms-excel",
        "ppt" => "application/vnd.ms-powerpoint",
        "fntdata" => "application/x-fontdata",
        "glb" => "model/gltf-binary",
        "xml" => content_type::XML,
        _ => return None,
    })
}

/// The relationship type of a kind of relationship.
pub fn rel_type(kind: RelKind) -> &'static str {
    match kind {
        RelKind::Image => rel::IMAGE,
        RelKind::HdPhoto => rel::HD_PHOTO,
        RelKind::Hyperlink => rel::HYPERLINK,
        RelKind::Video => rel::VIDEO,
        RelKind::Audio => rel::AUDIO,
        RelKind::Media => rel::MEDIA,
        RelKind::OleObject => rel::OLE_OBJECT,
        RelKind::Package => rel::PACKAGE,
        RelKind::Font => rel::FONT,
        RelKind::Model3D => rel::MODEL_3D,
        RelKind::Chart => rel::CHART,
        RelKind::ExtendedChart => rel::CHART_EX,
        RelKind::DiagramData => rel::DIAGRAM_DATA,
        RelKind::DiagramLayout => rel::DIAGRAM_LAYOUT,
        RelKind::DiagramStyle => rel::DIAGRAM_STYLE,
        RelKind::DiagramColors => rel::DIAGRAM_COLORS,
        RelKind::CustomXml => rel::CUSTOM_XML,
        RelKind::Control => rel::CONTROL,
        RelKind::Ink => rel::CUSTOM_XML,
        RelKind::InkXml => rel::INK_XML,
        RelKind::Track => rel::TRACK,
        RelKind::PrinterSettings => rel::PRINTER_SETTINGS,
        RelKind::ThemeVariant => rel::OFFICE_DOCUMENT,
        RelKind::Product(rel_type) => rel_type,
    }
}

/// The extension URI of `p14:sectionLst`.
pub(crate) const SECTION_LIST_URI: &str = "{521415D9-36F7-43E2-AB2F-B90AF26B5E84}";

/// The extension URI of a slide's `p188:commentRel`.
pub(crate) const COMMENT_REL_URI: &str = "{6950BFC3-D8DA-4A85-94F7-54DA5524770B}";

/// A slide's `p14:creationId`, written from its key when the slide has none.
fn creation_id(slide: &mut p::Slide, key: &str) -> i64 {
    let id = written_creation_id(slide, key);
    let csld = slide.c_sld.get_or_insert_with(Default::default);
    let list = csld.ext_lst.get_or_insert_with(Default::default);
    if list
        .ext
        .iter()
        .any(|e| e.creation_id.as_ref().and_then(|c| c.val).is_some())
    {
        return id;
    }
    list.ext.push(p::CommonSlideDataExtension {
        uri: Some(CREATION_ID_URI.into()),
        creation_id: Some(Box::new(p14::RandomId {
            val: Some(id),
            ..Default::default()
        })),
        ..Default::default()
    });
    id
}

/// Gives every element of a part's shape tree that has no name its default name in the deck's
/// language `language`, as PowerPoint names an element it opens or saves without one.
fn name_elements(c_sld: &mut Option<Box<p::CommonSlideData>>, language: Language) {
    if let Some(tree) = c_sld.as_deref_mut().and_then(|c| c.sp_tree.as_deref_mut()) {
        name_unnamed(tree, language);
    }
}

/// The first ID of `p:sldMasterIdLst` and `p:sldLayoutIdLst`, which share one sequence.
const FIRST_MASTER_ID: i64 = 2_147_483_648;
/// `p:notesSz` when the deck gives none: the portrait page PowerPoint uses.
const NOTES_SIZE: (i64, i64) = (6_858_000, 9_144_000);

impl<'d> Assembly<'d> {}

#[cfg(test)]
mod tests;
