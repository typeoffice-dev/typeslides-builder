//! A presentation's answers to its text bodies: the relationships of the part each stage was
//! stated in, the deck's files, and its links read as PowerPoint reads them.

use std::sync::Arc;

use typecore_font::text_model::{Hyperlink, HyperlinkAction};
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_model::resolve::Source;
use typecore_model::schema::a;
use typecore_text::applied::{TextError, TextSources};
use typeslides_model::resolve::Scope;

/// The text sources of a slide, layout or master scope.
pub(super) struct DeckText<'s, 'a>(pub &'s Scope<'a>);

impl<'a> TextSources<'a> for DeckText<'_, 'a> {
    fn rels(&self, source: Source<'a>) -> &'a [Relationship] {
        self.0.rels(source)
    }

    fn file(&self, path: &str) -> Option<Arc<[u8]>> {
        self.0.deck().assets.load(path).ok()
    }

    fn hyperlink(
        &self,
        rels: &'a [Relationship],
        link: &a::Hyperlink,
    ) -> Result<Option<Hyperlink>, TextError> {
        hyperlink(self.0, rels, link)
    }
}

/// A link: its relationship's target and its `ppaction://` action. A link naming
/// neither goes nowhere.
fn hyperlink(
    scope: &Scope<'_>,
    rels: &[Relationship],
    h: &a::Hyperlink,
) -> Result<Option<Hyperlink>, TextError> {
    let target = match h.r_id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => Some(
            rels.iter()
                .find(|r| r.id == id)
                .map(|r| &r.target)
                .ok_or_else(|| TextError::MissingRelationship { id: id.to_owned() })?,
        ),
        None => None,
    };
    let action = h.action.as_deref().filter(|a| !a.is_empty());
    if target.is_none() && action.is_none() {
        return Ok(None);
    }
    let slide_number = |key: &str| {
        scope
            .deck()
            .slides
            .iter()
            .position(|s| s.key == key)
            .and_then(|i| u32::try_from(i + 1).ok())
            .unwrap_or(0)
    };
    let url = match target {
        Some(RelTarget::External(u) | RelTarget::Asset(u) | RelTarget::Internal(u)) => u.clone(),
        Some(RelTarget::Product(ProductTarget::Unit(key))) => key.clone(),
        Some(_) | None => String::new(),
    };
    let action = action.map(|a| link_action(a, target, slide_number));
    Ok(Some(Hyperlink {
        url,
        tooltip: h.tooltip.clone().filter(|t| !t.is_empty()),
        action,
    }))
}

/// `@action`: the `ppaction://` scheme, its path and its `jump=` query. A slide jump
/// takes the target slide's place in the deck, from 1.
fn link_action(
    action: &str,
    target: Option<&RelTarget>,
    slide_number: impl Fn(&str) -> u32,
) -> HyperlinkAction {
    let Some(rest) = action.strip_prefix("ppaction://") else {
        return HyperlinkAction::Custom(action.to_owned());
    };
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let jump = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("jump="))
        .unwrap_or_default();
    match (path, jump) {
        // A copied slide jump names its slide by number (`?num=`) with no relationship.
        ("hlinksldjump", _) => HyperlinkAction::Slide(match target {
            Some(RelTarget::Product(ProductTarget::Unit(key))) => slide_number(key),
            _ => query
                .split('&')
                .find_map(|pair| pair.strip_prefix("num="))
                .and_then(|n| n.trim().parse().ok())
                .unwrap_or(0),
        }),
        ("hlinkshowjump", "nextslide") => HyperlinkAction::NextSlide,
        ("hlinkshowjump", "previousslide") => HyperlinkAction::PreviousSlide,
        ("hlinkshowjump", "firstslide") => HyperlinkAction::FirstSlide,
        ("hlinkshowjump", "lastslide") => HyperlinkAction::LastSlide,
        ("hlinkshowjump", "endshow") => HyperlinkAction::EndShow,
        ("hlinkshowjump", "lastslideviewed") => HyperlinkAction::LastSlideViewed,
        ("customshow", _) => {
            let value = |key: &str| {
                query
                    .split('&')
                    .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
            };
            match value("id").and_then(|id| id.trim().parse::<u32>().ok()) {
                Some(id) => HyperlinkAction::CustomShow {
                    id,
                    back: matches!(value("return"), Some("true" | "1")),
                },
                None => HyperlinkAction::Custom(action.to_owned()),
            }
        }
        ("hlinkfile", _) => HyperlinkAction::File,
        ("hlinkpres", _) => HyperlinkAction::Presentation,
        ("program", _) => HyperlinkAction::Program,
        ("ole", _) => HyperlinkAction::Ole,
        ("macro", _) => HyperlinkAction::Macro,
        _ => HyperlinkAction::Custom(action.to_owned()),
    }
}
