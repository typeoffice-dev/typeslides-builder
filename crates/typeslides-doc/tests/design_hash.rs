//! `design_hash` over the quarterly deck's master and copies of it written otherwise or drawing
//! otherwise.

use std::path::Path;

use typecore_doc::Files;
use typecore_registry::part::PartHash;
use typeslides_doc::{DeckModel, ENTRY, build, design_hash, read_folder};

const MASTER: &str = "masters/corporate.tsx";
const THEME: &str = "<Theme {...corporateTheme} />";
const TITLE: &str = r#"<Shape key="title" placeholder={{ type: "title" }}
             frame={{ x: "1.27cm", y: "0.76cm", width: "31.33cm", height: "3.18cm" }} />"#;

/// A file, a text it holds and the text put in its place.
type Change<'a> = (&'a str, &'a str, &'a str);

/// The quarterly deck with each `(file, from, to)` of `edits` replacing one place, its master
/// drawing a logo.
fn quarterly(edits: &[Change<'_>]) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let logo = format!(
        "{THEME}\n      <Shape key=\"logo\" geometry=\"rect\" fill={{{{ picture: \"img/logo.png\" }}}} frame={{{{ x: \"0cm\", y: \"0cm\", width: \"1cm\", height: \"1cm\" }}}} />"
    );
    for (file, from, to) in [(MASTER, THEME, logo.as_str())].iter().chain(edits) {
        let text = String::from_utf8(files[*file].clone()).expect("UTF-8");
        assert_eq!(text.matches(from).count(), 1, "{from} in {file}");
        files.insert((*file).to_string(), text.replace(from, to).into_bytes());
    }
    files
}

/// The hash of the design of the first master of the deck `files` hold.
fn hash(files: &Files) -> PartHash {
    let built = build(files, ENTRY, None).expect("the deck builds");
    let deck = &DeckModel::of(&built).deck;
    design_hash(deck, &deck.masters[0])
}

#[test]
fn a_design_written_otherwise_is_the_same_design() {
    let design = hash(&quarterly(&[]));
    let otherwise = r#"{/* The slide's title. */}
      <Shape
        frame={{ height: '3.18cm', width: WIDTH, y: '0.76cm', x: '1.27cm' }}
        placeholder={{ type: 'title' }}
        key='title'
      />"#;
    let written: [(&str, Vec<Change<'_>>); 5] = [
        (
            "attributes in another order, other whitespace and quotes, a comment and a constant",
            vec![
                (MASTER, TITLE, otherwise),
                (
                    MASTER,
                    "export function CorporateMaster",
                    "const WIDTH = \"31.33cm\";\n\nexport function CorporateMaster",
                ),
            ],
        ),
        (
            "another key",
            vec![(MASTER, "id=\"corporate\"", "id=\"house\"")],
        ),
        (
            "another theme name",
            vec![(
                MASTER,
                "{...corporateTheme}",
                "{...corporateTheme} name=\"1_Corporate\"",
            )],
        ),
        (
            "a further layout",
            vec![(
                MASTER,
                "    </Master>",
                "      <Layout id=\"blank\" name=\"빈 화면\" type=\"blank\" />\n    </Master>",
            )],
        ),
        (
            "a picture at another path",
            vec![(MASTER, "img/logo.png", "img/mark.png")],
        ),
    ];
    for (how, edits) in written {
        let mut files = quarterly(&edits);
        files.insert("img/mark.png".into(), files["img/logo.png"].clone());
        assert_eq!(hash(&files), design, "{how}");
    }
}

/// A master written beside another of its design takes another id, layout ids of its own and a
/// numbered theme name.
#[test]
fn a_copy_of_a_design_under_free_names_is_the_same_design() {
    let mut copy = quarterly(&[
        (MASTER, "id=\"corporate\"", "id=\"corporate-2\""),
        (
            MASTER,
            "{...corporateTheme}",
            "{...corporateTheme} name=\"1_Corporate\"",
        ),
    ]);
    for (path, bytes) in copy.iter_mut().filter(|(path, _)| path.ends_with(".tsx")) {
        let text = String::from_utf8(bytes.clone()).expect("UTF-8");
        assert!(
            path != MASTER || text.contains("\"title-content\""),
            "the master names its layout"
        );
        *bytes = text
            .replace("\"title-content\"", "\"title-content-2\"")
            .into_bytes();
    }
    assert_eq!(hash(&copy), hash(&quarterly(&[])));
}

#[test]
fn a_design_drawn_otherwise_is_another() {
    let files = quarterly(&[]);
    let design = hash(&files);
    let drawn = [
        (
            "a frame",
            quarterly(&[(MASTER, "y: \"4.45cm\"", "y: \"4.5cm\"")]),
        ),
        (
            "a theme colour",
            quarterly(&[("theme.ts", "ED7D31", "00AA00")]),
        ),
        ("a picture's bytes at the same path", {
            let mut files = files.clone();
            let logo = [files["img/logo.png"].as_slice(), b"other"].concat();
            files.insert("img/logo.png".into(), logo);
            files
        }),
    ];
    for (what, files) in drawn {
        assert_ne!(hash(&files), design, "{what}");
    }
}
