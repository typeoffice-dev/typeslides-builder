//! The texts of a slide the glossary is held against: the paragraphs of its shapes' text
//! runs (a shape in a group and a table cell included) and of its speaker notes. A comment
//! of the source and a code name are not text of the slide, and the build does not carry them.

use typecore_model::schema::a;
use typecore_ooxml::Value;
use typeslides_model::deck::Slide;
use typeslides_model::schema::p;

use crate::layout::table_of;

/// One paragraph of a slide's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Span {
    /// The location of the element it is in, indices into `p:spTree`'s children and then a
    /// group's; `None` for the speaker notes, which no element of the shape tree holds.
    pub location: Option<Vec<usize>>,
    pub text: String,
}

/// The paragraphs of a text body: each one's runs and fields, a line break as `\n`.
fn paragraphs(body: &a::TextBody, location: &Option<Vec<usize>>, out: &mut Vec<Span>) {
    for paragraph in &body.p {
        let text: String = paragraph
            .choice
            .iter()
            .filter_map(|c| match c {
                a::TextParagraphChoiceChoice::R(r) => r.t.clone(),
                a::TextParagraphChoiceChoice::Fld(f) => f.t.clone(),
                a::TextParagraphChoiceChoice::Br(_) => Some("\n".to_string()),
                _ => None,
            })
            .collect();
        if !text.trim().is_empty() {
            out.push(Span {
                location: location.clone(),
                text,
            });
        }
    }
}

fn tree(group: &p::GroupShape, at: &[usize], out: &mut Vec<Span>) {
    for (i, entry) in group.choice.iter().enumerate() {
        let mut location = at.to_vec();
        location.push(i);
        match entry {
            p::GroupShapeChoiceChoice::Sp(sp) => {
                if let Some(body) = sp.tx_body.as_deref() {
                    paragraphs(body, &Some(location), out);
                }
            }
            p::GroupShapeChoiceChoice::GraphicFrame(frame) => {
                if let Some(table) = table_of(frame) {
                    let location = Some(location);
                    for cell in table.tr.iter().flat_map(|row| &row.tc) {
                        if let Some(body) = cell.tx_body.as_deref() {
                            paragraphs(body, &location, out);
                        }
                    }
                }
            }
            p::GroupShapeChoiceChoice::GrpSp(inner) => tree(inner, &location, out),
            _ => {}
        }
    }
}

/// The text of `slide`, shapes in drawing order and then the notes.
pub(super) fn spans_of(slide: &Slide) -> Vec<Span> {
    let mut out = Vec::new();
    if let Some(root) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    {
        tree(root, &[], &mut out);
    }
    if let Some(root) = slide
        .notes
        .as_ref()
        .and_then(|n| n.notes.c_sld.as_deref())
        .and_then(|c| c.sp_tree.as_deref())
    {
        for entry in &root.choice {
            let p::GroupShapeChoiceChoice::Sp(sp) = entry else {
                continue;
            };
            // The notes page holds the slide image and the slide number beside the notes text.
            let is_notes_body = sp
                .nv_sp_pr
                .as_deref()
                .and_then(|n| n.nv_pr.as_deref())
                .and_then(|n| n.ph.as_deref())
                .and_then(|ph| ph.type_.as_ref())
                .is_some_and(|t| t.format() == "body");
            if is_notes_body && let Some(body) = sp.tx_body.as_deref() {
                paragraphs(body, &None, &mut out);
            }
        }
    }
    out
}
