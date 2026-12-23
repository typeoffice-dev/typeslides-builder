//! A recording's strokes (`docs/design/playback.md` 「녹음한 잉크」): the content parts of a
//! slide's shape tree related to an ink action file (`iact:actions`), each `add` action of the
//! file one stroke with the time it was drawn, from the start of the slide's timeline after its
//! transition. A show that plays the recorded times draws each stroke only from its own time on.
//!
//! Bound: the content parts of one slide's own shape tree, each file read once when the slide's
//! strokes are asked for and once more for each set of strokes held back; nothing is kept
//! between slides.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_model::ink::{InkTrace, MAX_INKML_BYTES, read_inkml};
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::{Angle, Emu, attribute_value};
use typeslides_model::deck::{Deck, INK_ACTION_RELATIONSHIP};
use typeslides_model::schema::p;
use typeslides_render::SLIDE_INK_POINTS;

/// The recorded content parts of one slide.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordedInk {
    parts: Vec<RecordedPart>,
}

/// One content part of recorded strokes: its place in the slide's shape tree, its file, and the
/// ms each of its strokes starts at, in the file's order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RecordedPart {
    place: usize,
    path: String,
    strokes: Vec<u32>,
}

impl RecordedInk {
    /// The recorded strokes of the slide at `index` of `deck`; none for a slide that holds no
    /// content part related to an ink action file, or whose files cannot be read.
    #[must_use]
    pub fn of(deck: &Deck, index: usize) -> Self {
        let Some(slide) = deck.slides.get(index) else {
            return Self::default();
        };
        let Some(tree) = slide
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        else {
            return Self::default();
        };
        let parts = tree
            .choice
            .iter()
            .enumerate()
            .filter_map(|(place, child)| {
                let p::GroupShapeChoiceChoice::ContentPart(part) = child else {
                    return None;
                };
                let rel = part
                    .r_id
                    .as_deref()
                    .and_then(|id| slide.rels.iter().find(|rel| rel.id == id))
                    .filter(|rel| rel.kind == INK_ACTION_RELATIONSHIP)?;
                let RelTarget::Asset(path) = &rel.target else {
                    return None;
                };
                let bytes = deck.assets.load(path).ok()?;
                let strokes: Vec<u32> = actions(&bytes)?.iter().filter_map(|a| a.at).collect();
                (!strokes.is_empty()).then(|| RecordedPart {
                    place,
                    path: path.clone(),
                    strokes,
                })
            })
            .collect();
        Self { parts }
    }

    /// Whether the slide holds no recorded stroke.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// How many of the slide's strokes have not started `shown` ms into its timeline.
    #[must_use]
    pub fn waiting(&self, shown: u32) -> usize {
        self.parts
            .iter()
            .flat_map(|part| &part.strokes)
            .filter(|at| **at > shown)
            .count()
    }

    /// The next time after `shown` at which a stroke starts.
    #[must_use]
    pub fn next_change(&self, shown: u32) -> Option<u32> {
        self.parts
            .iter()
            .flat_map(|part| &part.strokes)
            .copied()
            .filter(|at| *at > shown)
            .min()
    }

    /// `deck` with the slide at `index` drawn as it stands `shown` ms into its timeline: a part
    /// none of whose strokes has started taken out of the shape tree, and a part some of whose
    /// strokes have started related to a copy of its file holding those strokes alone, its frame
    /// narrowed to where they were drawn in the whole part. The slide goes under its key with
    /// `mark` and the count of strokes waiting after it, so each set held back is drawn under a
    /// key of its own. `None` when no stroke waits.
    #[must_use]
    pub fn held(&self, deck: &Deck, index: usize, shown: u32, mark: &str) -> Option<Deck> {
        let waiting = self.waiting(shown);
        if waiting == 0 {
            return None;
        }
        let mut out = deck.clone();
        let slide = Arc::make_mut(out.slides.get_mut(index)?);
        slide.key.push_str(mark);
        slide.key.push_str(&waiting.to_string());
        let mut gone = Vec::new();
        for part in &self.parts {
            let started = part.strokes.iter().filter(|at| **at <= shown).count();
            if started == part.strokes.len() {
                continue;
            }
            let started = (started > 0)
                .then(|| started_strokes(deck, &part.path, shown))
                .flatten();
            let place = slide
                .slide
                .c_sld
                .as_deref_mut()
                .and_then(|c| c.sp_tree.as_deref_mut())
                .and_then(|tree| tree.choice.get_mut(part.place));
            let (Some((bytes, frame)), Some(p::GroupShapeChoiceChoice::ContentPart(element))) =
                (started, place)
            else {
                gone.push(part.place);
                continue;
            };
            let Some(xfrm) = element.xfrm.as_deref_mut() else {
                gone.push(part.place);
                continue;
            };
            frame.narrow(xfrm);
            let path = held_path(&part.path, waiting);
            let id = format!(
                "{}{mark}{waiting}",
                element.r_id.as_deref().unwrap_or_default()
            );
            out.assets.insert(path.clone(), bytes);
            slide.rels.push(Relationship {
                id: id.clone(),
                kind: INK_ACTION_RELATIONSHIP,
                target: RelTarget::Asset(path),
            });
            element.r_id = Some(id);
        }
        if let Some(tree) = slide
            .slide
            .c_sld
            .as_deref_mut()
            .and_then(|c| c.sp_tree.as_deref_mut())
        {
            gone.sort_unstable();
            gone.dedup();
            for place in gone.into_iter().rev() {
                if place < tree.choice.len() {
                    tree.choice.remove(place);
                }
            }
        }
        Some(out)
    }
}

/// The path a copy of the file at `path` holding the strokes started is kept at while `waiting`
/// strokes of the slide wait: the file's name with the count before its extension.
fn held_path(path: &str, waiting: usize) -> String {
    match path.rsplit_once('.') {
        Some((stem, extension)) if !extension.contains('/') => {
            format!("{stem}.held{waiting}.{extension}")
        }
        _ => format!("{path}.held{waiting}"),
    }
}

/// The ink action file at `path` of `deck` with the `add` actions that start after `shown` left
/// out, and how the frame of the part narrows to the strokes left; `None` when the file cannot
/// be read or none of its strokes is left.
fn started_strokes(deck: &Deck, path: &str, shown: u32) -> Option<(Vec<u8>, Narrowing)> {
    let bytes = deck.assets.load(path).ok()?;
    let mut kept = Vec::with_capacity(bytes.len());
    let mut from = 0;
    for action in actions(&bytes)? {
        if action.at.is_some_and(|at| at > shown) {
            kept.extend_from_slice(bytes.get(from..action.range.start)?);
            from = action.range.end;
        }
    }
    kept.extend_from_slice(bytes.get(from..)?);
    let frame = narrowing(&bytes, &kept)?;
    Some((kept, frame))
}

/// How the frame of a part whose file is `all` narrows to the strokes of `kept`, each file read
/// within the points the renderer reads of one slide ([`SLIDE_INK_POINTS`]), so the boxes are the
/// ones the renderer stretches onto the frames and a file of any size is read in bounded time.
fn narrowing(all: &[u8], kept: &[u8]) -> Option<Narrowing> {
    Narrowing::of(
        &read_inkml(all, SLIDE_INK_POINTS),
        &read_inkml(kept, SLIDE_INK_POINTS),
    )
}

/// The box around the strokes left within the box around every stroke of the part: the
/// renderer stretches the box around a part's points onto its frame, so a part drawn with
/// fewer strokes keeps them in place only on the frame narrowed to theirs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Narrowing {
    all: [f64; 4],
    kept: [f64; 4],
}

impl Narrowing {
    fn of(all: &[InkTrace], kept: &[InkTrace]) -> Option<Self> {
        Some(Self {
            all: bounds(all)?,
            kept: bounds(kept)?,
        })
    }

    /// `xfrm` narrowed from the box around every stroke to the box around the strokes left,
    /// moved so that a turned part turns the strokes about the whole part's centre.
    fn narrow(&self, xfrm: &mut a::Transform2D) {
        let [x0, y0, x1, y1] = self.all;
        let [k0, l0, k1, l1] = self.kept;
        // `Emu` holds whole EMU; the frame's values stay within the slide's i64 range.
        #[allow(clippy::cast_precision_loss)]
        let emu = |v: Option<Emu>| v.map_or(0.0, |e| e.0 as f64);
        let off = xfrm.off.as_deref();
        let ext = xfrm.ext.as_deref();
        let (ox, oy) = (emu(off.and_then(|o| o.x)), emu(off.and_then(|o| o.y)));
        let (cx, cy) = (emu(ext.and_then(|e| e.cx)), emu(ext.and_then(|e| e.cy)));
        let scale = |span: f64, size: f64| {
            let scale = size / span;
            if span > 0.0 && scale.is_finite() {
                scale
            } else {
                0.0
            }
        };
        let (sx, sy) = (scale(x1 - x0, cx), scale(y1 - y0, cy));
        let mut nx = ox + (k0 - x0) * sx;
        let mut ny = oy + (l0 - y0) * sy;
        let (nw, nh) = ((k1 - k0) * sx, (l1 - l0) * sy);
        // The renderer turns a part about its frame's centre; the narrowed frame's centre is
        // another point, so the frame moves by how the turn carries the centres apart.
        #[allow(clippy::cast_precision_loss)]
        let turn = xfrm.rot.map_or(0.0, |r: Angle| r.0 as f64 / 60_000.0);
        if turn != 0.0 {
            let (dx, dy) = (
                nx + nw / 2.0 - (ox + cx / 2.0),
                ny + nh / 2.0 - (oy + cy / 2.0),
            );
            let (sin, cos) = libm::sincos(turn.to_radians());
            nx += cos * dx - sin * dy - dx;
            ny += sin * dx + cos * dy - dy;
        }
        // Rounded to whole EMU, within the frame's own range.
        #[allow(clippy::cast_possible_truncation)]
        let whole = |v: f64| Emu(libm::round(v) as i64);
        xfrm.off = Some(Box::new(a::Point2D {
            x: Some(whole(nx)),
            y: Some(whole(ny)),
            ..Default::default()
        }));
        xfrm.ext = Some(Box::new(a::PositiveSize2D {
            cx: Some(whole(nw.max(0.0))),
            cy: Some(whole(nh.max(0.0))),
            ..Default::default()
        }));
    }
}

/// The box around every point of `traces`, `[min x, min y, max x, max y]` in EMU; `None` for no
/// point.
fn bounds(traces: &[InkTrace]) -> Option<[f64; 4]> {
    let mut points = traces.iter().flat_map(|t| t.points.iter());
    let first = points.next()?;
    let mut b = [first.x, first.y, first.x, first.y];
    for p in points {
        b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}

/// One `iact:action` of an ink action file: where it stands in the file's bytes, and the ms its
/// stroke starts at for an `add` action with a time.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Action {
    range: Range<usize>,
    at: Option<u32>,
}

/// The actions of the ink action file `bytes`, in the file's order; `None` for a file that is
/// not one, or that cannot be read to its end.
fn actions(bytes: &[u8]) -> Option<Vec<Action>> {
    let mut reader = Reader::from_reader(bytes.get(..bytes.len().min(MAX_INKML_BYTES))?);
    let mut found = Vec::new();
    let mut depth = 0usize;
    let mut open: Option<(usize, Option<u32>)> = None;
    loop {
        let before = usize::try_from(reader.buffer_position()).ok()?;
        let event = reader.read_event().ok()?;
        let after = usize::try_from(reader.buffer_position()).ok()?;
        match event {
            Event::Start(e) => {
                if depth == 0 && e.local_name().as_ref() != "actions" {
                    return None;
                }
                if depth == 1 && e.local_name().as_ref() == "action" {
                    open = Some((before, stroke_time(&e)));
                }
                depth += 1;
            }
            Event::Empty(e) => {
                if depth == 0 {
                    return (e.local_name().as_ref() == "actions").then(Vec::new);
                }
                if depth == 1 && e.local_name().as_ref() == "action" {
                    found.push(Action {
                        range: before..after,
                        at: stroke_time(&e),
                    });
                }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1)?;
                if depth == 1
                    && let Some((start, at)) = open.take()
                {
                    found.push(Action {
                        range: start..after,
                        at,
                    });
                }
                if depth == 0 {
                    return Some(found);
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// The ms the stroke of the action `e` starts at: its `startTime` when it adds a stroke.
fn stroke_time(e: &BytesStart<'_>) -> Option<u32> {
    let attr = |name: &str| {
        e.attributes()
            .flatten()
            .find(|a| a.key.local_name().as_ref() == name && a.key.prefix().is_none())
            .and_then(|a| attribute_value(&a).ok().map(Cow::into_owned))
    };
    if attr("type").as_deref() != Some("add") {
        return None;
    }
    let at = attr("startTime")?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|t| t.is_finite() && *t >= 0.0)?;
    // Whole ms, within a slide's timeline.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(at.min(f64::from(u32::MAX)) as u32)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    const FILE: &[u8] = br#"<?xml version="1.0"?><iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"/><iact:action type="add" startTime="4200"><iact:actionData><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML">0 0, 1000 1000</inkml:trace></iact:actionData></iact:action><iact:action type="add" startTime="2643"><iact:actionData><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML">2000 0, 3000 500</inkml:trace></iact:actionData></iact:action><iact:action type="remove" startTime="10"/></iact:actions>"#;

    #[test]
    fn each_add_action_is_a_stroke_with_its_own_time() {
        let found = actions(FILE).unwrap();
        assert_eq!(
            found.iter().map(|a| a.at).collect::<Vec<_>>(),
            vec![Some(4200), Some(2643), None]
        );
        let text = std::str::from_utf8(FILE).unwrap();
        assert!(
            text[found[1].range.clone()]
                .starts_with(r#"<iact:action type="add" startTime="2643">"#)
        );
        assert!(text[found[1].range.clone()].ends_with("</iact:action>"));
        assert_eq!(
            &text[found[2].range.clone()],
            r#"<iact:action type="remove" startTime="10"/>"#
        );
        assert_eq!(actions(b"<ink/>"), None);
        assert_eq!(
            actions(br#"<iact:actions xmlns:iact="x"></iact:actions>"#),
            Some(Vec::new())
        );
    }

    #[test]
    fn strokes_wait_each_until_its_own_time() {
        let ink = RecordedInk {
            parts: vec![
                RecordedPart {
                    place: 2,
                    path: "ink/a.xml".into(),
                    strokes: vec![2643, 6481, 10930],
                },
                RecordedPart {
                    place: 5,
                    path: "ink/b.xml".into(),
                    strokes: vec![900],
                },
            ],
        };
        assert_eq!(ink.waiting(0), 4);
        assert_eq!(ink.waiting(900), 3);
        assert_eq!(ink.waiting(6481), 1);
        assert_eq!(ink.waiting(10930), 0);
        assert_eq!(ink.next_change(0), Some(900));
        assert_eq!(ink.next_change(900), Some(2643));
        assert_eq!(ink.next_change(2643), Some(6481));
        assert_eq!(ink.next_change(6481), Some(10930));
        assert_eq!(ink.next_change(10930), None);
    }

    #[test]
    fn a_narrowed_frame_keeps_the_strokes_left_where_they_were() {
        let frame = Narrowing {
            all: [0.0, 0.0, 3000.0, 1000.0],
            kept: [2000.0, 0.0, 3000.0, 500.0],
        };
        let mut xfrm = a::Transform2D {
            off: Some(Box::new(a::Point2D {
                x: Some(Emu(100)),
                y: Some(Emu(200)),
                ..Default::default()
            })),
            ext: Some(Box::new(a::PositiveSize2D {
                cx: Some(Emu(6000)),
                cy: Some(Emu(2000)),
                ..Default::default()
            })),
            ..Default::default()
        };
        frame.narrow(&mut xfrm);
        let off = xfrm.off.as_deref().unwrap();
        let ext = xfrm.ext.as_deref().unwrap();
        assert_eq!((off.x, off.y), (Some(Emu(4100)), Some(Emu(200))));
        assert_eq!((ext.cx, ext.cy), (Some(Emu(2000)), Some(Emu(1000))));
        // Turned a half turn about the whole frame's centre (3100, 1200), the narrowed frame's
        // centre (5100, 700) lands at (1100, 1700): the frame moves there.
        let mut turned = a::Transform2D {
            rot: Some(Angle(180 * 60_000)),
            ..xfrm.clone()
        };
        turned.off = Some(Box::new(a::Point2D {
            x: Some(Emu(100)),
            y: Some(Emu(200)),
            ..Default::default()
        }));
        turned.ext = Some(Box::new(a::PositiveSize2D {
            cx: Some(Emu(6000)),
            cy: Some(Emu(2000)),
            ..Default::default()
        }));
        frame.narrow(&mut turned);
        let off = turned.off.as_deref().unwrap();
        assert_eq!((off.x, off.y), (Some(Emu(100)), Some(Emu(1200))));
    }

    /// An ink action file of one `add` action per trace, a millisecond apart.
    fn file_of(traces: &[&str]) -> Vec<u8> {
        let mut file = String::from(
            r#"<iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" xmlns:inkml="http://www.w3.org/2003/InkML" timeUnit="ms">"#,
        );
        for (at, trace) in traces.iter().enumerate() {
            write!(
                file,
                r#"<iact:action type="add" startTime="{at}"><iact:actionData><inkml:trace>{trace}</inkml:trace></iact:actionData></iact:action>"#
            )
            .unwrap();
        }
        file.push_str("</iact:actions>");
        file.into_bytes()
    }

    #[test]
    fn a_file_past_the_points_a_slide_reads_is_read_to_that_bound_alone() {
        // A short stroke, one of more points than a slide reads, and a last one far away: the
        // read ends inside the second, so the box holds nothing of the third.
        let mut long = String::from("0 0");
        for i in 1..=SLIDE_INK_POINTS {
            write!(long, ", {} {}", i % 5000, i % 3000).unwrap();
        }
        let (near, far) = ("1000 1000, 2000 1500", "90000 90000, 91000 91000");
        let frame = narrowing(&file_of(&[near, &long, far]), &file_of(&[near])).expect("narrowed");
        let box_of = |trace| bounds(&read_inkml(&file_of(&[trace]), SLIDE_INK_POINTS)).unwrap();
        assert_eq!(frame.kept, box_of(near));
        assert_eq!(frame.all, box_of("0 0, 4999 2999"));
        assert!(frame.all[2] < box_of(far)[0]);
    }

    #[test]
    fn a_held_file_name_keeps_its_extension() {
        assert_eq!(
            held_path("ink/inkAction1.xml", 2),
            "ink/inkAction1.held2.xml"
        );
        assert_eq!(held_path("ink/a.b/inkAction", 1), "ink/a.b/inkAction.held1");
    }
}
