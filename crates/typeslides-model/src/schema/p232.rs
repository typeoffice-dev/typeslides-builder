//! Schema-bound types of the `p232` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p14, p15, p16, p173, p184, p188, p202, p216, p223, p228, p1710, p1912, pc,
    pc2, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p232:CT_PlaceholderTypeExtension")]
pub struct PlaceholderTypeExtension {
    #[ooxml(child = "p232:type", required)]
    pub type_: Option<Box<PlaceholderTypeACB>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p232:CT_PlaceholderTypeACB")]
pub struct PlaceholderTypeACB {
    #[ooxml(choice, required)]
    pub choice: Option<PlaceholderTypeACBChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum PlaceholderTypeACBChoiceChoice {
    #[ooxml(child = "p232:cameo")]
    Cameo(Box<p::Empty>),
    #[ooxml(child = "p232:unknown")]
    Unknown(Box<p::Empty>),
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![
        PlaceholderTypeExtension::binding(),
        PlaceholderTypeACB::binding(),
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
