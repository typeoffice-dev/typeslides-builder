//! What the newer copy of a shape says of its text: how the runs look beyond what the older format
//! can state. The copy blanks out the letters, so the text itself is the older one's.

use typecore_model::schema::a;
use typecore_ooxml::{Element, Value, write_fragment};

use crate::binary::body::ends_of;
use crate::binary::text::{Chars, Text, TextColor};
use crate::binary::xml::{SCHEME_NAMES, esc};

/// How the characters of a text look by the copy.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Words {
    /// The stretches of one look with where each ends. A line break, a field and the end of a
    /// paragraph are one character each, as in the older text.
    stretches: Vec<(usize, Look)>,
    /// Where the paragraphs end.
    breaks: Vec<usize>,
    /// The small letters among those shown as capitals, by the places the copy marks. The older text
    /// holds the capitals.
    small: Vec<usize>,
    /// The spacings of each paragraph.
    spacings: Vec<Spacings>,
    fit: Option<Fit>,
}

/// The spacing of the lines, before and after a paragraph, as the older format counts them.
pub(crate) type Spacings = [Option<i16>; 3];

/// How a frame shrinks its text to fit. The older text holds the sizes and spacings as they came out.
#[derive(Debug, PartialEq, Eq)]
struct Fit {
    /// The share of their size the letters keep, in thousandths of a percent.
    scale: i64,
    xml: String,
}

/// How a stretch of the text looks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Look {
    bold: Option<bool>,
    italic: Option<bool>,
    /// The size in hundredths of a point.
    size: Option<i64>,
    /// Whether the frame shrinks the letters, so that the older size is not theirs.
    shrunk: bool,
    /// How far the letters stand above the line, in thousandths of a percent.
    pub raised: Option<i64>,
    pub underline: Option<String>,
    /// The colour, where it is one without a change to it.
    plain_color: Option<PlainColor>,
    /// The attributes the older format has no property for.
    pub attributes: String,
    /// The line round the letters.
    pub line: String,
    fill: String,
    pub effects: String,
    /// The highlight, and the line and the fill of the underline.
    pub marks: String,
    /// The references to the theme's fonts for Latin, East Asian and complex scripts.
    pub theme_fonts: [Option<String>; 3],
    /// Whether it is that of a level of a text style, which takes the theme's fonts for the scripts
    /// the older level states no font for.
    pub of_level: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PlainColor {
    Rgb(String),
    Scheme(String),
}

impl Words {
    /// The looks in `text`. `linked` makes the relationships a piece of XML names those of the
    /// page. None where one of them leads nowhere, where a look takes more than [`LOOK`], or where the
    /// text holds what the older one cannot count as characters.
    pub fn of(
        text: &a::TextBody,
        mut linked: impl FnMut(String) -> Option<String>,
    ) -> Option<Words> {
        use a::TextParagraphChoiceChoice::{Br, Fld, M, R};
        let mut words = Words {
            fit: text.body_pr.as_deref().and_then(Fit::of),
            ..Words::default()
        };
        let shrunk = words.fit.as_ref().is_some_and(|fit| fit.scale != WHOLE);
        let mut of = |properties| Look::of(properties, shrunk, &mut linked);
        let mut at = 0usize;
        for paragraph in &text.p {
            words.spacings.push(spacings(paragraph.p_pr.as_deref()));
            for piece in &paragraph.choice {
                let (count, properties) = match piece {
                    R(run) => (
                        run.t.as_deref().unwrap_or_default().encode_utf16().count(),
                        &run.r_pr,
                    ),
                    Br(line_break) => (1, &line_break.r_pr),
                    Fld(field) => (1, &field.r_pr),
                    M(_) => return None,
                };
                if let R(run) = piece
                    && shown_as_capitals(properties.as_deref())
                {
                    let marks = run.t.as_deref().unwrap_or_default().encode_utf16();
                    let small = marks.enumerate().filter(|(_, mark)| *mark == SMALL);
                    words.small.extend(small.map(|(n, _)| at + n));
                }
                at += count;
                words.stretches.push((at, of(properties.as_deref())?));
            }
            words.breaks.push(at);
            at += 1;
            words
                .stretches
                .push((at, of(paragraph.end_para_r_pr.as_deref())?));
        }
        Some(words)
    }

    /// The element that shrinks the text to its frame.
    pub fn fit(&self) -> &str {
        self.fit.as_ref().map_or("", |fit| &fit.xml)
    }

    /// The spacings paragraph `n` has before its frame shrinks them; none where it does not.
    pub fn spacings(&self, n: usize) -> Option<Spacings> {
        self.fit.as_ref()?;
        self.spacings.get(n).copied()
    }

    /// The number of the stretch that covers the character `at`.
    pub fn stretch(&self, at: usize) -> usize {
        self.stretches.partition_point(|(end, _)| *end <= at)
    }

    /// How the character `at` looks.
    pub fn look(&self, at: usize) -> Option<&Look> {
        Some(&self.stretches.get(self.stretch(at))?.1)
    }

    /// Writes the letters of `text`, which the copy agrees with, small again where they are shown as
    /// capitals and were typed small.
    pub fn restore_small(&self, text: &mut [u16]) {
        for at in &self.small {
            if let Some(letter) = text.get_mut(*at)
                && let Some(small) = small_of(*letter)
            {
                *letter = small;
            }
        }
    }

    /// Whether `text` is the text the copy was made of: as long, with the same paragraphs, with
    /// runs that look the same as far as both state it, and with a capital wherever the copy marks a
    /// small letter shown as one. A version that knows nothing of the copy alters the older text
    /// alone, which then stands by itself. So does a text with an empty paragraph after its first:
    /// PowerPoint 16.114 takes no copy of it (`testing/powerpoint-probes/binary-ppt`, `old-asides`).
    pub fn agrees(&self, text: &Text) -> bool {
        let chars = &text.chars;
        let ends = chars.iter().enumerate().filter(|(_, c)| **c == 0x0D);
        let ends = ends.map(|(at, _)| at).chain([chars.len()]);
        if !ends.eq(self.breaks.iter().copied()) {
            return false;
        }
        if self.breaks.windows(2).any(|ends| ends[1] == ends[0] + 1) {
            return false;
        }
        let capital = |at: &usize| chars.get(*at).copied().and_then(small_of).is_some();
        if !self.small.iter().all(capital) {
            return false;
        }
        let scale = self.fit.as_ref().map_or(WHOLE, |fit| fit.scale);
        let run_ends = ends_of(&text.runs);
        let mut at = 0;
        while at < chars.len() {
            let run = run_ends.partition_point(|end| *end <= at);
            let (stretch, look) = match self.stretches.get(self.stretch(at)) {
                Some((end, look)) => (*end, look),
                None => return false,
            };
            let own = text.runs.get(run).or(text.runs.last());
            if chars[at] != 0x0D && own.is_some_and(|run| !look.agrees(&run.props, scale)) {
                return false;
            }
            at = run_ends.get(run).map_or(stretch, |end| stretch.min(*end));
        }
        true
    }
}

/// The most bytes the pieces of XML of one look take. Each piece of the text states its look again, and
/// a gradient of ten colours under every effect takes a tenth of it.
pub(super) const LOOK: usize = 64 * 1024;

/// What stands in a copy for a small letter; a space stands for every other character.
const SMALL: u16 = b'_' as u16;

/// Whether letters of `properties` are shown as capitals, small or whole ones.
fn shown_as_capitals(properties: Option<&a::TextCharacterProperties>) -> bool {
    let shown = properties.and_then(|own| listed(&own.cap, a::TextCapsType::from_token));
    shown.is_some_and(|shown| shown != "none")
}

/// The small letter of the capital `letter`; none for a character that is no capital of one small
/// letter, such as the sharp s, which PowerPoint 16.114 leaves among capitals and then takes nothing
/// from the copy.
fn small_of(letter: u16) -> Option<u16> {
    let letter = char::from_u32(u32::from(letter))?;
    let mut small = letter.to_lowercase();
    let (small, None) = (small.next()?, small.next()) else {
        return None;
    };
    (small != letter && small.to_uppercase().eq([letter]))
        .then(|| u16::try_from(u32::from(small)).ok())
        .flatten()
}

/// A whole in thousandths of a percent.
const WHOLE: i64 = 100_000;

impl Fit {
    fn of(frame: &a::TextBodyProperties) -> Option<Fit> {
        let Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(fit)) = &frame.choice else {
            return None;
        };
        let scale = fit.font_scale.map_or(WHOLE, |scale| scale.0);
        let shrunk = scale != WHOLE || fit.ln_spc_reduction.is_some_and(|less| less.0 != 0);
        (shrunk && (1000..=WHOLE).contains(&scale)).then(|| Fit {
            scale,
            xml: fragment(&**fit, "a:normAutofit"),
        })
    }
}

fn spacings(paragraph: Option<&a::TextParagraphProperties>) -> Spacings {
    let Some(paragraph) = paragraph else {
        return Spacings::default();
    };
    let counted = |spacing: &Option<Box<a::TextSpacing>>| {
        let count = match spacing.as_deref()?.choice.as_ref()? {
            a::TextSpacingChoiceChoice::SpcPct(share) => share.val?.0 / 1000,
            a::TextSpacingChoiceChoice::SpcPts(points) => points.val?.checked_mul(-8)? / 100,
        };
        i16::try_from(count).ok()
    };
    [&paragraph.ln_spc, &paragraph.spc_bef, &paragraph.spc_aft].map(counted)
}

impl Look {
    pub(super) fn of(
        properties: Option<&a::TextCharacterProperties>,
        shrunk: bool,
        linked: &mut impl FnMut(String) -> Option<String>,
    ) -> Option<Look> {
        let Some(properties) = properties else {
            return Some(Look {
                shrunk,
                ..Look::default()
            });
        };
        let mut attributes = String::new();
        let mut state = |name: &str, value: Option<String>, plain: &str| {
            if let Some(value) = value.filter(|value| value != plain) {
                attributes += &format!(" {name}=\"{}\"", esc(&value));
            }
        };
        state(
            "strike",
            listed(&properties.strike, a::TextStrikeType::from_token),
            "noStrike",
        );
        state(
            "cap",
            listed(&properties.cap, a::TextCapsType::from_token),
            "none",
        );
        state("spc", properties.spc.map(|spc| spc.format()), "0");
        // The size from which letters are kerned is this one in the styles of every version.
        state("kern", properties.kern.map(|kern| kern.format()), "1200");
        let line = match properties.ln.as_deref() {
            Some(line)
                if !matches!(line.choice, Some(a::LinePropertiesChoiceChoice::NoFill(_))) =>
            {
                fragment(line, "a:ln")
            }
            _ => String::new(),
        };
        let effects = match &properties.choice_2 {
            Some(a::TextCharacterPropertiesChoice2Choice::EffectLst(list))
                if **list != a::EffectList::default() =>
            {
                fragment(&**list, "a:effectLst")
            }
            Some(a::TextCharacterPropertiesChoice2Choice::EffectDag(effects)) => {
                fragment(&**effects, "a:effectDag")
            }
            _ => String::new(),
        };
        let mut marks = (properties.highlight.as_deref())
            .map(|color| fragment(color, "a:highlight"))
            .unwrap_or_default();
        if let Some(a::TextCharacterPropertiesChoice3Choice::ULn(line)) = &properties.choice_3 {
            marks += &fragment(&**line, "a:uLn");
        }
        if let Some(a::TextCharacterPropertiesChoice4Choice::UFill(fill)) = &properties.choice_4 {
            marks += &fragment(&**fill, "a:uFill");
        }
        let theme_font = |font: &Option<Box<a::TextFont>>| {
            let typeface = font.as_deref()?.typeface.as_deref()?;
            matches!(
                typeface,
                "+mn-lt" | "+mj-lt" | "+mn-ea" | "+mj-ea" | "+mn-cs" | "+mj-cs"
            )
            .then(|| typeface.to_string())
        };
        let fill = properties.choice.as_ref().map(fill_xml).unwrap_or_default();
        let pieces = [&attributes, &line, &fill, &effects, &marks];
        if pieces.iter().map(|piece| piece.len()).sum::<usize>() > LOOK {
            return None;
        }
        Some(Look {
            bold: properties.b,
            italic: properties.i,
            size: properties.sz.map(|size| size.0),
            shrunk,
            raised: properties.baseline.map(|share| share.0),
            underline: listed(&properties.u, a::TextUnderlineType::from_token),
            plain_color: plain_color(properties.choice.as_ref()),
            attributes,
            line: linked(line)?,
            fill: linked(fill)?,
            effects: linked(effects)?,
            marks: linked(marks)?,
            theme_fonts: [&properties.latin, &properties.ea, &properties.cs].map(theme_font),
            of_level: false,
        })
    }

    /// The look as that of a level of a text style.
    pub(super) fn of_a_level(self) -> Look {
        Look {
            of_level: true,
            ..self
        }
    }

    /// This look over the look `under`, as far as the older format has properties for them.
    pub(super) fn over(&self, under: &Look) -> Look {
        Look {
            bold: self.bold.or(under.bold),
            italic: self.italic.or(under.italic),
            size: self.size.or(under.size),
            raised: self.raised.or(under.raised),
            underline: self.underline.clone().or_else(|| under.underline.clone()),
            plain_color: if self.fill.is_empty() {
                under.plain_color.clone()
            } else {
                self.plain_color.clone()
            },
            ..Look::default()
        }
    }

    /// Whether a level of a text style whose older letters are `own` is the one the copy was made of.
    pub fn stands_for(&self, own: &Chars) -> bool {
        self.agrees(own, WHOLE)
    }

    /// The size to write for a run whose older size is `own`, both in hundredths of a point; none
    /// where the letters have the size of their style.
    pub fn size(&self, own: i64) -> Option<i64> {
        self.size.or((!self.shrunk).then_some(own))
    }

    /// The fill to write for a run whose older colour is stated or not: a plain colour stands where
    /// the older run states one, the others always.
    pub fn fill(&self, stated: bool) -> Option<&str> {
        let further = !self.fill.is_empty() && self.plain_color.is_none();
        (further || (stated && self.plain_color.is_some())).then_some(self.fill.as_str())
    }

    /// Whether the older properties `own` say the same as far as they say anything, in a frame that
    /// leaves the letters `scale` of their size.
    fn agrees(&self, own: &Chars, scale: i64) -> bool {
        let same = |older: Option<bool>, newer: Option<bool>| {
            older.zip(newer).is_none_or(|(older, newer)| older == newer)
        };
        // The older format holds whole points and whole percents.
        let near = |older: Option<i64>, newer: Option<i64>, unit: i64| {
            older
                .zip(newer)
                .is_none_or(|(older, newer)| (older * unit - newer).abs() < unit)
        };
        let color = match (own.color, &self.plain_color) {
            (Some(own), Some(color)) => color.agrees(own),
            _ => true,
        };
        let underlined = self.underline.as_deref().map(|line| line != "none");
        let shown = self.size.map(|size| size.saturating_mul(scale) / WHOLE);
        color
            && same(own.bold, self.bold)
            && same(own.italic, self.italic)
            && same(own.underline, underlined)
            && near(own.size.map(i64::from), shown, 100)
            && near(own.position.map(i64::from), self.raised, 1000)
    }
}

impl PlainColor {
    /// Whether the older run's colour `own` is this one. A scheme colour the older format does not
    /// have stands there as its value.
    fn agrees(&self, own: TextColor) -> bool {
        match (own, self) {
            (TextColor::Rgb(r, g, b), PlainColor::Rgb(value)) => {
                value.eq_ignore_ascii_case(&format!("{r:02X}{g:02X}{b:02X}"))
            }
            (TextColor::Rgb(..), PlainColor::Scheme(name)) => {
                !SCHEME_NAMES.contains(&name.as_str())
            }
            (TextColor::Scheme(index), PlainColor::Scheme(name)) => {
                SCHEME_NAMES.get(usize::from(index)) == Some(&name.as_str())
            }
            (TextColor::Scheme(_), PlainColor::Rgb(_)) => false,
        }
    }
}

/// The element `tag` of `value`, without the declaration the part it goes into has already.
pub(super) fn fragment<T: Element>(value: &T, tag: &str) -> String {
    const DECLARED: &str = " xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"";
    write_fragment(value, tag).replacen(DECLARED, "", 1)
}

/// The token of `value` where it is one that `known` lists.
fn listed<T: Value>(value: &Option<T>, known: impl Fn(&str) -> Option<T>) -> Option<String> {
    token(value).filter(|token| known(token).is_some())
}

fn token<T: Value>(value: &Option<T>) -> Option<String> {
    value.as_ref().map(Value::format)
}

/// The colour of `fill` where it is a single one that nothing changes.
fn plain_color(fill: Option<&a::TextCharacterPropertiesChoiceChoice>) -> Option<PlainColor> {
    use a::SolidColorFillPropertiesChoiceChoice::{SchemeClr, SrgbClr};
    let Some(a::TextCharacterPropertiesChoiceChoice::SolidFill(fill)) = fill else {
        return None;
    };
    match fill.choice.as_ref()? {
        SrgbClr(color) if color.choice.is_empty() => Some(PlainColor::Rgb(color.val.clone()?)),
        SchemeClr(color) if color.choice.is_empty() => Some(PlainColor::Scheme(token(&color.val)?)),
        _ => None,
    }
}

fn fill_xml(fill: &a::TextCharacterPropertiesChoiceChoice) -> String {
    use a::TextCharacterPropertiesChoiceChoice as Fill;
    match fill {
        Fill::NoFill(fill) => fragment(&**fill, "a:noFill"),
        Fill::SolidFill(fill) => fragment(&**fill, "a:solidFill"),
        Fill::GradFill(fill) => fragment(&**fill, "a:gradFill"),
        Fill::BlipFill(fill) => fragment(&**fill, "a:blipFill"),
        Fill::PattFill(fill) => fragment(&**fill, "a:pattFill"),
        Fill::GrpFill(fill) => fragment(&**fill, "a:grpFill"),
    }
}

#[cfg(test)]
mod tests;
