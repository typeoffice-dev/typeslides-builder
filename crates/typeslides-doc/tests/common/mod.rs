//! Node helpers the deck tests share: a theme, placeholders, frames and values.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_font::{AppFonts, DirectorySource};
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{DeckModel, Memo, SlidesMemo, SlidesWork, lay_out};
use typeslides_model::resolve;
use typeslides_pptx::{SlideId, disassemble, read};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

#[path = "../../../typeslides-model/tests/typecore/mod.rs"]
pub mod typecore;

pub mod named_slides;
pub mod plan_deck;

pub fn n(v: f64) -> Prop {
    Prop::Number(v)
}

pub fn list(items: Vec<Prop>) -> Prop {
    Prop::List(items)
}

pub fn srgb(hex: &str) -> Prop {
    object([("srgbClr", object([("val", hex.into())]))])
}

pub fn font(latin: &str) -> Prop {
    object([
        ("latin", object([("typeface", latin.into())])),
        ("ea", object([("typeface", "".into())])),
        ("cs", object([("typeface", "".into())])),
    ])
}

/// The nine levels of plain text a deck PowerPoint makes states, as the value of a text style
/// prop: 18 pt in the theme's minor font, a Latin word kept whole.
pub fn plain_levels() -> Prop {
    let levels = resolve::plain_levels(1800, false);
    let xml = format!("<a:lstStyle>{levels}</a:lstStyle>");
    let (style, unread) = Registry::shared()
        .node_from_xml("a:CT_TextListStyle", &xml, &BTreeMap::new())
        .expect("a text style");
    assert!(unread.is_empty(), "{unread:?}");
    Prop::Object(style.props)
}

pub fn theme() -> Node {
    theme_with_minor(font("Calibri"))
}

/// [`theme`] with `minor` as its minor font scheme.
pub fn theme_with_minor(minor: Prop) -> Node {
    let colors = object([
        ("name", "Office".into()),
        ("dk1", srgb("000000")),
        ("lt1", srgb("FFFFFF")),
        ("dk2", srgb("44546A")),
        ("lt2", srgb("E7E6E6")),
        ("accent1", srgb("4472C4")),
        ("accent2", srgb("ED7D31")),
        ("accent3", srgb("A5A5A5")),
        ("accent4", srgb("FFC000")),
        ("accent5", srgb("5B9BD5")),
        ("accent6", srgb("70AD47")),
        ("hlink", srgb("0563C1")),
        ("folHlink", srgb("954F72")),
    ]);
    let fill = || object([("schemeClr", object([("val", "phClr".into())]))]);
    let formats = object([
        ("name", "Office".into()),
        (
            "fillStyleLst",
            object([("solidFill", list(vec![fill(), fill(), fill()]))]),
        ),
        (
            "lnStyleLst",
            object([(
                "ln",
                list(
                    (0..3)
                        .map(|i| {
                            object([("w", n(6350.0 * f64::from(i + 1))), ("solidFill", fill())])
                        })
                        .collect(),
                ),
            )]),
        ),
        (
            "effectStyleLst",
            object([(
                "effectStyle",
                list(
                    (0..3)
                        .map(|_| object([("effectLst", Prop::Bool(true))]))
                        .collect(),
                ),
            )]),
        ),
        (
            "bgFillStyleLst",
            object([("solidFill", list(vec![fill(), fill(), fill()]))]),
        ),
    ]);
    Node::new("Theme").prop("name", "Office".into()).prop(
        "themeElements",
        object([
            ("clrScheme", colors),
            (
                "fontScheme",
                object([
                    ("name", "Office".into()),
                    ("majorFont", font("Calibri Light")),
                    ("minorFont", minor),
                ]),
            ),
            ("fmtScheme", formats),
        ]),
    )
}

pub fn placeholder(kind: &str, idx: Option<f64>) -> Prop {
    let mut ph = vec![("type", Prop::String(kind.into()))];
    if let Some(i) = idx {
        ph.push(("idx", n(i)));
    }
    object([(
        "nvPr",
        object([(
            "ph",
            Prop::Object(ph.into_iter().map(|(k, v)| (k.to_string(), v)).collect()),
        )]),
    )])
}

pub fn frame(x: &str, y: &str, w: &str, h: &str) -> Prop {
    object([(
        "xfrm",
        object([
            ("off", object([("x", x.into()), ("y", y.into())])),
            ("ext", object([("cx", w.into()), ("cy", h.into())])),
        ]),
    )])
}

/// The app font set: `$TYPECORE_FONTS`, or `target/fonts` where
/// TypeCORE's `scripts/fetch-fonts.py` puts it. A set that reads no face stops the test here with the
/// reason.
pub fn app_fonts() -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS.get().map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    );
    let fonts = AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads");
    assert!(
        fonts.reads_a_face(),
        "the app font set reads no face; run TypeCORE's scripts/fetch-fonts.py: {}",
        fonts.failures().first().cloned().unwrap_or_default()
    );
    Arc::new(fonts)
}

pub use typecore::fixture_face;

/// The fixture face, family `Typecore Test`.
pub fn test_face() -> Vec<u8> {
    fixture_face("TypecoreTest-Regular.ttf")
}

/// `payload` in an Embedded OpenType container, as PowerPoint writes a font part.
pub fn eot(payload: &[u8]) -> Vec<u8> {
    let header = 36_usize;
    let mut out = Vec::new();
    out.extend_from_slice(&((header + payload.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x0002_0002_u32.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(&[0_u8; 18]);
    out.extend_from_slice(&0x504C_u16.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// A presentation holding one text box whose run names `typeface`, listing
/// `embedded_part` as that typeface's embedded font, with `embedTrueTypeFonts`, when it is
/// given.
pub fn font_deck(typeface: &str, embedded_part: Option<&str>) -> Node {
    font_deck_of("Words set in the deck's own face", typeface, embedded_part)
}

/// [`font_deck`] with the run's words given.
pub fn font_deck_of(words: &str, typeface: &str, embedded_part: Option<&str>) -> Node {
    let run = object([
        (
            "rPr",
            object([("latin", object([("typeface", typeface.into())]))]),
        ),
        ("t", words.into()),
    ]);
    let shape = Node::new("Shape")
        .keyed("t")
        .prop("flexShrink", Prop::Number(0.0))
        .prop(
            "txBody",
            object([
                ("bodyPr", object([])),
                (
                    "p",
                    Prop::List(vec![object([("r", Prop::List(vec![run]))])]),
                ),
            ]),
        );
    let mut root = Node::new("Presentation")
        .child(
            Node::new("Master")
                .prop("id", "m".into())
                .child(theme())
                .child(Node::new("Layout").prop("id", "l".into())),
        )
        .child(
            Node::new("Slide")
                .prop("layout", "l".into())
                .prop("alignItems", "start".into())
                .child(shape),
        );
    if let Some(part) = embedded_part {
        root.props
            .insert("embedTrueTypeFonts".into(), Prop::Bool(true));
        root.props.insert(
            "embeddedFontLst".into(),
            object([(
                "embeddedFont",
                Prop::List(vec![object([
                    ("font", object([("typeface", typeface.into())])),
                    ("regular", object([("rId", part.into())])),
                ])]),
            )]),
        );
    }
    root
}

/// `root` built from `files` and laid out in the app font set.
pub fn lay_out_in_app_fonts(root: &Node, files: &Files) -> Built {
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), root, files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    lay_out(built, files, Some(&app_fonts())).unwrap_or_else(|e| panic!("{e}"))
}

/// The width of the first element of the first part: the text box of [`font_deck`].
pub fn first_width(built: &Built) -> i64 {
    let deck_model = DeckModel::of(built);
    deck_model.layout.parts[0].elements[0].frame.cx
}

/// `files` as a deck's files.
pub fn files<const N: usize>(entries: [(&str, Vec<u8>); N]) -> Files {
    entries
        .into_iter()
        .map(|(path, bytes)| (path.to_owned(), bytes))
        .collect()
}

/// `files` with the newest library versions pinned in its deck config, which is made when
/// the deck has none and otherwise keeps its members.
pub fn pin(files: &mut Files) {
    let text = files
        .get(".typeslides/config.json")
        .and_then(|b| String::from_utf8(b.clone()).ok())
        .unwrap_or_else(|| "{}".into());
    let mut config: serde_json::Value = serde_json::from_str(&text).expect("a JSON config");
    config["library"] = serde_json::from_str(&Registry::shared().newest_pins().to_json())
        .expect("the pins are JSON");
    files.insert(
        ".typeslides/config.json".into(),
        serde_json::to_string_pretty(&config)
            .expect("JSON")
            .into_bytes(),
    );
}

/// The identifier of the slide a deck read from `package` holds at `at`.
pub fn slide_at(package: &[u8], at: usize) -> SlideId {
    let back = disassemble(&read(package).expect("reads")).expect("a deck");
    SlideId(back.slide_ids[&back.deck.slides[at].key])
}

/// `package` with every slide part `edit` gives new text for replaced.
pub fn rewrite_slides(package: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
    let slide = |name: &str| name.starts_with("ppt/slides/slide") && name.ends_with(".xml");
    rewrite_parts(package, slide, edit)
}

/// `package` with every part `of` accepts given the new text `edit` makes of it.
pub fn rewrite_parts(
    package: &[u8],
    of: impl Fn(&str) -> bool,
    edit: impl Fn(&str) -> String,
) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).expect("a zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("an entry");
        let name = entry.name().expect("a UTF-8 name").into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("reads");
        if of(&name) {
            bytes = edit(std::str::from_utf8(&bytes).expect("UTF-8")).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("starts");
        out.write_all(&bytes).expect("writes");
    }
    out.finish().expect("finishes").into_inner()
}

/// The work `memo` did so far, and the presentation's own step of it ([`slides_work`]).
pub fn counts(memo: &Memo) -> (Work, SlidesWork) {
    (memo.work(), slides_work(memo))
}

/// The work the presentation's own step of `memo` did so far, read through
/// [`Memo::part_memo`].
pub fn slides_work(memo: &Memo) -> SlidesWork {
    memo.part_memo::<SlidesMemo>()
        .expect("the memo keeps the presentation's step")
        .work()
}
