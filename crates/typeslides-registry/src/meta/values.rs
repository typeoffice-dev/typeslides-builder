//! The strings a prop's type takes, for a screen that offers or names them.

use super::TsType;
use crate::emit::declared_values;

impl TsType {
    /// The strings of the closed list this type is: a union of literals, one the declarations
    /// name, or the lists among the members of a union. Empty where the type takes no such list.
    #[must_use]
    pub fn values(&self) -> Vec<&'static str> {
        match self {
            TsType::Literals(values) => values.to_vec(),
            TsType::Name(name) => declared_values(name),
            TsType::Union(members) => members.iter().flat_map(TsType::values).collect(),
            _ => Vec::new(),
        }
    }
}
