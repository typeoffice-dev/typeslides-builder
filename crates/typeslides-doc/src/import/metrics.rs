//! The stop criteria's metrics (`docs/design/import-restructuring.md`, 「중단 기준」), computed
//! from a deck's slides: the tree they evaluate to and the bytes of their modules. They say
//! whether the rewrite list is enough and which rewrite comes next, never when one import
//! stops.

use std::collections::BTreeMap;
use std::ops::AddAssign;

use serde::{Deserialize, Serialize};
use typecore_registry::{Child, Node, Prop};
use typeslides_registry::Registry;
use typeslides_registry::meta::{PropSource, Unit};
use typeslides_registry::restructure::{
    LIFTED_COMPONENTS, SCHEMA_CONTAINERS, SHAPE_COMPONENTS, Styles, box_target_with, referenced,
};

use super::places::{ImportPlace, ImportPlaces, holds_kept, keeps_a_choice};
use crate::DocumentFiles;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// The counts M1 to M7 are ratios of, summed over slides and decks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMetrics {
    /// The frame elements: shape-tree elements, and the library calls and `Box` children
    /// that stand for them.
    pub frame_elements: usize,
    /// M1's numerator: the frame elements written as library components.
    pub library_elements: usize,
    /// M2's denominator: the frame elements R13 may place (no rotation or flip, a frame of
    /// their own, no measured text, no table).
    pub box_targets: usize,
    /// M2's numerator: the target frame elements a `Box` places.
    pub boxed: usize,
    /// M3: bare numbers where a unit is taken.
    pub bare_numbers: usize,
    /// M4's numerator: the schema container props (`spPr`, `nvSpPr`, `txBody`, `rPr`
    /// objects) of frame elements and their paragraphs and runs.
    pub schema_props: usize,
    /// M4's denominator: every prop of frame elements and their paragraphs and runs.
    pub props: usize,
    /// M5's numerator: literal prop objects equal to another one of the deck.
    pub repeated: usize,
    /// M5's denominator: every literal prop object.
    pub objects: usize,
    /// M6's numerator: the bytes of the slide modules.
    pub slide_bytes: usize,
    /// M7: explicit `cNvPr/@id`, `dirty` and `smtClean`.
    pub identifier_noise: usize,
    /// The bytes of every module the import writes: slides, masters, the deck, shared styles
    /// and components. R12's repeat threshold is judged by it.
    #[serde(default)]
    pub module_bytes: usize,
}

impl AddAssign for ImportMetrics {
    fn add_assign(&mut self, o: Self) {
        self.frame_elements += o.frame_elements;
        self.library_elements += o.library_elements;
        self.box_targets += o.box_targets;
        self.boxed += o.boxed;
        self.bare_numbers += o.bare_numbers;
        self.schema_props += o.schema_props;
        self.props += o.props;
        self.repeated += o.repeated;
        self.objects += o.objects;
        self.slide_bytes += o.slide_bytes;
        self.identifier_noise += o.identifier_noise;
        self.module_bytes += o.module_bytes;
    }
}

fn ratio(n: usize, d: usize) -> f64 {
    if d == 0 { 0.0 } else { n as f64 / d as f64 }
}

impl ImportMetrics {
    /// M1: library components per frame element.
    pub fn m1(&self) -> f64 {
        ratio(self.library_elements, self.frame_elements)
    }
    /// M2: boxed per target frame element.
    pub fn m2(&self) -> f64 {
        ratio(self.boxed, self.box_targets)
    }
    /// M3: bare numbers in unit places.
    pub fn m3(&self) -> usize {
        self.bare_numbers
    }
    /// M4: schema container props per prop.
    pub fn m4(&self) -> f64 {
        ratio(self.schema_props, self.props)
    }
    /// M5: repeated literal objects per literal object.
    pub fn m5(&self) -> f64 {
        ratio(self.repeated, self.objects)
    }
    /// M6: slide bytes per frame element.
    pub fn m6(&self) -> f64 {
        ratio(self.slide_bytes, self.frame_elements)
    }
    /// M7: identifier noise.
    pub fn m7(&self) -> usize {
        self.identifier_noise
    }

    /// The metrics of the slides of a deck whose tree is `root`, its modules among `files`
    /// (`slides/*.tsx`).
    pub fn of(root: &Node, files: &dyn DocumentFiles) -> ImportMetrics {
        ImportMetrics::of_with(root, files, &Styles::new())
    }

    /// [`ImportMetrics::of`] for a tree whose nodes spread the shared style constants
    /// `styles` (R12): M2 reads what the constants hold as each node's own.
    pub fn of_with(root: &Node, files: &dyn DocumentFiles, styles: &Styles) -> ImportMetrics {
        ImportMetrics::placed(root, files, styles).0
    }

    /// [`ImportMetrics::of_with`], with where the elements M1 and M2 count stand and which hold
    /// content kept as written.
    pub(super) fn placed(
        root: &Node,
        files: &dyn DocumentFiles,
        styles: &Styles,
    ) -> (ImportMetrics, ImportPlaces) {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let bytes_of = |module: &dyn Fn(&str) -> bool| -> usize {
            files
                .paths()
                .filter(|p| module(p))
                .filter_map(|p| files.read(p).ok().map(|b| b.len()))
                .sum()
        };
        let mut out = ImportMetrics {
            slide_bytes: bytes_of(&|p| p.starts_with("slides/") && p.ends_with(".tsx")),
            module_bytes: bytes_of(&|p| p.ends_with(".tsx") || p.ends_with(".ts")),
            ..ImportMetrics::default()
        };
        let mut objects: BTreeMap<String, usize> = BTreeMap::new();
        let mut places = ImportPlaces::default();
        let mut walk = Walk {
            registry: &registry,
            styles,
            out: &mut out,
            objects: &mut objects,
            places: &mut places,
            slide: String::new(),
        };
        walk.slides(root);
        out.objects = objects.values().sum();
        out.repeated = objects.values().map(|n| n.saturating_sub(1)).sum();
        (out, places)
    }
}

struct Walk<'a> {
    registry: &'a Registry,
    styles: &'a Styles,
    out: &'a mut ImportMetrics,
    /// Every literal prop object of a slide, printed, with how often it occurs.
    objects: &'a mut BTreeMap<String, usize>,
    places: &'a mut ImportPlaces,
    /// The key of the slide walked.
    slide: String,
}

/// Where a frame element stands.
#[derive(Clone, Copy, Default)]
struct Held {
    /// A `Box` places it.
    in_box: bool,
    /// It stands in for a choice of alternate content kept as written.
    for_kept: bool,
}

impl Walk<'_> {
    fn slides(&mut self, node: &Node) {
        if node.component == "Slide" {
            self.slide = node.key.clone().unwrap_or_default();
            self.part(node);
            return;
        }
        for child in &node.children {
            if let Child::Node(n) = child {
                self.slides(n);
            }
        }
    }

    fn part(&mut self, part: &Node) {
        self.counts(part, false);
        for child in &part.children {
            let Child::Node(n) = child else { continue };
            // A notes page and a slide's comments are no frame elements of the slide.
            if n.component == "Notes" {
                continue;
            }
            self.element(n, Held::default());
        }
    }

    /// Where `node` stands in the slide walked.
    fn place(&self, node: &Node) -> ImportPlace {
        ImportPlace {
            slide: self.slide.clone(),
            element: node.key.clone(),
        }
    }

    /// A frame element, or a node a frame element holds.
    fn element(&mut self, node: &Node, held: Held) {
        let frame = self.is_frame(node);
        if node.component == "Box" {
            for child in &node.children {
                if let Child::Node(n) = child {
                    self.element(
                        n,
                        Held {
                            in_box: true,
                            ..held
                        },
                    );
                }
            }
            self.counts(node, false);
            return;
        }
        if frame {
            self.out.frame_elements += 1;
            if self.registry.is_library(&node.component) {
                self.out.library_elements += 1;
                self.places.library.push(self.place(node));
            }
            if held.for_kept || holds_kept(node, &|n| self.is_frame(n)) {
                self.places.kept.push(self.place(node));
            }
            if held.in_box || box_target_with(node, self.styles) {
                self.out.box_targets += 1;
                if held.in_box {
                    self.out.boxed += 1;
                    self.places.boxed.push(self.place(node));
                }
            }
        }
        self.counts(
            node,
            frame || matches!(node.component.as_str(), "P" | "R" | "Field"),
        );
        let keeps = keeps_a_choice(node);
        for child in &node.children {
            if let Child::Node(n) = child {
                // The fallback's own element, not what that element holds.
                let for_kept = (keeps && n.component == "Fallback") || (held.for_kept && !frame);
                self.element(
                    n,
                    Held {
                        in_box: false,
                        for_kept,
                    },
                );
            }
        }
    }

    fn is_frame(&self, node: &Node) -> bool {
        // A component the registry does not know is the deck's own (R12), which writes a
        // shape.
        let authored = self.registry.meta(&node.component).is_none();
        authored
            || SHAPE_COMPONENTS.contains(&node.component.as_str())
            || LIFTED_COMPONENTS.contains(&node.component.as_str())
            || self
                .registry
                .meta(&node.component)
                .and_then(|m| m.expands_to)
                .is_some_and(|e| {
                    SHAPE_COMPONENTS.contains(&e) || matches!(e, "Chart" | "ExtendedChart")
                })
    }

    /// M3, M4, M5 and M7 of one node's own props; M4 counts only on frame elements and the
    /// paragraphs and runs they hold.
    fn counts(&mut self, node: &Node, m4: bool) {
        let one_of = |k: &str| SCHEMA_CONTAINERS.contains(&k);
        if m4 {
            self.out.props += node.props.len();
            self.out.schema_props += node
                .props
                .iter()
                .filter(|(k, v)| one_of(k) && matches!(v, Prop::Object(_)))
                .count();
        }
        let found = self
            .registry
            .bare_unit_numbers(&node.component, &node.props)
            + self.declared_unit_numbers(node);
        self.out.bare_numbers += found;
        for (k, v) in &node.props {
            // A value that stands for a shared constant is a name, not a literal.
            if let Prop::Object(_) = v
                && referenced(v).is_none()
            {
                let mut text = String::new();
                let _ = std::fmt::Write::write_fmt(&mut text, format_args!("{k}={v:?}"));
                *self.objects.entry(text).or_default() += 1;
            }
            self.out.identifier_noise += noise(k, v, false);
        }
    }

    /// Bare numbers a library call's declared props take with a unit.
    fn declared_unit_numbers(&self, node: &Node) -> usize {
        let Some(meta) = self.registry.meta(&node.component) else {
            return 0;
        };
        let declared = match meta.props {
            PropSource::Declared(p) | PropSource::DeclaredOver { declared: p, .. } => p,
            PropSource::Schema(_) => return 0,
        };
        declared
            .iter()
            .filter(|m| {
                matches!(
                    m.unit,
                    Some(Unit::Length | Unit::FontSize | Unit::Percent | Unit::Angle)
                )
            })
            .filter_map(|m| node.props.get(m.name))
            .map(numbers)
            .sum()
    }
}

fn numbers(value: &Prop) -> usize {
    match value {
        Prop::Number(_) => 1,
        Prop::Object(o) => o.values().map(numbers).sum(),
        Prop::List(items) => items.iter().map(numbers).sum(),
        _ => 0,
    }
}

/// The explicit shape numbers and proofing state a prop holds (M7).
fn noise(key: &str, value: &Prop, in_cnvpr: bool) -> usize {
    let here = usize::from((in_cnvpr && key == "id") || key == "dirty" || key == "smtClean");
    here + match value {
        Prop::Object(o) => o.iter().map(|(k, v)| noise(k, v, key == "cNvPr")).sum(),
        Prop::List(items) => items.iter().map(|v| noise("", v, false)).sum(),
        _ => 0,
    }
}
