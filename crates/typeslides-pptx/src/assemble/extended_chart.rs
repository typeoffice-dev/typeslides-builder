//! Extended chart parts: each written as `ppt/charts/chartExN.xml`, its chart style and
//! chart colors parts beside it as `styleN.xml` and `colorsN.xml`, related from it, and its
//! theme override, which takes the number after the charts' (`ppt/theme/themeOverrideN.xml`).

use typeslides_model::deck::Deck;

use super::{AssembleError, Builder, Names, Overrides, Relationships, content_type, rel, relative};
use crate::Root;
use typecore_package::DrawingRoot;

/// The part names of the deck's extended charts, in deck order.
pub(super) fn names(deck: &Deck) -> Vec<String> {
    (1..=deck.extended_charts.len())
        .map(|n| format!("ppt/charts/chartEx{n}.xml"))
        .collect()
}

/// Writes every extended chart part with the parts beside it and its relationships;
/// `overrides` are the theme override parts written before.
pub(super) fn write(
    b: &mut Builder,
    names: &Names,
    deck: &Deck,
    overrides: &mut Overrides,
) -> Result<(), AssembleError> {
    for (i, chart) in deck.extended_charts.iter().enumerate() {
        let number = i + 1;
        let name = names.extended_charts[i].clone();
        b.typed(
            name.clone(),
            content_type::CHART_EX,
            Root::Drawing(DrawingRoot::ExtendedChart(Box::new(chart.chart.clone()))),
        );
        let mut rels = Relationships::avoiding(&chart.rels);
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
            b.write(names, overrides.related(&name, &mut rels, o))?;
        }
        b.rels(names, &name, rels, &chart.rels, None)?;
    }
    Ok(())
}
