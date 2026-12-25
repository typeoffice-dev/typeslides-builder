//! What the presentation gives the shared edits by element and prop
//! ([`typecore_lang::ast`]): its components and library, the deck config, the library's
//! default designs and entry points, the TSX printer, the deck config's library pins, and
//! what the deck's checks build, keep and read.

pub(crate) mod config_json;

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::Value;
use typecore_author::Product as AuthorProduct;
use typecore_author::edit::Patch;
use typecore_doc::terms::check_translations;
use typecore_doc::variants::{VariantEvaluated, variant_settings};
use typecore_doc::{Built, Difference, DocError, FieldPath, Files, Memo, Tier};
use typecore_font::AppFonts;
use typecore_lang::batch::{BatchSettings, OutputFormat};
use typecore_lang::{
    LangConfig, ProductAnswer, ProductChecks, ProductLang, QueryError, Run, StructureValue,
};
use typecore_model::assets::DocumentFiles;
use typecore_registry::glossary::GlossaryFile;
use typecore_registry::variants::{VariantChoices, VariantSelection};
use typecore_registry::{Diagnostic, Node, Source};
use typeslides_author::{presentation, print_element_with};
use typeslides_doc::{
    CONFIG, DeckError, ENTRY, GLOSSARY, PRESENTATION_VARIANTS, Slides, deck_config,
    element_field_path, evaluate_variant, is_component_record, is_query_input, read_plan,
    same_deck,
};
use typeslides_registry::Registry;
use typeslides_registry::batch::{BATCH, BatchFile};
use typeslides_registry::contract::{DESIGN_PROP, INDEX, contract_path};

use crate::deck_designs::{designs_diagnostics, designs_written};
use crate::diff::{Snapshot, diff_report};
use crate::layout::layout_report;
use crate::slides_batch::{FORMATS, settings_of};
use crate::slides_check::{SlidesChecks, run};

/// The presentation's part of the shared queries.
#[derive(Debug)]
pub struct SlidesLang;

/// The presentation's part of the shared queries, as the queries take it.
pub static SLIDES_LANG: SlidesLang = SlidesLang;

impl ProductLang for SlidesLang {
    fn author(&self) -> AuthorProduct {
        presentation()
    }

    fn config_path(&self) -> &'static str {
        CONFIG
    }

    fn config(&self, files: &dyn DocumentFiles) -> Result<LangConfig, Box<Diagnostic>> {
        deck_config(files).map(|config| LangConfig {
            variables: config.variables,
            variants: config.variants,
            profiles: config.profiles,
        })
    }

    fn library_tag(&self, tag: &str) -> bool {
        Registry::shared().contract_of_tag(tag).is_some()
    }

    fn document_tag(&self, files: &Files, tag: &str) -> Option<String> {
        files
            .contains_key(&contract_path(tag))
            .then(|| INDEX.to_string())
    }

    fn entry_point(&self, tag: &str, units: bool) -> Option<String> {
        Registry::shared().entry_point(tag, units)
    }

    fn designed(&self, tsx: &str) -> String {
        designed(tsx)
    }

    fn print_element(
        &self,
        node: &Node,
        verbatim: &dyn Fn(&Node) -> Option<String>,
    ) -> (String, BTreeSet<String>) {
        print_element_with(node, verbatim)
    }

    fn set_library_pins(&self, files: &Files, pins: &[(String, u32)]) -> Result<Patch, QueryError> {
        config_json::set_pins(files, pins)
    }

    fn structure_value(&self, tree: &Node, node: &Node, path: &[String]) -> Option<StructureValue> {
        crate::structure_value::structure_value(tree, node, path)
    }

    fn page_component(&self) -> &'static str {
        "Slide"
    }

    fn memo(&self) -> Memo {
        Memo::new(Arc::new(Slides), Arc::new(Slides))
    }

    fn checks(&self) -> Box<dyn ProductChecks + Send> {
        Box::new(SlidesChecks::default())
    }

    fn evaluate(
        &self,
        files: &Files,
        entry: &str,
        selection: &VariantSelection,
    ) -> Result<VariantEvaluated, DocError> {
        evaluate_variant(files, entry, selection)
    }

    fn failed_after_evaluation(&self, e: &DocError) -> bool {
        matches!(e.product::<DeckError>(), Some(DeckError::Layout(_)))
    }

    fn glossary_path(&self) -> &'static str {
        GLOSSARY
    }

    fn plan_unreadable(&self, files: &Files) -> Option<Diagnostic> {
        read_plan(files).err().map(|d| *d)
    }

    fn translations(
        &self,
        files: &Files,
        glossary: &GlossaryFile,
        variants: Option<&Value>,
    ) -> Vec<Diagnostic> {
        check_translations(files, glossary, &PRESENTATION_VARIANTS, variants)
    }

    fn read_beside_measures(&self, path: &str) -> bool {
        is_query_input(path) || is_component_record(path)
    }

    fn element_field_path(&self, built: &Built, source: &Source) -> Option<FieldPath> {
        element_field_path(built, source)
    }

    fn same_document(&self, a: &Built, b: &Built, tier: &Tier) -> Result<(), Vec<Difference>> {
        same_deck(a, b, tier)
    }

    fn run(&self, files: &Files, entry: &str, fonts: Option<&Arc<AppFonts>>) -> Run {
        run(files, entry, fonts)
    }

    fn component_findings(
        &self,
        files: &Files,
        tree: Option<&Node>,
        fonts: Option<&Arc<AppFonts>>,
        written: &[String],
    ) -> Vec<Diagnostic> {
        let registry = Registry::shared();
        let designs = designs_written(registry, files, written);
        designs_diagnostics(registry, files, tree, fonts, &designs)
    }

    fn edit_diff(
        &self,
        before: &Run,
        before_files: &Files,
        after: &Run,
        after_files: &Files,
        fonts: Option<&Arc<AppFonts>>,
    ) -> Option<Box<dyn ProductAnswer>> {
        let (Some(bb), Some(bt), Some(ab), Some(at)) =
            (&before.built, &before.tree, &after.built, &after.tree)
        else {
            return None;
        };
        let diff = diff_report(
            &Snapshot::new(
                &layout_report(bb, bt, before_files, fonts),
                &before.report.diagnostics,
            ),
            &Snapshot::new(
                &layout_report(ab, at, after_files, fonts),
                &after.report.diagnostics,
            ),
        );
        Some(Box::new(diff))
    }

    fn entry(&self) -> &'static str {
        ENTRY
    }

    fn batch_path(&self) -> &'static str {
        BATCH
    }

    fn read_batch(&self, bytes: &[u8]) -> Result<BatchSettings, serde_json::Error> {
        serde_json::from_slice::<BatchFile>(bytes).map(settings_of)
    }

    fn batch_formats(&self) -> &'static [OutputFormat] {
        &FORMATS
    }

    fn variant_choices(&self, files: &Files, variants: Option<&Value>) -> Option<VariantChoices> {
        variant_settings(files, &PRESENTATION_VARIANTS, variants)
            .ok()
            .map(|settings| settings.choices())
    }
}

/// `tsx` with `design` written on every call of a library contract's tag that does not write
/// one, its contract's default design: an edit that puts a call in the source pins the design
/// it draws, so a contract version whose default design changes never changes the deck
/// (`docs/design/component-model.md`, 「원문 형식」). An alias tag names its design itself.
pub(crate) fn designed(tsx: &str) -> String {
    let registry = Registry::shared();
    let bytes = tsx.as_bytes();
    let mut inserts: Vec<(usize, &'static str)> = Vec::new();
    // Contexts: text (0), an opening tag (1), an expression in braces (2).
    let mut stack: Vec<u8> = vec![0];
    let mut tag: Option<(usize, Option<&'static str>, bool)> = None;
    let mut at = 0;
    while at < bytes.len() {
        let c = bytes[at];
        let context = *stack.last().unwrap_or(&0);
        match c {
            b'"' | b'\'' | b'`' if context != 0 => {
                // A string in a tag or an expression, skipped whole.
                at += 1;
                while at < bytes.len() && bytes[at] != c {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
            }
            b'{' => stack.push(2),
            b'}' if context == 2 => {
                stack.pop();
            }
            b'<' if context != 1 && bytes.get(at + 1).is_some_and(|b| b.is_ascii_uppercase()) => {
                let start = at + 1;
                let end = tsx[start..]
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .map_or(tsx.len(), |e| start + e);
                let name = &tsx[start..end];
                let default = registry
                    .contract(name)
                    .filter(|_| registry.alias(name).is_none())
                    .map(|c| c.default_design);
                tag = Some((end, default, false));
                stack.push(1);
                at = end;
                continue;
            }
            b'>' if context == 1 => {
                stack.pop();
                if let Some((end, Some(default), false)) = tag.take() {
                    inserts.push((end, default));
                }
            }
            _ if context == 1 && tsx[at..].starts_with("design") => {
                let before = bytes[at - 1];
                let rest = tsx[at + "design".len()..].trim_start();
                if (before == b' ' || before == b'\n' || before == b'\t')
                    && rest.starts_with('=')
                    && let Some((_, _, written)) = &mut tag
                {
                    *written = true;
                }
            }
            _ => {}
        }
        at += 1;
    }
    let mut out = tsx.to_string();
    for (end, default) in inserts.into_iter().rev() {
        out.insert_str(end, &format!(" {DESIGN_PROP}=\"{default}\""));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_lang::ast::support::{PATH, apply, files};

    const TEXT: &str = "export default <Slide>\n  <TextBox key=\"t\" frame={{ x: \"1cm\" }} size={12}>Hi</TextBox>\n  <Shape fill=\"#1F4E79\" />\n</Slide>;\n";
    use typecore_lang::ast::{AstEdit, Target, lower};

    fn at(line: u32, column: u32) -> Target {
        Target::At {
            file: PATH.into(),
            line,
            column,
        }
    }

    #[test]
    fn a_contract_call_put_in_the_source_writes_its_default_design() {
        assert_eq!(
            designed(r#"<KpiTile label="a > b" value={"1"} />"#),
            r#"<KpiTile design="basic" label="a > b" value={"1"} />"#
        );
        let written = r#"<KpiTile design="headline" label="a" value="b" />"#;
        assert_eq!(designed(written), written);
        let alias = "<TakeawayBand>Don't stop</TakeawayBand>";
        assert_eq!(designed(alias), alias);
        assert_eq!(
            designed(r#"<Box>{steps.map((s) => <ProcessSteps items={[s, "a>b"]} />)}</Box>"#),
            r#"<Box>{steps.map((s) => <ProcessSteps design="chevron" items={[s, "a>b"]} />)}</Box>"#
        );
        // `design` inside a value is not the prop.
        assert_eq!(
            designed(r#"<KpiTile label="design=x" value="v" />"#),
            r#"<KpiTile design="basic" label="design=x" value="v" />"#
        );
    }

    #[test]
    fn ast_edits_lower_to_the_ranges_of_the_props_they_name() {
        let f = files(TEXT);
        let lowered = |edit: AstEdit| {
            apply(
                TEXT,
                &lower(&SLIDES_LANG, &f, None, &[edit]).expect("lowers"),
            )
        };
        assert!(
            lowered(AstEdit::SetProp {
                target: at(2, 3),
                prop: "size".into(),
                value: "\"14pt\"".into()
            })
            .contains("<TextBox key=\"t\" frame={{ x: \"1cm\" }} size=\"14pt\">")
        );
        assert!(
            lowered(AstEdit::SetProp {
                target: at(3, 3),
                prop: "geometry".into(),
                value: "\"ellipse\"".into()
            })
            .contains("<Shape geometry=\"ellipse\" fill=\"#1F4E79\" />")
        );
        assert!(
            lowered(AstEdit::RemoveProp {
                target: at(2, 3),
                prop: "size".into()
            })
            .contains("frame={{ x: \"1cm\" }}>Hi")
        );
        assert!(
            lowered(AstEdit::RenameProp {
                target: at(2, 3),
                from: "size".into(),
                to: "fontSize".into()
            })
            .contains("fontSize={12}")
        );
        assert!(
            lowered(AstEdit::SetValue {
                target: at(2, 3),
                path: vec!["frame".into(), "x".into()],
                value: "\"2cm\"".into()
            })
            .contains("frame={{ x: \"2cm\" }}")
        );
        // A value that is no plain string goes in braces in a bare string attribute.
        assert!(
            lowered(AstEdit::SetValue {
                target: at(3, 3),
                path: vec!["fill".into()],
                value: "{ scheme: \"accent1\" }".into()
            })
            .contains("<Shape fill={{ scheme: \"accent1\" }} />")
        );
        assert!(
            lowered(AstEdit::Append {
                target: at(3, 3),
                tsx: "<P>x</P>".into()
            })
            .contains("<Shape fill=\"#1F4E79\" ><P>x</P></Shape>")
        );
        assert!(lowered(AstEdit::Remove { target: at(3, 3) }).contains("</TextBox>\n  \n</Slide>"));
        assert!(
            lower(
                &SLIDES_LANG,
                &f,
                None,
                &[AstEdit::RemoveProp {
                    target: at(3, 3),
                    prop: "size".into()
                }]
            )
            .is_err()
        );
    }

    #[test]
    fn an_edit_that_would_write_code_for_a_name_is_refused() {
        let f = files(TEXT);
        let edits = |name: &str| {
            let (target, name) = (at(3, 3), name.to_string());
            let prop = [
                AstEdit::RenameProp {
                    target: target.clone(),
                    from: "fill".into(),
                    to: name.clone(),
                },
                AstEdit::SetProp {
                    target: target.clone(),
                    prop: name.clone(),
                    value: "1".into(),
                },
            ];
            let tag = [
                AstEdit::RenameTag {
                    target: target.clone(),
                    to: name.clone(),
                },
                AstEdit::Wrap {
                    target,
                    wrapper: name,
                },
            ];
            (prop, tag)
        };
        let lowers = |edit: &AstEdit| lower(&SLIDES_LANG, &f, None, std::slice::from_ref(edit));
        for name in ["a={alert(1)} b", "a/><Shape", "a {...b}", "", "a b", "a\nb"] {
            let (prop, tag) = edits(name);
            for edit in prop.iter().chain(&tag) {
                let refused = lowers(edit).expect_err("refused").to_string();
                assert!(refused.contains("is no name of a"), "{refused}");
            }
        }
        // The grammar has a hyphen, a namespace and letters outside ASCII in a prop's name.
        for name in ["data-note", "a:b", "채우기"] {
            let (prop, tag) = edits(name);
            for edit in &prop {
                assert!(apply(TEXT, &lowers(edit).expect("lowers")).contains(name));
            }
            assert!(tag.iter().all(|edit| lowers(edit).is_err()), "{name}");
        }
    }
}
