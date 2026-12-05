//! The identifiers a slide is written with.

use typecore_model::ids::id32;

/// The extension URI of a slide's `p14:creationId`.
pub const CREATION_ID_URI: &str = "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}";

/// The `p14:creationId` a slide keyed `key` is written with when it states none.
pub fn slide_creation_id(key: &str) -> i64 {
    i64::from(id32(&format!("slide:{key}")))
}
