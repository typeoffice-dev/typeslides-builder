//! Building a deck from a component tree.

use std::collections::BTreeSet;

use super::index::Outside;
use super::memo::MadeSlide;
use super::*;
use crate::deck_components::DeckComponents;
use crate::kinds::{PageMaster, SLIDE};
use crate::kits;
use crate::library::ExpandedTree;
use crate::library::pins::{self, Pins};
use crate::tags;
use typecore_registry::authored::AuthoredNumbers;
use typecore_registry::node::Children;
use typecore_registry::sites::{UnitTable, listed_at};
use typecore_registry::steps::{block_on, yield_now};
use typeslides_model::page_master::{default_notes_page_master, first_theme};

/// Builds a deck from the tree its sources evaluated to, or reports why it cannot.
/// `files` are the deck folder's files by deck path; the deck takes those its parts refer
/// to, in the store `files` keeps them in ([`DocumentFiles::put`]). The modules' lint profiles
/// come from every file that reads as UTF-8, so every file is read, released ones included;
/// a caller whose files release bytes passes its profiles to [`build_deck_with`].
pub fn build_deck(
    registry: &Registry,
    root: &Node,
    files: &dyn DocumentFiles,
) -> Result<Built, Vec<Diagnostic>> {
    let read: Vec<(&str, FileBytes<'_>)> = files
        .paths()
        .filter_map(|path| Some((path, files.read(path).ok()?)))
        .collect();
    let modules = read
        .iter()
        .filter_map(|(path, bytes)| Some((*path, std::str::from_utf8(bytes).ok()?)));
    let profiles = Profiles::new(modules, &ProfileRules::default());
    block_on(build(registry, root, files, &profiles, None, None))
}

/// [`build_deck`] with each module checked by the profile `profiles` gives it.
pub fn build_deck_with(
    registry: &Registry,
    root: &Node,
    files: &dyn DocumentFiles,
    profiles: &Profiles,
) -> Result<Built, Vec<Diagnostic>> {
    block_on(build(registry, root, files, profiles, None, None))
}

/// Builds a deck as [`build_deck_with`] does, taking from `memo` each slide whose inputs
/// equal the last build's, and keeping this build's slides in it for the next.
pub fn build_deck_reusing(
    registry: &Registry,
    root: &Node,
    files: &dyn DocumentFiles,
    profiles: &Profiles,
    memo: &mut SlideMemo,
) -> Result<Built, Vec<Diagnostic>> {
    block_on(build(registry, root, files, profiles, Some(memo), None))
}

/// [`build_deck_reusing`] run in steps ([`typecore_registry::steps`]): it yields after each
/// slide it builds, and after each slide a stage before or after them reads anew.
pub async fn build_deck_stepping(
    registry: &Registry,
    root: &Node,
    files: &dyn DocumentFiles,
    profiles: &Profiles,
    memo: &mut SlideMemo,
) -> Result<Built, Vec<Diagnostic>> {
    build(registry, root, files, profiles, Some(memo), None).await
}

/// [`build_deck_stepping`] of a deck whose slides other than those at `wanted` are built
/// without their content: each keeps its key and layout and holds no element, so the deck has the
/// slides, sections and links of the whole and a slide at `wanted` is what the whole's build
/// makes of it. A number past the last slide is the last. What is built is for showing those
/// slides until the whole deck is built, from the same `memo`, which gives the slides it kept
/// back.
pub async fn build_deck_preview_stepping(
    registry: &Registry,
    root: &Node,
    files: &dyn DocumentFiles,
    profiles: &Profiles,
    memo: &mut SlideMemo,
    wanted: &BTreeSet<usize>,
) -> Result<Built, Vec<Diagnostic>> {
    build(registry, root, files, profiles, Some(memo), Some(wanted)).await
}

/// How many of `findings` are errors.
fn errors(findings: &[Diagnostic]) -> usize {
    findings.iter().filter(|d| d.is_error()).count()
}

async fn build(
    registry: &Registry,
    root: &Node,
    files: &dyn DocumentFiles,
    profiles: &Profiles,
    memo: Option<&mut SlideMemo>,
    preview: Option<&BTreeSet<usize>>,
) -> Result<Built, Vec<Diagnostic>> {
    let mut writer = Writer::new(registry, registry);
    writer.profiles = Some(profiles.clone());
    let mut preserved = BTreeMap::new();
    // Preserved files are taken only as listed, unchanged, in the manifest an import wrote.
    let mut listing_findings = Vec::new();
    if let Ok(manifest) = files.read(MANIFEST) {
        match serde_json::from_slice::<serde_json::Value>(&manifest) {
            Ok(value) => {
                for entry in value["files"].as_array().into_iter().flatten() {
                    let (Some(path), Some(sha)) =
                        (entry["path"].as_str(), entry["sha256"].as_str())
                    else {
                        continue;
                    };
                    match files.read(path) {
                        Ok(bytes) if hex_sha256(&bytes) == sha => {
                            if let Ok(text) = String::from_utf8(bytes.to_vec()) {
                                preserved.insert(path.to_string(), text);
                            }
                        }
                        Ok(_) => listing_findings.push(format!(
                            "{path} differs from what {MANIFEST} records: a preserved file is kept as read"
                        )),
                        Err(AssetError::Unknown(_)) => listing_findings.push(format!("{MANIFEST} lists {path}, which the deck lacks")),
                        Err(e) => listing_findings.push(format!("{MANIFEST} lists {path}: {e}")),
                    }
                }
            }
            Err(e) => listing_findings.push(format!("{MANIFEST}: {e}")),
        }
    }
    writer.preserved = Arc::new(preserved);
    let language = builds::text_language(root).map(str::to_owned);
    let mut b = Builder::new(registry, writer, slide_size(root), language);
    let mut slides = memo.map(|m| Slides::new(m, &b.writer.preserved));
    for message in listing_findings {
        b.finding(Code::PreservedInvalid, Site::default(), message);
    }
    // The unit rule reads library calls as written, and elsewhere only the numbers an
    // element states.
    let (mut written, numbers) = registry
        .written(root, profiles, slides.as_mut().map(|s| s.written()))
        .await;
    b.settled = slides.as_mut().is_some_and(|s| s.written().settled);
    b.writer.findings.extend(written.units.iter().cloned());
    b.writer
        .findings
        .extend(written.convenience.iter().cloned());
    b.writer.authored_numbers = AuthoredNumbers::of(numbers);
    b.sites.library_calls = std::mem::take(&mut written.calls);
    // The library versions the deck pins, and what the library has newer than them.
    let config = files
        .read(pins::CONFIG)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes.to_vec()).ok());
    let pins = config.as_deref().map(Pins::of_config).unwrap_or_default();
    b.writer
        .findings
        .extend(registry.pin_findings(&pins, config.as_deref()));
    b.writer
        .findings
        .extend(registry.update_notices_of(&written.uses, &pins));
    // Library components expand first, so everything after reads registered components.
    // The deck's own components answer the calls they name (`docs/design/component-model.md`,
    // library components and document components).
    let components = DeckComponents::of_files(registry, files);
    if let Some(slides) = slides.as_mut() {
        slides.keep_components(&components);
    }
    b.writer
        .findings
        .extend(components.findings().iter().cloned());
    // The kits the deck copies, against the versions its config records.
    b.writer.findings.extend(kits::deck_findings(files));
    let deck_components = (!components.is_empty()).then_some(&*components);
    let ExpandedTree {
        root: expanded,
        findings,
        structure,
    } = match slides.as_mut() {
        Some(slides) => {
            let (expansions, unchanged) = slides.expansions();
            registry
                .expand_tree_reusing(root, expansions, unchanged, deck_components, &pins)
                .await
        }
        None => registry.expand_tree_with(root, deck_components, &pins),
    };
    let root = &expanded;
    b.writer.findings.extend(findings);
    // A reference to no slide is an error the deck is built with: what stands in its place
    // says there is no such slide.
    let built_with = errors(&structure);
    b.writer.findings.extend(structure);
    if root.component != "Presentation" {
        return Err(vec![
            Diagnostic::new(
                Code::ChildNotAllowed,
                format!("a deck is a Presentation, not a {}", root.component),
            )
            .expected(["Presentation"])
            .at(root),
        ]);
    }
    let mut deck = Deck::default();
    let mut notes_master = None;
    let mut slide_nodes = Vec::new();
    let mut custom_shows = Vec::new();
    let mut imported_legacy_authors = Vec::new();
    let mut master_keys = BTreeSet::new();
    let mut master_runs = Vec::new();
    // The questions of the unit rule asked for the parts met so far that are no master's.
    let mut asked = 0;
    // The runs of the notes master's and the handout master's shapes, by their parts.
    let mut page_master_runs = Vec::new();
    let slotted = b.slotted("Presentation", root);
    // Comment authors written as the authors parts, as an imported deck writes them: read
    // before any slide, whose comments name their authors against the list.
    let mut imported_authors = Vec::new();
    for (_, child) in slotted.iter().filter(|(slot, _)| *slot == "authors") {
        let Child::Node(n) = child else { continue };
        let list: p188::AuthorList = b.settings(n, "p188:CT_AuthorList", "p188:authorLst");
        imported_authors.extend(list.author);
    }
    b.imported_authors = match slides.as_mut() {
        Some(slides) => slides.listed_authors(imported_authors),
        None => Arc::new(ListedAuthors::of(imported_authors)),
    };
    for (slot, child) in slotted {
        let Child::Node(n) = child else { continue };
        match slot {
            "masters" => {
                let index = deck.masters.len();
                b.check_master_key(n, &mut master_keys);
                let (master, run) = match slides.as_mut() {
                    Some(slides) => {
                        // A master keeps the questions of its own build itself.
                        let numbers = &b.writer.authored_numbers;
                        slides.keep_asked(numbers.answers_in(asked..numbers.asked()));
                        let made = b.master_memoized(n, index, slides);
                        asked = b.writer.authored_numbers.asked();
                        made
                    }
                    None => {
                        let master = b.master(n, index);
                        b.record_roots(n, &master);
                        (master, b.take_run())
                    }
                };
                master_runs.push(run);
                deck.masters.push(master);
            }
            "notesMaster" => {
                notes_master = Some(b.notes_master(n));
                let id = PageMaster::Notes.id();
                b.sites.roots.insert(id.clone(), Site::from(&**n));
                page_master_runs.push((id, b.take_run()));
            }
            "handoutMaster" => {
                deck.handout_master = Some(b.handout_master(n));
                let id = PageMaster::Handout.id();
                b.sites.roots.insert(id.clone(), Site::from(&**n));
                page_master_runs.push((id, b.take_run()));
            }
            "presentationProperties" => {
                let (properties, rels) =
                    b.part("p:CT_PresentationProperties", "p:presentationPr", n, slot);
                deck.presentation_properties = Some(properties);
                deck.presentation_properties_rels = rels;
            }
            "viewProperties" => {
                let (view, rels) = b.part("p:CT_ViewProperties", "p:viewPr", n, slot);
                deck.view_properties = Some(view);
                deck.view_properties_rels = rels;
            }
            "tableStyles" => {
                let (styles, rels) = b.part("a:CT_TableStyleList", "a:tblStyleLst", n, slot);
                deck.table_styles = Some(styles);
                deck.table_styles_rels = rels;
            }
            "themeVariants" => {
                let (list, rels) = b.part::<thm15::ThemeVariantList>(
                    "thm15:CT_ThemeVariantList",
                    "thm15:themeVariantLst",
                    n,
                    "themeVariants",
                );
                deck.theme_variants = Some(list);
                deck.theme_variant_rels = rels;
            }
            "authors" => {}
            "legacyAuthors" => {
                let list: p::CommentAuthorList =
                    b.settings(n, "p:CT_CommentAuthorList", "p:cmAuthorLst");
                imported_legacy_authors.extend(list.cm_author);
            }
            "slides" => slide_nodes.push((None, n)),
            "customShows" => custom_shows.push(n),
            "sections" => {
                let name = match n.props.get("name") {
                    Some(Prop::String(s)) => s.clone(),
                    _ => {
                        b.finding(Code::RequiredMissing, n, "a Section needs a name".into());
                        String::new()
                    }
                };
                deck.sections.push(Section {
                    name,
                    slides: Vec::new(),
                });
                let section = deck.sections.len() - 1;
                for (_, c) in b.slotted("Section", n) {
                    if let Child::Node(s) = c {
                        slide_nodes.push((Some(section), s));
                    }
                }
            }
            _ => b.finding(
                Code::ChildNotAllowed,
                n,
                format!("a Presentation takes no {} here", n.component),
            ),
        }
    }
    let mut slide_sources = Vec::with_capacity(slide_nodes.len());
    let mut comments = Vec::with_capacity(slide_nodes.len());
    if let Some(progress) = slides.as_ref().and_then(|s| s.progress()) {
        progress.start_parts(slide_nodes.len());
    }
    let outside = Outside::of(
        &deck.masters,
        master_runs,
        slides.as_ref().and_then(|s| s.outside()),
    );
    b.sites.parts.outside = match page_master_runs.is_empty() {
        true => Arc::clone(outside.parts()),
        // The page masters' runs join the masters' parts, one entry each.
        false => {
            let mut parts = (**outside.parts()).clone();
            parts.extend(
                page_master_runs
                    .into_iter()
                    .filter(|(_, run)| !run.is_empty()),
            );
            Arc::new(parts)
        }
    };
    if let Some(slides) = slides.as_mut() {
        slides.keep_outside(outside);
    }
    // A number past the last slide is the last.
    let last = slide_nodes.len().saturating_sub(1);
    let preview: Option<BTreeSet<usize>> =
        preview.map(|wanted| wanted.iter().map(|s| (*s).min(last)).collect());
    // The slide table of the last build holds while every slide keeps its index, its key and
    // the element that lists it.
    // The plans the masters and their layouts made; every plan after them is a slide's, in
    // slide order.
    let outside_plans = b.plan.parts.len();
    if let Some(slides) = slides.as_mut() {
        slides.keep_asked(b.writer.authored_numbers.answers_since(asked));
    }
    let previous_table = slides.as_ref().and_then(|s| s.table());
    let mut same_table = previous_table.is_some();
    for (i, (section, node)) in slide_nodes.into_iter().enumerate() {
        slide_sources.push(&**node);
        let stood = slides.as_ref().map(|s| s.stood());
        // A preview builds the slide it is for and holds the others without their content,
        // which the memo does not keep: the build of the whole takes them as built new.
        let made = match (&preview, slides.as_mut()) {
            (Some(wanted), Some(slides)) if !wanted.contains(&i) => {
                // Only the layout stays: a property that names a shape of the slide (an
                // animation's target, a morph's pair) would name one it does not hold.
                let emptied = Node {
                    children: Children::default(),
                    props: node
                        .props
                        .iter()
                        .filter(|(name, _)| name.as_str() == "layout")
                        .map(|(name, prop)| (name.clone(), prop.clone()))
                        .collect(),
                    ..Node::clone(node)
                };
                slides.leave_unkept();
                b.slide_made(&emptied, i)
            }
            (_, Some(slides)) => b.slide_memoized(node, i, slides),
            (_, None) => b.slide_made(node, i),
        };
        let MadeSlide {
            slide,
            site,
            comments: comment_sites,
            run,
        } = made;
        comments.push(comment_sites);
        b.sites.parts.units.push(run);
        same_table = same_table
            && previous_table.as_ref().is_some_and(|t| {
                t.order.get(i).is_some_and(|id| *id.key == *slide.key)
                    && t.listed_by
                        .get(i)
                        .is_some_and(|l| l.as_ref() == listed_at(&site))
            });
        b.sites.units.push(site);
        if let Some(section) = section {
            deck.sections[section].slides.push(slide.key.clone());
        }
        deck.slides.push(slide);
        if let Some(progress) = slides.as_ref().and_then(|s| s.progress()) {
            progress.part_built();
        }
        // A slide taken where it stands is no step of its own: the build yields after every
        // other slide.
        if stood.is_none() || stood == slides.as_ref().map(|s| s.stood()) {
            yield_now().await;
        }
    }
    let table = match previous_table {
        Some(table) if same_table && table.order.len() == deck.slides.len() => table,
        before => Arc::new(UnitTable::of(
            deck.slides
                .iter()
                .map(|slide| PartId::new(SLIDE, &slide.key))
                .collect(),
            b.sites
                .units
                .iter()
                .map(|site| listed_at(site).cloned())
                .collect(),
            before.as_deref(),
        )),
    };
    if let Some(slides) = slides.as_mut() {
        slides.keep_table(Arc::clone(&table));
    }
    b.sites.parts.table = table;
    let slides_asked = b.writer.authored_numbers.asked();
    if !deck.sections.is_empty()
        && deck.sections.iter().map(|s| s.slides.len()).sum::<usize>() != deck.slides.len()
    {
        b.finding(
            Code::ChildNotAllowed,
            root.source.as_ref(),
            "when a deck has sections, every slide is in one".into(),
        );
    }
    let default_notes_master =
        deck.slides.iter().any(|s| s.notes.is_some()) && notes_master.is_none();
    if default_notes_master {
        // A notes page follows the notes master; a deck that writes notes and no master
        // gets PowerPoint's default one with the first master's theme, laid out once the
        // slide and notes page sizes are known.
        let empty = Node::new("NotesMaster");
        let mut nm = b.notes_master(&empty);
        (nm.theme, nm.theme_rels) = first_theme(&deck);
        notes_master = Some(nm);
    }
    deck.notes_master = notes_master;

    let mut props = root.props.clone();
    if !props.contains_key("notesSize") {
        props
            .entry("notesSz".into())
            .or_insert_with(default_notes_size);
    }
    if let Some(package) = props.remove("package") {
        (deck.package_kind, deck.strict) = b.package(&package, root.source.as_ref());
    }
    if let Some(files) = props.remove("documentFiles") {
        deck.document_files = b.document_files(&files, root.source.as_ref());
    }
    match props.remove("customXml") {
        None => {}
        Some(Prop::List(items)) => {
            for item in items {
                let path = |o: &BTreeMap<String, Prop>, k: &str| match o.get(k) {
                    Some(Prop::String(s)) => Some(s.clone()),
                    _ => None,
                };
                match item {
                    Prop::Object(o) if path(&o, "item").is_some() => {
                        deck.custom_xml.push(CustomXmlItem {
                            item: path(&o, "item").unwrap_or_default(),
                            properties: path(&o, "properties"),
                        })
                    }
                    _ => b.finding(
                        Code::ValueInvalid,
                        root.source.as_ref(),
                        "a customXml entry is { item, properties }".into(),
                    ),
                }
            }
        }
        Some(_) => b.finding(
            Code::ValueInvalid,
            root.source.as_ref(),
            "customXml is a list of { item, properties }".into(),
        ),
    }
    if let Some(parts) = props.remove("preservedParts") {
        deck.preserved_parts = b.preserved_parts(&parts, root.source.as_ref());
    }
    let printer_settings = match props.remove("printerSettings") {
        Some(Prop::String(path)) => Some(path),
        Some(_) => {
            b.finding(
                Code::ValueInvalid,
                root.source.as_ref(),
                "printerSettings is a path".into(),
            );
            None
        }
        None => None,
    };
    if !custom_shows.is_empty() {
        let shows = custom_shows
            .iter()
            .enumerate()
            .map(|(i, n)| b.custom_show(n, i, &deck))
            .collect();
        props.insert(
            "custShowLst".into(),
            object([("custShow", Prop::List(shows))]),
        );
    }
    let mut presentation = Node::new("Presentation");
    presentation.props = props;
    presentation.source = root.source.clone();
    let (presentation, presentation_rels) = b.part(
        "p:CT_Presentation",
        "p:presentation",
        &presentation,
        "presentation",
    );
    deck.presentation = presentation;
    // PowerPoint 16.114 draws a deck's embedded faces only where the presentation states
    // embedTrueTypeFonts (TypeCORE's testing/powerpoint-probes/undrawn-parts, font-attrs-*), so an
    // authored deck listing faces states it unless its author set it. An imported deck keeps
    // what it read: one that left it out drew its faces as substitutes and still does.
    if deck.presentation.embedded_font_lst.is_some()
        && deck.presentation.embed_true_type_fonts.is_none()
        && profiles.at(root.source.as_ref()) != Some(Profile::Imported)
    {
        deck.presentation.embed_true_type_fonts = Some(true);
    }
    deck.presentation_rels = presentation_rels;
    if default_notes_master {
        match default_notes_page_master(&deck) {
            Ok(master) => {
                if let Some(nm) = deck.notes_master.as_mut() {
                    nm.master = master;
                }
            }
            Err(e) => b.finding(
                Code::PartInvalid,
                root.source.as_ref(),
                format!("the default notes master: {}", e.message),
            ),
        }
    }
    if let Some(path) = printer_settings {
        deck.presentation_rels.push(Relationship {
            id: "rIdP1".into(),
            kind: RelKind::PrinterSettings,
            target: RelTarget::Asset(path),
        });
    }
    deck.charts = std::mem::take(&mut b.charts);
    deck.extended_charts = std::mem::take(&mut b.extended_charts);
    deck.diagrams = std::mem::take(&mut b.diagrams);
    deck.authors = b.imported_authors.list.clone();
    deck.authors.append(&mut b.authors);
    deck.tags = tags::parts_mut(&mut b.writer)
        .map(|parts| std::mem::take(&mut parts.tags))
        .unwrap_or_default();
    deck.legacy_authors = imported_legacy_authors;
    deck.legacy_authors
        .extend(b.legacy_authors.drain(..).map(|(a, _)| a));
    let bakes = slides.as_ref().map(Slides::bakes).unwrap_or_default();
    bakes.begin();
    b.resolve_targets(&mut deck, files, &bakes);
    // A preview names the pictures of its slides only: what the others name stays for the
    // whole deck's build.
    if preview.is_none() {
        bakes.finish();
    }
    b.check_slides(&deck, &slide_sources, profiles, slides.as_mut())
        .await;
    let (comment_index, tally) = match slides {
        Some(mut slides) => {
            slides.keep_asked(b.writer.authored_numbers.answers_since(slides_asked));
            slides.expansions().0.keep(&expanded);
            slides.finish()
        }
        None => (
            CommentIndex::of(
                deck.slides
                    .iter()
                    .zip(&comments)
                    .map(|(slide, sites)| (slide.key.as_str(), &sites[..])),
            ),
            SlideTally::of(deck.slides.iter().map(AsRef::as_ref)),
        ),
    };

    if errors(&b.writer.findings) > built_with {
        Err(b.writer.findings)
    } else {
        // Masters, then slide layouts, then slides, each in deck order: the order the layout
        // lays the parts out in. The slides' plans stand in that order already, so only the
        // masters' and layouts' are sorted, which no slide adds to.
        let mut outside: Vec<(PartRef, Arc<PartPlan>)> = b.plan_parts[..outside_plans]
            .iter()
            .copied()
            .zip(b.plan.parts[..outside_plans].iter().cloned())
            .collect();
        outside.sort_by_key(|(part, _)| *part);
        for (at, (part, plan)) in outside.into_iter().enumerate() {
            b.plan_parts[at] = part;
            b.plan.parts[at] = plan;
        }
        debug_assert!(b.plan_parts[outside_plans..].is_sorted());
        let layout = std::mem::take(&mut b.plan);
        let plan_parts = std::mem::take(&mut b.plan_parts);
        Ok(Built {
            deck,
            layout,
            plan_parts,
            diagnostics: b.writer.findings,
            sites: b.sites,
            comments,
            comment_index,
            tally,
        })
    }
}
