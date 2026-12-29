//! Part names decided before anything is written, and the pending part type.

use super::*;
use typecore_model::parts::Diagram;
use typecore_model::relationship::ProductTarget;
use typecore_package::DrawingRoot;

/// Every part's name, decided before any part is written.
pub(super) struct Names {
    pub(super) slides: BTreeMap<String, String>,
    pub(super) charts: Vec<String>,
    pub(super) extended_charts: Vec<String>,
    pub(super) workbooks: Vec<Option<String>>,
    pub(super) diagrams: Vec<DiagramNames>,
    pub(super) tags: Vec<String>,
    /// File parts by deck path.
    pub(super) files: BTreeMap<String, String>,
}

/// The parts of one diagram; a definition the diagram lacks has none.
pub(super) struct DiagramNames {
    pub(super) data: String,
    pub(super) layout: Option<String>,
    pub(super) style: Option<String>,
    pub(super) colors: Option<String>,
}

impl DiagramNames {
    /// Those of `diagram`, the deck's `number`th.
    pub(super) fn of(diagram: &Diagram, number: usize) -> Self {
        let part =
            |held: bool, name: &str| held.then(|| format!("ppt/diagrams/{name}{number}.xml"));
        DiagramNames {
            data: format!("ppt/diagrams/data{number}.xml"),
            layout: part(diagram.layout.is_some(), "layout"),
            style: part(diagram.style.is_some(), "quickStyle"),
            colors: part(diagram.colors.is_some(), "colors"),
        }
    }
}

impl Names {
    /// Whether `r` leads to a definition its diagram lacks. No relationship is written for it:
    /// PowerPoint 16.114 opens such a package without a question and takes the definition the
    /// data model names from its own (`testing/powerpoint-probes/missing-targets`).
    pub(super) fn is_of_no_part(&self, r: &Relationship) -> bool {
        let RelTarget::Diagram(i) = &r.target else {
            return false;
        };
        self.diagrams.get(*i).is_some_and(|names| match r.kind {
            RelKind::DiagramLayout => names.layout.is_none(),
            RelKind::DiagramStyle => names.style.is_none(),
            RelKind::DiagramColors => names.colors.is_none(),
            _ => false,
        })
    }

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
                let part = match r.kind {
                    RelKind::DiagramData => Some(&names.data),
                    RelKind::DiagramLayout => names.layout.as_ref(),
                    RelKind::DiagramStyle => names.style.as_ref(),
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
                    | RelKind::Product(_) => names.colors.as_ref(),
                };
                part.cloned()
                    .ok_or_else(|| dangling(format!("a definition of diagram {i}")))?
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

/// The theme override parts written so far.
#[derive(Debug, Default)]
pub(super) struct Overrides(usize);

impl Overrides {
    /// The part of `theme_override`, numbered after those before, for `part` to relate through
    /// `rels`.
    pub(super) fn related(
        &mut self,
        part: &str,
        rels: &mut Relationships,
        theme_override: &ThemeOverride,
    ) -> Pending {
        self.0 += 1;
        let name = format!("ppt/theme/themeOverride{}.xml", self.0);
        rels.add(rel::THEME_OVERRIDE, relative(part, &name));
        (
            name,
            content_type::THEME_OVERRIDE,
            Root::Drawing(DrawingRoot::ThemeOverride(Box::new(
                theme_override.styles.clone(),
            ))),
            Relationships::default(),
            theme_override.rels.clone(),
        )
    }
}
