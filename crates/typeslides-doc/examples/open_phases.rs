//! Usage: open_phases <deck.pptx>...
//!
//! Opens each deck as the web viewer does: the package imported in one piece, then the first
//! build run in steps (`Memo::build_stepping`), each poll of the build timed. Prints, per deck,
//! the import time, the build's total, and the time spent in each build phase with the longest
//! single poll of it (what a frame waits for). Fonts come from `TYPECORE_FONTS`.

use std::collections::BTreeSet;
use std::pin::pin;
use std::sync::Arc;
use std::time::Instant;

use typecore_doc::Changed;
use typecore_font::{AppFonts, DirectorySource};
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typeslides_doc::steps::step;
use typeslides_doc::{
    BuildPhase, BuildProgress, ENTRY, ImportForm, ImportOptions, Memo, VariantSelection,
    import_pptx_deferred,
};

fn main() {
    let fonts_dir = typecore_font::env::FONTS
        .get()
        .expect("TYPECORE_FONTS names the app fonts");
    let fonts = Arc::new(
        AppFonts::checked(DirectorySource::new(fonts_dir)).expect("the app fonts read a face"),
    );
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).expect("the deck reads");
        let options = ImportOptions {
            form: ImportForm::Literal,
            limits: ReadLimits::default(),
            ..ImportOptions::default()
        };
        let start = Instant::now();
        let imported = import_pptx_deferred(PackageOrigin::Memory(bytes.into()), &options)
            .expect("the deck imports");
        let import_ms = start.elapsed().as_secs_f64() * 1000.0;
        let progress = Arc::new(BuildProgress::default());
        let mut memo = Memo::default();
        memo.set_progress(Some(Arc::clone(&progress)));
        let files = imported.files;
        let preview: Option<usize> = std::env::var("PREVIEW").ok().and_then(|v| v.parse().ok());
        let last_built = std::cell::RefCell::new(None);
        let run = |label: &str,
                   build: &mut std::pin::Pin<
            &mut dyn std::future::Future<
                Output = Result<typecore_doc::Built, typecore_doc::DocError>,
            >,
        >| {
            let begin = Instant::now();
            let mut phases: Vec<(String, f64, f64, usize)> = Vec::new();
            loop {
                let phase = format!("{:?}", progress.phase());
                let at = Instant::now();
                let ended = step(build.as_mut());
                let ms = at.elapsed().as_secs_f64() * 1000.0;
                match phases.last_mut() {
                    Some(last) if last.0 == phase => {
                        last.1 += ms;
                        last.2 = last.2.max(ms);
                        last.3 += 1;
                    }
                    _ => phases.push((phase, ms, ms, 1)),
                }
                if let Some(result) = ended {
                    *last_built.borrow_mut() = Some(result.expect("the deck builds"));
                    break;
                }
            }
            let total = begin.elapsed().as_secs_f64() * 1000.0;
            println!("{label}\timport {import_ms:.0} ms\tbuild {total:.0} ms");
            for (phase, ms, longest, polls) in phases {
                println!("  {phase:<14} {ms:8.1} ms  longest poll {longest:8.1} ms  polls {polls}");
            }
        };
        let selection = VariantSelection::default();
        let all = Changed::All;
        let none = Changed::Files(BTreeSet::new());
        if let Some(start) = preview {
            {
                let wanted = [start];
                let first = memo.build_preview_stepping(
                    &files,
                    ENTRY,
                    Some(&fonts),
                    &all,
                    &selection,
                    &wanted,
                    true,
                );
                let mut first = pin!(first);
                run(
                    &format!("{path} preview of slide {start}"),
                    &mut (first.as_mut()
                        as std::pin::Pin<&mut dyn std::future::Future<Output = _>>),
                );
            }
            if std::env::var("WORK").is_ok() {
                println!("  after the preview: {:?}", memo.work());
            }
            {
                let rest =
                    memo.build_variant_stepping(&files, ENTRY, Some(&fonts), &none, &selection);
                let mut rest = pin!(rest);
                run(
                    &format!("{path} the rest"),
                    &mut (rest.as_mut() as std::pin::Pin<&mut dyn std::future::Future<Output = _>>),
                );
            }
            if std::env::var("WORK").is_ok() {
                println!("  after the rest: {:?}", memo.work());
            }
        } else {
            let whole = memo.build_stepping(&files, ENTRY, Some(&fonts), &all);
            let mut whole = pin!(whole);
            run(
                &path,
                &mut (whole.as_mut() as std::pin::Pin<&mut dyn std::future::Future<Output = _>>),
            );
        }
        if preview.is_some() {
            let mut fresh = Memo::default();
            let direct = typeslides_doc::steps::block_on(fresh.build_stepping(
                &files,
                ENTRY,
                Some(&fonts),
                &all,
            ))
            .expect("builds");
            let got = last_built.borrow().clone().expect("built");
            println!(
                "  preview then rest equals the direct build: {}",
                got == direct
            );
        }
        let _ = BuildPhase::Idle;
    }
}
