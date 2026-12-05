//! The errors assembling a deck can end in.

use super::*;

/// Why a deck cannot be written as a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssembleError {
    /// A deck has no slide master.
    NoMaster,
    /// A slide names a layout no master has.
    UnknownLayout { slide: String, layout: String },
    /// Two layouts, or two slides, share a key.
    DuplicateKey(String),
    /// A slide has notes and the deck has no notes master.
    NotesWithoutMaster { slide: String },
    /// The deck has sections and a slide is in none of them, or in more than one.
    SectionMembership { slide: String },
    /// A relationship points at nothing the deck has.
    DanglingTarget { part: String, target: String },
    /// A file's extension says nothing about what it holds.
    UnknownFileType(String),
    /// A chart's workbook could not be written.
    Workbook(String),
    /// A file the deck names was released and could not be read again.
    Asset(AssetError),
    /// A part's preset geometry states an adjust list PowerPoint asks to repair: some of
    /// the adjust values the preset takes, another name, or all of them in another order.
    RefusedAdjusts {
        part: String,
        preset: String,
        stated: Vec<String>,
        takes: Vec<String>,
    },
    /// A part holds a slide jump no relationship names the slide of
    /// (`ppaction://hlinksldjump` with an empty or missing `r:id`): PowerPoint asks to repair a
    /// deck holding one.
    UnlinkedSlideJump {
        part: String,
        element: &'static str,
        action: String,
    },
}

impl fmt::Display for AssembleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssembleError::NoMaster => write!(f, "the deck has no slide master"),
            AssembleError::UnknownLayout { slide, layout } => {
                write!(
                    f,
                    "slide {slide:?} follows layout {layout:?}, which no master has"
                )
            }
            AssembleError::DuplicateKey(key) => write!(f, "two parts share the key {key:?}"),
            AssembleError::NotesWithoutMaster { slide } => {
                write!(
                    f,
                    "slide {slide:?} has notes and the deck has no notes master"
                )
            }
            AssembleError::SectionMembership { slide } => {
                write!(f, "slide {slide:?} is not in exactly one section")
            }
            AssembleError::DanglingTarget { part, target } => {
                write!(f, "{part} refers to {target}, which the deck does not have")
            }
            AssembleError::UnknownFileType(path) => {
                write!(f, "{path}: no content type for this extension")
            }
            AssembleError::Workbook(e) => write!(f, "a chart's workbook: {e}"),
            AssembleError::Asset(e) => write!(f, "{e}"),
            AssembleError::RefusedAdjusts {
                part,
                preset,
                stated,
                takes,
            } => write!(
                f,
                "{part}: a:prstGeom {preset} states adjust values [{}]; PowerPoint asks to \
                 repair a preset whose a:avLst does not state every adjust value it takes [{}] \
                 in that order, or none",
                stated.join(", "),
                takes.join(", ")
            ),
            AssembleError::UnlinkedSlideJump {
                part,
                element,
                action,
            } => write!(
                f,
                "{part}: {element} {action:?} names its slide by no relationship; PowerPoint asks \
                 to repair a deck holding a slide jump without one"
            ),
        }
    }
}

impl std::error::Error for AssembleError {}
