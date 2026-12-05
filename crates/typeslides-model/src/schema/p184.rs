//! Schema-bound types of the `p184` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p14, p15, p16, p173, p188, p202, p216, p223, p228, p232, p1710, p1912, pc,
    pc2, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p184:CT_ClassificationOutcome")]
pub struct ClassificationOutcome {
    #[ooxml(attr = "val")]
    pub val: Option<ClassificationOutcomeType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(ClassificationOutcomeType, "p184:ST_ClassificationOutcomeType", { None => "none", Hdr => "hdr", Ftr => "ftr", Watermark => "watermark" });

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![ClassificationOutcome::binding()]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![ClassificationOutcomeType::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![]
}
