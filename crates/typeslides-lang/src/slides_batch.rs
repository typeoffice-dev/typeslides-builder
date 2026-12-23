//! `typeslides batch`: the deck's batch settings (`.typeslides/batch.json`) and the formats a deck
//! file is written in, over the shared batch run (`typecore_lang::batch`).

use std::sync::Arc;

use typecore_doc::Files;
use typecore_font::AppFonts;
use typeslides_registry::batch::{BatchFile, BatchFormat};
// The shared batch run is named as the deck's own is.
use typecore_lang::batch::batch as core_batch;
use typecore_lang::batch::{
    BatchOptions, BatchReport, BatchRun, BatchSettings, BatchSink, OutputFormat,
};

use crate::ast::SLIDES_LANG;

/// The formats a deck file is written in, by the name the settings write each by.
pub(crate) const FORMATS: [OutputFormat; 2] = [
    OutputFormat {
        name: "pptx",
        extension: "pptx",
    },
    OutputFormat {
        name: "pdf",
        extension: "pdf",
    },
];

/// The shared format of `format`.
fn output(format: BatchFormat) -> OutputFormat {
    match format {
        BatchFormat::Pptx => FORMATS[0],
        BatchFormat::Pdf => FORMATS[1],
    }
}

/// The deck format the shared format `format` names; none for a name no deck format has.
pub fn batch_format(format: OutputFormat) -> Option<BatchFormat> {
    match format.name {
        "pptx" => Some(BatchFormat::Pptx),
        "pdf" => Some(BatchFormat::Pdf),
        _ => None,
    }
}

/// The settings `file` as the shared batch reads them.
pub(crate) fn settings_of(file: BatchFile) -> BatchSettings {
    BatchSettings {
        rows: file.rows,
        variables: file.variables,
        variants: file.variants,
        name: file.name,
        formats: file.formats.into_iter().map(output).collect(),
        out: file.out,
        existing: file.existing,
        only: file.only,
    }
}

/// Checks every selected row of the deck `files` and, unless `options.check`, writes the
/// files of the rows that are `ok` (and the `held` ones `options.include_held` names)
/// through `sink`. `files` holds the deck folder with its data files.
pub fn batch(
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    options: &BatchOptions,
    sink: &mut dyn BatchSink,
) -> BatchReport {
    core_batch(&SLIDES_LANG, files, fonts, options, sink)
}

/// The batch run of the deck `files`, taken one row at a time ([`BatchRun::step`]); the report
/// of a run stopped before any row when the settings or the data cannot be read.
pub fn batch_run(
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    options: &BatchOptions,
) -> Result<BatchRun, Box<BatchReport>> {
    BatchRun::new(&SLIDES_LANG, files, fonts, options)
}
