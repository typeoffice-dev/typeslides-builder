//! Schema-bound types of the `p14` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p15, p16, p173, p184, p188, p202, p216, p223, p228, p232, p1710, p1912, pc,
    pc2, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_LaserTraceList")]
pub struct LaserTraceList {
    #[ooxml(child = "p14:tracePtLst")]
    pub trace_pt_lst: Vec<LaserTrace>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_LaserTrace")]
pub struct LaserTrace {
    #[ooxml(child = "p14:tracePt")]
    pub trace_pt: Vec<LaserTracePoint>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_LaserTracePoint")]
pub struct LaserTracePoint {
    #[ooxml(attr = "t", required)]
    pub t: Option<String>,
    #[ooxml(attr = "x", required)]
    pub x: Option<i64>,
    #[ooxml(attr = "y", required)]
    pub y: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_ShowEventRecordList")]
pub struct ShowEventRecordList {
    #[ooxml(choice)]
    pub choice: Vec<ShowEventRecordListChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_TriggerEventRecord")]
pub struct TriggerEventRecord {
    #[ooxml(attr = "type", required)]
    pub type_: Option<p::TLTriggerEvent>,
    #[ooxml(attr = "time", required)]
    pub time: Option<String>,
    #[ooxml(attr = "objId", required)]
    pub obj_id: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_MediaPlaybackEventRecord")]
pub struct MediaPlaybackEventRecord {
    #[ooxml(attr = "time", required)]
    pub time: Option<String>,
    #[ooxml(attr = "objId", required)]
    pub obj_id: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_MediaSeekEventRecord")]
pub struct MediaSeekEventRecord {
    #[ooxml(attr = "time", required)]
    pub time: Option<String>,
    #[ooxml(attr = "objId", required)]
    pub obj_id: Option<i64>,
    #[ooxml(attr = "seek", required)]
    pub seek: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_NullEventRecord")]
pub struct NullEventRecord {
    #[ooxml(attr = "time", required)]
    pub time: Option<String>,
    #[ooxml(attr = "objId", required)]
    pub obj_id: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ShowEventRecordListChoiceChoice {
    #[ooxml(child = "p14:triggerEvt")]
    TriggerEvt(Box<TriggerEventRecord>),
    #[ooxml(child = "p14:playEvt")]
    PlayEvt(Box<MediaPlaybackEventRecord>),
    #[ooxml(child = "p14:stopEvt")]
    StopEvt(Box<MediaPlaybackEventRecord>),
    #[ooxml(child = "p14:pauseEvt")]
    PauseEvt(Box<MediaPlaybackEventRecord>),
    #[ooxml(child = "p14:resumeEvt")]
    ResumeEvt(Box<MediaPlaybackEventRecord>),
    #[ooxml(child = "p14:seekEvt")]
    SeekEvt(Box<MediaSeekEventRecord>),
    #[ooxml(child = "p14:nullEvt")]
    NullEvt(Box<NullEventRecord>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_RandomId")]
pub struct RandomId {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_BrowseMode")]
pub struct BrowseMode {
    #[ooxml(attr = "showStatus")]
    pub show_status: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_ShowMediaControls")]
pub struct ShowMediaControls {
    #[ooxml(attr = "val", required)]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_Media")]
pub struct Media {
    #[ooxml(attr = "r:embed")]
    pub r_embed: Option<String>,
    #[ooxml(attr = "r:link")]
    pub r_link: Option<String>,
    #[ooxml(child = "p14:trim")]
    pub trim: Option<Box<MediaTrim>>,
    #[ooxml(child = "p14:fade")]
    pub fade: Option<Box<MediaFade>>,
    #[ooxml(child = "p14:bmkLst")]
    pub bmk_lst: Option<Box<MediaBookmarkList>>,
    #[ooxml(child = "p14:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_MediaTrim")]
pub struct MediaTrim {
    #[ooxml(attr = "st")]
    pub st: Option<String>,
    #[ooxml(attr = "end")]
    pub end: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_MediaFade")]
pub struct MediaFade {
    #[ooxml(attr = "in")]
    pub in_: Option<String>,
    #[ooxml(attr = "out")]
    pub out: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_MediaBookmarkList")]
pub struct MediaBookmarkList {
    #[ooxml(child = "p14:bmk")]
    pub bmk: Vec<MediaBookmark>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_MediaBookmark")]
pub struct MediaBookmark {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "time")]
    pub time: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_SectionProperties")]
pub struct SectionProperties {
    #[ooxml(child = "p14:section", required)]
    pub section: Vec<SectionOld>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_SectionOld")]
pub struct SectionOld {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "slideIdLst")]
    pub slide_id_lst: Option<String>,
    #[ooxml(attr = "id")]
    pub id: Option<String>,
    #[ooxml(child = "p14:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_SectionList")]
pub struct SectionList {
    #[ooxml(child = "p14:section", required)]
    pub section: Vec<Section>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_Section")]
pub struct Section {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "id")]
    pub id: Option<String>,
    #[ooxml(child = "p14:sldIdLst", required)]
    pub sld_id_lst: Option<Box<SectionSlideIdList>>,
    #[ooxml(child = "p14:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_SectionSlideIdList")]
pub struct SectionSlideIdList {
    #[ooxml(child = "p14:sldId")]
    pub sld_id: Vec<SectionSlideIdListEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_SectionSlideIdListEntry")]
pub struct SectionSlideIdListEntry {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_DiscardImageEditData")]
pub struct DiscardImageEditData {
    #[ooxml(attr = "val", required)]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_DefaultImageDpi")]
pub struct DefaultImageDpi {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_ContentPartNonVisual")]
pub struct ContentPartNonVisual {
    #[ooxml(child = "p14:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "p14:cNvContentPartPr")]
    pub c_nv_content_part_pr: Option<Box<a14::NonVisualInkContentPartProperties>>,
    #[ooxml(child = "p14:nvPr", required)]
    pub nv_pr: Option<Box<p::ApplicationNonVisualDrawingProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_FlyThroughTransition")]
pub struct FlyThroughTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<p::TransitionInOutDirectionType>,
    #[ooxml(attr = "hasBounce")]
    pub has_bounce: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_GlitterTransition")]
pub struct GlitterTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<p::TransitionSideDirectionType>,
    #[ooxml(attr = "pattern")]
    pub pattern: Option<TransitionPattern>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TransitionPattern, "p14:ST_TransitionPattern", { Diamond => "diamond", Hexagon => "hexagon" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_LeftRightDirectionTransition")]
pub struct LeftRightDirectionTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<TransitionLeftRightDirectionType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TransitionLeftRightDirectionType, "p14:ST_TransitionLeftRightDirectionType", { L => "l", R => "r" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_MediaBookmarkTarget")]
pub struct MediaBookmarkTarget {
    #[ooxml(attr = "spid", required)]
    pub spid: Option<i64>,
    #[ooxml(attr = "bmkName", required)]
    pub bmk_name: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_PrismTransition")]
pub struct PrismTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<p::TransitionSideDirectionType>,
    #[ooxml(attr = "isContent")]
    pub is_content: Option<bool>,
    #[ooxml(attr = "isInverted")]
    pub is_inverted: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_RevealTransition")]
pub struct RevealTransition {
    #[ooxml(attr = "thruBlk")]
    pub thru_blk: Option<bool>,
    #[ooxml(attr = "dir")]
    pub dir: Option<TransitionLeftRightDirectionType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_RippleTransition")]
pub struct RippleTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<RippleTransitionDir>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TransitionCenterDirectionType, "p14:ST_TransitionCenterDirectionType", { Center => "center" });

typecore_ooxml::union_value!(RippleTransitionDir, "p14:CT_RippleTransition@dir", { token TransitionCornerDirectionType(p::TransitionCornerDirectionType), token TransitionCenterDirectionType(TransitionCenterDirectionType) });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p14:CT_ShredTransition")]
pub struct ShredTransition {
    #[ooxml(attr = "pattern")]
    pub pattern: Option<TransitionShredPattern>,
    #[ooxml(attr = "dir")]
    pub dir: Option<p::TransitionInOutDirectionType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TransitionShredPattern, "p14:ST_TransitionShredPattern", { Strip => "strip", Rectangle => "rectangle" });

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![
        LaserTraceList::binding(),
        LaserTrace::binding(),
        LaserTracePoint::binding(),
        ShowEventRecordList::binding(),
        TriggerEventRecord::binding(),
        MediaPlaybackEventRecord::binding(),
        MediaSeekEventRecord::binding(),
        NullEventRecord::binding(),
        RandomId::binding(),
        BrowseMode::binding(),
        ShowMediaControls::binding(),
        Media::binding(),
        MediaTrim::binding(),
        MediaFade::binding(),
        MediaBookmarkList::binding(),
        MediaBookmark::binding(),
        SectionProperties::binding(),
        SectionOld::binding(),
        SectionList::binding(),
        Section::binding(),
        SectionSlideIdList::binding(),
        SectionSlideIdListEntry::binding(),
        DiscardImageEditData::binding(),
        DefaultImageDpi::binding(),
        ContentPartNonVisual::binding(),
        FlyThroughTransition::binding(),
        GlitterTransition::binding(),
        LeftRightDirectionTransition::binding(),
        MediaBookmarkTarget::binding(),
        PrismTransition::binding(),
        RevealTransition::binding(),
        RippleTransition::binding(),
        ShredTransition::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![
        TransitionPattern::BINDING,
        TransitionLeftRightDirectionType::BINDING,
        TransitionCenterDirectionType::BINDING,
        TransitionShredPattern::BINDING,
    ]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![RippleTransitionDir::BINDING]
}
