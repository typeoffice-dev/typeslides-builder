//! Schema-bound types of the `p228` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p14, p15, p16, p173, p184, p188, p202, p216, p223, p232, p1710, p1912, pc,
    pc2, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskDetails")]
pub struct TaskDetails {
    #[ooxml(attr = "deleted")]
    pub deleted: Option<bool>,
    #[ooxml(attr = "inactive")]
    pub inactive: Option<bool>,
    #[ooxml(child = "p228:history", required)]
    pub history: Option<Box<TaskHistory>>,
    #[ooxml(child = "p228:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskHistory")]
pub struct TaskHistory {
    #[ooxml(child = "p228:event")]
    pub event: Vec<TaskHistoryEvent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskHistoryEvent")]
pub struct TaskHistoryEvent {
    #[ooxml(attr = "time", required)]
    pub time: Option<String>,
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(child = "p228:atrbtn", required)]
    pub atrbtn: Option<Box<TaskAssignUnassignUser>>,
    #[ooxml(child = "p228:anchr")]
    pub anchr: Option<Box<TaskAnchor>>,
    #[ooxml(choice)]
    pub choice: Option<TaskHistoryEventChoiceChoice>,
    #[ooxml(child = "p228:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskAssignUnassignUser")]
pub struct TaskAssignUnassignUser {
    #[ooxml(attr = "authorId", required)]
    pub author_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskAnchor")]
pub struct TaskAnchor {
    #[ooxml(child = "p228:comment", required)]
    pub comment: Option<Box<CommentAnchor>>,
    #[ooxml(child = "p228:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_CommentAnchor")]
pub struct CommentAnchor {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskTitleEventInfo")]
pub struct TaskTitleEventInfo {
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskScheduleEventInfo")]
pub struct TaskScheduleEventInfo {
    #[ooxml(attr = "stDt")]
    pub st_dt: Option<String>,
    #[ooxml(attr = "endDt")]
    pub end_dt: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskProgressEventInfo")]
pub struct TaskProgressEventInfo {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskUndo")]
pub struct TaskUndo {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p228:CT_TaskUnknownRecord")]
pub struct TaskUnknownRecord {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TaskHistoryEventChoiceChoice {
    #[ooxml(child = "p228:asgn")]
    Asgn(Box<TaskAssignUnassignUser>),
    #[ooxml(child = "p228:add")]
    Add(Box<p::Empty>),
    #[ooxml(child = "p228:title")]
    Title(Box<TaskTitleEventInfo>),
    #[ooxml(child = "p228:date")]
    Date(Box<TaskScheduleEventInfo>),
    #[ooxml(child = "p228:pcntCmplt")]
    PcntCmplt(Box<TaskProgressEventInfo>),
    #[ooxml(child = "p228:unasgnAll")]
    UnasgnAll(Box<p::Empty>),
    #[ooxml(child = "p228:undo")]
    Undo(Box<TaskUndo>),
    #[ooxml(child = "p228:unknown")]
    Unknown(Box<TaskUnknownRecord>),
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![
        TaskDetails::binding(),
        TaskHistory::binding(),
        TaskHistoryEvent::binding(),
        TaskAssignUnassignUser::binding(),
        TaskAnchor::binding(),
        CommentAnchor::binding(),
        TaskTitleEventInfo::binding(),
        TaskScheduleEventInfo::binding(),
        TaskProgressEventInfo::binding(),
        TaskUndo::binding(),
        TaskUnknownRecord::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![]
}
