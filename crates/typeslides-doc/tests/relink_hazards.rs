//! Decks whose shape could mislead a relink, each edited the way a person edits it: every
//! edit's evaluation equals the full evaluation, provenance included, and its build the full
//! build. Each names what it puts at risk: a component every slide calls, an element placed in
//! every slide, a component inside a component, a call whose props changed, slides in a section
//! and in a list, a copy the deck's code made, the deck module edited between two letters, a
//! letter taken back, a component giving two slides in place of one, a tree between two edits
//! that no build holds, and an edit of every slide let go between two of its steps.
//!
//! An evaluation that says which of the root's children it put anew leaves every other child
//! the node the tree before holds, whatever the deck.

use std::collections::BTreeSet;
use std::path::Path;
use std::pin::pin;

use typecore_doc::{Changed, Files};
use typecore_registry::steps::step;
use typecore_registry::{Child, Shared};
use typeslides_doc::{ENTRY, Evaluated, Memo, build, evaluate, read_folder};

/// Slides in each deck.
const SLIDES: usize = 40;

/// The quarterly deck's master, theme and media, without its slides and deck module.
fn base() -> Files {
    let folder =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    folder
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect()
}

/// Slide `i`'s module, its title ending in `word`, with `extra` written inside the slide.
fn slide(i: usize, word: &str, extra: &str, imports: &str) -> String {
    format!(
        "import {{ P, R, Shape, Slide, Title }} from \"@typeslides/components\";\n{imports}\n\
         export default function Slide{i}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{i}\">\n      <Title>Slide {i} {word}</Title>\n      <Shape key=\"a\" geometry=\"rect\" frame={{{{ x: \"2cm\", y: \"12cm\", width: \"8cm\", height: \"3cm\" }}}}>\n        <P><R>Box {i}</R></P>\n      </Shape>\n{extra}    </Slide>\n  );\n}}\n"
    )
}

/// A component slides call at their foot.
const FOOTER: &str = "import { P, R, Shape } from \"@typeslides/components\";\n\nexport default function Footer() {\n  return (\n    <Shape key=\"foot\" geometry=\"rect\" frame={{ x: \"2cm\", y: \"17cm\", width: \"20cm\", height: \"1cm\" }}>\n      <P><R>Footer one</R></P>\n    </Shape>\n  );\n}\n";

/// A deck of `SLIDES` slides, slide `i`'s module made by `module(i)`, the deck module placing
/// each slide's call as `place(i)` inside `wrap` (`{}` standing for the calls).
fn deck(module: impl Fn(usize) -> String, place: impl Fn(usize) -> String, wrap: &str) -> Files {
    deck_of(SLIDES, module, place, wrap)
}

/// [`deck`] with `count` slides.
fn deck_of(
    count: usize,
    module: impl Fn(usize) -> String,
    place: impl Fn(usize) -> String,
    wrap: &str,
) -> Files {
    let mut files = base();
    let mut imports = String::new();
    let mut calls = String::new();
    for i in 0..count {
        imports.push_str(&format!("import Slide{i} from \"./slides/s{i}\";\n"));
        calls.push_str(&format!("    {}\n", place(i)));
        files.insert(format!("slides/s{i}.tsx"), module(i).into_bytes());
    }
    let body = wrap.replace("{}", &calls);
    let entry = format!(
        "import {{ Presentation, Section }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{body}  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), entry.into_bytes());
    files
}

/// A deck of plain slides, each called once by the deck module.
fn plain_deck() -> Files {
    deck(
        |i| slide(i, "text", "", ""),
        |i| format!("<Slide{i} />"),
        "{}",
    )
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// What one edit ran: evaluations on a new engine, modules run again, evaluations that put
/// the modules' new exports in the tree in place of running their importers, and whether the
/// evaluation told the root's children it put anew in the tree held before it.
#[derive(Debug, PartialEq, Eq)]
struct Ran {
    full: u64,
    rerun: u64,
    relinked: u64,
    told: bool,
}

/// The root's children that `now` says it put anew in the tree `held`, once every other child
/// is seen to be the node that tree holds; none when it was read whole or made from another.
fn told(held: &Evaluated, now: &Evaluated) -> Option<Vec<usize>> {
    let places = now.renewed.since(&held.renewed)?;
    assert!(
        places.is_sorted_by(|a, b| a < b),
        "each place once, in order: {places:?}"
    );
    let (was, is) = (&held.root.children, &now.root.children);
    assert_eq!(was.len(), is.len(), "the root's children keep their number");
    for (i, (was, is)) in was.iter().zip(is.iter()).enumerate() {
        let same = match (was, is) {
            (Child::Node(was), Child::Node(is)) => Shared::ptr_eq(was, is),
            (was, is) => was == is,
        };
        assert!(
            same || places.contains(&i),
            "child {i} is another node and the evaluation tells only {places:?}"
        );
    }
    Some(places.to_vec())
}

/// Builds `files` through `memo` after a change to `changed`, checks the kept evaluation and
/// the build are the full ones, and answers what the edit ran.
fn same(memo: &mut Memo, files: &Files, changed: &[&str]) -> Ran {
    let before = memo.work();
    let held = memo.evaluated().expect("a tree is held").clone();
    let changed = Changed::Files(
        changed
            .iter()
            .map(|p| p.to_string())
            .collect::<BTreeSet<_>>(),
    );
    let built = memo.build(files, ENTRY, None, &changed);
    let full = evaluate(files, ENTRY).expect("the deck evaluates");
    assert!(
        memo.evaluated() == Some(&full),
        "the kept evaluation is the full one, provenance included"
    );
    assert!(
        built.unwrap() == build(files, ENTRY, None).unwrap(),
        "the builds differ"
    );
    let after = memo.work();
    Ran {
        full: after.full_evaluations - before.full_evaluations,
        rerun: after.modules_rerun - before.modules_rerun,
        relinked: after.relinked_evaluations - before.relinked_evaluations,
        told: told(&held, memo.evaluated().expect("a tree is held")).is_some(),
    }
}

/// One module's edit that ran it alone, relinked the tree and told what it put anew in it.
const RELINKED: Ran = Ran {
    full: 0,
    rerun: 1,
    relinked: 1,
    told: true,
};

fn built(files: &Files) -> Memo {
    let mut memo = Memo::default();
    memo.build(files, ENTRY, None, &Changed::All)
        .expect("the deck builds");
    memo
}

/// Letters typed into slides far apart, and into every slide in turn.
#[test]
fn letters_typed_into_every_slide_in_turn_relink_as_the_full_evaluation() {
    let mut files = plain_deck();
    let mut memo = built(&files);
    for (n, i) in [3, 30, 3, 17, 0, SLIDES - 1].into_iter().enumerate() {
        let path = format!("slides/s{i}.tsx");
        files.insert(
            path.clone(),
            slide(i, &format!("far{n}"), "", "").into_bytes(),
        );
        assert_eq!(same(&mut memo, &files, &[&path]), RELINKED, "slide {i}");
    }
    for i in 0..SLIDES {
        let path = format!("slides/s{i}.tsx");
        files.insert(path.clone(), slide(i, "every", "", "").into_bytes());
        assert_eq!(same(&mut memo, &files, &[&path]), RELINKED, "slide {i}");
    }
}

/// A component every slide calls is made again in each slide.
#[test]
fn a_component_every_slide_calls_is_made_again_in_each() {
    let mut files = deck(
        |i| {
            slide(
                i,
                "text",
                "      <Footer />\n",
                "import Footer from \"../parts/footer\";",
            )
        },
        |i| format!("<Slide{i} />"),
        "{}",
    );
    let footer = "parts/footer.tsx";
    files.insert(footer.into(), FOOTER.as_bytes().to_vec());
    let mut memo = built(&files);
    edit(&mut files, footer, "Footer one", "Footer two");
    assert_eq!(same(&mut memo, &files, &[footer]), RELINKED);
    // Then a letter in one slide, the footer made again in it once more.
    let path = "slides/s20.tsx";
    edit(&mut files, path, "Slide 20 text", "Slide 20 texts");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    edit(&mut files, footer, "Footer two", "Footer three");
    assert_eq!(same(&mut memo, &files, &[footer]), RELINKED);
}

/// An element a module exports, placed as a child in every slide, stands anew in each.
#[test]
fn an_element_placed_in_every_slide_stands_anew_in_each() {
    let mut files = deck(
        |i| {
            slide(
                i,
                "text",
                "      {badge}\n",
                "import badge from \"../parts/badge\";",
            )
        },
        |i| format!("<Slide{i} />"),
        "{}",
    );
    let badge = "parts/badge.tsx";
    files.insert(
        badge.into(),
        b"import { P, R, Shape } from \"@typeslides/components\";\n\nexport default (\n  <Shape key=\"badge\" geometry=\"ellipse\" frame={{ x: \"28cm\", y: \"1cm\", width: \"3cm\", height: \"3cm\" }}>\n    <P><R>New</R></P>\n  </Shape>\n);\n"
            .to_vec(),
    );
    let mut memo = built(&files);
    edit(&mut files, badge, "<R>New</R>", "<R>Newer</R>");
    let ran = same(&mut memo, &files, &[badge]);
    assert_eq!(ran.full, 0);
    let path = "slides/s7.tsx";
    edit(&mut files, path, "Slide 7 text", "Slide 7 texts");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    edit(&mut files, badge, "<R>Newer</R>", "<R>Newest</R>");
    assert_eq!(same(&mut memo, &files, &[badge]).full, 0);
}

/// A component called inside a component, and one whose element another component returns as
/// its own, is made again through the elements holding it.
#[test]
fn a_component_inside_a_component_is_made_again_through_its_holders() {
    let mut files = deck(
        |i| {
            slide(
                i,
                "text",
                "      <Card />\n      <Shape key=\"w\" geometry=\"rect\" frame={{ x: \"12cm\", y: \"12cm\", width: \"8cm\", height: \"3cm\" }}>\n        <P><Wrap /></P>\n      </Shape>\n",
                "import Card from \"../parts/card\";\nimport Wrap from \"../parts/wrap\";",
            )
        },
        |i| format!("<Slide{i} />"),
        "{}",
    );
    files.insert(
        "parts/card.tsx".into(),
        b"import { P, Shape } from \"@typeslides/components\";\nimport Inner from \"./inner\";\n\nexport default function Card() {\n  return (\n    <Shape key=\"card\" geometry=\"rect\" frame={{ x: \"22cm\", y: \"12cm\", width: \"8cm\", height: \"3cm\" }}>\n      <P><Inner /></P>\n    </Shape>\n  );\n}\n"
            .to_vec(),
    );
    files.insert(
        "parts/wrap.tsx".into(),
        b"import Inner from \"./inner\";\n\nexport default function Wrap() {\n  return <Inner />;\n}\n"
            .to_vec(),
    );
    let inner = "parts/inner.tsx";
    files.insert(
        inner.into(),
        b"import { R } from \"@typeslides/components\";\n\nexport default function Inner() {\n  return <R>inner one</R>;\n}\n"
            .to_vec(),
    );
    let mut memo = built(&files);
    edit(&mut files, inner, "inner one", "inner two");
    assert_eq!(same(&mut memo, &files, &[inner]).full, 0);
    let path = "slides/s12.tsx";
    edit(&mut files, path, "Slide 12 text", "Slide 12 texts");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    edit(&mut files, inner, "inner two", "inner three");
    assert_eq!(same(&mut memo, &files, &[inner]).full, 0);
}

/// A slide called with new props by the deck module, then edited: the call the slide's
/// function made with the props before stands in no tree.
#[test]
fn a_slide_called_with_new_props_and_then_edited() {
    let mut files = deck(
        |i| {
            format!(
                "import {{ Slide, Title }} from \"@typeslides/components\";\n\n\
                 export default function Slide{i}(props) {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{i}\">\n      <Title>Slide {i} part {{props.part}} text</Title>\n    </Slide>\n  );\n}}\n"
            )
        },
        |i| format!("<Slide{i} part={{1}} />"),
        "{}",
    );
    let mut memo = built(&files);
    edit(
        &mut files,
        ENTRY,
        "<Slide9 part={1} />",
        "<Slide9 part={2} />",
    );
    assert_eq!(same(&mut memo, &files, &[ENTRY]).full, 0);
    let path = "slides/s9.tsx";
    edit(&mut files, path, " text</Title>", " texts</Title>");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    edit(
        &mut files,
        ENTRY,
        "<Slide9 part={2} />",
        "<Slide9 part={1} />",
    );
    assert_eq!(same(&mut memo, &files, &[ENTRY]).full, 0);
    edit(&mut files, path, " texts</Title>", " text</Title>");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
}

/// Slides in a section of their own, and slides the deck module places by a list it maps.
#[test]
fn slides_in_a_section_and_in_a_mapped_list() {
    let mut files = deck(
        |i| slide(i, "text", "", ""),
        |i| format!("<Slide{i} />"),
        "    <Section name=\"All\">\n{}    </Section>\n",
    );
    let mut memo = built(&files);
    for (n, i) in [5, 33, 5].into_iter().enumerate() {
        let path = format!("slides/s{i}.tsx");
        files.insert(
            path.clone(),
            slide(i, &format!("in{n}"), "", "").into_bytes(),
        );
        assert_eq!(same(&mut memo, &files, &[&path]), RELINKED, "slide {i}");
    }

    let mut files = deck(|i| slide(i, "text", "", ""), |_| String::new(), "{}");
    let list = (0..SLIDES)
        .map(|i| format!("Slide{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    edit(
        &mut files,
        ENTRY,
        "    <CorporateMaster />\n",
        &format!("    <CorporateMaster />\n    {{[{list}].map((S) => <S />)}}\n"),
    );
    let mut memo = built(&files);
    for (n, i) in [2, 38, 2].into_iter().enumerate() {
        let path = format!("slides/s{i}.tsx");
        files.insert(
            path.clone(),
            slide(i, &format!("mapped{n}"), "", "").into_bytes(),
        );
        assert_eq!(same(&mut memo, &files, &[&path]).full, 0, "slide {i}");
    }
}

/// A slide whose function returns a copy its own code made of the element it built: the copy
/// carries no mark, so the edit runs the deck module again.
#[test]
fn a_copy_the_decks_code_made_runs_the_deck_module_again() {
    let mut files = plain_deck();
    let path = "slides/s11.tsx";
    edit(
        &mut files,
        path,
        "  return (\n    <Slide",
        "  const made = (\n    <Slide",
    );
    edit(
        &mut files,
        path,
        "    </Slide>\n  );\n}",
        "    </Slide>\n  );\n  return { ...made };\n}",
    );
    let mut memo = built(&files);
    edit(&mut files, path, "Slide 11 text", "Slide 11 texts");
    assert_eq!(same(&mut memo, &files, &[path]).full, 0);
    let other = "slides/s25.tsx";
    edit(&mut files, other, "Slide 25 text", "Slide 25 texts");
    assert_eq!(same(&mut memo, &files, &[other]).full, 0);
}

/// The deck module edited, then a letter in a slide the deck module's new evaluation kept,
/// then the letter taken back and taken back again.
#[test]
fn the_deck_module_edited_between_letters_and_a_letter_taken_back() {
    let mut files = plain_deck();
    let mut memo = built(&files);
    let path = "slides/s14.tsx";
    edit(&mut files, path, "Slide 14 text", "Slide 14 texts");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    edit(
        &mut files,
        ENTRY,
        "height: \"19.05cm\" }}>",
        "height: \"19.05cm\" }} tags={{ owner: \"finance\" }}>",
    );
    assert_eq!(same(&mut memo, &files, &[ENTRY]).full, 0);
    edit(&mut files, path, "Slide 14 texts", "Slide 14 textss");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    edit(&mut files, path, "Slide 14 textss", "Slide 14 texts");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    edit(&mut files, path, "Slide 14 texts", "Slide 14 textss");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    let far = "slides/s36.tsx";
    edit(&mut files, far, "Slide 36 text", "Slide 36 texts");
    assert_eq!(same(&mut memo, &files, &[far]), RELINKED);
}

/// The places an evaluation tells are the slides it made again: the one a letter went into,
/// all those a component they share stands in, and the section the slide stands in.
#[test]
fn an_edit_tells_the_slides_it_made_again() {
    let letter = |files: &mut Files, memo: &mut Memo, i: usize, word: &str| {
        let held = memo.evaluated().expect("a tree is held").clone();
        let path = format!("slides/s{i}.tsx");
        files.insert(path.clone(), slide(i, word, "", "").into_bytes());
        assert_eq!(same(memo, files, &[&path]), RELINKED);
        told(&held, memo.evaluated().expect("a tree is held"))
    };
    // The deck's master is the root's first child.
    let mut files = plain_deck();
    let mut memo = built(&files);
    for i in [0, 21, SLIDES - 1] {
        assert_eq!(letter(&mut files, &mut memo, i, "typed"), Some(vec![i + 1]));
    }

    let mut files = deck(
        |i| slide(i, "text", "", ""),
        |i| match i {
            0 => "<Section name=\"One\"><Slide0 />".to_string(),
            20 => "</Section><Section name=\"Two\"><Slide20 />".to_string(),
            i if i == SLIDES - 1 => format!("<Slide{i} /></Section>"),
            i => format!("<Slide{i} />"),
        },
        "{}",
    );
    let mut memo = built(&files);
    assert_eq!(letter(&mut files, &mut memo, 3, "typed"), Some(vec![1]));
    assert_eq!(letter(&mut files, &mut memo, 30, "typed"), Some(vec![2]));

    let mut files = deck(
        |i| {
            let (extra, imports) = match i % 2 {
                0 => (
                    "      <Footer />\n",
                    "import Footer from \"../parts/footer\";",
                ),
                _ => ("", ""),
            };
            slide(i, "text", extra, imports)
        },
        |i| format!("<Slide{i} />"),
        "{}",
    );
    let footer = "parts/footer.tsx";
    files.insert(footer.into(), FOOTER.as_bytes().to_vec());
    let mut memo = built(&files);
    let held = memo.evaluated().expect("a tree is held").clone();
    edit(&mut files, footer, "Footer one", "Footer two");
    assert_eq!(same(&mut memo, &files, &[footer]), RELINKED);
    let even: Vec<usize> = (0..SLIDES).step_by(2).map(|i| i + 1).collect();
    assert_eq!(
        told(&held, memo.evaluated().expect("a tree is held")),
        Some(even)
    );
}

/// A component that gives two slides in place of one, then one again: what a component gives
/// as a list is not kept, so no place among the root's children is told and the deck module
/// runs again, until a letter after the component gives one slide.
#[test]
fn a_component_that_gives_two_slides_in_place_of_one() {
    let one = |word: &str| slide(9, word, "", "");
    let two = "import { Slide, Title } from \"@typeslides/components\";\n\n\
               export default function Slide9() {\n  return [\n    \
               <Slide layout=\"title-content\" key=\"s9\"><Title>First</Title></Slide>,\n    \
               <Slide layout=\"title-content\" key=\"s9b\"><Title>Second</Title></Slide>,\n  ];\n}\n";
    let path = "slides/s9.tsx";
    let mut files = plain_deck();
    let mut memo = built(&files);
    files.insert(path.into(), one("typed").into_bytes());
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
    for (module, count) in [
        (two.to_string(), SLIDES + 1),
        (two.replace("Second", "Third"), SLIDES + 1),
        (one("again"), SLIDES),
    ] {
        files.insert(path.into(), module.into_bytes());
        let ran = same(&mut memo, &files, &[path]);
        assert_eq!((ran.full, ran.relinked, ran.told), (0, 0, false));
        let slides = memo.evaluated().map(|e| e.root.children.len());
        assert_eq!(slides, Some(count + 1), "the deck's master and its slides");
    }
    files.insert(path.into(), one("letter").into_bytes());
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
}

/// Edits that build nothing: one that evaluates to the tree held (a comment's text), which the
/// memo then holds in its place, so the letter after it tells its slide; and one that throws,
/// after which the tree is read whole once and the letter after that tells its slide again.
#[test]
fn a_letter_after_an_edit_that_builds_nothing() {
    let mut files = plain_deck();
    let mut memo = built(&files);
    let (path, other) = ("slides/s14.tsx", "slides/s25.tsx");
    edit(
        &mut files,
        other,
        "  return (\n",
        "  // a note\n  return (\n",
    );
    let builds = memo.work().builds;
    same(&mut memo, &files, &[other]);
    assert_eq!(memo.work().builds, builds + 1, "its positions moved");
    edit(&mut files, other, "// a note", "// notes");
    let ran = same(&mut memo, &files, &[other]);
    assert_eq!(ran.full, 0);
    assert_eq!(memo.work().builds, builds + 1, "the tree is the one held");
    edit(&mut files, path, "Slide 14 text", "Slide 14 texts");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);

    let good = files[path].clone();
    edit(
        &mut files,
        path,
        "  return (\n",
        "  throw new Error(\"no slide\");\n  return (\n",
    );
    let changed = Changed::Files(BTreeSet::from([path.to_string()]));
    memo.build(&files, ENTRY, None, &changed)
        .expect_err("the slide throws");
    files.insert(path.into(), good);
    let ran = same(&mut memo, &files, &[path]);
    assert_eq!((ran.full, ran.told), (1, false), "a new engine's tree");
    edit(&mut files, path, "Slide 14 texts", "Slide 14 textss");
    assert_eq!(same(&mut memo, &files, &[path]), RELINKED);
}

/// A component and the element handed to it as a child, both written anew by one edit: the
/// component is made again around what its child gives now, however the two are nested.
#[test]
fn a_component_and_what_it_holds_changed_in_one_edit() {
    let card = |word: &str| {
        format!(
            "import {{ P, R, Shape }} from \"@typeslides/components\";\n\nexport default function Card(props) {{\n  return (\n    <Shape key=\"card\" geometry=\"rect\" frame={{{{ x: \"22cm\", y: \"12cm\", width: \"8cm\", height: \"3cm\" }}}}>\n      <P><R>{word}</R>{{props.children}}</P>\n    </Shape>\n  );\n}}\n"
        )
    };
    let inner = |word: &str| {
        format!(
            "import {{ R }} from \"@typeslides/components\";\n\nexport default function Inner() {{\n  return <R>{word}</R>;\n}}\n"
        )
    };
    let mut files = deck(
        |i| {
            slide(
                i,
                "text",
                "      <Card><Inner /></Card>\n",
                "import Card from \"../parts/card\";\nimport Inner from \"../parts/inner\";",
            )
        },
        |i| format!("<Slide{i} />"),
        "{}",
    );
    let paths = ["parts/card.tsx", "parts/inner.tsx"];
    files.insert(paths[0].into(), card("card one").into_bytes());
    files.insert(paths[1].into(), inner("inner one").into_bytes());
    let mut memo = built(&files);
    for word in ["two", "three"] {
        files.insert(paths[0].into(), card(&format!("card {word}")).into_bytes());
        files.insert(
            paths[1].into(),
            inner(&format!("inner {word}")).into_bytes(),
        );
        assert_eq!(same(&mut memo, &files, &paths).full, 0, "{word}");
    }
    // And each alone after both.
    files.insert(paths[1].into(), inner("inner four").into_bytes());
    assert_eq!(same(&mut memo, &files, &[paths[1]]).full, 0);
    files.insert(paths[0].into(), card("card four").into_bytes());
    assert_eq!(same(&mut memo, &files, &[paths[0]]).full, 0);
}

/// An element a slide's module makes once, outside its function, holding a component edited
/// since: the slide's function, called again with other props, places what the component gives
/// now.
#[test]
fn an_element_a_module_made_once_after_its_component_changed() {
    let mut files = deck(
        |i| {
            format!(
                "import {{ Slide, Title }} from \"@typeslides/components\";\nimport Footer from \"../parts/footer\";\n\nconst foot = <Footer />;\n\n\
                 export default function Slide{i}(props) {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{i}\">\n      <Title>Slide {i} part {{props.part}} text</Title>\n      {{foot}}\n    </Slide>\n  );\n}}\n"
            )
        },
        |i| format!("<Slide{i} part={{1}} />"),
        "{}",
    );
    let footer = "parts/footer.tsx";
    files.insert(footer.into(), FOOTER.as_bytes().to_vec());
    let mut memo = built(&files);
    edit(&mut files, footer, "Footer one", "Footer two");
    assert_eq!(same(&mut memo, &files, &[footer]).full, 0);
    edit(
        &mut files,
        ENTRY,
        "<Slide9 part={1} />",
        "<Slide9 part={2} />",
    );
    assert_eq!(same(&mut memo, &files, &[ENTRY]).full, 0);
    edit(&mut files, footer, "Footer two", "Footer three");
    assert_eq!(same(&mut memo, &files, &[footer]).full, 0);
}

/// One letter follows as many links between the deck's elements in a deck ten times larger: the
/// call made again is reached from the elements its module's component made, never through the
/// lists that hold the slides, at the first letter after the deck is built and at every letter
/// after, in a deck whose slides stand in a section too.
#[test]
fn one_letter_follows_as_many_links_in_a_deck_ten_times_larger() {
    let scanned = |count: usize, wrap: &str| -> Vec<u64> {
        let mut files = deck_of(
            count,
            |i| slide(i, "text", "", ""),
            |i| format!("<Slide{i} />"),
            wrap,
        );
        let mut memo = built(&files);
        let mut out = Vec::new();
        for (n, i) in [count / 2, count / 2, 3, count - 2, count / 2]
            .into_iter()
            .enumerate()
        {
            let path = format!("slides/s{i}.tsx");
            files.insert(
                path.clone(),
                slide(i, &format!("letter{n}"), "", "").into_bytes(),
            );
            let before = memo.work().entries_scanned;
            assert_eq!(same(&mut memo, &files, &[&path]), RELINKED, "slide {i}");
            out.push(memo.work().entries_scanned - before);
        }
        out
    };
    for wrap in ["{}", "    <Section name=\"All\">\n{}    </Section>\n"] {
        assert_eq!(scanned(50, wrap), scanned(500, wrap), "{wrap}");
    }
}

/// Every slide's module edited at once, its build run in steps and let go after a few of them:
/// the build that follows, of the same files, makes what the full build makes, however many
/// steps the one let go had run, and a letter after it is relinked as any letter is.
#[test]
fn an_edit_of_every_slide_let_go_between_its_steps_builds_as_the_full_build() {
    let count = 150;
    let paths: Vec<String> = (0..count).map(|i| format!("slides/s{i}.tsx")).collect();
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    for stop_after in [1, 2, 3, 4, 6] {
        let mut files = deck_of(
            count,
            |i| slide(i, "text", "", ""),
            |i| format!("<Slide{i} />"),
            "{}",
        );
        let mut memo = built(&files);
        for (i, path) in paths.iter().enumerate() {
            files.insert((*path).into(), slide(i, "every", "", "").into_bytes());
        }
        {
            let changed = Changed::Files(paths.iter().map(|p| (*p).to_string()).collect());
            let mut build = pin!(memo.build_stepping(&files, ENTRY, None, &changed));
            for _ in 0..stop_after {
                assert!(
                    step(build.as_mut()).is_none(),
                    "the edit of every slide ends within {stop_after} steps"
                );
            }
        }
        same(&mut memo, &files, &paths);
        let path = paths[75];
        files.insert(path.into(), slide(75, "letter", "", "").into_bytes());
        assert_eq!(
            same(&mut memo, &files, &[path]),
            RELINKED,
            "stopped after {stop_after} steps"
        );
    }
}
