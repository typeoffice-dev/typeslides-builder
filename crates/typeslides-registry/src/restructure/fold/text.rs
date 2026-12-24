//! A text body's paragraphs as `P` children, and the paragraph and run conveniences run
//! backwards (R2: `txBody.p` → `P` and `R` children, `pPr` and `rPr` → `level`, `bold`, …).

use std::collections::BTreeMap;

use super::paint::{Colors, color};
use crate::convenience::folded_link;
use typecore_registry::node::{Child, Node, Prop};

type Props = BTreeMap<String, Prop>;

/// The scripts a run states a typeface for, as the `font` convenience names them.
const FONT_SCRIPTS: [&str; 4] = ["latin", "ea", "cs", "sym"];

/// The paragraphs of a text body (`txBody.p`) as `P` nodes, or `None` when one of them has a
/// form the conveniences cannot write.
pub(crate) fn paragraphs(p: &Prop, colors: Colors) -> Option<Vec<Child>> {
    let Prop::List(items) = p else { return None };
    items
        .iter()
        .map(|item| match item {
            Prop::Object(o) => paragraph(o, colors).map(Child::from),
            // An element that states nothing is written `true`.
            Prop::Bool(true) => paragraph(&Props::new(), colors).map(Child::from),
            _ => None,
        })
        .collect()
}

/// One paragraph's props as a `P` node: its runs, fields and breaks as children in order,
/// its paragraph properties through the conveniences that write them, the rest as props.
fn paragraph(o: &Props, colors: Colors) -> Option<Node> {
    let mut node = Node::new("P");
    // A paragraph's content is one many-choice field: a list of one kind, or `choice` for a
    // mix. Two kinds as separate lists have no order of their own to keep.
    let lists: Vec<&str> = ["r", "fld", "br", "choice"]
        .into_iter()
        .filter(|k| o.contains_key(*k))
        .collect();
    if lists.len() > 1 {
        return None;
    }
    for (k, v) in o {
        match k.as_str() {
            "pPr" => match v {
                Prop::Object(ppr) => {
                    let (props, rest) = paragraph_props(ppr, colors);
                    node.props.extend(props);
                    if !rest.is_empty() {
                        node.props.insert("pPr".into(), Prop::Object(rest));
                    }
                }
                other => {
                    node.props.insert("pPr".into(), other.clone());
                }
            },
            "r" | "fld" | "br" => {
                let Prop::List(items) = v else { return None };
                for item in items {
                    node.children.push(content(k, item, colors)?);
                }
            }
            "choice" => {
                let Prop::List(items) = v else { return None };
                for item in items {
                    let Prop::Object(one) = item else { return None };
                    let [(kind, value)] = one.iter().collect::<Vec<_>>()[..] else {
                        return None;
                    };
                    node.children.push(content(kind, value, colors)?);
                }
            }
            _ => {
                node.props.insert(k.clone(), v.clone());
            }
        }
    }
    Some(node)
}

/// A run, a field or a break as its node. A run with nothing but its text is the text
/// itself: a paragraph wraps its text children in runs.
fn content(kind: &str, value: &Prop, colors: Colors) -> Option<Child> {
    let component = match kind {
        "r" => "R",
        "fld" => "Field",
        "br" => "Br",
        _ => return None,
    };
    let stated = Props::new();
    let o = match value {
        Prop::Object(o) => o,
        // A break that states nothing is written `true`.
        Prop::Bool(true) if component == "Br" => &stated,
        _ => return None,
    };
    let mut node = Node::new(component);
    for (k, v) in o {
        match (k.as_str(), v) {
            // An empty text stays a text child: the run still writes its `a:t`.
            ("t", Prop::String(t)) if component != "Br" => {
                node.children.push(Child::Text(t.clone()));
            }
            ("rPr", Prop::Object(rpr)) if component != "Br" => {
                let (props, rest) = run_props(rpr, component == "R", colors);
                node.props.extend(props);
                if !rest.is_empty() {
                    node.props.insert("rPr".into(), Prop::Object(rest));
                }
            }
            _ => {
                node.props.insert(k.clone(), v.clone());
            }
        }
    }
    if component == "R"
        && node.props.is_empty()
        && let [Child::Text(t)] = node.children.as_slice()
    {
        return Some(Child::Text(t.clone()));
    }
    Some(Child::from(node))
}

/// The paragraph conveniences that write what of `ppr` they can, and the rest.
pub(crate) fn paragraph_props(ppr: &Props, colors: Colors) -> (Props, Props) {
    let mut out = Props::new();
    let mut rest = ppr.clone();
    let mut take = |from: &str, to: &str, f: &dyn Fn(&Prop) -> Option<Prop>, rest: &mut Props| {
        if let Some(v) = rest.get(from).and_then(f) {
            rest.remove(from);
            out.insert(to.to_string(), v);
        }
    };
    let same = |v: &Prop| Some(v.clone());
    take("lvl", "level", &same, &mut rest);
    take("algn", "align", &align, &mut rest);
    take("indent", "indent", &same, &mut rest);
    take("marL", "marginLeft", &same, &mut rest);
    take("lnSpc", "lineSpacing", &spacing, &mut rest);
    take("spcBef", "spaceBefore", &spacing, &mut rest);
    take("spcAft", "spaceAfter", &spacing, &mut rest);
    if let Some((bullet, taken)) = bullet(&rest, colors) {
        for k in taken {
            rest.remove(k);
        }
        out.insert("bullet".into(), bullet);
    }
    (out, rest)
}

/// `algn` as the word `align` takes.
fn align(v: &Prop) -> Option<Prop> {
    let Prop::String(s) = v else { return None };
    Some(Prop::String(
        match s.as_str() {
            "l" => "left",
            "ctr" => "center",
            "r" => "right",
            "just" => "justify",
            "dist" => "distributed",
            // A word the convenience passes through unchanged is no word it maps.
            "left" | "center" | "right" | "justify" | "distributed" => return None,
            other => other,
        }
        .to_string(),
    ))
}

/// `{ spcPct: { val: "120%" } }` as `"120%"`, `{ spcPts: { val: "6pt" } }` as `"6pt"`: the
/// unit strings R3 wrote.
fn spacing(v: &Prop) -> Option<Prop> {
    let Prop::Object(o) = v else { return None };
    let [(kind, Prop::Object(inner))] = o.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    if inner.len() != 1 {
        return None;
    }
    let Some(Prop::String(val)) = inner.get("val") else {
        return None;
    };
    match kind.as_str() {
        "spcPct" if val.ends_with('%') => Some(Prop::String(val.clone())),
        "spcPts" if val.ends_with("pt") => Some(Prop::String(val.clone())),
        _ => None,
    }
}

/// The `bullet` convenience value that writes a paragraph's bullet, and the keys of `ppr` it
/// writes.
fn bullet(ppr: &Props, colors: Colors) -> Option<(Prop, Vec<&'static str>)> {
    if ppr.get("buNone") == Some(&Prop::Bool(true)) {
        return Some((Prop::String("none".into()), vec!["buNone"]));
    }
    let mut out = Props::new();
    let mut taken = Vec::new();
    match (ppr.get("buChar"), ppr.get("buAutoNum")) {
        (Some(Prop::Object(c)), None) if c.len() == 1 => {
            out.insert("char".into(), c.get("char")?.clone());
            taken.push("buChar");
        }
        (None, Some(Prop::Object(n))) => {
            if n.keys().any(|k| k != "type" && k != "startAt") {
                return None;
            }
            out.insert("autoNumber".into(), n.get("type")?.clone());
            if let Some(s) = n.get("startAt") {
                out.insert("startAt".into(), s.clone());
            }
            taken.push("buAutoNum");
        }
        _ => return None,
    }
    if let Some(Prop::Object(f)) = ppr.get("buFont")
        && f.len() == 1
        && let Some(face) = f.get("typeface")
    {
        out.insert("font".into(), face.clone());
        taken.push("buFont");
    }
    if let Some(c) = ppr.get("buClr").and_then(|c| color(c, colors)) {
        out.insert("color".into(), c);
        taken.push("buClr");
    }
    if let Some(Prop::Object(s)) = ppr.get("buSzPct")
        && s.len() == 1
        && let Some(v) = s.get("val")
    {
        out.insert("size".into(), v.clone());
        taken.push("buSzPct");
    }
    if out.len() == 1
        && let Some(ch) = out.get("char")
    {
        return Some((ch.clone(), taken));
    }
    Some((Prop::Object(out), taken))
}

/// The run conveniences that write what of `rpr` they can, and the rest. `run` says whether
/// the element is a run, which takes `lang`, `underline`, `strike`, `highlight` and `href`
/// besides the field's `bold`, `italic`, `size`, `color` and `font`.
pub(crate) fn run_props(rpr: &Props, run: bool, colors: Colors) -> (Props, Props) {
    let mut out = Props::new();
    let mut rest = rpr.clone();
    let mut take = |from: &str, to: &str, value: Option<Prop>, rest: &mut Props| {
        if let Some(v) = value {
            rest.remove(from);
            out.insert(to.to_string(), v);
        }
    };
    let get = |k: &str| rpr.get(k).cloned();
    take("b", "bold", get("b").filter(is_bool), &mut rest);
    take("i", "italic", get("i").filter(is_bool), &mut rest);
    take("sz", "size", get("sz"), &mut rest);
    take(
        "solidFill",
        "color",
        rpr.get("solidFill").and_then(|c| color(c, colors)),
        &mut rest,
    );
    if run {
        take(
            "u",
            "underline",
            get("u").map(|u| match u {
                Prop::String(s) if s == "sng" => Prop::Bool(true),
                Prop::String(s) if s == "none" => Prop::Bool(false),
                other => other,
            }),
            &mut rest,
        );
        take(
            "strike",
            "strike",
            get("strike").map(|u| match u {
                Prop::String(s) if s == "sngStrike" => Prop::Bool(true),
                Prop::String(s) if s == "noStrike" => Prop::Bool(false),
                other => other,
            }),
            &mut rest,
        );
        take("lang", "lang", get("lang"), &mut rest);
        take(
            "highlight",
            "highlight",
            rpr.get("highlight").and_then(|c| color(c, colors)),
            &mut rest,
        );
        take(
            "hlinkClick",
            "href",
            rpr.get("hlinkClick").and_then(folded_link),
            &mut rest,
        );
    }
    // A typeface stated alone for a script folds into `font`: one string when all four
    // scripts state the same one, else an object of the scripts that state one.
    let faces: Vec<(&str, Prop)> = FONT_SCRIPTS
        .iter()
        .filter_map(|s| match rpr.get(*s) {
            Some(Prop::Object(f)) if f.len() == 1 => f.get("typeface").map(|t| (*s, t.clone())),
            _ => None,
        })
        .collect();
    if !faces.is_empty() {
        for (s, _) in &faces {
            rest.remove(*s);
        }
        let one = faces.len() == FONT_SCRIPTS.len() && faces.iter().all(|(_, f)| *f == faces[0].1);
        let font = if one {
            faces[0].1.clone()
        } else {
            Prop::Object(faces.into_iter().map(|(s, f)| (s.to_string(), f)).collect())
        };
        out.insert("font".into(), font);
    }
    (out, rest)
}

fn is_bool(v: &Prop) -> bool {
    matches!(v, Prop::Bool(_))
}

/// The `P`, `R` and `Field` children of an element with what their schema residue (`pPr`,
/// `rPr`) the conveniences now write moved to them: R11a after R2, which left scheme colors
/// behind. Returns how many residues moved.
pub(crate) fn refold(children: &mut [Child], colors: Colors) -> usize {
    let mut n = 0;
    for child in children {
        let Child::Node(node) = child else { continue };
        let (residue, run) = match node.component.as_str() {
            "P" => ("pPr", false),
            "R" => ("rPr", true),
            "Field" => ("rPr", false),
            _ => continue,
        };
        if let Some(Prop::Object(rest)) = node.props.get(residue).cloned() {
            let (moved, left) = if residue == "pPr" {
                paragraph_props(&rest, colors)
            } else {
                run_props(&rest, run, colors)
            };
            if !moved.is_empty() && moved.keys().all(|k| !node.props.contains_key(k)) {
                node.props.remove(residue);
                if !left.is_empty() {
                    node.props.insert(residue.into(), Prop::Object(left));
                }
                node.props.extend(moved);
                n += 1;
            }
        }
        n += refold(&mut node.children, colors);
    }
    n
}
