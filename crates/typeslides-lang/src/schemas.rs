//! The JSON schemas of the queries' answers, committed under
//! `packages/components/catalog/responses/` so a client that is not written in Rust (MCP,
//! an editor extension, an agent with structured output) reads the same types.

use schemars::{JsonSchema, schema_for};
use typecore_author::{PropType, registry_type_described};
use typecore_lang::{answer_schemas, error_schema};

use crate::{
    CatalogFile, ComponentSwap, ContentUnit, DeckContext, DesignSwap, DiffReport, EditOutcome,
    EditRequest, FillRequest, HiddenContent, KitApplyPlan, KitCheck, KitScope, LayoutChangePlan,
    LayoutChoice, LayoutReport, Located, MadeComponent, MakeComponent, Migration, PaginateFile,
    PaginateReport, PatternCandidate, PatternFill, PatternHit, PptxChanges, SlideBlocks,
    SlidesQueryError, Suggestion,
};
use serde_json::Value;
use typecore_doc::variants::VariantsReport;
use typecore_registry::node::element_path_described;
use typeslides_doc::DeckDiff;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::contract::files::{DesignRecords, design_schema};
use typeslides_registry::kit_lists::KitListFile;
use typeslides_registry::kits::KitFile;

fn schema<T: JsonSchema>() -> String {
    described(schema_for!(T).to_value())
}

fn described(mut schema: Value) -> String {
    element_path_described(&mut schema, PRESENTATION_COMPONENTS.element_path_example);
    registry_type_described(&mut schema, PRESENTATION_COMPONENTS.package);
    format!("{schema:#}\n")
}

/// The query error's schema with the presentation's reasons after the shared ones.
fn presentation_error_schema() -> String {
    described(error_schema(&schema_for!(SlidesQueryError).to_value()))
}

/// The schema of the shared answer `name` (`typecore_lang::answer_schemas`).
fn shared(name: &str) -> String {
    let schema = answer_schemas()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, schema)| schema)
        .unwrap_or_else(|| panic!("{name} is a shared answer"));
    described(schema)
}

/// Every answer's schema, by its path in `packages/components`. A card page's content is
/// the record `catalog/cards.json` or `catalog/card-details.json` holds.
pub fn response_schemas() -> Vec<(String, String)> {
    let file = |name: &str| format!("catalog/responses/{name}.schema.json");
    vec![
        (file("check"), shared("check")),
        (file("describe"), schema::<DeckContext>()),
        (file("children"), shared("children")),
        (file("layout"), schema::<LayoutReport>()),
        (file("located"), schema::<Located>()),
        (file("diff"), schema::<DiffReport>()),
        (file("search-components"), shared("search-components")),
        (file("search-patterns"), schema::<Vec<PatternHit>>()),
        (file("get-component"), shared("get-component")),
        (file("catalog-file"), schema::<CatalogFile>()),
        (file("catalog-files"), schema::<Vec<String>>()),
        (file("edit-request"), schema::<EditRequest>()),
        (file("edit"), schema::<EditOutcome>()),
        (file("apply-fix"), shared("apply-fix")),
        (file("error"), presentation_error_schema()),
        (file("blocks"), schema::<SlideBlocks>()),
        (file("value-source"), shared("value-source")),
        (file("variants"), schema::<VariantsReport>()),
        (file("prop-types"), schema::<Vec<PropType>>()),
        (file("data-sources"), shared("data-sources")),
        (file("data-value"), shared("data-value")),
        (file("data-read"), shared("data-read")),
        (file("batch"), shared("batch")),
        (file("swap-design"), schema::<DesignSwap>()),
        (file("swap-component"), schema::<ComponentSwap>()),
        (file("hidden-content"), schema::<HiddenContent>()),
        (file("layout-change-plan"), schema::<LayoutChangePlan>()),
        (file("layout-choices"), schema::<Vec<LayoutChoice>>()),
        (file("migrate-designs"), schema::<Migration>()),
        (file("make-component-request"), schema::<MakeComponent>()),
        (file("make-component"), schema::<MadeComponent>()),
        (file("pattern-fill-request"), schema::<FillRequest>()),
        (file("pattern-fill"), schema::<PatternFill>()),
        (file("deck-diff"), schema::<DeckDiff>()),
        (file("pptx-changes"), schema::<PptxChanges>()),
        (file("suggest"), schema::<Vec<Suggestion>>()),
        (file("content-units"), schema::<Vec<ContentUnit>>()),
        (
            file("pattern-candidates"),
            schema::<Vec<PatternCandidate>>(),
        ),
        (file("kit-check"), schema::<KitCheck>()),
        (file("kit-apply-plan"), schema::<KitApplyPlan>()),
        (file("kit-scope"), schema::<KitScope>()),
        (file("paginate"), schema::<PaginateReport>()),
    ]
}

/// The schemas of the deck's own files this crate's types read: `catalog/config.schema.json`,
/// and a kit's record and design records, which a deck's copy holds
/// (`catalog/kit.schema.json`, `catalog/kit-design.schema.json`), with that of a list of kits on
/// a web server (`catalog/kit-list.schema.json`). The registry generates the
/// rest (`catalog/plan.schema.json`, `catalog/variant.schema.json`).
pub fn deck_file_schemas() -> Vec<(String, String)> {
    vec![
        (
            "catalog/config.schema.json".to_string(),
            typeslides_doc::config_schema(),
        ),
        ("catalog/kit.schema.json".to_string(), schema::<KitFile>()),
        (
            "catalog/kit-list.schema.json".to_string(),
            schema::<KitListFile>(),
        ),
        (
            "catalog/paginate.schema.json".to_string(),
            schema::<PaginateFile>(),
        ),
        (
            "catalog/kit-design.schema.json".to_string(),
            design_schema(DesignRecords::Kit),
        ),
    ]
}
