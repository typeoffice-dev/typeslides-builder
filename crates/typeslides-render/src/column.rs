//! A placeholder's words set in a pane's column, as the notes pane and the outline set them: its
//! box the column, its text unrotated and wrapped across that width with no inset and no fit of
//! its own, and every run, line break, field and paragraph end at the pane's one size and in the
//! pane's faces. A letter typed or composed into the words takes the faces of the run or the
//! paragraph end it stands in, so it is drawn in the pane's faces too.

use typecore_model::schema::a;
use typecore_ooxml::value::{Emu, FontSize};
use typeslides_model::schema::p;

/// EMU in a px at 96 px to the inch.
const EMU_PER_PX: f64 = 9525.0;

/// `px` in EMU.
fn emu(px: f64) -> Emu {
    Emu((px * EMU_PER_PX).round() as i64)
}

/// `shape` with its words set across a column `width` px wide, its box at (`x`, `y`) px and
/// `height` px tall.
pub(crate) fn in_column(
    shape: &p::Shape,
    (x, y): (f64, f64),
    (width, height): (f64, f64),
) -> p::Shape {
    let mut shape = shape.clone();
    place(&mut shape, (x, y), (width, height));
    if let Some(text) = shape.tx_body.as_deref_mut() {
        text.body_pr = Some(Box::new(a::TextBodyProperties {
            wrap: Some(a::TextWrappingType::Square),
            l_ins: Some(Emu(0)),
            t_ins: Some(Emu(0)),
            r_ins: Some(Emu(0)),
            b_ins: Some(Emu(0)),
            num_col: Some(1),
            vert: Some(a::TextVerticalType::Horz),
            anchor: Some(a::TextAnchoringType::T),
            rot: None,
            choice: Some(a::TextBodyPropertiesChoiceChoice::NoAutofit(Box::default())),
            ..a::TextBodyProperties::default()
        }));
    }
    shape
}

/// Puts the box of `shape` at (`x`, `y`) px, `width` by `height` px, unturned.
pub(crate) fn place(shape: &mut p::Shape, (x, y): (f64, f64), (width, height): (f64, f64)) {
    let sp_pr = shape.sp_pr.get_or_insert_with(Box::default);
    sp_pr.xfrm = Some(Box::new(a::Transform2D {
        off: Some(Box::new(a::Point2D {
            x: Some(emu(x)),
            y: Some(emu(y)),
            ..a::Point2D::default()
        })),
        ext: Some(Box::new(a::PositiveSize2D {
            cx: Some(emu(width)),
            cy: Some(emu(height)),
            ..a::PositiveSize2D::default()
        })),
        ..a::Transform2D::default()
    }));
}

/// The one size and the faces a pane sets every word in.
pub(crate) struct ColumnWords {
    size: FontSize,
    latin: Option<Box<a::TextFont>>,
    ea: Option<Box<a::TextFont>>,
}

impl ColumnWords {
    /// Words at `size_pt` points: Latin and complex-script characters in `family`, East Asian
    /// ones in `family_ea`, or in `family` where that names none. Characters neither names a face
    /// for stay in the faces the words resolve to.
    pub(crate) fn new(size_pt: f64, family: Option<&str>, family_ea: Option<&str>) -> Self {
        let face = |family: Option<&str>| {
            family.map(|f| {
                Box::new(a::TextFont {
                    typeface: Some(f.to_owned()),
                    ..a::TextFont::default()
                })
            })
        };
        ColumnWords {
            size: FontSize((size_pt * 100.0).round() as i64),
            latin: face(family),
            ea: face(family_ea.or(family)),
        }
    }

    /// Sets every run, line break, field and the end of `paragraph` in these words, and `also`
    /// what the pane sets beside.
    pub(crate) fn set(
        &self,
        paragraph: &mut a::TextParagraph,
        also: impl Fn(&mut a::TextCharacterProperties),
    ) {
        let set = |props: &mut Option<Box<a::TextCharacterProperties>>| {
            let props = props.get_or_insert_with(Box::default);
            props.sz = Some(self.size);
            if self.latin.is_some() {
                props.latin.clone_from(&self.latin);
                props.cs.clone_from(&self.latin);
            }
            if self.ea.is_some() {
                props.ea.clone_from(&self.ea);
            }
            also(props);
        };
        for child in &mut paragraph.choice {
            match child {
                a::TextParagraphChoiceChoice::R(r) => set(&mut r.r_pr),
                a::TextParagraphChoiceChoice::Br(b) => set(&mut b.r_pr),
                a::TextParagraphChoiceChoice::Fld(f) => set(&mut f.r_pr),
                a::TextParagraphChoiceChoice::M(_) => {}
            }
        }
        set(&mut paragraph.end_para_r_pr);
    }
}
