use typeslides_model::deck::{
    SLIDE_RELATIONSHIP_TYPE, SMART_TAGS_RELATIONSHIP_TYPE, TAGS_RELATIONSHIP_TYPE,
};

pub const OFFICE_DOCUMENT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

pub const SLIDE_MASTER: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster";
pub const SLIDE_LAYOUT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout";
pub const SLIDE: &str = SLIDE_RELATIONSHIP_TYPE;
pub const THEME: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";
pub const THEME_OVERRIDE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/themeOverride";
pub const NOTES_SLIDE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide";
pub const NOTES_MASTER: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster";
pub const IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
pub const HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
pub const VIDEO: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video";
pub const AUDIO: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio";
pub const MEDIA: &str = "http://schemas.microsoft.com/office/2007/relationships/media";
pub const OLE_OBJECT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";
pub const PACKAGE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package";
pub const FONT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/font";
pub const MODEL_3D: &str = "http://schemas.microsoft.com/office/2017/06/relationships/model3d";
pub const CHART: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart";
pub const CHART_EX: &str = "http://schemas.microsoft.com/office/2014/relationships/chartEx";
pub const CHART_STYLE: &str = "http://schemas.microsoft.com/office/2011/relationships/chartStyle";
pub const CHART_COLOR_STYLE: &str =
    "http://schemas.microsoft.com/office/2011/relationships/chartColorStyle";
pub const CHART_USER_SHAPES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartUserShapes";
pub const DIAGRAM_DATA: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData";
pub const DIAGRAM_LAYOUT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramLayout";
pub const DIAGRAM_STYLE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramQuickStyle";
pub const DIAGRAM_COLORS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramColors";
pub const TAGS: &str = TAGS_RELATIONSHIP_TYPE;
pub const PRINTER_SETTINGS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/printerSettings";
pub const PRESENTATION_PROPERTIES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps";
pub const VIEW_PROPERTIES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps";
pub const TABLE_STYLES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableStyles";
pub const HANDOUT_MASTER: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/handoutMaster";
pub const CORE_PROPERTIES: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
pub const EXTENDED_PROPERTIES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties";
pub const CUSTOM_PROPERTIES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties";
pub const THUMBNAIL: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail";
pub const CUSTOM_XML_PROPERTIES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps";
pub const CUSTOM_XML: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml";
pub const CONTROL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/control";
/// A relationship type for ink that SlideGlance 1's probes wrote and no published
/// schema lists; MS-ODRAWXML 2.1.4 and PowerPoint relate an ink content part as custom
/// XML, and PowerPoint draws a part related this way as nothing.
pub const INK_XML: &str = "http://schemas.microsoft.com/office/2011/relationships/inkXml";
/// The presentation's smart tags part, by the type PowerPoint's own type table lists
/// beside the presentation-level ones (MS-OI29500 2.1.1111 names no type).
/// An HD Photo picture (`a14:imgLayer`), MS-ODRAWXML 2.1.4.
pub const HD_PHOTO: &str = "http://schemas.microsoft.com/office/2007/relationships/hdphoto";
pub const SMART_TAGS: &str = SMART_TAGS_RELATIONSHIP_TYPE;
/// The theme variant manager, related from the package root as PowerPoint's own themes
/// (`Office Themes/*.thmx`) relate it.
pub const THEME_VARIANTS: &str =
    "http://schemas.microsoft.com/office/2011/relationships/themeVariants";
/// A media caption track, MS-PPTX 2.1.3.
pub const TRACK: &str = "http://schemas.microsoft.com/office/2017/04/relationships/track";
pub const COMMENTS: &str = "http://schemas.microsoft.com/office/2018/10/relationships/comments";
pub const AUTHORS: &str = "http://schemas.microsoft.com/office/2018/10/relationships/authors";
pub const LEGACY_COMMENTS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";
pub const LEGACY_AUTHORS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors";
/// The package's digital signature origin part, whose relationships name the signatures.
pub const DIGITAL_SIGNATURE_ORIGIN: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin";
