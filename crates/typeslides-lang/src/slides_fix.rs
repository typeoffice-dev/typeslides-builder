//! `typeslides check --fix`: the deck's safe fixes, each judged and those that pass applied
//! (`docs/design/agent-authoring.md`, 「수정안의 등급」).

use std::sync::Arc;

use typecore_doc::Files;
use typecore_font::AppFonts;

use crate::ast::SLIDES_LANG;
use crate::slides_check::run;
use typecore_lang::{FixOutcome, fix_document};

/// `typeslides check --fix`: the deck's safe fixes, each judged and those that pass applied. Returns
/// the outcome and, when a fix was applied, the fixed files.
pub fn fix_deck(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
) -> (FixOutcome, Option<Files>) {
    fix_document(&SLIDES_LANG, files, &|f| run(f, entry, fonts))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use typecore_author::position;

    use typeslides_doc::{Applicability, Code, Diagnostic, ENTRY, SourceEdit, read_folder};

    use super::*;
    use crate::slides_check::run;
    use typecore_lang::apply_safe_fixes;

    const MOTION: &str = "slides/motion.tsx";

    /// The quarterly deck with the motion slide's box filled with accent2 as a hex color.
    fn hex_deck() -> Files {
        let mut files = read_folder(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"),
        )
        .expect("the quarterly deck reads");
        let text = String::from_utf8(files[MOTION].clone()).expect("UTF-8");
        let text = text.replacen("fill={{ scheme: \"accent2\" }}", "fill=\"#ED7D31\"", 1);
        files.insert(MOTION.into(), text.into_bytes());
        files
    }

    fn edit_of(files: &Files, from: &str, to: &str) -> SourceEdit {
        let text = std::str::from_utf8(&files[MOTION]).expect("UTF-8");
        let at = text.find(from).expect("in the file");
        let (line, column) = position(text, at);
        let (end_line, end_column) = position(text, at + from.len());
        SourceEdit {
            file: MOTION.into(),
            line,
            column,
            end_line,
            end_column,
            text: to.into(),
            create: false,
            delete: false,
        }
    }

    #[test]
    fn a_safe_fix_that_changes_more_than_its_paths_is_reported_maybe_incorrect() {
        let files = hex_deck();
        let base = run(&files, ENTRY, None);
        let mut d = base
            .report
            .diagnostics
            .iter()
            .find(|d| d.code == Code::HexTheme)
            .map(|d| Diagnostic::clone(d))
            .expect("the hex color is reported");
        // The declared fix passes.
        let run = |f: &Files| run(f, ENTRY, None);
        let (results, fixed) = apply_safe_fixes(&SLIDES_LANG, &files, &run, &base, &[d.clone()]);
        assert!(results[0].applied && fixed.is_some(), "{results:#?}");
        // The same fix that also moves the box differs outside the color paths.
        d.fixes[0].edits.push(edit_of(
            &files,
            "x: \"19cm\", y: \"5cm\", width: \"4cm\"",
            "x: \"19cm\", y: \"5cm\", width: \"5cm\"",
        ));
        let (results, fixed) = apply_safe_fixes(&SLIDES_LANG, &files, &run, &base, &[d]);
        assert!(fixed.is_none());
        assert!(!results[0].applied);
        assert_eq!(results[0].fix.applicability, Applicability::MaybeIncorrect);
        assert!(
            results[0]
                .differences
                .iter()
                .any(|x| x.path.0 == "slide:motion/shape:box/spPr/xfrm/ext@cx"),
            "{:#?}",
            results[0].differences
        );
    }

    /// The quarterly deck with the motion slide importing the package by its earlier name.
    fn earlier_name_deck() -> (Files, Files) {
        let written = read_folder(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"),
        )
        .expect("the quarterly deck reads");
        let mut files = written.clone();
        let text = String::from_utf8(files[MOTION].clone()).expect("UTF-8");
        let text = text.replace("@typeslides/components", "@slideglance/components");
        files.insert(MOTION.into(), text.into_bytes());
        (written, files)
    }

    #[test]
    fn the_fix_of_an_earlier_package_name_is_applied_without_an_element_at_it() {
        let (written, files) = earlier_name_deck();
        let (outcome, fixed) = fix_deck(&files, ENTRY, None);
        let result = outcome
            .fixes
            .iter()
            .find(|r| r.diagnostic.code == Code::ImportRenamed)
            .expect("the earlier name is reported");
        assert!(result.applied, "{result:#?}");
        assert_eq!(fixed.expect("a fix was applied")[MOTION], written[MOTION]);
    }

    #[test]
    fn a_fix_with_no_declared_path_that_changes_the_model_is_not_applied() {
        let (_, files) = earlier_name_deck();
        let base = run(&files, ENTRY, None);
        let mut d = base
            .report
            .diagnostics
            .iter()
            .find(|d| d.code == Code::ImportRenamed)
            .map(|d| Diagnostic::clone(d))
            .expect("the earlier name is reported");
        d.fixes[0].edits.push(edit_of(
            &files,
            "x: \"19cm\", y: \"5cm\", width: \"4cm\"",
            "x: \"19cm\", y: \"5cm\", width: \"5cm\"",
        ));
        let run = |f: &Files| run(f, ENTRY, None);
        let (results, fixed) = apply_safe_fixes(&SLIDES_LANG, &files, &run, &base, &[d]);
        assert!(fixed.is_none());
        assert!(!results[0].applied);
        assert!(!results[0].differences.is_empty(), "{results:#?}");
    }
}
