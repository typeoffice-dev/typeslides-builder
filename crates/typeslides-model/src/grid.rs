//! The grid a deck's view properties set for arranging shapes: whether a moved, resized or
//! nudged shape snaps to it, and its spacing.
//!
//! The rule is PowerPoint's (measured in PowerPoint 16.114):
//!
//! - A new presentation writes `<p:cSldViewPr snapToGrid="0">` and `<p:gridSpacing cx="72008"
//!   cy="72008"/>` (「cm당 5 그리드」), and a package without a view properties part opens with
//!   snapping off.
//! - Turning snapping on writes `<p:cSldViewPr>` without the attribute: the schema default,
//!   on.
//! - The grid lines stand at the slide's centre and every spacing either side of it.

use crate::schema::p;

/// The spacing of a presentation that states none, in EMU: the spacing PowerPoint 16.114
/// writes for a new presentation.
pub const DEFAULT_SPACING: i64 = 72_008;

/// The grid of a deck's view properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapGrid {
    /// Whether shapes snap to the grid.
    pub snap: bool,
    /// The spacing across and down, in EMU.
    pub spacing: (i64, i64),
}

impl SnapGrid {
    /// The grid `view` sets: snapping on only where the slide view's common properties are
    /// written and do not turn it off, the spacing as written or [`DEFAULT_SPACING`].
    #[must_use]
    pub fn of(view: Option<&p::ViewProperties>) -> Self {
        let common = view
            .and_then(|v| v.slide_view_pr.as_deref())
            .and_then(|s| s.c_sld_view_pr.as_deref());
        let snap = common.is_some_and(|c| c.snap_to_grid != Some(false));
        let spacing = view.and_then(|v| v.grid_spacing.as_deref()).map_or(
            (DEFAULT_SPACING, DEFAULT_SPACING),
            |g| {
                let side = |e: Option<typecore_ooxml::value::Emu>| {
                    e.map_or(DEFAULT_SPACING, |e| e.0).max(1)
                };
                (side(g.cx), side(g.cy))
            },
        );
        Self { snap, spacing }
    }
}

/// A drawing guide of a deck's view properties: a line across the slide at `pos` from its top
/// (`horizontal`) or its left, in eighths of a point as `p:guide@pos` writes it (PowerPoint
/// 16.114 wrote the slide's middle lines of a 960 × 540 pt slide as `orient="horz" pos="2160"`
/// and `pos="3840"`, measured: a guide without `orient` stands upright).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuideLine {
    pub horizontal: bool,
    pub pos: i64,
}

/// The guides `view` writes, in their order.
#[must_use]
pub fn guides(view: Option<&p::ViewProperties>) -> Vec<GuideLine> {
    view.and_then(|v| v.slide_view_pr.as_deref())
        .and_then(|s| s.c_sld_view_pr.as_deref())
        .and_then(|c| c.guide_lst.as_deref())
        .map(|list| {
            list.guide
                .iter()
                .map(|g| GuideLine {
                    horizontal: g.orient == Some(p::Direction::Horz),
                    pos: g.pos.map_or(0, |e| e.0),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_model::schema::a;
    use typecore_ooxml::value::Emu;

    fn view(snap: Option<Option<bool>>, spacing: Option<i64>) -> p::ViewProperties {
        p::ViewProperties {
            slide_view_pr: snap.map(|s| {
                Box::new(p::SlideViewProperties {
                    c_sld_view_pr: Some(Box::new(p::CommonSlideViewProperties {
                        snap_to_grid: s,
                        ..Default::default()
                    })),
                    ..Default::default()
                })
            }),
            grid_spacing: spacing.map(|s| {
                Box::new(a::PositiveSize2D {
                    cx: Some(Emu(s)),
                    cy: Some(Emu(s)),
                    ..Default::default()
                })
            }),
            ..Default::default()
        }
    }

    #[test]
    fn no_view_properties_snap_nothing_at_the_new_presentations_spacing() {
        assert_eq!(
            SnapGrid::of(None),
            SnapGrid {
                snap: false,
                spacing: (72_008, 72_008)
            }
        );
    }

    #[test]
    fn snapping_is_on_only_where_the_common_properties_do_not_turn_it_off() {
        assert!(!SnapGrid::of(Some(&view(Some(Some(false)), Some(72_008)))).snap);
        assert!(SnapGrid::of(Some(&view(Some(None), None))).snap);
        assert!(SnapGrid::of(Some(&view(Some(Some(true)), None))).snap);
        assert!(!SnapGrid::of(Some(&view(None, Some(72_008)))).snap);
    }

    #[test]
    fn guides_read_upright_unless_they_say_horizontal() {
        let mut v = view(Some(None), None);
        if let Some(s) = v.slide_view_pr.as_deref_mut()
            && let Some(c) = s.c_sld_view_pr.as_deref_mut()
        {
            c.guide_lst = Some(Box::new(p::GuideList {
                guide: vec![
                    p::Guide {
                        orient: Some(p::Direction::Horz),
                        pos: Some(Emu(2160)),
                        ..Default::default()
                    },
                    p::Guide {
                        pos: Some(Emu(3840)),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }));
        }
        assert_eq!(
            guides(Some(&v)),
            vec![
                GuideLine {
                    horizontal: true,
                    pos: 2160
                },
                GuideLine {
                    horizontal: false,
                    pos: 3840
                }
            ]
        );
        assert!(guides(None).is_empty());
    }

    #[test]
    fn the_spacing_is_read_as_written() {
        assert_eq!(
            SnapGrid::of(Some(&view(None, Some(76_200)))).spacing,
            (76_200, 76_200)
        );
    }
}
