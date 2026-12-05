//! Part names decided before anything is written, and the pending part type.

use super::*;
use typecore_model::relationship::ProductTarget;
use typecore_package::DrawingRoot;

/// Every part's name, decided before any part is written.
pub(super) struct Names {
    pub(super) slides: BTreeMap<String, String>,
    pub(super) charts: Vec<String>,
    pub(super) extended_charts: Vec<String>,
    pub(super) workbooks: Vec<Option<String>>,
    pub(super) diagrams: Vec<[String; 4]>,
    pub(super) tags: Vec<String>,
    /// File parts by deck path.
    pub(super) files: BTreeMap<String, String>,
}

impl Names {
    /// The target a relationship of the part `from` points at, and whether it is outside
    /// the package. `chart` is the chart part `from` is, for its workbook.
    pub(super) fn resolve(
        &self,
        from: &str,
        r: &Relationship,
        chart: Option<usize>,
    ) -> Result<(String, bool), AssembleError> {
        let dangling = |t: String| AssembleError::DanglingTarget {
            part: from.to_string(),
            target: t,
        };
        let path = match &r.target {
            RelTarget::External(url) => return Ok((url.clone(), true)),
            RelTarget::Internal(target) => return Ok((target.clone(), false)),
            RelTarget::Asset(path) => self
                .files
                .get(path)
                .cloned()
                .ok_or_else(|| dangling(path.clone()))?,
            RelTarget::Product(ProductTarget::Unit(key)) => self
                .slides
                .get(key)
                .cloned()
                .ok_or_else(|| dangling(format!("slide {key}")))?,
            RelTarget::Chart(i) => self
                .charts
                .get(*i)
                .cloned()
                .ok_or_else(|| dangling(format!("chart {i}")))?,
            RelTarget::ExtendedChart(i) => self
                .extended_charts
                .get(*i)
                .cloned()
                .ok_or_else(|| dangling(format!("extended chart {i}")))?,
            RelTarget::Workbook => chart
                .and_then(|c| self.workbooks.get(c).cloned().flatten())
                .ok_or_else(|| dangling("a workbook".into()))?,
            RelTarget::Diagram(i) => {
                let names = self
                    .diagrams
                    .get(*i)
                    .ok_or_else(|| dangling(format!("diagram {i}")))?;
                match r.kind {
                    RelKind::DiagramData => names[0].clone(),
                    RelKind::DiagramLayout => names[1].clone(),
                    RelKind::DiagramStyle => names[2].clone(),
                    RelKind::DiagramColors
                    | RelKind::Image
                    | RelKind::HdPhoto
                    | RelKind::Hyperlink
                    | RelKind::Video
                    | RelKind::Audio
                    | RelKind::Media
                    | RelKind::OleObject
                    | RelKind::Package
                    | RelKind::Font
                    | RelKind::Model3D
                    | RelKind::Chart
                    | RelKind::ExtendedChart
                    | RelKind::CustomXml
                    | RelKind::Control
                    | RelKind::Ink
                    | RelKind::InkXml
                    | RelKind::Track
                    | RelKind::PrinterSettings
                    | RelKind::ThemeVariant
                    | RelKind::Product(_) => names[3].clone(),
                }
            }
            RelTarget::Product(ProductTarget::Part(i)) => self
                .tags
                .get(*i)
                .cloned()
                .ok_or_else(|| dangling(format!("tags {i}")))?,
        };
        Ok((relative(from, &path), false))
    }
}

/// A part waiting to be written: name, content type, root, structural relationships and
/// the deck's own.
pub(super) type Pending = (String, &'static str, Root, Relationships, Vec<Relationship>);

/// The theme override part numbered `number`, which relates nothing.
pub(super) fn theme_override_part(
    number: usize,
    theme_override: &a::BaseStylesOverride,
) -> Pending {
    (
        format!("ppt/theme/themeOverride{number}.xml"),
        content_type::THEME_OVERRIDE,
        Root::Drawing(DrawingRoot::ThemeOverride(Box::new(theme_override.clone()))),
        Relationships::avoiding(&[]),
        Vec::new(),
    )
}
