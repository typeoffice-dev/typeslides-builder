//! Extension elements PowerPoint writes where the Open XML SDK descriptions place or name them
//! wrongly, read into typed fields and written back as read.

use typecore_model::schema::{a, am3d, c};
use typecore_ooxml::{Element, Unknown, read_fragment, write_fragment};
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;

const P: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const P16: &str = r#"xmlns:p16="http://schemas.microsoft.com/office/powerpoint/2015/main""#;
const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart""#;
const C16R3: &str = r#"xmlns:c16r3="http://schemas.microsoft.com/office/drawing/2017/03/chart""#;

/// A design element flag in the extension list of `p:nvPr` ([MS-PPTX] 2.2.17, 2.5.3.1), as
/// zenodo/11083521 writes it.
#[test]
fn a_design_element_flag_reads_typed_in_its_drawing_properties_extension() {
    let xml = format!(
        r#"<p:ext {P} uri="{{386F3935-93C4-4BCD-93E2-E3B085C9AB24}}"><p16:designElem {P16} val="1"/></p:ext>"#
    );
    let ext: p::ApplicationNonVisualDrawingPropsExtension = read_fragment(xml.as_bytes()).unwrap();
    assert_eq!(ext.design_elem.as_ref().and_then(|d| d.val), Some(true));
    assert_eq!(ext.unknown, Unknown::default());
    let back: p::ApplicationNonVisualDrawingPropsExtension =
        read_fragment(write_fragment(&ext, "p:ext").as_bytes()).unwrap();
    assert_eq!(back, ext);
}

/// A chart's data display options in the extension list of `c:chart` ([MS-ODRAWXML] 2.33), with
/// the unqualified `val` PowerPoint writes, as shapecrawler/009_table writes them.
#[test]
fn data_display_options_read_typed_in_a_charts_extension() {
    let xml = format!(
        r#"<c:extLst {C}><c:ext uri="{{56B9EC1D-385E-4148-901F-78D8002777C0}}" {C16R3}><c16r3:dataDisplayOptions16><c16r3:dispNaAsBlank val="1"/></c16r3:dataDisplayOptions16></c:ext></c:extLst>"#
    );
    let list: c::ChartExtensionList = read_fragment(xml.as_bytes()).unwrap();
    let options = match list.ext[0].content.as_slice() {
        [c::ExtensionContentChoice::DataDisplayOptions16(o)] => o,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        options.disp_na_as_blank.as_ref().and_then(|b| b.val),
        Some(true)
    );
    let mut opaque = Vec::new();
    list.walk(&mut |owner, unknown| {
        if *unknown != Unknown::default() {
            opaque.push(owner);
        }
    });
    assert!(opaque.is_empty(), "{opaque:?}");
    let back: c::ChartExtensionList =
        read_fragment(write_fragment(&list, "c:extLst").as_bytes()).unwrap();
    assert_eq!(back, list);
}

const A: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const AM3D: &str = r#"xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d""#;
const A3DANIM: &str =
    r#"xmlns:a3danim="http://schemas.microsoft.com/office/drawing/2018/animation/model3d""#;

/// A 3D model's embedded animation and poster frame in `a:ext` children of `am3d:extLst`
/// ([MS-ODRAWXML] 5.29 types the list `a:CT_OfficeArtExtensionList`), as PowerPoint 16.114 wrote
/// them for a model inserted from its online library.
#[test]
fn a_models_animation_reads_typed_in_its_office_art_extensions() {
    let xml = format!(
        r#"<am3d:extLst {AM3D} {A}><a:ext uri="{{9A65AA19-BECB-4387-8358-8AD5134E1D82}}"><a3danim:embedAnim {A3DANIM} animId="0"><a3danim:animPr length="12033" count="indefinite"/></a3danim:embedAnim></a:ext><a:ext uri="{{E9DE012E-A134-456F-84FE-255F9AAD75C6}}"><a3danim:posterFrame {A3DANIM} animId="0"/></a:ext></am3d:extLst>"#
    );
    let list: a::OfficeArtExtensionList = read_fragment(xml.as_bytes()).unwrap();
    let kinds: Vec<&str> = list
        .ext
        .iter()
        .flat_map(|e| &e.content)
        .map(|c| match c {
            a::OfficeArtExtensionContentChoice::EmbedAnim(a) => {
                assert_eq!(a.anim_id, Some(0));
                "embedAnim"
            }
            a::OfficeArtExtensionContentChoice::PosterFrame(_) => "posterFrame",
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["embedAnim", "posterFrame"]);
    let model: am3d::Model3D = read_fragment(
        format!(r#"<am3d:model3d {AM3D} {A}>{}</am3d:model3d>"#, &xml[..])
            .replace(&format!("<am3d:extLst {AM3D} {A}>"), "<am3d:extLst>")
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(model.ext_lst.as_deref().map(|l| l.ext.len()), Some(2));
}

const P1710: &str = r#"xmlns:p1710="http://schemas.microsoft.com/office/powerpoint/2017/10/main""#;

/// The read-only recommendation in the presentation properties' extension list, as PowerPoint
/// 16.114 writes it for 「항상 읽기 전용으로 열기」.
#[test]
fn a_read_only_recommendation_reads_typed_in_the_presentation_properties() {
    let xml = format!(
        r#"<p:presentationPr {P}><p:extLst><p:ext uri="{{1BD7E111-0CB8-44D6-8891-C1BB2F81B7CC}}"><p1710:readonlyRecommended {P1710} val="1"/></p:ext></p:extLst></p:presentationPr>"#
    );
    let props: p::PresentationProperties = read_fragment(xml.as_bytes()).unwrap();
    let ext = &props.ext_lst.as_ref().unwrap().ext[0];
    assert_eq!(
        ext.readonly_recommended.as_ref().and_then(|r| r.val),
        Some(true)
    );
    assert_eq!(ext.unknown, Unknown::default());
    let deck = Deck {
        presentation_properties: Some(props.clone()),
        ..Default::default()
    };
    assert!(deck.readonly_recommended());
    let back: p::PresentationProperties =
        read_fragment(write_fragment(&props, "p:presentationPr").as_bytes()).unwrap();
    assert_eq!(back, props);
}
