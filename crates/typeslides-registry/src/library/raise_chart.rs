//! `raise` for a chart: the library chart whose tag and props a chart node's chart space
//! gives, read from its one chart group, its series' caches, its title and its legend.

use std::collections::BTreeMap;

use super::raise::at;
use crate::meta::{Record, library_records};
use typecore_model::chart::MAX_BLANKS;
use typecore_registry::node::Prop;
use typecore_registry::units::number;

/// The library chart a chart node that states `props` is a candidate for, with the props its
/// data gives: the one chart group of its plot area names the component (`barChart` a
/// `BarChart`), the first series' categories its `categories`, each series' name and values
/// its `series`, and the bar direction and grouping, the title and the legend side its props
/// of those names. The residue holds the rest; `Registry::raise` offers the call only when
/// it expands back to the node.
pub(super) fn chart_call(
    props: &BTreeMap<String, Prop>,
) -> Option<(&'static Record, BTreeMap<String, Prop>)> {
    let Some(Prop::Object(plot)) = at(props, &["chart", "plotArea"]) else {
        return None;
    };
    let groups: Vec<(&String, &Prop)> = plot.iter().filter(|(k, _)| k.ends_with("Chart")).collect();
    let [(kind, group)] = groups[..] else {
        return None;
    };
    let name = match kind.as_str() {
        "barChart" => "BarChart",
        "lineChart" => "LineChart",
        "pieChart" | "doughnutChart" => "PieChart",
        "areaChart" => "AreaChart",
        _ => return None,
    };
    let record = library_records().iter().find(|r| r.name == name)?;
    // An import reads a chart group, which may repeat, as a list.
    let group = match group {
        Prop::List(items) if items.len() == 1 => &items[0],
        one => one,
    };
    let Prop::Object(group) = group else {
        return None;
    };
    let list = match group.get("ser")? {
        Prop::List(items) => items.iter().collect::<Vec<_>>(),
        one => vec![one],
    };
    let mut series = Vec::new();
    let mut categories = None;
    for ser in list {
        let Prop::Object(ser) = ser else { return None };
        if categories.is_none() {
            categories = Some(cache(ser.get("cat")?)?);
        }
        let name = cache(ser.get("tx")?)?.into_iter().next()?;
        let values = blank_cache(ser.get("val")?)?
            .into_iter()
            .map(|v| match v {
                Prop::String(s) => match s.parse::<f64>() {
                    Ok(n) if number(n) == s => Prop::Number(n),
                    _ => Prop::String(s),
                },
                other => other,
            })
            .collect();
        let mut one = BTreeMap::from([
            ("name".to_string(), name),
            ("values".to_string(), Prop::List(values)),
        ]);
        if let Some(color) = ser.get("spPr").and_then(series_color) {
            one.insert("color".into(), color);
        }
        series.push(Prop::Object(one));
    }
    let mut lifted = BTreeMap::from([
        ("categories".to_string(), Prop::List(categories?)),
        ("series".to_string(), Prop::List(series)),
    ]);
    let value = |path: &[&str]| -> Option<Prop> {
        match at(group, path)? {
            Prop::Object(o) => o.get("val").cloned(),
            other => Some(other.clone()),
        }
    };
    if name == "BarChart" {
        if let Some(d) = value(&["barDir"]) {
            lifted.insert("direction".into(), d);
        }
        if let Some(g) = value(&["grouping"]) {
            lifted.insert("grouping".into(), g);
        }
    }
    // Data labels as the library writes them for `dataLabels`: on for a pie unless it
    // has none, off for the others unless they are written so.
    let labels_on = group.get("dLbls") == Some(&library_labels());
    let pie = name == "PieChart";
    if labels_on != pie || (pie && group.contains_key("dLbls") && !labels_on) {
        lifted.insert("dataLabels".into(), Prop::Bool(labels_on));
    }
    if kind == "doughnutChart" {
        lifted.insert("doughnut".into(), Prop::Bool(true));
        if let Some(h) = value(&["holeSize"]) {
            lifted.insert("holeSize".into(), h);
        }
    }
    let chart = match props.get("chart") {
        Some(Prop::Object(c)) => c,
        _ => return None,
    };
    let title = at(chart, &["title", "tx", "rich", "p"]).and_then(|p| {
        let p = match p {
            Prop::List(items) if items.len() == 1 => &items[0],
            Prop::List(_) => return None,
            one => one,
        };
        let Prop::Object(p) = p else { return None };
        let runs = match p.get("r")? {
            Prop::List(items) => items.clone(),
            one => vec![one.clone()],
        };
        let text: Option<String> = runs
            .iter()
            .map(|r| match r {
                Prop::Object(o) => match o.get("t") {
                    Some(Prop::String(t)) => Some(t.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        text
    });
    if let Some(t) = title {
        lifted.insert("title".into(), Prop::String(t));
    }
    match at(chart, &["legend", "legendPos"]) {
        Some(Prop::Object(o)) => {
            if let Some(v) = o.get("val") {
                lifted.insert("legend".into(), v.clone());
            }
        }
        _ if !chart.contains_key("legend") => {
            lifted.insert("legend".into(), Prop::Bool(false));
        }
        _ => {}
    }
    Some((record, lifted))
}

/// A series' shape properties as the color the library writes them from (`spPr: { fill }`):
/// a solid fill of a scheme slot or of an RGB color and nothing else.
fn series_color(sp_pr: &Prop) -> Option<Prop> {
    let Prop::Object(sp) = sp_pr else { return None };
    let [(kind, fill)] = sp.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    let Prop::Object(fill) = fill else {
        return None;
    };
    if kind != "solidFill" {
        return None;
    }
    let [(model, value)] = fill.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    let Prop::Object(value) = value else {
        return None;
    };
    let [(attr, Prop::String(v))] = value.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    match (model.as_str(), attr.as_str()) {
        ("schemeClr", "val") => Some(Prop::Object(BTreeMap::from([(
            "scheme".to_string(),
            Prop::String(v.clone()),
        )]))),
        ("srgbClr", "val") => Some(Prop::String(format!("#{v}"))),
        _ => None,
    }
}

/// The data labels the library writes for `dataLabels`, in canonical form.
fn library_labels() -> Prop {
    let off = || Prop::Object(BTreeMap::from([("val".to_string(), Prop::Bool(false))]));
    Prop::Object(BTreeMap::from([
        ("showBubbleSize".to_string(), off()),
        ("showCatName".to_string(), off()),
        ("showLegendKey".to_string(), off()),
        ("showPercent".to_string(), off()),
        ("showSerName".to_string(), off()),
        (
            "showVal".to_string(),
            Prop::Object(BTreeMap::from([("val".to_string(), Prop::Bool(true))])),
        ),
    ]))
}

/// The points of a series reference's cache (`strRef.strCache`, `numRef.numCache`) or
/// literal (`strLit`, `numLit`), or its plain value (`v`), in index order, as strings.
fn cache(reference: &Prop) -> Option<Vec<Prop>> {
    // A gap in the cache is a point the library cannot leave out.
    let mut points = blank_cache(reference)?;
    while points.last() == Some(&Prop::Null) {
        points.pop();
    }
    points.iter().all(|p| *p != Prop::Null).then_some(points)
}

/// The points of a chart reference's cache by index, `null` for each it holds none of up to the
/// number it counts.
fn blank_cache(reference: &Prop) -> Option<Vec<Prop>> {
    let Prop::Object(r) = reference else {
        return None;
    };
    if let Some(v) = r.get("v") {
        return Some(vec![v.clone()]);
    }
    let points = [
        &["strRef", "strCache"][..],
        &["numRef", "numCache"],
        &["strLit"],
        &["numLit"],
    ]
    .iter()
    .find_map(|path| at(r, path))?;
    let Prop::Object(points) = points else {
        return None;
    };
    let list = match points.get("pt") {
        Some(Prop::List(items)) => items.iter().collect::<Vec<_>>(),
        Some(one) => vec![one],
        None => Vec::new(),
    };
    let whole = |value: &Prop| -> Option<usize> {
        match value {
            Prop::Number(n) if *n >= 0.0 => Some(*n as usize),
            Prop::String(s) => s.parse().ok(),
            _ => None,
        }
    };
    let counted = match points.get("ptCount") {
        Some(Prop::Object(count)) => count.get("val").and_then(whole),
        _ => None,
    };
    let most = list.len() + MAX_BLANKS;
    let mut out = vec![Prop::Null; counted.unwrap_or(0).min(most)];
    for pt in list {
        let Prop::Object(pt) = pt else { return None };
        let idx = whole(pt.get("idx")?).filter(|idx| *idx < most)?;
        let v = match pt.get("v")? {
            Prop::String(s) => Prop::String(s.clone()),
            Prop::Number(n) => Prop::String(number(*n)),
            _ => return None,
        };
        if out.len() <= idx {
            out.resize(idx + 1, Prop::Null);
        }
        out[idx] = v;
    }
    Some(out)
}
