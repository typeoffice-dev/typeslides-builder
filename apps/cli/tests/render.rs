//! `typeslides render` on committed decks: one file per slide at the slide's size,
//! and the same bytes from two runs.

use crate::common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::quarterly_copy;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A folder of its own under the target directory for one run.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Every file `typeslides render` writes for `deck` in `format`, by name.
fn render(deck: &Path, format: &str, out: &Path) -> BTreeMap<String, Vec<u8>> {
    let status = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .arg("render")
        .arg(deck)
        .args(["--out"])
        .arg(out)
        .args(["--format", format])
        .status()
        .expect("typeslides runs");
    assert!(status.success(), "typeslides render {format}: {status}");
    std::fs::read_dir(out)
        .expect("the output folder")
        .map(|entry| {
            let entry = entry.expect("an entry");
            let name = entry.file_name().to_string_lossy().into_owned();
            let bytes = std::fs::read(entry.path()).expect("a written file");
            (name, bytes)
        })
        .collect()
}

/// Renders `deck` twice in `format` and checks one file per slide and the
/// same bytes both times.
fn twice(deck: &Path, slides: usize, format: &str, tag: &str) -> BTreeMap<String, Vec<u8>> {
    let first = render(deck, format, &scratch(&format!("{tag}-{format}-1")));
    let second = render(deck, format, &scratch(&format!("{tag}-{format}-2")));
    let names: Vec<String> = (1..=slides)
        .map(|n| format!("slide-{n}.{format}"))
        .collect();
    assert_eq!(first.keys().cloned().collect::<Vec<_>>().len(), slides);
    for name in &names {
        assert!(first.contains_key(name), "{name} written");
    }
    assert_eq!(first, second, "two runs write the same bytes");
    first
}

#[test]
fn a_deck_renders_to_the_same_png_bytes_twice_at_its_slide_size() {
    let files = twice(&quarterly_copy("render-png-deck"), 7, "png", "quarterly");
    // The quarterly deck's slides are 13.33 by 7.5 in: 1280 by 720 px.
    let png = &files["slide-1.png"];
    assert_eq!(&png[1..4], b"PNG");
    let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let height = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    assert_eq!((width, height), (1280, 720));
}

#[test]
fn a_deck_renders_to_the_same_svg_bytes_twice() {
    let files = twice(&quarterly_copy("render-svg-deck"), 7, "svg", "quarterly");
    let svg = String::from_utf8(files["slide-1.svg"].clone()).expect("UTF-8");
    // The deck states its width as 12192120 EMU, 1280.01 px.
    assert!(
        svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1280.01"),
        "{}",
        &svg[..120]
    );
}

#[test]
fn a_deck_renders_to_the_same_pdf_bytes_twice() {
    let files = twice(&quarterly_copy("render-pdf-deck"), 7, "pdf", "quarterly");
    let pdf = &files["slide-1.pdf"];
    assert!(pdf.starts_with(b"%PDF-"));
    // 1280.01 by 720 px is 960.01 by 540 pt.
    assert!(pdf.windows(26).any(|w| w == b"/MediaBox [0 0 960.00946 5"));
}

#[test]
fn a_pptx_renders_too() {
    // The feature deck's one-slide variant: the feature deck itself holds over 200 slides.
    let deck = repo()
        .join("testing/feature-deck/variants/no-default-text-style/no-default-text-style.pptx");
    let files = twice(&deck, 1, "png", "variant");
    assert!(files["slide-1.png"].len() > 100);
}

#[test]
fn a_command_missing_its_format_is_refused() {
    let status = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .arg("render")
        .arg(quarterly_copy("render-refused-deck"))
        .args(["--out"])
        .arg(scratch("refused"))
        .status()
        .expect("typeslides runs");
    assert_eq!(status.code(), Some(2));
}

/// The playback VRT deck: 25 slides with click steps, effects and every two-dimensional
/// transition; slide 1 shows a box on its first click and fades another in on its second,
/// slide 2 flies one in and is entered by a one-second transition.
fn playback_deck() -> PathBuf {
    repo().join("testing/vrt/cases/playback-authoring/deck.pptx")
}

/// `typeslides render` of the playback deck with `extra` arguments into the folder `tag`: the process's
/// output, and the folder.
fn render_show(extra: &[&str], tag: &str) -> (std::process::Output, PathBuf) {
    let out = scratch(tag);
    let output = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .arg("render")
        .arg(playback_deck())
        .arg("--out")
        .arg(&out)
        .args(["--format", "png"])
        .args(extra)
        .output()
        .expect("typeslides runs");
    (output, out)
}

/// A file `typeslides render` wrote, after checking the run succeeded.
fn written(run: &(std::process::Output, PathBuf), name: &str) -> Vec<u8> {
    assert!(
        run.0.status.success(),
        "{}",
        String::from_utf8_lossy(&run.0.stderr)
    );
    std::fs::read(run.1.join(name)).unwrap_or_else(|e| panic!("{name} is written: {e}"))
}

#[test]
fn a_step_in_progress_is_drawn_and_only_the_positions_named_are_written() {
    let run = render_show(
        &[
            "--at", "1", "2", "0", "--at", "1", "2", "500", "--at", "1", "2", "1000",
        ],
        "show-at",
    );
    let (start, half, end) = (
        written(&run, "slide-1-step-2-0ms.png"),
        written(&run, "slide-1-step-2-500ms.png"),
        written(&run, "slide-1-step-2-1000ms.png"),
    );
    assert_ne!(start, half, "the fade has begun by 500 ms");
    assert_ne!(half, end, "the fade has not ended by 500 ms");
    let names: Vec<String> = std::fs::read_dir(&run.1)
        .expect("the output folder")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names.len(), 3, "no slide at rest is written: {names:?}");
    // The same position on a second run is the same bytes.
    let again = render_show(&["--at", "1", "2", "500"], "show-at-again");
    assert_eq!(written(&again, "slide-1-step-2-500ms.png"), half);
}

#[test]
fn the_operands_come_apart_or_comma_joined_alike() {
    let spaced = render_show(&["--at", "1", "2", "500"], "show-spaced");
    let joined = render_show(&["--at", "1,2,500"], "show-joined");
    assert_eq!(
        written(&spaced, "slide-1-step-2-500ms.png"),
        written(&joined, "slide-1-step-2-500ms.png")
    );
    let spaced = render_show(&["--transition", "2", "500"], "show-t-spaced");
    let joined = render_show(&["--transition", "2,500"], "show-t-joined");
    assert_eq!(
        written(&spaced, "transition-2-500ms.png"),
        written(&joined, "transition-2-500ms.png")
    );
}

#[test]
fn a_transition_is_drawn_between_the_slide_before_and_the_slide() {
    let run = render_show(
        &[
            "--transition",
            "2",
            "0",
            "--transition",
            "2",
            "500",
            "--transition",
            "2",
            "1000",
        ],
        "show-transition",
    );
    let (start, half, end) = (
        written(&run, "transition-2-0ms.png"),
        written(&run, "transition-2-500ms.png"),
        written(&run, "transition-2-1000ms.png"),
    );
    assert_ne!(start, half);
    assert_ne!(half, end);
    assert_ne!(start, end);
}

#[test]
fn a_position_is_drawn_in_every_format() {
    for format in ["svg", "pdf"] {
        let out = scratch(&format!("show-{format}"));
        let status = Command::new(env!("CARGO_BIN_EXE_typeslides"))
            .arg("render")
            .arg(playback_deck())
            .arg("--out")
            .arg(&out)
            .args([
                "--format",
                format,
                "--at",
                "1,2,500",
                "--transition",
                "2,500",
            ])
            .status()
            .expect("typeslides runs");
        assert!(status.success(), "{format}: {status}");
        for name in ["slide-1-step-2-500ms", "transition-2-500ms"] {
            let bytes = std::fs::read(out.join(format!("{name}.{format}"))).expect("written");
            assert!(bytes.len() > 100, "{name}.{format}");
        }
    }
}

/// What `typeslides render` of the playback deck says on stderr and its exit code for `extra`.
fn refused(extra: &[&str], tag: &str) -> (Option<i32>, String) {
    let (output, _) = render_show(extra, tag);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn a_position_the_deck_lacks_is_refused_with_the_reason() {
    let (code, message) = refused(&["--at", "99,0,0"], "refused-slide");
    assert_eq!(code, Some(1));
    assert!(message.contains("no slide `99`"), "{message}");
    let (code, message) = refused(&["--at", "1,5,0"], "refused-step");
    assert_eq!(code, Some(1));
    assert!(message.contains("there is no step 5"), "{message}");
    let (code, message) = refused(&["--transition", "1,0"], "refused-first");
    assert_eq!(code, Some(1));
    assert!(message.contains("no slide before it"), "{message}");
}

#[test]
fn the_arguments_of_a_position_are_checked_before_anything_is_drawn() {
    for (extra, text) in [
        (vec!["--at", "1,1"], "--at takes a slide"),
        (vec!["--at", "1", "x", "0"], "whole numbers"),
        (vec!["--transition", "2"], "--transition takes a slide"),
        (
            vec!["--at", "1,1,0", "--notes", "page"],
            "cannot be combined",
        ),
        (
            vec!["--transition", "2,0", "--slide", "x"],
            "cannot be combined",
        ),
    ] {
        let (code, message) = refused(&extra, "refused-arguments");
        assert_eq!(code, Some(2), "{extra:?}: {message}");
        assert!(message.contains(text), "{extra:?}: {message}");
    }
}

#[test]
fn the_messages_of_a_position_are_in_the_language_asked_for() {
    let (code, message) = refused(&["--ui-language", "ko", "--at", "99,0,0"], "refused-ko");
    assert_eq!(code, Some(1));
    assert!(message.contains("슬라이드가 없습니다"), "{message}");
}

/// The playback slide-show deck: slide 1 fades box 2 in on its click, and a click on box 3
/// starts a trigger sequence of one click that turns box 4 by a quarter turn.
fn trigger_deck() -> PathBuf {
    repo().join("testing/vrt/cases/playback-show/deck.pptx")
}

fn render_trigger(extra: &[&str], tag: &str) -> (std::process::Output, PathBuf) {
    let out = scratch(tag);
    let output = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .arg("render")
        .arg(trigger_deck())
        .arg("--out")
        .arg(&out)
        .args(["--format", "png"])
        .args(extra)
        .output()
        .expect("typeslides runs");
    (output, out)
}

#[test]
fn a_trigger_played_after_the_last_step_is_drawn() {
    let plain = render_trigger(&["--at", "1,1,1000"], "trigger-plain");
    let fired = render_trigger(
        &["--at", "1,1,1000", "--trigger", "0,0,1000"],
        "trigger-fired",
    );
    let before = written(&plain, "slide-1-step-1-1000ms.png");
    let after = written(&fired, "slide-1-step-1-1000ms-trigger-0-0-1000ms.png");
    assert_ne!(before, after, "the trigger's turn is drawn");
    let half = render_trigger(
        &["--at", "1", "1", "1000", "--trigger", "0", "0", "500"],
        "trigger-half",
    );
    let midway = written(&half, "slide-1-step-1-1000ms-trigger-0-0-500ms.png");
    assert_ne!(midway, after, "half way through the turn");
}

#[test]
fn a_trigger_the_slide_lacks_or_without_its_position_is_refused() {
    let (output, _) = render_trigger(&["--at", "1,1,0", "--trigger", "0,1,0"], "trigger-no-click");
    assert_eq!(output.status.code(), Some(1));
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("has no click 1"), "{message}");
    let (output, _) = render_trigger(&["--trigger", "0,0,0", "--at", "1,1,0"], "trigger-first");
    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("needs one"), "{message}");
}

/// `testing/fixtures/content-parts.pptx` with a picture on its first slide linking
/// `target` (an external relationship) and embedding nothing.
fn linking(target: &str) -> Vec<u8> {
    use std::io::{Cursor, Read as _, Write as _};
    let bytes = std::fs::read(repo().join("testing/fixtures/content-parts.pptx")).expect("deck");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("a ZIP");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let picture = "<p:pic><p:nvPicPr><p:cNvPr id=\"90\" name=\"Linked\"/><p:cNvPicPr/><p:nvPr/>\
        </p:nvPicPr><p:blipFill><a:blip r:link=\"rIdLinked\"/><a:stretch><a:fillRect/></a:stretch>\
        </p:blipFill><p:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"3048000\" cy=\"3048000\"/>\
        </a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:spTree>";
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).expect("an entry");
        let name = file.name().expect("a UTF-8 name").into_owned();
        let mut part = Vec::new();
        file.read_to_end(&mut part).expect("the entry");
        let replace = |part: Vec<u8>, before: &str, after: &str| {
            let text = String::from_utf8(part).expect("UTF-8");
            assert!(text.contains(before), "{before} is not in {name}");
            text.replacen(before, after, 1).into_bytes()
        };
        let part = match name.as_str() {
            "ppt/slides/slide1.xml" => replace(part, "</p:spTree>", picture),
            "ppt/slides/_rels/slide1.xml.rels" => replace(
                part,
                "</Relationships>",
                &format!(
                    "<Relationship Id=\"rIdLinked\" Type=\"http://schemas.openxmlformats.org/\
                     officeDocument/2006/relationships/image\" Target=\"{target}\" \
                     TargetMode=\"External\"/></Relationships>"
                ),
            ),
            _ => part,
        };
        out.start_file(name, options).expect("an entry");
        out.write_all(&part).expect("written");
    }
    out.finish().expect("finished").into_inner()
}

/// `typeslides render` of slide 1 of `deck` with `extra` options, its PNG bytes.
fn first_slide(deck: &Path, extra: &[&str], out: &Path) -> Vec<u8> {
    let status = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .arg("render")
        .arg(deck)
        .arg("--out")
        .arg(out)
        .args(["--format", "png", "--slide", "slide1"])
        .args(extra)
        .status()
        .expect("typeslides runs");
    assert!(status.success(), "typeslides render: {status}");
    std::fs::read(out.join("slide-1.png")).expect("slide 1")
}

/// A deck could name any file of the machine, so `typeslides render` reads a picture's linked file
/// only with `--linked-files`: without it the link draws as one reaching no file.
#[test]
fn a_linked_picture_is_read_only_with_linked_files() {
    let dir = scratch("linked-files");
    std::fs::create_dir_all(&dir).expect("a folder");
    // A 2 by 2 green PNG beside the deck.
    let green: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xFD,
        0xD4, 0x9A, 0x73, 0x00, 0x00, 0x00, 0x10, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x90,
        0xDB, 0x62, 0x03, 0x44, 0x0C, 0x10, 0x0A, 0x00, 0x1D, 0x1E, 0x04, 0x39, 0x5E, 0x12, 0x58,
        0xDB, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    std::fs::write(dir.join("green.png"), green).expect("the linked file");
    std::fs::write(dir.join("reached.pptx"), linking("green.png")).expect("a deck");
    std::fs::write(dir.join("missing.pptx"), linking("missing.png")).expect("a deck");
    let reached = dir.join("reached.pptx");
    let missing = dir.join("missing.pptx");
    let off = first_slide(&reached, &[], &dir.join("off"));
    let on = first_slide(&reached, &["--linked-files"], &dir.join("on"));
    let unreachable = first_slide(&missing, &["--linked-files"], &dir.join("unreachable"));
    assert_eq!(
        off, unreachable,
        "without the flag the link reaches no file"
    );
    assert_ne!(on, off, "with the flag the linked file is drawn");
}
