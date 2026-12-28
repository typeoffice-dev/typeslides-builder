//! Usage: components <instance-dir>
//!
//! The component round trip over the schema instances: every part root the model reads
//! from an instance becomes the node a deck writes for it (`Registry::node_from_xml`), and
//! the node is written back and read again. A field that comes back different, and an
//! element or attribute no prop or child could hold, cannot be written as components;
//! each is listed by its path with the number of instances it appears in. Relationship
//! IDs are given back their original values before comparing, since a deck writes the
//! target and the registry numbers the relationship. A reference to a part the deck model
//! does not hold (the rows `coverage.md` lists without a component) is reported apart;
//! exits 1 on any other difference.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use typeslides_pptx::Root;
use typeslides_registry::{PACKAGE_WRITER_SETS, Registry};
use typecore_registry::Prop;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typecore_model::relationship::RelTarget;

/// Every `r:` attribute value in `xml`, each mapped to itself as a deck path.
fn relationship_ids(xml: &str) -> BTreeMap<String, Prop> {
    let mut out = BTreeMap::new();
    for part in xml.split(" r:").skip(1) {
        let Some((_, rest)) = part.split_once("=\"") else { continue };
        let Some((value, _)) = rest.split_once('"') else { continue };
        if !value.is_empty() {
            out.insert(value.to_string(), Prop::String(value.to_string()));
        }
    }
    out
}

/// `xml` without the attributes the package writer sets.
fn without_package_writer_values(xml: &str) -> String {
    let mut out = xml.to_string();
    for (ct, attr) in PACKAGE_WRITER_SETS {
        let element = match *ct {
            "p:CT_SlideIdListEntry" => "p:sldId",
            "p:CT_SlideMasterIdListEntry" => "p:sldMasterId",
            "p:CT_SlideLayoutIdListEntry" => "p:sldLayoutId",
            "p:CT_NotesMasterIdListEntry" => "p:notesMasterId",
            "p:CT_HandoutMasterIdListEntry" => "p:handoutMasterId",
            "p188:CT_CommentRelationship" => "p188:commentRel",
            other => panic!("{other} is set by the package writer and names no element here"),
        };
        let mut rest = out.as_str();
        let mut next = String::new();
        let open = format!("<{element} ");
        while let Some(at) = rest.find(&open) {
            let (before, tag) = rest.split_at(at);
            next.push_str(before);
            let end = tag.find('>').map_or(tag.len(), |e| e + 1);
            let (head, after) = tag.split_at(end);
            let cleaned = match head.find(&format!(" {attr}=\"")) {
                Some(a) => {
                    let value_end = head[a + attr.len() + 3..].find('"').map_or(head.len(), |v| a + attr.len() + 4 + v);
                    format!("{}{}", &head[..a], &head[value_end..])
                }
                None => head.to_string(),
            };
            next.push_str(&cleaned);
            rest = after;
        }
        next.push_str(rest);
        out = next;
    }
    out
}

/// An element path in the form a difference path takes: no prefixes, no indexes, the
/// relationships namespace written as `r:`.
fn plain(path: &str) -> String {
    let path = path.replace("@{http://schemas.openxmlformats.org/officeDocument/2006/relationships}", "@r:");
    let path = generic(&path);
    let joined: Vec<String> = path
        .trim_start_matches('/')
        .split('/')
        .map(|seg| match seg.strip_prefix('@') {
            Some(attr) => format!("@{attr}"),
            None => seg.rsplit_once(':').map_or(seg, |(_, local)| local).to_string(),
        })
        .collect();
    format!("/{}", joined.join("/"))
}

/// Whether a problem comes from a row no component can write: the reference itself, or
/// the difference its absence makes.
fn explained(registry: &Registry, problem: &str, all: &BTreeMap<String, (usize, String)>) -> bool {
    let unwritable = |p: &str| -> Option<String> {
        let rest = p.strip_prefix("unexpressed ")?;
        let (path, why) = rest.split_once(": ")?;
        let (owner, _) = why.split_once(" is a reference")?;
        let (ct, attr) = owner.split_once('@')?;
        registry.component_of(ct, attr).is_none().then(|| plain(path))
    };
    if unwritable(problem).is_some() {
        return true;
    }
    let Some(rest) = problem.strip_prefix("differs at ") else { return false };
    let Some((path, _)) = rest.split_once(": ") else { return false };
    let path = plain(path);
    all.keys().filter_map(|p| unwritable(p)).any(|u| u == path)
}

/// A difference path without its child indexes, so the same row groups together.
fn generic(path: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in path.chars() {
        match c {
            '[' => skip = true,
            ']' => skip = false,
            _ if !skip => out.push(c),
            _ => {}
        }
    }
    out
}

fn check(registry: &Registry, qname: &str, xml: &[u8]) -> Vec<String> {
    let root = match Root::read(qname, xml) {
        None => return vec![format!("{qname} is not a typed root")],
        Some(Err(e)) => return vec![format!("read: {}", e.message)],
        Some(Ok(root)) => root,
    };
    // What the package writer sets from the deck's structure is no component value.
    let written = without_package_writer_values(&root.write());
    let root = match Root::read(qname, written.as_bytes()) {
        Some(Ok(root)) => root,
        _ => return vec!["read without the package writer's values".into()],
    };
    let rels = relationship_ids(&written);
    let (node, mut problems) = match registry.node_from_xml(root.ct(), &written, &rels) {
        Ok(found) => found,
        Err(e) => return vec![format!("node: {e}")],
    };
    problems.iter_mut().for_each(|p| *p = format!("unexpressed {}", generic(p)));
    let (mut again, made) = match registry.xml_from_node(root.ct(), qname, &node) {
        Ok(found) => found,
        Err(findings) => {
            problems.extend(findings.into_iter().map(|f| format!("refused: {}", f.message)));
            return problems;
        }
    };
    for r in made {
        if let RelTarget::Asset(original) = &r.target {
            again = again.replace(&format!("=\"{}\"", r.id), &format!("=\"{original}\""));
        }
    }
    let back = match Root::read(qname, again.as_bytes()) {
        Some(Ok(back)) => back,
        Some(Err(e)) => {
            problems.push(format!("read back: {}", e.message));
            return problems;
        }
        None => {
            problems.push("read back: not a typed root".into());
            return problems;
        }
    };
    if back != root {
        let again = back.write();
        match typecore_ooxml_compare::diff_xml_exact(written.as_bytes(), again.as_bytes()) {
            Ok(diffs) if diffs.is_empty() => problems.push("differs in a value the XML writes the same".into()),
            Ok(diffs) => match kept_branch_lexical_forms(&diffs, &written, &again) {
                Ok(lexical) => problems.extend(
                    diffs
                        .into_iter()
                        .filter(|d| !lexical.contains(&d.path))
                        .map(|d| format!("differs at {}: {}", generic(&d.path), d.detail)),
                ),
                Err(e) => problems.push(format!("compare: {e}")),
            },
            Err(e) => problems.push(format!("compare: {e}")),
        }
    }
    problems
}

/// The paths of `exact` (where `written` and `again` differ) at which they differ only in
/// the lexical form of a value, inside an `mc:AlternateContent`. The model keeps a branch it does not choose as read,
/// and the registry writes the same values from the branch's props in their canonical
/// form (`false` as `0`); the values are the same, so no component lost anything.
fn kept_branch_lexical_forms(
    exact: &[typecore_ooxml_compare::Difference],
    written: &str,
    again: &str,
) -> Result<BTreeSet<String>, typecore_ooxml_compare::Error> {
    let by_value: BTreeSet<String> = typecore_ooxml_compare::diff_xml(written.as_bytes(), again.as_bytes())?
        .into_iter()
        .map(|d| d.path)
        .collect();
    Ok(exact
        .iter()
        .filter(|d| d.path.contains("/AlternateContent[") && !by_value.contains(&d.path))
        .map(|d| d.path.clone())
        .collect())
}

fn main() -> ExitCode {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: components <instance-dir>");
        return ExitCode::from(2);
    };
    let mut files: Vec<_> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "xml")).collect(),
        Err(e) => {
            eprintln!("{dir}: {e}");
            return ExitCode::from(2);
        }
    };
    files.sort();
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut problems: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut failed = 0;
    let mut checked = 0;
    for path in &files {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let Some((stem, _)) = name.split_once('.') else { continue };
        let Some((prefix, local)) = stem.split_once('_') else { continue };
        let qname = format!("{prefix}:{local}");
        // The fragment roots are not part roots: `m:oMathPara` is written inside `a14:m`,
        // and no presentation part holds `m:mathPr`.
        if qname == "m:oMathPara" || qname == "m:mathPr" {
            continue;
        }
        let xml = match std::fs::read(path) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                return ExitCode::from(2);
            }
        };
        checked += 1;
        let found = check(&registry, &qname, &xml);
        if !found.is_empty() {
            failed += 1;
        }
        let mut seen = BTreeSet::new();
        for p in found {
            if seen.insert(p.clone()) {
                let entry = problems.entry(p).or_insert((0, name.to_string()));
                entry.0 += 1;
            }
        }
    }
    let (explained, other): (Vec<_>, Vec<_>) = problems.iter().partition(|(p, _)| explained(&registry, p, &problems));
    println!("Rows without a component:");
    for (problem, (count, example)) in &explained {
        println!("{count:6} {problem}  [{example}]");
    }
    println!("Other differences:");
    for (problem, (count, example)) in &other {
        println!("{count:6} {problem}  [{example}]");
    }
    println!(
        "{checked} instance(s): {} clean, {failed} with differences; {} distinct difference(s) from rows without a component, {} other",
        checked - failed,
        explained.len(),
        other.len()
    );
    if other.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
