//! Which placeholders a slide's takes after, as PowerPoint 16.114 pairs them
//! (`testing/powerpoint-probes/placeholder-pairs`).

use super::*;

/// The box of a shape at `x`.
fn at(x: i64) -> String {
    format!(r#"<a:xfrm><a:off x="{x}" y="0"/><a:ext cx="100" cy="100"/></a:xfrm>"#)
}

fn ph(ty: &str, idx: Option<i64>) -> String {
    let idx = idx.map(|idx| format!(r#" idx="{idx}""#));
    format!(r#"<p:ph type="{ty}"{}/>"#, idx.unwrap_or_default())
}

/// A text body whose first level states the size `sz` and whose left inset is `inset`.
fn sized(sz: i64, inset: i64) -> String {
    let list = format!(r#"<a:lvl1pPr><a:defRPr sz="{sz}"/></a:lvl1pPr>"#);
    body(&format!(r#"lIns="{inset}""#), &list, "<a:p/>")
}

/// The text styles of a master, each of a size of its own.
const STYLES: &str = r#"<p:titleStyle><a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2000"/></a:lvl1pPr></p:bodyStyle>"#;
/// The presentation's default text style.
const DEFAULT: &str = r#"<a:lvl1pPr><a:defRPr sz="1000"/></a:lvl1pPr>"#;

/// A master with a title at 1, a body at 2 and a footer at 3, each with a size and an inset of
/// its own, under [`STYLES`] and [`DEFAULT`].
fn under(layout: String, slide: String) -> Deck {
    let of_master = |id, ty: &str, x: i64| {
        let words = sized(x * 100, x);
        sp(id, &ph(ty, Some(x + 1)), &at(x), Some(&words))
    };
    Fixture {
        master: [
            of_master(2, "title", 1),
            of_master(3, "body", 2),
            of_master(4, "ftr", 3),
        ]
        .concat(),
        tx_styles: STYLES.into(),
        default_text_style: Some(DEFAULT.into()),
        layout,
        slide,
        ..Fixture::default()
    }
    .deck()
}

/// Where the slide's first shape stands, and the size of its first run, each with its source.
type Taken<'a> = (Option<(i64, Source<'a>)>, Option<(FontSize, Source<'a>)>);

fn taken(deck: &Deck) -> Taken<'_> {
    let scope = Scope::slide(deck, 0).unwrap();
    let frame = scope.transform(Placed::Shape(slide_shapes(deck)[0]));
    let x = frame.and_then(|f| Some((f.value.off.as_deref()?.x?.0, f.source)));
    (x, value(&first_run(deck).1.sz))
}

fn inset(deck: &Deck) -> (Emu, Source<'_>) {
    let scope = Scope::slide(deck, 0).unwrap();
    let applied = scope.body_properties(slide_shapes(deck)[0]);
    (applied.l_ins.value, applied.l_ins.source)
}

/// A slide of as many placeholders as its layout: each pairs with the first of the layout stating
/// its index, one in a group among them, and one of an index the layout lacks with none, though
/// the layout has one of its type.
#[test]
fn a_slides_placeholder_pairs_with_the_first_of_its_index_alone() {
    const MANY: i64 = 2_000;
    let on_layout = |idx: i64| {
        let shape = sp(2, &ph("body", Some(idx)), &at(idx), None);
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
            sp(3, &ph("body", Some(5)), &at(-5), None),
            sp(4, &ph("pic", Some(MANY + 1)), &at(-1), None),
        ]
        .concat(),
        slide: [
            (1..=MANY)
                .map(|idx| sp(2, &ph("body", Some(idx)), "", None))
                .collect::<String>(),
            sp(3, &ph("pic", Some(MANY + 9)), "", None),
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
    let want: Vec<Option<i64>> = (1..=MANY).map(Some).chain([None]).collect();
    assert_eq!(paired, want);
    let unpaired: Vec<_> = scope.unpaired_placeholders();
    assert_eq!(unpaired.len(), 1);
    assert_eq!(unpaired[0].idx, Some(MANY + 9));
}

/// An absent index is 0, on the slide and on the layout alike.
#[test]
fn an_absent_index_is_nought() {
    for (slide, layout) in [(None, Some(0)), (Some(0), None), (None, None)] {
        let deck = under(
            [
                sp(2, &ph("body", Some(1)), &at(11), None),
                sp(3, &ph("body", layout), &at(12), None),
            ]
            .concat(),
            sp(2, &ph("title", slide), "", Some(&body("", "", ONE_RUN))),
        );
        let (x, _) = taken(&deck);
        assert_eq!(x, Some((12, stage::layout("l"))), "{slide:?} {layout:?}");
    }
}

/// The layout's placeholder of the index chooses the master's and the text style by its own type:
/// a body on the slide takes after the master's title where the layout's is a title.
#[test]
fn the_type_of_the_layouts_placeholder_chooses_the_masters_and_the_text_style() {
    let slide = |ty: &str| sp(2, &ph(ty, Some(7)), "", Some(&body("", "", ONE_RUN)));
    let m = stage::master("m");
    for ty in ["title", "body", "ftr"] {
        for (layout, x) in [("ctrTitle", 1), ("title", 1), ("pic", 2), ("ftr", 3)] {
            let deck = under(
                sp(2, &ph(layout, Some(7)), "", Some(&body("", "", "<a:p/>"))),
                slide(ty),
            );
            let size = FontSize(100 * x);
            assert_eq!(
                taken(&deck),
                (Some((x, m)), Some((size, m))),
                "{ty} {layout}"
            );
            assert_eq!(inset(&deck), (Emu(x), m), "{ty} {layout}");
        }
    }
    // The style the words end in, where no placeholder states a size.
    for (layout, size) in [("ctrTitle", 4000), ("pic", 2000), ("ftr", 1000)] {
        let deck = Fixture {
            tx_styles: STYLES.into(),
            default_text_style: Some(DEFAULT.into()),
            layout: sp(2, &ph(layout, Some(7)), "", None),
            slide: slide("body"),
            ..Fixture::default()
        }
        .deck();
        let (_, run) = first_run(&deck);
        assert_eq!(run.sz.map(|s| s.value), Some(FontSize(size)), "{layout}");
    }
}

/// Without a pair a slide's placeholder has nothing of the master's: no box, no body properties, no
/// list style. Its words end in the text style of its own type.
#[test]
fn without_a_pair_nothing_of_the_masters_placeholder_is_taken() {
    let title = stage::master_text_style("m", MasterTextStyle::Title);
    let text = stage::master_text_style("m", MasterTextStyle::Body);
    let default = stage::presentation_default();
    for (ty, size, style) in [
        ("ctrTitle", 4000, title),
        ("body", 2000, text),
        ("pic", 2000, text),
        ("ftr", 1000, default),
    ] {
        let deck = under(
            sp(2, &ph(ty, Some(1)), &at(11), Some(&sized(5000, 11))),
            sp(2, &ph(ty, Some(7)), "", Some(&body("", "", ONE_RUN))),
        );
        assert_eq!(taken(&deck), (None, Some((FontSize(size), style))), "{ty}");
        assert_eq!(inset(&deck).1, Source::Default(DefaultRule::Schema), "{ty}");
        let scope = Scope::slide(&deck, 0).unwrap();
        assert_eq!(scope.unpaired_placeholders().len(), 1, "{ty}");
    }
}

/// `idx="4294967295"` pairs with none of the layout's, one that states the same index among them,
/// and takes the master's of its own type whole.
#[test]
fn an_orphan_takes_the_masters_placeholder_of_its_own_type() {
    const ORPHAN: Option<i64> = Some(4_294_967_295);
    let m = stage::master("m");
    for (ty, x) in [("ctrTitle", 1), ("title", 1), ("chart", 2), ("ftr", 3)] {
        let deck = under(
            sp(2, &ph(ty, Some(1)), &at(11), Some(&sized(5000, 11))),
            sp(2, &ph(ty, ORPHAN), "", Some(&body("", "", ONE_RUN))),
        );
        let size = FontSize(100 * x);
        assert_eq!(taken(&deck), (Some((x, m)), Some((size, m))), "{ty}");
        assert_eq!(inset(&deck), (Emu(x), m), "{ty}");
        let scope = Scope::slide(&deck, 0).unwrap();
        assert!(scope.unpaired_placeholders().is_empty(), "{ty}");
    }
    // The master has no date, and its body is not one.
    let deck = under(
        String::new(),
        sp(2, &ph("dt", ORPHAN), "", Some(&body("", "", ONE_RUN))),
    );
    let default = stage::presentation_default();
    assert_eq!(taken(&deck), (None, Some((FontSize(1000), default))));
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
