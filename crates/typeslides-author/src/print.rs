//! A component tree as TSX source: the deck's entry module and one module per master and
//! per slide, in the form a deck author writes.
//!
//! The output is deterministic: the same tree gives the same files. A string prop is
//! written as a quoted attribute only when JSX reads it back unchanged (no entity, quote,
//! backslash, brace, angle bracket or control character); every other value, and every
//! text child, is a JavaScript literal in braces, so evaluating the source gives back the
//! tree exactly.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use typecore_author::edit::{js_number, js_string, reindent};
use typecore_registry::{Child, IMPORT_MARKER, Node, Prop};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::contract::files::{ContractFile, DesignFile, FormFile, RoleFile, to_file};
use typeslides_registry::contract::{FOLDER, Gallery, INDEX, Level, RoleKind};
use typeslides_registry::restructure::{SPREAD, referenced};
use typeslides_registry::{ModuleName, Registry, TSX_MODULES};

/// The module a component no record names is imported from.
const COMPONENTS: &str = PRESENTATION_COMPONENTS.package;

fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// A prop value as a JavaScript literal; a value that stands for a shared constant (R12) as
/// the constant's name in the `styles` module.
fn literal(value: &Prop, out: &mut String) {
    if let Some(name) = referenced(value) {
        let _ = write!(out, "styles.{name}");
        return;
    }
    match value {
        Prop::Null => out.push_str("null"),
        Prop::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Prop::Number(n) => out.push_str(&js_number(*n)),
        Prop::String(s) => out.push_str(&js_string(s)),
        Prop::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                literal(item, out);
            }
            out.push(']');
        }
        Prop::Object(o) => {
            if o.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{ ");
            for (i, (k, v)) in o.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if is_identifier(k) {
                    out.push_str(k);
                } else {
                    out.push_str(&js_string(k));
                }
                out.push_str(": ");
                literal(v, out);
            }
            out.push_str(" }");
        }
    }
}

/// A prop value as the TSX expression [`print_element`] writes it in: what an edit that sets
/// a prop or a value takes.
pub fn print_value(value: &Prop) -> String {
    let mut out = String::new();
    literal(value, &mut out);
    out
}

/// Whether a value holds one that stands for a shared constant.
fn refers(value: &Prop) -> bool {
    referenced(value).is_some()
        || match value {
            Prop::Object(o) => o.values().any(refers),
            Prop::List(items) => items.iter().any(refers),
            _ => false,
        }
}

/// Whether JSX reads `s` back unchanged as a quoted attribute value.
fn plain_attribute(s: &str) -> bool {
    !s.chars()
        .any(|c| matches!(c, '"' | '\\' | '&' | '{' | '}' | '<' | '>') || c.is_control())
}

/// One attribute: `name="text"` when that reads back the same, `name={literal}` else.
fn attribute(name: &str, value: &Prop, out: &mut String) {
    out.push(' ');
    out.push_str(name);
    match value {
        Prop::String(s) if plain_attribute(s) => {
            out.push_str("=\"");
            out.push_str(s);
            out.push('"');
        }
        other => {
            out.push_str("={");
            literal(other, out);
            out.push('}');
        }
    }
}

/// A module a node is written in: its file and the name the entry imports it by.
struct Module {
    file: String,
    binding: String,
}

/// Writes nodes as JSX, collecting the components they use and the modules they are
/// split into.
struct Writer<'a> {
    used: BTreeSet<String>,
    /// The module each split node goes to, by its position in the tree.
    split: &'a dyn Fn(&Node) -> Option<Module>,
    /// The text a node is written as in place of its JSX, for a node that has one.
    verbatim: &'a dyn Fn(&Node) -> Option<String>,
    /// Whether a module, by its root node, starts with the import marker.
    marked: &'a dyn Fn(&Node) -> bool,
    /// Whether a node of the module spreads a shared style constant.
    styled: bool,
    /// The deck's own components (R12), which `components/` declares.
    authored: &'a BTreeSet<String>,
    /// The deck's own components the module uses.
    composed: BTreeSet<String>,
    /// Each split module, written.
    modules: Vec<Written>,
}

/// A module split out of the tree, written.
struct Written {
    module: Module,
    body: String,
    used: BTreeSet<String>,
    marked: bool,
    styled: bool,
    composed: BTreeSet<String>,
}

impl Writer<'_> {
    fn element(&mut self, node: &Node, depth: usize, out: &mut String) {
        if let Some(module) = (self.split)(node) {
            let mut inner = Writer {
                used: BTreeSet::new(),
                split: self.split,
                verbatim: self.verbatim,
                marked: self.marked,
                styled: false,
                authored: self.authored,
                composed: BTreeSet::new(),
                modules: Vec::new(),
            };
            let mut body = String::new();
            inner.jsx(node, 1, &mut body);
            self.modules.append(&mut inner.modules);
            let indent = "  ".repeat(depth);
            let _ = writeln!(out, "{indent}{{{}}}", module.binding);
            self.modules.push(Written {
                module,
                body,
                used: inner.used,
                marked: (self.marked)(node),
                styled: inner.styled,
                composed: inner.composed,
            });
            return;
        }
        if let Some(text) = (self.verbatim)(node) {
            let indent = "  ".repeat(depth);
            let _ = writeln!(out, "{indent}{}", reindent(&text, &indent));
            return;
        }
        self.jsx(node, depth, out);
    }

    fn jsx(&mut self, node: &Node, depth: usize, out: &mut String) {
        let indent = "  ".repeat(depth);
        if self.authored.contains(&node.component) {
            self.composed.insert(node.component.clone());
        } else {
            self.used.insert(node.component.clone());
        }
        let _ = write!(out, "{indent}<{}", node.component);
        if let Some(key) = &node.key {
            attribute("key", &Prop::String(key.clone()), out);
        }
        // Shared style constants spread first, so the element's own props follow them.
        if let Some(Prop::List(names)) = node.props.get(SPREAD) {
            for name in names {
                if let Prop::String(name) = name {
                    let _ = write!(out, " {{...styles.{name}}}");
                    self.styled = true;
                }
            }
        }
        for (name, value) in &node.props {
            if name != SPREAD {
                self.styled |= refers(value);
                attribute(name, value, out);
            }
        }
        if node.children.is_empty() {
            out.push_str(" />\n");
            return;
        }
        out.push_str(">\n");
        for child in &node.children {
            match child {
                Child::Node(n) => self.element(n, depth + 1, out),
                Child::Text(t) => {
                    let _ = writeln!(out, "{indent}  {{{}}}", js_string(t));
                }
            }
        }
        let _ = writeln!(out, "{indent}</{}>", node.component);
    }
}

/// One element as JSX, its children inside it, in the form [`print_deck`] writes: what a
/// fix puts in place of an element.
pub fn print_element(node: &Node) -> String {
    print_element_with(node, &|_| None).0
}

/// [`print_element`], with each node under `node` that `verbatim` answers text for written
/// as that text (its lines after the first indented as written on their own), and the
/// components the printed JSX names.
pub fn print_element_with(
    node: &Node,
    verbatim: &dyn Fn(&Node) -> Option<String>,
) -> (String, BTreeSet<String>) {
    let no_split = |_: &Node| -> Option<Module> { None };
    let none = BTreeSet::new();
    let mut writer = Writer {
        used: BTreeSet::new(),
        split: &no_split,
        verbatim,
        marked: &|_| true,
        styled: false,
        authored: &none,
        composed: BTreeSet::new(),
        modules: Vec::new(),
    };
    let mut out = String::new();
    writer.jsx(node, 0, &mut out);
    out.truncate(out.trim_end().len());
    (out, writer.used)
}

/// Sibling elements as JSX, each as [`print_element`] writes it, and the import lines of the
/// components they name as a module holding them would write them: what an editor inserts
/// into a slide's children and its module's imports when it pastes them. `file_units` is
/// whether the elements are printed in the file's own numbers (a marked module's form).
pub fn print_elements(nodes: &[Node], file_units: bool) -> (Vec<String>, String) {
    let mut used = BTreeSet::new();
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let (jsx, names) = print_element_with(node, &|_| None);
        used.extend(names);
        out.push(jsx);
    }
    (
        out,
        imports(&Registry::new(&PRESENTATION_COMPONENTS), &used, file_units),
    )
}

/// The attributes `props` are written as, each with its leading space.
pub fn print_attributes(props: &BTreeMap<String, Prop>) -> String {
    let mut out = String::new();
    for (name, value) in props {
        attribute(name, value, &mut out);
    }
    out
}

/// The import lines of the components a module uses, one per entry point. A tree printed
/// in the file's own numbers (`file_units`, a marked module) takes a component that writes a
/// model type from its primitives entry, whose types take them; a module restructured into
/// unit strings takes it from the authoring entry.
fn imports(registry: &Registry, used: &BTreeSet<String>, file_units: bool) -> String {
    let mut by_entry: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for name in used {
        let entry = registry
            .entry_point(name, file_units)
            .unwrap_or_else(|| COMPONENTS.to_string());
        by_entry.entry(entry).or_default().push(name);
    }
    let mut out = String::new();
    for (entry, names) in by_entry {
        let _ = writeln!(out, "import {{ {} }} from \"{entry}\";", names.join(", "));
    }
    out
}

/// A key as a file name and a JavaScript name: letters, digits and `_` kept, anything
/// else written as `_`.
fn safe(key: &str) -> String {
    let s: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if s.starts_with(|c: char| c.is_ascii_digit()) || s.is_empty() {
        format!("_{s}")
    } else {
        s
    }
}

/// The module a node is split into, from the registry's TSX output table.
fn module(node: &Node) -> Option<Module> {
    let m = TSX_MODULES.iter().find(|m| m.component == node.component)?;
    let name = match m.name {
        ModuleName::Key => node.key.as_deref(),
        ModuleName::Prop(prop) => match node.props.get(prop) {
            Some(Prop::String(s)) => Some(s.as_str()),
            _ => None,
        },
    };
    let name = name.map_or_else(|| m.fallback.to_string(), safe);
    Some(Module {
        file: format!("{}/{name}.tsx", m.folder),
        binding: format!("{}_{name}", m.binding),
    })
}

/// The file [`print_deck`] writes `node` into when it is a module's root: `deck.tsx` for the
/// presentation, `masters/<id>.tsx` and `slides/<key>.tsx` for a master and a slide.
pub fn module_file(node: &Node) -> Option<String> {
    if node.component == "Presentation" {
        return Some("deck.tsx".into());
    }
    module(node).map(|m| m.file)
}

/// The TSX sources of a deck whose tree is `root` (a `Presentation`): `deck.tsx`, and a
/// module under `masters/` for each master and under `slides/` for each slide, which the
/// entry imports. Paths are relative to the deck folder. Every module starts with the
/// import marker, so it is checked with the imported profile.
pub fn print_deck(root: &Node) -> BTreeMap<String, String> {
    print_deck_marked(root, &|_| true)
}

/// [`print_deck`], with the import marker written only into the modules whose root node
/// (`root` itself for `deck.tsx`) `marked` holds: a restructured module without residue is
/// checked with the authored profile.
pub fn print_deck_marked(root: &Node, marked: &dyn Fn(&Node) -> bool) -> BTreeMap<String, String> {
    print_deck_with(root, marked, &BTreeMap::new(), false)
}

/// The module the shared style constants are written in (R12).
pub const STYLES: &str = "styles.ts";

/// [`print_deck_marked`], with the shared style constants `styles` the tree's nodes spread
/// (their names in the reserved prop [`SPREAD`]) written as `styles.ts`, marked when
/// `styles_marked`, and imported as `styles` by every module that spreads one.
pub fn print_deck_with(
    root: &Node,
    marked: &dyn Fn(&Node) -> bool,
    styles: &BTreeMap<String, BTreeMap<String, Prop>>,
    styles_marked: bool,
) -> BTreeMap<String, String> {
    print_deck_composed(root, marked, styles, styles_marked, &BTreeMap::new())
}

/// The module the deck's own components' tags are named in (R12).
pub const AUTHORED: &str = INDEX;

/// [`print_deck_with`], with the deck's own components `components` (R12): each, by name,
/// a document component (`docs/design/component-model.md`, library components and document
/// components) whose contract takes the element's children as its one role and whose one
/// tree design, `basic`, writes the element without its box, name and children as
/// `function Basic({ children, ...item })`, which takes the call's box, name and children.
/// `components/index.ts` names each tag, and every module that calls one imports it from
/// there.
pub fn print_deck_composed(
    root: &Node,
    marked: &dyn Fn(&Node) -> bool,
    styles: &BTreeMap<String, BTreeMap<String, Prop>>,
    styles_marked: bool,
    components: &BTreeMap<String, Node>,
) -> BTreeMap<String, String> {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let authored: BTreeSet<String> = components.keys().cloned().collect();
    let no_verbatim = |_: &Node| -> Option<String> { None };
    let mut writer = Writer {
        used: BTreeSet::new(),
        split: &module,
        verbatim: &no_verbatim,
        marked,
        styled: false,
        authored: &authored,
        composed: BTreeSet::new(),
        modules: Vec::new(),
    };
    let mut body = String::new();
    writer.jsx(root, 1, &mut body);
    let mark = |on: bool| {
        if on {
            format!("{IMPORT_MARKER}\n")
        } else {
            String::new()
        }
    };
    let styles_import = |styled: bool, from: &str| {
        if styled {
            format!("import * as styles from \"{from}styles\";\n")
        } else {
            String::new()
        }
    };
    let components_import = |composed: &BTreeSet<String>, from: &str| {
        if composed.is_empty() {
            String::new()
        } else {
            let names: Vec<&str> = composed.iter().map(String::as_str).collect();
            format!(
                "import {{ {} }} from \"{from}components\";\n",
                names.join(", ")
            )
        }
    };
    let mut files = BTreeMap::new();
    let on = marked(root);
    let mut entry = format!(
        "{}{}{}{}",
        mark(on),
        imports(&registry, &writer.used, on),
        styles_import(writer.styled, "./"),
        components_import(&writer.composed, "./")
    );
    for w in &writer.modules {
        let path = w.module.file.trim_end_matches(".tsx");
        let _ = writeln!(entry, "import {} from \"./{path}\";", w.module.binding);
    }
    let _ = write!(entry, "\nexport default (\n{body});\n");
    files.insert("deck.tsx".to_string(), entry);
    let styled = writer.styled || writer.modules.iter().any(|w| w.styled);
    let composed =
        !writer.composed.is_empty() || writer.modules.iter().any(|w| !w.composed.is_empty());
    for w in writer.modules {
        let source = format!(
            "{}{}{}{}\nexport default (\n{});\n",
            mark(w.marked),
            imports(&registry, &w.used, w.marked),
            styles_import(w.styled, "../"),
            components_import(&w.composed, "../"),
            w.body
        );
        files.insert(w.module.file, source);
    }
    if composed {
        let mut index = mark(styles_marked);
        for (name, element) in components {
            let _ = writeln!(index, "export const {name} = {name:?};");
            let used = BTreeSet::from([element.component.clone()]);
            let design = format!(
                "{}{}\nexport default function Basic({{ children, ...item }}) {{\n  return (\n    <{} {{...item}}{}>\n      {{children}}\n    </{}>\n  );\n}}\n",
                mark(styles_marked),
                imports(&registry, &used, styles_marked),
                element.component,
                print_attributes(&element.props),
                element.component
            );
            let folder = format!("{FOLDER}/{name}");
            files.insert(format!("{folder}/component.json"), form_contract(name));
            files.insert(format!("{folder}/designs/basic.json"), form_design(name));
            files.insert(format!("{folder}/designs/basic.tsx"), design);
        }
        files.insert(AUTHORED.to_string(), index);
    }
    if styled && !styles.is_empty() {
        let mut source = mark(styles_marked);
        for (name, props) in styles {
            source.push_str(&format!("export const {name} = "));
            literal(&Prop::Object(props.clone()), &mut source);
            source.push_str(";\n");
        }
        files.insert(STYLES.to_string(), source);
    }
    files
}

/// The contract of an element form R12 shares: its children, the text that differs between its
/// elements, as its one role; the box and the name are the call's placement props.
fn form_contract(name: &str) -> String {
    let contract = ContractFile {
        schema: None,
        id: name.to_string(),
        version: 1,
        level: Level::Block,
        label: Some(name.to_string()),
        summary: "An element form the imported deck repeats, drawn at each call's box.".into(),
        gallery: Gallery::Shape,
        also: None,
        relations: Vec::new(),
        intents: Vec::new(),
        keywords: Vec::new(),
        roles: vec![RoleFile {
            name: "children".into(),
            kind: RoleKind::Text,
            required: false,
            children: true,
            items: Vec::new(),
            min: None,
            max: None,
            levels: None,
            accepts: Vec::new(),
            chars: None,
            ty: None,
            unit: None,
            range: None,
            deck: None,
            default: None,
            description: "The element's text.".into(),
        }],
        settings: Vec::new(),
        placeholders: None,
        default_design: "basic".into(),
        mappings: Vec::new(),
        changes: None,
    };
    to_file(&contract).unwrap_or_default()
}

/// The one design of an element form R12 shares: the tree that writes the form.
fn form_design(name: &str) -> String {
    let design = DesignFile {
        schema: None,
        component: name.to_string(),
        id: "basic".into(),
        version: 1,
        label: None,
        form: FormFile::Tree("basic.tsx".into()),
        requires_contract: 1,
        renders: vec!["children".into()],
        limits: BTreeMap::new(),
        settings: Vec::new(),
        layout_type: None,
        changes: None,
        replaces: Vec::new(),
    };
    to_file(&design).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_jsx_would_read_differently_is_written_as_a_literal() {
        let mut out = String::new();
        attribute("name", &Prop::String("A & B".into()), &mut out);
        assert_eq!(out, r#" name={"A & B"}"#);
        out.clear();
        attribute("name", &Prop::String("plain text".into()), &mut out);
        assert_eq!(out, r#" name="plain text""#);
    }

    #[test]
    fn values_are_javascript_literals() {
        let mut out = String::new();
        let value = Prop::Object(BTreeMap::from([
            ("a-b".to_string(), Prop::Number(1.5)),
            ("n".to_string(), Prop::Number(12.0)),
            ("s".to_string(), Prop::String("q\"\n".into())),
            (
                "l".to_string(),
                Prop::List(vec![Prop::Bool(true), Prop::Null]),
            ),
        ]));
        literal(&value, &mut out);
        assert_eq!(out, r#"{ "a-b": 1.5, l: [true, null], n: 12, s: "q\"\n" }"#);
    }

    #[test]
    fn one_element_prints_as_the_deck_prints_it() {
        let node = Node::new("Title")
            .keyed("t")
            .prop("size", Prop::String("40pt".into()))
            .child("Q3");
        assert_eq!(
            print_element(&node),
            "<Title key=\"t\" size=\"40pt\">\n  {\"Q3\"}\n</Title>"
        );
        assert_eq!(print_attributes(&node.props), " size=\"40pt\"");
    }

    #[test]
    fn every_printed_module_is_marked_imported() {
        let slide = Node::new("Slide").child(Node::new("Shape"));
        let files = print_deck(&Node::new("Presentation").child(slide));
        assert!(files.len() > 1);
        for (path, source) in &files {
            assert!(
                typecore_registry::profile::is_marked(source),
                "{path}: {source}"
            );
        }
    }

    #[test]
    fn each_component_is_imported_from_its_entry_point() {
        let slide = Node::new("Slide")
            .child(Node::new("Shape").child(Node::new("P")))
            .child(Node::new("AlternateContent"))
            .child(Node::new("NumericValue"));
        let files = print_deck(&Node::new("Presentation").child(slide));
        let module = &files["slides/slide.tsx"];
        assert!(
            module.contains(r#"import { Slide } from "@typeslides/components";"#)
                && module.contains(
                    r#"import { NumericValue } from "@typeslides/components/primitives/chart";"#
                )
                && module
                    .contains(r#"import { P } from "@typeslides/components/primitives/text";"#)
                && module.contains(
                    r#"import { Shape } from "@typeslides/components/primitives/shape";"#
                )
                && module.contains(
                    r#"import { AlternateContent } from "@typeslides/components/preserved";"#
                ),
            "{module}"
        );
    }

    #[test]
    fn each_component_the_tsx_output_table_names_goes_to_its_module() {
        let mut root = Node::new("Presentation");
        for m in TSX_MODULES {
            let node = match m.name {
                ModuleName::Key => Node::new(m.component).keyed("named"),
                ModuleName::Prop(prop) => {
                    Node::new(m.component).prop(prop, Prop::String("named".into()))
                }
            };
            root = root.child(node);
        }
        let files = print_deck(&root);
        for m in TSX_MODULES {
            let file = format!("{}/named.tsx", m.folder);
            assert!(files.contains_key(&file), "{file} in {:?}", files.keys());
            assert!(
                files["deck.tsx"].contains(&format!(
                    "import {}_named from \"./{}/named\";",
                    m.binding, m.folder
                )),
                "{}",
                files["deck.tsx"]
            );
        }
    }

    #[test]
    fn slides_and_masters_go_to_modules_the_entry_imports() {
        let slide = Node::new("Slide").keyed("intro").child("hello {world}");
        let root = Node::new("Presentation")
            .child(Node::new("Master").prop("id", Prop::String("main".into())))
            .child(slide);
        let files = print_deck(&root);
        let entry = &files["deck.tsx"];
        assert!(
            entry.contains(r#"import slide_intro from "./slides/intro";"#),
            "{entry}"
        );
        assert!(entry.contains("{master_main}"), "{entry}");
        assert!(files["slides/intro.tsx"].contains(r#"{"hello {world}"}"#));
        assert!(
            entry.starts_with(concat!(
                "// typecore: imported\n",
                r#"import { Presentation } from "@typeslides/components";"#
            )),
            "{entry}"
        );
        assert_eq!(
            files,
            print_deck(&root),
            "the same tree gives the same files"
        );
    }
}
