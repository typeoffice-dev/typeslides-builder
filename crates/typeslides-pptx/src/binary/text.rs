//! Text of a binary presentation: the characters, the paragraph and character runs of a
//! `StyleTextPropAtom` and the levels of a `TxMasterStyleAtom` ([MS-PPT] 2.9).

use super::record::{Record, kind, u16_at, u32_at};

/// A colour as a text property states it ([MS-PPT] 2.12.2 `ColorIndexStruct`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextColor {
    Rgb(u8, u8, u8),
    /// An index into the slide's colour scheme.
    Scheme(u8),
}

impl TextColor {
    fn read(bytes: &[u8]) -> Option<TextColor> {
        let [r, g, b, index] = bytes.get(..4)?.try_into().ok()?;
        match index {
            0xFE => Some(TextColor::Rgb(r, g, b)),
            0..=7 => Some(TextColor::Scheme(index)),
            _ => None,
        }
    }
}

/// The paragraph properties a run states whose values are not read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ParaLeft {
    /// Tab stops, or a default tab size that is not an inch.
    pub tabs: bool,
    pub right_to_left: bool,
    /// Where a line may break, or how its characters align on it, other than by the defaults.
    pub line_rules: bool,
}

impl ParaLeft {
    pub fn or(self, other: ParaLeft) -> ParaLeft {
        ParaLeft {
            tabs: self.tabs || other.tabs,
            right_to_left: self.right_to_left || other.right_to_left,
            line_rules: self.line_rules || other.line_rules,
        }
    }
}

/// The default tab size of a text that states none: an inch in master units.
const DEFAULT_TAB_SIZE: u16 = 576;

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
    pub left: ParaLeft,
    /// The automatic numbering a PowerPoint 2000 extension gives the paragraphs: the scheme
    /// ([MS-PPT] `TextAutoNumberSchemeEnum`) and the number to start at.
    pub auto_number: Option<(u16, i16)>,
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
            left: self.left.or(over.left),
            auto_number: over.auto_number.or(self.auto_number),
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
    pub font: Option<u16>,
    pub east_asian_font: Option<u16>,
    pub symbol_font: Option<u16>,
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
            font: over.font.or(self.font),
            east_asian_font: over.east_asian_font.or(self.east_asian_font),
            symbol_font: over.symbol_font.or(self.symbol_font),
            size: over.size.or(self.size),
            color: over.color.or(self.color),
            position: over.position.or(self.position),
            pp9rt: over.pp9rt.or(self.pp9rt),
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

    /// The next field, `default` when the data ends before it.
    fn u16_or(&mut self, default: u16) -> u16 {
        let v = u16_at(self.bytes, self.at).unwrap_or(default);
        self.skip(2);
        v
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
        p.left.tabs |= f.u16_or(DEFAULT_TAB_SIZE) != DEFAULT_TAB_SIZE;
    }
    if bit(masks, 20) {
        let count = f.u16()? as usize;
        p.left.tabs |= count > 0;
        f.skip(count * 4);
    }
    // Characters align on the baseline, and lines break by character and by word and hang
    // their punctuation, unless a run says otherwise.
    if bit(masks, 16) {
        p.left.line_rules |= f.u16_or(0) != 0;
    }
    let wrap = (masks >> 17) & 0x7;
    if wrap != 0 {
        p.left.line_rules |= u32::from(f.u16_or(0x7)) & wrap != wrap;
    }
    if bit(masks, 21) {
        p.left.right_to_left = f.u16_or(0) != 0;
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

/// The levels of a master text style: paragraph and character properties per outline level.
#[derive(Debug, Clone, Default)]
pub(crate) struct MasterStyle {
    pub levels: Vec<(Para, Chars)>,
}

/// The automatic numbering of each paragraph run a `StyleTextProp9Atom` ([MS-PPT] 2.9.20)
/// states, in run order: its `TextPFException9` scheme when the run has one. Each entry is a
/// `TextPFException9`, a `TextCFException9` and a `TextSIException`; an entry that cannot be
/// read ends the list.
pub(crate) fn read_auto_numbers(data: &[u8]) -> Vec<Option<(u16, i16)>> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < data.len() {
        let Some(masks) = u32_at(data, at) else {
            break;
        };
        at += 4;
        let mut has_auto = false;
        let mut scheme = None;
        if masks & 0x0080_0000 != 0 {
            at += 2;
        }
        if masks & 0x0100_0000 != 0 {
            has_auto = u16_at(data, at).is_some_and(|v| v != 0);
            at += 2;
        }
        if masks & 0x0200_0000 != 0 {
            let (Some(s), Some(n)) = (u16_at(data, at), u16_at(data, at + 2)) else {
                break;
            };
            scheme = Some((s, n as i16));
            at += 4;
        }
        // TextCFException9: its masks, and the PowerPoint 2002 run identifier when stated.
        let Some(cf) = u32_at(data, at) else {
            break;
        };
        at += 4;
        if cf & 0x0010_0000 != 0 {
            at += 4;
        }
        // TextSIException: spelling, language, alternative language, bidi, the 2002 run
        // identifier and smart tags, each when its mask bit is set.
        let Some(si) = u32_at(data, at) else {
            break;
        };
        at += 4;
        for bit in [0, 1, 2, 6] {
            if si & (1 << bit) != 0 {
                at += 2;
            }
        }
        if si & (1 << 5) != 0 {
            at += 4;
        }
        if si & (1 << 9) != 0 {
            let Some(count) = u32_at(data, at) else {
                break;
            };
            at = at
                .saturating_add(4)
                .saturating_add((count as usize).saturating_mul(4));
        }
        if at > data.len() {
            break;
        }
        out.push(if has_auto {
            scheme.or(Some((3, 1)))
        } else {
            None
        });
    }
    out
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
    MasterStyle { levels }
}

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
    /// What the ruler states beside them.
    pub ruler_left: ParaLeft,
}

/// The margins and indents of each level a `TextRuler` states: its masks, then the level count,
/// the default tab size and the tab stops when stated, then each level's left margin and
/// indent when stated. With them comes what the ruler states that is not read.
fn read_ruler(data: &[u8]) -> (Margins, ParaLeft) {
    let mut out = [(None, None); 5];
    let mut left = ParaLeft::default();
    let Some(masks) = u32_at(data, 0) else {
        return (out, left);
    };
    let mut at = 4usize;
    if masks & 0x2 != 0 {
        at += 2;
    }
    if masks & 0x1 != 0 {
        left.tabs = u16_at(data, at).is_some_and(|size| size != DEFAULT_TAB_SIZE);
        at += 2;
    }
    if masks & 0x4 != 0 {
        let Some(count) = u16_at(data, at) else {
            return (out, left);
        };
        left.tabs |= count > 0;
        at += 2 + usize::from(count) * 4;
    }
    for (level, slot) in out.iter_mut().enumerate() {
        if masks & (0x8 << level) != 0 {
            slot.0 = u16_at(data, at);
            at += 2;
        }
        if masks & (0x100 << level) != 0 {
            slot.1 = u16_at(data, at);
            at += 2;
        }
    }
    (out, left)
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
    /// The header or footer text the header and footer settings give.
    HeaderFooter,
}

/// Reads the text a sequence of text records states, from a `TextHeaderAtom` on: the atoms that
/// follow it up to the next header belong to it.
pub(crate) fn read_texts<'a>(records: impl Iterator<Item = Record<'a>>) -> Vec<Text> {
    let mut texts: Vec<Text> = Vec::new();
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
                    _ => Field::HeaderFooter,
                };
                if let (Some(t), Some(at)) = (texts.last_mut(), r.u32(0)) {
                    t.fields.push((at as usize, field));
                }
            }
            kind::TEXT_RULER_ATOM => {
                if let Some(t) = texts.last_mut() {
                    (t.ruler, t.ruler_left) = read_ruler(r.data);
                }
            }
            kind::STYLE_TEXT_PROP_ATOM => {
                if let Some(t) = texts.last_mut() {
                    let (paras, runs) = read_style(r.data, t.chars.len());
                    t.paras = paras;
                    t.runs = runs;
                }
            }
            _ => {}
        }
    }
    texts
}
