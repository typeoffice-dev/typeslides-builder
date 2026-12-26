//! The links of a slide in what is written of it: an address is one in the SVG and in the PDF, and
//! one that runs code is in neither, the slide written without it.

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typeslides_model::deck::Slide;
use typeslides_render::slide_fragment;

use crate::Frame;
use crate::tests::{deck, rest, slide_xml};

/// A GIF of one red pixel.
const DOT: &[u8] =
    b"GIF89a\x01\0\x01\0\x80\0\0\xff\0\0\xff\xff\xff,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;";

/// A slide of a shape, a picture and a table, each with a link for a press and one for the
/// pointer, all to `url`.
fn linked(url: &str) -> Frame {
    let links = r#"<a:hlinkClick r:id="rIdL"/><a:hlinkHover r:id="rIdL"/>"#;
    let xfrm = |x: u32| format!(r#"<a:off x="{x}" y="0"/><a:ext cx="1270000" cy="635000"/>"#);
    let shape = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="shape">{links}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>{}</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></p:spPr></p:sp>"#,
        xfrm(0)
    );
    let picture = format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="3" name="picture">{links}</p:cNvPr><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm>{}</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
        xfrm(2_540_000)
    );
    let table = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="table">{links}</p:cNvPr><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm>{}</p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblGrid><a:gridCol w="1270000"/></a:tblGrid><a:tr h="635000"><a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody><a:tcPr><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:tcPr></a:tc></a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#,
        xfrm(5_080_000)
    );
    let mut deck = deck(&[slide_xml(
        &[shape, picture, table].concat(),
        "FFFFFF",
        "",
        "",
    )]);
    deck.assets = [("ppt/media/dot.gif".to_owned(), DOT.to_vec())]
        .into_iter()
        .collect();
    let mut slide = Slide::clone(&deck.slides[0]);
    slide.rels.extend([
        Relationship {
            id: "rIdL".to_owned(),
            kind: RelKind::Hyperlink,
            target: RelTarget::External(url.to_owned()),
        },
        Relationship {
            id: "rIdP".to_owned(),
            kind: RelKind::Image,
            target: RelTarget::Asset("ppt/media/dot.gif".into()),
        },
    ]);
    deck.slides[0] = Slide::shared(slide);
    rest(&deck, 0)
}

/// How many links the SVG and the PDF of `frame` hold.
fn written(frame: &Frame) -> (usize, usize) {
    let svg = typecore_svg::write_svg(&frame.list, &frame.faces, &slide_fragment).expect("an SVG");
    let pdf = typecore_pdf::export(
        &[typecore_pdf::PdfPage::new(&frame.list, &frame.faces)],
        &Default::default(),
    )
    .expect("a PDF");
    let uri = b"/S /URI";
    (
        svg.matches("<a href=").count(),
        pdf.pdf.windows(uri.len()).filter(|w| w == uri).count(),
    )
}

#[test]
fn a_slide_whose_links_run_code_is_written_without_them() {
    assert_eq!(written(&linked("https://example.com/?a=1&b=2")), (3, 3));
    for url in [
        "javascript:alert(1)",
        " VBScript:x",
        "data:text/html,<script>x</script>",
    ] {
        assert_eq!(written(&linked(url)), (0, 0), "{url}");
    }
}
