//! Designs built as samples (`docs/design/component-model.md`, conformance checks and live
//! editing path): [`build_samples`] builds a call of each design of a contract through the
//! authoring build and says what it found, which is the last check of a design's
//! conformance; [`design_previews`] draws the same calls for a gallery, from a call the
//! author wrote or from the contract's sample.
//!
//! Both build outside the deck's evaluation. A scratch tree holds the deck's masters (never
//! its slides) and one slide per design with one call on it, and the deck's own files serve
//! assets, fonts and data, so no edit of a slide changes what a sample is built from, the
//! cost of a query is the masters and one slide per design however many slides the deck has,
//! and the deck's model is not touched.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::DocError;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_registry::{Child, Code, Node, Prop, StepName};
use typeslides_doc::{
    Diagnostic, Evaluated, Inventory, Renewed, Severity, build_evaluated, review_of,
};
use typeslides_registry::contract::SampleSpec;
use typeslides_registry::contract::{
    Check, ComponentContract, DESIGN_PROP, DesignForm, DesignMeta, Failure, Level, RoleKind,
};
use typeslides_registry::{Registry, hex_sha256};

use crate::designs::removed_settings;
use crate::patterns::{as_drawn, check_tree_design};
use typecore_lang::QueryError;
use typecore_lang::ast::node_at;

/// The components whose nodes a scratch tree keeps of the deck's root: what a slide is built
/// on, not what it says.
const KEPT: [&str; 3] = ["Master", "NotesMaster", "HandoutMaster"];

/// The margin of the stage a sample call stands on, from every edge of the slide.
const STAGE_INSET: &str = "2cm";

/// The key of the slide of the design at `index`.
fn slide_key(index: usize) -> String {
    format!("design{index}")
}

/// What a sample of one design found.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignBuild {
    pub component: String,
    pub design: String,
    /// The errors of the build, each as the failure of the `build` check carrying the
    /// diagnostic's own code.
    pub failures: Vec<Failure>,
    /// The `layout-overflow` warnings: the text the design sets does not fit its box. A
    /// preview shows them; they do not fail the check.
    pub overflow: Vec<Diagnostic>,
}

/// Where the deck's masters are, with the slide layout a sample stands on.
pub(crate) struct Stage {
    root: Node,
    layout: String,
}

/// The id of the slide layout a sample stands on: a blank one, else a title-only one, else
/// the first of the first master.
fn stage_layout(root: &Node) -> Option<String> {
    let mut layouts = Vec::new();
    for child in &root.children {
        if let Child::Node(master) = child
            && master.component == "Master"
        {
            for l in &master.children {
                if let Child::Node(l) = l
                    && l.component == "Layout"
                    && let Some(Prop::String(id)) = l.props.get("id")
                {
                    let kind = match l.props.get("type") {
                        Some(Prop::String(t)) => t.as_str(),
                        _ => "",
                    };
                    layouts.push((kind.to_string(), id.clone()));
                }
            }
        }
    }
    ["blank", "titleOnly"]
        .iter()
        .find_map(|want| layouts.iter().find(|(k, _)| k == want))
        .or_else(|| layouts.first())
        .map(|(_, id)| id.clone())
}

/// The scratch root of the deck whose evaluated tree is `tree`: its props and masters.
pub(crate) fn stage(tree: &Node, layout: Option<&str>) -> Result<Stage, QueryError> {
    let mut root = Node::new(tree.component.clone());
    root.key = tree.key.clone();
    root.props = tree.props.clone();
    root.children = tree
        .children
        .iter()
        .filter(|c| matches!(c, Child::Node(n) if KEPT.contains(&n.component.as_str())))
        .cloned()
        .collect();
    let layout = match layout {
        Some(id) => id.to_string(),
        None => stage_layout(&root).ok_or_else(|| {
            QueryError::edit("the deck has no slide layout to stand a sample on".to_string())
        })?,
    };
    Ok(Stage { root, layout })
}

/// A hash of what the deck's slides stand on: the scratch root. It changes with an edit of a
/// theme or a master and with nothing else.
fn stage_hash(stage: &Stage) -> String {
    hex_sha256(format!("{:?}|{}", stage.root, stage.layout).as_bytes())
}

/// `call` on a stage that fills the slide but for its margin.
pub(crate) fn on_stage(mut call: Node) -> Node {
    call.props.remove("frame");
    call.props
        .insert("position".into(), Prop::String("absolute".into()));
    call.props
        .insert("inset".into(), Prop::String(STAGE_INSET.into()));
    call
}

/// The built scratch deck, one slide per call, and what each slide found.
pub(crate) struct Scratch {
    built: Built,
    /// The build's findings that belong to no slide: a master's, a theme's.
    pub(crate) deck: Vec<Diagnostic>,
    /// The findings of the slide at each index.
    pub(crate) slides: Vec<Vec<Diagnostic>>,
}

/// Builds `calls`, one per slide of a scratch deck on `stage`, and reviews the result as the
/// authoring check does. A build that stops is the errors it stopped with.
pub(crate) fn build_scratch(
    stage: &Stage,
    calls: Vec<Node>,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Scratch, Vec<Failure>> {
    let mut root = stage.root.clone();
    let count = calls.len();
    for (i, call) in calls.into_iter().enumerate() {
        root.children.push(Child::from(
            Node::new("Slide")
                .keyed(&slide_key(i))
                .prop("layout", Prop::String(stage.layout.clone()))
                .child(call),
        ));
    }
    root.assign_paths();
    let evaluated = Evaluated {
        root,
        diagnostics: Vec::new(),
        renewed: Renewed::whole(),
    };
    let built = build_evaluated(&evaluated, files, fonts).map_err(|e| stopped(&e))?;
    let mut found = built.diagnostics.clone();
    {
        let inventory = Inventory::read_with(&built, files, fonts, &mut DocumentFaces::default());
        found.extend(review_of(&inventory));
    }
    let mut deck = Vec::new();
    let mut slides = vec![Vec::new(); count];
    for d in found {
        match slide_of(&d) {
            Some(i) if i < count => slides[i].push(d),
            _ => deck.push(d),
        }
    }
    Ok(Scratch {
        built,
        deck,
        slides,
    })
}

/// The index of the scratch slide a diagnostic is about.
fn slide_of(d: &Diagnostic) -> Option<usize> {
    let element = d.element.as_ref()?;
    element.path.0.iter().find_map(|step| match &step.name {
        StepName::Key(k) if step.component == "Slide" => {
            k.strip_prefix("design")?.parse::<usize>().ok()
        }
        _ => None,
    })
}

/// The failures of a build that stopped: its coded errors, or, for a stop with no code, the
/// stop itself.
fn stopped(e: &DocError) -> Vec<Failure> {
    let coded = errors(&e.diagnostics());
    if coded.is_empty() {
        vec![Failure {
            check: Check::Build,
            message: e.to_string(),
            code: None,
        }]
    } else {
        coded
    }
}

pub(crate) fn errors(found: &[Diagnostic]) -> Vec<Failure> {
    found
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| Failure {
            check: Check::Build,
            message: d.message.clone(),
            code: Some(d.code),
        })
        .collect()
}

fn overflows(found: &[Diagnostic]) -> Vec<Diagnostic> {
    found
        .iter()
        .filter(|d| d.code == Code::LayoutOverflow)
        .cloned()
        .collect()
}

/// The designs of `contract` a query names, or all of them in the registry's order.
fn designs_of(
    registry: &Registry,
    contract: &ComponentContract,
    names: &[&str],
) -> Result<Vec<&'static DesignMeta>, QueryError> {
    if names.is_empty() {
        return Ok(registry.designs(contract.id));
    }
    names
        .iter()
        .map(|name| {
            registry.design(contract.id, name).ok_or_else(|| {
                let ids: Vec<&str> = registry.designs(contract.id).iter().map(|d| d.id).collect();
                QueryError::edit(format!(
                    "{} has no design {name:?}: its designs are {}",
                    contract.id,
                    ids.join(", ")
                ))
            })
        })
        .collect()
}

fn contract_of(
    registry: &Registry,
    component: &str,
) -> Result<&'static ComponentContract, QueryError> {
    registry
        .contract(component)
        .ok_or_else(|| QueryError::edit(format!("{component} is no component with a contract")))
}

/// The picture a sample's picture role shows: the first of the deck folder.
pub(crate) fn deck_picture(files: &Files) -> Option<String> {
    files
        .keys()
        .find(|p| {
            let p = p.to_ascii_lowercase();
            [".png", ".jpg", ".jpeg", ".gif"]
                .iter()
                .any(|e| p.ends_with(e))
        })
        .cloned()
}

/// The sample call of each design, as the build check and the sample previews make it.
fn sample_calls(
    registry: &Registry,
    contract: &ComponentContract,
    designs: &[&DesignMeta],
    spec: &SampleSpec,
    settings: &BTreeMap<String, Prop>,
    files: &Files,
) -> Result<Vec<Node>, QueryError> {
    let picture = deck_picture(files);
    designs
        .iter()
        .map(|design| {
            let mut call = registry
                .sample_call(contract, design, spec)
                .map_err(|e| QueryError::edit(format!("{} {}: {e}", contract.id, design.id)))?;
            if let Some(path) = &picture {
                for role in contract
                    .roles
                    .iter()
                    .filter(|r| r.kind == RoleKind::Picture)
                {
                    if call.props.contains_key(role.name) {
                        call.props
                            .insert(role.name.to_string(), Prop::String(path.clone()));
                    }
                }
            }
            call.props
                .extend(settings.iter().map(|(k, v)| (k.clone(), v.clone())));
            // A slide pattern fills the slide itself: it takes no place on the stage.
            let call = match contract.level {
                Level::Slide => call,
                Level::Block => on_stage(call),
            };
            as_drawn(registry, contract, design, call)
        })
        .collect()
}

/// The deck a sample or a preview stands on: its files, which serve assets, fonts and data,
/// its evaluated tree, of which only the masters are read, and the fonts text is measured in.
#[derive(Clone, Copy)]
pub struct SampleDeck<'a> {
    pub files: &'a Files,
    pub tree: &'a Node,
    pub fonts: Option<&'a Arc<AppFonts>>,
}

/// The last conformance check of the designs of `component` (all of them where `designs` is
/// empty): a call of each, holding `spec`, built on the deck's masters through the authoring
/// build. An error of the build fails the design with the error's own code; text that does
/// not fit its box comes back as an overflow warning. `settings` are laid over each call's
/// props.
pub fn build_samples(
    registry: &Registry,
    deck: &SampleDeck<'_>,
    component: &str,
    designs: &[&str],
    spec: &SampleSpec,
    settings: &BTreeMap<String, Prop>,
) -> Result<Vec<DesignBuild>, QueryError> {
    let contract = contract_of(registry, component)?;
    let designs = designs_of(registry, contract, designs)?;
    let calls = sample_calls(registry, contract, &designs, spec, settings, deck.files)?;
    let stage = stage(deck.tree, None)?;
    let scratch = match build_scratch(&stage, calls, deck.files, deck.fonts) {
        Ok(s) => s,
        Err(failures) => {
            return Ok(designs
                .iter()
                .map(|d| DesignBuild {
                    component: component.to_string(),
                    design: d.id.to_string(),
                    failures: failures.clone(),
                    overflow: Vec::new(),
                })
                .collect());
        }
    };
    Ok(designs
        .iter()
        .enumerate()
        .map(|(i, d)| DesignBuild {
            component: component.to_string(),
            design: d.id.to_string(),
            failures: errors(&scratch.deck)
                .into_iter()
                .chain(errors(&scratch.slides[i]))
                .collect(),
            overflow: overflows(&scratch.slides[i]),
        })
        .collect())
}

/// Every conformance check of `design` of `component` as the diagnostics `validate` and
/// `apply_edit` report for a design file: the registry's checks of what the design draws, then
/// the sample's authoring build. A failure is `library-invalid` with the check's name as the
/// value found, or, for an error of the build, the error's own code. A design that conforms
/// gives none.
pub fn design_diagnostics(
    registry: &Registry,
    deck: &SampleDeck<'_>,
    component: &str,
    design: &DesignMeta,
) -> Result<Vec<Diagnostic>, QueryError> {
    let contract = contract_of(registry, component)?;
    // A tree design is drawn by the JSX runtime, which the registry does not run.
    let tree = matches!(
        registry
            .design_drawing(contract.id, design.id)
            .map(|d| d.form),
        Some(DesignForm::Tree { .. })
    );
    let mut failures = if tree {
        check_tree_design(registry, contract, design)
    } else {
        registry.check_design(contract, design)
    };
    // A design the registry cannot expand has no sample to build: its failure says why.
    if failures.is_empty() {
        let calls = sample_calls(
            registry,
            contract,
            &[design],
            &SampleSpec::default(),
            &BTreeMap::new(),
            deck.files,
        )?;
        let stage = stage(deck.tree, None)?;
        match build_scratch(&stage, calls, deck.files, deck.fonts) {
            Ok(scratch) => failures.extend(
                errors(&scratch.deck)
                    .into_iter()
                    .chain(errors(&scratch.slides[0])),
            ),
            Err(stopped) => failures.extend(stopped),
        }
    }
    Ok(failures.iter().map(|f| f.diagnostic(design)).collect())
}

/// What a preview draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewSource {
    /// The call at an element path of the deck: its content and settings, with the settings
    /// of [`design_previews`] laid over its own.
    Element { element: String },
    /// The contract's sample.
    Sample(SampleSpec),
}

/// One design drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignPreview<R> {
    pub component: String,
    pub design: String,
    pub version: u32,
    /// What the caller's draw function made of the design's slide.
    pub drawn: R,
    /// The text that does not fit its box, as the sample build found it.
    pub overflow: Vec<Diagnostic>,
    /// Whether the drawing came from the cache.
    pub cached: bool,
}

/// What a preview drew, kept by what it was drawn from. A drawing of a selected call is kept
/// until the selection is let go ([`release_selection`](Self::release_selection)); a drawing
/// of a contract's sample until a theme or a master changes. The cache holds nothing for a
/// deck's slides, so an edit of a slide leaves it as it is.
pub struct PreviewCache<R> {
    /// The hash of the masters the entries were drawn on.
    stage: String,
    entries: HashMap<String, (R, Vec<Diagnostic>)>,
    selection: HashSet<String>,
}

impl<R> Default for PreviewCache<R> {
    fn default() -> Self {
        PreviewCache {
            stage: String::new(),
            entries: HashMap::new(),
            selection: HashSet::new(),
        }
    }
}

impl<R> PreviewCache<R> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets go of the drawings of selected calls, as closing the previews does.
    pub fn release_selection(&mut self) {
        for key in self.selection.drain() {
            self.entries.remove(&key);
        }
    }

    /// How many drawings the cache holds.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The key of a drawing: the design and its version, the hash of what it was drawn from, the
/// settings laid over it and the masters it stands on.
fn preview_key(design: &DesignMeta, from: &str, settings: &str, stage: &str) -> String {
    hex_sha256(
        format!(
            "{}/{}@{}|{from}|{settings}|{stage}",
            design.component, design.id, design.version
        )
        .as_bytes(),
    )
}

/// What a preview draws: each design of `component` (all of them where `designs` is empty) as
/// the call `source` names, with `settings` laid over the call's props.
#[derive(Clone, Copy)]
pub struct PreviewRequest<'a> {
    pub source: &'a PreviewSource,
    pub component: &'a str,
    pub designs: &'a [&'a str],
    pub settings: &'a BTreeMap<String, Prop>,
}

/// Draws the designs `request` names through `draw`, which makes
/// what the caller shows of the built slide at the given index (a display list). Drawings
/// already in `cache` are not built again; the designs that are not are built together as the
/// slides of one scratch deck. `tree` is the deck's evaluated tree, of which only the masters
/// are read, so a query costs the masters and one slide per design.
pub fn design_previews<R: Clone>(
    registry: &Registry,
    deck: &SampleDeck<'_>,
    request: &PreviewRequest<'_>,
    cache: &mut PreviewCache<R>,
    draw: &mut dyn FnMut(&Built, usize) -> R,
) -> Result<Vec<DesignPreview<R>>, QueryError> {
    let SampleDeck { files, tree, fonts } = *deck;
    let PreviewRequest {
        source,
        component,
        designs,
        settings,
    } = *request;
    let contract = contract_of(registry, component)?;
    let designs = designs_of(registry, contract, designs)?;
    let (layout, call) = match source {
        PreviewSource::Element { element } => {
            let node = node_at(tree, element).ok_or_else(|| QueryError::NoElement {
                element: element.clone(),
            })?;
            if node.component != contract.id
                && registry.contract_of_tag(&node.component).map(|c| c.id) != Some(contract.id)
            {
                return Err(QueryError::edit(format!(
                    "{element}: <{}> is no call of {}",
                    node.component, contract.id
                )));
            }
            (slide_layout(tree, node), Some(node))
        }
        PreviewSource::Sample(_) => (None, None),
    };
    let stage = stage(tree, layout.as_deref())?;
    let on = stage_hash(&stage);
    if cache.stage != on {
        cache.entries.clear();
        cache.selection.clear();
        cache.stage = on.clone();
    }
    let settings_text = format!("{settings:?}");
    let from = match (source, call) {
        (PreviewSource::Element { .. }, Some(node)) => {
            format!("{:?}|{:?}|{:?}", node.component, node.props, node.children)
        }
        (PreviewSource::Sample(spec), _) => format!("sample|{spec:?}"),
        (PreviewSource::Element { .. }, None) => String::new(),
    };
    let selected = matches!(source, PreviewSource::Element { .. });
    let keys: Vec<String> = designs
        .iter()
        .map(|d| preview_key(d, &from, &settings_text, &on))
        .collect();
    let missing: Vec<usize> = (0..designs.len())
        .filter(|i| !cache.entries.contains_key(&keys[*i]))
        .collect();
    if !missing.is_empty() {
        let wanted: Vec<&'static DesignMeta> = missing.iter().map(|i| designs[*i]).collect();
        let calls = match (source, call) {
            (PreviewSource::Sample(spec), _) => {
                sample_calls(registry, contract, &wanted, spec, settings, files)?
            }
            (PreviewSource::Element { .. }, Some(node)) => wanted
                .iter()
                .map(|d| {
                    let mut c = node.clone();
                    // As a swap would leave the call: the design settings the design does
                    // not take are gone.
                    if let Some((_, current)) = registry.call_design(node) {
                        for prop in removed_settings(registry, contract, current, d, node) {
                            c.props.remove(&prop);
                        }
                    }
                    c.component = contract.id.to_string();
                    c.props
                        .insert(DESIGN_PROP.into(), Prop::String(d.id.to_string()));
                    c.props
                        .extend(settings.iter().map(|(k, v)| (k.clone(), v.clone())));
                    as_drawn(registry, contract, d, c)
                })
                .collect::<Result<_, _>>()?,
            (PreviewSource::Element { .. }, None) => Vec::new(),
        };
        let scratch = build_scratch(&stage, calls, files, fonts).map_err(|failures| {
            QueryError::edit(format!(
                "the preview does not build: {}",
                failures
                    .iter()
                    .map(|f| f.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            ))
        })?;
        for (n, i) in missing.iter().enumerate() {
            let drawn = draw(&scratch.built, n);
            cache
                .entries
                .insert(keys[*i].clone(), (drawn, overflows(&scratch.slides[n])));
            if selected {
                cache.selection.insert(keys[*i].clone());
            }
        }
    }
    Ok(designs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let (drawn, overflow) = cache.entries[&keys[i]].clone();
            DesignPreview {
                component: component.to_string(),
                design: d.id.to_string(),
                version: d.version,
                drawn,
                overflow,
                cached: !missing.contains(&i),
            }
        })
        .collect())
}

/// The `layout` of the slide `node` stands on in `tree`: the slide is among the ancestors of
/// the node, which a section may wrap.
fn slide_layout(tree: &Node, node: &Node) -> Option<String> {
    let under = |n: &Node| {
        node.path.0.len() > n.path.0.len() && node.path.0[..n.path.0.len()] == n.path.0[..]
    };
    if !under(tree) {
        return None;
    }
    if tree.component == "Slide" {
        return match tree.props.get("layout") {
            Some(Prop::String(id)) => Some(id.clone()),
            _ => None,
        };
    }
    tree.children.iter().find_map(|c| match c {
        Child::Node(n) => slide_layout(n, node),
        Child::Text(_) => None,
    })
}
