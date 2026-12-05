//! Animated GIF pictures in the show (`docs/design/playback.md`, 「움직이는 GIF」): each GIF of
//! a drawn slide whose file holds more than one frame is drawn at the frame its time on the
//! show clock reaches, from when the slide started. The frames are decoded once per file and
//! held only while a slide drawn shows the file.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_draw::{Alpha, DisplayList, ImageData, ImageFormat, ImageId, Item, Picture};
use typecore_image::{GifAnimation, gif_animation};

/// The most bytes of decoded frames one picture's animation holds: 64 MiB, 160 frames of a
/// 320 by 320 picture. A GIF past it is drawn still.
pub const ANIMATION_BUDGET: usize = 64 * 1024 * 1024;

/// The most bytes of decoded frames held for the GIFs of the slides drawn: 128 MiB.
pub const ANIMATIONS_BUDGET: usize = 128 * 1024 * 1024;

/// A GIF file and its animation, `None` for one drawn still.
type Held = (Arc<[u8]>, Option<Arc<GifAnimation>>);

/// The animations of the GIFs drawn, by file.
#[derive(Clone, Debug, Default)]
pub struct Animated {
    /// By the address of the file's bytes, which the entry holds so the address stays its own.
    held: BTreeMap<usize, Held>,
}

impl Animated {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The animations held.
    #[must_use]
    pub fn held(&self) -> usize {
        self.held.values().filter(|(_, a)| a.is_some()).count()
    }

    /// Draws each animated GIF of `list` at its frame `ms` after the slide started: a picture
    /// of the GIF draws the frame, a new image of the list's table, so the picture's item
    /// differs from frame to frame and a drawing that keeps unchanged items redraws only it. How
    /// long until a frame changes, `None` when none will. The animations of files `list` does not
    /// show are let go.
    pub fn apply(&mut self, list: &mut DisplayList, ms: u64) -> Option<u64> {
        let mut gifs: BTreeMap<ImageId, Arc<[u8]>> = BTreeMap::new();
        pictures(&list.items, &mut |p| {
            if let Some(image) = list.image(p.image())
                && image.format == ImageFormat::Gif
            {
                gifs.insert(p.image(), Arc::clone(&image.bytes));
            }
        });
        let shown: Vec<usize> = gifs.values().map(|b| b.as_ptr() as usize).collect();
        self.held.retain(|k, _| shown.contains(k));
        let mut next: Option<u64> = None;
        let mut frames: BTreeMap<ImageId, ImageId> = BTreeMap::new();
        for (id, bytes) in gifs {
            let key = bytes.as_ptr() as usize;
            if !self.held.contains_key(&key) {
                let used: usize = self
                    .held
                    .values()
                    .filter_map(|(_, a)| a.as_ref())
                    .map(|a| a.held_bytes())
                    .fold(0usize, usize::saturating_add);
                let budget = ANIMATION_BUDGET.min(ANIMATIONS_BUDGET.saturating_sub(used));
                let animation = gif_animation(&bytes, budget).ok().flatten().map(Arc::new);
                self.held.insert(key, (bytes, animation));
            }
            let Some((_, Some(animation))) = self.held.get(&key) else {
                continue;
            };
            let (frame, left) = animation.at(ms);
            if let Some(left) = left {
                next = Some(next.map_or(left, |n| n.min(left)));
            }
            // The first frame is the picture the GIF draws still.
            if frame == 0 {
                continue;
            }
            let Ok(data) = ImageData::rgba8(
                animation.width,
                animation.height,
                Alpha::Straight,
                Arc::clone(&animation.frames[frame].pixels),
            ) else {
                continue;
            };
            if let Some(to) = list.add_image(data) {
                frames.insert(id, to);
            }
        }
        if !frames.is_empty() {
            remap(&mut list.items, &frames);
        }
        next
    }
}

/// Every picture of `items`, in groups too.
fn pictures(items: &[Item], see: &mut impl FnMut(&Picture)) {
    for item in items {
        match item {
            Item::Picture(p) => see(p),
            Item::Group(g) => pictures(&g.items, see),
            Item::Path(_) | Item::Glyphs(_) | Item::Warp(_) => {}
        }
    }
}

/// `items` with every picture of an image `map` names drawing the image it maps to.
fn remap(items: &mut [Item], map: &BTreeMap<ImageId, ImageId>) {
    for item in items {
        match item {
            Item::Picture(p) => {
                if let Some(to) = map.get(&p.image())
                    && let Ok(mut moved) = Picture::new(*to, p.dest(), p.source())
                {
                    moved.opacity = p.opacity;
                    *p = moved;
                }
            }
            Item::Group(g) => remap(&mut g.items, map),
            Item::Path(_) | Item::Glyphs(_) | Item::Warp(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use gif::{DisposalMethod, Encoder, Frame, Repeat};
    use typecore_draw::{Group, Rect};

    use super::*;

    /// A 1 by 1 GIF of red then green, `delay` hundredths each, looping without end.
    fn blink(delay: u16) -> Vec<u8> {
        let palette = [255, 0, 0, 0, 255, 0];
        let mut out = Vec::new();
        {
            let mut encoder = Encoder::new(&mut out, 1, 1, &palette).expect("a header");
            encoder.set_repeat(Repeat::Infinite).expect("loops");
            for index in [0u8, 1] {
                let frame = Frame {
                    width: 1,
                    height: 1,
                    delay,
                    dispose: DisposalMethod::Keep,
                    buffer: Cow::Owned(vec![index]),
                    ..Frame::default()
                };
                encoder.write_frame(&frame).expect("a frame");
            }
        }
        out
    }

    fn list(gif: &[u8]) -> DisplayList {
        let mut list = DisplayList::new(10.0, 10.0).expect("a list");
        let id = list
            .add_image(ImageData {
                format: ImageFormat::Gif,
                bytes: Arc::from(gif),
                width: 1,
                height: 1,
            })
            .expect("an id");
        let picture = Picture::new(id, Rect::new(0.0, 0.0, 10.0, 10.0), None).expect("a picture");
        list.items
            .push(Item::Group(Group::new(vec![Item::Picture(picture)])));
        list
    }

    /// The bytes of the image the list's one picture draws.
    fn drawn(list: &DisplayList) -> Vec<u8> {
        let mut id = None;
        pictures(&list.items, &mut |p| id = Some(p.image()));
        list.image(id.expect("a picture"))
            .expect("its image")
            .bytes
            .to_vec()
    }

    #[test]
    fn an_animated_gif_is_drawn_at_the_frame_its_time_reaches() {
        let bytes = blink(50);
        let rest = list(&bytes);
        let mut animated = Animated::new();
        let mut at = rest.clone();
        assert_eq!(animated.apply(&mut at, 120), Some(380));
        assert_eq!(at, rest, "the first frame is the GIF itself");
        let mut at = rest.clone();
        assert_eq!(animated.apply(&mut at, 600), Some(400));
        assert_eq!(drawn(&at), vec![0, 255, 0, 255]);
        assert_ne!(
            at.items, rest.items,
            "the picture's item changed with its frame"
        );
        assert_eq!(animated.held(), 1, "decoded once");
        let mut other = DisplayList::new(10.0, 10.0).expect("a list");
        assert_eq!(animated.apply(&mut other, 0), None);
        assert_eq!(animated.held(), 0, "let go with the slide that showed it");
    }
}
