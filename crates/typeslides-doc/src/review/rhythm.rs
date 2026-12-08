//! The structure fingerprint (`docs/design/agent-authoring.md`, structure fingerprint) and
//! the codes that read it: `repetition-run` over consecutive slides of one structure, and
//! `rhythm-breathing-dense` over the slides the plan file marks as a rest.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_font::AppFonts;
use typecore_layout::NodeKind;
use typecore_registry::layout::PlanNode;
use typecore_registry::{Code, Diagnostic, Source};
use typeslides_registry::plan::{PlanFile, Rhythm};

use super::found::Found;
use super::inventory::{self, CHART_URI, CHARTEX_URI, Kind, Slide, TABLE_URI};
use crate::config::DeckPolicy;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;

/// A slide's structure fingerprint: what it describes and its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    pub slide: String,
    /// The top-level layout (the slide root and each top-level `Box`: display, direction,
    /// grid tracks, children), the library components used and the filled placeholders'
    /// types, as one line.
    pub description: String,
    /// The FNV-1a hash of `description`.
    pub hash: u64,
    pub composition: Composition,
}

/// What a slide is made of, counted from its built model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Composition {
    /// Library component calls by component name.
    pub library: BTreeMap<String, usize>,
    /// Shapes by preset geometry name.
    pub presets: BTreeMap<String, usize>,
    pub connectors: usize,
    /// Charts and extended charts.
    pub charts: usize,
    pub tables: usize,
    pub pictures: usize,
    /// The lines of every element's text, summed.
    pub text_lines: usize,
    /// The elements of the slide's own shape tree, its title left out.
    pub groups: usize,
}

impl Composition {
    /// Adds `other`'s counts to these.
    pub fn add(&mut self, other: &Composition) {
        for (name, n) in &other.library {
            *self.library.entry(name.clone()).or_default() += n;
        }
        for (name, n) in &other.presets {
            *self.presets.entry(name.clone()).or_default() += n;
        }
        self.connectors += other.connectors;
        self.charts += other.charts;
        self.tables += other.tables;
        self.pictures += other.pictures;
        self.text_lines += other.text_lines;
        self.groups += other.groups;
    }
}

/// The components the library calls of a deck name, by where each call was written, in the
/// order the build met them: made once per reading of the deck, so a slide's fingerprint looks
/// up its own elements' sources alone.
pub(super) struct CallNames<'b>(BTreeMap<&'b Source, Vec<&'b str>>);

impl<'b> CallNames<'b> {
    /// The library calls of `built`.
    pub(super) fn of(built: &'b Built) -> Self {
        let mut names: BTreeMap<&Source, Vec<&str>> = BTreeMap::new();
        for (source, name) in built.sites.library_calls.iter() {
            names.entry(source).or_default().push(name.as_str());
        }
        CallNames(names)
    }

    /// Every component called at `source`.
    fn all(&self, source: &Source) -> &[&'b str] {
        self.0.get(source).map_or(&[], Vec::as_slice)
    }

    /// The component the last call at `source` names.
    fn last(&self, source: &Source) -> Option<&'b str> {
        self.0.get(source).and_then(|names| names.last().copied())
    }
}

/// A slide's composition: a library call counted once however many elements it made (the
/// elements of one call stand at its source and its element path).
fn composition_of(slide: &Slide<'_>, names: &CallNames<'_>) -> Composition {
    let mut calls = BTreeSet::new();
    let mut out = Composition {
        groups: top_level_groups(slide),
        ..Composition::default()
    };
    for item in &slide.items {
        if let Some(element) = item.site.map(|s| &s.site)
            && let Some(source) = element.source.as_ref()
            && let Some(name) = names.last(source)
            && calls.insert((source, element.element.as_ref().map(|e| &e.path)))
        {
            *out.library.entry(name.to_string()).or_default() += 1;
        }
        if let Some(preset) = &item.preset {
            *out.presets.entry(preset.clone()).or_default() += 1;
        }
        match item.kind {
            Kind::Connector => out.connectors += 1,
            Kind::Picture => out.pictures += 1,
            Kind::Frame => match item.graphic {
                Some(CHART_URI | CHARTEX_URI) => out.charts += 1,
                Some(TABLE_URI) => out.tables += 1,
                _ => {}
            },
            _ => {}
        }
        if item.has_text() {
            out.text_lines += item.text.as_ref().map_or(0, |t| t.lines);
        }
    }
    out
}

/// One layout container as the fingerprint writes it.
pub(super) fn container(node: &PlanNode) -> String {
    let style = node.style.style();
    let children = match &node.kind {
        NodeKind::Container(c) => c.len(),
        NodeKind::Leaf(_) => 0,
    };
    format!(
        "{:?}/{:?}/{}x{}/{children}",
        style.display,
        style.flex_direction,
        style.grid_template_columns.len(),
        style.grid_template_rows.len()
    )
}

pub(super) fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub(super) fn fingerprint_of(slide: &Slide<'_>, names: &CallNames<'_>) -> Fingerprint {
    let mut layout = Vec::new();
    if let Some(root) = slide.plan {
        layout.push(container(root));
        if let NodeKind::Container(children) = &root.kind {
            for child in children {
                if matches!(child.kind, NodeKind::Container(_)) {
                    layout.push(container(child));
                }
            }
        }
    }
    let sources: BTreeSet<_> = slide
        .items
        .iter()
        .filter_map(|i| i.site.and_then(|s| s.site.source.as_ref()))
        .collect();
    let library: BTreeSet<&str> = sources
        .iter()
        .flat_map(|source| names.all(source).iter().copied())
        .collect();
    let mut placeholders: Vec<&str> = slide
        .items
        .iter()
        .filter(|i| i.has_text())
        .filter_map(|i| i.placeholder.as_ref().map(|(ty, _)| ty.as_str()))
        .collect();
    placeholders.sort_unstable();
    let description = format!(
        "layout [{}] library [{}] placeholders [{}]",
        layout.join(" "),
        library.into_iter().collect::<Vec<_>>().join(" "),
        placeholders.join(" ")
    );
    Fingerprint {
        slide: slide.key.to_string(),
        hash: fnv1a(&description),
        description,
        composition: composition_of(slide, names),
    }
}

/// Every slide's structure fingerprint, in slide order.
pub fn fingerprint(
    built: &Built,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> Vec<Fingerprint> {
    fingerprints(
        &inventory::slides(built, files, fonts, &mut DocumentFaces::default()),
        built,
    )
}

pub(super) fn fingerprints(slides: &[Slide<'_>], built: &Built) -> Vec<Fingerprint> {
    let names = CallNames::of(built);
    slides.iter().map(|s| fingerprint_of(s, &names)).collect()
}

/// `repetition-run` over the slides, each with its index, key and structure fingerprint: a
/// run of slides of one fingerprint (and one planned rhythm) the policy's length long.
pub(super) fn repetition<'f>(
    slides: &[(usize, &'f str, &'f Fingerprint)],
    policy: &DeckPolicy,
    plan: Option<&PlanFile>,
    out: &mut Found,
) {
    let rhythm_of = |key: &str| -> Option<Rhythm> {
        plan?.slides.iter().find(|s| s.key == key).map(|s| s.rhythm)
    };
    let Some(length) = policy.repetition.run_length.filter(|l| *l > 1) else {
        return;
    };
    let mut start = 0;
    while start < slides.len() {
        let mut end = start + 1;
        while end < slides.len()
            && slides[end].2.hash == slides[start].2.hash
            && rhythm_of(slides[end].1) == rhythm_of(slides[start].1)
        {
            end += 1;
        }
        if end - start >= length {
            out.slide(
                slides[start].0,
                Diagnostic::new(
                    Code::RepetitionRun,
                    format!(
                        "slides {:?} to {:?}: {} slides in a row share one structure ({})",
                        slides[start].1,
                        slides[end - 1].1,
                        end - start,
                        slides[start].2.description
                    ),
                )
                .actual(format!("{} slides", end - start))
                .expected([format!("fewer than {length} slides")]),
            );
        }
        start = end;
    }
}

/// `rhythm-breathing-dense` of one slide: a slide the plan file marks as a rest that holds
/// more lines or top-level groups than the policy allows.
pub(super) fn breathing(
    slide: &Slide<'_>,
    policy: &DeckPolicy,
    plan: Option<&PlanFile>,
    out: &mut Found,
) {
    let breathing = &policy.rhythm.breathing;
    if breathing.max_lines.is_none() && breathing.max_groups.is_none() {
        return;
    }
    let rhythm = plan.and_then(|p| {
        p.slides
            .iter()
            .find(|s| s.key == slide.key)
            .map(|s| s.rhythm)
    });
    if rhythm != Some(Rhythm::Breathing) {
        return;
    }
    let lines: usize = slide
        .items
        .iter()
        .filter(|i| i.has_text())
        .filter_map(|i| i.text.as_ref().map(|t| t.lines))
        .sum();
    let groups = top_level_groups(slide);
    if let Some(max) = breathing.max_lines
        && lines > max
    {
        out.slide(
            slide.index,
            Diagnostic::new(
                Code::RhythmBreathingDense,
                format!(
                    "slide {:?}: a breathing slide holds {lines} lines of text, more than {max}",
                    slide.key
                ),
            )
            .actual(format!("{lines} lines")),
        );
    }
    if let Some(max) = breathing.max_groups
        && groups > max
    {
        out.slide(
            slide.index,
            Diagnostic::new(
                Code::RhythmBreathingDense,
                format!(
                    "slide {:?}: a breathing slide holds {groups} top-level groups, more than {max}",
                    slide.key
                ),
            )
            .actual(format!("{groups} groups")),
        );
    }
}

/// The slide's top-level groups: the elements of its own shape tree, the title left out.
fn top_level_groups(slide: &Slide<'_>) -> usize {
    slide
        .items
        .iter()
        .filter(|i| i.location.len() == 1 && !matches!(i.kind, Kind::Other))
        .filter(|i| {
            !matches!(i.placeholder.as_ref(), Some((ty, _)) if ty == "title" || ty == "ctrTitle")
        })
        .count()
}
