//! The slide's background: one fill over the whole slide, over a white page
//! where it lets anything through (SlideGlance 1's `slide/background.rs`).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Clip, EdgeMode, Fill, FillRule, Group, Item, Opacity, Paint, Path, PathItem, Picture,
    Rect,
};
use typecore_model::resolve::{Fill as ModelFill, SchemaColor};
use typeslides_model::resolve::{Background, Placed, Scope};
use typeslides_model::schema::p;

use super::Renderer;
use crate::grayscale::{self, ColourMode};
use typecore_render::error::RenderError;
use typecore_render::fill::picture::dress_all;
use typecore_render::fill::rect_path::rect_path_pattern;
use typecore_render::fill::stops::gradient_stops;
use typecore_render::fill::tile::TiledPicture;
use typecore_render::fill::{Notes, Placement, paint};
use typecore_render::spec::{FillSpec, GradientSpec, Paints, PictureSpec};
use typecore_render::transform::Frame;

/// The key the background's not-drawn notes carry.
const BACKGROUND_KEY: &str = "background";

fn white() -> ResolvedColor {
    ResolvedColor::new(Rgb::new(255, 255, 255), 1.0)
}

/// A full-slide rectangle of `paint`, with crisp edges.
fn slide_rect(width: f64, height: f64, paint: Paint) -> Result<Item, RenderError> {
    let mut item = PathItem::filled(
        Path::rect(Rect::new(0.0, 0.0, width, height))?,
        Fill {
            paint,
            rule: FillRule::NonZero,
        },
    );
    item.edges = EdgeMode::Crisp;
    Ok(Item::Path(item))
}

/// The background of the part `scope` draws, `tree` its shape tree (whose
/// title a `@shadeToTitle` gradient runs from), drawn; sets what a shape showing the
/// background through itself paints, in `colour`.
pub(crate) fn draw(
    r: &mut Renderer<'_>,
    colour: ColourMode,
    scope: &Scope<'_>,
    tree: Option<&p::GroupShape>,
    width: f64,
    height: f64,
) -> Result<Vec<Item>, RenderError> {
    let items = draw_in_colour(r, scope, tree, width, height)?;
    if colour == ColourMode::Colour {
        return Ok(items);
    }
    let mode = scope.background_bw_mode();
    let mut toned = Vec::with_capacity(items.len());
    for item in items {
        toned.extend(grayscale::background(item, colour, mode)?);
    }
    if let Some(paint) = &mut r.background {
        let Some(Item::Path(rect)) =
            grayscale::background(slide_rect(width, height, paint.clone())?, colour, mode)?
        else {
            return Ok(toned);
        };
        if let Some(fill) = rect.fill {
            *paint = fill.paint;
        }
    }
    Ok(toned)
}

/// [`draw`] in colour.
fn draw_in_colour(
    r: &mut Renderer<'_>,
    scope: &Scope<'_>,
    tree: Option<&p::GroupShape>,
    width: f64,
    height: f64,
) -> Result<Vec<Item>, RenderError> {
    let plain = |r: &mut Renderer<'_>| -> Result<Vec<Item>, RenderError> {
        r.background = Some(Paint::Solid(white()));
        Ok(vec![slide_rect(width, height, Paint::Solid(white()))?])
    };
    let Some(applied) = scope.background() else {
        return plain(r);
    };
    // A background's picture is found through the part that states it.
    let rels = scope.rels(applied.source);
    let paints = Paints {
        palette: &r.palette,
        rels,
        resources: r.resources,
        linked: r.linked,
        pictures: &r.pictures,
    };
    let (fill, shade_to_title) = match applied.value {
        // A background stating an effect container draws nothing, the master's included:
        // PowerPoint 16.114 for Mac left the page white for a slide whose `p:bgPr` held an
        // `a:effectDag`, empty or not, over a yellow master, and drew one holding an
        // `a:effectLst` (`testing/powerpoint-probes/not-drawn`, `same-background-dag`).
        Background::Properties(props)
            if matches!(
                props.effect_properties,
                Some(p::BackgroundPropertiesEffectPropertiesChoice::EffectDag(_))
            ) =>
        {
            return plain(r);
        }
        Background::Properties(props) => {
            let fill = props
                .fill_properties
                .as_ref()
                .map_or(ModelFill::None, ModelFill::from);
            (paints.fill(fill, None)?, props.shade_to_title == Some(true))
        }
        Background::Themed(themed) => (
            paints.fill(
                themed.value,
                themed.placeholder_color.map(SchemaColor::from),
            )?,
            false,
        ),
    };
    // An explicit `a:noFill` background is drawn as no background: white.
    if matches!(fill, FillSpec::None) {
        return plain(r);
    }
    let mut notes = Notes::new();
    // Where a background lets anything through (a picture inset from the
    // slide's edges, a transparent picture, colour or stop) what shows is
    // white: PowerPoint draws a background over a white page
    // (probes/background.pptx slides 8, 14 and 15).
    let mut items = Vec::new();
    if !is_opaque(&fill) {
        items.push(slide_rect(width, height, Paint::Solid(white()))?);
    }
    match &fill {
        FillSpec::Picture(pic) => {
            r.background = None;
            let drawn = match &pic.tile {
                Some(_) => background_tile(r, pic, width, height)?,
                None => background_picture(r, pic, width, height)?,
            };
            // The blip's colour effects recolour the picture: a layout's
            // `duotone` background draws in its two colours (TypeSlides
            // 1's template-showcase use case, slide 2). The alpha fades the
            // whole background.
            let drawn = dress_all(drawn, pic.effects.as_deref(), 1.0, &mut r.list, &mut notes)?;
            items.extend(faded(drawn, pic.alpha)?);
        }
        FillSpec::Gradient(g) if shade_to_title => {
            let shaded = match title_box(scope, tree) {
                Some(title) => shade_to_title_rect(g, title, width, height)?,
                None => None,
            };
            let whole = paint_whole(r, &fill, width, height, &mut notes)?;
            match shaded {
                // The shading is four pieces, not one fill a shape can
                // borrow; a shape showing the background through itself
                // takes the gradient as the file states it.
                Some(item) => {
                    r.background = whole;
                    items.push(item);
                }
                None => {
                    if let Some(p) = &whole {
                        items.push(slide_rect(width, height, p.clone())?);
                    }
                    r.background = whole;
                }
            }
        }
        _ => {
            let whole = paint_whole(r, &fill, width, height, &mut notes)?;
            if let Some(p) = &whole {
                items.push(slide_rect(width, height, p.clone())?);
            }
            r.background = whole;
        }
    }
    r.notes(BACKGROUND_KEY, notes)?;
    Ok(items)
}

/// `items` in a group of `alpha` opacity, as `a:alphaModFix` fades a
/// picture background (probes/background.pptx slide 14).
fn faded(items: Vec<Item>, alpha: f64) -> Result<Vec<Item>, RenderError> {
    if alpha >= 1.0 || items.is_empty() {
        return Ok(items);
    }
    let mut group = Group::new(items);
    group.opacity = Opacity::new(alpha.clamp(0.0, 1.0))?;
    Ok(vec![Item::Group(group)])
}

/// The paint of `fill` over the whole slide; its size reaches the fill so a
/// path gradient stays round.
fn paint_whole(
    r: &mut Renderer<'_>,
    fill: &FillSpec,
    width: f64,
    height: f64,
    notes: &mut Notes,
) -> Result<Option<Paint>, RenderError> {
    let path = Path::rect(Rect::new(0.0, 0.0, width, height))?;
    let placement = Placement {
        size: Some((width, height)),
        rotation: 0.0,
        to_page: None,
    };
    paint(fill, &path, placement, &mut r.list, notes)
}

/// Whether `fill` covers the whole slide with no transparency, so no white
/// page needs to go under it. A picture is never taken as opaque: whether
/// it is depends on its pixels, its crop and its inset.
fn is_opaque(fill: &FillSpec) -> bool {
    match fill {
        FillSpec::Solid(c) => c.alpha >= 1.0,
        FillSpec::Gradient(g) => g.stops.iter().all(|s| s.color.alpha >= 1.0),
        FillSpec::Pattern(p) => p.foreground.alpha >= 1.0 && p.background.alpha >= 1.0,
        FillSpec::Picture(_) | FillSpec::None | FillSpec::Unsupported(_) => false,
    }
}

/// The box, in slide pixels, of the slide's title placeholder (`title` or
/// `ctrTitle`) among its own shapes; `None` when it has none.
fn title_box(scope: &Scope<'_>, tree: Option<&p::GroupShape>) -> Option<(f64, f64, f64, f64)> {
    let tree = tree?;
    tree.choice.iter().find_map(|child| {
        let p::GroupShapeChoiceChoice::Sp(shape) = child else {
            return None;
        };
        let placed = Placed::Shape(shape);
        let ty = placed.placeholder()?.type_.as_ref()?;
        if !matches!(ty, p::PlaceholderType::Title | p::PlaceholderType::CtrTitle) {
            return None;
        }
        let frame = Frame::of(scope.transform(placed)?.value);
        Some((frame.x, frame.y, frame.w, frame.h))
    })
}

/// A `@shadeToTitle` gradient background on a slide with a title, as
/// PowerPoint draws probes/background.pptx slide 4: the gradient's own
/// direction is dropped and it runs from the title's box (its first stop)
/// out to each edge of the slide (its last), the rectangular path gradient
/// with the title's box as its focus. On a slide with no title the
/// attribute changes nothing (slide 3 against slide 2). `None` when the
/// title box is empty or not inside the slide.
fn shade_to_title_rect(
    gradient: &GradientSpec,
    (x, y, w, h): (f64, f64, f64, f64),
    width: f64,
    height: f64,
) -> Result<Option<Item>, RenderError> {
    let (left, top, right, bottom) = (x, y, x + w, y + h);
    let inside =
        w > 0.0 && h > 0.0 && left >= 0.0 && top >= 0.0 && right <= width && bottom <= height;
    let Some(stops) = gradient_stops(gradient)? else {
        return Ok(None);
    };
    if !inside {
        return Ok(None);
    }
    let paint = rect_path_pattern(
        &stops,
        (0.0, 0.0, width, height),
        (left, top, right, bottom),
        Affine::IDENTITY,
    )?;
    Ok(Some(slide_rect(width, height, paint)?))
}

/// A tiled picture background (`a:tile`), as PowerPoint draws it on
/// probes/background.pptx slides 9 to 13: each tile is the picture at its
/// own size (its pixels at the resolution its file states, 144 dpi where it
/// states none: a 64 by 48 pixel PNG with no `pHYs` tiles at 42.67 by 32
/// slide pixels, slides 11 and 13) scaled by `sx` and `sy`, the first one
/// placed by `algn` against the slide and moved by `tx` and `ty`, and under
/// `flip` every other tile along that axis is the picture mirrored.
fn background_tile(
    r: &mut Renderer<'_>,
    pic: &PictureSpec,
    width: f64,
    height: f64,
) -> Result<Vec<Item>, RenderError> {
    let Some(tile) = &pic.tile else {
        return Ok(Vec::new());
    };
    let (nat_w, nat_h) = pic.data.natural_size();
    let tile_w = nat_w * tile.sx;
    let tile_h = nat_h * tile.sy;
    if !(tile_w > 0.0 && tile_h > 0.0) {
        return Ok(Vec::new());
    }
    let Some(image) = r.list.add_image(pic.data.image.clone()) else {
        return Ok(Vec::new());
    };
    let (fx, fy) = tile.align;
    let pattern = TiledPicture {
        image,
        tile: (tile_w, tile_h),
        origin: (
            (width - tile_w) * fx + tile.tx,
            (height - tile_h) * fy + tile.ty,
        ),
        mirror: (tile.flip.x, tile.flip.y),
        area: (0.0, 0.0, width, height),
        transform: Affine::IDENTITY,
    }
    .pattern()?;
    Ok(match pattern {
        Some(p) => vec![slide_rect(width, height, Paint::Pattern(Box::new(p)))?],
        None => Vec::new(),
    })
}

/// A stretched picture background: `srcRect` crops the picture and
/// `stretch`'s fill rectangle places it on the slide, each on its own.
fn background_picture(
    r: &mut Renderer<'_>,
    pic: &PictureSpec,
    width: f64,
    height: f64,
) -> Result<Vec<Item>, RenderError> {
    let Some(image) = r.list.add_image(pic.data.image.clone()) else {
        return Ok(Vec::new());
    };
    let s = pic.stretch.unwrap_or_default();
    let draw = Rect::new(
        width * s.left,
        height * s.top,
        width * (1.0 - s.left - s.right),
        height * (1.0 - s.top - s.bottom),
    );
    let Some(src) = pic.src_rect else {
        return Ok(match Picture::new(image, draw, None) {
            Ok(picture) => vec![Item::Picture(picture)],
            // A fill rectangle leaving no area draws nothing.
            Err(_) => Vec::new(),
        });
    };
    let visible_x = 1.0 - src.left - src.right;
    let visible_y = 1.0 - src.top - src.bottom;
    if visible_x <= 0.0 || visible_y <= 0.0 {
        // A crop keeping nothing draws white in the drawing area.
        let mut item = PathItem::filled(
            Path::rect(draw)?,
            Fill {
                paint: Paint::Solid(white()),
                rule: FillRule::NonZero,
            },
        );
        item.edges = EdgeMode::Crisp;
        return Ok(vec![Item::Path(item)]);
    }
    let scaled_w = draw.width / visible_x;
    let scaled_h = draw.height / visible_y;
    let placed = Rect::new(
        draw.x - src.left * scaled_w,
        draw.y - src.top * scaled_h,
        scaled_w,
        scaled_h,
    );
    let Ok(picture) = Picture::new(image, placed, None) else {
        return Ok(Vec::new());
    };
    let mut group = Group::new(vec![Item::Picture(picture)]);
    group.clip = Some(Clip {
        path: Path::rect(draw)?,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    Ok(vec![Item::Group(group)])
}
