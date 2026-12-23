use std::collections::BTreeSet;

use super::primitives::{AUTHORING, OVERRIDES, area_of};
use super::*;
use crate::PRESENTATION_COMPONENTS;
use crate::RESERVED_NAMES;

fn known(r: &Registry) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = r.component_names().into_iter().collect();
    out.extend(r.records().map(|rec| rec.name.to_string()));
    out
}

fn types_in(t: &TsType, out: &mut Vec<&'static str>) {
    match t {
        TsType::Props(ct)
        | TsType::PropsOmit(ct, _)
        | TsType::PropOf(ct, _)
        | TsType::Residue(ct) => out.push(ct),
        TsType::Array(inner) => types_in(inner, out),
        TsType::Union(members) => members.iter().for_each(|m| types_in(m, out)),
        TsType::Object(fields) => fields.iter().for_each(|f| types_in(&f.ty, out)),
        TsType::Name(_) | TsType::Literals(_) => {}
    }
}

#[test]
fn every_record_names_what_exists() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let known = known(&r);
    let mut names = BTreeSet::new();
    for rec in r.records() {
        assert!(names.insert(rec.name), "{} has two records", rec.name);
        for other in rec.related {
            assert!(known.contains(*other), "{} relates to {other}", rec.name);
        }
        if let Some(g) = rec.guidance {
            for (_, other) in g.instead {
                assert!(known.contains(*other), "{} points to {other}", rec.name);
            }
        }
        if let Some(target) = rec.expands_to {
            assert!(known.contains(target), "{} expands to {target}", rec.name);
        }
        let mut cts = Vec::new();
        match rec.children {
            ChildRule::Schema(ct) => cts.push(ct),
            ChildRule::Slots(slots) => {
                for slot in slots {
                    for a in slot.accept {
                        match a {
                            Accept::Component(c) => {
                                assert!(known.contains(*c), "{} takes {c}", rec.name)
                            }
                            Accept::Fields(ct) => cts.push(ct),
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
        match rec.props {
            PropSource::Schema(ct) => cts.push(ct),
            PropSource::DeclaredOver { over, declared, .. } => {
                cts.push(over);
                declared.iter().for_each(|p| types_in(&p.ts, &mut cts));
            }
            PropSource::Declared(declared) => {
                declared.iter().for_each(|p| types_in(&p.ts, &mut cts))
            }
        }
        for ct in cts {
            assert!(r.type_of(ct).is_some(), "{} names {ct}", rec.name);
        }
    }
    for o in OVERRIDES {
        assert!(r.type_of(o.ct).is_some(), "an override names {}", o.ct);
        for other in o.related {
            assert!(known.contains(*other), "{} relates to {other}", o.ct);
        }
    }
}

#[test]
fn every_authoring_component_has_guidance_and_related_components() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    for m in r.metas().iter().filter(|m| m.tier == Tier::Authoring) {
        assert!(m.guidance.is_some(), "{} has no guidance", m.name);
        assert!(
            !m.related.is_empty(),
            "{} names no related component",
            m.name
        );
    }
    for ct in AUTHORING {
        assert!(
            OVERRIDES
                .iter()
                .any(|o| o.ct == *ct && o.guidance.is_some()),
            "{ct} is in the main entry without a written record"
        );
    }
}

#[test]
fn every_component_has_a_record() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    for name in r.component_names() {
        let m = r
            .meta(&name)
            .unwrap_or_else(|| panic!("{name} has no record"));
        assert_eq!(m.name, name);
        assert!(!m.summary.is_empty(), "{name} has no summary");
    }
    assert_eq!(
        r.meta("Shape").map(|m| (m.tier, m.area)),
        Some((Tier::Authoring, Some(Area::Shape)))
    );
    assert_eq!(
        r.meta("NumericValue").map(|m| (m.tier, m.area)),
        Some((Tier::Primitive, Some(Area::Chart)))
    );
    assert_eq!(r.meta("Preserved").map(|m| m.tier), Some(Tier::Preserved));
    assert_eq!(
        r.meta("BulletList").and_then(|m| m.expands_to),
        Some("Shape")
    );
    assert_eq!(
        r.meta("SolidColorFillProperties")
            .map(|m| m.summary.into_owned()),
        Some("Writes `a:solidFill`, `cx:maxColor`, `cx:midColor` and 1 more element.".to_string())
    );
}

#[test]
fn every_reserved_name_has_a_record() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    for name in RESERVED_NAMES {
        assert!(
            r.meta(name).is_some(),
            "{name} is reserved without a record"
        );
    }
}

#[test]
fn every_type_has_an_area_and_every_area_has_a_type() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let mut used = BTreeSet::new();
    for t in r.types() {
        let area = area_of(t.ct).unwrap_or_else(|| panic!("{} has no area", t.ct));
        used.insert(area);
    }
    for area in AREAS {
        assert!(used.contains(area), "{} holds no type", area.as_str());
    }
    assert_eq!(area_of("a:CT_TextParagraph"), Some(Area::Text));
    assert_eq!(area_of("a:CT_TableCell"), Some(Area::Table));
    assert_eq!(area_of("p:CT_TLTimeNodeParallel"), Some(Area::Timing));
    assert_eq!(area_of("p:CT_Shape"), Some(Area::Shape));
    assert_eq!(area_of("a:CT_OfficeStyleSheet"), Some(Area::Theme));
    assert_eq!(area_of("a:CT_BlipFillProperties"), Some(Area::Media));
    assert_eq!(
        area_of("a:CT_SolidColorFillProperties"),
        Some(Area::Drawing)
    );
    assert_eq!(area_of("p:CT_Slide"), Some(Area::Slide));
}

#[test]
fn a_schema_rule_takes_what_the_element_writer_takes() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let run = r.accepted("R").expect("R");
    assert!(run.text, "a run takes text");
    assert!(run.components.contains("TextCharacterProperties"));
    let shape = r.accepted("Shape").expect("Shape");
    assert!(!shape.text, "a shape takes no text of its own");
    for c in [
        "P",
        "Preserved",
        "AlternateContent",
        "TextBody",
        "ShapeProperties",
    ] {
        assert!(shape.components.contains(c), "a shape takes {c}");
    }
    let tree = r.accepted("Group").expect("Group");
    // A group's elements are written as they are: no Box is laid out inside it.
    assert!(!tree.components.contains("Box"), "a group takes no Box");
    for c in [
        "Shape",
        "Chart",
        "SmartArt",
        "Title",
        "TextBox",
        "DataTable",
    ] {
        assert!(tree.components.contains(c), "a group takes {c}");
    }
}

#[test]
fn slots_resolve_to_components_and_library_expansions() {
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    let slide = r.accepted("Slide").expect("Slide");
    for c in [
        "Notes",
        "Comment",
        "SlideTiming",
        "Animate",
        "Title",
        "Shape",
        "Box",
    ] {
        assert!(slide.components.contains(c), "a slide takes {c}");
    }
    assert!(!slide.text);
    let title = r.accepted("Title").expect("Title");
    assert!(title.text && title.components.contains("R"));
    let animate = r.accepted("Animate").expect("Animate");
    assert!(animate.components.contains("FlyIn"));
    assert!(!animate.components.contains("Animate"));
    assert_eq!(r.accepted("BulletList"), Some(Accepted::default()));
}

/// The variants `enum <name>` declares in `source`, in order: the lines of its body that name
/// one. Read from the source, so a variant added to the enum and left out of `ALL` shows.
fn declared(source: &str, name: &str) -> Vec<String> {
    let start = source
        .find(&format!("pub enum {name} {{"))
        .unwrap_or_else(|| panic!("enum {name}"));
    let body = &source[start..];
    let end = body.find("\n}").expect("the enum ends");
    body[..end]
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//") && !l.starts_with('#'))
        .map(|l| l.trim_end_matches(',').to_string())
        .collect()
}

#[test]
fn all_units_are_every_declared_unit_in_order() {
    let all: Vec<String> = Unit::ALL.iter().map(|u| format!("{u:?}")).collect();
    assert_eq!(all, declared(include_str!("mod.rs"), "Unit"));
    let names: BTreeSet<&str> = Unit::ALL.iter().map(|u| u.as_str()).collect();
    assert_eq!(names.len(), Unit::ALL.len());
}

/// The library components that expand to a shape (`p:sp`) and take a `line`, each of which
/// takes `line.sketch` through the shape's path: `tsx_deck`'s sketch tests build every one of
/// them sketched. PowerPoint 16.114 offers the sketch styles on a text box, on every placeholder
/// kind these write and on the speech bubble, and none on a shape whose line is none, which is
/// what the components without a `line` write (`testing/powerpoint-probes/sketched-outlines`,
/// `sk-kinds`). A component gaining a `line` joins this list and those tests.
#[test]
fn the_shape_components_taking_a_line_are_the_sketched_kinds() {
    let taking: BTreeSet<&str> = library_records()
        .iter()
        .filter(|r| matches!(r.expands_to, Some("Shape" | "TextBox")))
        .filter(|r| match r.props {
            PropSource::Declared(props)
            | PropSource::DeclaredOver {
                declared: props, ..
            } => props.iter().any(|p| p.name == "line"),
            PropSource::Schema(_) => false,
        })
        .map(|r| r.name)
        .collect();
    assert_eq!(
        taking,
        BTreeSet::from([
            "BulletList",
            "Callout",
            "CenteredTitle",
            "DateTime",
            "Footer",
            "Placeholder",
            "SlideNumber",
            "Subtitle",
            "TextBox",
            "Title",
        ])
    );
}

#[test]
fn the_presentation_records_are_sound_and_a_shared_name_is_named() {
    assert_eq!(PRESENTATION_RECORDS.check(), Ok(()));
    let same_name = ProductRecords {
        library: &PRESENTATION_RECORDS.structure[..1],
        ..PRESENTATION_RECORDS
    };
    assert_eq!(
        same_name.check(),
        Err(RecordsError::DuplicateComponent("Presentation"))
    );
}

/// The closed list a type takes, in its order, whether the prop writes it out, the declarations
/// name it, or a union holds it beside another type.
#[test]
fn a_type_answers_the_strings_it_takes() {
    let of = |ts: TsType| ts.values();
    assert_eq!(of(TsType::Literals(&["a", "b"])), ["a", "b"]);
    assert_eq!(
        of(TsType::Name("EffectStart")),
        ["onClick", "withPrevious", "afterPrevious"]
    );
    assert_eq!(
        of(TsType::Name("ChartLegend")),
        ["r", "l", "t", "b", "tr"],
        "the false it takes too is no string"
    );
    assert_eq!(
        of(TsType::Union(&[
            TsType::Name("number"),
            TsType::Literals(&["untilNextClick"]),
        ])),
        ["untilNextClick"]
    );
    for open in ["string", "Color", "ListItem", "Sketch"] {
        assert_eq!(of(TsType::Name(open)), Vec::<&str>::new(), "{open}");
    }
}
