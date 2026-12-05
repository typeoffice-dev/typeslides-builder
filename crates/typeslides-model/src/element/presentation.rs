//! A presentation's element views: each `p:` element read into an [`ElementView`] whose
//! product is the element itself.

use std::any::Any;

use crate::schema::p;
use typecore_model::element::{
    Connection, ElementKind, ElementText, ElementView, Locks, NonVisual, OwnFrame,
};
use typecore_model::schema::a;

/// The locks a shape's `p:cNvSpPr` states.
pub fn shape_locks(shape: &p::Shape) -> Locks {
    shape
        .nv_sp_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_sp_pr.as_deref())
        .and_then(|c| c.sp_locks.as_deref())
        .map(Locks::from)
        .unwrap_or_default()
}

/// The locks a connector's `p:cNvCxnSpPr` states.
pub fn connector_locks(connector: &p::Connector) -> Locks {
    connector
        .nv_cxn_sp_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_cxn_sp_pr.as_deref())
        .and_then(|c| c.cxn_sp_locks.as_deref())
        .map(Locks::from)
        .unwrap_or_default()
}

/// The locks a picture's `p:cNvPicPr` states.
pub fn picture_locks(picture: &p::Picture) -> Locks {
    picture
        .nv_pic_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_pic_pr.as_deref())
        .and_then(|c| c.pic_locks.as_deref())
        .map(Locks::from)
        .unwrap_or_default()
}

/// The locks a graphic frame's `p:cNvGraphicFramePr` states.
pub fn frame_locks(frame: &p::GraphicalObjectFrame) -> Locks {
    frame
        .nv_graphic_frame_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_graphic_frame_pr.as_deref())
        .and_then(|c| c.graphic_frame_locks.as_deref())
        .map(Locks::from)
        .unwrap_or_default()
}

/// The locks a group's `p:cNvGrpSpPr` states.
pub fn group_locks(group: &p::GroupShape) -> Locks {
    group
        .nv_grp_sp_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_grp_sp_pr.as_deref())
        .and_then(|c| c.grp_sp_locks.as_deref())
        .map(Locks::from)
        .unwrap_or_default()
}

/// A view with every reference unset, of `kind`, over `product`.
fn empty<'a>(kind: ElementKind, product: &'a (dyn Any + Send + Sync)) -> ElementView<'a> {
    ElementView {
        kind,
        non_visual: NonVisual::default(),
        locks: Locks::default(),
        frame: None,
        properties: None,
        group_properties: None,
        style: None,
        picture: None,
        graphic: None,
        connection: None,
        text: ElementText::None,
        product,
    }
}

fn own_frame(sp_pr: Option<&a::ShapeProperties>) -> Option<OwnFrame<'_>> {
    sp_pr
        .and_then(|s| s.xfrm.as_deref())
        .map(OwnFrame::Transform)
}

/// A `p:sp`.
pub fn shape_view<'a>(shape: &'a p::Shape) -> ElementView<'a> {
    let nv = shape.nv_sp_pr.as_deref();
    ElementView {
        non_visual: NonVisual::of(nv.and_then(|n| n.c_nv_pr.as_deref())),
        locks: shape_locks(shape),
        frame: own_frame(shape.sp_pr.as_deref()),
        properties: shape.sp_pr.as_deref(),
        style: shape.style.as_deref(),
        text: shape
            .tx_body
            .as_deref()
            .map_or(ElementText::None, ElementText::Drawing),
        ..empty(ElementKind::Shape, shape)
    }
}

/// A `p:pic`.
pub fn picture_view<'a>(picture: &'a p::Picture) -> ElementView<'a> {
    let nv = picture.nv_pic_pr.as_deref();
    ElementView {
        non_visual: NonVisual::of(nv.and_then(|n| n.c_nv_pr.as_deref())),
        locks: picture_locks(picture),
        frame: own_frame(picture.sp_pr.as_deref()),
        properties: picture.sp_pr.as_deref(),
        style: picture.style.as_deref(),
        picture: picture.blip_fill.as_deref(),
        ..empty(ElementKind::Picture, picture)
    }
}

/// A `p:cxnSp`.
pub fn connector_view<'a>(connector: &'a p::Connector) -> ElementView<'a> {
    let nv = connector.nv_cxn_sp_pr.as_deref();
    let ends = nv.and_then(|n| n.c_nv_cxn_sp_pr.as_deref());
    ElementView {
        non_visual: NonVisual::of(nv.and_then(|n| n.c_nv_pr.as_deref())),
        locks: connector_locks(connector),
        frame: own_frame(connector.sp_pr.as_deref()),
        properties: connector.sp_pr.as_deref(),
        style: connector.style.as_deref(),
        connection: Some(Connection {
            start: ends.and_then(|c| c.st_cxn.as_deref()),
            end: ends.and_then(|c| c.end_cxn.as_deref()),
        }),
        ..empty(ElementKind::Connector, connector)
    }
}

/// A `p:graphicFrame`.
pub fn frame_view<'a>(frame: &'a p::GraphicalObjectFrame) -> ElementView<'a> {
    let nv = frame.nv_graphic_frame_pr.as_deref();
    ElementView {
        non_visual: NonVisual::of(nv.and_then(|n| n.c_nv_pr.as_deref())),
        locks: frame_locks(frame),
        frame: frame.xfrm.as_deref().map(OwnFrame::Transform),
        graphic: frame.graphic.as_deref(),
        ..empty(ElementKind::Frame, frame)
    }
}

/// A `p:grpSp`.
pub fn group_view<'a>(group: &'a p::GroupShape) -> ElementView<'a> {
    let nv = group.nv_grp_sp_pr.as_deref();
    let properties = group.grp_sp_pr.as_deref();
    ElementView {
        non_visual: NonVisual::of(nv.and_then(|n| n.c_nv_pr.as_deref())),
        locks: group_locks(group),
        frame: properties
            .and_then(|g| g.xfrm.as_deref())
            .map(OwnFrame::Group),
        group_properties: properties,
        ..empty(ElementKind::Group, group)
    }
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;
    use crate::read_part;

    const SHAPE: &str = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:adec="http://schemas.microsoft.com/office/drawing/2017/decorative"><p:nvSpPr><p:cNvPr id="4" name="Title 3" descr="A title" hidden="1"><a:extLst><a:ext uri="{C183D7F6-B498-43B3-948B-1728B52AA6E4}"><adec:decorative val="1"/></a:ext></a:extLst></p:cNvPr><p:cNvSpPr><a:spLocks noGrp="1" noTextEdit="1"/></p:cNvSpPr><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1" y="2"/><a:ext cx="3" cy="4"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:p/></p:txBody></p:sp>"#;

    #[test]
    fn a_shape_view_reads_the_shapes_own_parts() {
        let shape: p::Shape = read_part(SHAPE.as_bytes()).expect("a shape");
        let view = shape_view(&shape);
        assert_eq!(view.kind, ElementKind::Shape);
        assert_eq!(view.non_visual.id, Some(4));
        assert_eq!(view.non_visual.name, Some("Title 3"));
        assert_eq!(view.non_visual.description, Some("A title"));
        assert!(view.non_visual.hidden);
        assert!(view.non_visual.decorative);
        assert!(view.locks.no_grp && view.locks.no_text_edit && !view.locks.no_move);
        assert!(ptr::eq(
            view.properties.expect("its properties"),
            shape.sp_pr.as_deref().expect("stated")
        ));
        assert!(matches!(view.frame, Some(OwnFrame::Transform(_))));
        assert!(matches!(view.text, ElementText::Drawing(_)));
        assert!(ptr::eq(
            view.product::<p::Shape>().expect("the shape"),
            &shape
        ));
        assert!(view.product::<p::Picture>().is_none());
    }

    #[test]
    fn a_shape_stating_nothing_has_an_empty_view() {
        let shape = p::Shape::default();
        let view = shape_view(&shape);
        assert_eq!(view.non_visual, NonVisual::default());
        assert_eq!(view.locks, Locks::default());
        assert!(view.frame.is_none() && view.properties.is_none());
        assert_eq!(view.text, ElementText::None);
    }
}
