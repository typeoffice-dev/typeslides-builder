//! The color, fill and line conveniences run backwards: the convenience value that writes a
//! schema value exactly, or `None` where none does.

use std::collections::BTreeMap;

use typecore_registry::node::Prop;

type Props = BTreeMap<String, Prop>;

/// Whether scheme colors fold (R11a) besides the hex ones (R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Colors {
    pub scheme: bool,
}

/// The color transforms of a color element as the convenience takes them, each by its name:
/// from a `choice` list whose variants come in the order the convenience writes them (by
/// name) and repeat none, each `{ <name>: { val } }`.
fn transforms(element: &Props) -> Option<Props> {
    let mut out = Props::new();
    for (k, v) in element {
        match k.as_str() {
            "val" => {}
            "choice" => {
                let Prop::List(items) = v else { return None };
                let mut last: Option<String> = None;
                for item in items {
                    let Prop::Object(o) = item else { return None };
                    let [(name, Prop::Object(t))] = o.iter().collect::<Vec<_>>()[..] else {
                        return None;
                    };
                    if t.len() != 1 {
                        return None;
                    }
                    let val = t.get("val")?;
                    if last.as_ref().is_some_and(|l| l >= name) {
                        return None;
                    }
                    last = Some(name.clone());
                    out.insert(name.clone(), val.clone());
                }
            }
            // A single transform the reader kept by its own name.
            name => {
                let Prop::Object(t) = v else { return None };
                if t.len() != 1 {
                    return None;
                }
                out.insert(name.to_string(), t.get("val")?.clone());
            }
        }
    }
    Some(out)
}

/// A color element's choice (`{ srgbClr: { val } }`) as the `Color` convenience value.
pub(crate) fn color(value: &Prop, colors: Colors) -> Option<Prop> {
    let Prop::Object(o) = value else { return None };
    let [(variant, Prop::Object(element))] = o.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    let val = element.get("val")?;
    let mut out = transforms(element)?;
    match variant.as_str() {
        "srgbClr" => {
            let Prop::String(hex) = val else { return None };
            if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            // The convenience writes the hex upper case.
            if hex.to_ascii_uppercase() != *hex {
                return None;
            }
            if out.is_empty() {
                return Some(Prop::String(format!("#{hex}")));
            }
            out.insert("rgb".into(), Prop::String(format!("#{hex}")));
        }
        "schemeClr" if colors.scheme => {
            out.insert("scheme".into(), val.clone());
        }
        "prstClr" => {
            out.insert("preset".into(), val.clone());
        }
        _ => return None,
    }
    Some(Prop::Object(out))
}

/// The fill variants a `fill` convenience writes.
pub(crate) const FILL_VARIANTS: &[&str] = &["noFill", "grpFill", "solidFill", "gradFill"];

/// One fill variant of a shape's properties (`solidFill: { srgbClr }`) as the `Fill`
/// convenience value.
pub(crate) fn fill(variant: &str, value: &Prop, colors: Colors) -> Option<Prop> {
    match (variant, value) {
        ("noFill", Prop::Bool(true)) => Some(Prop::String("none".into())),
        ("grpFill", Prop::Bool(true)) => Some(Prop::String("group".into())),
        ("solidFill", v) => color(v, colors),
        ("gradFill", Prop::Object(g)) => gradient(g, colors),
        _ => None,
    }
}

/// A linear or path gradient as `{ gradient: { stops, angle } }` or `{ gradient: { stops,
/// path } }`, when it states nothing else.
fn gradient(g: &Props, colors: Colors) -> Option<Prop> {
    let mut out = Props::new();
    for (k, v) in g {
        match k.as_str() {
            "gsLst" => {
                let Prop::Object(lst) = v else { return None };
                if lst.len() != 1 {
                    return None;
                }
                let Some(Prop::List(stops)) = lst.get("gs") else {
                    return None;
                };
                let mut list = Vec::new();
                for stop in stops {
                    let Prop::Object(s) = stop else { return None };
                    let pos = s.get("pos")?.clone();
                    let mut c = s.clone();
                    c.remove("pos");
                    let color = color(&Prop::Object(c), colors)?;
                    list.push(Prop::Object(BTreeMap::from([
                        ("position".to_string(), pos),
                        ("color".to_string(), color),
                    ])));
                }
                out.insert("stops".into(), Prop::List(list));
            }
            "lin" => {
                let Prop::Object(lin) = v else { return None };
                if lin.get("scaled") != Some(&Prop::Bool(false)) || lin.len() != 2 {
                    return None;
                }
                out.insert("angle".into(), lin.get("ang")?.clone());
            }
            "path" => {
                let Prop::Object(p) = v else { return None };
                if p.len() != 1 {
                    return None;
                }
                out.insert("path".into(), p.get("path")?.clone());
            }
            _ => return None,
        }
    }
    if !out.contains_key("stops") || (out.contains_key("angle") == out.contains_key("path")) {
        return None;
    }
    Some(Prop::Object(BTreeMap::from([(
        "gradient".to_string(),
        Prop::Object(out),
    )])))
}

/// What of a line (`spPr.ln`) the `line` convenience writes, and the rest, which stays as a
/// schema prop beside it. `None` when the convenience writes none of it.
pub(crate) fn line(ln: &Props, colors: Colors) -> Option<(Prop, Props)> {
    if ln.len() == 1 && ln.get("noFill") == Some(&Prop::Bool(true)) {
        return Some((Prop::String("none".into()), Props::new()));
    }
    let mut out = Props::new();
    let mut rest = Props::new();
    for (k, v) in ln {
        let folded = match k.as_str() {
            "w" => Some(("width", v.clone())),
            "solidFill" => color(v, colors).map(|c| ("color", c)),
            "prstDash" => match v {
                Prop::Object(d) if d.len() == 1 => d.get("val").map(|v| ("dash", v.clone())),
                _ => None,
            },
            "cap" => Some(("cap", v.clone())),
            "cmpd" => Some(("compound", v.clone())),
            _ => None,
        };
        match folded {
            Some((name, value)) => {
                out.insert(name.to_string(), value);
            }
            None => {
                rest.insert(k.clone(), v.clone());
            }
        }
    }
    (!out.is_empty()).then_some((Prop::Object(out), rest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_registry::node::object;

    const HEX: Colors = Colors { scheme: false };
    const SCHEME: Colors = Colors { scheme: true };

    #[test]
    fn a_color_folds_to_the_convenience_that_writes_it() {
        let srgb = object([("srgbClr", object([("val", "1F4E79".into())]))]);
        assert_eq!(color(&srgb, HEX), Some(Prop::String("#1F4E79".into())));
        let scheme = object([(
            "schemeClr",
            object([
                ("val", "accent1".into()),
                (
                    "choice",
                    Prop::List(vec![
                        object([("lumMod", object([("val", "75%".into())]))]),
                        object([("lumOff", object([("val", "25%".into())]))]),
                    ]),
                ),
            ]),
        )]);
        assert_eq!(
            color(&scheme, HEX),
            None,
            "a scheme color folds in R11a only"
        );
        assert_eq!(
            color(&scheme, SCHEME),
            Some(object([
                ("lumMod", "75%".into()),
                ("lumOff", "25%".into()),
                ("scheme", "accent1".into())
            ]))
        );
        // The convenience writes its transforms by name; another order stays as written.
        let reversed = object([(
            "schemeClr",
            object([
                ("val", "accent1".into()),
                (
                    "choice",
                    Prop::List(vec![
                        object([("lumOff", object([("val", "25%".into())]))]),
                        object([("lumMod", object([("val", "75%".into())]))]),
                    ]),
                ),
            ]),
        )]);
        assert_eq!(color(&reversed, SCHEME), None);
        // Lower-case hex is not what the convenience writes.
        let lower = object([("srgbClr", object([("val", "1f4e79".into())]))]);
        assert_eq!(color(&lower, HEX), None);
    }

    #[test]
    fn a_line_keeps_what_the_convenience_cannot_write_beside_it() {
        let ln = BTreeMap::from([
            ("w".to_string(), Prop::String("1pt".into())),
            ("round".to_string(), Prop::Bool(true)),
        ]);
        let (folded, rest) = line(&ln, HEX).expect("folds");
        assert_eq!(folded, object([("width", "1pt".into())]));
        assert_eq!(
            rest,
            BTreeMap::from([("round".to_string(), Prop::Bool(true))])
        );
    }
}
