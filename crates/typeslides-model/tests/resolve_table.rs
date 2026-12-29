//! Table style parts against the cells PowerPoint filled
//! (`testing/powerpoint-probes/table-style-parts`).

use crate::common;

use common::Fixture;
use typecore_model::resolve::Fill;
use typecore_model::resolve::Source;
use typecore_model::schema::a;
use typeslides_model::read_part;
use typeslides_model::resolve::{CellFill, CellPosition, Scope, table_style};

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PARTS: &[(&str, &str)] = &[
    ("wholeTbl", "101010"),
    ("band1H", "202020"),
    ("band2H", "303030"),
    ("band1V", "404040"),
    ("band2V", "505050"),
    ("lastCol", "606060"),
    ("firstCol", "707070"),
    ("lastRow", "808080"),
    ("seCell", "909090"),
    ("swCell", "A0A0A0"),
    ("firstRow", "B0B0B0"),
    ("neCell", "C0C0C0"),
    ("nwCell", "D0D0D0"),
];

fn style(parts: &[&str]) -> a::TableStyle {
    let body: String = PARTS
        .iter()
        .filter(|(name, _)| parts.contains(name))
        .map(|(name, colour)| {
            format!(r#"<a:{name}><a:tcStyle><a:fill><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill></a:fill></a:tcStyle></a:{name}>"#)
        })
        .collect();
    let xml = format!(
        r#"<a:tblStyleLst xmlns:a="{A}" def="{{X}}"><a:tblStyle styleId="{{X}}" styleName="Probe">{body}</a:tblStyle></a:tblStyleLst>"#
    );
    read_part::<a::TableStyleList>(xml.as_bytes())
        .unwrap()
        .tbl_style
        .remove(0)
}

/// Every cell's winning colour, rows top to bottom, as the probe prints them.
fn filled(parts: &[&str]) -> Vec<String> {
    let deck = Fixture::default().deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let style = style(parts);
    let flags = a::TableProperties {
        first_row: Some(true),
        last_row: Some(true),
        first_col: Some(true),
        last_col: Some(true),
        band_row: Some(true),
        band_col: Some(true),
        ..a::TableProperties::default()
    };
    let cell = a::TableCell::default();
    (0..4)
        .map(|row| {
            (0..4)
                .map(|column| {
                    let at = CellPosition {
                        row,
                        column,
                        row_count: 4,
                        column_count: 4,
                    };
                    let applied = scope.table_cell(&cell, Some(&style), &flags, at);
                    match applied.fill.map(|f| f.value) {
                        Some(CellFill::Fill(Fill::Solid(s))) => match s.choice.as_ref() {
                            Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(c)) => {
                                c.val.clone().unwrap_or_default()
                            }
                            _ => "?".into(),
                        },
                        _ => "none".into(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

fn all() -> Vec<&'static str> {
    PARTS.iter().map(|(n, _)| *n).collect()
}

#[test]
fn every_part_resolves_as_powerpoint_filled_the_cells() {
    assert_eq!(
        filled(&all()),
        [
            "D0D0D0 B0B0B0 B0B0B0 C0C0C0",
            "707070 404040 505050 606060",
            "707070 404040 505050 606060",
            "A0A0A0 808080 808080 909090",
        ]
    );
}

#[test]
fn without_corners_the_rows_win_over_the_columns() {
    let parts: Vec<_> = all().into_iter().filter(|p| !p.ends_with("Cell")).collect();
    assert_eq!(
        filled(&parts),
        [
            "B0B0B0 B0B0B0 B0B0B0 B0B0B0",
            "707070 404040 505050 606060",
            "707070 404040 505050 606060",
            "808080 808080 808080 808080",
        ]
    );
}

#[test]
fn column_bands_win_over_row_bands_and_count_every_column_without_edge_parts() {
    assert_eq!(
        filled(&["wholeTbl", "band1H", "band2H", "band1V", "band2V"]),
        ["404040 505050 404040 505050"; 4]
    );
    assert_eq!(
        filled(&["wholeTbl", "band1H", "band2H"]),
        [
            "202020 202020 202020 202020",
            "303030 303030 303030 303030",
            "202020 202020 202020 202020",
            "303030 303030 303030 303030",
        ]
    );
}

#[test]
fn an_edge_part_takes_its_row_or_column_out_of_the_bands() {
    assert_eq!(
        filled(&["wholeTbl", "band1H", "band2H", "firstRow", "lastRow"]),
        [
            "B0B0B0 B0B0B0 B0B0B0 B0B0B0",
            "202020 202020 202020 202020",
            "303030 303030 303030 303030",
            "808080 808080 808080 808080",
        ]
    );
    assert_eq!(
        filled(&["wholeTbl", "band1V", "band2V", "firstCol"]),
        ["707070 404040 505050 404040"; 4]
    );
}

#[test]
fn a_style_is_the_decks_own_or_the_builtin_one() {
    let medium2 = table_style(None, Some("{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}")).unwrap();
    assert_eq!(medium2.style_name.as_deref(), Some("Medium Style 2"));
    let list = a::TableStyleList {
        tbl_style: vec![style(&["wholeTbl"])],
        ..a::TableStyleList::default()
    };
    let own = table_style(Some(&list), Some("{x}")).unwrap();
    assert_eq!(own.style_name.as_deref(), Some("Probe"));
    assert!(table_style(None, Some("{00000000-0000-0000-0000-000000000000}")).is_none());
}

const FMT: &str = r#"<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:srgbClr val="ABCDEF"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="25400"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>"#;

fn part_style(xml: &str) -> a::TableStyle {
    let xml = format!(
        r#"<a:tblStyleLst xmlns:a="{A}" def="{{X}}"><a:tblStyle styleId="{{X}}" styleName="Probe">{xml}</a:tblStyle></a:tblStyleLst>"#
    );
    read_part::<a::TableStyleList>(xml.as_bytes())
        .unwrap()
        .tbl_style
        .remove(0)
}

const AT: CellPosition = CellPosition {
    row: 0,
    column: 0,
    row_count: 1,
    column_count: 1,
};

/// A style edge naming a theme line is that line with the reference's colour
/// for its `phClr`; a reference past the theme's list is no line.
#[test]
fn an_edge_by_reference_is_the_theme_line_with_its_colour() {
    let deck = Fixture {
        fmt_scheme: Some(FMT.into()),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let style = part_style(
        r#"<a:wholeTbl><a:tcStyle><a:tcBdr><a:top><a:lnRef idx="1"><a:srgbClr val="C00000"/></a:lnRef></a:top><a:bottom><a:lnRef idx="9"><a:srgbClr val="C00000"/></a:lnRef></a:bottom></a:tcBdr></a:tcStyle></a:wholeTbl>"#,
    );
    let cell = a::TableCell::default();
    let flags = a::TableProperties::default();
    let applied = scope.table_cell(&cell, Some(&style), &flags, AT);
    let top = scope
        .cell_edge(applied.top.unwrap().value)
        .expect("the theme's line");
    assert_eq!(top.width.map(|w| w.value), Some(25_400));
    let fill = top.fill.expect("a fill").value;
    assert!(matches!(fill.value, Fill::Solid(_)));
    assert!(
        fill.placeholder_color.is_some(),
        "the reference's colour stands for phClr"
    );
    assert!(scope.cell_edge(applied.bottom.unwrap().value).is_none());
}

/// A part's `a:fillRef` is the theme fill it names; `a:tblBg` is its own
/// fill or a theme fill; a cell's own `a:cell3D` wins over the style's.
#[test]
fn fill_references_the_background_and_the_cell_3d_resolve() {
    let deck = Fixture {
        fmt_scheme: Some(FMT.into()),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let style = part_style(
        r#"<a:tblBg><a:fillRef idx="2"/></a:tblBg><a:wholeTbl><a:tcStyle><a:fillRef idx="2"/><a:cell3D><a:bevel prst="circle"/></a:cell3D></a:tcStyle></a:wholeTbl>"#,
    );
    let flags = a::TableProperties::default();
    let plain = a::TableCell::default();
    let applied = scope.table_cell(&plain, Some(&style), &flags, AT);
    let fill = scope
        .cell_fill(applied.fill.unwrap())
        .expect("the theme fill");
    let srgb = |f: Fill<'_>| match f {
        Fill::Solid(s) => match s.choice.as_ref() {
            Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(c)) => c.val.clone(),
            _ => None,
        },
        _ => None,
    };
    assert_eq!(srgb(fill.value.value).as_deref(), Some("ABCDEF"));
    let bg = scope.table_background(&style).expect("a background");
    assert_eq!(srgb(bg.value.value).as_deref(), Some("ABCDEF"));
    assert_eq!(applied.cell_3d.unwrap().source, Source::TableStyle);
    let own: a::TableCell = read_part(
        format!(r#"<a:tc xmlns:a="{A}"><a:tcPr><a:cell3D><a:bevel prst="angle"/></a:cell3D></a:tcPr></a:tc>"#)
            .as_bytes(),
    )
    .unwrap();
    let applied = scope.table_cell(&own, Some(&style), &flags, AT);
    let cell_3d = applied.cell_3d.unwrap();
    assert_eq!(cell_3d.source, Source::Own);
    assert_eq!(
        cell_3d.value.bevel.as_deref().and_then(|b| b.prst.clone()),
        Some(a::BevelPresetType::Angle)
    );
}
