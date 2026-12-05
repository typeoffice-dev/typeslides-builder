//! The conformance checks of a deck's designs (`docs/design/component-model.md`, conformance
//! checks): what `validate` reports of every design under the deck's `components/`, and what
//! `apply_edit` reports of the designs an edit writes. A design is checked by its records'
//! rules, then by the registry's checks of what it draws, the same checks a library design
//! takes ([`Registry::check_subject`]), each sample evaluated through the JSX runtime as the
//! deck's own calls are, then by its full sample built on the deck's masters through the
//! authoring build: an error of the build fails the design with the error's own code. The
//! samples are evaluated beside the deck's files, which are read, not copied.

use std::collections::BTreeMap;
use std::iter;
use std::sync::Arc;

use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_model::assets::{AssetError, AssetId, Assets, DocumentFiles, FileBytes};
use typecore_registry::{Child, Code, Node, Prop, Source};
use typeslides_doc::{Diagnostic, evaluate};
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    Check, DESIGN_PROP, DeckComponents, FOLDER, Failure, Level, RoleKind, SampleSpec, Subject,
};
use typeslides_registry::kits::{KITS, KitEntry, design_id, kit_entry};

use crate::patterns::{js, jsx};
use crate::previews::{build_scratch, deck_picture, errors, on_stage, stage};

/// The module a design's sample call is evaluated from, beside the deck's own.
const SAMPLE_MODULE: &str = ".typeslides/design-sample.tsx";

/// A deck's files with one module more, the sample's.
struct WithSample<'f> {
    base: &'f Files,
    module: &'f str,
}

impl DocumentFiles for WithSample<'_> {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        Box::new(
            self.base
                .keys()
                .map(String::as_str)
                .chain(iter::once(SAMPLE_MODULE)),
        )
    }

    fn contains(&self, path: &str) -> bool {
        path == SAMPLE_MODULE || self.base.contains_key(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        if path == SAMPLE_MODULE {
            return Ok(FileBytes::Borrowed(self.module.as_bytes()));
        }
        self.base.read(path)
    }

    fn id(&self, path: &str) -> Result<AssetId, AssetError> {
        if path == SAMPLE_MODULE {
            return Ok(AssetId::of(self.module.as_bytes()));
        }
        self.base.id(path)
    }

    fn assets(&self) -> Assets {
        self.base.assets()
    }

    fn put(&self, path: &str, assets: &mut Assets) -> Result<AssetId, AssetError> {
        self.base.put(path, assets)
    }
}

/// The sample module of `call`: its default export the call, keyed `sample`, the library tags
/// it names imported; a deck component's tag needs no import.
fn sample_module(registry: &Registry, call: &Node) -> String {
    let mut tags = vec![call.component.as_str()];
    tags.extend(call.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(n.component.as_str()),
        Child::Text(_) => None,
    }));
    tags.retain(|t| registry.contract(t).is_some());
    tags.sort_unstable();
    tags.dedup();
    let import = if tags.is_empty() {
        String::new()
    } else {
        format!(
            "import {{ {} }} from \"@typeslides/library\";\n",
            tags.join(", ")
        )
    };
    let inner: String = call.children.iter().map(jsx).collect();
    format!(
        "{import}\nexport default <{tag} key=\"sample\" {{...{props}}}>{inner}</{tag}>;\n",
        tag = call.component,
        props = js(&Prop::Object(call.props.clone())),
    )
}

/// `call` as the JSX runtime evaluates it beside `files`: the call with what its design drew as
/// its children; the evaluation's errors where it does not evaluate.
pub(crate) fn evaluated(
    registry: &Registry,
    files: &Files,
    call: &Node,
) -> Result<Node, Vec<Diagnostic>> {
    let module = sample_module(registry, call);
    let with_sample = WithSample {
        base: files,
        module: &module,
    };
    match evaluate(&with_sample, SAMPLE_MODULE) {
        Ok(e) => match e.diagnostics.iter().find(|d| d.is_error()) {
            Some(_) => Err(e
                .diagnostics
                .into_iter()
                .filter(Diagnostic::is_error)
                .collect()),
            None => Ok(e.root),
        },
        Err(e) => {
            let found: Vec<Diagnostic> = e
                .diagnostics()
                .into_iter()
                .filter(Diagnostic::is_error)
                .collect();
            Err(if found.is_empty() {
                vec![Diagnostic::new(
                    Code::LibraryInvalid,
                    format!("the sample does not evaluate: {e}"),
                )]
            } else {
                found
            })
        }
    }
}

/// `node` and what it holds without the sample module's frame among the calls they were built
/// in: its span holds the sample's values, so two samples that differ in a value the design
/// does not draw draw the same tree.
fn without_sample(node: &mut Node) {
    node.call_stack.retain(|s| s.file != SAMPLE_MODULE);
    for c in node.children.iter_mut() {
        if let Child::Node(n) = c {
            without_sample(n);
        }
    }
}

fn at_file(d: Diagnostic, file: &str) -> Diagnostic {
    d.at(Some(Source {
        file: file.to_string(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 1,
    }))
}

/// Every check `design` of the deck component or deck design folder `tag` fails, as the
/// diagnostics `validate` and `apply_edit` report for it; `tree` is the deck's evaluated tree,
/// whose masters the sample is built on. A design that conforms gives none.
pub fn deck_design_diagnostics(
    registry: &Registry,
    files: &Files,
    tree: &Node,
    fonts: Option<&Arc<AppFonts>>,
    tag: &str,
    design: &str,
) -> Vec<Diagnostic> {
    let deck = DeckComponents::of_files(registry, files);
    let folder = format!("{FOLDER}/{tag}");
    // A kit design's files stand in the kit's copy.
    let entry = deck.get(tag).and_then(|c| c.designs.get(design));
    let record = entry.map_or_else(
        || format!("{folder}/designs/{design}.json"),
        |d| d.path.clone(),
    );
    let module = entry
        .and_then(|d| d.module.clone())
        .unwrap_or_else(|| format!("{folder}/designs/{design}.tsx"));
    let own = [format!("{folder}/component.json"), record.clone(), module];
    let mut out: Vec<Diagnostic> = deck
        .findings()
        .iter()
        .filter(|d| {
            d.source
                .as_ref()
                .is_some_and(|s| own.contains(&s.file) || s.file == folder)
        })
        .cloned()
        .collect();
    if out.iter().any(Diagnostic::is_error) {
        return out;
    }
    let Some(Ok(drawing)) = deck.drawing(registry, tag, design) else {
        return out;
    };
    let subject = Subject::of_deck(registry, &deck, &drawing);
    let fail = |f: &Failure| at_file(f.diagnostic_of(tag, design), &record);
    let mut call = match subject.sample_call(&SampleSpec::default()) {
        Ok(c) => c,
        Err(message) => {
            out.push(fail(&Failure {
                check: Check::Build,
                message,
                code: None,
            }));
            return out;
        }
    };
    // The full sample evaluates, or the design fails with the evaluation's own codes.
    if let Err(found) = evaluated(registry, files, &call) {
        out.extend(found.into_iter().map(|d| {
            at_file(
                Diagnostic::new(d.code, format!("design {design} of {tag}: {}", d.message)),
                &record,
            )
        }));
        return out;
    }
    let draw = |props: BTreeMap<String, Prop>, children: Vec<Child>| {
        let mut sample = Node::new(tag).keyed("sample");
        sample.props = props;
        sample
            .props
            .insert(DESIGN_PROP.into(), Prop::String(design.to_string()));
        sample.children = children.into();
        let drawn = evaluated(registry, files, &sample).map_err(|found| {
            found
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        let mut out = Node::new("Drawn");
        // A values design over a library design draws through the registry's expansion of the
        // library design, which the JSX runtime leaves to the build.
        match deck.library_call(registry, &drawn, design) {
            Some(call) => {
                let expanded = registry.expand(&call).map_err(|d| d.to_string())?;
                out.children = vec![Child::from(expanded)].into();
            }
            None => out.children = drawn.children,
        }
        without_sample(&mut out);
        Ok((out, Vec::new()))
    };
    let failures = registry.check_subject(&subject, &draw);
    out.extend(failures.iter().map(fail));
    if !failures.is_empty() {
        return out;
    }
    // A picture role shows a picture of the deck folder in the build.
    if let Some(path) = deck_picture(files) {
        for role in subject.roles.iter().filter(|r| r.kind == RoleKind::Picture) {
            if call.props.contains_key(&role.name) {
                call.props
                    .insert(role.name.clone(), Prop::String(path.clone()));
            }
        }
    }
    let Ok(drawn) = evaluated(registry, files, &call) else {
        return out;
    };
    let call = match subject.level {
        Level::Slide => drawn,
        Level::Block => on_stage(drawn),
    };
    let Ok(stage) = stage(tree, None) else {
        return out;
    };
    let found = match build_scratch(&stage, vec![call], files, fonts) {
        Ok(scratch) => errors(&scratch.deck)
            .into_iter()
            .chain(errors(&scratch.slides[0]))
            .collect(),
        Err(stopped) => stopped,
    };
    out.extend(found.iter().map(fail));
    out
}

/// The `(component, design)` pairs of every design the deck declares.
pub fn deck_designs(registry: &Registry, files: &Files) -> Vec<(String, String)> {
    DeckComponents::of_files(registry, files)
        .iter()
        .flat_map(|c| {
            c.designs
                .keys()
                .map(|d| (c.tag.clone(), d.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The `(component, design)` pairs of the designs whose files `paths` name: a design's record
/// or module, or every design of a component whose contract is named.
pub fn designs_written<'p>(
    registry: &Registry,
    files: &Files,
    paths: impl IntoIterator<Item = &'p String>,
) -> Vec<(String, String)> {
    let all = deck_designs(registry, files);
    let mut out: BTreeMap<(String, String), ()> = BTreeMap::new();
    for path in paths {
        // A kit copy's design, which a call names `"<kit>/<design>"`.
        if let Some((kit, rest)) = path
            .strip_prefix(KITS)
            .and_then(|r| r.strip_prefix('/'))
            .and_then(|r| r.split_once('/'))
        {
            if let Some(KitEntry::Design {
                component, design, ..
            }) = kit_entry(rest)
            {
                let id = design_id(kit, design);
                if all.iter().any(|(t, d)| t == component && *d == id) {
                    out.insert((component.to_string(), id), ());
                }
            }
            continue;
        }
        let Some(rest) = path.strip_prefix(FOLDER).and_then(|r| r.strip_prefix('/')) else {
            continue;
        };
        let Some((tag, file)) = rest.split_once('/') else {
            continue;
        };
        let design = file
            .strip_prefix("designs/")
            .and_then(|f| f.strip_suffix(".json").or_else(|| f.strip_suffix(".tsx")));
        for (t, d) in &all {
            let hit = match (file, design) {
                ("component.json", _) => t == tag,
                (_, Some(id)) => t == tag && d == id,
                _ => false,
            };
            if hit {
                out.insert((t.clone(), d.clone()), ());
            }
        }
    }
    out.into_keys().collect()
}

/// The diagnostics of every design of `designs` on the deck `files` evaluated to `tree`.
pub fn designs_diagnostics(
    registry: &Registry,
    files: &Files,
    tree: Option<&Node>,
    fonts: Option<&Arc<AppFonts>>,
    designs: &[(String, String)],
) -> Vec<Diagnostic> {
    let Some(tree) = tree else {
        return Vec::new();
    };
    designs
        .iter()
        .flat_map(|(tag, design)| {
            deck_design_diagnostics(registry, files, tree, fonts, tag, design)
        })
        .collect()
}
