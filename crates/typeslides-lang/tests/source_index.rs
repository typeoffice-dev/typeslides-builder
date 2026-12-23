//! The value chip index answers what walks over the whole deck answer: the element at a path
//! with the calls of its slide, the runs of a function component and the uses of a binding,
//! fresh and brought up to date after edits that move one side only (a line added above a
//! component in its own module, an import retargeted in a caller, a module added and
//! removed). One update and one query read the same at 20 slides and at 200 while the
//! answers grow with the deck, and edits made again and again keep what it holds flat. The
//! importers it names are the ones a reading of every source names, for every form of import.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_author::edit::{OccurrenceKind, imported_specifiers, references};
use typecore_author::{Hop, resolve_import};
use typecore_doc::Changed;
use typecore_doc::{Files, ModuleText, is_module};
use typecore_lang::{SourceIndex, value_source};
use typecore_registry::{Child, Node, Source};
use typeslides_author::{called_function, literal_of};
use typeslides_doc::evaluate;
use typeslides_doc::{ENTRY, Memo, read_folder};

// The walks over the whole deck the index stands in for.

fn oracle_function_uses(files: &Files, tree: &Node, call: &Source) -> usize {
    let read = |p: &str| files.text(p);
    let mut called: BTreeMap<(String, u32, u32), Option<(String, u32)>> = BTreeMap::new();
    let mut function_of = |c: &Source| {
        called
            .entry((c.file.clone(), c.line, c.column))
            .or_insert_with(|| called_function(c, read))
            .clone()
    };
    let Some(target) = function_of(call) else {
        return 0;
    };
    type Run = (Vec<(String, u32, u32)>, Vec<Vec<usize>>);
    let mut runs: BTreeSet<Run> = BTreeSet::new();
    let mut stack = vec![tree];
    while let Some(node) = stack.pop() {
        for (i, c) in node.call_stack.iter().enumerate() {
            if function_of(c).as_ref() == Some(&target) {
                let calls = node.call_stack[i..]
                    .iter()
                    .map(|c| (c.file.clone(), c.line, c.column))
                    .collect();
                let items = node.map_items.iter().skip(i + 1).cloned().collect();
                runs.insert((calls, items));
            }
        }
        for c in &node.children {
            if let Child::Node(n) = c {
                stack.push(n);
            }
        }
    }
    runs.len()
}

fn oracle_slide_calls(tree: &Node, node: &Node) -> usize {
    fn walk(at: &Node, target: &Node, slide: Option<usize>) -> Option<Option<usize>> {
        let slide = if at.component == "Slide" {
            Some(at.call_stack.len())
        } else {
            slide
        };
        if std::ptr::eq(at, target) {
            return Some(slide);
        }
        at.children.iter().find_map(|c| match c {
            Child::Node(n) => walk(n, target, slide),
            _ => None,
        })
    }
    walk(tree, node, None).flatten().unwrap_or(0)
}

fn oracle_binding_uses(files: &Files, file: &str, start: usize) -> usize {
    references(&files.modules(), file, start)
        .map(|o| {
            o.iter()
                .filter(|o| o.kind == OccurrenceKind::Reference)
                .count()
        })
        .unwrap_or(0)
}

/// The modules whose sources import `path`, read from every module `files` hold.
fn oracle_importers(files: &Files, path: &str) -> BTreeSet<String> {
    let exists = |p: &str| is_module(p) && files.contains_key(p);
    files
        .modules()
        .into_iter()
        .filter(|(from, text)| {
            imported_specifiers(from, text)
                .expect("the module parses")
                .iter()
                .any(|s| resolve_import(from, s, exists).as_deref() == Some(path))
        })
        .map(|(from, _)| from.to_string())
        .collect()
}

fn oracle_node_at<'n>(tree: &'n Node, path: &str) -> Option<&'n Node> {
    if tree.path.to_string() == path {
        return Some(tree);
    }
    tree.children.iter().find_map(|c| match c {
        Child::Node(n) => oracle_node_at(n, path),
        _ => None,
    })
}

fn nodes<'t>(node: &'t Node, out: &mut Vec<&'t Node>) {
    out.push(node);
    for c in &node.children {
        if let Child::Node(n) = c {
            nodes(n, out);
        }
    }
}

/// Every value path of `node`: each prop's name and each text child as `children.<i>`.
fn value_paths(node: &Node) -> Vec<Vec<String>> {
    let props = node.props.keys().map(|name| vec![name.clone()]);
    let texts = node
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, Child::Text(_)))
        .map(|(i, _)| vec!["children".to_string(), i.to_string()]);
    props.chain(texts).collect()
}

/// Checks `index` against the walks for every node of `tree` (each `stride`-th), every call
/// it was built through and every binding its values are read from; answers how many
/// bindings and calls were compared.
fn compare(
    index: &mut SourceIndex,
    files: &Files,
    tree: &Node,
    stride: usize,
    what: &str,
) -> (usize, usize) {
    let mut all = Vec::new();
    nodes(tree, &mut all);
    let mut bindings = BTreeSet::new();
    let mut calls = BTreeSet::new();
    for node in all.iter().step_by(stride) {
        let element = node.path.to_string();
        let want = oracle_node_at(tree, &element).expect("a node of the tree is found");
        let (found, slide) = index
            .locate(files, tree, &element)
            .unwrap_or_else(|| panic!("{what}: {element} not found"));
        assert!(*found == *want, "{what}: {element} found another node");
        assert_eq!(slide, oracle_slide_calls(tree, want), "{what}: {element}");
        for c in &want.call_stack {
            calls.insert(c.clone());
        }
        for path in value_paths(want) {
            if let Ok(Some(site)) = literal_of(want, &path.join("."), |p: &str| files.text(p)) {
                for hop in &site.hops {
                    if let Hop::Binding { file, range } = hop {
                        bindings.insert((file.clone(), range.start));
                    }
                }
            }
        }
    }
    for (file, start) in &bindings {
        assert_eq!(
            index.binding_uses(files, file, *start),
            oracle_binding_uses(files, file, *start),
            "{what}: binding at {file}:{start}"
        );
    }
    for call in &calls {
        assert_eq!(
            index.function_uses(files, tree, call),
            oracle_function_uses(files, tree, call),
            "{what}: call {call:?}"
        );
    }
    (bindings.len(), calls.len())
}

const KPI: &str = r##"import { TextBox } from "@typeslides/components";

export function Kpi({ label, value = "0", x }: { label: string; value?: string; x: string }) {
  return (
    <TextBox key={label} name={label} fill="#F1F5F9" frame={{ x, y: "5cm", width: "6cm", height: "3cm" }}>
      {value}
    </TextBox>
  );
}
"##;

const BRAND: &str = "export const brand = \"#1F4E79\";\nexport const accent = \"#C00000\";\n";

/// The module of slide `i`: a title, a shape filled with the shared `brand`, two runs of
/// `Kpi`, one of them in a `map`.
fn slide(i: usize, word: &str) -> String {
    format!(
        r##"import {{ Shape, Slide, Title }} from "@typeslides/components";
import {{ Kpi }} from "../parts/kpi";
import {{ brand }} from "../parts/brand";

const ITEMS = [{{ label: "a{i}", value: "1" }}, {{ label: "b{i}", value: "2" }}];

export default function Slide{i}() {{
  const tone = "#334455";
  return (
    <Slide layout="title-content" key="s{i}">
      <Title>Slide {i}: {word}</Title>
      <Shape key="badge" fill={{brand}} geometry="rect" frame={{{{ x: "1cm", y: "12cm", width: "2cm", height: "1cm" }}}} />
      <Shape key="toned" fill={{tone}} geometry="rect" frame={{{{ x: "4cm", y: "12cm", width: "2cm", height: "1cm" }}}} />
      <Kpi label="single{i}" x="1cm" />
      {{ITEMS.map((it, n) => (
        <Kpi key={{it.label}} label={{it.label}} value={{it.value}} x={{`${{8 + n * 7}}cm`}} />
      ))}}
    </Slide>
  );
}}
"##
    )
}

fn synthetic(count: usize) -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    files.insert("parts/kpi.tsx".into(), KPI.as_bytes().to_vec());
    files.insert("parts/brand.ts".into(), BRAND.as_bytes().to_vec());
    let mut imports = String::new();
    let mut calls = String::new();
    for i in 0..count {
        imports.push_str(&format!("import Slide{i} from \"./slides/s{i}\";\n"));
        calls.push_str(&format!("    <Slide{i} />\n"));
        files.insert(format!("slides/s{i}.tsx"), slide(i, "first").into_bytes());
    }
    let deck = format!(
        "import {{ Presentation }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{calls}  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), deck.into_bytes());
    files
}

/// Builds `files` through `memo` and answers the tree it evaluated, and the places among its
/// root's children put anew in the tree of the build before; none for a tree read whole.
fn evaluated(memo: &mut Memo, files: &Files, changed: &Changed) -> (Node, Option<Vec<usize>>) {
    let held = memo.evaluated().cloned();
    memo.build(files, ENTRY, None, changed)
        .expect("the deck builds");
    let now = memo.evaluated().expect("the build evaluated the deck");
    let renewed = held.and_then(|h| now.renewed.since(&h.renewed).map(<[usize]>::to_vec));
    (now.root.clone(), renewed)
}

fn changed(paths: &[&str]) -> (Changed, BTreeSet<String>) {
    let set: BTreeSet<String> = paths.iter().map(|p| (*p).to_string()).collect();
    (Changed::Files(set.clone()), set)
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

#[test]
fn a_fresh_index_answers_as_the_walks_on_the_decks() {
    for deck in [
        "../../testing/decks/quarterly",
        "../../testing/feature-deck/deck",
    ] {
        let files =
            read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(deck)).expect("the deck reads");
        let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
        let mut index = SourceIndex::new(&SLIDES_LANG);
        compare(&mut index, &files, &tree, 1, deck);
    }
}

/// An edit of the files, answering the paths it wrote.
type Step = dyn Fn(&mut Files) -> Vec<&'static str>;

#[test]
fn an_updated_index_answers_as_the_walks_after_edits_of_one_side() {
    let mut files = synthetic(6);
    let mut memo = Memo::default();
    let (mut tree, _) = evaluated(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let (bindings, calls) = compare(&mut index, &files, &tree, 1, "first");
    assert!(
        bindings > 0 && calls > 0,
        "{bindings} bindings, {calls} calls"
    );

    let steps: Vec<(&str, Box<Step>)> = vec![
        (
            "a slide's text",
            Box::new(|f: &mut Files| {
                edit(f, "slides/s2.tsx", "first</Title>", "second</Title>");
                vec!["slides/s2.tsx"]
            }),
        ),
        (
            "a line added above the component in its own module",
            Box::new(|f: &mut Files| {
                edit(
                    f,
                    "parts/kpi.tsx",
                    "export function Kpi",
                    "// the tile\n\nexport function Kpi",
                );
                vec!["parts/kpi.tsx"]
            }),
        ),
        (
            "a line added above the binding in its own module",
            Box::new(|f: &mut Files| {
                edit(
                    f,
                    "parts/brand.ts",
                    "export const brand",
                    "// the colour\nexport const brand",
                );
                vec!["parts/brand.ts"]
            }),
        ),
        (
            "an import retargeted in a caller",
            Box::new(|f: &mut Files| {
                edit(
                    f,
                    "slides/s3.tsx",
                    "import { brand } from \"../parts/brand\";",
                    "import { accent as brand } from \"../parts/brand\";",
                );
                vec!["slides/s3.tsx"]
            }),
        ),
        (
            "a module added that imports the binding",
            Box::new(|f: &mut Files| {
                f.insert(
                    "parts/more.ts".into(),
                    b"import { brand } from \"./brand\";\nexport const twice = [brand, brand];\n"
                        .to_vec(),
                );
                vec!["parts/more.ts"]
            }),
        ),
        (
            "the module removed",
            Box::new(|f: &mut Files| {
                f.remove("parts/more.ts");
                vec!["parts/more.ts"]
            }),
        ),
    ];
    for (what, step) in steps {
        let paths = step(&mut files);
        let (c, set) = changed(&paths);
        let (now, renewed) = evaluated(&mut memo, &files, &c);
        tree = now;
        index.update(&files, &tree, Some(&set), renewed.as_deref());
        compare(&mut index, &files, &tree, 1, what);
        // A fresh index answers the same.
        compare(&mut SourceIndex::new(&SLIDES_LANG), &files, &tree, 3, what);
    }
}

/// What one slide edit, its update and one query cost the index, and the uses the query
/// answered for the shared binding and for `Kpi`.
fn one_edit(count: usize) -> (typecore_lang::SourceIndexWork, String) {
    let mut files = synthetic(count);
    let mut memo = Memo::default();
    let (tree, _) = evaluated(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let badge = |tree: &Node, i: usize| {
        let mut all = Vec::new();
        nodes(tree, &mut all);
        all.iter()
            .find(|n| {
                n.key.as_deref() == Some("badge")
                    && n.path.to_string().contains(&format!("\"s{i}\""))
            })
            .map(|n| n.path.to_string())
            .expect("the slide has a badge")
    };
    let single = |tree: &Node, i: usize| {
        let mut all = Vec::new();
        nodes(tree, &mut all);
        all.iter()
            .find(|n| {
                n.props
                    .get("name")
                    .is_some_and(|p| format!("{p:?}").contains(&format!("single{i}")))
            })
            .map(|n| n.path.to_string())
            .expect("the slide has a single tile")
    };
    let middle = count / 2;
    // Warm: the parts filled by a query before the edit.
    let fill = index.value_source(&files, &tree, &badge(&tree, middle), &["fill".to_string()]);
    assert!(fill.is_ok());
    let _ = index.value_source(
        &files,
        &tree,
        &single(&tree, middle),
        &["children".to_string(), "0".to_string()],
    );
    let path = format!("slides/s{middle}.tsx");
    edit(&mut files, &path, "first</Title>", "second</Title>");
    let (c, set) = changed(&[path.as_str()]);
    let (tree, renewed) = evaluated(&mut memo, &files, &c);
    let before = index.work();
    index.update(&files, &tree, Some(&set), renewed.as_deref());
    let fill = index
        .value_source(&files, &tree, &badge(&tree, middle), &["fill".to_string()])
        .expect("the fill has a source");
    let tile = index
        .value_source(
            &files,
            &tree,
            &single(&tree, middle),
            &["children".to_string(), "0".to_string()],
        )
        .expect("the tile's text has a source");
    let after = index.work();
    let work = typecore_lang::SourceIndexWork {
        modules_read: after.modules_read - before.modules_read,
        calls_resolved: after.calls_resolved - before.calls_resolved,
        pieces_made: after.pieces_made - before.pieces_made,
        nodes_walked: after.nodes_walked - before.nodes_walked,
    };
    // The answers equal the free functions'.
    assert_eq!(
        Some(fill.clone()),
        value_source(
            &SLIDES_LANG,
            &files,
            &tree,
            &badge(&tree, middle),
            &["fill".to_string()]
        )
        .ok()
    );
    (work, format!("{:?} {:?}", fill.chip, tile.chip))
}

#[test]
fn one_edit_and_one_query_read_the_same_at_20_slides_and_at_200() {
    let (small, small_chips) = one_edit(20);
    let (large, large_chips) = one_edit(200);
    eprintln!("one edit and one query: 20 slides {small:?}, 200 slides {large:?}");
    assert_eq!(small, large, "{small_chips}\n{large_chips}");
    // The answers count the deck: the binding is read on every slide.
    assert_ne!(small_chips, large_chips);
    assert!(
        large_chips.contains("200") || large_chips.contains("201"),
        "{large_chips}"
    );
}

#[test]
fn edits_made_k_times_keep_what_the_index_holds_flat() {
    const K: usize = 10;
    let mut files = synthetic(5);
    let mut memo = Memo::default();
    let (mut tree, _) = evaluated(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    compare(&mut index, &files, &tree, 1, "first");
    let mut held = BTreeSet::new();
    for k in 0..K {
        let text = slide(1, &format!("edit{k}"));
        files.insert("slides/s1.tsx".into(), text.into_bytes());
        // A line added above the component every other round, taken out in the next.
        let kpi = if k % 2 == 0 {
            format!("// round {k}\n{KPI}")
        } else {
            KPI.to_string()
        };
        files.insert("parts/kpi.tsx".into(), kpi.into_bytes());
        let (c, set) = changed(&["slides/s1.tsx", "parts/kpi.tsx"]);
        let (now, renewed) = evaluated(&mut memo, &files, &c);
        tree = now;
        index.update(&files, &tree, Some(&set), renewed.as_deref());
        compare(&mut index, &files, &tree, 1, &format!("round {k}"));
        if k >= 2 {
            held.insert(format!("{:?}", index.held()));
        }
    }
    assert_eq!(held.len(), 1, "{held:?}");
}

/// Slides that changed places among the places told, and one node standing at two places before
/// one of them is put anew: the index told the places answers as the walks and holds what a
/// fresh index holds.
#[test]
fn an_index_told_the_places_put_anew_follows_nodes_that_moved_and_a_node_put_twice() {
    let files = synthetic(5);
    let mut memo = Memo::default();
    let (mut tree, _) = evaluated(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    compare(&mut index, &files, &tree, 1, "first");
    let none = BTreeSet::new();
    let mut told = |tree: &Node, places: &[usize], what: &str| {
        index.update(&files, tree, Some(&none), Some(places));
        compare(&mut index, &files, tree, 1, what);
        let mut fresh = SourceIndex::new(&SLIDES_LANG);
        compare(&mut fresh, &files, tree, 1, what);
        let (kept, new) = (index.held(), fresh.held());
        assert_eq!(
            (kept.pieces, kept.piece_calls, kept.copies),
            (new.pieces, new.piece_calls, new.copies),
            "{what}"
        );
    };

    tree.children.swap(2, 4);
    told(&tree, &[2, 4], "two slides in each other's place");
    let third = tree.children[3].clone();
    tree.children[1] = third.clone();
    told(&tree, &[1], "one slide at two places");
    tree.children[3] = tree.children[2].clone();
    told(&tree, &[3], "another at two places, the first at one");
    tree.children[2] = third;
    told(&tree, &[2], "the first at two places again");
}

/// The bindings a module declares under one name, one exported and read by other modules and
/// one a function declares for itself, are counted apart, whichever is asked first.
#[test]
fn bindings_of_one_name_are_counted_apart() {
    let mut files = synthetic(3);
    files.insert(
        "parts/brand.ts".into(),
        b"export const brand = \"#1F4E79\";\nexport function shade() {\n  const brand = \"#000000\";\n  return [brand, brand, brand];\n}\n".to_vec(),
    );
    let mut memo = Memo::default();
    let (tree, _) = evaluated(&mut memo, &files, &Changed::All);
    let text = String::from_utf8(files["parts/brand.ts"].clone()).unwrap();
    let at: Vec<usize> = text.match_indices("brand").map(|(i, _)| i).collect();
    let mut orders = vec![at.clone(), at.iter().rev().copied().collect()];
    for order in orders.drain(..) {
        let mut index = SourceIndex::new(&SLIDES_LANG);
        for start in order {
            assert_eq!(
                index.binding_uses(&files, "parts/brand.ts", start),
                oracle_binding_uses(&files, "parts/brand.ts", start),
                "brand at {start}"
            );
        }
    }
    let _ = tree;
}

/// A fresh index asked for a value written with a binding of the slide's own function reads
/// the slide's module and the modules it imports from, not the deck.
fn fresh_local(count: usize) -> typecore_lang::SourceIndexWork {
    let files = synthetic(count);
    let mut memo = Memo::default();
    let (tree, _) = evaluated(&mut memo, &files, &Changed::All);
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    let element = all
        .iter()
        .find(|n| n.key.as_deref() == Some("toned") && n.path.to_string().contains("\"s1\""))
        .map(|n| n.path.to_string())
        .expect("the slide has a toned shape");
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let found = index
        .value_source(&files, &tree, &element, &["fill".to_string()])
        .expect("the fill has a source");
    assert_eq!(format!("{:?}", found.chip), "Set", "{found:?}");
    let work = index.work();
    typecore_lang::SourceIndexWork {
        nodes_walked: 0,
        pieces_made: 0,
        ..work
    }
}

#[test]
fn a_fresh_index_reads_one_module_and_its_imports_for_a_local_binding() {
    let small = fresh_local(20);
    let large = fresh_local(200);
    assert_eq!(small, large);
    assert!(small.modules_read <= 6, "{small:?}");
}

/// What filling the calls part parsed and how many modules it holds, and what one edit of a
/// slide and one of the component's module then parsed. At `check`, the index's answers are
/// compared with the walks after each step.
fn parses(count: usize, check: bool) -> (u64, usize, u64, u64) {
    let mut files = synthetic(count);
    let mut memo = Memo::default();
    let (tree, _) = evaluated(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let kpi = |tree: &Node| {
        let mut all = Vec::new();
        nodes(tree, &mut all);
        all.iter()
            .find_map(|n| n.call_stack.first().cloned())
            .expect("a node built in Kpi")
    };
    let query = |index: &mut SourceIndex, files: &Files, tree: &Node, what: &str| {
        assert!(index.function_uses(files, tree, &kpi(tree)) > 0, "{what}");
        if check {
            compare(index, files, tree, 1, what);
        }
    };
    query(&mut index, &files, &tree, "first");
    let filled = index.call_modules_parsed();
    let modules = index.held().call_modules;
    let middle = count / 2;
    let path = format!("slides/s{middle}.tsx");
    edit(&mut files, &path, "first</Title>", "second</Title>");
    let (c, set) = changed(&[path.as_str()]);
    let (tree, renewed) = evaluated(&mut memo, &files, &c);
    index.update(&files, &tree, Some(&set), renewed.as_deref());
    query(&mut index, &files, &tree, "a slide edited");
    let slide = index.call_modules_parsed() - filled;
    edit(
        &mut files,
        "parts/kpi.tsx",
        "export function Kpi",
        "// the tile\nexport function Kpi",
    );
    let (c, set) = changed(&["parts/kpi.tsx"]);
    let (tree, renewed) = evaluated(&mut memo, &files, &c);
    index.update(&files, &tree, Some(&set), renewed.as_deref());
    query(&mut index, &files, &tree, "the component edited");
    let component = index.call_modules_parsed() - filled - slide;
    (filled, modules, slide, component)
}

/// A fill parses each module its calls read once, however many calls it holds, and an edit
/// parses the module it changed alone: the same at 20 slides and at 200.
#[test]
fn a_fill_parses_each_module_once_and_one_edit_parses_the_same_at_20_slides_and_at_200() {
    let (small_fill, small_modules, small_slide, small_component) = parses(20, true);
    let (large_fill, large_modules, large_slide, large_component) = parses(200, false);
    eprintln!(
        "parsed: 20 slides {small_fill} for {small_modules} modules, then {small_slide} and \
         {small_component}; 200 slides {large_fill} for {large_modules}, then {large_slide} and \
         {large_component}"
    );
    assert_eq!(small_fill, small_modules as u64);
    assert_eq!(large_fill, large_modules as u64);
    // Three calls a slide, one module a slide.
    assert!(large_modules < 200 + 10, "{large_modules} modules");
    assert_eq!(
        (small_slide, small_component),
        (large_slide, large_component)
    );
    assert_eq!((small_slide, small_component), (1, 1));
}

/// `index` names, for each module of `files`, the modules that import it and the ones it
/// imports as a reading of every source does.
fn same_imports(index: &mut SourceIndex, files: &Files, what: &str) {
    let mut imports: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (path, _) in files.modules() {
        let importers = index.importers(files, path);
        assert_eq!(importers, oracle_importers(files, path), "{what}: {path}");
        for from in importers {
            imports.entry(from).or_default().insert(path.to_string());
        }
    }
    for (path, _) in files.modules() {
        assert_eq!(
            index.imports(files, path),
            imports.remove(path).unwrap_or_default(),
            "{what}: {path}"
        );
    }
}

/// Every form of import counts, and which module an import names follows the modules the deck
/// holds: a module added where an import looks first takes the import over, and gives it back
/// when it is removed. No tree is read for it.
#[test]
fn the_importers_of_a_module_follow_the_sources_and_the_modules_held() {
    const TONE: &str = "parts/tone.ts";
    let mut files = synthetic(2);
    for (path, text) in [
        (
            TONE,
            "export type Tone = string;\nexport const tone = \"#123456\";\n",
        ),
        (
            "forms/named.ts",
            "import { tone } from \"../parts/tone\";\nexport const a = tone;\n",
        ),
        ("forms/effect.ts", "import \"../parts/tone.ts\";\n"),
        (
            "forms/typed.ts",
            "import type { Tone } from \"../parts/tone\";\nexport const a: Tone = \"x\";\n",
        ),
        (
            "forms/in-place.ts",
            "export const a: import(\"../parts/tone\").Tone = \"x\";\n",
        ),
        (
            "forms/listed.ts",
            "export { tone } from \"../parts/tone\";\n",
        ),
        ("forms/all.ts", "export * from \"../parts/tone\";\n"),
        (
            "forms/late.ts",
            "export const load = () => import(\"../parts/tone\");\n",
        ),
        ("forms/none.ts", "export const a = \"../parts/tone\";\n"),
    ] {
        files.insert(path.into(), text.as_bytes().to_vec());
    }
    let forms = |names: &[&str]| -> BTreeSet<String> {
        names.iter().map(|n| format!("forms/{n}.ts")).collect()
    };
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let every = [
        "all", "effect", "in-place", "late", "listed", "named", "typed",
    ];
    assert_eq!(index.importers(&files, TONE), forms(&every));
    same_imports(&mut index, &files, "first");

    // An import that leaves the extension out looks for `tone.tsx` before `tone.ts`.
    files.insert(
        "parts/tone.tsx".into(),
        b"export const tone = \"#654321\";\n".to_vec(),
    );
    index.update_modules(&files, Some(&changed(&["parts/tone.tsx"]).1));
    assert_eq!(index.importers(&files, TONE), forms(&["effect"]));
    same_imports(&mut index, &files, "a module added");
    files.remove("parts/tone.tsx");
    index.update_modules(&files, Some(&changed(&["parts/tone.tsx"]).1));
    assert_eq!(index.importers(&files, TONE), forms(&every));
    same_imports(&mut index, &files, "the module removed");

    // An import taken out, an importer removed, and one that names another module.
    files.insert(
        "forms/named.ts".into(),
        b"export const a = \"#123456\";\n".to_vec(),
    );
    files.remove("forms/all.ts");
    edit(&mut files, "forms/listed.ts", "parts/tone", "parts/brand");
    index.update_modules(
        &files,
        Some(&changed(&["forms/named.ts", "forms/all.ts", "forms/listed.ts"]).1),
    );
    assert_eq!(
        index.importers(&files, TONE),
        forms(&["effect", "in-place", "late", "typed"])
    );
    same_imports(&mut index, &files, "three importers changed");
    index.update_modules(&files, None);
    same_imports(&mut index, &files, "read again");
}

/// The modules read for the importers of the shared binding's module: by the first question,
/// then for a slide edited, a slide added and a slide removed.
fn read_for_importers(count: usize) -> (u64, [u64; 3]) {
    let mut files = synthetic(count);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let ask = |index: &mut SourceIndex, files: &Files, slides: usize| {
        let before = index.work().modules_read;
        assert_eq!(index.importers(files, "parts/brand.ts").len(), slides);
        index.work().modules_read - before
    };
    let first = ask(&mut index, &files, count);
    assert_eq!(first, files.modules().len() as u64);
    let mut read = [0; 3];
    let steps: [(&str, Option<String>, usize); 3] = [
        ("slides/s1.tsx", Some(slide(1, "second")), count),
        ("slides/more.tsx", Some(slide(count, "added")), count + 1),
        ("slides/more.tsx", None, count),
    ];
    for (n, (path, text, slides)) in read.iter_mut().zip(steps) {
        match text {
            Some(text) => files.insert(path.into(), text.into_bytes()),
            None => files.remove(path),
        };
        let before = index.work().modules_read;
        index.update_modules(&files, Some(&changed(&[path]).1));
        *n = index.work().modules_read - before + ask(&mut index, &files, slides);
    }
    (first, read)
}

#[test]
fn an_edit_reads_the_imports_of_the_modules_it_wrote_alone() {
    let (small, small_edits) = read_for_importers(20);
    let (large, large_edits) = read_for_importers(200);
    eprintln!(
        "modules read: 20 slides {small}, then {small_edits:?}; 200 {large}, then {large_edits:?}"
    );
    assert!(large > small);
    assert_eq!((small_edits, large_edits), ([1, 1, 0], [1, 1, 0]));
}
