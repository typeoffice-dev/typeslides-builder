//! Paint and runs: the colors of fills and glyphs with the theme slots they name, and the
//! applied values of a text body's runs.

use typecore_color::Rgb;
use typecore_font::text_measure::classify_script;
use typecore_model::resolve::RunFill;
use typecore_model::resolve::Source;
use typecore_model::resolve::{Fill, Palette, SchemaColor, Themed};
use typecore_model::schema::a;
use typecore_ooxml::Value;
use typeslides_model::resolve::{MasterTextStyle, Scope, stage};
use typeslides_model::schema::p;

/// The size text takes where no stage of its chain states one.
const DEFAULT_SIZE_PT: f64 = 18.0;

/// The scripts whose letter spacing `letter-spacing-cjk` reads.
const CJK: [&str; 4] = ["Hang", "Hans", "Hant", "Jpan"];

/// What paints an area.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Paint {
    /// Nothing: what is below shows through.
    None,
    /// One color at an opacity (1 is opaque), with the theme slot it names when it names
    /// one (`accent1`, `dk1`).
    Solid {
        rgb: Rgb,
        alpha: f64,
        slot: Option<String>,
    },
    /// A gradient, a picture, a pattern, a chart or a table: no one color.
    Other,
}

/// One run of a text body, its values applied.
#[derive(Debug, Clone)]
pub(super) struct Run {
    pub text: String,
    /// The index of the paragraph of the body the run belongs to.
    pub paragraph: usize,
    /// How many characters of the paragraph stand before the run, a line break counted as one.
    pub start: usize,
    /// Whether a line break (`a:br`) precedes the run within its paragraph.
    pub break_before: bool,
    /// The size drawn, in points: the applied size times the body's font scale.
    pub size: f64,
    /// The size the run states itself, in hundredths of a point.
    pub stated: Option<i64>,
    /// The size the run would take with no size of its own, in hundredths of a point.
    pub inherited: i64,
    /// Where the size it takes was stated, when not on the run itself ([`size_source`]).
    pub size_from: Option<String>,
    pub bold: bool,
    /// Letter spacing, in points.
    pub spacing: f64,
    /// Whether the run holds Hangul, Han or Japanese.
    pub cjk: bool,
    pub color: Paint,
    /// The color of the glyphs' outline (`a:ln`), `None` for glyphs drawn with none.
    pub outline: Paint,
}

/// The theme slot a colour names, through the colour map (`tx1` is `dk1` under the usual
/// map); `phClr` names the slot of the colour standing for it.
pub(super) fn slot_of(
    color: SchemaColor<'_>,
    placeholder: Option<SchemaColor<'_>>,
    map: Option<&a::ColorMapping>,
) -> Option<String> {
    let SchemaColor::Scheme(c) = color else {
        return None;
    };
    let val = c.val.as_ref()?;
    if *val == a::SchemeColorVal::PhClr {
        return placeholder.and_then(|p| slot_of(p, None, map));
    }
    let name = val.format();
    let mapped = map.and_then(|m| {
        let index = match name.as_str() {
            "bg1" => m.bg1.as_ref(),
            "tx1" => m.tx1.as_ref(),
            "bg2" => m.bg2.as_ref(),
            "tx2" => m.tx2.as_ref(),
            "accent1" => m.accent1.as_ref(),
            "accent2" => m.accent2.as_ref(),
            "accent3" => m.accent3.as_ref(),
            "accent4" => m.accent4.as_ref(),
            "accent5" => m.accent5.as_ref(),
            "accent6" => m.accent6.as_ref(),
            "hlink" => m.hlink.as_ref(),
            "folHlink" => m.fol_hlink.as_ref(),
            _ => None,
        }?;
        Some(index.format())
    });
    Some(mapped.unwrap_or(name))
}

/// The paint of a fill a scope resolved.
pub(super) fn paint_of(
    fill: Option<&Themed<'_, Fill<'_>>>,
    palette: Option<&Palette>,
    map: Option<&a::ColorMapping>,
    group: impl FnOnce() -> Paint,
) -> Paint {
    let Some(themed) = fill else {
        return Paint::None;
    };
    let placeholder = themed.placeholder_color.map(SchemaColor::from);
    match themed.value {
        Fill::None => Paint::None,
        Fill::Solid(s) => {
            let Some(palette) = palette else {
                return Paint::Other;
            };
            match (palette.solid(s, placeholder), s.choice.as_ref()) {
                (Ok(c), Some(choice)) => Paint::Solid {
                    rgb: c.rgb,
                    alpha: c.alpha,
                    slot: slot_of(SchemaColor::from(choice), placeholder, map),
                },
                _ => Paint::Other,
            }
        }
        Fill::Group => group(),
        Fill::Gradient(_) | Fill::Picture(_) | Fill::Pattern(_) => Paint::Other,
    }
}

/// A run's glyph color: what its chain states, or the opaque black PowerPoint draws where
/// nothing states one.
fn run_color(
    fill: Option<&RunFill<'_>>,
    palette: Option<&Palette>,
    map: Option<&a::ColorMapping>,
) -> Paint {
    let black = Paint::Solid {
        rgb: Rgb::new(0, 0, 0),
        alpha: 1.0,
        slot: None,
    };
    let Some(palette) = palette else {
        return Paint::Other;
    };
    match fill {
        None => black,
        Some(RunFill::Stated(a::TextCharacterPropertiesChoiceChoice::SolidFill(s))) => {
            match (palette.solid(s, None), s.choice.as_ref()) {
                (Ok(c), Some(choice)) => Paint::Solid {
                    rgb: c.rgb,
                    alpha: c.alpha,
                    slot: slot_of(SchemaColor::from(choice), None, map),
                },
                _ => Paint::Other,
            }
        }
        Some(RunFill::Stated(a::TextCharacterPropertiesChoiceChoice::NoFill(_))) => Paint::None,
        Some(RunFill::Stated(_)) => Paint::Other,
        Some(RunFill::Color(c)) => match SchemaColor::of(c) {
            Some(color) => match palette.resolve(color) {
                Ok(r) => Paint::Solid {
                    rgb: r.rgb,
                    alpha: r.alpha,
                    slot: slot_of(color, None, map),
                },
                Err(_) => Paint::Other,
            },
            None => black,
        },
    }
}

/// A run's glyph outline color: the one color its `a:ln` fills with, if any.
fn outline_color(
    line: Option<&a::LineProperties>,
    palette: Option<&Palette>,
    map: Option<&a::ColorMapping>,
) -> Paint {
    let Some(choice) = line.and_then(|l| l.choice.as_ref()) else {
        return Paint::None;
    };
    let Some(palette) = palette else {
        return Paint::Other;
    };
    match choice {
        a::LinePropertiesChoiceChoice::NoFill(_) => Paint::None,
        a::LinePropertiesChoiceChoice::SolidFill(s) => {
            match (palette.solid(s, None), s.choice.as_ref()) {
                (Ok(c), Some(choice)) => Paint::Solid {
                    rgb: c.rgb,
                    alpha: c.alpha,
                    slot: slot_of(SchemaColor::from(choice), None, map),
                },
                _ => Paint::Other,
            }
        }
        _ => Paint::Other,
    }
}

/// Whether a run's words are Hangul, Han or Japanese: by its characters, or by the
/// language its `lang` or `altLang` names.
fn is_cjk(text: &str, langs: &[Option<&str>]) -> bool {
    let by_text = text.chars().any(|c| {
        classify_script(c as u32)
            .code()
            .is_some_and(|code| CJK.contains(&code))
    });
    by_text
        || langs.iter().flatten().any(|l| {
            let l = l.to_ascii_lowercase();
            (l.starts_with("ko") || l.starts_with("ja") || l.starts_with("zh")) && !text.is_ascii()
        })
}

/// The part of the chain a size an element inherits was stated in, as a hover names it.
fn size_source(source: &Source<'_>) -> Option<String> {
    Some(match source {
        Source::Own => return None,
        Source::ListStyle => "the shape's own list style".into(),
        Source::FontRef => "the shape's font reference".into(),
        Source::Group => "its group".into(),
        Source::TableStyle => "the table style".into(),
        Source::Inherited(origin) => {
            let key = origin.key.unwrap_or_default();
            match origin.stage {
                stage::LAYOUT => format!("slide layout `{key}`'s placeholder"),
                stage::MASTER => format!("master `{key}`'s placeholder"),
                stage::PRESENTATION_DEFAULT => "the presentation's default text style".into(),
                other => match MasterTextStyle::of_stage(other) {
                    Some(style) => {
                        let style = match style {
                            MasterTextStyle::Title => "title",
                            MasterTextStyle::Body => "body",
                            MasterTextStyle::Other => "other",
                        };
                        format!("master `{key}`'s {style} text style")
                    }
                    None => format!("{other} `{key}`"),
                },
            }
        }
        Source::Theme(key) => format!("the theme of master `{key}`"),
        Source::Default(_) => "the default".into(),
    })
}

/// The runs of a shape's text body, their values applied, at `font_scale`.
pub(super) fn runs<'a>(
    scope: &Scope<'a>,
    shape: &'a p::Shape,
    font_scale: f64,
    palette: Option<&Palette>,
    map: Option<&a::ColorMapping>,
) -> Vec<Run> {
    let Some(body) = shape.tx_body.as_deref() else {
        return Vec::new();
    };
    let chain = scope.shape_text(shape);
    let mut out = Vec::new();
    for (paragraph, para) in body.p.iter().enumerate() {
        let applied = chain.paragraph(para);
        let inherited = chain
            .run_properties(&applied, None)
            .sz
            .map_or((DEFAULT_SIZE_PT * 100.0) as i64, |s| s.value.0);
        let mut break_before = false;
        let mut at = 0;
        for child in &para.choice {
            let (r_pr, text) = match child {
                a::TextParagraphChoiceChoice::Br(_) => {
                    break_before = true;
                    at += 1;
                    continue;
                }
                a::TextParagraphChoiceChoice::R(r) => {
                    (r.r_pr.as_deref(), r.t.clone().unwrap_or_default())
                }
                a::TextParagraphChoiceChoice::Fld(f) => {
                    (f.r_pr.as_deref(), f.t.clone().unwrap_or_default())
                }
                _ => continue,
            };
            let start = at;
            at += text.chars().count();
            let run = chain.run_properties(&applied, r_pr);
            let size = run
                .sz
                .as_ref()
                .map_or(DEFAULT_SIZE_PT * 100.0, |s| s.value.0 as f64);
            let stated = run
                .sz
                .as_ref()
                .filter(|s| matches!(s.source, Source::Own))
                .map(|s| s.value.0);
            let langs = [
                run.lang.as_ref().map(|l| l.value),
                run.alt_lang.as_ref().map(|l| l.value),
            ];
            out.push(Run {
                cjk: is_cjk(&text, &langs),
                text,
                paragraph,
                start,
                break_before: std::mem::take(&mut break_before),
                size: size / 100.0 * font_scale,
                stated,
                inherited,
                // A size nothing in the chain states is the default.
                size_from: run.sz.as_ref().map_or_else(
                    || Some("the default".to_string()),
                    |sz| size_source(&sz.source),
                ),
                bold: run.b.as_ref().is_some_and(|b| b.value),
                spacing: run.spc.as_ref().map_or(0.0, |s| s.value.0 as f64 / 100.0),
                color: run_color(run.fill.as_ref().map(|f| &f.value), palette, map),
                outline: outline_color(run.ln.as_ref().map(|l| l.value), palette, map),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use typecore_model::resolve::DefaultRule;

    use super::*;

    #[test]
    fn a_size_source_names_every_stage_of_the_chain() {
        let named = |source: Source<'_>| size_source(&source);
        assert_eq!(named(Source::Own), None);
        assert_eq!(
            named(Source::ListStyle).as_deref(),
            Some("the shape's own list style")
        );
        assert_eq!(
            named(Source::FontRef).as_deref(),
            Some("the shape's font reference")
        );
        assert_eq!(named(Source::Group).as_deref(), Some("its group"));
        assert_eq!(
            named(Source::TableStyle).as_deref(),
            Some("the table style")
        );
        assert_eq!(
            named(stage::layout("title-content")).as_deref(),
            Some("slide layout `title-content`'s placeholder")
        );
        assert_eq!(
            named(stage::master("office")).as_deref(),
            Some("master `office`'s placeholder")
        );
        for (style, word) in [
            (MasterTextStyle::Title, "title"),
            (MasterTextStyle::Body, "body"),
            (MasterTextStyle::Other, "other"),
        ] {
            assert_eq!(
                named(stage::master_text_style("office", style)),
                Some(format!("master `office`'s {word} text style"))
            );
        }
        assert_eq!(
            named(stage::presentation_default()).as_deref(),
            Some("the presentation's default text style")
        );
        assert_eq!(
            named(Source::Theme("office")).as_deref(),
            Some("the theme of master `office`")
        );
        for rule in [DefaultRule::Schema, DefaultRule::Measured] {
            assert_eq!(named(Source::Default(rule)).as_deref(), Some("the default"));
        }
    }
}
