//! The style codes (`docs/design/agent-authoring.md`, the code list): a placeholder whose
//! applied value differs from the one most slides of its layout give it, and an authored
//! value equal to the one the element inherits.

use std::collections::BTreeMap;

use typecore_registry::{Code, Diagnostic, Severity};

use super::found::Found;
use super::inventory::{Item, Paint, Rect, Slide};
use super::layout::cm;

/// One placeholder's applied values the check compares, by name.
fn values(item: &Item<'_>) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if let Some(f) = item.frame {
        out.push((
            "frame",
            format!("{} {} {} {}", cm(f.x), cm(f.y), cm(f.w), cm(f.h)),
        ));
    }
    if let Some(run) = item
        .text
        .as_ref()
        .and_then(|t| t.runs.iter().find(|r| !r.text.trim().is_empty()))
    {
        out.push(("size", format!("{}pt", run.size)));
        if let Paint::Solid { rgb, .. } = &run.color {
            out.push(("color", rgb.to_hex_upper()));
        }
    }
    out
}

/// `override-redundant` of one slide.
pub(super) fn local(slide: &Slide<'_>, out: &mut Found) {
    for item in &slide.items {
        redundant(slide, item, out);
    }
}

/// One placeholder of a slide as `style-divergent` reads it: its location, `type` and `idx`,
/// its frame and the applied values the check compares ([`values`]).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Placeholder {
    pub location: Vec<usize>,
    pub kind: (String, Option<i64>),
    pub frame: Option<Rect>,
    pub values: Vec<(&'static str, String)>,
}

/// Every placeholder of `slide`, with the background class of the slide.
pub(super) fn placeholders(slide: &Slide<'_>) -> (&'static str, Vec<Placeholder>) {
    let out = slide
        .items
        .iter()
        .filter_map(|item| {
            Some(Placeholder {
                location: item.location.clone(),
                kind: item.placeholder.clone()?,
                frame: item.frame,
                values: values(item),
            })
        })
        .collect();
    (background_class(slide), out)
}

/// One slide as `style-divergent` reads it: its index, key, slide layout, background class
/// and placeholders ([`placeholders`]).
pub(super) struct Styled<'s> {
    pub index: usize,
    pub key: &'s str,
    pub layout: &'s str,
    pub background: &'static str,
    pub placeholders: &'s [Placeholder],
}

/// The relative luminance under which white text stands at a higher WCAG 2 contrast than
/// black: sqrt(1.05 x 0.05) - 0.05.
const DARK_LUMINANCE: f64 = 0.179_129;

/// Which text color a slide's background reads with: `dark` where white text stands out
/// more than black, `light` where black does, `other` for a background of no one color.
fn background_class(slide: &Slide<'_>) -> &'static str {
    match &slide.background {
        Paint::Solid { rgb, .. } if rgb.relative_luminance() < DARK_LUMINANCE => "dark",
        Paint::Solid { .. } | Paint::None => "light",
        Paint::Other => "other",
    }
}

/// The value more than half of three or more slides holding the same placeholder of the
/// same layout give one of its properties (`frame`, `size`, `color`). Text colors are
/// counted among the slides whose backgrounds read with the same text color
/// ([`background_class`]), since text follows its background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Majority {
    pub layout: String,
    /// The placeholder's `type` and `idx`.
    pub placeholder: (String, Option<i64>),
    pub property: &'static str,
    /// The background class the slides were counted among, for `color`.
    pub background: Option<&'static str>,
    pub value: String,
    /// How many of the slides give it the value, and how many hold the placeholder.
    pub count: usize,
    pub of: usize,
    /// Each slide holding the placeholder, by its place among the slides read and the
    /// placeholder's among the slide's, with the value it gives the property where it gives
    /// one.
    pub members: Vec<((usize, usize), Option<String>)>,
}

/// Every convention of the deck's placeholders, by layout, placeholder and property.
pub(super) fn majorities(slides: &[Styled<'_>]) -> Vec<Majority> {
    type Key<'k> = (&'k str, String, Option<i64>, Option<&'static str>);
    let mut groups: BTreeMap<Key<'_>, Vec<(usize, usize)>> = BTreeMap::new();
    for (si, slide) in slides.iter().enumerate() {
        for (pi, placeholder) in slide.placeholders.iter().enumerate() {
            let (ty, idx) = &placeholder.kind;
            for background in [None, Some(slide.background)] {
                groups
                    .entry((slide.layout, ty.clone(), *idx, background))
                    .or_default()
                    .push((si, pi));
            }
        }
    }
    let mut out = Vec::new();
    for ((layout, ty, idx, background), members) in &groups {
        if members.len() < 3 {
            continue;
        }
        let all: Vec<&[(&str, String)]> = members
            .iter()
            .map(|(si, pi)| slides[*si].placeholders[*pi].values.as_slice())
            .collect();
        let properties: &[&'static str] = match background {
            None => &["frame", "size"],
            Some(_) => &["color"],
        };
        for &property in properties {
            let given: Vec<Option<String>> = all
                .iter()
                .map(|v| {
                    v.iter()
                        .find(|(p, _)| *p == property)
                        .map(|(_, value)| value.clone())
                })
                .collect();
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            for value in given.iter().flatten() {
                *counts.entry(value.as_str()).or_default() += 1;
            }
            let Some((&most, &count)) = counts.iter().max_by_key(|(_, c)| **c) else {
                continue;
            };
            if count * 2 <= members.len() {
                continue;
            }
            out.push(Majority {
                layout: (*layout).to_string(),
                placeholder: (ty.clone(), *idx),
                property,
                background: *background,
                value: most.to_string(),
                count,
                of: members.len(),
                members: members.iter().copied().zip(given.iter().cloned()).collect(),
            });
        }
    }
    out
}

/// `style-divergent`: among three or more slides holding the same placeholder of the same
/// layout, one whose frame, text size or text color differs from the value more than half
/// of them give it, text colors among the slides of one background class.
pub(super) fn divergent(slides: &[Styled<'_>], out: &mut Found) {
    for c in majorities(slides) {
        let (layout, ty, property, most) = (&c.layout, &c.placeholder.0, c.property, &c.value);
        let among = c
            .background
            .map_or_else(String::new, |class| format!(" with a {class} background"));
        for ((si, pi), value) in &c.members {
            let Some(value) = value.as_ref().filter(|v| *v != most) else {
                continue;
            };
            let slide = &slides[*si];
            out.element(
                (slide.index, slide.placeholders[*pi].location.clone()),
                Diagnostic::new(
                    Code::StyleDivergent,
                    format!(
                        "slide {:?}: the {ty} placeholder's {property} is {value} where {} of the {} slides on layout {layout:?}{among} give it {most}",
                        slide.key, c.count, c.of
                    ),
                )
                .prop(property)
                .actual(value.as_str())
                .expected([most.clone()])
            );
        }
    }
}

/// `override-redundant`: a placeholder's own frame equal to the one it inherits, or a run's
/// own size equal to the size it would inherit. Information: removing the value changes
/// nothing.
fn redundant(slide: &Slide<'_>, item: &Item<'_>, out: &mut Found) {
    if item.own_frame
        && !slide.laid_out.contains(&item.location)
        && item.inherited_frame.is_some()
        && item.inherited_frame == item.frame
    {
        out.at(
            slide,
            item,
            Diagnostic::new(
                Code::OverrideRedundant,
                format!(
                    "slide {:?}: the placeholder's frame is the one it inherits from its layout",
                    slide.key
                ),
            )
            .severity(Severity::Info)
            .prop("frame"),
        );
    }
    if let Some(run) = item.text.as_ref().and_then(|t| {
        t.runs
            .iter()
            .find(|r| r.stated.is_some_and(|s| s == r.inherited) && !r.text.trim().is_empty())
    }) {
        out.at(
            slide,
            item,
            Diagnostic::new(
                Code::OverrideRedundant,
                format!(
                    "slide {:?}: {:?} states the size {}pt it inherits",
                    slide.key,
                    run.text.chars().take(20).collect::<String>(),
                    run.inherited as f64 / 100.0
                ),
            )
            .severity(Severity::Info)
            .prop("size")
            .actual(format!("{}pt", run.inherited as f64 / 100.0)),
        );
    }
}
