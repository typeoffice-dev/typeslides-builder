//! A picture's corrections (`corrections`): sharpness, brightness, contrast, saturation and
//! colour temperature, written as PowerPoint 16.114 writes them once they are set in its format pane
//! (TypeCORE's `testing/powerpoint-probes/picture-corrections`).
//!
//! The blip draws the corrected picture, and an extension of the blip
//! (`a:extLst/a:ext/a14:imgProps/a14:imgLayer`) keeps the original as the layer, related by the
//! hdphoto relationship, with one `a14:imgEffect` per correction in the order
//! `a14:sharpenSoften`, `a14:colorTemperature`, `a14:saturation`, `a14:brightnessContrast`
//! (`bright` before `contrast`); a correction at its neutral value is not written. PowerPoint draws the blip as
//! it is and computes it again from the layer only when a correction changes on screen.
//!
//! The corrected picture is `picture` when the source states it (a deck PowerPoint saved keeps
//! its own) and otherwise the one the build computes from `src`, named by
//! [`rels::corrected_path`].

use typecore_image::corrections::{Corrections, CorrectionsError};

use super::*;
use typecore_registry::diagnostic::ExpectedRange;
use typecore_registry::rels;
use typecore_registry::units::number;

/// The extension URI of a blip's `a14:imgProps`.
pub(crate) const IMAGE_PROPERTIES_EXTENSION: &str = "{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}";

/// The effects a correction writes, in the order PowerPoint 16.114 writes them, with their
/// attributes.
const EFFECTS: &[(&str, &[&str])] = &[
    ("sharpenSoften", &["amount"]),
    ("colorTemperature", &["colorTemp"]),
    ("saturation", &["sat"]),
    ("brightnessContrast", &["bright", "contrast"]),
];

/// The authored names of a `corrections` value.
const KEYS: &[&str] = &[
    "sharpness",
    "brightness",
    "contrast",
    "saturation",
    "temperature",
    "picture",
];

/// A percent written with its unit (`"20%"`) in thousandths of a percent, the unit the file
/// states it in, an exact half going to the even one.
fn percent(name: &str, value: &Prop) -> Result<i32, Problem> {
    let refused = || {
        Problem::new(
            Code::UnitInvalid,
            format!("{name} is a percent such as \"20%\""),
        )
        .expected(["%"])
    };
    let Prop::String(v) = value else {
        return Err(refused());
    };
    let n: f64 = v
        .trim()
        .strip_suffix('%')
        .and_then(|n| n.trim().parse().ok())
        .ok_or_else(|| refused().actual(v.as_str()))?;
    let thousandths = (n * 1000.0).round_ties_even();
    if !thousandths.is_finite() || thousandths.abs() > f64::from(i32::MAX) {
        return Err(refused().actual(v.as_str()));
    }
    // Within `i32` by the check above.
    Ok(thousandths as i32)
}

/// The temperature in kelvin, a whole number.
fn kelvin(value: &Prop) -> Result<i32, Problem> {
    match value {
        Prop::Number(n) if n.fract() == 0.0 && n.abs() <= f64::from(i32::MAX) => Ok(*n as i32),
        _ => Err(bad("temperature is a whole number of kelvin, such as 5300")),
    }
}

/// A correction outside its range as the problem the author reads, in the unit they write it.
fn out_of_range(e: &CorrectionsError) -> Problem {
    let percent = e.name != "temperature";
    let shown = |v: i32| {
        if percent {
            format!("{}%", f64::from(v) / 1000.0)
        } else {
            v.to_string()
        }
    };
    Problem::new(
        Code::ValueRange,
        format!(
            "{} {} is outside {}..{}",
            e.name,
            shown(e.value),
            shown(e.min),
            shown(e.max)
        ),
    )
    .actual(shown(e.value))
    .expected_range(ExpectedRange {
        min: Some(if percent {
            f64::from(e.min) / 1000.0
        } else {
            f64::from(e.min)
        }),
        max: Some(if percent {
            f64::from(e.max) / 1000.0
        } else {
            f64::from(e.max)
        }),
        unit: percent.then(|| "%".to_string()),
    })
}

/// The corrections a `corrections` value states and the corrected picture it names, if any.
///
/// # Errors
///
/// A problem for a value that is no corrections, a name it has not, a value outside its range,
/// and a `picture` with no correction to have made it.
fn read(value: &Prop) -> Result<(Corrections, Option<String>), Problem> {
    let Prop::Object(o) = value else {
        return Err(bad(
            "corrections is { brightness, contrast, saturation, temperature, picture }",
        ));
    };
    if let Some(other) = o.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(
            Problem::new(Code::PropUnknown, format!("corrections has no {other}"))
                .actual(other.as_str())
                .expected(KEYS.iter().copied()),
        );
    }
    let mut c = Corrections::NEUTRAL;
    if let Some(v) = o.get("sharpness") {
        c.sharpness = percent("sharpness", v)?;
    }
    if let Some(v) = o.get("brightness") {
        c.brightness = percent("brightness", v)?;
    }
    if let Some(v) = o.get("contrast") {
        c.contrast = percent("contrast", v)?;
    }
    if let Some(v) = o.get("saturation") {
        c.saturation = percent("saturation", v)?;
    }
    if let Some(v) = o.get("temperature") {
        c.temperature = kelvin(v)?;
    }
    c.check().map_err(|e| out_of_range(&e))?;
    let picture = match o.get("picture") {
        None => None,
        Some(Prop::String(p)) if !p.trim().is_empty() => Some(p.clone()),
        Some(_) => return Err(bad("picture is the path of the corrected picture")),
    };
    if picture.is_some() && c.is_neutral() {
        return Err(bad(
            "picture is the corrected picture, and corrections that change nothing have none",
        ));
    }
    Ok((c, picture))
}

/// The `a14:imgEffect` list `c` writes, in the order PowerPoint 16.114 writes it; empty when
/// every correction is at its neutral value.
fn effects(c: &Corrections) -> Vec<Prop> {
    let n = |v: i32| Prop::Number(f64::from(v));
    let mut out = Vec::new();
    if c.sharpness != 0 {
        out.push(obj(vec![(
            "sharpenSoften",
            obj(vec![("amount", n(c.sharpness))]),
        )]));
    }
    if c.temperature != Corrections::NEUTRAL.temperature {
        out.push(obj(vec![(
            "colorTemperature",
            obj(vec![("colorTemp", n(c.temperature))]),
        )]));
    }
    if c.saturation != Corrections::NEUTRAL.saturation {
        out.push(obj(vec![(
            "saturation",
            obj(vec![("sat", n(c.saturation))]),
        )]));
    }
    let mut bc = Vec::new();
    if c.brightness != 0 {
        bc.push(("bright", n(c.brightness)));
    }
    if c.contrast != 0 {
        bc.push(("contrast", n(c.contrast)));
    }
    if !bc.is_empty() {
        out.push(obj(vec![("brightnessContrast", obj(bc))]));
    }
    out
}

/// The blip a picture whose `src` is `src` and whose `corrections` are `value` draws: `src`
/// itself when every correction is at its neutral value, otherwise the corrected picture with
/// the extension that keeps `src` as the layer and the corrections.
///
/// # Errors
///
/// What [`read`] refuses, a `src` that is no path, and a `picture` that is `src` itself:
/// PowerPoint 16.114 drops the corrections of a picture whose layer and blip are one part.
pub(super) fn blip(src: &Prop, value: &Prop) -> Result<Prop, Problem> {
    let Prop::String(original) = src else {
        return Err(bad("src is the path of a picture file"));
    };
    let (c, picture) = read(value)?;
    if c.is_neutral() {
        return Ok(obj(vec![("rEmbed", src.clone())]));
    }
    if picture.as_deref().map(str::trim) == Some(original.trim()) {
        return Err(Problem::new(
            Code::PropConflict,
            "picture is src itself: the corrected picture and the original are two files, as \
             PowerPoint 16.114 drops the corrections of a picture whose two are one",
        ));
    }
    let embed = picture.unwrap_or_else(|| rels::corrected_path(original.trim(), &c));
    Ok(obj(vec![
        ("rEmbed", s(&embed)),
        (
            "extLst",
            obj(vec![(
                "ext",
                Prop::List(vec![obj(vec![
                    ("uri", s(IMAGE_PROPERTIES_EXTENSION)),
                    (
                        "imgProps",
                        obj(vec![(
                            "imgLayer",
                            obj(vec![
                                ("rEmbed", src.clone()),
                                ("imgEffect", Prop::List(effects(&c))),
                            ]),
                        )]),
                    ),
                ])]),
            )]),
        ),
    ]))
}

/// A thousandths-of-a-percent value as the percent an author writes (`20000` as `"20%"`),
/// which [`percent`] reads back to the same value.
fn written_percent(v: i64) -> Prop {
    // A value the file states is within `i32`, so the division is exact to three decimals.
    Prop::String(format!("{}%", number(v as f64 / 1000.0)))
}

/// The extensions the blip in the schema props `out` states beside a corrected picture's own,
/// taken out of `out` to stand after it ([`with_extensions`]). None where one of them holds image
/// properties itself, which `corrections` would write twice.
pub(super) fn taken_extensions(out: &mut Props) -> Option<Vec<Prop>> {
    let mut at = out;
    for name in ["blipFill", "blip"] {
        let Some(Prop::Object(inner)) = at.get_mut(name) else {
            return None;
        };
        at = inner;
    }
    let Some(Prop::Object(ext_lst)) = at.get_mut("extLst") else {
        return None;
    };
    let exts = match ext_lst.get("ext") {
        Some(Prop::List(exts)) => exts.clone(),
        Some(one @ Prop::Object(_)) => vec![one.clone()],
        _ => return None,
    };
    if exts.iter().any(holds_image_properties) {
        return None;
    }
    ext_lst.remove("ext");
    Some(exts)
}

/// The corrected picture's `blip` with `exts` after the extension that keeps its layer.
pub(super) fn with_extensions(mut blip: Prop, exts: Vec<Prop>) -> Prop {
    if let Prop::Object(b) = &mut blip
        && let Some(Prop::Object(ext_lst)) = b.get_mut("extLst")
        && let Some(Prop::List(own)) = ext_lst.get_mut("ext")
    {
        own.extend(exts);
    }
    blip
}

/// Whether the extension `ext` holds the image properties a corrected picture keeps its layer in.
pub(crate) fn holds_image_properties(ext: &Prop) -> bool {
    matches!(ext, Prop::Object(e) if e.get("uri") == Some(&s(IMAGE_PROPERTIES_EXTENSION)))
}

/// A corrected picture's blip as its conveniences.
#[derive(Debug)]
pub(crate) struct Folded {
    /// The layer, the picture the corrections are of.
    pub src: Prop,
    pub corrections: Prop,
    /// What else the blip states, which stays in its schema props.
    pub rest: Props,
}

/// A blip's props as `src` and `corrections` when it is a corrected picture as
/// PowerPoint 16.114 writes one: its own picture, and first among its extensions one holding the
/// layer with nothing but corrections, each written once, in the order PowerPoint writes them, at
/// a value other than its neutral one, within its range, the layer another file than the blip.
/// `None` for any other blip.
pub(crate) fn folded(blip: &Props) -> Option<Folded> {
    let Some(Prop::String(picture)) = blip.get("rEmbed") else {
        return None;
    };
    let Some(Prop::Object(ext_lst)) = blip.get("extLst") else {
        return None;
    };
    let (ext, others) = match ext_lst.get("ext") {
        Some(Prop::List(exts)) => exts.split_first()?,
        Some(one @ Prop::Object(_)) => (one, &[][..]),
        _ => return None,
    };
    if others.iter().any(holds_image_properties) {
        return None;
    }
    let Prop::Object(ext) = ext else { return None };
    if ext.len() != 2 || ext.get("uri") != Some(&s(IMAGE_PROPERTIES_EXTENSION)) {
        return None;
    }
    let Some(Prop::Object(props)) = ext.get("imgProps") else {
        return None;
    };
    let Some(Prop::Object(layer)) = props.get("imgLayer").filter(|_| props.len() == 1) else {
        return None;
    };
    if layer.len() != 2 {
        return None;
    }
    let Some(Prop::String(src)) = layer.get("rEmbed") else {
        return None;
    };
    if src.trim() == picture.trim() {
        return None;
    }
    let listed = match layer.get("imgEffect") {
        Some(Prop::List(effects)) => effects.clone(),
        Some(one @ Prop::Object(_)) => vec![one.clone()],
        _ => return None,
    };
    let mut c = Corrections::NEUTRAL;
    let mut next = 0;
    for effect in &listed {
        let Prop::Object(effect) = effect else {
            return None;
        };
        let [(name, Prop::Object(attrs))] = effect.iter().collect::<Vec<_>>()[..] else {
            return None;
        };
        let at = EFFECTS[next..].iter().position(|(n, _)| n == name)? + next;
        next = at + 1;
        let (_, names) = EFFECTS[at];
        if attrs.is_empty() || attrs.keys().any(|k| !names.contains(&k.as_str())) {
            return None;
        }
        for (attr, value) in attrs {
            let Prop::Number(v) = value else { return None };
            if v.fract() != 0.0 || v.abs() > f64::from(i32::MAX) {
                return None;
            }
            // Within `i32` by the check above.
            let v = *v as i32;
            let (slot, neutral) = match attr.as_str() {
                "amount" => (&mut c.sharpness, 0),
                "colorTemp" => (&mut c.temperature, Corrections::NEUTRAL.temperature),
                "sat" => (&mut c.saturation, Corrections::NEUTRAL.saturation),
                "bright" => (&mut c.brightness, 0),
                _ => (&mut c.contrast, 0),
            };
            if v == neutral {
                return None;
            }
            *slot = v;
        }
    }
    if c.is_neutral() || c.check().is_err() {
        return None;
    }
    let mut out = Vec::new();
    if c.sharpness != 0 {
        out.push(("sharpness", written_percent(i64::from(c.sharpness))));
    }
    if c.brightness != 0 {
        out.push(("brightness", written_percent(i64::from(c.brightness))));
    }
    if c.contrast != 0 {
        out.push(("contrast", written_percent(i64::from(c.contrast))));
    }
    if c.saturation != Corrections::NEUTRAL.saturation {
        out.push(("saturation", written_percent(i64::from(c.saturation))));
    }
    if c.temperature != Corrections::NEUTRAL.temperature {
        out.push(("temperature", Prop::Number(f64::from(c.temperature))));
    }
    out.push(("picture", s(picture)));
    let mut rest = blip.clone();
    rest.remove("rEmbed");
    let mut kept = ext_lst.clone();
    match others.is_empty() {
        true => kept.remove("ext"),
        false => kept.insert("ext".to_string(), Prop::List(others.to_vec())),
    };
    match kept.is_empty() {
        true => rest.remove("extLst"),
        false => rest.insert("extLst".to_string(), Prop::Object(kept)),
    };
    Some(Folded {
        src: s(src),
        corrections: obj(out),
        rest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corrections(entries: Vec<(&str, Prop)>) -> Prop {
        obj(entries)
    }

    /// Every percent in a correction's range reads back from the form the fold writes it in.
    #[test]
    fn a_percent_the_fold_writes_reads_back_to_the_same_value() {
        for v in (-100_000..=400_000).step_by(1) {
            assert_eq!(
                percent("brightness", &written_percent(v)).ok(),
                Some(v as i32),
                "{v}"
            );
        }
    }

    #[test]
    fn corrections_write_the_effects_in_powerpoints_order_without_neutral_values() {
        let value = corrections(vec![
            ("brightness", s("20%")),
            ("saturation", s("150%")),
            ("temperature", Prop::Number(8000.0)),
        ]);
        let Prop::Object(blip) = blip(&s("img/a.png"), &value).unwrap() else {
            panic!("a blip");
        };
        assert_eq!(
            blip.get("rEmbed"),
            Some(&s(
                ".corrected/sharpness=0,brightness=20000,contrast=0,saturation=150000,temperature=8000/img/a.png.png"
            ))
        );
        let back = folded(&blip).expect("the blip folds back");
        assert_eq!(back.src, s("img/a.png"));
        assert_eq!(back.rest, Props::new());
        let Prop::Object(folded) = back.corrections else {
            panic!("an object");
        };
        assert_eq!(folded.get("brightness"), Some(&s("20%")));
        assert_eq!(folded.get("contrast"), None);
        assert_eq!(folded.get("temperature"), Some(&Prop::Number(8000.0)));
    }

    #[test]
    fn neutral_corrections_write_the_picture_alone() {
        let value = corrections(vec![
            ("brightness", s("0%")),
            ("saturation", s("100%")),
            ("temperature", Prop::Number(6500.0)),
        ]);
        assert_eq!(
            blip(&s("img/a.png"), &value).unwrap(),
            obj(vec![("rEmbed", s("img/a.png"))])
        );
    }

    #[test]
    fn corrections_outside_their_range_or_unknown_are_refused() {
        for (value, code) in [
            (
                corrections(vec![("brightness", s("101%"))]),
                Code::ValueRange,
            ),
            (
                corrections(vec![("saturation", s("401%"))]),
                Code::ValueRange,
            ),
            (
                corrections(vec![("temperature", Prop::Number(1499.0))]),
                Code::ValueRange,
            ),
            (
                corrections(vec![("temperature", Prop::Number(11_501.0))]),
                Code::ValueRange,
            ),
            (
                corrections(vec![("contrast", Prop::Number(20.0))]),
                Code::UnitInvalid,
            ),
            (
                corrections(vec![("sharpness", s("101%"))]),
                Code::ValueRange,
            ),
            (
                corrections(vec![("sharpness", s("-101%"))]),
                Code::ValueRange,
            ),
            (corrections(vec![("blur", s("20%"))]), Code::PropUnknown),
        ] {
            let problem = blip(&s("img/a.png"), &value).expect_err("refused");
            assert_eq!(problem.code(), code, "{value:?}");
        }
    }

    /// A corrected picture that is the original itself is refused: PowerPoint 16.114 drops the
    /// corrections of a picture whose layer and blip are one part.
    #[test]
    fn a_corrected_picture_that_is_src_is_refused() {
        let same = corrections(vec![("brightness", s("20%")), ("picture", s("img/a.png"))]);
        assert_eq!(
            blip(&s("img/a.png"), &same).expect_err("one part").code(),
            Code::PropConflict
        );
        let other = corrections(vec![("brightness", s("20%")), ("picture", s("img/b.png"))]);
        assert!(blip(&s("img/a.png"), &other).is_ok());
    }

    /// Corrections are computed from `src`: a picture stating them without it is refused.
    #[test]
    fn corrections_without_src_are_refused() {
        let value = corrections(vec![("brightness", s("20%"))]);
        let problems = expand(
            "p:CT_Picture",
            &Props::from([("corrections".to_string(), value.clone())]),
        )
        .expect_err("no src");
        assert!(
            problems.iter().any(|p| p.message().contains("give src")),
            "{problems:?}"
        );
        assert!(
            expand(
                "p:CT_Picture",
                &Props::from([
                    ("corrections".to_string(), value),
                    ("src".to_string(), s("img/a.png")),
                ]),
            )
            .is_ok()
        );
    }
}
