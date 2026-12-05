//! The round trips' checks, shared by the `typeslides-roundtrip` and `instances` binaries and their tests.

pub mod fragments;
pub mod instance;
pub mod rows;

#[cfg(test)]
mod fragments_tests;
#[cfg(test)]
mod rows_tests;
