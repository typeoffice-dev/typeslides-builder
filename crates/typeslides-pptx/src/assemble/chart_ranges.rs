//! An imported chart's cell references checked against the workbook kept with it: every
//! sheet a formula names is in the workbook and every range lies within the sheet's cells.
//! The formulas are the `c:f` elements of a chart part and the `cx:f` and `cx:nf` elements of
//! an extended chart part. A workbook the writer builds from the chart's own references holds them by
//! construction; one kept as read may not, after the chart's references were changed.

use std::borrow::Cow;
use std::collections::BTreeMap;

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_model::chart::{
    formula::Range, formula::cell, formula::formula_areas, formula::formula_range,
};
use typecore_ooxml::{attribute_value, reference_text};

use crate::{Content, Package, Root};
use typecore_package::limits::{Entries, ReadLimits};
use typecore_package::{DrawingRoot, Finding};

use super::*;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// The formula elements of a chart part, as the writer spells them.
const CHART_FORMULA: &[&str] = &["c:f"];

/// The formula elements of an extended chart part, as the writer spells them: a dimension's
/// data formula and the formula of its name (both `cx:CT_Formula`).
const EXTENDED_CHART_FORMULA: &[&str] = &["cx:f", "cx:nf"];

/// A sheet's cells as the first and last (row, column), zero-based; `None` for a sheet with
/// no cells.
type Used = Option<((u32, u32), (u32, u32))>;

/// The sheets of a workbook by name, or why it cannot be read.
type Sheets = Result<BTreeMap<String, Used>, String>;

/// The most formulas, and the most values outside their types, a check of a deck lists.
pub(crate) const LISTED: usize = 10_000;

/// The most bytes of XML the workbooks of one deck's charts are read for together: eight times
/// what [`ReadLimits::total_xml_bytes`] allows one of them.
const WORKBOOKS_XML_BYTES: u64 = 256 << 20;

/// The workbooks the charts of one deck name, each read once however many charts name it.
struct Workbooks<'l> {
    /// The limits each is read within.
    limits: &'l ReadLimits,
    /// The most bytes of XML they are read for together.
    bound: u64,
    /// The bytes of XML read so far.
    inflated: u64,
    /// What each read gave; `None` for one whose bytes there are none of.
    read: BTreeMap<String, Option<Sheets>>,
}

impl<'l> Workbooks<'l> {
    fn new(limits: &'l ReadLimits) -> Self {
        Self {
            limits,
            bound: WORKBOOKS_XML_BYTES,
            inflated: 0,
            read: BTreeMap::new(),
        }
    }

    /// The sheets of the workbook `name`, whose bytes `load` gives the first time it is asked
    /// for; `None` when there are none.
    fn sheets<B: AsRef<[u8]>>(
        &mut self,
        name: &str,
        load: impl FnOnce() -> Option<B>,
    ) -> Option<&Sheets> {
        if !self.read.contains_key(name) {
            let sheets = if self.inflated > self.bound {
                Some(Err(format!(
                    "the workbooks of the deck's charts hold more than {} bytes of XML together",
                    self.bound
                )))
            } else {
                load().map(|b| used_ranges(b.as_ref(), self.limits, &mut self.inflated))
            };
            self.read.insert(name.to_owned(), sheets);
        }
        self.read.get(name)?.as_ref()
    }
}

/// What the deck's imported charts name outside the workbooks kept with them, one finding
/// per formula, the first [`LISTED`], under the chart part's name. Each workbook is read within `limits`.
pub(super) fn findings(deck: &Deck, chart_names: &[String], limits: &ReadLimits) -> Vec<Finding> {
    let mut workbooks = Workbooks::new(limits);
    let mut out = Vec::new();
    for (chart, part) in deck.charts.iter().zip(chart_names) {
        let sheets = match &chart.workbook {
            Some(Workbook::Package(bytes)) => workbooks.sheets(part, || Some(bytes)),
            Some(Workbook::Cells(_)) => None,
            None => chart
                .rels
                .iter()
                .find_map(|r| match (&r.kind, &r.target) {
                    (RelKind::Package, RelTarget::Asset(path)) => Some(path),
                    _ => None,
                })
                .and_then(|path| workbooks.sheets(path, || deck.assets.load(path).ok())),
        };
        let Some(sheets) = sheets else { continue };
        let xml = typecore_ooxml::write_fragment(&chart.chart, "c:chartSpace");
        for message in outside(&xml, CHART_FORMULA, sheets, LISTED - out.len()) {
            out.push(Finding {
                part: part.clone(),
                message,
            });
        }
    }
    out
}

/// What the chart parts and extended chart parts of a package as read name outside the
/// workbook each relates as its embedded package, one finding per formula, the first
/// [`LISTED`], under the part's name. Each workbook is read within `limits`.
#[cfg(test)]
pub(crate) fn package_findings(package: &Package, limits: &ReadLimits) -> Vec<Finding> {
    package_findings_with(package, limits, &|_| None)
}

/// [`package_findings`] for a package whose binary parts `binary` inflates by name, the parts
/// it holds as bytes read from it.
pub(crate) fn package_findings_with(
    package: &Package,
    limits: &ReadLimits,
    binary: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Vec<Finding> {
    let content: BTreeMap<&str, &Content> = package
        .parts
        .iter()
        .map(|p| (p.name.as_str(), &p.content))
        .collect();
    let mut workbooks = Workbooks::new(limits);
    let mut out = Vec::new();
    for part in &package.parts {
        let Content::Typed { root, .. } = &part.content else {
            continue;
        };
        let element = match root {
            Root::Drawing(DrawingRoot::Chart(_)) => CHART_FORMULA,
            Root::Drawing(DrawingRoot::ExtendedChart(_)) => EXTENDED_CHART_FORMULA,
            _ => continue,
        };
        let rels = match content.get(crate::disassemble::rels_name(&part.name).as_str()) {
            Some(Content::Xml(bytes) | Content::Binary(bytes)) => relationships(bytes),
            _ => continue,
        };
        let load = |name: &str| match content.get(name) {
            Some(Content::Binary(bytes)) => Some(Cow::Borrowed(bytes.as_slice())),
            Some(_) => None,
            None => binary(name).map(Cow::Owned),
        };
        let named = rels
            .iter()
            .filter(|(_, ty, _)| ty.ends_with("/package"))
            .map(|(_, _, target)| crate::disassemble::resolve(&part.name, target))
            .find(|name| workbooks.sheets(name, || load(name)).is_some());
        let Some(sheets) = named.and_then(|name| workbooks.read.get(&name)?.as_ref()) else {
            continue;
        };
        for message in outside(&root.write(), element, sheets, LISTED - out.len()) {
            out.push(Finding {
                part: part.name.clone(),
                message,
            });
        }
    }
    out
}

/// What the formulas of the chart `chart_xml`, the text of its `elements`, name outside the
/// `sheets` of its workbook, one line per formula, at most `most` of them.
fn outside(chart_xml: &str, elements: &[&str], sheets: &Sheets, most: usize) -> Vec<String> {
    if most == 0 {
        return Vec::new();
    }
    let sheets = match sheets {
        Ok(s) => s,
        Err(e) => return vec![format!("its workbook cannot be read: {e}")],
    };
    let formulas = match formulas(chart_xml, elements) {
        Ok(f) => f,
        Err(e) => return vec![format!("its formulas cannot be read: {e}")],
    };
    let mut out = Vec::new();
    for formula in formulas {
        if out.len() == most {
            break;
        }
        // A defined name or a constant is not a range this check reads.
        let Some(areas) = formula_areas(&formula) else {
            continue;
        };
        for (sheet, first, last) in areas {
            // `[1]Sheet1!A1` names another workbook.
            if sheet.starts_with('[') {
                continue;
            }
            let problem = match sheets.get(&sheet) {
                None => Some(format!("its workbook has no sheet {sheet:?}")),
                Some(None) => Some(format!("sheet {sheet:?} of its workbook has no cells")),
                Some(Some((lo, hi))) => {
                    (first.0 < lo.0 || first.1 < lo.1 || last.0 > hi.0 || last.1 > hi.1).then(
                        || {
                            format!(
                                "it lies outside the cells of sheet {sheet:?} ({})",
                                area(&(sheet.clone(), *lo, *hi))
                            )
                        },
                    )
                }
            };
            if let Some(problem) = problem {
                out.push(format!("{formula}: {problem}"));
                break;
            }
        }
    }
    out
}

/// `A1:D5` for a range's corners.
fn area((_, (r1, c1), (r2, c2)): &Range) -> String {
    format!(
        "{}{}:{}{}",
        crate::xlsx::column_name(*c1),
        r1 + 1,
        crate::xlsx::column_name(*c2),
        r2 + 1
    )
}

/// The text of every one of `elements` in a chart part, in document order.
fn formulas(chart_xml: &str, elements: &[&str]) -> Result<Vec<String>, String> {
    let mut reader = Reader::from_str(chart_xml);
    let mut out = Vec::new();
    let mut in_formula = false;
    // The text of the open formula, `None` until a piece of it is read: a reference is its
    // own event, so a text with references in it arrives in pieces.
    let mut text: Option<String> = None;
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(s) if elements.contains(&s.name().as_ref()) => in_formula = true,
            Event::End(e) if elements.contains(&e.name().as_ref()) => {
                in_formula = false;
                out.extend(text.take());
            }
            Event::Text(t) if in_formula => {
                text.get_or_insert_with(String::new).push_str(&t);
            }
            Event::GeneralRef(r) if in_formula => {
                let piece = reference_text(&r)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("unknown entity reference &{};", &*r))?;
                text.get_or_insert_with(String::new).push_str(&piece);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

/// The sheets of a spreadsheet by name, each with the cells it holds: its `dimension`, or
/// the corners of its cells when it states none. Every part read counts against `limits`
/// together, and a sheet part several sheets name is read once. The bytes of XML it was read for
/// are added to `inflated`: a part that cannot be read as the most bytes one part may hold.
fn used_ranges(xlsx: &[u8], limits: &ReadLimits, inflated: &mut u64) -> Sheets {
    let mut entries = Entries::open(xlsx, limits).map_err(|e| e.to_string())?;
    let sheets = sheets_of(&mut entries);
    let unread = if sheets.is_err() {
        limits.xml_part_bytes
    } else {
        0
    };
    *inflated = inflated
        .saturating_add(entries.xml_bytes())
        .saturating_add(unread);
    sheets
}

/// [`used_ranges`] of the opened spreadsheet `entries`.
fn sheets_of(entries: &mut Entries<'_>) -> Sheets {
    let mut entry = |name: &str| -> Result<Option<Vec<u8>>, String> {
        entries.xml(name).map_err(|e| e.to_string())
    };
    let book_name = entry("_rels/.rels")?
        .and_then(|rels| {
            relationships(&rels)
                .into_iter()
                .find(|(_, ty, _)| ty.ends_with("/officeDocument"))
                .map(|(_, _, target)| target.trim_start_matches('/').to_owned())
        })
        .unwrap_or_else(|| "xl/workbook.xml".to_owned());
    let book = entry(&book_name)?.ok_or_else(|| format!("no {book_name}"))?;
    let (dir, file) = book_name.rsplit_once('/').unwrap_or(("", &book_name));
    let rels_name = if dir.is_empty() {
        format!("_rels/{file}.rels")
    } else {
        format!("{dir}/_rels/{file}.rels")
    };
    let targets: BTreeMap<String, String> = entry(&rels_name)?
        .map(|r| relationships(&r))
        .unwrap_or_default()
        .into_iter()
        .map(|(id, _, target)| {
            let part = match target.strip_prefix('/') {
                Some(absolute) => absolute.to_owned(),
                None if dir.is_empty() => target,
                None => format!("{dir}/{target}"),
            };
            (id, part)
        })
        .collect();
    let mut out = BTreeMap::new();
    let mut read: BTreeMap<&str, Used> = BTreeMap::new();
    for (name, id) in sheet_list(&book)? {
        let Some(part) = targets.get(&id) else {
            continue;
        };
        let used = match read.get(part.as_str()) {
            Some(used) => *used,
            None => {
                let used = match entry(part)? {
                    Some(sheet) => used_range(&sheet)?,
                    None => None,
                };
                read.insert(part, used);
                used
            }
        };
        out.insert(name, used);
    }
    Ok(out)
}

/// (Id, Type, Target) of every relationship of a relationships part.
fn relationships(xml: &[u8]) -> Vec<(String, String, String)> {
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == "Relationship" => {
                let attr = |key: &str| {
                    e.attributes()
                        .with_checks(false)
                        .flatten()
                        .find(|a| a.key.as_ref() == key)
                        .map(|a| a.value.into_owned())
                        .unwrap_or_default()
                };
                out.push((attr("Id"), attr("Type"), attr("Target")));
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// (name, relationship ID) of every sheet the workbook lists.
fn sheet_list(book: &[u8]) -> Result<Vec<(String, String)>, String> {
    let mut reader = quick_xml::NsReader::from_reader(book);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    loop {
        match reader.read_resolved_event_into(&mut buf) {
            Ok((ns, Event::Start(e) | Event::Empty(e)))
                if e.local_name().as_ref() == "sheet"
                    && matches!(ns, quick_xml::name::ResolveResult::Bound(n) if n.as_ref() == MAIN) =>
            {
                let mut name = None;
                let mut id = None;
                for a in e.attributes().with_checks(false).flatten() {
                    let value = attribute_value(&a).map_err(|e| e.to_string())?.into_owned();
                    match a.key.local_name().as_ref() {
                        "name" => name = Some(value),
                        "id" if a.key.prefix().is_some() => id = Some(value),
                        _ => {}
                    }
                }
                if let (Some(name), Some(id)) = (name, id) {
                    out.push((name, id));
                }
            }
            Ok((_, Event::Eof)) => break,
            Ok(_) => {}
            Err(e) => return Err(e.to_string()),
        }
        buf.clear();
    }
    Ok(out)
}

/// A worksheet's `dimension`, or the corners of the cells it holds.
fn used_range(sheet: &[u8]) -> Result<Used, String> {
    let mut reader = Reader::from_reader(sheet);
    let mut buf = Vec::new();
    let mut corners: Used = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                let local = e.local_name();
                let key = match local.as_ref() {
                    "dimension" => "ref",
                    "c" => "r",
                    _ => {
                        buf.clear();
                        continue;
                    }
                };
                let value = e
                    .attributes()
                    .with_checks(false)
                    .flatten()
                    .find(|a| a.key.as_ref() == key)
                    .map(|a| a.value.into_owned());
                let Some(value) = value else {
                    buf.clear();
                    continue;
                };
                if local.as_ref() == "dimension" {
                    if let Some((_, lo, hi)) = formula_range(&format!("s!{value}")) {
                        return Ok(Some((lo, hi)));
                    }
                } else if let Some(cell) = cell(&value) {
                    corners = Some(match corners {
                        None => (cell, cell),
                        Some((lo, hi)) => (
                            (lo.0.min(cell.0), lo.1.min(cell.1)),
                            (hi.0.max(cell.0), hi.1.max(cell.1)),
                        ),
                    });
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(e.to_string()),
        }
        buf.clear();
    }
    Ok(corners)
}

#[cfg(test)]
mod tests;
