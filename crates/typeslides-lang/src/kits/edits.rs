//! The one patch that applies a plan, the edit that puts one kit design in, and applying a
//! kit through `apply_edit`.

use crate::ast::SLIDES_LANG;
use std::collections::BTreeSet;
use std::sync::Arc;

use typecore_color::SchemeColorKey;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_registry::Node;
use typeslides_doc::{CONFIG, SourceEdit, build, evaluate};
use typeslides_registry::Registry;
use typeslides_registry::contract::DeckComponents;
use typeslides_registry::kits::{self, KITS, KitPins, design_id, master_export};

use super::recolor::recolored;
use super::{
    InstalledKit, KitApplyPlan, KitCallChange, KitScope, KitTarget, copied, diff, kit_apply_plan,
    kit_master, master_edits, named, placed, remove_import,
};

use crate::ast::config_json::kits_in;
use crate::designs::swap_design_edits;
use crate::edit::{EditOutcome, EditRequest, apply_edit};
use crate::layout_change::{LayoutChangePlan, LayoutChoice, layout_change_edits};
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, Target, lower};
use typecore_lang::edited;

/// What is answered to the questions a plan leaves open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KitAnswers {
    /// The treatment of each unpaired placeholder; the plan's first where none is named.
    pub placeholders: Vec<LayoutChoice>,
    /// The theme color the literal colors of the plan are written as; none leaves them as they
    /// are.
    pub colors: Option<SchemeColorKey>,
}

/// The source edits of `plan`: one patch that copies the kit, places its master and records
/// its version, moves each slide and swaps each call as `answers` says, writes the literal
/// colors as the theme color answered, and takes out the copies the plan removes. A literal
/// color the element's own source does not state (one a variable gives) stays as it is, as
/// does one in a setting the swap takes out.
/// A changed file is written whole, a new one created and a removed one deleted.
pub fn kit_apply_edits(
    registry: &Registry,
    files: &Files,
    tree: &Node,
    target: KitTarget<'_>,
    plan: &KitApplyPlan,
    answers: &KitAnswers,
) -> Result<Vec<SourceEdit>, QueryError> {
    let scratch = placed(files, tree, target)?;
    let scratch_deck = DeckComponents::of_files(registry, &scratch);
    let mut ast = Vec::new();
    for slide in &plan.slides {
        let change = LayoutChangePlan {
            slide: slide.slide.clone(),
            from: slide.from.clone(),
            to: slide.to.clone(),
            placeholders: slide.placeholders.clone(),
        };
        ast.extend(layout_change_edits(tree, &change, &answers.placeholders)?);
    }
    let mut rekeys = Vec::new();
    // The aliases the swaps write out, by module: their imports go once no call names them.
    let mut aliases: BTreeSet<(String, String)> = BTreeSet::new();
    for call in plan
        .calls
        .iter()
        .filter(|c| c.change == KitCallChange::Swap)
    {
        let Some(to) = &call.to else { continue };
        let swap = swap_design_edits(
            registry,
            Some(&scratch_deck),
            &scratch,
            tree,
            &call.element,
            to,
        )?;
        if let Some(node) = typecore_lang::ast::node_at(tree, &call.element)
            && registry.alias(&node.component).is_some()
            && let Some(at) = &node.source
        {
            aliases.insert((at.file.clone(), node.component.clone()));
        }
        ast.extend(swap.edits);
        rekeys.extend(swap.rekeys);
    }
    for kit in &plan.removes {
        if let Some(master) = kit_master(tree, kit) {
            let module = tree.source.as_ref().map(|s| s.file.as_str());
            let at = master
                .call_stack
                .iter()
                .rev()
                .find(|s| Some(s.file.as_str()) == module)
                .ok_or_else(|| {
                    QueryError::edit(format!(
                        "the call of kit {kit}'s master is not in the presentation's module"
                    ))
                })?;
            ast.push(AstEdit::Remove {
                target: Target::At {
                    file: at.file.clone(),
                    line: at.line,
                    column: at.column,
                },
            });
        }
    }
    let mut lowered = lower(&SLIDES_LANG, files, Some(tree), &ast)?;
    lowered.extend(rekeys);
    if let Some(color) = answers.colors {
        lowered.extend(recolored(files, tree, plan, color)?);
    }
    if let (KitTarget::Kit(_), Some(name)) = (target, plan.kit.as_deref())
        && kit_master(tree, name).is_none()
    {
        lowered.extend(master_edits(files, tree, name)?);
    }
    let (mut after, _) = edited(files, &lowered)?;
    // The imports of the masters taken out and of the aliases written out.
    if let Some(module) = tree.source.as_ref().map(|s| s.file.clone()) {
        for kit in &plan.removes {
            remove_import(&mut after, &module, &master_export(kit))?;
        }
    }
    for (module, alias) in &aliases {
        remove_import(&mut after, module, alias)?;
    }
    // The copies and the config.
    let mut kits: Vec<(String, Option<u32>)> =
        plan.removes.iter().map(|k| (k.clone(), None)).collect();
    for kit in &plan.removes {
        let prefix = format!("{KITS}/{kit}/");
        after.retain(|p, _| !p.starts_with(&prefix));
    }
    if let (KitTarget::Kit(kit), Some(name), Some(version)) =
        (target, plan.kit.as_deref(), plan.version)
    {
        let prefix = format!("{KITS}/{name}/");
        after.retain(|p, _| !p.starts_with(&prefix));
        after.extend(kit.copy());
        kits.push((name.to_string(), Some(version)));
    }
    if !kits.is_empty() {
        let config = after
            .get(CONFIG)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_else(|| "{}\n".into());
        let config = kits_in(&config, &kits)?;
        after.insert(CONFIG.into(), config.into_bytes());
    }
    Ok(diff(files, &after))
}

/// The source edits that put the design `design` of `kit` in for the call at `element`: the
/// kit copied and its version recorded as an application copies them, the deck's master kept,
/// so the design draws in the deck's theme, and the call swapped (`swap_design_edits`).
pub fn kit_design_edits(
    registry: &Registry,
    files: &Files,
    tree: &Node,
    kit: &InstalledKit,
    element: &str,
    design: &str,
) -> Result<Vec<SourceEdit>, QueryError> {
    let (name, _) = named(kit)?;
    let call = typecore_lang::ast::node_at(tree, element).ok_or_else(|| QueryError::NoElement {
        element: element.to_string(),
    })?;
    let component = registry
        .alias(&call.component)
        .map(|a| a.component)
        .or_else(|| registry.contract(&call.component).map(|c| c.id))
        .ok_or_else(|| {
            QueryError::edit(format!(
                "{element}: <{}> is no call of a library component",
                call.component
            ))
        })?;
    if !kit.passes(component, design) {
        return Err(QueryError::edit(format!(
            "kit {name} has no design {design} of {component} that passes its checks"
        )));
    }
    let scratch = copied(files, tree, KitTarget::Kit(kit), false)?;
    let deck = DeckComponents::of_files(registry, &scratch);
    let swap = swap_design_edits(
        registry,
        Some(&deck),
        &scratch,
        tree,
        element,
        &design_id(name, design),
    )?;
    let mut lowered = lower(&SLIDES_LANG, files, Some(tree), &swap.edits)?;
    lowered.extend(swap.rekeys);
    let (mut after, _) = edited(files, &lowered)?;
    let prefix = format!("{KITS}/{name}/");
    after.retain(|p, _| !p.starts_with(&prefix));
    after.extend(kit.copy());
    let config = after
        .get(CONFIG)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_else(|| "{}\n".into());
    let version = kit.check.version.unwrap_or(1);
    after.insert(
        CONFIG.into(),
        kits_in(&config, &[(name.to_string(), Some(version))])?.into_bytes(),
    );
    Ok(diff(files, &after))
}

/// Applies `target` to the deck `files` over `scope` as one edit through `apply_edit`: the
/// plan, its patch and the outcome of the check that keeps or refuses it, with the edited
/// files when kept. `typeslides kit apply` runs it.
pub fn apply_kit(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    target: KitTarget<'_>,
    scope: &KitScope,
    answers: &KitAnswers,
) -> Result<(KitApplyPlan, EditOutcome, Option<Files>), QueryError> {
    let registry = Registry::shared();
    let tree = evaluate(files, entry)
        .map_err(|e| QueryError::edit(e.to_string()))?
        .root;
    let built = build(files, entry, fonts).map_err(|e| QueryError::edit(e.to_string()))?;
    let plan = kit_apply_plan(registry, files, &tree, &built, target, scope, fonts)?;
    let edits = kit_apply_edits(registry, files, &tree, target, &plan, answers)?;
    let (outcome, kept) = apply_edit(files, entry, fonts, &EditRequest::source(edits), None)?;
    Ok((plan, outcome, kept))
}

/// The kit copies a deck holds and the versions its config records, for a screen that lists
/// them: each copy's name and the version it is.
pub fn deck_kits(files: &Files) -> Vec<(String, Option<u32>)> {
    let pins = KitPins::of_files(files);
    kits::copies(files)
        .into_iter()
        .map(|k| {
            let v = pins.get(&k);
            (k, v)
        })
        .collect()
}
