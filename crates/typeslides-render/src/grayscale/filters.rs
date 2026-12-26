//! The colours a filter holds: a shadow's and a glow's, a fill laid over an element, and what a
//! picture's own effects make of it.
//!
//! A filter does not say what a colour in it is for, and what the colour is cut to does. A
//! shadow's is cut to the element's silhouette, moved or blurred; a glow's to a silhouette grown
//! past its edges; a fill's to the element itself.

use typecore_draw::{
    ColorMatrix, CompositeOp, Filter, FilterSpace, Input, Item, MorphologyOp, Primitive, Transfer,
};
use typecore_render::error::RenderError;

use super::{Rules, Tone, matrix, tone_color, walk};

/// What a colour in a filter is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Shadow,
    Glow,
    Fill,
}

/// `filter`, over a drawing already in its tones, with its own colours toned by `rules` and its
/// result made `last` where the filter changes colours by itself.
pub(super) fn toned(filter: &Filter, rules: Rules, last: Tone) -> Result<Filter, RenderError> {
    let mut primitives = filter.primitives().to_vec();
    let uses: Vec<Use> = (0..primitives.len())
        .map(|index| use_of(&primitives, index))
        .collect();
    for (primitive, used) in primitives.iter_mut().zip(uses) {
        match primitive {
            Primitive::Flood { color } => {
                let tone = match used {
                    Use::Shadow => rules.shadow,
                    Use::Glow => rules.glow,
                    Use::Fill => rules.fill,
                };
                *color = tone_color(*color, tone);
            }
            Primitive::Image { items } => {
                for item in items {
                    walk(item, Rules::all(rules.fill), false)?;
                }
            }
            _ => {}
        }
    }
    let count = primitives.len();
    let mut subregions: Vec<_> = (0..count).map(|i| filter.subregion(i)).collect();
    let mut spaces: Vec<_> = (0..count).map(|i| Some(filter.space_of(i))).collect();
    if let Some(matrix) = matrix(last).filter(|_| recolours(filter)) {
        primitives.push(Primitive::ColorMatrix {
            input: Input::Result(count - 1),
            matrix,
        });
        subregions.push(None);
        spaces.push(Some(FilterSpace::Srgb));
    }
    Ok(Filter::new(filter.region(), primitives)?
        .with_subregions(subregions)?
        .with_primitive_spaces(spaces)?
        .with_space(filter.space())
        .with_kind(filter.kind()))
}

/// Whether `filter` changes the colours it is given, as a picture's duotone and the light on a
/// bevelled face do.
pub(super) fn recolours(filter: &Filter) -> bool {
    filter.primitives().iter().any(|p| match p {
        Primitive::ColorMatrix { matrix, .. } => !takes_alpha(matrix),
        Primitive::ComponentTransfer { r, g, b, .. } => {
            [r, g, b].iter().any(|t| **t != Transfer::Identity)
        }
        _ => false,
    })
}

/// Whether `items` are pictures alone, whose colours are the pictures' own.
pub(super) fn pictures_alone(items: &[Item]) -> bool {
    !items.is_empty()
        && items.iter().all(|item| match item {
            Item::Picture(_) => true,
            Item::Group(g) => pictures_alone(&g.items),
            _ => false,
        })
}

/// What the colour of primitive `index` is for, by the first shape it is cut to.
fn use_of(primitives: &[Primitive], index: usize) -> Use {
    primitives
        .iter()
        .find_map(|p| match p {
            Primitive::Composite {
                input,
                input2,
                op: CompositeOp::In,
            } if *input == Input::Result(index) => Some(cut_to(primitives, *input2)),
            _ => None,
        })
        .unwrap_or(Use::Fill)
}

/// What a colour cut to `shape` is for. Each primitive reads results before its own, so the way
/// back ends at the source.
fn cut_to(primitives: &[Primitive], shape: Input) -> Use {
    let mut at = shape;
    let mut silhouette = false;
    loop {
        let read = match at {
            Input::Result(index) => primitives.get(index),
            Input::SourceAlpha => return Use::Shadow,
            _ => None,
        };
        at = match read {
            Some(Primitive::Morphology {
                op: MorphologyOp::Dilate,
                ..
            }) => return Use::Glow,
            Some(Primitive::Merge { inputs }) if grown(primitives, inputs) => return Use::Glow,
            Some(Primitive::ColorMatrix { input, matrix }) => {
                silhouette |= takes_alpha(matrix);
                *input
            }
            Some(
                Primitive::GaussianBlur { input, .. }
                | Primitive::Offset { input, .. }
                | Primitive::Morphology { input, .. }
                | Primitive::ComponentTransfer { input, .. },
            ) => *input,
            _ if silhouette => return Use::Shadow,
            _ => return Use::Fill,
        };
    }
}

/// Whether `inputs` merged are one image and copies of it moved round it, which grows it.
fn grown(primitives: &[Primitive], inputs: &[Input]) -> bool {
    let Some((first, moved)) = inputs.split_first() else {
        return false;
    };
    !moved.is_empty() && moved.iter().all(|input| {
        let Input::Result(index) = input else {
            return false;
        };
        matches!(primitives.get(*index), Some(Primitive::Offset { input, .. }) if input == first)
    })
}

/// Whether `matrix` keeps no colour of what it is given, its alpha alone.
fn takes_alpha(matrix: &ColorMatrix) -> bool {
    match matrix {
        ColorMatrix::Matrix(m) => m[..15].iter().all(|v| *v == 0.0),
        ColorMatrix::LuminanceToAlpha => true,
        ColorMatrix::Saturate(_) | ColorMatrix::HueRotate(_) => false,
    }
}
