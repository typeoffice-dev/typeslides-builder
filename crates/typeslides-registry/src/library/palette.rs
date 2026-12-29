//! The theme colors in force in a part, read from the authored tree before any part is built:
//! those of the master a slide stands on, in place of which its slide layout, the slide itself, a
//! notes page or a chart may state its own ([`overridden`]). A library call is expanded in those
//! of its slide, which choose a text color that stands out from a fill.
//!
//! An expansion is a function of its call, so the palette is part of what it is given
//! ([`Registry::expand_in`](crate::Registry)): an expansion that reads it says so, and the
//! expansions kept from the build before are taken again only while the palette they read is
//! the one the new build gives ([`Expansions`](super::Expansions)).

use std::collections::BTreeMap;

use typecore_color::{
    ColorMap, ColorRef, ColorResolver, ColorScheme, ColorTransform, PerMille, ResolvedColor, Rgb,
    SchemeColorKey,
};

use typecore_registry::node::{Child, Node, Prop};

/// The theme colors in force in a part: a color scheme and a color map.
pub type Palette = ColorResolver;

/// The palettes of a deck's slide layouts, by id: a slide names its layout.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Palettes {
    by_layout: BTreeMap<String, Option<Palette>>,
}

impl Palettes {
    /// The palettes of the layouts of the masters among `root`'s children. A layout the first
    /// master holding its id gives is the one a slide names.
    pub fn of(root: &Node) -> Self {
        let mut by_layout = BTreeMap::new();
        for master in nodes(root).filter(|n| n.component == "Master") {
            let palette = of_master(master);
            for layout in nodes(master).filter(|n| n.component == "Layout") {
                let Some(Prop::String(id)) = layout.props.get("id") else {
                    continue;
                };
                by_layout
                    .entry(id.clone())
                    .or_insert_with(|| overridden(palette?, layout));
            }
        }
        Palettes { by_layout }
    }

    /// The palette of the slide `slide`: that of the layout it names, with what the slide
    /// states itself.
    pub fn of_slide(&self, slide: &Node) -> Option<Palette> {
        let Some(Prop::String(layout)) = slide.props.get("layout") else {
            return None;
        };
        overridden((*self.by_layout.get(layout)?)?, slide)
    }
}

/// The palette in force inside `node`, a slide layout, a slide, a notes page or a chart that
/// follows a part of `palette`: the color scheme is the one its own `ThemeOverride` states, where
/// it states one, and the color map the one its `clrMapOvr` states. A chart states the map
/// itself; the others state it as `overrideClrMapping`, and with `masterClrMapping` keep the one
/// they follow. `None` where a scheme or a map it states is not twelve plain values.
#[must_use]
pub fn overridden(palette: Palette, node: &Node) -> Option<Palette> {
    let own = nodes(node).find(|n| n.component == "ThemeOverride");
    let scheme = match own.and_then(|own| own.props.get("clrScheme")) {
        Some(Prop::Object(colors)) => color_scheme(colors)?,
        Some(_) => return None,
        None => palette.scheme,
    };
    let map = match node.props.get("clrMapOvr") {
        None => palette.map,
        Some(Prop::Object(over)) => match over.get("overrideClrMapping") {
            Some(Prop::Object(map)) => color_map(map)?,
            Some(_) => return None,
            None if over.contains_key("masterClrMapping") => palette.map,
            None => color_map(over)?,
        },
        Some(_) => return None,
    };
    Some(ColorResolver::new(scheme, map))
}

fn nodes(parent: &Node) -> impl Iterator<Item = &Node> {
    parent.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

/// The palette of `master`: its theme's twelve colors under its color map (the one PowerPoint
/// writes for a new presentation where it gives none). `None` where the theme is missing, or
/// a color of it is not one plain color.
pub(crate) fn of_master(master: &Node) -> Option<Palette> {
    let theme = nodes(master).find(|n| n.component == "Theme")?;
    let Some(Prop::Object(elements)) = theme.props.get("themeElements") else {
        return None;
    };
    let Some(Prop::Object(colors)) = elements.get("clrScheme") else {
        return None;
    };
    let scheme = color_scheme(colors)?;
    let map = match master.props.get("clrMap") {
        None => ColorMap::default(),
        Some(Prop::Object(o)) => color_map(o)?,
        Some(_) => return None,
    };
    Some(ColorResolver::new(scheme, map))
}

/// The twelve colors of a `clrScheme`; `None` where one is not one plain color.
fn color_scheme(colors: &BTreeMap<String, Prop>) -> Option<ColorScheme> {
    let slot = |key: SchemeColorKey| plain_color(colors.get(key.as_str())?);
    Some(ColorScheme {
        dk1: slot(SchemeColorKey::Dk1)?,
        lt1: slot(SchemeColorKey::Lt1)?,
        dk2: slot(SchemeColorKey::Dk2)?,
        lt2: slot(SchemeColorKey::Lt2)?,
        accent1: slot(SchemeColorKey::Accent1)?,
        accent2: slot(SchemeColorKey::Accent2)?,
        accent3: slot(SchemeColorKey::Accent3)?,
        accent4: slot(SchemeColorKey::Accent4)?,
        accent5: slot(SchemeColorKey::Accent5)?,
        accent6: slot(SchemeColorKey::Accent6)?,
        hlink: slot(SchemeColorKey::Hlink)?,
        fol_hlink: slot(SchemeColorKey::FolHlink)?,
    })
}

/// A theme color given as one plain color: `{ srgbClr: { val } }`, or a system color by the
/// value it was last saved with. A color with transforms is none.
fn plain_color(value: &Prop) -> Option<Rgb> {
    let Prop::Object(o) = value else { return None };
    let (name, key) = match (o.get("srgbClr"), o.get("sysClr")) {
        (Some(Prop::Object(c)), None) => (c, "val"),
        (None, Some(Prop::Object(c))) => (c, "lastClr"),
        _ => return None,
    };
    if name.keys().any(|k| k != "val" && k != "lastClr") {
        return None;
    }
    match name.get(key) {
        Some(Prop::String(hex)) => Rgb::from_hex(hex).ok(),
        _ => None,
    }
}

/// A color map: the slot each of the twelve names stands for.
fn color_map(o: &BTreeMap<String, Prop>) -> Option<ColorMap> {
    let key = |name: &str| match o.get(name) {
        Some(Prop::String(v)) => v.parse::<SchemeColorKey>().ok(),
        _ => None,
    };
    Some(ColorMap {
        bg1: key("bg1")?,
        tx1: key("tx1")?,
        bg2: key("bg2")?,
        tx2: key("tx2")?,
        accent1: key("accent1")?,
        accent2: key("accent2")?,
        accent3: key("accent3")?,
        accent4: key("accent4")?,
        accent5: key("accent5")?,
        accent6: key("accent6")?,
        hlink: key("hlink")?,
        fol_hlink: key("folHlink")?,
    })
}

/// The color a fill given as a color prop shows as over the page background of `palette`:
/// `"#RRGGBB"`, `{ scheme }` or `{ rgb }` with `alpha`, `lumMod`, `lumOff`, `tint` or `shade`
/// as a percentage. `None` for any other fill (a gradient, `"none"`, a transform not read
/// here), whose color is not one the palette gives.
fn shown(fill: &Prop, palette: &Palette) -> Option<Rgb> {
    let (base, transform) = match fill {
        Prop::String(hex) => (
            Base::Rgb(Rgb::from_hex(hex).ok()?),
            ColorTransform::default(),
        ),
        Prop::Object(o) => {
            let mut transform = ColorTransform::default();
            let mut base = None;
            for (name, value) in o {
                match (name.as_str(), value) {
                    ("scheme", Prop::String(s)) => base = Some(Base::Scheme(s.clone())),
                    ("rgb", Prop::String(hex)) => base = Some(Base::Rgb(Rgb::from_hex(hex).ok()?)),
                    ("alpha", v) => transform.alpha = Some(percent(v)?),
                    ("lumMod", v) => transform.lum_mod = Some(percent(v)?),
                    ("lumOff", v) => transform.lum_off = Some(percent(v)?),
                    ("tint", v) => transform.tint = Some(percent(v)?),
                    ("shade", v) => transform.shade = Some(percent(v)?),
                    _ => return None,
                }
            }
            (base?, transform)
        }
        _ => return None,
    };
    let reference = match base {
        Base::Rgb(rgb) => ColorRef::Srgb { rgb, transform },
        Base::Scheme(name) => ColorRef::Scheme { name, transform },
    };
    let page = palette.resolve(&ColorRef::Scheme {
        name: "bg1".into(),
        transform: ColorTransform::default(),
    });
    Some(palette.resolve(&reference).over(page.rgb))
}

enum Base {
    Rgb(Rgb),
    Scheme(String),
}

/// A transform amount written as a percentage, `"60%"`.
fn percent(value: &Prop) -> Option<PerMille> {
    let Prop::String(s) = value else { return None };
    let amount: f64 = s.trim().strip_suffix('%')?.trim().parse().ok()?;
    amount
        .is_finite()
        .then(|| PerMille((amount * 1000.0).round() as i32))
}

/// The text color for a unit filled with `fill`: of `bg1` and `tx1`, the one that stands at
/// the higher contrast ratio against the color the fill shows as ([`Rgb::contrast_ratio`],
/// the ratio the review of contrast reads), `bg1` where they stand level; `bg1` also where
/// the fill is not one the palette gives or there is no palette.
pub(crate) fn text_on(fill: &Prop, palette: Option<&Palette>) -> Prop {
    let scheme = |name: &str| {
        Prop::Object(BTreeMap::from([(
            "scheme".into(),
            Prop::String(name.into()),
        )]))
    };
    let Some(palette) = palette else {
        return scheme("bg1");
    };
    let Some(shown) = shown(fill, palette) else {
        return scheme("bg1");
    };
    let against = |name: &str| {
        let text: ResolvedColor = palette.resolve(&ColorRef::Scheme {
            name: name.into(),
            transform: ColorTransform::default(),
        });
        text.rgb.contrast_ratio(shown)
    };
    if against("tx1") > against("bg1") {
        scheme("tx1")
    } else {
        scheme("bg1")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_registry::node::object;

    fn srgb(hex: &str) -> Prop {
        object([("srgbClr", object([("val", hex.into())]))])
    }

    /// A master whose theme is the example theme of the catalog.
    fn master(clr_map: Option<Prop>) -> Node {
        let scheme = [
            ("dk1", "1A1A1A"),
            ("lt1", "FFFFFF"),
            ("dk2", "1F4E79"),
            ("lt2", "EDEFF2"),
            ("accent1", "1F4E79"),
            ("accent2", "ED7D31"),
            ("accent3", "A5A5A5"),
            ("accent4", "FFC000"),
            ("accent5", "5B9BD5"),
            ("accent6", "70AD47"),
            ("hlink", "0563C1"),
            ("folHlink", "954F72"),
        ];
        let colors = Prop::Object(
            scheme
                .into_iter()
                .map(|(k, v)| (k.to_string(), srgb(v)))
                .collect(),
        );
        let mut theme = Node::new("Theme");
        theme
            .props
            .insert("themeElements".into(), object([("clrScheme", colors)]));
        let mut master = Node::new("Master").child(theme);
        if let Some(map) = clr_map {
            master.props.insert("clrMap".into(), map);
        }
        master
    }

    /// A color map with the two backgrounds and the two texts in each other's place.
    fn swapped() -> Prop {
        object([
            ("bg1", "dk1".into()),
            ("tx1", "lt1".into()),
            ("bg2", "dk2".into()),
            ("tx2", "lt2".into()),
            ("accent1", "accent1".into()),
            ("accent2", "accent2".into()),
            ("accent3", "accent3".into()),
            ("accent4", "accent4".into()),
            ("accent5", "accent5".into()),
            ("accent6", "accent6".into()),
            ("hlink", "hlink".into()),
            ("folHlink", "folHlink".into()),
        ])
    }

    /// `node` with a theme override of its own that holds `elements`.
    fn with_override(node: Node, elements: Option<(&str, Prop)>) -> Node {
        let mut own = Node::new("ThemeOverride");
        own.props
            .extend(elements.map(|(name, value)| (name.to_string(), value)));
        node.child(own)
    }

    /// `node` with `clrMapOvr` stated as `value`.
    fn mapped(mut node: Node, value: Prop) -> Node {
        node.props.insert("clrMapOvr".into(), value);
        node
    }

    fn scheme(name: &str) -> Prop {
        object([("scheme", name.into())])
    }

    fn name_of(color: &Prop) -> &str {
        match color {
            Prop::Object(o) => match o.get("scheme") {
                Some(Prop::String(s)) => s,
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_dark_fill_takes_bg1_text_and_a_light_one_tx1() {
        let palette = of_master(&master(None)).expect("the theme reads");
        for (fill, text) in [
            ("accent1", "bg1"),
            ("accent2", "tx1"),
            ("accent3", "tx1"),
            ("accent4", "tx1"),
        ] {
            let chosen = text_on(&scheme(fill), Some(&palette));
            assert_eq!(name_of(&chosen), text, "{fill}");
        }
    }

    #[test]
    fn the_choice_is_the_higher_of_the_two_contrast_ratios() {
        let palette = of_master(&master(None)).expect("the theme reads");
        for hex in ["1F4E79", "ED7D31", "A5A5A5", "FFC000", "808080", "777777"] {
            let fill = Rgb::from_hex(hex).unwrap();
            let chosen = text_on(&Prop::String(format!("#{hex}")), Some(&palette));
            let (tx1, bg1) = (Rgb::new(0x1A, 0x1A, 0x1A), Rgb::new(0xFF, 0xFF, 0xFF));
            let wanted = if tx1.contrast_ratio(fill) > bg1.contrast_ratio(fill) {
                "tx1"
            } else {
                "bg1"
            };
            assert_eq!(name_of(&chosen), wanted, "{hex}");
        }
    }

    #[test]
    fn a_translucent_fill_is_judged_over_the_page() {
        let palette = of_master(&master(None)).expect("the theme reads");
        let fill = object([("scheme", "accent1".into()), ("alpha", "60%".into())]);
        // 60% of the dark blue over white is a mid blue that dark text stands out from.
        assert_eq!(name_of(&text_on(&fill, Some(&palette))), "tx1");
        assert_eq!(name_of(&text_on(&scheme("accent1"), Some(&palette))), "bg1");
    }

    #[test]
    fn a_color_map_that_swaps_the_ground_swaps_the_choice() {
        let palette = of_master(&master(Some(swapped()))).expect("the theme reads");
        // bg1 is the dark color here, so the light accent4 takes it.
        assert_eq!(name_of(&text_on(&scheme("accent4"), Some(&palette))), "bg1");
    }

    #[test]
    fn what_the_palette_does_not_give_keeps_bg1() {
        let palette = of_master(&master(None)).expect("the theme reads");
        let gradient = object([("gradient", object([("stops", Prop::List(Vec::new()))]))]);
        let unread = object([("scheme", "accent2".into()), ("satMod", "50%".into())]);
        for fill in [gradient, unread, Prop::String("none".into())] {
            assert_eq!(name_of(&text_on(&fill, Some(&palette))), "bg1", "{fill:?}");
        }
        assert_eq!(name_of(&text_on(&scheme("accent2"), None)), "bg1");
    }

    #[test]
    fn a_theme_color_with_transforms_gives_no_palette() {
        let mut m = master(None);
        let Some(Child::Node(theme)) = m.children.first_mut() else {
            panic!("the master holds its theme");
        };
        let Some(Prop::Object(elements)) = theme.props.get_mut("themeElements") else {
            panic!("the theme holds its elements");
        };
        let Some(Prop::Object(colors)) = elements.get_mut("clrScheme") else {
            panic!("the elements hold the scheme");
        };
        colors.insert(
            "accent2".into(),
            object([(
                "srgbClr",
                object([("val", "ED7D31".into()), ("lumMod", "50%".into())]),
            )]),
        );
        assert_eq!(of_master(&m), None);
    }

    #[test]
    fn a_slide_takes_the_palette_of_its_layouts_master() {
        let mut layout = Node::new("Layout");
        layout.props.insert("id".into(), "obj".into());
        let root = Node::new("Presentation").child(master(None).child(layout));
        let palettes = Palettes::of(&root);
        let mut slide = Node::new("Slide");
        slide.props.insert("layout".into(), "obj".into());
        assert!(palettes.of_slide(&slide).is_some());
        slide.props.insert("layout".into(), "missing".into());
        assert_eq!(palettes.of_slide(&slide), None);
        slide.props.insert("layout".into(), "obj".into());
        slide.props.insert("clrMapOvr".into(), object([]));
        assert_eq!(palettes.of_slide(&slide), None);
    }

    #[test]
    fn what_a_part_states_itself_stands_in_place_of_what_it_follows() {
        let palette = of_master(&master(None)).expect("the theme reads");
        let gray = |slot: &SchemeColorKey| (slot.as_str().to_string(), srgb("808080"));
        let grays = Prop::Object(SchemeColorKey::ALL.iter().map(gray).collect());
        let gray = Rgb::new(0x80, 0x80, 0x80);

        // The scheme and the map each by themselves.
        assert_eq!(overridden(palette, &Node::new("Slide")), Some(palette));
        let fonts = with_override(Node::new("Slide"), Some(("fontScheme", object([]))));
        assert_eq!(overridden(palette, &fonts), Some(palette));
        let colors = with_override(Node::new("Slide"), Some(("clrScheme", grays)));
        let own = overridden(palette, &colors).expect("the scheme reads");
        assert_eq!((own.scheme.accent2, own.map), (gray, palette.map));
        let map = object([("overrideClrMapping", swapped())]);
        let own = overridden(palette, &mapped(Node::new("Slide"), map.clone()));
        let own = own.expect("the map reads");
        assert_eq!(
            (own.scheme, own.map.bg1),
            (palette.scheme, SchemeColorKey::Dk1)
        );
        let both = overridden(palette, &mapped(colors, map)).expect("both read");
        assert_eq!((both.scheme.dk1, both.map.bg1), (gray, SchemeColorKey::Dk1));

        // `masterClrMapping` keeps the map the part follows, and a chart states its map itself.
        let kept = mapped(
            Node::new("Slide"),
            object([("masterClrMapping", Prop::Bool(true))]),
        );
        assert_eq!(overridden(own, &kept), Some(own));
        let chart = overridden(palette, &mapped(Node::new("Chart"), swapped()));
        assert_eq!(chart, Some(own));

        // Nothing is told of what is not twelve plain values.
        let partial = object([("dk1", srgb("808080"))]);
        let partial = with_override(Node::new("Slide"), Some(("clrScheme", partial)));
        assert_eq!(overridden(palette, &partial), None);
        let unread = object([("overrideClrMapping", Prop::Bool(true))]);
        assert_eq!(
            overridden(palette, &mapped(Node::new("Slide"), unread)),
            None
        );
    }

    #[test]
    fn a_slide_takes_what_its_layout_and_the_slide_itself_state() {
        let grays = |hex: &str| {
            let slots = SchemeColorKey::ALL.iter();
            Prop::Object(
                slots
                    .map(|slot| (slot.as_str().to_string(), srgb(hex)))
                    .collect(),
            )
        };
        let mut layout = Node::new("Layout");
        layout.props.insert("id".into(), "own".into());
        let layout = with_override(layout, Some(("clrScheme", grays("808080"))));
        let layout = mapped(layout, object([("overrideClrMapping", swapped())]));
        let palettes = Palettes::of(&Node::new("Presentation").child(master(None).child(layout)));
        let mut slide = Node::new("Slide");
        slide.props.insert("layout".into(), "own".into());
        let of_layout = palettes.of_slide(&slide).expect("the layout's colors");
        assert_eq!(of_layout.scheme.accent1, Rgb::new(0x80, 0x80, 0x80));
        assert_eq!(of_layout.map.bg1, SchemeColorKey::Dk1);
        let slide = with_override(slide, Some(("clrScheme", grays("404040"))));
        let of_slide = palettes.of_slide(&slide).expect("the slide's colors");
        assert_eq!(of_slide.scheme.accent1, Rgb::new(0x40, 0x40, 0x40));
        assert_eq!(of_slide.map.bg1, SchemeColorKey::Dk1);
    }
}
