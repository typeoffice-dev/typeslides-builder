//! PowerPoint's default page masters, as PowerPoint 16.114 writes them: the notes master a deck
//! gets when it writes notes and no `NotesMaster`, and the two masters the notes master view and
//! the handout master view show, and write down, in a deck that has none.
//!
//! - The notes master holds header and date at the top, the slide image, the notes body, footer
//!   and slide number at the bottom, and a 12 pt notes text style. On the default 7.5 in by
//!   10 in notes page the slide image is 3,086,100 EMU high at 1,143,000 EMU from the top, as
//!   wide as the slide's aspect makes it and centred across the page, past its edges for a slide
//!   wider than the page; the other boxes do not depend on the slide.
//! - The handout master holds header, date, footer and slide number in the same boxes.
//!
//! The notes master a build makes takes the theme of the first slide master, with the pictures its
//! fills refer to, so the notes of a deck that states no notes master are set in the deck's own
//! faces. A master its view writes into a deck takes PowerPoint's default theme
//! ([`default_theme`]), whatever theme the slide masters have; the notes master of a deck whose
//! notes pages are drawn already keeps the theme they are drawn under.
//!
//! A deck whose notes page has another size gets every box scaled by the page's width and height.

use std::fmt::Write as _;

use typecore_model::language::Language;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;
use typecore_ooxml::ReadError;
use typecore_ooxml::value::Emu;

use crate::deck::{Deck, HandoutMaster, NotesMaster};
use crate::default_theme::{default_theme, escaped};
use crate::names::deck_language;
use crate::read_part;
use crate::schema::p;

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

/// What a page master written into a deck says in the language of the application, as PowerPoint
/// writes it: the names of its placeholders, each followed by its number, the prompts of the
/// notes body's five levels and the date its date field was filled with.
#[derive(Debug, Clone)]
pub struct PageMasterWords {
    pub header: &'static str,
    pub date: &'static str,
    pub slide_image: &'static str,
    pub notes: &'static str,
    pub footer: &'static str,
    pub slide_number: &'static str,
    /// The prompts of the body's levels and the attributes of their runs, as XML
    /// (`lang="ko-KR" altLang="en-US"`); none leaves the body empty.
    pub levels: Option<([&'static str; 5], &'static str)>,
    /// The date the date field shows until it is drawn anew.
    pub today: String,
    /// The language tag of the header, the date, the footer and the number.
    pub language: Option<&'static str>,
    /// The language of the default theme the master takes; none takes the theme of the deck's
    /// first slide master.
    pub theme: Option<Language>,
}

/// The words of the masters a build makes for a deck that states none: nothing in them prompts.
const UNSAID: PageMasterWords = PageMasterWords {
    header: "Header Placeholder",
    date: "Date Placeholder",
    slide_image: "Slide Image Placeholder",
    notes: "Notes Placeholder",
    footer: "Footer Placeholder",
    slide_number: "Slide Number Placeholder",
    levels: None,
    today: String::new(),
    language: None,
    theme: None,
};

/// PowerPoint's default notes master for `deck`: the master a notes page of a deck that has none
/// is drawn under.
///
/// # Errors
///
/// a [`ReadError`] when the master does not read back, which no size can cause.
pub fn default_notes_master_of(deck: &Deck) -> Result<NotesMaster, ReadError> {
    written_notes_master(deck, &UNSAID)
}

/// PowerPoint's default handout master for `deck`, under the default theme in the language the
/// deck declares: the page the handout master view of a deck that has none shows.
///
/// # Errors
///
/// a [`ReadError`] when the master does not read back, which no size can cause.
pub fn default_handout_master_of(deck: &Deck) -> Result<HandoutMaster, ReadError> {
    let words = PageMasterWords {
        theme: Some(deck_language(deck)),
        ..UNSAID
    };
    written_handout_master(deck, &words)
}

/// The notes master PowerPoint writes into `deck` when its view is entered, saying `words`. One
/// the deck was given for the notes it holds gives its theme.
///
/// # Errors
///
/// a [`ReadError`] when the master does not read back, which no size and no words can cause.
pub fn written_notes_master(
    deck: &Deck,
    words: &PageMasterWords,
) -> Result<NotesMaster, ReadError> {
    let (theme, theme_rels) = match &deck.notes_master {
        Some(given) => (given.theme.clone(), given.theme_rels.clone()),
        None => theme_for(deck, words)?,
    };
    Ok(NotesMaster {
        master: notes_master(sizes_of(deck), words)?,
        rels: Vec::new(),
        theme,
        theme_rels,
    })
}

/// The handout master PowerPoint writes into `deck` when its view is entered, saying `words`.
///
/// # Errors
///
/// a [`ReadError`] when the master does not read back, which no size and no words can cause.
pub fn written_handout_master(
    deck: &Deck,
    words: &PageMasterWords,
) -> Result<HandoutMaster, ReadError> {
    let (theme, theme_rels) = theme_for(deck, words)?;
    Ok(HandoutMaster {
        master: handout_master(sizes_of(deck), words)?,
        rels: Vec::new(),
        theme,
        theme_rels,
    })
}

/// The theme a page master saying `words` takes in `deck`, with what it refers to.
fn theme_for(
    deck: &Deck,
    words: &PageMasterWords,
) -> Result<(a::OfficeStyleSheet, Vec<Relationship>), ReadError> {
    match words.theme {
        Some(language) => Ok((default_theme(language)?, Vec::new())),
        None => Ok(first_theme(deck)),
    }
}

/// The theme of `deck`'s first slide master with what it refers to, which the notes master a
/// build makes for the deck takes.
#[must_use]
pub fn first_theme(deck: &Deck) -> (a::OfficeStyleSheet, Vec<Relationship>) {
    deck.masters
        .first()
        .map(|m| (m.theme.clone(), m.theme_rels.clone()))
        .unwrap_or_default()
}

/// PowerPoint's default notes master part for `deck`'s slide and notes page sizes.
///
/// # Errors
///
/// a [`ReadError`] when the master does not read back, which no size can cause.
pub fn default_notes_page_master(deck: &Deck) -> Result<p::NotesMaster, ReadError> {
    notes_master(sizes_of(deck), &UNSAID)
}

/// The sizes a page master is laid out for, in EMU.
#[derive(Clone, Copy)]
struct Sizes {
    slide: (i64, i64),
    page: (i64, i64),
}

/// The slide's and the notes page's size of `deck`, PowerPoint's defaults where it states none.
fn sizes_of(deck: &Deck) -> Sizes {
    let size = |cx: Option<Emu>, cy: Option<Emu>| cx.zip(cy).map(|(cx, cy)| (cx.0, cy.0));
    let slide = deck.presentation.sld_sz.as_deref();
    let page = deck.presentation.notes_sz.as_deref();
    Sizes {
        slide: slide.and_then(|s| size(s.cx, s.cy)).unwrap_or(SLIDE),
        page: page.and_then(|s| size(s.cx, s.cy)).unwrap_or(PAGE),
    }
}

impl Sizes {
    /// The box `(x, y, w, h)` of the default page on this page.
    fn at(self, (x, y, w, h): Box4) -> Box4 {
        let across = |v: i64| scale(v, self.page.0, PAGE.0);
        let down = |v: i64| scale(v, self.page.1, PAGE.1);
        (across(x), down(y), across(w), down(h))
    }

    /// The slide image's box: as wide as the slide's aspect makes it, centred across the page.
    fn image(self) -> Box4 {
        let (_, y, _, height) = self.at((0, IMAGE_Y, 0, IMAGE_HEIGHT));
        let (sw, sh) = self.slide;
        let width = match sh > 0 {
            true => scale(height, sw, sh),
            false => self.at(BODY).2,
        };
        ((self.page.0 - width).div_euclid(2), y, width, height)
    }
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

/// The shapes of a page master, numbered from 2 in the order they are written.
struct Shapes<'w> {
    words: &'w PageMasterWords,
    sizes: Sizes,
    next: u32,
    xml: String,
}

impl Shapes<'_> {
    /// The id of the next shape and its name: `name` and the number before the id.
    fn named(&mut self, name: &str) -> (u32, String) {
        let id = self.next;
        self.next += 1;
        (id, format!("{} {}", escaped(name), id - 1))
    }

    /// The language of a header's, a date's, a footer's or a number's letters, as an attribute.
    fn language(&self) -> String {
        self.words
            .language
            .map_or_else(String::new, |tag| format!(r#" lang="{}""#, escaped(tag)))
    }

    /// A paragraph of no letters.
    fn empty(&self) -> String {
        format!("<a:p><a:endParaRPr{}/></a:p>", self.language())
    }

    /// A paragraph of the one field `kind`, identified by `id` and last filled with `text`.
    fn field(&self, id: &str, kind: &str, text: &str) -> String {
        let language = self.language();
        format!(
            concat!(
                r#"<a:p><a:fld id="{{{id}}}" type="{kind}"><a:rPr{language}/><a:t>{text}</a:t></a:fld>"#,
                "<a:endParaRPr{language}/></a:p>",
            ),
            id = id,
            kind = kind,
            language = language,
            text = escaped(text),
        )
    }

    /// A text placeholder: its name, placeholder attributes, box, body anchor, level-one
    /// alignment and paragraphs.
    fn text(
        &mut self,
        name: &str,
        ph: &str,
        at: Box4,
        (anchor, align): (&str, Option<&str>),
        paragraphs: &str,
    ) {
        let (id, name) = self.named(name);
        let list = align.map_or_else(
            || "<a:lstStyle/>".to_string(),
            |al| {
                format!(
                    r#"<a:lstStyle><a:lvl1pPr algn="{al}"><a:defRPr sz="1200"/></a:lvl1pPr></a:lstStyle>"#
                )
            },
        );
        let _ = write!(
            self.xml,
            concat!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>"#,
                r#"<p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr>"#,
                r#"<p:spPr>{xfrm}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>"#,
                r#"<p:txBody><a:bodyPr vert="horz" lIns="91440" tIns="45720" rIns="91440" bIns="45720" rtlCol="0"{anchor}/>"#,
                r#"{list}{paragraphs}</p:txBody></p:sp>"#,
            ),
            id = id,
            name = name,
            ph = ph,
            xfrm = xfrm(self.sizes.at(at)),
            anchor = anchor,
            list = list,
            paragraphs = paragraphs,
        );
    }

    /// The header, whose placeholder is `ph`.
    fn header(&mut self, ph: &str) {
        let paragraphs = self.empty();
        self.text(self.words.header, ph, HEADER, ("", Some("l")), &paragraphs);
    }

    /// The date, whose placeholder is `ph`.
    fn date(&mut self, ph: &str) {
        let paragraphs = self.field(
            "D1F2B8C4-6E0A-4B5C-9C1E-2A7F3D4B5E60",
            "datetimeFigureOut",
            &self.words.today,
        );
        self.text(self.words.date, ph, DATE, ("", Some("r")), &paragraphs);
    }

    /// The slide image: a frame with no fill, which the slide's picture stands in.
    fn slide_image(&mut self) {
        let (id, name) = self.named(self.words.slide_image);
        let _ = write!(
            self.xml,
            concat!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/>"#,
                r#"<p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr>"#,
                r#"<p:nvPr><p:ph type="sldImg" idx="2"/></p:nvPr></p:nvSpPr>"#,
                r#"<p:spPr>{xfrm}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>"#,
                r#"<a:ln w="12700"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln></p:spPr></p:sp>"#,
            ),
            id = id,
            name = name,
            xfrm = xfrm(self.sizes.image()),
        );
    }

    /// The notes body, prompting for its five levels where the words say so.
    fn notes(&mut self) {
        let paragraphs = match self.words.levels {
            None => self.empty(),
            Some((levels, run)) => levels
                .iter()
                .enumerate()
                .map(|(level, text)| {
                    format!(
                        r#"<a:p><a:pPr lvl="{level}"/><a:r><a:rPr {run}/><a:t>{}</a:t></a:r></a:p>"#,
                        escaped(text),
                    )
                })
                .collect(),
        };
        self.text(
            self.words.notes,
            r#"type="body" sz="quarter" idx="3""#,
            BODY,
            ("", None),
            &paragraphs,
        );
    }

    /// The footer, whose placeholder is `ph`.
    fn footer(&mut self, ph: &str) {
        let paragraphs = self.empty();
        let set = (r#" anchor="b""#, Some("l"));
        self.text(self.words.footer, ph, FOOTER, set, &paragraphs);
    }

    /// The slide number, whose placeholder is `ph`.
    fn number(&mut self, ph: &str) {
        let paragraphs = self.field(
            "B7E4C2A9-3D5F-4E1B-8A6C-9F0D2E3B4A51",
            "slidenum",
            "\u{2039}#\u{203a}",
        );
        let set = (r#" anchor="b""#, Some("r"));
        self.text(self.words.slide_number, ph, NUMBER, set, &paragraphs);
    }
}

/// The part `element` holding `shapes`, with `after` following its colour map.
fn part_xml(element: &str, shapes: &str, after: &str) -> String {
    format!(
        concat!(
            r#"<p:{element} xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
            r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#,
            r#"<p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree>"#,
            r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"#,
            r#"<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#,
            "{shapes}</p:spTree></p:cSld>",
            r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" "#,
            r#"accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#,
            "{after}</p:{element}>",
        ),
        element = element,
        shapes = shapes,
        after = after,
    )
}

/// PowerPoint's default notes master for pages and slides of `sizes`, saying `words`.
fn notes_master(sizes: Sizes, words: &PageMasterWords) -> Result<p::NotesMaster, ReadError> {
    let mut shapes = Shapes {
        words,
        sizes,
        next: 2,
        xml: String::new(),
    };
    shapes.header(r#"type="hdr" sz="quarter""#);
    shapes.date(r#"type="dt" idx="1""#);
    shapes.slide_image();
    shapes.notes();
    shapes.footer(r#"type="ftr" sz="quarter" idx="4""#);
    shapes.number(r#"type="sldNum" sz="quarter" idx="5""#);
    let mut style = String::from("<p:notesStyle>");
    for level in 1..=9 {
        let _ = write!(
            style,
            concat!(
                r#"<a:lvl{l}pPr marL="{m}" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">"#,
                r#"<a:defRPr sz="1200" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>"#,
                r#"<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl{l}pPr>"#,
            ),
            l = level,
            m = 457_200 * (level - 1),
        );
    }
    style.push_str("</p:notesStyle>");
    read_part(part_xml("notesMaster", &shapes.xml, &style).as_bytes())
}

/// PowerPoint's default handout master for pages of `sizes`, saying `words`.
fn handout_master(sizes: Sizes, words: &PageMasterWords) -> Result<p::HandoutMaster, ReadError> {
    let mut shapes = Shapes {
        words,
        sizes,
        next: 2,
        xml: String::new(),
    };
    shapes.header(r#"type="hdr" sz="quarter""#);
    shapes.date(r#"type="dt" sz="quarter" idx="1""#);
    shapes.footer(r#"type="ftr" sz="quarter" idx="2""#);
    shapes.number(r#"type="sldNum" sz="quarter" idx="3""#);
    read_part(part_xml("handoutMaster", &shapes.xml, "").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolve::Placed;

    const DEFAULT: Sizes = Sizes {
        slide: SLIDE,
        page: PAGE,
    };

    /// Each placeholder of the page `c_sld`: its type, its `idx`, its name and its box.
    fn placeholders(
        c_sld: Option<&p::CommonSlideData>,
    ) -> Vec<(p::PlaceholderType, Option<i64>, String, Box4)> {
        let tree = c_sld
            .and_then(|c| c.sp_tree.as_deref())
            .expect("a shape tree");
        tree.choice
            .iter()
            .filter_map(|c| match c {
                p::GroupShapeChoiceChoice::Sp(s) => {
                    let ph = Placed::Shape(s).placeholder()?;
                    let name = s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref()?.name.clone()?;
                    let x = s.sp_pr.as_deref()?.xfrm.as_deref()?;
                    let (off, ext) = (x.off.as_deref()?, x.ext.as_deref()?);
                    let at = (off.x?.0, off.y?.0, ext.cx?.0, ext.cy?.0);
                    Some((ph.type_.clone()?, ph.idx, name, at))
                }
                _ => None,
            })
            .collect()
    }

    fn image_box(slide: (i64, i64)) -> Box4 {
        let sizes = Sizes { slide, page: PAGE };
        let master = notes_master(sizes, &UNSAID).expect("reads back");
        placeholders(master.c_sld.as_deref())
            .into_iter()
            .find(|(kind, ..)| *kind == p::PlaceholderType::SldImg)
            .expect("a slide image placeholder")
            .3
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
    fn the_notes_master_has_every_placeholder_of_powerpoints_default() {
        use p::PlaceholderType as T;
        let master = notes_master(DEFAULT, &UNSAID).expect("reads back");
        let held: Vec<_> = placeholders(master.c_sld.as_deref())
            .into_iter()
            .map(|(kind, idx, name, _)| (kind, idx, name))
            .collect();
        let named = |kind, idx, name: &str| (kind, idx, name.to_string());
        assert_eq!(
            held,
            [
                named(T::Hdr, None, "Header Placeholder 1"),
                named(T::Dt, Some(1), "Date Placeholder 2"),
                named(T::SldImg, Some(2), "Slide Image Placeholder 3"),
                named(T::Body, Some(3), "Notes Placeholder 4"),
                named(T::Ftr, Some(4), "Footer Placeholder 5"),
                named(T::SldNum, Some(5), "Slide Number Placeholder 6"),
            ]
        );
        assert!(master.notes_style.is_some());
    }

    /// The handout master of a file PowerPoint 16.114 saved from its handout master view.
    #[test]
    fn the_handout_master_is_the_one_powerpoint_writes() {
        use p::PlaceholderType as T;
        let words = PageMasterWords {
            header: "머리글 개체 틀",
            date: "날짜 개체 틀",
            footer: "바닥글 개체 틀",
            slide_number: "슬라이드 번호 개체 틀",
            today: "12/23/26".into(),
            language: Some("en-US"),
            ..UNSAID
        };
        let master = handout_master(DEFAULT, &words).expect("reads back");
        let named = |kind, idx, name: &str, at| (kind, idx, name.to_string(), at);
        assert_eq!(
            placeholders(master.c_sld.as_deref()),
            [
                named(T::Hdr, None, "머리글 개체 틀 1", HEADER),
                named(T::Dt, Some(1), "날짜 개체 틀 2", DATE),
                named(T::Ftr, Some(2), "바닥글 개체 틀 3", FOOTER),
                named(T::SldNum, Some(3), "슬라이드 번호 개체 틀 4", NUMBER),
            ]
        );
        assert!(master.hf.is_none(), "it hides none of them");
    }

    /// On a page of another size every box takes the page's width and height, and a slide image
    /// the slide's aspect.
    #[test]
    fn the_boxes_follow_the_page() {
        let wide = Sizes {
            slide: SLIDE,
            page: (9_144_000, 6_858_000),
        };
        let master = notes_master(wide, &UNSAID).expect("reads back");
        let at: Vec<Box4> = placeholders(master.c_sld.as_deref())
            .into_iter()
            .map(|(.., at)| at)
            .collect();
        assert_eq!(at[0], (0, 0, 3_962_400, 344_091));
        assert_eq!(at[2], (2_514_600, 857_250, 4_114_800, 2_314_575));
        assert_eq!(at[5], (5_179_484, 6_513_910, 3_962_400, 344_090));
    }
}
