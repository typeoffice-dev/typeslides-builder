//! The child rules against the build (`docs/design/agent-authoring.md`, 「기계 검사」, 자식 규칙과
//! 빌드): every structure component and authoring-tier parent, written with each component name
//! as its child, is accepted by the build exactly where `Registry::accepted` says it takes that
//! child. A structure or authoring primitive parent is built in a deck; a library parent is
//! expanded as the deck builder expands it and its tree written. Schema parents use the element
//! writer's own targets, so a fixed seed samples 1,000 of their pairs each run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use typecore_doc::Files;
use typecore_registry::Accepted;
use typecore_registry::node::object;
use typecore_registry::variants::VARIANT;
use typecore_registry::{Child, Code, Diagnostic, Node, Prop, Source};
use typeslides_doc::{ENTRY, Evaluated, build_evaluated, evaluate, read_folder};
use typeslides_registry::Registry;
use typeslides_registry::meta::{ANY_PARENT, ChildRule, ComponentMeta, PropSource, Tier};
use typeslides_registry::{PRESENTATION_COMPONENTS, PRESENTATION_RECORDS};

/// The codes that say a child is not taken where it is written. `child-ambiguous` is not one:
/// the parent takes the child in more than one field, and the author names which.
const REFUSING: &[Code] = &[Code::ChildNotAllowed, Code::TextNotAllowed];

/// A deterministic sequence for the sample: the 64-bit LCG of Knuth's MMIX.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % below
    }
}

/// Where the probe child is written: its own file and line, so a diagnostic is attributed to it.
fn probe_source(line: u32) -> Source {
    Source {
        file: "probe.tsx".into(),
        line,
        column: 1,
        end_line: line,
        end_column: 2,
    }
}

fn refused_at(found: &[Diagnostic], line: u32) -> bool {
    found.iter().any(|d| {
        REFUSING.contains(&d.code)
            && d.source
                .as_ref()
                .is_some_and(|s| s.file == "probe.tsx" && s.line == line)
    })
}

/// The components a probe writes as children: all but `Variant`, which the variant selection
/// resolves into its parent's children before the build reads the tree, so no rule names it
/// and none of its own applies.
fn probed(metas: &[ComponentMeta]) -> Vec<&str> {
    metas
        .iter()
        .map(|m| m.name.as_ref())
        .filter(|n| *n != VARIANT)
        .collect()
}

#[test]
fn a_sample_of_schema_parents_takes_its_children_as_their_rule_says() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let metas = registry.metas();
    let parents: Vec<(&str, &'static str)> = metas
        .iter()
        .filter_map(|m| match (m.children, m.props) {
            (ChildRule::Schema(_), PropSource::Schema(ct)) if m.tier == Tier::Primitive => {
                Some((m.name.as_ref(), ct))
            }
            _ => None,
        })
        .collect();
    let names = probed(&metas);
    let mut lcg = Lcg(0x5eed_c41d);
    let mut wrong = Vec::new();
    let (mut taken, mut refused) = (0, 0);
    for i in 0..1_000 {
        let (parent, ct) = parents[lcg.next(parents.len())];
        let takes: Vec<String> = registry
            .accepted(parent)
            .map(|a| a.components.into_iter().collect())
            .unwrap_or_default();
        // Every other pair is one the rule takes, so both verdicts are sampled.
        let child = if i % 2 == 0 && !takes.is_empty() {
            takes[lcg.next(takes.len())].as_str()
        } else {
            names[lcg.next(names.len())]
        };
        let accepted = takes.iter().any(|t| t == child);
        // A library component is taken where what it expands to is; written bare, it would
        // not expand.
        let written = metas
            .iter()
            .find(|m| m.name == child)
            .and_then(|m| m.expands_to.filter(|_| registry.is_library(child)))
            .unwrap_or(child);
        let mut probe = Node::new(written);
        probe.source = Some(probe_source(1));
        let mut node = Node::new(parent);
        node.children = vec![Child::from(probe)].into();
        let prefix = ct.split(':').next().unwrap_or("a");
        let found = match registry.xml_from_node(ct, &format!("{prefix}:probe"), &node) {
            Ok(_) => Vec::new(),
            Err(found) => found,
        };
        let built_refuses = refused_at(&found, 1);
        if accepted {
            taken += 1;
        } else {
            refused += 1;
        }
        if accepted == built_refuses {
            wrong.push(format!(
                "{parent} > {child}: the rule {} it, the writer {} it: {:?}",
                if accepted { "takes" } else { "refuses" },
                if built_refuses { "refuses" } else { "takes" },
                found.iter().map(|d| &d.message).collect::<Vec<_>>(),
            ));
        }
    }
    assert!(
        taken >= 50 && refused >= 50,
        "taken {taken}, refused {refused}"
    );
    assert!(
        wrong.is_empty(),
        "{} of 1000:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

fn catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components/catalog")
}

/// The deck a catalog example stands in, as `tests/catalog.rs` builds it: the shared master and
/// the example's one slide, or the example itself when it writes a `Presentation`.
fn example_deck(name: &str) -> Option<Files> {
    let source = std::fs::read_to_string(catalog().join(format!("examples/{name}.tsx"))).ok()?;
    let shared = read_folder(&catalog().join("examples/_shared")).ok()?;
    let mut files: Files = shared
        .into_iter()
        .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
        .collect();
    // The deck pins the newest library, as a new deck does.
    files.insert(
        ".typeslides/config.json".to_string(),
        format!(
            "{{ \"library\": {} }}",
            typeslides_registry::Registry::shared()
                .newest_pins()
                .to_json()
        )
        .into_bytes(),
    );
    if source.contains("<Presentation") {
        files.insert(ENTRY.to_string(), source.into_bytes());
    } else {
        files.insert("example.tsx".to_string(), source.into_bytes());
        files.insert(
            ENTRY.to_string(),
            br#"import { Presentation } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";
import Example from "./example";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Example />
  </Presentation>
);
"#
            .to_vec(),
        );
    }
    Some(files)
}

/// The first node of `node`'s tree that is a `component`, depth first.
fn find_mut<'n>(node: &'n mut Node, component: &str) -> Option<&'n mut Node> {
    if node.component == component {
        return Some(node);
    }
    node.children.iter_mut().find_map(|c| match c {
        Child::Node(n) => find_mut(n, component),
        Child::Text(_) => None,
    })
}

fn find<'n>(node: &'n Node, component: &str) -> Option<&'n Node> {
    if node.component == component {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, component),
        Child::Text(_) => None,
    })
}

/// A deck holding a `parent` whose children the test writes: the parent's own catalog
/// example, or, for a parent with none, a bare `parent` written as a child of a host that takes
/// it (a group, a slide, the presentation, an alternate content).
fn host(registry: &Registry, parent: &str) -> Option<(Files, Evaluated)> {
    if let Some(files) = example_deck(parent) {
        let evaluated = evaluate(&files, ENTRY).ok()?;
        if find(&evaluated.root, parent).is_some() {
            return Some((files, evaluated));
        }
    }
    for outer in ["Group", "Slide", "Presentation", "AlternateContent"] {
        if outer == parent
            || !registry
                .accepted(outer)
                .is_some_and(|a| a.components.contains(parent))
        {
            continue;
        }
        let (files, mut evaluated) = host(registry, outer)?;
        let at = find_mut(&mut evaluated.root, outer)?;
        at.children.push(Child::from(Node::new(parent)));
        return Some((files, evaluated));
    }
    None
}

/// What building `evaluated` reports.
fn reported(files: &Files, evaluated: &Evaluated) -> Vec<Diagnostic> {
    match build_evaluated(evaluated, files, None) {
        Ok(built) => built.into_diagnostics(),
        Err(e) => e.diagnostics(),
    }
}

/// The node a probe of `name` writes: a component with a catalog example as its example calls
/// it, so a library component expands and an effect names its target, and any other bare.
fn probe(calls: &BTreeMap<String, Node>, name: &str, line: u32) -> Node {
    let mut node = calls.get(name).cloned().unwrap_or_else(|| Node::new(name));
    node.source = Some(probe_source(line));
    node.call_stack.clear();
    node
}

/// Each component's call as its catalog example writes it, keyed for a probe.
fn library_calls(names: &[&str]) -> BTreeMap<String, Node> {
    let mut calls = BTreeMap::new();
    for name in names {
        if let Some(files) = example_deck(name)
            && let Ok(evaluated) = evaluate(&files, ENTRY)
            && let Some(call) = find(&evaluated.root, name)
        {
            let mut call = call.clone();
            call.key = Some(format!("probe-{}", name.to_lowercase()));
            calls.insert((*name).to_string(), call);
        }
    }
    // `Kept` is written by the import, never authored, so it has no catalog example: its call
    // holds an imported emphasis effect's time node.
    calls.insert("Kept".to_string(), kept_call());
    calls
}

/// A `Kept` holding a colour change on the shape keyed `probe`.
fn kept_call() -> Node {
    let n = |v: f64| Prop::Number(v);
    let behaviour = object([(
        "animClr",
        object([
            ("clrSpc", "rgb".into()),
            ("dir", "cw".into()),
            (
                "cBhvr",
                object([
                    ("cTn", object([("dur", n(1000.0)), ("fill", "hold".into())])),
                    (
                        "tgtEl",
                        object([("spTgt", object([("spid", "probe".into())]))]),
                    ),
                    (
                        "attrNameLst",
                        object([("attrName", Prop::List(vec!["fillcolor".into()]))]),
                    ),
                ]),
            ),
            (
                "to",
                object([("srgbClr", object([("val", "C00000".into())]))]),
            ),
        ]),
    )]);
    let ctn = object([
        ("presetClass", "emph".into()),
        ("presetId", n(1.0)),
        ("presetSubtype", n(2.0)),
        ("fill", "hold".into()),
        ("stCondLst", object([("cond", object([("delay", n(0.0))]))])),
        ("childTnLst", behaviour),
    ]);
    let mut call = Node::new("Kept").prop("effect", object([("cTn", ctn)]));
    call.key = Some("probe-kept".to_string());
    call
}

/// One line of a mismatch between the rule and what was built.
fn mismatch(parent: &str, child: &str, takes: bool) -> String {
    format!(
        "{parent} > {child}: the rule {} it, the build {} it",
        if takes { "takes" } else { "refuses" },
        if takes { "refuses" } else { "takes" },
    )
}

/// What `parent` takes where the test writes it. A branch of alternate content takes what the
/// element it belongs to takes, and the test writes its alternate content in a group; an
/// `OleObject` in a shape tree is lifted into a graphic frame and written from its props alone.
fn expected(registry: &Registry, parent: &str) -> Accepted {
    match parent {
        "Choice" | "Fallback" => registry.accepted("Group").unwrap_or_default(),
        "OleObject" => Accepted::default(),
        _ => registry.accepted(parent).unwrap_or_default(),
    }
}

#[test]
fn every_structure_and_authoring_parent_takes_its_children_as_its_rule_says() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let metas = registry.metas();
    let names = probed(&metas);
    let calls = library_calls(&names);
    let structure: Vec<&str> = PRESENTATION_RECORDS
        .structure
        .iter()
        .map(|r| r.name)
        .collect();
    let parents: Vec<&str> = structure
        .iter()
        .copied()
        .chain(
            metas
                .iter()
                .filter(|m| {
                    m.tier == Tier::Authoring
                        && !registry.is_library(&m.name)
                        && !structure.contains(&m.name.as_ref())
                        && m.name != VARIANT
                })
                .map(|m| m.name.as_ref()),
        )
        .collect();
    let mut wrong = Vec::new();
    let mut unhosted = Vec::new();
    for parent in parents {
        let Some((files, evaluated)) = host(&registry, parent) else {
            unhosted.push(parent);
            continue;
        };
        let accepted = expected(&registry, parent);
        let mut probed = evaluated.clone();
        let at = find_mut(&mut probed.root, parent).expect("the host holds the parent");
        at.children = names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let line = u32::try_from(i + 1).expect("few components");
                Child::from(probe(&calls, name, line))
            })
            .collect();
        let found = reported(&files, &probed);
        for (i, name) in names.iter().enumerate() {
            let line = u32::try_from(i + 1).expect("few components");
            let takes = accepted.components.contains(*name);
            if takes == refused_at(&found, line) {
                let why: Vec<&str> = found
                    .iter()
                    .filter(|d| {
                        d.source
                            .as_ref()
                            .is_some_and(|s| s.file == "probe.tsx" && s.line == line)
                    })
                    .map(|d| d.message.as_str())
                    .collect();
                wrong.push(format!("{} {why:?}", mismatch(parent, name, takes)));
            }
        }
        // Text, in a build of its own: a text child carries no source of its own.
        let mut texted = evaluated.clone();
        let at = find_mut(&mut texted.root, parent).expect("the host holds the parent");
        at.children = vec![Child::Text("probe".into())].into();
        let text_refused = reported(&files, &texted)
            .iter()
            .any(|d| d.code == Code::TextNotAllowed);
        if accepted.text == text_refused {
            wrong.push(mismatch(parent, "text", accepted.text));
        }
    }
    assert!(unhosted.is_empty(), "no deck holds {unhosted:?}");
    assert!(
        wrong.is_empty(),
        "{} pairs:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The complex type a component writes, from its record.
fn ct_of(registry: &Registry, name: &str) -> Option<&'static str> {
    match registry.meta(name)?.props {
        PropSource::Schema(ct) | PropSource::DeclaredOver { over: ct, .. } => Some(ct),
        PropSource::Declared(_) => None,
    }
}

/// What writing `node` reports: a library call is expanded first, as the deck builder expands
/// it, and a refused expansion is its finding; then the tree is written as its root's element.
fn written(registry: &Registry, node: &Node) -> Vec<Diagnostic> {
    let (tree, mut found) = registry.expand_tree(node);
    if !found.is_empty() {
        return found;
    }
    let Some(ct) = ct_of(registry, &tree.component) else {
        return vec![Diagnostic::new(
            Code::PartInvalid,
            format!("{} writes no type", tree.component),
        )];
    };
    let prefix = ct.split(':').next().unwrap_or("a");
    if let Err(more) = registry.xml_from_node(ct, &format!("{prefix}:probe"), &tree) {
        found.extend(more);
    }
    found
}

#[test]
fn every_library_parent_takes_its_children_as_its_rule_says() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let metas = registry.metas();
    let names = probed(&metas);
    let calls = library_calls(&names);
    // A tree design's call holds what the JSX runtime drew for it, which no probe here draws:
    // the children an author writes in it are the design's to place.
    let parents: Vec<&str> = metas
        .iter()
        .filter(|m| m.tier == Tier::Authoring && registry.is_library(&m.name))
        .filter(|m| !registry.is_drawn(&Node::new(m.name.as_ref())))
        .map(|m| m.name.as_ref())
        .collect();
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let lanes = 4;
        let handles: Vec<_> = (0..lanes)
            .map(|lane| {
                let (registry, names, calls, parents) = (&registry, &names, &calls, &parents);
                scope.spawn(move || {
                    let mut wrong = Vec::new();
                    for parent in parents.iter().skip(lane).step_by(lanes) {
                        let accepted = registry.accepted(parent).unwrap_or_default();
                        let base = calls
                            .get(*parent)
                            .cloned()
                            .unwrap_or_else(|| Node::new(*parent));
                        for name in names {
                            let mut node = base.clone();
                            node.children = vec![Child::from(probe(calls, name, 1))].into();
                            let found = written(registry, &node);
                            // A library parent refuses at its call, so any finding of its
                            // expansion about the child is the refusal.
                            let refused = refused_at(&found, 1)
                                || (registry.is_library(parent)
                                    && found.iter().any(|d| d.code == Code::LibraryInvalid));
                            let takes = accepted.components.contains(*name);
                            if takes == refused {
                                wrong.push(mismatch(parent, name, takes));
                            }
                        }
                        let mut node = base.clone();
                        node.children = vec![Child::Text("probe".into())].into();
                        let found = written(registry, &node);
                        let refused = found.iter().any(|d| {
                            d.code == Code::TextNotAllowed
                                || (registry.is_library(parent) && d.code == Code::LibraryInvalid)
                        });
                        if accepted.text == refused {
                            wrong.push(mismatch(parent, "text", accepted.text));
                        }
                    }
                    wrong
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a lane finishes"))
            .collect()
    });
    assert!(
        wrong.is_empty(),
        "{} pairs:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn every_schema_parents_children_type_says_what_its_writer_takes() {
    // The generated `children` type is `never`, text, elements or both by what
    // `Registry::accepted` says; this checks that against the element writer for every schema
    // parent: it takes text exactly when the rule does, and the first element the rule takes.
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut wrong = Vec::new();
    for meta in registry.metas() {
        let (ChildRule::Schema(_), PropSource::Schema(ct)) = (meta.children, meta.props) else {
            continue;
        };
        let accepted = registry.accepted(&meta.name).unwrap_or_default();
        let prefix = ct.split(':').next().unwrap_or("a");
        let write = |child: Child| {
            let mut node = Node::new(meta.name.as_ref());
            node.children = vec![child].into();
            match registry.xml_from_node(ct, &format!("{prefix}:probe"), &node) {
                Ok(_) => Vec::new(),
                Err(found) => found,
            }
        };
        let text_refused = write(Child::Text("probe".into()))
            .iter()
            .any(|d| d.code == Code::TextNotAllowed);
        if accepted.text == text_refused {
            wrong.push(mismatch(&meta.name, "text", accepted.text));
        }
        let element = accepted.components.iter().find(|c| {
            // A schema type's own component: what the builder lifts or expands is not the
            // writer's to take.
            !ANY_PARENT.contains(&c.as_str())
                && registry
                    .meta(c)
                    .is_some_and(|m| matches!(m.props, PropSource::Schema(_)))
        });
        if let Some(element) = element {
            let mut child = Node::new(element.as_str());
            child.source = Some(probe_source(1));
            if refused_at(&write(Child::from(child)), 1) {
                wrong.push(mismatch(&meta.name, element, true));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} parents:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
