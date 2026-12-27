//! Designs built as samples (`docs/design/component-model.md`, conformance checks and live
//! editing path): [`build_samples`] builds a call of each design of a contract through the
//! authoring build and says what it found, which is the last check of a design's
//! conformance; [`design_preview`] draws one design for a gallery, as a call the author wrote
//! or as the call the gallery would insert.
//!
//! Both build outside the deck's evaluation, on a [`Stage`]: the deck's root with the one
//! slide layout a sample stands on and its master, and none of the deck's slides. No edit of a
//! slide changes what a sample is built from, and the deck's model is not touched.
//!
//! A preview costs its one call however large the deck is. Its build ([`build_beside`]) reads
//! the assets, fonts and records the call and the master name and no module of a slide, and
//! reviews nothing: a design a gallery offers has passed its checks.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ptr;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::DocError;
use typecore_doc::DocumentFaces;
use typecore_doc::FONT_FOLDER;
use typecore_font::AppFonts;
use typecore_layout::Frame;
use typecore_model::assets::{AssetId, DocumentFiles};
use typecore_registry::{Child, Code, Node, Prop, StepName};
use typeslides_doc::{
    DeckModel, Diagnostic, Evaluated, Inventory, Renewed, Severity, build_beside, build_evaluated,
    review_of,
};
use typeslides_registry::contract::SampleSpec;
use typeslides_registry::contract::{
    Check, ComponentContract, DeckComponents, DesignForm, DesignMeta, Failure, Level, SampleRole,
};
use typeslides_registry::variants::{DEFAULT_SLIDE_SIZE, slide_size};
use typeslides_registry::{Registry, hex_sha256};

use crate::beside::Beside;
use crate::calls::{Made, Swapped, made, pinned_config, show_picture, swapped};
use crate::frames::{
    Fills, dressed_as, filling, framed, in_the_corner, nodes, on_stage, standing_in,
};
use crate::pattern_roles::identity;
use crate::patterns::{as_drawn, check_tree_design};
use typecore_lang::QueryError;
use typecore_lang::ast::node_at;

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
    /// The `layout-overflow` warnings: the text the design sets does not fit its box. They do
    /// not fail the check.
    pub overflow: Vec<Diagnostic>,
}

/// What a sample stands on: the deck's root holding the one slide layout and, of its master,
/// what the layout is drawn over. It changes with an edit of the theme, the master or the
/// layout and with no other.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stage {
    root: Node,
    layout: String,
}

/// The string prop `name` of `node`.
fn named<'n>(node: &'n Node, name: &str) -> &'n str {
    match node.props.get(name) {
        Some(Prop::String(s)) => s,
        _ => "",
    }
}

/// The stage of the deck whose evaluated tree is `tree`: on the slide layout `layout`, or, for
/// none, on a blank one, else a title-only one, else the first of the first master.
pub(crate) fn stage(tree: &Node, layout: Option<&str>) -> Result<Stage, QueryError> {
    let layouts: Vec<(&Node, &Node)> = nodes(tree)
        .filter(|m| m.component == "Master")
        .flat_map(|m| {
            nodes(m)
                .filter(|l| l.component == "Layout" && !named(l, "id").is_empty())
                .map(move |l| (m, l))
        })
        .collect();
    let (master, layout) = match layout {
        Some(id) => layouts
            .iter()
            .find(|(_, l)| named(l, "id") == id)
            .ok_or_else(|| QueryError::edit(format!("the deck has no slide layout {id:?}")))?,
        None => ["blank", "titleOnly"]
            .iter()
            .find_map(|want| layouts.iter().find(|(_, l)| named(l, "type") == *want))
            .or_else(|| layouts.first())
            .ok_or_else(|| {
                QueryError::edit("the deck has no slide layout to stand a sample on".to_string())
            })?,
    };
    let holding = |node: &Node, children: Vec<Child>| Node {
        children: children.into(),
        ..node.clone()
    };
    let kept = master
        .children
        .iter()
        .filter(|c| match c {
            Child::Node(n) => n.component != "Layout" || ptr::eq(n.as_ptr(), *layout),
            Child::Text(_) => true,
        })
        .cloned()
        .collect();
    Ok(Stage {
        root: holding(tree, vec![Child::from(holding(master, kept))]),
        layout: named(layout, "id").to_string(),
    })
}

/// The scratch deck of `slides` on `stage`.
fn scratch_tree(stage: &Stage, slides: impl IntoIterator<Item = Node>) -> Evaluated {
    let mut root = stage.root.clone();
    for (i, slide) in slides.into_iter().enumerate() {
        root.children.push(Child::from(
            slide
                .keyed(&slide_key(i))
                .prop("layout", Prop::String(stage.layout.clone())),
        ));
    }
    root.assign_paths();
    Evaluated {
        root,
        diagnostics: Vec::new(),
        renewed: Renewed::whole(),
    }
}

/// What each slide of a scratch deck found.
pub(crate) struct Scratch {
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
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Scratch, Vec<Failure>> {
    let count = calls.len();
    let evaluated = scratch_tree(
        stage,
        calls.into_iter().map(|call| Node::new("Slide").child(call)),
    );
    let built = build_evaluated(&evaluated, files, fonts).map_err(|e| stopped(&e))?;
    let reviewed = {
        let inventory = Inventory::read_with(&built, files, fonts, &mut DocumentFaces::default());
        review_of(&inventory)
    };
    let mut found = built.into_diagnostics();
    found.extend(reviewed);
    let mut deck = Vec::new();
    let mut slides = vec![Vec::new(); count];
    for d in found {
        match slide_of(&d) {
            Some(i) if i < count => slides[i].push(d),
            _ => deck.push(d),
        }
    }
    Ok(Scratch { deck, slides })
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
pub(crate) fn deck_picture(files: &dyn DocumentFiles) -> Option<String> {
    files
        .paths()
        .find(|p| {
            let p = p.to_ascii_lowercase();
            [".png", ".jpg", ".jpeg", ".gif"]
                .iter()
                .any(|e| p.ends_with(e))
        })
        .map(str::to_string)
}

/// The sample call of each design, as the build check makes it.
fn sample_calls(
    registry: &Registry,
    contract: &ComponentContract,
    designs: &[&DesignMeta],
    spec: &SampleSpec,
    settings: &BTreeMap<String, Prop>,
    files: &dyn DocumentFiles,
) -> Result<Vec<Node>, QueryError> {
    let roles: Vec<SampleRole> = contract.roles.iter().map(SampleRole::of_meta).collect();
    designs
        .iter()
        .map(|design| {
            let mut call = registry
                .sample_call(contract, design, spec)
                .map_err(|e| QueryError::edit(format!("{} {}: {e}", contract.id, design.id)))?;
            show_picture(&mut call, &roles, files);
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
/// its evaluated tree, of which only a master is read, and the fonts text is measured in.
#[derive(Clone, Copy)]
pub struct SampleDeck<'a> {
    pub files: &'a dyn DocumentFiles,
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
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewSource {
    /// The call at an element path of the deck as a swap to the design leaves it, with the
    /// settings of the request laid over its own, on a slide of the look of its own: at
    /// `frame`, where the deck draws it now ([`call_frame`](crate::call_frame)), or, for none,
    /// where the call itself says. A design of another component draws what the role mapping
    /// carries to it, filling `frame` along the sides the swapped call fills in the deck.
    Element {
        element: String,
        frame: Option<Frame>,
    },
    /// The call an insert of the design writes ([`new_call`](crate::new_call)), at the size it
    /// stands at in the deck.
    Sample(SampleSpec),
}

/// One design drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignPreview<R> {
    pub component: String,
    pub design: String,
    /// The version of a library design; a design of the deck has none.
    pub version: Option<u32>,
    /// What the caller's draw function made of the design's slide.
    pub drawn: R,
    /// Whether the drawing came from the cache.
    pub cached: bool,
}

/// How often a [`PreviewCache`] went past what it holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreviewWork {
    /// The stages set: one, and one more each time the previews move to another slide layout
    /// or an edit of the theme, the master or the layout changes it.
    pub stages: usize,
    /// The calls built.
    pub built: usize,
}

struct Kept<R> {
    drawn: R,
    /// The files the drawing shows, a picture among them, as they were.
    assets: Vec<(String, AssetId)>,
}

/// What a preview drew, kept by what it was drawn from. A drawing of a call of the deck is
/// kept until the selection is let go ([`release_selection`](Self::release_selection)), a
/// sample's until the previews stand on another stage. The cache holds nothing for a deck's
/// slides, so an edit of a slide leaves it as it is.
pub struct PreviewCache<R> {
    /// What the drawings stand on, with the deck's own font files.
    stage: Option<(Stage, Vec<(String, AssetId)>)>,
    kept: HashMap<String, Kept<R>>,
    selection: HashSet<String>,
    faces: DocumentFaces,
    work: PreviewWork,
}

impl<R> Default for PreviewCache<R> {
    fn default() -> Self {
        PreviewCache {
            stage: None,
            kept: HashMap::new(),
            selection: HashSet::new(),
            faces: DocumentFaces::default(),
            work: PreviewWork::default(),
        }
    }
}

impl<R> PreviewCache<R> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets go of the drawings of calls of the deck, as closing the previews does.
    pub fn release_selection(&mut self) {
        for key in self.selection.drain() {
            self.kept.remove(&key);
        }
    }

    /// How many drawings the cache holds.
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// What the previews drawn through this cache built.
    pub fn work(&self) -> PreviewWork {
        self.work
    }

    /// Stands the previews on `stage`, letting go of every drawing where they stood on another.
    fn stand_on(&mut self, stage: Stage, files: &dyn DocumentFiles) {
        let fonts: Vec<(String, AssetId)> = files
            .paths_under(FONT_FOLDER)
            .filter_map(|path| Some((path.to_string(), files.id(path).ok()?)))
            .collect();
        let on = Some((stage, fonts));
        if self.stage != on {
            self.kept.clear();
            self.selection.clear();
            self.stage = on;
            self.work.stages += 1;
        }
    }
}

/// What a preview draws: `design` of `component` as the call `source` names, with `settings`
/// laid over the call's props, one of no value ([`Prop::Null`]) taken out of them.
#[derive(Clone, Copy)]
pub struct PreviewRequest<'a> {
    pub source: &'a PreviewSource,
    pub component: &'a str,
    pub design: &'a str,
    pub settings: &'a BTreeMap<String, Prop>,
    /// The slide layout a sample stands on, that of the slide shown; for none, the stage of
    /// the checks. A call of the deck stands on its own slide's.
    pub layout: Option<&'a str>,
}

/// The key of a drawing: the design and its version, the call it draws with the versions
/// pinned for it, the slide it stands on and where, and, for a design of the deck, the files
/// its drawing reads.
fn preview_key(made: &Made<'_>, slide: &Node, at: Option<&Frame>) -> String {
    let reads = made.reads.as_ref().map(identity);
    hex_sha256(
        format!(
            "{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{at:?}|{reads:?}",
            made.version(),
            made.call.component,
            made.call.props,
            made.call.children,
            made.pins,
            slide.props,
            slide.children,
        )
        .as_bytes(),
    )
}

/// Draws the design `request` names through `draw`, which makes what the caller shows of the
/// one slide built, or gives the drawing `cache` holds. A library design and one the deck or a
/// kit declares draw alike, at the versions the deck pins or an insert would pin. One preview
/// builds the stage and the one call: nothing of it grows with the deck's slides.
pub fn design_preview<R: Clone>(
    registry: &Registry,
    deck: &SampleDeck<'_>,
    request: &PreviewRequest<'_>,
    cache: &mut PreviewCache<R>,
    draw: &mut dyn FnMut(&Built) -> R,
) -> Result<DesignPreview<R>, QueryError> {
    let SampleDeck { files, tree, .. } = *deck;
    let components = DeckComponents::of_files(registry, files);
    let design = (request.component, request.design);
    let (Swapped { made, fills }, slide, layout, at) = match request.source {
        PreviewSource::Element { element, frame } => {
            let made = swapped(
                registry,
                &components,
                deck,
                element,
                design,
                request.settings,
            )?;
            let slide = node_at(tree, element)
                .map(|node| standing_in(tree, &node.path))
                .and_then(|around| around.into_iter().find(|n| n.component == "Slide"));
            let layout = slide.map(|s| named(s, "layout")).filter(|l| !l.is_empty());
            let own = slide.map_or_else(|| Node::new("Slide"), dressed_as);
            (made, own, layout, frame.as_ref())
        }
        PreviewSource::Sample(spec) => (
            Swapped {
                made: made(registry, &components, deck, design, spec, request.settings)?,
                fills: Fills::BOX,
            },
            Node::new("Slide"),
            request.layout,
            None,
        ),
    };
    cache.stand_on(stage(tree, layout)?, files);
    let answer = |drawn: R, cached: bool| DesignPreview {
        component: request.component.to_string(),
        design: request.design.to_string(),
        version: made.version(),
        drawn,
        cached,
    };
    let key = preview_key(&made, &slide, at);
    if let Some(kept) = cache.kept.get(&key)
        && kept
            .assets
            .iter()
            .all(|(path, id)| files.id(path).is_ok_and(|now| now == *id))
    {
        return Ok(answer(kept.drawn.clone(), true));
    }
    let slide_level = components
        .contract_of(registry, request.component)
        .is_some_and(|c| c.level() == Level::Slide);
    let call = made.call.clone();
    let call = match (request.source, at) {
        (PreviewSource::Sample(_), _) if !slide_level => in_the_corner(
            made.evaluated(registry, call)?,
            slide_size(tree).unwrap_or(DEFAULT_SLIDE_SIZE),
        ),
        (PreviewSource::Element { .. }, Some(frame)) if !slide_level => {
            let call = made.evaluated(registry, filling(call, frame, fills))?;
            framed(call, frame, fills)
        }
        _ => made.evaluated(registry, call)?,
    };
    // A block is drawn alone on the slide's background, its master's shapes left out.
    let slide = match slide_level {
        true => slide,
        false => slide.prop("showMasterSp", Prop::Bool(false)),
    };
    let Some((stage, _)) = &cache.stage else {
        return Err(QueryError::edit("a preview stands on no stage".to_string()));
    };
    let built = built_alone(stage, deck, slide.child(call), &made, &mut cache.faces)?;
    cache.work.built += 1;
    let assets = &DeckModel::of(&built).deck.assets;
    let assets = assets
        .paths()
        .filter_map(|path| Some((path.to_string(), files.id(path).ok()?)))
        .collect();
    let drawn = draw(&built);
    if matches!(request.source, PreviewSource::Element { .. }) {
        cache.selection.insert(key.clone());
    }
    cache.kept.insert(
        key,
        Kept {
            drawn: drawn.clone(),
            assets,
        },
    );
    Ok(answer(drawn, false))
}

/// `slide`, which holds a call of `made`, built alone on `stage` with the versions the call
/// pins laid in the deck's config.
pub(crate) fn built_alone(
    stage: &Stage,
    deck: &SampleDeck<'_>,
    slide: Node,
    made: &Made<'_>,
    faces: &mut DocumentFaces,
) -> Result<Built, QueryError> {
    let config = pinned_config(deck.files, &made.pins)?;
    let own = config.map(|(path, text)| (path.to_string(), text.into_bytes()));
    let beside = Beside::new(deck.files, own.into_iter().collect());
    build_beside(&scratch_tree(stage, [slide]), &beside, deck.fonts, faces).map_err(|e| {
        QueryError::edit(format!(
            "{} {} does not build: {}",
            made.call.component,
            made.by.id(),
            stopped(&e)
                .iter()
                .map(|f| f.message.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        ))
    })
}
