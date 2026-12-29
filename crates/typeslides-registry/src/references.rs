//! The PresentationML rows of the registry's reference tables: the attributes of the
//! presentation's elements that refer outside their part, those that name a shape of the same
//! part, and those the package writer sets. The DrawingML rows are the shared tables ([`typecore_registry::REL_ATTRIBUTES`],
//! [`typecore_registry::SHAPE_REFERENCES`]); the registration holds these ([`typecore_registry::ProductComponents`]).

use typecore_model::relationship::RelKind;
use typeslides_model::deck::{
    PUBLISHED_PAGE_RELATIONSHIP, SLIDE_RELATIONSHIP, SMART_TAGS_RELATIONSHIP, TAGS_RELATIONSHIP,
};

/// The relationship each referring attribute of a PresentationML element makes, by
/// `(type, attribute)`.
pub const PRESENTATION_REL_ATTRIBUTES: &[(&str, &str, RelKind)] = &[
    ("p14:CT_Media", "r:embed", RelKind::Media),
    ("p14:CT_Media", "r:link", RelKind::Media),
    ("p173:CT_Track", "r:embed", RelKind::Track),
    ("p173:CT_Track", "r:link", RelKind::Track),
    ("p:CT_OleObject", "r:id", RelKind::OleObject),
    ("p:CT_EmbeddedFontDataId", "r:id", RelKind::Font),
    ("p:CT_TagsData", "r:id", TAGS_RELATIONSHIP),
    ("p:CT_CustomerData", "r:id", RelKind::CustomXml),
    ("p:CT_Control", "r:id", RelKind::Control),
    ("p:CT_Rel", "r:id", RelKind::Ink),
    (
        "p:CT_HtmlPublishProperties",
        "r:id",
        PUBLISHED_PAGE_RELATIONSHIP,
    ),
    ("p:CT_SmartTags", "r:id", SMART_TAGS_RELATIONSHIP),
    ("p:CT_OutlineViewSlideEntry", "r:id", SLIDE_RELATIONSHIP),
    (
        "p:CT_SlideRelationshipListEntry",
        "r:id",
        SLIDE_RELATIONSHIP,
    ),
];

/// Attributes of PresentationML elements that name a shape of the same part: an animation's
/// target or build entry, a control, an OLE object, a media bookmark and a recorded show
/// event's object ([MS-PPTX] 2.3.3.16, 2.3.3.17, 2.3.3.19, 2.3.3.31).
pub const PRESENTATION_SHAPE_REFERENCES: &[(&str, &str)] = &[
    ("p:CT_TLShapeTargetElement", "spid"),
    ("p:CT_TLSubShapeId", "spid"),
    ("p:CT_TLBuildParagraph", "spid"),
    ("p:CT_TLBuildDiagram", "spid"),
    ("p:CT_TLOleBuildChart", "spid"),
    ("p:CT_TLGraphicalObjectBuild", "spid"),
    ("p:CT_Control", "spid"),
    ("p:CT_OleObject", "spid"),
    ("p14:CT_MediaBookmarkTarget", "spid"),
    ("p14:CT_TriggerEventRecord", "objId"),
    ("p14:CT_MediaPlaybackEventRecord", "objId"),
    ("p14:CT_MediaSeekEventRecord", "objId"),
    ("p14:CT_NullEventRecord", "objId"),
];

/// Attributes the package writer sets, each naming the part a list entry stands for: a deck
/// writes the list's members as structure, never these.
pub const PACKAGE_WRITER_SETS: &[(&str, &str)] = &[
    ("p:CT_SlideIdListEntry", "r:id"),
    ("p:CT_SlideMasterIdListEntry", "r:id"),
    ("p:CT_SlideLayoutIdListEntry", "r:id"),
    ("p:CT_NotesMasterIdListEntry", "r:id"),
    ("p:CT_HandoutMasterIdListEntry", "r:id"),
    ("p188:CT_CommentRelationship", "r:id"),
];

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use typecore_model::schema::drawing;
    use typeslides_model::schema::presentation;

    use super::*;
    use typecore_registry::{REL_ATTRIBUTES, SHAPE_REFERENCES};

    #[test]
    fn each_row_is_in_the_table_of_its_schema_family() {
        let drawing: BTreeSet<&str> = drawing::bindings().iter().map(|t| t.ct).collect();
        let presentation: BTreeSet<&str> = presentation::bindings().iter().map(|t| t.ct).collect();
        let shared = REL_ATTRIBUTES
            .iter()
            .map(|&(ct, ..)| ct)
            .chain(SHAPE_REFERENCES.iter().map(|&(ct, _)| ct));
        for ct in shared {
            assert!(drawing.contains(ct), "{ct} is no DrawingML type");
        }
        let own = PRESENTATION_REL_ATTRIBUTES
            .iter()
            .map(|&(ct, ..)| ct)
            .chain(PRESENTATION_SHAPE_REFERENCES.iter().map(|&(ct, _)| ct))
            .chain(PACKAGE_WRITER_SETS.iter().map(|&(ct, _)| ct));
        for ct in own {
            assert!(presentation.contains(ct), "{ct} is no PresentationML type");
        }
    }
}
