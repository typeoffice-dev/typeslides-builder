//! What later versions add to the text styles: marks of paragraphs and further fonts for each level
//! of a text type, stated by the document and over them by a master ([MS-PPT] 2.9.37 to 2.9.40), and
//! beneath every style by the document (2.9.74 and 2.9.75).

use std::collections::BTreeMap;

use super::{FurtherFonts, Mark, read_mark, read_next, read_run_fonts};
use crate::binary::record::{Record, kind, u16_at};
use crate::binary::sheet::program_tag;
use crate::binary::text::{Chars, MasterStyle, Para};

/// The levels a text style states at most.
const LEVELS: u16 = 5;

/// What one level adds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Level {
    mark: Option<Mark>,
    fonts: Option<FurtherFonts>,
}

/// What a document or a master adds to its text styles, by the text type and the level.
#[derive(Debug, Default)]
pub(crate) struct FurtherStyles {
    levels: BTreeMap<(u16, usize), Level>,
    beneath: Level,
}

impl FurtherStyles {
    /// What the tags of `holder` state, a master or the document's list of further settings.
    pub fn read(holder: &Record<'_>) -> FurtherStyles {
        let mut styles = FurtherStyles::default();
        for r in program_tag(holder, "___PPT9")
            .iter()
            .flat_map(|tag| tag.held())
        {
            match r.kind {
                kind::TX_MASTER_STYLE_9_ATOM => {
                    let level = |data: &[u8], at| {
                        let (mark, at) = read_mark(data, at)?;
                        Some((mark, read_next(data, at)?.1))
                    };
                    for (n, mark) in read_levels(&r, level) {
                        styles.levels.entry((r.instance, n)).or_default().mark = mark;
                    }
                }
                // The properties of the characters stand before those of the paragraph here.
                kind::TEXT_DEFAULTS_9_ATOM => {
                    let mark = read_next(r.data, 0).and_then(|(_, at)| read_mark(r.data, at));
                    styles.beneath.mark = mark.and_then(|(mark, _)| mark);
                }
                _ => {}
            }
        }
        for r in program_tag(holder, "___PPT10")
            .iter()
            .flat_map(|tag| tag.held())
        {
            match r.kind {
                kind::TX_MASTER_STYLE_10_ATOM => {
                    for (n, fonts) in read_levels(&r, read_run_fonts) {
                        styles.levels.entry((r.instance, n)).or_default().fonts = stated(fonts);
                    }
                }
                kind::TEXT_DEFAULTS_10_ATOM => {
                    styles.beneath.fonts = read_run_fonts(r.data, 0).and_then(|(f, _)| stated(f));
                }
                _ => {}
            }
        }
        styles
    }

    /// Gives the levels of `style`, the one of text type `ty`, what is stated for them.
    pub fn add_to(&self, ty: u16, style: &mut MasterStyle) {
        for (n, (para, chars)) in style.levels.iter_mut().enumerate() {
            let stated = self.levels.get(&(ty, n)).copied().unwrap_or_default();
            para.mark = stated.mark.or(para.mark);
            chars.further = stated.fonts.or(chars.further);
        }
    }

    /// Gives what lies beneath every style what is stated for it.
    pub fn add_beneath(&self, para: &mut Para, chars: &mut Chars) {
        para.mark = self.beneath.mark.or(para.mark);
        chars.further = self.beneath.fonts.or(chars.further);
    }
}

/// The fonts where there are any.
fn stated(fonts: FurtherFonts) -> Option<FurtherFonts> {
    (fonts != FurtherFonts::default()).then_some(fonts)
}

/// The levels of the text style `style`, each read by `level` where the one before it ends. One that
/// cannot be read ends them.
fn read_levels<T>(
    style: &Record<'_>,
    level: impl Fn(&[u8], usize) -> Option<(T, usize)>,
) -> Vec<(usize, T)> {
    let count = u16_at(style.data, 0).unwrap_or(0).min(LEVELS);
    let mut at = 2;
    let mut levels = Vec::new();
    for n in 0..usize::from(count) {
        let Some((read, end)) = level(style.data, at) else {
            break;
        };
        levels.push((n, read));
        at = end;
    }
    levels
}

#[cfg(test)]
mod tests;
