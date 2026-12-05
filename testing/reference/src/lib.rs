//! The parts of the reference tool the `reference` binary and its tests share: driving the
//! local `PowerPoint` to save a deck as PDF or as a movie or to print its notes pages and
//! handouts, playing it as a slide show and keeping a picture of each still state, reading a
//! movie into the steps and transitions it shows, reading
//! which slides a deck shows, rasterising a PDF, comparing two renders and writing the report.
//!
//! `PowerPoint` is driven only through [`powerpoint`], inside its sandbox container and
//! under the machine-wide lock, and only ever closes the presentation it opened.

pub mod compare;
pub mod deck;
pub mod diff;
pub mod playback;
pub mod powerpoint;
pub mod print;
pub mod printed;
pub mod raster;
pub mod render;
pub mod report;
pub mod slideshow;
