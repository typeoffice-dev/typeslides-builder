//! Morph pairs: shapes named `!!` and a value, which PowerPoint's morph transition pairs
//! with the shape of the same name on the slide before.
//!
//! A slide whose transition is a morph (`p159:morph`, typed as the transition's choice whether
//! it stands in an `mc:Choice` requiring `p159`, as PowerPoint saves it and TypeSlides writes
//! it, or bare in `p:transition`) pairs each of its morph names with the same name on the
//! slide before. A morph name is unpaired when its slide has a morph transition and the
//! slide before does not have the name, or when neither its slide nor the next one has a
//! morph transition, so that it takes part in none.

use std::fmt;

use typeslides_model::deck::Deck;
use typeslides_model::schema::p;

use crate::convenience::MORPH_PREFIX;

/// Why a morph name is unpaired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unpaired {
    /// Its slide has a morph transition and the slide before has no shape of the name.
    NotOnPreviousSlide,
    /// Neither its slide nor the next one has a morph transition.
    NoMorphTransition,
}

/// A morph name that pairs with nothing: `morph-unpaired`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MorphUnpaired {
    /// The key of the slide the shape is on.
    pub slide: String,
    /// The morph value, without `!!`.
    pub morph: String,
    pub reason: Unpaired,
    /// The morph values of the slide before, which the shape could pair with.
    pub previous: Vec<String>,
}

impl fmt::Display for MorphUnpaired {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.reason {
            Unpaired::NotOnPreviousSlide => write!(
                f,
                "slide {}: morph {:?} is on no shape of the slide before",
                self.slide, self.morph
            )?,
            Unpaired::NoMorphTransition => write!(
                f,
                "slide {}: morph {:?} takes part in no morph transition: neither its slide nor the next one has one",
                self.slide, self.morph
            )?,
        }
        if !self.previous.is_empty() {
            write!(f, "; the slide before has {}", self.previous.join(", "))?;
        }
        Ok(())
    }
}

/// Every unpaired morph name of `deck`, slide by slide in shape tree order.
pub fn morph_unpaired(deck: &Deck) -> Vec<MorphUnpaired> {
    let slides: Vec<(Vec<String>, bool)> = deck
        .slides
        .iter()
        .map(|s| (morph_names(&s.slide), has_morph_transition(&s.slide)))
        .collect();
    let mut out = Vec::new();
    for (i, (names, morph)) in slides.iter().enumerate() {
        let previous: &[String] = match i.checked_sub(1) {
            Some(p) => &slides[p].0,
            None => &[],
        };
        let next_morphs = slides.get(i + 1).is_some_and(|(_, m)| *m);
        let key = &deck.slides[i].key;
        out.extend(unpaired_names(key, names, *morph, previous, next_morphs));
    }
    out
}

/// The unpaired ones of `names`, the morph names of the slide keyed `key` in shape tree order,
/// whose transition is a morph where `morph` says so: `previous` are the morph names of the
/// slide before it, and `next_morphs` tells whether the transition of the slide after it is a
/// morph.
pub(crate) fn unpaired_names(
    key: &str,
    names: &[String],
    morph: bool,
    previous: &[String],
    next_morphs: bool,
) -> Vec<MorphUnpaired> {
    names
        .iter()
        .filter_map(|name| {
            let reason = if morph && !previous.contains(name) {
                Unpaired::NotOnPreviousSlide
            } else if !morph && !next_morphs {
                Unpaired::NoMorphTransition
            } else {
                return None;
            };
            Some(MorphUnpaired {
                slide: key.to_string(),
                morph: name.clone(),
                reason,
                previous: previous.to_vec(),
            })
        })
        .collect()
}

/// The morph values of a slide's shapes, in shape tree order.
pub(crate) fn morph_names(slide: &p::Slide) -> Vec<String> {
    names_in(&typecore_ooxml::write_fragment(slide, "p:sld"))
}

/// The morph values of the shapes of a slide written as `xml`, in shape tree order.
pub(crate) fn names_in(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in xml.split("<p:cNvPr ").skip(1) {
        let tag = part.split('>').next().unwrap_or_default();
        let Some(name) = tag
            .split(" name=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
        else {
            continue;
        };
        if let Some(value) = name.strip_prefix(MORPH_PREFIX) {
            let value = unescape(value);
            if !out.contains(&value) {
                out.push(value);
            }
        }
    }
    out
}

/// Whether a slide's transition is a morph.
pub(crate) fn has_morph_transition(slide: &p::Slide) -> bool {
    matches!(
        slide.transition.as_deref().and_then(|t| t.choice.as_ref()),
        Some(p::SlideTransitionChoiceChoice::Morph(_))
    )
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use typeslides_model::deck::Slide;

    /// A morph transition as PowerPoint for macOS saves it and TypeSlides writes it
    /// (testing/powerpoint-probes/transitions).
    const MORPH: &str = r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" Requires="p159"><p:transition spd="slow"><p159:morph option="byObject"/></p:transition></mc:Choice><mc:Fallback><p:transition spd="slow"><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>"#;

    /// A morph transition bare in `p:transition`.
    const BARE: &str = r#"<p:transition xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" spd="slow"><p159:morph option="byObject"/></p:transition>"#;

    const FADE: &str = r#"<p:transition spd="slow"><p:fade/></p:transition>"#;

    /// A slide with a shape of each name, and `transition` after its shape tree.
    fn slide(key: &str, names: &[&str], transition: &str) -> Slide {
        let shapes: String = names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                format!(
                    r#"<p:sp><p:nvSpPr><p:cNvPr id="{}" name="{n}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#,
                    i + 2
                )
            })
            .collect();
        let xml = format!(
            r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>{transition}</p:sld>"#
        );
        let slide: p::Slide =
            typeslides_model::read_part(xml.as_bytes()).unwrap_or_else(|e| panic!("{}", e.message));
        Slide {
            key: key.into(),
            layout: "l".into(),
            slide,
            rels: Vec::new(),
            theme_override: None,
            notes: None,
            comments: Vec::new(),
            comment_rels: Vec::new(),
            legacy_comments: Vec::new(),
        }
    }

    fn deck(slides: Vec<Slide>) -> Deck {
        Deck {
            slides: slides.into_iter().map(Slide::shared).collect(),
            ..Deck::default()
        }
    }

    #[test]
    fn a_morph_name_on_both_sides_of_a_morph_transition_is_paired() {
        let found = morph_unpaired(&deck(vec![
            slide("a", &["!!chart", "Title"], ""),
            slide("b", &["!!chart"], MORPH),
        ]));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_morph_name_the_slide_before_lacks_is_unpaired() {
        let found = morph_unpaired(&deck(vec![
            slide("a", &["!!chart"], ""),
            slide("b", &["!!chart", "!!total"], MORPH),
        ]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            (
                found[0].slide.as_str(),
                found[0].morph.as_str(),
                found[0].reason
            ),
            ("b", "total", Unpaired::NotOnPreviousSlide)
        );
        assert_eq!(found[0].previous, ["chart"]);
    }

    #[test]
    fn a_morph_name_with_no_morph_transition_on_its_slide_or_the_next_is_unpaired() {
        let found = morph_unpaired(&deck(vec![
            slide("a", &["!!chart"], ""),
            slide("b", &["Title"], FADE),
        ]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].reason, Unpaired::NoMorphTransition);
        assert!(
            found[0]
                .to_string()
                .contains("takes part in no morph transition")
        );
    }

    #[test]
    fn a_morph_transition_saved_bare_pairs_as_one_in_alternate_content_does() {
        let found = morph_unpaired(&deck(vec![
            slide("a", &["!!chart"], ""),
            slide("b", &["!!chart", "!!total"], BARE),
        ]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].reason, Unpaired::NotOnPreviousSlide);
    }

    #[test]
    fn the_transition_is_read_from_the_typed_choice() {
        assert!(has_morph_transition(&slide("a", &[], MORPH).slide));
        assert!(has_morph_transition(&slide("a", &[], BARE).slide));
        assert!(!has_morph_transition(&slide("a", &[], FADE).slide));
        assert!(!has_morph_transition(&slide("a", &[], "").slide));
    }

    #[test]
    fn names_are_read_from_a_slides_xml() {
        let xml = r#"<p:sld><p:cSld><p:spTree><p:sp><p:nvSpPr><p:cNvPr id="2" name="!!revenue &amp; cost"/></p:nvSpPr></p:sp><p:sp><p:nvSpPr><p:cNvPr id="3" name="Title"/></p:nvSpPr></p:sp></p:spTree></p:cSld></p:sld>"#;
        assert_eq!(names_in(xml), ["revenue & cost"]);
    }
}
