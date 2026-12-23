//! A deck of one slide built twice: as a version had it, and as it is now.

use std::path::Path;

use typecore_doc::{Built, Files};
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{DeckDiff, ENTRY, SlideDiff, SourceEdit, read_folder};
use typeslides_lang::{
    BuildSources, ElementChanges, Revival, built, deck_diff_of, element_changes, revival, run,
};

use super::applied;

pub const PLAN: &str = "slides/plan.tsx";
pub const STYLES: &str = "styles.ts";
pub const LOGO: &str = "img/logo.png";

pub const SLIDE: &str = r##"import { Box, Group, P, Picture, R, Shape, Slide, TextBox, Title } from "@typeslides/components";
import { brand } from "../styles";

const CARDS = [
  { key: "one", label: "가", x: "1cm" },
  { key: "two", label: "나", x: "6cm" },
];

export default function Plan() {
  return (
    <Slide layout="title-content" key="plan">
      <Title key="title">계획</Title>
      <Shape key="box" geometry="rect" fill="#1F4E79" frame={{ x: "1cm", y: "4cm", width: "4cm", height: "2cm" }} />
      <Shape key="toned" geometry="rect" fill={brand.tone} frame={{ x: "6cm", y: "4cm", width: "4cm", height: "2cm" }} />
      <Shape
        key="shaded"
        geometry="rect"
        fill={{ scheme: "accent1", lumMod: "75%" }}
        frame={{ x: "11cm", y: "4cm", width: "4cm", height: "2cm" }}
      />
      <TextBox key="note" fill={brand.tone} frame={{ x: "1cm", y: "7cm", width: "10cm", height: "4cm" }}>
        <P>매출 <R bold>12%</R> 증가</P>
        <P>신규 고객</P>
      </TextBox>
      {CARDS.map((card) => (
        <TextBox key={card.key} frame={{ x: card.x, y: "12cm", width: "4cm", height: "2cm" }}>{card.label}</TextBox>
      ))}
      <Group key="pair" frame={{ x: "12cm", y: "7cm", width: "8cm", height: "4cm" }}>
        <Shape key="left" geometry="ellipse" fill="#112233" frame={{ x: "12cm", y: "7cm", width: "3cm", height: "3cm" }} />
        <Shape key="right" geometry="ellipse" fill="#445566" frame={{ x: "17cm", y: "7cm", width: "3cm", height: "3cm" }} />
      </Group>
      <Picture key="logo" src="img/logo.png" descr="로고" frame={{ x: "22cm", y: "4cm", width: "3cm", height: "3cm" }} />
      <Box key="row" position="absolute" inset="15cm auto auto 1cm" width="20cm" height="2cm" flexDirection="row" gap="1cm">
        <Shape key="first" geometry="rect" fill="#778899" width="3cm" height="2cm" />
        <Shape key="second" geometry="rect" fill="#99AABB" width="3cm" height="2cm" />
      </Box>
    </Slide>
  );
}
"##;

/// The deck one slide of which every test changes.
pub fn deck() -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    assert!(files.contains_key(LOGO));
    files.insert(PLAN.into(), SLIDE.into());
    files.insert(
        STYLES.into(),
        "export const brand = {\n  tone: \"#ED7D31\",\n};\n".into(),
    );
    files.insert(
        ENTRY.into(),
        r#"import { Presentation } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Plan from "./slides/plan";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Plan />
  </Presentation>
);
"#
        .into(),
    );
    files
}

pub fn text<'f>(files: &'f Files, file: &str) -> &'f str {
    str::from_utf8(&files[file]).expect("UTF-8")
}

pub fn edited(files: &Files, file: &str, from: &str, to: &str) -> Files {
    let mut out = files.clone();
    let source = text(files, file);
    assert_eq!(source.matches(from).count(), 1, "{from:?} in {file}");
    out.insert(file.into(), source.replacen(from, to, 1).into());
    out
}

/// A deck built, with what it was built from.
pub struct Deck {
    pub files: Files,
    pub built: Built,
    pub tree: Node,
}

impl Deck {
    pub fn new(files: Files) -> Deck {
        let (built, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
        Deck { files, built, tree }
    }

    pub fn sources(&self) -> BuildSources<'_> {
        BuildSources {
            files: &self.files,
            built: &self.built,
            tree: &self.tree,
        }
    }

    /// The node of the slide keyed `key`: a master has elements of the same keys.
    pub fn keyed(&self, key: &str) -> &Node {
        fn find<'n>(node: &'n Node, key: &str) -> Option<&'n Node> {
            if node.key.as_deref() == Some(key) {
                return Some(node);
            }
            node.children.iter().find_map(|child| match child {
                Child::Node(node) => find(node, key),
                Child::Text(_) => None,
            })
        }
        find(&self.tree, "plan")
            .and_then(|slide| find(slide, key))
            .unwrap_or_else(|| panic!("no node of the slide is keyed {key}"))
    }

    pub fn prop(&self, key: &str, name: &str) -> Option<&Prop> {
        self.keyed(key).props.get(name)
    }

    /// This deck after `edits`.
    pub fn after(&self, edits: &[SourceEdit]) -> Deck {
        Deck::new(applied(&self.files, edits))
    }
}

/// Two builds of a deck: as a version had it, and as it is now.
pub struct Two {
    pub then: Deck,
    pub now: Deck,
}

impl Two {
    pub fn new(then: Files, now: Files) -> Two {
        Two {
            then: Deck::new(then),
            now: Deck::new(now),
        }
    }

    pub fn diff(&self) -> DeckDiff {
        deck_diff_of(&self.then.built, &self.now.sources())
    }

    pub fn slide(&self) -> SlideDiff {
        let mut diff = self.diff();
        assert_eq!(diff.slides.len(), 1, "{diff:#?}");
        diff.slides.remove(0)
    }

    /// What the element keyed `key` has otherwise.
    pub fn changes(&self, key: &str) -> ElementChanges {
        let element = self.now.keyed(key).path.to_string();
        element_changes(
            &self.now.sources(),
            &self.then.sources(),
            &self.slide(),
            &element,
        )
        .unwrap_or_else(|| panic!("{key} is not told changed"))
    }

    /// What brings back the element of the version keyed `key`.
    pub fn revival(&self, key: &str) -> Revival {
        let element = self.then.keyed(key).path.to_string();
        revival(&self.now.sources(), &self.then.sources(), "plan", &element)
            .unwrap_or_else(|e| panic!("{key} does not come back: {e}"))
    }
}
