//! The integration tests of the crate, linked as one binary: each test file is a module here.

mod common;
mod lsp_client;

mod lsp;
mod lsp_cases;
mod lsp_faces;
mod queries;
mod schemas;
mod stale;
