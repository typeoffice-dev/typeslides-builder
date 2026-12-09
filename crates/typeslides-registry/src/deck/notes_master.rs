//! The notes master a deck gets when it writes notes and no `NotesMaster`.
//!
//! The master is PowerPoint's default (PowerPoint 16.114에서 측정): header and date at
//! the top, the slide image, the notes body, footer and slide number at the bottom, and
//! a 12 pt notes text style. On the default 7.5 in by 10 in notes page the slide image
//! is 3,086,100 EMU high at 1,143,000 EMU from the top, as wide as the slide's aspect
//! makes it and centred across the page, past its edges for a slide wider than the
//! page; the other boxes do not depend on the slide. A deck whose notes page has
//! another size gets every box scaled by the page's width and height.

use typecore_ooxml::ReadError;
use typecore_ooxml::value::Emu;
use typeslides_model::deck::{Deck, NotesMaster};
use typeslides_model::read_part;
use typeslides_model::schema::p;

/// PowerPoint's default notes page, 7.5 in by 10 in, in EMU.
const PAGE: (i64, i64) = (6_858_000, 9_144_000);
/// PowerPoint's default slide, 13.333 in by 7.5 in, in EMU.
const SLIDE: (i64, i64) = (12_192_000, 6_858_000);
/// The slide image's top and height on the default page.
const IMAGE_Y: i64 = 1_143_000;
const IMAGE_HEIGHT: i64 = 3_086_100;

/// A box on the default page: x, y, width, height.
type Box4 = (i64, i64, i64, i64);
const HEADER: Box4 = (0, 0, 2_971_800, 458_788);
const DATE: Box4 = (3_884_613, 0, 2_971_800, 458_788);
const BODY: Box4 = (685_800, 4_400_550, 5_486_400, 3_600_450);
const FOOTER: Box4 = (0, 8_685_213, 2_971_800, 458_787);
const NUMBER: Box4 = (3_884_613, 8_685_213, 2_971_800, 458_787);

/// PowerPoint's default notes master for `deck`, with the theme of its first slide master:
/// the master a notes page of a deck that has none is drawn under.
///
/// # Errors
///
/// a [`ReadError`] when the master does not read back, which no size can cause.
pub fn default_notes_master_of(deck: &Deck) -> Result<NotesMaster, ReadError> {
    Ok(NotesMaster {
        master: default_notes_page_master(deck)?,
        rels: Vec::new(),
        theme: deck
            .masters
            .first()
            .map(|m| m.theme.clone())
            .unwrap_or_default(),
        theme_rels: Vec::new(),
    })
}

/// PowerPoint's default notes master part for `deck`'s slide and notes page sizes.
///
/// # Errors
///
/// a [`ReadError`] when the master does not read back, which no size can cause.
pub(super) fn default_notes_page_master(deck: &Deck) -> Result<p::NotesMaster, ReadError> {
    let size = |cx: Option<Emu>, cy: Option<Emu>| cx.zip(cy);
    let slide = deck
        .presentation
        .sld_sz
        .as_deref()
        .and_then(|s| size(s.cx, s.cy));
    let page = deck
        .presentation
        .notes_sz
        .as_deref()
        .and_then(|s| size(s.cx, s.cy));
    default_notes_master(slide, page)
}

/// PowerPoint's default notes master for a deck whose slides are `slide` and whose
/// notes pages are `page`, both in EMU.
///
/// # Errors
///
/// a [`ReadError`] when the master does not read back, which no size can cause.
pub(super) fn default_notes_master(
    slide: Option<(Emu, Emu)>,
    page: Option<(Emu, Emu)>,
) -> Result<p::NotesMaster, ReadError> {
    let (sw, sh) = slide.map_or(SLIDE, |(w, h)| (w.0, h.0));
    let (pw, ph) = page.map_or(PAGE, |(w, h)| (w.0, h.0));
    let sx = |v: i64| scale(v, pw, PAGE.0);
    let sy = |v: i64| scale(v, ph, PAGE.1);
    let at = |(x, y, w, h): Box4| (sx(x), sy(y), sx(w), sy(h));
    let image_height = sy(IMAGE_HEIGHT);
    let image_width = if sh > 0 {
        scale(image_height, sw, sh)
    } else {
        sx(BODY.2)
    };
    let image = (
        (pw - image_width).div_euclid(2),
        sy(IMAGE_Y),
        image_width,
        image_height,
    );
    let xml = master_xml(
        at(HEADER),
        at(DATE),
        image,
        at(BODY),
        at(FOOTER),
        at(NUMBER),
    );
    read_part(xml.as_bytes())
}

/// `value * num / den`, rounded to the nearest EMU.
fn scale(value: i64, num: i64, den: i64) -> i64 {
    if den == 0 {
        return value;
    }
    let wide = i128::from(value) * i128::from(num);
    let den = i128::from(den);
    let half = den / 2;
    let rounded = if wide >= 0 {
        (wide + half) / den
    } else {
        (wide - half) / den
    };
    i64::try_from(rounded).unwrap_or(value)
}

fn xfrm((x, y, w, h): Box4) -> String {
    format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>"#)
}

/// A text placeholder: its id, name, placeholder attributes, box, body anchor,
/// level-one alignment and paragraph.
fn text_placeholder(
    id: u32,
    name: &str,
    ph: &str,
    at: Box4,
    anchor: &str,
    align: Option<&str>,
    paragraph: &str,
) -> String {
    let list = align.map_or_else(
        || "<a:lstStyle/>".to_string(),
        |al| {
            format!(
                r#"<a:lstStyle><a:lvl1pPr algn="{al}"><a:defRPr sz="1200"/></a:lvl1pPr></a:lstStyle>"#
            )
        },
    );
    format!(
        concat!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>"#,
            r#"<p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr>"#,
            r#"<p:spPr>{xfrm}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>"#,
            r#"<p:txBody><a:bodyPr vert="horz" lIns="91440" tIns="45720" rIns="91440" bIns="45720" rtlCol="0"{anchor}/>"#,
            r#"{list}{paragraph}</p:txBody></p:sp>"#,
        ),
        id = id,
        name = name,
        ph = ph,
        xfrm = xfrm(at),
        anchor = anchor,
        list = list,
        paragraph = paragraph,
    )
}

fn master_xml(
    header: Box4,
    date: Box4,
    image: Box4,
    body: Box4,
    footer: Box4,
    number: Box4,
) -> String {
    let empty = "<a:p><a:endParaRPr/></a:p>";
    let date_field = r#"<a:p><a:fld id="{D1F2B8C4-6E0A-4B5C-9C1E-2A7F3D4B5E60}" type="datetimeFigureOut"><a:rPr/><a:t></a:t></a:fld><a:endParaRPr/></a:p>"#;
    let number_field = r#"<a:p><a:fld id="{B7E4C2A9-3D5F-4E1B-8A6C-9F0D2E3B4A51}" type="slidenum"><a:rPr/><a:t>‹#›</a:t></a:fld><a:endParaRPr/></a:p>"#;
    let mut style = String::from("<p:notesStyle>");
    for level in 1..=9 {
        let indent = 457_200 * (level - 1);
        style.push_str(&format!(
            concat!(
                r#"<a:lvl{l}pPr marL="{m}" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">"#,
                r#"<a:defRPr sz="1200" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>"#,
                r#"<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl{l}pPr>"#,
            ),
            l = level,
            m = indent,
        ));
    }
    style.push_str("</p:notesStyle>");
    format!(
        concat!(
            r#"<p:notesMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
            r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#,
            r#"<p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree>"#,
            r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"#,
            r#"<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#,
            "{header}{date}",
            r#"<p:sp><p:nvSpPr><p:cNvPr id="4" name="Slide Image Placeholder 3"/>"#,
            r#"<p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr>"#,
            r#"<p:nvPr><p:ph type="sldImg" idx="2"/></p:nvPr></p:nvSpPr>"#,
            r#"<p:spPr>{image}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>"#,
            r#"<a:ln w="12700"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln></p:spPr></p:sp>"#,
            "{body}{footer}{number}",
            r#"</p:spTree></p:cSld>"#,
            r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" "#,
            r#"accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#,
            "{style}</p:notesMaster>",
        ),
        header = text_placeholder(
            2,
            "Header Placeholder 1",
            r#"type="hdr" sz="quarter""#,
            header,
            "",
            Some("l"),
            empty
        ),
        date = text_placeholder(
            3,
            "Date Placeholder 2",
            r#"type="dt" idx="1""#,
            date,
            "",
            Some("r"),
            date_field
        ),
        image = xfrm(image),
        body = text_placeholder(
            5,
            "Notes Placeholder 4",
            r#"type="body" sz="quarter" idx="3""#,
            body,
            "",
            None,
            empty
        ),
        footer = text_placeholder(
            6,
            "Footer Placeholder 5",
            r#"type="ftr" sz="quarter" idx="4""#,
            footer,
            r#" anchor="b""#,
            Some("l"),
            empty
        ),
        number = text_placeholder(
            7,
            "Slide Number Placeholder 6",
            r#"type="sldNum" sz="quarter" idx="5""#,
            number,
            r#" anchor="b""#,
            Some("r"),
            number_field
        ),
        style = style,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_box(slide: (i64, i64)) -> Box4 {
        let master =
            default_notes_master(Some((Emu(slide.0), Emu(slide.1))), None).expect("reads back");
        let tree = master.c_sld.and_then(|c| c.sp_tree).expect("a shape tree");
        tree.choice
            .iter()
            .find_map(|c| match c {
                p::GroupShapeChoiceChoice::Sp(s) => {
                    let ph = s.nv_sp_pr.as_deref()?.nv_pr.as_deref()?.ph.as_deref()?;
                    if ph.type_.as_ref() != Some(&p::PlaceholderType::SldImg) {
                        return None;
                    }
                    let x = s.sp_pr.as_deref()?.xfrm.as_deref()?;
                    let off = x.off.as_deref()?;
                    let ext = x.ext.as_deref()?;
                    Some((off.x?.0, off.y?.0, ext.cx?.0, ext.cy?.0))
                }
                _ => None,
            })
            .expect("a slide image placeholder")
    }

    #[test]
    fn the_slide_image_follows_the_slide_aspect_as_powerpoint_lays_it_out() {
        // Read from the notes masters PowerPoint 16.114 writes for these slide sizes.
        assert_eq!(
            image_box((12_192_000, 6_858_000)),
            (685_800, 1_143_000, 5_486_400, 3_086_100)
        );
        assert_eq!(
            image_box((9_144_000, 6_858_000)),
            (1_371_600, 1_143_000, 4_114_800, 3_086_100)
        );
        assert_eq!(
            image_box((6_858_000, 6_858_000)),
            (1_885_950, 1_143_000, 3_086_100, 3_086_100)
        );
        assert_eq!(
            image_box((6_350_000, 6_858_000)),
            (2_000_250, 1_143_000, 2_857_500, 3_086_100)
        );
        assert_eq!(
            image_box((15_240_000, 6_858_000)),
            (0, 1_143_000, 6_858_000, 3_086_100)
        );
        assert_eq!(
            image_box((20_320_000, 6_858_000)),
            (-1_143_000, 1_143_000, 9_144_000, 3_086_100)
        );
    }

    #[test]
    fn the_master_has_every_placeholder_of_powerpoints_default() {
        let master = default_notes_master(None, None).expect("reads back");
        let tree = master.c_sld.and_then(|c| c.sp_tree).expect("a shape tree");
        let kinds: Vec<_> = tree
            .choice
            .iter()
            .filter_map(|c| match c {
                p::GroupShapeChoiceChoice::Sp(s) => s
                    .nv_sp_pr
                    .as_deref()?
                    .nv_pr
                    .as_deref()?
                    .ph
                    .as_deref()?
                    .type_
                    .clone(),
                _ => None,
            })
            .collect();
        assert_eq!(
            kinds,
            [
                p::PlaceholderType::Hdr,
                p::PlaceholderType::Dt,
                p::PlaceholderType::SldImg,
                p::PlaceholderType::Body,
                p::PlaceholderType::Ftr,
                p::PlaceholderType::SldNum,
            ]
        );
        assert!(master.notes_style.is_some());
    }
}
