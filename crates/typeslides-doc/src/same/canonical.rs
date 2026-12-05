//! Tier B's canonical form of a part's XML: shape numbers renumbered in document order with
//! the references to them remapped, field GUIDs numbered, the elements' creation IDs and the
//! spell-check state of run properties left out.

use std::collections::BTreeMap;

use typecore_model::ids::ELEMENT_CREATION_ID_URI;
use typeslides_model::references::SHAPE_REFERENCES;
use typeslides_registry::restructure::SPELL_CHECK_STATE;

/// An XML element read for comparison: its name, attributes and text, with its children.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Element {
    /// The local name.
    pub(super) name: String,
    /// The attributes by qualified name (`r:id`, `sz`).
    pub(super) attributes: BTreeMap<String, String>,
    /// The text directly inside it, trimmed of nothing.
    pub(super) text: String,
    pub(super) children: Vec<Element>,
}

pub(super) fn read_element(node: roxmltree::Node<'_, '_>) -> Element {
    let doc = node.document();
    let qualified = |ns: Option<&str>, local: &str| -> String {
        match ns.and_then(|uri| doc.root_element().lookup_prefix(uri)) {
            Some(prefix) if !prefix.is_empty() => format!("{prefix}:{local}"),
            _ => local.to_string(),
        }
    };
    Element {
        name: node.tag_name().name().to_string(),
        attributes: node
            .attributes()
            .map(|a| (qualified(a.namespace(), a.name()), a.value().to_string()))
            .collect(),
        text: node
            .children()
            .filter(|c| c.is_text())
            .filter_map(|c| c.text())
            .collect(),
        children: node
            .children()
            .filter(|c| c.is_element())
            .map(read_element)
            .collect(),
    }
}

/// Renumbers the shape numbers (`cNvPr@id`) of a part in document order from 1 and remaps
/// every shape reference ([`SHAPE_REFERENCES`]) to them, and numbers the field GUIDs
/// (`a:fld@id`) in document order, and leaves out each element's `a16:creationId`, an
/// identifier the build makes from provenance as it makes shape numbers, and the spell-check
/// state PowerPoint recomputes ([`SPELL_CHECK_STATE`]), a run property element left stating
/// nothing with it: tier B's canonical form. A slide's `p14:creationId` is left as it is.
pub(super) fn canonicalise(root: &mut Element) {
    let mut numbers: BTreeMap<String, String> = BTreeMap::new();
    collect_numbers(root, &mut numbers);
    let mut fields = 0;
    remap(root, &numbers, &mut fields);
}

/// The elements of DrawingML run properties.
const RUN_PROPERTIES: &[&str] = &["rPr", "endParaRPr", "defRPr"];

/// Joins each run of a paragraph into the run before it when both hold only their run
/// properties and text and state the same properties: PowerPoint writes them as one when it
/// saves (testing/powerpoint-probes/run-merge).
fn join_runs(p: &mut Element) {
    let mut i = 1;
    while i < p.children.len() {
        let (a, b) = (&p.children[i - 1], &p.children[i]);
        let parts = |r: &Element| -> Option<(Option<Element>, String)> {
            if r.name != "r" || !r.attributes.is_empty() {
                return None;
            }
            let mut props = None;
            let mut text = None;
            for c in &r.children {
                match c.name.as_str() {
                    "rPr" if props.is_none() => props = Some(c.clone()),
                    "t" if text.is_none() => text = Some(c.text.clone()),
                    _ => return None,
                }
            }
            Some((props, text?))
        };
        match (parts(a), parts(b)) {
            (Some((pa, ta)), Some((pb, tb))) if pa == pb => {
                let joined = ta + &tb;
                p.children.remove(i);
                if let Some(t) = p.children[i - 1]
                    .children
                    .iter_mut()
                    .find(|c| c.name == "t")
                {
                    t.text = joined;
                }
            }
            _ => i += 1,
        }
    }
}

fn collect_numbers(e: &Element, numbers: &mut BTreeMap<String, String>) {
    if e.name == "cNvPr"
        && let Some(id) = e.attributes.get("id")
        && !numbers.contains_key(id)
    {
        let n = numbers.len() + 1;
        numbers.insert(id.clone(), n.to_string());
    }
    for c in &e.children {
        collect_numbers(c, numbers);
    }
}

fn remap(e: &mut Element, numbers: &BTreeMap<String, String>, fields: &mut usize) {
    if e.name == "cNvPr"
        && let Some(id) = e.attributes.get("id").cloned()
        && let Some(n) = numbers.get(&id)
    {
        if let Some(name) = e.attributes.get_mut("name") {
            renumber_default_name(name, &id, n);
        }
        e.attributes.insert("id".into(), n.clone());
    }
    if e.name == "fld"
        && let Some(id) = e.attributes.get_mut("id")
    {
        *fields += 1;
        *id = format!("field-{fields}");
    }
    if RUN_PROPERTIES.contains(&e.name.as_str()) {
        for attribute in SPELL_CHECK_STATE {
            e.attributes.remove(*attribute);
        }
    }
    for (element, attribute) in SHAPE_REFERENCES {
        let local = element.rsplit(':').next().unwrap_or(element);
        if e.name == local
            && let Some(v) = e.attributes.get_mut(*attribute)
            && let Some(n) = numbers.get(v.as_str())
        {
            *v = n.clone();
        }
    }
    if e.name == "cNvPr" {
        drop_creation_id(e);
    }
    for c in &mut e.children {
        remap(c, numbers, fields);
    }
    // A run property element that states nothing once its spell-check state is out is the
    // same as none.
    e.children.retain(|c| {
        !(RUN_PROPERTIES.contains(&c.name.as_str())
            && c.attributes.is_empty()
            && c.children.is_empty()
            && c.text.is_empty())
    });
    if e.name == "p" {
        join_runs(e);
    }
}

/// The default name the writer gives an unnamed element (`typeslides_model::names`) ends in
/// its shape number less one: renumbered with the shape, as part of the number.
fn renumber_default_name(name: &mut String, id: &str, renumbered: &str) {
    let (Ok(old), Ok(new)) = (id.parse::<i64>(), renumbered.parse::<i64>()) else {
        return;
    };
    if let Some(word) = name.strip_suffix(&format!(" {}", old.saturating_sub(1))) {
        *name = format!("{word} {}", new.saturating_sub(1));
    }
}

/// Takes the `a16:creationId` extension out of a `p:cNvPr`'s extension list, and the list
/// with it when nothing else is left in it.
fn drop_creation_id(c_nv_pr: &mut Element) {
    for list in c_nv_pr.children.iter_mut().filter(|c| c.name == "extLst") {
        list.children.retain(|ext| {
            !(ext.name == "ext"
                && ext.attributes.get("uri").map(String::as_str) == Some(ELEMENT_CREATION_ID_URI))
        });
    }
    c_nv_pr
        .children
        .retain(|c| !(c.name == "extLst" && c.children.is_empty()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two elements that differ only in their creation IDs are the same at tier B, and an
    /// element with one is the same as one without.
    #[test]
    fn canonical_form_leaves_out_the_creation_id() {
        let shape = |ext: &str| {
            let x = format!(
                r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:a16="http://schemas.microsoft.com/office/drawing/2014/main"><p:nvSpPr><p:cNvPr id="2" name="x">{ext}</p:cNvPr></p:nvSpPr></p:sp>"#
            );
            let d = roxmltree::Document::parse(&x).expect("parses");
            let mut e = read_element(d.root_element());
            canonicalise(&mut e);
            e
        };
        let id = |g: &str| {
            format!(r#"<a:ext uri="{ELEMENT_CREATION_ID_URI}"><a16:creationId id="{g}"/></a:ext>"#)
        };
        let other = r#"<a:ext uri="{C183D7F6-B498-43B3-948B-1728B52AA6E4}"><x/></a:ext>"#;
        assert_eq!(
            shape(&format!("<a:extLst>{}</a:extLst>", id("{A}"))),
            shape("")
        );
        assert_eq!(
            shape(&format!("<a:extLst>{}{other}</a:extLst>", id("{A}"))),
            shape(&format!("<a:extLst>{}{other}</a:extLst>", id("{B}")))
        );
        assert_ne!(shape(&format!("<a:extLst>{other}</a:extLst>")), shape(""));
    }

    #[test]
    fn canonical_form_renumbers_shapes_and_remaps_their_references() {
        let xml = |a: &str, b: &str| {
            format!(
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:cNvPr id="{a}" name="x"/></p:nvSpPr></p:sp><p:sp><p:nvSpPr><p:cNvPr id="{b}" name="y"/></p:nvSpPr></p:sp></p:spTree></p:cSld><p:timing><p:spTgt spid="{b}"/></p:timing></p:sld>"#
            )
        };
        let read = |x: &str| {
            let d = roxmltree::Document::parse(x).expect("parses");
            let mut e = read_element(d.root_element());
            canonicalise(&mut e);
            e
        };
        assert_eq!(read(&xml("17", "4242")), read(&xml("901", "5")));
        // A reference to the other shape is a different deck.
        let other = xml("17", "4242").replace("spid=\"4242\"", "spid=\"17\"");
        assert_ne!(read(&xml("17", "4242")), read(&other));
    }

    /// A default name is the kind's word and the shape number less one: it follows the number
    /// it is made from, and a name of another number is compared as written.
    #[test]
    fn canonical_form_renumbers_a_default_name_with_its_shape() {
        let xml = |id: &str, name: &str| {
            format!(
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/></p:nvSpPr></p:sp></p:spTree></p:cSld></p:sld>"#
            )
        };
        let read = |x: &str| {
            let d = roxmltree::Document::parse(x).expect("parses");
            let mut e = read_element(d.root_element());
            canonicalise(&mut e);
            e
        };
        assert_eq!(
            read(&xml("1566056694", "Title 1566056693")),
            read(&xml("1970468906", "Title 1970468905"))
        );
        assert_ne!(read(&xml("17", "Title 16")), read(&xml("18", "Title 16")));
    }

    /// Two runs that differ only in their spell-check state are the same run at tier B; a
    /// language is a value the text applies and is compared.
    #[test]
    fn canonical_form_leaves_out_the_spell_check_state() {
        let run = |attributes: &str| {
            let x = format!(
                r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr {attributes}/><a:t>x</a:t></a:r><a:endParaRPr {attributes}/></a:p>"#
            );
            let d = roxmltree::Document::parse(&x).expect("parses");
            let mut e = read_element(d.root_element());
            canonicalise(&mut e);
            e
        };
        assert_eq!(
            run(r#"lang="en-US" dirty="0" err="1" smtClean="0""#),
            run(r#"lang="en-US""#)
        );
        assert_ne!(run(r#"lang="en-US""#), run(r#"lang="ko-KR""#));
    }

    /// Two adjacent runs that state the same properties, once their spell-check state is out,
    /// are one run at tier B; runs in two languages stay two.
    #[test]
    fn canonical_form_joins_runs_that_state_the_same_properties() {
        let p = |runs: &str| {
            let x = format!(
                r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{runs}</a:p>"#
            );
            let d = roxmltree::Document::parse(&x).expect("parses");
            let mut e = read_element(d.root_element());
            canonicalise(&mut e);
            e
        };
        assert_eq!(
            p(
                r#"<a:r><a:rPr lang="en-US" dirty="0"/><a:t>Hello </a:t></a:r><a:r><a:rPr lang="en-US" err="1"/><a:t>world</a:t></a:r>"#
            ),
            p(r#"<a:r><a:rPr lang="en-US"/><a:t>Hello world</a:t></a:r>"#)
        );
        assert_ne!(
            p(
                r#"<a:r><a:rPr lang="en-US"/><a:t>Hello </a:t></a:r><a:r><a:rPr lang="de-DE"/><a:t>world</a:t></a:r>"#
            ),
            p(r#"<a:r><a:rPr lang="en-US"/><a:t>Hello world</a:t></a:r>"#)
        );
    }
}
