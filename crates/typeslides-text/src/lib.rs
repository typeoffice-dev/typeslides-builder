//! A presentation's text: the text model filled through the slide, layout and master
//! inheritance, a shape's text leaf, table row heights from cell text, and the units of
//! `p:iterate`. Laying the text out is typecore-text's.

// The model's types nest deeply enough that proving a static body Sync takes more than the default.
#![recursion_limit = "256"]

pub mod applied;
pub mod leaf;
pub mod table;
