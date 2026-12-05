//! Usage: dump-bindings <out.json>
//! Writes every schema row the model binds: `[owner, xml, kind, rust, component]`, with
//! a choice field expanded into one row per variant and a token enum into one row per
//! token. `component` is the prop a deck writes the row with (`Registry::component_of`),
//! empty when no component can write it; a token is written as a prop's value.

use std::process::ExitCode;

use typeslides_model::schema;
use typecore_ooxml::FieldKind;
use typeslides_registry::Registry;
use typeslides_registry::PRESENTATION_COMPONENTS;

fn main() -> ExitCode {
    let Some(out) = std::env::args().nth(1) else {
        eprintln!("usage: dump-bindings <out.json>");
        return ExitCode::from(2);
    };
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let component = |ct: &str, xml: &str| registry.component_of(ct, xml).unwrap_or_default();
    let mut rows = Vec::new();
    for t in schema::bindings() {
        for f in t.fields {
            match (f.kind, f.choice) {
                (FieldKind::Choice, Some(choice)) => {
                    for v in choice().variants {
                        rows.push(format!("[{:?}, {:?}, \"Child\", {:?}, {:?}]", t.ct, v.xml, format!("{}.{}::{}", t.rust, f.field, v.variant), component(t.ct, v.xml)));
                    }
                }
                (FieldKind::Attribute, _) => rows.push(format!("[{:?}, {:?}, \"Attribute\", {:?}, {:?}]", t.ct, f.xml, format!("{}.{}", t.rust, f.field), component(t.ct, f.xml))),
                (FieldKind::Child, _) => rows.push(format!("[{:?}, {:?}, \"Child\", {:?}, {:?}]", t.ct, f.xml, format!("{}.{}", t.rust, f.field), component(t.ct, f.xml))),
                _ => {}
            }
        }
    }
    for t in schema::token_bindings() {
        for tok in t.tokens {
            rows.push(format!("[{:?}, {:?}, \"Token\", \"\", \"value\"]", t.st, tok));
        }
    }
    match std::fs::write(&out, format!("[\n{}\n]\n", rows.join(",\n"))) {
        Ok(()) => {
            println!("{} binding rows", rows.len());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{out}: {e}");
            ExitCode::from(2)
        }
    }
}
