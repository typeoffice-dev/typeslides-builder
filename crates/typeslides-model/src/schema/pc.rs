//! Schema-bound types of the `pc` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p14, p15, p16, p173, p184, p188, p202, p216, p223, p228, p232, p1710, p1912,
    pc2, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_CommentAuthorMonikerList")]
pub struct CommentAuthorMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_CommentMonikerList")]
pub struct CommentMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_StringTagMonikerList")]
pub struct StringTagMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_CustomShowMonikerList")]
pub struct CustomShowMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_DocumentMonikerList")]
pub struct DocumentMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_SectionMonikerList")]
pub struct SectionMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_SlideBaseMonikerList")]
pub struct SlideBaseMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_SlideLayoutMonikerList")]
pub struct SlideLayoutMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_MainMasterMonikerList")]
pub struct MainMasterMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_SlideMonikerList")]
pub struct SlideMonikerList {
    #[ooxml(child = "pc:docMk", required)]
    pub doc_mk: Option<Box<DocumentMoniker>>,
    #[ooxml(child = "pc:sldMk", required)]
    pub sld_mk: Option<Box<SlideMoniker>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_DocumentMoniker")]
pub struct DocumentMoniker {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_SlideMoniker")]
pub struct SlideMoniker {
    #[ooxml(attr = "cId")]
    pub c_id: Option<i64>,
    #[ooxml(attr = "sldId", required)]
    pub sld_id: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_SlidePosMonikerList")]
pub struct SlidePosMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_NotesMonikerList")]
pub struct NotesMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_NotesTextMonikerList")]
pub struct NotesTextMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_NotesMasterMonikerList")]
pub struct NotesMasterMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_HandoutMonikerList")]
pub struct HandoutMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_AnimationEffectMonikerList")]
pub struct AnimationEffectMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_OsfTaskPaneAppMonikerList")]
pub struct OsfTaskPaneAppMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_SummaryZoomMonikerList")]
pub struct SummaryZoomMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_SectionLinkObjMonikerList")]
pub struct SectionLinkObjMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_DesignerTagMonikerList")]
pub struct DesignerTagMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc:CT_CustomXmlPartMonikerList")]
pub struct CustomXmlPartMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![
        CommentAuthorMonikerList::binding(),
        CommentMonikerList::binding(),
        StringTagMonikerList::binding(),
        CustomShowMonikerList::binding(),
        DocumentMonikerList::binding(),
        SectionMonikerList::binding(),
        SlideBaseMonikerList::binding(),
        SlideLayoutMonikerList::binding(),
        MainMasterMonikerList::binding(),
        SlideMonikerList::binding(),
        DocumentMoniker::binding(),
        SlideMoniker::binding(),
        SlidePosMonikerList::binding(),
        NotesMonikerList::binding(),
        NotesTextMonikerList::binding(),
        NotesMasterMonikerList::binding(),
        HandoutMonikerList::binding(),
        AnimationEffectMonikerList::binding(),
        OsfTaskPaneAppMonikerList::binding(),
        SummaryZoomMonikerList::binding(),
        SectionLinkObjMonikerList::binding(),
        DesignerTagMonikerList::binding(),
        CustomXmlPartMonikerList::binding(),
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
