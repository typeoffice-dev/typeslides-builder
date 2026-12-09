//! Primitive components: one per model type, each record made from its binding. A
//! primitive's area is its `primitives/<area>` entry, from the namespace table and then
//! the name rules below; its summary is made from the elements that take its type, unless
//! the override table writes one.

use std::borrow::Cow;

use typecore_ooxml::TypeBinding;

use super::*;

/// A `primitives/<area>` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Area {
    Slide,
    Shape,
    Drawing,
    Text,
    Table,
    Theme,
    Timing,
    Media,
    Chart,
    Diagram,
    Math,
    Revision,
}

/// Every area, in the order the entries are written.
pub const AREAS: &[Area] = &[
    Area::Slide,
    Area::Shape,
    Area::Drawing,
    Area::Text,
    Area::Table,
    Area::Theme,
    Area::Timing,
    Area::Media,
    Area::Chart,
    Area::Diagram,
    Area::Math,
    Area::Revision,
];

impl Area {
    pub fn as_str(self) -> &'static str {
        match self {
            Area::Slide => "slide",
            Area::Shape => "shape",
            Area::Drawing => "drawing",
            Area::Text => "text",
            Area::Table => "table",
            Area::Theme => "theme",
            Area::Timing => "timing",
            Area::Media => "media",
            Area::Chart => "chart",
            Area::Diagram => "diagram",
            Area::Math => "math",
            Area::Revision => "revision",
        }
    }

    fn category(self) -> Category {
        match self {
            Area::Slide | Area::Theme | Area::Revision => Category::Structure,
            Area::Shape | Area::Drawing => Category::Shape,
            Area::Text | Area::Math => Category::Text,
            Area::Table => Category::Table,
            Area::Timing => Category::Animation,
            Area::Media => Category::Media,
            Area::Chart => Category::Chart,
            Area::Diagram => Category::Diagram,
        }
    }
}

/// Namespaces whose types all belong to one area.
const NAMESPACE_AREAS: &[(&str, Area)] = &[
    ("c", Area::Chart),
    ("c14", Area::Chart),
    ("c15", Area::Chart),
    ("c16", Area::Chart),
    ("c16r3", Area::Chart),
    ("cs", Area::Chart),
    ("cdr", Area::Chart),
    ("cdr14", Area::Chart),
    ("cx", Area::Chart),
    ("dgm", Area::Diagram),
    ("dgm14", Area::Diagram),
    ("dgm1611", Area::Diagram),
    ("dsp", Area::Diagram),
    ("m", Area::Math),
    ("oac", Area::Revision),
    ("pc", Area::Revision),
    ("pc2", Area::Revision),
    ("thm15", Area::Theme),
    ("am3d", Area::Media),
    ("alf", Area::Media),
    ("pic", Area::Media),
    ("sle", Area::Drawing),
    ("tsle", Area::Drawing),
    ("com14", Area::Drawing),
    ("comp", Area::Drawing),
];

/// The shape-tree elements of PresentationML and their non-visual parts.
const SHAPE_TYPES: &[&str] = &[
    "p:CT_Shape",
    "p:CT_ShapeNonVisual",
    "p:CT_GroupShape",
    "p:CT_GroupShapeNonVisual",
    "p:CT_Picture",
    "p:CT_PictureNonVisual",
    "p:CT_Connector",
    "p:CT_ConnectorNonVisual",
    "p:CT_GraphicalObjectFrame",
    "p:CT_GraphicalObjectFrameNonVisual",
    "p:CT_Rel",
    "p:CT_Placeholder",
    "p:CT_PlaceholderExtension",
    "p:CT_ApplicationNonVisualDrawingProps",
    "p:CT_ApplicationNonVisualDrawingPropsExtension",
    "p:CT_ApplicationNonVisualDrawingPropsExtensionList",
    "p14:CT_ContentPartNonVisual",
];

/// Name rules for the DrawingML and PresentationML types no table above names, in
/// order: `(area, the type's local name starts with one of, or contains one of)`.
const NAME_RULES: &[(Area, &[&str], &[&str])] = &[
    (
        Area::Theme,
        &[
            "OfficeStyleSheet",
            "BaseStyles",
            "ColorScheme",
            "FontScheme",
            "FontCollection",
            "StyleMatrix",
            "ColorMapping",
            "CustomColor",
            "ObjectStyleDefaults",
            "DefaultShapeDefinition",
            "SupplementalFont",
            "EffectStyle",
            "FillStyleList",
            "LineStyleList",
            "BackgroundFillStyleList",
            "ClipboardStyleSheet",
            "ThemeVariant",
        ],
        &[],
    ),
    (Area::Table, &["Table", "Cell3D", "Headers"], &[]),
    (
        Area::Timing,
        &["TL", "Build", "TimeNode", "SlideTiming", "LaserTrace"],
        &["Transition", "Animation"],
    ),
    (
        Area::Media,
        &[
            "Blip",
            "Audio",
            "Video",
            "QuickTime",
            "Media",
            "EmbeddedWAV",
            "Photo",
            "OleObject",
            "PictureEffect",
            "PictureLayer",
        ],
        &["EventRecord", "MediaControls"],
    ),
    (
        Area::Text,
        &["Text", "RegularTextRun", "FlatText", "Font"],
        &["Paragraph", "Bullet"],
    ),
];

/// The area of a complex type.
pub(crate) fn area_of(ct: &str) -> Option<Area> {
    let (prefix, local) = ct.split_once(':')?;
    if let Some((_, area)) = NAMESPACE_AREAS.iter().find(|(p, _)| *p == prefix) {
        return Some(*area);
    }
    if SHAPE_TYPES.contains(&ct) {
        return Some(Area::Shape);
    }
    let name = local.strip_prefix("CT_").unwrap_or(local);
    for (area, starts, contains) in NAME_RULES {
        if starts.iter().any(|s| name.starts_with(s)) || contains.iter().any(|s| name.contains(s)) {
            return Some(*area);
        }
    }
    match prefix.chars().next() {
        Some('a') => Some(Area::Drawing),
        Some('p') => Some(Area::Slide),
        _ => None,
    }
}

/// The primitives the main entry exports beside the structure and library components:
/// the ones decks write by hand. Each has a hand-written record below.
pub(crate) const AUTHORING: &[&str] = &[
    "a:CT_TextParagraph",
    "a:CT_RegularTextRun",
    "a:CT_TextLineBreak",
    "a:CT_TextField",
    "p:CT_Shape",
    "p:CT_GroupShape",
    "p:CT_Picture",
    "p:CT_Connector",
    "p:CT_GraphicalObjectFrame",
    "p:CT_OleObject",
    "a:CT_Table",
    "a:CT_TableCol",
    "a:CT_TableRow",
    "a:CT_TableCell",
    "p:CT_PresentationProperties",
    "p:CT_ViewProperties",
];

/// A primitive's hand-written summary, guidance and related components.
pub(crate) struct Override {
    pub ct: &'static str,
    pub summary: &'static str,
    pub guidance: Option<Guidance>,
    pub related: &'static [&'static str],
}

pub(crate) const OVERRIDES: &[Override] = &[
    Override {
        ct: "a:CT_TextParagraph",
        summary: "A paragraph of text: its runs, line breaks and fields, and its paragraph props.",
        guidance: Some(Guidance {
            use_when: "Text in a shape, a placeholder or a table cell needs more than one paragraph, or paragraph props such as level, alignment or spacing.",
            instead: &[("a list of items with bullets", "BulletList")],
        }),
        related: &["R", "Br", "Field", "Shape", "BulletList"],
    },
    Override {
        ct: "a:CT_RegularTextRun",
        summary: "A run of text with one set of character props.",
        guidance: Some(Guidance {
            use_when: "Part of a paragraph needs its own character props: bold, size, color, font, language or a link.",
            instead: &[("a whole paragraph in one format", "P")],
        }),
        related: &["P", "Br", "Field"],
    },
    Override {
        ct: "a:CT_TextLineBreak",
        summary: "A line break inside a paragraph.",
        guidance: Some(Guidance {
            use_when: "A line must break inside one paragraph without starting a new one.",
            instead: &[("a new paragraph with its own spacing", "P")],
        }),
        related: &["P", "R"],
    },
    Override {
        ct: "a:CT_TextField",
        summary: "A field PowerPoint fills in: a slide number or a date.",
        guidance: Some(Guidance {
            use_when: "A run must show a value PowerPoint computes, inside text of your own.",
            instead: &[
                ("the slide number placeholder", "SlideNumber"),
                ("the date placeholder", "DateTime"),
            ],
        }),
        related: &["P", "R", "SlideNumber", "DateTime"],
    },
    Override {
        ct: "p:CT_Shape",
        summary: "A shape: a preset or custom geometry with its fill, line and text.",
        guidance: Some(Guidance {
            use_when: "A drawn shape (rectangle, arrow, callout) or a shape whose schema props no library component declares.",
            instead: &[
                ("a title or another placeholder", "Title"),
                ("plain text at a frame", "TextBox"),
                ("a list of items", "BulletList"),
            ],
        }),
        related: &["TextBox", "Title", "Placeholder", "Group", "Connector"],
    },
    Override {
        ct: "p:CT_GroupShape",
        summary: "A group of shapes that move and scale together.",
        guidance: Some(Guidance {
            use_when: "Shapes must stay one object in PowerPoint, moved and resized as one.",
            instead: &[("elements placed by rows, columns or a grid", "Box")],
        }),
        related: &["Box", "Shape"],
    },
    Override {
        ct: "p:CT_Picture",
        summary: "A picture, a video or an audio clip from a file in the deck folder.",
        guidance: Some(Guidance {
            use_when: "An image, a video or a sound from a file in the deck folder goes on the slide.",
            instead: &[("a chart of data", "BarChart")],
        }),
        related: &["Shape", "Box"],
    },
    Override {
        ct: "p:CT_Connector",
        summary: "A line or connector, which can join two shapes by key.",
        guidance: Some(Guidance {
            use_when: "A line or an arrow, or a connector that follows two shapes it joins.",
            instead: &[("a straight outline around a shape", "Shape")],
        }),
        related: &["Shape", "Group"],
    },
    Override {
        ct: "p:CT_GraphicalObjectFrame",
        summary: "A graphic frame: a table, a chart, a diagram or an OLE object at a frame.",
        guidance: Some(Guidance {
            use_when: "A table written cell by cell, or graphic data no other component writes.",
            instead: &[
                ("a table of text cells", "DataTable"),
                ("a chart", "BarChart"),
            ],
        }),
        related: &["Table", "DataTable", "Chart", "OleObject"],
    },
    Override {
        ct: "p:CT_OleObject",
        summary: "An embedded file another application opens (a workbook, a document), shown in a graphic frame as its preview picture.",
        guidance: Some(Guidance {
            use_when: "The slide carries the file itself, opened by double-clicking it in PowerPoint.",
            instead: &[
                ("a chart of the workbook's values", "BarChart"),
                ("a picture of the file", "Picture"),
            ],
        }),
        related: &["Picture", "GraphicFrame", "Chart"],
    },
    Override {
        ct: "a:CT_Table",
        summary: "A table: its grid of column widths and its rows, in a graphic frame.",
        guidance: Some(Guidance {
            use_when: "A table needs cell props, borders or content DataTable does not declare.",
            instead: &[("a table of text cells with merged ranges", "DataTable")],
        }),
        related: &[
            "TableColumn",
            "TableRow",
            "TableCell",
            "DataTable",
            "GraphicFrame",
        ],
    },
    Override {
        ct: "a:CT_TableCol",
        summary: "One column of a table grid: its width.",
        guidance: Some(Guidance {
            use_when: "A Table written cell by cell needs its column widths.",
            instead: &[("a table of text cells", "DataTable")],
        }),
        related: &["Table", "TableRow"],
    },
    Override {
        ct: "a:CT_TableRow",
        summary: "One row of a table: its height and its cells.",
        guidance: Some(Guidance {
            use_when: "A Table written cell by cell needs a row.",
            instead: &[("a table of text cells", "DataTable")],
        }),
        related: &["Table", "TableCell"],
    },
    Override {
        ct: "a:CT_TableCell",
        summary: "One cell of a table row: its paragraphs, its props and the cells it spans.",
        guidance: Some(Guidance {
            use_when: "A cell needs props of its own: borders, fill, margins or a span.",
            instead: &[("a table of text cells", "DataTable")],
        }),
        related: &["TableRow", "P"],
    },
    Override {
        ct: "p:CT_Rel",
        summary: "A content part: ink or another part a slide refers to by relationship.",
        guidance: None,
        related: &[],
    },
    Override {
        ct: "a:CT_TextBody",
        summary: "A text body: its body props, list style and paragraphs.",
        guidance: None,
        related: &["P", "Shape"],
    },
    Override {
        ct: "p:CT_PresentationProperties",
        summary: "A presentation's show settings and its recent colours.",
        guidance: Some(Guidance {
            use_when: "The slide show should run otherwise than a speaker's show of every slide: kiosk or browsed, looping, a slide range or a custom show, without narrations, animations, timings or media controls.",
            instead: &[],
        }),
        related: &["Presentation", "CustomShow"],
    },
    Override {
        ct: "p:CT_ViewProperties",
        summary: "A presentation's views and its snap grid.",
        guidance: Some(Guidance {
            use_when: "Moved, resized and nudged shapes should snap to a grid in the editor, or the grid's spacing differs from a new presentation's.",
            instead: &[],
        }),
        related: &["Presentation"],
    },
    Override {
        ct: "a:CT_OfficeStyleSheet",
        summary: "A theme's values: its color scheme, font scheme and format scheme.",
        guidance: None,
        related: &["Theme"],
    },
];

/// The record of a primitive.
pub(super) fn meta(registry: &Registry, ty: &TypeBinding) -> ComponentMeta {
    let over = OVERRIDES.iter().find(|o| o.ct == ty.ct);
    let tier = if AUTHORING.contains(&ty.ct) {
        Tier::Authoring
    } else {
        Tier::Primitive
    };
    let area = area_of(ty.ct);
    let local = ty.ct.split_once(':').map(|(_, l)| l).unwrap_or(ty.ct);
    let category = if local.contains("Comment") {
        Category::Comment
    } else {
        area.map(Area::category).unwrap_or(Category::Shape)
    };
    let summary = match over {
        Some(o) => Cow::Borrowed(o.summary),
        None => Cow::Owned(generated_intent(registry, ty.ct)),
    };
    let laid_out = crate::emit::LAID_OUT.contains(&ty.ct);
    ComponentMeta {
        name: Cow::Owned(registry.component_name(ty.ct)),
        tier,
        category,
        area,
        summary,
        guidance: over.and_then(|o| o.guidance),
        children: ChildRule::Schema(ty.ct),
        props: PropSource::Schema(ty.ct),
        layout: if laid_out {
            LayoutProps::Item
        } else {
            LayoutProps::None
        },
        expands_to: None,
        fixes: &[],
        examples: super::examples(tier, &registry.component_name(ty.ct)),
        related: over.map(|o| o.related).unwrap_or_default(),
        ct: Some(ty.ct),
        contract: None,
        alias_of: None,
    }
}

/// `Writes \`a:solidFill\`.`: the elements that take the type, at most three of them.
fn generated_intent(registry: &Registry, ct: &str) -> String {
    let elements = registry.elements_of(ct);
    let named: Vec<String> = elements.iter().take(3).map(|e| format!("`{e}`")).collect();
    match elements.len() {
        0 => format!("Writes an element of type `{ct}`."),
        1..=3 => format!("Writes {}.", join(&named)),
        4 => format!("Writes {} and 1 more element.", named.join(", ")),
        n => format!("Writes {} and {} more elements.", named.join(", "), n - 3),
    }
}

/// `a`, `a and b`, `a, b and c`.
fn join(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}
