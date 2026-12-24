//! The layout codes of the layout report (`docs/design/agent-authoring.md`, layout report):
//! text past its box, elements past the slide, overlapping elements, layouts short of room, and
//! text measured in a face other than the one it names.

use std::collections::BTreeSet;

use typecore_doc::Built;
use typecore_font::{FontSubstitution, extracted_face};
use typecore_registry::{Code, Diagnostic, ExpectedRange, Measured, Severity};

use super::found::Found;
use super::inventory::{Item, Kind, Rect, Slide};
use super::room;
use crate::DeckModel;
use crate::config::DeckPolicy;

/// EMU in a centimetre.
const EMU_PER_CM: f64 = 360_000.0;

/// A length in EMU as an author writes it: `1.27cm`.
pub(super) fn cm(emu: i64) -> String {
    let v = (emu as f64 / EMU_PER_CM * 100.0).round_ties_even() / 100.0;
    format!("{v}cm")
}

/// The layout codes of one slide: `layout-overflow`, `layout-off-slide`, `layout-overlap` and
/// those of a layout short of room ([`room`]).
pub(super) fn local(slide: &Slide<'_>, policy: &DeckPolicy, measured: Measured, out: &mut Found) {
    for item in &slide.items {
        overflow(slide, item, measured, out);
        off_slide(slide, item, measured, out);
    }
    if let Some(allowed) = policy.overlap {
        overlap(slide, allowed.emu() as i64, measured, out);
    }
    room::local(slide, measured, out);
}

/// The lines a substituted family's row breaks a text of a slide into elsewhere: the text's
/// location, the family, the lines its own metrics give and the lines the substitute gives.
pub(super) type Named = (Vec<usize>, String, usize, usize);

/// The named lines of a slide's texts, in drawing order ([`Named`]).
pub(super) fn named(slide: &Slide<'_>) -> Vec<Named> {
    slide
        .items
        .iter()
        .filter_map(|item| Some((item, item.text.as_ref()?)))
        .flat_map(|(item, text)| {
            text.named_lines.iter().map(|(family, own, substitute)| {
                (item.location.clone(), family.clone(), *own, *substitute)
            })
        })
        .collect()
}

pub(super) fn with_measured(mut d: Diagnostic, measured: Measured) -> Diagnostic {
    d.measured = Some(measured);
    d
}

/// `layout-overflow`: text that needs more lines than its box holds.
pub(super) fn overflow(slide: &Slide<'_>, item: &Item<'_>, measured: Measured, out: &mut Found) {
    let Some(text) = item
        .text
        .as_ref()
        .filter(|t| t.visible() && t.lines > t.capacity)
    else {
        return;
    };
    // The largest size of its words at which the text fits, in points.
    let fits = text.fitting_size.unwrap_or_default();
    let d = Diagnostic::new(
        Code::LayoutOverflow,
        format!(
            "slide {:?}: the text takes {} lines where its box holds {}, and runs {} past it",
            slide.key,
            text.lines,
            text.capacity,
            cm(text.overflow)
        ),
    )
    .actual(format!("{} lines", text.lines))
    .overflow(text.overflow)
    .expected(["normAutofit".to_string(), format!("{fits}pt")])
    .expected_range(ExpectedRange {
        min: None,
        max: Some(fits),
        unit: Some("pt".into()),
    });
    out.at(slide, item, with_measured(d, measured));
}

/// The edges of the slide an element's frame reaches past, each with how far, in EMU;
/// empty for a group, an element without a frame and one within the slide.
pub(super) fn past_edges(slide: &Slide<'_>, item: &Item<'_>) -> Vec<(&'static str, i64)> {
    if matches!(item.kind, Kind::Group | Kind::Other) {
        return Vec::new();
    }
    let Some(f) = item.frame else {
        return Vec::new();
    };
    let (sw, sh) = slide.size;
    [
        ("left", -f.x),
        ("top", -f.y),
        ("right", f.right() - sw),
        ("bottom", f.bottom() - sh),
    ]
    .into_iter()
    .filter(|(_, d)| *d > 0)
    .collect()
}

/// `layout-off-slide`: an element whose frame reaches past the slide's edges; an error for
/// one with text, a warning for a decoration.
fn off_slide(slide: &Slide<'_>, item: &Item<'_>, measured: Measured, out: &mut Found) {
    let past = past_edges(slide, item);
    if past.is_empty() {
        return;
    }
    let edges: Vec<String> = past
        .iter()
        .map(|(edge, d)| format!("{edge} by {}", cm(*d)))
        .collect();
    let severity = if item.has_text() {
        Severity::Error
    } else {
        Severity::Warning
    };
    let d = Diagnostic::new(
        Code::LayoutOffSlide,
        format!(
            "slide {:?}: the element reaches past the slide's {}",
            slide.key,
            edges.join(", ")
        ),
    )
    .severity(severity)
    .actual(edges.join(", "));
    out.at(slide, item, with_measured(d, measured));
}

/// Whether two elements are members of one group, which their author placed together.
fn grouped(a: &Item<'_>, b: &Item<'_>) -> bool {
    !a.parent().is_empty() && a.parent() == b.parent()
}

/// Why an overlap is the author's and not reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Excuse {
    /// Both are members of one group (`Box group`).
    Grouped,
    /// Either is an element its author marked as background (`adec:decorative`).
    Background,
    /// One is a decoration without text that the other covers whole.
    CoversDecoration,
}

/// Two elements of a slide whose frames share an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pair {
    /// The two elements, by their place in the slide's items, the lower first.
    pub first: usize,
    pub second: usize,
    /// The width and height they share, in EMU.
    pub width: i64,
    pub height: i64,
    /// Whether both hold text and their text rectangles overlap.
    pub texts_meet: bool,
    pub excused: Option<Excuse>,
}

/// Every pair of a slide's elements whose frames overlap, groups and elements without a
/// frame left out.
pub(super) fn overlapping(slide: &Slide<'_>) -> Vec<Pair> {
    let leaves: Vec<(usize, &Item<'_>, Rect)> = slide
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| !matches!(i.kind, Kind::Group | Kind::Other))
        .filter_map(|(n, i)| Some((n, i, i.frame?)))
        .collect();
    let mut out = Vec::new();
    for (n, (ia, a, fa)) in leaves.iter().enumerate() {
        for (ib, b, fb) in &leaves[n + 1..] {
            let (a, b, fa, fb) = (*a, *b, *fa, *fb);
            let Some((width, height)) = fa.overlap(fb) else {
                continue;
            };
            let excused = if grouped(a, b) {
                Some(Excuse::Grouped)
            } else if a.background || b.background {
                Some(Excuse::Background)
            } else if (!a.has_text() && fb.contains(fa)) || (!b.has_text() && fa.contains(fb)) {
                Some(Excuse::CoversDecoration)
            } else {
                None
            };
            let texts_meet = match (&a.text, &b.text) {
                (Some(ta), Some(tb)) if a.has_text() && b.has_text() => {
                    ta.rect.overlap(tb.rect).is_some()
                }
                _ => false,
            };
            out.push(Pair {
                first: *ia,
                second: *ib,
                width,
                height,
                texts_meet,
                excused,
            });
        }
    }
    out
}

/// `layout-overlap`: two elements whose frames share more than the policy allows across both
/// sides; an error when both hold text and their text rectangles overlap. Members of one
/// group, an element its author marked as background, and a decoration without text that
/// the other element covers whole, are not reported.
fn overlap(slide: &Slide<'_>, allowed: i64, measured: Measured, out: &mut Found) {
    for (pair, d) in reported_overlaps(slide, allowed) {
        let (first, second) = (&slide.items[pair.first], &slide.items[pair.second]);
        out.between(slide, first, second, with_measured(d, measured));
    }
}

/// The overlaps of a slide that `layout-overlap` reports, each with the pair it concerns and
/// its diagnostic, placed where the pair's first element was written once the review ends.
pub(super) fn reported_overlaps(slide: &Slide<'_>, allowed: i64) -> Vec<(Pair, Diagnostic)> {
    let mut out = Vec::new();
    for pair in overlapping(slide) {
        let (w, h) = (pair.width, pair.height);
        if w <= allowed || h <= allowed || pair.excused.is_some() {
            continue;
        }
        let b = &slide.items[pair.second];
        let severity = if pair.texts_meet {
            Severity::Error
        } else {
            Severity::Warning
        };
        let other = b
            .site
            .and_then(|s| s.site.element.as_ref())
            .map(|e| e.key.clone().unwrap_or_else(|| e.component.clone()))
            .unwrap_or_else(|| format!("element {:?}", b.location));
        let d = Diagnostic::new(
            Code::LayoutOverlap,
            format!(
                "slide {:?}: the element overlaps {other} by {} by {}",
                slide.key,
                cm(w),
                cm(h)
            ),
        )
        .severity(severity)
        .actual(format!("{} x {}", cm(w), cm(h)))
        .expected([other]);
        out.push((pair, d));
    }
    out
}

/// `font-substituted`: a family the deck's text names that another face answered, and a
/// face of the deck that could not be read. An error at each element whose text the
/// family's row in the extracted table breaks into other lines than the substitute does;
/// otherwise a warning for the deck, where the row breaks every text the same way or the
/// table holds no row to measure with.
/// `font-substituted` over the slides, each with its index, key and named lines
/// ([`named`]), and the families the deck's text named that another face answered.
pub(super) fn substituted<'n>(
    slides: &[(usize, &'n str, &'n [Named])],
    built: &Built,
    substitutions: &[FontSubstitution],
    measured: Measured,
    out: &mut Found,
) {
    let mut breaking: BTreeSet<&str> = BTreeSet::new();
    // One row per family for the element errors: a family two faces answered leaves two
    // rows, and its text is measured by its row once.
    let mut reported: BTreeSet<&str> = BTreeSet::new();
    for s in substitutions {
        if !reported.insert(s.requested.as_str()) {
            continue;
        }
        let used = s.used.clone().unwrap_or_else(|| "no face".into());
        for (index, key, named) in slides {
            for (location, family, own, substitute) in named.iter() {
                if family != &s.requested {
                    continue;
                }
                breaking.insert(family);
                let d = Diagnostic::new(
                    Code::FontSubstituted,
                    format!(
                        "slide {key:?}: text set in {family} was measured in {used}, which breaks its lines at other places than {family}'s metrics do ({substitute} lines where {family}'s give {own})"
                    ),
                )
                .severity(Severity::Error)
                .actual(family.as_str())
                .expected([used.clone()]);
                out.element((*index, location.clone()), with_measured(d, measured));
            }
        }
    }
    for s in substitutions {
        if breaking.contains(s.requested.as_str()) {
            continue;
        }
        let used = s.used.clone().unwrap_or_else(|| "no face".into());
        let why = if extracted_face(&s.requested, 400, false).is_some() {
            "its metrics in the extracted table break every text into the same lines"
        } else {
            "the deck, the app font set and the extracted table hold no face of that family"
        };
        out.push(
            Diagnostic::new(
                Code::FontSubstituted,
                format!(
                    "text set in {} was measured in {used} ({:?}): {why}",
                    s.requested, s.step
                ),
            )
            .actual(s.requested.as_str())
            .expected([used]),
        );
    }
    let deck_model = DeckModel::of(built);
    for face in &deck_model.layout.unread_faces {
        let name = face.typeface.clone().unwrap_or_else(|| face.source.clone());
        out.push(
            Diagnostic::new(
                Code::FontSubstituted,
                format!(
                    "the deck's face {name} ({}) could not be read ({:?}): its text was measured in the app font set",
                    face.source, face.reason
                ),
            )
            .actual(name),
        );
    }
}
