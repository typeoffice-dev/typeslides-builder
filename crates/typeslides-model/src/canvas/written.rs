//! Presentation elements as the elements of a locked canvas that mirror them: the reverse of
//! [`elements`](super::elements), for what a copy writes
//! (`testing/powerpoint-probes/clipboard`).

use crate::schema::{p, p14};
use typecore_model::schema::{a, a14};

/// The canvas elements that mirror `elements`, in order. What only a slide holds of an element,
/// its `p:nvPr` (a placeholder, a video, tags), has no canvas form and is left out.
pub fn mirrored(elements: Vec<p::GroupShapeChoiceChoice>) -> Vec<a::GvmlGroupShapeChoiceChoice> {
    elements.into_iter().map(mirror).collect()
}

fn mirror(element: p::GroupShapeChoiceChoice) -> a::GvmlGroupShapeChoiceChoice {
    type From = p::GroupShapeChoiceChoice;
    type To = a::GvmlGroupShapeChoiceChoice;
    match element {
        From::Sp(s) => {
            let nv = s.nv_sp_pr.map(|nv| *nv).unwrap_or_default();
            To::Sp(Box::new(a::GvmlShape {
                nv_sp_pr: Some(Box::new(a::GvmlShapeNonVisual {
                    c_nv_pr: nv.c_nv_pr,
                    c_nv_sp_pr: nv.c_nv_sp_pr,
                    ..a::GvmlShapeNonVisual::default()
                })),
                sp_pr: s.sp_pr,
                // The text lies in the shape's rectangle.
                tx_sp: s.tx_body.map(|body| {
                    Box::new(a::GvmlTextShape {
                        tx_body: Some(body),
                        choice: Some(a::GvmlTextShapeChoiceChoice::UseSpRect(Box::default())),
                        ..a::GvmlTextShape::default()
                    })
                }),
                style: s.style,
                ..a::GvmlShape::default()
            }))
        }
        From::Pic(s) => {
            let nv = s.nv_pic_pr.map(|nv| *nv).unwrap_or_default();
            To::Pic(Box::new(a::GvmlPicture {
                nv_pic_pr: Some(Box::new(a::GvmlPictureNonVisual {
                    c_nv_pr: nv.c_nv_pr,
                    c_nv_pic_pr: nv.c_nv_pic_pr,
                    ..a::GvmlPictureNonVisual::default()
                })),
                blip_fill: s.blip_fill,
                sp_pr: s.sp_pr,
                style: s.style,
                ..a::GvmlPicture::default()
            }))
        }
        From::CxnSp(s) => {
            let nv = s.nv_cxn_sp_pr.map(|nv| *nv).unwrap_or_default();
            To::CxnSp(Box::new(a::GvmlConnector {
                nv_cxn_sp_pr: Some(Box::new(a::GvmlConnectorNonVisual {
                    c_nv_pr: nv.c_nv_pr,
                    c_nv_cxn_sp_pr: nv.c_nv_cxn_sp_pr,
                    ..a::GvmlConnectorNonVisual::default()
                })),
                sp_pr: s.sp_pr,
                style: s.style,
                ..a::GvmlConnector::default()
            }))
        }
        From::GraphicFrame(s) => {
            let nv = s.nv_graphic_frame_pr.map(|nv| *nv).unwrap_or_default();
            To::GraphicFrame(Box::new(a::GvmlGraphicalObjectFrame {
                nv_graphic_frame_pr: Some(Box::new(a::GvmlGraphicFrameNonVisual {
                    c_nv_pr: nv.c_nv_pr,
                    c_nv_graphic_frame_pr: nv.c_nv_graphic_frame_pr,
                    ..a::GvmlGraphicFrameNonVisual::default()
                })),
                graphic: s.graphic,
                xfrm: s.xfrm,
                ..a::GvmlGraphicalObjectFrame::default()
            }))
        }
        From::GrpSp(s) => {
            let nv = s.nv_grp_sp_pr.map(|nv| *nv).unwrap_or_default();
            To::GrpSp(Box::new(a::GvmlGroupShape {
                nv_grp_sp_pr: Some(Box::new(a::GvmlGroupShapeNonVisual {
                    c_nv_pr: nv.c_nv_pr,
                    c_nv_grp_sp_pr: nv.c_nv_grp_sp_pr,
                    ..a::GvmlGroupShapeNonVisual::default()
                })),
                grp_sp_pr: s.grp_sp_pr,
                choice: mirrored(s.choice),
                ..a::GvmlGroupShape::default()
            }))
        }
        From::ContentPart(s) => {
            To::ContentPart(Box::new(content_part(s.r_id, s.nv_content_part_pr, s.xfrm)))
        }
        From::ContentPart14(s) => {
            To::ContentPart(Box::new(content_part(s.r_id, s.nv_content_part_pr, s.xfrm)))
        }
    }
}

fn content_part(
    r_id: Option<String>,
    nv: Option<Box<p14::ContentPartNonVisual>>,
    xfrm: Option<Box<a::Transform2D>>,
) -> a14::GvmlContentPart {
    let nv = nv.map(|nv| *nv).unwrap_or_default();
    a14::GvmlContentPart {
        r_id,
        nv_content_part_pr: Some(Box::new(a14::GvmlContentPartNonVisual {
            c_nv_pr: nv.c_nv_pr,
            c_nv_content_part_pr: nv.c_nv_content_part_pr,
            ..a14::GvmlContentPartNonVisual::default()
        })),
        xfrm,
        ..a14::GvmlContentPart::default()
    }
}
