//! Writing the times a slide show recorded on a slide in the deck's sources, as PowerPoint 16.114
//! stores them for 「예행 연습」 and for a recording (`docs/design/playback.md`, 「기록한 클릭
//! 시간」): the time the slide was shown as its transition's `advTm`, and the main sequence's
//! clicks as the slide's `TIMING` tag. The edit is made where the slide's element is written;
//! the helpers here are the narration edit's too.

use std::cmp::Reverse;
use std::ops::Range;

use typecore_author::edit::Patch;
use typecore_author::{ChildPart, ElementRanges, Literal, Value, element_at, position};
use typecore_doc::Built;
use typecore_model::assets::DocumentFiles;
use typecore_registry::Source;

use crate::narration::NarrationError;

/// The times a slide show recorded on one slide.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordedTimes {
    /// How long the slide was shown, in ms: its `advTm`.
    pub shown_ms: u32,
    /// When each main-sequence click was made, in ms from the slide's start, in order.
    pub clicks_ms: Vec<u32>,
}

/// A rehearsed slide with no transition takes `advTm` alone (PowerPoint 16.114 writes
/// `<p:transition advTm="…"/>` after 「예행 연습」, measured).
const REHEARSED: &str = "{ advTm: \"\" }";

/// A recorded slide with no transition takes PowerPoint's recorded one: `p14:dur` 2000, slow.
pub(crate) const RECORDED: &str = "{ advTm: \"\", dur: \"2000\", spd: \"slow\" }";

/// The slide element of slide `slide` of `built` in `files`: its source, the file's text and
/// the element's ranges. A slide written by an element that writes other slides too is
/// refused, as an edit of it would change them all.
pub(crate) fn slide_element(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: usize,
) -> Result<(Source, String, ElementRanges), NarrationError> {
    let site = built
        .sites
        .units
        .get(slide)
        .ok_or(NarrationError::NoSlide(slide))?;
    let source = site
        .source
        .as_ref()
        .ok_or(NarrationError::NoSource(slide))?;
    let shared = built
        .sites
        .units
        .iter()
        .enumerate()
        .any(|(i, s)| i != slide && s.source.as_ref() == Some(source));
    if shared {
        return Err(NarrationError::Shared(slide));
    }
    let text = files
        .read(&source.file)
        .ok()
        .and_then(|b| String::from_utf8(b.to_vec()).ok())
        .ok_or(NarrationError::NoSource(slide))?;
    let fail = |message: String| NarrationError::Source { slide, message };
    let element = element_at(&source.file, &text, source)
        .map_err(|d| fail(d.first().map(ToString::to_string).unwrap_or_default()))?
        .ok_or_else(|| fail(format!("{source}: no slide element starts here")))?;
    Ok((source.clone(), text, element))
}

/// The patches that write `times` on slide `slide` of `built` in `files`, the sources `built`
/// was built from: `advTm` the time shown, and the `TIMING` tag the clicks, or no tag when
/// none was made (a recording with no click writes none, measured). The time and the clicks a
/// `Narration` of the slide states go, since they would stand over the new ones. The patches run
/// from the file's end back.
pub fn timings_edit(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: usize,
    times: &RecordedTimes,
) -> Result<Vec<Patch>, NarrationError> {
    let (source, text, element) = slide_element(built, files, slide)?;
    let narrations = children(&source.file, &text, &element, is_narration);
    // A narration that states its time shows the slide with the transition a recording makes.
    let recorded = narrations.iter().any(|n| n.attribute("recorded").is_some());
    let mut patches = set_advance(
        &source.file,
        &text,
        &element,
        &js(&times.shown_ms.to_string()),
        if recorded { RECORDED } else { REHEARSED },
    );
    for narration in &narrations {
        for name in ["recorded", "clicks"] {
            patches.extend(remove_prop(&source.file, &text, narration, name));
        }
    }
    let tag = (!times.clicks_ms.is_empty()).then(|| timing_value(&times.clicks_ms));
    patches.extend(set_timing_tag(
        &source.file,
        &text,
        &element,
        tag.as_deref(),
    ));
    patches.sort_by_key(|p| Reverse(p.range.start));
    Ok(patches)
}

/// The entries a transition a recording or a rehearsal writes holds when it has no effect: the
/// time, the speed and the duration.
const BARE_TRANSITION: [&str; 3] = ["advTm", "spd", "dur"];

/// The patches that clear the recorded time of slide `slide` of `built` in `files`, as
/// 「현재 슬라이드의 타이밍 지우기」 does in PowerPoint 16.114 (measured): the transition's
/// `advTm` goes, and a transition left with no effect (a speed and a duration alone, the form
/// a recording writes) goes with it; an authored `Narration`'s `recorded` goes too. The
/// `TIMING` tag and the narration stay. The patches run from the file's end back.
pub fn timing_clear_edit(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: usize,
) -> Result<Vec<Patch>, NarrationError> {
    let (source, text, element) = slide_element(built, files, slide)?;
    let path = &source.file;
    let mut patches = clear_advance(path, &text, &element);
    patches.extend(change_extensions(
        path,
        &text,
        &element,
        &[EVENTS_EXTENSION],
        None,
    ));
    for narration in children(path, &text, &element, is_narration) {
        for name in ["recorded", "events"] {
            patches.extend(remove_prop(path, &text, &narration, name));
        }
    }
    patches.sort_by_key(|p| Reverse(p.range.start));
    Ok(patches)
}

/// The slide extension holding the recorded laser traces ([MS-PPTX] 2.3.1.17).
pub(crate) const LASER_EXTENSION: &str = "{3A86A75C-4F4B-4683-9AE1-C65F6400EC91}";
/// The slide extension holding the recorded show events ([MS-PPTX] 2.3.1.26).
pub(crate) const EVENTS_EXTENSION: &str = "{E180D4A7-C9FB-4DFB-919C-405C955672EB}";

/// The patches that take the slide's extensions `gone` out of its `extLst` prop and put `added`,
/// an entry written as TSX, after the others: its `ext` list written again, or no prop where that
/// leaves it empty. A list nothing goes out of keeps the text of its entries.
pub(crate) fn change_extensions(
    path: &str,
    text: &str,
    element: &ElementRanges,
    gone: &[&str],
    added: Option<&str>,
) -> Vec<Patch> {
    let Some(Value::Array { items, range }) = element.value_at(&["extLst", "ext"]) else {
        return added
            .map(|item| set_prop(path, element, "extLst", &format!("{{ ext: [{item}] }}")))
            .into_iter()
            .collect();
    };
    let is_gone = |v: &Value| {
        matches!(v, Value::Object { entries, .. } if entries.iter().any(|(k, e)| k == "uri"
            && matches!(e, Value::Literal(l)
                if matches!(&l.value, Literal::String(u) if gone.contains(&u.as_str())))))
    };
    if !items.iter().any(is_gone) {
        return match (added, items.last()) {
            (None, _) => Vec::new(),
            (Some(item), Some(last)) => {
                vec![Patch::insert(path, last.range().end, format!(", {item}"))]
            }
            (Some(item), None) => vec![Patch::new(path, range.clone(), format!("[{item}]"))],
        };
    }
    let kept: Vec<&str> = items
        .iter()
        .filter(|v| !is_gone(v))
        .map(|v| &text[v.range()])
        .chain(added)
        .collect();
    let only_ext = matches!(element.value_at(&["extLst"]), Some(Value::Object { entries, .. }) if entries.len() == 1);
    if kept.is_empty() && only_ext {
        return remove_prop(path, text, element, "extLst")
            .into_iter()
            .collect();
    }
    vec![Patch::new(
        path,
        range.clone(),
        format!("[{}]", kept.join(", ")),
    )]
}

/// Whether an element named `name` calls `Narration`, by its name or through a namespace
/// import (`SG.Narration`); the name is reserved, so no other component takes it.
pub(crate) fn is_narration(name: &str) -> bool {
    name.rsplit('.').next() == Some("Narration")
}

/// Whether the transition object `value` holds no effect, only what [`BARE_TRANSITION`] names.
fn bare(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Object { entries, .. })
        if entries.iter().all(|(k, _)| BARE_TRANSITION.contains(&k.as_str())))
}

/// The patches that take `advTm` off the slide's transition: off the `transition` prop, or off
/// both transitions of the alternate content one stands in; a transition left bare goes whole.
pub(crate) fn clear_advance(path: &str, text: &str, element: &ElementRanges) -> Vec<Patch> {
    if let Some(value) = element.value_at(&["transition"]) {
        if bare(Some(value)) {
            return remove_prop(path, text, element, "transition")
                .into_iter()
                .collect();
        }
        return set_entry(path, text, element, "transition", &[], "advTm", None, "");
    }
    let mut patches = Vec::new();
    for alternate in children(path, text, element, is_alternate) {
        let branches: Vec<ElementRanges> = children(path, text, &alternate, any)
            .into_iter()
            .filter(|c| c.attribute("transition").is_some())
            .collect();
        if branches.is_empty() {
            continue;
        }
        if branches.iter().all(|c| bare(c.value_at(&["transition"]))) {
            patches.push(removal(path, text, &alternate.range));
        } else {
            patches.extend(
                branches
                    .iter()
                    .flat_map(|c| set_entry(path, text, c, "transition", &[], "advTm", None, "")),
            );
        }
    }
    patches
}

/// The `TIMING` tag value of clicks made at `clicks_ms` from the slide's start: each click's
/// seconds since the one before, the first since the slide's start.
pub(crate) fn timing_value(clicks_ms: &[u32]) -> String {
    let mut out = String::new();
    let mut last = 0u32;
    for &at in clicks_ms {
        let gap = at.saturating_sub(last);
        last = at;
        out.push('|');
        let whole = gap / 1000;
        let fraction = gap % 1000;
        if fraction == 0 {
            out.push_str(&whole.to_string());
        } else {
            let digits = format!("{fraction:03}");
            out.push_str(&format!("{whole}.{}", digits.trim_end_matches('0')));
        }
    }
    out
}

/// A JavaScript string literal.
pub(crate) fn js(s: &str) -> String {
    format!("{s:?}")
}

/// The patch that writes the prop `name` of `element` as `{value}`, over the one it has or
/// after its tag name.
pub(crate) fn set_prop(path: &str, element: &ElementRanges, name: &str, value: &str) -> Patch {
    match element.attribute(name) {
        Some(a) => Patch::new(path, a.range.clone(), format!("{name}={{{value}}}")),
        None => Patch::insert(path, element.name_range.end, format!(" {name}={{{value}}}")),
    }
}

/// The patches that write `advTm` on the slide's transition: on the `transition` prop, or on
/// both transitions of the alternate content a transition the writer keeps as read stands in
/// (a `p14:dur` of 2000 and a speed alone, PowerPoint's own form for a recorded slide). A
/// slide with no transition takes `fresh`, a transition object whose `advTm` is the empty
/// string.
pub(crate) fn set_advance(
    path: &str,
    text: &str,
    element: &ElementRanges,
    value: &str,
    fresh: &str,
) -> Vec<Patch> {
    if element.attribute("transition").is_none() {
        let alternates: Vec<ElementRanges> = children(path, text, element, is_alternate)
            .into_iter()
            .flat_map(|a| children(path, text, &a, any))
            .filter(|c| c.attribute("transition").is_some())
            .collect();
        if !alternates.is_empty() {
            return alternates
                .iter()
                .flat_map(|c| set_entry(path, text, c, "transition", &[], "advTm", Some(value), ""))
                .collect();
        }
    }
    set_entry(
        path,
        text,
        element,
        "transition",
        &[],
        "advTm",
        Some(value),
        fresh,
    )
}

/// The patch that takes out the child at `range`, its line too where it stands alone on one.
pub(crate) fn removal(path: &str, text: &str, range: &Range<usize>) -> Patch {
    let start = text[..range.start]
        .rfind('\n')
        .map_or(range.start, |n| n + 1);
    let start = if text[start..range.start].trim().is_empty() {
        start
    } else {
        range.start
    };
    let end = if text[range.end..].starts_with('\n') {
        range.end + 1
    } else {
        range.end
    };
    Patch::new(path, start..end, "")
}

/// Whether an element named `name` is alternate content.
fn is_alternate(name: &str) -> bool {
    name == "AlternateContent"
}

/// Every element, whatever its name.
pub(crate) fn any(_name: &str) -> bool {
    true
}

/// The name `element`, the text of a JSX element, is written with.
pub(crate) fn tag_name(element: &str) -> &str {
    element
        .trim_start_matches('<')
        .trim_start()
        .split(|c: char| c.is_whitespace() || matches!(c, '/' | '>' | '<'))
        .next()
        .unwrap_or_default()
}

/// The child elements of `element` whose name `named` takes. The source is read once for each of
/// them, so a caller that wants a few of a slide's shapes says which.
pub(crate) fn children(
    path: &str,
    text: &str,
    element: &ElementRanges,
    named: fn(&str) -> bool,
) -> Vec<ElementRanges> {
    element
        .parts
        .iter()
        .filter_map(|part| {
            let ChildPart::Element(range) = part else {
                return None;
            };
            if !named(tag_name(&text[range.clone()])) {
                return None;
            }
            let (line, column) = position(text, range.start);
            let at = Source {
                file: path.to_string(),
                line,
                column,
                end_line: line,
                end_column: column,
            };
            element_at(path, text, &at).ok().flatten()
        })
        .collect()
}

/// The patch that takes the prop `name` off `element`, with the whitespace before it.
pub(crate) fn remove_prop(
    path: &str,
    text: &str,
    element: &ElementRanges,
    name: &str,
) -> Option<Patch> {
    let a = element.attribute(name)?;
    let start = text[..a.range.start].trim_end().len();
    Some(Patch::new(path, start..a.range.end, ""))
}

/// The patches that write the entry `key` of the object at `object` under the prop `prop`
/// as `value` (a TSX expression), or take it out (`None`). A prop the element lacks is
/// written as `fresh` with the entry's value put in its empty string.
#[allow(clippy::too_many_arguments)]
pub(crate) fn set_entry(
    path: &str,
    text: &str,
    element: &ElementRanges,
    prop: &str,
    object: &[&str],
    key: &str,
    value: Option<&str>,
    fresh: &str,
) -> Vec<Patch> {
    let mut at = vec![prop];
    at.extend_from_slice(object);
    let Some(Value::Object { range, entries }) = element.value_at(&at) else {
        return match value {
            Some(v) if object.is_empty() && element.attribute(prop).is_none() => {
                vec![set_prop(path, element, prop, &fresh.replacen("\"\"", v, 1))]
            }
            _ => Vec::new(),
        };
    };
    object_entry(path, text, range, entries, key, value)
}

/// The patches that write `key` in the object literal at `range` as `value`, or take it out.
pub(crate) fn object_entry(
    path: &str,
    text: &str,
    range: &Range<usize>,
    entries: &[(String, Value)],
    key: &str,
    value: Option<&str>,
) -> Vec<Patch> {
    let found = entries.iter().position(|(k, _)| k == key);
    match (found, value) {
        (Some(i), Some(v)) => vec![Patch::new(path, entries[i].1.range(), v)],
        (None, Some(v)) => {
            let body = &text[range.start + 1..range.end - 1];
            let entry = format!("{key}: {v}");
            if body.trim().is_empty() {
                vec![Patch::new(path, range.clone(), format!("{{ {entry} }}"))]
            } else {
                vec![Patch::insert(path, range.start + 1, format!(" {entry},"))]
            }
        }
        (Some(i), None) => {
            // From the entry's key to the start of the next entry's, or back to the end of
            // the one before for the last.
            let start = entry_start(text, range, &entries[i].1);
            let end = match entries.get(i + 1) {
                Some((_, next)) => entry_start(text, range, next),
                None => entries[i].1.range().end,
            };
            let start = if entries.get(i + 1).is_none() && i > 0 {
                entries[i - 1].1.range().end
            } else {
                start
            };
            if entries.len() == 1 {
                vec![Patch::new(path, range.clone(), "{}")]
            } else {
                vec![Patch::new(path, start..end, "")]
            }
        }
        (None, None) => Vec::new(),
    }
}

/// Where the entry whose value is `value` starts: its key, after the comma or brace before it.
pub(crate) fn entry_start(text: &str, object: &Range<usize>, value: &Value) -> usize {
    let before = &text[object.start..value.range().start];
    let at = before.rfind([',', '{']).map_or(0, |i| i + 1);
    let skipped = before[at..].len() - before[at..].trim_start().len();
    object.start + at + skipped
}

/// The patches that write the slide's `TIMING` tag (its `tags` prop's, else
/// `cSld.custDataLst.tags.rId.TIMING`) as `value`, or take it out with what holds only it.
pub(crate) fn set_timing_tag(
    path: &str,
    text: &str,
    element: &ElementRanges,
    value: Option<&str>,
) -> Vec<Patch> {
    // A slide written with the `tags` prop keeps its tags there.
    if let Some(Value::Object { range, entries }) = element.value_at(&["tags"]) {
        return object_entry(
            path,
            text,
            range,
            entries,
            "TIMING",
            value.map(js).as_deref(),
        );
    }
    let tags = element.value_at(&["cSld", "custDataLst", "tags", "rId"]);
    match (tags, value) {
        (Some(Value::Object { range, entries }), Some(v)) => {
            object_entry(path, text, range, entries, "TIMING", Some(&js(v)))
        }
        (Some(Value::Object { entries, .. }), None) => {
            let others = entries.iter().any(|(k, _)| k != "TIMING");
            if others {
                let Some(Value::Object { range, entries }) = tags else {
                    return Vec::new();
                };
                object_entry(path, text, range, entries, "TIMING", None)
            } else {
                match element.value_at(&["cSld"]) {
                    Some(Value::Object { range, entries }) => {
                        object_entry(path, text, range, entries, "custDataLst", None)
                    }
                    _ => Vec::new(),
                }
            }
        }
        (_, Some(v)) => {
            let tag = format!("{{ tags: {{ rId: {{ TIMING: {} }} }} }}", js(v));
            match element.value_at(&["cSld"]) {
                Some(Value::Object { range, entries }) => {
                    object_entry(path, text, range, entries, "custDataLst", Some(&tag))
                }
                _ => vec![set_prop(
                    path,
                    element,
                    "cSld",
                    &format!("{{ custDataLst: {tag} }}"),
                )],
            }
        }
        (_, None) => Vec::new(),
    }
}
