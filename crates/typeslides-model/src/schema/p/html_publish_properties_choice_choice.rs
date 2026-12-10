//! Schema types `HtmlPublishPropertiesChoiceChoice` to `ControlList`.

use super::*;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum HtmlPublishPropertiesChoiceChoice {
    #[ooxml(child = "p:sldAll")]
    SldAll(Box<Empty>),
    #[ooxml(child = "p:sldRg")]
    SldRg(Box<IndexRange>),
    #[ooxml(child = "p:custShow")]
    CustShow(Box<CustomShowId>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_WebProperties")]
pub struct WebProperties {
    #[ooxml(attr = "showAnimation")]
    pub show_animation: Option<bool>,
    #[ooxml(attr = "resizeGraphics")]
    pub resize_graphics: Option<bool>,
    #[ooxml(attr = "allowPng")]
    pub allow_png: Option<bool>,
    #[ooxml(attr = "relyOnVml")]
    pub rely_on_vml: Option<bool>,
    #[ooxml(attr = "organizeInFolders")]
    pub organize_in_folders: Option<bool>,
    #[ooxml(attr = "useLongFilenames")]
    pub use_long_filenames: Option<bool>,
    #[ooxml(attr = "imgSz")]
    pub img_sz: Option<WebScreenSize>,
    #[ooxml(attr = "encoding")]
    pub encoding: Option<String>,
    #[ooxml(attr = "clr")]
    pub clr: Option<WebColorType>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(WebScreenSize, "p:ST_WebScreenSize", { V544x376 => "544x376", V640x480 => "640x480", V720x512 => "720x512", V800x600 => "800x600", V1024x768 => "1024x768", V1152x882 => "1152x882", V1152x900 => "1152x900", V1280x1024 => "1280x1024", V1600x1200 => "1600x1200", V1800x1400 => "1800x1400", V1920x1200 => "1920x1200" });

typecore_ooxml::token_enum!(WebColorType, "p:ST_WebColorType", { None => "none", Browser => "browser", PresentationText => "presentationText", PresentationAccent => "presentationAccent", WhiteTextOnBlack => "whiteTextOnBlack", BlackTextOnWhite => "blackTextOnWhite" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PrintProperties")]
pub struct PrintProperties {
    #[ooxml(attr = "prnWhat")]
    pub prn_what: Option<PrintWhat>,
    #[ooxml(attr = "clrMode")]
    pub clr_mode: Option<PrintColorMode>,
    #[ooxml(attr = "hiddenSlides")]
    pub hidden_slides: Option<bool>,
    #[ooxml(attr = "scaleToFitPaper")]
    pub scale_to_fit_paper: Option<bool>,
    #[ooxml(attr = "frameSlides")]
    pub frame_slides: Option<bool>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(PrintWhat, "p:ST_PrintWhat", { Slides => "slides", Handouts1 => "handouts1", Handouts2 => "handouts2", Handouts3 => "handouts3", Handouts4 => "handouts4", Handouts6 => "handouts6", Handouts9 => "handouts9", Notes => "notes", Outline => "outline" });

typecore_ooxml::token_enum!(PrintColorMode, "p:ST_PrintColorMode", { Bw => "bw", Gray => "gray", Clr => "clr" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ShowProperties")]
pub struct ShowProperties {
    #[ooxml(attr = "loop")]
    pub loop_: Option<bool>,
    #[ooxml(attr = "showNarration")]
    pub show_narration: Option<bool>,
    #[ooxml(attr = "showAnimation")]
    pub show_animation: Option<bool>,
    #[ooxml(attr = "useTimings")]
    pub use_timings: Option<bool>,
    #[ooxml(choice)]
    pub choice: Option<ShowPropertiesChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<ShowPropertiesChoice2Choice>,
    #[ooxml(child = "p:penClr")]
    pub pen_clr: Option<Box<a::Color>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ShowPropertiesExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ShowInfoBrowse")]
pub struct ShowInfoBrowse {
    #[ooxml(attr = "showScrollbar")]
    pub show_scrollbar: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ShowInfoKiosk")]
pub struct ShowInfoKiosk {
    #[ooxml(attr = "restart")]
    pub restart: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ShowPropertiesChoiceChoice {
    #[ooxml(child = "p:present")]
    Present(Box<Empty>),
    #[ooxml(child = "p:browse")]
    Browse(Box<ShowInfoBrowse>),
    #[ooxml(child = "p:kiosk")]
    Kiosk(Box<ShowInfoKiosk>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ShowPropertiesChoice2Choice {
    #[ooxml(child = "p:sldAll")]
    SldAll(Box<Empty>),
    #[ooxml(child = "p:sldRg")]
    SldRg(Box<IndexRange>),
    #[ooxml(child = "p:custShow")]
    CustShow(Box<CustomShowId>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ShowPropertiesExtensionList")]
pub struct ShowPropertiesExtensionList {
    #[ooxml(child = "p:ext")]
    pub ext: Vec<ShowPropertiesExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ShowPropertiesExtension")]
pub struct ShowPropertiesExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p14:browseMode")]
    pub browse_mode: Option<Box<p14::BrowseMode>>,
    #[ooxml(child = "p14:laserClr")]
    pub laser_clr: Option<Box<a::Color>>,
    #[ooxml(child = "p14:showMediaCtrls")]
    pub show_media_ctrls: Option<Box<p14::ShowMediaControls>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PresentationPropertiesExtensionList")]
pub struct PresentationPropertiesExtensionList {
    #[ooxml(child = "p:ext")]
    pub ext: Vec<PresentationPropertiesExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PresentationPropertiesExtension")]
pub struct PresentationPropertiesExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p14:discardImageEditData")]
    pub discard_image_edit_data: Option<Box<p14::DiscardImageEditData>>,
    #[ooxml(child = "p14:defaultImageDpi")]
    pub default_image_dpi: Option<Box<p14::DefaultImageDpi>>,
    #[ooxml(child = "a14:m")]
    pub m: Option<Box<a14::TextMath>>,
    #[ooxml(child = "p15:chartTrackingRefBased")]
    pub chart_tracking_ref_based: Option<Box<p15::ChartTrackingRefBased>>,
    /// The author asks that the presentation open read-only: PowerPoint 16.114 writes it in
    /// the extension `{1BD7E111-0CB8-44D6-8891-C1BB2F81B7CC}` for 「항상 읽기 전용으로 열기」.
    #[ooxml(child = "p1710:readonlyRecommended")]
    pub readonly_recommended: Option<Box<p1710::ReadonlyRecommended>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Slide")]
pub struct Slide {
    #[ooxml(attr = "showMasterSp")]
    pub show_master_sp: Option<bool>,
    #[ooxml(attr = "showMasterPhAnim")]
    pub show_master_ph_anim: Option<bool>,
    #[ooxml(attr = "show")]
    pub show: Option<bool>,
    #[ooxml(child = "p:cSld", required)]
    pub c_sld: Option<Box<CommonSlideData>>,
    #[ooxml(child = "p:clrMapOvr")]
    pub clr_map_ovr: Option<Box<a::ColorMappingOverride>>,
    #[ooxml(child = "p:transition")]
    pub transition: Option<Box<SlideTransition>>,
    #[ooxml(child = "p:timing")]
    pub timing: Option<Box<SlideTiming>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<SlideExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommonSlideData")]
pub struct CommonSlideData {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(child = "p:bg")]
    pub bg: Option<Box<Background>>,
    #[ooxml(child = "p:spTree", required)]
    pub sp_tree: Option<Box<GroupShape>>,
    #[ooxml(child = "p:custDataLst")]
    pub cust_data_lst: Option<Box<CustomerDataList>>,
    #[ooxml(child = "p:controls")]
    pub controls: Option<Box<ControlList>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<CommonSlideDataExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Background")]
pub struct Background {
    #[ooxml(attr = "bwMode")]
    pub bw_mode: Option<a::BlackWhiteMode>,
    #[ooxml(choice, required)]
    pub choice: Option<BackgroundChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_BackgroundProperties")]
pub struct BackgroundProperties {
    #[ooxml(attr = "shadeToTitle")]
    pub shade_to_title: Option<bool>,
    #[ooxml(choice, required)]
    pub fill_properties: Option<BackgroundPropertiesFillPropertiesChoice>,
    #[ooxml(choice)]
    pub effect_properties: Option<BackgroundPropertiesEffectPropertiesChoice>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BackgroundPropertiesFillPropertiesChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<a::NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<a::SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<a::GradientFillProperties>),
    #[ooxml(child = "a:blipFill")]
    BlipFill(Box<a::BlipFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<a::PatternFillProperties>),
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<a::GroupFillProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BackgroundPropertiesEffectPropertiesChoice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<a::EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<a::EffectContainer>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BackgroundChoiceChoice {
    #[ooxml(child = "p:bgPr")]
    BgPr(Box<BackgroundProperties>),
    #[ooxml(child = "p:bgRef")]
    BgRef(Box<a::StyleMatrixReference>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_GroupShape")]
pub struct GroupShape {
    #[ooxml(child = "p:nvGrpSpPr", required)]
    pub nv_grp_sp_pr: Option<Box<GroupShapeNonVisual>>,
    #[ooxml(child = "p:grpSpPr", required)]
    pub grp_sp_pr: Option<Box<a::GroupShapeProperties>>,
    #[ooxml(choice)]
    pub choice: Vec<GroupShapeChoiceChoice>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_GroupShapeNonVisual")]
pub struct GroupShapeNonVisual {
    #[ooxml(child = "p:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "p:cNvGrpSpPr", required)]
    pub c_nv_grp_sp_pr: Option<Box<a::NonVisualGroupDrawingShapeProps>>,
    #[ooxml(child = "p:nvPr", required)]
    pub nv_pr: Option<Box<ApplicationNonVisualDrawingProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Shape")]
pub struct Shape {
    #[ooxml(attr = "useBgFill")]
    pub use_bg_fill: Option<bool>,
    #[ooxml(child = "p:nvSpPr", required)]
    pub nv_sp_pr: Option<Box<ShapeNonVisual>>,
    #[ooxml(child = "p:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "p:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(child = "p:txBody")]
    pub tx_body: Option<Box<a::TextBody>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ShapeNonVisual")]
pub struct ShapeNonVisual {
    #[ooxml(child = "p:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "p:cNvSpPr", required)]
    pub c_nv_sp_pr: Option<Box<a::NonVisualDrawingShapeProps>>,
    #[ooxml(child = "p:nvPr", required)]
    pub nv_pr: Option<Box<ApplicationNonVisualDrawingProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_GraphicalObjectFrame")]
pub struct GraphicalObjectFrame {
    #[ooxml(attr = "bwMode")]
    pub bw_mode: Option<a::BlackWhiteMode>,
    #[ooxml(child = "p:nvGraphicFramePr", required)]
    pub nv_graphic_frame_pr: Option<Box<GraphicalObjectFrameNonVisual>>,
    #[ooxml(child = "p:xfrm", required)]
    pub xfrm: Option<Box<a::Transform2D>>,
    #[ooxml(child = "a:graphic", required)]
    pub graphic: Option<Box<a::GraphicalObject>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_GraphicalObjectFrameNonVisual")]
pub struct GraphicalObjectFrameNonVisual {
    #[ooxml(child = "p:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "p:cNvGraphicFramePr", required)]
    pub c_nv_graphic_frame_pr: Option<Box<a::NonVisualGraphicFrameProperties>>,
    #[ooxml(child = "p:nvPr", required)]
    pub nv_pr: Option<Box<ApplicationNonVisualDrawingProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Connector")]
pub struct Connector {
    #[ooxml(child = "p:nvCxnSpPr", required)]
    pub nv_cxn_sp_pr: Option<Box<ConnectorNonVisual>>,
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
#[ooxml(ct = "p:CT_ConnectorNonVisual")]
pub struct ConnectorNonVisual {
    #[ooxml(child = "p:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "p:cNvCxnSpPr", required)]
    pub c_nv_cxn_sp_pr: Option<Box<a::NonVisualConnectorProperties>>,
    #[ooxml(child = "p:nvPr", required)]
    pub nv_pr: Option<Box<ApplicationNonVisualDrawingProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
/// `p:contentPart`, bound to `p:CT_Rel` as the XSD declares it, with the content the
/// Open XML SDK's `p:CT_ContentPart` adds and PowerPoint writes inside an
/// `mc:Choice` that requires `p14`.
#[ooxml(ct = "p:CT_Rel")]
pub struct ContentPart {
    #[ooxml(attr = "p14:bwMode")]
    pub bw_mode: Option<a::BlackWhiteMode>,
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(child = "p14:nvContentPartPr")]
    pub nv_content_part_pr: Option<Box<p14::ContentPartNonVisual>>,
    #[ooxml(child = "p14:xfrm")]
    pub xfrm: Option<Box<a::Transform2D>>,
    #[ooxml(child = "p14:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GroupShapeChoiceChoice {
    #[ooxml(child = "p:sp")]
    Sp(Box<Shape>),
    #[ooxml(child = "p:grpSp")]
    GrpSp(Box<GroupShape>),
    #[ooxml(child = "p:graphicFrame")]
    GraphicFrame(Box<GraphicalObjectFrame>),
    #[ooxml(child = "p:cxnSp")]
    CxnSp(Box<Connector>),
    #[ooxml(child = "p:pic")]
    Pic(Box<Picture>),
    #[ooxml(child = "p:contentPart")]
    ContentPart(Box<ContentPart>),
    /// The ink PowerPoint 2010 writes inside `mc:AlternateContent` (MS-PPTX
    /// `p14:contentPart`, the content model of `p:CT_ContentPart`), which the Open
    /// XML SDK does not list among a shape tree's children.
    #[ooxml(child = "p14:contentPart")]
    ContentPart14(Box<ContentPart>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ControlList")]
pub struct ControlList {
    #[ooxml(child = "p:control")]
    pub control: Vec<Control>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
