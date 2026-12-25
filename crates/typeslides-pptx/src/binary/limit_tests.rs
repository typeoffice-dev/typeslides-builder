//! The bounds on what converting a binary presentation produces and on what it looks up.

use std::path::Path;
use std::time::{Duration, Instant};

use std::cell::Cell;
use std::sync::Arc;

use typecore_alloc_count::{Counting, peak_bytes, reset_peak};

use super::escher::Props;
use super::record::{Record, kind};
use super::sheet::{Interactive, Sheet, read_sheet};
use super::text::{Chars, Para, Run, Text};
use super::xml::{Colors, Context, Rels, shape_numbers, write_shapes};
use super::{DEFAULT_SCHEME, Stop, convert, refuse_past_cap, xml};
use crate::PptxError;
use typecore_package::limits::{Limit, ReadLimits};

// The peak the tests below read counts every allocation of the process: nextest runs each test
// in a process of its own.
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn deck(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/package-files/binary")
            .join(name),
    )
    .expect("the deck")
}

fn limit_of(error: PptxError) -> Limit {
    match error {
        PptxError::Limit(e) => e.limit,
        other => panic!("not a limit error: {other}"),
    }
}

#[test]
fn converting_stops_at_the_xml_bytes_it_has_produced() {
    let bytes = deck("text_shapes.ppt");
    convert(&bytes, None, &ReadLimits::default()).expect("within the default limits");
    let limits = ReadLimits {
        total_xml_bytes: 4096,
        ..ReadLimits::default()
    };
    let error = convert(&bytes, None, &limits).expect_err("past the XML limit");
    assert_eq!(limit_of(error), Limit::TotalXmlBytes);
}

#[test]
fn converting_stops_at_the_part_it_has_produced_past_the_xml_part_limit() {
    let limits = ReadLimits {
        xml_part_bytes: 2048,
        ..ReadLimits::default()
    };
    let error = convert(&deck("text_shapes.ppt"), None, &limits).expect_err("a part past it");
    assert_eq!(limit_of(error), Limit::XmlPartBytes);
}

#[test]
fn converting_stops_at_the_entries_it_has_produced() {
    let limits = ReadLimits {
        entries: 8,
        ..ReadLimits::default()
    };
    let error = convert(&deck("text_shapes.ppt"), None, &limits).expect_err("past the entries");
    assert_eq!(limit_of(error), Limit::Entries);
}

#[test]
fn a_binary_presentation_larger_than_the_input_limit_is_refused() {
    let limits = ReadLimits {
        input_bytes: 1024,
        ..ReadLimits::default()
    };
    let error = convert(&deck("text_shapes.ppt"), None, &limits).expect_err("past the input");
    assert_eq!(limit_of(error), Limit::InputBytes);
}

/// The first link whose range covers each character, found by asking each character in turn.
fn first_covering(links: &[(usize, usize, Interactive)], len: usize) -> Vec<Option<usize>> {
    (0..len)
        .map(|k| links.iter().position(|(a, b, _)| *a <= k && k < *b))
        .collect()
}

fn link() -> Interactive {
    Interactive {
        action: 4,
        jump: 0,
        hyperlink: 1,
    }
}

#[test]
fn each_character_takes_the_first_link_that_covers_it() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for round in 0..200 {
        let len = next(60);
        let links: Vec<(usize, usize, Interactive)> = (0..next(12))
            .map(|_| {
                let start = next(80);
                (start, start + next(40), link())
            })
            .collect();
        assert_eq!(
            xml::link_index(&links, len),
            first_covering(&links, len),
            "round {round}: {links:?} over {len} characters"
        );
    }
}

#[test]
fn the_links_of_a_long_text_are_found_in_time_that_grows_with_its_length() {
    let len = 200_000;
    // Ranges past the text's end come first, then ranges that overlap one another and cover it.
    let mut links: Vec<(usize, usize, Interactive)> = (0..100_000)
        .map(|i| (len + i, len + i + 10, link()))
        .collect();
    links.extend((0..100_000).map(|i| (i % len, (i % len) + 1 + (i % 7) * 50_000, link())));
    let started = Instant::now();
    let found = xml::link_index(&links, len);
    let elapsed = started.elapsed();
    assert_eq!(found.len(), len);
    assert!(found.iter().all(|c| c.is_some()));
    assert!(
        elapsed < Duration::from_secs(2),
        "{} links over {len} characters took {elapsed:?}",
        links.len()
    );
}

#[test]
fn the_run_of_each_paragraph_is_found_in_time_that_grows_with_the_runs() {
    let runs = 100_000;
    let text = Text {
        paras: (0..runs)
            .map(|i| Run {
                count: 2,
                level: (i % 5) as u16,
                props: Para::default(),
            })
            .collect(),
        ..Text::default()
    };
    let ends = xml::ends_of(&text.paras);
    let started = Instant::now();
    for i in 0..runs {
        let run = xml::para_run(&text, &ends, i * 2).expect("a run");
        assert_eq!(run.level, (i % 5) as u16);
    }
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(2),
        "{runs} paragraph runs took {elapsed:?}"
    );
}

/// A record: version and instance, type, data.
fn record(version_and_instance: u16, kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = version_and_instance.to_le_bytes().to_vec();
    out.extend(kind.to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

/// A container record of `children`.
fn container(kind: u16, children: &[Vec<u8>]) -> Vec<u8> {
    record(0xF, kind, &children.concat())
}

/// A shape that holds the outline text `index`.
fn shape_with_outline_text(spid: u32, index: u32) -> Vec<u8> {
    let mut fsp = spid.to_le_bytes().to_vec();
    fsp.extend([0, 0, 0, 0]);
    let mut anchor = Vec::new();
    for v in [0i32, 0, 100, 100] {
        anchor.extend(v.to_le_bytes());
    }
    container(
        kind::SP_CONTAINER,
        &[
            record(202 << 4 | 2, kind::FSP, &fsp),
            record(0, kind::CLIENT_ANCHOR, &anchor),
            container(
                kind::CLIENT_TEXTBOX,
                &[record(0, kind::OUTLINE_TEXT_REF_ATOM, &index.to_le_bytes())],
            ),
        ],
    )
}

/// A slide whose drawing holds `count` shapes, each of the outline text 0.
fn slide_of_shapes_with_one_text(count: u32) -> Vec<u8> {
    slide_of_spids(&(0..count).map(|i| 2 + i).collect::<Vec<_>>())
}

/// A slide whose drawing holds a shape of the outline text 0 for each of `spids`.
fn slide_of_spids(spids: &[u32]) -> Vec<u8> {
    let patriarch = container(
        kind::SP_CONTAINER,
        &[record(0, kind::FSP, &[0, 0, 0, 0, 4, 0, 0, 0])],
    );
    let mut children = vec![patriarch];
    children.extend(spids.iter().map(|spid| shape_with_outline_text(*spid, 0)));
    container(
        kind::SLIDE,
        &[container(
            kind::DRAWING,
            &[container(
                kind::DG_CONTAINER,
                &[container(kind::SPGR_CONTAINER, &children)],
            )],
        )],
    )
}

fn read(bytes: &[u8], outline: &[Arc<Text>], defaults: &Arc<Props>) -> Sheet {
    let (slide, _) = Record::read(bytes).expect("the slide record");
    read_sheet(&slide, outline, defaults)
}

fn long_text(chars: usize, one_run_per_character: bool) -> Text {
    Text {
        chars: vec![u16::from(b'a'); chars],
        paras: vec![Run {
            count: chars + 1,
            level: 0,
            props: Para::default(),
        }],
        runs: match one_run_per_character {
            true => (0..chars)
                .map(|_| Run {
                    count: 1,
                    level: 0,
                    props: Chars::default(),
                })
                .collect(),
            false => Vec::new(),
        },
        ..Text::default()
    }
}

#[test]
fn shapes_that_name_one_outline_text_share_it_and_only_the_first_holds_it() {
    let bytes = slide_of_shapes_with_one_text(300);
    let text = Arc::new(long_text(1 << 20, false));
    let defaults = Arc::new(Props::default());
    reset_peak();
    let before = peak_bytes();
    let sheet = read(&bytes, std::slice::from_ref(&text), &defaults);
    let spent = peak_bytes() - before;
    assert_eq!(sheet.shapes.len(), 300);
    assert_eq!(
        sheet.shapes.iter().filter(|s| s.text.is_some()).count(),
        1,
        "a text is handed to one shape"
    );
    assert_eq!(Arc::strong_count(&text), 2);
    // 300 copies of the 2 MiB text would take 600 MiB.
    assert!(spent < 8 << 20, "reading the shapes spent {spent} bytes");
}

#[test]
fn writing_a_text_stops_at_the_bytes_its_part_may_hold() {
    let bytes = slide_of_shapes_with_one_text(1);
    // Every character in a run of its own: the XML is a hundred times the text.
    let text = Arc::new(long_text(300_000, true));
    let sheet = read(&bytes, std::slice::from_ref(&text), &Arc::default());
    let cap = 1 << 20;
    let scheme = DEFAULT_SCHEME;
    let cx = Context {
        colors: Colors::Named(&scheme),
        fonts: &[],
        pictures: &[],
        hyperlinks: &[],
        slide_parts: &[],
        styles: &[],
        master_rects: &[],
        layout: &[],
        master_anchors: &[],
        part: "ppt/slides/slide1.xml",
        slide_number: Some(1),
        cap,
        exceeded: Cell::new(false),
        groups_of_tables: Cell::new(0),
    };
    let mut out = String::new();
    reset_peak();
    let before = peak_bytes();
    write_shapes(
        &mut out,
        &sheet.shapes,
        &cx,
        &mut Rels::default(),
        &mut shape_numbers(&sheet.shapes),
    );
    let spent = peak_bytes() - before;
    assert!(cx.exceeded.get());
    assert!(out.len() < 2 * cap, "{} bytes written", out.len());
    // The text body is built apart and then copied into the part: both stay near the cap.
    assert!(spent < 16 * cap, "writing spent {spent} bytes");
    let stop: Stop = (cap, Limit::XmlPartBytes, 16 << 20);
    let error = refuse_past_cap(&cx, "ppt/slides/slide1.xml", stop).expect_err("past the cap");
    assert_eq!(limit_of(error), Limit::XmlPartBytes);
}

/// The shape numbers the part `xml` states, in order.
fn numbers_in(xml: &str) -> Vec<u32> {
    xml.split("<p:cNvPr id=\"")
        .skip(1)
        .filter_map(|piece| piece.split('"').next()?.parse().ok())
        .collect()
}

/// A drawing may give a shape no number, or one that another shape has: PowerPoint repairs or
/// renumbers a slide that states a number twice, so no two shapes of a converted part share one.
#[test]
fn no_two_shapes_of_a_converted_part_state_the_same_number() {
    let bytes = slide_of_spids(&[0, 2, 3, 1, 5, 5, 3]);
    let sheet = read(&bytes, &[Arc::new(long_text(8, false))], &Arc::default());
    let scheme = DEFAULT_SCHEME;
    let cx = Context {
        colors: Colors::Named(&scheme),
        fonts: &[],
        pictures: &[],
        hyperlinks: &[],
        slide_parts: &[],
        styles: &[],
        master_rects: &[],
        layout: &[],
        master_anchors: &[],
        part: "ppt/slides/slide1.xml",
        slide_number: Some(1),
        cap: 1 << 20,
        exceeded: Cell::new(false),
        groups_of_tables: Cell::new(0),
    };
    let mut out = String::new();
    write_shapes(
        &mut out,
        &sheet.shapes,
        &cx,
        &mut Rels::default(),
        &mut shape_numbers(&sheet.shapes),
    );
    let numbers = numbers_in(&out);
    assert_eq!(numbers.len(), 7, "{out}");
    let mut sorted = numbers.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 7, "{numbers:?}");
    // The numbers the drawing gives stay with their first shape.
    assert_eq!(numbers[1..3], [2, 3], "{numbers:?}");
    assert_eq!(numbers[4], 5, "{numbers:?}");
}
