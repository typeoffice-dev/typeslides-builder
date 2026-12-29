//! The rewrites an import restructures a deck with (`docs/design/import-restructuring.md`,
//! 「재작성」), each on one element: a shape-tree element with what it holds, or a part's own
//! props. A rewrite gives a candidate and never proves it; the import's restructurer keeps a
//! candidate only when the proof the rewrite names accepts it, and leaves the element as it
//! was otherwise.

mod boxes;
mod fold;
mod narration;
mod normalise;
pub use normalise::SPELL_CHECK_STATE;
mod proof;

pub use boxes::{
    NearBox, Placed, Proposed, Styles, box_target, box_target_with, near_boxes, place_boxes,
    place_boxes_with,
};
pub use proof::{LiftedForms, ShapeTreeProof};
mod typed;
pub(crate) mod units;

use std::collections::BTreeMap;

use typecore_model::ids::ELEMENT_CREATION_ID_URI;
use typeslides_model::slide_ids::{CREATION_ID_URI, slide_creation_id};

use crate::Registry;
use crate::builds::Shapes;
use crate::deck::{default_shape_tree, part_defaults};
use crate::library::{GROUP_KINDS, effects_of, states_kinds};
use crate::meta::{PropSource, TsType, Unit};
use typecore_registry::node::{Child, Children, Node, Prop, object};

pub(crate) use fold::{
    Colors, FILL_VARIANTS, color as fold_color, fill as fold_fill, line as fold_line,
    paragraphs as fold_paragraphs,
};

/// What a rewrite keeps the same: the equality tier it is proved at, or none for a
/// normalisation, which changes the deck on purpose and runs only when asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Keeps {
    /// Tier A: the written package.
    Package,
    /// Tier B: the package once shape numbers are renumbered.
    Identity,
    /// Tier C: every element's applied values.
    Applied,
    /// No tier: a normalisation the import's flag asks for.
    Nothing,
}

/// How a rewrite's candidate is proved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    /// P1: the candidate's expansion writes what the element wrote.
    Node,
    /// P2: the part built with the candidate places every box where the element was, with
    /// the deck's fonts and by estimate.
    Build,
    /// P3: every element's applied values are the same with the candidate.
    Applied,
    /// The rewrite is exact by its property test (R3) or by its construction.
    Property,
    /// A normalisation: counted, not proved.
    None,
}

/// One rewrite of the design's list, and the normalisations an import runs when asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rewrite {
    /// R1: a value the registry writes when the prop is absent.
    Defaults,
    /// The spell-check state of run properties (`dirty`, `err`, `smtClean`), which
    /// PowerPoint recomputes, taken out: tier B's canonical form leaves it out.
    SpellCheck,
    /// R3: numbers in unit fields written with their unit.
    Units,
    /// R2: schema props the conveniences write exactly.
    Conveniences,
    /// R4: every shape-tree element keyed, references by key. The import's reading gives
    /// the keys before any rewrite runs, so the restructurer only counts them.
    Keys,
    /// The explicit `cNvPr/@id` of tier B: the registry numbers a keyed shape itself.
    Ids,
    /// R5: placeholders as `Title`, `Placeholder` and the other placeholder components.
    Placeholders,
    /// R6: bulleted paragraphs as `BulletList`, or a placeholder's `items`.
    BulletList,
    /// R7: tables as `DataTable`.
    DataTable,
    /// R8: charts as `BarChart`, `LineChart`, `PieChart` and the other chart components.
    Charts,
    /// R15: a slide's recorded narration, its picture, time nodes, times and records, as
    /// `Narration`.
    Narration,
    /// R9a: a sound of a slide, its picture and what plays it, as `Sound`.
    Sounds,
    /// R9: a slide's timing as `Animate` and its presets.
    Animate,
    /// R10: paragraph and run values a slide's text states equal to what it inherits.
    Inherited,
    /// R11a: scheme colors as `{ scheme }`.
    ThemeColors,
    /// R12: repeated prop values as constants of `styles.ts`, repeated element forms as
    /// document components under `components/`.
    SharedStyles,
    /// R13: runs of absolutely placed siblings as `Box`.
    Boxes,
    /// R14: a master that is the default Office master as `OfficeMaster`.
    Master,
    /// Normalisation: `dirty`, `smtClean`, `err` and `lang` taken out of run properties.
    Proofing,
    /// Normalisation (R11b): a hex color equal to a theme slot's as that slot.
    ThemeSlots,
    /// Normalisation: a text box drawn exactly over the shape before it merged into it.
    Cards,
    /// Normalisation: names the import settings' patterns match taken out.
    Names,
}

impl Rewrite {
    /// The rewrites in the order an import runs them (`재작성`, the application order), but for
    /// R15: it takes values out of a slide's own props and its shape tree together, so it runs on
    /// the slide before the others do.
    pub const ORDER: &'static [Rewrite] = &[
        Rewrite::Defaults,
        Rewrite::SpellCheck,
        Rewrite::Units,
        Rewrite::Conveniences,
        Rewrite::Ids,
        Rewrite::Placeholders,
        Rewrite::BulletList,
        Rewrite::DataTable,
        Rewrite::Charts,
        Rewrite::Narration,
        Rewrite::Sounds,
        Rewrite::Animate,
        Rewrite::ThemeColors,
        Rewrite::SharedStyles,
        Rewrite::Boxes,
        Rewrite::Master,
    ];

    /// The normalisations, each behind its own flag and off by default.
    pub const NORMALISATIONS: &'static [Rewrite] = &[
        Rewrite::Proofing,
        Rewrite::ThemeSlots,
        Rewrite::Cards,
        Rewrite::Names,
    ];

    /// The design's name for the rewrite (`R1`), or the flag of a normalisation.
    pub fn code(self) -> &'static str {
        match self {
            Rewrite::Defaults => "R1",
            Rewrite::SpellCheck => "spell-check",
            Rewrite::Conveniences => "R2",
            Rewrite::Units => "R3",
            Rewrite::Keys => "R4",
            Rewrite::Ids => "ids",
            Rewrite::Placeholders => "R5",
            Rewrite::BulletList => "R6",
            Rewrite::DataTable => "R7",
            Rewrite::Charts => "R8",
            Rewrite::Narration => "R15",
            Rewrite::Sounds => "R9a",
            Rewrite::Animate => "R9",
            Rewrite::Inherited => "R10",
            Rewrite::ThemeColors => "R11a",
            Rewrite::SharedStyles => "R12",
            Rewrite::Boxes => "R13",
            Rewrite::Master => "R14",
            Rewrite::Proofing => "--drop-proofing",
            Rewrite::ThemeSlots => "--theme-colours",
            Rewrite::Cards => "--merge-cards",
            Rewrite::Names => "--drop-names",
        }
    }

    /// What the rewrite keeps the same.
    pub fn keeps(self) -> Keeps {
        match self {
            Rewrite::Ids | Rewrite::SpellCheck => Keeps::Identity,
            Rewrite::Inherited => Keeps::Applied,
            Rewrite::Proofing | Rewrite::ThemeSlots | Rewrite::Cards | Rewrite::Names => {
                Keeps::Nothing
            }
            _ => Keeps::Package,
        }
    }

    /// How the rewrite's candidates are proved.
    pub fn proof(self) -> Proof {
        match self {
            Rewrite::Units => Proof::Property,
            Rewrite::SharedStyles => Proof::Property,
            Rewrite::Boxes => Proof::Build,
            Rewrite::Inherited => Proof::Applied,
            Rewrite::Proofing | Rewrite::ThemeSlots | Rewrite::Cards | Rewrite::Names => {
                Proof::None
            }
            _ => Proof::Node,
        }
    }
}

/// The components whose nodes are a part with a shape tree of its own.
pub const PART_COMPONENTS: &[&str] = &[
    "Master",
    "Layout",
    "Slide",
    "Notes",
    "NotesMaster",
    "HandoutMaster",
];

/// The components that are entries of a shape tree.
pub const SHAPE_COMPONENTS: &[&str] = &[
    "Shape",
    "Picture",
    "Connector",
    "GraphicFrame",
    "Group",
    "ContentPart",
];

/// The shape-tree entries the deck builder lifts into a graphic frame of their own part.
pub const LIFTED_COMPONENTS: &[&str] =
    &["Chart", "ExtendedChart", "SmartArt", "Diagram", "OleObject"];

/// The reserved prop of a node that spreads shared style constants (R12): the constants'
/// names, which the printer writes as `{...styles.<name>}`. JSX cannot state a prop of this
/// name, so no evaluated tree holds it.
pub const SPREAD: &str = "...";

/// A value that stands for the shared constant `name` (R12): an object whose only key is
/// [`SPREAD`], which the printer writes as `styles.<name>`.
pub fn reference(name: &str) -> Prop {
    object([(SPREAD, Prop::List(vec![Prop::String(name.to_string())]))])
}

/// The constant a value stands for, when it is a [`reference`].
pub fn referenced(value: &Prop) -> Option<&str> {
    let Prop::Object(o) = value else { return None };
    match (o.len(), o.get(SPREAD)) {
        (1, Some(Prop::List(names))) => match names.as_slice() {
            [Prop::String(name)] => Some(name),
            _ => None,
        },
        _ => None,
    }
}

/// `value` with every [`reference`] in it replaced by its constant out of `styles`.
pub fn resolve_references(value: &Prop, styles: &Styles) -> Prop {
    if let Some(name) = referenced(value)
        && let Some(constant) = styles.get(name)
    {
        return resolve_references(&Prop::Object(constant.clone()), styles);
    }
    match value {
        Prop::Object(o) => Prop::Object(
            o.iter()
                .map(|(k, v)| (k.clone(), resolve_references(v, styles)))
                .collect(),
        ),
        Prop::List(items) => Prop::List(
            items
                .iter()
                .map(|v| resolve_references(v, styles))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The schema containers M4 counts (`docs/design/import-restructuring.md`, 「중단 기준」).
pub const SCHEMA_CONTAINERS: &[&str] = &["spPr", "nvSpPr", "txBody", "rPr"];

/// The components whose presence keeps a module marked imported.
const RESIDUE_COMPONENTS: &[&str] = &["Preserved", "AlternateContent"];

impl Registry {
    /// Whether the module `module` (a master or a slide with what it holds, or the entry with
    /// the presentation's own props) keeps residue of the literal form
    /// (`docs/design/import-restructuring.md`, 「가져온 모듈의 표시」): a `Preserved` or
    /// `AlternateContent` node, a library call with a `shape` residue, or a schema container
    /// prop, an object no convenience writes.
    pub fn keeps_residue(&self, module: &Node) -> bool {
        self.residue_in(module, true)
    }

    fn residue_in(&self, node: &Node, root: bool) -> bool {
        // A module the printer splits out is judged on its own.
        if !root
            && crate::print::TSX_MODULES
                .iter()
                .any(|m| m.component == node.component)
        {
            return false;
        }
        if RESIDUE_COMPONENTS.contains(&node.component.as_str()) {
            return true;
        }
        // An authored module imports the authoring entry only.
        let Some(meta) = self.meta(&node.component) else {
            return true;
        };
        if meta.tier != crate::meta::Tier::Authoring {
            return true;
        }
        let (declared, ct): (&[crate::meta::PropMeta], Option<&str>) = match meta.props {
            PropSource::Schema(ct) => (&[], Some(ct)),
            PropSource::Declared(p) => (p, None),
            PropSource::DeclaredOver { over, declared, .. } => (declared, Some(over)),
        };
        let convenience = |k: &str| {
            ct.is_some_and(|ct| {
                crate::convenience::CONVENIENCE
                    .iter()
                    .any(|(t, name, _, _)| *t == ct && *name == k)
            })
        };
        for (k, v) in &node.props {
            if k == SPREAD {
                continue;
            }
            if k == "shape"
                && (self.is_library(&node.component)
                    || declared
                        .iter()
                        .any(|p| p.name == k && matches!(p.ts, TsType::Residue(_))))
            {
                return true;
            }
            if declared.iter().any(|p| p.name == k) || convenience(k) {
                continue;
            }
            // A schema prop: a container, or a bare number of a unit field.
            if matches!(v, Prop::Object(_) | Prop::List(_)) {
                return true;
            }
            let one = BTreeMap::from([(k.clone(), v.clone())]);
            if self.bare_unit_numbers(&node.component, &one) > 0 {
                return true;
            }
        }
        node.children.iter().any(|c| match c {
            Child::Node(n) => self.residue_in(n, false),
            Child::Text(_) => false,
        })
    }

    /// The complex type whose schema props a component takes: a primitive's own, or the
    /// type a structure component (`Slide`, `Master`) writes its props as.
    pub(crate) fn props_ct(&self, component: &str) -> Option<&'static str> {
        self.ct_of(component)
            .or_else(|| match self.meta(component)?.props {
                PropSource::Schema(ct) | PropSource::DeclaredOver { over: ct, .. } => Some(ct),
                PropSource::Declared(_) => None,
            })
    }

    /// R1 on one element: its empty required elements, and a part's props the deck builder
    /// writes the same when they are absent. The element's shape-tree children are left as
    /// they are.
    pub fn omit_defaults(&self, node: &Node) -> Option<Node> {
        let mut out = node.clone();
        let mut n = 0;
        if let Some(ct) = self.props_ct(&node.component) {
            n += self.omit_required_empties(ct, &mut out.props);
        }
        if PART_COMPONENTS.contains(&node.component.as_str()) {
            n += self.omit_part_defaults(&mut out);
        }
        for (path, default) in part_defaults(&node.component) {
            if at(&out.props, path) == Some(&default) {
                remove(&mut out.props, path);
                n += 1;
            }
        }
        n += usize::from(omit_creation_id(node.key.as_deref(), &mut out.props));
        (n > 0).then_some(out)
    }

    /// A part's shape tree when it is the one the deck builder writes for a part whose
    /// source states none, its empty required elements left out first.
    fn omit_part_defaults(&self, node: &mut Node) -> usize {
        usize::from(self.omit_default_tree(&mut node.props))
    }

    /// Takes `cSld.spTree` out of a part's props when it is [`default_shape_tree`] once its
    /// empty required elements are left out.
    pub(super) fn omit_default_tree(&self, props: &mut BTreeMap<String, Prop>) -> bool {
        let Some(Prop::Object(tree)) = at(props, &["cSld", "spTree"]) else {
            return false;
        };
        let mut tree = tree.clone();
        self.omit_required_empties("p:CT_GroupShape", &mut tree);
        if tree != default_shape_tree() {
            return false;
        }
        remove(props, &["cSld", "spTree"]);
        true
    }

    /// R3 on one element and the paragraphs and runs it holds: every bare number of a unit
    /// field written as its unit string.
    pub fn print_units(&self, node: &Node) -> Option<Node> {
        let mut out = node.clone();
        let n = self.units_in_node(&mut out);
        (n > 0).then_some(out)
    }

    fn units_in_node(&self, node: &mut Node) -> usize {
        let mut n = self
            .props_ct(&node.component)
            .map_or(0, |ct| self.print_unit_fields(ct, &mut node.props));
        n += self.units_in_declared(node);
        for child in &mut node.children {
            if let Child::Node(c) = child
                && !SHAPE_COMPONENTS.contains(&c.component.as_str())
                && !PART_COMPONENTS.contains(&c.component.as_str())
            {
                n += self.units_in_node(c);
            }
        }
        n
    }

    /// R3 on the props a component declares beside its schema props: those that hold a
    /// complex type's props (a library call's `shape` residue, a chart's `graphicFrame`) in
    /// that type's schema, and those that take a length (`frame`) or another unit.
    pub(super) fn units_in_declared(&self, node: &mut Node) -> usize {
        let Some(meta) = self.meta(&node.component) else {
            return 0;
        };
        let (PropSource::Declared(declared) | PropSource::DeclaredOver { declared, .. }) =
            meta.props
        else {
            return 0;
        };
        let mut n = 0;
        for prop in declared {
            let Some(value) = node.props.get_mut(prop.name) else {
                continue;
            };
            match (prop.ts, prop.unit, value) {
                (
                    TsType::Props(ct) | TsType::PropsOmit(ct, _) | TsType::Residue(ct),
                    _,
                    Prop::Object(props),
                ) => {
                    n += self.print_unit_fields(ct, props);
                }
                (TsType::Name("Frame"), _, value) | (_, Some(Unit::Length), value) => {
                    n += units::print_leaves(units::UnitKind::Length, value);
                }
                (_, Some(Unit::FontSize), value) => {
                    n += units::print_leaves(units::UnitKind::Points, value);
                }
                (_, Some(Unit::Angle), value) => {
                    n += units::print_leaves(units::UnitKind::Angle, value);
                }
                (_, Some(Unit::Percent), value) => {
                    n += units::print_leaves(units::UnitKind::Percent, value);
                }
                _ => {}
            }
        }
        n
    }

    /// R2 on one element: what the conveniences write exactly, a text body's paragraphs as
    /// `P` and `R` children. Hex colors fold; scheme colors stay for R11a.
    pub fn fold_element(&self, node: &Node) -> Option<Node> {
        self.fold_conveniences(node, Colors { scheme: false })
    }

    /// R5 to R7 after `raise`: a library call with what of its `shape` residue its own
    /// declared props write moved to them. Hex colors fold, and scheme colors with
    /// `scheme`.
    pub fn fold_residue(&self, call: &Node, scheme: bool) -> Option<Node> {
        self.fold_call_residue(call, Colors { scheme })
    }

    /// R6 on a `Placeholder` call whose paragraphs state nothing but their level, each one
    /// text: its paragraphs as the `items` prop, nested by level
    /// (`docs/design/import-restructuring.md`, R6).
    pub fn placeholder_items(&self, call: &Node) -> Option<Node> {
        if call.component != "Placeholder" || call.props.contains_key("items") {
            return None;
        }
        let mut flat: Vec<(String, u32)> = Vec::new();
        for child in &call.children {
            let Child::Node(p) = child else { return None };
            if p.component != "P" {
                return None;
            }
            let level = match (p.props.len(), p.props.get("level")) {
                (0, _) => 0,
                (1, Some(Prop::Number(l))) if *l >= 1.0 && l.fract() == 0.0 => *l as u32,
                _ => return None,
            };
            let [Child::Text(text)] = p.children.as_slice() else {
                return None;
            };
            let deepest = flat.last().map_or(0, |(_, l)| l + 1);
            if level > deepest {
                return None;
            }
            flat.push((text.clone(), level));
        }
        if flat.is_empty() {
            return None;
        }
        let mut out = call.clone();
        out.children.clear();
        out.props.insert("items".into(), Prop::List(nest(&flat, 0)));
        Some(out)
    }

    /// R9 on a slide's timing (its `timing` prop): the `Animate` call whose effects write
    /// it, read back from its sequences. `entries` are the slide's shape-tree entries and
    /// `language` the deck's own ([`text_language`](crate::text_language)), which tell what an
    /// effect on the parts of a text plays by. A candidate only: the restructurer keeps it
    /// where [`Registry::slide_timing_xml`] writes the slide the same with the call as with
    /// the timing.
    pub fn raise_timing(
        &self,
        timing: &Prop,
        entries: &[Child],
        language: Option<&str>,
    ) -> Option<Node> {
        // The slide's shapes are expanded only for a timing that asks for a text.
        let mut expanded: Option<Children> = None;
        let effects = effects_of(timing, &mut |key| {
            let shapes = expanded.get_or_insert_with(|| {
                let mut slide = Node::new("Slide");
                slide.children = entries.iter().cloned().collect();
                self.expand_tree(&slide).0.children
            });
            Shapes::of(self, shapes, language).text(key)
        })?;
        let mut call = Node::new("Animate");
        if let Prop::Object(timing) = timing
            && timing.get("tnLst").is_some_and(states_kinds)
        {
            call = call.prop(GROUP_KINDS, Prop::Bool(true));
        }
        call.children = effects.into_iter().map(Child::from).collect();
        Some(call)
    }

    /// R11a on one element: R2 with scheme colors folding to `{ scheme }`.
    pub fn fold_theme_colors(&self, node: &Node) -> Option<Node> {
        self.fold_conveniences(node, Colors { scheme: true })
    }

    /// Tier B on one shape-tree element: its explicit `cNvPr/@id` taken out, so the registry
    /// numbers it from its key, and its `a16:creationId`, an identifier tier B leaves out as
    /// it leaves out shape numbers (`docs/design/import-restructuring.md`, 「같음의 등급」). A
    /// shape without a key keeps both.
    pub fn drop_shape_id(&self, node: &Node) -> Option<Node> {
        let nv = match node.component.as_str() {
            "Shape" => "nvSpPr",
            "Picture" => "nvPicPr",
            "Connector" => "nvCxnSpPr",
            "GraphicFrame" => "nvGraphicFramePr",
            "Group" => "nvGrpSpPr",
            _ => return None,
        };
        node.key.as_ref()?;
        let mut out = node.clone();
        let number = remove(&mut out.props, &[nv, "cNvPr", "id"]).is_some();
        let created = drop_element_creation_id(&mut out.props, nv);
        (number || created).then_some(out)
    }
}

/// Takes the `a16:creationId` extension out of the extension list of the `cNvPr` under `nv`,
/// and with it whatever around it nothing else is left in.
fn drop_element_creation_id(props: &mut BTreeMap<String, Prop>, nv: &str) -> bool {
    let is_creation_id = |ext: &Prop| {
        matches!(ext, Prop::Object(o)
            if o.get("uri") == Some(&Prop::String(ELEMENT_CREATION_ID_URI.into())))
    };
    let Some(Prop::Object(c_nv_pr)) = props.get_mut(nv).and_then(|v| match v {
        Prop::Object(o) => o.get_mut("cNvPr"),
        _ => None,
    }) else {
        return false;
    };
    let Some(Prop::Object(list)) = c_nv_pr.get_mut("extLst") else {
        return false;
    };
    let left = match list.get("ext") {
        Some(Prop::List(exts)) if exts.iter().any(is_creation_id) => exts
            .iter()
            .filter(|e| !is_creation_id(e))
            .cloned()
            .collect(),
        Some(ext) if is_creation_id(ext) => Vec::new(),
        _ => return false,
    };
    match <[Prop; 1]>::try_from(left) {
        Ok([one]) => {
            list.insert("ext".into(), one);
        }
        Err(many) if many.is_empty() => {
            list.remove("ext");
        }
        Err(many) => {
            list.insert("ext".into(), Prop::List(many));
        }
    }
    if list.is_empty() {
        remove(props, &[nv, "cNvPr", "extLst"]);
    }
    true
}

/// Items of `level` and the deeper items under each, as `items` takes them: a string, or
/// `{ text, items }` for an item with sub-items.
fn nest(flat: &[(String, u32)], level: u32) -> Vec<Prop> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < flat.len() {
        let (text, _) = &flat[i];
        let end = flat[i + 1..]
            .iter()
            .position(|(_, l)| *l <= level)
            .map_or(flat.len(), |p| i + 1 + p);
        let under = &flat[i + 1..end];
        out.push(if under.is_empty() {
            Prop::String(text.clone())
        } else {
            object([
                ("items", Prop::List(nest(under, level + 1))),
                ("text", Prop::String(text.clone())),
            ])
        });
        i = end;
    }
    out
}

/// Takes a slide's `p14:creationId` out of its props when it is the one the package writer
/// gives a slide of its key that states none, alone in the common slide data's extension
/// list.
pub(super) fn omit_creation_id(key: Option<&str>, props: &mut BTreeMap<String, Prop>) -> bool {
    let Some(key) = key else { return false };
    let written = object([(
        "ext",
        Prop::List(vec![object([
            (
                "creationId",
                object([("val", Prop::Number(slide_creation_id(key) as f64))]),
            ),
            ("uri", Prop::String(CREATION_ID_URI.into())),
        ])]),
    )]);
    if at(props, &["cSld", "extLst"]) != Some(&written) {
        return false;
    }
    remove(props, &["cSld", "extLst"]);
    true
}

fn at<'p>(props: &'p BTreeMap<String, Prop>, path: &[&str]) -> Option<&'p Prop> {
    let (first, rest) = path.split_first()?;
    let here = props.get(*first)?;
    if rest.is_empty() {
        return Some(here);
    }
    match here {
        Prop::Object(o) => at(o, rest),
        _ => None,
    }
}

/// Takes the value at `path` out, and every object that leaves empty.
fn remove(props: &mut BTreeMap<String, Prop>, path: &[&str]) -> Option<Prop> {
    let (first, rest) = path.split_first()?;
    if rest.is_empty() {
        return props.remove(*first);
    }
    let Some(Prop::Object(inner)) = props.get_mut(*first) else {
        return None;
    };
    let out = remove(inner, rest);
    if out.is_some() && inner.is_empty() {
        props.remove(*first);
    }
    out
}

#[cfg(test)]
mod tests;
