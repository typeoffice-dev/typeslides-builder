//! Shape trees, placeholder bodies, target resolution and custom shows.

use typecore_model::relationship::ProductTarget;
use typecore_registry::Bakes;

use super::*;
use crate::library::saved_timing;
use crate::transition;

impl Builder<'_> {
    /// Gives every placeholder shape without text an empty text body, as PowerPoint does when
    /// it saves a deck. Where one of the first slide's pairs lacks it, PowerPoint opens the deck
    /// with that slide's words outside the master's text styles
    /// (testing/powerpoint-probes/placeholder-pairs, `bodiless`).
    fn with_placeholder_bodies(&self, shapes: Vec<Child>) -> Vec<Child> {
        let registry = self.registry;
        let shape = registry.component_name("p:CT_Shape");
        let group = registry.component_name("p:CT_GroupShape");
        shapes
            .into_iter()
            .map(|child| match child {
                Child::Node(mut n) if n.component == group => {
                    n.children = self
                        .with_placeholder_bodies(std::mem::take(&mut n.children))
                        .into();
                    Child::Node(n)
                }
                Child::Node(mut n) if n.component == shape => {
                    let placeholder = StatedPlaceholder::of(&n).is_some();
                    let has_body = ["txBody", "body", "listStyle"]
                        .iter()
                        .any(|k| n.props.contains_key(*k))
                        || n.children.iter().any(|c| match c {
                            Child::Node(_) => true,
                            Child::Text(t) => !t.trim().is_empty(),
                        });
                    if placeholder && !has_body {
                        let mut body = Node::new(registry.component_name("a:CT_TextBody"))
                            .prop("bodyPr", Prop::Bool(true))
                            .prop("lstStyle", Prop::Bool(true));
                        body.children.push(Child::from(Node::new("P")));
                        n.children.push(Child::from(body));
                    }
                    Child::Node(n)
                }
                other => other,
            })
            .collect()
    }

    /// States a rectangle on each placeholder shape among `shapes`, the shapes of a slide
    /// master, that an authored module wrote without a geometry
    /// ([`convenience::master_placeholder_default`]). A module marked imported writes the
    /// master as its package states it, and a shape whose properties come as a child element
    /// states them there.
    pub(super) fn with_master_geometry(&self, shapes: &mut [Child]) {
        let shape = self.registry.component_name("p:CT_Shape");
        let properties = self.registry.component_name("a:CT_ShapeProperties");
        for child in shapes {
            let Child::Node(n) = child else { continue };
            let given_as_child = n
                .children
                .iter()
                .any(|c| matches!(c, Child::Node(c) if c.component == properties));
            if n.component == shape
                && StatedPlaceholder::of(n).is_some()
                && !given_as_child
                && self.writer.profile(n.source.as_ref()) == Some(Profile::Authored)
            {
                convenience::master_placeholder_default(&mut n.props);
            }
        }
    }

    /// Whether a child of a part of type `ct` fills a field of the part itself (its timing,
    /// its transition, alternate content whose branches fill the part's fields) rather than
    /// standing in its shape tree.
    pub(super) fn part_own(&self, ct: &str, n: &Node) -> bool {
        self.registry.part_own(ct, n)
    }

    /// The timing of a slide in the form PowerPoint saves it in.
    pub(super) fn saved_timing(&self, timing: Node) -> Node {
        let ty = self.registry.type_of("p:CT_Slide");
        let alternate = ty
            .as_ref()
            .and_then(saved_timing::field)
            .filter(|_| timing.children.is_empty())
            .and_then(|name| saved_timing::alternate(&name, &Prop::Object(timing.props.clone())));
        match alternate {
            Some(mut alternate) => {
                alternate.source = timing.source;
                alternate.path = timing.path;
                alternate
            }
            None => timing,
        }
    }

    /// A slide-like part's node: its own props, and `cSld` around a shape tree holding
    /// `shapes`.
    pub(super) fn with_shape_tree(
        &mut self,
        ct: &str,
        node: &Node,
        props: BTreeMap<String, Prop>,
        shapes: Vec<Child>,
    ) -> Node {
        // A child that fills a field of the part itself (its timing, its transition) goes
        // to the part; every other child is a shape.
        let part_type = self.registry.type_of(ct);
        let (mut own, shapes): (Vec<Child>, Vec<Child>) =
            shapes.into_iter().partition(|c| match c {
                Child::Node(n) => self.part_own(ct, n),
                Child::Text(_) => false,
            });
        let shapes = self.lift(&shapes);
        self.report_unlaid(ct, &shapes);
        // Measured on masters and layouts only.
        let shapes = if ["p:CT_SlideMaster", "p:CT_SlideLayout"].contains(&ct) {
            self.with_placeholder_bodies(shapes)
        } else {
            shapes
        };
        // Convenience props resolve first, so a `name` or `background` joins `cSld`.
        let mut props = match convenience::expand(ct, &props) {
            Ok(p) => p,
            Err(errors) => {
                for e in errors {
                    self.writer.report(e.at(node));
                }
                convenience::without_conveniences(ct, &props)
            }
        };
        // The transition goes in the form PowerPoint saves it in.
        if let Some(name) = part_type.as_ref().and_then(transition::field)
            && let Some(value) = props.remove(&name)
        {
            if let Some(why) = transition::refused(&value) {
                self.finding(Code::ValueInvalid, node, format!("{name}: {why}"));
            }
            match transition::written(&name, &value) {
                transition::Written::Prop(value) => {
                    props.insert(name, value);
                }
                transition::Written::Alternate(alternate) => own.push(Child::from(alternate)),
            }
        }
        // So does a timing a bookmark starts effects of.
        if let Some(name) = part_type.as_ref().and_then(saved_timing::field)
            && let Some(alternate) = props
                .get(&name)
                .and_then(|value| saved_timing::alternate(&name, value))
        {
            props.remove(&name);
            own.push(Child::from(alternate));
        }
        let mut csld_props = match props.remove("cSld") {
            Some(Prop::Object(o)) => o,
            _ => BTreeMap::new(),
        };
        // The shape tree takes the default props unless the source writes its own
        // (`cSld.spTree`, as an imported deck does).
        let mut tree = Node::new(self.registry.component_name("p:CT_GroupShape"));
        tree.props = match csld_props.remove("spTree") {
            Some(Prop::Object(o)) => o,
            _ => default_shape_tree(),
        };
        tree.children = shapes.into();
        let mut csld = Node::new(self.registry.component_name("p:CT_CommonSlideData"));
        csld.props = csld_props;
        csld.children.push(Child::from(tree));
        let mut out = Node::new(self.registry.component_name(ct));
        out.props = props;
        out.children.push(Child::from(csld));
        out.children.extend(own);
        out.source = node.source.clone();
        // The part stands where its node does: the elements of a slide take their creation
        // ids from their paths below it.
        out.path = node.path.clone();
        out
    }

    /// Takes the bytes of every file a part refers to into the deck, and checks that every
    /// slide a part refers to exists.
    /// A corrected picture the build computes is taken from `bakes` or computed into it.
    pub(super) fn resolve_targets(
        &mut self,
        deck: &mut Deck,
        files: &dyn DocumentFiles,
        bakes: &Bakes,
    ) {
        deck.assets = files.assets();
        // Each target is taken with the part that names it, whose name a finding alone spells.
        let mut targets: Vec<(Named, RelTarget)> = Vec::new();
        let mut add = |part: Named, rels: &[Relationship]| {
            targets.extend(rels.iter().map(|r| (part, r.target.clone())));
        };
        add(Named::Presentation, &deck.presentation_rels);
        for (i, m) in deck.masters.iter().enumerate() {
            add(Named::Master(i), &m.rels);
            add(Named::MasterTheme(i), &m.theme_rels);
            for (j, l) in m.layouts.iter().enumerate() {
                let [own, theme_override] = l.all_rels();
                add(Named::Layout(i, j), own);
                add(Named::LayoutOverride(i, j), theme_override);
            }
        }
        if let Some(nm) = &deck.notes_master {
            add(Named::NotesMaster, &nm.rels);
            add(Named::NotesMasterTheme, &nm.theme_rels);
        }
        for (i, s) in deck.slides.iter().enumerate() {
            let [own, theme_override, comments, notes, notes_override] = s.all_rels();
            add(Named::Slide(i), own);
            add(Named::SlideOverride(i), theme_override);
            add(Named::Comments(i), comments);
            add(Named::Notes(i), notes);
            add(Named::NotesOverride(i), notes_override);
        }
        for (i, d) in deck.diagrams.iter().enumerate() {
            for rels in d.all_rels() {
                add(Named::Diagram(i), rels);
            }
        }
        for c in &deck.charts {
            let [own, shapes, theme_override] = c.all_rels();
            add(Named::Chart, own);
            add(Named::ChartShapes, shapes);
            add(Named::ChartOverride, theme_override);
        }
        for c in &deck.extended_charts {
            let [own, theme_override] = c.all_rels();
            add(Named::ExtendedChart, own);
            add(Named::ChartOverride, theme_override);
        }
        let properties = &deck.presentation_properties_rels;
        add(Named::PresentationProperties, properties);
        add(Named::ViewProperties, &deck.view_properties_rels);
        add(Named::TableStyles, &deck.table_styles_rels);
        add(Named::ThemeVariants, &deck.theme_variant_rels);
        targets.extend(
            deck.document_files
                .values()
                .map(|path| (Named::Package, RelTarget::Asset(path.clone()))),
        );
        for (i, kept) in deck.preserved_parts.iter().enumerate() {
            targets.push((Named::PreservedPart, RelTarget::Asset(kept.name.clone())));
            targets.extend(
                kept.rels
                    .iter()
                    .map(|r| (Named::Preserved(i), r.target.clone())),
            );
        }
        for item in &deck.custom_xml {
            targets.extend(
                std::iter::once(&item.item)
                    .chain(item.properties.iter())
                    .map(|path| (Named::CustomXml, RelTarget::Asset(path.clone()))),
            );
        }
        if let Some(hm) = &deck.handout_master {
            for (part, rels) in [
                (Named::HandoutMaster, &hm.rels),
                (Named::HandoutMasterTheme, &hm.theme_rels),
            ] {
                targets.extend(rels.iter().map(|r| (part, r.target.clone())));
            }
        }
        for (part, target) in targets {
            match target {
                RelTarget::Asset(path) if rels::corrected_from(&path).is_some() => {
                    if let Some((original, corrections)) = rels::corrected_from(&path) {
                        let original = original.to_string();
                        self.put_corrected(deck, files, bakes, &path, &original, &corrections);
                    }
                }
                RelTarget::Asset(path) => match files.put(&path, &mut deck.assets) {
                    Ok(_) => {}
                    Err(AssetError::Unknown(_)) => {
                        let expected = nearest(&path, files.paths(), 5);
                        self.writer.report(
                            Diagnostic::new(
                                Code::AssetMissing,
                                format!("{}: {path} is not in the deck folder", part.name(deck)),
                            )
                            .actual(path.as_str())
                            .expected(expected),
                        );
                    }
                    Err(e) => self.writer.report(
                        Diagnostic::new(Code::AssetMissing, format!("{}: {e}", part.name(deck)))
                            .actual(path.as_str()),
                    ),
                },
                RelTarget::Product(ProductTarget::Unit(key))
                    if !deck.slides.iter().any(|s| s.key == key) =>
                {
                    let keys: Vec<String> = deck.slides.iter().map(|s| s.key.clone()).collect();
                    self.writer.report(
                        Diagnostic::new(
                            Code::ReferenceDangling,
                            format!("{}: no slide has the key {key:?}", part.name(deck)),
                        )
                        .actual(key.as_str())
                        .expected(nearest(
                            &key,
                            keys.iter().map(String::as_str),
                            5,
                        )),
                    );
                }
                _ => {}
            }
        }
    }

    /// A custom show: its name and its slides, as the `p:custShow` props.
    pub(super) fn custom_show(&mut self, node: &Node, index: usize, deck: &Deck) -> Prop {
        let key = format!("customShow:{index}");
        for prop in node.props.keys() {
            if !["name", "slides"].contains(&prop.as_str()) {
                self.unknown_prop(node, &key, "CustomShow", prop);
            }
        }
        let name = self.required_text(node, &key, "name", "CustomShow");
        let mut slides = Vec::new();
        match node.props.get("slides") {
            Some(Prop::List(list)) => {
                for s in list {
                    match s {
                        Prop::String(k) if deck.slides.iter().any(|d| &d.key == k) => {
                            slides.push(object([("rId", Prop::String(format!("slide:{k}")))]));
                        }
                        other => self.finding(
                            Code::ReferenceDangling,
                            node,
                            format!("{key}: no slide has the key {other:?}"),
                        ),
                    }
                }
            }
            _ => self.finding(
                Code::RequiredMissing,
                node,
                format!("{key}: a CustomShow needs slides, a list of slide keys"),
            ),
        }
        object([
            ("name", Prop::String(name)),
            ("id", Prop::Number(index as f64)),
            ("sldLst", object([("sld", Prop::List(slides))])),
        ])
    }
}

/// The part whose relationships name a target, by its place in the deck: what a finding on
/// the target names it.
#[derive(Clone, Copy)]
enum Named {
    Presentation,
    Master(usize),
    MasterTheme(usize),
    Layout(usize, usize),
    LayoutOverride(usize, usize),
    NotesMaster,
    NotesMasterTheme,
    Slide(usize),
    SlideOverride(usize),
    Comments(usize),
    Notes(usize),
    NotesOverride(usize),
    Diagram(usize),
    Chart,
    ChartShapes,
    ChartOverride,
    ExtendedChart,
    PresentationProperties,
    ViewProperties,
    TableStyles,
    ThemeVariants,
    Package,
    PreservedPart,
    Preserved(usize),
    CustomXml,
    HandoutMaster,
    HandoutMasterTheme,
}

impl Named {
    /// The part's name in `deck`.
    fn name(self, deck: &Deck) -> String {
        match self {
            Named::Presentation => "presentation".into(),
            Named::Master(i) => format!("master:{}", deck.masters[i].key),
            Named::MasterTheme(i) => format!("theme:{}", deck.masters[i].key),
            Named::Layout(i, j) => format!("layout:{}", deck.masters[i].layouts[j].key),
            Named::LayoutOverride(i, j) => {
                format!("themeOverride:layout:{}", deck.masters[i].layouts[j].key)
            }
            Named::NotesMaster => "notesMaster".into(),
            Named::NotesMasterTheme => "theme:notesMaster".into(),
            Named::Slide(i) => format!("slide:{}", deck.slides[i].key),
            Named::SlideOverride(i) => format!("themeOverride:slide:{}", deck.slides[i].key),
            Named::Comments(i) => format!("comments:{}", deck.slides[i].key),
            Named::Notes(i) => format!("notes:{}", deck.slides[i].key),
            Named::NotesOverride(i) => format!("themeOverride:notes:{}", deck.slides[i].key),
            Named::Diagram(i) => format!("diagram {i}"),
            Named::Chart => "chart".into(),
            Named::ChartShapes => "a chart's user shapes".into(),
            Named::ChartOverride => "a chart's theme override".into(),
            Named::ExtendedChart => "extended chart".into(),
            Named::PresentationProperties => "presentationProperties".into(),
            Named::ViewProperties => "viewProperties".into(),
            Named::TableStyles => "tableStyles".into(),
            Named::ThemeVariants => "themeVariants".into(),
            Named::Package => "the package".into(),
            Named::PreservedPart => "a preserved part".into(),
            Named::Preserved(i) => deck.preserved_parts[i].name.clone(),
            Named::CustomXml => "the presentation".into(),
            Named::HandoutMaster => "handoutMaster".into(),
            Named::HandoutMasterTheme => "theme:handoutMaster".into(),
        }
    }
}

/// The props of the shape tree a part writes when its source states none: ID 1 and an empty
/// frame, as PowerPoint writes it. An import that finds these leaves them out (R1).
pub(crate) fn default_shape_tree() -> BTreeMap<String, Prop> {
    let zero = || object([("x", Prop::Number(0.0)), ("y", Prop::Number(0.0))]);
    let empty = || object([("cx", Prop::Number(0.0)), ("cy", Prop::Number(0.0))]);
    BTreeMap::from([
        (
            "nvGrpSpPr".to_string(),
            object([(
                "cNvPr",
                object([("id", Prop::Number(1.0)), ("name", "".into())]),
            )]),
        ),
        (
            "grpSpPr".to_string(),
            object([(
                "xfrm",
                object([
                    ("off", zero()),
                    ("ext", empty()),
                    ("chOff", zero()),
                    ("chExt", empty()),
                ]),
            )]),
        ),
    ])
}

impl Registry {
    /// Whether `n`, a child of a part of type `ct`, fills a field of the part itself rather
    /// than standing in its shape tree: a child the part's type takes (its transition), or
    /// alternate content whose branches fill the part's own fields.
    pub(crate) fn part_own(&self, ct: &str, n: &Node) -> bool {
        let Some(ty) = self.type_of(ct) else {
            return false;
        };
        let takes = |component: &str| {
            !typecore_registry::write::targets_for(self, &ty, component).is_empty()
        };
        if n.component == "AlternateContent" {
            let names = prop_names(&ty);
            return n.children.iter().any(|b| match b {
                Child::Node(branch) => {
                    branch
                        .props
                        .keys()
                        .any(|k| k != "requires" && names.iter().any(|(p, _)| p == k))
                        || branch
                            .children
                            .iter()
                            .any(|c| matches!(c, Child::Node(cn) if takes(&cn.component)))
                }
                Child::Text(_) => false,
            });
        }
        takes(&n.component)
    }
}

impl Builder<'_> {
    /// Reports each element among `shapes` (the shape-tree entries of a part of type `ct`) that
    /// only a layout can finish where none reaches it: on a notes page, a notes master or a
    /// handout master, which no layout visits, and inside alternate content, whose branches no
    /// layout addresses. A shape whose sketched path awaits its size ([`sketch_awaits_layout`])
    /// would be written with a custom geometry holding no path, and an authored connector the
    /// build routes ([`awaits_route`]) without a box.
    fn report_unlaid(&mut self, ct: &str, shapes: &[Child]) {
        fn walk(
            (group, connector): (&str, &str),
            laid: bool,
            shapes: &[Child],
            out: &mut Vec<Node>,
        ) {
            for child in shapes {
                let Child::Node(n) = child else { continue };
                let names = (group, connector);
                if n.component == group {
                    walk(names, laid, &n.children, out);
                } else if [ALTERNATE_CONTENT, CHOICE, FALLBACK].contains(&n.component.as_str()) {
                    walk(names, false, &n.children, out);
                } else if !laid
                    && (sketch_awaits_layout(n) || n.component == connector && awaits_route(n))
                {
                    out.push(Node::clone(n));
                }
            }
        }
        let laid = !matches!(
            ct,
            "p:CT_NotesSlide" | "p:CT_NotesMaster" | "p:CT_HandoutMaster"
        );
        let group = self.registry.component_name("p:CT_GroupShape");
        let connector = self.registry.component_name("p:CT_Connector");
        let mut found = Vec::new();
        walk((&group, &connector), laid, shapes, &mut found);
        for node in found {
            let message = if sketch_awaits_layout(&node) {
                "a sketched shape here states its frame, with its height: its sketched path is \
                 written at that size, since no layout sizes a shape on a notes page, a notes or \
                 handout master, or in alternate content"
            } else if self.writer.profile(node.source.as_ref()) == Some(Profile::Authored) {
                "a connector here states its frame: no layout routes it between its shapes on a \
                 notes page, a notes or handout master, or in alternate content"
            } else {
                continue;
            };
            self.finding(Code::RequiredMissing, &node, message.to_owned());
        }
    }
}
