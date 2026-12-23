//! The plan file, `<deck>/.typeslides/plan.json`: the outline of the deck and of each
//! slide that the authoring skill settles before the deck is written
//! (`docs/design/agent-authoring.md`, plan file). Its JSON schema,
//! `catalog/plan.schema.json`, is generated from these types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The deck outline and the slide outlines, in planned order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanFile {
    /// Who the deck is for.
    pub audience: String,
    /// What the deck wants from its audience: a decision, a report, an explanation, a case.
    pub purpose: String,
    /// What the audience can do or decides after the deck.
    pub outcome: String,
    /// The deck's core message in one sentence.
    pub core_message: String,
    /// How the deck reaches its audience.
    pub delivery: Delivery,
    /// How much a slide holds, and how much goes to the speaker notes.
    pub reading_mode: ReadingMode,
    /// The slides, in planned order.
    #[serde(default)]
    pub slides: Vec<SlidePlan>,
}

/// How a deck reaches its audience.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Delivery {
    /// Presented by a speaker.
    Presented,
    /// Read without a speaker.
    Read,
    /// Recorded as a video.
    Video,
}

impl Delivery {
    /// Every way a deck is delivered: the closed list a screen that names them covers.
    pub const ALL: &'static [Delivery] = &[Delivery::Presented, Delivery::Read, Delivery::Video];

    /// The name a plan file writes.
    pub fn as_str(self) -> &'static str {
        match self {
            Delivery::Presented => "presented",
            Delivery::Read => "read",
            Delivery::Video => "video",
        }
    }
}

/// How much a slide holds against the speaker notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ReadingMode {
    Text,
    Balanced,
    Presentation,
}

impl ReadingMode {
    /// Every reading mode: the closed list a screen that names them covers.
    pub const ALL: &'static [ReadingMode] = &[
        ReadingMode::Text,
        ReadingMode::Balanced,
        ReadingMode::Presentation,
    ];

    /// The name a plan file writes.
    pub fn as_str(self) -> &'static str {
        match self {
            ReadingMode::Text => "text",
            ReadingMode::Balanced => "balanced",
            ReadingMode::Presentation => "presentation",
        }
    }
}

/// One planned slide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlidePlan {
    /// The slide's key.
    pub key: String,
    /// The planned title.
    pub title: String,
    /// The slide's claim in one sentence.
    pub core_message: String,
    /// Where the audience stands before and after the slide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience_move: Option<AudienceMove>,
    /// The content units and how they relate, named by relation and never by shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relationships: Option<Relationships>,
    /// The slide's place in the deck's rhythm.
    #[serde(default)]
    pub rhythm: Rhythm,
    /// The chosen pattern intent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<PatternIntent>,
    /// The chosen pattern's id, which the builder returns and does not check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
}

/// Where the audience stands before and after a slide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AudienceMove {
    pub before: String,
    pub after: String,
}

/// A slide's content relations: `"none"`, or the relations between its units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Relationships {
    None(NoRelationship),
    Some(Vec<Relationship>),
}

/// `"none"`: the slide's content holds no relation a shape should show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum NoRelationship {
    None,
}

/// One relation between content units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Relationship {
    pub relation: Relation,
    /// The content units the relation joins.
    #[schemars(length(min = 2))]
    pub units: Vec<String>,
}

/// How content units relate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Relation {
    Order,
    Link,
    Parent,
    Membership,
    Contrast,
    Overlap,
}

impl Relation {
    /// Every relation: the closed list a screen that names relations covers.
    pub const ALL: &'static [Relation] = &[
        Relation::Order,
        Relation::Link,
        Relation::Parent,
        Relation::Membership,
        Relation::Contrast,
        Relation::Overlap,
    ];

    /// The name a plan file writes.
    pub fn as_str(self) -> &'static str {
        match self {
            Relation::Order => "order",
            Relation::Link => "link",
            Relation::Parent => "parent",
            Relation::Membership => "membership",
            Relation::Contrast => "contrast",
            Relation::Overlap => "overlap",
        }
    }
}

/// A slide's place in the deck's rhythm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Rhythm {
    /// A cover, a section divider, a table of contents or a closing.
    Anchor,
    /// The default.
    #[default]
    Dense,
    /// A rest of lower density.
    Breathing,
}

impl Rhythm {
    /// Every place in the rhythm: the closed list a screen that names them covers.
    pub const ALL: &'static [Rhythm] = &[Rhythm::Anchor, Rhythm::Dense, Rhythm::Breathing];

    /// The name a plan file writes.
    pub fn as_str(self) -> &'static str {
        match self {
            Rhythm::Anchor => "anchor",
            Rhythm::Dense => "dense",
            Rhythm::Breathing => "breathing",
        }
    }
}

/// The relation between a slide's contents that a slide pattern shows
/// (`docs/design/agent-authoring.md`, slide patterns).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PatternIntent {
    /// One claim fills the slide.
    FocalClaim,
    /// Subjects of equal weight side by side.
    EqualComparison,
    /// One large piece of evidence and the summary drawn from it.
    DominantEvidence,
    /// Items of one form, one after another.
    ParallelSequence,
    /// One centre and the factors around it.
    HubSpoke,
    /// A wide picture or chart and its explanation.
    WideVisual,
    /// The whole slide one field, the content on it.
    PageField,
    /// A table whose rows each give one subject's attributes.
    TableRecord,
    /// A table whose rows or columns each give one metric's values.
    TableMetric,
    /// A table with subjects as columns and criteria as rows.
    TableComparison,
    /// A table of features marked supported or not.
    TableFeature,
    /// A table of ratings by criterion.
    TableRating,
    /// A table whose rows are indented by level.
    TableHierarchy,
}

impl PatternIntent {
    /// Every pattern intent, in the order of the design's table: the closed list a screen
    /// that names intents covers.
    pub const ALL: &'static [PatternIntent] = &[
        PatternIntent::FocalClaim,
        PatternIntent::EqualComparison,
        PatternIntent::DominantEvidence,
        PatternIntent::ParallelSequence,
        PatternIntent::HubSpoke,
        PatternIntent::WideVisual,
        PatternIntent::PageField,
        PatternIntent::TableRecord,
        PatternIntent::TableMetric,
        PatternIntent::TableComparison,
        PatternIntent::TableFeature,
        PatternIntent::TableRating,
        PatternIntent::TableHierarchy,
    ];

    /// The tag a plan file and a pattern record write.
    pub fn as_str(self) -> &'static str {
        match self {
            PatternIntent::FocalClaim => "focal-claim",
            PatternIntent::EqualComparison => "equal-comparison",
            PatternIntent::DominantEvidence => "dominant-evidence",
            PatternIntent::ParallelSequence => "parallel-sequence",
            PatternIntent::HubSpoke => "hub-spoke",
            PatternIntent::WideVisual => "wide-visual",
            PatternIntent::PageField => "page-field",
            PatternIntent::TableRecord => "table-record",
            PatternIntent::TableMetric => "table-metric",
            PatternIntent::TableComparison => "table-comparison",
            PatternIntent::TableFeature => "table-feature",
            PatternIntent::TableRating => "table-rating",
            PatternIntent::TableHierarchy => "table-hierarchy",
        }
    }
}

/// `catalog/plan.schema.json`.
pub fn plan_schema() -> String {
    let schema = schemars::schema_for!(PlanFile);
    format!("{:#}\n", schema.as_value())
}

#[cfg(test)]
mod tests {
    use super::*;
    use schemars::JsonSchema;
    use serde_json::Value;

    /// Every string the schema of an enum allows, from its `enum` lists and `const` values.
    fn schema_values<T: JsonSchema>() -> Vec<String> {
        fn walk(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Object(o) => {
                    for (k, v) in o {
                        match (k.as_str(), v) {
                            ("enum", Value::Array(a)) => {
                                out.extend(a.iter().filter_map(|x| x.as_str().map(String::from)))
                            }
                            ("const", Value::String(s)) => out.push(s.clone()),
                            _ => walk(v, out),
                        }
                    }
                }
                Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        walk(schemars::schema_for!(T).as_value(), &mut out);
        out.sort();
        out
    }

    fn sorted(names: impl Iterator<Item = &'static str>) -> Vec<String> {
        let mut names: Vec<String> = names.map(String::from).collect();
        names.sort();
        names
    }

    /// `all` is every value of `T` a plan file takes, each written as `name` says.
    fn holds_every_value<T: JsonSchema + Serialize + Copy>(all: &[T], name: fn(T) -> &'static str) {
        assert_eq!(sorted(all.iter().map(|v| name(*v))), schema_values::<T>());
        for value in all {
            assert_eq!(serde_json::to_value(value).unwrap(), name(*value));
        }
    }

    #[test]
    fn a_closed_list_is_every_value_a_plan_file_takes() {
        holds_every_value(Delivery::ALL, Delivery::as_str);
        holds_every_value(ReadingMode::ALL, ReadingMode::as_str);
        holds_every_value(Relation::ALL, Relation::as_str);
        holds_every_value(Rhythm::ALL, Rhythm::as_str);
        holds_every_value(PatternIntent::ALL, PatternIntent::as_str);
    }

    #[test]
    fn a_plan_reads_back_and_a_wrong_value_is_refused() {
        let text = r#"{
            "audience": "board",
            "purpose": "decision",
            "outcome": "approve the budget",
            "coreMessage": "the budget pays back in a year",
            "delivery": "presented",
            "readingMode": "balanced",
            "slides": [
                { "key": "cover", "title": "Budget", "coreMessage": "a year", "rhythm": "anchor" },
                { "key": "cost", "title": "Cost", "coreMessage": "cost falls",
                  "relationships": [{ "relation": "contrast", "units": ["now", "then"] }],
                  "intent": "equal-comparison" },
                { "key": "end", "title": "Ask", "coreMessage": "approve", "relationships": "none" }
            ]
        }"#;
        let plan: PlanFile = serde_json::from_str(text).expect("plan");
        assert_eq!(plan.slides[1].intent, Some(PatternIntent::EqualComparison));
        assert_eq!(plan.slides[1].rhythm, Rhythm::Dense);
        assert_eq!(
            plan.slides[2].relationships,
            Some(Relationships::None(NoRelationship::None))
        );
        let wrong = text.replace("\"balanced\"", "\"dense\"");
        assert!(serde_json::from_str::<PlanFile>(&wrong).is_err());
        let unknown = text.replace("\"delivery\"", "\"style\": 1, \"delivery\"");
        assert!(serde_json::from_str::<PlanFile>(&unknown).is_err());
    }

    #[test]
    fn the_schema_names_every_pattern_intent() {
        let schema = plan_schema();
        for intent in ["focal-claim", "table-hierarchy", "hub-spoke"] {
            assert!(schema.contains(&format!("\"{intent}\"")), "{intent}");
        }
        assert!(schema.contains("\"readingMode\""));
        assert!(schema.contains("\"additionalProperties\": false"));
    }
}
