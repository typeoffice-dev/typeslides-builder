//! What a graphic frame shows, by the URI of its graphic data (`a:graphicData/@uri`).

/// A chart.
pub const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
/// An extended chart: a waterfall, a treemap and the others Office added after the standard's.
pub const EXTENDED_CHART: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
/// A diagram: a SmartArt graphic.
pub const DIAGRAM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
/// A table.
pub const TABLE: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
