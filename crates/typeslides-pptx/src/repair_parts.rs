//! The XML parts PowerPoint's repair of a slide layout or slide master writes: the layout and
//! master it makes again and the empty ones it adds (`repair_layers`), in the language of its
//! interface (`repair_text`).

use crate::repair_text::{RepairLanguage, RepairText};
use typecore_package::DECLARATION;
use typecore_package::RepairDate;

const NAMESPACES: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const GROUP: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";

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
fn body_levels(language: RepairLanguage) -> Vec<(usize, &'static str)> {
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

const CLR_MAP: &str = "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>";
const BACKGROUND: &str = "<p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg>";

/// The master with no shape PowerPoint adds beside the one it made again.
pub(crate) fn empty_master() -> String {
    format!(
        "{DECLARATION}<p:sldMaster {NAMESPACES}><p:cSld>{BACKGROUND}<p:spTree>{GROUP}</p:spTree></p:cSld>{CLR_MAP}{styles}</p:sldMaster>",
        styles = text_styles(),
    )
}

/// The default text styles of a master: a 44 pt title and nine body levels from 28 pt down to
/// 18 pt, bulleted, and nine other levels of 18 pt.
fn text_styles() -> String {
    let levels = |body: bool| -> String {
        (1..=9)
            .map(|n| {
                let (mar, indent, size, before) = if body {
                    (
                        228_600 + 457_200 * (n - 1),
                        "indent=\"-228600\" ",
                        [2800, 2400, 2000, 1800, 1800, 1800, 1800, 1800, 1800][n as usize - 1],
                        if n == 1 { 1000 } else { 500 },
                    )
                } else {
                    (457_200 * (n - 1), "", 1800, 0)
                };
                let spacing = if body {
                    format!(
                        "<a:lnSpc><a:spcPct val=\"90000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"{before}\"/></a:spcBef><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>"
                    )
                } else {
                    String::new()
                };
                format!(
                    "<a:lvl{n}pPr marL=\"{mar}\" {indent}algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"1\" hangingPunct=\"1\">{spacing}<a:defRPr sz=\"{size}\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:defRPr></a:lvl{n}pPr>"
                )
            })
            .collect()
    };
    format!(
        "<p:txStyles><p:titleStyle><a:lvl1pPr algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"1\" hangingPunct=\"1\"><a:lnSpc><a:spcPct val=\"90000\"/></a:lnSpc><a:spcBef><a:spcPct val=\"0\"/></a:spcBef><a:buNone/><a:defRPr sz=\"4400\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/><a:ea typeface=\"+mj-ea\"/><a:cs typeface=\"+mj-cs\"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle>{body}</p:bodyStyle><p:otherStyle><a:defPPr><a:defRPr lang=\"en-US\"/></a:defPPr>{other}</p:otherStyle></p:txStyles>",
        body = levels(true),
        other = levels(false),
    )
}

/// The default master PowerPoint makes of a damaged one: the title, text, date, footer and slide
/// number placeholders in their usual places and the default text styles, listing the layouts in
/// `layouts` (`(id, relationship id)`).
pub(crate) fn default_master(
    language: RepairLanguage,
    today: Option<RepairDate>,
    layouts: &[(u64, String)],
) -> String {
    let list: String = layouts
        .iter()
        .map(|(id, rid)| format!("<p:sldLayoutId id=\"{id}\" r:id=\"{rid}\"/>"))
        .collect();
    let run = language.text("run-attributes");
    let end = language.text("end-attributes");
    let date_text = today.map(|d| language.date_text(d)).unwrap_or_default();
    // A footer placeholder and the two that hold a field: the date and the slide number.
    let small = |id: usize, key: &str, kind: &str, size: &str, x: u32, w: u32, algn: &str| {
        let idx = id - 2;
        let name = language.text(key);
        let text = match kind {
            "dt" => format!(
                "<a:fld id=\"{{3E8B5E10-0000-4000-8000-000000000{idx:03}}}\" type=\"datetimeFigureOut\"><a:rPr {run} smtClean=\"0\"/><a:t>{date_text}</a:t></a:fld><a:endParaRPr {end}/>"
            ),
            "sldNum" => format!(
                "<a:fld id=\"{{3E8B5E10-0000-4000-8000-000000000{idx:03}}}\" type=\"slidenum\"><a:rPr {run} smtClean=\"0\"/><a:t>‹#›</a:t></a:fld><a:endParaRPr {end}/>"
            ),
            _ => format!("<a:endParaRPr {end}/>"),
        };
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name} {n}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"{kind}\" sz=\"{size}\" idx=\"{idx}\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"6356350\"/><a:ext cx=\"{w}\" cy=\"365125\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr vert=\"horz\" lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" rtlCol=\"0\" anchor=\"ctr\"/><a:lstStyle><a:lvl1pPr algn=\"{algn}\"><a:defRPr sz=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"><a:tint val=\"82000\"/></a:schemeClr></a:solidFill></a:defRPr></a:lvl1pPr></a:lstStyle><a:p>{text}</a:p></p:txBody></p:sp>",
            n = id - 1,
        )
    };
    let paragraphs: String = body_levels(language)
        .iter()
        .map(|(level, text)| {
            format!("<a:p><a:pPr lvl=\"{level}\"/><a:r><a:rPr {run}/><a:t>{text}</a:t></a:r></a:p>")
        })
        .collect();
    format!(
        "{DECLARATION}<p:sldMaster {NAMESPACES}><p:cSld>{BACKGROUND}<p:spTree>{GROUP}\
<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"{title_name} 1\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"838200\" y=\"365125\"/><a:ext cx=\"10515600\" cy=\"1325563\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr vert=\"horz\" lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" rtlCol=\"0\" anchor=\"ctr\"><a:normAutofit/></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr {run}/><a:t>{title_prompt}</a:t></a:r></a:p></p:txBody></p:sp>\
<p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"{text_name} 2\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"838200\" y=\"1825625\"/><a:ext cx=\"10515600\" cy=\"4351338\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr vert=\"horz\" lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" rtlCol=\"0\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{paragraphs}</p:txBody></p:sp>\
{date}{footer}{number}</p:spTree></p:cSld>{CLR_MAP}<p:sldLayoutIdLst>{list}</p:sldLayoutIdLst>{styles}</p:sldMaster>",
        title_name = language.text("placeholder-title"),
        text_name = language.text("placeholder-text"),
        title_prompt = language.text("title-prompt"),
        date = small(4, "placeholder-date", "dt", "half", 838_200, 2_743_200, "l"),
        footer = small(
            5,
            "placeholder-footer",
            "ftr",
            "quarter",
            4_038_600,
            4_114_800,
            "ctr"
        ),
        number = small(
            6,
            "placeholder-number",
            "sldNum",
            "quarter",
            8_610_600,
            2_743_200,
            "r"
        ),
        styles = text_styles(),
    )
}
