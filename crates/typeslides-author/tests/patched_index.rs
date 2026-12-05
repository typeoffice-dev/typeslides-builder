//! A held module index brought through the patches of a move of one written child within its
//! module answers what a parse of the new text answers: over the moves of every element of
//! the feature deck's and the quarterly deck's modules among its siblings and into other
//! elements, and over slide lists written with sections, expressions, comments, blank lines
//! and siblings on one line.

use std::path::Path;
use std::sync::Arc;

use typecore_author::IndexedModule;
use typecore_author::edit::{Patch, move_written};
use typeslides_author::presentation;

/// `source` with `patches` applied, none overlapping.
fn apply(source: &str, patches: &[Patch]) -> String {
    let mut sorted: Vec<&Patch> = patches.iter().collect();
    sorted.sort_by_key(|p| (p.range.start, p.range.end));
    let mut out = source.to_string();
    for p in sorted.into_iter().rev() {
        out.replace_range(p.range.clone(), &p.text);
    }
    out
}

/// What the moves tried on one module came to.
#[derive(Default, Debug)]
struct Tally {
    moves: usize,
    followed: usize,
}

/// Moves element `element` of `module` to `index` of the children of `parent` and checks the
/// patched index against a parse; whether the patched index was answered.
fn check(
    module: &IndexedModule,
    element: usize,
    parent: usize,
    index: Option<usize>,
) -> Option<bool> {
    let patches = move_written(module, element, module, parent, index).ok()?;
    if patches.is_empty() {
        return None;
    }
    let text = apply(&module.text, &patches);
    let parsed = IndexedModule::new(&module.file, Arc::from(text.as_str()), presentation()).ok()?;
    let Some(patched) = module.patched(&patches) else {
        // Patches the index does not follow leave a held index as it was.
        let mut held = module.clone();
        assert!(!held.patch(&patches));
        assert!(held == *module);
        return None;
    };
    if patched != parsed {
        let differs = (0..parsed
            .index
            .elements
            .len()
            .max(patched.index.elements.len()))
            .find(|&i| parsed.index.elements.get(i) != patched.index.elements.get(i));
        panic!(
            "{}: element {element} to {index:?} of {parent}: element {differs:?}\nparsed {:?}\npatched {:?}\ncomponents equal {}, declarations equal {}, imports equal {}\n{text}",
            module.file,
            differs.and_then(|i| parsed.index.elements.get(i)),
            differs.and_then(|i| patched.index.elements.get(i)),
            parsed.index.components == patched.index.components,
            parsed.index.declarations == patched.index.declarations,
            parsed.index.imports == patched.index.imports,
        );
    }
    Some(true)
}

/// The places tried for each element: the first and last two of its own parent's children,
/// and the first and the last place of another element that writes children.
fn moves(module: &IndexedModule) -> Tally {
    let mut tally = Tally::default();
    let holders: Vec<usize> = (0..module.index.elements.len())
        .filter(|&e| !module.written_children(e).is_empty())
        .collect();
    for element in 0..module.index.elements.len() {
        let Some(parent) = module.written_parent(element) else {
            continue;
        };
        let n = module.written_children(parent).len();
        let mut places: Vec<(usize, Option<usize>)> = (0..n.min(2))
            .chain(n.saturating_sub(2).max(2)..n)
            .map(|i| (parent, Some(i)))
            .collect();
        places.push((parent, None));
        for &other in holders.iter().filter(|&&h| h != parent).take(1) {
            places.push((other, Some(0)));
            places.push((other, None));
        }
        for (to, index) in places {
            tally.moves += 1;
            if check(module, element, to, index).is_some() {
                tally.followed += 1;
            }
        }
    }
    tally
}

#[test]
fn a_moved_child_s_index_is_what_a_parse_of_the_moved_text_finds_in_every_module_of_the_decks() {
    let mut total = Tally::default();
    for deck in [
        "../../testing/feature-deck/deck",
        "../../testing/decks/quarterly",
    ] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(deck);
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "tsx") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let file = path
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                let Ok(module) =
                    IndexedModule::new(&file, Arc::from(text.as_str()), presentation())
                else {
                    continue;
                };
                let tally = moves(&module);
                total.moves += tally.moves;
                total.followed += tally.followed;
            }
        }
    }
    assert!(total.followed > 500, "{total:?}");
}

const LIST: &str = r#"import { Presentation, Section } from "@typeslides/components";
import One from "./slides/one";
import Two from "./slides/two";
import Three from "./slides/three";
import { part } from "./slides/part";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <One />

    {/* the second part */}
    <Section name="앞">
      <Two />
      <Three key="three" />
    </Section>
    {part}
    <Two key="again" /><Three key="same-line" />
    <Section name="뒤">
      <One
        key="tall"
      />
    </Section>
    <Three key="last" />
  </Presentation>
);
"#;

#[test]
fn a_slide_list_s_index_follows_every_move_of_a_slide_written_alone_on_its_lines() {
    let module = IndexedModule::new("deck.tsx", Arc::from(LIST), presentation()).unwrap();
    let presentation = 0;
    let sections: Vec<usize> = (0..module.index.elements.len())
        .filter(|&e| module.index.elements[e].ranges.name == "Section")
        .collect();
    let mut followed = 0;
    let mut moves = 0;
    for element in 0..module.index.elements.len() {
        if module.written_parent(element).is_none() {
            continue;
        }
        for &to in std::iter::once(&presentation).chain(&sections) {
            let n = module.written_children(to).len();
            for index in (0..=n).map(Some).chain([None]) {
                moves += 1;
                if check(&module, element, to, index).is_some() {
                    followed += 1;
                }
            }
        }
    }
    // A slide alone on its lines moves into the list, into a section and out of it.
    let one = module
        .element_starting(LIST.find("<One />").unwrap())
        .unwrap();
    let section = sections[0];
    for (to, index) in [
        (section, Some(0)),
        (section, None),
        (presentation, None),
        (sections[1], Some(0)),
    ] {
        assert_eq!(check(&module, one, to, index), Some(true), "{to} {index:?}");
    }
    assert!(followed > moves / 3, "{followed} of {moves}");
}

/// The lines `range` stands on alone, with their line break; none when other text shares them.
fn whole_lines(source: &str, range: &std::ops::Range<usize>) -> Option<std::ops::Range<usize>> {
    let start = source[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let end = source[range.end..]
        .find('\n')
        .map_or(source.len(), |i| range.end + i + 1);
    let alone =
        source[start..range.start].trim().is_empty() && source[range.end..end].trim().is_empty();
    alone.then_some(start..end)
}

/// `patches`, each against the text the ones before it left, followed by the index: the
/// followed index is what a parse of the patched text finds, and patches it does not follow
/// leave a held index as it was. Whether the index followed them.
fn spliced(module: &IndexedModule, patches: &[Patch]) -> bool {
    let mut text = module.text.to_string();
    for p in patches {
        text.replace_range(p.range.clone(), &p.text);
    }
    let parsed =
        IndexedModule::new(&module.file, Arc::from(text.as_str()), presentation()).unwrap();
    let Some(patched) = module.patched(patches) else {
        let mut held = module.clone();
        assert!(!held.patch(patches));
        assert!(held == *module);
        return false;
    };
    assert!(
        patched == parsed,
        "{}: {patches:?}\nparsed {:?}\npatched {:?}\n{text}",
        module.file,
        parsed.index,
        patched.index
    );
    let mut held = module.clone();
    assert!(held.patch(patches));
    assert!(held == parsed);
    true
}

/// The written children of every element that writes some, each standing alone on its lines.
fn alone_children(module: &IndexedModule) -> Vec<(usize, std::ops::Range<usize>)> {
    (0..module.index.elements.len())
        .filter_map(|e| {
            module.written_parent(e)?;
            let lines = whole_lines(&module.text, &module.ranges(e).range)?;
            Some((e, lines))
        })
        .collect()
}

#[test]
fn a_slide_list_s_index_follows_written_children_taken_out_and_put_in() {
    let module = IndexedModule::new("deck.tsx", Arc::from(LIST), presentation()).unwrap();
    let alone = alone_children(&module);
    assert!(alone.len() >= 6, "{alone:?}");
    // Every child alone on its lines taken out.
    for (_, lines) in &alone {
        assert!(spliced(
            &module,
            &[Patch::new("deck.tsx", lines.clone(), "")]
        ));
    }
    // Two taken out at once, the later first.
    let (_, a) = &alone[1];
    let (_, b) = &alone[alone.len() - 1];
    assert!(spliced(
        &module,
        &[
            Patch::new("deck.tsx", b.clone(), ""),
            Patch::new("deck.tsx", a.clone(), "")
        ]
    ));
    // A new slide listed before every child alone on its lines, and after the last one of a
    // section and of the list, with its import after the module's last.
    let last_import = module
        .index
        .imports
        .iter()
        .map(|i| i.range.end)
        .max()
        .unwrap();
    let import = Patch::insert(
        "deck.tsx",
        last_import,
        "\nimport Four from \"./slides/four\";",
    );
    let mut places: Vec<usize> = alone.iter().map(|(_, l)| l.start).collect();
    places.extend(alone.iter().map(|(_, l)| l.end));
    for at in places {
        let put = Patch::insert("deck.tsx", at, "    <Four key=\"new\" />\n");
        assert!(spliced(&module, &[put.clone(), import.clone()]), "{at}");
        // A slide whose component the module imports already needs no import.
        let again = Patch::insert("deck.tsx", at, "    <Two key=\"again2\" />\n");
        assert!(spliced(&module, &[again]), "{at}");
    }
    // An element with elements inside it, or in a prop, is parsed again by its owner.
    let at = alone[0].1.start;
    let inner = Patch::insert(
        "deck.tsx",
        at,
        "    <Section name=\"새\">\n      <Two />\n    </Section>\n",
    );
    assert!(!spliced(&module, &[inner]));
    // A name the module does not bind is not followed either.
    let unbound = Patch::insert("deck.tsx", at, "    <Nowhere />\n");
    assert!(!spliced(&module, &[unbound]));
    // Patches not standing from the end back are not followed.
    let forward = [
        Patch::new("deck.tsx", a.clone(), ""),
        Patch::new("deck.tsx", b.clone(), ""),
    ];
    assert!(module.patched(&forward).is_none());
}

#[test]
fn every_written_child_of_the_decks_modules_taken_out_is_followed_as_a_parse_finds_it() {
    let mut followed = 0;
    for deck in [
        "../../testing/feature-deck/deck",
        "../../testing/decks/quarterly",
    ] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(deck);
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "tsx") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let file = path
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                let Ok(module) =
                    IndexedModule::new(&file, Arc::from(text.as_str()), presentation())
                else {
                    continue;
                };
                for (_, lines) in alone_children(&module) {
                    if spliced(&module, &[Patch::new(&file, lines, "")]) {
                        followed += 1;
                    }
                }
            }
        }
    }
    assert!(followed > 500, "{followed}");
}
