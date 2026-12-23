//! Schema colours resolved against a scope's theme colour scheme and colour map, with
//! `phClr` standing for a style reference's colour.

use crate::common;

use common::*;
use typecore_color::{
    ColorMap, ColorRef, ColorResolver, ColorScheme, ColorTransform, PerMille, ResolvedColor, Rgb,
    TransformKind, apply_color_transforms,
};
use typecore_model::resolve::{ColorError, Fill, Palette, SchemaColor};
use typecore_model::schema::a;
use typeslides_model::read_part;
use typeslides_model::resolve::Scope;

/// The Office theme's colours, with `dk1` and `lt1` as the system colours PowerPoint
/// writes for them.
const OFFICE: &str = concat!(
    r#"<a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>"#,
    r#"<a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>"#,
    r#"<a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>"#,
    r#"<a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2>"#,
    r#"<a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4>"#,
    r#"<a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6>"#,
    r#"<a:hlink><a:srgbClr val="0563C1"/></a:hlink><a:folHlink><a:srgbClr val="954F72"/></a:folHlink>"#,
);

const SWAPPED: &str = r#"<p:clrMapOvr><a:overrideClrMapping bg1="dk1" tx1="lt1" bg2="dk2" tx2="lt2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:clrMapOvr>"#;

fn office() -> Fixture {
    Fixture {
        clr_scheme: Some(OFFICE.into()),
        ..Fixture::default()
    }
}

fn palette(fixture: &Fixture) -> Palette {
    let deck = fixture.deck();
    Scope::slide(&deck, 0).unwrap().palette().unwrap()
}

/// An `a:CT_Color` element read from its XML.
fn color(xml: &str) -> a::Color {
    read_part(format!(r#"<a:fgClr {NS}>{xml}</a:fgClr>"#).as_bytes()).unwrap()
}

fn resolve(palette: &Palette, xml: &str) -> Result<ResolvedColor, ColorError> {
    let c = color(xml);
    palette.resolve(SchemaColor::of(&c).unwrap())
}

fn rgb(hex: &str) -> Rgb {
    Rgb::from_hex(hex).unwrap()
}

#[test]
fn a_scheme_colour_takes_the_slides_colour_map_override() {
    let plain = palette(&office());
    assert_eq!(
        resolve(&plain, r#"<a:schemeClr val="tx1"/>"#).unwrap().rgb,
        rgb("000000")
    );
    let swapped = palette(&Fixture {
        slide_after: SWAPPED.into(),
        ..office()
    });
    assert_eq!(
        resolve(&swapped, r#"<a:schemeClr val="tx1"/>"#)
            .unwrap()
            .rgb,
        rgb("FFFFFF")
    );
    assert_eq!(
        resolve(&swapped, r#"<a:schemeClr val="bg2"/>"#)
            .unwrap()
            .rgb,
        rgb("44546A")
    );
    // A slot named directly bypasses the map.
    assert_eq!(
        resolve(&swapped, r#"<a:schemeClr val="dk1"/>"#)
            .unwrap()
            .rgb,
        rgb("000000")
    );
}

/// `PowerPoint` applies a colour's transforms in the order written, and a tint written
/// before a saturation change draws a different colour from the two written the other way
/// round; the reader keeps the order written (`ColorTransform::order`). Both bytes are the
/// ones PowerPoint draws.
#[test]
fn transforms_keep_the_order_they_are_written_in() {
    let p = palette(&office());
    let tint_first = resolve(
        &p,
        r#"<a:srgbClr val="9BBB59"><a:tint val="50000"/><a:satMod val="300000"/></a:srgbClr>"#,
    )
    .unwrap();
    let sat_first = resolve(
        &p,
        r#"<a:srgbClr val="9BBB59"><a:satMod val="300000"/><a:tint val="50000"/></a:srgbClr>"#,
    )
    .unwrap();
    let both = |tint_first: bool| {
        let mut t = ColorTransform {
            tint: Some(PerMille::new(50_000)),
            sat_mod: Some(PerMille::new(300_000)),
            ..ColorTransform::default()
        };
        let kinds = [TransformKind::Tint, TransformKind::SatMod];
        for k in if tint_first {
            kinds
        } else {
            [kinds[1], kinds[0]]
        } {
            t.order.push(k);
        }
        apply_color_transforms(ResolvedColor::opaque(rgb("9BBB59")), &t)
    };
    assert_eq!(tint_first.rgb, rgb("DAFDA7"));
    assert_eq!(sat_first.rgb, rgb("E1FFBC"));
    assert_eq!(tint_first, both(true));
    assert_eq!(sat_first, both(false));
    assert_ne!(tint_first, sat_first);
    // A channel change and a luminance change, both ways round
    // (`testing/powerpoint-probes/vrt-variants`, `colour-transforms`).
    let red_first = resolve(
        &p,
        r#"<a:srgbClr val="C0504D"><a:redMod val="150000"/><a:lumMod val="70000"/></a:srgbClr>"#,
    )
    .unwrap();
    let lum_first = resolve(
        &p,
        r#"<a:srgbClr val="C0504D"><a:lumMod val="70000"/><a:redMod val="150000"/></a:srgbClr>"#,
    )
    .unwrap();
    assert_eq!(red_first.rgb, rgb("BC1E1B"));
    assert_eq!(lum_first.rgb, rgb("A73431"));
    // A tint after the HSL stage, or with no HSL transform at all, keeps the usual order.
    let tint_only = resolve(
        &p,
        r#"<a:srgbClr val="9BBB59"><a:tint val="50000"/></a:srgbClr>"#,
    )
    .unwrap();
    assert_eq!(
        tint_only,
        apply_color_transforms(
            ResolvedColor::opaque(rgb("9BBB59")),
            &ColorTransform {
                tint: Some(PerMille::new(50_000)),
                ..ColorTransform::default()
            },
        )
    );
}

#[test]
fn every_colour_element_resolves() {
    let p = palette(&office());
    let cases = [
        (r#"<a:srgbClr val="12AB34"/>"#, "12AB34"),
        (r#"<a:scrgbClr r="100000" g="50000" b="0"/>"#, "FF8000"),
        (r#"<a:hslClr hue="0" sat="100000" lum="50000"/>"#, "FF0000"),
        (r#"<a:sysClr val="windowText" lastClr="1F1F1F"/>"#, "1F1F1F"),
        // PowerPoint's answer without lastClr (testing/powerpoint-probes/pictures-text,
        // `sysclr`, slide 2).
        (r#"<a:sysClr val="windowText"/>"#, "000000"),
        (r#"<a:sysClr val="window"/>"#, "FFFFFF"),
        (r#"<a:sysClr val="highlight"/>"#, "E7B7AD"),
        (r#"<a:sysClr val="3dDkShadow"/>"#, "696969"),
        (r#"<a:sysClr val="hotLight"/>"#, "0066CC"),
        (r#"<a:sysClr val="infoBk"/>"#, "FFFFE1"),
        (r#"<a:sysClr val="highlight" lastClr="123456"/>"#, "123456"),
        (r#"<a:prstClr val="cornflowerBlue"/>"#, "6495ED"),
        (r#"<a:schemeClr val="accent2"/>"#, "ED7D31"),
    ];
    for (xml, want) in cases {
        assert_eq!(resolve(&p, xml).unwrap().rgb, rgb(want), "{xml}");
    }
    let half = resolve(
        &p,
        r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
    )
    .unwrap();
    assert!((half.alpha - 0.4).abs() < 1e-9);
}

#[test]
fn a_colour_the_deck_cannot_answer_is_an_error() {
    let p = palette(&office());
    assert_eq!(
        resolve(&p, r#"<a:sysClr val="notASystemColour"/>"#),
        Err(ColorError::NoSystemColor("notASystemColour".into()))
    );
    assert_eq!(
        resolve(&p, r#"<a:schemeClr val="phClr"/>"#),
        Err(ColorError::NoPlaceholderColor)
    );
    assert!(matches!(
        resolve(&p, r#"<a:prstClr val="notAColour"/>"#),
        Err(ColorError::UnknownToken { .. })
    ));
    assert!(matches!(
        resolve(&p, r#"<a:srgbClr val="12AB"/>"#),
        Err(ColorError::Malformed { .. })
    ));
    // A theme with no colour scheme answers every colour but a scheme colour.
    let bare = palette(&Fixture::default());
    assert_eq!(
        resolve(&bare, r#"<a:srgbClr val="12AB34"/>"#).unwrap().rgb,
        rgb("12AB34")
    );
    assert_eq!(
        resolve(&bare, r#"<a:schemeClr val="accent1"/>"#),
        Err(ColorError::NoColorScheme)
    );
}

fn office_resolver() -> ColorResolver {
    let scheme = ColorScheme {
        dk1: rgb("000000"),
        lt1: rgb("FFFFFF"),
        dk2: rgb("44546A"),
        lt2: rgb("E7E6E6"),
        accent1: rgb("4472C4"),
        accent2: rgb("ED7D31"),
        accent3: rgb("A5A5A5"),
        accent4: rgb("FFC000"),
        accent5: rgb("5B9BD5"),
        accent6: rgb("70AD47"),
        hlink: rgb("0563C1"),
        fol_hlink: rgb("954F72"),
    };
    ColorResolver::new(scheme, ColorMap::default())
}

/// A theme fill's `phClr` is the style reference's colour, with the reference's own
/// transforms and then the `phClr`'s applied over it.
#[test]
fn a_theme_formats_placeholder_colour_is_the_references_with_both_transforms() {
    let fmt = concat!(
        r#"<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"><a:lumMod val="60000"/></a:schemeClr></a:solidFill>"#,
        r#"<a:gradFill><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"/></a:gs><a:gs pos="100000"><a:schemeClr val="phClr"><a:shade val="30000"/></a:schemeClr></a:gs></a:gsLst></a:gradFill>"#,
        r#"<a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:fillStyleLst>"#,
        r#"<a:lnStyleLst><a:ln/><a:ln/><a:ln/></a:lnStyleLst>"#,
        r#"<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>"#,
        r#"<a:bgFillStyleLst><a:solidFill><a:srgbClr val="111111"/></a:solidFill></a:bgFillStyleLst>"#,
    );
    let style = |idx: u32| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="{idx}"><a:schemeClr val="accent1"><a:shade val="50000"/></a:schemeClr></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"/></p:style></p:sp>"#
        )
    };
    let reference = ColorRef::Scheme {
        name: "accent1".into(),
        transform: ColorTransform {
            shade: Some(PerMille::new(50_000)),
            ..ColorTransform::default()
        },
    };
    let base = office_resolver().resolve(&reference);

    let deck = Fixture {
        slide: style(1),
        fmt_scheme: Some(fmt.into()),
        ..office()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let palette = scope.palette().unwrap();
    let fill = scope
        .shape_properties(slide_shapes(&deck)[0])
        .fill
        .unwrap()
        .value;
    let Fill::Solid(solid) = fill.value else {
        panic!("a solid theme fill, got {fill:?}")
    };
    let placeholder = fill.placeholder_color.map(SchemaColor::from);
    let got = palette.solid(solid, placeholder).unwrap();
    let want = apply_color_transforms(
        base,
        &ColorTransform {
            lum_mod: Some(PerMille::new(60_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(got, want);
    assert_ne!(
        got, base,
        "the premise: the phClr's lumMod moves the colour"
    );
    // The same fill reached with no reference colour has nothing to stand for phClr.
    assert_eq!(
        palette.solid(solid, None),
        Err(ColorError::NoPlaceholderColor)
    );

    let deck = Fixture {
        slide: style(2),
        fmt_scheme: Some(fmt.into()),
        ..office()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).unwrap();
    let fill = scope
        .shape_properties(slide_shapes(&deck)[0])
        .fill
        .unwrap()
        .value;
    let Fill::Gradient(gradient) = fill.value else {
        panic!("a gradient theme fill, got {fill:?}")
    };
    let stops = palette
        .gradient_stops(gradient, fill.placeholder_color.map(SchemaColor::from))
        .unwrap();
    assert_eq!(stops.len(), 2);
    assert_eq!(stops[0].position, 0.0);
    assert_eq!(stops[0].color, base);
    assert_eq!(stops[1].position, 1.0);
    let shaded = apply_color_transforms(
        base,
        &ColorTransform {
            shade: Some(PerMille::new(30_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(stops[1].color, shaded);
}
