//! Body properties, placeholder frames and what resolving leaves untouched.

use super::*;
use std::sync::Arc;
use typeslides_model::resolve::{each_placeholder, stage};

#[test]
fn body_properties_inherit_one_by_one_and_fall_back_to_the_schema() {
    let deck = Fixture {
        master: sp(
            2,
            TITLE_PH,
            "",
            Some(&body(r#"anchor="b" lIns="0""#, "", "<a:p/>")),
        ),
        layout: sp(
            2,
            TITLE_PH,
            "",
            Some(&body(r#"lIns="45720""#, "", "<a:p/>")),
        ),
        slide: sp(2, TITLE_PH, "", Some(&body(r#"wrap="none""#, "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let applied = scope.body_properties(slide_shapes(&deck)[0]);
    assert_eq!(
        (applied.wrap.value.clone(), applied.wrap.source),
        (a::TextWrappingType::None, Source::Own)
    );
    assert_eq!(
        (applied.l_ins.value, applied.l_ins.source),
        (Emu(45720), stage::layout("l"))
    );
    assert_eq!(
        (applied.anchor.value.clone(), applied.anchor.source),
        (a::TextAnchoringType::B, stage::master("m"))
    );
    assert_eq!(
        (applied.t_ins.value, applied.t_ins.source),
        (Emu(45720), Source::Default(DefaultRule::Schema))
    );
}

#[test]
fn a_placeholder_inherits_its_frame_and_another_shape_does_not() {
    let xfrm =
        |x: i64| format!(r#"<a:xfrm><a:off x="{x}" y="0"/><a:ext cx="100" cy="100"/></a:xfrm>"#);
    let deck = Fixture {
        master: sp(2, TITLE_PH, &xfrm(7), Some(&body("", "", "<a:p/>"))),
        layout: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        slide: [
            sp(2, TITLE_PH, "", Some(&body("", "", ONE_RUN))),
            sp(3, "", "", None),
        ]
        .concat(),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let shapes = slide_shapes(&deck);
    let frame = scope.transform(Placed::Shape(shapes[0])).unwrap();
    assert_eq!(frame.source, stage::master("m"));
    assert_eq!(frame.value.off.as_deref().unwrap().x, Some(Emu(7)));
    assert!(scope.transform(Placed::Shape(shapes[1])).is_none());
}

/// A slide of as many placeholders as its layout: each pairs with the first of the layout stating
/// its index, one in a group among them, and one of an index the layout lacks with the first of
/// its type.
#[test]
fn a_slide_placeholder_pairs_by_its_index_and_else_by_its_type_with_the_first() {
    const MANY: i64 = 2_000;
    let ph = |ty: &str, idx: i64| format!(r#"<p:ph type="{ty}" idx="{idx}"/>"#);
    let xfrm =
        |x: i64| format!(r#"<a:xfrm><a:off x="{x}" y="0"/><a:ext cx="100" cy="100"/></a:xfrm>"#);
    let on_layout = |idx: i64| {
        let shape = sp(2, &ph("body", idx), &xfrm(idx), None);
        match idx {
            7 => format!(
                r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shape}</p:grpSp>"#
            ),
            _ => shape,
        }
    };
    let deck = Fixture {
        layout: [
            (1..=MANY).map(on_layout).collect::<String>(),
            // Stated again, the index is the first one's still.
            sp(3, &ph("body", 5), &xfrm(-5), None),
            sp(4, &ph("pic", MANY + 1), &xfrm(-1), None),
            sp(5, &ph("pic", MANY + 2), &xfrm(-2), None),
        ]
        .concat(),
        slide: [
            (1..=MANY)
                .map(|idx| sp(2, &ph("body", idx), "", None))
                .collect::<String>(),
            sp(3, &ph("pic", MANY + 9), "", None),
        ]
        .concat(),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let paired: Vec<Option<i64>> = slide_shapes(&deck)
        .into_iter()
        .map(|shape| {
            let frame = scope.transform(Placed::Shape(shape))?;
            assert_eq!(frame.source, stage::layout("l"));
            Some(frame.value.off.as_deref()?.x?.0)
        })
        .collect();
    let want: Vec<Option<i64>> = (1..=MANY).chain([-1]).map(Some).collect();
    assert_eq!(paired, want);
    assert!(scope.unpaired_placeholders().is_empty());
}

#[test]
fn a_placeholder_pairs_with_the_one_on_the_part_right_above_it() {
    let text = || Some(body("", "", "<a:p/>"));
    let deck = Fixture {
        master: sp(2, TITLE_PH, "", text().as_deref()),
        layout: sp(4, TITLE_PH, "", text().as_deref()),
        slide: [
            sp(2, TITLE_PH, "", text().as_deref()),
            sp(3, r#"<p:ph type="body" idx="9"/>"#, "", text().as_deref()),
            sp(4, "", "", None),
        ]
        .concat(),
        ..Fixture::default()
    }
    .deck();
    fn title(part: Option<&p::CommonSlideData>) -> Placed<'_> {
        let mut found = None;
        let tree = part.and_then(|c| c.sp_tree.as_deref()).unwrap();
        each_placeholder(tree, &mut |place, node| {
            assert_eq!(place, [0]);
            found = Some(node);
        });
        found.unwrap()
    }
    let master = title(deck.masters[0].master.c_sld.as_deref());
    let layout = title(deck.masters[0].layouts[0].layout.c_sld.as_deref());
    let same = |found: Option<&p::Placeholder>, wanted: Placed<'_>| {
        std::ptr::eq(found.unwrap(), wanted.placeholder().unwrap())
    };
    let shapes = slide_shapes(&deck);
    let slide = Scope::slide(&deck, 0).unwrap();
    assert!(same(slide.pair(Placed::Shape(shapes[0])), layout));
    // A body the layout has no placeholder for, and a shape that is none.
    assert!(slide.pair(Placed::Shape(shapes[1])).is_none());
    assert!(slide.pair(Placed::Shape(shapes[2])).is_none());
    assert!(same(
        Scope::layout(&deck, 0, 0).unwrap().pair(layout),
        master
    ));
    assert!(Scope::master(&deck, 0).unwrap().pair(master).is_none());
}

#[test]
fn resolving_leaves_the_deck_as_it_was() {
    let deck = Fixture {
        master: sp(
            2,
            TITLE_PH,
            "",
            Some(&body(
                "",
                r#"<a:lvl1pPr><a:defRPr sz="4400"/></a:lvl1pPr>"#,
                "<a:p/>",
            )),
        ),
        layout: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        slide: sp(2, TITLE_PH, "", Some(&body("", "", ONE_RUN))),
        ..Fixture::default()
    }
    .deck();
    let before = deck.clone();
    let (_, run) = first_run(&deck);
    assert_eq!(run.sz.unwrap().value, FontSize(4400));
    let scope = Scope::slide(&deck, 0).unwrap();
    let _ = scope.body_properties(slide_shapes(&deck)[0]);
    assert_eq!(deck, before);
}

#[test]
fn a_slide_naming_a_layout_no_master_holds_is_refused() {
    let mut deck = Fixture::default().deck();
    Arc::make_mut(&mut deck.slides[0]).layout = "missing".into();
    assert_eq!(
        Scope::slide(&deck, 0).unwrap_err(),
        ResolveError::UnknownLayout {
            slide: "s".into(),
            layout: "missing".into()
        }
    );
    assert_eq!(
        Scope::slide(&deck, 3).unwrap_err(),
        ResolveError::NoSlide(3)
    );
}

fn first_shape(group: Option<&p::CommonSlideData>) -> &p::Shape {
    shapes_in(group.unwrap().sp_tree.as_deref().unwrap())[0]
}

#[test]
fn a_title_on_the_master_takes_the_title_style_by_its_own_type() {
    let deck = Fixture {
        master: sp(2, TITLE_PH, "", Some(&body("", "", ONE_RUN))),
        tx_styles: r#"<p:titleStyle><a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr></p:titleStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="1000"/></a:lvl1pPr></p:otherStyle>"#.into(),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::master(&deck, 0).unwrap();
    let shape = first_shape(deck.masters[0].master.c_sld.as_deref());
    let chain = scope.shape_text(shape);
    let para = &shape.tx_body.as_deref().unwrap().p[0];
    let run = chain.run_properties(&chain.paragraph(para), None);
    let title = stage::master_text_style("m", MasterTextStyle::Title);
    assert_eq!(value(&run.sz), Some((FontSize(4000), title)));
}

#[test]
fn a_placeholder_on_the_layout_inherits_from_the_master_placeholder() {
    let deck = Fixture {
        master: sp(
            2,
            r#"<p:ph type="body" idx="1"/>"#,
            "",
            Some(&body(
                "",
                r#"<a:lvl1pPr><a:defRPr sz="2400"/></a:lvl1pPr>"#,
                "<a:p/>",
            )),
        ),
        layout: sp(
            2,
            r#"<p:ph type="subTitle" idx="1"/>"#,
            "",
            Some(&body("", "", ONE_RUN)),
        ),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::layout(&deck, 0, 0).unwrap();
    let shape = first_shape(deck.masters[0].layouts[0].layout.c_sld.as_deref());
    let chain = scope.shape_text(shape);
    let para = &shape.tx_body.as_deref().unwrap().p[0];
    let run = chain.run_properties(&chain.paragraph(para), None);
    assert_eq!(value(&run.sz), Some((FontSize(2400), stage::master("m"))));
    assert_eq!(
        Scope::layout(&deck, 0, 4).unwrap_err(),
        ResolveError::NoLayout {
            master: 0,
            layout: 4
        }
    );
}

#[test]
fn a_table_frame_placeholder_inherits_its_frame_from_the_layout() {
    let frame = r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="t"/><p:cNvGraphicFramePr/><p:nvPr><p:ph type="tbl" idx="3"/></p:nvPr></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"/></a:graphic></p:graphicFrame>"#;
    let deck = Fixture {
        layout: sp(
            2,
            r#"<p:ph type="tbl" idx="3"/>"#,
            r#"<a:xfrm><a:off x="11" y="22"/><a:ext cx="100" cy="100"/></a:xfrm>"#,
            None,
        ),
        slide: frame.replace("<p:xfrm/>", ""),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let tree = deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap();
    let p::GroupShapeChoiceChoice::GraphicFrame(f) = &tree.choice[0] else {
        panic!("the slide holds a graphic frame")
    };
    let applied = scope.transform(Placed::Frame(f)).unwrap();
    assert_eq!(applied.source, stage::layout("l"));
    assert_eq!(applied.value.off.as_deref().unwrap().x, Some(Emu(11)));
}

/// A list style's `a:defPPr` answers nothing, at any stage and at any level: the
/// shape's own default, the master text style's and the presentation's are passed over,
/// leaving the schema's left and no size from the chain
/// (`testing/powerpoint-probes/list-style-default`).
#[test]
fn a_list_styles_default_paragraph_answers_nothing_at_any_stage() {
    const DEFAULT: &str = r#"<a:defPPr algn="r"><a:defRPr sz="4000"/></a:defPPr>"#;
    for (own, para) in [
        (
            format!(r#"{DEFAULT}<a:lvl1pPr marL="0"/>"#),
            ONE_RUN.to_owned(),
        ),
        (DEFAULT.to_owned(), ONE_RUN.to_owned()),
        (
            DEFAULT.to_owned(),
            r#"<a:p><a:pPr lvl="1"/><a:r><a:t>x</a:t></a:r></a:p>"#.to_owned(),
        ),
    ] {
        let deck = Fixture {
            slide: sp(2, "", "", Some(&body("", &own, &para))),
            tx_styles: format!(r#"<p:otherStyle>{DEFAULT}<a:lvl1pPr marL="0"/></p:otherStyle>"#),
            default_text_style: Some(format!(r#"{DEFAULT}<a:lvl1pPr marL="0"/>"#)),
            ..Fixture::default()
        }
        .deck();
        let (applied, run) = first_run(&deck);
        assert_eq!(applied.algn.value, a::TextAlignType::L, "{own}");
        assert_eq!(applied.algn.source, Source::Default(DefaultRule::Schema));
        assert_eq!(run.sz.as_ref().map(|s| s.value), None, "{own}");
    }
}

/// A placeholder its layout lacks is told with where it stands in the shape tree, also inside a
/// group.
#[test]
fn a_placeholder_the_layout_lacks_is_located() {
    const BODY_PH: &str = r#"<p:ph type="body" idx="7"/>"#;
    let words = body("", "", ONE_RUN);
    let grouped = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}{}</p:grpSp>"#,
        sp(4, "", "", None),
        sp(5, BODY_PH, "", Some(&words)),
    );
    let deck = Fixture {
        master: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        layout: sp(2, TITLE_PH, "", Some(&body("", "", "<a:p/>"))),
        slide: [
            sp(2, TITLE_PH, "", Some(&words)),
            sp(3, BODY_PH, "", Some(&words)),
            grouped,
        ]
        .concat(),
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    assert_eq!(scope.unpaired_locations(), [vec![1], vec![2, 1]]);
    assert_eq!(scope.unpaired_placeholders().len(), 2);
}
