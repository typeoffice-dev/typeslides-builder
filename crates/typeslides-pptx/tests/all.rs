//! The integration tests of the crate, linked as one binary: each test file is a module here.

#[path = "../../../testing/package-files/compound_file.rs"]
mod compound_file;
#[path = "../../../testing/feature-deck/slides.rs"]
mod feature_deck;
#[path = "../../../testing/package-files/missing_targets.rs"]
mod missing_target_cases;
#[path = "../../../testing/package-files/files.rs"]
mod package_files;
#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

mod assemble;
mod binary;
mod binary_animations;
mod binary_contents;
mod binary_layouts;
mod binary_limits;
mod binary_settings;
mod binary_tables;
mod binary_texts;
mod chart_parts;
mod chart_ranges;
mod chart_workbook;
mod clip_written;
mod clipboard;
mod comment_links;
mod deck_parts;
mod encrypted;
mod ink_units;
mod links_to_nothing;
mod missing_targets;
mod notes_numbering;
mod package_kinds;
mod part_order;
mod repair;
mod saved;
mod shown;
mod signature;
mod stack;
mod strict_write;
mod theme_override;
mod typed_hosts;
mod written_bytes;
