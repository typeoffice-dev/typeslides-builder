use std::collections::BTreeSet;

use typecore_model::facets::scan;
use typecore_model::schema::{cx, drawing};
use typecore_ooxml::{Bound, FieldKind, TypeBinding};

use super::*;
use crate::schema;

/// Each family's table with that family's struct bindings.
fn families() -> [(&'static FacetTable, Vec<TypeBinding>); 2] {
    [
        (DRAWING_TABLE, drawing::bindings()),
        (&presentation::TABLE, schema::presentation::bindings()),
    ]
}

fn sorted(rows: &[Facets]) -> bool {
    rows.windows(2)
        .all(|w| (w[0].ct, w[0].attr) < (w[1].ct, w[1].attr))
}

/// `(type, attribute)` of every attribute `bindings` bind.
fn bound_attributes(bindings: &[TypeBinding]) -> BTreeSet<(&'static str, &'static str)> {
    bindings
        .iter()
        .flat_map(|t| {
            t.fields
                .iter()
                .filter(|f| f.kind == FieldKind::Attribute)
                .map(move |f| (t.ct, f.xml))
        })
        .collect()
}

#[test]
fn every_pattern_compiles() {
    let mut count = 0;
    for p in PRESENTATION_FACETS.patterns() {
        count += 1;
        assert!(p.regex().is_some(), "pattern {} does not compile", p.text());
    }
    assert!(count > 0);
}

#[test]
fn rows_are_sorted_and_name_bound_attributes_of_their_family() {
    for (table, bindings) in families() {
        assert!(
            sorted(table.attributes),
            "rows are not sorted by type and attribute"
        );
        let bound = bound_attributes(&bindings);
        for row in table.attributes {
            assert!(
                bound.contains(&(row.ct, row.attr)),
                "{}@{} has facets and no binding in its family",
                row.ct,
                row.attr
            );
        }
    }
}

#[test]
fn child_rows_are_sorted_and_name_bound_simple_elements_of_their_family() {
    for (table, bindings) in families() {
        assert!(
            sorted(table.children),
            "child rows are not sorted by type and element"
        );
        let mut bound: BTreeSet<(&str, &str)> = BTreeSet::new();
        for t in &bindings {
            for f in t.fields {
                match (f.kind, f.choice) {
                    (FieldKind::Child, _) if f.element.is_none() => {
                        bound.insert((t.ct, f.xml));
                    }
                    (FieldKind::Choice, Some(choice)) => {
                        for v in choice().variants.iter().filter(|v| v.is_value()) {
                            bound.insert((t.ct, v.xml));
                        }
                    }
                    _ => {}
                }
            }
        }
        for row in table.children {
            assert!(
                bound.contains(&(row.ct, row.attr)),
                "{}/{} has facets and no simple element binding in its family",
                row.ct,
                row.attr
            );
        }
    }
}

#[test]
fn a_simple_child_element_outside_its_range_is_refused() {
    // A chart drawing's marker coordinates run from 0 to 1.
    assert_eq!(
        PRESENTATION_FACETS.check_child("cdr:CT_Marker", "cdr:x", "0.25"),
        Ok(())
    );
    let e = PRESENTATION_FACETS
        .check_child("cdr:CT_Marker", "cdr:x", "1.5")
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "cdr:CT_Marker/cdr:x=\"1.5\" is outside its simple type, which takes a number >= 0 <= 1"
    );
    assert!(
        PRESENTATION_FACETS
            .check_child(
                "a:CT_TableProperties",
                "a:tableStyleId",
                "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"
            )
            .is_ok()
    );
    assert!(
        PRESENTATION_FACETS
            .check_child("a:CT_TableProperties", "a:tableStyleId", "medium-style-2")
            .is_err()
    );
}

#[test]
fn an_integer_outside_its_range_is_refused() {
    let ct = "a:CT_TextCharacterProperties";
    assert_eq!(PRESENTATION_FACETS.check(ct, "sz", "2400"), Ok(()));
    assert_eq!(PRESENTATION_FACETS.check(ct, "sz", "100"), Ok(()));
    let e = PRESENTATION_FACETS.check(ct, "sz", "50").unwrap_err();
    assert_eq!(
        e.to_string(),
        "a:CT_TextCharacterProperties@sz=\"50\" is outside its simple type, which takes an \
         integer from 100 to 400000"
    );
    assert!(PRESENTATION_FACETS.check(ct, "sz", "400001").is_err());
    assert!(PRESENTATION_FACETS.check(ct, "sz", "big").is_err());
}

#[test]
fn hexadecimal_binary_counts_bytes() {
    assert_eq!(
        PRESENTATION_FACETS.check("a:CT_SRgbColor", "val", "FF8000"),
        Ok(())
    );
    assert_eq!(
        PRESENTATION_FACETS.check("a:CT_SRgbColor", "val", "ff8000"),
        Ok(())
    );
    assert!(
        PRESENTATION_FACETS
            .check("a:CT_SRgbColor", "val", "F80")
            .is_err()
    );
    assert!(
        PRESENTATION_FACETS
            .check("a:CT_SRgbColor", "val", "FF8000AA")
            .is_err()
    );
    assert!(
        PRESENTATION_FACETS
            .check("a:CT_SRgbColor", "val", "GG8000")
            .is_err()
    );
}

#[test]
fn a_union_takes_any_of_its_members() {
    // A SmartArt model ID is an integer or a braced GUID.
    assert_eq!(
        PRESENTATION_FACETS.check("dgm:CT_Pt", "modelId", "7"),
        Ok(())
    );
    assert_eq!(
        PRESENTATION_FACETS.check(
            "dgm:CT_Pt",
            "modelId",
            "{9E1B2C3D-0000-4A5B-8C7D-112233445566}"
        ),
        Ok(())
    );
    assert!(
        PRESENTATION_FACETS
            .check("dgm:CT_Pt", "modelId", "{9e1b2c3d}")
            .is_err()
    );
    assert!(
        PRESENTATION_FACETS
            .check("dgm:CT_Pt", "modelId", "node1")
            .is_err()
    );
    // A time animate value's time is a fixed percentage or `indefinite`.
    assert_eq!(
        PRESENTATION_FACETS.check("p:CT_TLTimeAnimateValue", "tm", "indefinite"),
        Ok(())
    );
    assert_eq!(
        PRESENTATION_FACETS.check("p:CT_TLTimeAnimateValue", "tm", "50000"),
        Ok(())
    );
    assert!(
        PRESENTATION_FACETS
            .check("p:CT_TLTimeAnimateValue", "tm", "100001")
            .is_err()
    );
}

#[test]
fn an_attribute_without_facets_takes_anything() {
    assert_eq!(
        PRESENTATION_FACETS.check("a:CT_TextCharacterProperties", "lang", "xx"),
        Ok(())
    );
    assert_eq!(
        PRESENTATION_FACETS.check("x:CT_Unknown", "val", "anything"),
        Ok(())
    );
}

#[test]
fn list_rows_are_sorted_and_name_bound_attributes_of_their_family() {
    for (table, bindings) in families() {
        assert!(
            sorted(table.lists),
            "list rows are not sorted by type and attribute"
        );
        let bound = bound_attributes(&bindings);
        for row in table.lists {
            assert!(
                bound.contains(&(row.ct, row.attr)),
                "{}@{} has a list row and no binding in its family",
                row.ct,
                row.attr
            );
            assert!(
                PRESENTATION_FACETS.facets(row.ct, row.attr).is_none(),
                "{}@{} has both a value row and a list row",
                row.ct,
                row.attr
            );
        }
    }
}

#[test]
fn every_item_of_a_list_is_checked() {
    // A legacy section's slide list holds slide ids from 256 below 2^31.
    let ct = "p14:CT_SectionOld";
    assert_eq!(
        PRESENTATION_FACETS.check(ct, "slideIdLst", "256 257\t300"),
        Ok(())
    );
    assert_eq!(PRESENTATION_FACETS.check(ct, "slideIdLst", ""), Ok(()));
    let e = PRESENTATION_FACETS
        .check(ct, "slideIdLst", "256 255")
        .unwrap_err();
    assert_eq!(e.item.as_deref(), Some("255"));
    assert_eq!(
        e.to_string(),
        "p14:CT_SectionOld@slideIdLst=\"256 255\" holds \"255\", is outside its simple type, \
         which takes a list of an integer from 256 to 2147483647"
    );
    // A SmartArt iteration's start, step and count are lists of integers.
    assert_eq!(
        PRESENTATION_FACETS.check("dgm:CT_ForEach", "st", "1 -2"),
        Ok(())
    );
    assert!(
        PRESENTATION_FACETS
            .check("dgm:CT_ForEach", "st", "1 x")
            .is_err()
    );
    assert!(
        PRESENTATION_FACETS
            .check("dgm:CT_ForEach", "cnt", "-1")
            .is_err()
    );
    // Tokens count: the field holds the list as a string.
    assert_eq!(
        PRESENTATION_FACETS.check("dgm:CT_ForEach", "hideLastTrans", "true 0"),
        Ok(())
    );
    assert!(
        PRESENTATION_FACETS
            .check("dgm:CT_ForEach", "hideLastTrans", "true maybe")
            .is_err()
    );
    assert!(
        PRESENTATION_FACETS
            .check("dgm:CT_When", "ptType", "node pres")
            .is_ok()
    );
    assert!(
        PRESENTATION_FACETS
            .check("dgm:CT_When", "ptType", "node shape")
            .is_err()
    );
}

#[test]
fn simple_elements_of_types_only_the_sdk_names_are_checked() {
    // `cx:ST_AxisId` and `ask:ST_LineSketchSeed` restrict `xsd:unsignedInt`.
    assert_eq!(
        PRESENTATION_FACETS.check_child("cx:CT_Series", "cx:axisId", "0"),
        Ok(())
    );
    assert!(
        PRESENTATION_FACETS
            .check_child("cx:CT_Series", "cx:axisId", "-1")
            .is_err()
    );
    assert!(
        PRESENTATION_FACETS
            .check_child("cx:CT_Series", "cx:axisId", "4294967296")
            .is_err()
    );
    let seed = "ask:CT_LineSketchStyleProperties";
    assert_eq!(
        PRESENTATION_FACETS.check_child(seed, "ask:seed", "2734184211"),
        Ok(())
    );
    assert!(
        PRESENTATION_FACETS
            .check_child(seed, "ask:seed", "-5")
            .is_err()
    );
    // An extension's choice of every global element takes the element's own facets.
    assert!(
        PRESENTATION_FACETS
            .check_child("a:CT_OfficeArtExtension", "ask:seed", "seed")
            .is_err()
    );
    // `c15:txfldGUID` is an `xsd:string` in [MS-ODRAWXML] and the SDK: no row.
    assert!(
        PRESENTATION_FACETS
            .child_facets("c15:CT_DataLabelFieldTableEntry", "c15:txfldGUID")
            .is_none()
    );
}

#[test]
fn a_scan_finds_every_value_outside_its_type_in_a_part() {
    let xml = r#"<cx:chartSpace><cx:chartData><cx:data id="0"/></cx:chartData><cx:chart><cx:plotArea><cx:plotAreaRegion><cx:series layoutId="clusteredColumn"><cx:axisId val="-3"/><cx:axisId>1</cx:axisId><cx:axisId>-4</cx:axisId><cx:layoutPr><cx:binning><cx:binCount val="x"/></cx:binning></cx:layoutPr></cx:series></cx:plotAreaRegion></cx:plotArea></cx:chart><cx:txPr><a:bodyPr/><a:p><a:r><a:rPr sz="50"/><a:t>t</a:t></a:r></a:p></cx:txPr><cx:unknown><a:rPr sz="1"/></cx:unknown></cx:chartSpace>"#;
    let found = scan(
        xml,
        <cx::ChartSpace as Bound>::binding(),
        Some(&schema::PRESENTATION_EXTENSIONS),
        &PRESENTATION_FACETS,
        usize::MAX,
    );
    let got: Vec<(&str, &str, &str)> = found
        .iter()
        .map(|s| {
            (
                s.path.as_str(),
                s.violation.facets.attr,
                s.violation.value.as_str(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "cx:chartSpace/cx:chart/cx:plotArea/cx:plotAreaRegion/cx:series/cx:axisId",
                "cx:axisId",
                "-3"
            ),
            (
                "cx:chartSpace/cx:chart/cx:plotArea/cx:plotAreaRegion/cx:series/cx:axisId",
                "cx:axisId",
                "-4"
            ),
            (
                "cx:chartSpace/cx:chart/cx:plotArea/cx:plotAreaRegion/cx:series/cx:layoutPr/cx:binning/cx:binCount",
                "cx:binCount",
                "x"
            ),
            ("cx:chartSpace/cx:txPr/a:p/a:r/a:rPr", "sz", "50"),
        ]
    );
}
