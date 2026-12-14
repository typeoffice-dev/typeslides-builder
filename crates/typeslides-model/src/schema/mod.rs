//! Schema-bound types of the PresentationML family, one module per namespace prefix, and the
//! tables of every namespace a presentation models: the DrawingML family's
//! (`typecore_model::schema`), then its own.
//!
//! TypeCORE's `tools/model-gen` wrote the first version of these files from the Open XML SDK
//! schema descriptions and the ECMA-376 schemas. They are maintained by hand from
//! then on; a change goes into the type it concerns, and the coverage join in
//! `testing/coverage` checks that every schema row stays bound.

use typecore_model::schema::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611,
    drawing, dsp, m, oac, pic, sle, thm15, tsle,
};
use typecore_ooxml::{PartReader, TokenBinding, TypeBinding, UnionBinding};

pub mod p;
pub mod p14;
pub mod p15;
pub mod p159;
pub mod p16;
pub mod p1710;
pub mod p173;
pub mod p184;
pub mod p188;
pub mod p1912;
pub mod p202;
pub mod p216;
pub mod p223;
pub mod p228;
pub mod p232;
pub mod p_roam;
pub mod pc;
pub mod pc2;
pub mod presentation;
pub mod presentation_extensions;

pub use presentation_extensions::PRESENTATION_EXTENSIONS;

/// The namespace prefixes these modules model: the shared family's, then the presentation's.
pub const MODELLED_PREFIXES: &[&str] = &concat::<
    { drawing::PREFIXES.len() + presentation::PREFIXES.len() },
>(drawing::PREFIXES, presentation::PREFIXES);

/// `first` followed by `second`, as an array of their summed length.
const fn concat<const N: usize>(
    first: &[&'static str],
    second: &[&'static str],
) -> [&'static str; N] {
    let mut out = [""; N];
    let mut i = 0;
    while i < first.len() {
        out[i] = first[i];
        i += 1;
    }
    let mut j = 0;
    while j < second.len() {
        out[i + j] = second[j];
        j += 1;
    }
    out
}

/// Namespaces an `mc:Choice` requires that exist only to be required, with the prefix
/// PowerPoint declares each under. PowerPoint writes an extended chart's frame in a branch
/// requiring a version of the extended chart namespace: `cx1` around a waterfall, treemap,
/// sunburst, histogram, Pareto or box and whisker chart, `cx2` around a funnel
/// (`testing/corpus/decks/first-product/chartex-*` and SlideGlance 1's
/// `usecases/sales-dashboard.pptx`, saved by PowerPoint 16). The branch holds a
/// `p:graphicFrame` showing a `cx` chart part, which the model reads, so the model takes
/// the branch. A version not listed (a region map's) keeps its `mc:Fallback`.
pub const REQUIRED_ONLY_NAMESPACES: &[(&str, &str)] = &[
    (
        "cx1",
        "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex",
    ),
    (
        "cx2",
        "http://schemas.microsoft.com/office/drawing/2015/10/21/chartex",
    ),
    // A recording's ink content part (`p:contentPart` related to an ink action file,
    // playback.md 「녹음한 잉크」).
    (
        "iact",
        "http://schemas.microsoft.com/office/powerpoint/2014/inkAction",
    ),
];

/// The URIs of [`REQUIRED_ONLY_NAMESPACES`].
const REQUIRED_ONLY_URIS: [&str; REQUIRED_ONLY_NAMESPACES.len()] = {
    let mut out = [""; REQUIRED_ONLY_NAMESPACES.len()];
    let mut i = 0;
    while i < out.len() {
        out[i] = REQUIRED_ONLY_NAMESPACES[i].1;
        i += 1;
    }
    out
};

/// What a presentation's parts are read with: every modelled prefix, the namespaces only
/// required ([`REQUIRED_ONLY_NAMESPACES`]), and the PresentationML elements at DrawingML's
/// shared positions ([`PRESENTATION_EXTENSIONS`]).
pub static PRESENTATION_READER: PartReader = PartReader {
    prefixes: MODELLED_PREFIXES,
    uris: &REQUIRED_ONLY_URIS,
    extensions: &PRESENTATION_EXTENSIONS,
};

/// The namespace URI the model understands a required `prefix` as: the table's, else
/// the one [`REQUIRED_ONLY_NAMESPACES`] names; `None` for a prefix it does not take.
pub fn understood_uri(prefix: &str) -> Option<&'static str> {
    MODELLED_PREFIXES
        .contains(&prefix)
        .then(|| typecore_ooxml::uri_of(prefix))
        .flatten()
        .or_else(|| {
            REQUIRED_ONLY_NAMESPACES
                .iter()
                .find(|(p, _)| *p == prefix)
                .map(|(_, uri)| *uri)
        })
}

/// Every struct's binding table: the shared family's rows, then the presentation's.
pub fn bindings() -> Vec<TypeBinding> {
    let mut out = drawing::bindings();
    out.extend(presentation::bindings());
    out
}

/// Every token enum's binding table: the shared family's rows, then the presentation's.
pub fn token_bindings() -> Vec<TokenBinding> {
    let mut out = drawing::token_bindings();
    out.extend(presentation::token_bindings());
    out
}

/// Every union's binding table: the shared family's rows, then the presentation's.
pub fn union_bindings() -> Vec<UnionBinding> {
    let mut out = drawing::union_bindings();
    out.extend(presentation::union_bindings());
    out
}
