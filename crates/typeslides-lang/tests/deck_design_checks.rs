//! The conformance checks of a deck's own designs (`docs/design/component-model.md`,
//! conformance checks): `validate` reports every design under `components/`, and
//! `apply_edit` refuses an edit that breaks a design it writes.

use std::path::Path;

use typecore_doc::Files;
use typecore_registry::{Code, Diagnostic, SourceEdit};
use typeslides_doc::{ENTRY, read_folder};
use typeslides_lang::{EditRequest, apply_edit, check, deck_design_diagnostics, run};
use typeslides_registry::Registry;

const CONTRACT: &str = r#"{
  "id": "Badge",
  "version": 1,
  "level": "block",
  "summary": "A labelled badge.",
  "gallery": "shape",
  "keywords": [],
  "roles": [{ "name": "label", "kind": "text", "required": true }],
  "defaultDesign": "basic"
}
"#;

const DESIGN: &str = r#"{ "component": "Badge", "id": "basic", "version": 1, "form": { "tree": "basic.tsx" }, "requiresContract": 1 }
"#;

const MODULE: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ label, frame }) {
  return (
    <Shape geometry="ellipse" frame={frame}>
      <P><R>{label}</R></P>
    </Shape>
  );
}
"#;

/// The same design drawing a fixed text in place of its label.
const NO_LABEL: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ frame }) {
  return (
    <Shape geometry="ellipse" frame={frame}>
      <P><R>Badge</R></P>
    </Shape>
  );
}
"#;

/// The same design writing a prop no shape takes.
const NO_SHAPE: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ label, frame }) {
  return (
    <Shape geometry="ellipse" frame={frame} wobble="yes">
      <P><R>{label}</R></P>
    </Shape>
  );
}
"#;

/// The same design filling its shape with a color neither the theme nor a setting gives.
const LITERAL: &str = r##"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ label, frame }) {
  return (
    <Shape geometry="ellipse" frame={frame} fill="#FF0000">
      <P><R>{label}</R></P>
    </Shape>
  );
}
"##;

/// A badge whose contract takes a color as well.
const TINTED: &str = r#"{
  "id": "Badge",
  "version": 1,
  "level": "block",
  "summary": "A labelled badge in a color.",
  "gallery": "shape",
  "keywords": [],
  "roles": [
    { "name": "label", "kind": "text", "required": true },
    { "name": "tint", "kind": "color", "required": true, "type": "Color" }
  ],
  "defaultDesign": "basic"
}
"#;

/// The tinted badge's design filling its shape with the color.
const FILLED: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ label, tint, frame }) {
  return (
    <Shape geometry="ellipse" frame={frame} fill={tint}>
      <P><R>{label}</R></P>
    </Shape>
  );
}
"#;

/// The tinted badge's design writing the color as text.
const SPELLED: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ label, tint, frame }) {
  return (
    <Shape geometry="ellipse" frame={frame}>
      <P><R>{label}</R></P>
      <P><R>{tint}</R></P>
    </Shape>
  );
}
"#;

/// The quarterly deck with the component `Badge` and, when `called`, a slide calling it.
fn deck(module: &str, called: bool) -> Files {
    deck_of(CONTRACT, module, called)
}

/// [`deck`] with the contract `contract`.
fn deck_of(contract: &str, module: &str, called: bool) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    for (path, text) in [
        ("components/index.ts", "export const Badge = \"Badge\";\n"),
        ("components/Badge/component.json", contract),
        ("components/Badge/designs/basic.json", DESIGN),
        ("components/Badge/designs/basic.tsx", module),
    ] {
        files.insert(path.into(), text.as_bytes().to_vec());
    }
    if called {
        files.insert(
            "slides/extra.tsx".into(),
            br#"import { Slide, Title } from "@typeslides/components";
import { Badge } from "../components";

export default function Extra() {
  return (
    <Slide layout="title-content" key="extra">
      <Title>Extra</Title>
      <Badge key="b" frame={{ x: "2cm", y: "5cm", width: "4cm", height: "4cm" }} label="New" />
    </Slide>
  );
}
"#
            .to_vec(),
        );
        let text = String::from_utf8(files["deck.tsx"].clone()).unwrap();
        let text = text
            .replacen(
                "import Summary from \"./slides/summary\";",
                "import Summary from \"./slides/summary\";\nimport Extra from \"./slides/extra\";",
                1,
            )
            .replacen("<Summary />", "<Extra />\n        <Summary />", 1);
        files.insert("deck.tsx".into(), text.into_bytes());
    }
    files
}

fn checks(files: &Files) -> Vec<Diagnostic> {
    let run = run(files, ENTRY, None);
    let tree = run.tree.expect("the deck evaluates");
    deck_design_diagnostics(Registry::shared(), files, &tree, None, "Badge", "basic")
}

#[test]
fn a_design_that_conforms_has_no_finding() {
    let files = deck(MODULE, true);
    assert_eq!(checks(&files), []);
    assert!(check(&files, ENTRY, None).passes());
}

#[test]
fn a_design_that_does_not_draw_a_role_fails_role_missing() {
    // No call draws it, so the deck builds, and validate checks the design all the same.
    let files = deck(NO_LABEL, false);
    let found = checks(&files);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].code, Code::LibraryInvalid);
    assert_eq!(found[0].actual.as_deref(), Some("design-role-missing"));
    assert_eq!(
        found[0].source.as_ref().unwrap().file,
        "components/Badge/designs/basic.json"
    );
    let report = check(&files, ENTRY, None);
    assert!(!report.passes(), "{:#?}", report.diagnostics);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.actual.as_deref() == Some("design-role-missing"))
    );
}

#[test]
fn a_design_writing_a_color_no_setting_gives_fails_color_literal() {
    // The library's designs and a deck's are held to the same checks.
    let found = checks(&deck(LITERAL, false));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].code, Code::LibraryInvalid);
    assert_eq!(found[0].actual.as_deref(), Some("design-color-literal"));
}

#[test]
fn a_design_drawing_a_role_as_another_kind_fails_kind_mismatch() {
    assert_eq!(checks(&deck_of(TINTED, FILLED, false)), []);
    let found = checks(&deck_of(TINTED, SPELLED, false));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].actual.as_deref(), Some("design-kind-mismatch"));
}

#[test]
fn a_design_whose_sample_does_not_build_fails_with_the_builds_code() {
    let files = deck(NO_SHAPE, false);
    let found = checks(&files);
    assert!(
        found.iter().any(|d| d.code == Code::PropUnknown),
        "{found:#?}"
    );
}

/// The edit that makes `path` of `files` hold `text`.
fn rewrite(files: &Files, path: &str, text: &str) -> SourceEdit {
    let old = String::from_utf8(files[path].clone()).unwrap();
    let lines: Vec<&str> = old.split('\n').collect();
    SourceEdit {
        file: path.into(),
        line: 1,
        column: 1,
        end_line: lines.len() as u32,
        end_column: lines.last().map_or(0, |l| l.encode_utf16().count()) as u32 + 1,
        text: text.into(),
        create: false,
        delete: false,
    }
}

#[test]
fn an_edit_that_breaks_a_design_it_writes_is_refused() {
    let files = deck(MODULE, false);
    let path = "components/Badge/designs/basic.tsx";
    let request = EditRequest::source(vec![rewrite(&files, path, NO_LABEL)]);
    let (outcome, kept) = apply_edit(&files, ENTRY, None, &request, None).unwrap();
    assert!(!outcome.accepted, "{outcome:#?}");
    assert!(kept.is_none());
    assert!(
        outcome
            .refused_by
            .iter()
            .any(|d| d.actual.as_deref() == Some("design-role-missing")),
        "{:#?}",
        outcome.refused_by
    );
    // A design already broken does not refuse an edit that leaves it so.
    let broken = deck(NO_LABEL, false);
    let edited = NO_LABEL.replace("ellipse", "rect");
    let request = EditRequest::source(vec![rewrite(&broken, path, &edited)]);
    let (outcome, _) = apply_edit(&broken, ENTRY, None, &request, None).unwrap();
    assert!(outcome.accepted, "{:#?}", outcome.refused_by);
}
