//! What the effects of a group, and of an element beside its reflection, are cast from, against
//! PowerPoint 16.114 for Mac (`testing/powerpoint-probes/reflections`, `reflected-effects` and
//! `grouped-effects`; `testing/powerpoint-probes/effects-and-words`), in points.

use std::slice;

use typecore_draw::{Group, Item};

use super::reflections::{
    BLACK, EFFECT, EMU_PER_PT, RECT, assert_fades, band, outline, shape, words,
};
use super::text::{Fonts, all, render_in};
use crate::slide::Rendered;

/// An outer shadow of `more`, a grey no child has.
fn shadow(more: &str) -> String {
    format!(r#"<a:outerShdw {more} rotWithShape="0"><a:srgbClr val="808080"/></a:outerShdw>"#)
}

/// A shadow `down` points under what casts it, blurred by `blur` points.
fn below(down: i32, blur: i32) -> String {
    let (dist, dir) = (
        f64::from(down.abs()) * EMU_PER_PT,
        down.signum() * 5_400_000,
    );
    let dir = dir.rem_euclid(21_600_000);
    let blur = f64::from(blur) * EMU_PER_PT;
    shadow(&format!(
        r#"blurRad="{blur:.0}" dist="{dist:.0}" dir="{dir}""#
    ))
}

fn glow(points: u32) -> String {
    let rad = f64::from(points) * EMU_PER_PT;
    format!(r#"<a:glow rad="{rad:.0}"><a:srgbClr val="00C000"/></a:glow>"#)
}

/// The list `effects`, in the order the format states them.
fn list(effects: &[&str]) -> String {
    format!("<a:effectLst>{}</a:effectLst>", effects.concat())
}

/// The reflection every probe states, `away` points under what it reflects.
fn reflection(away: u32) -> String {
    let stated = EFFECT
        .trim_start_matches("<a:effectLst>")
        .trim_end_matches("</a:effectLst>");
    let dist = f64::from(away) * EMU_PER_PT;
    stated.replace("dir=", &format!(r#"dist="{dist:.0}" dir="#))
}

/// A group of `children` whose box is `of`, its children drawn `scale` times as large, stating
/// `effects`.
fn group(of: [f64; 4], scale: f64, effects: &str, children: &str) -> String {
    let [x, y, w, h] = of.map(|v| (v * EMU_PER_PT).round());
    let (across, down) = (w / scale, h / scale);
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="20" name="G"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="{x}" y="{y}"/><a:chExt cx="{across}" cy="{down}"/></a:xfrm>{effects}</p:grpSpPr>{children}</p:grpSp>"#
    )
}

const LOW: [f64; 4] = [60.0, 40.0, 600.0, 80.0];
const SMALL: [f64; 4] = [100.0, 60.0, 200.0, 40.0];

/// The groups of `drawn` a filter is over.
fn filtered(drawn: &Rendered) -> Vec<&Group> {
    all(drawn)
        .into_iter()
        .filter_map(|(_, item)| match item {
            Item::Group(group) if group.filter.is_some() => Some(group),
            _ => None,
        })
        .collect()
}

/// How many of `items` and of what they hold `is` says so of.
fn count(items: &[Item], is: &dyn Fn(&Item) -> bool) -> usize {
    items
        .iter()
        .map(|item| {
            let within = match item {
                Item::Group(group) => count(&group.items, is),
                _ => 0,
            };
            within + usize::from(is(item))
        })
        .sum()
}

fn is_path(item: &Item) -> bool {
    matches!(item, Item::Path(_))
}

fn is_glyphs(item: &Item) -> bool {
    matches!(item, Item::Glyphs(_))
}

/// The fade runs across the element and all that its other effects add to it, and the copy is
/// turned over about the element's own foot.
#[test]
fn a_reflection_fades_across_the_glow_and_the_shadows() {
    let filled = |effects: &[&str]| {
        let inner = format!("{RECT}{BLACK}{}", list(effects));
        shape(LOW, 0, &inner, "")
    };
    let written = |effects: &[&str]| {
        let inner = format!("{RECT}{}", list(effects));
        shape(LOW, 0, &inner, &words("ctr", &[40]))
    };
    let under = reflection(0);
    let soft = format!(r#"<a:softEdge rad="{:.0}"/>"#, 10.0 * EMU_PER_PT);
    for (what, xml, expected) in [
        (
            "a shadow below",
            filled(&[&below(20, 0), &under]),
            (100.0, 200.0),
        ),
        (
            "a blurred shadow",
            filled(&[&below(20, 20), &under]),
            (80.0, 200.0),
        ),
        (
            "a shadow above",
            filled(&[&below(-20, 0), &under]),
            (120.0, 220.0),
        ),
        (
            "a glow and a shadow",
            filled(&[&glow(10), &below(20, 0), &under]),
            (90.0, 210.0),
        ),
        ("soft edges", filled(&[&under, &soft]), (120.0, 200.0)),
        (
            "words with a glow",
            written(&[&glow(10), &under]),
            (110.0, 210.0),
        ),
        (
            "words with a shadow",
            written(&[&below(20, 0), &under]),
            (92.0, 200.0),
        ),
    ] {
        assert_fades(&render_in(xml, &Fonts::new()), &[expected], what);
    }
}

/// A copy that turns with its shape is turned over about the foot of the shape, which a flip lays
/// at the head of what it covers on the page, and one that does not about the foot on the page.
#[test]
fn the_reflection_of_a_flipped_shape_goes_by_rot_with_shape() {
    let of = [60.0, 140.0, 600.0, 80.0];
    let upper = format!("{}{BLACK}", band(0, 50));
    let line = words("t", &[40]);
    for (what, turns, inner, text, expected) in [
        ("a path", 0, &upper, "", (220.0, 260.0)),
        ("a path", 1, &upper, "", (180.0, 140.0)),
        ("words", 0, &RECT.to_owned(), &line, (208.0, 300.0)),
        ("words", 1, &RECT.to_owned(), &line, (140.0, 48.0)),
    ] {
        let turned = EFFECT.replace("rotWithShape=\"0\"", &format!("rotWithShape=\"{turns}\""));
        let xml = shape(of, 0, &format!("{inner}{turned}"), text);
        let flipped = xml.replace("<a:xfrm rot=\"0\"", "<a:xfrm flipV=\"1\"");
        let drawn = render_in(flipped, &Fonts::new());
        assert_fades(
            &drawn,
            &[expected],
            &format!("{what}, rotWithShape {turns}"),
        );
    }
}

/// The shadow lies over the reflection, moved as well as scaled.
#[test]
fn a_shadow_lies_over_the_reflection_of_its_shape() {
    for more in ["", r#"sx="50000" algn="b""#] {
        let cast = shadow(&format!(r#"dist="508000" dir="5400000" {more}"#));
        let inner = format!("{RECT}{BLACK}{}", list(&[&cast, &reflection(0)]));
        let drawn = render_in(shape(LOW, 0, &inner, ""), &Fonts::new());
        let layers: Vec<bool> = all(&drawn)
            .into_iter()
            .filter_map(|(_, item)| match item {
                Item::Group(group) if group.key.is_some() && group.items.len() == 3 => {
                    Some(group.items.iter().take(2).map(|item| {
                        count(
                            slice::from_ref(item),
                            &|i| matches!(i, Item::Group(g) if g.mask.is_some()),
                        ) == 1
                    }))
                }
                _ => None,
            })
            .flatten()
            .collect();
        assert_eq!(
            layers,
            [true, false],
            "the reflection, then the shadow {more:?}"
        );
    }
}

/// Words cast no shadow that is scaled, leans or is turned over.
#[test]
fn a_scaled_shadow_is_not_cast_from_words() {
    let text = words("b", &[40]);
    for more in [
        r#"sy="50000" algn="bl""#,
        r#"sx="150000" algn="bl""#,
        r#"kx="1200000" algn="bl""#,
        r#"sy="-100000" algn="bl""#,
    ] {
        let cast = list(&[&shadow(&format!(r#"dist="762000" dir="5400000" {more}"#))]);
        let drawn = |line: &str| {
            let xml = shape(LOW, 0, &format!("{RECT}{line}{cast}"), &text);
            render_in(xml, &Fonts::new())
        };
        assert!(filtered(&drawn("")).is_empty(), "words alone, {more}");
        let outlined = drawn(&outline(2.0));
        let shadows = filtered(&outlined);
        let [shadow] = shadows.as_slice() else {
            panic!("one shadow, not {}, {more}", shadows.len());
        };
        assert_eq!(count(&shadow.items, &is_path), 1, "the outline, {more}");
        assert_eq!(count(&shadow.items, &is_glyphs), 0, "{more}");
    }
    let plain = list(&[&below(20, 0)]);
    let drawn = render_in(
        shape(LOW, 0, &format!("{RECT}{plain}"), &text),
        &Fonts::new(),
    );
    assert_eq!(filtered(&drawn).len(), 1, "a shadow of words as they stand");
}

/// A group is reflected once, about the foot of all its children, painted or not, with their lines
/// and their words.
/// The fade of a child's reflection, or of a group's in it, begins before its copy by half its
/// distance, and that of the group's own at its copy.
#[test]
fn a_group_is_reflected_as_one_element() {
    let under = list(&[&reflection(0)]);
    let away = list(&[&reflection(60)]);
    let child = |effects: &str| shape(SMALL, 0, &format!("{RECT}{BLACK}{effects}"), "");
    let larger = shape([80.0, 50.0, 400.0, 100.0], 0, RECT, "");
    let written = shape([100.0, 50.0, 400.0, 60.0], 0, RECT, &words("b", &[40]));
    let lined = format!("{RECT}{BLACK}{}", outline(12.0));
    let lined = shape([80.0, 50.0, 100.0, 30.0], 0, &lined, "");
    let oval = format!(r#"<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>{BLACK}"#);
    let oval = shape([200.0, 100.0, 200.0, 40.0], 45, &oval, "");
    let inside = |effects: &str| group(LOW, 1.0, effects, &child(""));
    let whole = [60.0, 40.0, 600.0, 200.0];
    for (what, xml, expected) in [
        (
            "a child with a shadow",
            group(LOW, 1.0, &under, &child(&list(&[&below(20, 0)]))),
            vec![(100.0, 140.0)],
        ),
        (
            "a child with a reflection",
            group(LOW, 1.0, &under, &child(&away)),
            vec![(100.0, 140.0), (130.0, 200.0)],
        ),
        (
            "a larger child that paints nothing",
            group(LOW, 1.0, &under, &format!("{larger}{}", child(""))),
            vec![(150.0, 250.0)],
        ),
        (
            "words",
            group(LOW, 1.0, &under, &written),
            vec![(134.0, 218.0)],
        ),
        (
            "at twice the size, a line of 12 pt",
            group([60.0, 40.0, 400.0, 120.0], 2.0, &under, &lined),
            vec![(126.0, 198.0)],
        ),
        (
            "an ellipse turned by 45",
            group(whole, 1.0, &under, &oval),
            vec![(192.1, 336.3)],
        ),
        (
            "the outer of two groups",
            group(LOW, 1.0, &under, &inside("")),
            vec![(100.0, 140.0)],
        ),
        (
            "both of two groups",
            group(LOW, 1.0, &under, &inside(&away)),
            vec![(100.0, 140.0), (130.0, 200.0)],
        ),
    ] {
        assert_fades(&render_in(xml, &Fonts::new()), &expected, what);
    }
}

/// One shadow of all the children lies under all of them, cast from a child's own glow too and
/// from no shadow of its own. An inner shadow of a group draws nothing.
#[test]
fn a_groups_shadow_is_cast_from_all_of_its_children() {
    let whole = [60.0, 40.0, 600.0, 200.0];
    let two = |effects: &str, first: &str| {
        let child = |x: f64, effects: &str| {
            let inner = format!("{RECT}{BLACK}{effects}");
            shape([x, 80.0, 200.0, 80.0], 0, &inner, "")
        };
        let xml = group(
            whole,
            1.0,
            effects,
            &format!("{}{}", child(100.0, first), child(300.0, "")),
        );
        render_in(xml, &Fonts::new())
    };
    let cast = list(&[&below(60, 0)]);
    let drawn = two(&cast, "");
    let shadows = filtered(&drawn);
    let [shadow] = shadows.as_slice() else {
        panic!("one shadow, not {}", shadows.len());
    };
    assert_eq!(count(&shadow.items, &is_path), 2, "both children cast it");
    let under = all(&drawn)
        .into_iter()
        .map(|(_, item)| item)
        .take_while(|item| !matches!(item, Item::Group(group) if group.filter.is_some()));
    assert_eq!(
        under.filter(|item| is_path(item)).count(),
        1,
        "the background of the slide alone lies under the shadow"
    );

    let own = two(&cast, &list(&[&below(30, 0)]));
    let shadows = filtered(&own);
    assert_eq!(shadows.len(), 2, "the group's and the child's");
    assert_eq!(count(&shadows[0].items, &is_path), 2, "no shadow casts one");

    let lit = two(&cast, &list(&[&glow(20)]));
    let shadows = filtered(&lit);
    let within = count(
        &shadows[0].items,
        &|item| matches!(item, Item::Group(group) if group.filter.is_some()),
    );
    assert_eq!(within, 1, "the glow of a child casts the shadow with it");

    let inner = format!(
        r#"<a:innerShdw blurRad="0" dist="{:.0}" dir="0"><a:srgbClr val="808080"/></a:innerShdw>"#,
        20.0 * EMU_PER_PT
    );
    assert!(
        filtered(&two(&list(&[&inner]), "")).is_empty(),
        "no inner shadow"
    );
}

/// Groups in groups draw their effects from copies of all that stands in them, as many as a page's groups
/// copy together. The groups around those are drawn without theirs, each reported.
#[test]
fn groups_past_what_a_page_copies_are_drawn_without_their_effects() {
    let commands = 100_000;
    let side = r#"<a:lnTo><a:pt x="0" y="100"/></a:lnTo><a:lnTo><a:pt x="100" y="0"/></a:lnTo>"#;
    let path = side.repeat(commands / 2);
    let geometry = format!(
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>{path}</a:path></a:pathLst></a:custGeom>"#
    );
    let child = shape(SMALL, 0, &format!("{geometry}{BLACK}"), "");
    let cast = list(&[&below(60, 0)]);
    let nested = (0..24).fold(child, |inner, _| group(SMALL, 1.0, &cast, &inner));
    let drawn = render_in(nested, &Fonts::new());
    let shadows = filtered(&drawn).len();
    assert_eq!(shadows, (1 << 21) / commands);
    let left_out = drawn
        .approximated
        .iter()
        .filter(|a| a.what.contains("the most the groups of a page copy"));
    assert_eq!(shadows + left_out.count(), 24);
}

/// The glow, the soft edges and the inner shadow of a shape are its face's: its words are drawn
/// plain beside them, and alone where the shape has neither a fill nor a line.
#[test]
fn a_shapes_glow_and_soft_edges_leave_its_words_plain() {
    let text = words("ctr", &[40]);
    let inner = format!(
        r#"<a:innerShdw blurRad="0" dist="{:.0}" dir="0"><a:srgbClr val="808080"/></a:innerShdw>"#,
        5.0 * EMU_PER_PT
    );
    for effect in [glow(10), soft_edge(), inner] {
        let drawn = |face: &str| {
            let inner = format!("{RECT}{face}{}", list(&[&effect]));
            render_in(shape(LOW, 0, &inner, &text), &Fonts::new())
        };
        let alone = drawn("");
        assert!(filtered(&alone).is_empty(), "words alone, {effect}");
        for face in [outline(3.0), BLACK.to_owned()] {
            let drawn = drawn(&face);
            let lit = filtered(&drawn);
            let [lit] = lit.as_slice() else {
                panic!("one filter, not {}, {effect}", lit.len());
            };
            assert_eq!(count(&lit.items, &is_path), 1, "the face, {effect}");
            assert_eq!(count(&lit.items, &is_glyphs), 0, "{effect}");
        }
    }
}

/// A container of effects is drawn over the face and the words, and the words once more over it.
#[test]
fn the_words_of_a_shape_are_drawn_over_its_container_of_effects() {
    let container = format!(r#"<a:effectDag type="tree">{}</a:effectDag>"#, glow(10));
    let inner = format!("{RECT}{BLACK}{container}");
    let drawn = render_in(shape(LOW, 0, &inner, &words("ctr", &[40])), &Fonts::new());
    let lit = filtered(&drawn);
    let [lit] = lit.as_slice() else {
        panic!("one filter, not {}", lit.len());
    };
    assert_eq!(count(&lit.items, &is_glyphs), 1, "under the container");
    let last = all(&drawn).into_iter().next_back().map(|(_, item)| item);
    assert!(last.is_some_and(is_glyphs), "and over it");
}

fn soft_edge() -> String {
    format!(r#"<a:softEdge rad="{:.0}"/>"#, 10.0 * EMU_PER_PT)
}

/// A glow of a group goes round its words and leaves them where they stand. Under its soft edges
/// and its blur the words of every child are drawn once more over all of the children.
#[test]
fn the_words_of_a_group_are_drawn_over_its_soft_edges_and_its_blur() {
    let children = [[100.0, 50.0], [200.0, 80.0]]
        .map(|[x, y]| {
            let face = format!("{RECT}{BLACK}");
            shape([x, y, 200.0, 60.0], 0, &face, &words("t", &[20]))
        })
        .concat();
    let blur = format!(r#"<a:blur rad="{:.0}"/>"#, 10.0 * EMU_PER_PT);
    for (effect, over) in [(glow(10), 0), (soft_edge(), 2), (blur, 2)] {
        let xml = group(
            [100.0, 50.0, 300.0, 90.0],
            1.0,
            &list(&[&effect]),
            &children,
        );
        let drawn = render_in(xml, &Fonts::new());
        let filters = filtered(&drawn);
        let [lit] = filters.as_slice() else {
            panic!("one filter, not {}, {effect}", filters.len());
        };
        assert_eq!(count(&lit.items, &is_glyphs), 2, "{effect}");
        // What is drawn after the last face.
        let last = all(&drawn)
            .into_iter()
            .map(|(_, item)| item)
            .rev()
            .take_while(|item| !is_path(item))
            .filter(|item| is_glyphs(item))
            .count();
        assert_eq!(last, 1 + over, "{effect}");
    }
}
