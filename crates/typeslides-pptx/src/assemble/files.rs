//! File parts: their order, kinds, folders and relationships.

use typeslides_model::deck::{INK_ACTION_RELATIONSHIP, SMART_TAGS_RELATIONSHIP};

use super::*;

/// A file part, in the order the parts first refer to it: a file of the deck, or the
/// workbook the package writer makes for a chart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FileEntry {
    Asset(String),
    Workbook(usize),
}

/// The content type a file part takes by what refers to it, where its extension's does
/// not say it.
pub(super) fn kind_content_type(kind: RelKind) -> Option<&'static str> {
    match kind {
        RelKind::PrinterSettings => Some(content_type::PRINTER_SETTINGS),
        RelKind::Ink | RelKind::InkXml => Some(content_type::INKML),
        SMART_TAGS_RELATIONSHIP => Some(content_type::SMART_TAGS),
        INK_ACTION_RELATIONSHIP => Some(content_type::INK_ACTION),
        RelKind::ThemeVariant => Some(content_type::THEME_MANAGER),
        RelKind::Image
        | RelKind::HdPhoto
        | RelKind::Hyperlink
        | RelKind::Video
        | RelKind::Audio
        | RelKind::Media
        | RelKind::OleObject
        | RelKind::Package
        | RelKind::Font
        | RelKind::Model3D
        | RelKind::Chart
        | RelKind::ExtendedChart
        | RelKind::DiagramData
        | RelKind::DiagramLayout
        | RelKind::DiagramStyle
        | RelKind::DiagramColors
        | RelKind::CustomXml
        | RelKind::Control
        | RelKind::Track
        | RelKind::Product(_) => None,
    }
}

/// The relationship type and content type of a document file; `None` for a thumbnail,
/// whose extension says it.
pub(super) fn document_file_types(file: DocumentFile) -> (&'static str, Option<&'static str>) {
    match file {
        DocumentFile::Core => (rel::CORE_PROPERTIES, Some(content_type::CORE_PROPERTIES)),
        DocumentFile::Extended => (
            rel::EXTENDED_PROPERTIES,
            Some(content_type::EXTENDED_PROPERTIES),
        ),
        DocumentFile::Custom => (
            rel::CUSTOM_PROPERTIES,
            Some(content_type::CUSTOM_PROPERTIES),
        ),
        DocumentFile::Thumbnail => (rel::THUMBNAIL, None),
    }
}

/// The folder and stem a file part takes, by what refers to it first.
pub(super) fn file_place(kind: RelKind) -> (&'static str, &'static str) {
    match kind {
        RelKind::Image => ("ppt/media", "image"),
        RelKind::HdPhoto => ("ppt/media", "hdphoto"),
        RelKind::Video | RelKind::Audio | RelKind::Media => ("ppt/media", "media"),
        RelKind::Model3D => ("ppt/media", "model3d"),
        RelKind::OleObject => ("ppt/embeddings", "oleObject"),
        RelKind::Package => ("ppt/embeddings", "package"),
        RelKind::Font => ("ppt/fonts", "font"),
        RelKind::CustomXml => ("customXml", "item"),
        RelKind::Control => ("ppt/activeX", "activeX"),
        RelKind::Ink | RelKind::InkXml => ("ppt/ink", "ink"),
        RelKind::Track => ("ppt/media", "track"),
        RelKind::PrinterSettings => ("ppt/printerSettings", "printerSettings"),
        SMART_TAGS_RELATIONSHIP => ("ppt/smartTags", "smartTags"),
        INK_ACTION_RELATIONSHIP => ("ppt/ink", "inkAction"),
        RelKind::ThemeVariant => ("ppt/theme", "themeManager"),
        RelKind::Hyperlink
        | RelKind::Chart
        | RelKind::ExtendedChart
        | RelKind::DiagramData
        | RelKind::DiagramLayout
        | RelKind::DiagramStyle
        | RelKind::DiagramColors
        | RelKind::Product(_) => ("ppt/media", "file"),
    }
}
