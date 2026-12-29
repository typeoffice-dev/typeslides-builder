//! Clips PowerPoint 16.114 wrote to the clipboard (`testing/powerpoint-probes/clipboard/clips`)
//! read into TSX: for every clip, the elements or slides it holds as the clip's package reads
//! them, printed as TSX and built again, are the same once shape numbers are renumbered.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use typecore_doc::Files;
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_model::schema::a;
use typeslides_doc::{DeckModel, ENTRY, ImportOptions, ImportedClip, build, import_clip};
use typeslides_model::deck::Deck;
use typeslides_model::names::unname_deck_defaults;
use typeslides_model::schema::p;
use typeslides_pptx::clipboard::{ClipKind, read_clip};

fn clips(kind: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/clipboard/clips")
        .join(kind);
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "zip"))
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no clip under {kind}");
    out
}

fn clip(kind: &str, name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/powerpoint-probes/clipboard/clips")
            .join(kind)
            .join(format!("{name}.zip")),
    )
    .expect("the clip reads")
}

fn literal() -> ImportOptions {
    ImportOptions {
        form: typeslides_doc::ImportForm::Literal,
        ..ImportOptions::default()
    }
}

/// The deck a package reads as.
fn package_deck(package: &[u8]) -> Deck {
    let read = typeslides_pptx::read(package).expect("the package reads");
    let mut deck = typeslides_pptx::disassemble(&read)
        .expect("the package has a deck")
        .deck;
    // An element's default name is no name of the source: the import leaves it to the writer.
    unname_deck_defaults(&mut deck);
    deck
}

/// The first slide of `deck` as a text that two decks writing the same slide share: its
/// elements with shape numbers renumbered, and each relationship id it uses written as what
/// the relationship points at: a file's path and bytes, a chart's or diagram's parts (their
/// own relationship ids written the same way), an address.
fn first_slide(deck: &Deck) -> String {
    let slide = &deck.slides[0];
    let tree = xml(&renumbered(&tree(&slide.slide)));
    resolved(deck, tree, &slide.rels)
}

/// `xml` with each of `rels`'s ids written as what it points at.
fn resolved(deck: &Deck, mut xml: String, rels: &[Relationship]) -> String {
    let assets = deck.assets.to_map();
    for r in rels {
        let target = match &r.target {
            RelTarget::Asset(path) => {
                let bytes = assets
                    .get(path)
                    .unwrap_or_else(|| panic!("{path} is not among the deck's files"));
                format!("{:?} {path} {:?}", r.kind, bytes)
            }
            RelTarget::Chart(i) => {
                let chart = &deck.charts[*i];
                let part = typecore_ooxml::write_fragment(&chart.chart, "c:chartSpace");
                format!(
                    "chart {} {:?}",
                    resolved(deck, part, &chart.rels),
                    chart.workbook
                )
            }
            RelTarget::Diagram(i) => {
                let d = &deck.diagrams[*i];
                let mut parts = typecore_ooxml::write_fragment(&d.data, "dgm:dataModel");
                if let Some(layout) = &d.layout {
                    parts.push_str(&typecore_ooxml::write_fragment(layout, "dgm:layoutDef"));
                }
                if let Some(style) = &d.style {
                    parts.push_str(&typecore_ooxml::write_fragment(style, "dgm:styleDef"));
                }
                if let Some(colors) = &d.colors {
                    parts.push_str(&typecore_ooxml::write_fragment(colors, "dgm:colorsDef"));
                }
                if let Some(drawing) = &d.drawing {
                    parts.push_str(&typecore_ooxml::write_fragment(drawing, "dsp:drawing"));
                }
                format!("{:?} diagram {parts}", r.kind)
            }
            other => format!("{:?} {other:?}", r.kind),
        };
        xml = xml.replace(
            &format!("=\"{}\"", r.id),
            &format!("=\"{}\"", target.replace('"', "'")),
        );
    }
    xml
}

fn tree(slide: &p::Slide) -> Vec<p::GroupShapeChoiceChoice> {
    slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .map(|t| t.choice.clone())
        .unwrap_or_default()
}

/// The deck folder the clip imported as, its one slide's module written from the clip's
/// elements and imports as an editor inserts them into an empty slide.
fn host(clip: &ImportedClip) -> Files {
    let mut files = clip.imported.files.clone();
    let (path, source) = files
        .iter()
        .find(|(p, _)| p.starts_with("slides/"))
        .map(|(p, s)| (p.clone(), String::from_utf8(s.clone()).expect("UTF-8")))
        .expect("the clip's deck has a slide module");
    let open = source.find("<Slide ").expect("the module holds a slide");
    let close = source[open..].find('>').expect("the slide opens") + open;
    let marker = if source.starts_with("// typecore: imported") {
        "// typecore: imported\n"
    } else {
        ""
    };
    let elements: Vec<String> = clip
        .elements
        .iter()
        .map(|e| {
            e.lines()
                .map(|l| format!("    {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect();
    let module = format!(
        "{marker}{}import {{ Slide }} from \"@typeslides/components\";\n\nexport default (\n  {}\n{}\n  </Slide>\n);\n",
        clip.imports,
        &source[open..=close],
        elements.join("\n"),
    );
    files.insert(path, module.into_bytes());
    files
}

/// `elements` with every shape number renumbered in document order from 2, every connector's
/// glue renumbered with it, and an element without a name given the empty name it writes.
fn renumbered(elements: &[p::GroupShapeChoiceChoice]) -> Vec<p::GroupShapeChoiceChoice> {
    let mut map = BTreeMap::new();
    let mut next = 2;
    let mut out = elements.to_vec();
    walk(&mut out, &mut |nv: &mut a::NonVisualDrawingProps| {
        // An element without a name writes an empty one.
        nv.name.get_or_insert_with(String::new);
        if let Some(id) = nv.id {
            map.entry(id).or_insert(next);
            nv.id = Some(next);
            next += 1;
        }
    });
    glue(&mut out, &map);
    out
}

fn walk(
    elements: &mut [p::GroupShapeChoiceChoice],
    f: &mut dyn FnMut(&mut a::NonVisualDrawingProps),
) {
    for e in elements {
        let nv = match e {
            p::GroupShapeChoiceChoice::Sp(s) => s
                .nv_sp_pr
                .as_deref_mut()
                .and_then(|n| n.c_nv_pr.as_deref_mut()),
            p::GroupShapeChoiceChoice::Pic(s) => s
                .nv_pic_pr
                .as_deref_mut()
                .and_then(|n| n.c_nv_pr.as_deref_mut()),
            p::GroupShapeChoiceChoice::CxnSp(s) => s
                .nv_cxn_sp_pr
                .as_deref_mut()
                .and_then(|n| n.c_nv_pr.as_deref_mut()),
            p::GroupShapeChoiceChoice::GraphicFrame(s) => s
                .nv_graphic_frame_pr
                .as_deref_mut()
                .and_then(|n| n.c_nv_pr.as_deref_mut()),
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                if let Some(nv) = g
                    .nv_grp_sp_pr
                    .as_deref_mut()
                    .and_then(|n| n.c_nv_pr.as_deref_mut())
                {
                    f(nv);
                }
                walk(&mut g.choice, f);
                continue;
            }
            _ => None,
        };
        if let Some(nv) = nv {
            f(nv);
        }
    }
}

fn glue(elements: &mut [p::GroupShapeChoiceChoice], map: &BTreeMap<i64, i64>) {
    for e in elements {
        match e {
            p::GroupShapeChoiceChoice::CxnSp(c) => {
                if let Some(props) = c
                    .nv_cxn_sp_pr
                    .as_deref_mut()
                    .and_then(|n| n.c_nv_cxn_sp_pr.as_deref_mut())
                {
                    for end in [&mut props.st_cxn, &mut props.end_cxn]
                        .into_iter()
                        .flatten()
                    {
                        end.id = end.id.map(|id| map.get(&id).copied().unwrap_or(id));
                    }
                }
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => glue(&mut g.choice, map),
            _ => {}
        }
    }
}

/// Fails with the first place `got` and `want` part, and the text around it.
fn assert_same(got: &str, want: &str, name: &str) {
    if got == want {
        return;
    }
    let at = got
        .char_indices()
        .zip(want.chars())
        .find(|((_, a), b)| a != b)
        .map_or(got.len().min(want.len()), |((i, _), _)| i);
    let from = got[..at]
        .char_indices()
        .rev()
        .nth(200)
        .map_or(0, |(i, _)| i);
    let around = |s: &str| s[from.min(s.len())..].chars().take(400).collect::<String>();
    panic!(
        "{name}: differs at {at}\n got: {}\nwant: {}",
        around(got),
        around(want)
    );
}

fn xml(elements: &[p::GroupShapeChoiceChoice]) -> String {
    let tree = p::GroupShape {
        choice: elements.to_vec(),
        ..p::GroupShape::default()
    };
    typecore_ooxml::write_fragment(&tree, "p:spTree")
}

/// A drawing or table clip: its elements as the package reads them, printed as TSX into a
/// slide and built, are the elements again.
fn elements_round_trip(kind: &str, options: &ImportOptions) {
    for path in clips(kind) {
        let bytes = std::fs::read(&path).expect("the clip reads");
        let name = path.display().to_string();
        let package = read_clip(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let deck = package_deck(&package.package);
        let count = tree(&deck.slides[0].slide).len();
        assert!(count > 0, "{name}: no element");
        let imported = import_clip(&bytes, options).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(imported.elements.len(), count, "{name}");
        let built = build(&host(&imported), ENTRY, None).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_same(
            &first_slide(&DeckModel::of(&built).deck),
            &first_slide(&deck),
            &name,
        );
    }
}

#[test]
fn every_drawing_clip_comes_back_from_its_tsx() {
    elements_round_trip("drawing", &literal());
    elements_round_trip("drawing", &ImportOptions::default());
}

#[test]
fn a_table_clip_comes_back_from_its_tsx() {
    elements_round_trip("table", &literal());
    elements_round_trip("table", &ImportOptions::default());
}

#[test]
fn every_slides_clip_comes_back_from_its_tsx() {
    for path in clips("slides") {
        let bytes = std::fs::read(&path).expect("the clip reads");
        let name = path.display().to_string();
        let imported = import_clip(&bytes, &literal()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(imported.kind, ClipKind::Slides, "{name}");
        let package = read_clip(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let built =
            build(&imported.imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_same(
            &first_slide(&DeckModel::of(&built).deck),
            &first_slide(&package_deck(&package.package)),
            &name,
        );
    }
}

#[test]
fn glued_shapes_name_each_other_by_key() {
    let read = import_clip(&clip("drawing", "group-linked"), &literal()).expect("the clip imports");
    let [group] = read.elements.as_slice() else {
        panic!("one group: {:?}", read.elements);
    };
    assert!(group.contains("stCxn: { id: \"시작\", idx: 3 }"), "{group}");
    assert!(group.contains("endCxn: { id: \"끝\", idx: 1 }"), "{group}");
    assert!(read.findings.is_empty(), "{:?}", read.findings);
}

/// The names PowerPoint gave the elements it copied stay behind: the elements are named by their
/// numbers where they are pasted.
#[test]
fn names_nobody_wrote_stay_behind() {
    for name in ["group-linked", "autoshape", "picture", "chart"] {
        let imported = import_clip(&clip("drawing", name), &ImportOptions::default())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        for element in &imported.elements {
            assert!(!element.contains("name="), "{name}: {element}");
        }
    }
}

#[test]
fn a_clip_brings_the_files_its_elements_name() {
    let picture = import_clip(&clip("drawing", "picture"), &literal()).expect("the clip imports");
    assert_eq!(
        picture.files.keys().collect::<Vec<_>>(),
        ["media/image1.png"]
    );
    assert!(
        picture.elements[0].contains("rEmbed: \"media/image1.png\""),
        "{}",
        picture.elements[0]
    );
    assert!(picture.imports.contains("Picture"), "{}", picture.imports);
    let chart = import_clip(&clip("drawing", "chart"), &literal()).expect("the clip imports");
    assert!(
        chart.files.keys().any(|p| p.ends_with(".xlsx")),
        "{:?}",
        chart.files.keys()
    );
}

#[test]
fn a_slides_clip_imports_as_a_deck_folder() {
    let slides = import_clip(&clip("slides", "links"), &literal()).expect("the clip imports");
    assert_eq!(slides.kind, ClipKind::Slides);
    assert!(slides.elements.is_empty());
    let files: Vec<&String> = slides.imported.files.keys().collect();
    assert!(files.iter().any(|p| p.starts_with("slides/")), "{files:?}");
    assert!(
        files.iter().all(|p| !p.starts_with("clipboard/")),
        "{files:?}"
    );
}

#[test]
fn a_clip_imports_the_same_twice() {
    for (kind, name) in [
        ("drawing", "chart"),
        ("table", "table"),
        ("slides", "media"),
    ] {
        let bytes = clip(kind, name);
        assert_eq!(
            import_clip(&bytes, &ImportOptions::default()).expect("the clip imports"),
            import_clip(&bytes, &ImportOptions::default()).expect("the clip imports"),
            "{name}"
        );
    }
}

#[test]
fn the_web_slides_data_imports_as_the_package_it_carries() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/clipboard/clips/web");
    let json = std::fs::read(dir.join("links.json")).expect("the web clip reads");
    assert_eq!(
        import_clip(&json, &literal()).expect("the web clip imports"),
        import_clip(&clip("slides", "links"), &literal()).expect("the clip imports")
    );
    let compressed = String::from_utf8(json)
        .expect("UTF-8")
        .replace("\"isDataCompressed\":false", "\"isDataCompressed\":true");
    assert!(import_clip(compressed.as_bytes(), &literal()).is_err());
}

#[test]
fn a_slide_jump_names_a_slide_that_stands_for_its_number() {
    let read = import_clip(&clip("drawing", "hyperlinks"), &literal()).expect("the clip imports");
    let (key, number) = read.jumps.first_key_value().expect("a slide jumped to");
    assert_eq!((read.jumps.len(), *number), (1, 1));
    let code = read.elements.concat();
    assert!(code.contains(&format!("\"slide:{key}\"")), "{code}");
    let built = build(&read.imported.files, ENTRY, None).expect("the clip's deck builds");
    let deck = &DeckModel::of(&built).deck;
    assert_eq!(deck.slides[1].key, *key);
    assert!(tree(&deck.slides[1].slide).is_empty());
}
