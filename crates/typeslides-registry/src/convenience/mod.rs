//! Convenience props: short names for what decks write most, each of which resolves to
//! schema props before the element is written.
//!
//! A convenience prop belongs to a type and writes into that type's schema props
//! (`frame` on a shape writes `spPr.xfrm`). Writing the same value both ways is refused:
//! a convenience prop never overwrites a schema prop.

use std::collections::BTreeMap;

use typecore_registry::diagnostic::{Code, Problem, nearest};
use typecore_registry::node::{Prop, object};

mod box_props;
mod corrections;
mod defaults;
mod drawing;
mod expand;
mod link;
mod paint;
mod sketch;
mod text;

pub(crate) use box_props::line;
use box_props::*;
pub(crate) use corrections::folded as folded_corrections;
pub(crate) use defaults::{authored_defaults, master_placeholder_default};
use drawing::*;
pub(crate) use expand::*;
pub(crate) use link::folded_link;
use link::hyperlink;
pub(crate) use paint::*;
#[cfg(test)]
pub(crate) use sketch::saved_shape as saved_sketched_shape;
pub(crate) use sketch::{
    awaiting as awaiting_sketched_path, awaits_path as awaits_sketched_path,
    folded as folded_sketch, requested as sketch_requested, write_path as write_sketch_path,
};
use text::*;

type Props = BTreeMap<String, Prop>;

/// The extension URI of a picture's `p14:media`.
const MEDIA_EXTENSION: &str = "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}";

/// What a shape's name starts with when PowerPoint's morph transition pairs it by name.
pub(crate) const MORPH_PREFIX: &str = "!!";

/// The extension URI of PowerPoint's decorative mark (`adec:decorative`).
pub(crate) const DECORATIVE_EXTENSION: &str = "{C183D7F6-B498-43B3-948B-1728B52AA6E4}";

/// What `morph` writes.
pub(crate) const MORPH: &str = "cNvPr.name as \"!!\" + the value";

/// Every convenience prop: `(type, prop, TypeScript type, what it writes)`. The emitter
/// declares them from this table, and [`expand`] resolves each one.
pub(crate) const CONVENIENCE: &[(&str, &str, &str, &str)] = &[
    ("p:CT_Shape", "descr", "string", "cNvPr.descr"),
    ("p:CT_Shape", "decorative", "boolean", "cNvPr.extLst"),
    ("p:CT_Picture", "descr", "string", "cNvPr.descr"),
    ("p:CT_Picture", "decorative", "boolean", "cNvPr.extLst"),
    ("p:CT_Connector", "descr", "string", "cNvPr.descr"),
    ("p:CT_Connector", "decorative", "boolean", "cNvPr.extLst"),
    (
        "p:CT_GraphicalObjectFrame",
        "descr",
        "string",
        "cNvPr.descr",
    ),
    (
        "p:CT_GraphicalObjectFrame",
        "decorative",
        "boolean",
        "cNvPr.extLst",
    ),
    ("p:CT_GroupShape", "descr", "string", "cNvPr.descr"),
    ("p:CT_GroupShape", "decorative", "boolean", "cNvPr.extLst"),
    (
        "p:CT_OleObject",
        "descr",
        "string",
        "the graphic frame that shows the object: cNvPr.descr",
    ),
    (
        "p:CT_OleObject",
        "decorative",
        "boolean",
        "the graphic frame that shows the object: cNvPr.extLst",
    ),
    ("p:CT_Shape", "frame", "Frame", "spPr.xfrm"),
    (
        "p:CT_Shape",
        "placeholder",
        "PlaceholderSpec",
        "nvSpPr.nvPr.ph",
    ),
    (
        "p:CT_Shape",
        "geometry",
        "Geometry | CustomGeometry",
        "spPr.prstGeom, or spPr.custGeom",
    ),
    ("p:CT_Shape", "fill", "Fill", "the fill of spPr"),
    ("p:CT_Shape", "line", "Line", "spPr.ln"),
    ("p:CT_Shape", "name", "string", "nvSpPr.cNvPr.name"),
    (
        "p:CT_Shape",
        "autofit",
        "\"shrink\" | \"shape\"",
        "the fit of txBody.bodyPr",
    ),
    ("p:CT_Picture", "frame", "Frame", "spPr.xfrm"),
    (
        "p:CT_Picture",
        "placeholder",
        "PlaceholderSpec",
        "nvPicPr.nvPr.ph",
    ),
    (
        "p:CT_Picture",
        "geometry",
        "Geometry | CustomGeometry",
        "spPr.prstGeom, or spPr.custGeom",
    ),
    ("p:CT_Picture", "line", "Line", "spPr.ln"),
    (
        "p:CT_Picture",
        "src",
        "string",
        "blipFill.blip with a stretched fill",
    ),
    ("p:CT_Picture", "crop", "Crop", "blipFill.srcRect"),
    (
        "p:CT_Picture",
        "corrections",
        "PictureCorrections",
        "blipFill.blip: the corrected picture, with src as a14:imgLayer and the corrections as a14:imgEffect",
    ),
    (
        "p:CT_Picture",
        "video",
        "string | { src: string }",
        "nvPicPr.nvPr.videoFile and p14:media; src is the poster frame",
    ),
    (
        "p:CT_Picture",
        "audio",
        "string | { src: string; duration?: number }",
        "nvPicPr.nvPr.audioFile and p14:media; src is the icon",
    ),
    ("p:CT_Picture", "name", "string", "nvPicPr.cNvPr.name"),
    ("p:CT_Connector", "frame", "Frame", "spPr.xfrm"),
    (
        "p:CT_Connector",
        "geometry",
        "Geometry | CustomGeometry",
        "spPr.prstGeom, or spPr.custGeom",
    ),
    ("p:CT_Connector", "line", "Line", "spPr.ln"),
    ("p:CT_Connector", "name", "string", "nvCxnSpPr.cNvPr.name"),
    ("p:CT_GraphicalObjectFrame", "frame", "Frame", "xfrm"),
    (
        "p:CT_GraphicalObjectFrame",
        "placeholder",
        "PlaceholderSpec",
        "nvGraphicFramePr.nvPr.ph",
    ),
    (
        "p:CT_GraphicalObjectFrame",
        "name",
        "string",
        "nvGraphicFramePr.cNvPr.name",
    ),
    (
        "p:CT_GroupShape",
        "frame",
        "Frame",
        "grpSpPr.xfrm, with the child frame the same",
    ),
    ("p:CT_GroupShape", "fill", "Fill", "the fill of grpSpPr"),
    ("p:CT_GroupShape", "name", "string", "nvGrpSpPr.cNvPr.name"),
    (
        "p:CT_Shape",
        "effects",
        "\"none\" | EffectListProps",
        "spPr.effectLst; \"none\" empties it",
    ),
    ("p:CT_Shape", "scene3d", "Scene3DProps", "spPr.scene3d"),
    ("p:CT_Shape", "shape3d", "Shape3DProps", "spPr.sp3d"),
    (
        "p:CT_Shape",
        "body",
        "TextBodyPropertiesProps | true",
        "txBody.bodyPr",
    ),
    (
        "p:CT_Shape",
        "listStyle",
        "TextListStyleProps | true",
        "txBody.lstStyle",
    ),
    (
        "p:CT_Shape",
        "hyperlink",
        "Hyperlink",
        "nvSpPr.cNvPr.hlinkClick",
    ),
    (
        "p:CT_Shape",
        "hoverHyperlink",
        "Hyperlink",
        "nvSpPr.cNvPr.hlinkHover",
    ),
    ("p:CT_Shape", "textBox", "boolean", "nvSpPr.cNvSpPr.txBox"),
    ("p:CT_Shape", "morph", "string", MORPH),
    (
        "p:CT_Picture",
        "fillMode",
        "FillMode",
        "the fill mode of blipFill: stretch or tile",
    ),
    (
        "p:CT_Picture",
        "effects",
        "\"none\" | EffectListProps",
        "spPr.effectLst; \"none\" empties it",
    ),
    (
        "p:CT_Picture",
        "hyperlink",
        "Hyperlink",
        "nvPicPr.cNvPr.hlinkClick",
    ),
    (
        "p:CT_Picture",
        "hoverHyperlink",
        "Hyperlink",
        "nvPicPr.cNvPr.hlinkHover",
    ),
    ("p:CT_Picture", "morph", "string", MORPH),
    (
        "p:CT_Connector",
        "from",
        "ConnectionEnd",
        "nvCxnSpPr.cNvCxnSpPr.stCxn",
    ),
    (
        "p:CT_Connector",
        "to",
        "ConnectionEnd",
        "nvCxnSpPr.cNvCxnSpPr.endCxn",
    ),
    (
        "p:CT_Connector",
        "hyperlink",
        "Hyperlink",
        "nvCxnSpPr.cNvPr.hlinkClick",
    ),
    (
        "p:CT_Connector",
        "hoverHyperlink",
        "Hyperlink",
        "nvCxnSpPr.cNvPr.hlinkHover",
    ),
    ("p:CT_Connector", "morph", "string", MORPH),
    (
        "p:CT_GraphicalObjectFrame",
        "hyperlink",
        "Hyperlink",
        "nvGraphicFramePr.cNvPr.hlinkClick",
    ),
    (
        "p:CT_GraphicalObjectFrame",
        "hoverHyperlink",
        "Hyperlink",
        "nvGraphicFramePr.cNvPr.hlinkHover",
    ),
    ("p:CT_GraphicalObjectFrame", "morph", "string", MORPH),
    (
        "p:CT_GroupShape",
        "effects",
        "\"none\" | EffectListProps",
        "grpSpPr.effectLst; \"none\" empties it",
    ),
    ("p:CT_GroupShape", "morph", "string", MORPH),
    (
        "p:CT_OleObject",
        "frame",
        "Frame",
        "the xfrm of the graphic frame that shows the object",
    ),
    ("p:CT_OleObject", "morph", "string", MORPH),
    ("p:CT_OleObject", "src", "string", "rId: the embedded file"),
    (
        "p:CT_OleObject",
        "preview",
        "string",
        "pic: the picture shown for the object, at the frame",
    ),
    (
        "p:CT_SlideMaster",
        "headerFooter",
        "HeaderFooterShown",
        "hf",
    ),
    (
        "p:CT_NotesMaster",
        "headerFooter",
        "HeaderFooterShown",
        "hf",
    ),
    (
        "p:CT_HandoutMaster",
        "headerFooter",
        "HeaderFooterShown",
        "hf",
    ),
    ("a:CT_RegularTextRun", "bold", "boolean", "rPr.b"),
    ("a:CT_RegularTextRun", "italic", "boolean", "rPr.i"),
    (
        "a:CT_RegularTextRun",
        "underline",
        "boolean | TextUnderlineType",
        "rPr.u",
    ),
    (
        "a:CT_RegularTextRun",
        "strike",
        "boolean | TextStrikeType",
        "rPr.strike",
    ),
    ("a:CT_RegularTextRun", "size", "FontSize", "rPr.sz"),
    ("a:CT_RegularTextRun", "color", "Color", "rPr.solidFill"),
    (
        "a:CT_RegularTextRun",
        "font",
        "Font",
        "rPr.latin, ea, cs and sym",
    ),
    ("a:CT_RegularTextRun", "highlight", "Color", "rPr.highlight"),
    ("a:CT_RegularTextRun", "fill", "Fill", "the fill of rPr"),
    ("a:CT_RegularTextRun", "outline", "Line", "rPr.ln"),
    (
        "a:CT_RegularTextRun",
        "effects",
        "\"none\" | EffectListProps",
        "rPr.effectLst; \"none\" empties it",
    ),
    ("a:CT_RegularTextRun", "lang", "string", "rPr.lang"),
    ("a:CT_RegularTextRun", "href", "Hyperlink", "rPr.hlinkClick"),
    ("a:CT_TextField", "bold", "boolean", "rPr.b"),
    ("a:CT_TextField", "italic", "boolean", "rPr.i"),
    ("a:CT_TextField", "size", "FontSize", "rPr.sz"),
    ("a:CT_TextField", "color", "Color", "rPr.solidFill"),
    (
        "a:CT_TextField",
        "font",
        "Font",
        "rPr.latin, ea, cs and sym",
    ),
    ("a:CT_TextParagraph", "level", "number", "pPr.lvl"),
    ("a:CT_TextParagraph", "align", "Align", "pPr.algn"),
    ("a:CT_TextParagraph", "indent", "Length", "pPr.indent"),
    ("a:CT_TextParagraph", "marginLeft", "Length", "pPr.marL"),
    ("a:CT_TextParagraph", "lineSpacing", "Spacing", "pPr.lnSpc"),
    ("a:CT_TextParagraph", "spaceBefore", "Spacing", "pPr.spcBef"),
    ("a:CT_TextParagraph", "spaceAfter", "Spacing", "pPr.spcAft"),
    (
        "a:CT_TextParagraph",
        "bullet",
        "Bullet",
        "the bullet of pPr",
    ),
    ("p:CT_Presentation", "slideSize", "Size", "sldSz"),
    ("p:CT_Presentation", "notesSize", "Size", "notesSz"),
    ("p:CT_SlideMaster", "textStyles", "TextStyles", "txStyles"),
    ("p:CT_SlideMaster", "background", "Fill", "cSld.bg"),
    ("p:CT_SlideLayout", "name", "string", "cSld.name"),
    ("p:CT_SlideLayout", "background", "Fill", "cSld.bg"),
    ("p:CT_Slide", "name", "string", "cSld.name"),
    ("p:CT_Slide", "background", "Fill", "cSld.bg"),
    ("p:CT_Slide", "hidden", "boolean", "show"),
    ("p:CT_Presentation", "tags", "Tags", "custDataLst.tags"),
    ("p:CT_SlideMaster", "tags", "Tags", "cSld.custDataLst.tags"),
    ("p:CT_SlideLayout", "tags", "Tags", "cSld.custDataLst.tags"),
    ("p:CT_Slide", "tags", "Tags", "cSld.custDataLst.tags"),
    ("p:CT_Shape", "tags", "Tags", "nvSpPr.nvPr.custDataLst.tags"),
    (
        "p:CT_Picture",
        "tags",
        "Tags",
        "nvPicPr.nvPr.custDataLst.tags",
    ),
    (
        "p:CT_Connector",
        "tags",
        "Tags",
        "nvCxnSpPr.nvPr.custDataLst.tags",
    ),
    (
        "p:CT_GraphicalObjectFrame",
        "tags",
        "Tags",
        "nvGraphicFramePr.nvPr.custDataLst.tags",
    ),
    (
        "p:CT_GroupShape",
        "tags",
        "Tags",
        "nvGrpSpPr.nvPr.custDataLst.tags",
    ),
    ("a:CT_ShapeProperties", "frame", "Frame", "xfrm"),
    (
        "a:CT_ShapeProperties",
        "geometry",
        "Geometry | CustomGeometry",
        "prstGeom, or custGeom",
    ),
    ("a:CT_ShapeProperties", "fill", "Fill", "the fill"),
    ("a:CT_ShapeProperties", "line", "Line", "ln"),
    (
        "a:CT_ChartShapeProperties",
        "geometry",
        "Geometry | CustomGeometry",
        "prstGeom, or custGeom",
    ),
    ("a:CT_ChartShapeProperties", "fill", "Fill", "the fill"),
    ("a:CT_ChartShapeProperties", "line", "Line", "ln"),
];

fn obj(entries: Vec<(&str, Prop)>) -> Prop {
    Prop::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

/// A convenience prop's value that does not have the form the prop takes.
fn bad(message: impl Into<String>) -> Problem {
    Problem::new(Code::ValueInvalid, message)
}

fn s(v: &str) -> Prop {
    Prop::String(v.to_string())
}

/// Writes `value` at `path` inside `props`, merging with objects already there; an
/// existing leaf is a conflict.
fn put(props: &mut Props, path: &[&str], value: Prop, conflicts: &mut Vec<Problem>, from: &str) {
    let Some((head, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        match (props.get_mut(*head), value) {
            (None, v) => {
                props.insert((*head).to_string(), v);
            }
            (Some(Prop::Object(existing)), Prop::Object(new)) => {
                for (k, v) in new {
                    put(existing, &[k.as_str()], v, conflicts, from);
                }
            }
            (Some(_), _) => conflicts.push(
                Problem::new(
                    Code::PropConflict,
                    format!("{from} sets {head}, which is already given"),
                )
                .prop(from),
            ),
        }
        return;
    }
    let entry = props
        .entry((*head).to_string())
        .or_insert_with(|| Prop::Object(BTreeMap::new()));
    match entry {
        Prop::Object(inner) => put(inner, rest, value, conflicts, from),
        _ => conflicts.push(
            Problem::new(
                Code::PropConflict,
                format!("{from} writes into {head}, which is not an object"),
            )
            .prop(from),
        ),
    }
}

#[cfg(test)]
mod tests;
