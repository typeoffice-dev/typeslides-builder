//! The lint rules of the authored profile that read the evaluated tree with the built deck
//! (`docs/design/agent-authoring.md`, lint profiles): `library-first`, which offers the
//! library call a tree of registered components expands from, and `theme-colour`, which
//! reports a hex color equal to a color of the theme its part follows (`hex-theme`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use typecore_model::schema::a;
use typecore_registry::steps::yield_now;
use typecore_registry::{
    Applicability, Child, Code, Diagnostic, ElementPath, Fix, Node, PathMap, Profile, Profiles,
    Prop, SourceEdit,
};

use crate::fix_kinds::WRITE_COMPONENT;
use typeslides_model::deck::Deck;
use typeslides_registry::meta::{PropSource, TsType};
use typeslides_registry::{Registry, SlideMemo};

use crate::config::DeckConfig;

mod anew;

/// The share of the basic form's printed size under which `library-first` offers its fix,
/// when the deck config states none.
const LIBRARY_FIRST_RESIDUE: f64 = 0.5;

/// The share `config` states, or the one that stands where it states none.
fn library_first_residue(config: &DeckConfig) -> f64 {
    config
        .lint
        .library_first_residue
        .map_or(LIBRARY_FIRST_RESIDUE, |r| r.0)
}

/// The tree lint of every element of `root` written in an authored module.
/// With `memo`, `library-first` takes from it what it found under each grandchild of the
/// root the registry's build found written as the build before wrote it. Run in steps
/// (`typecore_registry::steps`): it yields after each slide a rule reads anew.
pub(crate) async fn tree_lints(
    root: &Node,
    deck: &Deck,
    profiles: &Profiles,
    config: &DeckConfig,
    memo: Option<(&mut LintMemo, &SlideMemo)>,
) -> Vec<Diagnostic> {
    let registry = Registry::shared();
    let ratio = library_first_residue(config);
    let mut out = Vec::new();
    let mut hex = Vec::new();
    match memo {
        Some((memo, slides)) => {
            let holds =
                memo.build + 1 == slides.builds() && memo.profiles.as_ref() == Some(profiles);
            hex_theme(
                root,
                deck,
                profiles,
                Some((&mut memo.hex, slides, holds)),
                &mut hex,
            )
            .await;
            library_first_reusing(registry, root, profiles, ratio, memo, slides, &mut out).await;
        }
        None => {
            library_first(registry, root, profiles, ratio, &mut out);
            hex_theme(root, deck, profiles, None, &mut hex).await;
        }
    }
    out.append(&mut hex);
    out
}

/// What `hex-theme` found under each child of the root of the last tree it read, with the
/// masters whose theme colors it read and those colors: taken again for a child the registry's
/// build found written the same that reads the same colors. The entries stand in the order of
/// the root's element children, where the registry's build finds each child's
/// ([`SlideMemo::child_from`]).
///
/// Bound: one entry per child of the last tree's root.
#[derive(Debug, Clone, Default)]
struct HexMemo {
    children: Vec<Option<HexChild>>,
    /// Each master's colors, as the last build read them.
    masters: Option<Vec<ThemeColors>>,
    /// Each master's layout keys, as the last build read them: a slide follows the master by
    /// the layout key it names.
    layouts: Option<Vec<Vec<String>>>,
}

/// What `hex-theme` found of one child of the root: of the master or the slide it is, or of
/// each slide of a section, in order.
#[derive(Debug, Clone)]
struct HexChild {
    reads: Vec<HexRead>,
}

/// What `hex-theme` found of one master or slide, with the master it follows, where it follows
/// one, and that master's colors.
#[derive(Debug, Clone, Default)]
struct HexRead {
    master: Option<usize>,
    colors: Option<ThemeColors>,
    found: Vec<Diagnostic>,
}

impl HexChild {
    /// The findings, in order.
    fn found(&self) -> impl Iterator<Item = &Diagnostic> {
        self.reads.iter().flat_map(|read| &read.found)
    }
}

impl HexRead {
    /// What the rule finds of `node`, a master or a slide that follows `master`, where the
    /// masters' colors are `colors`.
    fn of(
        node: &Node,
        master: Option<usize>,
        colors: &[ThemeColors],
        profiles: &Profiles,
    ) -> HexRead {
        let Some(slots) = master.and_then(|m| colors.get(m)) else {
            return HexRead::default();
        };
        let mut found = Vec::new();
        hex_in(node, slots, profiles, &mut found);
        HexRead {
            master,
            colors: Some(Arc::clone(slots)),
            found,
        }
    }
}

/// A theme's color slots that hold a plain RGB color ([`theme_colors`]).
type ThemeColors = Arc<[(&'static str, String)]>;

/// What `library-first` found under each grandchild of the root of the last tree it read,
/// for the next build to take where the registry's build found the grandchild written the
/// same, positions included ([`SlideMemo::unchanged`]). The rule reads the node, the
/// modules' profiles and the residue threshold alone; the entries hold for the registry
/// build right after the one they were found in, with the same profiles and threshold, and
/// stand in the order of the root's element children ([`SlideMemo::child_from`]).
///
/// Bound: one entry per grandchild of the last tree's root, grouped by child.
#[derive(Debug, Clone, Default)]
pub(crate) struct LintMemo {
    /// The registry build the entries were found in ([`SlideMemo::builds`]).
    build: u64,
    profiles: Option<Profiles>,
    ratio: f64,
    /// By the element children of the root, in order: what each and each of its
    /// grandchildren gave.
    kept: Vec<Option<LintedChild>>,
    hex: HexMemo,
    /// Grandchildren linted so far; the others' findings were taken.
    pub(crate) linted: u64,
    /// The syntax lint of each module, by its content.
    modules: ModuleLints,
}

impl LintMemo {
    /// A memo of its own that holds what this one holds and has linted nothing yet.
    pub(crate) fn fork(&self) -> Self {
        let mut fork = self.clone();
        fork.linted = 0;
        fork.modules.linted = 0;
        fork
    }

    /// The syntax lint of the modules the last build read.
    pub(crate) fn modules(&mut self) -> &mut ModuleLints {
        &mut self.modules
    }

    /// Modules whose syntax lint ran so far.
    pub(crate) fn modules_linted(&self) -> u64 {
        self.modules.linted
    }
}

/// What `library-first` found of a child of the root and under each of its grandchildren, in
/// order, with the grandchild's path, and the last build that met it.
#[derive(Debug, Clone)]
struct LintedChild {
    own: Vec<Diagnostic>,
    found: Vec<(ElementPath, Vec<Diagnostic>)>,
}

/// The syntax lint of each module (`typeslides_author::lint`) by path, with the text it was
/// found in: the lint reads the path and the text alone.
///
/// Bound: one entry per module of the last build, with its text.
#[derive(Debug, Clone, Default)]
pub(crate) struct ModuleLints {
    by_path: HashMap<String, KeptLint>,
    /// The modules the next build is told are unchanged, all of them but these.
    pub(crate) unchanged: Option<BTreeSet<String>>,
    /// The builds so far, which tells the build in progress.
    generation: u64,
    /// Modules linted so far; the others' findings were taken.
    pub(crate) linted: u64,
}

/// One module's syntax lint: the text it was found in, the findings, the last build that met
/// it.
#[derive(Debug, Clone)]
struct KeptLint {
    text: String,
    found: Vec<Diagnostic>,
    seen: u64,
}

impl ModuleLints {
    /// Starts a build.
    pub(crate) fn start(&mut self) {
        self.generation += 1;
    }

    /// What the module at `path` gave in the last build, where the build is told it is
    /// unchanged.
    pub(crate) fn taken(&mut self, path: &str) -> Option<&[Diagnostic]> {
        if self.unchanged.as_ref()?.contains(path) {
            return None;
        }
        let kept = self.by_path.get_mut(path)?;
        kept.seen = self.generation;
        Some(&kept.found)
    }

    /// The lint of `text` at `path`, from what this holds where the text is the same.
    pub(crate) fn lint(&mut self, path: &str, text: &str) -> Vec<Diagnostic> {
        let generation = self.generation;
        if let Some(kept) = self.by_path.get_mut(path)
            && kept.text == text
        {
            kept.seen = generation;
            return kept.found.clone();
        }
        self.linted += 1;
        let found = typeslides_author::lint(path, text);
        self.by_path.insert(
            path.to_string(),
            KeptLint {
                text: text.to_string(),
                found: found.clone(),
                seen: generation,
            },
        );
        found
    }

    /// Ends a build: a module it did not meet is dropped.
    pub(crate) fn finish(&mut self) {
        let generation = self.generation;
        self.by_path.retain(|_, k| k.seen == generation);
    }
}

async fn library_first_reusing(
    registry: &Registry,
    root: &Node,
    profiles: &Profiles,
    ratio: f64,
    memo: &mut LintMemo,
    slides: &SlideMemo,
    out: &mut Vec<Diagnostic>,
) {
    let holds = memo.build + 1 == slides.builds()
        && memo.profiles.as_ref() == Some(profiles)
        && memo.ratio.to_bits() == ratio.to_bits();
    if !holds {
        memo.kept.clear();
    }
    let now = slides.builds();
    library_first_own(registry, root, profiles, ratio, out);
    let mut before = std::mem::take(&mut memo.kept);
    let mut next = Vec::with_capacity(before.len());
    for (at, child) in children(root).enumerate() {
        let kept = slides
            .child_from(at)
            .and_then(|from| before.get_mut(from))
            .and_then(Option::take);
        // A child written as before gives what it and its grandchildren gave, in place.
        if slides.unchanged_child(at)
            && let Some(kept) = kept
        {
            out.extend(kept.own.iter().cloned());
            for (_, found) in &kept.found {
                out.extend(found.iter().cloned());
            }
            next.push(Some(kept));
            continue;
        }
        let mut own = Vec::new();
        library_first_own(registry, child, profiles, ratio, &mut own);
        out.extend(own.iter().cloned());
        let mut earlier: PathMap<Vec<Diagnostic>> = kept
            .map(|k| k.found.into_iter().collect())
            .unwrap_or_default();
        let mut found_all = Vec::new();
        for grandchild in children(child) {
            let found = match earlier.remove(&grandchild.path) {
                Some(found) if slides.unchanged(&grandchild.path) => found,
                _ => {
                    memo.linted += 1;
                    let mut found = Vec::new();
                    library_first(registry, grandchild, profiles, ratio, &mut found);
                    yield_now().await;
                    found
                }
            };
            out.extend(found.iter().cloned());
            found_all.push((grandchild.path.clone(), found));
        }
        next.push(Some(LintedChild {
            own,
            found: found_all,
        }));
    }
    memo.kept = next;
    memo.build = now;
    memo.profiles = Some(profiles.clone());
    memo.ratio = ratio;
}

fn authored(node: &Node, profiles: &Profiles) -> bool {
    profiles.at(node.source.as_ref()) == Some(Profile::Authored)
}

fn children(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

// library-first

/// The props of a library call its record declares.
fn declared(registry: &Registry, component: &str) -> Vec<&'static str> {
    match registry.meta(component).map(|m| m.props) {
        Some(
            PropSource::Declared(props)
            | PropSource::DeclaredOver {
                declared: props, ..
            },
        ) => props.iter().map(|p| p.name).collect(),
        _ => Vec::new(),
    }
}

fn library_first(
    registry: &Registry,
    node: &Node,
    profiles: &Profiles,
    ratio: f64,
    out: &mut Vec<Diagnostic>,
) {
    library_first_own(registry, node, profiles, ratio, out);
    for child in children(node) {
        library_first(registry, child, profiles, ratio, out);
    }
}

/// `library-first` for `node` itself.
fn library_first_own(
    registry: &Registry,
    node: &Node,
    profiles: &Profiles,
    ratio: f64,
    out: &mut Vec<Diagnostic>,
) {
    if authored(node, profiles)
        && !registry.is_library(&node.component)
        && let Some(call) = registry.raise(node)
    {
        let mut d = Diagnostic::new(
            Code::LintLibraryFirst,
            format!(
                "<{}> is what <{}> expands to: write the library component",
                node.component, call.component
            ),
        )
        .expected([call.component.as_str()])
        .at(node);
        if within_residue(registry, node, &call, ratio)
            && let Some(source) = &node.source
            && (source.end_line, source.end_column) > (source.line, source.column)
        {
            d = d.fix(Fix::new(
                WRITE_COMPONENT,
                &[("component", &call.component)],
                vec![SourceEdit {
                    file: source.file.clone(),
                    line: source.line,
                    column: source.column,
                    end_line: source.end_line,
                    end_column: source.end_column,
                    text: typeslides_author::print_element(&call),
                    create: false,
                    delete: false,
                }],
                Applicability::MaybeIncorrect,
            ));
        }
        out.push(d);
    }
}

/// The residue a library call carries beyond what its expansion writes: its schema props
/// merged over the expansion (`shape`, and a table's `cells` by row and cell) and every prop
/// its record does not declare.
pub(crate) fn residue_of(registry: &Registry, call: &Node) -> BTreeMap<String, Prop> {
    let names = declared(registry, &call.component);
    let residue: Vec<&str> = match registry.meta(&call.component).map(|m| m.props) {
        Some(
            PropSource::Declared(props)
            | PropSource::DeclaredOver {
                declared: props, ..
            },
        ) => props
            .iter()
            .filter(|p| matches!(p.ts, TsType::Residue(_) | TsType::Name("DataTableCells")))
            .map(|p| p.name)
            .collect(),
        _ => Vec::new(),
    };
    call.props
        .iter()
        .filter(|(k, _)| residue.contains(&k.as_str()) || !names.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Whether a residue value writes the whole of what the expansion writes there: every key
/// of an object, each one whole in turn; a value that is no object replaces what it meets.
fn rewrites_whole(residue: &Prop, written: &Prop) -> bool {
    match (residue, written) {
        (Prop::Object(r), Prop::Object(w)) => {
            !w.is_empty()
                && w.iter()
                    .all(|(k, wv)| r.get(k).is_some_and(|rv| rewrites_whole(rv, wv)))
        }
        _ => true,
    }
}

/// Whether a library call raised from `basic` stays within the residue threshold
/// (`docs/design/import-restructuring.md`, 「잔여 처리」): its residue prints shorter than
/// `ratio` of the basic form, and it replaces no schema container the expansion writes
/// whole (a chart's `plotArea`).
pub(crate) fn within_residue(registry: &Registry, basic: &Node, call: &Node, ratio: f64) -> bool {
    let residue = residue_of(registry, call);
    let basic_size = typeslides_author::print_element(basic).len();
    let residue_size = typeslides_author::print_attributes(&residue).len();
    if (residue_size as f64) >= ratio * basic_size as f64 {
        return false;
    }
    let Some(Prop::Object(over)) = residue.get("shape") else {
        return true;
    };
    let mut bare = call.clone();
    bare.props.remove("shape");
    let Ok(written) = registry.expand(&bare) else {
        return false;
    };
    let written = registry.normalized(&written).props;
    !over.iter().any(|(k, v)| match (v, written.get(k)) {
        (Prop::Object(_), Some(w @ Prop::Object(_))) => rewrites_whole(v, w),
        _ => false,
    })
}

// theme-colour

/// A theme's color slots that hold a plain RGB color, with that color in upper case.
pub(crate) fn theme_colors(theme: &a::OfficeStyleSheet) -> Vec<(&'static str, String)> {
    let Some(scheme) = theme
        .theme_elements
        .as_deref()
        .and_then(|t| t.clr_scheme.as_deref())
    else {
        return Vec::new();
    };
    let slots: [(&'static str, &Option<Box<a::Color2>>); 12] = [
        ("dk1", &scheme.dk1),
        ("lt1", &scheme.lt1),
        ("dk2", &scheme.dk2),
        ("lt2", &scheme.lt2),
        ("accent1", &scheme.accent1),
        ("accent2", &scheme.accent2),
        ("accent3", &scheme.accent3),
        ("accent4", &scheme.accent4),
        ("accent5", &scheme.accent5),
        ("accent6", &scheme.accent6),
        ("hlink", &scheme.hlink),
        ("folHlink", &scheme.fol_hlink),
    ];
    slots
        .into_iter()
        .filter_map(|(slot, color)| {
            let hex = match color.as_deref()?.choice.as_ref()? {
                a::Color2ChoiceChoice::SrgbClr(c) => c.val.as_ref().map(|v| v.to_string())?,
                a::Color2ChoiceChoice::SysClr(c) => c.last_clr.as_ref().map(|v| v.to_string())?,
                _ => return None,
            };
            Some((slot, hex.to_uppercase()))
        })
        .collect()
}

/// Every hex color a prop value states, with the top-level prop it is under: a `#RRGGBB`
/// string or an `srgbClr` object's `val`.
pub fn hex_colors(value: &Prop, out: &mut Vec<String>) {
    match value {
        Prop::String(s) => {
            if let Some(hex) = s.strip_prefix('#')
                && hex.len() == 6
                && hex.chars().all(|c| c.is_ascii_hexdigit())
            {
                out.push(hex.to_uppercase());
            }
        }
        Prop::Object(o) => {
            if let Some(Prop::Object(srgb)) = o.get("srgbClr")
                && let Some(Prop::String(v)) = srgb.get("val")
                && v.len() == 6
                && v.chars().all(|c| c.is_ascii_hexdigit())
            {
                out.push(v.to_uppercase());
            }
            for (k, v) in o {
                if k != "srgbClr" {
                    hex_colors(v, out);
                }
            }
        }
        Prop::List(items) => items.iter().for_each(|v| hex_colors(v, out)),
        _ => {}
    }
}

/// The master a slide follows, by the layout key it names.
pub(crate) fn master_of_layout(deck: &Deck, layout: &str) -> Option<usize> {
    deck.masters
        .iter()
        .position(|m| m.layouts.iter().any(|l| l.key == layout))
}

async fn hex_theme(
    root: &Node,
    deck: &Deck,
    profiles: &Profiles,
    memo: Option<(&mut HexMemo, &SlideMemo, bool)>,
    out: &mut Vec<Diagnostic>,
) {
    let colors: Vec<ThemeColors> = deck
        .masters
        .iter()
        .map(|m| theme_colors(&m.theme).into())
        .collect();
    let mut memo = memo.map(|(memo, slides, holds)| {
        if !holds {
            memo.children.clear();
            memo.masters = None;
            memo.layouts = None;
        }
        (memo, slides)
    });
    let layouts: Vec<Vec<String>> = deck
        .masters
        .iter()
        .map(|m| m.layouts.iter().map(|l| l.key.clone()).collect())
        .collect();
    // The masters' colors as the last build read them: where they are the same, a child
    // reading the same masters reads the same colors. Where their layouts are the same too, a
    // child written as before follows the masters it followed.
    let same_colors = memo
        .as_ref()
        .is_some_and(|(memo, _)| memo.masters.as_ref() == Some(&colors));
    let same_masters = same_colors
        && memo
            .as_ref()
            .is_some_and(|(memo, _)| memo.layouts.as_ref() == Some(&layouts));
    let mut before = memo
        .as_mut()
        .map(|(memo, _)| std::mem::take(&mut memo.children))
        .unwrap_or_default();
    let mut next = Vec::with_capacity(before.len());
    let mut masters = 0;
    for (at, part) in children(root).enumerate() {
        if !matches!(part.component.as_str(), "Master" | "Slide" | "Section") {
            next.push(None);
            continue;
        }
        if part.component == "Master" {
            masters += 1;
        }
        let kept = memo
            .as_ref()
            .and_then(|(_, slides)| slides.child_from(at))
            .and_then(|from| before.get_mut(from))
            .and_then(Option::take);
        let unchanged = memo
            .as_ref()
            .is_some_and(|(_, slides)| slides.unchanged_child(at));
        // A child written as before under the same masters finds what it found.
        if unchanged
            && same_masters
            && let Some(kept) = kept
        {
            out.extend(kept.found().cloned());
            next.push(Some(kept));
            continue;
        }
        // The slides the child reads a theme for, each with the master it follows.
        let reads: Vec<(&Node, Option<usize>)> = match part.component.as_str() {
            "Master" => vec![(part, Some(masters - 1).filter(|m| *m < deck.masters.len()))],
            "Slide" => vec![(part, slide_master(part, deck))],
            "Section" => children(part)
                .filter(|n| n.component == "Slide")
                .map(|n| (n, slide_master(n, deck)))
                .collect(),
            _ => Vec::new(),
        };
        let read_as = |was: &HexRead, master: Option<usize>| {
            was.master == master
                && (same_colors || was.colors.as_ref() == master.map(|m| &colors[m]))
        };
        // A child written as before that reads the same colors finds what it found.
        if unchanged
            && let Some(kept) = kept
            && kept.reads.len() == reads.len()
            && kept
                .reads
                .iter()
                .zip(&reads)
                .all(|(was, (_, m))| read_as(was, *m))
        {
            out.extend(kept.found().cloned());
            next.push(Some(kept));
            continue;
        }
        let mut child = HexChild {
            reads: Vec::with_capacity(reads.len()),
        };
        for (node, master) in reads {
            child
                .reads
                .push(HexRead::of(node, master, &colors, profiles));
            if master.is_some() {
                yield_now().await;
            }
        }
        out.extend(child.found().cloned());
        next.push(memo.is_some().then_some(child));
    }
    if let Some((memo, _)) = memo {
        memo.children = next;
        memo.masters = Some(colors);
        memo.layouts = Some(layouts);
    }
}

/// The master a slide follows, by the layout key it names.
fn slide_master(slide: &Node, deck: &Deck) -> Option<usize> {
    let Some(Prop::String(layout)) = slide.props.get("layout") else {
        return None;
    };
    master_of_layout(deck, layout)
}

fn hex_in(node: &Node, colors: &[(&str, String)], profiles: &Profiles, out: &mut Vec<Diagnostic>) {
    // A theme states the colors themselves.
    if node.component == "Theme" || node.component == "ThemeOverride" {
        return;
    }
    if authored(node, profiles) {
        for (prop, value) in &node.props {
            let mut found = Vec::new();
            hex_colors(value, &mut found);
            for hex in found {
                let slots: Vec<&str> = colors
                    .iter()
                    .filter(|(_, c)| *c == hex)
                    .map(|(slot, _)| *slot)
                    .collect();
                if slots.is_empty() {
                    continue;
                }
                out.push(
                    Diagnostic::new(
                        Code::HexTheme,
                        format!(
                            "{prop}: #{hex} is the theme color {}; name the slot so a theme \
                             change carries through",
                            slots.join(", ")
                        ),
                    )
                    .prop(prop.as_str())
                    .actual(format!("#{hex}"))
                    .expected(slots.iter().map(|s| format!("{{ scheme: \"{s}\" }}")))
                    .at(node),
                );
            }
        }
    }
    for child in children(node) {
        hex_in(child, colors, profiles, out);
    }
}
