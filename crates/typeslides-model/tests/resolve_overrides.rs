//! The theme a page draws with under theme overrides, and the files the values it takes refer to.
//! Measured in PowerPoint 16.114 (`testing/powerpoint-probes/theme-overrides`).

use crate::common;

use common::*;
use std::sync::Arc;
use typecore_model::parts::ThemeOverride;
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::resolve::{Source, Theme};
use typecore_model::schema::a;
use typeslides_model::deck::{Deck, Notes, NotesMaster};
use typeslides_model::resolve::{Placed, Scope, stage};

const COLORS: &str = "clrScheme";
const FONTS: &str = "fontScheme";
const FORMATS: &str = "fmtScheme";

/// The relationship that leads to the picture `of`.
fn picture(of: &str) -> Vec<Relationship> {
    vec![Relationship {
        id: "rId1".into(),
        kind: RelKind::Image,
        target: RelTarget::Asset(format!("media/{of}.png")),
    }]
}

/// An override named `of` that states the schemes `schemes`, each under that name, with a picture
/// of its own.
fn stating(of: &str, schemes: &[&str]) -> ThemeOverride {
    let stated: String = schemes
        .iter()
        .map(|scheme| format!(r#"<a:{scheme} name="{of}"/>"#))
        .collect();
    let a = "http://schemas.openxmlformats.org/drawingml/2006/main";
    let xml = format!(r#"<a:themeOverride xmlns:a="{a}">{stated}</a:themeOverride>"#);
    ThemeOverride {
        styles: typeslides_model::read_part(xml.as_bytes()).expect("the override parses"),
        rels: picture(of),
    }
}

/// A deck whose master's theme states the three schemes, each named `f` or `c`, with a picture of
/// the master's theme.
fn deck() -> Deck {
    let mut deck = Fixture {
        clr_scheme: Some(String::new()),
        fmt_scheme: Some(String::new()),
        ..Fixture::default()
    }
    .deck();
    deck.masters[0].theme_rels = picture("theme");
    deck
}

/// The names of the color, the font and the format scheme of `theme`, and the picture its
/// relationship leads to.
fn names<'a>(theme: &Theme<'a>) -> [Option<&'a str>; 4] {
    let file = theme.format_rels.first().map(|rel| match &rel.target {
        RelTarget::Asset(path) => path.as_str(),
        other => panic!("a file: {other:?}"),
    });
    [
        theme.colors.and_then(|s| s.name.as_deref()),
        theme.fonts.and_then(|s| s.name.as_deref()),
        theme.formats.and_then(|s| s.name.as_deref()),
        file,
    ]
}

#[test]
fn each_scheme_comes_from_the_nearest_override_that_states_it() {
    let mut deck = deck();
    let own = |name: Option<&str>| name.map(str::to_string);
    let slide = |deck: &Deck| names(&Scope::slide(deck, 0).unwrap().theme()).map(own);
    let of = |names: [&str; 4]| names.map(|name| Some(name.to_string()));
    assert_eq!(slide(&deck), of(["c", "f", "f", "media/theme.png"]));

    deck.masters[0].layouts[0].theme_override = Some(stating("layout", &[FONTS, FORMATS]));
    assert_eq!(
        slide(&deck),
        of(["c", "layout", "layout", "media/layout.png"])
    );

    // The slide's override states no formats, so its picture is not the formats'.
    Arc::make_mut(&mut deck.slides[0]).theme_override = Some(stating("slide", &[COLORS, FONTS]));
    assert_eq!(
        slide(&deck),
        of(["slide", "slide", "layout", "media/layout.png"])
    );

    Arc::make_mut(&mut deck.slides[0]).theme_override = Some(stating("slide", &[FORMATS]));
    assert_eq!(
        slide(&deck),
        of(["c", "layout", "slide", "media/slide.png"])
    );
}

/// What a layout and a master show on a slide is drawn in the slide's theme, and its files are
/// those of the part that states it.
#[test]
fn elements_drawn_in_the_theme_of_a_page_keep_their_own_files() {
    let mut deck = deck();
    deck.masters[0].rels = picture("of the master");
    deck.masters[0].layouts[0].rels = picture("of the layout");
    deck.masters[0].layouts[0].theme_override = Some(stating("layout", &[FONTS]));
    Arc::make_mut(&mut deck.slides[0]).theme_override =
        Some(stating("slide", &[COLORS, FONTS, FORMATS]));
    let slide = Scope::slide(&deck, 0).unwrap();
    let layout = Scope::layout(&deck, 0, 0).unwrap();
    let master = Scope::master(&deck, 0).unwrap();
    assert_eq!(names(&layout.theme())[1], Some("layout"));
    assert_eq!(names(&master.theme())[1], Some("f"));

    for (shown, own) in [
        (slide.layout_under().unwrap(), "of the layout"),
        (slide.master_under(), "of the master"),
    ] {
        assert_eq!(
            names(&shown.theme()),
            ["slide", "slide", "slide", "media/slide.png"].map(Some)
        );
        assert_eq!(shown.font_scheme(), slide.font_scheme());
        assert_eq!(shown.rels(Source::Own), picture(own));
        assert_eq!(shown.rels(Source::Theme("m")), picture("slide"));
    }

    // A layout's page shows its master's shapes in the layout's theme, and no other layout's.
    assert_eq!(names(&layout.master_under().theme())[1], Some("layout"));
    assert!(layout.layout_under().is_none());
}

/// The placeholders a layout shows on a slide inherit from its master as on the layout's page.
#[test]
fn a_layout_shown_on_a_slide_inherits_from_its_master() {
    const TITLE: &str = r#"<p:ph type="title"/>"#;
    const PLACE: &str = r#"<a:xfrm><a:off x="10" y="20"/><a:ext cx="30" cy="40"/></a:xfrm>"#;
    let deck = Fixture {
        master: sp(2, TITLE, PLACE, None),
        layout: sp(2, TITLE, "", None),
        ..Fixture::default()
    }
    .deck();
    let tree = deck.masters[0].layouts[0].layout.c_sld.as_deref();
    let shapes = shapes_in(tree.and_then(|c| c.sp_tree.as_deref()).unwrap());
    let title = Placed::Shape(shapes[0]);
    let of_page = Scope::layout(&deck, 0, 0).unwrap().transform(title);
    let of_slide = Scope::slide(&deck, 0).unwrap().layout_under().unwrap();
    assert!(
        of_page.is_some(),
        "the title stands where the master's does"
    );
    assert_eq!(of_slide.transform(title), of_page);
}

/// A notes page may relate a theme override as a slide does (ECMA-376 Part 1, 14.2.8).
#[test]
fn a_notes_page_draws_in_its_own_override() {
    let mut deck = deck();
    deck.notes_master = Some(NotesMaster {
        theme: deck.masters[0].theme.clone(),
        theme_rels: picture("notes"),
        ..NotesMaster::default()
    });
    Arc::make_mut(&mut deck.slides[0]).notes = Some(Notes {
        theme_override: Some(stating("page", &[FONTS])),
        ..Notes::default()
    });
    let theme = Scope::notes(&deck, 0).unwrap().theme();
    assert_eq!(
        names(&theme),
        ["c", "page", "f", "media/notes.png"].map(Some)
    );
}

#[test]
fn a_value_refers_to_the_files_of_the_part_that_states_it() {
    let mut deck = deck();
    deck.masters[0].rels = picture("of the master");
    deck.masters[0].layouts[0].rels = picture("of the layout");
    deck.table_styles_rels = picture("of the styles");
    Arc::make_mut(&mut deck.slides[0]).rels = picture("of the slide");
    let scope = Scope::slide(&deck, 0).unwrap();
    for (source, of) in [
        (Source::Own, "of the slide"),
        (Source::Group, "of the slide"),
        (stage::layout("l"), "of the layout"),
        (stage::master("m"), "of the master"),
        (Source::TableStyle, "of the styles"),
        (Source::Theme("m"), "theme"),
    ] {
        assert_eq!(scope.rels(source), picture(of), "{source:?}");
    }
}

/// The pictures of a style the deck lists are the list's, those of one a table holds itself are the
/// slide's, and a built-in style has none.
#[test]
fn a_table_style_refers_to_the_files_of_the_part_that_holds_it() {
    const ID: &str = "{11111111-2222-3333-4444-555555555555}";
    const BUILT_IN: &str = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";
    let mut deck = deck();
    deck.table_styles_rels = picture("of the styles");
    Arc::make_mut(&mut deck.slides[0]).rels = picture("of the slide");
    let style = |id: &str| a::TableStyle {
        style_id: Some(id.into()),
        ..a::TableStyle::default()
    };
    deck.table_styles = Some(a::TableStyleList {
        tbl_style: vec![style(ID)],
        ..a::TableStyleList::default()
    });
    let scope = Scope::slide(&deck, 0).unwrap();
    type Named = a::TablePropertiesChoice3Choice;
    let table = |named: Named| a::Table {
        tbl_pr: Some(Box::new(a::TableProperties {
            choice_3: Some(named),
            ..a::TableProperties::default()
        })),
        ..a::Table::default()
    };
    for (named, files) in [
        (Named::TableStyleId(ID.into()), picture("of the styles")),
        (
            Named::TableStyle(Box::new(style(ID))),
            picture("of the slide"),
        ),
        (Named::TableStyleId(BUILT_IN.into()), Vec::new()),
    ] {
        let table = table(named);
        let held = scope.table_style_of(&table).expect("a style");
        assert_eq!(held.rels, files, "{:?}", held.style.style_id);
    }
    let unknown = table(Named::TableStyleId("{0}".into()));
    assert!(scope.table_style_of(&unknown).is_none());
}
