//! The incremental review equals the full review (`docs/design/deck-inputs.md`, 「증분 검토」):
//! over an edit session of the quarterly deck, the review a [`ReviewMemo`] keeps between
//! builds gives the findings the review of each build from nothing gives, in the same order,
//! and reads again only the slides the build wrote again.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typeslides_doc::{
    CONFIG, Diagnostic, ENTRY, InventoryCache, Memo, PLAN, ReviewMemo, conventions, read_folder,
    review,
};

fn quarterly() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    // A policy that runs the codes that compare the slides as well as each slide's own, beside
    // the library pins the deck's config holds.
    let mut config: serde_json::Value =
        serde_json::from_slice(&files[CONFIG]).expect("the deck config reads");
    config["policy"] = serde_json::json!({
        "overlap": "0.1cm", "minFontSize": "10pt", "maxLines": 2,
        "alignmentTolerance": "0.2cm", "repetition": { "runLength": 2 },
        "typography": { "roles": { "kpi": { "size": "40pt", "font": "major" } },
                        "sparseAllowance": 0 }
    });
    files.insert(CONFIG.into(), serde_json::to_vec_pretty(&config).unwrap());
    files
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

/// One deck edited step by step, built through a memo and reviewed through a review memo.
struct Session {
    /// One font set for the whole session, as an editor holds one: the memos take a font set
    /// of another identity for another measuring and read every slide again.
    fonts: Arc<AppFonts>,
    files: Files,
    memo: Memo,
    review: ReviewMemo,
    cache: InventoryCache,
}

impl Session {
    /// Builds the files as they are now, `changed` naming what changed since the last build,
    /// and returns the incremental review, after asserting it equals the full review, with
    /// how many slides it read.
    fn step(&mut self, changed: &Changed) -> (Vec<Diagnostic>, u64) {
        let fonts = Arc::clone(&self.fonts);
        let built: Built = self
            .memo
            .build(&self.files, ENTRY, Some(&fonts), changed)
            .expect("the deck builds");
        let before = self.review.read();
        let incremental: Vec<Diagnostic> = self
            .review
            .review(
                &built,
                &self.files,
                Some(&fonts),
                self.memo.document_faces(),
                &mut self.cache,
            )
            .into_iter()
            .map(Arc::unwrap_or_clone)
            .collect();
        let full = review(&built, &self.files, Some(&fonts));
        assert_eq!(
            incremental, full,
            "the incremental review is the full review"
        );
        assert_eq!(
            self.review.style_in_use().conventions,
            conventions(&built, &self.files, Some(&fonts)),
            "the memo's conventions are the full reading's"
        );
        (incremental, self.review.read() - before)
    }
}

#[test]
fn an_edit_session_reviewed_incrementally_gives_the_full_review_at_every_step() {
    let mut s = Session {
        fonts: common::app_fonts(),
        files: quarterly(),
        memo: Memo::default(),
        review: ReviewMemo::default(),
        cache: InventoryCache::default(),
    };
    let (first, read) = s.step(&Changed::All);
    let slides = s.memo.held_slides() as u64;
    assert_eq!(read, slides, "the first review reads every slide");
    assert!(!first.is_empty(), "the policy finds something to review");
    let sizes = s.review.style_in_use().sizes;
    assert!(sizes.contains(&(20.0, 1)), "the link's own size: {sizes:?}");

    // A title edit: its slide is read again, and the titles the deck compares change.
    edit(
        &mut s.files,
        "slides/summary.tsx",
        "요약</Title>",
        "분기 실적</Title>",
    );
    let (found, read) = s.step(&changed(&["slides/summary.tsx"]));
    assert_eq!(read, 1, "only the edited slide is read again");
    assert!(
        found
            .iter()
            .any(|d| d.code.as_str() == "slide-title-duplicate"),
        "{found:#?}"
    );

    // Lines above a slide's elements move where its kept findings are, and read nothing.
    edit(
        &mut s.files,
        "slides/results.tsx",
        "export default function Results() {",
        "// The quarter's results.\n\nexport default function Results() {",
    );
    let (_, read) = s.step(&changed(&["slides/results.tsx"]));
    assert_eq!(read, 0, "a slide built the same is not read again");

    // Two slides change places: their kept findings follow them.
    edit(
        &mut s.files,
        "deck.tsx",
        "      <Charts />\n      <Media />",
        "      <Media />\n      <Charts />",
    );
    s.step(&changed(&["deck.tsx"]));

    // A policy every slide's review reads: every slide is read again.
    edit(&mut s.files, CONFIG, "\"0.2cm\"", "\"0.3cm\"");
    let (_, read) = s.step(&changed(&[CONFIG]));
    assert_eq!(read, slides, "a policy change reads every slide");

    // A plan file names the slides' intents and rhythms.
    s.files.insert(
        PLAN.into(),
        br#"{ "audience": "a", "purpose": "p", "outcome": "o", "coreMessage": "c",
              "delivery": "presented", "readingMode": "balanced",
              "slides": [ { "key": "cover", "title": "TypeSlides", "coreMessage": "c",
                            "rhythm": "breathing" } ] }"#
            .to_vec(),
    );
    let (_, read) = s.step(&changed(&[PLAN]));
    assert_eq!(read, slides, "a plan change reads every slide");

    // The edit undone: the review is the one it was.
    edit(
        &mut s.files,
        "slides/summary.tsx",
        "분기 실적</Title>",
        "요약</Title>",
    );
    let (_, read) = s.step(&changed(&["slides/summary.tsx"]));
    assert_eq!(read, 1);
}
