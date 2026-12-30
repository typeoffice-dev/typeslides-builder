//! The index a slide's placeholder is built with (`docs/design/component-model.md`, 「슬라이드
//! 레이아웃」). PowerPoint pairs it with the layout's by that alone, and a template numbers its
//! placeholders its own way, so an authored slide is built with the index of the placeholder it is
//! for, and a module marked imported keeps the one its file has.

use std::path::Path;

use typecore_doc::{Changed, Files};
use typeslides_doc::{
    Code, DeckModel, ENTRY, ImportForm, ImportOptions, Memo, build, export_pptx,
    import_pptx_with_options, read_folder,
};
use typeslides_model::placeholders::slide_placeholders;
use typeslides_model::schema::p::PlaceholderType as T;

use crate::common::plan_deck::changed;

const MASTER: &str = "masters/corporate.tsx";
const ONE: &str = "slides/one.tsx";
const PARTS: &str = "slides/parts.tsx";
const IMPORTED: &str = "// typecore: imported\n";

/// A layout numbered as a template numbers one: its body is not at 1, where a picture is, and the
/// date, the footer and the number are not where the components put them.
const LAYOUT: &str = r#"      <Layout id="template" name="Template" type="obj">
        <Shape key="title" placeholder={{ type: "ctrTitle" }} />
        <Shape key="picture" placeholder={{ type: "pic", idx: 1 }}
               frame={{ x: "1cm", y: "5cm", width: "8cm", height: "8cm" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 13 }}
               frame={{ x: "10cm", y: "5cm", width: "8cm", height: "8cm" }} />
        <Shape key="content" placeholder={{ idx: 14 }}
               frame={{ x: "20cm", y: "5cm", width: "8cm", height: "8cm" }} />
        <Shape key="date" placeholder={{ type: "dt", idx: 20 }} />
        <Shape key="footer" placeholder={{ type: "ftr", idx: 21 }} />
        <Shape key="number" placeholder={{ type: "sldNum", idx: 22 }} />
      </Layout>
    </Master>"#;

/// The quarterly deck's master with the layout above, and one slide of `body` on it in a module that
/// starts with `marker`; the slide can call what the module `parts` exports.
fn deck(marker: &str, body: &str, parts: &str) -> Files {
    let quarterly = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
    let mut files = read_folder(&quarterly).expect("the quarterly deck reads");
    let master = String::from_utf8(files[MASTER].clone()).expect("UTF-8");
    assert_eq!(master.matches("    </Master>").count(), 1);
    let entry = "import { Presentation } from \"@typeslides/components\";\nimport { CorporateMaster } from \"./masters/corporate\";\nimport one from \"./slides/one\";\n\nexport default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <CorporateMaster />\n    {one}\n  </Presentation>\n);\n";
    let slide = format!(
        "{marker}import * as SG from \"@typeslides/components\";\nimport * as Parts from \"./parts\";\n\nexport default (\n  <SG.Slide layout=\"template\" key=\"one\">\n{body}\n  </SG.Slide>\n);\n"
    );
    for (path, text) in [
        (MASTER, master.replace("    </Master>", LAYOUT)),
        (ENTRY, entry.to_string()),
        (ONE, slide),
        (PARTS, parts.to_string()),
    ] {
        files.insert(path.into(), text.into_bytes());
    }
    files
}

const NO_PARTS: &str = "export const none = null;\n";

/// The type and the index of each placeholder the first slide of `files` is built with.
fn pairs(files: &Files) -> Vec<(T, i64)> {
    let built = build(files, ENTRY, None).expect("the deck builds");
    slide_placeholders(&DeckModel::of(&built).deck.slides[0].slide)
}

/// The placeholders the build finds no pair for, by the line each is written on.
fn unpaired(files: &Files) -> Vec<u32> {
    let built = build(files, ENTRY, None).expect("the deck builds");
    let found = built.diagnostics.iter();
    let found = found.filter(|d| d.code == Code::PlaceholderUnpaired);
    found
        .map(|d| d.source.as_ref().expect("a source").line)
        .collect()
}

const FURNITURE: &str = r#"    <SG.Title>Title</SG.Title>
    <SG.Placeholder key="body" type="body" idx={1}>Body</SG.Placeholder>
    <SG.DateTime key="date" />
    <SG.Footer key="footer">Footer</SG.Footer>
    <SG.SlideNumber key="number" />"#;

#[test]
fn an_authored_placeholder_is_built_with_the_index_of_the_one_it_is_for() {
    let files = deck("", FURNITURE, NO_PARTS);
    let own = [
        (T::Title, 0),
        (T::Body, 13),
        (T::Dt, 20),
        (T::Ftr, 21),
        (T::SldNum, 22),
    ];
    assert_eq!(pairs(&files), own);
    assert_eq!(unpaired(&files), Vec::<u32>::new());

    // A module marked imported says what its file says: the body takes after the picture's.
    let files = deck(IMPORTED, FURNITURE, NO_PARTS);
    let stated = [
        (T::Title, 0),
        (T::Body, 1),
        (T::Dt, 10),
        (T::Ftr, 11),
        (T::SldNum, 12),
    ];
    assert_eq!(pairs(&files), stated);
    assert_eq!(unpaired(&files), [9, 10, 11]);
}

#[test]
fn a_placeholder_goes_to_a_free_one_that_takes_what_it_holds() {
    let bodies = |count: usize| {
        let body = |n: usize| {
            format!(
                r#"    <SG.Placeholder key="b{n}" type="body" idx={{{n}}}>Body</SG.Placeholder>"#
            )
        };
        (1..=count).map(body).collect::<Vec<_>>().join("\n")
    };
    // The first takes the body, the second the one of any content, and nothing is left.
    let files = deck("", &bodies(3), NO_PARTS);
    assert_eq!(pairs(&files), [(T::Body, 13), (T::Body, 14), (T::Body, 3)]);
    assert_eq!(unpaired(&files), [8]);

    let picture = |placeholder: &str, frame: &str| {
        format!(
            r#"    <SG.Picture key="p" src="media/photo.png" descr="Photo" placeholder={{{{ {placeholder} }}}}{frame} />"#
        )
    };
    for (placeholder, idx) in [
        (r#"type: "pic", idx: 5"#, 1),
        (r#"type: "pic""#, 1),
        (r#"type: "body", idx: 13"#, 13),
        ("idx: 13", 14),
    ] {
        let files = deck("", &picture(placeholder, ""), NO_PARTS);
        assert_eq!(pairs(&files)[0].1, idx, "{placeholder}");
    }
}

/// A place of its own is one the slide gives, so what it holds alone chooses no placeholder of the
/// layout for it: it keeps the index it states, and only one of its type or index is its pair.
#[test]
fn a_placeholder_with_a_place_of_its_own_goes_by_its_index_and_its_type() {
    let subtitle = |frame: &str| {
        format!(
            r#"    <SG.Placeholder key="s" type="subTitle" idx={{4}}{frame}>Words</SG.Placeholder>"#
        )
    };
    let frame = r#" frame={{ x: "1cm", y: "1cm", width: "4cm", height: "2cm" }}"#;
    assert_eq!(
        pairs(&deck("", &subtitle(""), NO_PARTS)),
        [(T::SubTitle, 13)]
    );
    let files = deck("", &subtitle(frame), NO_PARTS);
    assert_eq!(pairs(&files), [(T::SubTitle, 4)]);
    assert_eq!(unpaired(&files), [6]);
    let boxed = format!("    <SG.Box key=\"b\">\n{}\n    </SG.Box>", subtitle(""));
    assert_eq!(pairs(&deck("", &boxed, NO_PARTS)), [(T::SubTitle, 4)]);
    let boxed = boxed.replace("subTitle", "body");
    assert_eq!(pairs(&deck("", &boxed, NO_PARTS)), [(T::Body, 13)]);
}

#[test]
fn a_placeholder_in_a_group_and_one_a_component_draws_are_built_so_too() {
    let group = r#"    <SG.Group key="g" frame={{ x: "1cm", y: "1cm", width: "8cm", height: "8cm" }}>
      <SG.Placeholder key="body" type="body" idx={1}>Body</SG.Placeholder>
    </SG.Group>"#;
    assert_eq!(pairs(&deck("", group, NO_PARTS)), [(T::Body, 13)]);

    let parts = "import { DateTime } from \"@typeslides/components\";\n\nexport function When() {\n  return <DateTime key=\"when\" />;\n}\n";
    let call = "    <Parts.When key=\"w\" />";
    assert_eq!(pairs(&deck("", call, parts)), [(T::Dt, 20)]);
    // The module of the component is the one a file was read into, or that of the slide.
    let marked = format!("{IMPORTED}{parts}");
    assert_eq!(pairs(&deck("", call, &marked)), [(T::Dt, 10)]);
    assert_eq!(pairs(&deck(IMPORTED, call, parts)), [(T::Dt, 10)]);
}

/// The schema's own form writes what it says, in an authored module too.
#[test]
fn a_placeholder_in_the_schemas_form_keeps_its_index() {
    let shape = r#"    <SG.Shape key="s" nvSpPr={{ nvPr: { ph: { type: "body", idx: 5 } } }}
              frame={{ x: "1cm", y: "1cm", width: "4cm", height: "2cm" }} />"#;
    assert_eq!(pairs(&deck("", shape, NO_PARTS)), [(T::Body, 5)]);
}

/// `files` with `from` in `path` written as `to`.
fn rewritten(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).expect("UTF-8");
    assert_eq!(text.matches(from).count(), 1, "{path}: {from}");
    files.insert(path.into(), text.replace(from, to).into_bytes());
}

/// An edit builds the slide as a full build does: one of the slide's own placeholder, and one of the
/// layout's index, which the slide's follows.
#[test]
fn an_edit_of_the_layouts_index_builds_the_slide_with_it() {
    let mut files = deck("", FURNITURE, NO_PARTS);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All)
        .expect("the deck builds");
    let mut step = |files: &Files, path: &str| {
        let kept = memo
            .build(files, ENTRY, None, &changed(&[path]))
            .expect("the deck builds");
        let kept = DeckModel::of(&kept).deck.clone();
        let full = build(files, ENTRY, None).expect("the deck builds");
        assert_eq!(kept, DeckModel::of(&full).deck, "{path}");
        slide_placeholders(&kept.slides[0].slide)
    };
    rewritten(
        &mut files,
        MASTER,
        r#"type: "body", idx: 13"#,
        r#"type: "body", idx: 15"#,
    );
    assert_eq!(step(&files, MASTER)[1], (T::Body, 15));
    rewritten(
        &mut files,
        MASTER,
        r#"type: "body", idx: 15"#,
        r#"type: "tbl", idx: 15"#,
    );
    assert_eq!(step(&files, MASTER)[1], (T::Body, 14));
    rewritten(
        &mut files,
        ONE,
        r#"type="body" idx={1}"#,
        r#"type="tbl" idx={1}"#,
    );
    assert_eq!(step(&files, ONE)[1], (T::Tbl, 15));
}

/// An import leaves the marker off a slide's module that writes what the file has, and keeps it
/// where an authored one would go with another placeholder of the layout.
#[test]
fn an_imported_slide_keeps_its_marker_where_its_placeholder_would_move() {
    let options = ImportOptions {
        form: ImportForm::Identity,
        ..ImportOptions::default()
    };
    let title = "    <SG.Title>Title</SG.Title>";
    let moving = format!(
        "{title}\n    <SG.Placeholder key=\"body\" type=\"body\" idx={{1}}>Body</SG.Placeholder>"
    );
    for (body, marked) in [(title, false), (moving.as_str(), true)] {
        let files = deck(IMPORTED, body, NO_PARTS);
        let stated = pairs(&files);
        let package = export_pptx(&files, ENTRY, None).expect("exports");
        let imported = import_pptx_with_options(&package, &options).expect("imports");
        assert_eq!(pairs(&imported.files), stated);
        let mut slides = imported.files.iter();
        let (path, module) = slides
            .find(|(path, _)| path.starts_with("slides/") && path.ends_with(".tsx"))
            .expect("the slide's module");
        assert_eq!(module.starts_with(IMPORTED.as_bytes()), marked, "{path}");
    }
}
