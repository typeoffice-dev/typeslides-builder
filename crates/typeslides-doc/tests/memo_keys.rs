//! What the memoized build keeps is keyed finer than the deck: a module's lint profile
//! reaches only the slides written in it, and a font under `fonts/` is read and parsed once
//! per content. Every build equals the full build of the same files.

use crate::common;

use std::sync::{Arc, Mutex};
use typeslides_doc::DeckError;

use common::plan_deck::{FACE, IN_THE_FACE, PLAN, changed, with_plan};
use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::face_parses;
use typecore_doc::{Files, Sources};
use typecore_model::assets::AssetSource;
use typeslides_doc::{
    CONFIG, Code, DeckModel, ENTRY, Memo, build, placeholder_measures, placeholder_measures_with,
    slide_records, slide_records_with,
};

/// How many times a repeated edit is made.
const K: usize = 12;

/// A bare number in a length: `unit-missing` where the plan module is checked as authored,
/// nothing where it is imported.
const BARE_FRAME: &str = r#"<SG.Shape key="u" geometry="rect" frame={{ x: 914400, y: "1cm", width: "2cm", height: "1cm" }} />"#;

/// The deck config making the plan module imported.
const PLAN_IMPORTED: &[u8] = br#"{ "profiles": { "imported": ["slides/plan.tsx"] } }"#;
/// The deck config with no path rule.
const NO_RULE: &[u8] = br#"{ "profiles": {} }"#;

/// The memoized build and the full build of `files` are the same deck, layout and
/// diagnostics, or fail with the same diagnostics.
fn assert_same(
    memo: &Result<Built, DocError>,
    files: &Files,
    fonts: &Arc<typecore_font::AppFonts>,
) {
    match (memo, &build(files, ENTRY, Some(fonts))) {
        (Ok(a), Ok(b)) => assert!(a == b, "the builds differ"),
        (Err(a), Err(b)) => assert_eq!(a.diagnostics(), b.diagnostics()),
        (a, b) => panic!(
            "the memo {} and the full build {}",
            if a.is_ok() { "built" } else { "failed" },
            if b.is_ok() { "built" } else { "failed" }
        ),
    }
}

fn unit_missing(result: &Result<Built, DocError>) -> usize {
    let found = match result {
        Ok(built) => built.clone().into_diagnostics(),
        Err(e) => e.diagnostics(),
    };
    found.iter().filter(|d| d.code == Code::UnitMissing).count()
}

#[test]
fn a_change_of_one_modules_profile_writes_again_only_the_slides_written_in_it() {
    let fonts = common::app_fonts();
    let mut files = with_plan("// plan", BARE_FRAME);
    files.insert(CONFIG.into(), PLAN_IMPORTED.to_vec());
    common::pin(&mut files);
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, Some(&fonts), &Changed::All);
    assert_same(&first, &files, &fonts);
    assert_eq!(unit_missing(&first), 0, "the plan module is imported");
    let slides = DeckModel::of(&first.unwrap()).deck.slides.len() as u64;

    files.insert(CONFIG.into(), NO_RULE.to_vec());
    common::pin(&mut files);
    let authored = memo.build(&files, ENTRY, Some(&fonts), &changed(&[CONFIG]));
    assert_same(&authored, &files, &fonts);
    assert_eq!(unit_missing(&authored), 1, "the plan module is authored");
    let work = memo.work();
    assert_eq!(
        (work.parts.parts_built - slides, work.parts.parts_reused),
        (1, slides - 1),
        "only the plan slide is written in the module whose profile changed"
    );
}

#[test]
fn repeating_a_profile_change_k_times_keeps_the_kept_slides_flat() {
    let fonts = common::app_fonts();
    let mut files = with_plan("// plan", BARE_FRAME);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect_err("the plan module is authored");
    let mut held = Vec::new();
    for i in 0..K {
        let config = if i % 2 == 0 { PLAN_IMPORTED } else { NO_RULE };
        files.insert(CONFIG.into(), config.to_vec());
        common::pin(&mut files);
        let built = memo.build(&files, ENTRY, Some(&fonts), &changed(&[CONFIG]));
        assert_same(&built, &files, &fonts);
        held.push((memo.held(), memo.held_slides(), unit_missing(&built)));
    }
    assert!(
        (2..K).all(|i| held[i] == held[i - 2]),
        "what the memo holds grows with repetition: {held:?}"
    );
    // A failed build keeps its slides too.
    let slides = held[0].1 as u64;
    assert_eq!(memo.work().parts.parts_reused, K as u64 * (slides - 1));
}

#[test]
fn a_marker_written_in_place_of_a_comment_checks_the_module_as_imported() {
    let fonts = common::app_fonts();
    // The marker takes the comment's line, so every element keeps its source and the
    // evaluated tree is the one before: only the profile changed.
    let mut files = with_plan("// slideglance: importe", BARE_FRAME);
    let mut memo = Memo::default();
    let authored = memo.build(&files, ENTRY, Some(&fonts), &Changed::All);
    assert_eq!(unit_missing(&authored), 1);
    files = with_plan("// typecore: imported", BARE_FRAME);
    let imported = memo.build(&files, ENTRY, Some(&fonts), &changed(&[PLAN]));
    assert_same(&imported, &files, &fonts);
    assert_eq!(unit_missing(&imported), 0);
}

/// A deck's files read again from a copy of them, counting the reads of each path.
struct Copy {
    files: Mutex<Files>,
    reads: Mutex<Vec<String>>,
}

impl AssetSource for Copy {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.reads.lock().unwrap().push(path.to_string());
        self.files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| format!("no {path}"))
    }
}

impl Copy {
    fn reads_of(&self, path: &str) -> usize {
        self.reads
            .lock()
            .unwrap()
            .iter()
            .filter(|p| *p == path)
            .count()
    }
}

/// `files` held as an owner holds them, every file that is not a module released after
/// each build.
fn released(files: &Files) -> (Sources, Arc<Copy>) {
    let source = Arc::new(Copy {
        files: Mutex::new(files.clone()),
        reads: Mutex::default(),
    });
    let mut sources = Sources::with_source(source.clone(), 0);
    for (path, bytes) in files.clone() {
        sources.insert(&path, bytes).unwrap();
    }
    sources.release();
    (sources, source)
}

#[test]
fn a_font_under_fonts_is_read_and_parsed_once_while_its_content_stays() {
    let fonts = common::app_fonts();
    let mut files = with_plan("// plan", IN_THE_FACE);
    files.insert(FACE.into(), common::test_face());
    let (mut sources, source) = released(&files);
    let mut memo = Memo::default();
    let first = memo.build(&sources, ENTRY, Some(&fonts), &Changed::All);
    sources.release();
    assert_same(&first, &files, &fonts);
    let mut held = Vec::new();
    for i in 0..K {
        let title = if i % 2 == 0 {
            "다음 분기 계획안"
        } else {
            "다음 분기 계획"
        };
        let plan = String::from_utf8(files[PLAN].clone())
            .unwrap()
            .replace("다음 분기 계획안", "다음 분기 계획")
            .replacen("다음 분기 계획", title, 1);
        files.insert(PLAN.into(), plan.clone().into_bytes());
        sources.insert(PLAN, plan.into_bytes()).unwrap();
        let built = memo.build(&sources, ENTRY, Some(&fonts), &changed(&[PLAN]));
        sources.release();
        assert_same(&built, &files, &fonts);
        held.push((memo.held_faces(), memo.held_slides()));
    }
    assert!(held.iter().all(|h| *h == held[0]), "{held:?}");
    assert_eq!(held[0].0, 1, "one font is held");
    assert_eq!(memo.work().builds, 1 + K as u64);
    assert_eq!(memo.work().faces_parsed, 1, "the font is parsed once");
    assert_eq!(source.reads_of(FACE), 1, "the released font is read once");
}

#[test]
fn a_font_held_in_memory_is_found_by_its_identity() {
    let fonts = common::app_fonts();
    let mut files = with_plan("// plan", IN_THE_FACE);
    files.insert(FACE.into(), common::test_face());
    let source = Arc::new(Copy {
        files: Mutex::new(files.clone()),
        reads: Mutex::default(),
    });
    let mut sources = Sources::with_source(source.clone(), usize::MAX);
    for (path, bytes) in files.clone() {
        sources.insert(&path, bytes).unwrap();
    }
    let mut memo = Memo::default();
    let built = memo.build(&sources, ENTRY, Some(&fonts), &Changed::All);
    assert_same(&built, &files, &fonts);
    assert_eq!((memo.held_faces(), memo.work().faces_parsed), (1, 1));
    assert_eq!(source.reads_of(FACE), 0, "the held font is not read again");
}

#[test]
fn a_font_whose_bytes_change_under_the_same_path_is_parsed_again() {
    let fonts = common::app_fonts();
    let mut files = with_plan("// plan", IN_THE_FACE);
    files.insert(FACE.into(), common::test_face());
    let (mut sources, source) = released(&files);
    let mut memo = Memo::default();
    let before = memo
        .build(&sources, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    sources.release();
    let other = common::fixture_face("TypecoreTest-FallbackA.ttf");
    files.insert(FACE.into(), other.clone());
    sources.insert(FACE, other.clone()).unwrap();
    source.files.lock().unwrap().insert(FACE.into(), other);
    let after = memo.build(&sources, ENTRY, Some(&fonts), &changed(&[FACE]));
    sources.release();
    assert_same(&after, &files, &fonts);
    assert!(
        after.unwrap() != before,
        "the other face measures differently"
    );
    assert_eq!(memo.work().faces_parsed, 2);
    assert_eq!(
        memo.held_faces(),
        1,
        "the face the deck no longer holds is let go"
    );
}

const BRAND: &str = "fonts/brand.fntdata";
const OTHER: &str = "fonts/other.fntdata";
/// The typeface the text of [`IN_THE_FACE`] is set in.
const TYPEFACE: &str = "Typecore Test";

/// The deck of [`with_plan`] embedding `parts` (a typeface, a path under `fonts/`, the
/// part's bytes), the text of [`IN_THE_FACE`] on the plan slide.
fn embedding(parts: &[(&str, &str, Vec<u8>)]) -> Files {
    let mut files = with_plan("// plan", IN_THE_FACE);
    let list: Vec<String> = parts
        .iter()
        .map(|(typeface, path, _)| {
            format!(r#"{{ font: {{ typeface: "{typeface}" }}, regular: {{ rId: "{path}" }} }}"#)
        })
        .collect();
    let entry = String::from_utf8(files[ENTRY].clone()).unwrap();
    let opening = r#"tags={{ owner: "finance" }}>"#;
    assert!(entry.contains(opening));
    let embedded = format!(
        r#"tags={{{{ owner: "finance" }}}} embedTrueTypeFonts={{true}} embeddedFontLst={{{{ embeddedFont: [{}] }}}}>"#,
        list.join(", ")
    );
    files.insert(ENTRY.into(), entry.replace(opening, &embedded).into_bytes());
    for (_, path, bytes) in parts {
        files.insert((*path).into(), bytes.clone());
    }
    files
}

/// The plan module with its title in the form round `i` alternates to, written to `files`
/// and returned.
fn retitle(files: &mut Files, i: usize) -> Vec<u8> {
    let title = if i.is_multiple_of(2) {
        "다음 분기 계획안"
    } else {
        "다음 분기 계획"
    };
    let plan = String::from_utf8(files[PLAN].clone())
        .unwrap()
        .replace("다음 분기 계획안", "다음 분기 계획")
        .replacen("다음 분기 계획", title, 1)
        .into_bytes();
    files.insert(PLAN.into(), plan.clone());
    plan
}

#[test]
fn an_embedded_face_is_read_and_parsed_once_while_its_content_stays() {
    let fonts = common::app_fonts();
    let mut files = embedding(&[
        (TYPEFACE, BRAND, common::eot(&common::test_face())),
        ("Other Face", OTHER, b"not a font".to_vec()),
    ]);
    let (mut sources, source) = released(&files);
    let mut memo = Memo::default();
    let first = memo.build(&sources, ENTRY, Some(&fonts), &Changed::All);
    sources.release();
    assert_same(&first, &files, &fonts);
    let unread = &DeckModel::of(first.as_ref().unwrap()).layout.unread_faces;
    assert_eq!(unread.len(), 1, "the part that is no font is reported");
    let mut held = Vec::new();
    for i in 0..K {
        sources.insert(PLAN, retitle(&mut files, i)).unwrap();
        let built = memo.build(&sources, ENTRY, Some(&fonts), &changed(&[PLAN]));
        sources.release();
        assert_same(&built, &files, &fonts);
        assert_eq!(&DeckModel::of(&built.unwrap()).layout.unread_faces, unread);
        held.push((memo.held_faces(), memo.held_slides()));
    }
    assert!(held.iter().all(|h| *h == held[0]), "{held:?}");
    assert_eq!(held[0].0, 2, "both parts are held");
    assert_eq!(memo.work().builds, 1 + K as u64);
    assert_eq!(memo.work().faces_parsed, 2, "each part is parsed once");
    assert_eq!(source.reads_of(BRAND), 1, "the released part is read once");
    assert_eq!(source.reads_of(OTHER), 1, "the released part is read once");
}

#[test]
fn an_embedded_face_whose_bytes_change_under_the_same_path_is_parsed_again() {
    let fonts = common::app_fonts();
    let mut files = embedding(&[
        (TYPEFACE, BRAND, common::eot(&common::test_face())),
        (
            "Other Face",
            OTHER,
            common::eot(&common::fixture_face("TypecoreTest-FallbackA.ttf")),
        ),
    ]);
    let (mut sources, source) = released(&files);
    let mut memo = Memo::default();
    let before = memo
        .build(&sources, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    sources.release();
    assert_eq!(memo.work().faces_parsed, 2);
    let other = common::eot(&common::fixture_face("TypecoreTest-FallbackB.ttf"));
    files.insert(BRAND.into(), other.clone());
    sources.insert(BRAND, other.clone()).unwrap();
    source.files.lock().unwrap().insert(BRAND.into(), other);
    let after = memo.build(&sources, ENTRY, Some(&fonts), &changed(&[BRAND]));
    sources.release();
    assert_same(&after, &files, &fonts);
    assert!(
        after.unwrap() != before,
        "the other face measures the words differently"
    );
    assert_eq!(
        memo.work().faces_parsed,
        3,
        "the replaced part is parsed again, the other is not"
    );
    assert_eq!(
        memo.held_faces(),
        2,
        "the part the deck no longer holds is let go"
    );
}

#[test]
fn an_embedded_face_named_for_another_typeface_is_registered_under_it() {
    let fonts = common::app_fonts();
    let mut files = embedding(&[(TYPEFACE, BRAND, common::eot(&common::test_face()))]);
    let mut memo = Memo::default();
    let named = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let renamed = embedding(&[("Brand Face", BRAND, common::eot(&common::test_face()))]);
    let entry = renamed[ENTRY].clone();
    files.insert(ENTRY.into(), entry);
    let after = memo.build(&files, ENTRY, Some(&fonts), &changed(&[ENTRY]));
    assert_same(&after, &files, &fonts);
    assert!(
        after.unwrap() != named,
        "the text set in the old name is no longer measured by the part"
    );
    assert_eq!(
        memo.work().faces_parsed,
        1,
        "the part is unchanged, and its name stands beside it"
    );
    assert_eq!(memo.held_faces(), 1);
}

#[test]
fn an_embedded_face_that_does_not_parse_fails_the_layout_and_is_parsed_once() {
    let fonts = common::app_fonts();
    // An sfnt tag opens the container's payload, so it is read as a font, and the table
    // directory behind it is cut off.
    let mut truncated = common::test_face();
    truncated.truncate(64);
    let mut files = embedding(&[(TYPEFACE, BRAND, common::eot(&truncated))]);
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, Some(&fonts), &Changed::All);
    assert!(
        matches!(
            first.as_ref().map_err(|e| e.product::<DeckError>()),
            Err(Some(DeckError::Layout(_)))
        ),
        "{first:?}"
    );
    assert_same(&first, &files, &fonts);
    for i in 0..K {
        retitle(&mut files, i);
        let built = memo.build(&files, ENTRY, Some(&fonts), &changed(&[PLAN]));
        assert_same(&built, &files, &fonts);
        assert!(
            matches!(
                built.as_ref().map_err(|e| e.product::<DeckError>()),
                Err(Some(DeckError::Layout(_)))
            ),
            "{built:?}"
        );
    }
    assert_eq!(memo.work().faces_parsed, 1, "the part is parsed once");
}

#[test]
fn the_records_and_the_placeholders_take_the_faces_the_memoized_build_parsed() {
    let fonts = common::app_fonts();
    let mut files = embedding(&[(TYPEFACE, BRAND, common::eot(&common::test_face()))]);
    files.insert(FACE.into(), common::test_face());
    let mut memo = Memo::default();
    let built = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    assert_eq!(
        memo.work().faces_parsed,
        2,
        "the build parses the embedded part and the file under fonts/"
    );
    let before = face_parses();
    let records = slide_records_with(&built, &files, Some(&fonts), memo.document_faces());
    let measures = placeholder_measures_with(&built, &files, Some(&fonts), memo.document_faces());
    assert_eq!(face_parses() - before, 0, "neither reading parses a face");
    assert_eq!(memo.work().faces_parsed, 2);
    // The readings with no faces to take parse their own and answer the same.
    assert_eq!(records, slide_records(&built, &files, Some(&fonts)));
    assert_eq!(measures, placeholder_measures(&built, &files, Some(&fonts)));
    assert_eq!(face_parses() - before, 4);
}
