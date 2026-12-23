//! Slide patterns as contracts (`docs/design/component-model.md`, 「슬라이드 패턴」): each
//! pattern's example call holds content its contract's schema takes, and that content printed
//! as a slide builds; the schema refuses content past the pattern's capacity and props the
//! contract does not name; every schema stays inside the structured-output limits the design
//! names (`docs/design/agent-authoring.md`, structured output). Every tree design conforms
//! when the JSX runtime draws its samples, a design that places its body at a frame fails
//! `design-placement`, and the committed catalogs are the ones the designs' drawings give.

use crate::common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use typecore_doc::Files;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{ENTRY, evaluate, read_folder};
use typeslides_lang::{check, check_tree_design, library_catalogs, print_pattern_slide};
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    Check, ComponentContract, DesignForm, DesignMeta, Level, Placeholders,
};

use common::valid;
use typeslides_registry::PRESENTATION_COMPONENTS;

fn packages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages")
}

fn patterns(registry: &Registry) -> Vec<&'static ComponentContract> {
    registry
        .contracts()
        .filter(|c| c.level == Level::Slide)
        .collect()
}

fn schema(id: &str) -> Value {
    let text =
        std::fs::read_to_string(packages().join(format!("library/catalog/{id}.schema.json")))
            .expect("the pattern's schema");
    serde_json::from_str(&text).expect("JSON")
}

/// The catalog's shared master and a slide module as a deck, the module at `path`.
fn deck(path: &str, source: Vec<u8>) -> Files {
    let shared =
        read_folder(&packages().join("components/catalog/examples/_shared")).expect("the master");
    let mut files: Files = shared
        .into_iter()
        .map(|(p, bytes)| (format!("_shared/{p}"), bytes))
        .collect();
    files.insert(
        ".typeslides/config.json".into(),
        format!(
            "{{ \"library\": {} }}",
            typeslides_registry::Registry::shared()
                .newest_pins()
                .to_json()
        )
        .into_bytes(),
    );
    let module = path.trim_end_matches(".tsx");
    let entry = format!(
        "import {{ Presentation }} from \"@typeslides/components\";\n\
         import {{ ExampleMaster }} from \"./_shared/master\";\n\
         import Module from \"./{module}\";\n\n\
         const slide = typeof Module === \"function\" ? <Module /> : Module;\n\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <ExampleMaster />\n    {{slide}}\n  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), entry.into_bytes());
    files.insert(path.into(), source);
    files
}

/// A prop as the content `schema` takes: a length's text as the `{ value, unit }` a
/// structured output writes where the schema asks for one.
fn content_value(root: &Value, schema: &Value, p: &Prop) -> Value {
    let schema = match schema.get("$ref").and_then(Value::as_str) {
        Some(r) => &root["$defs"][r.trim_start_matches("#/$defs/")],
        None => schema,
    };
    if let Some(forms) = schema.get("anyOf").and_then(Value::as_array) {
        // The first form the value fits, else the value as it is.
        for f in forms {
            let v = content_value(root, f, p);
            if valid(root, f, &v, "").is_ok() {
                return v;
            }
        }
    }
    let wants_unit = schema
        .get("properties")
        .is_some_and(|p| p.get("value").is_some() && p.get("unit").is_some());
    match p {
        Prop::Null => Value::Null,
        Prop::Bool(b) => json!(b),
        Prop::Number(n) if n.fract() == 0.0 => json!(*n as i64),
        Prop::Number(n) => json!(n),
        Prop::String(s) if wants_unit => {
            let at = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
            json!({ "value": s[..at].parse::<f64>().unwrap_or(0.0), "unit": &s[at..] })
        }
        Prop::String(s) => json!(s),
        Prop::List(items) => Value::Array(
            items
                .iter()
                .map(|i| content_value(root, &schema["items"], i))
                .collect(),
        ),
        Prop::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), content_value(root, &schema["properties"][k], v)))
                .collect(),
        ),
    }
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

/// The content the pattern's example call states, as its schema writes it.
fn example_content(id: &str) -> Value {
    let path = format!("catalog/examples/{id}.tsx");
    let source = std::fs::read(packages().join("components").join(&path)).expect("the example");
    let root = evaluate(&deck(&path, source), ENTRY)
        .expect("the example evaluates")
        .root;
    let call = find(&root, id).expect("the example calls its pattern");
    let schema = schema(id);
    let mut out = Map::new();
    for (k, v) in &call.props {
        out.insert(
            k.clone(),
            content_value(&schema, &schema["properties"][k], v),
        );
    }
    // The call's child: what the design drew stands in it, and the component role's child is
    // the one node the example wrote in the call, at the deck's source.
    let written: Vec<&Node> = call
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(n),
            Child::Text(_) => None,
        })
        .flat_map(|n| deck_nodes(n, &path))
        .collect();
    if let Some(n) = written.first() {
        let props: Map<String, Value> = n
            .props
            .iter()
            .map(|(k, v)| (k.clone(), content_value(&schema, &Value::Null, v)))
            .collect();
        out.insert(
            "children".into(),
            json!({ "component": n.component, "props": props }),
        );
    }
    Value::Object(out)
}

/// The nodes under `node`, itself included, written in the deck file `path`.
fn deck_nodes<'n>(node: &'n Node, path: &str) -> Vec<&'n Node> {
    if node.source.as_ref().is_some_and(|s| s.file == path) {
        return vec![node];
    }
    node.children
        .iter()
        .flat_map(|c| match c {
            Child::Node(n) => deck_nodes(n, path),
            Child::Text(_) => Vec::new(),
        })
        .collect()
}

#[test]
fn every_patterns_example_holds_content_its_schema_takes_and_prints_as_a_slide_that_builds() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut failures = Vec::new();
    let all = patterns(&registry);
    assert!(all.len() >= 21, "{} patterns", all.len());
    for p in all {
        let content = example_content(p.id);
        let schema = schema(p.id);
        if let Err(e) = valid(&schema, &schema, &content, "") {
            failures.push(format!("{}: {e}", p.id));
            continue;
        }
        let (path, printed) =
            print_pattern_slide(&registry, p.id, "written", &content).expect("the slide prints");
        assert_eq!(path, "slides/written.tsx");
        let report = check(&deck(&path, printed.clone().into_bytes()), ENTRY, None);
        if report.errors > 0 || report.failure.is_some() {
            failures.push(format!("{}: {printed}\n{report:#?}", p.id));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_patterns_schema_takes_new_content_and_refuses_what_its_contract_does_not_hold() {
    let schema = schema("KpiRow");
    let content = example_content("KpiRow");
    let takes = |edit: &dyn Fn(&mut Value)| {
        let mut c = content.clone();
        edit(&mut c);
        valid(&schema, &schema, &c, "").is_ok()
    };
    assert!(takes(&|_| {}));
    // Content: another title, two figures instead of four, a figure as a number, no change.
    assert!(takes(&|c| c["title"] = json!("Year one")));
    assert!(takes(&|c| {
        let metrics = c["metrics"].as_array_mut().expect("metrics");
        metrics.truncate(2);
        metrics[1]["value"] = json!(812);
        metrics[1]
            .as_object_mut()
            .expect("a figure")
            .remove("delta");
    }));
    // Past its capacity: a fifth figure, a value longer than a tile holds, a title too long.
    assert!(!takes(&|c| {
        let metrics = c["metrics"].as_array_mut().expect("metrics");
        let first = metrics[0].clone();
        metrics.push(first);
    }));
    assert!(!takes(
        &|c| c["metrics"][0]["value"] = json!("1,234,567,890 units")
    ));
    assert!(!takes(&|c| c["title"] = json!("x".repeat(61))));
    // Form: a prop the contract does not name, a design it does not have, no figures.
    assert!(!takes(&|c| c["gap"] = json!("2cm")));
    assert!(!takes(&|c| c["design"] = json!("ring")));
    assert!(!takes(&|c| {
        c.as_object_mut().expect("content").remove("metrics");
    }));
}

/// What a structured-output provider counts in a schema.
#[derive(Debug, Default)]
struct Budget {
    /// Properties not listed in their object's `required`.
    optional: usize,
    /// Schemas with `anyOf` or a list of types, each of which the provider compiles as a
    /// union.
    unions: usize,
    properties: usize,
    enum_values: usize,
    /// The deepest nesting of objects.
    depth: usize,
    /// The characters of every property name, enum value and const value.
    names: usize,
    references: usize,
}

fn measure(schema: &Value, depth: usize, out: &mut Budget) {
    match schema {
        Value::Object(fields) => {
            let mut depth = depth;
            if fields.get("type") == Some(&json!("object")) {
                depth += 1;
                out.depth = out.depth.max(depth);
            }
            if fields.contains_key("anyOf") || fields.get("type").is_some_and(Value::is_array) {
                out.unions += 1;
            }
            if fields.contains_key("$ref") {
                out.references += 1;
            }
            if let Some(Value::Object(properties)) = fields.get("properties") {
                let required: Vec<&Value> = fields
                    .get("required")
                    .and_then(Value::as_array)
                    .map(|r| r.iter().collect())
                    .unwrap_or_default();
                for name in properties.keys() {
                    out.properties += 1;
                    out.names += name.chars().count();
                    if !required.contains(&&json!(name)) {
                        out.optional += 1;
                    }
                }
                for p in properties.values() {
                    measure(p, depth, out);
                }
            }
            if let Some(Value::Array(values)) = fields.get("enum") {
                out.enum_values += values.len();
                out.names += values.iter().map(|v| v.to_string().len()).sum::<usize>();
            }
            if let Some(c) = fields.get("const") {
                out.names += c.to_string().len();
            }
            for (k, v) in fields {
                if !matches!(k.as_str(), "properties" | "enum" | "const" | "required") {
                    measure(v, depth, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| measure(v, depth, out)),
        _ => {}
    }
}

/// The limits of `docs/design/agent-authoring.md` (structured output): 24 optional and 16
/// union parameters a request (Anthropic); 5,000 properties, 10 levels of nesting, 1,000
/// enum values and 120,000 characters of names (OpenAI); no recursion, so no reference.
#[test]
fn every_pattern_schema_fits_the_structured_output_limits() {
    let mut over = Vec::new();
    for p in patterns(&Registry::new(&PRESENTATION_COMPONENTS)) {
        let schema = schema(p.id);
        let mut b = Budget::default();
        measure(&schema, 0, &mut b);
        let compact = serde_json::to_string(&schema).expect("JSON").len();
        println!("{}: {b:?}, {compact} characters", p.id);
        if b.optional > 24
            || b.unions > 16
            || b.properties > 5000
            || b.depth > 10
            || b.enum_values > 1000
            || b.names > 120_000
            || b.references > 0
        {
            over.push(format!("{}: {b:?}", p.id));
        }
    }
    assert!(over.is_empty(), "{over:#?}");
}

#[test]
fn every_tree_design_of_the_library_conforms_as_the_runtime_draws_it() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut checked = 0;
    let mut failed = Vec::new();
    for contract in registry.contracts() {
        for design in registry.designs(contract.id) {
            let tree = registry.design_drawing(contract.id, design.id);
            if !matches!(tree.map(|t| t.form), Some(DesignForm::Tree { .. })) {
                continue;
            }
            let failures = check_tree_design(&registry, contract, design);
            if !failures.is_empty() {
                failed.push((contract.id, design.id, failures));
            }
            checked += 1;
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
    assert!(checked >= 22, "{checked} tree designs checked");
}

/// The figure row's tiles drawn into a body placed at `body`, the design's title filling the
/// title placeholder.
fn kpi_row_drawn(body: Node) -> Node {
    let mut title = Node::new("Title");
    title.children.push(Child::Text("t".into()));
    let mut drawn = Node::new("Drawn");
    drawn.children = vec![Child::from(title), Child::from(body)].into();
    drawn
}

fn tiles_box(props: &[(&str, Prop)], props_of_items: &BTreeMap<String, Prop>) -> Node {
    let mut body = Node::new("Box");
    for (k, v) in props {
        body.props.insert((*k).to_string(), v.clone());
    }
    let Some(Prop::List(metrics)) = props_of_items.get("metrics") else {
        return body;
    };
    for m in metrics {
        let mut tile = Node::new("KpiTile");
        if let Prop::Object(fields) = m {
            for (k, v) in fields {
                tile.props.insert(k.clone(), v.clone());
            }
        }
        body.children.push(Child::from(tile));
    }
    body
}

fn placement_failures(
    registry: &Registry,
    contract: &ComponentContract,
    design: &DesignMeta,
    body: &[(&str, Prop)],
) -> Vec<String> {
    let draw = |props: BTreeMap<String, Prop>, _children: Vec<Child>| {
        let mut drawn = kpi_row_drawn(tiles_box(body, &props));
        // The title draws the sample's title, so the title role is drawn.
        if let (Some(Child::Node(t)), Some(Prop::String(text))) =
            (drawn.children.first_mut(), props.get("title"))
        {
            t.children = vec![Child::Text(text.clone())].into();
        }
        Ok((drawn, Vec::new()))
    };
    registry
        .check_design_with(contract, design, &draw)
        .into_iter()
        .filter(|f| f.check == Check::Placement)
        .map(|f| f.message)
        .collect()
}

#[test]
fn a_design_that_places_its_body_at_a_frame_fails_design_placement_and_its_area_passes() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let contract = registry.contract("KpiRow").expect("the figure row");
    let design = registry.design("KpiRow", "tiles").expect("its tiles");
    let area = Prop::Object(BTreeMap::from([(
        "placeholder".to_string(),
        Prop::Object(BTreeMap::from([
            ("type".to_string(), Prop::String("body".into())),
            ("idx".to_string(), Prop::Number(1.0)),
        ])),
    )]));
    // The mistake: the body placed at the master's numbers.
    let broken = placement_failures(
        &registry,
        contract,
        design,
        &[
            ("position", Prop::String("absolute".into())),
            ("inset", Prop::String("5cm 1.27cm auto 1.27cm".into())),
        ],
    );
    assert!(
        broken.iter().any(|m| m == "its body Box takes no area")
            && broken.iter().any(|m| m == "its Box writes an inset"),
        "{broken:?}"
    );
    // The fix: the body laid out in the contract's area.
    assert_eq!(
        placement_failures(&registry, contract, design, &[("area", area.clone())]),
        Vec::<String>::new()
    );
    // Another placeholder's area, and placeholders the contract does not name.
    let mut other = *contract;
    other.placeholders = Some(Placeholders {
        fills: &["title", "body"],
        area: Some(("body", 2)),
    });
    let wrong = placement_failures(&registry, &other, design, &[("area", area.clone())]);
    assert_eq!(wrong.len(), 2, "{wrong:?}");
    // A placeholder counts as often as the contract names it: one title is not two.
    other.placeholders = Some(Placeholders {
        fills: &["title", "title"],
        area: Some(("body", 1)),
    });
    let once = placement_failures(&registry, &other, design, &[("area", area)]);
    assert_eq!(once.len(), 1, "{once:?}");
}

#[test]
fn the_committed_library_catalogs_are_what_the_designs_draw() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for (file, content) in library_catalogs(&registry).expect("every design draws") {
        let committed = std::fs::read_to_string(packages().join("library").join(&file)).ok();
        assert!(
            committed.as_deref() == Some(content.as_str()),
            "packages/library/{file} is stale: run `cargo run -p typeslides-lsp --example generate`"
        );
    }
}

#[test]
fn a_patterns_catalog_entry_gives_its_designs_facets_from_their_trees() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let catalogs = library_catalogs(&registry).expect("every design draws");
    let (_, patterns) = catalogs
        .iter()
        .find(|(f, _)| f == "catalog/patterns.json")
        .expect("the patterns' catalog");
    let patterns: Value = serde_json::from_str(patterns).expect("JSON");
    let facets = |id: &str| {
        patterns["patterns"]
            .as_array()
            .and_then(|all| all.iter().find(|p| p["id"] == id))
            .map(|p| p["designs"][0]["facets"].clone())
            .expect("the pattern")
    };
    assert_eq!(facets("KpiRow")["direction"], "horizontal");
    assert_eq!(facets("KpiRow")["max"]["metrics"], 4);
    assert_eq!(facets("MetricHighlight")["direction"], "vertical");
    assert_eq!(facets("EvidenceSummary")["direction"], "grid");
    assert_eq!(facets("Cover")["direction"], "free");
    assert_eq!(facets("PageField")["ornaments"], 1);
    assert_eq!(facets("KpiRow")["ornaments"], 0);
    assert_eq!(facets("PictureCaption")["pictures"], json!(["picture"]));
    let kpi = patterns["patterns"]
        .as_array()
        .and_then(|all| all.iter().find(|p| p["id"] == "KpiRow"))
        .expect("the figure row");
    assert_eq!(kpi["designs"][0]["layoutType"], "titleOnly");
    assert_eq!(
        kpi["placeholders"]["area"],
        json!({ "type": "body", "idx": 1 })
    );
    assert_eq!(kpi["schema"], "catalog/KpiRow.schema.json");
}
