//! The readers a mutated package is run through, each under `catch_unwind`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::time::Instant;

use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{RepairDate, Unlocking};
use typeslides_doc::{
    ENTRY, ImportForm, ImportOptions, build, export_pptx, import_pptx_deferred,
    import_pptx_with_options, package_diagnostics,
};
use typeslides_pptx::{RepairLanguage, merge_edit, read_unlocked, write};

pub(crate) static PANICS: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub(crate) static STATS: Mutex<Vec<(&'static str, bool)>> = Mutex::new(Vec::new());

pub(crate) trait Outcome {
    fn succeeded(&self) -> bool;
}

impl<T, E> Outcome for Result<T, E> {
    fn succeeded(&self) -> bool {
        self.is_ok()
    }
}

impl Outcome for usize {
    fn succeeded(&self) -> bool {
        true
    }
}

pub(crate) struct Failure {
    pub(crate) stage: &'static str,
    pub(crate) message: String,
}

pub(crate) fn guarded<T: Outcome>(
    stage: &'static str,
    failures: &mut Vec<Failure>,
    run: impl FnOnce() -> T,
) -> Option<T> {
    PANICS.lock().unwrap().clear();
    let began = Instant::now();
    let traced = std::env::var_os("MUTFUZZ_TRACE").is_some();
    if traced {
        eprintln!("stage {stage} ...");
    }
    let outcome = catch_unwind(AssertUnwindSafe(run));
    if traced {
        eprintln!("stage {stage} {:?}", began.elapsed());
    }
    match outcome {
        Ok(v) => {
            STATS.lock().unwrap().push((stage, v.succeeded()));
            Some(v)
        }
        Err(_) => {
            let message = PANICS.lock().unwrap().join(" | ");
            failures.push(Failure { stage, message });
            None
        }
    }
}

pub(crate) fn unlocking(repair: bool) -> Unlocking {
    Unlocking {
        repair,
        language: RepairLanguage::English,
        today: Some(RepairDate {
            year: 2026,
            month: 11,
            day: 3,
        }),
        ..Unlocking::default()
    }
}

pub(crate) fn run_stages(bytes: &[u8], clean: &[u8], seed: u64, failures: &mut Vec<Failure>) {
    let form = [
        ImportForm::Literal,
        ImportForm::Package,
        ImportForm::Identity,
        ImportForm::Applied,
    ][if std::env::var_os("MUTFUZZ_LITERAL").is_some() {
        0
    } else {
        (seed / 7 % 4) as usize
    }];
    let extra = std::env::var_os("MUTFUZZ_SETTINGS").is_some();
    let options = |repair| {
        let mut options = ImportOptions {
            form,
            unlocking: unlocking(repair),
            limits: ReadLimits::default(),
            ..ImportOptions::default()
        };
        if extra {
            let bits = seed / 3;
            options.normalise.proofing = bits & 1 != 0;
            options.normalise.theme_colours = bits & 2 != 0;
            options.normalise.merge_cards = bits & 4 != 0;
            options.template = bits & 8 != 0 && seed.is_multiple_of(5);
            options.repeat = [0, 1, 2, 3, usize::MAX][(bits >> 4) as usize % 5];
            options.form_repeat = [0, 1, 2, 3, usize::MAX][(bits >> 7) as usize % 5];
            options.residue_ratio =
                [0.0, 0.5, 1.0, -1.0, 1e308, f64::INFINITY, f64::NAN][(bits >> 10) as usize % 7];
        }
        options
    };
    // Import with repair, then build and export what came out.
    let imported = guarded("import", failures, || {
        import_pptx_with_options(bytes, &options(true))
    });
    if let Some(Ok(imported)) = imported {
        guarded("build", failures, || {
            build(&imported.files, ENTRY, None).map(|_| ())
        });
        if seed.is_multiple_of(4) {
            guarded("export", failures, || {
                export_pptx(&imported.files, ENTRY, None).map(|_| ())
            });
        }
    }
    // Import as a viewing session does: from memory, binary parts left in the package.
    guarded("import-deferred", failures, || {
        import_pptx_deferred(PackageOrigin::Memory(bytes.to_vec().into()), &options(true))
            .map(|imported| build(&imported.files, ENTRY, None).map(|_| ()))
    });
    // The refusal path: the reader without repair, and the diagnostics of what it read.
    guarded("import-no-repair", failures, || {
        import_pptx_with_options(bytes, &options(false)).map(|_| ())
    });
    let read = guarded("read", failures, || {
        read_unlocked(bytes, &ReadLimits::default(), &unlocking(true))
    });
    if let Some(Ok(package)) = &read {
        guarded("diagnostics", failures, || {
            package_diagnostics(package).len()
        });
        // The merge path: the mutated package as the original, the writer's own packages as
        // base and edit.
        let base = guarded("write", failures, || write(package)).and_then(Result::ok);
        let edited = read_unlocked(clean, &ReadLimits::default(), &unlocking(true))
            .ok()
            .and_then(|p| write(&p).ok());
        if let (Some(base), Some(edited)) = (base, edited) {
            guarded("merge", failures, || {
                merge_edit(bytes, &base, &edited, &ReadLimits::default()).map(|_| ())
            });
            guarded("merge-unedited", failures, || {
                merge_edit(bytes, &base, &base, &ReadLimits::default()).map(|_| ())
            });
        }
    }
}
