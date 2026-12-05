//! The entry points of `@typeslides/components`, each a declaration file and the module
//! the JSX runtime loads: the main entry (authoring tier, authored units), one
//! `primitives/<area>` entry per area and the `preserved` entry (file units).

use std::fmt::Write as _;

use super::prelude::HEADER_JS;
use super::ts::{AUTHORED, Ctx, FILE, declare};
use crate::PRESENTATION_COMPONENTS;
use crate::Registry;
use crate::meta::{AREAS, ComponentMeta, Tier};

/// The main entry's own declarations: the interfaces `typeslides types` extends for one deck.
const DECK_INTERFACES: &str = r#"/** The slide layout ids of the deck: `typeslides types` writes them into `.typeslides/deck.d.ts`, which narrows `Slide.layout` to them. */
export interface DeckLayouts {}
/** The scheme colors the deck's theme defines: `typeslides types` writes them into `.typeslides/deck.d.ts`, which narrows `SchemeColor` to them. */
export interface DeckColors {}
"#;

/// Whether the component writes a model type or a structure, rather than being a library
/// component the builder expands (`library.js` names those).
fn registered(registry: &Registry, meta: &ComponentMeta) -> bool {
    registry.component_names().iter().any(|n| *n == meta.name)
}

/// Whether the component's tag is declared in `@typeslides/library`: a library contract's
/// tag or an alias tag, which this package exports again.
fn from_library(meta: &ComponentMeta) -> bool {
    meta.contract.is_some() || meta.alias_of.is_some()
}

/// The module that `@typeslides/library` is imported as.
const LIBRARY: &str = PRESENTATION_COMPONENTS
    .library
    .expect("a presentation registers its library package");

/// `export { A, B } from "@typeslides/library";` for the tags among `metas` it declares.
fn library_reexport(metas: &[&ComponentMeta]) -> String {
    let names: Vec<&str> = metas
        .iter()
        .filter(|m| from_library(m))
        .map(|m| m.name.as_ref())
        .collect();
    if names.is_empty() {
        return String::new();
    }
    format!("export {{ {} }} from {LIBRARY:?};\n", names.join(", "))
}

fn js_exports(names: &[&ComponentMeta]) -> String {
    let mut out = String::from(HEADER_JS);
    for m in names.iter().filter(|m| !from_library(m)) {
        let _ = writeln!(out, "export const {} = {:?};", m.name, m.name);
    }
    out.push_str(&library_reexport(names));
    out
}

fn declarations(registry: &Registry, metas: &[&ComponentMeta], ctx: Ctx, aliases: bool) -> String {
    let mut out = String::new();
    for m in metas.iter().filter(|m| !from_library(m)) {
        out.push('\n');
        out.push_str(&declare(registry, m, ctx));
        if aliases && let Some(ct) = m.ct {
            let name = registry.component_name(ct);
            let _ = writeln!(
                out,
                "export type {name}Props = {};",
                super::ts::props_ref(registry, ct, ctx)
            );
        }
    }
    out
}

/// The files of every entry point, by their path in the package.
pub(super) fn files(registry: &Registry) -> Vec<(String, String)> {
    let metas = registry.metas();
    let mut out = Vec::new();

    let authoring: Vec<&ComponentMeta> =
        metas.iter().filter(|m| m.tier == Tier::Authoring).collect();
    let mut index = String::from(HEADER_JS);
    index.push_str(
        "import type * as S from \"./schema.js\";\nexport type * from \"./schema.js\";\n",
    );
    // The data files a deck reads (`data.d.ts`, written by hand beside `data.js`).
    index.push_str("export * from \"./data.js\";\n");
    index.push_str(DECK_INTERFACES);
    index.push_str(&declarations(registry, &authoring, AUTHORED, false));
    let reexport = library_reexport(&authoring);
    if !reexport.is_empty() {
        index.push('\n');
        index.push_str(&reexport);
    }
    out.push(("src/index.d.ts".to_string(), index));
    let runtime: Vec<&ComponentMeta> = authoring
        .iter()
        .copied()
        .filter(|m| registered(registry, m))
        .collect();
    out.push(("src/components.js".to_string(), js_exports(&runtime)));
    let library: Vec<&ComponentMeta> = authoring
        .iter()
        .copied()
        .filter(|m| !registered(registry, m))
        .collect();
    out.push(("src/library.js".to_string(), js_exports(&library)));

    for area in AREAS {
        let members: Vec<&ComponentMeta> = metas.iter().filter(|m| m.area == Some(*area)).collect();
        let mut dts = String::from(HEADER_JS);
        dts.push_str("import type * as S from \"../schema.js\";\n");
        dts.push_str(&declarations(registry, &members, FILE, true));
        out.push((format!("src/primitives/{}.d.ts", area.as_str()), dts));
        out.push((
            format!("src/primitives/{}.js", area.as_str()),
            js_exports(&members),
        ));
    }

    let preserved: Vec<&ComponentMeta> =
        metas.iter().filter(|m| m.tier == Tier::Preserved).collect();
    let mut dts = String::from(HEADER_JS);
    dts.push_str("import type * as S from \"./schema.js\";\n");
    dts.push_str(&declarations(registry, &preserved, FILE, false));
    out.push(("src/preserved.d.ts".to_string(), dts));
    out.push(("src/preserved.js".to_string(), js_exports(&preserved)));

    let mut registered_js = String::from(HEADER_JS);
    registered_js.push_str("export const REGISTERED = new Set([\n");
    for name in registry.registered_names() {
        let _ = writeln!(registered_js, "  {name:?},");
    }
    registered_js.push_str("]);\n");
    out.push(("src/registered.js".to_string(), registered_js));
    out
}

impl Registry {
    /// The module a component is imported from: the main entry, its `primitives/<area>`
    /// entry or the preserved entry. With `file_units`, a component that writes a model
    /// type comes from its primitives entry even when the main entry exports it too, as a
    /// tree printed from the model writes the file's own numbers.
    pub fn entry_point(&self, name: &str, file_units: bool) -> Option<String> {
        let meta = self.meta(name)?;
        let main = self.product().package;
        Some(match (meta.tier, meta.area) {
            (Tier::Preserved, _) => format!("{main}/preserved"),
            (Tier::Authoring, Some(area)) if file_units => {
                format!("{main}/primitives/{}", area.as_str())
            }
            (Tier::Authoring, _) => main.to_string(),
            (Tier::Primitive, Some(area)) => format!("{main}/primitives/{}", area.as_str()),
            (Tier::Primitive, None) => main.to_string(),
        })
    }
}
