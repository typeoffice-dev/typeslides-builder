//! The authoring guide, `catalog/guide.md`: the system prompt an authoring agent reads
//! first (`docs/design/agent-authoring.md`, authoring guide, catalog, slide patterns). It
//! holds rule lines, each one a code a linter or the registry reports, the index of the
//! authoring tier and the authoring tier's types, sorted and dated nowhere, so it is the
//! same text on every run and a prompt cache keeps it.

use std::fmt::Write as _;

use super::ts::{Ctx, render};
use crate::Registry;
use crate::meta::{
    BUILD_PROPS, Category, ComponentMeta, EFFECT_PROPS, LayoutProps, PropGroup, PropMeta,
    PropSource, Tier,
};

/// Types as the guide writes them: authored units, no namespace prefix.
const GUIDE: Ctx = Ctx {
    prefix: "",
    mode: "",
};

/// Every rule line: the code that reports it and the rule.
pub(crate) const RULES: &[(&str, &str)] = &[
    (
        "lint-import-scope",
        "Import only from `@typeslides/components` and the deck's own modules.",
    ),
    (
        "lint-statement-subset",
        "Write imports, literal constants, top-level `data(\"data/a.xlsx\")` constants and function components that return JSX; export the slide component as the default.",
    ),
    (
        "lint-expression-subset",
        "Write literals, names bound to literals, `.map` over a literal list returning JSX, spreads of literal objects, ternaries on literals, and data reads with literal arguments (`a.cell(\"B3\", { format: \"#,##0\" })`, `{...a.table(\"A1:D5\")}`, `a.rows(\"A1:C9\").map((r) => ...)` with `r.text(\"Share\")`).",
    ),
    ("lint-map-key", "Give every element a `.map` makes a `key`."),
    (
        "unit-missing",
        "Write every length, text size, angle and percent with its unit: \"2.5cm\", \"18pt\", \"30deg\", \"50%\".",
    ),
    (
        "unit-invalid",
        "Use only the units a prop takes: lengths in cm, mm, in, pt or px.",
    ),
    (
        "hex-theme",
        "Name a theme color by its slot, `{ scheme: \"accent1\" }`, not by its hex value.",
    ),
    (
        "frame-in-box",
        "Size an element inside a `Box` with `width` and `height`, never `frame`.",
    ),
    (
        "lint-library-first",
        "Use the library component that gives the tree you need: `Title`, not a `Shape` with a title placeholder.",
    ),
    (
        "lint-convenience-first",
        "Write the convenience prop where there is one: `frame`, not `spPr.xfrm`.",
    ),
    (
        "layout-unknown",
        "Put every slide on a slide layout id the deck defines.",
    ),
    (
        "placeholder-unpaired",
        "Give a placeholder the `type` and `idx` of a placeholder its slide layout has.",
    ),
    (
        "key-duplicate",
        "Give each element of a slide, each layout of a master and each master of a deck its own `key`.",
    ),
    (
        "reference-dangling",
        "Point an effect's `target` and `trigger`, a connector's ends and an `anchor` at the key of an element on the same slide, and a `SlideRef`'s `to` at a slide key.",
    ),
    (
        "child-not-allowed",
        "Put a child only where its parent takes it.",
    ),
    (
        "library-invalid",
        "Keep a library component's own rules: rows no longer than the table's columns.",
    ),
    (
        "footnote-unplaced",
        "Show each `Footnote` in its slide's `Footnotes` or a `SourceList`.",
    ),
    (
        "layout-overflow",
        "Keep text within its box: shorten it or give the box room.",
    ),
];

fn layout_note(layout: LayoutProps) -> &'static str {
    match layout {
        LayoutProps::None => "",
        LayoutProps::Item => " +item",
        LayoutProps::Container => " +container",
        LayoutProps::ContainerItem => " +item +container",
    }
}

/// `props` as the guide writes an object type: required ones first, then common, then advanced,
/// without those an import alone writes.
fn object_type<'p>(
    registry: &Registry,
    props: impl Iterator<Item = &'p PropMeta> + Clone,
) -> String {
    let mut out: Vec<String> = Vec::new();
    for group in [PropGroup::Required, PropGroup::Common, PropGroup::Advanced] {
        for p in props.clone().filter(|p| p.group == group && !p.imported) {
            let optional = if group == PropGroup::Required {
                ""
            } else {
                "?"
            };
            out.push(format!(
                "{}{optional}: {}",
                p.name,
                render(registry, &p.ts, GUIDE)
            ));
        }
    }
    format!("{{ {} }}", out.join("; "))
}

/// The props the guide writes once and a component's line names by their legend: what every
/// effect takes, and what an effect that plays over text takes beside it.
const SHARED: [(&str, &[PropMeta]); 2] = [("+effect", EFFECT_PROPS), ("+build", BUILD_PROPS)];

/// Whether `list` holds every prop of `shared`.
fn holds(list: &[PropMeta], shared: &[PropMeta]) -> bool {
    shared
        .iter()
        .all(|prop| list.iter().any(|p| p.name == prop.name))
}

/// One component's type line: its declared props and what it takes beside them. An effect's
/// line names the props it shares with the others by their legend.
fn type_line(registry: &Registry, m: &ComponentMeta) -> String {
    let mut out = format!("- {}", m.name);
    match m.props {
        PropSource::Schema(ct) => {
            let _ = write!(out, ": the schema props of `{ct}`");
        }
        PropSource::Declared(list) | PropSource::DeclaredOver { declared: list, .. } => {
            let shared: Vec<(&str, &[PropMeta])> = SHARED
                .into_iter()
                .filter(|(_, props)| holds(list, props))
                .collect();
            let own = list.iter().filter(|p| {
                !shared
                    .iter()
                    .any(|(_, props)| props.iter().any(|s| s.name == p.name))
            });
            if shared.is_empty() || own.clone().next().is_some() {
                let _ = write!(out, ": {}", object_type(registry, own));
            }
            for (legend, _) in shared {
                let _ = write!(out, " {legend}");
            }
            if let PropSource::DeclaredOver { over, .. } = m.props {
                let _ = write!(out, " +props of `{over}`");
            }
        }
    }
    out.push_str(layout_note(m.layout));
    out
}

/// The guide's text.
pub(crate) fn guide(registry: &Registry) -> String {
    let metas = registry.metas();
    // An alias tag names a component and a design the guide lists under the component; a
    // slide pattern is found with `typeslides catalog patterns`, which names its schema and example
    // (`docs/design/agent-authoring.md`, 「CLI로만 쓸 때」).
    let mut authoring: Vec<&ComponentMeta> = metas
        .iter()
        .filter(|m| {
            m.tier == Tier::Authoring && m.alias_of.is_none() && m.category != Category::Pattern
        })
        .collect();
    authoring.sort_by(|a, b| (a.category, &a.name).cmp(&(b.category, &b.name)));
    let mut out = String::from("# TypeSlides authoring guide\n\n## Rules\n\n");
    for (code, rule) in RULES {
        let _ = writeln!(out, "- [{code}] {rule}");
    }
    out.push_str("\n## Index\n");
    let mut category = None;
    for m in &authoring {
        if category != Some(m.category) {
            category = Some(m.category);
            let _ = writeln!(out, "\n### {}\n", m.category.as_str());
        }
        // A component's designs, unless its one design is `basic`.
        let designs: Vec<&str> = registry.designs(&m.name).iter().map(|d| d.id).collect();
        if designs.is_empty() || designs == ["basic"] {
            let _ = writeln!(out, "- {}: {}", m.name, m.summary);
        } else {
            let _ = writeln!(
                out,
                "- {} (design: {}): {}",
                m.name,
                designs.join(", "),
                m.summary
            );
        }
    }
    out.push_str("\n## Types\n\n");
    out.push_str("`+item` and `+container`: the layout props an element placed by a `Box` and a `Box` take.\n\n");
    for (legend, props) in SHARED {
        let _ = writeln!(
            out,
            "`{legend}`: {}.\n",
            object_type(registry, props.iter())
        );
    }
    for m in &authoring {
        let _ = writeln!(out, "{}", type_line(registry, m));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;
    use typecore_registry::Code;

    /// The guide's size limit, in characters.
    const LIMIT: usize = 19_400;

    #[test]
    fn every_rule_line_is_a_code_of_the_record() {
        for (code, _) in RULES {
            assert!(code.parse::<Code>().is_ok(), "{code} is no code");
        }
    }

    #[test]
    fn the_key_duplicate_line_names_every_scope_the_code_is_reported_in() {
        let (_, line) = RULES
            .iter()
            .find(|(code, _)| *code == "key-duplicate")
            .expect("the rule has a line");
        for scope in [
            "element of a slide",
            "layout of a master",
            "master of a deck",
        ] {
            assert!(line.contains(scope), "no {scope:?} in {line:?}");
        }
    }

    #[test]
    fn the_guide_holds_only_rule_index_and_type_lines_within_its_limit() {
        let text = guide(&Registry::new(&PRESENTATION_COMPONENTS));
        assert!(text.len() <= LIMIT, "{} characters", text.len());
        let mut section = "";
        for line in text.lines().filter(|l| !l.is_empty()) {
            if let Some(name) = line.strip_prefix("## ") {
                section = name;
                continue;
            }
            if line.starts_with("# ") || line.starts_with("### ") {
                continue;
            }
            match section {
                "Rules" => {
                    let code = line
                        .strip_prefix("- [")
                        .and_then(|l| l.split_once(']'))
                        .map(|(c, _)| c);
                    assert!(
                        code.is_some_and(|c| RULES.iter().any(|(r, _)| *r == c)),
                        "a rule line names no code: {line}"
                    );
                }
                "Index" => assert!(line.starts_with("- "), "{line}"),
                // The lines that say what the type lines' marks mean.
                "Types" => assert!(
                    ["- ", "`+item`", "`+effect`", "`+build`"]
                        .iter()
                        .any(|start| line.starts_with(start)),
                    "{line}"
                ),
                other => panic!("a line outside the guide's sections ({other}): {line}"),
            }
        }
    }
}
