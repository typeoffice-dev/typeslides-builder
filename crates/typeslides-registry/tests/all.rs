//! The integration tests of the crate, linked as one binary: each test file is a module here.

#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

mod choice_forms;
mod data_cells;
mod design_codes;
mod design_names;
mod document_components;
mod effect_presets;
mod library_package;
mod media_kinds;
mod method_clash;
mod prop_equality;
mod refusal_lists;
mod shape_references;
mod smartart_geometry;
mod transition_presets;
