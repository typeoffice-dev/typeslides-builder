//! One slide laid out by a plan other than its own: where its elements would stand if the
//! sources made that plan, for an editor to show what an edit of a layout comes to before the
//! edit is made.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_doc::{Built, DocumentFaces};
use typecore_font::{AppFonts, FontReport};
use typecore_layout::Frame;
use typecore_registry::layout::{PartPlan, PlanKey};
use typecore_text::EquationFace;
use typeslides_registry::layout::PartRef;
use typeslides_text::applied::deck_kinsoku;

use super::{LayoutFailure, equation_face_source, faces_of, measure_part, slide_size};
use crate::{DeckModel, DocumentFiles, SlidesMemo};

/// Where every node of `plan` stands, EMU, with the slide at `index` of `built` laid out by it:
/// an element at the frame a build of sources that make `plan` writes, a layout at the frame it
/// takes. `plan` places the elements the slide's own plan places. `memo` is what the build of
/// `built` kept, `files` and `fonts` what it read and `faces` the document's faces it parsed.
/// `None` where `memo` holds no layout of the slide: none was made, or the last one failed.
///
/// That slide alone is measured, and nothing the next build takes changes.
///
/// # Errors
///
/// What laying the slide out in a build fails with.
pub fn slide_laid_by(
    built: &Built,
    memo: &SlidesMemo,
    index: usize,
    plan: &PartPlan,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    faces: &mut DocumentFaces,
) -> Result<Option<BTreeMap<PlanKey, Frame>>, LayoutFailure> {
    // The built slide holds the frames and font scales its own plan wrote; the layout measures
    // the slide it was given.
    let Some(given) = memo.layout.given(index) else {
        return Ok(None);
    };
    let mut deck = DeckModel::of(built).deck.as_ref().clone();
    let Some(slide) = deck.slides.get_mut(index) else {
        return Ok(None);
    };
    *slide = Arc::clone(given);
    let report = Arc::new(FontReport::default());
    let (faces, _) = faces_of(&deck, files, fonts, faces, &report)?;
    let equations = EquationFace::new(|| equation_face_source(&faces));
    let kinsoku = deck_kinsoku(&deck.presentation);
    let size = slide_size(&deck.presentation);
    let part = PartRef::Slide(index);
    let (_, info) = measure_part(&deck, part, plan, &faces, &equations, &kinsoku, size)?;
    let mut frames = info.laid.frames;
    frames.extend(info.elements.into_iter().map(|e| (e.key, e.frame)));
    Ok(Some(frames))
}
