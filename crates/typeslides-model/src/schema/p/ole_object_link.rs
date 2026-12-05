//! Schema types `OleObjectLink` to `CustomShowId`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_OleObjectLink")]
pub struct OleObjectLink {
    #[ooxml(attr = "updateAutomatic")]
    pub update_automatic: Option<bool>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum OleObjectChoiceChoice {
    #[ooxml(child = "p:embed")]
    Embed(Box<OleObjectEmbed>),
    #[ooxml(child = "p:link")]
    Link(Box<OleObjectLink>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Picture")]
pub struct Picture {
    #[ooxml(child = "p:nvPicPr", required)]
    pub nv_pic_pr: Option<Box<PictureNonVisual>>,
    #[ooxml(child = "p:blipFill", required)]
    pub blip_fill: Option<Box<a::BlipFillProperties>>,
    #[ooxml(child = "p:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "p:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PictureNonVisual")]
pub struct PictureNonVisual {
    #[ooxml(child = "p:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "p:cNvPicPr", required)]
    pub c_nv_pic_pr: Option<Box<a::NonVisualPictureProperties>>,
    #[ooxml(child = "p:nvPr", required)]
    pub nv_pr: Option<Box<ApplicationNonVisualDrawingProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Presentation")]
pub struct Presentation {
    #[ooxml(attr = "serverZoom")]
    pub server_zoom: Option<units::Percent>,
    #[ooxml(attr = "firstSlideNum")]
    pub first_slide_num: Option<i64>,
    #[ooxml(attr = "showSpecialPlsOnTitleSld")]
    pub show_special_pls_on_title_sld: Option<bool>,
    #[ooxml(attr = "rtl")]
    pub rtl: Option<bool>,
    #[ooxml(attr = "removePersonalInfoOnSave")]
    pub remove_personal_info_on_save: Option<bool>,
    #[ooxml(attr = "compatMode")]
    pub compat_mode: Option<bool>,
    #[ooxml(attr = "strictFirstAndLastChars")]
    pub strict_first_and_last_chars: Option<bool>,
    #[ooxml(attr = "embedTrueTypeFonts")]
    pub embed_true_type_fonts: Option<bool>,
    #[ooxml(attr = "saveSubsetFonts")]
    pub save_subset_fonts: Option<bool>,
    #[ooxml(attr = "autoCompressPictures")]
    pub auto_compress_pictures: Option<bool>,
    #[ooxml(attr = "bookmarkIdSeed")]
    pub bookmark_id_seed: Option<i64>,
    #[ooxml(attr = "conformance")]
    pub conformance: Option<ConformanceClass>,
    #[ooxml(child = "p:sldMasterIdLst")]
    pub sld_master_id_lst: Option<Box<SlideMasterIdList>>,
    #[ooxml(child = "p:notesMasterIdLst")]
    pub notes_master_id_lst: Option<Box<NotesMasterIdList>>,
    #[ooxml(child = "p:handoutMasterIdLst")]
    pub handout_master_id_lst: Option<Box<HandoutMasterIdList>>,
    #[ooxml(child = "p:sldIdLst")]
    pub sld_id_lst: Option<Box<SlideIdList>>,
    #[ooxml(child = "p:sldSz")]
    pub sld_sz: Option<Box<SlideSize>>,
    #[ooxml(child = "p:notesSz", required)]
    pub notes_sz: Option<Box<a::PositiveSize2D>>,
    #[ooxml(child = "p:smartTags")]
    pub smart_tags: Option<Box<SmartTags>>,
    #[ooxml(child = "p:embeddedFontLst")]
    pub embedded_font_lst: Option<Box<EmbeddedFontList>>,
    #[ooxml(child = "p:custShowLst")]
    pub cust_show_lst: Option<Box<CustomShowList>>,
    #[ooxml(child = "p:photoAlbum")]
    pub photo_album: Option<Box<PhotoAlbum>>,
    #[ooxml(child = "p:custDataLst")]
    pub cust_data_lst: Option<Box<CustomerDataList>>,
    #[ooxml(child = "p:kinsoku")]
    pub kinsoku: Option<Box<Kinsoku>>,
    #[ooxml(child = "p:defaultTextStyle")]
    pub default_text_style: Option<Box<a::TextListStyle>>,
    #[ooxml(child = "p:modifyVerifier")]
    pub modify_verifier: Option<Box<ModifyVerifier>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<PresentationExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(ConformanceClass, "p:ST_ConformanceClass", { Strict => "strict", Transitional => "transitional" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideMasterIdList")]
pub struct SlideMasterIdList {
    #[ooxml(child = "p:sldMasterId")]
    pub sld_master_id: Vec<SlideMasterIdListEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideMasterIdListEntry")]
pub struct SlideMasterIdListEntry {
    #[ooxml(attr = "id")]
    pub id: Option<i64>,
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NotesMasterIdList")]
pub struct NotesMasterIdList {
    #[ooxml(child = "p:notesMasterId")]
    pub notes_master_id: Option<Box<NotesMasterIdListEntry>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NotesMasterIdListEntry")]
pub struct NotesMasterIdListEntry {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_HandoutMasterIdList")]
pub struct HandoutMasterIdList {
    #[ooxml(child = "p:handoutMasterId")]
    pub handout_master_id: Option<Box<HandoutMasterIdListEntry>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_HandoutMasterIdListEntry")]
pub struct HandoutMasterIdListEntry {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideIdList")]
pub struct SlideIdList {
    #[ooxml(child = "p:sldId")]
    pub sld_id: Vec<SlideIdListEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideIdListEntry")]
pub struct SlideIdListEntry {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideSize")]
pub struct SlideSize {
    #[ooxml(attr = "cx", required)]
    pub cx: Option<units::Emu>,
    #[ooxml(attr = "cy", required)]
    pub cy: Option<units::Emu>,
    #[ooxml(attr = "type")]
    pub type_: Option<SlideSizeType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(SlideSizeType, "p:ST_SlideSizeType", { Screen4x3 => "screen4x3", Letter => "letter", A4 => "A4", V35mm => "35mm", Overhead => "overhead", Banner => "banner", Custom => "custom", Ledger => "ledger", A3 => "A3", B4ISO => "B4ISO", B5ISO => "B5ISO", B4JIS => "B4JIS", B5JIS => "B5JIS", HagakiCard => "hagakiCard", Screen16x9 => "screen16x9", Screen16x10 => "screen16x10" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SmartTags")]
pub struct SmartTags {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_EmbeddedFontList")]
pub struct EmbeddedFontList {
    #[ooxml(child = "p:embeddedFont")]
    pub embedded_font: Vec<EmbeddedFontListEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_EmbeddedFontListEntry")]
pub struct EmbeddedFontListEntry {
    #[ooxml(child = "p:font", required)]
    pub font: Option<Box<a::TextFont>>,
    #[ooxml(child = "p:regular")]
    pub regular: Option<Box<EmbeddedFontDataId>>,
    #[ooxml(child = "p:bold")]
    pub bold: Option<Box<EmbeddedFontDataId>>,
    #[ooxml(child = "p:italic")]
    pub italic: Option<Box<EmbeddedFontDataId>>,
    #[ooxml(child = "p:boldItalic")]
    pub bold_italic: Option<Box<EmbeddedFontDataId>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_EmbeddedFontDataId")]
pub struct EmbeddedFontDataId {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CustomShowList")]
pub struct CustomShowList {
    #[ooxml(child = "p:custShow")]
    pub cust_show: Vec<CustomShow>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CustomShow")]
pub struct CustomShow {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(child = "p:sldLst", required)]
    pub sld_lst: Option<Box<SlideRelationshipList>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideRelationshipList")]
pub struct SlideRelationshipList {
    #[ooxml(child = "p:sld")]
    pub sld: Vec<SlideRelationshipListEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideRelationshipListEntry")]
pub struct SlideRelationshipListEntry {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PhotoAlbum")]
pub struct PhotoAlbum {
    #[ooxml(attr = "bw")]
    pub bw: Option<bool>,
    #[ooxml(attr = "showCaptions")]
    pub show_captions: Option<bool>,
    #[ooxml(attr = "layout")]
    pub layout: Option<PhotoAlbumLayout>,
    #[ooxml(attr = "frame")]
    pub frame: Option<PhotoAlbumFrameShape>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(PhotoAlbumLayout, "p:ST_PhotoAlbumLayout", { FitToSlide => "fitToSlide", V1pic => "1pic", V2pic => "2pic", V4pic => "4pic", V1picTitle => "1picTitle", V2picTitle => "2picTitle", V4picTitle => "4picTitle" });

typecore_ooxml::token_enum!(PhotoAlbumFrameShape, "p:ST_PhotoAlbumFrameShape", { FrameStyle1 => "frameStyle1", FrameStyle2 => "frameStyle2", FrameStyle3 => "frameStyle3", FrameStyle4 => "frameStyle4", FrameStyle5 => "frameStyle5", FrameStyle6 => "frameStyle6", FrameStyle7 => "frameStyle7" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Kinsoku")]
pub struct Kinsoku {
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "invalStChars", required)]
    pub inval_st_chars: Option<String>,
    #[ooxml(attr = "invalEndChars", required)]
    pub inval_end_chars: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ModifyVerifier")]
pub struct ModifyVerifier {
    #[ooxml(attr = "cryptProviderType", required)]
    pub crypt_provider_type: Option<CryptProv>,
    #[ooxml(attr = "cryptAlgorithmClass", required)]
    pub crypt_algorithm_class: Option<AlgClass>,
    #[ooxml(attr = "cryptAlgorithmType", required)]
    pub crypt_algorithm_type: Option<AlgType>,
    #[ooxml(attr = "cryptAlgorithmSid", required)]
    pub crypt_algorithm_sid: Option<i64>,
    #[ooxml(attr = "spinCount", required)]
    pub spin_count: Option<i64>,
    #[ooxml(attr = "saltData", required)]
    pub salt_data: Option<String>,
    #[ooxml(attr = "hashData", required)]
    pub hash_data: Option<String>,
    #[ooxml(attr = "cryptProvider")]
    pub crypt_provider: Option<String>,
    #[ooxml(attr = "algIdExt")]
    pub alg_id_ext: Option<i64>,
    #[ooxml(attr = "algIdExtSource")]
    pub alg_id_ext_source: Option<String>,
    #[ooxml(attr = "cryptProviderTypeExt")]
    pub crypt_provider_type_ext: Option<i64>,
    #[ooxml(attr = "cryptProviderTypeExtSource")]
    pub crypt_provider_type_ext_source: Option<String>,
    #[ooxml(attr = "algorithmName")]
    pub algorithm_name: Option<String>,
    #[ooxml(attr = "hashValue")]
    pub hash_value: Option<String>,
    #[ooxml(attr = "saltValue")]
    pub salt_value: Option<String>,
    #[ooxml(attr = "spinValue")]
    pub spin_value: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(CryptProv, "p:ST_CryptProv", { RsaAES => "rsaAES", RsaFull => "rsaFull", Invalid => "invalid" });

typecore_ooxml::token_enum!(AlgClass, "p:ST_AlgClass", { Hash => "hash", Invalid => "invalid" });

typecore_ooxml::token_enum!(AlgType, "p:ST_AlgType", { TypeAny => "typeAny", Invalid => "invalid" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PresentationExtensionList")]
pub struct PresentationExtensionList {
    #[ooxml(child = "p:ext")]
    pub ext: Vec<PresentationExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PresentationExtension")]
pub struct PresentationExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p14:sectionPr")]
    pub section_pr: Option<Box<p14::SectionProperties>>,
    #[ooxml(child = "p14:sectionLst")]
    pub section_lst: Option<Box<p14::SectionList>>,
    #[ooxml(child = "p15:sldGuideLst")]
    pub sld_guide_lst: Option<Box<p15::ExtendedGuideList>>,
    #[ooxml(child = "p15:notesGuideLst")]
    pub notes_guide_lst: Option<Box<p15::ExtendedGuideList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PresentationProperties")]
pub struct PresentationProperties {
    #[ooxml(child = "p:htmlPubPr")]
    pub html_pub_pr: Option<Box<HtmlPublishProperties>>,
    #[ooxml(child = "p:webPr")]
    pub web_pr: Option<Box<WebProperties>>,
    #[ooxml(child = "p:prnPr")]
    pub prn_pr: Option<Box<PrintProperties>>,
    #[ooxml(child = "p:showPr")]
    pub show_pr: Option<Box<ShowProperties>>,
    #[ooxml(child = "p:clrMru")]
    pub clr_mru: Option<Box<a::ColorMRU>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<PresentationPropertiesExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_HtmlPublishProperties")]
pub struct HtmlPublishProperties {
    #[ooxml(attr = "showSpeakerNotes")]
    pub show_speaker_notes: Option<bool>,
    #[ooxml(attr = "pubBrowser")]
    pub pub_browser: Option<HtmlPublishWebBrowserSupport>,
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(attr = "target")]
    pub target: Option<String>,
    #[ooxml(attr = "title")]
    pub title: Option<String>,
    #[ooxml(choice, required)]
    pub choice: Option<HtmlPublishPropertiesChoiceChoice>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(HtmlPublishWebBrowserSupport, "p:ST_HtmlPublishWebBrowserSupport", { V4 => "v4", V3 => "v3", V3v4 => "v3v4" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_IndexRange")]
pub struct IndexRange {
    #[ooxml(attr = "st", required)]
    pub st: Option<i64>,
    #[ooxml(attr = "end", required)]
    pub end: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CustomShowId")]
pub struct CustomShowId {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
