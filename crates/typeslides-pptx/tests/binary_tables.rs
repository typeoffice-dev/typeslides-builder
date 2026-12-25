//! The tables of a binary presentation: the grid, the merged cells, the borders, the fills, the
//! margins and the texts PowerPoint 16.114 makes of the same shapes.

use crate::binary::{conversions, part};

/// The value of the attribute `name` of the start tag `tag` begins with.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let start = &tag[..tag.find('>')?];
    let (_, rest) = start.split_once(&format!(" {name}=\""))?;
    Some(rest.split('"').next()?.to_string())
}

/// The elements `tag` of `xml` that hold no element of the same name, each from its start tag to its
/// end.
fn elements<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (start, end) = (format!("<{tag}"), format!("</{tag}>"));
    xml.match_indices(&start)
        .map(|(at, _)| &xml[at + start.len()..])
        .filter(|rest| rest.starts_with([' ', '>', '/']))
        .map(|rest| {
            let open = rest.find('>').unwrap();
            if rest[..open].ends_with('/') {
                &rest[..=open]
            } else {
                rest.split(&end).next().unwrap()
            }
        })
        .collect()
}

/// A border as compared: its width, colour, dash and compound; `none` without a line.
fn border(cell: &str, side: &str) -> String {
    let Some(line) = elements(cell, side).into_iter().next() else {
        return "none".into();
    };
    if line.contains("<a:noFill/>") {
        return "none".into();
    }
    let value = |tag: &str| {
        elements(line, tag)
            .first()
            .and_then(|e| attribute(e, "val"))
            .unwrap_or_default()
    };
    format!(
        "{} {}{} {} {}",
        attribute(line, "w").unwrap_or_default(),
        value("a:srgbClr"),
        value("a:schemeClr"),
        value("a:prstDash"),
        attribute(line, "cmpd").unwrap_or("sng".into()),
    )
}

/// The rows of the tables of the slide `xml` as lines of what each cell states.
fn tables(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    for table in elements(xml, "a:tbl") {
        let widths: Vec<_> = elements(table, "a:gridCol")
            .into_iter()
            .map(|c| attribute(c, "w").unwrap())
            .collect();
        out.push(format!("columns {}", widths.join(" ")));
        for row in elements(table, "a:tr") {
            out.push(format!("row {}", attribute(row, "h").unwrap()));
            for cell in elements(row, "a:tc") {
                let own = |names: &[&str], tag: &str| -> String {
                    names
                        .iter()
                        .filter_map(|n| Some(format!(" {n}={}", attribute(tag, n)?)))
                        .collect()
                };
                let look = &cell[cell.find("<a:tcPr").unwrap() + 7..];
                let after_borders = look.rfind("</a:ln").map_or(look, |at| &look[at..]);
                let fill = ["a:srgbClr", "a:schemeClr"]
                    .iter()
                    .find_map(|tag| attribute(elements(after_borders, tag).first()?, "val"));
                let text: String = elements(&cell[..cell.len() - look.len()], "a:t")
                    .iter()
                    .map(|t| &t[1..])
                    .collect();
                let sides = [
                    "a:lnL",
                    "a:lnR",
                    "a:lnT",
                    "a:lnB",
                    "a:lnTlToBr",
                    "a:lnBlToTr",
                ];
                out.push(format!(
                    " {}|{}|{}|{}|{text}",
                    own(&["rowSpan", "gridSpan", "hMerge", "vMerge"], cell),
                    own(&["marL", "marR", "marT", "marB", "vert", "anchor"], look),
                    fill.unwrap_or_default(),
                    sides.map(|side| border(look, side)).join(", "),
                ));
            }
        }
    }
    out
}

#[test]
fn the_shapes_of_a_table_make_the_table_powerpoint_makes_of_them() {
    let (ours, theirs) = conversions("tables");
    for slide in 1..=3 {
        let name = format!("ppt/slides/slide{slide}.xml");
        let (ours, theirs) = (part(&ours, &name), part(&theirs, &name));
        let expected = tables(&theirs);
        assert!(expected.len() > 4, "{name}: PowerPoint makes a table");
        assert_eq!(tables(&ours), expected, "{name}");
        assert!(
            !ours.contains("<p:grpSp>"),
            "{name}: no group stands beside it"
        );
    }
}
