//! The authoring queries, implemented once (`docs/design/agent-authoring.md`, 「질의
//! 경로」): the language server, the CLI (`typeslides check` with `--fix`, `typeslides catalog`,
//! `typeslides describe`, `typeslides children`, `typeslides layout`, `typeslides edit`) and MCP return the same answers in
//! the same serde types, whose JSON schemas [`response_schemas`] generates. A slide an agent
//! writes as a node tree under `catalog/slide.schema.json` is printed as TSX by
//! [`print_structured_slide`], and a slide pattern's content under its contract's schema by
//! [`print_pattern_slide`]. An edit
//! ([`apply_edit`]) is kept only when it brings in no new mistake and changes only what it
//! expects, and safe fixes are applied only after the rebuilt deck shows they change only the
//! fields their code declares ([`fix_deck`]).
//!
//! The source edit queries answer what an editor shows before it edits: the blocks of a slide
//! ([`blocks`]), where a value was written and what editing it there changes
//! ([`value_source`]), and a deck component's props ([`component_props`]).
//!
//! An analysis ([`analyse`], or an [`Analyser`] that keeps what it built between runs) reads
//! the built deck's slides once for the check, the layout report and the deck context.
//!
//! A query takes a deck's files by deck path and never a path on disk, so it runs
//! wherever the files came from, in a web editor's WebAssembly too.

// A build is sent between threads, and proving the model's deep types `Send` and `Sync`
// takes the trait solver past its default depth.
#![recursion_limit = "256"]

mod ast;
mod beside;
mod blocks;
mod build_diff;
mod calls;
mod catalog;
#[cfg(feature = "catalog-files")]
mod catalog_files;
mod component_swap;
mod deck_designs;
mod describe;
mod design_offers;
mod designs;
mod diff;
mod drawn_calls;
mod edit;
mod expect;
mod fonts;
mod frames;
mod kits;
mod layout;
mod layout_change;
mod locate;
mod make;
mod migrate;
mod new_block;
mod paginate;
mod pattern_fill;
mod pattern_fit;
mod pattern_roles;
mod pattern_sources;
mod pattern_units;
mod patterns;
mod previews;
mod query_error;
mod restore;
mod returned;
mod schemas;
mod slides_batch;
mod slides_check;
mod slides_fix;
mod structure_value;
mod structured;
mod suggest;
mod team;
mod upgrade;
mod values_design;

use typecore_lang::QueryError;
use typecore_lang::Run;

use typecore_doc::Built;
use typecore_registry::Node;

/// The box a layout gives an element, in EMU from the slide's corner: what [`call_frame`] and
/// [`preview_frame`] answer and [`PreviewSource::Element`] takes.
pub use typecore_layout::Frame;

pub use ast::{SLIDES_LANG, SlidesLang};
pub use beside::Beside;
pub use blocks::{Block, BlockDesign, BlockKind, SlideBlocks, blocks, blocks_in};
pub use build_diff::{BuildSources, deck_diff_of, slide_node};
pub use calls::{NewCall, design_facets, new_call, sample_subject};
pub use catalog::{
    CatalogFile, PatternHit, PatternRole, search_components, search_patterns, search_patterns_in,
};
#[cfg(feature = "catalog-files")]
pub use catalog_files::{catalog_file, catalog_paths, new_deck};
pub use component_swap::{
    ComponentOffer, ComponentOffers, ComponentSwap, ComponentSwapSources, component_offers,
    component_swap_sources, mapped_components, swap_component_edits,
};
pub use deck_designs::{
    deck_design_diagnostics, deck_designs, designs_diagnostics, designs_written,
};
pub use describe::{
    CapacityInfo, ConventionInfo, DeckContext, FilledPlaceholder, LayoutInfo, MasterInfo,
    PlaceholderInfo, PlanContext, SlideInfo, Theme, ThemeColor, ThemeFont, VariableInfo,
    VariantAxis, VariantOption, describe_deck, describe_deck_of, describe_deck_with,
    masters_unmeasured, slide_titles,
};
pub use design_offers::{
    DesignCall, DesignOffer, DesignOffers, DesignSwapSources, design_call, design_offers,
    design_swap_sources, pattern_call,
};
pub use designs::{
    DesignSwap, HiddenContent, hidden_content, hidden_content_with, needs_component_update,
    swap_design_edits, takes_name,
};
pub use diff::{DiagnosticGroup, DiffReport, ElementChange, Snapshot, diff_report};
pub use edit::{EditOutcome, EditRequest, LiveDeck, apply_edit};
pub use expect::{ContentCache, Expect, unexpected_between};
pub use fonts::{FontReplaced, fonts_named, replace_font};
pub use frames::{call_frame, preview_frame};
pub use kits::{
    CallLeft, ColorLeft, InstalledKit, KitAnswers, KitApplyPlan, KitCall, KitCallChange, KitCheck,
    KitDesignCheck, KitLeft, KitScope, KitSlide, KitTarget, KitsLeft, LiteralColor, apply_kit,
    beside_kit, deck_kits, install_kit, kit_apply_edits, kit_apply_plan, kit_cover,
    kit_design_edits, kit_masters, kits_in_use, theme_color_edits,
};
pub use layout::{
    CompositionReport, ElementName, ElementReport, FingerprintReport, FingerprintRun, FontUse,
    Grid, InstalledFont, LayoutReport, OffSlide, Overlap, PartElement, PartName, PartReport,
    SlideReport, Substitution, TextReport, Track, UnreadFont, layout_report, layout_report_of,
    slides_with_source,
};
pub use layout_change::{
    LayoutChangePlan, LayoutChoice, PlaceholderChange, PlaceholderContent, PlaceholderRef,
    SlidePlaceholders, Treatment, layout_change_edits, layout_change_plan,
};
pub use locate::{Located, located, read_locator};
pub use make::{
    COMPONENT_INDEX, MadeComponent, MadeRole, MakeComponent, MakeInto, make_component_edits,
};
pub use migrate::{Migrated, Migration, migrate_designs};
pub use new_block::{NewBlock, new_block};
pub use paginate::{
    FlowReport, FlowStatus, PAGINATE, PAGINATE_CACHE, PaginateFile, PaginateInputs, PaginateReport,
    PlanCache, StoredPlan, Unsettled, UnsettledPage, check_settings, context_key, pages_module,
    paginate, paragraphs, plan_key,
};
pub use pattern_fill::{
    FillRequest, PatternFill, UnitChoice, UnitTo, pattern_fill, swap_pattern_edits,
};
pub use pattern_fit::{
    DeckFit, DeckLayouts, DeckSlot, LayoutHolds, PatternLayout, Placement, layouts_lacking,
    pattern_fit_in, pattern_layout, pattern_layout_in,
};
#[doc(hidden)]
pub use pattern_roles::pairings_read;
pub use pattern_sources::PatternOrigin;
pub use pattern_units::{
    ContentUnit, PatternCandidate, UnfilledRole, UnitKind, pattern_candidates, patterns_by_name,
    slide_content_units,
};
pub use patterns::{check_tree_design, drawn, library_catalogs, print_pattern_slide};
pub use previews::{
    DesignBuild, DesignPreview, PreviewCache, PreviewRequest, PreviewSource, PreviewWork,
    SampleDeck, build_samples, design_diagnostics, design_preview,
};
pub use query_error::SlidesQueryError;
pub use restore::{
    ElementChanges, OrderChange, PutBack, Revival, ValueChange, WrittenChange, WrittenElement,
    element_changes, revival, slide_changes, slide_restore, slide_revival, written_changes,
};
pub use returned::{PptxChanges, Unmappable, Unmapped, pptx_changes};
pub use schemas::{deck_file_schemas, response_schemas};
pub use slides_batch::{batch, batch_format, batch_run};
pub use slides_check::{
    Analyser, Analysis, Checked, Checker, CheckerHeld, analyse, analyse_variant, analyse_with,
    check, check_package, layout_of_built_slides, layout_of_slides, layout_of_slides_with, run,
    run_variant, run_variant_with, validated,
};
pub use slides_fix::fix_deck;
pub use structured::print_structured_slide;
pub use suggest::{
    Equality, LAYOUT_TOLERANCE, SuggestOptions, Suggestion, SuggestionCache, SuggestionKind,
    restructure_suggestions,
};
pub use team::{
    DeckComponentCard, DeckDesignCard, RaiseBlocked, RaisedVersion, TeamComponent, TeamCopy,
    TeamOffers, TeamRaise, TeamStep, TeamUpgrade, beside_team, deck_component_cards, offered_files,
    team_components, team_copy_edits, team_item_checks, team_raise_blocked, team_raise_edits,
    team_upgrade_edits, updatable_team_items,
};
pub use upgrade::{
    ComponentUpgrade, DesignUpgrade, ManualSite, updatable_components, upgrade_edits,
};
pub use values_design::{DesignRecord, ValuesDesign, design_id_free, values_design};

/// The built deck and its evaluated tree of a run, or why there is none.
pub fn built(run: Run) -> Result<(Built, Node), QueryError> {
    match (run.built, run.tree) {
        (Some(built), Some(tree)) => Ok((built, tree)),
        _ => Err(QueryError::NotBuilt {
            check: Box::new(run.report),
        }),
    }
}
