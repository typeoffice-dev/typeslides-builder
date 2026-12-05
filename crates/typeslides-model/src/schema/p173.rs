//! Schema-bound types of the `p173` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, p, p_roam, p14, p15, p16, p184, p188, p202, p216, p223, p228, p232, p1710, p1912, pc,
    pc2, pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p173:CT_Track")]
pub struct Track {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(attr = "label", required)]
    pub label: Option<String>,
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "r:embed")]
    pub r_embed: Option<String>,
    #[ooxml(attr = "r:link")]
    pub r_link: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p173:CT_TrackList")]
pub struct TrackList {
    #[ooxml(child = "p173:track")]
    pub track: Vec<Track>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p173:CT_TracksInfo")]
pub struct TracksInfo {
    #[ooxml(attr = "displayLoc", required)]
    pub display_loc: Option<DisplayLocation>,
    #[ooxml(child = "p173:trackLst")]
    pub track_lst: Option<Box<TrackList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(DisplayLocation, "p173:ST_DisplayLocation", { Media => "media", Slide => "slide" });

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![
        Track::binding(),
        TrackList::binding(),
        TracksInfo::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![DisplayLocation::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![]
}
