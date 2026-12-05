//! Schema attributes the authoring surface types narrower than the schema.
//!
//! The model keeps the schema's type, so a deck read from a file holds any value of the
//! attribute. Only the declarations the authoring entry uses (`U` = `"authored"`) and the
//! catalog cards take the narrower type; the primitive and preserved entries (`U` = `"file"`)
//! hold what is read from a file and keep the schema's type.

use crate::transition;

/// An attribute whose authored type lists some of the values its schema type takes.
pub(super) struct Narrowed {
    /// The complex type that holds the attribute.
    pub ct: &'static str,
    /// The attribute's XML name.
    pub attribute: &'static str,
    /// The values the authoring surface takes, in the order its type lists them: the list the
    /// writer's refusal reads where one exists.
    pub values: &'static [&'static str],
}

impl Narrowed {
    /// The values as a union of string literals.
    pub(super) fn union(&self) -> String {
        self.values
            .iter()
            .map(|v| format!("{v:?}"))
            .collect::<Vec<_>>()
            .join(" | ")
    }

    /// `ty`, the schema's type of the attribute, for a declaration generic over the unit
    /// mode `U`: the schema's type in file units, the narrower type in authored units.
    pub(super) fn generic(&self, ty: &str) -> String {
        format!("U extends \"file\" ? {ty} : {}", self.union())
    }
}

/// The attributes the authoring surface narrows.
pub(super) const NARROWED: &[Narrowed] = &[Narrowed {
    ct: "p15:CT_PresetTransition",
    attribute: "prst",
    values: &transition::PRESETS,
}];

/// The narrowing of attribute `attribute` of the complex type `ct`, if it has one.
pub(super) fn find(ct: &str, attribute: &str) -> Option<&'static Narrowed> {
    NARROWED
        .iter()
        .find(|n| n.ct == ct && n.attribute == attribute)
}
