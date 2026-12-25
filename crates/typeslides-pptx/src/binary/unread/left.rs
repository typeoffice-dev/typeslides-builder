//! The kinds of content a binary presentation holds that the reader takes nothing from, and the
//! words the import report names each with.

/// What was left behind. The variants stand in the order the report lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Left {
    // What a person looking at a page or a show misses.
    Table,
    Animation,
    Movie,
    Sound,
    TransitionSound,
    ActionSound,
    Transition,
    EmbeddedObject,
    LinkedObject,
    Control,
    Comment,
    PointerAction,
    ClickAction,
    OutlineLink,
    ScreenTip,
    Diagram,
    Picture,
    PictureColors,
    Adjustment,
    Shadow,
    ThreeD,
    Perspective,
    GradientStops,
    LineDetail,
    SideLine,
    Ink,
    Equation,
    TabStops,
    TextDirection,
    LineRules,
    DateField,
    DeepGroup,
    Unplaced,
    // What concerns the presentation as a whole, or only a person who edits it.
    MissingSlide,
    RepeatedSlide,
    UnlistedSheet,
    LostNotes,
    ShowSettings,
    CustomShow,
    HandoutMaster,
    FooterSettings,
    EmbeddedFont,
    PictureBullet,
    OutlineNumbering,
    StyleNumbering,
    MasterLevels,
    MasterTransition,
    TextLanguage,
    TextDefaults,
    TextExtras,
    LineBreaking,
    WordArtDetail,
    TextBoxDetail,
    GeometryDetail,
    CalloutDetail,
    Connection,
    ColorSchemes,
    Names,
    Bookmark,
    CustomTag,
    Macros,
    ReviewerChanges,
    PhotoAlbum,
    SlideLibrary,
    DocumentInformation,
    ModifyPassword,
    WebPublishing,
    MailEnvelope,
    PrintSettings,
    BlackAndWhite,
    Locks,
    MasterSettings,
    ViewSettings,
    NewerCopy,
    /// A shape property the reader does not know, by its number.
    Property(u16),
    /// A record the reader does not know, by its number.
    Record(u16),
    /// The records overlap, so not all of them were looked at.
    Overlap,
}

impl Left {
    /// Whether the report counts it for the presentation rather than for the page it stands on.
    pub fn of_presentation(self) -> bool {
        self >= Left::MissingSlide
    }

    /// The words for `n` of it; none for the kinds the report lists by their numbers after the
    /// others.
    pub fn words(self, n: usize) -> Option<String> {
        let counted = |one: &str, many: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        Some(match self {
            Left::Table => counted(
                "table (read as a group of shapes)",
                "tables (read as groups of shapes)",
            ),
            Left::Animation => "animations".into(),
            Left::Movie => counted(
                "movie (its picture is read)",
                "movies (their pictures are read)",
            ),
            Left::Sound => counted(
                "sound (its picture is read)",
                "sounds (their pictures are read)",
            ),
            Left::TransitionSound => "the sound of the transition".into(),
            Left::ActionSound => counted("sound of an action", "sounds of actions"),
            Left::Transition => "the transition".into(),
            Left::EmbeddedObject => counted(
                "embedded object (its picture is read)",
                "embedded objects (their pictures are read)",
            ),
            Left::LinkedObject => counted(
                "linked object (its picture is read)",
                "linked objects (their pictures are read)",
            ),
            Left::Control => counted(
                "control (its picture is read)",
                "controls (their pictures are read)",
            ),
            Left::Comment => counted("comment", "comments"),
            Left::PointerAction => counted(
                "action for the pointer over an object",
                "actions for the pointer over an object",
            ),
            Left::ClickAction => counted(
                "click action (a macro, a program, a custom show or a missing target)",
                "click actions (macros, programs, custom shows or missing targets)",
            ),
            Left::OutlineLink => counted("link in a placeholder", "links in placeholders"),
            Left::ScreenTip => counted("screen tip", "screen tips"),
            Left::Diagram => counted(
                "diagram (read as a group of shapes)",
                "diagrams (read as groups of shapes)",
            ),
            Left::Picture => counted(
                "picture in a form that is not read",
                "pictures in a form that is not read",
            ),
            Left::PictureColors => counted(
                "picture's colour changes (contrast, brightness, transparent colour)",
                "pictures' colour changes (contrast, brightness, transparent colour)",
            ),
            Left::Adjustment => counted(
                "shape drawn without its adjustments",
                "shapes drawn without their adjustments",
            ),
            Left::Shadow => counted("shape shadow", "shape shadows"),
            Left::ThreeD => counted("three-dimensional effect", "three-dimensional effects"),
            Left::Perspective => counted("perspective effect", "perspective effects"),
            Left::GradientStops => counted(
                "gradient of more than two colours",
                "gradients of more than two colours",
            ),
            Left::LineDetail => counted(
                "line's pattern, caps or own dashes",
                "lines' patterns, caps or own dashes",
            ),
            Left::SideLine => counted(
                "shape with lines of its own per side",
                "shapes with lines of their own per side",
            ),
            Left::Ink => counted("ink drawing", "ink drawings"),
            Left::Equation => counted("equation", "equations"),
            Left::TabStops => counted("text with tab stops", "texts with tab stops"),
            Left::TextDirection => counted("text set right to left", "texts set right to left"),
            Left::LineRules => counted(
                "text with its own rules for breaking or aligning lines",
                "texts with their own rules for breaking or aligning lines",
            ),
            Left::DateField => counted("date in a form of its own", "dates in a form of their own"),
            Left::DeepGroup => counted(
                "group nested too deep to read",
                "groups nested too deep to read",
            ),
            Left::Unplaced => counted("shape without a place", "shapes without a place"),
            Left::MissingSlide => counted(
                "page the list names and the file does not hold",
                "pages the list names and the file does not hold",
            ),
            Left::RepeatedSlide => counted("page listed again", "pages listed again"),
            Left::UnlistedSheet => counted(
                "page or master that no slide uses",
                "pages or masters that no slide uses",
            ),
            Left::LostNotes => counted("notes page of no slide", "notes pages of no slide"),
            Left::ShowSettings => "the slide show settings".into(),
            Left::CustomShow => counted("custom show", "custom shows"),
            Left::HandoutMaster => "the handout master".into(),
            Left::FooterSettings => "the header and footer settings of masters and notes".into(),
            Left::EmbeddedFont => counted("embedded font", "embedded fonts"),
            Left::PictureBullet => counted("picture bullet", "picture bullets"),
            Left::OutlineNumbering => "numbering of placeholder text".into(),
            Left::StyleNumbering => "numbering of the text styles".into(),
            Left::MasterLevels => "the levels of the masters' sample text".into(),
            Left::MasterTransition => "the transitions of masters".into(),
            Left::TextLanguage => "the languages of the text".into(),
            Left::TextDefaults => "the defaults under the text styles".into(),
            Left::TextExtras => "smart tags and further fonts of the text".into(),
            Left::LineBreaking => "the characters set for line breaking".into(),
            Left::WordArtDetail => "the style and spacing of WordArt".into(),
            Left::TextBoxDetail => "the font turn and links of text boxes".into(),
            Left::GeometryDetail => {
                "the text areas, handles and connection sites of freeforms".into()
            }
            Left::CalloutDetail => "the settings of callouts".into(),
            Left::Connection => counted("attachment of a connector", "attachments of connectors"),
            Left::ColorSchemes => "the masters' further colour schemes".into(),
            Left::Names => "the names of slides and designs".into(),
            Left::Bookmark => counted("bookmark", "bookmarks"),
            Left::CustomTag => counted("custom tag", "custom tags"),
            Left::Macros => "the macros".into(),
            Left::ReviewerChanges => "the changes of reviewers".into(),
            Left::PhotoAlbum => "the photo album settings".into(),
            Left::SlideLibrary => "the link to a slide library".into(),
            Left::DocumentInformation => "the copyright and keywords".into(),
            Left::ModifyPassword => "the password for changes".into(),
            Left::WebPublishing => "the settings for publishing on the web".into(),
            Left::MailEnvelope => "the mail envelope".into(),
            Left::PrintSettings => "the print settings".into(),
            Left::BlackAndWhite => "the black and white settings of shapes".into(),
            Left::Locks => "the locks of shapes".into(),
            Left::MasterSettings => "whether masters are kept or animated".into(),
            Left::ViewSettings => "the view settings".into(),
            Left::NewerCopy => "the copies of themes, layouts and shapes for newer versions".into(),
            Left::Overlap => "records that overlap".into(),
            Left::Property(_) | Left::Record(_) => return None,
        })
    }
}
