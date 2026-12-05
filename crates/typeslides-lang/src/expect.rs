//! What an edit must leave as it was (`docs/design/agent-authoring.md`, 「편집 검사」): the
//! model paths it may change, and the content of the original PPTX a restyling keeps.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use typecore_doc::Built;
use typecore_doc::DocError;
use typecore_doc::{Difference, FieldPath, Tier};
use typeslides_doc::{ContentSummary, DeckModel, ENTRY, build, import_pptx, same_deck};

use typecore_lang::QueryError;
use typecore_lang::Run;

/// What an edit must leave as it was. `slide` and `keys` bound the model paths the edit may
/// change: under the slide, under the shapes of those keys (on that slide where `slide`
/// is given). `content` is the original PPTX (a path the caller reads) whose content the
/// edited deck must keep (`same_deck` at `Tier::Content`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Expect {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slide: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

impl Expect {
    /// The model paths the edit may change, where the request bounds them.
    fn paths(&self) -> Option<Vec<FieldPath>> {
        match (&self.slide, self.keys.as_slice()) {
            (None, []) => None,
            (Some(slide), []) => Some(vec![FieldPath::new(format!("slide:{slide}"))]),
            (slide, keys) => Some(
                keys.iter()
                    .map(|k| match slide {
                        Some(s) => FieldPath::new(format!("slide:{s}/**/shape:{k}")),
                        None => FieldPath::new(format!("**/shape:{k}")),
                    })
                    .collect(),
            ),
        }
    }
}

/// The content summaries of original decks by the SHA-256 of their PPTX, so a deck pinned
/// by `expect.content` is imported once however many edits name it.
#[derive(Debug, Default)]
pub struct ContentCache {
    summaries: BTreeMap<[u8; 32], ContentSummary>,
}

impl ContentCache {
    /// The content of the PPTX `bytes` as `typeslides import` reads it: imported, built and
    /// summarised the first time, from the cache after.
    pub fn summary(&mut self, bytes: &[u8]) -> Result<&ContentSummary, QueryError> {
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        match self.summaries.entry(digest) {
            Entry::Occupied(e) => Ok(e.into_mut()),
            Entry::Vacant(v) => {
                let fail = |e: DocError| QueryError::edit(format!("expect.content: {e}"));
                let imported = import_pptx(bytes).map_err(fail)?;
                let built = build(&imported.files, ENTRY, None).map_err(fail)?;
                let deck_model = DeckModel::of(&built);
                Ok(v.insert(ContentSummary::of(&deck_model.deck).map_err(fail)?))
            }
        }
    }
}

/// Where the deck of `after` differs from what `expect` keeps of the deck of `before`.
/// `content` is the summary of the PPTX `expect.content` names.
pub(crate) fn unexpected(
    expect: &Expect,
    content: Option<&ContentSummary>,
    before: &Run,
    after: &Run,
) -> Result<Vec<Difference>, QueryError> {
    unexpected_between(expect, content, before.built.as_ref(), after.built.as_ref())
}

/// Where the deck built after an edit (`after`, none when it does not build) differs from what
/// `expect` keeps of the deck built before it (`before`) and of the PPTX whose `content` the
/// request names: what refuses the edit. An owner that builds the deck itself asks this of
/// its two builds.
pub fn unexpected_between(
    expect: &Expect,
    content: Option<&ContentSummary>,
    before: Option<&Built>,
    after: Option<&Built>,
) -> Result<Vec<Difference>, QueryError> {
    let mut out = Vec::new();
    // An edited deck that does not build is refused by what stops it.
    let Some(after) = after else {
        return Ok(out);
    };
    if let Some(paths) = expect.paths() {
        let Some(b) = before else {
            return Err(QueryError::edit(
                "expect.slide and expect.keys compare built decks, and the deck before the edit \
                 does not build"
                    .into(),
            ));
        };
        if let Err(ds) = same_deck(b, after, &Tier::Field(paths)) {
            out.extend(ds);
        }
    }
    let after_model = DeckModel::of(after);
    if expect.content.is_some() {
        let original = content.ok_or_else(|| {
            QueryError::edit("expect.content names a PPTX whose content was not given".into())
        })?;
        let edited = ContentSummary::of(&after_model.deck)
            .map_err(|e| QueryError::edit(format!("expect.content: {e}")))?;
        out.extend(original.differences(&edited));
    }
    Ok(out)
}
