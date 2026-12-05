//! Schema-bound types of the `p15` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p14, p16, p173, p184, p188, p202, p216, p223, p228, p232, p1710, p1912, pc,
    pc2, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p15:CT_PresenceInfo")]
pub struct PresenceInfo {
    #[ooxml(attr = "userId", required)]
    pub user_id: Option<String>,
    #[ooxml(attr = "providerId", required)]
    pub provider_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p15:CT_CommentThreading")]
pub struct CommentThreading {
    #[ooxml(attr = "timeZoneBias")]
    pub time_zone_bias: Option<i64>,
    #[ooxml(child = "p15:parentCm")]
    pub parent_cm: Option<Box<ParentCommentIdentifier>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p15:CT_ParentCommentIdentifier")]
pub struct ParentCommentIdentifier {
    #[ooxml(attr = "authorId")]
    pub author_id: Option<i64>,
    #[ooxml(attr = "idx")]
    pub idx: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p15:CT_ExtendedGuideList")]
pub struct ExtendedGuideList {
    #[ooxml(child = "p15:guide")]
    pub guide: Vec<ExtendedGuide>,
    #[ooxml(child = "p15:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p15:CT_ExtendedGuide")]
pub struct ExtendedGuide {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "orient")]
    pub orient: Option<dgm::Direction2>,
    #[ooxml(attr = "pos")]
    pub pos: Option<i64>,
    #[ooxml(attr = "userDrawn")]
    pub user_drawn: Option<bool>,
    #[ooxml(child = "p15:clr", required)]
    pub clr: Option<Box<a::Color>>,
    #[ooxml(child = "p15:extLst")]
    pub ext_lst: Option<Box<p::ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p15:CT_ChartTrackingRefBased")]
pub struct ChartTrackingRefBased {
    #[ooxml(attr = "val", required)]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p15:CT_PresetTransition")]
pub struct PresetTransition {
    #[ooxml(attr = "prst")]
    pub prst: Option<String>,
    #[ooxml(attr = "invX")]
    pub inv_x: Option<bool>,
    #[ooxml(attr = "invY")]
    pub inv_y: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![
        PresenceInfo::binding(),
        CommentThreading::binding(),
        ParentCommentIdentifier::binding(),
        ExtendedGuideList::binding(),
        ExtendedGuide::binding(),
        ChartTrackingRefBased::binding(),
        PresetTransition::binding(),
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
