//! One input method's composition, key by key, drawn in a paragraph of `characters`
//! characters and timed: each event draws the text box alone with its words as the
//! composition leaves them (`typeslides_render::render_composing`), once without a memo and
//! once through a [`LayoutMemo`] kept across the events, and the two drawings (and the fonts
//! they record) must be equal; the drawing is then rastered over the slide its list spans.
//!
//! `cargo run --release -p typeslides-doc --example compose_timing -- <characters> <offset>
//! <rounds> [--memo-only]`: the deck is one slide holding a 31 by 17 cm text box on a 33.867
//! by 19.05 cm slide, its one paragraph Korean and Latin words in Liberation Sans, as the
//! canvas's composing test holds it. The composition `ㅎ 하 한 한ㄱ 한그 한글` is typed at
//! character `offset` (and 37 characters further each round), `rounds` times; the median and
//! range of each phase is printed. `--memo-only` draws each event through the memo alone and
//! prints nothing, for a profiler.

use std::sync::Arc;
use std::time::Instant;

use typecore_doc::Files;
use typecore_font::{AppFonts, CjkPlatform, DirectorySource, DrawingFonts, default_font_mapping};
use typecore_text::editing::{TextPos, TextSpan};
use typecore_text::{LayoutMemo, LayoutWork, WrapWork};
use typeslides_doc::{DeckModel, ENTRY, build, text_resolver};
use typeslides_render::{Composed, Composing, RenderOptions, TextFonts, render_composing};

/// The events one Hangul syllable pair takes to compose.
const EVENTS: [&str; 6] = ["ㅎ", "하", "한", "한ㄱ", "한그", "한글"];

/// How many characters after the last round's place each round composes.
const ROUND_STEP: usize = 37;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (characters, offset, rounds, profile) = match args.as_slice() {
        [characters, offset, rounds] => (characters, offset, rounds, false),
        [characters, offset, rounds, flag] if flag == "--memo-only" => {
            (characters, offset, rounds, true)
        }
        _ => {
            eprintln!("usage: compose_timing <characters> <offset> <rounds> [--memo-only]");
            std::process::exit(2);
        }
    };
    let number = |s: &str| -> usize { s.parse().expect("a whole number") };
    let (characters, offset, rounds) = (number(characters), number(offset), number(rounds));
    let (slide, key, paragraph) = (0, "long/0", 0);
    let fonts_dir = typecore_font::env::FONTS
        .get()
        .expect("TYPECORE_FONTS names the app fonts");
    let fonts = Arc::new(
        AppFonts::checked(DirectorySource::new(fonts_dir)).expect("the app fonts read a face"),
    );
    let files = long_deck(characters);
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let deck_model = DeckModel::of(&built);
    let resolver = text_resolver(&deck_model.deck, &files, &fonts).expect("the chain builds");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        text_geometry: true,
        edit_geometry: true,
        ..RenderOptions::default()
    };
    let memo = LayoutMemo::default();
    let remembering = RenderOptions {
        text_memo: Some(&memo),
        ..options
    };
    // The element drawn once as the slide drawing before a composition draws it.
    render_composing(
        &deck_model.deck,
        slide,
        &Composing {
            key,
            cell: None,
            edits: &[],
            refit: false,
            crop: None,
        },
        &remembering,
    )
    .expect("the element draws");
    let mut alone = Vec::new();
    let mut kept = Vec::new();
    let mut raster = Vec::new();
    let mut works = Vec::new();
    for round in 0..rounds {
        // Each round composes at another place, so no round draws words an earlier one drew.
        let at = TextPos::new(paragraph, offset + ROUND_STEP * round);
        for text in EVENTS {
            let edits = [Composed {
                range: TextSpan { start: at, end: at },
                text,
            }];
            let composing = Composing {
                key,
                cell: None,
                edits: &edits,
                refit: false,
                crop: None,
            };
            if profile {
                render_composing(&deck_model.deck, slide, &composing, &remembering)
                    .expect("the element draws");
                continue;
            }
            let started = Instant::now();
            let (drawn, fonts) = DrawingFonts::recording(|| {
                render_composing(&deck_model.deck, slide, &composing, &options)
                    .expect("the element draws")
                    .expect("the slide holds the element")
            });
            alone.push(started.elapsed().as_secs_f64() * 1e3);
            let before = memo.work();
            let started = Instant::now();
            let (through, through_fonts) = DrawingFonts::recording(|| {
                render_composing(&deck_model.deck, slide, &composing, &remembering)
                    .expect("the element draws")
                    .expect("the slide holds the element")
            });
            kept.push(started.elapsed().as_secs_f64() * 1e3);
            works.push(delta(before, memo.work()));
            assert!(
                through == drawn,
                "the drawing through the memo differs at {text:?}"
            );
            assert_eq!(
                fonts, through_fonts,
                "the fonts recorded differ at {text:?}"
            );
            let started = Instant::now();
            typecore_raster::render(&drawn.list, drawn.faces.as_slice(), 1.0)
                .expect("the element rasters");
            raster.push(started.elapsed().as_secs_f64() * 1e3);
        }
    }
    report("element drawn with the composition, no memo", &mut alone);
    report(
        "element drawn with the composition, through a memo",
        &mut kept,
    );
    report(
        "element's drawing rastered at 1x over the slide",
        &mut raster,
    );
    if !works.is_empty() {
        let converged = works.iter().filter(|w| w.wrap.converged > 0).count();
        let mut laid: Vec<u64> = works.iter().map(|w| w.wrap.lines_laid).collect();
        let mut measured: Vec<u64> = works.iter().map(|w| w.measured).collect();
        laid.sort_unstable();
        measured.sort_unstable();
        println!(
            "through the memo, per event: breaks met in {converged} of {} events; lines laid median {} max {}; runs measured median {} max {}",
            works.len(),
            laid[laid.len() / 2],
            laid[laid.len() - 1],
            measured[measured.len() / 2],
            measured[measured.len() - 1]
        );
    }
    if let Some(last) = works.last() {
        println!(
            "work of the last event through the memo: {} asked, {} measured, {} wraps, {} tokens, {} lines laid, {} lines reused, {} resumed, {} converged; memo holds {} bytes",
            last.asked,
            last.measured,
            last.wrap.wraps,
            last.wrap.tokens,
            last.wrap.lines_laid,
            last.wrap.lines_reused,
            last.wrap.resumed,
            last.wrap.converged,
            memo.bytes()
        );
    }
    println!("every drawing through the memo equals the drawing without it");
}

/// The words the paragraph repeats.
const WORDS: &str = "입력기 조합 문단 composition 글자 measure 한글 편집 ";

/// The deck: one slide, one text box, one paragraph of at least `characters` characters.
fn long_deck(characters: usize) -> Files {
    let mut words = String::new();
    while words.chars().count() < characters {
        words.push_str(WORDS);
    }
    let deck = r#"import { Layout, Master, P, Presentation, Slide, TextBox, Theme } from "@typeslides/components";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <Master id="plain">
      <Theme name="Long" themeElements={{
        clrScheme: {
          name: "Long",
          dk1: { srgbClr: { val: "1A1A1A" } }, lt1: { srgbClr: { val: "FFFFFF" } },
          dk2: { srgbClr: { val: "1F4E79" } }, lt2: { srgbClr: { val: "EDEFF2" } },
          accent1: { srgbClr: { val: "1F4E79" } }, accent2: { srgbClr: { val: "ED7D31" } },
          accent3: { srgbClr: { val: "A5A5A5" } }, accent4: { srgbClr: { val: "FFC000" } },
          accent5: { srgbClr: { val: "5B9BD5" } }, accent6: { srgbClr: { val: "70AD47" } },
          hlink: { srgbClr: { val: "0563C1" } }, folHlink: { srgbClr: { val: "954F72" } },
        },
        fontScheme: {
          name: "Long",
          majorFont: { latin: { typeface: "Liberation Sans" }, ea: { typeface: "" }, cs: { typeface: "" } },
          minorFont: { latin: { typeface: "Liberation Sans" }, ea: { typeface: "" }, cs: { typeface: "" } },
        },
        fmtScheme: {
          name: "Long",
          fillStyleLst: { solidFill: [{ schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }] },
          lnStyleLst: { ln: [
            { w: "0.5pt", solidFill: { schemeClr: { val: "phClr" } } },
            { w: "1pt", solidFill: { schemeClr: { val: "phClr" } } },
            { w: "1.5pt", solidFill: { schemeClr: { val: "phClr" } } },
          ] },
          effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
          bgFillStyleLst: { solidFill: [{ schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }] },
        },
      }} />
      <Layout id="blank" name="Blank" type="blank" />
    </Master>
    <Slide layout="blank" key="long">
      <TextBox key="long" frame={{ x: "1cm", y: "1cm", width: "31cm", height: "17cm" }}>
        <P>WORDS</P>
      </TextBox>
    </Slide>
  </Presentation>
);
"#
    .replace("WORDS", &words);
    Files::from([("deck.tsx".to_owned(), deck.into_bytes())])
}

/// The work between two counts.
fn delta(a: LayoutWork, b: LayoutWork) -> LayoutWork {
    LayoutWork {
        asked: b.asked - a.asked,
        measured: b.measured - a.measured,
        wrap: WrapWork {
            wraps: b.wrap.wraps - a.wrap.wraps,
            tokens: b.wrap.tokens - a.wrap.tokens,
            lines_laid: b.wrap.lines_laid - a.wrap.lines_laid,
            lines_reused: b.wrap.lines_reused - a.wrap.lines_reused,
            resumed: b.wrap.resumed - a.wrap.resumed,
            converged: b.wrap.converged - a.wrap.converged,
        },
    }
}

fn report(what: &str, times: &mut [f64]) {
    times.sort_by(f64::total_cmp);
    if let (Some(low), Some(high)) = (times.first(), times.last()) {
        println!(
            "{what}: {} events, median {:.2} ms, range {low:.2} to {high:.2} ms",
            times.len(),
            times[times.len() / 2]
        );
    }
}
