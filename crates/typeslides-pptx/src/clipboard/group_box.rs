//! The box of a group a clip holds, made as large as its members, as PowerPoint 16.114 makes it
//! when it pastes the group (`testing/powerpoint-probes/clipboard`): the members stay where they
//! are drawn.
//!
//! A group that is turned or mirrored keeps its box, since another box would turn it about
//! another point; so does one that holds a turned member or one without a box.

use typecore_model::schema::a;
use typecore_ooxml::value::Emu;
use typeslides_model::schema::p;

/// A box in the coordinates of the group that holds it: its left, top, right and bottom edge, EMU.
#[derive(Clone, Copy)]
struct Edges {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

impl Edges {
    fn of(off: Option<&a::Point2D>, ext: Option<&a::PositiveSize2D>) -> Option<Edges> {
        let (off, ext) = off.zip(ext)?;
        let (left, top) = (off.x?.0, off.y?.0);
        Some(Edges {
            left,
            top,
            right: left.checked_add(ext.cx?.0)?,
            bottom: top.checked_add(ext.cy?.0)?,
        })
    }

    fn with(self, other: Edges) -> Edges {
        Edges {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn off(self) -> Option<Box<a::Point2D>> {
        Some(Box::new(a::Point2D {
            x: Some(Emu(self.left)),
            y: Some(Emu(self.top)),
            ..a::Point2D::default()
        }))
    }

    fn ext(self) -> Option<Box<a::PositiveSize2D>> {
        Some(Box::new(a::PositiveSize2D {
            cx: Some(Emu(self.right - self.left)),
            cy: Some(Emu(self.bottom - self.top)),
            ..a::PositiveSize2D::default()
        }))
    }
}

/// Makes the box of every group among `elements` as large as its members, the inner groups first.
pub(super) fn fit(elements: &mut [p::GroupShapeChoiceChoice]) {
    for element in elements {
        if let p::GroupShapeChoiceChoice::GrpSp(group) = element {
            fit(&mut group.choice);
            fit_group(group);
        }
    }
}

/// Makes the box of `group` as large as its members, where it can be.
fn fit_group(group: &mut p::GroupShape) {
    let members = group
        .choice
        .iter()
        .map(member)
        .reduce(|all, next| Some(all?.with(next?)))
        .flatten();
    let own = group
        .grp_sp_pr
        .as_deref_mut()
        .and_then(|props| props.xfrm.as_deref_mut());
    let Some((members, xfrm)) = members.zip(own) else {
        return;
    };
    let turned = xfrm.rot.is_some_and(|rot| rot.0 != 0);
    if turned || xfrm.flip_h == Some(true) || xfrm.flip_v == Some(true) {
        return;
    }
    let shown = Edges::of(xfrm.off.as_deref(), xfrm.ext.as_deref());
    let inner = Edges::of(xfrm.ch_off.as_deref(), xfrm.ch_ext.as_deref());
    let Some(fitted) = shown
        .zip(inner)
        .and_then(|(shown, inner)| drawn_at(members, shown, inner))
    else {
        return;
    };
    xfrm.off = fitted.off();
    xfrm.ext = fitted.ext();
    xfrm.ch_off = members.off();
    xfrm.ch_ext = members.ext();
}

/// Where `members`, in the coordinates `inner` of a group, is drawn when the group is shown at
/// `shown`.
fn drawn_at(members: Edges, shown: Edges, inner: Edges) -> Option<Edges> {
    let along = |at: i64, (from, to): (i64, i64), (start, end): (i64, i64)| {
        let moved = i128::from(at) - i128::from(from);
        let length = i128::from(to) - i128::from(from);
        let scaled = match length > 0 {
            // To the nearest EMU.
            true => {
                let product = moved * (i128::from(end) - i128::from(start));
                (2 * product + length).div_euclid(2 * length)
            }
            // A side without a length has no scale.
            false => moved,
        };
        i64::try_from(i128::from(start) + scaled).ok()
    };
    let x = |at| along(at, (inner.left, inner.right), (shown.left, shown.right));
    let y = |at| along(at, (inner.top, inner.bottom), (shown.top, shown.bottom));
    Some(Edges {
        left: x(members.left)?,
        top: y(members.top)?,
        right: x(members.right)?,
        bottom: y(members.bottom)?,
    })
}

/// The box of `element`, a member of a group; none for one turned or without a box.
fn member(element: &p::GroupShapeChoiceChoice) -> Option<Edges> {
    let of = |xfrm: &a::Transform2D| {
        let turned = xfrm.rot.is_some_and(|rot| rot.0 != 0);
        (!turned).then(|| Edges::of(xfrm.off.as_deref(), xfrm.ext.as_deref()))?
    };
    match element {
        p::GroupShapeChoiceChoice::Sp(s) => of(s.sp_pr.as_deref()?.xfrm.as_deref()?),
        p::GroupShapeChoiceChoice::Pic(s) => of(s.sp_pr.as_deref()?.xfrm.as_deref()?),
        p::GroupShapeChoiceChoice::CxnSp(s) => of(s.sp_pr.as_deref()?.xfrm.as_deref()?),
        p::GroupShapeChoiceChoice::GraphicFrame(f) => of(f.xfrm.as_deref()?),
        p::GroupShapeChoiceChoice::GrpSp(g) => {
            let xfrm = g.grp_sp_pr.as_deref()?.xfrm.as_deref()?;
            let turned = xfrm.rot.is_some_and(|rot| rot.0 != 0);
            (!turned).then(|| Edges::of(xfrm.off.as_deref(), xfrm.ext.as_deref()))?
        }
        _ => None,
    }
}
