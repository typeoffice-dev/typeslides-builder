//! Schema-bound types of the `p188` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p14, p15, p16, p173, p184, p202, p216, p223, p228, p232, p1710, p1912, pc,
    pc2, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_CommentRelationship")]
pub struct CommentRelationship {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_Author")]
pub struct Author {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(attr = "initials")]
    pub initials: Option<String>,
    #[ooxml(attr = "userId", required)]
    pub user_id: Option<String>,
    #[ooxml(attr = "providerId", required)]
    pub provider_id: Option<String>,
    #[ooxml(child = "p188:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_AuthorList")]
pub struct AuthorList {
    #[ooxml(child = "p188:author")]
    pub author: Vec<Author>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_Comment")]
pub struct Comment {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(attr = "authorId", required)]
    pub author_id: Option<String>,
    #[ooxml(attr = "status")]
    pub status: Option<CommentStatus>,
    #[ooxml(attr = "created", required)]
    pub created: Option<String>,
    #[ooxml(attr = "tags")]
    pub tags: Option<String>,
    #[ooxml(attr = "likes")]
    pub likes: Option<String>,
    #[ooxml(attr = "startDate")]
    pub start_date: Option<String>,
    #[ooxml(attr = "dueDate")]
    pub due_date: Option<String>,
    #[ooxml(attr = "assignedTo")]
    pub assigned_to: Option<String>,
    #[ooxml(attr = "complete")]
    pub complete: Option<i64>,
    #[ooxml(attr = "priority")]
    pub priority: Option<i64>,
    #[ooxml(attr = "title")]
    pub title: Option<String>,
    #[ooxml(choice, required)]
    pub choice: Option<CommentChoiceChoice>,
    #[ooxml(child = "p188:pos")]
    pub pos: Option<Box<a::Point2D>>,
    #[ooxml(child = "p188:replyLst")]
    pub reply_lst: Option<Box<CommentReplyList>>,
    #[ooxml(child = "p188:txBody")]
    pub tx_body: Option<Box<a::TextBody>>,
    #[ooxml(child = "p188:extLst")]
    pub ext_lst: Option<Box<CommentPropertiesExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(CommentStatus, "p188:ST_CommentStatus", { Active => "active", Resolved => "resolved", Closed => "closed" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_CommentUnknownAnchor")]
pub struct CommentUnknownAnchor {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum CommentChoiceChoice {
    #[ooxml(child = "pc:sldMkLst")]
    SldMkLst(Box<pc::SlideMonikerList>),
    #[ooxml(child = "pc:sldLayoutMkLst")]
    SldLayoutMkLst(Box<pc::SlideLayoutMonikerList>),
    #[ooxml(child = "pc:sldMasterMkLst")]
    SldMasterMkLst(Box<pc::MainMasterMonikerList>),
    #[ooxml(child = "oac:deMkLst")]
    DeMkLst(Box<oac::DrawingElementMonikerList>),
    #[ooxml(child = "oac:txBodyMkLst")]
    TxBodyMkLst(Box<oac::TextBodyMonikerList>),
    #[ooxml(child = "oac:txMkLst")]
    TxMkLst(Box<oac::TextCharRangeMonikerList>),
    #[ooxml(child = "oac:tcMkLst")]
    TcMkLst(Box<oac::TableCellMonikerList>),
    #[ooxml(child = "oac:trMkLst")]
    TrMkLst(Box<oac::TableRowMonikerList>),
    #[ooxml(child = "oac:gridColMkLst")]
    GridColMkLst(Box<oac::TableColumnMonikerList>),
    #[ooxml(child = "p188:unknownAnchor")]
    UnknownAnchor(Box<CommentUnknownAnchor>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_CommentReplyList")]
pub struct CommentReplyList {
    #[ooxml(child = "p188:reply")]
    pub reply: Vec<CommentReply>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_CommentReply")]
pub struct CommentReply {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(attr = "authorId", required)]
    pub author_id: Option<String>,
    #[ooxml(attr = "status")]
    pub status: Option<CommentStatus>,
    #[ooxml(attr = "created", required)]
    pub created: Option<String>,
    #[ooxml(attr = "tags")]
    pub tags: Option<String>,
    #[ooxml(attr = "likes")]
    pub likes: Option<String>,
    #[ooxml(child = "p188:txBody")]
    pub tx_body: Option<Box<a::TextBody>>,
    #[ooxml(child = "p188:extLst")]
    pub ext_lst: Option<Box<CommentPropertiesExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_CommentPropertiesExtensionList")]
pub struct CommentPropertiesExtensionList {
    #[ooxml(child = "p:ext")]
    pub ext: Vec<CommentPropertiesExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_CommentPropertiesExtension")]
pub struct CommentPropertiesExtension {
    /// The XSD requires `uri` on every `ext`; the Open XML SDK leaves it out of this type.
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p228:taskDetails")]
    pub task_details: Option<Box<p228::TaskDetails>>,
    #[ooxml(child = "p223:reactions")]
    pub reactions: Option<Box<p223::Reactions>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p188:CT_CommentList")]
pub struct CommentList {
    #[ooxml(child = "p188:cm")]
    pub cm: Vec<Comment>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![
        CommentRelationship::binding(),
        Author::binding(),
        AuthorList::binding(),
        Comment::binding(),
        CommentUnknownAnchor::binding(),
        CommentReplyList::binding(),
        CommentReply::binding(),
        CommentPropertiesExtensionList::binding(),
        CommentPropertiesExtension::binding(),
        CommentList::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![CommentStatus::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![]
}
