//! Text of a binary presentation: the characters, the paragraph and character runs of a
//! `StyleTextPropAtom` and the levels of a `TxMasterStyleAtom` ([MS-PPT] 2.9).

use std::sync::Arc;

use super::further::styles::FurtherStyles;
use super::further::{FurtherFonts, Mark};
use super::language::{Language, read_languages};
use super::links::{TextLink, TextLinks};
use super::record::{Record, kind, u16_at, u32_at};

/// A colour as a text property states it ([MS-PPT] 2.12.2 `ColorIndexStruct`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextColor {
    Rgb(u8, u8, u8),
    /// An index into the slide's colour scheme.
    Scheme(u8),
}

impl TextColor {
    pub(crate) fn read(bytes: &[u8]) -> Option<TextColor> {
        let [r, g, b, index] = bytes.get(..4)?.try_into().ok()?;
        match index {
            0xFE => Some(TextColor::Rgb(r, g, b)),
            0..=7 => Some(TextColor::Scheme(index)),
            _ => None,
        }
    }
}

/// The most tab stops a paragraph takes: what a list of them may hold (ECMA-376 Part 1,
/// `CT_TextTabStopList`).
const MAX_TAB_STOPS: usize = 32;

/// A tab stop ([MS-PPT] 2.9.24): its place in master units, and how text stands at it
/// (`TextTabTypeEnum`: 0 left, 1 centre, 2 right, 3 by the decimal point).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TabStop {
    pub at: i16,
    pub kind: u16,
}

/// Reads the `TabStops` ([MS-PPT] 2.9.23) at `at` in `bytes`, giving them and their length.
fn read_tab_stops(bytes: &[u8], at: usize) -> Option<(Vec<TabStop>, usize)> {
    let count = usize::from(u16_at(bytes, at)?);
    let stops = (0..count.min(MAX_TAB_STOPS))
        .map_while(|n| {
            let at = at + 2 + n * 4;
            Some(TabStop {
                at: u16_at(bytes, at)? as i16,
                kind: u16_at(bytes, at + 2)?,
            })
        })
        .collect();
    Some((stops, 2 + count * 4))
}

/// The paragraph properties a run states; `None` leaves the property to the style.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Para {
    pub bullet: Option<bool>,
    /// Whether the bullet takes its own font, colour and size; one that does not takes the
    /// text's.
    pub bullet_has_font: Option<bool>,
    pub bullet_has_color: Option<bool>,
    pub bullet_has_size: Option<bool>,
    pub bullet_char: Option<char>,
    pub bullet_font: Option<u16>,
    /// Percent of the text size when positive, points (negated) when negative.
    pub bullet_size: Option<i16>,
    pub bullet_color: Option<TextColor>,
    /// 0 left, 1 centre, 2 right, 3 justify, 4 distributed, 5 thai distributed, 6 justify low.
    pub align: Option<u16>,
    /// Percent when positive, master units (negated) when negative.
    pub line_spacing: Option<i16>,
    pub space_before: Option<i16>,
    pub space_after: Option<i16>,
    /// Master units.
    pub left_margin: Option<u16>,
    pub indent: Option<u16>,
    /// What the run states that is not among the properties above.
    /// The distance between the tab stops no paragraph sets, in master units.
    pub default_tab: Option<u16>,
    pub tabs: Option<Vec<TabStop>>,
    /// How characters stand on the line ([MS-PPT] `TextFontAlignmentEnum`): 0 on the baseline,
    /// 1 at the top, 2 in the middle, 3 at the bottom.
    pub font_align: Option<u16>,
    /// Whether lines break by the East Asian rules, whether they break only between words, and
    /// whether punctuation may hang past the end of a line.
    pub asian_breaks: Option<bool>,
    pub word_breaks: Option<bool>,
    pub hanging: Option<bool>,
    pub right_to_left: Option<bool>,
    /// What PowerPoint 2000 puts before the paragraphs in place of the bullet's character.
    pub mark: Option<Mark>,
}

impl Para {
    /// `self` with every property `over` states taken from `over`.
    pub fn over(&self, over: &Para) -> Para {
        Para {
            bullet: over.bullet.or(self.bullet),
            bullet_has_font: over.bullet_has_font.or(self.bullet_has_font),
            bullet_has_color: over.bullet_has_color.or(self.bullet_has_color),
            bullet_has_size: over.bullet_has_size.or(self.bullet_has_size),
            bullet_char: over.bullet_char.or(self.bullet_char),
            bullet_font: over.bullet_font.or(self.bullet_font),
            bullet_size: over.bullet_size.or(self.bullet_size),
            bullet_color: over.bullet_color.or(self.bullet_color),
            align: over.align.or(self.align),
            line_spacing: over.line_spacing.or(self.line_spacing),
            space_before: over.space_before.or(self.space_before),
            space_after: over.space_after.or(self.space_after),
            left_margin: over.left_margin.or(self.left_margin),
            indent: over.indent.or(self.indent),
            default_tab: over.default_tab.or(self.default_tab),
            tabs: over.tabs.clone().or_else(|| self.tabs.clone()),
            font_align: over.font_align.or(self.font_align),
            asian_breaks: over.asian_breaks.or(self.asian_breaks),
            word_breaks: over.word_breaks.or(self.word_breaks),
            hanging: over.hanging.or(self.hanging),
            right_to_left: over.right_to_left.or(self.right_to_left),
            mark: over.mark.or(self.mark),
        }
    }
}

/// The character properties a run states.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Chars {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub shadow: Option<bool>,
    pub emboss: Option<bool>,
    /// Whether runs of digits stand upright in vertical text.
    pub kumimoji: Option<bool>,
    pub font: Option<u16>,
    pub east_asian_font: Option<u16>,
    pub symbol_font: Option<u16>,
    /// The fonts PowerPoint 2002 states for the run; the East Asian one above is not used then.
    pub further: Option<FurtherFonts>,
    /// Points.
    pub size: Option<u16>,
    pub color: Option<TextColor>,
    /// Percent of the line, superscript positive.
    pub position: Option<i16>,
    /// The entry of the text's `StyleTextProp9Atom` that holds the run's further properties
    /// ([MS-PPT] `CFStyle.pp9rt`).
    pub pp9rt: Option<u8>,
}

impl Chars {
    pub fn over(&self, over: &Chars) -> Chars {
        Chars {
            bold: over.bold.or(self.bold),
            italic: over.italic.or(self.italic),
            underline: over.underline.or(self.underline),
            shadow: over.shadow.or(self.shadow),
            emboss: over.emboss.or(self.emboss),
            kumimoji: over.kumimoji.or(self.kumimoji),
            font: over.font.or(self.font),
            east_asian_font: over.east_asian_font.or(self.east_asian_font),
            symbol_font: over.symbol_font.or(self.symbol_font),
            further: self.further_under(over),
            size: over.size.or(self.size),
            color: over.color.or(self.color),
            position: over.position.or(self.position),
            pp9rt: over.pp9rt.or(self.pp9rt),
        }
    }

    /// The further fonts under those of `over`, script by script; an older font `over` states on its
    /// own stands in the place of both.
    fn further_under(&self, over: &Chars) -> Option<FurtherFonts> {
        match (self.further, over.further) {
            (Some(below), Some(fonts)) => Some(FurtherFonts {
                east_asian: fonts.east_asian.or(below.east_asian),
                complex: fonts.complex.or(below.complex),
            }),
            (_, None) if over.east_asian_font.is_some() => None,
            (below, fonts) => fonts.or(below),
        }
    }
}

/// A cursor over the optional fields of an exception.
struct Fields<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Fields<'_> {
    fn u16(&mut self) -> Option<u16> {
        let v = u16_at(self.bytes, self.at)?;
        self.at += 2;
        Some(v)
    }

    fn i16(&mut self) -> Option<i16> {
        self.u16().map(|v| v as i16)
    }

    fn color(&mut self) -> Option<TextColor> {
        let c = TextColor::read(self.bytes.get(self.at..)?);
        self.at += 4;
        c
    }

    fn skip(&mut self, n: usize) {
        self.at += n;
    }
}

fn bit(masks: u32, n: u32) -> bool {
    masks & (1 << n) != 0
}

/// Reads a `TextPFException` ([MS-PPT] 2.9.18) from `bytes`, giving it and its length.
pub(crate) fn read_para(bytes: &[u8]) -> Option<(Para, usize)> {
    let masks = u32_at(bytes, 0)?;
    let mut f = Fields { bytes, at: 4 };
    let mut p = Para::default();
    if masks & 0xF != 0 {
        let flags = f.u16()?;
        if bit(masks, 0) {
            p.bullet = Some(flags & 1 != 0);
        }
        if bit(masks, 1) {
            p.bullet_has_font = Some(flags & 2 != 0);
        }
        if bit(masks, 2) {
            p.bullet_has_color = Some(flags & 4 != 0);
        }
        if bit(masks, 3) {
            p.bullet_has_size = Some(flags & 8 != 0);
        }
    }
    if bit(masks, 7) {
        p.bullet_char = char::from_u32(u32::from(f.u16()?));
    }
    if bit(masks, 4) {
        p.bullet_font = Some(f.u16()?);
    }
    if bit(masks, 6) {
        p.bullet_size = Some(f.i16()?);
    }
    if bit(masks, 5) {
        p.bullet_color = f.color();
    }
    if bit(masks, 11) {
        p.align = Some(f.u16()?);
    }
    if bit(masks, 12) {
        p.line_spacing = Some(f.i16()?);
    }
    if bit(masks, 13) {
        p.space_before = Some(f.i16()?);
    }
    if bit(masks, 14) {
        p.space_after = Some(f.i16()?);
    }
    if bit(masks, 8) {
        p.left_margin = Some(f.u16()?);
    }
    if bit(masks, 10) {
        p.indent = Some(f.u16()?);
    }
    if bit(masks, 15) {
        p.default_tab = Some(f.u16()?);
    }
    if bit(masks, 20) {
        let (stops, length) = read_tab_stops(bytes, f.at)?;
        p.tabs = Some(stops);
        f.skip(length);
    }
    if bit(masks, 16) {
        p.font_align = f.u16();
    }
    if (masks >> 17) & 0x7 != 0
        && let Some(rules) = f.u16()
    {
        let rule = |m: u32, b: u16| bit(masks, m).then_some(rules & b != 0);
        p.asian_breaks = rule(17, 0x1);
        p.word_breaks = rule(18, 0x2);
        p.hanging = rule(19, 0x4);
    }
    if bit(masks, 21) {
        p.right_to_left = f.u16().map(|direction| direction != 0);
    }
    Some((p, f.at))
}

/// Reads a `TextCFException` ([MS-PPT] 2.9.10) from `bytes`, giving it and its length.
pub(crate) fn read_chars(bytes: &[u8]) -> Option<(Chars, usize)> {
    let masks = u32_at(bytes, 0)?;
    let mut f = Fields { bytes, at: 4 };
    let mut c = Chars::default();
    if masks & 0x3EB7 != 0 {
        let style = f.u16()?;
        let flag = |m: u32, b: u16| bit(masks, m).then_some(style & b != 0);
        c.bold = flag(0, 0x1);
        c.italic = flag(1, 0x2);
        c.underline = flag(2, 0x4);
        c.shadow = flag(4, 0x10);
        c.kumimoji = flag(7, 0x80);
        c.emboss = flag(9, 0x200);
        if masks & 0x3C00 != 0 {
            c.pp9rt = Some(((style >> 10) & 0xF) as u8);
        }
    }
    if bit(masks, 16) {
        c.font = Some(f.u16()?);
    }
    if bit(masks, 21) {
        c.east_asian_font = Some(f.u16()?);
    }
    if bit(masks, 22) {
        f.skip(2);
    }
    if bit(masks, 23) {
        c.symbol_font = Some(f.u16()?);
    }
    if bit(masks, 17) {
        c.size = Some(f.u16()?);
    }
    if bit(masks, 18) {
        c.color = f.color();
    }
    if bit(masks, 19) {
        c.position = Some(f.i16()?);
    }
    Some((c, f.at))
}

/// One run of paragraph or character properties over `count` characters.
#[derive(Debug, Clone)]
pub(crate) struct Run<T> {
    pub count: usize,
    pub level: u16,
    pub props: T,
}

/// The paragraph and character runs of a `StyleTextPropAtom` over text of `len` characters:
/// paragraph runs until they cover the text and its final paragraph mark, then character runs.
pub(crate) fn read_style(bytes: &[u8], len: usize) -> (Vec<Run<Para>>, Vec<Run<Chars>>) {
    let mut paras = Vec::new();
    let mut chars = Vec::new();
    let mut at = 0;
    let mut covered = 0;
    while covered < len + 1 {
        let (Some(count), Some(level)) = (u32_at(bytes, at), u16_at(bytes, at + 4)) else {
            return (paras, chars);
        };
        let Some((props, n)) = read_para(&bytes[at + 6..]) else {
            return (paras, chars);
        };
        paras.push(Run {
            count: count as usize,
            level,
            props,
        });
        covered = covered.saturating_add(count as usize);
        at += 6 + n;
        if count == 0 {
            break;
        }
    }
    covered = 0;
    while covered < len + 1 {
        let Some(count) = u32_at(bytes, at) else {
            break;
        };
        let Some((props, n)) = read_chars(&bytes[at + 4..]) else {
            break;
        };
        chars.push(Run {
            count: count as usize,
            level: 0,
            props,
        });
        covered = covered.saturating_add(count as usize);
        at += 4 + n;
        if count == 0 {
            break;
        }
    }
    (paras, chars)
}

/// The outline levels of a master's sample text, as a `MasterTextPropAtom` ([MS-PPT] 2.9.79)
/// states them over its characters.
fn read_levels(bytes: &[u8]) -> Vec<Run<Para>> {
    let (runs, _) = bytes.as_chunks::<6>();
    runs.iter()
        .map(|[a, b, c, d, level @ ..]| Run {
            count: u32::from_le_bytes([*a, *b, *c, *d]) as usize,
            level: u16::from_le_bytes(*level),
            props: Para::default(),
        })
        .collect()
}

/// The last text type ([MS-PPT] 2.13.33 `TextTypeEnum`): no text takes the style of a further one.
pub(crate) const LAST_TEXT_TYPE: u16 = 8;

/// The styles of a master's texts by text type, those it takes from the document shared with it.
pub(crate) type Styles = Vec<(u16, Arc<MasterStyle>)>;

/// The levels of a master text style: paragraph and character properties per outline level.
#[derive(Debug, Clone, Default)]
pub(crate) struct MasterStyle {
    pub levels: Vec<(Para, Chars)>,
    /// The levels, a bit for each, that a version without the newer copies altered after the copies
    /// were made (`Copies::mark_altered`).
    pub altered: u16,
}

/// Reads a `TxMasterStyleAtom` of text type `instance`.
pub(crate) fn read_master_style(record: &Record<'_>) -> MasterStyle {
    let data = record.data;
    let Some(count) = u16_at(data, 0) else {
        return MasterStyle::default();
    };
    let mut at = 2;
    let mut levels = Vec::new();
    for _ in 0..count.min(5) {
        // The level number is stated for the text types from centre body on.
        if record.instance >= 5 {
            at += 2;
        }
        let Some((para, n)) = data.get(at..).and_then(read_para) else {
            break;
        };
        at += n;
        let Some((chars, n)) = data.get(at..).and_then(read_chars) else {
            break;
        };
        at += n;
        // A level takes what it does not state from the level above it, as PowerPoint 16.114
        // writes each level whole when it converts (POI's slide_master.ppt: the second and third
        // body levels keep the first level's bullet).
        let (para, chars) = match levels.last() {
            Some((p, c)) => (Para::over(p, &para), Chars::over(c, &chars)),
            None => (para, chars),
        };
        levels.push((para, chars));
    }
    MasterStyle { levels, altered: 0 }
}

/// The properties of text the document states beneath every style (its `TextPFExceptionAtom` and
/// `TextCFExceptionAtom`, [MS-PPT] 2.9.19 and 2.9.13).
#[derive(Debug, Default)]
pub(crate) struct Defaults {
    para: Para,
    chars: Chars,
}

impl Defaults {
    /// Reads them from the document's text settings `environment`.
    pub fn read(environment: &Record<'_>) -> Defaults {
        let para = environment.child(kind::TEXT_PF_EXCEPTION_ATOM);
        let chars = environment.child(kind::TEXT_CF_EXCEPTION_ATOM);
        Defaults {
            para: para
                .and_then(|r| Some(read_para(r.data.get(2..)?)?.0))
                .unwrap_or_default(),
            chars: chars
                .and_then(|r| Some(read_chars(r.data)?.0))
                .unwrap_or_default(),
        }
    }

    /// Adds what later versions state beneath every style.
    pub fn add(&mut self, further: &FurtherStyles) {
        further.add_beneath(&mut self.para, &mut self.chars);
    }

    /// The master style `style` of text type `ty` over them; the types from the centre body on
    /// state what they change over the title or body type.
    pub fn under(&self, ty: u16, style: MasterStyle) -> MasterStyle {
        if ty >= 5 {
            return style;
        }
        MasterStyle {
            levels: style
                .levels
                .iter()
                .map(|(para, chars)| (self.para.over(para), self.chars.over(chars)))
                .collect(),
            altered: style.altered,
        }
    }

    /// The style of the texts of a presentation that take none of its masters': `style`, which the
    /// document states for the texts that are no title and no body, what stands beneath every style
    /// put over it. So PowerPoint 16.114 writes it; a reference to no font leaves the font of `style`.
    pub fn over(&self, style: &MasterStyle) -> MasterStyle {
        let named = |font: Option<u16>| font.filter(|font| *font != NO_FONT);
        let letters = Chars {
            font: named(self.chars.font),
            east_asian_font: named(self.chars.east_asian_font),
            symbol_font: named(self.chars.symbol_font),
            ..self.chars.clone()
        };
        let levels = style.levels.iter();
        MasterStyle {
            levels: levels
                .map(|(para, chars)| (para.over(&self.para), chars.over(&letters)))
                .collect(),
            altered: style.altered,
        }
    }
}

/// The reference to a font that names none of the file's.
const NO_FONT: u16 = 0xFFFF;

/// The left margin and the indent of each of the five indent levels, in master units, where
/// stated.
type Margins = [(Option<u16>, Option<u16>); 5];

/// The text of a text box: its characters (paragraphs split at a carriage return, a vertical
/// tab a line break) and its runs.
#[derive(Debug, Clone, Default)]
pub(crate) struct Text {
    /// The text type of the `TextHeaderAtom`.
    pub text_type: u32,
    pub chars: Vec<u16>,
    pub paras: Vec<Run<Para>>,
    pub runs: Vec<Run<Chars>>,
    /// The fields the text's meta-character atoms place, by the character each stands on.
    pub fields: Vec<(usize, Field)>,
    /// The left margin and indent the text's ruler ([MS-PPT] `TextRuler`) gives each of the
    /// five indent levels, in master units; what it does not state is left to the style.
    pub ruler: Margins,
    /// The distance between the tab stops the ruler does not set, in master units, and the ones
    /// it sets: those of every paragraph that states none.
    pub default_tab: Option<u16>,
    pub tabs: Option<Vec<TabStop>>,
    /// The actions on ranges of the text.
    pub links: Vec<TextLink>,
    /// The languages of the text, by runs of their own.
    pub languages: Vec<Run<Language>>,
}

/// The margins and indents of each level a `TextRuler` states: its masks, then the level count,
/// the default tab size and the tab stops when stated, then each level's left margin and
/// indent when stated.
fn read_ruler(data: &[u8], text: &mut Text) {
    let Some(masks) = u32_at(data, 0) else {
        return;
    };
    let mut at = 4usize;
    if masks & 0x2 != 0 {
        at += 2;
    }
    if masks & 0x1 != 0 {
        text.default_tab = u16_at(data, at);
        at += 2;
    }
    if masks & 0x4 != 0 {
        let Some((stops, length)) = read_tab_stops(data, at) else {
            return;
        };
        text.tabs = Some(stops);
        at += length;
    }
    for (level, slot) in text.ruler.iter_mut().enumerate() {
        if masks & (0x8 << level) != 0 {
            slot.0 = u16_at(data, at);
            at += 2;
        }
        if masks & (0x100 << level) != 0 {
            slot.1 = u16_at(data, at);
            at += 2;
        }
    }
}

/// A field a meta-character atom places in text ([MS-PPT] 2.9.11 to 2.9.16): the character
/// at its position stands for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    SlideNumber,
    /// A date or time of the format the index names (`DateTimeMCAtom.index`, 0 to 12).
    DateTime(u8),
    /// The date the header and footer settings give.
    GenericDate,
    /// The header the header and footer settings give.
    Header,
    /// The footer they give.
    Footer,
}

/// Reads the text a sequence of text records states, from a `TextHeaderAtom` on: the atoms that
/// follow it up to the next header belong to it.
pub(crate) fn read_texts<'a>(records: impl Iterator<Item = Record<'a>>) -> Vec<Text> {
    let mut texts: Vec<Text> = Vec::new();
    let mut links = TextLinks::default();
    for r in records {
        match r.kind {
            kind::TEXT_HEADER_ATOM => texts.push(Text {
                text_type: r.u32(0).unwrap_or(4),
                ..Text::default()
            }),
            kind::TEXT_CHARS_ATOM => {
                if let Some(t) = texts.last_mut() {
                    t.chars = r
                        .data
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| u16::from_le_bytes(*c))
                        .collect();
                }
            }
            kind::TEXT_BYTES_ATOM => {
                if let Some(t) = texts.last_mut() {
                    t.chars = r.data.iter().map(|b| u16::from(*b)).collect();
                }
            }
            kind::SLIDE_NUMBER_MC_ATOM
            | kind::DATE_TIME_MC_ATOM
            | kind::GENERIC_DATE_MC_ATOM
            | kind::FOOTER_MC_ATOM
            | kind::HEADER_MC_ATOM => {
                let field = match r.kind {
                    kind::SLIDE_NUMBER_MC_ATOM => Field::SlideNumber,
                    kind::DATE_TIME_MC_ATOM => Field::DateTime(r.u8(4).unwrap_or(0).min(12)),
                    kind::GENERIC_DATE_MC_ATOM => Field::GenericDate,
                    kind::HEADER_MC_ATOM => Field::Header,
                    _ => Field::Footer,
                };
                if let (Some(t), Some(at)) = (texts.last_mut(), r.u32(0)) {
                    t.fields.push((at as usize, field));
                }
            }
            kind::TEXT_RULER_ATOM => {
                if let Some(t) = texts.last_mut() {
                    read_ruler(r.data, t);
                }
            }
            kind::STYLE_TEXT_PROP_ATOM => {
                if let Some(t) = texts.last_mut() {
                    let (paras, runs) = read_style(r.data, t.chars.len());
                    t.paras = paras;
                    t.runs = runs;
                }
            }
            kind::MASTER_TEXT_PROP_ATOM => {
                if let Some(t) = texts.last_mut() {
                    t.paras = read_levels(r.data);
                }
            }
            kind::TEXT_SPECIAL_INFO_ATOM => {
                if let Some(t) = texts.last_mut() {
                    t.languages = read_languages(r.data);
                }
            }
            kind::INTERACTIVE_INFO | kind::TEXT_INTERACTIVE_INFO_ATOM => {
                if let (Some(t), Some(link)) = (texts.last_mut(), links.take(&r)) {
                    t.links.push(link);
                }
            }
            _ => {}
        }
    }
    texts
}

#[cfg(test)]
mod tests;
