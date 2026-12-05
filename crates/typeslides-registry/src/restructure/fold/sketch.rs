//! R2 for a sketched shape or picture: an element PowerPoint saved after a sketch style was
//! picked holds the sketched path its stored geometry makes at its size, which `geometry` and
//! `line.sketch` write again (`docs/design/import-restructuring.md`, R2). A placeholder's sketch
//! stores no geometry: its path is made from the geometry it inherits, which the import checks
//! against the slide's layout and master and then states as the custom geometry awaiting its
//! path; such a placeholder folds to `line.sketch` alone.

use super::{Colors, Props, geometry, get, line, put, take};
use crate::Registry;
use crate::convenience::{awaiting_sketched_path, awaits_sketched_path, folded_sketch};

/// Whether `geometry` (a `custGeom` value) states no path: the custom geometry a sketched shape
/// awaits its path in, as it stands once R1 has left out the empty path list it writes anyway.
fn states_no_path(geometry: &Prop) -> bool {
    match geometry {
        Prop::Bool(true) => true,
        Prop::Object(o) => o.is_empty() || awaits_sketched_path(geometry),
        _ => false,
    }
}
use typecore_registry::node::{Node, Prop};

impl Registry {
    /// Gives the element `node`, a shape or a picture of schema props whose line states a
    /// sketch, the custom geometry that awaits its sketched path in place of the path it states:
    /// what an import does once it has checked, against the part's layout and master, that the
    /// path is the one the build writes. `false`, and nothing changed, when it states no custom
    /// geometry of its own.
    pub fn await_sketched_path(&self, node: &mut Node) -> bool {
        let sp = match node.component.as_str() {
            "Shape" | "Picture" => "spPr",
            _ => return false,
        };
        let Some(Prop::Object(sp_pr)) = node.props.get_mut(sp) else {
            return false;
        };
        if !matches!(
            sp_pr.get("custGeom"),
            Some(Prop::Object(_) | Prop::Bool(true))
        ) {
            return false;
        }
        sp_pr.insert("custGeom".into(), awaiting_sketched_path());
        true
    }

    /// A shape's or picture's sketch as the conveniences that write it again, when its own
    /// geometry is the sketched path the sketch's stored geometry makes at the size it states:
    /// the stored geometry as `geometry`, the sketch as `line.sketch`, and where the sketch
    /// extension stands in the line's extension list. An element PowerPoint saved after a
    /// sketch style was picked holds this; any other sketched element (a path PowerPoint drew
    /// another way, a stored geometry no convenience writes) keeps its schema props. A
    /// `placeholder` whose sketch stores no geometry folds when its custom geometry awaits the
    /// path the build writes from the geometry it inherits.
    pub(super) fn foldable_sketch(
        &self,
        props: &Props,
        sp: &str,
        placeholder: bool,
    ) -> Option<FoldableSketch> {
        if props.contains_key("geometry") || props.contains_key("line") {
            return None;
        }
        let Some(Prop::Object(sp_pr)) = props.get(sp) else {
            return None;
        };
        if sp_pr.contains_key("prstGeom") {
            return None;
        }
        let Some(Prop::List(exts)) = get(sp_pr, &["ln", "extLst", "ext"]) else {
            return None;
        };
        let (at, (stored, sketch)) = exts
            .iter()
            .enumerate()
            .find_map(|(i, e)| folded_sketch(e, geometry).map(|f| (i, f)))?;
        let holds = match stored {
            Some(_) => self.holds_sketched_path(sp_pr),
            None => placeholder && sp_pr.get("custGeom").is_some_and(states_no_path),
        };
        holds.then_some(FoldableSketch {
            geometry: stored,
            sketch,
            at,
        })
    }
}

/// A shape's sketch the conveniences write again ([`Registry::foldable_sketch`]).
pub(super) struct FoldableSketch {
    /// The stored geometry as the `geometry` convenience; none for a placeholder's.
    geometry: Option<Prop>,
    /// The style and seed as `line.sketch`.
    sketch: Prop,
    /// Where the sketch extension stands in the line's extension list.
    at: usize,
}

/// Moves a shape's sketch to `geometry` and `line.sketch`: its sketched path and its sketch
/// extension leave the schema props, and what else of its line the `line` convenience writes
/// joins the sketch there. A line with no stroke (`"none"`) cannot hold a sketch, so such a
/// shape keeps its schema props.
pub(super) fn fold_sketch(
    props: &mut Props,
    out: &mut Props,
    sp: &str,
    sketch: FoldableSketch,
    colors: Colors,
) {
    let Some(Prop::Object(mut ln)) = get(props, &[sp, "ln"]).cloned() else {
        return;
    };
    if let Some(Prop::Object(ext_lst)) = ln.get_mut("extLst") {
        if let Some(Prop::List(exts)) = ext_lst.get_mut("ext")
            && sketch.at < exts.len()
        {
            exts.remove(sketch.at);
            if exts.is_empty() {
                ext_lst.remove("ext");
            }
        }
        if ext_lst.is_empty() {
            ln.remove("extLst");
        }
    }
    let (mut value, rest) = match line(&ln, colors) {
        Some((Prop::Object(value), rest)) => (value, rest),
        Some(_) => return,
        None => (Props::new(), ln),
    };
    value.insert("sketch".into(), sketch.sketch);
    take(props, &[sp, "ln"]);
    if !rest.is_empty() {
        put(props, &[sp, "ln"], Prop::Object(rest));
    }
    take(props, &[sp, "custGeom"]);
    out.insert("line".into(), Prop::Object(value));
    if let Some(geometry) = sketch.geometry {
        out.insert("geometry".into(), geometry);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::convenience::saved_sketched_shape;
    use typecore_model::geometry::GREATEST_SKETCHED_SIZE;

    use crate::PRESENTATION_COMPONENTS;
    use typecore_registry::node::{Child, Node, object};

    fn sp_pr(props: &Props) -> &Props {
        match props.get("spPr") {
            Some(Prop::Object(sp)) => sp,
            other => panic!("spPr is {other:?}"),
        }
    }

    /// The shapes and pictures PowerPoint 16.114 saved with a sketch style picked fold to their stored
    /// geometry and `line.sketch`, the seed stated only where it is not the one a pick writes,
    /// and the shape tree they write is byte for byte the one the saved shape writes (P1).
    #[test]
    fn a_shape_powerpoint_saved_sketched_folds_to_its_geometry_and_sketch() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        for (name, stored, sketch) in [
            ("sk-vrt-1", "rect", Prop::from("curved")),
            (
                "sk-matrix-30",
                "triangle",
                object([("style", "scribble".into()), ("seed", Prop::Number(5.0))]),
            ),
            ("sk-vrt-2", "ellipse", Prop::from("freehand")),
            ("sk-vrt-4", "arc", Prop::from("scribble")),
            // Pictures: a rounded rectangle and the rectangle a picture stating no geometry
            // stores.
            ("sk-vrt-5", "roundRect", Prop::from("freehand")),
            ("sk-picture-1-1", "rect", Prop::from("curved")),
            // Text boxes: with no fill, with no fill element, filled, and one PowerPoint picked
            // 곡선 for on screen.
            ("sk-box-1", "rect", Prop::from("curved")),
            ("sk-box-2", "rect", Prop::from("curved")),
            ("sk-box-3", "rect", Prop::from("curved")),
            ("sk-kinds-1-1", "rect", Prop::from("curved")),
            ("sk-kinds-2-2", "rect", Prop::from("curved")),
        ] {
            let saved = saved_sketched_shape(name);
            let folded = registry
                .fold_element(&saved)
                .unwrap_or_else(|| panic!("{name} folds"));
            assert_eq!(
                folded.props.get("geometry"),
                Some(&Prop::from(stored)),
                "{name}"
            );
            let Some(Prop::Object(line)) = folded.props.get("line") else {
                panic!("{name}: no line in {:?}", folded.props);
            };
            assert_eq!(line.get("sketch"), Some(&sketch), "{name}");
            // Every schema prop of the shape's properties folded, so none is left.
            assert_eq!(folded.props.get("spPr"), None, "{name}");
            let preserved = BTreeMap::new();
            let written = |node| {
                registry
                    .shape_tree_xml(&[Child::from(node)], &preserved)
                    .unwrap_or_else(|e| panic!("{name}: {e:?}"))
                    .xml
            };
            assert_eq!(written(folded), written(saved), "{name}");
        }
    }

    /// The speech bubbles PowerPoint 16.114 saved sketched, square and rounded, fold to their
    /// adjusted preset and `line.sketch`, and a saved text box keeps its text box mark: each
    /// writes the shape tree the saved shape writes (P1).
    #[test]
    fn a_speech_bubble_or_text_box_powerpoint_saved_sketched_folds_to_its_geometry_and_sketch() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let adjusted = |preset: &str, adjust: &[(&str, f64)]| {
            object([
                ("preset", Prop::from(preset)),
                (
                    "adjust",
                    Prop::Object(
                        adjust
                            .iter()
                            .map(|(n, v)| (n.to_string(), Prop::Number(*v)))
                            .collect(),
                    ),
                ),
            ])
        };
        for (name, stored, sketch) in [
            (
                "sk-box-4",
                adjusted("wedgeRectCallout", &[("adj1", 0.0), ("adj2", 75_000.0)]),
                Prop::from("freehand"),
            ),
            (
                "sk-box-5",
                adjusted(
                    "wedgeRoundRectCallout",
                    &[("adj1", -20_000.0), ("adj2", 75_000.0), ("adj3", 16_667.0)],
                ),
                object([("style", "scribble".into()), ("seed", Prop::Number(5.0))]),
            ),
            (
                "sk-kinds-9-9",
                adjusted("wedgeRectCallout", &[("adj1", 0.0), ("adj2", 75_000.0)]),
                Prop::from("curved"),
            ),
        ] {
            let saved = saved_sketched_shape(name);
            let folded = registry
                .fold_element(&saved)
                .unwrap_or_else(|| panic!("{name} folds"));
            assert_eq!(folded.props.get("geometry"), Some(&stored), "{name}");
            let Some(Prop::Object(line)) = folded.props.get("line") else {
                panic!("{name}: no line in {:?}", folded.props);
            };
            assert_eq!(line.get("sketch"), Some(&sketch), "{name}");
            assert_eq!(folded.props.get("spPr"), None, "{name}");
            let preserved = BTreeMap::new();
            let written = |node| {
                registry
                    .shape_tree_xml(&[Child::from(node)], &preserved)
                    .unwrap_or_else(|e| panic!("{name}: {e:?}"))
                    .xml
            };
            assert_eq!(written(folded), written(saved), "{name}");
        }
        let text_box = registry
            .fold_element(&saved_sketched_shape("sk-box-1"))
            .expect("sk-box-1 folds");
        assert_eq!(text_box.props.get("textBox"), Some(&Prop::Bool(true)));
    }

    /// A placeholder whose sketch stores no geometry, as PowerPoint 16.114 saved one of each kind
    /// after a pick of 곡선 (body, centred title, subtitle, date, footer, slide number), folds to
    /// `line.sketch` alone once its custom geometry awaits the path the build writes from the
    /// geometry it inherits; the folded element writes the shape tree the awaiting one writes
    /// (P1), and a shape that is no placeholder does not fold so.
    #[test]
    fn a_placeholder_awaiting_its_inherited_path_folds_to_its_sketch() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        for name in [
            "sk-kinds-3-3",
            "sk-kinds-4-4",
            "sk-kinds-5-5",
            "sk-kinds-6-6",
            "sk-kinds-7-7",
            "sk-kinds-8-8",
            "sk-ph-1-1",
            "sk-ph-ellipse-1-1",
        ] {
            let mut awaiting = saved_sketched_shape(name);
            assert!(registry.await_sketched_path(&mut awaiting), "{name}");
            let folded = registry
                .fold_element(&awaiting)
                .unwrap_or_else(|| panic!("{name} folds"));
            let Some(Prop::Object(line)) = folded.props.get("line") else {
                panic!("{name}: no line in {:?}", folded.props);
            };
            assert_eq!(line.get("sketch"), Some(&Prop::from("curved")), "{name}");
            assert_eq!(folded.props.get("geometry"), None, "{name}");
            assert!(folded.props.contains_key("placeholder"), "{name}");
            assert_eq!(folded.props.get("spPr"), None, "{name}");
            let preserved = BTreeMap::new();
            let written = |node| {
                registry
                    .shape_tree_xml(&[Child::from(node)], &preserved)
                    .unwrap_or_else(|e| panic!("{name}: {e:?}"))
                    .xml
            };
            assert_eq!(written(folded), written(awaiting), "{name}");
        }
        // A shape that is no placeholder and stores no geometry has nothing to make its path from.
        let mut text_box = saved_sketched_shape("sk-kinds-3-3");
        if let Some(Prop::Object(nv)) = text_box.props.get_mut("nvSpPr")
            && let Some(Prop::Object(pr)) = nv.get_mut("nvPr")
        {
            pr.remove("ph");
        }
        assert!(registry.await_sketched_path(&mut text_box));
        let folded = registry.fold_element(&text_box);
        let props = folded.as_ref().map_or(&text_box.props, |f| &f.props);
        assert!(
            !matches!(props.get("line"), Some(Prop::Object(l)) if l.contains_key("sketch")),
            "{props:?}"
        );
    }

    /// A sketched shape whose own geometry is not the path its sketch makes keeps its schema
    /// props: the shape PowerPoint saved without a seed, whose path the seed it wrote does not
    /// draw, a saved shape with one point of its path moved, and a placeholder whose sketch
    /// stores no geometry.
    #[test]
    fn a_sketched_shape_holding_another_path_keeps_its_schema_props() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let unfolded = |node: &Node| {
            let folded = registry.fold_element(node);
            let props = folded.as_ref().map_or(&node.props, |f| &f.props);
            let line = props.get("line");
            assert!(
                !matches!(line, Some(Prop::Object(l)) if l.contains_key("sketch")),
                "{line:?}"
            );
            let sp = sp_pr(props);
            assert!(sp.contains_key("custGeom"), "{sp:?}");
            assert!(
                matches!(sp.get("ln"), Some(Prop::Object(ln)) if ln.contains_key("extLst")),
                "{sp:?}"
            );
        };
        unfolded(&saved_sketched_shape("sk-seed-1"));
        // A placeholder whose sketch stores no geometry, read with the path it states: the
        // element alone does not name the geometry the path is made from. It writes the shape
        // tree it was read from (P1).
        let placeholder = saved_sketched_shape("sk-kinds-3-3");
        unfolded(&placeholder);
        let preserved = BTreeMap::new();
        let written = |node: Node| {
            registry
                .shape_tree_xml(&[Child::from(node)], &preserved)
                .expect("the placeholder writes")
                .xml
        };
        let folded = registry
            .fold_element(&placeholder)
            .unwrap_or_else(|| placeholder.clone());
        assert_eq!(written(folded), written(placeholder));
        let mut moved = saved_sketched_shape("sk-vrt-1");
        let Some(Prop::Object(sp)) = moved.props.get_mut("spPr") else {
            panic!("spPr");
        };
        let Some(Prop::Object(geometry)) = sp.get_mut("custGeom") else {
            panic!("custGeom");
        };
        let Some(Prop::Object(lst)) = geometry.get_mut("pathLst") else {
            panic!("pathLst");
        };
        let Some(Prop::List(paths)) = lst.get_mut("path") else {
            panic!("path");
        };
        let Some(Prop::Object(first)) = paths.first_mut() else {
            panic!("a path");
        };
        let Some(Prop::List(commands)) = first.get_mut("choice") else {
            panic!("commands");
        };
        commands[1] = object([(
            "lnTo",
            object([(
                "pt",
                object([("x", Prop::Number(10.0)), ("y", Prop::Number(0.0))]),
            )]),
        )]);
        unfolded(&moved);
        // A shape wider than the generator takes is refused by it and keeps its props.
        let mut wide = saved_sketched_shape("sk-vrt-1");
        let Some(Prop::Object(sp)) = wide.props.get_mut("spPr") else {
            panic!("spPr");
        };
        let Some(Prop::Object(xfrm)) = sp.get_mut("xfrm") else {
            panic!("xfrm");
        };
        let Some(Prop::Object(ext)) = xfrm.get_mut("ext") else {
            panic!("ext");
        };
        ext.insert(
            "cx".into(),
            Prop::Number((GREATEST_SKETCHED_SIZE + 1) as f64),
        );
        unfolded(&wide);
    }
}
