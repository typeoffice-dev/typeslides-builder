//! The theme variant manager: the part PowerPoint's own themes (`Office Themes/*.thmx`)
//! relate from the package root by `http://schemas.microsoft.com/office/2011/relationships/themeVariants`,
//! whose list names each variant's theme manager. No Open XML SDK description types its
//! root, so it is declared here around the list the schema does type.

use typecore_ooxml::Unknown;
use typecore_ooxml_derive::Ooxml;

use typecore_model::schema::{a, thm15};

/// `thm15:themeVariantManager`, the root of the theme variant manager part.
#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "thm15:CT_ThemeVariantManager")]
pub struct ThemeVariantManager {
    #[ooxml(child = "thm15:themeVariantLst")]
    pub theme_variant_lst: Option<Box<thm15::ThemeVariantList>>,
    #[ooxml(child = "thm15:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
