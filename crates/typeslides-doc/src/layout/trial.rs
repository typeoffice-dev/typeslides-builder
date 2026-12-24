//! One slide laid out by a plan other than its own: where its elements would stand if the
//! sources made that plan, for an editor to show what an edit of a layout comes to before the
//! edit is made.

use std::sync::Arc;

use typecore_doc::{Built, DocumentFaces};
use typecore_font::{AppFonts, FontReport};
use typecore_registry::layout::PartPlan;
use typecore_text::EquationFace;
use typeslides_registry::layout::PartRef;
use typeslides_text::applied::deck_kinsoku;

use super::{
    LayoutFailure, PartInfo, Sheet, WordSizes, equation_face_source, faces_of, measure_part,
    slide_size,
};
use crate::{DeckModel, DocumentFiles, SlidesMemo};

/// The slide at `index` of a build, laid out by a plan other than its own.
#[derive(Clone, Copy)]
pub struct SlideTrial<'a> {
    pub built: &'a Built,
    /// What the build kept, and the files and the fonts it read.
    pub memo: &'a SlidesMemo,
    pub files: &'a dyn DocumentFiles,
    pub fonts: Option<&'a Arc<AppFonts>>,
    pub index: usize,
    /// The plan, which places the elements the slide's own plan places.
    pub plan: &'a PartPlan,
    /// The words measured at other sizes than the deck states; none for every word at its own.
    pub words: Option<&'a WordSizes<'a>>,
}

impl SlideTrial<'_> {
    /// The slide's layout as a build of sources that make the plan and those sizes answers it:
    /// the tree laid out, and each element at the frame that build writes. `faces` is the faces
    /// of the document the build parsed. `None` where the build kept no layout of the slide: none
    /// was made, or the last one failed.
    ///
    /// That slide alone is measured, and nothing the next build takes changes.
    ///
    /// # Errors
    ///
    /// What laying the slide out in a build fails with.
    pub fn laid_out(&self, faces: &mut DocumentFaces) -> Result<Option<PartInfo>, LayoutFailure> {
        // The built slide holds the frames and font scales its own plan wrote; the layout
        // measures the slide it was given.
        let Some(given) = self.memo.layout.given(self.index) else {
            return Ok(None);
        };
        let mut deck = DeckModel::of(self.built).deck.as_ref().clone();
        let Some(slide) = deck.slides.get_mut(self.index) else {
            return Ok(None);
        };
        *slide = Arc::clone(given);
        let report = Arc::new(FontReport::default());
        let (faces, _) = faces_of(&deck, self.files, self.fonts, faces, &report)?;
        let equations = EquationFace::new(|| equation_face_source(&faces));
        let kinsoku = deck_kinsoku(&deck.presentation);
        let size = slide_size(&deck.presentation);
        let sheet = Sheet {
            part: PartRef::Slide(self.index),
            plan: self.plan,
            words: self.words,
        };
        let (_, info) = measure_part(&deck, sheet, &faces, &equations, &kinsoku, size)?;
        Ok(Some(info))
    }
}
