//! A notes body's paragraphs cut where a page ends: what stays on the page
//! and what goes on to the next (SlideGlance 1's `split_body` and
//! `split_paragraph`).

use typecore_font::text_model::Paragraph;
use typecore_model::schema::a;

/// `paragraphs` cut at character `at` of paragraph `index`'s text, as
/// `measured` (the same paragraphs as the text crate reads them) counts the
/// characters of each run: the paragraphs before and the head of the one
/// cut, then its tail and the paragraphs after. A run that spans the cut is
/// split in two; a line break or an equation goes on whole. The tail of a
/// paragraph broken across pages continues with no space before it and no
/// bullet, as PowerPoint prints it.
pub(super) fn split(
    paragraphs: &[a::TextParagraph],
    measured: &[Paragraph],
    (index, at): (usize, usize),
) -> (Vec<a::TextParagraph>, Vec<a::TextParagraph>) {
    let index = index.min(paragraphs.len());
    let mut kept: Vec<a::TextParagraph> = paragraphs[..index].to_vec();
    let mut rest = Vec::new();
    if let Some(broken) = paragraphs.get(index) {
        if at == 0 {
            rest.push(broken.clone());
        } else {
            let lengths: Vec<usize> = measured
                .get(index)
                .filter(|m| m.runs.len() == broken.choice.len())
                .map(|m| m.runs.iter().map(|r| r.text.chars().count()).collect())
                .unwrap_or_else(|| broken.choice.iter().map(stated_length).collect());
            let (head, tail) = split_paragraph(broken, &lengths, at);
            kept.push(head);
            rest.push(continued(tail));
        }
        rest.extend(paragraphs[index + 1..].iter().cloned());
    }
    (kept, rest)
}

/// The characters a run states, where the text crate's count is not at hand.
fn stated_length(child: &a::TextParagraphChoiceChoice) -> usize {
    match child {
        a::TextParagraphChoiceChoice::R(r) => r.t.as_deref().map_or(0, |t| t.chars().count()),
        a::TextParagraphChoiceChoice::Fld(f) => f.t.as_deref().map_or(0, |t| t.chars().count()),
        a::TextParagraphChoiceChoice::Br(_) => 1,
        a::TextParagraphChoiceChoice::M(_) => 0,
    }
}

/// `paragraph` cut at character `at`, each run `lengths[i]` characters long.
fn split_paragraph(
    paragraph: &a::TextParagraph,
    lengths: &[usize],
    at: usize,
) -> (a::TextParagraph, a::TextParagraph) {
    let mut head = a::TextParagraph {
        choice: Vec::new(),
        ..paragraph.clone()
    };
    let mut tail = head.clone();
    let mut offset = 0;
    for (child, &len) in paragraph.choice.iter().zip(lengths) {
        if offset + len <= at {
            head.choice.push(child.clone());
        } else if offset >= at {
            tail.choice.push(child.clone());
        } else {
            let cut = at - offset;
            let halves = |text: &Option<String>| {
                let text = text.as_deref().unwrap_or_default();
                (
                    Some(text.chars().take(cut).collect::<String>()),
                    Some(text.chars().skip(cut).collect::<String>()),
                )
            };
            match child {
                a::TextParagraphChoiceChoice::R(r) => {
                    let (before, after) = halves(&r.t);
                    let mut first = r.clone();
                    first.t = before;
                    let mut second = r.clone();
                    second.t = after;
                    head.choice.push(a::TextParagraphChoiceChoice::R(first));
                    tail.choice.push(a::TextParagraphChoiceChoice::R(second));
                }
                a::TextParagraphChoiceChoice::Fld(f) => {
                    let (before, after) = halves(&f.t);
                    let mut first = f.clone();
                    first.t = before;
                    let mut second = f.clone();
                    second.t = after;
                    head.choice.push(a::TextParagraphChoiceChoice::Fld(first));
                    tail.choice.push(a::TextParagraphChoiceChoice::Fld(second));
                }
                a::TextParagraphChoiceChoice::Br(_) | a::TextParagraphChoiceChoice::M(_) => {
                    tail.choice.push(child.clone());
                }
            }
        }
        offset += len;
    }
    (head, tail)
}

/// `tail` as the rest of a paragraph broken across pages: no space before
/// it and no bullet.
fn continued(mut tail: a::TextParagraph) -> a::TextParagraph {
    let p_pr = tail.p_pr.get_or_insert_with(Box::default);
    p_pr.spc_bef = Some(Box::new(a::TextSpacing {
        choice: Some(a::TextSpacingChoiceChoice::SpcPts(Box::new(
            a::TextSpacingPoint {
                val: Some(0),
                ..a::TextSpacingPoint::default()
            },
        ))),
        ..a::TextSpacing::default()
    }));
    p_pr.choice_4 = Some(a::TextParagraphPropertiesChoice4Choice::BuNone(
        Box::default(),
    ));
    tail
}
