//! The content tier: what a deck says, summarised from its assembled parts.

use crate::DeckError;
use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use typeslides_model::deck::Deck;

use super::xml::part_bytes;
use typecore_doc::DocError;
use typecore_doc::{Difference, FieldPath};

/// What a deck says, at the content tier: its slides in order with their paragraph text,
/// table cell text, chart data and notes text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ContentSummary {
    pub slides: Vec<SlideContent>,
}

/// One slide's content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SlideContent {
    pub key: String,
    /// The text of every paragraph outside a table, sorted: a multiset, so moving a
    /// paragraph to another shape changes nothing.
    pub paragraphs: Vec<String>,
    /// Each table's cell text, row by row.
    pub tables: Vec<Vec<Vec<String>>>,
    /// Each chart's categories, series names and values, in the order the slide relates them.
    pub charts: Vec<ChartContent>,
    /// The paragraphs of the notes page's body.
    pub notes: Vec<String>,
}

/// One chart's data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ChartContent {
    pub series: Vec<SeriesContent>,
}

/// One series: its name, categories and values as the chart caches them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SeriesContent {
    pub name: String,
    pub categories: Vec<String>,
    pub values: Vec<String>,
}

impl ContentSummary {
    /// The content of `deck`.
    pub fn of(deck: &Deck) -> Result<ContentSummary, DocError> {
        let package =
            typeslides_pptx::assemble(deck).map_err(|e| DocError::from(DeckError::Assemble(e)))?;
        let parts: BTreeMap<&str, Vec<u8>> = package
            .parts
            .iter()
            .map(|p| (p.name.as_str(), part_bytes(&p.content)))
            .collect();
        let xml = |name: &str| {
            parts
                .get(name)
                .and_then(|b| String::from_utf8(b.clone()).ok())
        };
        let mut slides = Vec::new();
        let mut notes_number = 0;
        for (s, slide) in deck.slides.iter().enumerate() {
            let name = format!("ppt/slides/slide{}.xml", s + 1);
            let mut content = SlideContent {
                key: slide.key.clone(),
                paragraphs: Vec::new(),
                tables: Vec::new(),
                charts: Vec::new(),
                notes: Vec::new(),
            };
            if let Some(text) = xml(&name)
                && let Ok(doc) = roxmltree::Document::parse(&text)
            {
                slide_text(doc.root_element(), &mut content);
            }
            content.paragraphs.sort();
            if let Some(rels) = xml(&format!("ppt/slides/_rels/slide{}.xml.rels", s + 1))
                && let Ok(doc) = roxmltree::Document::parse(&rels)
            {
                for target in doc
                    .descendants()
                    .filter(|n| n.has_tag_name("Relationship"))
                    .filter_map(|n| n.attribute("Target"))
                    .filter(|t| t.contains("/charts/"))
                {
                    let part = format!("ppt/charts/{}", target.rsplit('/').next().unwrap_or(""));
                    if let Some(chart) = xml(&part)
                        && let Ok(doc) = roxmltree::Document::parse(&chart)
                    {
                        content.charts.push(chart_content(&doc));
                    }
                }
            }
            if slide.notes.is_some() {
                notes_number += 1;
                if let Some(text) = xml(&format!("ppt/notesSlides/notesSlide{notes_number}.xml"))
                    && let Ok(doc) = roxmltree::Document::parse(&text)
                {
                    content.notes = notes_text(&doc);
                }
            }
            slides.push(content);
        }
        Ok(ContentSummary { slides })
    }

    /// Where `other` says something this summary does not, by slide.
    pub fn differences(&self, other: &ContentSummary) -> Vec<Difference> {
        let keys = |s: &ContentSummary| -> Vec<String> {
            s.slides.iter().map(|s| s.key.clone()).collect()
        };
        if keys(self) != keys(other) {
            return vec![Difference {
                path: FieldPath::new("slides"),
                left: keys(self).join(", "),
                right: keys(other).join(", "),
            }];
        }
        let mut out = Vec::new();
        for (l, r) in self.slides.iter().zip(&other.slides) {
            let mut field = |name: &str, left: String, right: String| {
                if left != right {
                    out.push(Difference {
                        path: FieldPath::new(format!("slide:{}/{name}", l.key)),
                        left,
                        right,
                    });
                }
            };
            field(
                "paragraphs",
                format!("{:?}", l.paragraphs),
                format!("{:?}", r.paragraphs),
            );
            field(
                "tables",
                format!("{:?}", l.tables),
                format!("{:?}", r.tables),
            );
            field(
                "charts",
                format!("{:?}", l.charts),
                format!("{:?}", r.charts),
            );
            field("notes", format!("{:?}", l.notes), format!("{:?}", r.notes));
        }
        out
    }
}

/// The text of a paragraph: its runs', fields' and breaks' text in order.
fn paragraph_text(p: roxmltree::Node<'_, '_>) -> String {
    let mut text = String::new();
    for n in p.descendants() {
        if n.has_tag_name(("http://schemas.openxmlformats.org/drawingml/2006/main", "t")) {
            text.push_str(n.text().unwrap_or(""));
        } else if n.has_tag_name((
            "http://schemas.openxmlformats.org/drawingml/2006/main",
            "br",
        )) {
            text.push('\n');
        }
    }
    text
}

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// Collects the paragraphs outside tables and the tables' cell text under `node`.
fn slide_text(node: roxmltree::Node<'_, '_>, content: &mut SlideContent) {
    for child in node.children().filter(|c| c.is_element()) {
        if child.has_tag_name((A, "tbl")) {
            let rows = child
                .children()
                .filter(|r| r.has_tag_name((A, "tr")))
                .map(|row| {
                    row.children()
                        .filter(|c| c.has_tag_name((A, "tc")))
                        .map(|cell| {
                            cell.descendants()
                                .filter(|p| p.has_tag_name((A, "p")))
                                .map(paragraph_text)
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                        .collect()
                })
                .collect();
            content.tables.push(rows);
        } else if child.has_tag_name((A, "p")) {
            let text = paragraph_text(child);
            if !text.is_empty() {
                content.paragraphs.push(text);
            }
        } else {
            slide_text(child, content);
        }
    }
}

/// The body paragraphs of a notes page.
fn notes_text(doc: &roxmltree::Document<'_>) -> Vec<String> {
    doc.descendants()
        .filter(|n| n.tag_name().name() == "sp")
        .filter(|sp| {
            sp.descendants()
                .any(|ph| ph.tag_name().name() == "ph" && ph.attribute("type") == Some("body"))
        })
        .flat_map(|sp| {
            sp.descendants()
                .filter(|p| p.has_tag_name((A, "p")))
                .map(paragraph_text)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A chart's series: the cached name, category and value points of each.
fn chart_content(doc: &roxmltree::Document<'_>) -> ChartContent {
    let points = |node: Option<roxmltree::Node<'_, '_>>| -> Vec<String> {
        node.map(|n| {
            n.descendants()
                .filter(|p| p.tag_name().name() == "pt")
                .map(|p| {
                    p.children()
                        .find(|v| v.tag_name().name() == "v")
                        .and_then(|v| v.text())
                        .unwrap_or("")
                        .to_string()
                })
                .collect()
        })
        .unwrap_or_default()
    };
    let series = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "ser")
        .map(|ser| {
            let child = |name: &str| ser.children().find(|c| c.tag_name().name() == name);
            SeriesContent {
                name: child("tx")
                    .and_then(|tx| tx.descendants().find(|v| v.tag_name().name() == "v"))
                    .and_then(|v| v.text())
                    .unwrap_or("")
                    .to_string(),
                categories: points(child("cat").or_else(|| child("xVal"))),
                values: points(child("val").or_else(|| child("yVal"))),
            }
        })
        .collect();
    ChartContent { series }
}
