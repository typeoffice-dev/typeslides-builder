//! Hiding slides from the slide show in the deck's sources: each slide's element, found by the
//! site its build recorded, gets the `hidden` prop or loses it
//! ([`typeslides_author::edit::set_slide_hidden`]).

use std::collections::BTreeSet;
use std::fmt;

use typecore_author::edit::Patch;
use typecore_doc::Built;
use typecore_model::assets::DocumentFiles;
use typeslides_author::edit::set_slide_hidden;

/// Why a slide's hidden state cannot be written in the sources.
#[derive(Debug, Clone, PartialEq)]
pub enum HiddenError {
    /// The deck has no slide at this index.
    NoSlide(usize),
    /// The slide's element writes other slides too (a component called more than once, a
    /// list mapped to slides): changing it would change them as well.
    Shared(usize),
    /// The slide has no source position, or its source cannot be read.
    NoSource(usize),
    /// The source does not say the slide's state where its element is written.
    Source { slide: usize, message: String },
}

impl fmt::Display for HiddenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HiddenError::NoSlide(i) => write!(f, "the deck has no slide {}", i + 1),
            HiddenError::Shared(i) => write!(
                f,
                "slide {} is written by an element that writes other slides too",
                i + 1
            ),
            HiddenError::NoSource(i) => write!(f, "slide {} has no source to write", i + 1),
            HiddenError::Source { slide, message } => write!(f, "slide {}: {message}", slide + 1),
        }
    }
}

impl std::error::Error for HiddenError {}

/// The patches that hide the slides at `slides` of `built` from the slide show (`hidden`), or
/// show them there again, in `files`, the sources `built` was built from. A slide already so
/// takes none. Every slide is checked before any patch is answered, so either all of them can
/// be written or none is. The patches of one file come from its end back: applied in order,
/// each range is still where it was read.
pub fn slides_hidden_patches(
    built: &Built,
    files: &dyn DocumentFiles,
    slides: &BTreeSet<usize>,
    hidden: bool,
) -> Result<Vec<Patch>, HiddenError> {
    let sites = &built.sites.units;
    let mut patches = Vec::new();
    for &slide in slides {
        let site = sites.get(slide).ok_or(HiddenError::NoSlide(slide))?;
        let source = site.source.as_ref().ok_or(HiddenError::NoSource(slide))?;
        let shared = sites
            .iter()
            .enumerate()
            .any(|(i, s)| i != slide && s.source.as_ref() == Some(source));
        if shared {
            return Err(HiddenError::Shared(slide));
        }
        let text = match files.read(&source.file) {
            Ok(bytes) => {
                String::from_utf8(bytes.to_vec()).map_err(|_| HiddenError::NoSource(slide))?
            }
            Err(_) => return Err(HiddenError::NoSource(slide)),
        };
        let written = set_slide_hidden(&source.file, &text, source, hidden).map_err(|e| {
            HiddenError::Source {
                slide,
                message: e.0,
            }
        })?;
        patches.extend(written);
    }
    // Each file's patches from its end back, so applying them one after another leaves the
    // ranges of those still to apply where they were read.
    patches.sort_by(|a, b| a.file.cmp(&b.file).then(b.range.start.cmp(&a.range.start)));
    Ok(patches)
}
