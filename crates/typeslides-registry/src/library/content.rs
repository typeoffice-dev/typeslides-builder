//! The content library: the devices a slide repeats (a figure tile, a takeaway band, a
//! quote, a numbered badge, a callout, a color swatch, a source line), each a `Box` of text
//! shapes or one preset shape.

use std::collections::BTreeMap;

use super::{Call, Expanded, js, node, num, obj, text};
use typecore_registry::node::{Child, Node, Prop};

/// Runs of `children` with `run` under each run's own props: text becomes a run, a run
/// keeps what it states, a break or a field stays.
fn styled(children: &[Child], run: &BTreeMap<String, Prop>) -> Result<Vec<Child>, String> {
    children
        .iter()
        .map(|c| match c {
            Child::Text(t) => Ok(Child::from(node(
                "R",
                run.clone(),
                vec![Child::Text(t.clone())],
            ))),
            Child::Node(n) if n.component == "R" => {
                let mut props = run.clone();
                props.extend(n.props.clone());
                Ok(Child::from(Node {
                    props,
                    ..Node::clone(n)
                }))
            }
            // A footnote and a slide reference expand to runs of their own.
            Child::Node(n)
                if matches!(
                    n.component.as_str(),
                    "Br" | "Field" | "Footnote" | "SlideRef"
                ) =>
            {
                Ok(c.clone())
            }
            Child::Node(n) => Err(format!("takes text and runs, not a {}", n.component)),
        })
        .collect()
}

fn run_props(entries: &[(&str, Option<Prop>)]) -> BTreeMap<String, Prop> {
    entries
        .iter()
        .filter_map(|(k, v)| v.clone().map(|v| ((*k).to_string(), v)))
        .collect()
}

/// A shape of `props` whose text body has the body props `body` and holds `paragraphs`.
fn shape_with_body(mut props: BTreeMap<String, Prop>, body: Prop, paragraphs: Vec<Child>) -> Node {
    props.insert("txBody".to_string(), obj([("bodyPr", body)]));
    node("Shape", props, paragraphs)
}

/// A text box holding one paragraph of `runs`, its paragraph props `paragraph`.
fn text_box(runs: Vec<Child>, paragraph: BTreeMap<String, Prop>) -> Node {
    node(
        "TextBox",
        BTreeMap::new(),
        vec![Child::from(node("P", paragraph, runs))],
    )
}

/// A text box of one run of `value` in `run`.
fn line_of(value: &str, run: BTreeMap<String, Prop>, paragraph: BTreeMap<String, Prop>) -> Node {
    text_box(
        vec![Child::from(node(
            "R",
            run,
            vec![Child::Text(value.to_string())],
        ))],
        paragraph,
    )
}

/// A `Box` stacking `children` top to bottom, `gap` apart.
fn column(gap: &str, children: Vec<Node>) -> Node {
    node(
        "Box",
        BTreeMap::from([
            ("flexDirection".to_string(), text("column")),
            ("gap".to_string(), text(gap)),
        ]),
        children.into_iter().map(Child::from).collect(),
    )
}

fn required_text(call: &mut Call<'_>, name: &str) -> Result<String, String> {
    match call.take(name) {
        Some(p @ (Prop::String(_) | Prop::Number(_))) => Ok(js::string(&p)),
        _ => Err(format!("takes {name}, text")),
    }
}

fn no_children(call: &Call<'_>) -> Result<(), String> {
    if call.children.iter().any(|c| match c {
        Child::Text(t) => !t.trim().is_empty(),
        Child::Node(_) => true,
    }) {
        return Err("takes no children".into());
    }
    Ok(())
}

/// A figure tile: its label, the figure large, and the change under it, stacked.
pub(super) fn kpi_tile(mut call: Call<'_>) -> Expanded {
    no_children(&call)?;
    let label = required_text(&mut call, "label")?;
    let value = required_text(&mut call, "value")?;
    let delta = call.take("delta").map(|d| js::string(&d));
    let size = call.take("valueSize").unwrap_or_else(|| text("40pt"));
    let up = call.take("upColor").unwrap_or_else(|| text("#2E7D32"));
    let down = call.take("downColor").unwrap_or_else(|| text("#C62828"));
    let trend = match call.take("trend") {
        Some(t) => js::string(&t),
        None => match delta.as_deref().and_then(|d| d.chars().next()) {
            Some('+') => "up".into(),
            Some('-' | '\u{2212}') => "down".into(),
            _ => "flat".into(),
        },
    };
    if !["up", "down", "flat"].contains(&trend.as_str()) {
        return Err(format!("trend is up, down or flat, not {trend}"));
    }
    let mut lines = vec![
        line_of(
            &label,
            run_props(&[("size", Some(text("14pt")))]),
            BTreeMap::new(),
        ),
        line_of(
            &value,
            run_props(&[("size", Some(size)), ("bold", Some(Prop::Bool(true)))]),
            BTreeMap::new(),
        ),
    ];
    if let Some(d) = delta {
        // The color a change is shown in.
        let color = match trend.as_str() {
            "up" => Some(up),
            "down" => Some(down),
            _ => None,
        };
        lines.push(line_of(
            &d,
            run_props(&[("size", Some(text("14pt"))), ("color", color)]),
            BTreeMap::new(),
        ));
    }
    Ok(column("0.05in", lines))
}

/// A figure tile without its change: the figure large, its label under it.
pub(super) fn kpi_headline(mut call: Call<'_>) -> Expanded {
    no_children(&call)?;
    let label = required_text(&mut call, "label")?;
    let value = required_text(&mut call, "value")?;
    let size = call.take("valueSize").unwrap_or_else(|| text("40pt"));
    Ok(column(
        "0.05in",
        vec![
            line_of(
                &value,
                run_props(&[("size", Some(size)), ("bold", Some(Prop::Bool(true)))]),
                BTreeMap::new(),
            ),
            line_of(
                &label,
                run_props(&[("size", Some(text("14pt")))]),
                BTreeMap::new(),
            ),
        ],
    ))
}

/// A filled band holding the slide's takeaway, its text centred in it.
pub(super) fn takeaway_band(mut call: Call<'_>) -> Expanded {
    let fill = call
        .take("fill")
        .unwrap_or_else(|| obj([("scheme", text("accent1"))]));
    let color = call
        .take("color")
        .unwrap_or_else(|| obj([("scheme", text("bg1"))]));
    let size = call.take("size").unwrap_or_else(|| text("20pt"));
    let runs = styled(
        call.children,
        &run_props(&[("color", Some(color)), ("size", Some(size))]),
    )?;
    if runs.is_empty() {
        return Err("holds its takeaway as text".into());
    }
    let mut props = BTreeMap::from([
        ("geometry".to_string(), text("rect")),
        ("fill".to_string(), fill),
        ("line".to_string(), text("none")),
    ]);
    props.extend(call.props);
    let paragraph = node(
        "P",
        BTreeMap::from([("align".to_string(), text("ctr"))]),
        runs,
    );
    Ok(shape_with_body(
        props,
        obj([("anchor", text("ctr"))]),
        vec![Child::from(paragraph)],
    ))
}

/// A quote and its source under it, right-aligned, stacked.
pub(super) fn quote_block(mut call: Call<'_>) -> Expanded {
    let source = required_text(&mut call, "source")?;
    let size = call.take("size").unwrap_or_else(|| text("24pt"));
    let runs = styled(
        call.children,
        &run_props(&[("italic", Some(Prop::Bool(true))), ("size", Some(size))]),
    )?;
    if runs.is_empty() {
        return Err("holds its quote as text".into());
    }
    Ok(column(
        "0.1in",
        vec![
            text_box(runs, BTreeMap::new()),
            line_of(
                &source,
                run_props(&[("size", Some(text("14pt")))]),
                BTreeMap::from([("align".to_string(), text("r"))]),
            ),
        ],
    ))
}

/// A number in a filled circle.
pub(super) fn numbered_badge(mut call: Call<'_>) -> Expanded {
    no_children(&call)?;
    let number = required_text(&mut call, "number")?;
    let size = call.take("size").unwrap_or_else(|| text("0.5in"));
    let fill = call
        .take("fill")
        .unwrap_or_else(|| obj([("scheme", text("accent1"))]));
    let color = call
        .take("color")
        .unwrap_or_else(|| obj([("scheme", text("bg1"))]));
    let text_size = call.take("textSize").unwrap_or_else(|| text("16pt"));
    let mut props = BTreeMap::from([
        ("geometry".to_string(), text("ellipse")),
        ("fill".to_string(), fill),
        ("line".to_string(), text("none")),
    ]);
    // A badge at a frame takes its size from it; one a layout places is `size` square.
    if call.get("frame").is_none() {
        props.insert("width".to_string(), size.clone());
        props.insert("height".to_string(), size);
    }
    props.extend(call.props);
    let run = node(
        "R",
        run_props(&[
            ("bold", Some(Prop::Bool(true))),
            ("color", Some(color)),
            ("size", Some(text_size)),
        ]),
        vec![Child::Text(number)],
    );
    let paragraph = node(
        "P",
        BTreeMap::from([("align".to_string(), text("ctr"))]),
        vec![Child::from(run)],
    );
    let inset = obj([
        ("anchor", text("ctr")),
        ("lIns", num(0.0)),
        ("tIns", num(0.0)),
        ("rIns", num(0.0)),
        ("bIns", num(0.0)),
    ]);
    Ok(shape_with_body(props, inset, vec![Child::from(paragraph)]))
}

/// How far beyond its side a callout's tail reaches, in thousandths of a percent of the
/// shape's size measured from its centre: the side is at 50000.
const TAIL_REACH: f64 = 75_000.0;

/// The adjust values that put a callout's tail on `side`, `offset` (0 to 1) along it
/// from its start (the left end of a top or bottom side, the top end of a left or right
/// one).
pub(super) fn tail_adjust(side: &str, offset: f64) -> Result<(f64, f64), String> {
    if !(0.0..=1.0).contains(&offset) {
        return Err(format!(
            "tailOffset is a ratio from 0 to 1, not {}",
            js::number(offset)
        ));
    }
    let along = js::round((offset - 0.5) * 100_000.0);
    Ok(match side {
        "top" => (along, -TAIL_REACH),
        "bottom" => (along, TAIL_REACH),
        "left" => (-TAIL_REACH, along),
        "right" => (TAIL_REACH, along),
        other => {
            return Err(format!(
                "tailSide is top, right, bottom or left, not {other}"
            ));
        }
    })
}

/// A speech-bubble shape holding text, its tail on `tailSide` at `tailOffset` along it.
pub(super) fn callout(mut call: Call<'_>) -> Expanded {
    let side = call
        .take("tailSide")
        .map_or_else(|| "bottom".to_string(), |s| js::string(&s));
    let offset = match call.take("tailOffset") {
        None => 0.5,
        Some(Prop::Number(n)) => n,
        Some(_) => return Err("tailOffset is a ratio from 0 to 1".into()),
    };
    let rounded = call.take("rounded").is_some_and(|r| js::truthy(&r));
    let (adj1, adj2) = tail_adjust(&side, offset)?;
    let preset = if rounded {
        "wedgeRoundRectCallout"
    } else {
        "wedgeRectCallout"
    };
    let fill = call
        .take("fill")
        .unwrap_or_else(|| obj([("scheme", text("bg1"))]));
    let line = call
        .take("line")
        .unwrap_or_else(|| obj([("color", obj([("scheme", text("accent1"))]))]));
    let mut props = BTreeMap::from([
        (
            "geometry".to_string(),
            obj([
                ("preset", text(preset)),
                ("adjust", obj([("adj1", num(adj1)), ("adj2", num(adj2))])),
            ]),
        ),
        ("fill".to_string(), fill),
        ("line".to_string(), line),
    ]);
    props.extend(call.props);
    let paragraphs = super::text::paragraphs(call.children)?;
    Ok(shape_with_body(
        props,
        obj([("anchor", text("ctr"))]),
        paragraphs,
    ))
}

/// A color chip with the color's name and value under it.
pub(super) fn swatch(mut call: Call<'_>) -> Expanded {
    no_children(&call)?;
    let Some(color) = call.take("color") else {
        return Err("takes color".into());
    };
    let label = required_text(&mut call, "label")?;
    let value = match call.take("value") {
        Some(v) => Some(js::string(&v)),
        None => match &color {
            Prop::String(hex) if hex.starts_with('#') => Some(hex.to_uppercase()),
            _ => None,
        },
    };
    let chip = call.take("chipHeight").unwrap_or_else(|| text("0.75in"));
    let mut lines = vec![
        node(
            "Shape",
            BTreeMap::from([
                ("geometry".to_string(), text("rect")),
                ("fill".to_string(), color),
                ("line".to_string(), text("none")),
                ("height".to_string(), chip),
            ]),
            Vec::new(),
        ),
        line_of(
            &label,
            run_props(&[
                ("size", Some(text("12pt"))),
                ("bold", Some(Prop::Bool(true))),
            ]),
            BTreeMap::new(),
        ),
    ];
    if let Some(v) = value {
        lines.push(line_of(
            &v,
            run_props(&[("size", Some(text("10pt")))]),
            BTreeMap::new(),
        ));
    }
    Ok(column("0.05in", lines))
}

/// A source line: small, muted text.
pub(super) fn source_note(mut call: Call<'_>) -> Expanded {
    let size = call.take("size").unwrap_or_else(|| text("10pt"));
    let color = call.take("color").unwrap_or_else(|| {
        obj([
            ("scheme", text("tx1")),
            ("lumMod", text("65%")),
            ("lumOff", text("35%")),
        ])
    });
    let runs = styled(
        call.children,
        &run_props(&[("size", Some(size)), ("color", Some(color))]),
    )?;
    if runs.is_empty() {
        return Err("holds its source as text".into());
    }
    let mut out = text_box(runs, BTreeMap::new());
    out.props = call.props;
    Ok(out)
}
