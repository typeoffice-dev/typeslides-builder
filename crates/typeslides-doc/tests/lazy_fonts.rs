//! The font files a deck asks the app set for, by what its text needs: a host that starts
//! with the first face of the set only and fetches what `AppFonts::pending` names, build
//! after build, ends up with the files the text walked to and no others.

use crate::common;

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_font::{
    AppFontSource, AppFonts, CjkPlatform, DirectorySource, app_font_files, default_font_mapping,
};
use typeslides_doc::{DeckModel, ENTRY, Memo, build, read_folder, text_resolver};
use typeslides_render::{RenderOptions, TextFonts, draw_slide};

/// A source that holds only what the host fetched and records every file asked for.
struct Recording {
    dir: DirectorySource,
    fetched: Mutex<BTreeSet<String>>,
    asked: Mutex<BTreeSet<String>>,
    arrivals: AtomicU64,
}

impl Recording {
    fn new() -> Arc<Self> {
        let dir = typecore_font::env::FONTS.get().map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
            PathBuf::from,
        );
        Arc::new(Self {
            dir: DirectorySource::new(dir),
            fetched: Mutex::new(BTreeSet::new()),
            asked: Mutex::new(BTreeSet::new()),
            arrivals: AtomicU64::new(0),
        })
    }

    fn fetch(&self, file: &str) {
        if self.fetched.lock().unwrap().insert(file.to_owned()) {
            self.arrivals.fetch_add(1, Ordering::Release);
        }
    }

    fn has_fetched(&self, file: &str) -> bool {
        self.fetched.lock().unwrap().contains(file)
    }

    fn asked(&self) -> BTreeSet<String> {
        self.asked.lock().unwrap().clone()
    }
}

struct Through(Arc<Recording>);

impl AppFontSource for Through {
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>> {
        self.0.asked.lock().unwrap().insert(file.to_owned());
        if !self.0.fetched.lock().unwrap().contains(file) {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!("{file} is not fetched"),
            ));
        }
        self.0.dir.read(file)
    }

    fn generation(&self) -> u64 {
        self.0.arrivals.load(Ordering::Acquire)
    }

    fn has_arrived(&self, file: &str) -> bool {
        self.0.fetched.lock().unwrap().contains(file)
    }
}

fn boxed_slide(key: &str, typeface: &str, words: &str) -> Vec<u8> {
    format!(
        r#"// typecore: imported
import {{ Box, Shape, Slide }} from "@typeslides/components";

export default function Boxed() {{
  return (
    <Slide layout="title-content" key="{key}">
      <Box display="flex" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={{1}}
               txBody={{{{ bodyPr: {{ wrap: "square" }}, p: [{{ r: [{{ rPr: {{ latin: {{ typeface: "{typeface}" }}, ea: {{ typeface: "{typeface}" }}, cs: {{ typeface: "{typeface}" }}, sz: 2000 }}, t: "{words}" }}] }}] }}}} />
      </Box>
    </Slide>
  );
}}
"#
    )
    .into_bytes()
}

/// The quarterly deck with its Korean words written in Latin letters, so that its text is
/// Latin in Calibri, with `extra` slides after its own.
fn deck(extra: &[(&str, &str, &str)]) -> Files {
    let mut files = quarterly();
    for bytes in files.values_mut() {
        if let Ok(text) = std::str::from_utf8(bytes)
            && !text.is_ascii()
        {
            *bytes = text
                .chars()
                .map(|ch| if ch.is_ascii() { ch } else { 'x' })
                .collect::<String>()
                .into_bytes();
        }
    }
    with_slides(files, extra)
}

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

fn with_slides(mut files: Files, extra: &[(&str, &str, &str)]) -> Files {
    let mut imports = String::new();
    let mut uses = String::new();
    for (i, (typeface, words, _)) in extra.iter().enumerate() {
        let name = format!("extra{i}");
        files.insert(
            format!("slides/{name}.tsx"),
            boxed_slide(&name, typeface, words),
        );
        imports.push_str(&format!("import Extra{i} from \"./slides/{name}\";\n"));
        uses.push_str(&format!("      <Extra{i} />\n"));
    }
    let text = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let text = text.replacen(
        "import Summary from \"./slides/summary\";\n",
        &format!("import Summary from \"./slides/summary\";\n{imports}"),
        1,
    );
    let text = text.replacen(
        "      <Summary />\n",
        &format!("      <Summary />\n{uses}"),
        1,
    );
    files.insert("deck.tsx".into(), text.into_bytes());
    files
}

/// Builds and draws `files` the way a web host does: the first face of the set is fetched
/// before anything, then each round fetches what the set names pending that was not fetched
/// before. The files fetched in each round, and the files the set asked its source for.
fn host_rounds(files: &Files) -> (Vec<BTreeSet<String>>, BTreeSet<String>) {
    let source = Recording::new();
    let fonts = Arc::new(AppFonts::new(Through(Arc::clone(&source))).expect("the lock reads"));
    // The embed fetches the first file of the lock before it builds.
    source.fetch("LiberationSans-Regular.ttf");
    let mut rounds = Vec::new();
    for round in 0.. {
        assert!(
            round < 12,
            "files keep being asked for: {:?}",
            fonts.pending()
        );
        if let Ok(built) = build(files, ENTRY, Some(&fonts)) {
            let deck_model = DeckModel::of(&built);
            let resolver =
                text_resolver(&deck_model.deck, files, &fonts).expect("the chain builds");
            let mapping = default_font_mapping();
            let options = RenderOptions {
                text: Some(TextFonts {
                    resolver: resolver.as_ref(),
                    mapping: &mapping,
                    platform: CjkPlatform::MacOs,
                }),
                ..RenderOptions::default()
            };
            for i in 0..deck_model.deck.slides.len() {
                let _ = draw_slide(&deck_model.deck, i, &options);
            }
        }
        // A file is fetched once: a pending name that was fetched already stays listed until
        // a lookup reads it again.
        let new: BTreeSet<String> = fonts
            .pending()
            .into_iter()
            .filter(|file| !source.has_fetched(file))
            .collect();
        if new.is_empty() {
            break;
        }
        for file in &new {
            source.fetch(file);
        }
        rounds.push(new);
    }
    (rounds, source.asked())
}

fn files_asked(files: &Files) -> BTreeSet<String> {
    host_rounds(files).1
}

/// The files of the set that carry a script or a region besides the Latin text faces: the
/// chain's end, the pan-CJK faces and the math face.
fn scripts_of(asked: &BTreeSet<String>) -> BTreeSet<&str> {
    asked
        .iter()
        .map(String::as_str)
        .filter(|file| file.starts_with("Noto") || file.starts_with("STIX"))
        .collect()
}

const KOREAN: &str = "NotoSansCJKkr-Regular.otf";
const ARABIC: &str = "NotoSansArabic-Variable.ttf";
const DEVANAGARI: &str = "NotoSansDevanagari-Variable.ttf";
const THAI: &str = "NotoSansThai-Variable.ttf";
const MATH: &str = "STIXTwoMath-Regular.ttf";

#[test]
fn a_latin_deck_asks_for_no_face_of_a_script() {
    let asked = files_asked(&deck(&[]));
    assert_eq!(scripts_of(&asked), BTreeSet::new(), "{asked:?}");
    assert!(asked.contains("Carlito-Regular.ttf"), "{asked:?}");
}

#[test]
fn a_korean_deck_asks_for_the_korean_face_and_no_other_region() {
    for files in [
        deck(&[(
            "Malgun Gothic",
            "hangul 한국어 문장입니다 \u{2022} 목록 \u{2192} 다음",
            "",
        )]),
        quarterly(),
    ] {
        let asked = files_asked(&files);
        assert_eq!(scripts_of(&asked), BTreeSet::from([KOREAN]), "{asked:?}");
    }
}

#[test]
fn a_deck_in_one_script_asks_for_the_face_of_that_script_only() {
    for (name, face, text, want) in [
        ("arabic", "Arial", "مرحبا بالعالم", Some(ARABIC)),
        ("hebrew", "Arial", "שלום עולם", None),
        ("thai", "Tahoma", "สวัสดีชาวโลก", Some(THAI)),
        ("devanagari", "Mangal", "नमस्ते दुनिया", Some(DEVANAGARI)),
        (
            "math",
            "Cambria Math",
            "\u{2211} \u{222B} \u{2202} \u{2200}",
            Some(MATH),
        ),
    ] {
        let asked = files_asked(&deck(&[(face, text, "")]));
        assert_eq!(
            scripts_of(&asked),
            want.into_iter().collect::<BTreeSet<_>>(),
            "{name}: {asked:?}"
        );
    }
}

#[test]
fn a_mixed_deck_asks_for_the_faces_of_the_scripts_it_holds() {
    let asked = files_asked(&deck(&[
        ("Malgun Gothic", "한국어 문장입니다", ""),
        ("Arial", "مرحبا بالعالم", ""),
        ("Cambria Math", "\u{2211} \u{222B} \u{2202}", ""),
    ]));
    assert_eq!(
        scripts_of(&asked),
        BTreeSet::from([ARABIC, KOREAN, MATH]),
        "{asked:?}"
    );
}

/// A character the run's first face lacks asks for the next face of the walk and for none
/// after it: the check mark is in the Korean face, which comes second in the chain's end, so
/// the Arabic, Hebrew, Devanagari, Thai and math faces behind it are not asked for, and
/// neither are the Korean face's regions.
#[test]
fn a_character_the_first_face_lacks_asks_for_the_next_face_only() {
    let files = deck(&[("Calibri", "done \u{2713}", "")]);
    let (rounds, asked) = host_rounds(&files);
    assert_eq!(scripts_of(&asked), BTreeSet::from([KOREAN]), "{asked:?}");
    let first = rounds
        .iter()
        .map(scripts_of)
        .find(|scripts| !scripts.is_empty());
    assert_eq!(first, Some(BTreeSet::from([KOREAN])), "{rounds:?}");
}

/// The slide whose character stopped the walk at a file that has not arrived is laid out again
/// when the file arrives, and no other slide is.
#[test]
fn the_face_a_walk_stopped_at_lays_out_only_the_slides_that_asked_for_it() {
    let source = Recording::new();
    let fonts = Arc::new(AppFonts::new(Through(Arc::clone(&source))).expect("the lock reads"));
    for file in app_font_files().expect("the lock reads") {
        if file.file != KOREAN {
            source.fetch(&file.file);
        }
    }
    // Two slides laid out by a `Box`: the second holds the character, the first does not.
    let files = deck(&[
        ("Calibri", "plain words", ""),
        ("Calibri", "done \u{2713}", ""),
    ]);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(fonts.pending(), [KOREAN]);
    let before = memo.work();
    let slides_before = common::slides_work(&memo);

    source.fetch(KOREAN);
    let kept = memo
        .build(
            &files,
            ENTRY,
            Some(&fonts),
            &Changed::Files(BTreeSet::new()),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let after = memo.work();
    let slides_after = common::slides_work(&memo);
    assert_eq!(after.parts.parts_laid_out - before.parts.parts_laid_out, 1);
    assert!(slides_after.slides_layout_reused > slides_before.slides_layout_reused);
    assert!(
        kept == build(&files, ENTRY, Some(&fonts)).unwrap(),
        "the builds differ"
    );
    assert!(fonts.pending().is_empty());
}
