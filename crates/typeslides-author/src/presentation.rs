//! The presentation's component library ([`PRESENTATION_LIBRARY`]) and the authoring entry
//! points over it: each reads a deck against `@typeslides/components` and the presentation's
//! library, as the shared ones read a document against the library they are given.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::LazyLock;

use typecore_author::edit::{EditError, Patch};
use typecore_author::{
    ArraySite, CallFacts, DataOrigin, DataSites, Extraction, LiteralSite, Product, ProductLibrary,
    PropType, StructureIndex, module_strings,
};
use typecore_registry::{Code, Diagnostic, Node, Source, SourceEdit};
use typeslides_registry::contract::files::{ContractFile, DesignFile, FormFile};
use typeslides_registry::contract::{DESIGN_PROP, DesignForm, FOLDER};
use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};
// Each entry point below shares its name with the shared one it calls, which is named through
// the crate.
use typecore_author as shared;

use crate::{LIBRARY_SOURCE, RUNTIME_SOURCE};

/// The steps one lookup of a deck design may take through the bases of values designs.
const DESIGN_STEPS: usize = 256;

/// The presentation's component library: the registry's library contracts and designs, the
/// deck's own component records, and the names its JSX runtime registers.
pub struct PresentationLibrary {
    registered: BTreeSet<String>,
    paragraph_runs: BTreeSet<String>,
    run_parents: BTreeSet<String>,
}

/// The presentation's library, made on first use from the shared registry.
pub static PRESENTATION_LIBRARY: LazyLock<PresentationLibrary> = LazyLock::new(|| {
    let registry = Registry::shared();
    let paragraph_runs = registry
        .accepted("P")
        .map(|a| a.components)
        .unwrap_or_default();
    let run_parents = registry
        .registered_names()
        .into_iter()
        .filter(|name| {
            registry
                .accepted(name)
                .is_some_and(|a| a.components.contains("R"))
        })
        .collect();
    PresentationLibrary {
        registered: registry.registered_names().into_iter().collect(),
        paragraph_runs,
        run_parents,
    }
});

impl ProductLibrary for PresentationLibrary {
    fn design_module(&self, path: &str) -> Option<&str> {
        Registry::shared().design_module(path)
    }

    fn library_design_module(&self, tag: &str, design: Option<&str>) -> Option<&str> {
        let registry = Registry::shared();
        let contract = registry.contract_of_tag(tag)?;
        let named = match registry.alias(tag) {
            Some(alias) => alias.design,
            None => design.unwrap_or(contract.default_design),
        };
        match registry.design_drawing(contract.id, named)?.form {
            DesignForm::Tree { module } => Some(module),
            DesignForm::Native { .. } | DesignForm::Values { .. } => None,
        }
    }

    fn document_design_module(
        &self,
        read: &dyn Fn(&str) -> Option<String>,
        tag: &str,
        design: Option<&str>,
    ) -> Option<String> {
        let folder = format!("{FOLDER}/{tag}");
        let mut id = match design {
            Some(id) => id.to_string(),
            None => {
                let text = read(&format!("{folder}/component.json"))?;
                serde_json::from_str::<ContractFile>(&text)
                    .ok()?
                    .default_design
            }
        };
        for _ in 0..DESIGN_STEPS {
            let text = read(&format!("{folder}/designs/{id}.json"))?;
            match serde_json::from_str::<DesignFile>(&text).ok()?.form {
                FormFile::Tree(module) => return Some(format!("{folder}/designs/{module}")),
                FormFile::Values { base, .. } => id = base,
                FormFile::Native(_) => return None,
            }
        }
        None
    }

    fn design_prop(&self) -> &str {
        DESIGN_PROP
    }

    fn registered_names(&self) -> &BTreeSet<String> {
        &self.registered
    }

    fn paragraph_runs(&self) -> &BTreeSet<String> {
        &self.paragraph_runs
    }

    fn run_parents(&self) -> &BTreeSet<String> {
        &self.run_parents
    }
}

/// The presentation as the authoring reads it: `@typeslides/components` and its library.
pub fn presentation() -> Product {
    Product {
        components: &PRESENTATION_COMPONENTS,
        library: &*PRESENTATION_LIBRARY,
    }
}

/// Whether `specifier` names a module of `@typeslides/components` or `@typeslides/library`,
/// whose exports are component tags.
pub fn is_component_source(specifier: &str) -> bool {
    shared::is_component_source(&PRESENTATION_COMPONENTS, specifier)
}

/// `specifier` as the presentation's packages spell it: TypeSlides's package names as the
/// packages they stand for, any other specifier as written.
pub fn package_specifier(specifier: &str) -> Cow<'_, str> {
    PRESENTATION_COMPONENTS.resolve_specifier(specifier)
}

/// The modules the module `source` at `path` names beyond `@typeslides/components` and
/// `@typeslides/library`, in an import, an export from one, an `import()` or a type: the
/// specifiers, each once, in the order they are written, and in place of one the expression of an
/// `import()` that names its module by no string, which can be any. A design copied into another
/// deck brings none of them. None for a module that does not parse, which its own checks tell.
pub fn imports_beyond_packages(path: &str, source: &str) -> Vec<String> {
    let Ok(strings) = module_strings(path, source) else {
        return Vec::new();
    };
    let beyond = |specifier: &str| {
        let package = package_specifier(specifier);
        package != RUNTIME_SOURCE && package != LIBRARY_SOURCE
    };
    let named = strings
        .specifiers
        .into_iter()
        .filter(|at| beyond(&at.value));
    let named = named.map(|at| (at.range.start, at.value));
    let computed = strings.computed.into_iter();
    let computed = computed.map(|at| (at.start, source[at].to_string()));
    let mut found: Vec<(usize, String)> = named.chain(computed).collect();
    found.sort();
    let mut seen = BTreeSet::new();
    found.retain(|(_, specifier)| seen.insert(specifier.clone()));
    found.into_iter().map(|(_, specifier)| specifier).collect()
}

/// [`shared::transform`] against `@typeslides/components`.
pub fn transform(path: &str, source: &str) -> Result<String, Vec<Diagnostic>> {
    shared::transform(path, source, &PRESENTATION_COMPONENTS)
}

/// The facts of no module yet, the modules read against the presentation's library.
pub fn call_facts() -> CallFacts {
    CallFacts::new(&*PRESENTATION_LIBRARY)
}

/// [`shared::index`] of a deck module.
pub fn index(path: &str, source: &str) -> Result<StructureIndex, Vec<Diagnostic>> {
    shared::index(path, source, presentation())
}

/// [`shared::lint`] of a deck module.
pub fn lint(path: &str, source: &str) -> Vec<Diagnostic> {
    shared::lint(path, source, &PRESENTATION_COMPONENTS)
}

/// The edits that import TypeSlides's packages of a deck module by their TypeSlides names:
/// the fixes of its `import-renamed` warnings, whatever its lint profile.
pub fn renamed_imports(path: &str, source: &str) -> Vec<SourceEdit> {
    lint(path, source)
        .into_iter()
        .filter(|d| d.code == Code::ImportRenamed)
        .flat_map(|d| d.fixes.into_iter().flat_map(|f| f.edits))
        .collect()
}

/// [`shared::import_in_scope`] for a deck module.
pub fn import_in_scope(path: &str, specifier: &str) -> bool {
    shared::import_in_scope(path, specifier, &PRESENTATION_COMPONENTS)
}

/// [`shared::data_sites`] of a deck module.
pub fn data_sites(path: &str, source: &str) -> DataSites {
    shared::data_sites(path, source, &PRESENTATION_COMPONENTS)
}

/// [`shared::prop_types`] of a deck component.
pub fn prop_types(
    path: &str,
    source: &str,
    component: &str,
) -> Result<Option<Vec<PropType>>, EditError> {
    shared::prop_types(path, source, component, &PRESENTATION_COMPONENTS)
}

/// [`shared::literal_of`] in a deck.
pub fn literal_of<S: AsRef<str>>(
    node: &Node,
    path: &str,
    source: impl Fn(&str) -> Option<S>,
) -> Result<Option<LiteralSite>, Vec<Diagnostic>> {
    shared::literal_of(node, path, source, &*PRESENTATION_LIBRARY)
}

/// [`shared::data_of`] in a deck.
pub fn data_of<S: AsRef<str>>(
    node: &Node,
    path: &str,
    source: impl Fn(&str) -> Option<S>,
) -> Result<Option<DataOrigin>, Vec<Diagnostic>> {
    shared::data_of(node, path, source, &*PRESENTATION_LIBRARY)
}

/// [`shared::array_of`] in a deck.
pub fn array_of<S: AsRef<str>>(
    node: &Node,
    site: Option<usize>,
    source: impl Fn(&str) -> Option<S>,
) -> Result<ArraySite, EditError> {
    shared::array_of(node, site, source, &*PRESENTATION_LIBRARY)
}

/// [`shared::array_in_prop`] in a deck.
pub fn array_in_prop<S: AsRef<str>>(
    node: &Node,
    path: &[String],
    source: impl Fn(&str) -> Option<S>,
) -> Result<ArraySite, EditError> {
    shared::array_in_prop(node, path, source, &*PRESENTATION_LIBRARY)
}

/// [`shared::called_function`] in a deck.
pub fn called_function<S: AsRef<str>>(
    call: &Source,
    source: impl Fn(&str) -> Option<S>,
) -> Option<(String, u32)> {
    shared::called_function(call, source, &*PRESENTATION_LIBRARY)
}

/// [`shared::inline_reference`] in a deck.
pub fn inline_reference<S: AsRef<str>>(
    node: &Node,
    path: &str,
    value: Option<&str>,
    source: impl Fn(&str) -> Option<S>,
) -> Result<Vec<Patch>, EditError> {
    shared::inline_reference(node, path, value, source, &*PRESENTATION_LIBRARY)
}

/// [`shared::extract_prop`] in a deck.
pub fn extract_prop<S: AsRef<str>>(
    node: &Node,
    path: &str,
    name: &str,
    value: Option<&str>,
    source: impl Fn(&str) -> Option<S>,
) -> Result<Vec<Patch>, EditError> {
    shared::extract_prop(node, path, name, value, source, &*PRESENTATION_LIBRARY)
}

/// [`shared::extract_props`] in a deck.
pub fn extract_props<S: AsRef<str>>(
    wanted: &[Extraction<'_>],
    source: impl Fn(&str) -> Option<S>,
) -> Result<Vec<Patch>, EditError> {
    shared::extract_props(wanted, source, &*PRESENTATION_LIBRARY)
}
