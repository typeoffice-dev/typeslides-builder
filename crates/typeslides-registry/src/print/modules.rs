//! The TSX output table: how the TSX printer (`typeslides-author`) lays a printed tree out
//! in files. Each component it names is written in a module of its own under its folder,
//! which the deck's entry imports; every component is imported from the entry point its
//! record names ([`Registry::entry_point`](crate::Registry::entry_point)).

/// Where a module's name comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleName {
    /// The node's key.
    Key,
    /// A string prop of the node.
    Prop(&'static str),
}

/// A component the TSX printer writes in a module of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TsxModule {
    pub component: &'static str,
    /// The folder of the deck the module goes in.
    pub folder: &'static str,
    /// What the entry's import names the module, before its name.
    pub binding: &'static str,
    pub name: ModuleName,
    /// The name when the node gives none.
    pub fallback: &'static str,
}

/// Every component the TSX printer splits into a module: each master under `masters/`,
/// named by its id, and each slide under `slides/`, named by its key.
pub const TSX_MODULES: &[TsxModule] = &[
    TsxModule {
        component: "Slide",
        folder: "slides",
        binding: "slide",
        name: ModuleName::Key,
        fallback: "slide",
    },
    TsxModule {
        component: "Master",
        folder: "masters",
        binding: "master",
        name: ModuleName::Prop("id"),
        fallback: "master",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_RECORDS;

    #[test]
    fn every_module_component_is_a_structure_component() {
        for m in TSX_MODULES {
            assert!(
                PRESENTATION_RECORDS
                    .structure
                    .iter()
                    .any(|r| r.name == m.component),
                "{}",
                m.component
            );
        }
    }
}
