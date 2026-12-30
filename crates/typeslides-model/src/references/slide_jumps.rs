//! Slide jumps PowerPoint asks to repair, found in written XML: a link (`a:hlinkClick`, or
//! `a:hlinkHover` of a shape and `a:hlinkMouseOver` of words for the pointer) whose action is
//! `ppaction://hlinksldjump` and whose `r:id` is empty or missing, so no relationship names the
//! slide. PowerPoint 16.114 writes that form (with `?num=<n>`) only to the clipboard; a deck holding
//! it on a slide is one it asks to repair (`testing/powerpoint-probes/show-links`,
//! `sidcid-num-only.pptx`; `testing/powerpoint-probes/numbered-jumps` for the other parts).

use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use typecore_ooxml::attribute_value;

/// The DrawingML main namespace, which the elements of links are in.
const DRAWINGML: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// The relationships namespace, which `r:id` is in.
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A slide jump no relationship names the slide of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnlinkedJump {
    /// The element: `a:hlinkClick`, `a:hlinkHover` or `a:hlinkMouseOver`.
    pub element: &'static str,
    /// Its action as written.
    pub action: String,
}

/// Every slide jump of `xml`, in document order, that names its slide by no relationship.
/// Reading stops at the first malformed byte; what was read before it is still judged.
pub fn unlinked_slide_jumps(xml: &str) -> Vec<UnlinkedJump> {
    let mut reader = NsReader::from_str(xml);
    let mut out = Vec::new();
    loop {
        let (ns, event) = match reader.read_resolved_event() {
            Ok((ResolveResult::Bound(ns), event)) => (ns.as_ref() == DRAWINGML, event),
            Ok((_, Event::Eof)) | Err(_) => break,
            Ok((_, event)) => (false, event),
        };
        let (Event::Start(e) | Event::Empty(e)) = event else {
            continue;
        };
        if !ns {
            continue;
        }
        let element = match e.local_name().as_ref() {
            "hlinkClick" => "a:hlinkClick",
            "hlinkHover" => "a:hlinkHover",
            "hlinkMouseOver" => "a:hlinkMouseOver",
            _ => continue,
        };
        let mut action = None;
        let mut r_id = None;
        for a in e.attributes().with_checks(false).flatten() {
            let value = || attribute_value(&a).ok().map(|v| v.into_owned());
            if a.key.as_ref() == "action" {
                action = value();
            } else if a.key.local_name().as_ref() == "id"
                && matches!(
                    reader.resolver().resolve_attribute(a.key).0,
                    ResolveResult::Bound(ns) if ns.as_ref() == RELATIONSHIPS
                )
            {
                r_id = value();
            }
        }
        let Some(action) = action else {
            continue;
        };
        let jump =
            action == "ppaction://hlinksldjump" || action.starts_with("ppaction://hlinksldjump?");
        if jump && r_id.as_deref().is_none_or(|r| r.trim().is_empty()) {
            out.push(UnlinkedJump { element, action });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

    #[test]
    fn a_slide_jump_with_no_relationship_is_found() {
        let xml = format!(
            r#"<x {NS}><a:hlinkClick r:id="" action="ppaction://hlinksldjump?num=2"/><a:hlinkClick r:id="rId3" action="ppaction://hlinksldjump"/><a:hlinkMouseOver action="ppaction://hlinksldjump"/><a:hlinkHover r:id=" " action="ppaction://hlinksldjump"/><a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/><a:hlinkClick r:id="rId4"/></x>"#
        );
        assert_eq!(
            unlinked_slide_jumps(&xml),
            vec![
                UnlinkedJump {
                    element: "a:hlinkClick",
                    action: "ppaction://hlinksldjump?num=2".into()
                },
                UnlinkedJump {
                    element: "a:hlinkMouseOver",
                    action: "ppaction://hlinksldjump".into()
                },
                UnlinkedJump {
                    element: "a:hlinkHover",
                    action: "ppaction://hlinksldjump".into()
                },
            ]
        );
    }

    #[test]
    fn the_namespace_decides_not_the_prefix() {
        let xml = r#"<x xmlns:d="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:q="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:a="urn:other"><d:hlinkClick q:id="rId2" action="ppaction://hlinksldjump"/><a:hlinkClick action="ppaction://hlinksldjump"/></x>"#;
        assert!(unlinked_slide_jumps(xml).is_empty());
    }
}
