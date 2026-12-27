//! The integration tests of the crate, linked as one binary: each test file is a module here.

mod common;
#[path = "../../../testing/package-files/compound_file.rs"]
mod compound_file;

mod authoring;
mod batch;
mod data;
mod deck_folder;
mod diff;
mod edit_language;
mod fonts;
mod import;
mod import_renamed;
mod kits;
mod locator;
mod notes;
mod package_files;
mod paginate;
mod query;
mod render;
mod saved_at;
mod sg_shim;
mod variants;
mod versions;
