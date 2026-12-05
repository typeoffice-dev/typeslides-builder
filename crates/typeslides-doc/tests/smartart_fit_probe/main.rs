//! The text sizes PowerPoint fitted to the SmartArts of the SmartArt lines probe
//! (`testing/powerpoint-probes/smartart-lines`), replayed: each SmartArt is authored again
//! in the probe's faces and laid out, and every node's paragraph sizes are compared with
//! the sizes PowerPoint saved in its drawing part. `readings.json` holds fourteen faces set
//! as the theme's minor Latin font; `mixed-readings.json` seven pairs of a minor Latin and a
//! minor East Asian font, with node lines of Latin words, East Asian words and both. The
//! faces are PowerPoint for Mac's, which this repository may use but not distribute: the
//! deck reads them from its `fonts/` folder, filled from where they are installed, and a
//! trial is ignored with the reason where a face is absent, unless
//! `TYPECORE_REQUIRE_FONTS` is set.
//!
//! The probe's formatted slides (`faces.py`'s FORMATS) state their sizes in the data model
//! and are not replayed.

#[path = "../common/mod.rs"]
mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use common::{n, theme_with_minor};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::Value;
use typecore_font::AppFonts;
use typecore_model::schema::{a, dsp};
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{DeckModel, lay_out};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

/// The folders a face file is looked for in, PowerPoint's own bundle first.
const DIRS: [&str; 5] = [
    "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts",
    "~/Library/Fonts",
    "/Library/Fonts",
    "/System/Library/Fonts",
    "/System/Library/Fonts/Supplemental",
];

/// The probe's faces: family and file.
const FACES: [(&str, &str); 14] = [
    ("Calibri", "Calibri.ttf"),
    ("Arial", "arial.ttf"),
    ("Aptos", "Aptos.ttf"),
    ("Candara", "Candara.ttf"),
    ("Times New Roman", "times.ttf"),
    ("Verdana", "Verdana.ttf"),
    ("Tahoma", "tahoma.ttf"),
    ("Yu Gothic", "YuGothR.ttc"),
    ("Malgun Gothic", "malgun.ttf"),
    ("Meiryo", "meiryo.ttc"),
    ("MS Gothic", "msgothic.ttc"),
    ("Batang", "batang.ttc"),
    ("Gulim", "gulim.ttc"),
    ("Microsoft YaHei", "msyh.ttc"),
];

/// An item of a SmartArt: its text and its sub-items.
type Item = (&'static str, &'static [&'static str]);

/// A slide of a probe deck: name, layout, frame width and height in EMU, items.
type Variant = (&'static str, &'static str, i64, i64, &'static [Item]);

/// The probe deck's slides `deck.tsx` lays out with the layout's own sizes.
const VARIANTS: [Variant; 12] = [
    (
        "base",
        "process",
        8_128_000,
        2_743_200,
        &[
            ("Plan", &[]),
            ("Build", &["Draft", "Review"]),
            ("Ship", &[]),
        ],
    ),
    (
        "short",
        "process",
        8_128_000,
        1_800_000,
        &[
            ("Plan", &[]),
            ("Build", &["Draft", "Review"]),
            ("Ship", &[]),
        ],
    ),
    (
        "tall",
        "process",
        8_128_000,
        4_000_000,
        &[
            ("Plan", &[]),
            ("Build", &["Draft", "Review"]),
            ("Ship", &[]),
        ],
    ),
    (
        "items2",
        "process",
        8_128_000,
        2_743_200,
        &[("Plan", &[]), ("Build", &["Draft", "Review"])],
    ),
    (
        "items5",
        "process",
        11_049_000,
        2_743_200,
        &[
            ("Plan", &[]),
            ("Build", &["Draft", "Review"]),
            ("Test", &[]),
            ("Ship", &[]),
            ("Run", &[]),
        ],
    ),
    (
        "kids1",
        "process",
        8_128_000,
        2_743_200,
        &[("Plan", &[]), ("Build", &["Draft"]), ("Ship", &[])],
    ),
    (
        "kids4",
        "process",
        8_128_000,
        4_000_000,
        &[
            ("Plan", &[]),
            ("Build", &["Draft", "Review", "Test", "Fix"]),
            ("Ship", &[]),
        ],
    ),
    (
        "kids7",
        "process",
        8_128_000,
        5_400_000,
        &[
            ("Plan", &[]),
            (
                "Build",
                &["One", "Two", "Three", "Four", "Five", "Six", "Seven"],
            ),
            ("Ship", &[]),
        ],
    ),
    (
        "wrapped",
        "process",
        8_128_000,
        4_000_000,
        &[
            ("Plan", &[]),
            (
                "Build",
                &["Draft the plan in full", "Review and approve it"],
            ),
            ("Ship", &[]),
        ],
    ),
    (
        "parents",
        "process",
        8_128_000,
        4_000_000,
        &[
            ("Plan the work", &["Scope"]),
            ("Build", &["Draft", "Review"]),
            ("Ship", &["Test", "Release"]),
        ],
    ),
    (
        "list",
        "list",
        8_128_000,
        4_000_000,
        &[
            ("Plan", &["Scope", "Budget"]),
            ("Build", &[]),
            ("Ship", &["Release"]),
        ],
    ),
    (
        "list6",
        "list",
        11_049_000,
        5_400_000,
        &[
            ("One", &[]),
            ("Two", &["Two a", "Two b", "Two c"]),
            ("Three", &[]),
            ("Four", &[]),
            ("Five", &["Five a"]),
            ("Six", &[]),
        ],
    ),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    DIRS.iter()
        .filter_map(|dir| match dir.strip_prefix("~/") {
            Some(rest) => home.as_ref().map(|home| home.join(rest)),
            None => Some(PathBuf::from(dir)),
        })
        .collect()
}

/// `file` from the first folder that holds it.
fn find_face(file: &str) -> Option<Vec<u8>> {
    dirs()
        .into_iter()
        .find_map(|dir| std::fs::read(dir.join(file)).ok())
}

/// The mixed deck's face pairs (`pairs.py`): the minor Latin family and file, the minor
/// East Asian family and file, and the words `K1` to `K5` stand for.
/// A face pair: the minor Latin family and file, the minor East Asian family and file, and
/// the words `K1` to `K5` stand for.
type Pair = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    [&'static str; 5],
);

const PAIRS: [Pair; 7] = [
    (
        "Calibri",
        "Calibri.ttf",
        "Malgun Gothic",
        "malgun.ttf",
        ["계획", "구축", "초안", "검토", "출시"],
    ),
    (
        "Arial",
        "arial.ttf",
        "Meiryo",
        "meiryo.ttc",
        ["計画", "構築", "下書き", "確認", "出荷"],
    ),
    (
        "Candara",
        "Candara.ttf",
        "Yu Gothic",
        "YuGothR.ttc",
        ["計画", "構築", "下書き", "確認", "出荷"],
    ),
    (
        "Times New Roman",
        "times.ttf",
        "Microsoft YaHei",
        "msyh.ttc",
        ["计划", "构建", "草稿", "审核", "发布"],
    ),
    (
        "Bauhaus 93",
        "Bauhaus93.ttf",
        "MingLiU",
        "mingliu.ttc",
        ["計劃", "構建", "草稿", "審核", "發佈"],
    ),
    (
        "Gabriola",
        "Gabriola.ttf",
        "MingLiU",
        "mingliu.ttc",
        ["計劃", "構建", "草稿", "審核", "發佈"],
    ),
    (
        "Bauhaus 93",
        "Bauhaus93.ttf",
        "Batang",
        "batang.ttc",
        ["계획", "구축", "초안", "검토", "출시"],
    ),
];

const FRAME_W: i64 = 8_128_000;

/// The mixed deck's slides (`mixed.tsx`), `K1` to `K5` standing for East Asian words.
const MIXED: [Variant; 7] = [
    (
        "lat",
        "process",
        FRAME_W,
        2_743_200,
        &[
            ("Plan", &[]),
            ("Build", &["Draft", "Review"]),
            ("Ship", &[]),
        ],
    ),
    (
        "ea",
        "process",
        FRAME_W,
        2_743_200,
        &[("K1", &[]), ("K2", &["K3", "K4"]), ("K5", &[])],
    ),
    (
        "mixle",
        "process",
        FRAME_W,
        2_743_200,
        &[
            ("Plan K1", &[]),
            ("Build K2", &["Draft K3", "Review K4"]),
            ("Ship K5", &[]),
        ],
    ),
    (
        "mixel",
        "process",
        FRAME_W,
        2_743_200,
        &[
            ("K1 Plan", &[]),
            ("K2 Build", &["K3 Draft", "K4 Review"]),
            ("K5 Ship", &[]),
        ],
    ),
    (
        "alt",
        "process",
        FRAME_W,
        4_000_000,
        &[
            ("Plan", &[]),
            ("K2", &["Draft", "K3", "Review", "K4"]),
            ("Ship", &[]),
        ],
    ),
    (
        "alt2",
        "process",
        FRAME_W,
        4_000_000,
        &[
            ("K1", &[]),
            ("Build", &["K3", "Draft", "K4", "Review"]),
            ("K5", &[]),
        ],
    ),
    (
        "one",
        "process",
        FRAME_W,
        4_000_000,
        &[
            ("Plan", &[]),
            ("Build K2", &["Draft", "Review", "Test"]),
            ("Ship", &[]),
        ],
    ),
];

/// The fit deck's face pairs (`pairs.py`, FIT).
const FIT_PAIRS: [Pair; 4] = [
    (
        "Arial",
        "arial.ttf",
        "Meiryo",
        "meiryo.ttc",
        ["計画", "構築", "下書き", "確認", "出荷"],
    ),
    (
        "Calibri",
        "Calibri.ttf",
        "Meiryo",
        "meiryo.ttc",
        ["計画", "構築", "下書き", "確認", "出荷"],
    ),
    (
        "Arial",
        "arial.ttf",
        "Yu Gothic",
        "YuGothR.ttc",
        ["計画", "構築", "下書き", "確認", "出荷"],
    ),
    (
        "Arial",
        "arial.ttf",
        "Malgun Gothic",
        "malgun.ttf",
        ["계획", "구축", "초안", "검토", "출시"],
    ),
];

const SUBS: [&str; 8] = [
    "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight",
];

/// The fit deck's slides (`fit.tsx`), `K2` standing for an East Asian word.
const FIT: [Variant; 16] = [
    (
        "k4",
        "process",
        FRAME_W,
        5_400_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(4).0), ("Ship", &[])],
    ),
    (
        "k5",
        "process",
        FRAME_W,
        5_400_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(5).0), ("Ship", &[])],
    ),
    (
        "k6",
        "process",
        FRAME_W,
        5_400_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(6).0), ("Ship", &[])],
    ),
    (
        "k7",
        "process",
        FRAME_W,
        5_400_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(7).0), ("Ship", &[])],
    ),
    (
        "k8",
        "process",
        FRAME_W,
        5_400_000,
        &[("Plan", &[]), ("Build", &SUBS), ("Ship", &[])],
    ),
    (
        "k7a",
        "process",
        FRAME_W,
        4_700_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(7).0), ("Ship", &[])],
    ),
    (
        "k7b",
        "process",
        FRAME_W,
        6_100_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(7).0), ("Ship", &[])],
    ),
    (
        "one",
        "process",
        FRAME_W,
        4_000_000,
        &[
            ("Plan", &[]),
            ("Build K2", &["Draft", "Review", "Test"]),
            ("Ship", &[]),
        ],
    ),
    (
        "one37",
        "process",
        FRAME_W,
        3_700_000,
        &[
            ("Plan", &[]),
            ("Build K2", &["Draft", "Review", "Test"]),
            ("Ship", &[]),
        ],
    ),
    (
        "one43",
        "process",
        FRAME_W,
        4_300_000,
        &[
            ("Plan", &[]),
            ("Build K2", &["Draft", "Review", "Test"]),
            ("Ship", &[]),
        ],
    ),
    (
        "nosp",
        "process",
        FRAME_W,
        4_000_000,
        &[
            ("Plan", &[]),
            ("BuildK2", &["Draft", "Review", "Test"]),
            ("Ship", &[]),
        ],
    ),
    (
        "go",
        "process",
        FRAME_W,
        4_000_000,
        &[
            ("Plan", &[]),
            ("Go K2", &["Draft", "Review", "Test"]),
            ("Ship", &[]),
        ],
    ),
    (
        "w6",
        "process",
        6_000_000,
        5_400_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(7).0), ("Ship", &[])],
    ),
    (
        "w10",
        "process",
        10_000_000,
        6_400_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(7).0), ("Ship", &[])],
    ),
    (
        "n2",
        "process",
        FRAME_W,
        5_400_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(7).0)],
    ),
    (
        "n2w",
        "process",
        10_000_000,
        6_400_000,
        &[("Plan", &[]), ("Build", SUBS.split_at(7).0)],
    ),
];

const SWEEP_ONE: &[Item] = &[
    ("Plan", &[]),
    ("Build K2", &["Draft", "Review", "Test"]),
    ("Ship", &[]),
];
const SWEEP_KIDS1: &[Item] = &[("Plan", &[]), ("Build", &["Draft"]), ("Ship", &[])];

/// The sweep deck's slides (`sweep.tsx`): `one` in frames whose node text rectangles run from
/// 241 to 289 pt tall, and a parent of one sub-item in frames whose text rectangles run from 180
/// to 230 pt.
const SWEEP: [Variant; 46] = [
    ("one241", "process", FRAME_W, 3287522, SWEEP_ONE),
    ("one243", "process", FRAME_W, 3312922, SWEEP_ONE),
    ("one245", "process", FRAME_W, 3338322, SWEEP_ONE),
    ("one247", "process", FRAME_W, 3363722, SWEEP_ONE),
    ("one249", "process", FRAME_W, 3389122, SWEEP_ONE),
    ("one251", "process", FRAME_W, 3414522, SWEEP_ONE),
    ("one253", "process", FRAME_W, 3439922, SWEEP_ONE),
    ("one255", "process", FRAME_W, 3465322, SWEEP_ONE),
    ("one257", "process", FRAME_W, 3490722, SWEEP_ONE),
    ("one259", "process", FRAME_W, 3516122, SWEEP_ONE),
    ("one261", "process", FRAME_W, 3541522, SWEEP_ONE),
    ("one263", "process", FRAME_W, 3566922, SWEEP_ONE),
    ("one265", "process", FRAME_W, 3592322, SWEEP_ONE),
    ("one267", "process", FRAME_W, 3617722, SWEEP_ONE),
    ("one269", "process", FRAME_W, 3643122, SWEEP_ONE),
    ("one271", "process", FRAME_W, 3668522, SWEEP_ONE),
    ("one273", "process", FRAME_W, 3693922, SWEEP_ONE),
    ("one275", "process", FRAME_W, 3719322, SWEEP_ONE),
    ("one277", "process", FRAME_W, 3744722, SWEEP_ONE),
    ("one279", "process", FRAME_W, 3770122, SWEEP_ONE),
    ("one281", "process", FRAME_W, 3795522, SWEEP_ONE),
    ("one283", "process", FRAME_W, 3820922, SWEEP_ONE),
    ("one285", "process", FRAME_W, 3846322, SWEEP_ONE),
    ("one287", "process", FRAME_W, 3871722, SWEEP_ONE),
    ("one289", "process", FRAME_W, 3897122, SWEEP_ONE),
    ("kids1_1800", "process", FRAME_W, 2512822, SWEEP_KIDS1),
    ("kids1_1825", "process", FRAME_W, 2544572, SWEEP_KIDS1),
    ("kids1_1850", "process", FRAME_W, 2576322, SWEEP_KIDS1),
    ("kids1_1875", "process", FRAME_W, 2608072, SWEEP_KIDS1),
    ("kids1_1900", "process", FRAME_W, 2639822, SWEEP_KIDS1),
    ("kids1_1925", "process", FRAME_W, 2671572, SWEEP_KIDS1),
    ("kids1_1950", "process", FRAME_W, 2703322, SWEEP_KIDS1),
    ("kids1_1975", "process", FRAME_W, 2735072, SWEEP_KIDS1),
    ("kids1_2000", "process", FRAME_W, 2766822, SWEEP_KIDS1),
    ("kids1_2025", "process", FRAME_W, 2798572, SWEEP_KIDS1),
    ("kids1_2050", "process", FRAME_W, 2830322, SWEEP_KIDS1),
    ("kids1_2075", "process", FRAME_W, 2862072, SWEEP_KIDS1),
    ("kids1_2100", "process", FRAME_W, 2893822, SWEEP_KIDS1),
    ("kids1_2125", "process", FRAME_W, 2925572, SWEEP_KIDS1),
    ("kids1_2150", "process", FRAME_W, 2957322, SWEEP_KIDS1),
    ("kids1_2175", "process", FRAME_W, 2989072, SWEEP_KIDS1),
    ("kids1_2200", "process", FRAME_W, 3020822, SWEEP_KIDS1),
    ("kids1_2225", "process", FRAME_W, 3052572, SWEEP_KIDS1),
    ("kids1_2250", "process", FRAME_W, 3084322, SWEEP_KIDS1),
    ("kids1_2275", "process", FRAME_W, 3116072, SWEEP_KIDS1),
    ("kids1_2300", "process", FRAME_W, 3147822, SWEEP_KIDS1),
];

/// The sweep deck's face pairs (`pairs.py`, SWEEP). Calibri has no Han letters, so its pair is
/// replayed on the sub-item slides alone, which hold none.
const SWEEP_PAIRS: [(Pair, usize); 6] = [
    (
        (
            "Arial",
            "arial.ttf",
            "Meiryo",
            "meiryo.ttc",
            ["計画", "構築", "下書き", "確認", "出荷"],
        ),
        0,
    ),
    (
        (
            "Arial",
            "arial.ttf",
            "Yu Gothic",
            "YuGothR.ttc",
            ["計画", "構築", "下書き", "確認", "出荷"],
        ),
        0,
    ),
    (
        (
            "Yu Gothic",
            "YuGothR.ttc",
            "Yu Gothic",
            "YuGothR.ttc",
            ["計画", "構築", "下書き", "確認", "出荷"],
        ),
        0,
    ),
    (
        (
            "Meiryo",
            "meiryo.ttc",
            "Meiryo",
            "meiryo.ttc",
            ["計画", "構築", "下書き", "確認", "出荷"],
        ),
        0,
    ),
    (
        (
            "Microsoft YaHei",
            "msyh.ttc",
            "Microsoft YaHei",
            "msyh.ttc",
            ["计划", "构建", "草稿", "审核", "发布"],
        ),
        0,
    ),
    (
        (
            "Calibri",
            "Calibri.ttf",
            "Calibri",
            "Calibri.ttf",
            ["計画", "構築", "下書き", "確認", "出荷"],
        ),
        25,
    ),
];

/// Variants whose size PowerPoint fits apart from the one the layout fits (Latin face,
/// East Asian face or empty, variant, our top-level size and PowerPoint's, in hundredths of
/// a point). PowerPoint draws the lines of each at its size where the line rule draws them
/// (`smartart_lines_probe`), so the line does not part them, and the search does not: a
/// search from the largest size down, as the layout searches, keeps PowerPoint's size on
/// every other slide of the four decks, and no bisection over the whole points keeps it on
/// all the Arial and Meiryo slides.
/// - Arial and Meiryo's `one` and `nosp`, and `one` in the sweep's frames 279 to 289 pt tall:
///   PowerPoint keeps 37 to 39 pt where the lines at 41 to 44 pt fit with up to 20 pt free.
///   Text boxes of the same width break 「Build 構築」 after 「Build」 from 41 pt up in Meiryo,
///   Yu Gothic and Malgun Gothic alike (`wrapbox.py`), PowerPoint's own lines at 45 pt
///   (`one43`) stand where the rule puts them, and Arial with Yu Gothic or Malgun Gothic and
///   Calibri with Meiryo keep the sizes the layout fits on the same slides.
/// - Microsoft YaHei's `one267` at 32 pt overruns the room by 0.017 px and PowerPoint keeps
///   31, while lines that overrun it by 0.002 px stay (a slack of 1/64 px, `FIT_SLACK`).
/// - Candara's `parents`: PowerPoint keeps 44 pt where 「Release」 at 35 pt leaves 0.7 px of
///   its column, while Aptos keeps 48 pt with 「Review」 0.13 px under its column.
const KNOWN: [(&str, &str, &str, i64, i64); 10] = [
    ("Candara", "", "parents", 4500, 4400),
    ("Arial", "Meiryo", "one", 4400, 3900),
    ("Arial", "Meiryo", "nosp", 4400, 3900),
    ("Arial", "Meiryo", "one279", 4100, 3700),
    ("Arial", "Meiryo", "one281", 4100, 3700),
    ("Arial", "Meiryo", "one283", 4100, 3700),
    ("Arial", "Meiryo", "one285", 4200, 3700),
    ("Arial", "Meiryo", "one287", 4200, 3800),
    ("Arial", "Meiryo", "one289", 4200, 3800),
    ("Microsoft YaHei", "Microsoft YaHei", "one267", 3200, 3100),
];

/// `text` with `K1` to `K5` set to `words`, each at the end of a word.
fn worded(text: &str, words: Option<&[&str; 5]>) -> String {
    let Some(words) = words else {
        return text.to_owned();
    };
    text.split(' ')
        .map(|w| {
            let cut = w.len().saturating_sub(2);
            let (head, tail) = w.split_at(cut);
            match tail.strip_prefix('K').and_then(|k| k.parse::<usize>().ok()) {
                Some(k) if (1..=5).contains(&k) => format!("{head}{}", words[k - 1]),
                _ => w.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn items(list: &[Item], words: Option<&[&str; 5]>) -> Prop {
    Prop::List(
        list.iter()
            .map(|&(text, kids)| {
                if kids.is_empty() {
                    Prop::String(worded(text, words))
                } else {
                    object([
                        ("text", Prop::String(worded(text, words))),
                        (
                            "items",
                            Prop::List(
                                kids.iter()
                                    .map(|&k| Prop::String(worded(k, words)))
                                    .collect(),
                            ),
                        ),
                    ])
                }
            })
            .collect(),
    )
}

/// A node by its first paragraph's text, and the size of each of its paragraphs in
/// hundredths of a point.
type NodeSizes = Vec<(String, Vec<i64>)>;

/// The sizes of every node holding text, by its first paragraph's text.
fn sizes_of(drawing: &dsp::Drawing) -> NodeSizes {
    let tree = drawing.sp_tree.as_deref().expect("a shape tree");
    let mut nodes: NodeSizes = tree
        .choice
        .iter()
        .filter_map(|c| match c {
            dsp::GroupShapeChoiceChoice::Sp(sp) => sp.tx_body.as_deref(),
            _ => None,
        })
        .filter(|body| {
            body.p.iter().flat_map(|p| &p.choice).any(|c| {
                matches!(c, a::TextParagraphChoiceChoice::R(r)
                    if r.t.as_deref().is_some_and(|t| !t.is_empty()))
            })
        })
        .map(|body| {
            let first = body
                .p
                .first()
                .into_iter()
                .flat_map(|p| &p.choice)
                .filter_map(|c| match c {
                    a::TextParagraphChoiceChoice::R(r) => r.t.clone(),
                    _ => None,
                })
                .collect::<String>();
            let sizes = body
                .p
                .iter()
                .map(|p| {
                    p.choice
                        .iter()
                        .find_map(|c| match c {
                            a::TextParagraphChoiceChoice::R(r) => r.r_pr.as_deref()?.sz,
                            _ => None,
                        })
                        .map_or(0, |s| s.0)
                })
                .collect();
            (first, sizes)
        })
        .collect();
    nodes.sort();
    nodes
}

/// The sizes PowerPoint saved for `case`'s `variant`, as [`sizes_of`] reads ours.
fn read_sizes(nodes: &[Value], case: &Case, variant: &str) -> NodeSizes {
    let mut read: NodeSizes = nodes
        .iter()
        .filter(|n| {
            n["face"].as_str() == Some(case.latin)
                && n["ea"].as_str() == case.ea
                && n["variant"].as_str() == Some(variant)
        })
        .map(|n| {
            let paragraphs = n["body"]["paragraphs"].as_array();
            let first = paragraphs
                .and_then(|p| p.first())
                .and_then(|p| p["runs"].as_array())
                .into_iter()
                .flatten()
                .filter_map(|r| r["text"].as_str())
                .collect::<String>();
            let sizes = paragraphs
                .into_iter()
                .flatten()
                .map(|p| {
                    p["runs"][0]["sz"]
                        .as_f64()
                        .map_or(0, |sz| (sz * 100.0).round() as i64)
                })
                .collect();
            (first, sizes)
        })
        .collect();
    read.sort();
    read
}

/// One trial: the theme's minor fonts, the readings they were set in, the slides, the
/// words `K1` to `K5` stand for, and the font files the deck's `fonts/` folder holds.
struct Case {
    latin: &'static str,
    ea: Option<&'static str>,
    readings: &'static str,
    variants: &'static [Variant],
    words: Option<&'static [&'static str; 5]>,
    files: Vec<(&'static str, Vec<u8>)>,
}

/// The sizes the layout fits to `variant` in `case`'s faces.
fn laid_sizes(fonts: &Arc<AppFonts>, case: &Case, variant: &Variant) -> Result<NodeSizes, String> {
    let &(name, layout, width, height, list) = variant;
    let frame = object([
        ("x", n(571_500.0)),
        ("y", n(457_200.0)),
        ("width", n(width as f64)),
        ("height", n(height as f64)),
    ]);
    let smartart = Node::new("SmartArt")
        .keyed(name)
        .prop("frame", frame)
        .prop("layout", layout.into())
        .prop("items", items(list, case.words));
    let minor = object([
        ("latin", object([("typeface", case.latin.into())])),
        ("ea", object([("typeface", case.ea.unwrap_or("").into())])),
        ("cs", object([("typeface", "".into())])),
    ]);
    let root = Node::new("Presentation")
        .child(
            Node::new("Master")
                .prop("id", "m".into())
                .child(theme_with_minor(minor))
                .child(Node::new("Layout").prop("id", "l".into())),
        )
        .child(
            Node::new("Slide")
                .prop("layout", "l".into())
                .child(smartart),
        );
    let files: BTreeMap<String, Vec<u8>> = case
        .files
        .iter()
        .map(|(file, bytes)| (format!("fonts/{file}"), bytes.clone()))
        .collect();
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &root, &files)
        .map_err(|f| format!("{f:?}"))?;
    let laid = lay_out(built, &files, Some(fonts)).map_err(|e| e.to_string())?;
    let laid_model = DeckModel::of(&laid);
    let drawing = laid_model.deck.diagrams[0]
        .drawing
        .as_ref()
        .ok_or("an authored SmartArt gets a drawing")?;
    Ok(sizes_of(drawing))
}

/// The top-level size of a variant's sizes: the largest first paragraph's.
fn top(sizes: &NodeSizes) -> i64 {
    sizes
        .iter()
        .filter_map(|(_, s)| s.first().copied())
        .max()
        .unwrap_or(0)
}

/// Replays every variant of `case`.
fn replay(case: &Case) -> Result<(), Failed> {
    let path = root()
        .join("testing/powerpoint-probes/smartart-lines")
        .join(case.readings);
    let readings: Value = serde_json::from_str(
        &std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let nodes = readings["nodes"]
        .as_array()
        .ok_or("the readings hold no nodes")?;
    let fonts = common::app_fonts();
    let label = match case.ea {
        Some(ea) => format!("{} + {ea}", case.latin),
        None => case.latin.to_owned(),
    };
    let (mut held, mut misses) = (0, Vec::new());
    for variant in case.variants {
        let theirs = read_sizes(nodes, case, variant.0);
        if theirs.is_empty() {
            return Err(format!("{label} {}: no readings", variant.0).into());
        }
        let ours = laid_sizes(&fonts, case, variant)?;
        let known = KNOWN.iter().find(|&&(latin, ea, name, _, _)| {
            latin == case.latin && ea == case.ea.unwrap_or("") && name == variant.0
        });
        match known {
            Some(&(_, _, _, our_top, their_top)) => {
                if (top(&ours), top(&theirs)) != (our_top, their_top) {
                    misses.push(format!(
                        "{label} {}: ours {}, PowerPoint {}; KNOWN says {our_top} and {their_top}",
                        variant.0,
                        top(&ours),
                        top(&theirs)
                    ));
                }
            }
            None if ours == theirs => held += 1,
            None => misses.push(format!(
                "{label} {}: ours {ours:?}, PowerPoint {theirs:?}",
                variant.0
            )),
        }
    }
    println!("smartart fit {label}: {held} variants fitted as PowerPoint fitted them");
    if misses.is_empty() {
        Ok(())
    } else {
        Err(format!("{} variants differ:\n{}", misses.len(), misses.join("\n")).into())
    }
}

/// `files` read from where they are installed, or the first that is absent.
fn found(files: &[&'static str]) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    files
        .iter()
        .map(|&file| {
            find_face(file)
                .map(|bytes| (file, bytes))
                .ok_or_else(|| format!("{file} is not on this machine"))
        })
        .collect()
}

fn trial(
    name: String,
    case: impl FnOnce(Vec<(&'static str, Vec<u8>)>) -> Case + Send + 'static,
    files: &[&'static str],
    required: bool,
) -> Trial {
    let found = found(files);
    let absent = found.is_err();
    Trial::test(name, move || replay(&case(found?))).with_ignored_flag(absent && !required)
}

fn main() {
    let args = Arguments::from_args();
    let required = typecore_font::env::REQUIRE_FONTS.is_set();
    let key = |s: &str| s.to_lowercase().replace(' ', "_");
    let mut trials: Vec<Trial> = FACES
        .iter()
        .map(|&(face, file)| {
            trial(
                format!("smartart_fit_{}", key(face)),
                move |files| Case {
                    latin: face,
                    ea: None,
                    readings: "readings.json",
                    variants: &VARIANTS,
                    words: None,
                    files,
                },
                &[file],
                required,
            )
        })
        .collect();
    trials.extend(PAIRS.iter().map(|(latin, latin_file, ea, ea_file, words)| {
        trial(
            format!("smartart_fit_mixed_{}_{}", key(latin), key(ea)),
            move |files| Case {
                latin,
                ea: Some(ea),
                readings: "mixed-readings.json",
                variants: &MIXED,
                words: Some(words),
                files,
            },
            &[latin_file, ea_file],
            required,
        )
    }));
    trials.extend(
        FIT_PAIRS
            .iter()
            .map(|(latin, latin_file, ea, ea_file, words)| {
                trial(
                    format!("smartart_fit_frames_{}_{}", key(latin), key(ea)),
                    move |files| Case {
                        latin,
                        ea: Some(ea),
                        readings: "fit-readings.json",
                        variants: &FIT,
                        words: Some(words),
                        files,
                    },
                    &[latin_file, ea_file],
                    required,
                )
            }),
    );
    trials.extend(
        SWEEP_PAIRS
            .iter()
            .map(|((latin, latin_file, ea, ea_file, words), skip)| {
                trial(
                    format!("smartart_fit_sweep_{}_{}", key(latin), key(ea)),
                    move |files| Case {
                        latin,
                        ea: Some(ea),
                        readings: "sweep-readings.json",
                        variants: SWEEP.split_at(*skip).1,
                        words: Some(words),
                        files,
                    },
                    &[latin_file, ea_file],
                    required,
                )
            }),
    );
    libtest_mimic::run(&args, trials).exit();
}
