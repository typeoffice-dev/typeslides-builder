//! The presentation's modules for the script host of `typecore-script`: the modules of
//! `@typeslides/components` and `@typeslides/library`, which are compiled in, and the
//! library's tree design modules, the registry's TSX sources transformed once per process when
//! first loaded ([`PRESENTATION_MODULES`]). [`evaluate`], [`evaluate_with_host`] and
//! [`Evaluator`] evaluate a deck with them.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::{LazyLock, OnceLock};

use typecore_registry::ProductComponents;
use typecore_script::{Evaluated, Host, ModuleSources, ProductModules, ScriptError};
use typeslides_author::transform;
use typeslides_registry::{
    PRESENTATION_COMPONENTS, Registry, presentation_library, presentation_package,
};
// The evaluator and the entry points below share their names with the shared ones they wrap,
// which are named through the crate.
use typecore_script as shared;

/// The modules of `@typeslides/components`, by module name.
const COMPONENTS: &[(&str, &str)] = &[
    (
        presentation_package!(),
        include_str!("../../../packages/components/src/index.js"),
    ),
    (
        concat!(presentation_package!(), "/components.js"),
        include_str!("../../../packages/components/src/components.js"),
    ),
    (
        concat!(presentation_package!(), "/library.js"),
        include_str!("../../../packages/components/src/library.js"),
    ),
    // The library's tags, which the package's `library.js` exports again.
    (
        presentation_library!(),
        include_str!("../../../packages/library/src/index.js"),
    ),
    // The tree designs the JSX runtime runs in a call's place. Their modules are the
    // registry's TSX sources, transformed when first loaded.
    (
        concat!(presentation_library!(), "/designs.js"),
        include_str!("../../../packages/library/src/designs.js"),
    ),
    (
        concat!(presentation_package!(), "/data.js"),
        include_str!("../../../packages/components/src/data.js"),
    ),
    (
        concat!(presentation_package!(), "/registered.js"),
        include_str!("../../../packages/components/src/registered.js"),
    ),
    // The name JSX compiles against is the same module as the one the package's own
    // modules import, so the runtime keeps one record of what it made.
    (
        concat!(presentation_package!(), "/jsx-dev-runtime"),
        "export * from \"./jsx-dev-runtime.js\";\n",
    ),
    (
        concat!(presentation_package!(), "/jsx-dev-runtime.js"),
        include_str!("../../../packages/components/src/jsx-dev-runtime.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-designs.js"),
        include_str!("../../../packages/components/src/jsx-designs.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-elements.js"),
        include_str!("../../../packages/components/src/jsx-elements.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-frames.js"),
        include_str!("../../../packages/components/src/jsx-frames.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-links.js"),
        include_str!("../../../packages/components/src/jsx-links.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-positions.js"),
        include_str!("../../../packages/components/src/jsx-positions.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-reading.js"),
        include_str!("../../../packages/components/src/jsx-reading.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-relink.js"),
        include_str!("../../../packages/components/src/jsx-relink.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-runs.js"),
        include_str!("../../../packages/components/src/jsx-runs.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-taking.js"),
        include_str!("../../../packages/components/src/jsx-taking.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-values.js"),
        include_str!("../../../packages/components/src/jsx-values.js"),
    ),
    (
        concat!(presentation_package!(), "/jsx-runtime"),
        include_str!("../../../packages/components/src/jsx-runtime.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/slide"),
        include_str!("../../../packages/components/src/primitives/slide.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/shape"),
        include_str!("../../../packages/components/src/primitives/shape.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/drawing"),
        include_str!("../../../packages/components/src/primitives/drawing.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/text"),
        include_str!("../../../packages/components/src/primitives/text.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/table"),
        include_str!("../../../packages/components/src/primitives/table.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/theme"),
        include_str!("../../../packages/components/src/primitives/theme.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/timing"),
        include_str!("../../../packages/components/src/primitives/timing.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/media"),
        include_str!("../../../packages/components/src/primitives/media.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/chart"),
        include_str!("../../../packages/components/src/primitives/chart.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/diagram"),
        include_str!("../../../packages/components/src/primitives/diagram.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/math"),
        include_str!("../../../packages/components/src/primitives/math.js"),
    ),
    (
        concat!(presentation_package!(), "/primitives/revision"),
        include_str!("../../../packages/components/src/primitives/revision.js"),
    ),
    (
        concat!(presentation_package!(), "/preserved"),
        include_str!("../../../packages/components/src/preserved.js"),
    ),
];

/// The presentation's modules: the compiled-in ones, and the library's designs and the
/// component names, each made on first use.
pub struct PresentationModules {
    designs: OnceLock<BTreeMap<String, Result<String, String>>>,
    names: OnceLock<Vec<String>>,
}

/// The presentation's modules for the script host.
pub static PRESENTATION_MODULES: LazyLock<PresentationModules> =
    LazyLock::new(|| PresentationModules {
        designs: OnceLock::new(),
        names: OnceLock::new(),
    });

impl ProductModules for PresentationModules {
    fn components(&self) -> &'static ProductComponents {
        &PRESENTATION_COMPONENTS
    }

    fn modules(&self) -> &'static [(&'static str, &'static str)] {
        COMPONENTS
    }

    /// The library's tree design modules, by specifier: each the registry's TSX source as
    /// `typeslides-author` transforms it, or why it does not transform. Transformed once per
    /// process, so an edit loads them as it loads any compiled-in module.
    fn designs(&self) -> &BTreeMap<String, Result<String, String>> {
        self.designs.get_or_init(|| {
            Registry::shared()
                .design_modules()
                .iter()
                .map(|(specifier, source)| {
                    let js = transform(specifier, source).map_err(|ds| {
                        ds.iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join("\n")
                    });
                    (specifier.to_string(), js)
                })
                .collect()
        })
    }

    /// Every component name, read from the registry at the first unknown one.
    fn component_names(&self) -> &[String] {
        self.names.get_or_init(|| {
            Registry::new(&PRESENTATION_COMPONENTS)
                .metas()
                .into_iter()
                .map(|m| m.name.to_string())
                .collect()
        })
    }
}

/// [`shared::evaluate`] of a deck with the presentation's modules.
pub fn evaluate(modules: ModuleSources, entry: &str) -> Result<Evaluated, ScriptError> {
    shared::evaluate(&*PRESENTATION_MODULES, modules, entry)
}

/// [`shared::evaluate_with_host`] of a deck with the presentation's modules.
pub fn evaluate_with_host(
    modules: ModuleSources,
    entry: &str,
    host: Option<Arc<dyn Host>>,
) -> Result<Evaluated, ScriptError> {
    shared::evaluate_with_host(&*PRESENTATION_MODULES, modules, entry, host)
}

/// The shared evaluator with the presentation's modules compiled in: it evaluates a deck again
/// and again, keeping the engine and the modules an edit does not reach.
pub struct Evaluator(shared::Evaluator);

impl Default for Evaluator {
    fn default() -> Self {
        Evaluator(shared::Evaluator::new(&*PRESENTATION_MODULES))
    }
}

impl Deref for Evaluator {
    type Target = shared::Evaluator;

    fn deref(&self) -> &shared::Evaluator {
        &self.0
    }
}

impl DerefMut for Evaluator {
    fn deref_mut(&mut self) -> &mut shared::Evaluator {
        &mut self.0
    }
}

#[cfg(test)]
mod tests;
