//! The corrected pictures a deck's build puts into its assets ([`put_corrected`]), each picture
//! that cannot be made reported where its layer refers to it.

use typecore_image::corrections::Corrections;
use typecore_model::assets::DocumentFiles;
use typecore_registry::{BakeError, Bakes, put_corrected};

use super::*;

impl Builder<'_> {
    /// Puts into `deck`'s assets at `path` the corrected picture of the deck file `original`
    /// with `corrections`, taken from the store when `bakes` remembers it, computed now
    /// otherwise; a picture that cannot be made is a finding naming it. An original missing
    /// from the deck folder is reported where the picture's layer refers to it.
    pub(super) fn put_corrected(
        &mut self,
        deck: &mut Deck,
        files: &dyn DocumentFiles,
        bakes: &Bakes,
        path: &str,
        original: &str,
        corrections: &Corrections,
    ) {
        if let Err(e) = put_corrected(&mut deck.assets, files, bakes, path, original, corrections) {
            self.report_uncorrected(original, &e);
        }
    }

    /// Reports that the corrected picture of `original` cannot be made, and why.
    fn report_uncorrected(&mut self, original: &str, e: &BakeError) {
        self.writer.report(
            Diagnostic::new(
                Code::AssetMissing,
                format!("the corrected picture of {original} cannot be made: {e}"),
            )
            .prop("corrections")
            .actual(original),
        );
    }
}
