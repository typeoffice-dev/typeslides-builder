//! Reads one schema instance into the model, writes it back, reports what the model
//! read wrongly and records every row the instance holds (`rows::Record`).

use typecore_ooxml_compare::{Difference, Element as Tree};
use typeslides_model::schema;
use typecore_model::schema::m;
use typecore_ooxml::{Bound, Element, TypeBinding, Unknown};

use crate::rows::{Record, Unread};

/// Reads, checks and writes back the instance `xml` of the root `qname`, comparing the
/// written XML with `expected`. Returns the problems found; every row the instance holds
/// is judged into `record`.
pub fn check(qname: &str, xml: &[u8], expected: &[u8], record: &mut Record) -> Vec<String> {
    // Elements no part root holds that the model still types: Office Math inside
    // `a14:m` and the math settings, each read on its own.
    match qname {
        "m:oMathPara" => return check_fragment::<m::OMathPara>(qname, xml, expected, record),
        "m:mathPr" => return check_fragment::<m::MathPr>(qname, xml, expected, record),
        _ => {}
    }
    let root = match typeslides_pptx::Root::read(qname, xml) {
        None => return vec![format!("{qname} is not a typed root")],
        Some(Err(e)) => return vec![format!("read: {}", e.message)],
        Some(Ok(root)) => root,
    };
    let Some(binding) = schema::bindings().into_iter().find(|b| b.ct == root.ct()) else {
        return vec![format!("{qname}: no binding for {}", root.ct())];
    };
    let mut problems = Vec::new();
    let mut missing = Vec::new();
    root.missing_required(&mut missing);
    problems.extend(missing.into_iter().map(|m| format!("required {m} missing")));
    let mut unread = Unread::default();
    root.walk(&mut |ct, u| {
        report(ct, u, &mut problems);
        unread.note(ct, u);
    });
    compare(binding, xml, expected, root.write().as_bytes(), &unread, record, &mut problems);
    problems
}

/// Reads, checks and writes back an element that is not a part root.
fn check_fragment<T: Element + Bound>(qname: &str, xml: &[u8], expected: &[u8], record: &mut Record) -> Vec<String> {
    let value: T = match typeslides_model::read_part(xml) {
        Ok(v) => v,
        Err(e) => return vec![format!("read: {}", e.message)],
    };
    let mut problems = Vec::new();
    let mut missing = Vec::new();
    value.missing_required(&mut missing);
    problems.extend(missing.into_iter().map(|m| format!("required {m} missing")));
    let mut unread = Unread::default();
    value.walk(&mut |ct, u| {
        report(ct, u, &mut problems);
        unread.note(ct, u);
    });
    let written = typecore_ooxml::write_fragment(&value, qname);
    compare(T::binding(), xml, expected, written.as_bytes(), &unread, record, &mut problems);
    problems
}

/// The undeclared content one owning type kept, as problems.
fn report(owner: &str, unknown: &Unknown, problems: &mut Vec<String>) {
    problems.extend(unknown.rejected.iter().map(|m| format!("{owner} rejected {m}")));
    // A declared attribute whose value was rejected is kept too; the line above reports it.
    let rejected = |q: &str| unknown.rejected.iter().any(|r| r.starts_with(&format!("@{q}=")));
    problems.extend(unknown.attrs.iter().filter(|a| !rejected(&a.qname)).map(|a| format!("undeclared @{} in {owner}", a.qname)));
    for (_, fragment) in &unknown.children {
        let (uri, local) = fragment.root_name().unwrap_or_default();
        problems.push(format!("opaque {{{uri}}}{local} in {owner}"));
    }
}

/// Compares the written XML with the expected copy and judges the instance's rows.
fn compare(binding: TypeBinding, xml: &[u8], expected: &[u8], written: &[u8], unread: &Unread, record: &mut Record, problems: &mut Vec<String>) {
    let trees = (|| -> Result<(Tree, Tree, Tree), typecore_ooxml_compare::Error> {
        Ok((typecore_ooxml_compare::parse_exact(xml)?, typecore_ooxml_compare::parse_exact(expected)?, typecore_ooxml_compare::parse_exact(written)?))
    })();
    let (input, expected, written) = match trees {
        Ok(t) => t,
        Err(e) => {
            problems.push(format!("compare: {e}"));
            return;
        }
    };
    let diffs: Vec<Difference> = typecore_ooxml_compare::diff(&expected, &written);
    problems.extend(diffs.iter().map(|d| format!("differs at {}: {}", generic(&d.path), d.detail)));
    record.add(binding, &input, &written, &diffs, unread);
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
