//! The frame, geometry, line, size, spacing and alignment conveniences.

use typecore_model::geometry::{preset_adjusts, preset_names};

use super::*;

pub(super) fn frame(value: &Prop) -> Result<Prop, Problem> {
    let Prop::Object(f) = value else {
        return Err(bad("a frame is { x, y, width, height }"));
    };
    let get = |k: &str| {
        f.get(k).cloned().ok_or_else(|| {
            bad(format!(
                "a frame has {k}; only a shape with autofit=\"shape\" may leave its height out"
            ))
        })
    };
    let mut out = vec![
        ("off", obj(vec![("x", get("x")?), ("y", get("y")?)])),
        (
            "ext",
            obj(vec![("cx", get("width")?), ("cy", get("height")?)]),
        ),
    ];
    for (from, to) in [("rotation", "rot"), ("flipH", "flipH"), ("flipV", "flipV")] {
        if let Some(v) = f.get(from) {
            out.push((to, v.clone()));
        }
    }
    Ok(obj(out))
}

/// `geometry`: a preset by name, with an empty `a:avLst`, or `{ preset, adjust }`, whose
/// `a:avLst` states every adjust value the preset takes, in the order the standard lists
/// them, those `adjust` leaves out at the preset's default: PowerPoint asks to repair a
/// preset whose `a:avLst` states only some of them, or states them in another order
/// (testing/powerpoint-probes/adjust-values). A name that is no preset of the standard is
/// `enum-invalid`, with the nearest preset names.
pub(super) fn geometry(value: &Prop) -> Result<Prop, Problem> {
    match value {
        Prop::String(preset) => {
            adjusts_of(preset)?;
            Ok(obj(vec![("prst", s(preset)), ("avLst", Prop::Bool(true))]))
        }
        Prop::Object(g) => {
            let preset = g
                .get("preset")
                .cloned()
                .ok_or_else(|| bad("a geometry object has a preset"))?;
            let Prop::String(name) = &preset else {
                return Err(bad("a geometry's preset is a preset name"));
            };
            let adjusts = adjusts_of(name)?;
            let mut given = BTreeMap::new();
            if let Some(Prop::Object(adjust)) = g.get("adjust") {
                for (name, v) in adjust {
                    let fmla = match v {
                        Prop::Number(n) => format!("val {}", *n as i64),
                        Prop::String(f) => f.clone(),
                        _ => return Err(bad(format!("adjust {name} is a number or a formula"))),
                    };
                    given.insert(name.as_str(), fmla);
                }
            }
            let av = if given.is_empty() {
                Prop::Bool(true)
            } else {
                let takes: Vec<&str> = adjusts.iter().map(|(n, _)| *n).collect();
                if let Some(other) = given.keys().find(|n| !takes.contains(n)) {
                    return Err(Problem::new(
                        Code::AdjustUnknown,
                        format!(
                            "{name} takes no adjust value {other}; it takes {}",
                            if takes.is_empty() {
                                "none".to_owned()
                            } else {
                                takes.join(", ")
                            }
                        ),
                    )
                    .actual(*other)
                    .expected(takes.iter().copied()));
                }
                let gd = adjusts
                    .iter()
                    .map(|(n, default)| {
                        let fmla = given.get(n).map_or(*default, String::as_str);
                        obj(vec![("name", s(n)), ("fmla", s(fmla))])
                    })
                    .collect();
                obj(vec![("gd", Prop::List(gd))])
            };
            Ok(obj(vec![("prst", preset), ("avLst", av)]))
        }
        _ => Err(bad("a geometry is a preset name or { preset, adjust }")),
    }
}

/// The adjust values the preset geometry `name` takes, each with its default formula, or
/// `enum-invalid` naming the nearest presets.
fn adjusts_of(name: &str) -> Result<&'static [(&'static str, &'static str)], Problem> {
    preset_adjusts(name).ok_or_else(|| {
        Problem::new(
            Code::EnumInvalid,
            format!("{name} is not a preset geometry"),
        )
        .actual(name)
        .expected(nearest(name, preset_names(), 5))
    })
}

pub(crate) fn line(value: &Prop) -> Result<Prop, Problem> {
    match value {
        Prop::String(v) if v == "none" => Ok(obj(vec![("noFill", Prop::Bool(true))])),
        Prop::Object(l) => {
            let mut out = Props::new();
            for (k, v) in l {
                match k.as_str() {
                    "width" => {
                        out.insert("w".into(), v.clone());
                    }
                    "color" => {
                        out.insert(
                            "solidFill".into(),
                            match color(v)? {
                                Prop::Object(o) => Prop::Object(o),
                                other => other,
                            },
                        );
                    }
                    "dash" => {
                        out.insert("prstDash".into(), obj(vec![("val", v.clone())]));
                    }
                    "cap" => {
                        out.insert("cap".into(), v.clone());
                    }
                    "compound" => {
                        out.insert("cmpd".into(), v.clone());
                    }
                    "sketch" => {
                        return Err(bad(
                            "sketch is the line setting of a shape (Shape, or a component written as one, such as TextBox) or a picture (Picture)",
                        ));
                    }
                    other => return Err(bad(format!("a line has no {other}"))),
                }
            }
            Ok(Prop::Object(out))
        }
        _ => Err(bad("a line is \"none\" or { width, color, dash }")),
    }
}

pub(super) fn size(value: &Prop) -> Result<Prop, Problem> {
    let Prop::Object(o) = value else {
        return Err(bad("a size is { width, height }"));
    };
    Ok(obj(vec![
        (
            "cx",
            o.get("width")
                .cloned()
                .ok_or_else(|| bad("a size has a width"))?,
        ),
        (
            "cy",
            o.get("height")
                .cloned()
                .ok_or_else(|| bad("a size has a height"))?,
        ),
    ]))
}

/// A spacing: `"120%"` of the line, or `"6pt"`.
pub(super) fn spacing(value: &Prop) -> Result<Prop, Problem> {
    match value {
        Prop::String(v) if v.trim().ends_with('%') => {
            Ok(obj(vec![("spcPct", obj(vec![("val", value.clone())]))]))
        }
        Prop::String(v) if v.trim().ends_with("pt") => {
            let n: f64 = v
                .trim()
                .trim_end_matches("pt")
                .trim()
                .parse()
                .map_err(|_| {
                    Problem::new(Code::UnitInvalid, format!("{v:?} is not a spacing"))
                        .actual(v.as_str())
                        .expected(["%", "pt"])
                })?;
            Ok(obj(vec![(
                "spcPts",
                obj(vec![("val", Prop::Number((n * 100.0).round()))]),
            )]))
        }
        _ => Err(bad("a spacing is \"120%\" or \"6pt\"")),
    }
}

pub(super) fn align(value: &Prop) -> Result<Prop, Problem> {
    let Prop::String(v) = value else {
        return Err(bad("an alignment is a word"));
    };
    Ok(s(match v.as_str() {
        "left" => "l",
        "center" => "ctr",
        "right" => "r",
        "justify" => "just",
        "distributed" => "dist",
        other => other,
    }))
}
