//! Usage: opaque <deck-list.txt>
//! Counts the opaque fragments typed parts keep, by the namespace of their root
//! element, by writing each typed part and finding what its codec did not type.
//! An opaque fragment in a modelled namespace is a row the model does not read, and so
//! is an undeclared attribute; both are counted.

use std::collections::BTreeMap;

fn main() {
    let list = std::env::args().nth(1).expect("deck list");
    let mut by_ns: BTreeMap<String, usize> = BTreeMap::new();
    let mut examples: BTreeMap<String, String> = BTreeMap::new();
    let mut attrs: BTreeMap<String, usize> = BTreeMap::new();
    for path in std::fs::read_to_string(list).expect("list").lines().filter(|l| !l.is_empty()) {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let Ok(p) = typeslides_pptx::read(&bytes) else { continue };
        for part in &p.parts {
            if let typeslides_pptx::Content::Typed { root, .. } = &part.content {
                for (owner, attr) in root.undeclared_attributes() {
                    let prefix = attr.split_once(':').map_or("", |(p, _)| p).to_string();
                    *attrs.entry(prefix.clone()).or_default() += 1;
                    examples.entry(format!("@{attr} in {owner}")).or_insert_with(|| path.rsplit('/').next().unwrap_or("").to_string());
                }
                for (owner, o) in root.opaque_fragments() {
                    let (uri, local) = o.root_name().unwrap_or_default();
                    let prefix = typecore_ooxml::NAMESPACES.iter().find(|(_, u)| *u == uri).map_or(uri.clone(), |(p, _)| p.to_string());
                    *by_ns.entry(prefix.clone()).or_default() += 1;
                    examples.entry(format!("{prefix}:{local} in {owner}")).or_insert_with(|| path.rsplit('/').next().unwrap_or("").to_string());
                }
            }
        }
    }
    for (k, v) in &by_ns {
        println!("{v:6} {k}");
    }
    for (k, v) in &attrs {
        println!("{v:6} undeclared attributes with prefix {k:?}");
    }
    for (q, e) in examples.iter().take(40) {
        println!("  {q}: {e}");
    }
}
