//! Shapes the older format holds in pieces.
//!
//! A shape with an effect the older format has no property for (a glow, a reflection, soft edges)
//! is a group there: a picture of the shape with its effect, and a box with its text. The copy of
//! the whole shape is the group's, with how far the picture reaches past the shape on each side.
//! PowerPoint 16.114 reads such a group as the shape (`testing/powerpoint-probes/binary-ppt`).

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_model::schema::a;
use typecore_ooxml::attribute_value;
use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::{Copies, Opened};
use crate::binary::escher::prop;
use crate::binary::sheet::Shape;

/// The type of a shape that is a rectangle, of a connector and of a picture's frame.
const RECTANGLE: u16 = 1;
const CONNECTOR: u16 = 32;
const PICTURE: u16 = 75;

/// The longest side a shape may get, in EMU: what a coordinate of a package holds.
const LONGEST: f64 = 27_273_042_316_900.0;

/// How far the picture of a shape reaches past the edges of the shape along one direction, in
/// parts of its size `size`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Reach {
    before: f64,
    after: f64,
    size: f64,
}

impl Reach {
    /// The start and the length of the shape whose picture begins at `start` and is `length` long.
    fn within(self, start: i64, length: i64) -> Option<(i64, i64)> {
        let scale = length as f64 / (self.size + self.after - self.before);
        let (from, long) = (start as f64 - self.before * scale, self.size * scale);
        let holds = scale > 0.0 && from.abs() <= LONGEST && long <= LONGEST;
        holds.then(|| (from.round() as i64, long.round() as i64))
    }
}

/// How far a picture reaches past its shape across and down, as the part `xml` of a copy states
/// it (`a:preciseEffectOffsets`).
fn reaches(xml: &[u8]) -> Option<(Reach, Reach)> {
    let mut reader = Reader::from_reader(xml);
    let mut sides = [None; 4];
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) | Event::Empty(e) => {
                let side = match e.local_name().as_ref() {
                    "l" => 0,
                    "t" => 1,
                    "r" => 2,
                    "b" => 3,
                    _ => continue,
                };
                let number = |name: &str| {
                    let stated = e
                        .attributes()
                        .with_checks(false)
                        .flatten()
                        .find(|a| a.key.as_ref() == name)?;
                    let value: i32 = attribute_value(&stated).ok()?.parse().ok()?;
                    Some(f64::from(value))
                };
                sides[side] = Some((number("n")?, number("d")?));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let [left, top, right, bottom] = sides;
    let along = |before: Option<(f64, f64)>, after: Option<(f64, f64)>| {
        let ((before, size), (after, of)) = (before?, after?);
        (size > 0.0 && size == of).then_some(Reach {
            before,
            after,
            size,
        })
    };
    Some((along(left, right)?, along(top, bottom)?))
}

/// What a copy is of, with the transform it states.
fn main_shape(opened: &Opened<'_>) -> Option<(u16, a::Transform2D)> {
    let (kind, properties) = if let Some((_, xml)) = opened.main("/shapeXml") {
        (RECTANGLE, read_part::<p::Shape>(xml).ok()?.sp_pr)
    } else if let Some((_, xml)) = opened.main("/pictureXml") {
        (PICTURE, read_part::<p::Picture>(xml).ok()?.sp_pr)
    } else {
        let (_, xml) = opened.main("/connectorXml")?;
        (CONNECTOR, read_part::<p::Connector>(xml).ok()?.sp_pr)
    };
    Some((kind, *properties?.xfrm?))
}

impl Copies {
    /// Puts in the place of every group among `shapes` that stands for one shape that shape: at
    /// the place the group leaves it, with the text of the group's box.
    pub fn join(&self, shapes: &mut [Shape]) {
        for shape in shapes {
            match self.whole(shape) {
                Some(whole) => *shape = whole,
                None => self.join(&mut shape.children),
            }
        }
    }

    /// The shape the group `group` stands for by its copy; none for a group of shapes.
    fn whole(&self, group: &Shape) -> Option<Shape> {
        let pieces = &group.children;
        if pieces.is_empty() || pieces.iter().any(|piece| !piece.children.is_empty()) {
            return None;
        }
        let opened = self.open(group.props.complex(prop::NEWER_COPY)?)?;
        let (_, xml) = opened.main("/downRev")?;
        let (across, down) = reaches(xml)?;
        let (kind, stated) = main_shape(&opened)?;
        let [left, top, width, height] = group.rect;
        let (left, width) = across.within(left, width)?;
        let (top, height) = down.within(top, height)?;
        let text = pieces.iter().find(|piece| piece.text.is_some());
        let mut whole = text.cloned().unwrap_or_default();
        whole.props.merge(&group.props);
        // One without a box for its text is all in the picture, its text too.
        whole.shape_type = match kind {
            RECTANGLE if text.is_none() => PICTURE,
            kind => kind,
        };
        whole.spid = group.spid;
        whole.rect = [left, top, width, height];
        whole.rotation = group.rotation + stated.rot.map_or(0.0, |turn| turn.0 as f64 / 60_000.0);
        whole.flip_h = group.flip_h != stated.flip_h.unwrap_or(false);
        whole.flip_v = group.flip_v != stated.flip_v.unwrap_or(false);
        whole.hidden = group.hidden;
        whole.animation = group.animation.or(whole.animation);
        whole.placeholder = group.placeholder.or(whole.placeholder);
        whole.follows = group.follows.or(whole.follows);
        whole.click = group.click.clone().or(whole.click);
        whole.pointed = group.pointed.clone().or(whole.pointed);
        whole.object = group.object.or(whole.object);
        Some(whole)
    }
}
