//! The visual review codes (`docs/design/agent-authoring.md`, visual review diagnostics):
//! density, contrast, letter spacing, line pitch, alignment and unanchored sizes, each read
//! against the deck policy.

use std::collections::{BTreeMap, BTreeSet};

use typecore_color::{ResolvedColor, Rgb};
use typecore_doc::Built;
use typecore_registry::{Code, Diagnostic, ElementPath, ExpectedRange};
use typeslides_model::resolve::Scope;
use typeslides_registry::kinds::MASTER;

use super::found::Found;
use super::inventory::{Item, Kind, Paint, Rect, Slide};
use super::layout::cm;
use crate::DeckModel;
use crate::config::DeckPolicy;
use crate::theme_slots::{palette_of, slide_palette, slots_of};

/// The visual codes of one slide: `density`, `letter-spacing-cjk`, `line-pitch-tight` and
/// `alignment-drift`.
pub(super) fn local(slide: &Slide<'_>, policy: &DeckPolicy, out: &mut Found) {
    for item in &slide.items {
        density(slide, item, policy, out);
        letter_spacing(slide, item, policy, out);
        line_pitch(slide, item, policy, out);
    }
    alignment(slide, policy, out);
}

/// Points, rounded to a tenth for a message.
fn pt(v: f64) -> String {
    format!("{}pt", (v * 10.0).round_ties_even() / 10.0)
}

/// `density`: text drawn smaller than the policy's smallest size, or a placeholder's text
/// taking more lines than the policy allows.
fn density(slide: &Slide<'_>, item: &Item<'_>, policy: &DeckPolicy, out: &mut Found) {
    let Some(text) = item.text.as_ref().filter(|t| t.visible()) else {
        return;
    };
    if let Some(min) = policy.min_font_size {
        let smallest = text
            .runs
            .iter()
            .filter(|r| !r.text.trim().is_empty())
            .map(|r| r.size)
            .fold(f64::INFINITY, f64::min);
        if smallest + 1e-9 < min.pt() {
            out.at(
                slide,
                item,
                Diagnostic::new(
                    Code::Density,
                    format!(
                        "slide {:?}: text is drawn at {}, under the deck's smallest size {}",
                        slide.key,
                        pt(smallest),
                        pt(min.pt())
                    ),
                )
                .actual(pt(smallest))
                .expected_range(ExpectedRange {
                    min: Some(min.pt()),
                    max: None,
                    unit: Some("pt".into()),
                }),
            );
        }
    }
    if let Some(max) = policy.max_lines
        && item.placeholder.is_some()
        && text.lines > max
    {
        out.at(
            slide,
            item,
            Diagnostic::new(
                Code::Density,
                format!(
                    "slide {:?}: the placeholder's text takes {} lines, more than the deck's {max}",
                    slide.key, text.lines
                ),
            )
            .actual(format!("{} lines", text.lines))
            .expected_range(ExpectedRange {
                min: None,
                max: Some(max as f64),
                unit: Some("lines".into()),
            }),
        );
    }
}

/// `letter-spacing-cjk`: a Hangul, Han or Japanese run spaced wider or tighter than the
/// policy's share of its size.
fn letter_spacing(slide: &Slide<'_>, item: &Item<'_>, policy: &DeckPolicy, out: &mut Found) {
    let (Some(ratio), Some(text)) = (policy.cjk_letter_spacing, item.text.as_ref()) else {
        return;
    };
    let worst = text
        .runs
        .iter()
        .filter(|r| r.cjk && r.size > 0.0 && !r.text.trim().is_empty())
        .filter(|r| r.spacing.abs() / r.size > ratio.0 + 1e-9)
        .max_by(|a, b| (a.spacing.abs() / a.size).total_cmp(&(b.spacing.abs() / b.size)));
    if let Some(r) = worst {
        let limit = ratio.0 * r.size;
        out.at(
            slide,
            item,
            Diagnostic::new(
                Code::LetterSpacingCjk,
                format!(
                    "slide {:?}: {:?} is spaced {} at {}, more than {} of its size",
                    slide.key,
                    r.text.chars().take(20).collect::<String>(),
                    pt(r.spacing),
                    pt(r.size),
                    pt(limit)
                ),
            )
            .actual(pt(r.spacing))
            .expected_range(ExpectedRange {
                min: Some(-limit),
                max: Some(limit),
                unit: Some("pt".into()),
            }),
        );
    }
}

/// `line-pitch-tight`: two lines of one paragraph whose baselines stand closer than the
/// policy's share of the paragraph's size. The measured step is compared, not `lnSpc`.
fn line_pitch(slide: &Slide<'_>, item: &Item<'_>, policy: &DeckPolicy, out: &mut Found) {
    let (Some(min), Some(text)) = (policy.line_pitch_min, item.text.as_ref()) else {
        return;
    };
    let tightest = text
        .pitches
        .iter()
        .filter(|(_, _, size)| *size > 0.0)
        .filter(|(_, pitch, size)| pitch / size + 1e-9 < min.0)
        .min_by(|a, b| (a.1 / a.2).total_cmp(&(b.1 / b.2)));
    if let Some((_, pitch, size)) = tightest {
        out.at(
            slide,
            item,
            Diagnostic::new(
                Code::LinePitchTight,
                format!(
                    "slide {:?}: lines of {} text stand {} apart, under {} of its size",
                    slide.key,
                    pt(*size),
                    pt(*pitch),
                    min.0
                ),
            )
            .actual(pt(*pitch))
            .expected_range(ExpectedRange {
                min: Some(min.0 * size),
                max: None,
                unit: Some("pt".into()),
            }),
        );
    }
}

/// The color behind an element's text: its own fill, else the fill of the nearest element
/// below it whose frame covers its text rectangle, else the slide's background. A fill that
/// lets what is below show through stands as the mix of the two. `None` where that is no one
/// color.
pub(super) fn behind(slide: &Slide<'_>, at: usize, rect: Rect) -> Option<(Rgb, Option<String>)> {
    match &slide.items[at].fill {
        Paint::None => below(slide, at, rect),
        own => shown(own, || below(slide, at, rect)),
    }
}

/// The color that shows under the element at `at`: the fill of the nearest element below
/// whose frame covers `rect`, else the slide's background.
fn below(slide: &Slide<'_>, at: usize, rect: Rect) -> Option<(Rgb, Option<String>)> {
    for (i, under) in slide.items[..at].iter().enumerate().rev() {
        if matches!(under.kind, Kind::Group | Kind::Other | Kind::Connector) {
            continue;
        }
        let Some(frame) = under.frame else { continue };
        if !frame.contains(rect) {
            continue;
        }
        if under.fill != Paint::None {
            return shown(&under.fill, || below(slide, i, rect));
        }
    }
    // A background that lets through shows the white of the page.
    shown(&slide.background, || {
        Some((Rgb::new(0xFF, 0xFF, 0xFF), None))
    })
}

/// The color `paint` shows as over what `under` gives: its own when opaque, else the mix of
/// the two, which names no theme slot.
fn shown(
    paint: &Paint,
    under: impl FnOnce() -> Option<(Rgb, Option<String>)>,
) -> Option<(Rgb, Option<String>)> {
    match paint {
        Paint::Solid { rgb, alpha, slot } if *alpha >= 1.0 => Some((*rgb, slot.clone())),
        Paint::Solid { rgb, alpha, .. } => {
            let (below, _) = under()?;
            Some((ResolvedColor::new(*rgb, *alpha).over(below), None))
        }
        Paint::Other | Paint::None => None,
    }
}

/// One element's lowest contrast, against the policy's threshold for its text.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Low {
    /// The element's location.
    pub location: Vec<usize>,
    pub ratio: f64,
    pub threshold: f64,
    /// The text's theme slot and its background's, where both are slots of the theme of the
    /// slide's master.
    pub pair: Option<Pair>,
    /// The theme colors in force on the slide that stand against the background at the
    /// threshold.
    pub passing: Vec<String>,
    /// The color the text stands on.
    pub background: Rgb,
    /// The first characters under the threshold; `None` where the whole text is.
    pub words: Option<LowWords>,
}

/// Two slots of a theme: that of a text and that of its background.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Pair {
    /// The key of the master whose theme it is.
    pub master: String,
    pub text: String,
    pub back: String,
}

/// What the contrast codes judge of a [`Low`]: its location, its ratio and threshold, its theme
/// slots and the theme colors that pass.
type LowJudged<'l> = (&'l [usize], (f64, f64), Option<&'l Pair>, &'l [String]);

/// Characters of one paragraph of a text body: from the one at `from` up to the one at `to`,
/// a line break counted as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LowWords {
    pub paragraph: usize,
    pub from: usize,
    pub to: usize,
}

/// The text a finding of low contrast is about, and what a color for it is judged by.
#[derive(Debug, Clone, PartialEq)]
pub struct LowContrast {
    /// The slide it stands on, from 0.
    pub slide: usize,
    /// Its element, in the evaluated tree.
    pub element: ElementPath,
    /// The first characters under the threshold; `None` where the whole text is.
    pub words: Option<LowWords>,
    /// The color it stands on.
    pub background: Rgb,
    /// The contrast the deck policy asks of it.
    pub threshold: f64,
}

impl LowContrast {
    /// Whether text of the color `[r, g, b]` in its place reaches the contrast asked.
    #[must_use]
    pub fn passes(&self, [r, g, b]: [u8; 3]) -> bool {
        reaches(Rgb::new(r, g, b), self.background, self.threshold)
    }
}

/// Whether `rgb` on `background` has a contrast of `threshold` or more.
fn reaches(rgb: Rgb, background: Rgb, threshold: f64) -> bool {
    rgb.contrast_ratio(background) + 1e-9 >= threshold
}

impl Pair {
    /// The pair as `contrast-theme-slot` names it.
    fn name(&self) -> String {
        format!("{} on {}", self.text, self.back)
    }
}

impl Low {
    /// What the contrast codes judge of it.
    pub fn judged(&self) -> LowJudged<'_> {
        (
            &self.location,
            (self.ratio, self.threshold),
            self.pair.as_ref(),
            &self.passing,
        )
    }

    /// Whether `finding`, a `contrast-theme-slot`, is about the pair of theme slots of this
    /// text.
    pub fn is_of(&self, finding: &Diagnostic) -> bool {
        let named = finding.expected.first();
        self.pair.as_ref().map(Pair::name).as_ref() == named && named.is_some()
    }
}

/// One slide as the deck-wide visual codes read it: its index and key, the lowest contrast of
/// each of its texts under its threshold ([`lows`]) and the sizes of each of its texts that no
/// text role names ([`sizes`]).
pub(super) struct Visual<'v> {
    pub index: usize,
    pub key: &'v str,
    pub lows: &'v [Low],
    pub sizes: &'v [(Vec<usize>, Vec<i64>)],
}

/// A text's lowest contrast: the ratio, the threshold it falls under and its theme slots.
type Worst = (f64, f64, Option<(String, String)>);

/// The lowest contrast of each of `slide`'s texts that stands under its threshold.
pub(super) fn lows(slide: &Slide<'_>, model: &DeckModel, policy: &DeckPolicy) -> Vec<Low> {
    let c = &policy.contrast;
    let mut out = Vec::new();
    let mut themed = None;
    for (ii, item) in slide.items.iter().enumerate() {
        let Some(text) = item.text.as_ref().filter(|t| t.visible()) else {
            continue;
        };
        // Text over no one color leaves a render reason in the layout report.
        let Some((bg, bg_slot)) = behind(slide, ii, text.rect) else {
            continue;
        };
        let mut worst: Option<Worst> = None;
        let mut words: Option<LowWords> = None;
        let mut whole = true;
        for r in text.runs.iter().filter(|r| !r.text.trim().is_empty()) {
            let Paint::Solid { rgb, slot, .. } = &r.color else {
                whole = false;
                continue;
            };
            let large = r.size + 1e-9 >= c.large_size_pt()
                || (r.bold && r.size + 1e-9 >= c.large_bold_size_pt());
            let threshold = if large { c.large() } else { c.normal() };
            // Outlined glyphs stand out by whichever of their fill and outline
            // stands further from the background.
            let ratio = match &r.outline {
                Paint::Solid { rgb: edge, .. } => {
                    rgb.contrast_ratio(bg).max(edge.contrast_ratio(bg))
                }
                _ => rgb.contrast_ratio(bg),
            };
            if ratio + 1e-9 >= threshold {
                whole = false;
                continue;
            }
            let end = r.start + r.text.chars().count();
            let words = words.get_or_insert(LowWords {
                paragraph: r.paragraph,
                from: r.start,
                to: r.start,
            });
            if (words.paragraph, words.to) == (r.paragraph, r.start) {
                words.to = end;
            }
            if worst.as_ref().is_some_and(|w| w.0 <= ratio) {
                continue;
            }
            worst = Some((ratio, threshold, slot.clone().zip(bg_slot.clone())));
        }
        if let Some((ratio, threshold, pair)) = worst {
            let master = *themed.get_or_insert_with(|| theme_master(model, slide));
            out.push(Low {
                location: item.location.clone(),
                ratio,
                threshold,
                pair: master.zip(pair).map(|(master, (text, back))| Pair {
                    master: master.to_string(),
                    text,
                    back,
                }),
                passing: passing_slots(model, slide, bg, threshold),
                background: bg,
                words: words.filter(|_| !whole),
            });
        }
    }
    out
}

/// `contrast-low` and `contrast-theme-slot` over the slides' lows ([`lows`]): text whose
/// applied color stands against the solid color behind it under the WCAG 2 ratio the policy
/// sets (3.0 for large text, 4.5 otherwise, by default). A pair of slots of one theme behind such
/// text on two or more elements is one deck-level diagnostic at the theme in place of theirs.
pub(super) fn contrast(slides: &[Visual<'_>], built: &Built, out: &mut Found) {
    let lows: Vec<(&Visual<'_>, &Low)> = slides
        .iter()
        .flat_map(|s| s.lows.iter().map(move |l| (s, l)))
        .collect();
    let mut by_pair: BTreeMap<&Pair, Vec<usize>> = BTreeMap::new();
    for (n, (_, low)) in lows.iter().enumerate() {
        if let Some(pair) = &low.pair {
            by_pair.entry(pair).or_default().push(n);
        }
    }
    let mut in_theme_diagnostic = vec![false; lows.len()];
    for (pair, members) in &by_pair {
        if members.len() < 2 {
            continue;
        }
        members.iter().for_each(|m| in_theme_diagnostic[*m] = true);
        let (_, first) = lows[members[0]];
        let theme_site = built.sites.theme(MASTER, &pair.master).cloned();
        out.push(
            Diagnostic::new(
                Code::ContrastThemeSlot,
                format!(
                    "text in the theme color {} on {} stands under the contrast threshold on {} elements: the theme's pair of colors is too close",
                    pair.text,
                    pair.back,
                    members.len()
                ),
            )
            .actual(format!("{:.2}", first.ratio))
            .expected([pair.name(), format!("{} elements", members.len())])
            .at(theme_site.unwrap_or_default()),
        );
    }
    for (n, (slide, low)) in lows.iter().enumerate() {
        if in_theme_diagnostic[n] {
            continue;
        }
        out.element(
            (slide.index, low.location.clone()),
            Diagnostic::new(
                Code::ContrastLow,
                format!(
                    "slide {:?}: the text stands at a contrast of {:.2} against its background, under {}",
                    slide.key, low.ratio, low.threshold
                ),
            )
            .actual(format!("{:.2}", low.ratio))
            .expected(low.passing.clone())
            .expected_range(ExpectedRange {
                min: Some(low.threshold),
                max: None,
                unit: None,
            }),
        );
    }
}

/// The key of `slide`'s master, where the slide draws in the colors of its theme: neither the
/// slide nor its layout states others.
fn theme_master<'d>(model: &'d DeckModel, slide: &Slide<'_>) -> Option<&'d str> {
    let deck = &model.deck;
    let at = deck
        .masters
        .iter()
        .position(|m| m.layouts.iter().any(|l| l.key == slide.layout))?;
    let theme = palette_of(&Scope::master(deck, at).ok()?);
    (slide_palette(deck, slide.index) == theme).then_some(deck.masters[at].key.as_str())
}

/// The theme colors in force on the slide that stand against `background` at `threshold` or
/// more, as an author names them.
fn passing_slots(
    model: &DeckModel,
    slide: &Slide<'_>,
    background: Rgb,
    threshold: f64,
) -> Vec<String> {
    slide_palette(&model.deck, slide.index)
        .into_iter()
        .flat_map(slots_of)
        .filter(|(_, rgb)| reaches(*rgb, background, threshold))
        .map(|(slot, _)| format!("{{ scheme: \"{slot}\" }}"))
        .collect()
}

/// Where one edge of a rectangle stands.
type Edge = fn(Rect) -> i64;

/// `alignment-drift`: elements under one parent, placed by their own frames rather than by a
/// `Box`, whose edges differ by no more than the policy's tolerance: the edge most of them
/// share is the one meant.
fn alignment(slide: &Slide<'_>, policy: &DeckPolicy, out: &mut Found) {
    let Some(tolerance) = policy.alignment_tolerance else {
        return;
    };
    let tolerance = tolerance.emu() as i64;
    let mut by_parent: BTreeMap<&[usize], Vec<(usize, Rect)>> = BTreeMap::new();
    for (n, item) in slide.items.iter().enumerate() {
        if matches!(item.kind, Kind::Other)
            || item.turn != 0
            || slide.laid_out.contains(&item.location)
        {
            continue;
        }
        if let Some(frame) = item.frame {
            by_parent.entry(item.parent()).or_default().push((n, frame));
        }
    }
    // Each drifting element's edges: which, where it stands, where most stand.
    let mut drift: BTreeMap<usize, Vec<(&str, i64, i64)>> = BTreeMap::new();
    for siblings in by_parent.values() {
        let edges: [(&str, Edge); 4] = [
            ("left", |r| r.x),
            ("right", Rect::right),
            ("top", |r| r.y),
            ("bottom", Rect::bottom),
        ];
        for (name, edge) in edges {
            let mut values: Vec<(i64, usize)> =
                siblings.iter().map(|(n, r)| (edge(*r), *n)).collect();
            values.sort();
            let mut start = 0;
            while start < values.len() {
                let mut end = start + 1;
                while end < values.len() && values[end].0 - values[end - 1].0 <= tolerance {
                    end += 1;
                }
                let cluster = &values[start..end];
                let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
                for (v, _) in cluster {
                    *counts.entry(*v).or_default() += 1;
                }
                if counts.len() > 1 {
                    let (&meant, _) = counts
                        .iter()
                        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
                        .unwrap_or((&cluster[0].0, &0));
                    for (v, n) in cluster.iter().filter(|(v, _)| *v != meant) {
                        drift.entry(*n).or_default().push((name, *v, meant));
                    }
                }
                start = end;
            }
        }
    }
    for (n, edges) in drift {
        let item = &slide.items[n];
        let said: Vec<String> = edges
            .iter()
            .map(|(edge, v, meant)| {
                format!(
                    "its {edge} edge stands at {} where its siblings' stands at {}",
                    cm(*v),
                    cm(*meant)
                )
            })
            .collect();
        out.at(
            slide,
            item,
            Diagnostic::new(
                Code::AlignmentDrift,
                format!("slide {:?}: {}", slide.key, said.join("; ")),
            )
            .actual(
                edges
                    .iter()
                    .map(|(_, v, _)| cm(*v))
                    .collect::<Vec<_>>()
                    .join(", "),
            )
            .expected(
                edges
                    .iter()
                    .map(|(edge, _, meant)| format!("{edge} {}", cm(*meant))),
            ),
        );
    }
}

/// The text roles' sizes, in hundredths of a point, by name.
fn roles(policy: &DeckPolicy) -> Vec<(String, i64)> {
    policy
        .typography
        .roles
        .iter()
        .map(|(name, role)| {
            (
                name.clone(),
                (role.size.pt() * 100.0).round_ties_even() as i64,
            )
        })
        .collect()
}

/// Each text of `slide` with the sizes its runs state, different from the size they inherit,
/// that no text role names, in hundredths of a point; none where the policy has no roles.
pub(super) fn sizes(slide: &Slide<'_>, policy: &DeckPolicy) -> Vec<(Vec<usize>, Vec<i64>)> {
    let roles = roles(policy);
    if roles.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for item in &slide.items {
        let mut sizes = stated(item);
        sizes.retain(|s| roles.iter().all(|(_, size)| size != s));
        if !sizes.is_empty() {
            out.push((item.location.clone(), sizes.into_iter().collect()));
        }
    }
    out
}

/// The sizes the runs of `item` state, different from the size they inherit, in hundredths of a
/// point.
fn stated(item: &Item<'_>) -> BTreeSet<i64> {
    item.text
        .iter()
        .flat_map(|text| &text.runs)
        .filter(|r| !r.text.trim().is_empty())
        .filter_map(|r| r.stated.filter(|s| *s != r.inherited))
        .collect()
}

/// Each size the texts of `slide` state, different from the size they inherit, in hundredths of
/// a point, with how many elements state it.
pub(super) fn stated_sizes(slide: &Slide<'_>) -> BTreeMap<i64, usize> {
    let mut out = BTreeMap::new();
    for size in slide.items.iter().flat_map(stated) {
        *out.entry(size).or_default() += 1;
    }
    out
}

/// `size-unanchored` over the slides' sizes ([`sizes`]): a size runs state that is none of the
/// policy's text roles nor the size they would inherit, used on more elements than the policy
/// allows. Every element using it is reported.
pub(super) fn unanchored(slides: &[Visual<'_>], policy: &DeckPolicy, out: &mut Found) {
    let roles = roles(policy);
    if roles.is_empty() {
        return;
    }
    let allowance = policy.typography.sparse_allowance.unwrap_or(0);
    let mut uses: BTreeMap<i64, Vec<(&Visual<'_>, &[usize])>> = BTreeMap::new();
    for slide in slides {
        for (location, sizes) in slide.sizes {
            for s in sizes {
                uses.entry(*s).or_default().push((slide, location));
            }
        }
    }
    for (size, at) in uses {
        if at.len() <= allowance {
            continue;
        }
        let mut nearest = roles.clone();
        nearest.sort_by_key(|(_, s)| (s - size).abs());
        let expected: Vec<String> = nearest
            .iter()
            .take(3)
            .map(|(name, s)| format!("{name} {}", pt(*s as f64 / 100.0)))
            .collect();
        for (slide, location) in &at {
            out.element(
                (slide.index, location.to_vec()),
                Diagnostic::new(
                    Code::SizeUnanchored,
                    format!(
                        "slide {:?}: the size {} is no text role of the deck nor the placeholder's size, and {} elements use it",
                        slide.key,
                        pt(size as f64 / 100.0),
                        at.len()
                    ),
                )
                .prop("size")
                .actual(pt(size as f64 / 100.0))
                .expected(expected.clone()),
            );
        }
    }
}
