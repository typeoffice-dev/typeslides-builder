//! The restructurer (`docs/design/import-restructuring.md`, 「실행 위치」): the rewrites run
//! in their order over every part of the deck tree, each candidate proved before it is kept.
//!
//! A part's own props are proved by the canonical form the deck builder reads them in; its
//! shape-tree elements by the XML the whole shape tree writes with the candidates in place
//! (P1), since a reference names a shape of the same part by its key. A rewrite's candidates
//! for one part are tried together and, when the shape tree refuses them, split in halves
//! until each refused candidate is found, so a part that takes every candidate costs one
//! write per rewrite.

use std::collections::BTreeMap;

use typecore_registry::{Child, Diagnostic, Node, Prop};
use typeslides_registry::restructure::{
    Keeps, LIFTED_COMPONENTS, LiftedForms, PART_COMPONENTS, Rewrite, SHAPE_COMPONENTS,
    ShapeTreeProof,
};
use typeslides_registry::{Registry, SlideAlone, slide_size, text_language};

use super::report::ImportReport;
use super::{ImportForm, ImportOptions};
use crate::lint::within_residue;
use crate::same::same_part_xml;
use typecore_doc::Files;
use typecore_doc::Tier;

/// How much of a slide's XML the proofs of its sounds write in all, in bytes: each sound is proved
/// by the whole slide, so a slide of very many keeps the ones past it as they were read.
const SOUNDS_PROVED: usize = 2 << 20;

/// The library components each library rewrite writes.
fn writes(rewrite: Rewrite, component: &str) -> bool {
    match rewrite {
        Rewrite::Placeholders => matches!(
            component,
            "Title"
                | "CenteredTitle"
                | "Subtitle"
                | "Placeholder"
                | "Footer"
                | "SlideNumber"
                | "DateTime"
        ),
        Rewrite::BulletList => component == "BulletList",
        Rewrite::DataTable => component == "DataTable",
        Rewrite::Charts => component.ends_with("Chart"),
        _ => false,
    }
}

/// The rewrites that run on a part's own props.
const PART_REWRITES: &[Rewrite] = &[
    Rewrite::Defaults,
    Rewrite::Units,
    Rewrite::Conveniences,
    Rewrite::ThemeColors,
];

/// Where an element stands among a part's shape-tree entries: its index among them, then
/// its index among each group's children.
type Path = Vec<usize>;

pub(super) struct Restructurer<'a> {
    registry: &'a Registry,
    tier: Tier,
    /// The rewrites the form's tier allows, in their order.
    rewrites: Vec<Rewrite>,
    /// The deck's preserved files by deck path, which a `Preserved` entry writes from.
    preserved: BTreeMap<String, String>,
    /// The language the deck states for text that states none.
    language: Option<String>,
    ratio: f64,
    /// The size of the presentation's slides in EMU.
    slide_size: (i64, i64),
}

impl<'a> Restructurer<'a> {
    pub(super) fn new(
        registry: &'a Registry,
        root: &Node,
        files: &Files,
        tier: &Tier,
        options: &ImportOptions,
    ) -> Self {
        let most = match options.form {
            ImportForm::Package => Keeps::Package,
            // R10 runs on the restructured tree as a stage of its own (`inherited`).
            _ => Keeps::Identity,
        };
        let preserved = files
            .iter()
            .filter(|(p, _)| p.starts_with("preserved/"))
            .filter_map(|(p, b)| Some((p.clone(), String::from_utf8(b.clone()).ok()?)))
            .collect();
        Restructurer {
            registry,
            tier: tier.clone(),
            rewrites: Rewrite::ORDER
                .iter()
                .copied()
                .filter(|r| r.keeps() <= most)
                .collect(),
            preserved,
            language: text_language(root).map(str::to_owned),
            ratio: options.residue_ratio,
            slide_size: slide_size(root),
        }
    }

    /// The deck tree `root` restructured.
    pub(super) fn run(&self, root: &Node, report: &mut ImportReport) -> Node {
        self.tree(root, report)
    }

    fn tree(&self, node: &Node, report: &mut ImportReport) -> Node {
        if PART_COMPONENTS.contains(&node.component.as_str()) {
            return self.part(node, report);
        }
        let mut out = node.clone();
        for child in &mut out.children {
            if let Child::Node(n) = child {
                *n = self.tree(n, report).into();
            }
        }
        out
    }

    fn part(&self, part: &Node, report: &mut ImportReport) -> Node {
        // R15 takes values out of the slide's own props and its shape tree together, so it runs
        // before the rewrites that prove each of them alone.
        let narrated = if self.rewrites.contains(&Rewrite::Narration) {
            self.narration(part, report)
        } else {
            None
        };
        let part = narrated.as_ref().unwrap_or(part);
        let mut out = self.part_props(part, report);
        let at = self.registry.shape_tree_entries(part);
        let entries: Vec<Child> = at.iter().map(|&i| part.children[i].clone()).collect();
        let entries = self.shape_tree(entries, report);
        for (entry, &i) in entries.into_iter().zip(&at) {
            out.children[i] = entry;
        }
        if part.component == "Slide" && self.rewrites.contains(&Rewrite::Sounds) {
            out = self.sounds(out, &at, report);
        }
        if part.component == "Slide" && self.rewrites.contains(&Rewrite::Animate) {
            out = self.timing(out, &at, report);
        }
        // A master's slide layouts and a slide's notes page are parts of their own.
        for (i, child) in out.children.iter_mut().enumerate() {
            if let Child::Node(n) = child
                && !at.contains(&i)
            {
                *n = self.tree(n, report).into();
            }
        }
        out
    }

    /// R15: the slide `part` with its recorded narration as a `Narration` call, the first form of
    /// it that writes the slide the same; `None` for a part without one, and for a narration that
    /// stays as it was read.
    fn narration(&self, part: &Node, report: &mut ImportReport) -> Option<Node> {
        if part.component != "Slide" {
            return None;
        }
        let forms = self.registry.raise_narration(part, self.slide_size)?;
        let count = report.count(Rewrite::Narration);
        if forms.is_empty() {
            count.keep("a form Narration does not write");
            return None;
        }
        let Ok(original) = self.alone(part) else {
            count.keep("slide does not write alone");
            return None;
        };
        let raised = forms.into_iter().find(|form| {
            self.alone(form)
                .is_ok_and(|written| self.same_slide(&original, &written))
        });
        match raised {
            Some(_) => count.applied += 1,
            None => count.keep("P1"),
        }
        raised
    }

    /// What `slide` writes on its own.
    fn alone(&self, slide: &Node) -> Result<SlideAlone, Vec<Diagnostic>> {
        let language = self.language.as_deref();
        self.registry
            .slide_alone(slide, self.slide_size, language, &self.preserved)
    }

    /// P1 for a whole slide: whether two forms of it write the same part at the tier, with the
    /// same relationships and tag lists.
    fn same_slide(&self, original: &SlideAlone, written: &SlideAlone) -> bool {
        written.rels == original.rels
            && written.tags == original.tags
            && same_part_xml(&original.xml, &written.xml, &self.tier)
    }

    /// R9a: each sound of a slide as a `Sound` call in the place of its picture, kept when the
    /// slide writes the same with it: the call takes what plays it out of the slide's timing, so
    /// that R9 reads the effects left. `at` holds the indexes of the slide's shape-tree entries.
    fn sounds(&self, slide: Node, at: &[usize], report: &mut ImportReport) -> Node {
        let (r, language) = (self.registry, self.language.as_deref());
        let Some(timing) = slide.props.get("timing").cloned() else {
            return slide;
        };
        let shapes = r.sound_shapes(&timing);
        if shapes.is_empty() {
            return slide;
        }
        // A narration adds its nodes after those of the sounds, so a slide that has one is written
        // whole.
        let narrated = holds_narration(&slide);
        let written = |entries: &[Child], timing: Option<&Prop>| {
            if narrated {
                let form = with_entries(&slide, at, entries, timing);
                return self.alone(&form).ok();
            }
            let nothing = Prop::Object(BTreeMap::new());
            let timing = r.timing_node(timing.unwrap_or(&nothing))?;
            let xml = r.slide_timing_xml(entries, &timing, &self.preserved, language);
            Some(SlideAlone {
                xml: xml.ok()?,
                rels: Vec::new(),
                tags: Vec::new(),
            })
        };
        let mut entries: Vec<Child> = at.iter().map(|&i| slide.children[i].clone()).collect();
        let Some(original) = written(&entries, Some(&timing)) else {
            for _ in shapes {
                report.count(Rewrite::Sounds).keep("P1");
            }
            return slide;
        };
        let within = SOUNDS_PROVED / original.xml.len().max(1);
        let mut timing = Some(timing);
        for (tried, shape) in shapes.into_iter().enumerate() {
            let Some(now) = &timing else {
                break;
            };
            if tried >= within {
                report
                    .count(Rewrite::Sounds)
                    .keep("more sounds than a slide of its size is proved for");
                continue;
            }
            let Some(raised) = r.raise_sound(&shape, now, &entries) else {
                report
                    .count(Rewrite::Sounds)
                    .keep("a sound Sound does not write");
                continue;
            };
            let form = written(&raised.entries, raised.timing.as_ref());
            if form.is_some_and(|form| form == original) {
                entries = raised.entries;
                timing = raised.timing;
                report.count(Rewrite::Sounds).applied += 1;
            } else {
                report.count(Rewrite::Sounds).keep("P1");
            }
        }
        with_entries(&slide, at, &entries, timing.as_ref())
    }

    /// R9: a slide's timing as an `Animate` call when the call writes the timing whole,
    /// build list included; one effect `Animate` cannot write keeps the whole timing. `at`
    /// holds the indexes of the slide's shape-tree entries, which the rewrites keep in place.
    fn timing(&self, slide: Node, at: &[usize], report: &mut ImportReport) -> Node {
        let Some(timing) = slide.props.get("timing").cloned() else {
            return slide;
        };
        let entries: Vec<Child> = at.iter().map(|&i| slide.children[i].clone()).collect();
        let (r, language) = (self.registry, self.language.as_deref());
        let Some(call) = r.raise_timing(&timing, &entries, language) else {
            report
                .count(Rewrite::Animate)
                .keep("effects Animate does not write");
            return slide;
        };
        let mut animated = slide.clone();
        animated.props.remove("timing");
        animated.children.push(Child::from(call.clone()));
        let same = if holds_narration(&slide) {
            // The narration adds its nodes to the timing of either form, so the slides compare.
            match (self.alone(&slide), self.alone(&animated)) {
                (Ok(original), Ok(written)) => self.same_slide(&original, &written),
                _ => false,
            }
        } else {
            let written_with =
                |call: &Child| r.slide_timing_xml(&entries, call, &self.preserved, language);
            let written = written_with(&Child::from(call));
            let original = r.timing_node(&timing).map(|t| written_with(&t));
            matches!((written, original), (Ok(w), Some(Ok(o))) if w == o)
        };
        if same {
            report.count(Rewrite::Animate).applied += 1;
            animated
        } else {
            report.count(Rewrite::Animate).keep("P1");
            slide
        }
    }

    /// The part-level rewrites on a part's own props, each kept when the props it gives
    /// read the same to the deck builder.
    fn part_props(&self, part: &Node, report: &mut ImportReport) -> Node {
        let original = self.registry.part_props_canonical(part);
        let mut current = part.clone();
        for &rewrite in PART_REWRITES {
            if !self.rewrites.contains(&rewrite) {
                continue;
            }
            let Some(candidate) = self.candidate(rewrite, &current, report) else {
                continue;
            };
            // A part-level rewrite changes the part's own props; its children are proved as
            // elements or parts of their own.
            if self.registry.part_props_canonical(&candidate) == original {
                current.props = candidate.props;
                report.count(rewrite).applied += 1;
            } else {
                report.count(rewrite).keep("P1");
            }
        }
        current
    }

    /// The rewrites on a part's shape-tree entries, element by element.
    fn shape_tree(&self, entries: Vec<Child>, report: &mut ImportReport) -> Vec<Child> {
        let paths = element_paths(&entries);
        if paths.is_empty() {
            return entries;
        }
        // The proofs of one part write its whole shape tree again and again; the canonical form
        // of a lifted entry no candidate touched is taken once.
        let mut forms = LiftedForms::default();
        let Ok(original) = self
            .registry
            .shape_tree_xml_with(&entries, &self.preserved, &mut forms)
        else {
            // The literal shape tree does not write on its own, so nothing in it can be
            // proved: every element stays as read.
            for &rewrite in &self.rewrites {
                report
                    .count(rewrite)
                    .reasons
                    .entry("shape tree does not write alone".into())
                    .and_modify(|n| *n += paths.len())
                    .or_insert(paths.len());
            }
            return entries;
        };
        let keyed = paths
            .iter()
            .filter(|p| node_at(&entries, p).key.is_some())
            .count();
        report.count(Rewrite::Keys).applied += keyed;
        let mut current = entries;
        for &rewrite in &self.rewrites {
            let candidates: Vec<(Path, Node)> = paths
                .iter()
                .filter_map(|p| {
                    let c = self.candidate(rewrite, node_at(&current, p), report)?;
                    Some((p.clone(), c))
                })
                .collect();
            self.apply(
                &mut current,
                &original,
                rewrite,
                candidates,
                &mut forms,
                report,
            );
        }
        current
    }

    /// Puts `set` in place when the shape tree still writes `original`; otherwise tries each
    /// half of it, until a refused candidate stands alone and is counted kept.
    fn apply(
        &self,
        current: &mut Vec<Child>,
        original: &ShapeTreeProof,
        rewrite: Rewrite,
        set: Vec<(Path, Node)>,
        forms: &mut LiftedForms,
        report: &mut ImportReport,
    ) {
        if set.is_empty() {
            return;
        }
        let mut trial = current.clone();
        for (path, candidate) in &set {
            put(&mut trial, path, candidate.clone());
        }
        if self.proves(&trial, original, forms) {
            report.count(rewrite).applied += set.len();
            *current = trial;
            return;
        }
        if set.len() == 1 {
            report.count(rewrite).keep("P1");
            return;
        }
        let mut first = set;
        let second = first.split_off(first.len() / 2);
        self.apply(current, original, rewrite, first, forms, report);
        self.apply(current, original, rewrite, second, forms, report);
    }

    /// P1: whether the shape tree `entries` writes what the literal one wrote, at the tier.
    fn proves(
        &self,
        entries: &[Child],
        original: &ShapeTreeProof,
        forms: &mut LiftedForms,
    ) -> bool {
        match self
            .registry
            .shape_tree_xml_with(entries, &self.preserved, forms)
        {
            Ok(proof) => {
                proof.lifted == original.lifted
                    && same_part_xml(&original.xml, &proof.xml, &self.tier)
            }
            Err(_) => false,
        }
    }

    /// The candidate `rewrite` gives for `node`, or `None` when it has none.
    fn candidate(&self, rewrite: Rewrite, node: &Node, report: &mut ImportReport) -> Option<Node> {
        let r = self.registry;
        match rewrite {
            Rewrite::Defaults => r.omit_defaults(node),
            Rewrite::SpellCheck => r.drop_spell_check(node),
            Rewrite::Units => r.print_units(node),
            Rewrite::Conveniences => r.fold_element(node),
            Rewrite::Ids => r.drop_shape_id(node),
            Rewrite::ThemeColors => r.fold_theme_colors(node),
            // A placeholder whose paragraphs state only their level takes them as `items`.
            Rewrite::BulletList if node.component == "Placeholder" => r.placeholder_items(node),
            Rewrite::Placeholders | Rewrite::BulletList | Rewrite::DataTable | Rewrite::Charts => {
                if r.is_library(&node.component) {
                    return None;
                }
                let Some(call) = r.raise(node) else {
                    // A chart no library chart writes, data and residue together: one the
                    // chart-residue measurement counts.
                    if rewrite == Rewrite::Charts && node.component == "Chart" {
                        report.count(rewrite).keep("no library form");
                    }
                    return None;
                };
                if !writes(rewrite, &call.component) {
                    return None;
                }
                // What of the residue the call's own props write moves to them; P1 proves
                // the call as a whole.
                let scheme = self.rewrites.contains(&Rewrite::ThemeColors);
                let call = r.fold_residue(&call, scheme).unwrap_or(call);
                // `raise` resolves the conveniences it compares, so its residue holds the
                // file's numbers; R3 writes them with their units again.
                let call = r.print_units(&call).unwrap_or(call);
                if !within_residue(r, node, &call, self.ratio) {
                    report.over_threshold += 1;
                    report.count(rewrite).keep("residue over the threshold");
                    return None;
                }
                Some(call)
            }
            _ => None,
        }
    }
}

/// Whether the slide `slide` states its recorded narration as a `Narration` call.
pub(super) fn holds_narration(slide: &Node) -> bool {
    slide
        .children
        .iter()
        .any(|c| matches!(c, Child::Node(n) if n.component == "Narration"))
}

/// `slide` with `entries` as its shape-tree entries, which stand at `at`, and `timing` as its timing.
fn with_entries(slide: &Node, at: &[usize], entries: &[Child], timing: Option<&Prop>) -> Node {
    let mut out = slide.clone();
    for (entry, &i) in entries.iter().zip(at) {
        out.children[i] = entry.clone();
    }
    match timing {
        Some(timing) => out.props.insert("timing".to_string(), timing.clone()),
        None => out.props.remove("timing"),
    };
    out
}

/// Every shape-tree element of `entries` in document order, a group before its children.
fn element_paths(entries: &[Child]) -> Vec<Path> {
    let mut out = Vec::new();
    walk(entries, &mut Vec::new(), &mut out);
    out
}

fn walk(children: &[Child], prefix: &mut Path, out: &mut Vec<Path>) {
    for (i, child) in children.iter().enumerate() {
        let Child::Node(n) = child else { continue };
        let component = n.component.as_str();
        // The elements of each branch of alternate content, which the shape tree writes in
        // place as it writes any element.
        if component == "AlternateContent" {
            prefix.push(i);
            for (b, branch) in n.children.iter().enumerate() {
                if let Child::Node(branch) = branch {
                    prefix.push(b);
                    walk(&branch.children, prefix, out);
                    prefix.pop();
                }
            }
            prefix.pop();
            continue;
        }
        if !SHAPE_COMPONENTS.contains(&component) && !LIFTED_COMPONENTS.contains(&component) {
            continue;
        }
        prefix.push(i);
        out.push(prefix.clone());
        if n.component == "Group" {
            walk(&n.children, prefix, out);
        }
        prefix.pop();
    }
}

pub(super) fn node_at<'n>(entries: &'n [Child], path: &[usize]) -> &'n Node {
    let (first, rest) = path.split_first().expect("a path names an element");
    let Child::Node(n) = &entries[*first] else {
        unreachable!("a path names a node")
    };
    if rest.is_empty() {
        n
    } else {
        node_at(&n.children, rest)
    }
}

fn node_at_mut<'n>(entries: &'n mut [Child], path: &[usize]) -> &'n mut Node {
    let (first, rest) = path.split_first().expect("a path names an element");
    let Child::Node(n) = &mut entries[*first] else {
        unreachable!("a path names a node")
    };
    if rest.is_empty() {
        n
    } else {
        node_at_mut(&mut n.children, rest)
    }
}

/// Puts `candidate` at `path`. A group's rewrites change its own props only, so it keeps the
/// children the entries hold now, which other candidates may have rewritten.
fn put(entries: &mut [Child], path: &[usize], mut candidate: Node) {
    let slot = node_at_mut(entries, path);
    if candidate.component == "Group" && slot.component == "Group" {
        candidate.children = std::mem::take(&mut slot.children);
    }
    *slot = candidate;
}
