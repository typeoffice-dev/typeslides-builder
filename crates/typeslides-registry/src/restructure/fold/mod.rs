//! R2 and R11a: an element's schema props written through the conveniences that write them
//! exactly (`docs/design/import-restructuring.md`, R2, R11). What a convenience cannot write
//! stays beside it as the schema prop it was, so the fold is a candidate the proof decides
//! on, never a guess: a convenience that wrote something else is refused by P1.

mod paint;
mod sketch;
mod text;

use std::collections::BTreeMap;
use std::slice::from_ref;

pub(crate) use paint::{Colors, FILL_VARIANTS, color, fill, line};
use sketch::fold_sketch;
pub(crate) use text::paragraphs;
use text::refold;

use crate::Registry;
use crate::convenience::{folded_corrections, folded_link, holds_image_properties};
use crate::meta::PropSource;
use typecore_registry::node::{Child, Node, Prop};

type Props = BTreeMap<String, Prop>;

/// Where an element states its non-visual properties, and whether it takes shape
/// properties (`spPr`), by component.
pub(super) fn shape_parts(component: &str) -> Option<(&'static str, Option<&'static str>)> {
    Some(match component {
        "Shape" => ("nvSpPr", Some("spPr")),
        "Picture" => ("nvPicPr", Some("spPr")),
        "Connector" => ("nvCxnSpPr", Some("spPr")),
        "GraphicFrame" => ("nvGraphicFramePr", None),
        "Group" => ("nvGrpSpPr", Some("grpSpPr")),
        _ => return None,
    })
}

/// Takes the value at `path` out of `props`, dropping every object the removal leaves
/// empty: a convenience writes the path it names, parents included.
fn take(props: &mut Props, path: &[&str]) -> Option<Prop> {
    let (first, rest) = path.split_first()?;
    if rest.is_empty() {
        return props.remove(*first);
    }
    let Some(Prop::Object(inner)) = props.get_mut(*first) else {
        return None;
    };
    let out = take(inner, rest);
    if out.is_some() && inner.is_empty() {
        props.remove(*first);
    }
    out
}

fn get<'p>(props: &'p Props, path: &[&str]) -> Option<&'p Prop> {
    let (first, rest) = path.split_first()?;
    let here = props.get(*first)?;
    if rest.is_empty() {
        return Some(here);
    }
    match here {
        Prop::Object(o) => get(o, rest),
        _ => None,
    }
}

/// Whether the picture the blip of the schema props `blip` embeds is the one it draws, so that
/// `src` can name it: it links no file, holds no drawing of its own beside it (`svgBlip`), and no
/// image properties, whose layer is the picture it was made from.
fn own_picture(blip: &Props) -> bool {
    let exts = match get(blip, &["extLst", "ext"]) {
        Some(Prop::List(exts)) => &exts[..],
        Some(one) => from_ref(one),
        None => &[],
    };
    let drawn_from_another = |ext: &Prop| {
        holds_image_properties(ext) || matches!(ext, Prop::Object(e) if e.contains_key("svgBlip"))
    };
    matches!(blip.get("rEmbed"), Some(Prop::String(_)))
        && !blip.contains_key("rLink")
        && !exts.iter().any(drawn_from_another)
}

/// Puts a value back at `path`, making the objects on the way.
fn put(props: &mut Props, path: &[&str], value: Prop) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        props.insert((*first).to_string(), value);
        return;
    }
    let entry = props
        .entry((*first).to_string())
        .or_insert_with(|| Prop::Object(Props::new()));
    if let Prop::Object(inner) = entry {
        put(inner, rest, value);
    }
}

/// Moves the value at `path` to the convenience `name` through `f`, when `f` gives one.
fn fold(
    props: &mut Props,
    out: &mut Props,
    path: &[&str],
    name: &str,
    f: impl FnOnce(&Prop) -> Option<Prop>,
) -> bool {
    // A convenience the element states already (an earlier fold) is not stated twice.
    if out.contains_key(name) || props.contains_key(name) {
        return false;
    }
    let Some(value) = get(props, path).and_then(f) else {
        return false;
    };
    take(props, path);
    out.insert(name.to_string(), value);
    true
}

/// `spPr.xfrm` as a frame: `{ off, ext }` and the rotation and flips, nothing else.
fn frame(xfrm: &Prop) -> Option<Prop> {
    let Prop::Object(x) = xfrm else { return None };
    let mut out = Props::new();
    for (k, v) in x {
        match k.as_str() {
            "off" | "ext" => {
                let Prop::Object(pair) = v else { return None };
                let names = if k == "off" {
                    [("x", "x"), ("y", "y")]
                } else {
                    [("cx", "width"), ("cy", "height")]
                };
                if pair.len() != 2 {
                    return None;
                }
                for (from, to) in names {
                    out.insert(to.to_string(), pair.get(from)?.clone());
                }
            }
            "rot" => {
                out.insert("rotation".into(), v.clone());
            }
            "flipH" | "flipV" => {
                out.insert(k.clone(), v.clone());
            }
            _ => return None,
        }
    }
    (out.len() >= 4).then_some(Prop::Object(out))
}

/// `prstGeom` as a geometry: the preset's name when its adjust list is empty, or
/// `{ preset, adjust }` when it states every adjust value of the preset in the standard's
/// order.
fn geometry(prst: &Prop) -> Option<Prop> {
    let Prop::Object(g) = prst else { return None };
    if g.keys().any(|k| k != "prst" && k != "avLst") {
        return None;
    }
    let preset = g.get("prst")?;
    match g.get("avLst") {
        Some(Prop::Bool(true)) => Some(preset.clone()),
        Some(Prop::Object(av)) => {
            let Prop::String(name) = preset else {
                return None;
            };
            let Some(Prop::List(gd)) = av.get("gd") else {
                return None;
            };
            if av.len() != 1 {
                return None;
            }
            let def = typecore_model::geometry::preset(name)?;
            let takes: Vec<&str> = def.adjusts().map(|(n, _)| n).collect();
            if takes.len() != gd.len() {
                return None;
            }
            let mut adjust = Props::new();
            for (want, item) in takes.iter().zip(gd) {
                let Prop::Object(o) = item else { return None };
                if o.len() != 2 || o.get("name") != Some(&Prop::String((*want).to_string())) {
                    return None;
                }
                let Some(Prop::String(fmla)) = o.get("fmla") else {
                    return None;
                };
                let value = match fmla.strip_prefix("val ") {
                    Some(n) if n.parse::<i64>().is_ok_and(|v| format!("val {v}") == *fmla) => {
                        Prop::Number(n.parse::<i64>().ok()? as f64)
                    }
                    _ => Prop::String(fmla.clone()),
                };
                adjust.insert((*want).to_string(), value);
            }
            Some(Prop::Object(BTreeMap::from([
                ("preset".to_string(), preset.clone()),
                ("adjust".to_string(), Prop::Object(adjust)),
            ])))
        }
        _ => None,
    }
}

/// `stCxn` as a connection end: `{ id, idx }` as `{ shape, site }`.
fn connection(v: &Prop) -> Option<Prop> {
    let Prop::Object(o) = v else { return None };
    if o.len() != 2 {
        return None;
    }
    Some(Prop::Object(BTreeMap::from([
        ("shape".to_string(), o.get("id")?.clone()),
        ("site".to_string(), o.get("idx")?.clone()),
    ])))
}

/// A fill a shape's properties state, as the `fill` convenience.
fn fold_fill(props: &mut Props, out: &mut Props, at: &[&str], colors: Colors) {
    for variant in FILL_VARIANTS {
        let mut path = at.to_vec();
        path.push(variant);
        if fold(props, out, &path, "fill", |v| fill(variant, v, colors)) {
            return;
        }
    }
}

impl Registry {
    /// R2 (and R11a when `colors.scheme`): `node` with what of its schema props the
    /// conveniences write exactly moved to them, and a text body's paragraphs as `P`
    /// children. `None` when nothing moves. The element's shape-tree children are left as
    /// they are: each is an element of its own.
    pub(crate) fn fold_conveniences(&self, node: &Node, colors: Colors) -> Option<Node> {
        let mut props = node.props.clone();
        let mut out = Props::new();
        let mut children: Option<Vec<Child>> = None;
        match node.component.as_str() {
            "Slide" | "Layout" => {
                fold(&mut props, &mut out, &["cSld", "name"], "name", |v| {
                    matches!(v, Prop::String(_)).then(|| v.clone())
                });
                fold_background(&mut props, &mut out, colors);
                if node.component == "Slide" {
                    fold(&mut props, &mut out, &["show"], "hidden", |v| match v {
                        Prop::Bool(false) => Some(Prop::Bool(true)),
                        _ => None,
                    });
                }
            }
            "Master" => fold_background(&mut props, &mut out, colors),
            component => {
                if let Some((nv, sp)) = shape_parts(component) {
                    self.fold_shape(component, nv, sp, &mut props, &mut out, colors);
                }
                if component == "Shape" {
                    children = self.fold_text_body(&mut props, &mut out, colors, true);
                }
            }
        }
        // A table cell's paragraphs are children too; its other text body props stay.
        if node.component == "TableCell" {
            children = self.fold_text_body(&mut props, &mut out, colors, false);
        }
        // The paragraphs an earlier fold made children keep what of their residue no
        // convenience wrote then; scheme colors fold now (R11a).
        let mut kept = node.children.clone();
        let refolded = if colors.scheme && children.is_none() {
            refold(&mut kept, colors)
        } else {
            0
        };
        if out.is_empty() && children.is_none() && refolded == 0 {
            return None;
        }
        props.extend(out);
        let mut folded = node.clone();
        folded.props = props;
        folded.children = kept;
        if let Some(mut paragraphs) = children {
            paragraphs.extend(folded.children);
            folded.children = paragraphs.into();
        }
        Some(folded)
    }

    fn fold_shape(
        &self,
        component: &str,
        nv: &str,
        sp: Option<&str>,
        props: &mut Props,
        out: &mut Props,
        colors: Colors,
    ) {
        fold(props, out, &[nv, "cNvPr", "name"], "name", |v| match v {
            Prop::String(s) if !s.is_empty() => Some(v.clone()),
            _ => None,
        });
        if component != "Group" {
            fold(
                props,
                out,
                &[nv, "cNvPr", "hlinkClick"],
                "hyperlink",
                folded_link,
            );
            fold(
                props,
                out,
                &[nv, "cNvPr", "hlinkHover"],
                "hoverHyperlink",
                folded_link,
            );
        }
        if component == "Shape" {
            fold(props, out, &[nv, "cNvSpPr", "txBox"], "textBox", |v| {
                matches!(v, Prop::Bool(true)).then(|| v.clone())
            });
        }
        if component != "Group" && component != "Connector" {
            fold(props, out, &[nv, "nvPr", "ph"], "placeholder", |v| {
                Some(v.clone())
            });
        }
        fold(
            props,
            out,
            &[nv, "nvPr", "custDataLst", "tags", "rId"],
            "tags",
            |v| Some(v.clone()),
        );
        if component == "Connector" {
            fold(props, out, &[nv, "cNvCxnSpPr", "stCxn"], "from", connection);
            fold(props, out, &[nv, "cNvCxnSpPr", "endCxn"], "to", connection);
        }
        match (component, sp) {
            ("GraphicFrame", _) => {
                fold(props, out, &["xfrm"], "frame", frame);
            }
            ("Group", Some(sp)) => {
                // A group's frame writes the child frame the same.
                fold(props, out, &[sp, "xfrm"], "frame", |x| {
                    let Prop::Object(o) = x else { return None };
                    if o.get("chOff") != o.get("off") || o.get("chExt") != o.get("ext") {
                        return None;
                    }
                    let mut plain = o.clone();
                    plain.remove("chOff");
                    plain.remove("chExt");
                    frame(&Prop::Object(plain))
                });
                fold_fill(props, out, &[sp], colors);
            }
            (_, Some(sp)) => {
                // Read before the frame folds: the sketched path is checked at the size the
                // shape states.
                let sketch = if matches!(component, "Shape" | "Picture") {
                    let placeholder = out.contains_key("placeholder")
                        || get(props, &[nv, "nvPr", "ph"]).is_some();
                    self.foldable_sketch(props, sp, placeholder)
                } else {
                    None
                };
                fold(props, out, &[sp, "xfrm"], "frame", frame);
                fold(props, out, &[sp, "prstGeom"], "geometry", geometry);
                if component == "Shape" {
                    fold_fill(props, out, &[sp], colors);
                }
                if let Some(sketch) = sketch {
                    fold_sketch(props, out, sp, sketch, colors);
                }
                if !props.contains_key("line")
                    && !out.contains_key("line")
                    && let Some(Prop::Object(ln)) = get(props, &[sp, "ln"]).cloned()
                    && let Some((value, rest)) = line(&ln, colors)
                {
                    take(props, &[sp, "ln"]);
                    if !rest.is_empty() {
                        put(props, &[sp, "ln"], Prop::Object(rest));
                    }
                    out.insert("line".into(), value);
                }
                if component != "Connector" {
                    fold(props, out, &[sp, "effectLst"], "effects", |v| match v {
                        Prop::Bool(true) => Some(Prop::String("none".into())),
                        Prop::Object(_) => Some(v.clone()),
                        _ => None,
                    });
                }
                if component == "Picture" {
                    self.fold_picture(props, out);
                }
            }
            _ => {}
        }
        // An object a fold emptied is dropped with it; an element the schema requires is
        // written empty either way.
        for key in [nv, "spPr", "grpSpPr"] {
            if matches!(props.get(key), Some(Prop::Object(o)) if o.is_empty()) {
                props.remove(key);
            }
        }
    }

    /// A picture's stretched blip fill as `src`, its source rectangle as `crop`, and a
    /// corrected picture as PowerPoint 16.114 writes one as `src` (the layer) and
    /// `corrections` (the values, and the blip as `picture`, so the picture written is the one
    /// PowerPoint computed). What else the blip states (its transparency, its recolouring, its
    /// extensions) stays in its schema props; a blip drawn from another file than the one it
    /// embeds ([`own_picture`]) stays whole.
    fn fold_picture(&self, props: &mut Props, out: &mut Props) {
        if props.contains_key("src") || props.contains_key("corrections") {
            return;
        }
        let Some(Prop::Object(blip_fill)) = props.get("blipFill").cloned() else {
            return;
        };
        let stretched = blip_fill.get("stretch")
            == Some(&Prop::Object(BTreeMap::from([(
                "fillRect".to_string(),
                Prop::Bool(true),
            )])));
        let Some(Prop::Object(blip)) = blip_fill.get("blip").filter(|_| stretched) else {
            return;
        };
        let (src, blip) = match folded_corrections(blip) {
            Some(corrected) => {
                out.insert("corrections".into(), corrected.corrections);
                (corrected.src, corrected.rest)
            }
            None if own_picture(blip) => {
                let mut rest = blip.clone();
                let Some(src) = rest.remove("rEmbed") else {
                    return;
                };
                (src, rest)
            }
            None => return,
        };
        let mut rest = blip_fill.clone();
        match blip.is_empty() {
            true => rest.remove("blip"),
            false => rest.insert("blip".into(), Prop::Object(blip)),
        };
        rest.remove("stretch");
        if let Some(Prop::Object(rect)) = rest.get("srcRect").cloned() {
            let names = [("l", "left"), ("t", "top"), ("r", "right"), ("b", "bottom")];
            if rect.keys().all(|k| names.iter().any(|(n, _)| n == k)) {
                let crop: Props = names
                    .iter()
                    .filter_map(|(from, to)| rect.get(*from).map(|v| (to.to_string(), v.clone())))
                    .collect();
                rest.remove("srcRect");
                out.insert("crop".into(), Prop::Object(crop));
            }
        }
        props.remove("blipFill");
        if !rest.is_empty() {
            props.insert("blipFill".into(), Prop::Object(rest));
        }
        out.insert("src".into(), src);
    }

    /// A text body's paragraphs as children: a shape's `body` and `listStyle` take its
    /// other props, a table cell keeps them in `txBody`. The registry gives the text body it
    /// gathers paragraph children into an empty list style, so a body without one keeps
    /// its paragraphs as props.
    fn fold_text_body(
        &self,
        props: &mut Props,
        out: &mut Props,
        colors: Colors,
        shape: bool,
    ) -> Option<Vec<Child>> {
        let Some(Prop::Object(body)) = props.get("txBody") else {
            return None;
        };
        let list_style = body.get("lstStyle")?;
        let p = body.get("p")?;
        let children = paragraphs(p, colors)?;
        let mut rest = body.clone();
        rest.remove("p");
        if *list_style == Prop::Bool(true) {
            rest.remove("lstStyle");
        }
        if shape {
            for (from, to) in [("bodyPr", "body"), ("lstStyle", "listStyle")] {
                if let Some(v) = rest.remove(from) {
                    out.insert(to.to_string(), v);
                }
            }
        }
        props.remove("txBody");
        if !rest.is_empty() {
            props.insert("txBody".into(), Prop::Object(rest));
        }
        Some(children)
    }
}

impl Registry {
    /// A library call's `shape` residue with what of it the call's own declared props write
    /// moved to them: its name, frame, geometry, fill and line, as R2 folds a shape's
    /// (`docs/design/import-restructuring.md`, R5, 「잔여」). `None` when nothing moves.
    pub(crate) fn fold_call_residue(&self, call: &Node, colors: Colors) -> Option<Node> {
        let Some(Prop::Object(residue)) = call.props.get("shape") else {
            return None;
        };
        let declared: Vec<&str> = match self.meta(&call.component)?.props {
            PropSource::Declared(p) | PropSource::DeclaredOver { declared: p, .. } => {
                p.iter().map(|m| m.name).collect()
            }
            PropSource::Schema(_) => return None,
        };
        let takes = |name: &str| declared.contains(&name) && !call.props.contains_key(name);
        let mut rest = residue.clone();
        let mut moved = Props::new();
        if takes("name") {
            fold(
                &mut rest,
                &mut moved,
                &["nvSpPr", "cNvPr", "name"],
                "name",
                |v| matches!(v, Prop::String(_)).then(|| v.clone()),
            );
        }
        if takes("frame") {
            fold(&mut rest, &mut moved, &["spPr", "xfrm"], "frame", frame);
        }
        if takes("geometry") {
            fold(
                &mut rest,
                &mut moved,
                &["spPr", "prstGeom"],
                "geometry",
                geometry,
            );
        }
        if takes("fill") {
            fold_fill(&mut rest, &mut moved, &["spPr"], colors);
        }
        if takes("line")
            && let Some(Prop::Object(ln)) = get(&rest, &["spPr", "ln"]).cloned()
            && let Some((value, left)) = line(&ln, colors)
        {
            take(&mut rest, &["spPr", "ln"]);
            if !left.is_empty() {
                put(&mut rest, &["spPr", "ln"], Prop::Object(left));
            }
            moved.insert("line".into(), value);
        }
        if moved.is_empty() {
            return None;
        }
        let mut out = call.clone();
        out.props.extend(moved);
        if matches!(rest.get("spPr"), Some(Prop::Object(o)) if o.is_empty()) {
            rest.remove("spPr");
        }
        if rest.is_empty() {
            out.props.remove("shape");
        } else {
            out.props.insert("shape".into(), Prop::Object(rest));
        }
        Some(out)
    }
}

/// A part's background (`cSld.bg.bgPr` with a fill and an empty effect list) as the
/// `background` convenience.
fn fold_background(props: &mut Props, out: &mut Props, colors: Colors) {
    if props.contains_key("background") {
        return;
    }
    let Some(Prop::Object(bg_pr)) = get(props, &["cSld", "bg", "bgPr"]).cloned() else {
        return;
    };
    if bg_pr.len() != 2 || bg_pr.get("effectLst") != Some(&Prop::Bool(true)) {
        return;
    }
    if get(props, &["cSld", "bg"]).is_some_and(|bg| !matches!(bg, Prop::Object(o) if o.len() == 1))
    {
        return;
    }
    for variant in FILL_VARIANTS {
        if let Some(v) = bg_pr.get(*variant)
            && let Some(f) = fill(variant, v, colors)
        {
            take(props, &["cSld", "bg"]);
            out.insert("background".into(), f);
            return;
        }
    }
}
