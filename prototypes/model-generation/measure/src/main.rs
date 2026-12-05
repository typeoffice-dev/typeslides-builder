//! Round-trips every CT_TextBody element of a corpus through both candidates and
//! compares each write with the original as normalized XML.
//!
//! Usage: measure roundtrip <out.json> <deck.pptx>...
//!        measure bindings <b|c> <out.json>

use std::collections::BTreeMap;
use std::io::Read;
use std::process::ExitCode;
use std::time::Instant;

use ooxml_runtime::{Bound, Item, Reader, read_fragment, write_fragment};

const TARGETS: &[(&str, &str, &str)] = &[
    ("http://schemas.openxmlformats.org/presentationml/2006/main", "txBody", "p:txBody"),
    ("http://schemas.openxmlformats.org/drawingml/2006/main", "txBody", "a:txBody"),
    ("http://schemas.openxmlformats.org/drawingml/2006/chart", "rich", "c:rich"),
    ("http://schemas.openxmlformats.org/drawingml/2006/chart", "txPr", "c:txPr"),
];

fn fragments(xml: &[u8], out: &mut Vec<(String, String)>) -> Result<(), String> {
    let mut r = Reader::new(xml);
    let root = r.root().map_err(|e| e.0)?;
    if !root.empty {
        walk(&mut r, out)?;
    }
    Ok(())
}

fn walk(r: &mut Reader<'_>, out: &mut Vec<(String, String)>) -> Result<(), String> {
    loop {
        match r.next().map_err(|e| e.0)? {
            Item::End => return Ok(()),
            Item::Text(_) => {}
            Item::Start(s) => {
                if let Some((_, _, name)) = TARGETS.iter().find(|(u, l, _)| *u == s.uri && *l == s.local) {
                    out.push((name.to_string(), r.capture(&s).map_err(|e| e.0)?.xml));
                } else if !s.empty {
                    walk(r, out)?;
                }
            }
        }
    }
}

#[derive(Default)]
struct Tally {
    fragments: usize,
    read_errors: BTreeMap<String, usize>,
    differing: usize,
    difference_kinds: BTreeMap<String, usize>,
    examples: Vec<String>,
    nanos: u128,
}

impl Tally {
    fn record(&mut self, at: &str, original: &str, result: Result<String, String>) {
        self.fragments += 1;
        match result {
            Err(e) => {
                *self.read_errors.entry(e.chars().take(80).collect()).or_default() += 1;
                self.examples.push(format!("{at} :: read error {e}"));
            }
            Ok(written) => match typecore_ooxml_compare::diff_xml(original.as_bytes(), written.as_bytes()) {
                Err(e) => *self.read_errors.entry(format!("written xml: {e}")).or_default() += 1,
                Ok(d) if d.is_empty() => {}
                Ok(d) => {
                    self.differing += 1;
                    let kind = d[0].path.rsplit('/').next().unwrap_or("").to_string();
                    *self.difference_kinds.entry(kind).or_default() += 1;
                    self.examples.push(format!("{at} :: {}", d[0]));
                }
            },
        }
    }

    fn json(&self) -> String {
        let map = |m: &BTreeMap<String, usize>| {
            m.iter().map(|(k, v)| format!("{:?}: {v}", k)).collect::<Vec<_>>().join(", ")
        };
        format!(
            "{{\"fragments\": {}, \"read_errors\": {{{}}}, \"differing\": {}, \"difference_kinds\": {{{}}}, \"examples\": [{}], \"read_write_ms\": {}}}",
            self.fragments,
            map(&self.read_errors),
            self.differing,
            map(&self.difference_kinds),
            self.examples.iter().map(|e| format!("{e:?}")).collect::<Vec<_>>().join(", "),
            self.nanos / 1_000_000
        )
    }
}

fn candidate_c(xml: &str, name: &str) -> Result<String, String> {
    let body: proto_c::model::TextBody = read_fragment(xml.as_bytes()).map_err(|e| e.0)?;
    Ok(write_fragment(&body, name))
}

fn candidate_b(xml: &str, name: &str) -> Result<String, String> {
    let raw: proto_b::raw::TextBody = read_fragment(xml.as_bytes()).map_err(|e| e.0)?;
    let semantic = proto_b::semantic::TextBody::from_raw(raw, name);
    Ok(write_fragment(&semantic.to_raw(), name))
}

fn roundtrip(out: &str, decks: &[String]) -> Result<(), String> {
    let mut b = Tally::default();
    let mut c = Tally::default();
    let (mut parts, mut deck_errors) = (0usize, 0usize);
    for deck in decks {
        let bytes = std::fs::read(deck).map_err(|e| format!("{deck}: {e}"))?;
        let Ok(mut zip) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else {
            deck_errors += 1;
            continue;
        };
        for i in 0..zip.len() {
            let Ok(mut f) = zip.by_index(i) else { continue };
            let Ok(name) = f.name().map(|n| n.into_owned()) else { continue };
            let wanted = name.starts_with("ppt/") && name.ends_with(".xml") && !name.contains("/_rels/");
            if !wanted {
                continue;
            }
            let mut data = Vec::new();
            if f.read_to_end(&mut data).is_err() {
                continue;
            }
            let mut found = Vec::new();
            if fragments(&data, &mut found).is_err() {
                continue;
            }
            parts += 1;
            for (root, xml) in found {
                let t = Instant::now();
                let rc = candidate_c(&xml, &root);
                c.nanos += t.elapsed().as_nanos();
                c.record(&format!("{deck} {name}"), &xml, rc);
                let t = Instant::now();
                let rb = candidate_b(&xml, &root);
                b.nanos += t.elapsed().as_nanos();
                b.record(&format!("{deck} {name}"), &xml, rb);
            }
        }
    }
    let json = format!(
        "{{\"decks\": {}, \"unreadable_decks\": {}, \"parts_with_xml\": {}, \"c\": {}, \"b\": {}}}\n",
        decks.len(),
        deck_errors,
        parts,
        c.json(),
        b.json()
    );
    std::fs::write(out, &json).map_err(|e| e.to_string())?;
    print!("{json}");
    Ok(())
}

fn bindings(which: &str, out: &str) -> Result<(), String> {
    let (types, tokens) = match which {
        "c" => (proto_c::model::bindings(), proto_c::model::token_bindings()),
        "b" => (proto_b::raw::bindings(), proto_b::raw::token_bindings()),
        other => return Err(format!("unknown candidate {other}")),
    };
    let mut rows = Vec::new();
    for t in types {
        for f in t.fields {
            match f.choice {
                None => rows.push(format!("[{:?}, {:?}, {:?}, {:?}]", t.ct, f.xml, format!("{:?}", f.kind), f.field)),
                Some(choice) => {
                    for (variant, xml) in choice().variants {
                        rows.push(format!("[{:?}, {:?}, \"Child\", {:?}]", t.ct, xml, format!("{}::{variant}", f.field)));
                    }
                }
            }
        }
    }
    for t in tokens {
        for tok in t.tokens {
            rows.push(format!("[{:?}, {:?}, \"Token\", \"\"]", t.st, tok));
        }
    }
    let _ = <proto_c::model::TextBody as Bound>::binding;
    std::fs::write(out, format!("[\n{}\n]\n", rows.join(",\n"))).map_err(|e| e.to_string())?;
    println!("{} binding rows", rows.len());
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("roundtrip") if args.len() >= 3 => roundtrip(&args[1], &args[2..]),
        Some("bindings") if args.len() == 3 => bindings(&args[1], &args[2]),
        _ => Err("usage: measure roundtrip <out.json> <deck.pptx>... | measure bindings <b|c> <out.json>".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
