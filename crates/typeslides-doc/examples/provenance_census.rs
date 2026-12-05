//! Census of literal provenance over an evaluated deck: every prop leaf and text child of
//! every node, classified by where its value was written.
//!
//! `cargo run --release -p typeslides-doc --example provenance_census -- <deck folder> <entry> [runs]`

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use typecore_author::{ElementRanges, Form, Literal, Value, element_at};
use typecore_doc::Files;
use typecore_doc::is_module;
use typecore_registry::{Child, Node, Prop, Source};
use typeslides_author::literal_of;
use typeslides_doc::{evaluate, read_folder};

#[derive(Default, Debug)]
struct Found {
    verified: usize,
    wrong: usize,
    none: usize,
}

#[derive(Default, Debug)]
struct Counts {
    found: BTreeMap<&'static str, Found>,
    leaves: usize,
    own: usize,
    via_call: usize,
    same_module: usize,
    other_module: usize,
    computed: usize,
}

struct Census<'f> {
    files: &'f Files,
    cache: BTreeMap<Source, Option<ElementRanges>>,
    counts: Counts,
    samples: Vec<String>,
}

fn leaf_eq(prop: &Prop, lit: &Literal) -> bool {
    match (prop, lit) {
        (Prop::String(a), Literal::String(b)) => a == b,
        (Prop::Number(a), Literal::Number(b)) => a == b,
        (Prop::Bool(a), Literal::Bool(b)) => a == b,
        _ => false,
    }
}

fn leaves(prefix: &str, prop: &Prop, out: &mut Vec<(String, Prop)>) {
    match prop {
        Prop::Object(m) => {
            for (k, v) in m {
                leaves(&format!("{prefix}.{k}"), v, out);
            }
        }
        Prop::List(l) => {
            for (i, v) in l.iter().enumerate() {
                leaves(&format!("{prefix}.{i}"), v, out);
            }
        }
        Prop::Null => {}
        leaf => out.push((prefix.to_string(), leaf.clone())),
    }
}

fn value_literals(value: &Value, out: &mut Vec<Literal>) {
    match value {
        Value::Literal(l) => out.push(l.value.clone()),
        Value::Object { entries, .. } => entries.iter().for_each(|(_, v)| value_literals(v, out)),
        Value::Array { items, .. } => items.iter().for_each(|v| value_literals(v, out)),
        _ => {}
    }
}

impl Census<'_> {
    fn ranges(&mut self, at: &Source) -> Option<ElementRanges> {
        if let Some(r) = self.cache.get(at) {
            return r.clone();
        }
        let found = self
            .files
            .get(&at.file)
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|text| element_at(&at.file, text, at).ok().flatten());
        self.cache.insert(at.clone(), found.clone());
        found
    }

    fn written_elsewhere(&self, file: &str, prop: &Prop) -> Option<bool> {
        let needles: Vec<String> = match prop {
            Prop::String(s) => {
                let json = serde_json::to_string(s).unwrap();
                vec![
                    json.clone(),
                    format!("'{s}'"),
                    format!("`{s}`"),
                    format!("={json}"),
                ]
            }
            Prop::Number(n) => vec![format!("{n}")],
            _ => return None,
        };
        let has = |text: &str| needles.iter().any(|n| text.contains(n.as_str()));
        let own = self
            .files
            .get(file)
            .and_then(|b| std::str::from_utf8(b).ok())
            .is_some_and(has);
        if own {
            return Some(true);
        }
        self.files
            .iter()
            .filter(|(p, _)| is_module(p))
            .any(|(_, b)| std::str::from_utf8(b).is_ok_and(has))
            .then_some(false)
    }

    /// Whether the literal [`literal_of`] finds for `path` holds `leaf`, read again from
    /// the range it answers; none when it finds none.
    fn check(&mut self, node: &Node, path: &str, leaf: &Prop) -> Option<bool> {
        let files = self.files;
        let found = literal_of(node, path, |p| {
            files.get(p).and_then(|b| String::from_utf8(b.clone()).ok())
        })
        .ok()??;
        let text = std::str::from_utf8(self.files.get(&found.file)?).ok()?;
        let raw = &text[found.range.clone()];
        Some(match (leaf, found.form) {
            (Prop::String(s), Form::JsxText) => {
                raw.split_whitespace().collect::<Vec<_>>()
                    == s.split_whitespace().collect::<Vec<_>>()
            }
            (Prop::String(s), _) => {
                let inner = &raw[1..raw.len() - 1];
                inner == s || serde_json::from_str::<String>(raw).is_ok_and(|v| &v == s)
            }
            (Prop::Number(n), _) => raw.replace('_', "").parse::<f64>().is_ok_and(|v| v == *n),
            (Prop::Bool(b), _) => raw == b.to_string(),
            _ => false,
        })
    }

    fn node(&mut self, node: &Node) {
        let own = node.source.as_ref().and_then(|s| self.ranges(s));
        let mut list = Vec::new();
        for (k, v) in &node.props {
            leaves(k, v, &mut list);
        }
        let mut texts = Vec::new();
        for (i, c) in node.children.iter().enumerate() {
            if let Child::Text(t) = c {
                texts.push((format!("children.{i}"), Prop::String(t.clone())));
            }
        }
        let calls: Vec<Vec<Literal>> = node
            .call_stack
            .clone()
            .iter()
            .map(|c| {
                let mut lits = Vec::new();
                if let Some(r) = self.ranges(c) {
                    for a in &r.attributes {
                        if let Some(v) = &a.value {
                            value_literals(v, &mut lits);
                        }
                    }
                    lits.extend(r.texts.iter().map(|t| t.value.clone()));
                }
                lits
            })
            .collect();
        for (path, leaf) in list.iter().chain(texts.iter()) {
            self.counts.leaves += 1;
            let is_own = own.as_ref().is_some_and(|r| {
                if path.starts_with("children.") {
                    r.texts.iter().any(|t| match (&t.value, leaf) {
                        (Literal::String(a), Prop::String(b)) => a.trim() == b.trim(),
                        (l, p) => leaf_eq(p, l),
                    })
                } else {
                    let parts: Vec<&str> = path.split('.').collect();
                    matches!(r.value_at(&parts), Some(Value::Literal(l)) if leaf_eq(leaf, &l.value))
                }
            });
            if is_own {
                self.counts.own += 1;
                continue;
            }
            let class = if calls
                .iter()
                .any(|lits| lits.iter().any(|l| leaf_eq(leaf, l)))
            {
                "via_call"
            } else {
                let file = node.source.as_ref().map(|s| s.file.as_str()).unwrap_or("");
                match self.written_elsewhere(file, leaf) {
                    Some(true) => "same_module",
                    Some(false) => "other_module",
                    None => "computed",
                }
            };
            let verdict = self.check(node, path, leaf);
            let f = self.counts.found.entry(class).or_default();
            match verdict {
                Some(true) => f.verified += 1,
                Some(false) => {
                    f.wrong += 1;
                    if self.samples.len() < 60 {
                        self.samples.push(format!(
                            "WRONG {class} <{}> {path} = {leaf:?}",
                            node.component
                        ));
                    }
                }
                None => {
                    f.none += 1;
                    if class != "computed" && self.samples.len() < 60 {
                        self.samples.push(format!(
                            "none {class} {:?} <{}> {path} = {leaf:?}",
                            node.source.as_ref().map(|s| s.to_string()),
                            node.component
                        ));
                    }
                }
            }
            if class == "via_call" {
                self.counts.via_call += 1;
                continue;
            }
            let file = node.source.as_ref().map(|s| s.file.as_str()).unwrap_or("");
            match self.written_elsewhere(file, leaf) {
                Some(true) => {
                    self.counts.same_module += 1;
                }
                Some(false) => {
                    self.counts.other_module += 1;
                }
                None => self.counts.computed += 1,
            }
        }
        for c in &node.children {
            if let Child::Node(n) = c {
                self.node(n);
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = Path::new(&args[1]);
    let entry = &args[2];
    let runs: usize = args.get(3).map_or(1, |r| r.parse().unwrap());
    let files = read_folder(root).unwrap();
    let mut times = Vec::new();
    let mut evaluated = None;
    for _ in 0..runs {
        let t = Instant::now();
        let e = evaluate(&files, entry).unwrap();
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        evaluated = Some(e);
    }
    times.sort_by(f64::total_cmp);
    let evaluated = evaluated.unwrap();
    println!(
        "evaluate ms: median {:.1} min {:.1} max {:.1} over {runs}",
        times[times.len() / 2],
        times[0],
        times[times.len() - 1]
    );
    println!("diagnostics: {}", evaluated.diagnostics.len());
    let mut census = Census {
        files: &files,
        cache: BTreeMap::new(),
        counts: Counts::default(),
        samples: Vec::new(),
    };
    census.node(&evaluated.root);
    println!("{:#?}", census.counts);
    for s in &census.samples {
        println!("  {s}");
    }
}
