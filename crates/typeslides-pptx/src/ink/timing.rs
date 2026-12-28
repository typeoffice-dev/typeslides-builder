//! The timing of a slide whose content parts are taken out: an effect on one of them, or started
//! by one, is written so that nothing names a shape the slide has no more
//! ([`timing_shapes`]). A slide whose timing names none of them keeps its bytes.

use std::collections::BTreeSet;
use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_ooxml::write_fragment;
use typeslides_model::read_part;
use typeslides_model::schema::p;
use typeslides_model::timing_shapes;

use super::bom;

/// A `p:timing` of a slide part: a slide states one, or one in each branch of its alternate content.
struct Stated {
    range: Range<usize>,
    /// The namespaces declared above it, as attributes.
    namespaces: String,
}

/// `xml`, a slide part, with no timing that names a shape of `gone`.
pub(super) fn without_shapes(xml: Vec<u8>, gone: &BTreeSet<&str>) -> Result<Vec<u8>, String> {
    let mut out = xml;
    let timings = timings(&out)?;
    for Stated { range, namespaces } in timings.into_iter().rev() {
        const NAME_END: &str = "timing";
        let written = str::from_utf8(&out[range.clone()]).map_err(|e| e.to_string())?;
        let at = written.find(NAME_END).map_or(0, |at| at + NAME_END.len());
        let alone = format!("{}{namespaces}{}", &written[..at], &written[at..]);
        let mut timing: p::SlideTiming = read_part(alone.as_bytes()).map_err(|e| e.to_string())?;
        if !timing_shapes::without_shapes(&mut timing, gone) {
            continue;
        }
        let left = match timing_shapes::is_empty(&timing) {
            true => String::new(),
            false => write_fragment(&timing, "p:timing"),
        };
        out.splice(range, left.into_bytes());
    }
    Ok(out)
}

/// The timings `xml` states, in the order they stand.
fn timings(xml: &[u8]) -> Result<Vec<Stated>, String> {
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut out: Vec<Stated> = Vec::new();
    // The namespaces each open element declares, by the name of the declaration.
    let mut open: Vec<Vec<(String, String)>> = Vec::new();
    let mut timing: Option<(usize, usize)> = None;
    let skip = bom(xml);
    loop {
        let position = |at: u64| usize::try_from(at).map_err(|e| e.to_string());
        let start = position(reader.buffer_position())? + skip;
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| e.to_string())?;
        let end = position(reader.buffer_position())? + skip;
        match &event {
            Event::Start(e) => {
                if timing.is_none() && e.local_name().as_ref() == "timing" {
                    timing = Some((open.len(), start));
                    let own = declared(e);
                    let mut above: Vec<(String, String)> = Vec::new();
                    // The nearest declaration of a name counts.
                    for (name, uri) in open.iter().rev().flatten() {
                        if !own.iter().chain(&above).any(|(n, _)| n == name) {
                            above.push((name.clone(), uri.clone()));
                        }
                    }
                    out.push(Stated {
                        range: start..end,
                        namespaces: above
                            .iter()
                            .map(|(name, uri)| format!(" {name}=\"{uri}\""))
                            .collect(),
                    });
                }
                open.push(declared(e));
            }
            Event::End(_) => {
                open.pop().ok_or("an end tag closes nothing")?;
                if let (Some((depth, from)), Some(last)) = (timing, out.last_mut())
                    && depth == open.len()
                {
                    last.range = from..end;
                    timing = None;
                }
            }
            Event::Eof => return Ok(out),
            _ => {}
        }
        buf.clear();
    }
}

/// The namespace declarations of `element`, each its name and its value as written.
fn declared(element: &BytesStart<'_>) -> Vec<(String, String)> {
    element
        .attributes()
        .with_checks(false)
        .flatten()
        .filter(|a| a.key.as_ref().starts_with("xmlns"))
        .map(|a| (a.key.as_ref().to_string(), a.value.to_string()))
        .collect()
}
