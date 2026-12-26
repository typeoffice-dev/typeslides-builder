//! The words a print puts on a page of its own accord: the number under a handout's slide and
//! the outline's lines. They are black, or the grey PowerPoint prints them in, whatever the
//! deck's colours, and set in the body face of a theme.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Item;
use typecore_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun, WrapMode};
use typecore_model::schema::a;
use typecore_render::error::RenderError;
use typecore_text::applied::{ParagraphPaint, RunPaint, TextFill};
use typecore_units::Pt;
use typeslides_model::resolve::Scope;

use crate::notes::text::{body, text_box};
use crate::slide::Renderer;

/// The faces a theme sets body text in, by the script of the words.
#[derive(Debug, Clone, Default)]
pub(super) struct BodyFaces {
    latin: Option<String>,
    east_asian: Option<String>,
    complex: Option<String>,
}

impl BodyFaces {
    pub(super) fn of(scope: &Scope<'_>) -> Self {
        let minor = scope.font_scheme().and_then(|s| s.minor_font.as_deref());
        let named = |face: Option<&a::TextFont>| {
            face.and_then(|f| f.typeface.clone())
                .filter(|name| !name.is_empty())
        };
        BodyFaces {
            latin: named(minor.and_then(|m| m.latin.as_deref())),
            east_asian: named(minor.and_then(|m| m.ea.as_deref())),
            complex: named(minor.and_then(|m| m.cs.as_deref())),
        }
    }

    /// `text` set in these faces at `size` points.
    pub(super) fn run(&self, text: String, size: f64) -> TextRun {
        TextRun {
            text,
            properties: RunProperties {
                font_size: Some(Pt::new(size)),
                font_family: self.latin.clone(),
                font_family_ea: self.east_asian.clone(),
                font_family_cs: self.complex.clone(),
                ..RunProperties::default()
            },
            field_type: None,
        }
    }
}

/// `runs` as one paragraph that states nothing of its own.
pub(super) fn plain(runs: Vec<TextRun>) -> Paragraph {
    Paragraph {
        runs,
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }
}

/// The grey of `share` of full light, opaque.
pub(super) fn grey(share: u8) -> ResolvedColor {
    ResolvedColor::new(Rgb::new(share, share, share), 1.0)
}

/// `paragraph` on one line of the page `r` draws, in `colour`, the box it is set in starting at
/// (`x`, `y`) points.
pub(super) fn line(
    r: &mut Renderer<'_>,
    scope: &Scope<'_>,
    paragraph: Paragraph,
    colour: ResolvedColor,
    (x, y): (f64, f64),
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let painted = || RunPaint {
        fill: Some(TextFill::Solid(colour)),
        ..RunPaint::default()
    };
    let paint = ParagraphPaint {
        runs: paragraph.runs.iter().map(|_| painted()).collect(),
        end: painted(),
        ..ParagraphPaint::default()
    };
    let mut set = body(vec![paragraph]);
    set.body_properties.wrap = WrapMode::None;
    text_box(r, scope, (set, vec![paint]), None, (x, y, 0.0, 0.0), key)
}
