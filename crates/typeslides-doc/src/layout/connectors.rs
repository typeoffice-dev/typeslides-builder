//! The connectors the build routes (`PartPlan::routes`): those that say where both ends stand
//! and state no frame, in a `Box`, in a group or standing free. An end stands at a connection
//! site of a shape (`a:stCxn`, `a:endCxn`) or at a point.
//!
//! A straight connector is the line between its two ends. An elbow or a curve takes the route
//! PowerPoint 16.114 gives one between two shapes when a shape at either end moves, and one with
//! an end at a point the route it is drawn with there ([`connector_route`]): the preset its author
//! names says which of the two it is, and the preset written is the one of as many runs as the
//! route has. One that states its own turns (`adjust`) keeps its preset and its turns, and only
//! its box is written, from end to end.
//!
//! Cost of one edit: the routed connectors of each part laid out again, each reading the two
//! shapes it names; a part taken from the build before takes its routes with its other writes.
//! An edit that moves a shape states that shape's frame alone.

use std::collections::{BTreeMap, BTreeSet};

use typecore_draw::{Affine, Point, Rect};
use typecore_layout::Frame;
use typecore_model::geometry::{
    self, ConnectionSite, ConnectorArea, ConnectorFrame, ConnectorRoute, Definition, GluedEnd,
    connector_leaving, connector_route, connector_span, routed_family,
};
use typecore_model::schema::a;
use typecore_ooxml::Value;
use typecore_ooxml::value::Angle;
use typecore_registry::layout::FreeEnds;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_registry::layout::PartRef;

use super::LayoutFailure;
use super::sketch::inherited_geometry;
use super::tree::entry_at;
use super::write::{Write, extent, point};

/// A quarter turn and a full one in 60,000ths of a degree.
const QUARTER: f64 = 5_400_000.0;
const FULL: f64 = 21_600_000.0;

/// An element's box as it states it: its place and size in EMU, its turn in 60,000ths of a
/// degree clockwise about its centre, and its flips.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Stated {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    rotation: f64,
    flip_h: bool,
    flip_v: bool,
}

impl Stated {
    fn of(xfrm: &a::Transform2D) -> Self {
        Self {
            rotation: xfrm.rot.map_or(0.0, |r| r.0 as f64),
            flip_h: xfrm.flip_h.unwrap_or(false),
            flip_v: xfrm.flip_v.unwrap_or(false),
            ..Self::upright(xfrm.off.as_deref(), xfrm.ext.as_deref())
        }
    }

    fn of_group(xfrm: &a::GroupTransform2D) -> Self {
        Self {
            rotation: xfrm.rot.map_or(0.0, |r| r.0 as f64),
            flip_h: xfrm.flip_h.unwrap_or(false),
            flip_v: xfrm.flip_v.unwrap_or(false),
            ..Self::upright(xfrm.off.as_deref(), xfrm.ext.as_deref())
        }
    }

    /// The box at `off` of size `ext`, a side that is not stated 0.
    fn upright(off: Option<&a::Point2D>, ext: Option<&a::PositiveSize2D>) -> Self {
        Self {
            x: off.and_then(|o| o.x).map_or(0.0, |v| v.0 as f64),
            y: off.and_then(|o| o.y).map_or(0.0, |v| v.0 as f64),
            width: ext.and_then(|e| e.cx).map_or(0.0, |v| v.0 as f64),
            height: ext.and_then(|e| e.cy).map_or(0.0, |v| v.0 as f64),
            ..Self::default()
        }
    }

    /// The same box where the layout puts it, its turn and flips kept.
    fn at(self, frame: Frame) -> Self {
        Self {
            x: frame.x as f64,
            y: frame.y as f64,
            width: frame.cx as f64,
            height: frame.cy as f64,
            ..self
        }
    }
}

/// An element a connector names: the box it takes in the group that holds it, that group and
/// its members' space on the part, and its geometry.
struct Stand {
    group: Vec<usize>,
    space: Affine,
    stated: Stated,
    geometry: (Definition, BTreeMap<String, f64>),
}

impl Stand {
    /// The end of a connector glued to connection site `index`, in the space `at` maps the
    /// element's own to.
    fn end(&self, index: usize, at: Affine) -> Option<GluedEnd> {
        let b = self.stated;
        let (definition, adjust) = &self.geometry;
        let sites = definition.connection_sites(b.width, b.height, adjust);
        let site = placed(*sites.get(index)?, b);
        let on = at.apply(Point::new(site.x, site.y));
        let area = at.covering(Rect::new(b.x, b.y, b.width, b.height));
        Some(GluedEnd {
            site: ConnectionSite {
                x: on.x,
                y: on.y,
                angle: mapped_angle(at, site.angle),
            },
            area: ConnectorArea {
                left: area.x,
                top: area.y,
                right: area.right(),
                bottom: area.bottom(),
            },
        })
    }
}

/// Where the connectors at `routes` in `tree` (the shape tree of `part`, whose scope is
/// `scope`) go, once `writes` have placed the elements of the part.
///
/// # Errors
///
/// [`LayoutFailure::Layout`] for a connector naming a connection site its shape does not have:
/// it states no frame, so there is nothing to draw it at.
pub(super) fn route_writes<'d>(
    scope: &Scope<'d>,
    tree: &'d p::GroupShape,
    part: PartRef,
    routes: &BTreeMap<Vec<usize>, FreeEnds>,
    writes: &[Write],
) -> Result<Vec<Write>, LayoutFailure> {
    let connectors: Vec<(&Vec<usize>, &p::Connector, [End; 2])> = routes
        .iter()
        .filter_map(|(location, free)| match entry_at(tree, location)? {
            p::GroupShapeChoiceChoice::CxnSp(c) => Some((location, &**c, ends(c, free)?)),
            _ => None,
        })
        .collect();
    let mut found = Found {
        scope,
        written: written(writes),
        wanted: connectors
            .iter()
            .flat_map(|(.., ends)| ends.iter().filter_map(End::shape))
            .collect(),
        stands: BTreeMap::new(),
        spaces: BTreeMap::from([(Vec::new(), Affine::IDENTITY)]),
    };
    found.look(tree, &mut Vec::new(), Affine::IDENTITY);
    connectors
        .into_iter()
        .map(|(location, connector, ends)| {
            let group = &location[..location.len() - 1];
            let stands = |end: End| match end {
                End::Point(x, y) => Ok(Stood::Point(x, y)),
                End::Site { shape, site } => found
                    .end(shape, site, group)
                    .map(Stood::Glued)
                    .ok_or_else(|| {
                        LayoutFailure::Layout(format!(
                            "{part:?}: the connector at {location:?} is glued to connection site \
                             {site} of shape {shape}, which has no such site"
                        ))
                    }),
            };
            let (start, end) = (stands(ends[0])?, stands(ends[1])?);
            let (from, to) = (start.at(), end.at());
            let (xfrm, geometry) = routed(connector, &start.facing(to), &end.facing(from));
            Ok(Write::Connector {
                location: location.clone(),
                xfrm,
                geometry,
            })
        })
        .collect()
}

/// What an end of a connector names: a connection site of the shape with a drawing id, or a point
/// in EMU in the space of the group that holds the connector.
#[derive(Debug, Clone, Copy)]
enum End {
    Site { shape: i64, site: usize },
    Point(f64, f64),
}

impl End {
    fn shape(&self) -> Option<i64> {
        match self {
            End::Site { shape, .. } => Some(*shape),
            End::Point(..) => None,
        }
    }
}

/// Where an end stands once the part's frames are written.
enum Stood {
    Glued(GluedEnd),
    Point(f64, f64),
}

impl Stood {
    fn at(&self) -> (f64, f64) {
        match self {
            Stood::Glued(end) => (end.site.x, end.site.y),
            Stood::Point(x, y) => (*x, *y),
        }
    }

    /// The end as a route reads it, the connector's other end at `other`.
    fn facing(self, other: (f64, f64)) -> GluedEnd {
        match self {
            Stood::Glued(end) => end,
            Stood::Point(x, y) => GluedEnd::free((x, y), other),
        }
    }
}

/// The two ends of `connector`, start first: the points of `free`, and the shapes the element
/// names.
fn ends(connector: &p::Connector, free: &FreeEnds) -> Option<[End; 2]> {
    let nv = connector
        .nv_cxn_sp_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_cxn_sp_pr.as_deref());
    let end = |free: Option<(i64, i64)>, glued: Option<&a::Connection>| match free {
        Some((x, y)) => Some(End::Point(x as f64, y as f64)),
        None => {
            let c = glued?;
            Some(End::Site {
                shape: c.id?,
                site: usize::try_from(c.idx?).ok()?,
            })
        }
    };
    Some([
        end(free[0], nv.and_then(|nv| nv.st_cxn.as_deref()))?,
        end(free[1], nv.and_then(|nv| nv.end_cxn.as_deref()))?,
    ])
}

/// The box of `connector` between `start` and `end`, with the geometry of its route unless it
/// is straight or states its own turns.
fn routed(
    connector: &p::Connector,
    start: &GluedEnd,
    end: &GluedEnd,
) -> (a::Transform2D, Option<a::ShapePropertiesChoiceChoice>) {
    let preset = match connector.sp_pr.as_deref().and_then(|s| s.choice.as_ref()) {
        Some(a::ShapePropertiesChoiceChoice::PrstGeom(g)) => Some(&**g),
        _ => None,
    };
    let name = preset.and_then(|g| Some(g.prst.as_ref()?.format()));
    let to = (end.site.x, end.site.y);
    let Some((family, runs)) = name.as_deref().and_then(routed_family) else {
        return (
            transform(connector_span((start.site.x, start.site.y), to)),
            None,
        );
    };
    let states_turns = preset
        .and_then(|g| g.av_lst.as_deref())
        .is_some_and(|l| !l.gd.is_empty());
    if states_turns {
        return (
            transform(connector_leaving(&start.site, &end.site, runs)),
            None,
        );
    }
    let route = connector_route(start, end);
    (transform(route.frame), Some(drawn(family, &route)))
}

/// The preset of `family` that draws `route`, a turn at the middle of its side left to the
/// preset.
fn drawn(family: &str, route: &ConnectorRoute) -> a::ShapePropertiesChoiceChoice {
    /// What every turn of the elbow and curve presets stands at when it is not stated.
    const MIDDLE: i64 = 50_000;
    let turns = route
        .adjust
        .iter()
        .enumerate()
        .filter(|(_, v)| **v != MIDDLE);
    a::ShapePropertiesChoiceChoice::PrstGeom(Box::new(a::PresetGeometry2D {
        prst: a::ShapeType::from_token(&format!("{family}{}", route.runs)),
        av_lst: Some(Box::new(a::GeomGuideList {
            gd: turns
                .map(|(i, v)| a::GeomGuide {
                    name: Some(format!("adj{}", i + 1)),
                    fmla: Some(format!("val {v}")),
                    ..a::GeomGuide::default()
                })
                .collect(),
            ..a::GeomGuideList::default()
        })),
        ..a::PresetGeometry2D::default()
    }))
}

/// `frame` as `a:xfrm` states it, in whole EMU.
fn transform(frame: ConnectorFrame) -> a::Transform2D {
    let whole = |v: f64| v.round_ties_even() as i64;
    a::Transform2D {
        rot: (frame.rotation != 0.0).then_some(Angle(whole(frame.rotation))),
        flip_h: frame.flip_h.then_some(true),
        flip_v: frame.flip_v.then_some(true),
        off: Some(point(whole(frame.x), whole(frame.y))),
        ext: Some(extent(whole(frame.width), whole(frame.height))),
        ..a::Transform2D::default()
    }
}

/// The last write placing each element and group, by location.
fn written(writes: &[Write]) -> BTreeMap<&[usize], &Write> {
    writes
        .iter()
        .filter_map(|w| match w {
            Write::Element { location, .. }
            | Write::Group { location, .. }
            | Write::Transform { location, .. } => Some((location.as_slice(), w)),
            _ => None,
        })
        .collect()
}

/// The elements the routed connectors name, looked up in one walk of the shape tree.
struct Found<'d, 's, 'w> {
    scope: &'s Scope<'d>,
    written: BTreeMap<&'w [usize], &'w Write>,
    /// The drawing ids of the elements looked for.
    wanted: BTreeSet<i64>,
    stands: BTreeMap<i64, Stand>,
    /// The space of each group's members on the part, by the group's location; the part's own
    /// at the root.
    spaces: BTreeMap<Vec<usize>, Affine>,
}

impl<'d> Found<'d, '_, '_> {
    /// Records the wanted elements of `tree`, the shape tree or the group at `location`, whose
    /// members stand in `space`.
    fn look(&mut self, tree: &'d p::GroupShape, location: &mut Vec<usize>, space: Affine) {
        for (i, entry) in tree.choice.iter().enumerate() {
            location.push(i);
            if let p::GroupShapeChoiceChoice::GrpSp(group) = entry {
                let inside = space.then(self.members(group, location));
                self.spaces.insert(location.clone(), inside);
                self.look(group, location, inside);
            } else if let Some(id) = drawing_id(entry).filter(|id| self.wanted.contains(id))
                && !self.stands.contains_key(&id)
                && let Some(stated) = self.stated(entry, location)
                && let Some(geometry) = self.geometry(entry)
            {
                let group = location[..location.len() - 1].to_vec();
                self.stands.insert(
                    id,
                    Stand {
                        group,
                        space,
                        stated,
                        geometry,
                    },
                );
            }
            location.pop();
        }
    }

    /// The box `entry`, at `location`, takes: where the layout places it, else the one it
    /// states or inherits.
    fn stated(&self, entry: &'d p::GroupShapeChoiceChoice, location: &[usize]) -> Option<Stated> {
        let placed = match entry {
            p::GroupShapeChoiceChoice::Sp(s) => Placed::Shape(s),
            p::GroupShapeChoiceChoice::Pic(s) => Placed::Picture(s),
            p::GroupShapeChoiceChoice::GraphicFrame(s) => Placed::Frame(s),
            _ => return None,
        };
        let own = self
            .scope
            .transform(placed)
            .map(|xfrm| Stated::of(xfrm.value));
        match self.written.get(location) {
            Some(Write::Element { frame, .. }) => Some(own.unwrap_or_default().at(*frame)),
            Some(Write::Transform { xfrm, .. }) => Some(Stated::of(xfrm)),
            _ => own,
        }
    }

    /// The geometry whose connection sites `entry` has: its own, the one a placeholder
    /// inherits, or the rectangle of a table, a chart or a diagram.
    fn geometry(
        &self,
        entry: &p::GroupShapeChoiceChoice,
    ) -> Option<(Definition, BTreeMap<String, f64>)> {
        let own = match entry {
            p::GroupShapeChoiceChoice::Sp(s) => s.sp_pr.as_deref(),
            p::GroupShapeChoiceChoice::Pic(s) => s.sp_pr.as_deref(),
            _ => None,
        };
        own.and_then(geometry::of_shape)
            .or_else(|| geometry::of_choice(&inherited_geometry(self.scope, entry)))
    }

    /// The space the members of `group`, at `location`, stand in, on the space that holds the
    /// group.
    fn members(&self, group: &p::GroupShape, location: &[usize]) -> Affine {
        let placed = match self.written.get(location) {
            // The layout writes the members of its own groups where they stand on the part.
            Some(Write::Group { .. }) => return Affine::IDENTITY,
            Some(Write::Element { frame, .. }) => Some(*frame),
            _ => None,
        };
        let Some(xfrm) = group.grp_sp_pr.as_deref().and_then(|g| g.xfrm.as_deref()) else {
            return Affine::IDENTITY;
        };
        let own = Stated::of_group(xfrm);
        let b = placed.map_or(own, |frame| own.at(frame));
        let inside = Stated::upright(xfrm.ch_off.as_deref(), xfrm.ch_ext.as_deref());
        // A child space without an extent has the group's own.
        let sized = |stated: f64, own: f64| if stated == 0.0 { own } else { stated };
        let (width, height) = (sized(inside.width, b.width), sized(inside.height, b.height));
        let scale = |to: f64, from: f64, flip: bool| {
            let scale = if from == 0.0 { 1.0 } else { to / from };
            if flip { -scale } else { scale }
        };
        let (sin, cos) = turn(b.rotation);
        Affine::translate(b.x + b.width / 2.0, b.y + b.height / 2.0)
            .then(Affine::new([cos, sin, -sin, cos, 0.0, 0.0]))
            .then(Affine::scale(
                scale(b.width, width, b.flip_h),
                scale(b.height, height, b.flip_v),
            ))
            .then(Affine::translate(
                -inside.x - width / 2.0,
                -inside.y - height / 2.0,
            ))
    }

    /// Where connection site `site` of the shape with the drawing id `shape` stands in the space
    /// of the group at `group`, which holds the connector.
    fn end(&self, shape: i64, site: usize, group: &[usize]) -> Option<GluedEnd> {
        let stand = self.stands.get(&shape)?;
        // Two members of one group are joined in its own space, whatever it is.
        let at = if stand.group == group {
            Affine::IDENTITY
        } else {
            self.spaces.get(group)?.inverse()?.then(stand.space)
        };
        stand.end(site, at)
    }
}

/// The drawing id of a shape, a picture or a graphic frame.
fn drawing_id(entry: &p::GroupShapeChoiceChoice) -> Option<i64> {
    match entry {
        p::GroupShapeChoiceChoice::Sp(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref()?.id,
        p::GroupShapeChoiceChoice::Pic(s) => s.nv_pic_pr.as_deref()?.c_nv_pr.as_deref()?.id,
        p::GroupShapeChoiceChoice::GraphicFrame(s) => {
            s.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref()?.id
        }
        _ => None,
    }
}

/// A site of the geometry of the box `b`, in the space `b` is stated in: flipped in the box,
/// then turned about its centre.
fn placed(site: ConnectionSite, b: Stated) -> ConnectionSite {
    let mut x = if b.flip_h { b.width - site.x } else { site.x };
    let mut y = if b.flip_v { b.height - site.y } else { site.y };
    let mut angle = site.angle;
    if b.flip_h {
        angle = FULL / 2.0 - angle;
    }
    if b.flip_v {
        angle = -angle;
    }
    if b.rotation != 0.0 {
        let (sin, cos) = turn(b.rotation);
        let (rx, ry) = (x - b.width / 2.0, y - b.height / 2.0);
        x = b.width / 2.0 + rx * cos - ry * sin;
        y = b.height / 2.0 + rx * sin + ry * cos;
        angle += b.rotation;
    }
    ConnectionSite {
        x: b.x + x,
        y: b.y + y,
        angle: angle.rem_euclid(FULL),
    }
}

/// The way `angle` faces once `at` has mapped it, in whole 60,000ths of a degree.
fn mapped_angle(at: Affine, angle: f64) -> f64 {
    if at == Affine::IDENTITY {
        return angle;
    }
    let [a, b, c, d, ..] = at.matrix();
    let (sin, cos) = turn(angle);
    let mapped = libm::atan2(b * cos + d * sin, a * cos + c * sin);
    (mapped / (2.0 * std::f64::consts::PI) * FULL).round_ties_even()
}

/// The sine and cosine of an angle in 60,000ths of a degree, exact at quarter turns.
fn turn(rot: f64) -> (f64, f64) {
    let r = rot.rem_euclid(FULL);
    if r % QUARTER == 0.0 {
        return match (r / QUARTER) as i64 {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    let radians = r / FULL * 2.0 * std::f64::consts::PI;
    (libm::sin(radians), libm::cos(radians))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_turns_and_flips_with_its_box() {
        let bottom = ConnectionSite {
            x: 50.0,
            y: 100.0,
            angle: QUARTER,
        };
        let square = Stated {
            width: 100.0,
            height: 100.0,
            ..Stated::default()
        };
        let s = placed(
            bottom,
            Stated {
                flip_v: true,
                ..square
            },
        );
        assert_eq!((s.x, s.y, s.angle), (50.0, 0.0, 3.0 * QUARTER));
        let s = placed(
            bottom,
            Stated {
                x: 10.0,
                y: 20.0,
                rotation: QUARTER,
                ..square
            },
        );
        assert_eq!((s.x, s.y, s.angle), (10.0, 70.0, 2.0 * QUARTER));
    }

    #[test]
    fn a_mapped_angle_is_exact_at_the_eighths_of_a_turn() {
        let turned = Affine::new([0.0, 1.0, -1.0, 0.0, 5.0, 7.0]);
        for eighth in 0..8 {
            let angle = f64::from(eighth) * QUARTER / 2.0;
            let mapped = mapped_angle(turned, angle).rem_euclid(FULL);
            assert_eq!(mapped, (angle + QUARTER).rem_euclid(FULL), "{eighth}");
        }
        let mirrored = Affine::scale(-2.0, 2.0);
        assert_eq!(mapped_angle(mirrored, 0.0).abs(), FULL / 2.0);
    }
}
