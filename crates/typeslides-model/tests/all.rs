//! The integration tests of the crate, linked as one binary: each test file is a module here.

mod chart_common;
mod common;
mod typecore;

mod boxed_children;
mod chart;
mod chart_axes;
mod chart_labels;
mod chart_points;
mod chart_series;
mod chartex;
mod chartex_readings;
mod extension_bindings;
mod geometry;
mod placeholders;
mod presentation_extensions;
mod renamed_keys;
#[path = "resolve/main.rs"]
mod resolve;
mod resolve_color;
mod resolve_overrides;
mod resolve_shape;
mod resolve_solids;
mod resolve_styles;
mod resolve_table;
mod schema_families;
mod sdk_gaps;
mod shape_edit;
mod sketch;
mod total_equality;
