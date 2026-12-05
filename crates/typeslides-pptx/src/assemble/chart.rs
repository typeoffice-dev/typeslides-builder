//! Chart parts: each written as `ppt/charts/chartN.xml` with its relationships, and beside
//! it its chart style and chart colors parts, the drawing of its user shapes and its theme
//! override.
//!
//! The style and colors parts are numbered after the extended charts' (`styleN.xml`,
//! `colorsN.xml`), so the two kinds of chart never name one part; the drawings are
//! `ppt/drawings/drawingN.xml` in chart order. A theme override takes the number after the
//! layouts' and slides' (`ppt/theme/themeOverrideN.xml`).

use typecore_model::schema::c;
use typeslides_model::deck::Deck;

use super::{AssembleError, Builder, Names, Relationships, content_type, rel, relative};
use crate::Root;
use typecore_package::DrawingRoot;

/// Writes every chart part with the parts beside it and its relationships; `overrides` is
/// the number of theme override parts written before.
pub(super) fn write(
    b: &mut Builder,
    names: &Names,
    deck: &Deck,
    mut overrides: usize,
) -> Result<(), AssembleError> {
    let mut drawings = 0;
    for (i, chart) in deck.charts.iter().enumerate() {
        let number = deck.extended_charts.len() + i + 1;
        let name = names.charts[i].clone();
        let mut rels = Relationships::avoiding(&chart.rels);
        let mut space = chart.chart.clone();
        space.user_shapes = None;
        if let Some(user_shapes) = &chart.user_shapes {
            drawings += 1;
            let drawing_name = format!("ppt/drawings/drawing{drawings}.xml");
            let id = rels.add(rel::CHART_USER_SHAPES, relative(&name, &drawing_name));
            space.user_shapes = Some(Box::new(c::RelId {
                r_id: Some(id),
                ..c::RelId::default()
            }));
            b.typed(
                drawing_name.clone(),
                content_type::CHART_DRAWING,
                Root::Drawing(DrawingRoot::ChartDrawing(Box::new(
                    user_shapes.drawing.clone(),
                ))),
            );
            b.rels(
                names,
                &drawing_name,
                Relationships::avoiding(&user_shapes.rels),
                &user_shapes.rels,
                None,
            )?;
        }
        if let Some(style) = &chart.style {
            let style_name = format!("ppt/charts/style{number}.xml");
            rels.add(rel::CHART_STYLE, relative(&name, &style_name));
            b.typed(
                style_name,
                content_type::CHART_STYLE,
                Root::Drawing(DrawingRoot::ChartStyle(Box::new(style.clone()))),
            );
        }
        if let Some(colors) = &chart.colors {
            let colors_name = format!("ppt/charts/colors{number}.xml");
            rels.add(rel::CHART_COLOR_STYLE, relative(&name, &colors_name));
            b.typed(
                colors_name,
                content_type::CHART_COLOR_STYLE,
                Root::Drawing(DrawingRoot::ChartColorStyle(Box::new(colors.clone()))),
            );
        }
        if let Some(o) = &chart.theme_override {
            overrides += 1;
            let override_name = format!("ppt/theme/themeOverride{overrides}.xml");
            rels.add(rel::THEME_OVERRIDE, relative(&name, &override_name));
            b.typed(
                override_name,
                content_type::THEME_OVERRIDE,
                Root::Drawing(DrawingRoot::ThemeOverride(Box::new(o.clone()))),
            );
        }
        b.typed(
            name.clone(),
            content_type::CHART,
            Root::Drawing(DrawingRoot::Chart(Box::new(space))),
        );
        b.rels(names, &name, rels, &chart.rels, Some(i))?;
    }
    Ok(())
}
