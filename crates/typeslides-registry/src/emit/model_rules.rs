//! The model validation rules the registry's definitions decide, generated into
//! `typeslides-model`: the elements and attributes that name a shape of their part
//! ([`Registry::shape_references`]), which the model checks against the part's shape IDs.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use typecore_ooxml::FieldKind;

use super::prelude::HEADER_JS;
use crate::Registry;

/// Every element that names a shape of its part, with the attribute that names it: each
/// element of a shape reference type ([`Registry::shape_references`]) any type declares, as a field or a choice variant.
pub(super) fn shape_reference_elements(
    registry: &Registry,
) -> BTreeSet<(&'static str, &'static str)> {
    let mut out = BTreeSet::new();
    for t in registry.types() {
        for f in t.fields {
            let mut elements: Vec<(&'static str, &'static str)> = Vec::new();
            if let Some(e) = f.element {
                elements.push((f.xml, e().ct));
            }
            if f.kind == FieldKind::Choice
                && let Some(choice) = f.choice
            {
                for v in choice().variants {
                    if let Some(e) = v.element(crate::EXTENSIONS) {
                        elements.push((v.xml, e().ct));
                    }
                }
            }
            for (xml, ct) in elements {
                for (_, attr) in registry.shape_references().filter(|(c, _)| *c == ct) {
                    out.insert((xml, *attr));
                }
            }
        }
    }
    out
}

/// `crates/typeslides-model/src/references/generated.rs`.
pub(super) fn shape_references(registry: &Registry) -> String {
    let mut out = HEADER_JS.to_string();
    out.push_str("\n/// The elements that name a shape of their part, and the attribute that names it.\npub const SHAPE_REFERENCES: &[(&str, &str)] = &[\n");
    for (element, attr) in shape_reference_elements(registry) {
        let _ = writeln!(out, "    ({element:?}, {attr:?}),");
    }
    out.push_str("];\n");
    out
}
