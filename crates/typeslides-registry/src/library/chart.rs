//! The library charts. Each writes its data as a sheet: categories down column A from row
//! 2, each series' name in row 1 and its values below it, one column per series. The
//! formulas and caches of the chart name those cells, and the registry fills the embedded
//! workbook from them.

use std::collections::BTreeMap;

use super::{Call, Expanded, js, node, num, obj, text, val};
use typecore_registry::node::Prop;

/// The spreadsheet column of zero-based index `n`: `A`, ..., `Z`, `AA`.
fn column(n: usize) -> String {
    let mut out = Vec::new();
    let mut c = n as i64;
    while c >= 0 {
        out.push(char::from(b'A' + (c % 26) as u8));
        c = c / 26 - 1;
    }
    out.iter().rev().collect()
}

/// The points of a cache: none for a blank, as Excel writes the cache of an empty cell.
fn points(values: &[Prop]) -> Prop {
    Prop::List(
        values
            .iter()
            .enumerate()
            .filter(|(_, v)| **v != Prop::Null)
            .map(|(idx, v)| obj([("idx", num(idx as f64)), ("v", text(&js::string(v)))]))
            .collect(),
    )
}

fn str_ref(f: &str, values: &[Prop]) -> Prop {
    obj([(
        "strRef",
        obj([
            ("f", text(f)),
            (
                "strCache",
                obj([
                    ("ptCount", val(num(values.len() as f64))),
                    ("pt", points(values)),
                ]),
            ),
        ]),
    )])
}

fn num_ref(f: &str, values: &[Prop]) -> Prop {
    obj([(
        "numRef",
        obj([
            ("f", text(f)),
            (
                "numCache",
                obj([
                    ("formatCode", text("General")),
                    ("ptCount", val(num(values.len() as f64))),
                    ("pt", points(values)),
                ]),
            ),
        ]),
    )])
}

/// One series as a deck gives it.
struct Series {
    name: Prop,
    values: Vec<Prop>,
    color: Option<Prop>,
}

/// The chart's data: its categories and series.
struct Data {
    categories: Vec<Prop>,
    series: Vec<Series>,
}

fn data(call: &mut Call<'_>) -> Result<Data, String> {
    let Some(Prop::List(categories)) = call.take("categories") else {
        return Err("a chart has categories".into());
    };
    let Some(Prop::List(list)) = call.take("series") else {
        return Err("a chart has series".into());
    };
    let mut series = Vec::new();
    for s in list {
        let Prop::Object(mut o) = s else {
            return Err("a series is { name, values, color }".into());
        };
        let values = match o.remove("values") {
            Some(Prop::List(v)) => v,
            _ => return Err("a series has values".into()),
        };
        let Some(name) = o.remove("name").filter(|n| *n != Prop::Null) else {
            return Err("a series has a name".into());
        };
        series.push(Series {
            name,
            values,
            color: o.remove("color").filter(js::truthy),
        });
    }
    Ok(Data { categories, series })
}

/// Where the category and value cells of series `i` are.
struct Cells {
    name: String,
    categories: String,
    values: String,
}

fn cells(data: &Data, i: usize) -> Cells {
    let last = data.categories.len() + 1;
    let col = column(i + 1);
    Cells {
        name: format!("Sheet1!${col}$1"),
        categories: format!("Sheet1!$A$2:$A${last}"),
        values: format!("Sheet1!${col}$2:${col}${last}"),
    }
}

/// Each series' common fields, with `extra` and `refs` (the category and value
/// references, by the names the chart kind gives them).
fn series(
    data: &Data,
    extra: impl Fn(usize) -> BTreeMap<String, Prop>,
    refs: impl Fn(&Data, &Series, &Cells) -> [(&'static str, Prop); 2],
) -> Prop {
    Prop::List(
        data.series
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let at = cells(data, i);
                let mut out = BTreeMap::new();
                out.insert("idx".to_string(), val(num(i as f64)));
                out.insert("order".to_string(), val(num(i as f64)));
                out.insert(
                    "tx".to_string(),
                    str_ref(&at.name, std::slice::from_ref(&s.name)),
                );
                if let Some(color) = &s.color {
                    out.insert("spPr".to_string(), obj([("fill", color.clone())]));
                }
                for (k, v) in extra(i) {
                    match (out.remove(&k), v) {
                        (Some(Prop::Object(a)), Prop::Object(b)) => {
                            out.insert(k, Prop::Object(super::deep_merge(a, b)));
                        }
                        (_, v) => {
                            out.insert(k, v);
                        }
                    }
                }
                for (k, v) in refs(data, s, &at) {
                    out.insert(k.to_string(), v);
                }
                Prop::Object(out)
            })
            .collect(),
    )
}

/// Categories as text and values as numbers: `cat` and `val`.
fn category_refs(data: &Data, s: &Series, at: &Cells) -> [(&'static str, Prop); 2] {
    [
        ("cat", str_ref(&at.categories, &data.categories)),
        ("val", num_ref(&at.values, &s.values)),
    ]
}

fn chart_title(heading: &str) -> Prop {
    obj([
        (
            "tx",
            obj([(
                "rich",
                obj([
                    ("bodyPr", Prop::Bool(true)),
                    (
                        "p",
                        Prop::List(vec![obj([(
                            "r",
                            Prop::List(vec![obj([("t", text(heading))])]),
                        )])]),
                    ),
                ]),
            )]),
        ),
        ("overlay", val(Prop::Bool(false))),
    ])
}

/// The chart space around `plot_area`, from the call's `frame`, `name`, `descr`,
/// `graphicFrame`, `title` and `legend`. `frame`, `name`, `descr` and `graphicFrame` are the
/// graphic frame's, which the deck builder lifts the chart into.
fn chart_space(call: &mut Call<'_>, plot_area: BTreeMap<String, Prop>) -> BTreeMap<String, Prop> {
    let frame = call.take("frame");
    let name = call.take("name").filter(js::truthy);
    let descr = call.take("descr").filter(js::truthy);
    let graphic_frame = call.take("graphicFrame");
    let heading = call.take("title").filter(js::truthy);
    let legend = call.take("legend").unwrap_or_else(|| text("r"));
    let mut chart = BTreeMap::new();
    match heading {
        Some(h) => {
            chart.insert("title".to_string(), chart_title(&js::string(&h)));
            chart.insert("autoTitleDeleted".to_string(), val(Prop::Bool(false)));
        }
        None => {
            chart.insert("autoTitleDeleted".to_string(), val(Prop::Bool(true)));
        }
    }
    let mut plot = BTreeMap::new();
    plot.insert("layout".to_string(), Prop::Bool(true));
    plot.extend(plot_area);
    chart.insert("plotArea".to_string(), Prop::Object(plot));
    if js::truthy(&legend) {
        chart.insert(
            "legend".to_string(),
            obj([
                ("legendPos", val(legend)),
                ("overlay", val(Prop::Bool(false))),
            ]),
        );
    }
    chart.insert("plotVisOnly".to_string(), val(Prop::Bool(true)));
    chart.insert("dispBlanksAs".to_string(), val(text("gap")));
    let mut out = BTreeMap::new();
    if let Some(f) = frame {
        out.insert("frame".to_string(), f);
    }
    if let Some(n) = name {
        out.insert("name".to_string(), n);
    }
    if let Some(d) = descr {
        out.insert("descr".to_string(), d);
    }
    if let Some(g) = graphic_frame {
        out.insert("graphicFrame".to_string(), g);
    }
    out.insert("date1904".to_string(), val(Prop::Bool(false)));
    out.insert("roundedCorners".to_string(), val(Prop::Bool(false)));
    out.insert("chart".to_string(), Prop::Object(chart));
    out
}

/// The props an axis of either kind writes: its id, the axis it crosses and its side.
fn axis_common(id: f64, cross: f64, position: &str) -> BTreeMap<String, Prop> {
    let mut out = BTreeMap::new();
    out.insert("axId".to_string(), val(num(id)));
    out.insert(
        "scaling".to_string(),
        obj([("orientation", val(text("minMax")))]),
    );
    out.insert("delete".to_string(), val(Prop::Bool(false)));
    out.insert("axPos".to_string(), val(text(position)));
    out.insert("majorTickMark".to_string(), val(text("out")));
    out.insert("minorTickMark".to_string(), val(text("none")));
    out.insert("tickLblPos".to_string(), val(text("nextTo")));
    out.insert("crossAx".to_string(), val(num(cross)));
    out.insert("crosses".to_string(), val(text("autoZero")));
    out
}

fn category_axis(id: f64, cross: f64, position: &str) -> Prop {
    let mut out = axis_common(id, cross, position);
    out.insert("auto".to_string(), val(Prop::Bool(true)));
    out.insert("lblAlgn".to_string(), val(text("ctr")));
    out.insert("lblOffset".to_string(), val(num(100.0)));
    out.insert("noMultiLvlLbl".to_string(), val(Prop::Bool(false)));
    Prop::Object(out)
}

fn value_axis(id: f64, cross: f64, position: &str, gridlines: bool, between: &str) -> Prop {
    let mut out = axis_common(id, cross, position);
    if gridlines {
        out.insert("majorGridlines".to_string(), Prop::Bool(true));
    }
    out.insert(
        "numFmt".to_string(),
        obj([
            ("formatCode", text("General")),
            ("sourceLinked", Prop::Bool(true)),
        ]),
    );
    out.insert("crossBetween".to_string(), val(text(between)));
    Prop::Object(out)
}

/// A category axis (id 1) crossing a value axis (id 2).
fn axes(category_position: &str, value_position: &str) -> [(String, Prop); 2] {
    [
        (
            "catAx".to_string(),
            category_axis(1.0, 2.0, category_position),
        ),
        (
            "valAx".to_string(),
            value_axis(2.0, 1.0, value_position, true, "between"),
        ),
    ]
}

fn data_labels(on: bool) -> Option<(String, Prop)> {
    on.then(|| {
        (
            "dLbls".to_string(),
            obj([
                ("showLegendKey", val(Prop::Bool(false))),
                ("showVal", val(Prop::Bool(true))),
                ("showCatName", val(Prop::Bool(false))),
                ("showSerName", val(Prop::Bool(false))),
                ("showPercent", val(Prop::Bool(false))),
                ("showBubbleSize", val(Prop::Bool(false))),
            ]),
        )
    })
}

fn axis_ids() -> Prop {
    Prop::List(vec![val(num(1.0)), val(num(2.0))])
}

fn group(entries: Vec<(String, Prop)>) -> Prop {
    Prop::Object(entries.into_iter().collect())
}

fn labels(call: &mut Call<'_>, default: bool) -> bool {
    call.take("dataLabels").map_or(default, |p| js::truthy(&p))
}

fn string_or(call: &mut Call<'_>, name: &str, default: &str) -> String {
    call.take(name)
        .map_or_else(|| default.to_string(), |p| js::string(&p))
}

/// A bar or column chart of `series` over `categories`. `truncatedAxis` writes nothing: only
/// the chart check reads it ([`super::chart_check::check`]).
pub(super) fn bar_chart(mut call: Call<'_>) -> Expanded {
    let d = data(&mut call)?;
    let direction = string_or(&mut call, "direction", "col");
    let grouping = string_or(&mut call, "grouping", "clustered");
    let on = labels(&mut call, false);
    let stacked = grouping != "clustered";
    let mut bar = vec![
        ("barDir".to_string(), val(text(&direction))),
        ("grouping".to_string(), val(text(&grouping))),
        ("varyColors".to_string(), val(Prop::Bool(false))),
        (
            "ser".to_string(),
            series(
                &d,
                |_| BTreeMap::from([("invertIfNegative".to_string(), val(Prop::Bool(false)))]),
                category_refs,
            ),
        ),
    ];
    bar.extend(data_labels(on));
    bar.push(("gapWidth".to_string(), val(num(150.0))));
    if stacked {
        bar.push(("overlap".to_string(), val(num(100.0))));
    }
    bar.push(("axId".to_string(), axis_ids()));
    let across = direction == "bar";
    let mut plot = BTreeMap::from([("barChart".to_string(), group(bar))]);
    plot.extend(axes(
        if across { "l" } else { "b" },
        if across { "b" } else { "l" },
    ));
    let space = chart_space(&mut call, plot);
    Ok(node("Chart", space, Vec::new()))
}

/// A line chart of `series` over `categories`.
pub(super) fn line_chart(mut call: Call<'_>) -> Expanded {
    let d = data(&mut call)?;
    let markers = call.take("markers").is_none_or(|p| js::truthy(&p));
    let smooth = call.take("smooth").is_some_and(|p| js::truthy(&p));
    let on = labels(&mut call, false);
    let mut line = vec![
        ("grouping".to_string(), val(text("standard"))),
        ("varyColors".to_string(), val(Prop::Bool(false))),
        (
            "ser".to_string(),
            series(
                &d,
                |_| {
                    BTreeMap::from([
                        (
                            "marker".to_string(),
                            obj([("symbol", val(text(if markers { "circle" } else { "none" })))]),
                        ),
                        ("smooth".to_string(), val(Prop::Bool(smooth))),
                    ])
                },
                category_refs,
            ),
        ),
    ];
    line.extend(data_labels(on));
    line.push(("marker".to_string(), val(Prop::Bool(true))));
    line.push(("axId".to_string(), axis_ids()));
    let mut plot = BTreeMap::from([("lineChart".to_string(), group(line))]);
    plot.extend(axes("b", "l"));
    let space = chart_space(&mut call, plot);
    Ok(node("Chart", space, Vec::new()))
}

/// A pie, or a doughnut with `holeSize`, of one series over `categories`.
pub(super) fn pie_chart(mut call: Call<'_>) -> Expanded {
    let d = data(&mut call)?;
    if d.series.len() != 1 {
        return Err("a pie chart shows one series".into());
    }
    let doughnut = call.take("doughnut").is_some_and(|p| js::truthy(&p));
    let hole = call.take("holeSize").unwrap_or(num(50.0));
    let on = labels(&mut call, true);
    let mut pie = vec![
        ("varyColors".to_string(), val(Prop::Bool(true))),
        (
            "ser".to_string(),
            series(&d, |_| BTreeMap::new(), category_refs),
        ),
    ];
    pie.extend(data_labels(on));
    pie.push(("firstSliceAng".to_string(), val(num(0.0))));
    let plot = if doughnut {
        pie.push(("holeSize".to_string(), val(hole)));
        BTreeMap::from([("doughnutChart".to_string(), group(pie))])
    } else {
        BTreeMap::from([("pieChart".to_string(), group(pie))])
    };
    let space = chart_space(&mut call, plot);
    Ok(node("Chart", space, Vec::new()))
}

/// An area chart of `series` over `categories`, standard or stacked.
pub(super) fn area_chart(mut call: Call<'_>) -> Expanded {
    let d = data(&mut call)?;
    let grouping = string_or(&mut call, "grouping", "standard");
    let on = labels(&mut call, false);
    let mut area = vec![
        ("grouping".to_string(), val(text(&grouping))),
        ("varyColors".to_string(), val(Prop::Bool(false))),
        (
            "ser".to_string(),
            series(&d, |_| BTreeMap::new(), category_refs),
        ),
    ];
    area.extend(data_labels(on));
    area.push(("axId".to_string(), axis_ids()));
    let mut plot = BTreeMap::from([("areaChart".to_string(), group(area))]);
    plot.extend(axes("b", "l"));
    let space = chart_space(&mut call, plot);
    Ok(node("Chart", space, Vec::new()))
}

/// A scatter chart: each series' values over the numeric `categories` as x.
pub(super) fn scatter_chart(mut call: Call<'_>) -> Expanded {
    let d = data(&mut call)?;
    if d.categories.iter().any(|c| !matches!(c, Prop::Number(_))) {
        return Err("a scatter chart's categories are the x values, numbers".into());
    }
    let markers = call.take("markers").is_none_or(|p| js::truthy(&p));
    let lines = call.take("lines").is_some_and(|p| js::truthy(&p));
    let smooth = call.take("smooth").is_some_and(|p| js::truthy(&p));
    let on = labels(&mut call, false);
    let style = match (lines, smooth) {
        (true, true) => "smoothMarker",
        (true, false) => "lineMarker",
        (false, _) => "marker",
    };
    let mut scatter = vec![
        ("scatterStyle".to_string(), val(text(style))),
        ("varyColors".to_string(), val(Prop::Bool(false))),
        (
            "ser".to_string(),
            series(
                &d,
                |_| {
                    let mut out = BTreeMap::from([
                        (
                            "marker".to_string(),
                            obj([("symbol", val(text(if markers { "circle" } else { "none" })))]),
                        ),
                        ("smooth".to_string(), val(Prop::Bool(smooth))),
                    ]);
                    // Points alone are drawn without the line joining them.
                    if !lines {
                        out.insert("spPr".to_string(), obj([("line", text("none"))]));
                    }
                    out
                },
                |data, s, at| {
                    [
                        ("xVal", num_ref(&at.categories, &data.categories)),
                        ("yVal", num_ref(&at.values, &s.values)),
                    ]
                },
            ),
        ),
    ];
    scatter.extend(data_labels(on));
    scatter.push(("axId".to_string(), axis_ids()));
    let mut plot = BTreeMap::from([("scatterChart".to_string(), group(scatter))]);
    plot.insert(
        "valAx".to_string(),
        Prop::List(vec![
            value_axis(1.0, 2.0, "b", false, "midCat"),
            value_axis(2.0, 1.0, "l", true, "midCat"),
        ]),
    );
    let space = chart_space(&mut call, plot);
    Ok(node("Chart", space, Vec::new()))
}

/// A radar chart of `series` over `categories`, one spoke per category.
pub(super) fn radar_chart(mut call: Call<'_>) -> Expanded {
    let d = data(&mut call)?;
    let filled = call.take("filled").is_some_and(|p| js::truthy(&p));
    let markers = call.take("markers").is_none_or(|p| js::truthy(&p));
    let on = labels(&mut call, false);
    let style = if filled { "filled" } else { "marker" };
    let mut radar = vec![
        ("radarStyle".to_string(), val(text(style))),
        ("varyColors".to_string(), val(Prop::Bool(false))),
        (
            "ser".to_string(),
            series(
                &d,
                |_| {
                    if filled {
                        BTreeMap::new()
                    } else {
                        BTreeMap::from([(
                            "marker".to_string(),
                            obj([("symbol", val(text(if markers { "circle" } else { "none" })))]),
                        )])
                    }
                },
                category_refs,
            ),
        ),
    ];
    radar.extend(data_labels(on));
    radar.push(("axId".to_string(), axis_ids()));
    let mut plot = BTreeMap::from([("radarChart".to_string(), group(radar))]);
    plot.extend(axes("b", "l"));
    let space = chart_space(&mut call, plot);
    Ok(node("Chart", space, Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_named_as_a_spreadsheet_names_them() {
        assert_eq!(column(0), "A");
        assert_eq!(column(25), "Z");
        assert_eq!(column(26), "AA");
        assert_eq!(column(27), "AB");
        assert_eq!(column(701), "ZZ");
        assert_eq!(column(702), "AAA");
    }
}
