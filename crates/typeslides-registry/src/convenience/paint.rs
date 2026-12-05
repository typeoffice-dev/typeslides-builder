//! The color and fill conveniences.

use super::*;

/// A color: `"#1F4E79"`, or `{ scheme: "accent1", lumMod: "75%" }`, `{ rgb: "#…" }`,
/// `{ preset: "red" }`, `{ system: "windowText" }`, each with color transforms.
pub(crate) fn color(value: &Prop) -> Result<Prop, Problem> {
    match value {
        Prop::String(hex) => {
            let h = hex.trim_start_matches('#');
            if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) {
                Ok(obj(vec![(
                    "srgbClr",
                    obj(vec![("val", s(&h.to_ascii_uppercase()))]),
                )]))
            } else {
                Err(Problem::new(
                    Code::ColourInvalid,
                    format!("{hex:?} is not a color: write \"#RRGGBB\" or an object"),
                )
                .actual(hex.as_str()))
            }
        }
        Prop::Object(o) => {
            let mut transforms = Props::new();
            let mut base = None;
            for (k, v) in o {
                match k.as_str() {
                    "scheme" => base = Some(("schemeClr", v.clone())),
                    "rgb" => {
                        let Prop::String(h) = v else {
                            return Err(Problem::new(Code::ColourInvalid, "rgb takes \"#RRGGBB\""));
                        };
                        base = Some((
                            "srgbClr",
                            s(&h.trim_start_matches('#').to_ascii_uppercase()),
                        ));
                    }
                    "preset" => base = Some(("prstClr", v.clone())),
                    "system" => base = Some(("sysClr", v.clone())),
                    transform => {
                        transforms.insert(transform.to_string(), obj(vec![("val", v.clone())]));
                    }
                }
            }
            let (variant, val) =
                base.ok_or_else(|| bad("a color object names scheme, rgb, preset or system"))?;
            transforms.insert("val".into(), val);
            Ok(obj(vec![(variant, Prop::Object(transforms))]))
        }
        _ => Err(bad("a color is \"#RRGGBB\" or an object")),
    }
}

/// A fill as the variant prop of a fill choice: `"none"`, `"group"`, a color,
/// `{ solid }`, `{ gradient: { stops, angle } }`, `{ pattern }`, `{ picture }`.
pub(crate) fn fill(value: &Prop) -> Result<(String, Prop), Problem> {
    match value {
        Prop::String(v) if v == "none" => Ok(("noFill".into(), Prop::Bool(true))),
        Prop::String(v) if v == "group" => Ok(("grpFill".into(), Prop::Bool(true))),
        Prop::String(_) => Ok(("solidFill".into(), color(value)?)),
        Prop::Object(o) if o.contains_key("solid") => Ok(("solidFill".into(), color(&o["solid"])?)),
        Prop::Object(o) if o.contains_key("gradient") => {
            let Prop::Object(g) = &o["gradient"] else {
                return Err(bad("gradient takes an object"));
            };
            let Some(Prop::List(stops)) = g.get("stops") else {
                return Err(bad("a gradient has stops"));
            };
            let mut gs = Vec::new();
            for stop in stops {
                let Prop::Object(st) = stop else {
                    return Err(bad("a stop is { position, color }"));
                };
                let Prop::Object(mut c) =
                    color(st.get("color").ok_or_else(|| bad("a stop has a color"))?)?
                else {
                    return Err(bad("a stop's color is a color"));
                };
                c.insert(
                    "pos".into(),
                    st.get("position")
                        .cloned()
                        .ok_or_else(|| bad("a stop has a position"))?,
                );
                gs.push(Prop::Object(c));
            }
            let mut out = vec![("gsLst", obj(vec![("gs", Prop::List(gs))]))];
            match g.get("path") {
                Some(path) => out.push(("path", obj(vec![("path", path.clone())]))),
                None => out.push((
                    "lin",
                    obj(vec![
                        ("ang", g.get("angle").cloned().unwrap_or(Prop::Number(0.0))),
                        ("scaled", Prop::Bool(false)),
                    ]),
                )),
            }
            Ok(("gradFill".into(), obj(out)))
        }
        Prop::Object(o) if o.contains_key("pattern") => {
            let Prop::Object(pat) = &o["pattern"] else {
                return Err(bad("pattern takes an object"));
            };
            let mut out = vec![(
                "prst",
                pat.get("preset")
                    .cloned()
                    .ok_or_else(|| bad("a pattern has a preset"))?,
            )];
            if let Some(f) = pat.get("foreground") {
                out.push(("fgClr", color(f)?));
            }
            if let Some(b) = pat.get("background") {
                out.push(("bgClr", color(b)?));
            }
            Ok(("pattFill".into(), obj(out)))
        }
        Prop::Object(o) if o.contains_key("picture") => Ok((
            "blipFill".into(),
            obj(vec![
                ("blip", obj(vec![("rEmbed", o["picture"].clone())])),
                ("stretch", obj(vec![("fillRect", Prop::Bool(true))])),
            ]),
        )),
        Prop::Object(_) => Ok(("solidFill".into(), color(value)?)),
        _ => Err(bad("a fill is \"none\", a color or an object")),
    }
}
