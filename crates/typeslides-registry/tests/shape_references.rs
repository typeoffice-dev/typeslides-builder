//! The presentation registry's shape reference fields (`Registry::shape_references`: the shared
//! rows and the presentation's) against the schemas: every
//! field the ECMA-376 XSDs and the Open XML SDK descriptions type as a shape id
//! (`ST_ShapeID`, `ST_DrawingElementId`) is in the table, or is marked as one that names no
//! shape of its part. A type the table lacks fails here.

#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_registry::{Code, Node, Prop, prop_name};
use typeslides_model::references::SHAPE_REFERENCES;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;

/// The schema fields typed as a shape id that are no reference to a shape of the same part,
/// with what they hold instead.
const NOT_REFERENCES: &[(&str, &str, &str)] = &[
    (
        "a:CT_NonVisualDrawingProps",
        "id",
        "declares the number of the shape it belongs to",
    ),
    (
        "a14:CT_CompatExt",
        "spid",
        "names a shape of the legacy VML drawing, which no key names",
    ),
    (
        "com14:CT_CompatShape",
        "spid",
        "names a shape of the legacy VML drawing, which no key names",
    ),
    (
        "comp:CT_Compat",
        "spid",
        "names a shape of the legacy VML drawing, which no key names",
    ),
];

/// The fields the schemas type as an unsigned integer that [MS-PPTX] defines as the identifier
/// of a shape of the same slide: the object a recorded show event is for (`objId`; 2.3.3.16,
/// 2.3.3.17, 2.3.3.19, 2.3.3.31).
const DEFINED_REFERENCES: &[(&str, &str)] = &[
    ("p14:CT_TriggerEventRecord", "objId"),
    ("p14:CT_MediaPlaybackEventRecord", "objId"),
    ("p14:CT_MediaSeekEventRecord", "objId"),
    ("p14:CT_NullEventRecord", "objId"),
];

/// Every shape reference field of the presentation registry, by `(type, attribute)`.
fn shape_references() -> Vec<(&'static str, &'static str)> {
    Registry::new(&PRESENTATION_COMPONENTS)
        .shape_references()
        .copied()
        .collect()
}

fn schemas() -> PathBuf {
    typecore::testing("schemas")
}

/// Whether a schema type name is one of the two types that hold a shape id.
fn is_shape_id_type(ty: &str) -> bool {
    matches!(
        ty.rsplit(':').next(),
        Some("ST_ShapeID" | "ST_DrawingElementId")
    )
}

/// The prefix of each namespace the Open XML SDK describes.
fn prefixes() -> BTreeMap<String, String> {
    let text = fs::read_to_string(schemas().join("open-xml-sdk/namespaces.json")).unwrap();
    let list: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
    list.as_array()
        .unwrap()
        .iter()
        .filter_map(|n| {
            let (prefix, uri) = (n["Prefix"].as_str()?, n["Uri"].as_str()?);
            (!prefix.is_empty()).then(|| (uri.to_string(), prefix.to_string()))
        })
        .collect()
}

fn attribute(e: &BytesStart, name: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find_map(|a| (a.key.as_ref() == name).then(|| a.value.into_owned()))
}

/// What owns the attributes being read.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Type(String),
    Group(String),
}

/// The `(type, attribute)` of every attribute an XSD types as a shape id, the attributes of
/// the attribute groups a type uses counted as its own.
fn xsd_fields(path: &Path, prefixes: &BTreeMap<String, String>) -> BTreeSet<(String, String)> {
    let text = fs::read_to_string(path).unwrap();
    let mut reader = Reader::from_str(text.trim_start_matches('\u{feff}'));
    let mut prefix = None;
    let mut depth = 0usize;
    let mut owner: Option<Owner> = None;
    let mut typed: BTreeSet<(Owner, String)> = BTreeSet::new();
    let mut uses: BTreeSet<(Owner, String)> = BTreeSet::new();
    loop {
        let event = reader.read_event().unwrap();
        let (start, opens, closes) = match &event {
            Event::Start(e) => (Some(e), true, false),
            Event::Empty(e) => (Some(e), false, false),
            Event::End(_) => (None, false, true),
            Event::Eof => break,
            _ => continue,
        };
        if closes {
            depth -= 1;
            if depth == 1 {
                owner = None;
            }
            continue;
        }
        let e = start.unwrap();
        let local = e.local_name();
        let local = local.as_ref().to_owned();
        match (depth, local.as_str()) {
            (0, "schema") => {
                prefix = attribute(e, "targetNamespace").and_then(|ns| prefixes.get(&ns).cloned());
            }
            (1, "complexType") => owner = attribute(e, "name").map(Owner::Type),
            (1, "attributeGroup") => owner = attribute(e, "name").map(Owner::Group),
            (_, "attribute") => {
                if let (Some(o), Some(name), Some(ty)) =
                    (&owner, attribute(e, "name"), attribute(e, "type"))
                    && is_shape_id_type(&ty)
                {
                    typed.insert((o.clone(), name));
                }
            }
            (_, "attributeGroup") => {
                if let (Some(o), Some(group)) = (&owner, attribute(e, "ref")) {
                    uses.insert((o.clone(), group));
                }
            }
            _ => {}
        }
        if opens {
            depth += 1;
        }
    }
    let Some(prefix) = prefix else {
        return BTreeSet::new();
    };
    let mut out = BTreeSet::new();
    for (owner, attr) in &typed {
        match owner {
            Owner::Type(name) => {
                out.insert((format!("{prefix}:{name}"), attr.clone()));
            }
            Owner::Group(group) => {
                for (user, used) in &uses {
                    if let (Owner::Type(name), true) = (user, used == group) {
                        out.insert((format!("{prefix}:{name}"), attr.clone()));
                    }
                }
            }
        }
    }
    out
}

/// The `(type, attribute)` of every attribute the Open XML SDK describes as a shape id: one
/// whose validator names the type, and, where the description carries no XSD type (the
/// extension namespaces), one it names `ShapeId`.
fn sdk_fields(path: &Path) -> BTreeSet<(String, String)> {
    let text = fs::read_to_string(path).unwrap();
    let file: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
    let mut out = BTreeSet::new();
    for ty in file["Types"].as_array().into_iter().flatten() {
        let Some(name) = ty["Name"].as_str() else {
            continue;
        };
        let ct = name.split('/').next().unwrap_or(name);
        for attr in ty["Attributes"].as_array().into_iter().flatten() {
            let validated = attr["Validators"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|v| v["Type"].as_str().is_some_and(is_shape_id_type));
            if validated || attr["PropertyName"].as_str() == Some("ShapeId") {
                let qname = attr["QName"].as_str().unwrap_or_default();
                out.insert((ct.to_string(), qname.trim_start_matches(':').to_string()));
            }
        }
    }
    out
}

/// Every schema field typed as a shape id.
fn schema_fields() -> BTreeSet<(String, String)> {
    let prefixes = prefixes();
    let mut out = BTreeSet::new();
    for dir in ["ecma-376", "open-xml-sdk"] {
        let mut files: Vec<PathBuf> = fs::read_dir(schemas().join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        for path in files {
            match path.extension().and_then(|e| e.to_str()) {
                Some("xsd") => out.extend(xsd_fields(&path, &prefixes)),
                Some("json")
                    if path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("schemas_")) =>
                {
                    out.extend(sdk_fields(&path));
                }
                _ => {}
            }
        }
    }
    out
}

#[test]
fn every_shape_id_field_of_the_schemas_is_a_reference_or_marked_as_none() {
    let fields = schema_fields();
    // The walk saw the schemas: a field of each kind.
    for sentinel in [
        ("a:CT_NonVisualDrawingProps", "id"),
        ("a:CT_Connection", "id"),
        ("p:CT_TLShapeTargetElement", "spid"),
        ("p14:CT_MediaBookmarkTarget", "spid"),
    ] {
        assert!(
            fields.contains(&(sentinel.0.to_string(), sentinel.1.to_string())),
            "the walk missed {sentinel:?}: {fields:#?}"
        );
    }
    let table = shape_references();
    let known = |ct: &str, attr: &str| {
        table.contains(&(ct, attr))
            || NOT_REFERENCES
                .iter()
                .any(|(c, a, _)| (*c, *a) == (ct, attr))
    };
    let missing: Vec<String> = fields
        .iter()
        .filter(|(ct, attr)| !known(ct, attr))
        .map(|(ct, attr)| format!("{ct}@{attr}"))
        .collect();
    assert!(
        missing.is_empty(),
        "schema fields typed as a shape id, in neither the shape references nor NOT_REFERENCES: \
         {missing:?}"
    );
}

#[test]
fn every_entry_of_the_table_and_of_the_marked_list_is_a_schema_field() {
    let fields = schema_fields();
    let table = shape_references();
    let strays: Vec<String> = table
        .iter()
        .copied()
        .chain(NOT_REFERENCES.iter().map(|(ct, attr, _)| (*ct, *attr)))
        .filter(|(ct, attr)| !fields.contains(&(ct.to_string(), attr.to_string())))
        .filter(|field| !DEFINED_REFERENCES.contains(field))
        .map(|(ct, attr)| format!("{ct}@{attr}"))
        .collect();
    assert!(
        strays.is_empty(),
        "entries that are no field typed as a shape id: {strays:?}"
    );
    for (ct, attr) in &table {
        assert!(
            !NOT_REFERENCES.iter().any(|(c, a, _)| (c, a) == (ct, attr)),
            "{ct}@{attr} is both"
        );
    }
}

#[test]
fn the_model_rules_name_an_element_for_every_type_of_the_table() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for &(ct, attr) in registry.shape_references() {
        let elements = registry.elements_of(ct);
        assert!(!elements.is_empty(), "no element has the type {ct}");
        for element in elements {
            assert!(
                SHAPE_REFERENCES.contains(&(element, attr)),
                "the model rules lack {element}@{attr} ({ct}); regenerate with \
                 `cargo run -p typeslides-registry --example generate`"
            );
        }
    }
}

/// What writing `ct` with `attr` set to `value` reports as references that name no shape.
fn dangling(registry: &Registry, ct: &str, attr: &str, value: Prop) -> Vec<String> {
    let ty = registry.type_of(ct).unwrap();
    let field = ty.fields.iter().find(|f| f.xml == attr).unwrap();
    let node = Node::new(registry.component_name(ct)).prop(&prop_name(field.field), value);
    let element = registry.elements_of(ct)[0];
    match registry.xml_from_node(ct, element, &node) {
        Ok(_) => Vec::new(),
        Err(findings) => findings
            .into_iter()
            .filter(|d| d.code == Code::ReferenceDangling)
            .filter_map(|d| d.actual)
            .collect(),
    }
}

#[test]
fn every_reference_field_reads_text_that_is_no_number_as_a_key() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for &(ct, attr) in registry.shape_references() {
        assert_eq!(
            dangling(&registry, ct, attr, Prop::String("no-such-shape".into())),
            ["no-such-shape"],
            "{ct}@{attr} reads a key"
        );
        // A number, and the id of a VML shape, name no key.
        for literal in ["12", "_x0000_s1026"] {
            assert_eq!(
                dangling(&registry, ct, attr, Prop::String(literal.into())),
                Vec::<String>::new(),
                "{ct}@{attr} {literal:?}"
            );
        }
    }
}

#[test]
fn the_fields_the_format_defines_as_shape_ids_are_in_the_table_and_typed_otherwise() {
    let fields = schema_fields();
    let table = shape_references();
    for field in DEFINED_REFERENCES {
        assert!(table.contains(field), "{field:?} is not in the table");
        assert!(
            !fields.contains(&(field.0.to_string(), field.1.to_string())),
            "{field:?} is typed as a shape id: it belongs in the table alone"
        );
    }
}
