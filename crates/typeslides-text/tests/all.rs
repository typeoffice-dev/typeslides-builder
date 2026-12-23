//! The integration tests of the crate, linked as one binary: each test file is a module here.

mod common;

mod applied;
mod body;
mod chart_text;
mod displayed_equations;
mod east_asian_symbol_breaks;
#[path = "glyph_fallback/main.rs"]
mod glyph_fallback;
mod kinsoku_breaks;
mod paint;
mod powerpoint_autofit;
mod powerpoint_text_fit;
mod shaped_measurement;
mod stacked_cells;
mod whole_point_baselines;
