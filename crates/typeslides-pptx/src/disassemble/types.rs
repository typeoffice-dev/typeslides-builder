//! The content types a package gives its parts, read once.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::Content;

/// The content types part's overrides and defaults, part names and extensions without case.
#[derive(Debug, Default)]
pub(super) struct PartTypes<'p> {
    overrides: HashMap<String, Cow<'p, str>>,
    defaults: HashMap<String, Cow<'p, str>>,
}

impl<'p> PartTypes<'p> {
    /// The types the content types part `content` states; none without one.
    pub(super) fn of_part(content: Option<&'p Content>) -> Self {
        let Some(Content::Xml(bytes)) = content else {
            return Self::default();
        };
        match String::from_utf8_lossy(bytes) {
            Cow::Borrowed(text) => Self::read(text, Cow::Borrowed),
            Cow::Owned(text) => Self::read(&text, |t| Cow::Owned(t.to_string())),
        }
    }

    fn read<'t>(text: &'t str, held: impl Fn(&'t str) -> Cow<'p, str>) -> Self {
        let mut types = Self::default();
        for entry in text.split('<') {
            let (of, key) = match entry.split_once(char::is_whitespace) {
                Some(("Override", _)) => (&mut types.overrides, "PartName=\""),
                Some(("Default", _)) => (&mut types.defaults, "Extension=\""),
                _ => continue,
            };
            let value = |key: &str| entry.split_once(key)?.1.split('"').next();
            if let (Some(name), Some(kind)) = (value(key), value("ContentType=\"")) {
                // The first entry of a name counts.
                of.entry(name.to_ascii_lowercase())
                    .or_insert_with(|| held(kind));
            }
        }
        types
    }

    /// The content type of the part `name`.
    pub(super) fn of(&self, name: &str) -> Option<&str> {
        let extension = || name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        self.overrides
            .get(&format!("/{}", name.to_ascii_lowercase()))
            .or_else(|| self.defaults.get(&extension()?))
            .map(AsRef::as_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_override_goes_before_the_default_of_its_extension() {
        let xml = r#"<?xml version="1.0"?><Types><Default Extension="XML" ContentType="application/xml"/><Override PartName="/ppt/Tag.xml" ContentType="tags"/><Override PartName="/ppt/tag.xml" ContentType="other"/></Types>"#;
        let part = Content::Xml(xml.as_bytes().to_vec());
        let types = PartTypes::of_part(Some(&part));
        assert_eq!(types.of("ppt/tag.xml"), Some("tags"));
        assert_eq!(types.of("ppt/slide.xml"), Some("application/xml"));
        assert_eq!(types.of("ppt/slide.bin"), None);
        assert_eq!(PartTypes::of_part(None).of("a.xml"), None);
    }
}
