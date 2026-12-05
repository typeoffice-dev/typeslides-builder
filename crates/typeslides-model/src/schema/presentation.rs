//! The PresentationML family: the namespaces only a presentation holds. Its tables follow
//! the shared family's ([`super::bindings`]).

use typecore_ooxml::{TokenBinding, TypeBinding, UnionBinding};

use super::{
    p, p_roam, p14, p15, p16, p159, p173, p184, p188, p202, p216, p223, p228, p232, p1710, p1912,
    pc, pc2,
};

/// The namespace prefixes the family models.
pub const PREFIXES: &[&str] = &[
    "p", "p14", "p15", "p159", "p16", "p1710", "p173", "p184", "p188", "p1912", "p202", "p216",
    "p223", "p228", "p232", "pRoam", "pc", "pc2",
];

/// Every struct's binding table of the family's namespaces.
pub fn bindings() -> Vec<TypeBinding> {
    let mut out = Vec::new();
    out.extend(p::bindings());
    out.extend(p14::bindings());
    out.extend(p15::bindings());
    out.extend(p159::bindings());
    out.extend(p16::bindings());
    out.extend(p1710::bindings());
    out.extend(p173::bindings());
    out.extend(p184::bindings());
    out.extend(p188::bindings());
    out.extend(p1912::bindings());
    out.extend(p202::bindings());
    out.extend(p216::bindings());
    out.extend(p223::bindings());
    out.extend(p228::bindings());
    out.extend(p232::bindings());
    out.extend(p_roam::bindings());
    out.extend(pc::bindings());
    out.extend(pc2::bindings());
    out
}

/// Every token enum's binding table of the family's namespaces.
pub fn token_bindings() -> Vec<TokenBinding> {
    let mut out = Vec::new();
    out.extend(p::token_bindings());
    out.extend(p14::token_bindings());
    out.extend(p15::token_bindings());
    out.extend(p159::token_bindings());
    out.extend(p16::token_bindings());
    out.extend(p1710::token_bindings());
    out.extend(p173::token_bindings());
    out.extend(p184::token_bindings());
    out.extend(p188::token_bindings());
    out.extend(p1912::token_bindings());
    out.extend(p202::token_bindings());
    out.extend(p216::token_bindings());
    out.extend(p223::token_bindings());
    out.extend(p228::token_bindings());
    out.extend(p232::token_bindings());
    out.extend(p_roam::token_bindings());
    out.extend(pc::token_bindings());
    out.extend(pc2::token_bindings());
    out
}

/// Every union's binding table of the family's namespaces.
pub fn union_bindings() -> Vec<UnionBinding> {
    let mut out = Vec::new();
    out.extend(p::union_bindings());
    out.extend(p14::union_bindings());
    out.extend(p15::union_bindings());
    out.extend(p159::union_bindings());
    out.extend(p16::union_bindings());
    out.extend(p1710::union_bindings());
    out.extend(p173::union_bindings());
    out.extend(p184::union_bindings());
    out.extend(p188::union_bindings());
    out.extend(p1912::union_bindings());
    out.extend(p202::union_bindings());
    out.extend(p216::union_bindings());
    out.extend(p223::union_bindings());
    out.extend(p228::union_bindings());
    out.extend(p232::union_bindings());
    out.extend(p_roam::union_bindings());
    out.extend(pc::union_bindings());
    out.extend(pc2::union_bindings());
    out
}
