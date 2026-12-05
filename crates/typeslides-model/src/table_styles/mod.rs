//! The built-in table styles a deck may name by GUID without carrying them in its
//! `ppt/tableStyles.xml`.
//!
//! PowerPoint draws such a table in the style its GUID names, drawn from the deck's
//! theme. Every style here is written in the grammar of an `a:tblStyle` and read by the
//! model's own reader, as a style the deck carries is. Each of the 74 GUIDs PowerPoint
//! offers comes from one of three origins:
//!
//! - `powerpoint.xml` is the `a:tblStyleLst` PowerPoint 16.113 keeps in its own
//!   executable, fourteen styles written as PowerPoint writes them. Those GUIDs are
//!   taken from it unchanged.
//! - The accent variants of a family are drawn from one of those fourteen. A family
//!   whose PowerPoint style is already in an accent takes the other accent in its place
//!   everywhere ([`Origin::Recolour`]); a family whose PowerPoint style is drawn in
//!   `dk1` or `tx1` takes the accent for those colours in its cells' fills and edges and
//!   keeps its text colours ([`Origin::Darken`]).
//! - Medium Style 2 is not among the fourteen and is written from a table PowerPoint
//!   drew ([`Origin::MediumStyle2`]).
//!
//! SlideGlance 1's `probes/table-styles.pptx` named every GUID on a slide of its own,
//! under every `a:tblPr` flag, and is what each origin was checked against.

use std::fmt::Write as _;

mod catalogue;

use catalogue::{BUILTIN, Origin};

use crate::read_part;
use typecore_model::schema::a;

/// PowerPoint's own `a:tblStyleLst`.
const POWERPOINT_STYLES: &str = include_str!("powerpoint.xml");

/// The built-in style `table_style_id` names (braces and case as a deck writes them),
/// or `None` for a GUID PowerPoint does not offer.
pub fn builtin(table_style_id: &str) -> Option<a::TableStyle> {
    let xml = builtin_style_xml(table_style_id)?;
    let list = format!(
        "<tblStyleLst xmlns=\"http://schemas.openxmlformats.org/drawingml/2006/main\">{xml}</tblStyleLst>"
    );
    read_part::<a::TableStyleList>(list.as_bytes())
        .ok()?
        .tbl_style
        .into_iter()
        .next()
}

/// Every built-in GUID, braces stripped, upper case.
pub fn builtin_ids() -> impl Iterator<Item = &'static str> {
    BUILTIN.iter().map(|(guid, _)| *guid)
}

/// A style ID as a GUID to compare: braces stripped, upper case.
pub fn normalize_guid(id: &str) -> String {
    id.trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .to_ascii_uppercase()
}

/// The `<tblStyle>` element of a built-in GUID, styleId included.
fn builtin_style_xml(table_style_id: &str) -> Option<String> {
    let wanted = normalize_guid(table_style_id);
    let &(guid, origin) = BUILTIN.iter().find(|(guid, _)| *guid == wanted)?;
    let xml = match origin {
        Origin::PowerPoint => powerpoint_style(guid)?.to_string(),
        Origin::Recolour { template, accent } => {
            powerpoint_style(template)?.replace("val='accent1'", &format!("val='accent{accent}'"))
        }
        Origin::Darken {
            template,
            accent,
            header,
        } => darken(powerpoint_style(template)?, accent, header),
        Origin::MediumStyle2(colour) => medium_style_2(colour),
    };
    Some(with_style_id(&xml, guid))
}

/// The `<tblStyle>` element for `guid` in PowerPoint's own list.
fn powerpoint_style(guid: &str) -> Option<&'static str> {
    let marker = format!("<tblStyle styleId='{{{guid}}}'");
    let start = POWERPOINT_STYLES.find(&marker)?;
    let len = POWERPOINT_STYLES[start..].find("</tblStyle>")? + "</tblStyle>".len();
    POWERPOINT_STYLES.get(start..start + len)
}

/// `xml` with its `styleId` set to `guid`.
fn with_style_id(xml: &str, guid: &str) -> String {
    let Some(open) = xml.find("styleId='") else {
        return xml.to_string();
    };
    let from = open + "styleId='".len();
    let Some(close) = xml[from..].find('\'') else {
        return xml.to_string();
    };
    format!("{}{{{guid}}}{}", &xml[..from], &xml[from + close..])
}

/// A `dk1` and `tx1` style recoloured into accent `accent`: within every
/// `<tcStyle>` those two colours become the accent, while `<tcTxStyle>`
/// keeps them; the header row's fill takes accent `header` where given.
fn darken(template: &str, accent: u8, header: Option<u8>) -> String {
    let target = format!("val='accent{accent}'");
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("<tcStyle>") {
        let Some(len) = rest[start..].find("</tcStyle>") else {
            break;
        };
        let end = start + len;
        out.push_str(&rest[..start]);
        out.push_str(
            &rest[start..end]
                .replace("val='dk1'", &target)
                .replace("val='tx1'", &target),
        );
        rest = &rest[end..];
    }
    out.push_str(rest);
    match header {
        Some(header) => header_fill(&out, &target, &format!("val='accent{header}'")),
        None => out,
    }
}

/// `xml` with the first `from` inside the header row's `<fill>` replaced
/// by `to`.
fn header_fill(xml: &str, from: &str, to: &str) -> String {
    let at = xml.find("<firstRow>").and_then(|row| {
        let fill = row + xml[row..].find("<fill>")?;
        Some(fill + xml[fill..].find(from)?)
    });
    match at {
        Some(at) => format!("{}{to}{}", &xml[..at], &xml[at + from.len()..]),
        None => xml.to_string(),
    }
}

/// Medium Style 2 in `colour`: a 1 pt `lt1` grid over a `tint 20000` body,
/// `tint 40000` bands in both directions, the header, the total row and
/// the two edge columns in the colour with bold `lt1` text, and a 3 pt
/// `lt1` rule under the header and over the total row
/// (`probes/table-styles.pptx`, the Medium Style 2 slides).
fn medium_style_2(colour: &str) -> String {
    let line = |w: u32| {
        format!("<ln w='{w}' cmpd='sng'><solidFill><schemeClr val='lt1'/></solidFill></ln>")
    };
    let thin = line(12_700);
    let rule = line(38_100);
    let fill = |mods: &str| {
        format!("<fill><solidFill><schemeClr val='{colour}'>{mods}</schemeClr></solidFill></fill>")
    };
    let bold = "<tcTxStyle b='on'><schemeClr val='lt1'/></tcTxStyle>";
    let edges = ["left", "right", "top", "bottom", "insideH", "insideV"]
        .iter()
        .fold(String::new(), |mut edges, edge| {
            let _ = write!(edges, "<{edge}>{thin}</{edge}>");
            edges
        });
    format!(
        "<tblStyle styleId='' styleName='Medium Style 2'>\
         <wholeTbl><tcTxStyle><schemeClr val='dk1'/></tcTxStyle>\
         <tcStyle><tcBdr>{edges}</tcBdr>{tint20}</tcStyle></wholeTbl>\
         <band1H><tcStyle><tcBdr/>{tint40}</tcStyle></band1H>\
         <band1V><tcStyle><tcBdr/>{tint40}</tcStyle></band1V>\
         <lastCol>{bold}<tcStyle><tcBdr/>{solid}</tcStyle></lastCol>\
         <firstCol>{bold}<tcStyle><tcBdr/>{solid}</tcStyle></firstCol>\
         <lastRow>{bold}<tcStyle><tcBdr><top>{rule}</top></tcBdr>{solid}</tcStyle></lastRow>\
         <firstRow>{bold}<tcStyle><tcBdr><bottom>{rule}</bottom></tcBdr>{solid}</tcStyle></firstRow>\
         </tblStyle>",
        tint20 = fill("<tint val='20000'/>"),
        tint40 = fill("<tint val='40000'/>"),
        solid = fill(""),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_powerpoint_style_is_taken_unchanged() {
        let mut taken = 0;
        for &(guid, origin) in BUILTIN {
            if origin != Origin::PowerPoint {
                continue;
            }
            let file = powerpoint_style(guid).expect("in PowerPoint's list");
            assert_eq!(builtin_style_xml(guid).as_deref(), Some(file));
            taken += 1;
        }
        // The file holds fourteen styles and every one of them is used.
        assert_eq!(taken, 14);
        assert_eq!(POWERPOINT_STYLES.matches("<tblStyle ").count(), 14);
    }

    #[test]
    fn every_template_is_in_powerpoint_s_list() {
        for &(_, origin) in BUILTIN {
            if let Origin::Recolour { template, .. } | Origin::Darken { template, .. } = origin {
                assert!(powerpoint_style(template).is_some(), "{template}");
            }
        }
    }

    #[test]
    fn the_74_guids_are_distinct_and_each_names_itself() {
        assert_eq!(BUILTIN.len(), 74);
        for (i, &(guid, _)) in BUILTIN.iter().enumerate() {
            assert!(
                BUILTIN[..i].iter().all(|(other, _)| *other != guid),
                "{guid}"
            );
            let xml = builtin_style_xml(guid).expect("every GUID has a definition");
            assert!(
                xml.starts_with(&format!("<tblStyle styleId='{{{guid}}}'")),
                "{guid}"
            );
        }
    }

    #[test]
    fn every_builtin_reads_into_the_model_with_its_own_id() {
        for guid in builtin_ids() {
            let style = builtin(&format!("{{{}}}", guid.to_ascii_lowercase())).expect(guid);
            assert_eq!(
                normalize_guid(style.style_id.as_deref().unwrap_or_default()),
                guid
            );
            assert!(
                style.whole_tbl.is_some() || style.first_row.is_some(),
                "{guid}"
            );
        }
        assert!(builtin("{00000000-0000-0000-0000-000000000000}").is_none());
    }

    #[test]
    fn darkening_recolours_cell_styles_and_keeps_text() {
        let xml = darken(
            "<firstRow><tcTxStyle><schemeClr val='tx1'/></tcTxStyle><tcStyle><fill><schemeClr val='dk1'/></fill></tcStyle></firstRow>",
            3,
            Some(4),
        );
        assert_eq!(
            xml,
            "<firstRow><tcTxStyle><schemeClr val='tx1'/></tcTxStyle><tcStyle><fill><schemeClr val='accent4'/></fill></tcStyle></firstRow>"
        );
    }
}
