//! Schema-bound types of the `pc2` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p14, p15, p16, p173, p184, p188, p202, p216, p223, p228, p232, p1710, p1912,
    pc, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc2:CT_CommentReplyV2Moniker")]
pub struct CommentReplyV2Moniker {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc2:CT_CommentReplyV2MonikerList")]
pub struct CommentReplyV2MonikerList {
    #[ooxml(child = "pc2:cmMkLst", required)]
    pub cm_mk_lst: Option<Box<CommentV2MonikerList>>,
    #[ooxml(child = "pc2:cmRplyMk", required)]
    pub cm_rply_mk: Option<Box<CommentReplyV2Moniker>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc2:CT_CommentV2MonikerList")]
pub struct CommentV2MonikerList {
    #[ooxml(child = "pc:sldMkLst", required)]
    pub sld_mk_lst: Option<Box<pc::SlideMonikerList>>,
    #[ooxml(child = "pc2:cmMK", required)]
    pub cm_mk: Option<Box<CommentV2Moniker>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pc2:CT_CommentV2Moniker")]
pub struct CommentV2Moniker {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![
        CommentReplyV2Moniker::binding(),
        CommentReplyV2MonikerList::binding(),
        CommentV2MonikerList::binding(),
        CommentV2Moniker::binding(),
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
