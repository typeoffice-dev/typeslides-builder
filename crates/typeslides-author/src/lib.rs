//! Authoring a presentation: the shared authoring of `typecore-author` read against
//! `@typeslides/components` and the presentation's library ([`presentation`]), the edits only
//! a presentation has (animation effects, ink, hidden slides), and the printer.
//!
//! The entry points of [`presentation`]'s module read a deck the way the shared ones read a
//! document against the product they are given: [`transform`], [`index`], [`lint`],
//! [`literal_of`] and the others take no product.
//!
//! [`print_deck`] writes a component tree read back from a package as the TSX sources that
//! build it.

pub mod edit;
mod presentation;
mod print;

use typeslides_registry::PRESENTATION_COMPONENTS;

pub use presentation::{
    PRESENTATION_LIBRARY, PresentationLibrary, array_in_prop, array_of, call_facts,
    called_function, data_of, data_sites, extract_prop, extract_props, import_in_scope,
    imports_beyond_packages, index, inline_reference, is_component_source, lint, literal_of,
    package_specifier, presentation, prop_types, renamed_imports, transform,
};
pub use print::{
    AUTHORED, STYLES, module_file, print_attributes, print_deck, print_deck_composed,
    print_deck_marked, print_deck_with, print_element, print_element_with, print_elements,
    print_value,
};

/// The module JSX compiles against: `<source>/jsx-dev-runtime` provides `jsxDEV` and
/// `Fragment`.
pub const RUNTIME_SOURCE: &str = PRESENTATION_COMPONENTS.package;

/// The package of the library's contracts and designs, whose tags `@typeslides/components`
/// exports again (`docs/design/component-model.md`, the library package).
pub const LIBRARY_SOURCE: &str = PRESENTATION_COMPONENTS
    .library
    .expect("a presentation registers its library package");
