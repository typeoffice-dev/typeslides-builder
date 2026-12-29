//! The queries over a document set a program holds itself answer as the server does over the
//! protocol: the same deck, built once by the product's analysis, asked at the recorded cases'
//! carets.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::lsp_client::{Client, offset, position, quarterly, uri};
use serde_json::{Value, json};
use typecore_author::parse_work;
use typecore_doc::{Built, Changed, Files};
use typecore_lsp::{
    Documents, LspProduct, Options, Snapshot, TextChange, completion_at, hover_at, hover_place,
    module_texts, nodes, prop_str, quick_fixes, source_range,
};
use typecore_model::language::Language;
use typecore_registry::{Code, Diagnostic, Node, Severity, Source, SourceEdit};
use typeslides_lang::{
    SlideReport, layout_of_built_slides, masters_unmeasured, slide_titles, slides_with_source,
};
use typeslides_lsp::{
    Slides, ValueFacts, ValuesOf, definition_at, rename_at, value_asked, value_entries, values_of,
};
use typeslides_registry::meta::DeckValues;

const CARET: &str = "/*|*/";

/// The slide of the quarterly deck the tests write anew.
const PLAN: &str = "slides/plan.tsx";

/// The deck of the case `name`, its file and the byte offset of the caret marked in it.
fn case(name: &str) -> (Files, String, usize) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/lsp")
        .join(name);
    let case: Value =
        serde_json::from_slice(&std::fs::read(dir.join("case.json")).unwrap()).unwrap();
    let file = case["file"].as_str().unwrap().to_string();
    let mut files = quarterly();
    let mut caret = None;
    for path in under(&dir.join("files")) {
        let deck_path = path
            .strip_prefix(dir.join("files"))
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let mut bytes = std::fs::read(&path).unwrap();
        if deck_path == file {
            let text = String::from_utf8(bytes).unwrap();
            caret = text.find(CARET);
            bytes = text.replacen(CARET, "", 1).into_bytes();
        }
        files.insert(deck_path, bytes);
    }
    (files, file, caret.unwrap_or(0))
}

fn under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(under(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// The set of `files` with the build the product's analysis makes of them.
fn built(files: &Files, product: &Slides) -> Documents<Slides> {
    let mut docs = Documents::new(product.lang(), files.clone());
    let mut analyser = product.analyser();
    let analysed = product.analyse(&mut analyser, &Changed::All, files, None);
    let (snapshot, _) = Snapshot::of_analysis(docs.generation(), product, files, analysed);
    docs.take_built(Arc::new(snapshot));
    docs
}

/// The set of `files` with a build whose layout and context its owner reads only as they are
/// asked for, and that build.
fn built_apart(files: &Files, product: &Slides) -> (Documents<Slides>, Built, Node) {
    let mut docs = Documents::new(product.lang(), files.clone());
    let mut analyser = product.analyser();
    let analysed = product.analyse(&mut analyser, &Changed::All, files, None);
    let (whole, built) = Snapshot::of_analysis(docs.generation(), product, files, analysed);
    let tree = whole.tree.clone().unwrap();
    let texts = module_texts(files);
    docs.take_built(Arc::new(Snapshot::new(
        docs.generation(),
        texts,
        whole.report,
        whole.tree,
        true,
    )));
    (docs, built.unwrap(), tree)
}

/// A server with `files`, its file `file` open and built, and the position of byte `at`.
fn server(files: &Files, file: &str, at: usize) -> (Client, Value, Value) {
    // The server withholds the type-expressible findings unless asked; the set holds every one.
    let options = json!({ "reportTypeExpressible": true });
    let mut c = Client::start_with(files.clone(), options, Options::default());
    c.open(file);
    c.built();
    let doc = json!({ "uri": uri(file) });
    let position = position(c.text(file), at);
    (c, doc, position)
}

fn text_of(files: &Files, file: &str) -> String {
    String::from_utf8(files[file].clone()).unwrap()
}

#[test]
fn completion_hover_and_definition_answer_as_the_server_does() {
    let product = Slides::default();
    for name in ["children-in-slide", "layout-value", "hover-and-hints"] {
        let (files, file, at) = case(name);
        let mut docs = built(&files, &product);
        let (mut c, doc, place) = server(&files, &file, at);
        let text = text_of(&files, &file);
        let ask = json!({ "textDocument": doc, "position": place });

        let served = c.request("textDocument/completion", ask.clone()).unwrap();
        let own = completion_at(&mut docs, &product, &file, at, Language::English);
        let labels = |items: Option<&Vec<Value>>| -> Vec<(Value, Value)> {
            items
                .into_iter()
                .flatten()
                .map(|i| (i["label"].clone(), i["textEdit"]["newText"].clone()))
                .collect()
        };
        let own_labels: Vec<(Value, Value)> = own
            .iter()
            .flat_map(|c| &c.items)
            .map(|i| (json!(i.label), json!(i.text)))
            .collect();
        assert_eq!(labels(served["items"].as_array()), own_labels, "{name}");

        let served = c.request("textDocument/hover", ask.clone()).unwrap();
        let own = hover_at(&mut docs, &product, &file, at, Language::English);
        assert_eq!(
            served["contents"]["value"].as_str().map(str::to_owned),
            own.as_ref().map(|h| h.markdown.clone()),
            "{name}"
        );
        if let Some(own) = own {
            assert_eq!(offset(&text, &served["range"]["start"]), own.range.start);
            assert_eq!(offset(&text, &served["range"]["end"]), own.range.end);
        }

        let served = c.request("textDocument/definition", ask).unwrap();
        let own = definition_at(&mut docs, &product, &file, at);
        match own {
            None => assert!(served.is_null(), "{name}: {served}"),
            Some(place) => {
                assert_eq!(served["uri"], uri(&place.path).as_str(), "{name}");
                let target = text_of(&files, &place.path);
                assert_eq!(
                    offset(&target, &served["range"]["start"]),
                    place.range.start
                );
                assert_eq!(offset(&target, &served["range"]["end"]), place.range.end);
            }
        }
        c.shutdown();
    }
}

#[test]
fn a_rename_and_a_quick_fix_answer_as_the_server_does() {
    let product = Slides::default();
    let (files, file, _) = case("prop-fix");
    let mut docs = built(&files, &product);
    let text = text_of(&files, &file);
    let at = text.find("key=\"").unwrap() + 5;
    let (mut c, doc, place) = server(&files, &file, at);
    let served = c
        .request(
            "textDocument/rename",
            json!({ "textDocument": doc, "position": place, "newName": "renamed" }),
        )
        .unwrap();
    let own = rename_at(&mut docs, &file, at, "renamed").unwrap();
    let served_count: usize = served["changes"]
        .as_object()
        .unwrap()
        .values()
        .map(|e| e.as_array().unwrap().len())
        .sum();
    assert_eq!(served_count, own.len(), "{served}");
    for (path, change) in &own {
        let target = text_of(&files, path);
        let edits = served["changes"][uri(path)].as_array().unwrap();
        assert!(
            edits.iter().any(|e| {
                offset(&target, &e["range"]["start"]) == change.range.start
                    && offset(&target, &e["range"]["end"]) == change.range.end
                    && e["newText"] == change.text.as_str()
            }),
            "{path}: {change:?} in {edits:?}"
        );
    }

    let fixes = quick_fixes(&mut docs, &file, Language::English);
    let diagnostics = c.diagnostics(&file);
    let mut served_titles = Vec::new();
    for d in &diagnostics {
        let actions = c
            .request(
                "textDocument/codeAction",
                json!({ "textDocument": doc, "range": d["range"], "context": { "diagnostics": [d] } }),
            )
            .unwrap();
        for action in actions.as_array().into_iter().flatten() {
            let resolved = c.request("codeAction/resolve", action.clone()).unwrap();
            served_titles.push((action["title"].clone(), resolved["edit"].clone()));
        }
    }
    assert!(!fixes.is_empty(), "the case has a fix");
    assert_eq!(fixes.len(), served_titles.len());
    for (own, (title, edit)) in fixes.iter().zip(&served_titles) {
        assert_eq!(*title, own.title.as_str());
        for e in &own.edits {
            let target = text_of(&files, &e.file);
            let (start, end) = bytes_of(&target, e);
            let served = edit["changes"][uri(&e.file)].as_array().unwrap();
            assert!(
                served.iter().any(|s| {
                    offset(&target, &s["range"]["start"]) == start
                        && offset(&target, &s["range"]["end"]) == end
                        && s["newText"] == e.text.as_str()
                }),
                "{e:?} in {served:?}"
            );
        }
    }
    c.shutdown();
}

#[test]
fn a_hover_read_of_the_slides_its_element_is_on_says_what_the_whole_report_says() {
    let product = Slides::default();
    let (mut files, _, _) = case("hover-and-hints");
    // One text box written once and drawn on two slides.
    let stamp = "import { TextBox } from \"@typeslides/components\";\n\n\
        export function Stamp() {\n  return (\n    <TextBox key=\"stamp\" \
        frame={{ x: \"1cm\", y: \"17cm\", width: \"6cm\", height: \"1cm\" }}>초안</TextBox>\n  \
        );\n}\n";
    files.insert("slides/stamp.tsx".into(), stamp.into());
    for path in ["slides/cover.tsx", PLAN] {
        let text = text_of(&files, path).replace("</Slide>", "<Stamp /></Slide>");
        let text = format!("import {{ Stamp }} from \"./stamp\";\n{text}");
        files.insert(path.into(), text.into_bytes());
    }
    let mut whole = built(&files, &product);
    let (mut docs, deck, tree) = built_apart(&files, &product);
    let mut several = 0;
    let mut said = 0;
    for path in files.keys().filter(|p| p.ends_with(".tsx")) {
        let Some(index) = docs.index(path) else {
            continue;
        };
        for element in &index.elements {
            let at = element.ranges.name_range.start;
            let expected = hover_at(&mut whole, &product, path, at, Language::English);
            let place = hover_place(&mut docs, path, at).unwrap();
            let keys = slides_with_source(&deck, &place.file, place.line, place.column);
            several += usize::from(keys.len() > 1);
            said += usize::from(expected.is_some());
            let own = (!keys.is_empty()).then(|| {
                let layout = layout_of_built_slides(&deck, &tree, &files, None, &keys).unwrap();
                place.text(&product, &layout, Language::English)
            });
            assert_eq!(own.flatten(), expected, "{path} at {at}");
        }
    }
    assert!(
        said > 0 && several > 0,
        "{said} hovers, {several} of several slides"
    );
}

#[test]
fn the_values_read_of_the_build_are_the_ones_the_context_gives() {
    let product = Slides::default();
    let (files, file, at) = case("layout-value");
    let mut whole = built(&files, &product);
    let (mut docs, deck, tree) = built_apart(&files, &product);
    let masters = masters_unmeasured(&deck, &tree);

    let index = docs.index(&file).unwrap();
    let asked = value_asked(&mut docs, &product, &file, &index, at).unwrap();
    assert_eq!(
        completion_at(&mut docs, &product, &file, at, Language::English),
        None
    );
    let facts = ValueFacts {
        masters: &masters,
        ..ValueFacts::default()
    };
    let values = values_of(&asked.of, facts, Language::English).unwrap();
    let served = completion_at(&mut whole, &product, &file, at, Language::English).unwrap();
    assert_eq!(value_entries(values, &asked.replace), served.items);

    // Every source of values, of the first slide that names a shape and of its layout.
    let snapshot = whole.good().unwrap();
    let (context, layout) = (
        snapshot.context.as_ref().unwrap(),
        snapshot.layout.as_ref().unwrap(),
    );
    let named = |s: &&SlideReport| s.elements.iter().any(|e| e.key.is_some());
    let first = layout.slides.iter().find(named).unwrap();
    let titles = slide_titles(&deck);
    let in_context: Vec<(String, Option<String>)> = context
        .slides
        .iter()
        .map(|s| (s.key.clone(), s.title.clone()))
        .collect();
    let keys = [first.key.clone()];
    let alone = layout_of_built_slides(&deck, &tree, &files, None, &keys).unwrap();
    for source in [
        DeckValues::LayoutId,
        DeckValues::PlaceholderType,
        DeckValues::PlaceholderIdx,
        DeckValues::ShapeKey,
        DeckValues::SlideKey,
        DeckValues::ThemeColor,
        DeckValues::FontName,
    ] {
        let of = ValuesOf {
            source,
            layout: Some(first.layout.clone()),
            slide: Some(first.key.clone()),
        };
        let expected = ValueFacts {
            masters: &context.masters,
            slides: &in_context,
            elements: &first.elements,
        };
        let own = ValueFacts {
            masters: &masters,
            slides: &titles,
            elements: &alone.slides[0].elements,
        };
        let expected = values_of(&of, expected, Language::English).unwrap();
        assert!(!expected.is_empty(), "{source:?}");
        assert_eq!(values_of(&of, own, Language::English).unwrap(), expected);
    }
}

fn bytes_of(text: &str, e: &SourceEdit) -> (usize, usize) {
    let range = source_range(
        text,
        &Source {
            file: e.file.clone(),
            line: e.line,
            column: e.column,
            end_line: e.end_line,
            end_column: e.end_column,
        },
    )
    .unwrap();
    (range.start, range.end)
}

#[test]
fn a_place_of_the_last_build_moves_over_the_text_written_since() {
    let product = Slides::default();
    let (files, file, at) = case("hover-and-hints");
    let mut docs = built(&files, &product);
    let before = hover_at(&mut docs, &product, &file, at, Language::English).unwrap();
    let text = format!("\n\n{}", text_of(&files, &file));
    docs.write(&file, Some(&text));
    let after = hover_at(&mut docs, &product, &file, at + 2, Language::English).unwrap();
    assert_eq!(after.markdown, before.markdown);
    assert_eq!(after.range.start, before.range.start + 2);
}

#[test]
fn a_module_written_is_parsed_once_and_keeps_its_places_while_it_does_not_parse() {
    let product = Slides::default();
    let files = quarterly();
    let text = text_of(&files, PLAN);
    let mut docs = Documents::<Slides>::new(product.lang(), files.clone());
    let before = parse_work().parses;
    docs.write(PLAN, Some(&text.replace("출시", "출하")));
    assert!(docs.index(PLAN).is_some());
    assert_eq!(parse_work().parses, before + 1);

    // A first edit that leaves the module not parsing: the elements are where the text before it
    // had them, whether that one was read before the edit or not.
    let broken = text.replacen("<Title>", "{<Title>", 1);
    let mut read = Documents::<Slides>::new(product.lang(), files.clone());
    assert!(read.index(PLAN).is_some());
    let mut unread = Documents::<Slides>::new(product.lang(), files);
    read.write(PLAN, Some(&broken));
    unread.write(PLAN, Some(&broken));
    let index = unread.index(PLAN).expect("the elements keep their places");
    assert_eq!(Some(&index), read.index(PLAN).as_ref());
    let title = &index.elements[index
        .element_named_at(broken.find("Title>").unwrap())
        .unwrap()];
    assert_eq!(title.ranges.name, "Title");
}

/// The byte in the value of the attribute written `written` in [`PLAN`].
fn in_value(files: &Files, written: &str) -> usize {
    value_in(files, PLAN, written)
}

/// The byte in the value of the attribute written `written` in the module `path`.
fn value_in(files: &Files, path: &str, written: &str) -> usize {
    text_of(files, path).find(written).unwrap() + written.find('"').unwrap() + 1
}

/// `files` with `changes` made, each against the text as it was.
fn changed(mut files: Files, mut changes: Vec<(String, TextChange)>) -> Files {
    changes.sort_by_key(|(path, change)| (path.clone(), Reverse(change.range.start)));
    for (path, change) in changes {
        let mut text = text_of(&files, &path);
        text.replace_range(change.range, &change.text);
        files.insert(path, text.into_bytes());
    }
    files
}

/// The files of the deck once the name written `written` in the module `path` is `name`, which the
/// deck builds with, and how many places each file has it at.
fn renamed(
    files: &Files,
    path: &str,
    written: &str,
    name: &str,
) -> (Files, BTreeMap<String, usize>) {
    let product = Slides::default();
    let mut docs = built(files, &product);
    let at = value_in(files, path, written);
    let changes = rename_at(&mut docs, path, at, name)
        .map_err(|refusal| refusal.said.text(Language::English))
        .unwrap();
    let mut places = BTreeMap::new();
    for (path, _) in &changes {
        *places.entry(path.clone()).or_insert(0) += 1;
    }
    let files = changed(files.clone(), changes);
    assert_eq!(errors(&files), [""; 0], "{places:?}");
    (files, places)
}

/// What the deck of `files` is told that names a slide or a shape it lacks, and every error.
fn errors(files: &Files) -> Vec<String> {
    let docs = built(files, &Slides::default());
    let Some(build) = docs.good() else {
        return vec!["the deck does not build".into()];
    };
    let told = build.report.diagnostics.iter();
    let lacks = |d: &Diagnostic| d.code == Code::PlanSlideMissing;
    told.filter(|d| d.severity == Severity::Error || lacks(d))
        .map(|d| format!("{}: {}", d.code.as_str(), d.message))
        .collect()
}

/// `files` with `from` in the module `path` written as `to`.
fn written(mut files: Files, path: &str, from: &str, to: &str) -> Files {
    let text = text_of(&files, path);
    assert!(text.contains(from), "{path}: {from}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
    files
}

/// The quarterly deck whose slide `media` also refers to the cover by its number, and which has a
/// plan of three of its slides.
fn planned() -> Files {
    let mut files = written(
        quarterly(),
        "slides/media.tsx",
        "표지로</R>",
        "표지로</R> <SlideRef key=\"ref\" to=\"cover\" format=\"{n}쪽\" />",
    );
    files = written(files, "slides/media.tsx", "Slide,", "Slide, SlideRef,");
    let plan = r#"{
  "audience": "board", "purpose": "report", "outcome": "approve", "coreMessage": "growth",
  "delivery": "presented", "readingMode": "balanced",
  "slides": [
    { "key": "cover", "title": "표지", "coreMessage": "cover" },
    { "key": "results", "title": "실적", "coreMessage": "results" }
  ]
}
"#;
    files.insert(".typeslides/plan.json".into(), plan.into());
    files
}

/// The files of the deck `files` that name the cover `name`: the slide itself, the custom show, a
/// link, a slide reference and the row of the plan.
fn cover_named(files: &Files, name: &str) -> [bool; 5] {
    let holds = |path: &str, text: String| text_of(files, path).contains(&text);
    [
        holds("slides/cover.tsx", format!("key=\"{name}\""))
            || holds("deck.tsx", format!("<Cover key=\"{name}\"")),
        holds("deck.tsx", format!("slides={{[\"{name}\", \"results\"]}}")),
        holds("slides/media.tsx", format!("href=\"slide:{name}\"")),
        holds("slides/media.tsx", format!("to=\"{name}\"")),
        holds(".typeslides/plan.json", format!("{{ \"key\": \"{name}\",")),
    ]
}

#[test]
fn a_slide_key_takes_its_links_its_references_the_shows_and_the_plan_along() {
    let files = planned();
    assert_eq!(cover_named(&files, "cover"), [true; 5]);
    for (path, at) in [
        ("slides/cover.tsx", "key=\"cover\""),
        ("deck.tsx", "[\"cover"),
    ] {
        let (files, places) = renamed(&files, path, at, "front");
        assert_eq!(cover_named(&files, "front"), [true; 5], "{places:?}");
        assert_eq!(places.values().sum::<usize>(), 5, "{places:?}");
    }
}

#[test]
fn a_key_a_slide_takes_from_its_call_is_written_anew_there() {
    let files = written(planned(), "slides/cover.tsx", " key=\"cover\"", "");
    let files = written(files, "deck.tsx", "<Cover />", "<Cover key=\"cover\" />");
    for at in ["key=\"cover\"", "[\"cover"] {
        let (files, _) = renamed(&files, "deck.tsx", at, "front");
        assert_eq!(cover_named(&files, "front"), [true; 5]);
    }
}

#[test]
fn a_name_an_expression_makes_is_refused_where_it_stands() {
    let product = Slides::default();
    let files = written(
        planned(),
        "slides/media.tsx",
        "href=\"slide:cover\"",
        "href={\"slide:\" + \"cover\"}",
    );
    let mut docs = built(&files, &product);
    let at = value_in(&files, "slides/cover.tsx", "key=\"cover\"");
    let refusal = rename_at(&mut docs, "slides/cover.tsx", at, "front").unwrap_err();
    assert_eq!(
        refusal.said.text(Language::English),
        "href at slides/media.tsx:15 is not written as a literal; rename it there"
    );
}

/// The shapes of the plan's slide that name each other: an effect started by a click on another
/// shape, a connector between two, and a shape of the notes page with the key of one of them.
const TIED: &str = r#"<Shape key="from" geometry="rect" frame={{ x: "1cm", y: "14cm", width: "2cm", height: "1cm" }} />
      <Shape key="to" geometry="rect" frame={{ x: "6cm", y: "14cm", width: "2cm", height: "1cm" }} />
      <Connector key="line" geometry="line" from={{ shape: "from", site: 3 }} to={{ shape: "to", site: 1 }}
        frame={{ x: "3cm", y: "14cm", width: "3cm", height: "1cm" }} />
      <Animate>
        <Appear target="to" />
        <Appear target="to" trigger="from" />
      </Animate>
    </Slide>"#;

#[test]
fn a_shape_key_takes_the_effects_and_the_connectors_of_its_part_along() {
    let files = written(quarterly(), PLAN, "</Slide>", TIED);
    let names = "SmartArt, Animate, Appear, Connector, Shape,";
    let files = written(files, PLAN, "SmartArt,", names);
    let own = "<Shape key=\"from\" geometry=\"rect\" \
        frame={{ x: \"1cm\", y: \"9cm\", width: \"2cm\", height: \"1cm\" }} />";
    let cover = "slides/cover.tsx";
    let files = written(files, cover, "</Slide>", &format!("{own}</Slide>"));
    let files = written(files, cover, "Slide,", "Shape, Slide,");
    let (files, places) = renamed(&files, PLAN, "key=\"from\"", "start");
    assert_eq!(places, BTreeMap::from([(PLAN.to_string(), 3)]));
    let text = text_of(&files, PLAN);
    assert!(
        text.contains("from={{ shape: \"start\", site: 3 }}"),
        "{text}"
    );
    assert!(text.contains("trigger=\"start\""), "{text}");
    let (files, places) = renamed(&files, PLAN, "key=\"to\"", "end");
    assert_eq!(places, BTreeMap::from([(PLAN.to_string(), 4)]));
    assert!(text_of(&files, cover).contains("key=\"from\""));
}

/// A slide and a shape of it may have one key: each is what its own references name.
#[test]
fn a_shape_with_the_key_of_its_slide_is_renamed_and_found_apart_from_it() {
    let shape = "<Shape key=\"plan\"";
    let slide = "<Slide layout=\"title-content\" key=";
    let tied = TIED.replace("\"from\"", "\"plan\"");
    let tied = tied.replace(
        "target=\"to\" trigger=\"plan\"",
        "target=\"plan\" trigger=\"to\"",
    );
    let files = written(quarterly(), PLAN, "</Slide>", &tied);
    let names = "SmartArt, Animate, Appear, Connector, Shape,";
    let files = written(files, PLAN, "SmartArt,", names);
    let link = "href=\"slide:cover\"";
    let files = written(files, "slides/media.tsx", link, "href=\"slide:plan\"");
    let product = Slides::default();
    let mut docs = built(&files, &product);
    let text = text_of(&files, PLAN);
    let at = value_in(&files, PLAN, "target=\"plan\"");
    let found = definition_at(&mut docs, &product, PLAN, at).expect("a definition");
    assert_eq!(found.range.start, text.find(shape).unwrap() + 1);

    for at in [shape, "target=\"plan\""] {
        let (files, places) = renamed(&files, PLAN, at, "start");
        assert_eq!(places, BTreeMap::from([(PLAN.to_string(), 3)]), "{at}");
        assert!(text_of(&files, PLAN).contains(&format!("{slide}\"plan\"")));
        // The name of the slide is free for a shape.
        let (back, _) = renamed(&files, PLAN, "<Shape key=\"start\"", "plan");
        assert_eq!(text_of(&back, PLAN), text, "{at}");
    }
    // The slide's own key is the first of the module.
    let (files, places) = renamed(&files, PLAN, "key=\"plan\"", "outlook");
    let both = [(PLAN, 1), ("slides/media.tsx", 1)];
    assert_eq!(places, both.map(|(path, n)| (path.to_string(), n)).into());
    assert!(text_of(&files, PLAN).contains(shape));
}

#[test]
fn a_name_with_characters_of_the_source_is_written_as_a_string_that_reads_as_it() {
    let product = Slides::default();
    let name = "a\" onClick={run} 'b' & {c} \\d";
    let mut files = quarterly();
    let at = in_value(&files, "layout=\"title-content\"");
    let mut docs = built(&files, &product);
    let changes = rename_at(&mut docs, PLAN, at, name).unwrap();
    let places = changes.len();
    files = changed(files, changes);
    let docs = built(&files, &product);
    let build = docs.good().expect("the deck builds with the name");
    let tree = build.tree.as_ref().unwrap();
    let holds = |component: &str, prop: &str| {
        nodes(tree, &|n| {
            n.component == component && prop_str(n, prop) == Some(name)
        })
        .len()
    };
    assert_eq!(holds("Layout", "id"), 1);
    assert_eq!(holds("Slide", "layout"), places - 1);
}

#[test]
fn an_empty_name_and_one_in_use_are_refused() {
    let product = Slides::default();
    let files = quarterly();
    let mut docs = built(&files, &product);
    let mut said = |written: &str, name: &str| {
        rename_at(&mut docs, PLAN, in_value(&files, written), name)
            .map(|changes| changes.len())
            .map_err(|refusal| refusal.said.text(Language::English))
    };
    let in_use = |name: &str| Err(format!("the name \"{name}\" is already in use"));
    assert_eq!(
        said("key=\"plan\"", " "),
        Err("the name is empty".to_string())
    );
    assert_eq!(said("key=\"plan\"", "cover"), in_use("cover"));
    assert_eq!(said("key=\"steps\"", "loop"), in_use("loop"));
    // A name of another slide's shape is free on this one, and the name it has is its own.
    assert!(said("key=\"steps\"", "points").is_ok());
    assert!(said("layout=\"title-content\"", "title-content").is_ok_and(|places| places > 1));
}
