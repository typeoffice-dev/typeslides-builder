//! How the build list of a slide's timing lists an effect on a shape with text
//! (`testing/powerpoint-probes/effect-options`).

use std::collections::BTreeMap;

use super::nodes::number;
use typecore_registry::node::Prop;

/// What the build list says of an effect.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Listed {
    /// Nothing: a change of the shape's own fill or line colour is no build.
    Not,
    /// That it is on the shape's text, without the background: a change of the text's colour or
    /// size.
    Text,
    /// That it is on the shape, its background included.
    Shape,
}

impl Listed {
    /// How the effect of the time node `ctn` is listed.
    pub(crate) fn of(ctn: &BTreeMap<String, Prop>) -> Self {
        let emphasis =
            matches!(ctn.get("presetClass"), Some(Prop::String(class)) if class == "emph");
        match number(ctn.get("presetId")).map(|id| id as i64) {
            Some(1 | 7) if emphasis => Listed::Not,
            Some(3 | 4) if emphasis => Listed::Text,
            _ => Listed::Shape,
        }
    }
}
