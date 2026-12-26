//! A shape's text body properties (`a:bodyPr`): the shape's, then the paired layout
//! placeholder's, then the paired master placeholder's, then the schema's default.

use typecore_model::resolve::{AppliedBody, Source};
use typecore_model::schema::a;

use super::{Placed, Scope, stage};
use crate::schema::p;

impl<'a> Scope<'a> {
    /// A shape's text body properties.
    pub fn body_properties(&self, shape: &'a p::Shape) -> AppliedBody<'a> {
        AppliedBody::of(&self.body_stages(shape))
    }

    /// The body properties `shape` takes, its own first, then its paired placeholders'.
    pub(super) fn body_stages(
        &self,
        shape: &'a p::Shape,
    ) -> Vec<(Source<'a>, &'a a::TextBodyProperties)> {
        let body_pr = |s: Placed<'a>| s.text_body().and_then(|b| b.body_pr.as_deref());
        let node = Placed::Shape(shape);
        let pairs = node
            .placeholder()
            .map(|ph| self.pairs(ph))
            .unwrap_or_default();
        let mut stages: Vec<(Source<'a>, &'a a::TextBodyProperties)> = Vec::with_capacity(3);
        if let Some(own) = body_pr(node) {
            stages.push((Source::Own, own));
        }
        if let Some((key, site)) = pairs.layout
            && let Some(b) = body_pr(site.node)
        {
            stages.push((stage::layout(key), b));
        }
        if let Some((key, site)) = pairs.master
            && let Some(b) = body_pr(site.node)
        {
            stages.push((stage::master(key), b));
        }
        stages
    }
}
