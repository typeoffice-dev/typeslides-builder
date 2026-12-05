//! Schema types `CommentAuthorList` to `WheelTransition`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommentAuthorList")]
pub struct CommentAuthorList {
    #[ooxml(child = "p:cmAuthor")]
    pub cm_author: Vec<CommentAuthor>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommentAuthor")]
pub struct CommentAuthor {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(attr = "initials", required)]
    pub initials: Option<String>,
    #[ooxml(attr = "lastIdx", required)]
    pub last_idx: Option<i64>,
    #[ooxml(attr = "clrIdx", required)]
    pub clr_idx: Option<i64>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<CommentAuthorExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommentAuthorExtensionList")]
pub struct CommentAuthorExtensionList {
    #[ooxml(child = "p:ext")]
    pub ext: Vec<CommentAuthorExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommentAuthorExtension")]
pub struct CommentAuthorExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p15:presenceInfo")]
    pub presence_info: Option<Box<p15::PresenceInfo>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommentList")]
pub struct CommentList {
    #[ooxml(child = "p:cm")]
    pub cm: Vec<Comment>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Comment")]
pub struct Comment {
    #[ooxml(attr = "authorId", required)]
    pub author_id: Option<i64>,
    #[ooxml(attr = "dt")]
    pub dt: Option<String>,
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(child = "p:pos", required)]
    pub pos: Option<Box<a::Point2D>>,
    #[ooxml(child = "p:text", simple, required)]
    pub text: Option<String>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<CommentExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommentExtensionList")]
pub struct CommentExtensionList {
    /// `p:CT_ExtensionListModify@mod`, which the XSD gives this list and the Open
    /// XML SDK leaves out.
    #[ooxml(attr = "mod")]
    pub mod_: Option<bool>,
    #[ooxml(child = "p:ext")]
    pub ext: Vec<CommentExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommentExtension")]
pub struct CommentExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p15:threadingInfo")]
    pub threading_info: Option<Box<p15::CommentThreading>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_OleObject")]
pub struct OleObject {
    #[ooxml(attr = "spid")]
    pub spid: Option<String>,
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "showAsIcon")]
    pub show_as_icon: Option<bool>,
    #[ooxml(attr = "r:id")]
    pub r_id: Option<String>,
    #[ooxml(attr = "imgW")]
    pub img_w: Option<units::Emu>,
    #[ooxml(attr = "imgH")]
    pub img_h: Option<units::Emu>,
    #[ooxml(attr = "progId")]
    pub prog_id: Option<String>,
    #[ooxml(choice, required)]
    pub choice: Option<OleObjectChoiceChoice>,
    #[ooxml(child = "p:pic")]
    pub pic: Option<Box<Picture>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_OleObjectEmbed")]
pub struct OleObjectEmbed {
    #[ooxml(attr = "followColorScheme")]
    pub follow_color_scheme: Option<OleObjectFollowColorScheme>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(OleObjectFollowColorScheme, "p:ST_OleObjectFollowColorScheme", { None => "none", Full => "full", TextAndBackground => "textAndBackground" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ExtensionList")]
pub struct ExtensionList {
    #[ooxml(child = "p:ext")]
    pub ext: Vec<Extension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Extension")]
pub struct Extension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(choice)]
    pub content: Vec<ExtensionContentChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Empty")]
pub struct Empty {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLTriggerEvent, "p:ST_TLTriggerEvent", { OnBegin => "onBegin", OnEnd => "onEnd", Begin => "begin", End => "end", OnClick => "onClick", OnDblClick => "onDblClick", OnMouseOver => "onMouseOver", OnMouseOut => "onMouseOut", OnNext => "onNext", OnPrev => "onPrev", OnStopAudio => "onStopAudio", None => "none", OnMediaBookmark => "onMediaBookmark" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ApplicationNonVisualDrawingProps")]
pub struct ApplicationNonVisualDrawingProps {
    #[ooxml(attr = "isPhoto")]
    pub is_photo: Option<bool>,
    #[ooxml(attr = "userDrawn")]
    pub user_drawn: Option<bool>,
    #[ooxml(child = "p:ph")]
    pub ph: Option<Box<Placeholder>>,
    #[ooxml(choice)]
    pub choice: Option<ApplicationNonVisualDrawingPropsChoiceChoice>,
    #[ooxml(child = "p:custDataLst")]
    pub cust_data_lst: Option<Box<CustomerDataList>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ApplicationNonVisualDrawingPropsExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Placeholder")]
pub struct Placeholder {
    #[ooxml(attr = "type")]
    pub type_: Option<PlaceholderType>,
    #[ooxml(attr = "orient")]
    pub orient: Option<Direction>,
    #[ooxml(attr = "sz")]
    pub sz: Option<PlaceholderSize>,
    #[ooxml(attr = "idx")]
    pub idx: Option<i64>,
    #[ooxml(attr = "hasCustomPrompt")]
    pub has_custom_prompt: Option<bool>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(PlaceholderType, "p:ST_PlaceholderType", { Title => "title", Body => "body", CtrTitle => "ctrTitle", SubTitle => "subTitle", Dt => "dt", SldNum => "sldNum", Ftr => "ftr", Hdr => "hdr", Obj => "obj", Chart => "chart", Tbl => "tbl", ClipArt => "clipArt", Dgm => "dgm", Media => "media", SldImg => "sldImg", Pic => "pic" });

typecore_ooxml::token_enum!(Direction, "p:ST_Direction", { Horz => "horz", Vert => "vert" });

typecore_ooxml::token_enum!(PlaceholderSize, "p:ST_PlaceholderSize", { Full => "full", Half => "half", Quarter => "quarter" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ExtensionListModify")]
pub struct ExtensionListModify {
    #[ooxml(attr = "mod")]
    pub mod_: Option<bool>,
    #[ooxml(child = "p:ext")]
    pub ext: Vec<Extension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ApplicationNonVisualDrawingPropsChoiceChoice {
    #[ooxml(child = "a:audioCd")]
    AudioCd(Box<a::AudioCD>),
    #[ooxml(child = "a:wavAudioFile")]
    WavAudioFile(Box<a::EmbeddedWAVAudioFile>),
    #[ooxml(child = "a:audioFile")]
    AudioFile(Box<a::AudioFile>),
    #[ooxml(child = "a:videoFile")]
    VideoFile(Box<a::VideoFile>),
    #[ooxml(child = "a:quickTimeFile")]
    QuickTimeFile(Box<a::QuickTimeFile>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CustomerDataList")]
pub struct CustomerDataList {
    #[ooxml(child = "p:custData")]
    pub cust_data: Vec<CustomerData>,
    #[ooxml(child = "p:tags")]
    pub tags: Option<Box<TagsData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CustomerData")]
pub struct CustomerData {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TagsData")]
pub struct TagsData {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ApplicationNonVisualDrawingPropsExtensionList")]
pub struct ApplicationNonVisualDrawingPropsExtensionList {
    #[ooxml(child = "p:ext")]
    pub ext: Vec<ApplicationNonVisualDrawingPropsExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ApplicationNonVisualDrawingPropsExtension")]
pub struct ApplicationNonVisualDrawingPropsExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p14:media")]
    pub media: Option<Box<p14::Media>>,
    #[ooxml(child = "p14:modId")]
    pub mod_id: Option<Box<p14::RandomId>>,
    #[ooxml(child = "p16:designElem")]
    pub design_elem: Option<Box<p16::DesignElement>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TransitionInOutDirectionType, "p:ST_TransitionInOutDirectionType", { Out => "out", In => "in" });

typecore_ooxml::token_enum!(TransitionSideDirectionType, "p:ST_TransitionSideDirectionType", { L => "l", U => "u", R => "r", D => "d" });

typecore_ooxml::token_enum!(TransitionCornerDirectionType, "p:ST_TransitionCornerDirectionType", { Lu => "lu", Ru => "ru", Ld => "ld", Rd => "rd" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_InOutTransition")]
pub struct InOutTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<TransitionInOutDirectionType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_OrientationTransition")]
pub struct OrientationTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<Direction>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SideDirectionTransition")]
pub struct SideDirectionTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<TransitionSideDirectionType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_WheelTransition")]
pub struct WheelTransition {
    #[ooxml(attr = "spokes")]
    pub spokes: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
