//! The text a placeholder holding none shows on the page of a slide master or a slide layout,
//! in the language of the application (`RenderOptions::ui_language`). The Korean texts are
//! PowerPoint 16.114's, measured on its slide master view.
//!
//! The texts are resources, Fluent-syntax files per language under `strings/<tag>/`, each keyed
//! `placeholder-<kind>`.

use typecore_model::language::Catalog;
use typecore_model::schema::a;
use typecore_render::ui_language::UiLanguage;
use typeslides_model::resolve::Placed;
use typeslides_model::schema::p;

static CATALOG: Catalog = Catalog::new(
    &[include_str!("../../strings/en/placeholder.ftl")],
    &[include_str!("../../strings/ko/placeholder.ftl")],
);

/// The key of the prompt a placeholder of type `kind` shows (none: a content placeholder);
/// `None` for a type that shows no text of its own: a chart, a table, a picture, clip art, a
/// diagram, a media clip, a slide image or a header.
fn key(kind: Option<&p::PlaceholderType>) -> Option<&'static str> {
    use p::PlaceholderType as T;
    Some(match kind {
        Some(T::Title | T::CtrTitle) => "placeholder-title",
        Some(T::SubTitle) => "placeholder-subtitle",
        Some(T::Body) => "placeholder-body",
        None | Some(T::Obj) => "placeholder-object",
        Some(T::Dt) => "placeholder-date",
        Some(T::Ftr) => "placeholder-footer",
        Some(T::SldNum) => "placeholder-slide-number",
        Some(_) => return None,
    })
}

/// Whether `shape` holds no text: no run with a letter, no field, no line break and no
/// formula in any paragraph.
fn holds_no_text(shape: &p::Shape) -> bool {
    shape.tx_body.as_deref().is_none_or(|body| {
        body.p.iter().all(|paragraph| {
            paragraph.choice.iter().all(|piece| match piece {
                a::TextParagraphChoiceChoice::R(run) => run.t.as_deref().is_none_or(str::is_empty),
                _ => false,
            })
        })
    })
}

/// `shape` holding `text` as its one paragraph's one run, written as the paragraph's end
/// states its letters.
fn holding(shape: &p::Shape, text: &str) -> p::Shape {
    let mut shape = shape.clone();
    let body = shape.tx_body.get_or_insert_with(Box::default);
    body.p.truncate(1);
    if body.p.is_empty() {
        body.p.push(a::TextParagraph::default());
    }
    let paragraph = &mut body.p[0];
    paragraph.choice = vec![a::TextParagraphChoiceChoice::R(Box::new(
        a::RegularTextRun {
            r_pr: paragraph.end_para_r_pr.clone(),
            t: Some(text.to_owned()),
            ..a::RegularTextRun::default()
        },
    ))];
    shape
}

/// The placeholders of `tree` that hold no text, each by its place in the tree, holding the
/// prompt of its type in `language` in place of its words.
pub(super) fn prompted(
    tree: &p::GroupShape,
    language: UiLanguage,
) -> Vec<(usize, p::GroupShapeChoiceChoice)> {
    tree.choice
        .iter()
        .enumerate()
        .filter_map(|(at, child)| {
            let p::GroupShapeChoiceChoice::Sp(shape) = child else {
                return None;
            };
            let placeholder = Placed::Shape(shape).placeholder()?;
            if !holds_no_text(shape) {
                return None;
            }
            let text = CATALOG.text(language, key(placeholder.type_.as_ref())?)?;
            Some((
                at,
                p::GroupShapeChoiceChoice::Sp(Box::new(holding(shape, text))),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::xml;

    fn tree(shapes: &str) -> p::GroupShape {
        xml(&format!(
            r#"<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree>"#
        ))
    }

    fn placeholder(nv: &str, body: &str) -> String {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr>{nv}</p:nvPr></p:nvSpPr><p:spPr/>{body}</p:sp>"#
        )
    }

    fn words(prompted: &[(usize, p::GroupShapeChoiceChoice)]) -> Vec<(usize, String)> {
        prompted
            .iter()
            .map(|(at, child)| {
                let p::GroupShapeChoiceChoice::Sp(shape) = child else {
                    panic!("a shape");
                };
                let body = shape.tx_body.as_deref().expect("a body");
                assert_eq!(body.p.len(), 1);
                let [a::TextParagraphChoiceChoice::R(run)] = &body.p[0].choice[..] else {
                    panic!("one run");
                };
                (*at, run.t.clone().unwrap_or_default())
            })
            .collect()
    }

    #[test]
    fn every_language_holds_the_same_prompts() {
        let english = CATALOG.keys(UiLanguage::English);
        assert!(!english.is_empty());
        for language in UiLanguage::ALL {
            assert_eq!(CATALOG.keys(language), english, "{}", language.tag());
        }
    }

    #[test]
    fn every_prompt_key_has_a_text_in_every_language() {
        use p::PlaceholderType as T;
        let kinds = [
            Some(T::Title),
            Some(T::CtrTitle),
            Some(T::SubTitle),
            Some(T::Body),
            Some(T::Obj),
            None,
            Some(T::Dt),
            Some(T::Ftr),
            Some(T::SldNum),
        ];
        for language in UiLanguage::ALL {
            for kind in &kinds {
                let key = key(kind.as_ref()).expect("a prompt");
                assert!(
                    CATALOG.text(language, key).is_some_and(|t| !t.is_empty()),
                    "{} holds no {key}",
                    language.tag()
                );
            }
        }
    }

    #[test]
    fn a_placeholder_holding_no_text_takes_the_prompt_of_its_type() {
        const EMPTY: &str = "<p:txBody><a:bodyPr/><a:p/></p:txBody>";
        let tree = tree(
            &[
                placeholder(r#"<p:ph type="title"/>"#, EMPTY),
                placeholder(
                    r#"<p:ph type="body" idx="1"/>"#,
                    "<p:txBody><a:bodyPr/><a:p><a:r><a:t>Mine</a:t></a:r></a:p></p:txBody>",
                ),
                placeholder(r#"<p:ph idx="2"/>"#, EMPTY),
                placeholder(r#"<p:ph type="pic" idx="3"/>"#, EMPTY),
                placeholder("", EMPTY),
                placeholder(r#"<p:ph type="ftr" idx="4"/>"#, ""),
            ]
            .concat(),
        );
        assert_eq!(
            words(&prompted(&tree, UiLanguage::Korean)),
            [
                (0, "제목을 추가하려면 클릭하십시오.".to_owned()),
                (2, "개체".to_owned()),
                (5, "바닥글".to_owned()),
            ]
        );
        assert_eq!(
            words(&prompted(&tree, UiLanguage::English)),
            [
                (0, "Click to add title".to_owned()),
                (2, "Object".to_owned()),
                (5, "Footer".to_owned()),
            ]
        );
    }

    #[test]
    fn a_placeholder_holding_a_field_or_a_break_keeps_it() {
        let tree = tree(
            &[
                placeholder(
                    r#"<p:ph type="sldNum" idx="1"/>"#,
                    r#"<p:txBody><a:bodyPr/><a:p><a:fld id="{1}" type="slidenum"><a:t>1</a:t></a:fld></a:p></p:txBody>"#,
                ),
                placeholder(
                    r#"<p:ph type="body" idx="2"/>"#,
                    "<p:txBody><a:bodyPr/><a:p><a:br/></a:p></p:txBody>",
                ),
            ]
            .concat(),
        );
        assert!(prompted(&tree, UiLanguage::Korean).is_empty());
    }

    #[test]
    fn the_prompt_is_written_as_the_paragraphs_end_states() {
        let tree = tree(&placeholder(
            r#"<p:ph type="title"/>"#,
            r#"<p:txBody><a:bodyPr/><a:p><a:endParaRPr sz="4000"/></a:p><a:p/></p:txBody>"#,
        ));
        let prompted = prompted(&tree, UiLanguage::English);
        let p::GroupShapeChoiceChoice::Sp(shape) = &prompted[0].1 else {
            panic!("a shape");
        };
        let body = shape.tx_body.as_deref().expect("a body");
        assert_eq!(body.p.len(), 1);
        let a::TextParagraphChoiceChoice::R(run) = &body.p[0].choice[0] else {
            panic!("a run");
        };
        assert_eq!(run.r_pr, body.p[0].end_para_r_pr);
        assert!(run.r_pr.is_some());
    }
}
