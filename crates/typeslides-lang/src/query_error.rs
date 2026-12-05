//! The presentation's reasons a query has no answer, written as a [`QueryError::Product`].

use std::any::Any;
use std::fmt;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_lang::{ProductQueryError, QueryError};

/// Why a query of the presentation has no answer.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SlidesQueryError {
    /// No slide of the built deck has the key; `slides` are its slides' keys, in deck order.
    UnknownSlide { key: String, slides: Vec<String> },
    /// No slide layout of the deck holds every placeholder a slide pattern's design fills
    /// (`needs`, by type); `nearest` holds the most of them.
    PatternLayoutMissing {
        pattern: String,
        design: String,
        needs: Vec<String>,
        nearest: Option<String>,
    },
    /// The pagination settings name a file, slide or element the deck does not have.
    Paginate { message: String },
    /// A locator (`--at`) is not one, or names no slide or element of the deck.
    Locator { message: String },
}

impl SlidesQueryError {
    /// The error that carries this reason.
    pub fn error(self) -> QueryError {
        QueryError::product(self)
    }
}

impl ProductQueryError for SlidesQueryError {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn clone_box(&self) -> Box<dyn ProductQueryError> {
        Box::new(self.clone())
    }

    fn same(&self, other: &dyn ProductQueryError) -> bool {
        other.as_any().downcast_ref::<SlidesQueryError>() == Some(self)
    }
}

impl fmt::Display for SlidesQueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlidesQueryError::UnknownSlide { key, slides } => write!(
                f,
                "the deck has no slide {key}; its slides are {}",
                slides.join(", ")
            ),
            SlidesQueryError::Paginate { message } | SlidesQueryError::Locator { message } => {
                write!(f, "{message}")
            }
            SlidesQueryError::PatternLayoutMissing {
                pattern,
                design,
                needs,
                nearest,
            } => {
                write!(
                    f,
                    "no slide layout of the deck holds the placeholders {} that {pattern} drawn as {design} fills",
                    needs.join(", ")
                )?;
                match nearest {
                    Some(n) => write!(f, "; {n} holds the most of them"),
                    None => Ok(()),
                }
            }
        }
    }
}
