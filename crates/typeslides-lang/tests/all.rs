//! The integration tests of the crate, linked as one binary: each test file is a module here.

mod common;

mod analysis;
mod analysis_scaling;
mod batch;
mod call_frame;
mod checker;
mod checker_edits;
mod checker_steps;
mod component_swap;
mod context;
mod data;
mod deck_design_checks;
mod deck_pattern_fit;
mod design_offers;
mod designs;
mod edit_loop;
mod glossary;
mod installed_layout;
mod kits;
mod layout_change;
mod list_source;
mod make_component;
mod migrate;
mod new_block;
mod pattern_apply;
mod pattern_fit;
mod patterns;
mod placement;
mod previews;
mod queries;
mod restored;
mod slide_layout;
#[path = "source_edits/main.rs"]
mod source_edits;
mod source_index;
mod structure_source;
mod structured;
mod suggest;
mod swap_edits;
mod team_library;
mod value_source_map;
mod values_design;
mod variants;
mod versions;
mod wire;
