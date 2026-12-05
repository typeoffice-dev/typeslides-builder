//! The normalisations (`docs/design/import-restructuring.md`, 「어느 등급에도 속하지 않는
//! 정규화」): each changes what the deck writes on purpose, runs only behind its flag, and is
//! counted, never proved.

use std::collections::BTreeMap;

use super::fold::shape_parts;
use super::{at, remove};
use crate::Registry;
use crate::convenience::CONVENIENCE;
use typecore_registry::keys::glob_matches;
use typecore_registry::node::{Child, Node, Prop, object};

type Props = BTreeMap<String, Prop>;

/// The run property attributes `--drop-proofing` takes out besides the spell-check state the
/// default import folds: the language a run is checked in.
const PROOFING: &[&str] = &["lang", "altLang"];

/// The run property attributes that record where PowerPoint's spell check stands: no value
/// the text applies, recomputed when PowerPoint checks the text again. Tier B leaves them
/// out of its canonical form, and the default import folds them.
pub const SPELL_CHECK_STATE: &[&str] = &["dirty", "err", "smtClean", "smtId"];

/// The props that hold run properties.
const RUN_PROPERTIES: &[&str] = &["rPr", "endParaRPr", "defRPr"];

impl Registry {
    /// `--drop-proofing` on one element and the paragraphs it holds: the spell check state
    /// and language of its run properties taken out. Returns the element and how many
    /// values it took out.
    pub fn drop_proofing(&self, node: &Node) -> Option<(Node, usize)> {
        let mut out = node.clone();
        let mut n = attributes_in(&mut out.props, PROOFING)
            + attributes_in(&mut out.props, SPELL_CHECK_STATE);
        // A restructured run states its language as a convenience prop (`lang`).
        for name in self.conveniences_of(&node.component, |_, target| {
            target.split_once('.').is_some_and(|(holder, attr)| {
                RUN_PROPERTIES.contains(&holder)
                    && (PROOFING.contains(&attr) || SPELL_CHECK_STATE.contains(&attr))
            })
        }) {
            n += usize::from(out.props.remove(name).is_some());
        }
        (n > 0).then_some((out, n))
    }

    /// The convenience props of `component` whose type and target `wanted` takes.
    fn conveniences_of(
        &self,
        component: &str,
        wanted: impl Fn(&str, &str) -> bool,
    ) -> Vec<&'static str> {
        let Some(ct) = self.props_ct(component) else {
            return Vec::new();
        };
        CONVENIENCE
            .iter()
            .filter(|(t, _, ty, target)| *t == ct && wanted(ty, target))
            .map(|(_, name, _, _)| *name)
            .collect()
    }

    /// The spell-check fold on one element and the paragraphs its text body holds:
    /// [`SPELL_CHECK_STATE`] taken out of its run properties, a run property object left
    /// empty by it taken out too, and then adjacent runs that state the same properties
    /// joined into one, as PowerPoint joins them when it saves
    /// (testing/powerpoint-probes/run-merge). A candidate the restructurer proves at tier B,
    /// whose canonical form does the same.
    pub fn drop_spell_check(&self, node: &Node) -> Option<Node> {
        let mut out = node.clone();
        let n = attributes_in(&mut out.props, SPELL_CHECK_STATE) + join_runs_in(&mut out.props);
        (n > 0).then_some(out)
    }

    /// `--drop-names` on one element: its name taken out when one of `patterns` (whole-name
    /// globs) matches it.
    pub fn drop_name(&self, node: &Node, patterns: &[String]) -> Option<Node> {
        let (nv, _) = shape_parts(&node.component)?;
        let Some(Prop::String(name)) = at(&node.props, &[nv, "cNvPr", "name"]) else {
            return None;
        };
        if !patterns.iter().any(|p| glob_matches(p, name)) {
            return None;
        }
        let mut out = node.clone();
        remove(&mut out.props, &[nv, "cNvPr", "name"]);
        Some(out)
    }

    /// `--theme-colours` (R11b) on one element and the paragraphs it holds: every hex color
    /// equal to one of `slots` (slot name, upper-case hex, in the theme's order) as the first
    /// slot that holds it. Returns the element and how many colors it changed.
    pub fn theme_slots(&self, node: &Node, slots: &[(&str, String)]) -> Option<(Node, usize)> {
        let mut out = node.clone();
        let mut n = 0;
        for value in out.props.values_mut() {
            n += slots_in(value, slots);
        }
        // A restructured element writes its colors through the conveniences, as `#RRGGBB`.
        let colors = self.conveniences_of(&node.component, |ty, _| {
            matches!(ty, "Color" | "Fill" | "Line")
        });
        for name in colors {
            if let Some(value) = out.props.get_mut(name) {
                n += hex_slots_in(value, slots);
            }
        }
        (n > 0).then_some((out, n))
    }

    /// `--merge-cards` on a part's shape-tree entries: a text box whose frame is exactly the
    /// frame of the shape before it, which holds no text, merged into that shape as its text.
    /// Returns the entries and how many text boxes merged.
    pub fn merge_cards(&self, entries: &[Child]) -> Option<(Vec<Child>, usize)> {
        let mut out: Vec<Child> = Vec::with_capacity(entries.len());
        let mut n = 0;
        for child in entries {
            if let Child::Node(text_box) = child
                && let Some(Child::Node(card)) = out.last_mut()
                && let Some(merged) = merge(card, text_box)
            {
                *card = merged.into();
                n += 1;
                continue;
            }
            out.push(child.clone());
        }
        (n > 0).then_some((out, n))
    }
}

/// Joins adjacent runs that state the same properties in every paragraph under `props`: a
/// paragraph's `r` list, and runs next to each other in its `choice` list. Returns how many
/// runs it joined into the one before them.
fn join_runs_in(props: &mut Props) -> usize {
    let mut n = 0;
    for (k, v) in props.iter_mut() {
        match (k.as_str(), &mut *v) {
            ("r", Prop::List(runs)) => {
                n += join(runs, |p| match p {
                    Prop::Object(o) => Some(o),
                    _ => None,
                });
            }
            ("choice", Prop::List(items)) => {
                n += join(items, |item| match item {
                    Prop::Object(o) if o.len() == 1 => match o.get_mut("r") {
                        Some(Prop::Object(r)) => Some(r),
                        _ => None,
                    },
                    _ => None,
                });
            }
            _ => {}
        }
        match v {
            Prop::Object(o) => n += join_runs_in(o),
            Prop::List(items) => {
                for item in items {
                    if let Prop::Object(o) = item {
                        n += join_runs_in(o);
                    }
                }
            }
            _ => {}
        }
    }
    n
}

/// Joins each run of `items` into the run before it when both state nothing but their text
/// and the same run properties; `run` gives an item's run, or `None` for an item that is
/// none (a break, a field).
fn join(items: &mut Vec<Prop>, run: impl Fn(&mut Prop) -> Option<&mut Props>) -> usize {
    let mut n = 0;
    let mut i = 1;
    while i < items.len() {
        let (before, after) = items.split_at_mut(i);
        let joined = match (run(&mut before[i - 1]), run(&mut after[0])) {
            (Some(a), Some(b)) if joinable(a, b) => {
                if let (Some(Prop::String(ta)), Some(Prop::String(tb))) =
                    (a.get("t").cloned(), b.get("t"))
                {
                    a.insert("t".into(), Prop::String(ta + tb));
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        if joined {
            items.remove(i);
            n += 1;
        } else {
            i += 1;
        }
    }
    n
}

/// Whether two runs state nothing but their text and the same run properties.
fn joinable(a: &Props, b: &Props) -> bool {
    let only = |r: &Props| r.keys().all(|k| k == "t" || k == "rPr");
    only(a) && only(b) && a.get("rPr") == b.get("rPr")
}

/// Takes `attributes` out of every run property object under `props`; a run property object
/// that held nothing else goes too. Returns how many values it took out.
fn attributes_in(props: &mut Props, attributes: &[&str]) -> usize {
    let mut n = 0;
    let mut emptied = Vec::new();
    for (k, v) in props.iter_mut() {
        match v {
            Prop::Object(o) if RUN_PROPERTIES.contains(&k.as_str()) => {
                let before = o.len();
                for attr in attributes {
                    n += usize::from(o.remove(*attr).is_some());
                }
                n += attributes_in(o, attributes);
                if o.is_empty() && before > 0 {
                    emptied.push(k.clone());
                }
            }
            Prop::Object(o) => n += attributes_in(o, attributes),
            Prop::List(items) => {
                for item in items {
                    if let Prop::Object(o) = item {
                        n += attributes_in(o, attributes);
                    }
                }
            }
            _ => {}
        }
    }
    for k in emptied {
        props.remove(&k);
    }
    n
}

fn slots_in(value: &mut Prop, slots: &[(&str, String)]) -> usize {
    match value {
        Prop::Object(o) => {
            let mut n = 0;
            if let Some(Prop::Object(srgb)) = o.get("srgbClr")
                && let Some(Prop::String(hex)) = srgb.get("val")
                && let Some((slot, _)) = slots.iter().find(|(_, c)| c.eq_ignore_ascii_case(hex))
            {
                let mut scheme = srgb.clone();
                scheme.insert("val".into(), Prop::String((*slot).to_string()));
                o.remove("srgbClr");
                o.insert("schemeClr".into(), Prop::Object(scheme));
                n += 1;
            }
            for v in o.values_mut() {
                n += slots_in(v, slots);
            }
            n
        }
        Prop::List(items) => items.iter_mut().map(|i| slots_in(i, slots)).sum(),
        _ => 0,
    }
}

/// Writes each `#RRGGBB` color of a convenience value equal to one of `slots` as the first
/// slot that holds it (`{ scheme: <slot> }`, the color object form). Returns how many it wrote.
fn hex_slots_in(value: &mut Prop, slots: &[(&str, String)]) -> usize {
    match value {
        Prop::String(s) => {
            let Some(hex) = s
                .strip_prefix('#')
                .filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()))
            else {
                return 0;
            };
            let Some((slot, _)) = slots.iter().find(|(_, c)| c.eq_ignore_ascii_case(hex)) else {
                return 0;
            };
            *value = object([("scheme", Prop::String((*slot).to_string()))]);
            1
        }
        Prop::Object(o) => o.values_mut().map(|v| hex_slots_in(v, slots)).sum(),
        Prop::List(items) => items.iter_mut().map(|i| hex_slots_in(i, slots)).sum(),
        _ => 0,
    }
}

/// `card` with the text of `text_box` when the text box lies exactly over it and the card
/// holds no text of its own.
fn merge(card: &Node, text_box: &Node) -> Option<Node> {
    if card.component != "Shape" || text_box.component != "Shape" {
        return None;
    }
    if at(&text_box.props, &["nvSpPr", "cNvSpPr", "txBox"]) != Some(&Prop::Bool(true)) {
        return None;
    }
    let frame = at(&card.props, &["spPr", "xfrm"])?;
    if at(&text_box.props, &["spPr", "xfrm"]) != Some(frame) {
        return None;
    }
    if has_text(card.props.get("txBody")) {
        return None;
    }
    let body = text_box.props.get("txBody")?;
    let mut out = card.clone();
    out.props.insert("txBody".into(), body.clone());
    Some(out)
}

fn has_text(body: Option<&Prop>) -> bool {
    fn text(value: &Prop) -> bool {
        match value {
            Prop::Object(o) => o.iter().any(|(k, v)| {
                (k == "t" && matches!(v, Prop::String(s) if !s.is_empty())) || text(v)
            }),
            Prop::List(items) => items.iter().any(text),
            _ => false,
        }
    }
    body.is_some_and(text)
}
