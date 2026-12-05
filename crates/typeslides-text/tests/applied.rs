//! Effective values turned into the font crate's text, on decks written as XML parts.

use std::sync::Arc;
use typecore_font::text_model::{
    AutoFit, AutoNumScheme, BulletType, HyperlinkAction, ParagraphAlignment, SpacingValue,
    TextBody, UnderlineType,
};

use typecore_model::assets::{AssetId, AssetSource, Assets};
use typecore_model::relationship::{ProductTarget, RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_text::applied::{TextError, script_fonts};
use typecore_units::{Emu, HundredthPt, Pt};
use typeslides_model::deck::{Deck, Layout, Master, SLIDE_RELATIONSHIP, Slide};
use typeslides_model::read_part;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_text::applied::shape_text_body;

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;

const FONTS: &str = r#"<a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Hang" typeface="Malgun Gothic"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Hang" typeface="Malgun Gothic"/><a:font script="Jpan" typeface="Yu Gothic"/></a:minorFont>"#;

fn tree(shapes: &str) -> String {
    format!(
        r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>"#
    )
}

fn sp(ph: &str, body: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr/><p:txBody>{body}</p:txBody></p:sp>"#
    )
}

fn deck(
    master: &str,
    tx_styles: &str,
    layout: &str,
    slide: &str,
    slide_rels: Vec<Relationship>,
) -> Deck {
    let part = |root: &str, inner: String| format!("<{root} {NS}>{inner}</{root}>");
    let master: p::SlideMaster = read_part(
        part(
            "p:sldMaster",
            format!("{}<p:txStyles>{tx_styles}</p:txStyles>", tree(master)),
        )
        .as_bytes(),
    )
    .unwrap();
    let layout: p::SlideLayout = read_part(part("p:sldLayout", tree(layout)).as_bytes()).unwrap();
    let slide: p::Slide = read_part(part("p:sld", tree(slide)).as_bytes()).unwrap();
    let theme: a::OfficeStyleSheet = read_part(
        format!(r#"<a:theme {NS} name="t"><a:themeElements><a:fontScheme name="f">{FONTS}</a:fontScheme></a:themeElements></a:theme>"#).as_bytes(),
    )
    .unwrap();
    let mut assets = std::collections::BTreeMap::new();
    assets.insert("media/dot.png".to_owned(), vec![0x89, b'P', b'N', b'G']);
    Deck {
        masters: vec![Master {
            key: "m".into(),
            master,
            theme,
            layouts: vec![Layout {
                key: "l".into(),
                layout,
                ..Layout::default()
            }],
            ..Master::default()
        }],
        slides: vec![Slide::shared(Slide {
            key: "intro".into(),
            layout: "l".into(),
            slide,
            rels: slide_rels,
            ..Slide::default()
        })],
        assets: assets.into_iter().collect(),
        ..Deck::default()
    }
}

fn converted(deck: &Deck) -> Result<TextBody, TextError> {
    let scope = Scope::slide(deck, 0).unwrap();
    let tree = deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap();
    let p::GroupShapeChoiceChoice::Sp(shape) = &tree.choice[0] else {
        panic!("the slide's first child is a shape")
    };
    shape_text_body(&scope, shape).map(|b| b.expect("the shape has a text body"))
}

const BODY_PH: &str = r#"<p:ph type="body" idx="1"/>"#;

#[test]
fn inherited_values_arrive_in_the_font_crates_units() {
    let master = sp(
        BODY_PH,
        r#"<a:bodyPr lIns="0" rot="5400000"><a:normAutofit fontScale="62500" lnSpcReduction="20000"/></a:bodyPr><a:lstStyle><a:lvl1pPr marL="342900" indent="-342900" algn="ctr"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:spcBef><a:spcPts val="1000"/></a:spcBef><a:buSzPct val="80000"/><a:buChar char="•"/><a:defRPr sz="2800" spc="-50" baseline="30000" kern="1200"/></a:lvl1pPr></a:lstStyle><a:p/>"#,
    );
    let layout = sp(BODY_PH, "<a:bodyPr/><a:lstStyle/><a:p/>");
    let slide = sp(
        BODY_PH,
        "<a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>x</a:t></a:r></a:p>",
    );
    let body = converted(&deck(&master, "", &layout, &slide, vec![])).unwrap();

    let bp = &body.body_properties;
    assert_eq!(bp.margin_left, Emu::new(0));
    assert_eq!(bp.margin_top, Emu::new(45_720));
    assert_eq!(bp.auto_fit, AutoFit::NormAutofit);
    assert_eq!((bp.font_scale, bp.ln_spc_reduction), (0.625, 0.2));
    assert_eq!(bp.rotation, 90.0);

    let para = &body.paragraphs[0].properties;
    assert_eq!(para.alignment, Some(ParagraphAlignment::Ctr));
    assert_eq!(
        (para.margin_left, para.indent),
        (Some(Emu::new(342_900)), Some(Emu::new(-342_900)))
    );
    assert_eq!(para.line_spacing, Some(90_000.0));
    assert_eq!(
        para.space_before,
        Some(SpacingValue::Pts {
            value: HundredthPt::new(1000)
        })
    );
    assert_eq!(para.bullet, Some(BulletType::Char { char: "•".into() }));
    assert_eq!(para.bullet_size_pct, Some(80_000.0));

    let run = &body.paragraphs[0].runs[0].properties;
    // A raised run is set at two thirds of the size it states.
    assert_eq!(run.font_size, Some(Pt::new(28.0 * (2.0 / 3.0))));
    assert_eq!(run.char_spacing, Some(HundredthPt::new(-50)));
    assert_eq!(run.baseline, 30.0);
    assert_eq!(run.kern, Some(HundredthPt::new(1200)));
    assert_eq!(run.font_family.as_deref(), Some("Calibri"));
}

#[test]
fn an_empty_theme_east_asian_slot_leaves_the_run_to_the_script_fonts() {
    let slide = sp(
        "",
        r#"<a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="ko-KR"><a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/></a:rPr><a:t>한국어</a:t></a:r></a:p>"#,
    );
    let deck = deck("", "", "", &slide, vec![]);
    let body = converted(&deck).unwrap();
    let run = &body.paragraphs[0].runs[0].properties;
    assert_eq!(run.font_family.as_deref(), Some("Calibri"));
    assert_eq!(run.font_family_ea, None);
    let scripts = script_fonts(&Scope::slide(&deck, 0).unwrap().theme());
    // CJK equality: every script the theme declares is kept.
    assert_eq!(scripts.hang_fallback(), Some("Malgun Gothic"));
    assert_eq!(scripts.jpan_fallback(), Some("Yu Gothic"));
}

#[test]
fn breaks_fields_and_equations_become_runs_and_every_paragraph_has_an_end_mark() {
    let slide = sp(
        "",
        r#"<a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>a</a:t></a:r><a:br><a:rPr sz="1000"/></a:br><a:fld id="{00000000-0000-0000-0000-000000000001}" type="slidenum"><a:t>1</a:t></a:fld><a14:m><m:oMathPara><m:oMath><m:r><a:rPr sz="3200"/><m:t>x</m:t></m:r></m:oMath></m:oMathPara></a14:m><a:endParaRPr sz="2000"/></a:p>"#,
    );
    let body = converted(&deck("", "", "", &slide, vec![])).unwrap();
    let runs = &body.paragraphs[0].runs;
    assert_eq!(runs.len(), 4);
    assert_eq!(runs[1].text, "\n");
    assert_eq!(runs[1].properties.font_size, Some(Pt::new(10.0)));
    assert_eq!(
        (runs[2].text.as_str(), runs[2].field_type.as_deref()),
        ("1", Some("slidenum"))
    );
    assert!(
        runs[3]
            .properties
            .math
            .as_deref()
            .is_some_and(|m| m.contains("oMath"))
    );
    assert_eq!(runs[3].properties.font_size, Some(Pt::new(32.0)));
    let end = body.paragraphs[0].end_para_run_properties.as_ref().unwrap();
    assert_eq!(end.font_size, Some(Pt::new(20.0)));
}

#[test]
fn every_numbering_scheme_reaches_the_font_crate_by_its_own_name() {
    let scheme_of = |token: &str| {
        let body = format!(
            r#"<a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:buAutoNum type="{token}"/></a:pPr><a:r><a:rPr lang="en-US"/><a:t>x</a:t></a:r></a:p>"#
        );
        let text = converted(&deck("", "", "", &sp("", &body), vec![])).unwrap();
        match text.paragraphs[0].properties.bullet.clone() {
            Some(BulletType::AutoNum { scheme, .. }) => scheme,
            other => panic!("{token}: {other:?}"),
        }
    };
    assert_eq!(scheme_of("thaiNumPeriod"), AutoNumScheme::ThaiNumPeriod);
    assert_eq!(scheme_of("hebrew2Minus"), AutoNumScheme::Hebrew2Minus);
    assert_eq!(scheme_of("ea1JpnKorPlain"), AutoNumScheme::Ea1JpnKorPlain);
    assert_eq!(
        scheme_of("hindiAlpha1Period"),
        AutoNumScheme::HindiAlpha1Period
    );
}

/// An automatic number takes no `buFont`, and a character bullet keeps it, as PowerPoint
/// 16.113.4 for Mac drew them (`testing/powerpoint-probes/vrt-variants`, `bullet-font`).
#[test]
fn an_automatic_number_is_drawn_in_the_runs_face_whatever_bu_font_names() {
    let body = |bullet: &str, font: &str| {
        format!(
            r#"<a:bodyPr/><a:lstStyle/><a:p><a:pPr marL="180975" indent="-180975"><a:buFont typeface="{font}"/>{bullet}</a:pPr><a:r><a:rPr lang="en-US"><a:latin typeface="Arial"/></a:rPr><a:t>x</a:t></a:r></a:p>"#
        )
    };
    let font_of = |bullet: &str, font: &str| {
        let text = converted(&deck("", "", "", &sp("", &body(bullet, font)), vec![])).unwrap();
        text.paragraphs[0].properties.bullet_font.clone()
    };
    let number = r#"<a:buAutoNum type="arabicPeriod" startAt="9"/>"#;
    let character = r#"<a:buChar char="o"/>"#;
    for font in ["+mj-lt", "+mn-lt", "Courier New"] {
        assert_eq!(font_of(number, font), None, "{font}");
    }
    assert_eq!(
        font_of(character, "Courier New").as_deref(),
        Some("Courier New")
    );
    assert_eq!(
        font_of(character, "+mj-lt").as_deref(),
        Some("Calibri Light")
    );
}

#[test]
fn a_picture_bullet_reads_its_bytes_through_the_part_that_states_it() {
    let bullet = r#"<a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:buBlip><a:blip r:embed="rIdB"/></a:buBlip></a:pPr><a:r><a:t>x</a:t></a:r></a:p>"#;
    let rel = Relationship {
        id: "rIdB".into(),
        kind: RelKind::Image,
        target: RelTarget::Asset("media/dot.png".into()),
    };
    let body = converted(&deck("", "", "", &sp("", bullet), vec![rel])).unwrap();
    assert_eq!(
        body.paragraphs[0].properties.bullet,
        Some(BulletType::Picture {
            bytes: vec![0x89, b'P', b'N', b'G'],
            mime: "image/png".into()
        })
    );
    assert_eq!(
        converted(&deck("", "", "", &sp("", bullet), vec![])).unwrap_err(),
        TextError::MissingRelationship { id: "rIdB".into() }
    );
}

/// The file a picture bullet names is read again from where the deck holds it when its bytes
/// are not resident: a deck opened from a folder or a package holds its files released until
/// something draws them.
#[test]
fn a_picture_bullet_reads_a_file_the_deck_holds_released() {
    struct Folder;
    impl AssetSource for Folder {
        fn read(&self, path: &str) -> Result<Vec<u8>, String> {
            (path == "dot.png")
                .then(|| vec![0x89, b'P', b'N', b'G'])
                .ok_or_else(|| format!("no file {path}"))
        }
    }
    let bullet = r#"<a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:buBlip><a:blip r:embed="rIdB"/></a:buBlip></a:pPr><a:r><a:t>x</a:t></a:r></a:p>"#;
    let rel = Relationship {
        id: "rIdB".into(),
        kind: RelKind::Image,
        target: RelTarget::Asset("media/dot.png".into()),
    };
    let mut held = deck("", "", "", &sp("", bullet), vec![rel]);
    let bytes = vec![0x89, b'P', b'N', b'G'];
    let mut released = Assets::new();
    released.insert_released(
        "media/dot.png".into(),
        AssetId::of(&bytes),
        bytes.len(),
        Arc::new(Folder),
        "dot.png".into(),
    );
    held.assets = released;
    assert!(held.assets.get("media/dot.png").is_none());
    let body = converted(&held).unwrap();
    assert_eq!(
        body.paragraphs[0].properties.bullet,
        Some(BulletType::Picture {
            bytes,
            mime: "image/png".into()
        })
    );
}

#[test]
fn a_slide_jump_takes_the_target_slides_place_in_the_deck() {
    let slide = sp(
        "",
        r#"<a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr><a:hlinkClick r:id="rIdL" action="ppaction://hlinksldjump" tooltip="back"/></a:rPr><a:t>x</a:t></a:r></a:p>"#,
    );
    let rel = Relationship {
        id: "rIdL".into(),
        kind: SLIDE_RELATIONSHIP,
        target: RelTarget::Product(ProductTarget::Unit("intro".into())),
    };
    let body = converted(&deck("", "", "", &slide, vec![rel])).unwrap();
    let link = body.paragraphs[0].runs[0]
        .properties
        .hyperlink
        .clone()
        .unwrap();
    assert_eq!(link.action, Some(HyperlinkAction::Slide(1)));
    assert_eq!(
        (link.url.as_str(), link.tooltip.as_deref()),
        ("intro", Some("back"))
    );
}

#[test]
fn a_custom_show_and_the_last_slide_viewed_are_show_moves() {
    let run = |action: &str| {
        let slide = sp(
            "",
            &format!(
                r#"<a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr><a:hlinkClick r:id="" action="{action}"/></a:rPr><a:t>x</a:t></a:r></a:p>"#
            ),
        );
        let body = converted(&deck("", "", "", &slide, vec![])).unwrap();
        body.paragraphs[0].runs[0]
            .properties
            .hyperlink
            .clone()
            .and_then(|l| l.action)
    };
    assert_eq!(
        run("ppaction://customshow?id=2&amp;return=true"),
        Some(HyperlinkAction::CustomShow { id: 2, back: true })
    );
    assert_eq!(
        run("ppaction://customshow?id=0"),
        Some(HyperlinkAction::CustomShow { id: 0, back: false })
    );
    assert_eq!(
        run("ppaction://hlinkshowjump?jump=lastslideviewed"),
        Some(HyperlinkAction::LastSlideViewed)
    );
    assert_eq!(
        run("ppaction://hlinksldjump?num=3"),
        Some(HyperlinkAction::Slide(3))
    );
}

#[test]
fn a_linked_run_is_underlined_once_whatever_underline_it_states() {
    let slide = sp(
        "",
        r#"<a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr><a:hlinkClick r:id="rIdL"/></a:rPr><a:t>x</a:t></a:r><a:r><a:rPr u="dbl"><a:hlinkClick r:id="rIdL"/></a:rPr><a:t>y</a:t></a:r><a:r><a:rPr u="none"><a:hlinkMouseOver r:id="rIdL"/></a:rPr><a:t>w</a:t></a:r><a:r><a:rPr/><a:t>z</a:t></a:r></a:p>"#,
    );
    let rel = Relationship {
        id: "rIdL".into(),
        kind: RelKind::Hyperlink,
        target: RelTarget::External("https://example.com/".into()),
    };
    let body = converted(&deck("", "", "", &slide, vec![rel])).unwrap();
    let underlines: Vec<_> = body.paragraphs[0]
        .runs
        .iter()
        .map(|r| r.properties.underline)
        .collect();
    assert_eq!(
        underlines,
        vec![
            Some(UnderlineType::Single),
            Some(UnderlineType::Single),
            Some(UnderlineType::Single),
            None
        ]
    );
}
