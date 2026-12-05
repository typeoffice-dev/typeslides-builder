//! A slide's ink where its element is written: a content part (`ContentPart`, the schema's
//! `p:contentPart`) inside `AlternateContent`/`Choice requires="p14"`, as the importer writes
//! the ink of a package, added at the end of a slide, given a new frame, or taken out.
//!
//! A content part is found by the deck path of the InkML file its `rId` names, so an edit of
//! one part reaches its element whatever else the slide holds. The elements are the imported
//! profile's (`ContentPart` from the primitives, `AlternateContent` and `Choice` from the
//! preserved module), which a module carrying the import marker may use.

use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::{JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXElementName};
use oxc::span::GetSpan;
use typecore_author::edit::{
    EditError, Patch, fail, import_name, insert_child, parsed, whole_lines,
};
use typeslides_registry::presentation_package;

/// Where a content part stands on its slide, in EMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InkBox {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
}

/// The module the content part's element comes from.
pub const CONTENT_PART_MODULE: &str = concat!(presentation_package!(), "/primitives/shape");
/// The module `AlternateContent` and `Choice` come from.
pub const PRESERVED_MODULE: &str = concat!(presentation_package!(), "/preserved");

/// A content part's element as written: the element, the element that holds it (its
/// `AlternateContent`, or the element itself when it stands alone) and its `xfrm` attribute.
#[derive(Debug, Clone, PartialEq)]
pub struct InkElement {
    pub element: Range<usize>,
    pub outer: Range<usize>,
    pub xfrm: Option<Range<usize>>,
}

/// The `xfrm` prop's value: each length in EMU with its unit, so it reads the same whatever
/// unit the deck's bare numbers are read in.
fn xfrm_value(frame: InkBox) -> String {
    format!(
        "{{{{ off: {{ x: \"{}emu\", y: \"{}emu\" }}, ext: {{ cx: \"{}emu\", cy: \"{}emu\" }} }}}}",
        frame.x, frame.y, frame.cx, frame.cy
    )
}

fn name_of(name: &JSXElementName<'_>, source: &str) -> String {
    source[name.span().start as usize..name.span().end as usize].to_string()
}

/// The content part of `source` (the module at deck path `path`) whose `rId` names `asset`.
pub fn find_ink(path: &str, source: &str, asset: &str) -> Result<Option<InkElement>, EditError> {
    parsed(path, source, |_, semantic| {
        let nodes = semantic.nodes();
        for node in nodes.iter() {
            let AstKind::JSXElement(e) = node.kind() else {
                continue;
            };
            let opening = &e.opening_element;
            let name = name_of(&opening.name, source);
            if name != "ContentPart" && !name.ends_with(".ContentPart") {
                continue;
            }
            let mut names_asset = false;
            let mut xfrm = None;
            for item in &opening.attributes {
                let JSXAttributeItem::Attribute(a) = item else {
                    continue;
                };
                let JSXAttributeName::Identifier(id) = &a.name else {
                    continue;
                };
                match id.name.as_str() {
                    "rId" => {
                        if let Some(JSXAttributeValue::StringLiteral(s)) = &a.value {
                            names_asset = s.value == asset;
                        }
                    }
                    "xfrm" => xfrm = Some(a.span.start as usize..a.span.end as usize),
                    _ => {}
                }
            }
            if !names_asset {
                continue;
            }
            let element = e.span.start as usize..e.span.end as usize;
            // `AlternateContent > Choice > ContentPart` is taken out as a whole.
            let mut outer = element.clone();
            let choice = nodes.parent_node(node.id());
            if let AstKind::JSXElement(c) = choice.kind()
                && name_of(&c.opening_element.name, source).ends_with("Choice")
                && let AstKind::JSXElement(alt) = nodes.parent_node(choice.id()).kind()
                && name_of(&alt.opening_element.name, source).ends_with("AlternateContent")
            {
                outer = alt.span.start as usize..alt.span.end as usize;
            }
            return Some(InkElement {
                element,
                outer,
                xfrm,
            });
        }
        None
    })
}

fn apply(text: &str, patch: &Patch) -> String {
    let mut out = text.to_string();
    out.replace_range(patch.range.clone(), &patch.text);
    out
}

/// The patches that add a content part naming the InkML file `asset` at `frame` as the last
/// child of the slide element of `source` starting at `slide_start`, with the shape
/// identifier `shape`, and the imports its elements need, each to apply to the text the ones
/// before it leave.
/// What a content part's `Choice` requires: `p14`, and `aink` too for ink drawn with an ink
/// effect, as PowerPoint 16.114 writes its pencil (`testing/powerpoint-probes/ink-brushes`).
fn requires(effects: bool) -> &'static str {
    match effects {
        true => "p14 aink",
        false => "p14",
    }
}

pub fn add_ink(
    path: &str,
    source: &str,
    slide_start: usize,
    asset: &str,
    frame: InkBox,
    shape: u64,
    effects: bool,
) -> Result<Vec<Patch>, EditError> {
    if asset.contains('"') || asset.contains('\\') {
        return fail(format!(
            "{asset}: not a deck path a string holds as written"
        ));
    }
    let element = format!(
        "<AlternateContent>\n  <Choice requires=\"{}\">\n    <ContentPart key=\"ink-{shape}\" bwMode=\"auto\" nvContentPartPr={{{{ cNvContentPartPr: true, cNvPr: {{ id: {shape}, name: \"Ink {}\" }} }}}} rId=\"{asset}\" xfrm={} />\n  </Choice>\n</AlternateContent>",
        requires(effects),
        shape.saturating_sub(1),
        xfrm_value(frame)
    );
    let inserted = insert_child(path, source, slide_start, None, &element)?;
    let mut text = apply(source, &inserted);
    let mut patches = vec![inserted];
    let same = |want: &'static str| move |s: &str| s == want;
    for (name, module) in [
        ("AlternateContent", PRESERVED_MODULE),
        ("Choice", PRESERVED_MODULE),
        ("ContentPart", CONTENT_PART_MODULE),
    ] {
        if let Some(p) = import_name(path, &text, name, module, &same(module))? {
            text = apply(&text, &p);
            patches.push(p);
        }
    }
    Ok(patches)
}

/// `patches` applied to `text` in order.
pub fn applied(text: &str, patches: &[Patch]) -> String {
    patches.iter().fold(text.to_string(), |t, p| apply(&t, p))
}

/// The patch that gives the content part of `source` naming `asset` the frame `frame`.
pub fn move_ink(path: &str, source: &str, asset: &str, frame: InkBox) -> Result<Patch, EditError> {
    let Some(found) = find_ink(path, source, asset)? else {
        return fail(format!("{path}: no content part names {asset}"));
    };
    let value = format!("xfrm={}", xfrm_value(frame));
    Ok(match found.xfrm {
        Some(range) => Patch::new(path, range, value),
        None => {
            // After the tag name.
            let name_end = source[found.element.clone()]
                .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
                .map_or(found.element.start, |i| found.element.start + i);
            Patch::insert(path, name_end, format!(" {value}"))
        }
    })
}

/// The patch that takes out the content part of `source` naming `asset`, with the
/// `AlternateContent` that holds it and the lines it stood on alone.
pub fn remove_ink(path: &str, source: &str, asset: &str) -> Result<Patch, EditError> {
    let Some(found) = find_ink(path, source, asset)? else {
        return fail(format!("{path}: no content part names {asset}"));
    };
    Ok(Patch::new(path, whole_lines(source, &found.outer), ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLIDE: &str = r#"import { Slide } from "@typeslides/components";
import { AlternateContent, Choice, Fallback } from "@typeslides/components/preserved";
import { ContentPart } from "@typeslides/components/primitives/shape";

export default (
  <Slide key="slide2" layout="slideLayout1">
    <AlternateContent>
      <Choice requires="p14">
        <ContentPart key="ink-2" bwMode="auto" rId="ink/ink2.xml" xfrm={{ ext: { cx: "1pt", cy: "2pt" }, off: { x: "60pt", y: "60pt" } }} />
      </Choice>
      <Fallback />
    </AlternateContent>
  </Slide>
);
"#;

    const FRAME: InkBox = InkBox {
        x: 2_540_160,
        y: 2_540_160,
        cx: 7_620_120,
        cy: 1_185_480,
    };

    #[test]
    fn a_part_is_found_by_its_file_with_its_alternate_content() {
        let found = find_ink("slides/s.tsx", SLIDE, "ink/ink2.xml")
            .unwrap()
            .unwrap();
        assert!(SLIDE[found.outer.clone()].starts_with("<AlternateContent>"));
        assert!(SLIDE[found.element.clone()].starts_with("<ContentPart"));
        assert!(SLIDE[found.xfrm.unwrap()].starts_with("xfrm={{"));
        assert!(
            find_ink("slides/s.tsx", SLIDE, "ink/ink3.xml")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_removed_part_leaves_the_slide_as_it_was_written_around_it() {
        let p = remove_ink("slides/s.tsx", SLIDE, "ink/ink2.xml").unwrap();
        let out = apply(SLIDE, &p);
        assert!(
            out.contains("  <Slide key=\"slide2\" layout=\"slideLayout1\">\n  </Slide>"),
            "{out}"
        );
    }

    #[test]
    fn a_moved_part_takes_its_frame_in_emu() {
        let p = move_ink("slides/s.tsx", SLIDE, "ink/ink2.xml", FRAME).unwrap();
        let out = apply(SLIDE, &p);
        assert!(out.contains(r#"xfrm={{ off: { x: "2540160emu", y: "2540160emu" }, ext: { cx: "7620120emu", cy: "1185480emu" } }}"#));
    }

    #[test]
    fn an_added_part_goes_last_with_the_imports_it_needs() {
        let bare = "import { Slide } from \"@typeslides/components\";\n\nexport default (\n  <Slide key=\"s\">\n    <Shape key=\"a\" />\n  </Slide>\n);\n";
        let p = add_ink(
            "slides/s.tsx",
            bare,
            bare.find("<Slide").unwrap(),
            "ink/ink1.xml",
            FRAME,
            3,
            false,
        )
        .unwrap();
        let out = applied(bare, &p);
        assert!(
            out.contains(
                "import { AlternateContent, Choice } from \"@typeslides/components/preserved\";"
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "import { ContentPart } from \"@typeslides/components/primitives/shape\";"
            )
        );
        assert!(out.contains("    <Shape key=\"a\" />\n    <AlternateContent>\n      <Choice requires=\"p14\">\n        <ContentPart key=\"ink-3\""), "{out}");
        let found = find_ink("slides/s.tsx", &out, "ink/ink1.xml")
            .unwrap()
            .unwrap();
        // Taking it out again writes the slide as it was, the imports aside.
        let back = apply(
            &out,
            &remove_ink("slides/s.tsx", &out, "ink/ink1.xml").unwrap(),
        );
        assert!(
            back.ends_with("  <Slide key=\"s\">\n    <Shape key=\"a\" />\n  </Slide>\n);\n"),
            "{back}"
        );
        assert!(out[found.outer].ends_with("</AlternateContent>"));
        // A slide that imports them already takes no new import.
        let again = add_ink(
            "slides/s.tsx",
            SLIDE,
            SLIDE.find("<Slide").unwrap(),
            "ink/ink9.xml",
            FRAME,
            9,
            true,
        )
        .unwrap();
        assert_eq!(again.len(), 1);
        // Ink drawn with an effect requires the ink effects too.
        assert!(
            applied(SLIDE, &again).contains("<Choice requires=\"p14 aink\">"),
            "{}",
            applied(SLIDE, &again)
        );
        assert!(!applied(SLIDE, &again).contains("import { Choice }"));
    }
}
