//! The XML parts PowerPoint's repair of a slide layout or slide master writes: the layout and
//! master it makes again and the empty ones it adds (`repair_layers`), in the language of its
//! interface (`repair_text`).

use crate::repair_text::{RepairLanguage, RepairText};
use typecore_package::DECLARATION;
use typeslides_model::resolve::{body_style_levels, other_margin, title_style_levels};

pub(crate) const NAMESPACES: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
pub(crate) const GROUP: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";

/// The `<p:sp>` of a placeholder of a layout the repair makes again: no position of its own, the
/// prompt `text` in the paragraphs `levels` (each `(level, text)`), none for a date, footer or
/// slide number.
fn layout_placeholder(
    language: RepairLanguage,
    (id, name, ph): (usize, &str, &str),
    levels: &[(usize, &'static str)],
) -> String {
    let run = language.text("run-attributes");
    let end = language.text("end-attributes");
    let paragraphs: String = if levels.is_empty() {
        format!("<a:p><a:endParaRPr {end}/></a:p>")
    } else {
        levels
            .iter()
            .map(|(level, text)| {
                let level = if levels.len() > 1 {
                    format!("<a:pPr lvl=\"{level}\"/>")
                } else {
                    String::new()
                };
                format!("<a:p>{level}<a:r><a:rPr {run}/><a:t>{text}</a:t></a:r></a:p>")
            })
            .collect()
    };
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name} {n}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>",
        n = id - 1,
    )
}

/// The five prompt paragraphs of a body placeholder, from the first level to the fifth.
pub(crate) fn body_levels(language: RepairLanguage) -> Vec<(usize, &'static str)> {
    vec![
        (0, language.text("text-prompt")),
        (1, language.text("level-2")),
        (2, language.text("level-3")),
        (3, language.text("level-4")),
        (4, language.text("level-5")),
    ]
}

/// The layout PowerPoint makes of a damaged one: a title and text layout with no name, a
/// placeholder for each the master holds, inheriting from it.
pub(crate) fn remade_layout(language: RepairLanguage, kinds: &[bool; 3]) -> String {
    let mut shapes = layout_placeholder(
        language,
        (2, language.text("layout-title"), "type=\"title\""),
        &[(0, language.text("title-prompt"))],
    );
    shapes.push_str(&layout_placeholder(
        language,
        (
            3,
            language.text("placeholder-text"),
            "type=\"body\" idx=\"1\"",
        ),
        &body_levels(language),
    ));
    for (n, (held, (key, ph))) in kinds
        .iter()
        .zip([
            ("placeholder-date", "type=\"dt\" idx=\"10\""),
            ("placeholder-footer", "type=\"ftr\" idx=\"11\""),
            ("placeholder-number", "type=\"sldNum\" idx=\"12\""),
        ])
        .enumerate()
    {
        if *held {
            shapes.push_str(&layout_placeholder(
                language,
                (n + 4, language.text(key), ph),
                &[],
            ));
        }
    }
    format!(
        "{DECLARATION}<p:sldLayout {NAMESPACES} type=\"tx\"><p:cSld><p:spTree>{GROUP}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
    )
}

/// The layout the slides that followed a damaged layout follow after the repair: a title and
/// text layout with no shape.
pub(crate) fn empty_layout() -> String {
    format!(
        "{DECLARATION}<p:sldLayout {NAMESPACES} type=\"tx\"><p:cSld><p:spTree>{GROUP}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
    )
}

pub(crate) const CLR_MAP: &str = "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>";
pub(crate) const BACKGROUND: &str =
    "<p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg>";

/// The master with no shape PowerPoint adds beside the one it made again.
pub(crate) fn empty_master() -> String {
    format!(
        "{DECLARATION}<p:sldMaster {NAMESPACES}><p:cSld>{BACKGROUND}<p:spTree>{GROUP}</p:spTree></p:cSld>{CLR_MAP}{styles}</p:sldMaster>",
        styles = text_styles(),
    )
}

/// The default text styles of a master: PowerPoint's built-in title and body styles
/// ([`title_style_levels`], [`body_style_levels`]) and nine other levels of 18 pt.
pub(crate) fn text_styles() -> String {
    let other: String = (1..=9u32)
        .map(|n| {
            let mar = other_margin(n);
            format!(
                "<a:lvl{n}pPr marL=\"{mar}\" algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"1\" hangingPunct=\"1\"><a:defRPr sz=\"1800\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:defRPr></a:lvl{n}pPr>"
            )
        })
        .collect();
    format!(
        "<p:txStyles><p:titleStyle>{title}</p:titleStyle><p:bodyStyle>{body}</p:bodyStyle><p:otherStyle><a:defPPr><a:defRPr lang=\"en-US\"/></a:defPPr>{other}</p:otherStyle></p:txStyles>",
        title = title_style_levels(),
        body = body_style_levels(),
    )
}
