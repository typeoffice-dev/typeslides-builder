//! A presentation's inheritance over one slide, layout or master, which the drawers read an
//! element's values through ([`SlideScope`]).

use typecore_font::text_model::TextBody;
use typecore_model::element::{ElementKind, ElementView};
use typecore_model::parts::Chart;
use typecore_model::relationship::Relationship;
use typecore_model::resolve::{Applied, AppliedBody, AppliedShape, Source, Theme};
use typecore_model::schema::a;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;

use typecore_text::applied::ParagraphPaint;
use typeslides_text::applied::{bare_shape_text_body, shape_text_body, shape_text_paint};

use typecore_render::RenderError;
use typecore_render::inheritance::Inheritance;

/// A presentation's inheritance over one slide, layout or master: the views it reads are
/// those of its `p:` elements.
#[derive(Clone)]
pub struct SlideScope<'a> {
    scope: Scope<'a>,
    /// What the words resolve through, where it is not `scope`.
    words: Option<Scope<'a>>,
}

impl<'a> SlideScope<'a> {
    /// The inheritance of elements that resolve through `scope`.
    pub fn new(scope: Scope<'a>) -> Self {
        SlideScope { scope, words: None }
    }

    /// The inheritance of the shapes over `chart`, a chart of `scope`'s part: their fills, lines
    /// and effects are the part's, their words the chart's ([`Scope::over_chart`]).
    pub fn over_chart(scope: Scope<'a>, chart: &'a Chart) -> Self {
        SlideScope {
            words: Some(scope.clone().over_chart(chart)),
            scope,
        }
    }

    /// The inheritance of the shapes a SmartArt or a locked canvas on `scope`'s part holds: their
    /// fills, lines and effects are the part's, their words take no text style of the deck
    /// ([`Scope::in_frame`]).
    pub fn in_frame(scope: Scope<'a>) -> Self {
        SlideScope {
            words: Some(scope.clone().in_frame()),
            scope,
        }
    }

    /// What the words resolve through.
    fn words(&self) -> &Scope<'a> {
        self.words.as_ref().unwrap_or(&self.scope)
    }

    /// The presentation element a view is over, as the resolver names it.
    fn placed(element: &ElementView<'a>) -> Result<Placed<'a>, RenderError> {
        let foreign = || RenderError::ForeignElement(element.kind);
        Ok(match element.kind {
            ElementKind::Shape => Placed::Shape(element.product::<p::Shape>().ok_or_else(foreign)?),
            ElementKind::Picture => {
                Placed::Picture(element.product::<p::Picture>().ok_or_else(foreign)?)
            }
            ElementKind::Connector => {
                Placed::Connector(element.product::<p::Connector>().ok_or_else(foreign)?)
            }
            ElementKind::Frame => Placed::Frame(
                element
                    .product::<p::GraphicalObjectFrame>()
                    .ok_or_else(foreign)?,
            ),
            ElementKind::Group => return Err(foreign()),
        })
    }

    /// The presentation shape a shape's view is over.
    fn shape_of(element: &ElementView<'a>) -> Result<&'a p::Shape, RenderError> {
        match Self::placed(element)? {
            Placed::Shape(s) => Ok(s),
            _ => Err(RenderError::ForeignElement(element.kind)),
        }
    }
}

impl<'a> Inheritance<'a> for SlideScope<'a> {
    fn frame(
        &self,
        element: &ElementView<'a>,
    ) -> Result<Option<Applied<'a, &'a a::Transform2D>>, RenderError> {
        Ok(self.scope.transform(Self::placed(element)?))
    }

    fn shape(&self, element: &ElementView<'a>) -> Result<AppliedShape<'a>, RenderError> {
        Ok(match Self::placed(element)? {
            Placed::Shape(s) => self.scope.shape_properties(s),
            Placed::Picture(pic) => self.scope.picture_properties(pic),
            Placed::Connector(c) => self.scope.connector_properties(c),
            Placed::Frame(_) => return Err(RenderError::ForeignElement(element.kind)),
        })
    }

    fn inherited_shape(&self, element: &ElementView<'a>) -> Result<AppliedShape<'a>, RenderError> {
        match Self::placed(element)? {
            Placed::Frame(_) => Err(RenderError::ForeignElement(element.kind)),
            node => Ok(self.scope.inherited_properties(node)),
        }
    }

    fn is_placeholder(&self, element: &ElementView<'a>) -> Result<bool, RenderError> {
        Ok(Self::placed(element)?.placeholder().is_some())
    }

    fn body(&self, element: &ElementView<'a>) -> Result<AppliedBody<'a>, RenderError> {
        match Self::placed(element)? {
            Placed::Shape(s) => Ok(self.scope.body_properties(s)),
            _ => Err(RenderError::ForeignElement(element.kind)),
        }
    }

    fn uses_background(&self, element: &ElementView<'a>) -> Result<bool, RenderError> {
        match Self::placed(element)? {
            Placed::Shape(s) => Ok(s.use_bg_fill == Some(true)),
            _ => Err(RenderError::ForeignElement(element.kind)),
        }
    }

    fn theme(&self) -> Theme<'a> {
        self.scope.theme()
    }

    fn rels(&self, source: Source<'a>) -> &'a [Relationship] {
        self.scope.rels(source)
    }

    fn text_body(&self, element: &ElementView<'a>) -> Result<Option<TextBody>, RenderError> {
        shape_text_body(self.words(), Self::shape_of(element)?).map_err(RenderError::from)
    }

    fn empty_text_body(&self, element: &ElementView<'a>) -> Result<Option<TextBody>, RenderError> {
        bare_shape_text_body(self.words(), Self::shape_of(element)?).map_err(RenderError::from)
    }

    fn text_paint(
        &self,
        element: &ElementView<'a>,
    ) -> Result<Option<Vec<ParagraphPaint<'a>>>, RenderError> {
        Ok(shape_text_paint(self.words(), Self::shape_of(element)?)?)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    fn source(file: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file);
        fs::read_to_string(path).expect("a render module")
    }

    /// The source of the shared drawer `file`, which typecore-render holds.
    fn drawer_source(file: &str) -> String {
        let path = crate::typecore_dir::crate_dir("typecore-render")
            .join("src")
            .join(file);
        fs::read_to_string(path).expect("a drawer module")
    }

    #[test]
    fn the_converted_drawers_read_only_views_and_the_inheritance() {
        for file in [
            "connector.rs",
            "shape/mod.rs",
            "model3d/mod.rs",
            "chart/mod.rs",
            "chart/chartex/mod.rs",
        ] {
            let text = drawer_source(file);
            let names_presentation = text.match_indices("p::").any(|(at, _)| {
                !text[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
            });
            assert!(!names_presentation, "{file} names a presentation type");
            assert!(!text.contains(".scope."), "{file} reads the scope");
        }
    }

    #[test]
    fn only_the_presentations_inheritance_reads_a_views_product() {
        for file in [
            "connector.rs",
            "picture/mod.rs",
            "shape/mod.rs",
            "model3d/mod.rs",
        ] {
            let text = drawer_source(file);
            assert!(
                !text.contains("product::<"),
                "{file} reads a view's product"
            );
            assert!(!text.contains("downcast"), "{file} downcasts");
        }
        assert!(source("inheritance.rs").contains("product::<p::Shape>"));
    }
}
