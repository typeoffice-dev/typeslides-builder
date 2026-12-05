//! A package read with its binary parts left where it lives: the XML parts read as `read`
//! reads them, each binary part held as its identity and length only and inflated when it is
//! first loaded, every part counted against the read limits when it is opened.

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use typecore_alloc_count::{Counting, bytes_alive, peak_bytes, reset_peak};
use typecore_model::assets::{AssetError, AssetId};
use typecore_package::deferred::PackageOrigin;
use typecore_package::limits::UnzipError;
use typecore_package::{Limit, ReadLimits};
use typeslides_pptx::{
    PptxError, check_deferred, check_with, disassemble, disassemble_deferred, read, read_deferred,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// One test at a time, so a measured peak is that test's read alone.
static ONE: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

const MIB: usize = 1 << 20;

/// What `f` returns and the most bytes it held allocated at once.
fn measured<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let base = bytes_alive();
    reset_peak();
    let out = f();
    (out, peak_bytes().saturating_sub(base))
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing")
            .join(name),
    )
    .unwrap()
}

/// `len` bytes that do not deflate, as a video's do not.
fn noise(len: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.extend_from_slice(&state.to_le_bytes());
    }
    out.truncate(len);
    out
}

const VIDEO: &str = "ppt/media/clip.mp4";

/// `embedded-objects.pptx` with its video `video`, stored.
fn with_video(video: &[u8]) -> Vec<u8> {
    let bytes = fixture("fixtures/embedded-objects.pptx");
    let mut zip = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let method = if name == VIDEO {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };
        out.start_file(
            name.as_str(),
            SimpleFileOptions::default().compression_method(method),
        )
        .unwrap();
        if name == VIDEO {
            out.write_all(video).unwrap();
        } else {
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            out.write_all(&data).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

fn memory(bytes: Vec<u8>) -> PackageOrigin {
    PackageOrigin::Memory(bytes.into())
}

#[test]
fn reading_holds_no_binary_part_and_names_each_by_its_identity() {
    let _one = one_at_a_time();
    let video = noise(32 * MIB);
    let id = AssetId::of(&video);
    let bytes = with_video(&video);
    drop(video);
    let origin = memory(bytes);
    let (deferred, peak) = measured(|| read_deferred(origin, &ReadLimits::default()).unwrap());
    assert!(peak < 2 * MIB, "{peak} bytes held reading a 32 MiB video");
    let part = deferred.parts.get(VIDEO).unwrap();
    assert_eq!((part.id, part.len), (id, 32 * MIB as u64));
    assert!(
        deferred.package.parts.iter().all(|p| p.name != VIDEO),
        "no binary part in the package"
    );
    assert_eq!(deferred.parts.reads(VIDEO), 0);
}

#[test]
fn a_deck_read_deferred_names_its_media_unread_and_loads_them_once() {
    let _one = one_at_a_time();
    let video = noise(8 * MIB);
    let deferred = read_deferred(memory(with_video(&video)), &ReadLimits::default()).unwrap();
    let (back, peak) = measured(|| disassemble_deferred(&deferred).unwrap());
    assert!(peak < 2 * MIB, "{peak} bytes held disassembling");
    let assets = &back.deck.assets;
    assert_eq!(assets.file_len("media/clip.mp4"), Some(8 * MIB));
    assert!(
        assets.get("media/clip.mp4").is_none(),
        "the video is not held"
    );
    assert_eq!(deferred.parts.reads(VIDEO), 0);
    assert_eq!(&assets.load("media/clip.mp4").unwrap()[..], &video[..]);
    assert_eq!(&assets.load("media/clip.mp4").unwrap()[..], &video[..]);
    assert_eq!(
        deferred.parts.reads(VIDEO),
        1,
        "inflated once, at the first load"
    );
}

#[test]
fn a_package_read_deferred_disassembles_and_checks_as_one_read_whole() {
    let _one = one_at_a_time();
    for name in [
        "feature-deck/feature-deck.pptx",
        "fixtures/embedded-objects.pptx",
    ] {
        let bytes = fixture(name);
        let whole = read(&bytes).unwrap();
        let deferred = read_deferred(memory(bytes), &ReadLimits::default()).unwrap();
        let (a, b) = (
            disassemble(&whole).unwrap(),
            disassemble_deferred(&deferred).unwrap(),
        );
        assert!(a.deck == b.deck, "{name}: the decks differ");
        assert_eq!(a.dropped, b.dropped, "{name}");
        assert_eq!(a.warnings, b.warnings, "{name}");
        for path in a.deck.assets.paths() {
            assert_eq!(
                a.deck.assets.load(path).unwrap(),
                b.deck.assets.load(path).unwrap(),
                "{name}: {path}"
            );
        }
        let limits = ReadLimits::default();
        assert_eq!(
            check_with(&whole, &limits),
            check_deferred(&deferred, &limits),
            "{name}"
        );
    }
}

#[test]
fn a_binary_part_past_a_limit_is_refused_when_the_package_is_opened() {
    let _one = one_at_a_time();
    let bytes = with_video(&noise(2 * MIB));
    let limits = ReadLimits {
        part_bytes: MIB as u64,
        ..ReadLimits::default()
    };
    match read_deferred(memory(bytes.clone()), &limits) {
        Err(PptxError::Limit(e)) => {
            assert_eq!(e.limit, Limit::PartBytes);
            assert_eq!(e.part.as_deref(), Some(VIDEO));
        }
        other => panic!("not refused by the part limit: {other:?}"),
    }
    let limits = ReadLimits {
        total_bytes: MIB as u64,
        ..ReadLimits::default()
    };
    match read_deferred(memory(bytes), &limits) {
        Err(PptxError::Limit(e)) => assert_eq!(e.limit, Limit::TotalBytes),
        other => panic!("not refused by the package limit: {other:?}"),
    }
}

/// A file of this test binary's own under the target's temporary folder.
fn temporary(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("deferred-{name}"))
}

#[test]
fn a_package_read_from_a_file_reads_its_parts_again_from_it_and_refuses_a_changed_file() {
    let _one = one_at_a_time();
    let video = noise(4 * MIB);
    let path = temporary("file.pptx");
    std::fs::write(&path, with_video(&video)).unwrap();
    let deferred =
        read_deferred(PackageOrigin::File(path.clone()), &ReadLimits::default()).unwrap();
    let back = disassemble_deferred(&deferred).unwrap();
    assert_eq!(
        &back.deck.assets.load("media/clip.mp4").unwrap()[..],
        &video[..]
    );
    // Another video under the same name: the file the deck was read from changed.
    let other = back.deck.clone();
    std::fs::write(&path, with_video(&noise(4 * MIB - 1))).unwrap();
    other.assets.release_to(0);
    assert_eq!(
        other.assets.load("media/clip.mp4"),
        Err(AssetError::Changed {
            path: "media/clip.mp4".into()
        })
    );
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn a_part_past_the_loaded_part_limit_opens_and_is_refused_when_loaded_whole() {
    let _one = one_at_a_time();
    let video = noise(3 * MIB);
    let limits = ReadLimits {
        loaded_part_bytes: 2 * MIB as u64,
        ..ReadLimits::default()
    };
    let deferred = read_deferred(memory(with_video(&video)), &limits).unwrap();
    let (result, peak) = measured(|| deferred.parts.inflate(VIDEO));
    match result {
        Err(UnzipError::Limit(e)) => {
            assert_eq!(e.limit, Limit::LoadedPartBytes);
            assert_eq!(e.part.as_deref(), Some(VIDEO));
        }
        other => panic!(
            "not refused by the loaded part limit: {:?}",
            other.map(|b| b.len())
        ),
    }
    assert!(peak < MIB, "{peak} bytes: refused before inflating");
    let back = disassemble_deferred(&deferred).unwrap();
    assert!(back.deck.assets.load("media/clip.mp4").is_err());
    let limits = ReadLimits {
        loaded_part_bytes: 3 * MIB as u64,
        ..ReadLimits::default()
    };
    let deferred = read_deferred(memory(with_video(&video)), &limits).unwrap();
    assert_eq!(deferred.parts.inflate(VIDEO).unwrap(), video);
}
