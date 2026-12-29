//! A part many relationships lead to costs the package's size, not the product of both: what the
//! deck holds once is read once, and the copies it holds for each relationship are bounded
//! together. Held by the bytes the reading asks for, by what the deck holds and by the refusal.

use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use typecore_alloc_count::bytes_asked;
use typecore_package::{ReadLimits, Unlocking};
use typeslides_model::deck::PreservedPart;
use typeslides_pptx::{
    DisassembleError, Disassembled, PptxError, Root, assemble, disassemble, merge_edit, read,
    read_unlocked, write,
};
use zip::ZipArchive;

use crate::{one_at_a_time, package};

const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const UNKNOWN: &str = "http://example.com/relationships/unknown";

const TYPES: &str = "[Content_Types].xml";
pub(super) const SLIDE: &str = "ppt/slides/slide1.xml";
const SLIDE_RELS: &str = "ppt/slides/_rels/slide1.xml.rels";

/// The parts of a deck of one slide, `edit` applied to each part it names.
pub(super) fn deck(
    edits: &[(&str, &dyn Fn(String) -> String)],
    more: &[(&str, String)],
) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/python-pptx/test_slides.pptx");
    let mut zip = ZipArchive::new(Cursor::new(fs::read(path).unwrap())).unwrap();
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if let Some((_, edit)) = edits.iter().find(|(n, _)| *n == name) {
            let text = String::from_utf8(bytes).unwrap();
            let edited = edit(text.clone());
            assert_ne!(edited, text, "{name} is as it was");
            bytes = edited.into_bytes();
        }
        parts.push((name, bytes));
    }
    let more = more
        .iter()
        .map(|(n, t)| (n.to_string(), t.clone().into_bytes()));
    parts.extend(more);
    let parts: Vec<(&str, &[u8])> = parts.iter().map(|(n, b)| (n.as_str(), &b[..])).collect();
    package(&parts)
}

/// `text` with `more` before the closing tag of its root element `root`.
fn within(text: &str, root: &str, more: &str) -> String {
    let end = format!("</{root}>");
    assert!(text.contains(&end), "no {end}");
    text.replacen(&end, &format!("{more}{end}"), 1)
}

/// `count` relationships of type `kind` to `target`.
fn relationships(count: usize, kind: &str, target: &str) -> String {
    (0..count)
        .map(|i| format!(r#"<Relationship Id="x{i}" Type="{kind}" Target="{target}"/>"#))
        .collect()
}

fn relationships_part(within: &str) -> String {
    format!(r#"<Relationships xmlns="{RELATIONSHIPS}">{within}</Relationships>"#)
}

/// What the reading of `bytes` into a deck gives, and the bytes it asks for.
fn deck_of(bytes: &[u8]) -> (Result<Disassembled, DisassembleError>, usize) {
    let package = read(bytes).unwrap();
    let before = bytes_asked();
    let back = disassemble(&package);
    (back, bytes_asked() - before)
}

/// The parts `back` keeps for the relationships to `name`. The deck itself brings two of its own.
fn kept<'a>(back: &'a Disassembled, name: &str) -> Vec<&'a PreservedPart> {
    let parts = back.deck.preserved_parts.iter();
    parts.filter(|p| p.name == name).collect()
}

fn refused_again(back: Result<Disassembled, DisassembleError>) {
    match back {
        Err(DisassembleError::Relationships { message, .. }) => {
            assert!(message.contains("beyond the package"), "{message}");
        }
        Err(other) => panic!("refused, but for another reason: {other}"),
        Ok(back) => panic!("read, with {} slides", back.deck.slides.len()),
    }
}

#[test]
fn a_slide_listed_many_times_is_not_copied_without_end() {
    /// The bytes of a name in the slide, which make the slide a megabyte.
    const NAME: usize = 1 << 20;
    let _one = one_at_a_time();
    let listed = |times: usize| {
        deck(
            &[
                ("ppt/presentation.xml", &|t| {
                    let at = t.find("<p:sldId ").unwrap();
                    let len = t[at..].find("/>").unwrap() + 2;
                    let entry = t[at..at + len].to_string();
                    t.replacen(&entry, &entry.repeat(times), 1)
                }),
                (SLIDE, &|t| {
                    t.replacen(" name=\"", &format!(" name=\"{}", "n".repeat(NAME)), 1)
                }),
            ],
            &[],
        )
    };
    // Whether to repair is asked in one line, and each further entry is a slide of its own that
    // holds nothing of the one it names. The bytes the question and the repair ask for:
    let asked = |times: usize| {
        let bytes = listed(times);
        let before = bytes_asked();
        let refused = read(&bytes).unwrap_err();
        let question = bytes_asked() - before;
        let PptxError::NeedsRepair(why) = refused else {
            panic!("refused, but for another reason: {refused}");
        };
        let line = format!("the slide {SLIDE} is listed again, {} times", times - 1);
        assert_eq!(why, [line]);

        let repairing = Unlocking {
            repair: true,
            ..Unlocking::default()
        };
        let before = bytes_asked();
        let package = read_unlocked(&bytes, &ReadLimits::default(), &repairing).unwrap();
        let back = disassemble(&package).unwrap();
        let repair = bytes_asked() - before;
        assert_eq!(back.deck.slides.len(), times);
        let long = back.deck.slides.iter().filter(|slide| {
            let slide = Root::Slide(Box::new(slide.slide.clone()));
            slide.write().len() > NAME
        });
        assert_eq!(long.count(), 1);
        (question, repair)
    };
    let (few, many) = (asked(4), asked(400));
    // However many entries name it, the slide of a megabyte is asked for 3 times over by the
    // question and 27 times over by the repair with the reading of the deck after it.
    assert!(few.0 < 6 * NAME, "{} bytes asked for the question", few.0);
    assert!(few.1 < 40 * NAME, "{} bytes asked for the repair", few.1);
    // A further entry costs the question some 110 bytes and the repair 98 KB, an empty slide with
    // its parts. A copy of the slide for each would cost a megabyte.
    let each = |few: usize, many: usize| many.saturating_sub(few) / (400 - 4);
    let (question, repair) = (each(few.0, many.0), each(few.1, many.1));
    assert!(question < 1 << 10, "{question} bytes asked for each entry");
    assert!(repair < NAME / 4, "{repair} bytes asked for each entry");
}

#[test]
fn a_picture_related_many_times_is_put_into_the_deck_once() {
    let _one = one_at_a_time();
    let count = 300;
    let related = relationships(count, IMAGE, "../media/image1.gif");
    let bytes = deck(
        &[(SLIDE_RELS, &|t| within(&t, "Relationships", &related))],
        &[(
            "ppt/media/_rels/image1.gif.rels",
            relationships_part(&relationships(count, UNKNOWN, "elsewhere.bin")),
        )],
    );
    let back = deck_of(&bytes).0.unwrap();
    let kept = back.deck.slides[0].rels.len();
    assert!(kept >= count, "{kept} relationships of the slide");
    let told = back.dropped.iter().filter(|d| d.contains("image1.gif"));
    assert_eq!(told.count(), count);
}

#[test]
fn a_part_kept_for_many_relationships_does_not_keep_its_own_for_each_without_end() {
    let _one = one_at_a_time();
    let bytes = |count: usize| {
        let related = relationships(count, UNKNOWN, "../unknown/part.xml");
        deck(
            &[
                (SLIDE_RELS, &|t| within(&t, "Relationships", &related)),
                (TYPES, &|t| {
                    let part = r#"<Override PartName="/ppt/unknown/part.xml" ContentType="application/unknown+xml"/>"#;
                    within(&t, "Types", part)
                }),
            ],
            &[
                ("ppt/unknown/part.xml", "<unknown/>".to_string()),
                (
                    "ppt/unknown/_rels/part.xml.rels",
                    relationships_part(&relationships(count, IMAGE, "../media/image1.gif")),
                ),
            ],
        )
    };
    let back = deck_of(&bytes(20)).0.unwrap();
    let parts = kept(&back, "ppt/unknown/part.xml");
    assert_eq!(parts.len(), 20);
    assert!(parts.iter().all(|p| p.rels.len() == 20));
    refused_again(deck_of(&bytes(1_000)).0);
}

#[test]
fn the_content_types_are_read_once_for_all_the_relationships() {
    let _one = one_at_a_time();
    let count = 2_000;
    let related = relationships(count, UNKNOWN, "../unknown/part.xml");
    let overrides: String = (0..count)
        .map(|i| format!(r#"<Override PartName="/other/part{i}.xml" ContentType="a/b"/>"#))
        .collect();
    let bytes = deck(
        &[
            (SLIDE_RELS, &|t| within(&t, "Relationships", &related)),
            (TYPES, &|t| within(&t, "Types", &overrides)),
        ],
        &[("ppt/unknown/part.xml", "<unknown/>".to_string())],
    );
    let (back, asked) = deck_of(&bytes);
    assert_eq!(kept(&back.unwrap(), "ppt/unknown/part.xml").len(), count);
    // The list of the parts' types alone is over a hundred kilobytes, held anew for each.
    assert!(asked < 64 << 20, "{asked} bytes asked for");
}

#[test]
fn a_long_folder_before_many_short_targets_is_counted_for_each() {
    let _one = one_at_a_time();
    // Each of 4,000 targets of one letter stands in a folder of 4,000: 16 MB for a part whose
    // relationships take 200 KB.
    let folder = |part: usize| format!("ppt/{part}{}", "f".repeat(4_000));
    let bytes = |parts: usize| {
        let related: String = (0..parts)
            .map(|p| {
                let target = folder(p);
                let target = target.trim_start_matches("ppt/");
                format!(r#"<Relationship Id="x{p}" Type="{UNKNOWN}" Target="../{target}/a.xml"/>"#)
            })
            .collect();
        let more: Vec<(String, String)> = (0..parts)
            .flat_map(|p| {
                let inner = relationships_part(&relationships(4_000, "u", "b"));
                [
                    (format!("{}/a.xml", folder(p)), "<unknown/>".to_string()),
                    (format!("{}/_rels/a.xml.rels", folder(p)), inner),
                ]
            })
            .collect();
        let more: Vec<(&str, String)> = more.iter().map(|(n, t)| (&n[..], t.clone())).collect();
        deck(
            &[(SLIDE_RELS, &|t| within(&t, "Relationships", &related))],
            &more,
        )
    };
    let back = deck_of(&bytes(1)).0.unwrap();
    assert_eq!(kept(&back, &format!("{}/a.xml", folder(0))).len(), 1);
    refused_again(deck_of(&bytes(4)).0);
}

#[test]
fn the_names_of_a_part_preserved_for_each_relationship_are_counted() {
    let _one = one_at_a_time();
    // A content type of a megabyte, which the part preserved for each relationship holds.
    let kind = "k".repeat(1 << 20);
    let bytes = |count: usize| {
        let related = relationships(count, UNKNOWN, "../unknown/part.bin");
        let entry = format!(r#"<Override PartName="/ppt/unknown/part.bin" ContentType="{kind}"/>"#);
        deck(
            &[
                (SLIDE_RELS, &|t| within(&t, "Relationships", &related)),
                (TYPES, &|t| within(&t, "Types", &entry)),
            ],
            &[("ppt/unknown/part.bin", "bytes".to_string())],
        )
    };
    let back = deck_of(&bytes(4)).0.unwrap();
    assert_eq!(kept(&back, "ppt/unknown/part.bin").len(), 4);
    let (back, asked) = deck_of(&bytes(1_000));
    refused_again(back);
    assert!(asked < 200 << 20, "{asked} bytes asked for");
}

/// `held` in the place of ink the package lacks, in the slide of a deck whose slide has the
/// relationships `related` more. The prefix `x` stands for `namespace` in it.
fn standing_in(namespace: &str, held: &str, related: &str) -> Vec<u8> {
    let alternate = format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" Requires="p14"><p:contentPart r:id="none"/></mc:Choice><mc:Fallback xmlns:x="{namespace}">{held}</mc:Fallback></mc:AlternateContent>"#
    );
    deck(
        &[
            (SLIDE, &|t| within(&t, "p:spTree", &alternate)),
            (SLIDE_RELS, &|t| {
                within(&t, "Relationships", &format!("{related}<!-- -->"))
            }),
        ],
        &[],
    )
}

#[test]
fn the_namespaces_declared_again_on_what_stands_in_for_lost_content_are_counted() {
    let _one = one_at_a_time();
    // The name of a namespace of a megabyte, which each element is written with that takes the
    // place of the lost ink.
    let namespace = "n".repeat(1 << 20);
    let bytes = |count: usize| standing_in(&namespace, &"<x:mark/>".repeat(count), "");
    let back = deck_of(&bytes(4)).0.unwrap();
    let slide = Root::Slide(Box::new(back.deck.slides[0].slide.clone()));
    assert_eq!(slide.write().matches("<x:mark ").count(), 4);
    let (back, asked) = deck_of(&bytes(400));
    refused_again(back);
    assert!(asked < 200 << 20, "{asked} bytes asked for");
}

#[test]
fn a_long_name_many_elements_give_for_what_is_lost_is_told_cut() {
    let _one = one_at_a_time();
    let count = 400;
    // Ink of a megabyte's name, which the package lacks.
    let target = format!("../{}", "t".repeat(1 << 20));
    let related = format!(r#"<Relationship Id="long" Type="{IMAGE}" Target="{target}"/>"#);
    let ink = r#"<p:contentPart r:id="long"/>"#.repeat(count);
    let (back, asked) = deck_of(&standing_in("urn:x", &ink, &related));
    let dropped = back.unwrap().dropped;
    let of_ink = |line: &&String| line.contains("p:contentPart: it names ppt/ttt");
    let told: Vec<&String> = dropped.iter().filter(of_ink).collect();
    assert_eq!(told.len(), count);
    assert!(told.iter().all(|line| line.len() < 400));
    assert!(asked < 100 << 20, "{asked} bytes asked for");
}

/// The bytes merging an edit that adds `count` slides into `original` asks for. Every part
/// written costs its compression, so an edit is held against the same one of another original.
fn merging(original: &[u8], count: usize) -> usize {
    let base = disassemble(&read(&deck(&[], &[])).unwrap()).unwrap().deck;
    let mut edited = base.clone();
    for i in 0..count {
        let mut slide = (*base.slides[0]).clone();
        slide.key = format!("added{i}");
        slide.rels.clear();
        edited.slides.push(slide.into());
    }
    let base = write(&assemble(&base).unwrap()).unwrap();
    let edited = write(&assemble(&edited).unwrap()).unwrap();
    let before = bytes_asked();
    let merged = merge_edit(original, &base, &edited, &Default::default()).unwrap();
    let asked = bytes_asked() - before;
    let slides = merged
        .added
        .iter()
        .filter(|n| n.starts_with("ppt/slides/slide"));
    assert_eq!(slides.count(), count);
    asked
}

#[test]
fn the_names_of_a_package_are_gone_through_once_however_many_parts_an_edit_adds() {
    let _one = one_at_a_time();
    let long = "n".repeat(100);
    let names: Vec<String> = (0..5_000).map(|i| format!("other/{long}{i}.bin")).collect();
    let more: Vec<(&str, String)> = names.iter().map(|n| (&n[..], String::new())).collect();
    let (few, many) = (deck(&[], &[]), deck(&[], &more));
    // What the 5,000 names take beside an edit of one slide and beside one of 200.
    let taken = |count: usize| merging(&many, count).saturating_sub(merging(&few, count));
    let (one, all) = (taken(1), taken(200));
    assert!(all < 2 * one, "{one} bytes asked for, then {all}");
}
