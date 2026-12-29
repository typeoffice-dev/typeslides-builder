//! A deck as its parts: the presentation, its masters with their themes and layouts, its
//! slides with their notes, the notes master, the charts and diagrams the slides show,
//! and the files (pictures, media, embedded packages, fonts) the parts refer to.
//!
//! Parts refer to each other by key or index, never by part name. A part that refers to
//! something outside itself lists a [`Relationship`] with the ID its XML uses; the
//! package writer gives every part its name and writes the relationships, adding the
//! structural ones (a slide's layout, a master's theme) itself.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::schema::{p, p188};
use typecore_model::assets::Assets;
use typecore_model::held::Held;
use typecore_model::parts::{Chart, Diagram, ExtendedChart};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::{a, thm15};

/// Every part of a deck that the deck's sources describe.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deck {
    /// `p:presentation`. The writer fills its master, notes master and slide ID lists.
    pub presentation: p::Presentation,
    /// What the presentation part refers to besides its masters and slides: embedded
    /// fonts, tags.
    pub presentation_rels: Vec<Relationship>,
    pub masters: Vec<Master>,
    pub notes_master: Option<NotesMaster>,
    /// The slides, each shared by the builds that made it alike: a build takes an unchanged
    /// slide of the build before as it is, and a change to one is made on a copy of it
    /// (`Arc::make_mut`).
    pub slides: Vec<Arc<Slide>>,
    /// The slides grouped into named sections, by slide key. Either empty, or every slide
    /// is in exactly one section.
    pub sections: Vec<Section>,
    /// Chart parts, by the index a [`RelTarget::Chart`] names.
    pub charts: Vec<Held<Chart>>,
    /// Extended chart parts (Office 2016 charts: box and whisker, funnel, histogram,
    /// Pareto, sunburst, treemap, waterfall), by the index a [`RelTarget::ExtendedChart`]
    /// names.
    pub extended_charts: Vec<Held<ExtendedChart>>,
    /// SmartArt diagrams, by the index the diagram targets name.
    pub diagrams: Vec<Held<Diagram>>,
    /// Tag lists, by the index a [`RelTarget::Tags`] names.
    pub tags: Vec<p::TagList>,
    /// `p:presentationPr`: show, print and colour settings.
    pub presentation_properties: Option<p::PresentationProperties>,
    /// What the presentation properties refer to: the page the presentation was published as.
    pub presentation_properties_rels: Vec<Relationship>,
    /// `p:viewPr`: the views the deck opens in.
    pub view_properties: Option<p::ViewProperties>,
    /// What the view properties refer to: the slides the outline view lists.
    pub view_properties_rels: Vec<Relationship>,
    /// `a:tblStyleLst`: the table styles the deck defines.
    pub table_styles: Option<a::TableStyleList>,
    /// The handout master with its theme.
    pub handout_master: Option<HandoutMaster>,
    /// `thm15:themeVariantLst`: the theme variants the package relates from its root in a
    /// theme variant manager part, as PowerPoint's own themes (`Office Themes/*.thmx`) do.
    /// Each variant's `r:id` names one of [`Deck::theme_variant_rels`].
    pub theme_variants: Option<thm15::ThemeVariantList>,
    /// What the theme variant manager refers to: each variant's theme manager file.
    pub theme_variant_rels: Vec<Relationship>,
    /// The package's document properties and thumbnail, each a file of the deck by
    /// path; their bytes are in [`Deck::assets`].
    pub document_files: BTreeMap<DocumentFile, String>,
    /// Custom XML data the presentation keeps (document management metadata), each a file
    /// of the deck with the file of its properties.
    pub custom_xml: Vec<CustomXmlItem>,
    /// Parts the model does not know, kept with their content type, bytes and
    /// relationships, each related from the part that related it.
    pub preserved_parts: Vec<PreservedPart>,
    /// The authors of the slides' comments. The writer puts them in the authors part.
    pub authors: Vec<p188::Author>,
    /// The authors of the slides' legacy comments. The writer sets each one's `lastIdx`
    /// from the comments.
    pub legacy_authors: Vec<p::CommentAuthor>,
    /// The bytes of every file a [`RelTarget::Asset`] names, by deck path, each content held
    /// once.
    pub assets: Assets,
    /// What kind of package the deck is: a presentation, a show that opens in slide show, a
    /// template, or one of these with macros (whose VBA project is a preserved part, carried and
    /// never run).
    pub package_kind: PackageKind,
    /// Whether the package is written Strict (ECMA-376 Part 1's Strict conformance), as it was
    /// read.
    pub strict: bool,
}

/// The kind of package a deck is written as, named by the content type of its presentation
/// part.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PackageKind {
    /// `.pptx`.
    #[default]
    Presentation,
    /// `.ppsx`: opens in slide show.
    Show,
    /// `.potx`.
    Template,
    /// `.pptm`.
    MacroPresentation,
    /// `.ppsm`.
    MacroShow,
    /// `.potm`.
    MacroTemplate,
}

impl PackageKind {
    /// Every kind, in the order above.
    pub const ALL: [PackageKind; 6] = [
        PackageKind::Presentation,
        PackageKind::Show,
        PackageKind::Template,
        PackageKind::MacroPresentation,
        PackageKind::MacroShow,
        PackageKind::MacroTemplate,
    ];

    /// The content type of the presentation part.
    pub fn content_type(self) -> &'static str {
        match self {
            PackageKind::Presentation => {
                "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"
            }
            PackageKind::Show => {
                "application/vnd.openxmlformats-officedocument.presentationml.slideshow.main+xml"
            }
            PackageKind::Template => {
                "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml"
            }
            PackageKind::MacroPresentation => {
                "application/vnd.ms-powerpoint.presentation.macroEnabled.main+xml"
            }
            PackageKind::MacroShow => {
                "application/vnd.ms-powerpoint.slideshow.macroEnabled.main+xml"
            }
            PackageKind::MacroTemplate => {
                "application/vnd.ms-powerpoint.template.macroEnabled.main+xml"
            }
        }
    }

    /// The kind a presentation part's content type names.
    pub fn of_content_type(content_type: &str) -> Option<PackageKind> {
        PackageKind::ALL
            .into_iter()
            .find(|k| k.content_type() == content_type)
    }

    /// The name the deck's `Presentation` component gives the kind in its `packageKind` prop.
    pub fn name(self) -> &'static str {
        match self {
            PackageKind::Presentation => "presentation",
            PackageKind::Show => "show",
            PackageKind::Template => "template",
            PackageKind::MacroPresentation => "macroPresentation",
            PackageKind::MacroShow => "macroShow",
            PackageKind::MacroTemplate => "macroTemplate",
        }
    }

    /// The kind a `packageKind` prop names.
    pub fn named(name: &str) -> Option<PackageKind> {
        PackageKind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// The file extension a package of this kind is saved with.
    pub fn extension(self) -> &'static str {
        match self {
            PackageKind::Presentation => "pptx",
            PackageKind::Show => "ppsx",
            PackageKind::Template => "potx",
            PackageKind::MacroPresentation => "pptm",
            PackageKind::MacroShow => "ppsm",
            PackageKind::MacroTemplate => "potm",
        }
    }
}

/// The URI of the presentation properties' extension that holds
/// `p1710:readonlyRecommended`, as PowerPoint 16.114 writes it.
pub const READONLY_RECOMMENDED_URI: &str = "{1BD7E111-0CB8-44D6-8891-C1BB2F81B7CC}";

impl Deck {
    /// Whether the author asks that the deck open read-only (「항상 읽기 전용으로 열기」): a
    /// `p1710:readonlyRecommended` whose `val` is true in the presentation properties'
    /// extensions.
    #[must_use]
    pub fn readonly_recommended(&self) -> bool {
        self.presentation_properties
            .as_ref()
            .and_then(|props| props.ext_lst.as_deref())
            .is_some_and(|list| {
                list.ext.iter().any(|ext| {
                    ext.readonly_recommended
                        .as_ref()
                        .is_some_and(|flag| flag.val == Some(true))
                })
            })
    }

    /// Every relationship list of the deck, in the order its parts are written.
    pub fn all_rels(&self) -> Vec<&[Relationship]> {
        let mut out: Vec<&[Relationship]> = vec![&self.presentation_rels];
        for m in &self.masters {
            out.push(&m.rels);
            out.extend(m.layouts.iter().map(|l| l.rels.as_slice()));
            out.push(&m.theme_rels);
        }
        if let Some(nm) = &self.notes_master {
            out.push(&nm.rels);
            out.push(&nm.theme_rels);
        }
        if let Some(hm) = &self.handout_master {
            out.push(&hm.rels);
            out.push(&hm.theme_rels);
        }
        for s in &self.slides {
            out.push(&s.rels);
            if let Some(n) = &s.notes {
                out.push(&n.rels);
            }
        }
        for d in &self.diagrams {
            out.push(&d.data_rels);
            out.push(&d.drawing_rels);
        }
        out.extend(
            self.charts
                .iter()
                .filter_map(|c| c.user_shapes.as_ref())
                .map(|u| u.rels.as_slice()),
        );
        out.push(&self.presentation_properties_rels);
        out.push(&self.view_properties_rels);
        out.push(&self.theme_variant_rels);
        // The charts' lists come last: a workbook target is resolved by the chart's place
        // among them.
        out.extend(self.extended_charts.iter().map(|c| c.rels.as_slice()));
        out.extend(self.charts.iter().map(|c| c.rels.as_slice()));
        out
    }
}

/// A named run of slides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub slides: Vec<String>,
}

/// A slide master with its theme and its layouts. The writer fills the master's layout
/// ID list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Master {
    pub key: String,
    pub master: p::SlideMaster,
    pub rels: Vec<Relationship>,
    pub theme: a::OfficeStyleSheet,
    /// What the theme part refers to: pictures in its fill styles.
    pub theme_rels: Vec<Relationship>,
    pub layouts: Vec<Layout>,
}

/// A slide layout, keyed so slides can name it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    pub key: String,
    pub layout: p::SlideLayout,
    pub rels: Vec<Relationship>,
    /// `a:themeOverride`: the colours, fonts and formats the layout takes in place of
    /// its master's theme.
    pub theme_override: Option<a::BaseStylesOverride>,
}

/// The notes master with its theme.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotesMaster {
    pub master: p::NotesMaster,
    pub rels: Vec<Relationship>,
    pub theme: a::OfficeStyleSheet,
    /// What the theme part refers to: pictures in its fill styles.
    pub theme_rels: Vec<Relationship>,
}

/// The handout master with its theme.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HandoutMaster {
    pub master: p::HandoutMaster,
    pub rels: Vec<Relationship>,
    pub theme: a::OfficeStyleSheet,
    /// What the theme part refers to: pictures in its fill styles.
    pub theme_rels: Vec<Relationship>,
}

/// A part the model does not know, kept as read. Its bytes are in [`Deck::assets`] under
/// its part name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreservedPart {
    /// The part that relates it: `presentation`, `master:<key>`, `layout:<key>`,
    /// `slide:<key>`, `notes:<slide key>`, `notesMaster` or `handoutMaster`.
    pub from: String,
    /// The relationship's ID in that part and its type.
    pub id: String,
    pub rel_type: String,
    /// The part name, which is also its path among the deck's files.
    pub name: String,
    pub content_type: String,
    /// The part's own relationships.
    pub rels: Vec<PreservedRel>,
}

/// A relationship of a preserved part, by its type as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservedRel {
    pub id: String,
    pub rel_type: String,
    pub target: RelTarget,
}

/// A custom XML data item: its file, and the file of its properties, by deck path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomXmlItem {
    pub item: String,
    pub properties: Option<String>,
}

/// A file the package holds about the deck rather than in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DocumentFile {
    /// Core properties: title, subject, creator, dates.
    Core,
    /// Extended properties: the application, counts, titles of parts.
    Extended,
    /// Custom properties.
    Custom,
    /// The thumbnail picture.
    Thumbnail,
}

/// A slide, the key of the layout it follows, and its notes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slide {
    pub key: String,
    pub layout: String,
    pub slide: p::Slide,
    pub rels: Vec<Relationship>,
    /// `a:themeOverride`: the colours, fonts and formats the slide takes in place of its
    /// layout's override or its master's theme.
    pub theme_override: Option<a::BaseStylesOverride>,
    pub notes: Option<Notes>,
    /// The slide's comments. The writer anchors each one that names no anchor to the
    /// slide, and links the comments part from the slide.
    pub comments: Vec<p188::Comment>,
    /// The slide's legacy comments.
    pub legacy_comments: Vec<p::Comment>,
}

impl Slide {
    /// The slide held to be shared by the decks that hold it ([`Deck::slides`]).
    #[must_use]
    pub fn shared(self) -> Arc<Slide> {
        Arc::new(self)
    }

    /// Whether the slide holds ink: a content part naming an ink file.
    #[must_use]
    pub fn holds_ink(&self) -> bool {
        self.rels.iter().any(|rel| rel.kind == RelKind::Ink)
    }

    /// Whether the slide holds a comment, modern or legacy.
    #[must_use]
    pub fn holds_comments(&self) -> bool {
        !self.comments.is_empty() || !self.legacy_comments.is_empty()
    }
}

/// A slide's notes page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notes {
    pub notes: p::NotesSlide,
    pub rels: Vec<Relationship>,
}

/// The relationship type of a presentation's reference to one of its slides.
pub const SLIDE_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide";

/// The relationship type of a presentation's tag list part.
pub const TAGS_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tags";

/// The relationship type of a presentation's smart tags (`p:smartTags`): a binary file of the
/// deck in PowerPoint 97-2003's SmartTagStore11Container form (MS-OI29500 2.1.1111).
pub const SMART_TAGS_RELATIONSHIP_TYPE: &str =
    "http://schemas.microsoft.com/office/2006/relationships/smartTags";

/// The relationship type of the page a presentation was published as (`p:htmlPubPr`), an address
/// outside the package (ECMA-376 Part 1, 13.4).
pub const PUBLISHED_PAGE_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/htmlPubSaveAs";

/// The relationship type of a slide's reference to an ink action file: the strokes drawn while
/// a recording was made, each with its start time (`iact:actions`).
pub const INK_ACTION_RELATIONSHIP_TYPE: &str =
    "http://schemas.microsoft.com/office/2011/relationships/inkAction";

/// A content part's reference to an ink action file of the deck.
pub const INK_ACTION_RELATIONSHIP: RelKind = RelKind::Product(INK_ACTION_RELATIONSHIP_TYPE);

/// A reference to the page the presentation was published as.
pub const PUBLISHED_PAGE_RELATIONSHIP: RelKind = RelKind::Product(PUBLISHED_PAGE_RELATIONSHIP_TYPE);

/// A reference to a slide, its target [`ProductTarget::Unit`] with the slide's key.
pub const SLIDE_RELATIONSHIP: RelKind = RelKind::Product(SLIDE_RELATIONSHIP_TYPE);

/// A reference to a tag list part, its target [`ProductTarget::Part`] with the index into
/// [`Deck::tags`].
pub const TAGS_RELATIONSHIP: RelKind = RelKind::Product(TAGS_RELATIONSHIP_TYPE);

/// A reference to the presentation's smart tags, a file of the deck.
pub const SMART_TAGS_RELATIONSHIP: RelKind = RelKind::Product(SMART_TAGS_RELATIONSHIP_TYPE);
