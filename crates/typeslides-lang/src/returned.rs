//! A PPTX that came back from PowerPoint as edits of the deck it was exported from
//! (`docs/design/deck-inputs.md`, 「돌아온 PPTX의 대응」). The returned package is imported
//! against the deck (`typeslides_doc::import_against`), so its slides and elements take the
//! keys the deck gave them, and built; its difference from the deck is then written into the
//! deck's sources: a changed field into the literal the deck's value was written as, a shape
//! PowerPoint added as its imported TSX at the end of its slide, an element it took out as the
//! element taken out. The files an added element reads (a picture) are named beside the edits, by
//! the paths they take in the deck.

use std::collections::BTreeMap;
use std::{iter, mem, slice, str};

use schemars::JsonSchema;
use serde::Serialize;
use typecore_author::edit::{is_child, lifted};
use typecore_author::{element_at, offset};
use typecore_doc::{Difference, Files, ValueOrigin};
use typecore_registry::layout::{BOX, is_item_prop};
use typecore_registry::{Child, Node, Prop};
use typeslides_author::print_element;
use typeslides_doc::{
    DeckModel, ElementName, EmuBox, SlideChange, computed_frames, deck_diff, element_frame,
};
use typeslides_registry::Registry;

use crate::ast::SLIDES_LANG;
use crate::build_diff::{BuildSources, field_edit};
use typecore_lang::ast::{AstEdit, Target, lower, node_at};
use typecore_lang::{AuthoringUnit, QueryError, authoring_unit, edited};

/// Why a difference of the returned PPTX is not written into the deck's sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Unmappable {
    /// The deck computes the value: an expression, the deck structure, several literals.
    Computed,
    /// The deck reads the value from a data file.
    DataReference,
    /// The layout places the element: its position and size come from its `Box` or item
    /// props.
    LayoutPlaced,
    /// The value lies inside an element the sources hold as preserved XML.
    Preserved,
    /// No authoring component writes the field, or the difference is not one of a field
    /// (an order, a slide).
    Unsupported,
}

impl Unmappable {
    fn of(origin: &ValueOrigin) -> Self {
        match origin {
            ValueOrigin::Data { .. } => Unmappable::DataReference,
            ValueOrigin::LayoutPlaced => Unmappable::LayoutPlaced,
            ValueOrigin::Preserved => Unmappable::Preserved,
            ValueOrigin::Computed => Unmappable::Computed,
            ValueOrigin::Literal { .. }
            | ValueOrigin::Variant { .. }
            | ValueOrigin::Unsupported => Unmappable::Unsupported,
        }
    }
}

/// A difference of the returned PPTX left out of the edits.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Unmapped {
    /// The slide's key.
    pub slide: String,
    /// The element, as the deck has it; none for a difference of the slide.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<ElementName>,
    /// The field, with the deck's value and the returned value; none for an element's or a
    /// slide's difference as a whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<Difference>,
    pub reason: Unmappable,
    /// For a layout-placed element, the edits that take it out of its layout and put it
    /// where the returned PPTX has it, for the author to choose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggested: Vec<AstEdit>,
}

/// The returned PPTX as edits of the deck.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PptxChanges {
    /// The edits that make the deck hold what the returned PPTX holds.
    pub edits: Vec<AstEdit>,
    /// What the edits leave out, with why.
    pub unmappable: Vec<Unmapped>,
    /// The files the added elements read that the deck does not have: the path each takes in the
    /// deck, as the edits name it, and its path in the returned PPTX's import.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
}

/// The difference from `now` to `returned` (the returned PPTX imported against `now` and
/// built) as edits of `now`'s sources: each changed field of an element both have writes the
/// returned value into the literal `now`'s value was written as; each element only `returned`
/// has goes at the end of its slide as its imported TSX; each element only `now` has is taken
/// out. What cannot be written so is returned with its reason, an element whose edit `now`'s
/// sources refuse (one a list or a component writes) among it; a layout-placed element's
/// position and size come with the edits that take it out of its layout.
pub fn pptx_changes(
    now: &BuildSources<'_>,
    returned: &BuildSources<'_>,
) -> Result<PptxChanges, QueryError> {
    // From the returned deck to the deck now, so each field's origin is the deck's literal
    // and `left` the returned value.
    let diff = deck_diff(returned.built, now.built);
    let unit = authoring_unit(now.tree);
    let mut out = PptxChanges {
        edits: Vec::new(),
        unmappable: Vec::new(),
        files: BTreeMap::new(),
    };
    let lowers = |edit: &AstEdit| {
        lower(
            &SLIDES_LANG,
            now.files,
            Some(now.tree),
            slice::from_ref(edit),
        )
        .is_ok()
    };
    let whole = |slide: &str, element: Option<ElementName>| Unmapped {
        slide: slide.to_string(),
        element,
        field: None,
        reason: Unmappable::Unsupported,
        suggested: Vec::new(),
    };
    if diff.order.is_some() {
        out.unmappable.push(whole("", None));
    }
    let deck_model = DeckModel::of(now.built);
    let returned_model = DeckModel::of(returned.built);
    for slide in &diff.slides {
        if slide.change != SlideChange::Changed {
            out.unmappable.push(whole(&slide.slide, None));
            continue;
        }
        let (Some(index), Some(back)) = (
            deck_model
                .deck
                .slides
                .iter()
                .position(|s| s.key == slide.slide),
            returned_model
                .deck
                .slides
                .iter()
                .position(|s| s.key == slide.slide),
        ) else {
            continue;
        };
        let placed = computed_frames(now.built, index);
        let slide_path = now
            .built
            .sites
            .units
            .get(index)
            .and_then(|s| Some(s.element.as_ref()?.path.to_string()));
        for e in &slide.changed {
            let laid = placed.contains(&e.after.location);
            if e.moved.is_some() {
                out.unmappable
                    .push(whole(&slide.slide, Some(e.after.clone())));
            }
            let mut frame_kept = false;
            for f in &e.fields {
                match field_edit(now, &e.after, laid, &f.difference, &f.difference.left) {
                    Ok(edit) => {
                        if !out.edits.contains(&edit) {
                            out.edits.push(edit);
                        }
                    }
                    Err(origin) => {
                        let reason = Unmappable::of(&origin);
                        // One suggestion per element, however many of its frame's fields moved.
                        let suggested = if reason == Unmappable::LayoutPlaced && !frame_kept {
                            frame_kept = true;
                            out_of_layout(now, slide_path.as_deref(), &e.after, unit, || {
                                element_frame(returned_model, back, &e.before.location)
                            })
                        } else {
                            Vec::new()
                        };
                        out.unmappable.push(Unmapped {
                            slide: slide.slide.clone(),
                            element: Some(e.after.clone()),
                            field: Some(f.difference.clone()),
                            reason,
                            suggested,
                        });
                    }
                }
            }
        }
        // Only the deck has it: PowerPoint took it out.
        for e in &slide.added {
            let edit = removable(now, index, &slide.added, e).map(|path| AstEdit::Remove {
                target: Target::Path { element: path },
            });
            match edit.filter(|edit| out.edits.contains(edit) || lowers(edit)) {
                Some(edit) if out.edits.contains(&edit) => {}
                Some(edit) => out.edits.push(edit),
                None => out.unmappable.push(whole(&slide.slide, Some(e.clone()))),
            }
        }
        // Only the returned PPTX has it: PowerPoint added it.
        for e in &slide.removed {
            let added = imported_tsx(returned, now.files, &out.files, e).ok();
            let added = added.zip(slide_path.clone()).map(|((tsx, files), path)| {
                let target = Target::Path { element: path };
                (AstEdit::Append { target, tsx }, files)
            });
            match added.filter(|(edit, _)| lowers(edit)) {
                Some((edit, files)) => {
                    out.edits.push(edit);
                    out.files.extend(files);
                }
                None => out.unmappable.push(whole(&slide.slide, Some(e.clone()))),
            }
        }
        for f in &slide.fields {
            let Some(path) = &slide_path else { continue };
            let name = ElementName {
                key: None,
                id: None,
                element: Some(path.clone()),
                source: None,
                component: "Slide".into(),
                location: Vec::new(),
            };
            match field_edit(now, &name, false, &f.difference, &f.difference.left) {
                Ok(edit) => out.edits.push(edit),
                Err(origin) => out.unmappable.push(Unmapped {
                    slide: slide.slide.clone(),
                    element: None,
                    field: Some(f.difference.clone()),
                    reason: Unmappable::of(&origin),
                    suggested: Vec::new(),
                }),
            }
        }
    }
    Ok(out)
}

/// The element path of an element of the deck PowerPoint took out, when taking out its node
/// takes out no element PowerPoint kept: every element of the slide the same node wrote (the
/// elements of one library call) is among those taken out.
fn removable(
    now: &BuildSources<'_>,
    slide: usize,
    gone: &[ElementName],
    e: &ElementName,
) -> Option<String> {
    let path = e.element.clone()?;
    node_at(now.tree, &path)?;
    now.built
        .sites
        .unit_run(slide)
        .iter()
        .filter(|s| {
            s.site
                .element
                .as_ref()
                .is_some_and(|x| x.path.to_string() == path)
        })
        .all(|s| gone.iter().any(|g| g.location == s.location))
        .then_some(path)
}

/// An element PowerPoint added, as the basic component TSX an import writes of it: the
/// returned import's node with the registry defaults left out (R1), its numbers in units (R3),
/// its schema props as the conveniences that write them (R2) and its shape number and creation
/// ID left to the registry, so an authored module takes it. With it the files it reads that the
/// deck, whose files are `held`, is to be given beside those `taken` for others already
/// ([`PptxChanges::files`]).
fn imported_tsx(
    returned: &BuildSources<'_>,
    held: &Files,
    taken: &BTreeMap<String, String>,
    e: &ElementName,
) -> Result<(String, BTreeMap<String, String>), QueryError> {
    let missing = || QueryError::edit(format!("{} has no source", e.component));
    let path = e.element.as_deref().ok_or_else(missing)?;
    let mut node = node_at(returned.tree, path).ok_or_else(missing)?.clone();
    let registry = Registry::shared();
    let steps: [fn(&Registry, &Node) -> Option<Node>; 4] = [
        Registry::omit_defaults,
        Registry::print_units,
        Registry::fold_element,
        Registry::drop_shape_id,
    ];
    for step in steps {
        if let Some(next) = step(registry, &node) {
            node = next;
        }
    }
    let brought = brought(&mut node, returned.files, held, taken);
    Ok((print_element(&node), brought))
}

/// Has `node`, an element of the import whose files are `back`, name the files it reads by the paths
/// they take in the deck whose files are `held`: a file it holds under the same path stays, another
/// takes that path or the first numbered one that is free of the deck's files and of those `taken`
/// for others. The files the deck is to be given, by their paths there.
fn brought(
    node: &mut Node,
    back: &Files,
    held: &Files,
    taken: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut brought = BTreeMap::new();
    rename(node, &mut |value| {
        let Some(bytes) = back.get(value.as_str()) else {
            return;
        };
        if held.get(value.as_str()) == Some(bytes) {
            return;
        }
        let free = |path: &String| match taken.get(path).or_else(|| brought.get(path)) {
            Some(from) => from == value,
            None => !held.contains_key(path.as_str()),
        };
        let Some(path) = numbered(value).find(free) else {
            return;
        };
        let from = mem::replace(value, path.clone());
        brought.insert(path, from);
    });
    brought
}

/// `path`, then `path` with a number before its extension, counted from 2.
fn numbered(path: &str) -> impl Iterator<Item = String> {
    let name = path.rfind('/').map_or(0, |at| at + 1);
    let dot = path[name..].rfind('.').filter(|at| *at > 0);
    let (stem, extension) = path.split_at(dot.map_or(path.len(), |at| name + at));
    let rest = (2..).map(move |n: u32| format!("{stem}-{n}{extension}"));
    iter::once(path.to_owned()).chain(rest)
}

/// Hands each string among the props of `node` and of the elements under it to `names`.
fn rename(node: &mut Node, names: &mut impl FnMut(&mut String)) {
    fn each(prop: &mut Prop, names: &mut impl FnMut(&mut String)) {
        match prop {
            Prop::String(value) => names(value),
            Prop::List(items) => items.iter_mut().for_each(|item| each(item, names)),
            Prop::Object(fields) => fields.values_mut().for_each(|field| each(field, names)),
            Prop::Null | Prop::Bool(_) | Prop::Number(_) => {}
        }
    }
    for prop in node.props.values_mut() {
        each(prop, names);
    }
    for child in &mut node.children {
        if let Child::Node(child) = child {
            rename(child, names);
        }
    }
}

/// The edits that take a layout-placed element out of its layout and put it at `frame`: out of
/// the `Box` it stands in to its slide, its item props taken off and its `frame` given.
fn out_of_layout(
    now: &BuildSources<'_>,
    slide: Option<&str>,
    e: &ElementName,
    unit: AuthoringUnit,
    frame: impl FnOnce() -> Option<EmuBox>,
) -> Vec<AstEdit> {
    let (Some(path), Some(slide), Some(frame)) = (e.element.as_deref(), slide, frame()) else {
        return Vec::new();
    };
    let Some(node) = node_at(now.tree, path) else {
        return Vec::new();
    };
    let target = || Target::Path {
        element: path.to_string(),
    };
    let props = node.props.keys().filter(|p| is_item_prop(p));
    let mut edits: Vec<AstEdit> = props
        .map(|prop| AstEdit::RemoveProp {
            target: target(),
            prop: prop.clone(),
        })
        .collect();
    let length = |emu: i64| format!("\"{}{}\"", unit.of(emu), unit.as_str());
    edits.push(AstEdit::SetProp {
        target: target(),
        prop: "frame".into(),
        value: format!(
            "{{ x: {}, y: {}, width: {}, height: {} }}",
            length(frame.x),
            length(frame.y),
            length(frame.w),
            length(frame.h)
        ),
    });
    if !in_box(now.tree, path) {
        return edits;
    }
    // It leaves its `Box` with what changes of it, so that all of it is made at once.
    let Some(tsx) = written_with(now, node, &edits) else {
        return Vec::new();
    };
    let target_slide = Target::Path {
        element: slide.to_string(),
    };
    vec![
        AstEdit::Remove { target: target() },
        AstEdit::Insert {
            target: target_slide,
            index: None,
            tsx,
        },
    ]
}

/// The TSX `node` is written as once `edits`, all of them of it alone, are made; none where its
/// source refuses one, or holds it otherwise than as a child of another element, so that it
/// cannot be taken out as it is.
fn written_with(now: &BuildSources<'_>, node: &Node, edits: &[AstEdit]) -> Option<String> {
    let at = node.source.as_ref()?;
    let text = str::from_utf8(now.files.get(&at.file)?).ok()?;
    let start = offset(text, at.line, at.column)?;
    if !is_child(&at.file, text, start).ok()? {
        return None;
    }
    let lowered = lower(&SLIDES_LANG, now.files, Some(now.tree), edits).ok()?;
    let (files, _) = edited(now.files, &lowered).ok()?;
    let text = str::from_utf8(files.get(&at.file)?).ok()?;
    let written = element_at(&at.file, text, at).ok()??;
    Some(lifted(text, &written.range))
}

/// Whether the node at `path` stands in a `Box`.
fn in_box(tree: &Node, path: &str) -> bool {
    fn walk(node: &Node, path: &str, boxed: bool) -> Option<bool> {
        if node.path.to_string() == path {
            return Some(boxed);
        }
        let boxed = boxed || node.component == BOX;
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => walk(n, path, boxed),
            Child::Text(_) => None,
        })
    }
    walk(tree, path, false).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read as _, Write as _};
    use std::path::Path;
    use std::str;

    use typecore_doc::Built;
    use typeslides_doc::{
        ENTRY, ImportForm, ImportOptions, deck_diff, import_against, read_folder, write_pptx,
    };

    use super::*;
    use crate::{built, run};
    use typecore_lang::ast::support::apply;

    /// The example master's deck with one slide: a keyed text box, a shape the edit takes
    /// out, two text boxes a `Box` places, and a text two boxes share through a constant.
    fn deck() -> Files {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
        let mut files: Files = read_folder(&package.join("catalog/examples/_shared"))
            .expect("the master")
            .into_iter()
            .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
            .collect();
        files.insert(
            ENTRY.into(),
            b"import { Box, Presentation, Shape, Slide, TextBox } from \"@typeslides/components\";\nimport { ExampleMaster } from \"./_shared/master\";\n\nconst shared = \"Twice\";\n\nexport default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <ExampleMaster />\n    <Slide layout=\"blank\" key=\"only\">\n      <TextBox key=\"note\" frame={{ x: \"2cm\", y: \"1cm\", width: \"8cm\", height: \"2cm\" }}>Hello</TextBox>\n      <Shape geometry=\"rect\" descr=\"drop me\" frame={{ x: \"12cm\", y: \"1cm\", width: \"2cm\", height: \"2cm\" }} />\n      <Box key=\"row\" position=\"absolute\" inset=\"6cm auto auto 2cm\" width=\"20cm\" height=\"3cm\" flexDirection=\"row\" gap=\"1cm\">\n        <TextBox key=\"a\" width=\"9cm\" height=\"3cm\">Left</TextBox>\n        <TextBox key=\"b\" width=\"9cm\" height=\"3cm\">Right</TextBox>\n      </Box>\n      <TextBox key=\"one\" frame={{ x: \"2cm\", y: \"11cm\", width: \"8cm\", height: \"2cm\" }}>{shared}</TextBox>\n      <TextBox key=\"two\" frame={{ x: \"12cm\", y: \"11cm\", width: \"8cm\", height: \"2cm\" }}>{shared}</TextBox>\n    </Slide>\n  </Presentation>\n);\n".to_vec(),
        );
        files
    }

    /// `pptx` with `edit` applied to its first slide's XML, as PowerPoint would save it.
    fn saved(pptx: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
        let mut zip = zip::ZipArchive::new(Cursor::new(pptx.to_vec())).unwrap();
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).unwrap();
            let name = f.name().unwrap().into_owned();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name == "ppt/slides/slide1.xml" {
                data = edit(&String::from_utf8(data).unwrap()).into_bytes();
            }
            out.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(&data).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    /// The `<p:sp>` element of `xml` holding `needle`, taken out.
    fn without_shape(xml: &str, needle: &str) -> String {
        let at = xml.find(needle).expect("the shape");
        let start = xml[..at].rfind("<p:sp>").expect("its start");
        let end = at + xml[at..].find("</p:sp>").expect("its end") + "</p:sp>".len();
        format!("{}{}", &xml[..start], &xml[end..])
    }

    /// Applies `edits` to `files`, file by file.
    fn applied(files: &Files, tree: &Node, edits: &[AstEdit]) -> Files {
        let lowered = lower(&SLIDES_LANG, files, Some(tree), edits).expect("the edits lower");
        let mut by_file: BTreeMap<String, Vec<_>> = BTreeMap::new();
        for e in lowered {
            by_file.entry(e.file.clone()).or_default().push(e);
        }
        let mut out = files.clone();
        for (file, edits) in by_file {
            let text = str::from_utf8(&files[&file]).unwrap();
            out.insert(file, apply(text, &edits).into_bytes());
        }
        out
    }

    #[test]
    fn a_returned_pptx_maps_to_literal_edits_removals_additions_and_layout_suggestions() {
        let files = deck();
        let (now_built, now_tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
        let pptx = write_pptx(&now_built).expect("the deck exports").bytes;
        let returned_pptx = saved(&pptx, |xml| {
            let mut xml = xml.replacen("<a:t>Hello</a:t>", "<a:t>Hello there</a:t>", 1);
            // The note moves 1cm right.
            xml = xml.replacen(
                "<a:off x=\"720000\" y=\"360000\"/>",
                "<a:off x=\"1080000\" y=\"360000\"/>",
                1,
            );
            // The box's first child moves down; the layout places it.
            xml = xml.replacen(
                "<a:off x=\"720000\" y=\"2160000\"/>",
                "<a:off x=\"720000\" y=\"2520000\"/>",
                1,
            );
            // Both shared texts change: one literal writes them.
            xml = xml.replace("<a:t>Twice</a:t>", "<a:t>Thrice</a:t>");
            xml = without_shape(&xml, "descr=\"drop me\"");
            xml.replacen(
                "</p:spTree>",
                "<p:sp><p:nvSpPr><p:cNvPr id=\"999\" name=\"Added\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"914400\" cy=\"914400\"/></a:xfrm><a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom></p:spPr></p:sp></p:spTree>",
                1,
            )
        });
        let options = ImportOptions {
            form: ImportForm::Literal,
            ..ImportOptions::default()
        };
        let imported =
            import_against(&returned_pptx, &now_built, &options).expect("the PPTX imports");
        let (back_built, back_tree) =
            built(run(&imported.files, ENTRY, None)).expect("the import builds");
        let back_built_model = DeckModel::of(&back_built);
        assert_eq!(
            back_built_model.deck.slides[0].key, "only",
            "the slide keeps its key"
        );
        let now = BuildSources {
            files: &files,
            built: &now_built,
            tree: &now_tree,
        };
        let back = BuildSources {
            files: &imported.files,
            built: &back_built,
            tree: &back_tree,
        };
        let changes = pptx_changes(&now, &back).expect("the changes");
        assert!(
            changes.unmappable.iter().all(|u| u.element.is_some()),
            "the slide itself came back as it went: {changes:#?}"
        );
        let set: Vec<&str> = changes
            .edits
            .iter()
            .filter_map(|e| match e {
                AstEdit::SetLiteral { value, .. } => Some(value.as_str()),
                _ => None,
            })
            .collect();
        assert!(set.contains(&"\"Hello there\""), "{changes:#?}");
        assert!(set.contains(&"\"3cm\""), "{changes:#?}");
        assert!(set.contains(&"\"Thrice\""), "{changes:#?}");
        assert!(
            changes
                .edits
                .iter()
                .any(|e| matches!(e, AstEdit::Remove { .. })),
            "{changes:#?}"
        );
        assert!(
            changes
                .edits
                .iter()
                .any(|e| matches!(e, AstEdit::Append { tsx, .. } if tsx.contains("ellipse"))),
            "{changes:#?}"
        );
        let placed: Vec<&Unmapped> = changes
            .unmappable
            .iter()
            .filter(|u| u.reason == Unmappable::LayoutPlaced)
            .collect();
        assert!(!placed.is_empty(), "{changes:#?}");
        // What is suggested for it is one step, and puts it where the file has it.
        let suggested = placed.iter().map(|u| &u.suggested);
        let suggested = suggested
            .max_by_key(|edits| edits.len())
            .expect("one of them");
        let freed = applied(&files, &now_tree, suggested);
        let (freed_built, _) = built(run(&freed, ENTRY, None)).expect("the edited deck builds");
        let frame = |built: &Built, key: &str| {
            let deck = DeckModel::of(built);
            let sites = built.sites.unit_run(0).iter();
            let keyed = sites.filter_map(|s| Some((s.location.clone(), s.site.element.as_ref()?)));
            let mut keyed = keyed.filter(|(_, e)| e.path.to_string().ends_with(key));
            let (at, _) = keyed.next().expect("the element stands on the slide");
            element_frame(deck, 0, &at).expect("it has a frame")
        };
        let row = "[\"a\"]";
        assert_ne!(frame(&freed_built, row), frame(&now_built, row));
        assert_eq!(frame(&freed_built, row), frame(&back_built, row));

        // The deck with the edits holds what the returned PPTX holds but for what the edits
        // leave out.
        let after = applied(&files, &now_tree, &changes.edits);
        let (after_built, _) = built(run(&after, ENTRY, None)).expect("the edited deck builds");
        let diff = deck_diff(&back_built, &after_built);
        let left: Vec<String> = diff
            .slides
            .iter()
            .flat_map(|s| &s.changed)
            .flat_map(|e| e.fields.iter().map(|f| f.difference.path.0.clone()))
            .filter(|p| !p.starts_with("spPr/xfrm"))
            .collect();
        assert!(left.iter().all(|p| p.starts_with("nvSpPr")), "{left:#?}");
    }

    #[test]
    fn the_file_of_an_added_picture_comes_with_it_beside_the_decks_own() {
        // The deck holds another picture where the import puts the returned one's.
        let png = |tone: u8| {
            let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
            png.push(tone);
            png
        };
        let node = |src: &str| {
            let mut node = Node::new("Picture");
            node.props.insert("src".into(), Prop::String(src.into()));
            node
        };
        let mut held = Files::new();
        held.insert("img/image1.png".into(), png(1));
        let mut back = Files::new();
        back.insert("img/image1.png".into(), png(2));
        let named = |src: &str, taken: &BTreeMap<String, String>| {
            let mut node = node(src);
            let brought = brought(&mut node, &back, &held, taken);
            (node.props["src"].clone(), brought)
        };
        let (src, files) = named("img/image1.png", &BTreeMap::new());
        assert_eq!(src, Prop::String("img/image1-2.png".into()));
        let one = BTreeMap::from([("img/image1-2.png".to_owned(), "img/image1.png".to_owned())]);
        assert_eq!(files, one);
        // A second element that shows the same picture reads the one file.
        assert_eq!(named("img/image1.png", &one), (src, one.clone()));
        // Words that name none of its files stay, and the deck's own file is not brought again.
        let none = named("img/none.png", &one);
        assert_eq!(none, (Prop::String("img/none.png".into()), BTreeMap::new()));
        held.insert("img/image1.png".into(), png(2));
        let mut same = node("img/image1.png");
        assert!(brought(&mut same, &back, &held, &BTreeMap::new()).is_empty());
    }
}
