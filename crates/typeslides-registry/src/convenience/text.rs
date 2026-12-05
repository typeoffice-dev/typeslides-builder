//! The bullet, run, paragraph and text style conveniences.

use super::*;

/// The scripts a run states a typeface for, in the order the schema lists them.
const FONT_SCRIPTS: [&str; 4] = ["latin", "ea", "cs", "sym"];

/// The bullet props of a paragraph's properties.
fn bullet(value: &Prop, into: &mut Props, conflicts: &mut Vec<Problem>) -> Result<(), Problem> {
    match value {
        Prop::String(v) if v == "none" => {
            put(into, &["buNone"], Prop::Bool(true), conflicts, "bullet")
        }
        Prop::String(ch) => put(
            into,
            &["buChar"],
            obj(vec![("char", s(ch))]),
            conflicts,
            "bullet",
        ),
        Prop::Object(b) => {
            if let Some(scheme) = b.get("autoNumber") {
                let mut num = vec![("type", scheme.clone())];
                if let Some(start) = b.get("startAt") {
                    num.push(("startAt", start.clone()));
                }
                put(into, &["buAutoNum"], obj(num), conflicts, "bullet");
            } else if let Some(ch) = b.get("char") {
                put(
                    into,
                    &["buChar"],
                    obj(vec![("char", ch.clone())]),
                    conflicts,
                    "bullet",
                );
            }
            if let Some(f) = b.get("font") {
                put(
                    into,
                    &["buFont"],
                    obj(vec![("typeface", f.clone())]),
                    conflicts,
                    "bullet",
                );
            }
            if let Some(c) = b.get("color") {
                put(into, &["buClr"], color(c)?, conflicts, "bullet");
            }
            if let Some(sz) = b.get("size") {
                put(
                    into,
                    &["buSzPct"],
                    obj(vec![("val", sz.clone())]),
                    conflicts,
                    "bullet",
                );
            }
        }
        _ => return Err(bad("a bullet is \"none\", a character or an object")),
    }
    Ok(())
}

/// Run props (`bold`, `size`, …) written into the character properties object `into`.
pub(super) fn run_props(
    key: &str,
    value: &Prop,
    into: &mut Props,
    conflicts: &mut Vec<Problem>,
) -> Result<bool, Problem> {
    match key {
        "bold" => put(into, &["b"], value.clone(), conflicts, key),
        "italic" => put(into, &["i"], value.clone(), conflicts, key),
        "underline" => {
            let v = match value {
                Prop::Bool(true) => s("sng"),
                Prop::Bool(false) => s("none"),
                other => other.clone(),
            };
            put(into, &["u"], v, conflicts, key)
        }
        "strike" => {
            let v = match value {
                Prop::Bool(true) => s("sngStrike"),
                Prop::Bool(false) => s("noStrike"),
                other => other.clone(),
            };
            put(into, &["strike"], v, conflicts, key)
        }
        "size" => put(into, &["sz"], value.clone(), conflicts, key),
        "color" => put(into, &["solidFill"], color(value)?, conflicts, key),
        "highlight" => put(into, &["highlight"], color(value)?, conflicts, key),
        "lang" => put(into, &["lang"], value.clone(), conflicts, key),
        "font" => match value {
            // One typeface for every script a run names one for.
            Prop::String(face) => {
                for script in FONT_SCRIPTS {
                    put(
                        into,
                        &[script],
                        obj(vec![("typeface", s(face))]),
                        conflicts,
                        key,
                    );
                }
            }
            Prop::Object(o) => {
                for (script, face) in o {
                    if !FONT_SCRIPTS.contains(&script.as_str()) {
                        return Err(Problem::new(
                            Code::EnumInvalid,
                            format!("a font names latin, ea, cs or sym, not {script}"),
                        )
                        .actual(script.as_str())
                        .expected(FONT_SCRIPTS));
                    }
                    put(
                        into,
                        &[script.as_str()],
                        obj(vec![("typeface", face.clone())]),
                        conflicts,
                        key,
                    );
                }
            }
            _ => return Err(bad("a font is a typeface or { latin, ea, cs, sym }")),
        },
        "href" => put(into, &["hlinkClick"], hyperlink(value)?, conflicts, key),
        // The letters' fill in any of its forms; `color` is its solid form.
        "fill" => {
            let (choice, fill) = fill(value)?;
            put(into, &[choice.as_str()], fill, conflicts, key);
        }
        "outline" => put(into, &["ln"], line(value)?, conflicts, key),
        "effects" => put(into, &["effectLst"], effects(value)?, conflicts, key),
        _ => return Ok(false),
    }
    Ok(true)
}

/// Paragraph props (`level`, `align`, …) written into the paragraph properties `into`.
pub(super) fn paragraph_props(
    key: &str,
    value: &Prop,
    into: &mut Props,
    conflicts: &mut Vec<Problem>,
) -> Result<bool, Problem> {
    match key {
        "level" => put(into, &["lvl"], value.clone(), conflicts, key),
        "align" => put(into, &["algn"], align(value)?, conflicts, key),
        "indent" => put(into, &["indent"], value.clone(), conflicts, key),
        "marginLeft" => put(into, &["marL"], value.clone(), conflicts, key),
        "lineSpacing" => put(into, &["lnSpc"], spacing(value)?, conflicts, key),
        "spaceBefore" => put(into, &["spcBef"], spacing(value)?, conflicts, key),
        "spaceAfter" => put(into, &["spcAft"], spacing(value)?, conflicts, key),
        "bullet" => bullet(value, into, conflicts)?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// `{ title, body, other }`, each `{ levels: [style, …] }` where a style takes paragraph
/// and run props, to `p:txStyles`.
pub(super) fn text_styles(value: &Prop) -> Result<Prop, Problem> {
    let Prop::Object(styles) = value else {
        return Err(bad("textStyles is { title, body, other }"));
    };
    let mut out = Props::new();
    for (name, style) in styles {
        let target = match name.as_str() {
            "title" => "titleStyle",
            "body" => "bodyStyle",
            "other" => "otherStyle",
            other => return Err(bad(format!("textStyles has no {other}"))),
        };
        let Some(Prop::List(levels)) = (match style {
            Prop::Object(o) => o.get("levels"),
            _ => None,
        }) else {
            return Err(bad(format!("textStyles.{name} is {{ levels: [...] }}")));
        };
        let mut list = Props::new();
        for (i, level) in levels.iter().enumerate() {
            let Prop::Object(level) = level else {
                return Err(bad("a level style is an object"));
            };
            let mut ppr = Props::new();
            let mut rpr = Props::new();
            let mut conflicts = Vec::new();
            for (k, v) in level {
                let done = paragraph_props(k, v, &mut ppr, &mut conflicts)?
                    || run_props(k, v, &mut rpr, &mut conflicts)?;
                if !done {
                    // A typeface of the theme written alone: `latin: "+mj-lt"`.
                    if FONT_SCRIPTS.contains(&k.as_str()) {
                        put(
                            &mut rpr,
                            &[k.as_str()],
                            obj(vec![("typeface", v.clone())]),
                            &mut conflicts,
                            k,
                        );
                    } else {
                        return Err(bad(format!("a level style has no {k}")));
                    }
                }
            }
            if let Some(c) = conflicts.into_iter().next() {
                return Err(c);
            }
            if !rpr.is_empty() {
                ppr.insert("defRPr".into(), Prop::Object(rpr));
            }
            list.insert(format!("lvl{}pPr", i + 1), Prop::Object(ppr));
        }
        out.insert(target.to_string(), Prop::Object(list));
    }
    Ok(Prop::Object(out))
}

/// `prefix` then `rest`, as one path.
pub(super) fn joined<'a>(prefix: &[&'a str], rest: &[&'a str]) -> Vec<&'a str> {
    prefix.iter().chain(rest).copied().collect()
}
