//! Schema types `TLCommonMediaNodeData` to `NotesMasterExtension`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLCommonMediaNodeData")]
pub struct TLCommonMediaNodeData {
    #[ooxml(attr = "vol")]
    pub vol: Option<units::Percent>,
    #[ooxml(attr = "mute")]
    pub mute: Option<bool>,
    #[ooxml(attr = "numSld")]
    pub num_sld: Option<i64>,
    #[ooxml(attr = "showWhenStopped")]
    pub show_when_stopped: Option<bool>,
    #[ooxml(child = "p:cTn", required)]
    pub c_tn: Option<Box<TLCommonTimeNodeData>>,
    #[ooxml(child = "p:tgtEl", required)]
    pub tgt_el: Option<Box<TLTimeTargetElement>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLMediaNodeVideo")]
pub struct TLMediaNodeVideo {
    #[ooxml(attr = "fullScrn")]
    pub full_scrn: Option<bool>,
    #[ooxml(child = "p:cMediaNode", required)]
    pub c_media_node: Option<Box<TLCommonMediaNodeData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TimeNodeListChoiceChoice {
    #[ooxml(child = "p:par")]
    Par(Box<TLTimeNodeParallel>),
    #[ooxml(child = "p:seq")]
    Seq(Box<TLTimeNodeSequence>),
    #[ooxml(child = "p:excl")]
    Excl(Box<TLTimeNodeExclusive>),
    #[ooxml(child = "p:anim")]
    Anim(Box<TLAnimateBehavior>),
    #[ooxml(child = "p:animClr")]
    AnimClr(Box<TLAnimateColorBehavior>),
    #[ooxml(child = "p:animEffect")]
    AnimEffect(Box<TLAnimateEffectBehavior>),
    #[ooxml(child = "p:animMotion")]
    AnimMotion(Box<TLAnimateMotionBehavior>),
    #[ooxml(child = "p:animRot")]
    AnimRot(Box<TLAnimateRotationBehavior>),
    #[ooxml(child = "p:animScale")]
    AnimScale(Box<TLAnimateScaleBehavior>),
    #[ooxml(child = "p:cmd")]
    Cmd(Box<TLCommandBehavior>),
    #[ooxml(child = "p:set")]
    Set(Box<TLSetBehavior>),
    #[ooxml(child = "p:audio")]
    Audio(Box<TLMediaNodeAudio>),
    #[ooxml(child = "p:video")]
    Video(Box<TLMediaNodeVideo>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_BuildList")]
pub struct BuildList {
    #[ooxml(choice, required)]
    pub choice: Vec<BuildListChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLBuildParagraph")]
pub struct TLBuildParagraph {
    #[ooxml(attr = "spid", required)]
    pub spid: Option<String>,
    #[ooxml(attr = "grpId", required)]
    pub grp_id: Option<i64>,
    #[ooxml(attr = "uiExpand")]
    pub ui_expand: Option<bool>,
    #[ooxml(attr = "build")]
    pub build: Option<TLParaBuildType>,
    #[ooxml(attr = "bldLvl")]
    pub bld_lvl: Option<i64>,
    #[ooxml(attr = "animBg")]
    pub anim_bg: Option<bool>,
    #[ooxml(attr = "autoUpdateAnimBg")]
    pub auto_update_anim_bg: Option<bool>,
    #[ooxml(attr = "rev")]
    pub rev: Option<bool>,
    #[ooxml(attr = "advAuto")]
    pub adv_auto: Option<TLTime>,
    #[ooxml(child = "p:tmplLst")]
    pub tmpl_lst: Option<Box<TLTemplateList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLParaBuildType, "p:ST_TLParaBuildType", { AllAtOnce => "allAtOnce", P => "p", Cust => "cust", Whole => "whole" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTemplateList")]
pub struct TLTemplateList {
    #[ooxml(child = "p:tmpl")]
    pub tmpl: Vec<TLTemplate>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTemplate")]
pub struct TLTemplate {
    #[ooxml(attr = "lvl")]
    pub lvl: Option<i64>,
    /// `p:CT_TimeNodeList` as the XSD declares it, as under `p:timing`.
    #[ooxml(child = "p:tnLst", required)]
    pub tn_lst: Option<Box<TimeNodeList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLBuildDiagram")]
pub struct TLBuildDiagram {
    #[ooxml(attr = "spid", required)]
    pub spid: Option<String>,
    #[ooxml(attr = "grpId", required)]
    pub grp_id: Option<i64>,
    #[ooxml(attr = "uiExpand")]
    pub ui_expand: Option<bool>,
    #[ooxml(attr = "bld")]
    pub bld: Option<TLDiagramBuildType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLDiagramBuildType, "p:ST_TLDiagramBuildType", { Whole => "whole", DepthByNode => "depthByNode", DepthByBranch => "depthByBranch", BreadthByNode => "breadthByNode", BreadthByLvl => "breadthByLvl", Cw => "cw", CwIn => "cwIn", CwOut => "cwOut", Ccw => "ccw", CcwIn => "ccwIn", CcwOut => "ccwOut", InByRing => "inByRing", OutByRing => "outByRing", Up => "up", Down => "down", AllAtOnce => "allAtOnce", Cust => "cust" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLOleBuildChart")]
pub struct TLOleBuildChart {
    #[ooxml(attr = "spid", required)]
    pub spid: Option<String>,
    #[ooxml(attr = "grpId", required)]
    pub grp_id: Option<i64>,
    #[ooxml(attr = "uiExpand")]
    pub ui_expand: Option<bool>,
    #[ooxml(attr = "bld")]
    pub bld: Option<TLOleChartBuildType>,
    #[ooxml(attr = "animBg")]
    pub anim_bg: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLOleChartBuildType, "p:ST_TLOleChartBuildType", { AllAtOnce => "allAtOnce", Series => "series", Category => "category", SeriesEl => "seriesEl", CategoryEl => "categoryEl" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLGraphicalObjectBuild")]
pub struct TLGraphicalObjectBuild {
    #[ooxml(attr = "spid", required)]
    pub spid: Option<String>,
    #[ooxml(attr = "grpId", required)]
    pub grp_id: Option<i64>,
    #[ooxml(attr = "uiExpand")]
    pub ui_expand: Option<bool>,
    #[ooxml(choice, required)]
    pub choice: Option<TLGraphicalObjectBuildChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TLGraphicalObjectBuildChoiceChoice {
    #[ooxml(child = "p:bldAsOne")]
    BldAsOne(Box<Empty>),
    #[ooxml(child = "p:bldSub")]
    BldSub(Box<a::AnimationGraphicalObjectBuildProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BuildListChoiceChoice {
    #[ooxml(child = "p:bldP")]
    BldP(Box<TLBuildParagraph>),
    #[ooxml(child = "p:bldDgm")]
    BldDgm(Box<TLBuildDiagram>),
    #[ooxml(child = "p:bldOleChart")]
    BldOleChart(Box<TLOleBuildChart>),
    #[ooxml(child = "p:bldGraphic")]
    BldGraphic(Box<TLGraphicalObjectBuild>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideExtensionList")]
pub struct SlideExtensionList {
    /// `p:CT_ExtensionListModify@mod`, which the XSD gives this list and the Open
    /// XML SDK leaves out.
    #[ooxml(attr = "mod")]
    pub mod_: Option<bool>,
    #[ooxml(child = "p:ext")]
    pub ext: Vec<SlideExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideExtension")]
pub struct SlideExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p14:laserTraceLst")]
    pub laser_trace_lst: Option<Box<p14::LaserTraceList>>,
    #[ooxml(child = "p14:showEvtLst")]
    pub show_evt_lst: Option<Box<p14::ShowEventRecordList>>,
    #[ooxml(child = "p188:commentRel")]
    pub comment_rel: Option<Box<p188::CommentRelationship>>,
    /// A slide's creation ID where SlideGlance 1 wrote it. [MS-PPTX] 2.2.9 places
    /// `p14:creationId` (2.3.1.4) in the common slide data's extension list
    /// ([`CommonSlideDataExtension`]), where PowerPoint writes it; no document places it
    /// here. Reading it typed keeps the value through a round trip, and the import moves it
    /// to PowerPoint's place.
    #[ooxml(child = "p14:creationId")]
    pub creation_id: Option<Box<p14::RandomId>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideLayout")]
pub struct SlideLayout {
    #[ooxml(attr = "showMasterSp")]
    pub show_master_sp: Option<bool>,
    #[ooxml(attr = "showMasterPhAnim")]
    pub show_master_ph_anim: Option<bool>,
    #[ooxml(attr = "matchingName")]
    pub matching_name: Option<String>,
    #[ooxml(attr = "type")]
    pub type_: Option<SlideLayoutType>,
    #[ooxml(attr = "preserve")]
    pub preserve: Option<bool>,
    #[ooxml(attr = "userDrawn")]
    pub user_drawn: Option<bool>,
    #[ooxml(child = "p:cSld", required)]
    pub c_sld: Option<Box<CommonSlideData>>,
    #[ooxml(child = "p:clrMapOvr")]
    pub clr_map_ovr: Option<Box<a::ColorMappingOverride>>,
    #[ooxml(child = "p:transition")]
    pub transition: Option<Box<SlideTransition>>,
    #[ooxml(child = "p:timing")]
    pub timing: Option<Box<SlideTiming>>,
    #[ooxml(child = "p:hf")]
    pub hf: Option<Box<HeaderFooter>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<SlideLayoutExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(SlideLayoutType, "p:ST_SlideLayoutType", { Title => "title", Tx => "tx", TwoColTx => "twoColTx", Tbl => "tbl", TxAndChart => "txAndChart", ChartAndTx => "chartAndTx", Dgm => "dgm", Chart => "chart", TxAndClipArt => "txAndClipArt", ClipArtAndTx => "clipArtAndTx", TitleOnly => "titleOnly", Blank => "blank", TxAndObj => "txAndObj", ObjAndTx => "objAndTx", ObjOnly => "objOnly", Obj => "obj", TxAndMedia => "txAndMedia", MediaAndTx => "mediaAndTx", ObjOverTx => "objOverTx", TxOverObj => "txOverObj", TxAndTwoObj => "txAndTwoObj", TwoObjAndTx => "twoObjAndTx", TwoObjOverTx => "twoObjOverTx", FourObj => "fourObj", VertTx => "vertTx", ClipArtAndVertTx => "clipArtAndVertTx", VertTitleAndTx => "vertTitleAndTx", VertTitleAndTxOverChart => "vertTitleAndTxOverChart", TwoObj => "twoObj", ObjAndTwoObj => "objAndTwoObj", TwoObjAndObj => "twoObjAndObj", Cust => "cust", SecHead => "secHead", TwoTxTwoObj => "twoTxTwoObj", ObjTx => "objTx", PicTx => "picTx" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_HeaderFooter")]
pub struct HeaderFooter {
    #[ooxml(attr = "sldNum")]
    pub sld_num: Option<bool>,
    #[ooxml(attr = "hdr")]
    pub hdr: Option<bool>,
    #[ooxml(attr = "ftr")]
    pub ftr: Option<bool>,
    #[ooxml(attr = "dt")]
    pub dt: Option<bool>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideLayoutExtensionList")]
pub struct SlideLayoutExtensionList {
    /// `p:CT_ExtensionListModify@mod`, which the XSD gives this list and the Open
    /// XML SDK leaves out.
    #[ooxml(attr = "mod")]
    pub mod_: Option<bool>,
    #[ooxml(child = "p:ext")]
    pub ext: Vec<SlideLayoutExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideLayoutExtension")]
pub struct SlideLayoutExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p15:sldGuideLst")]
    pub sld_guide_lst: Option<Box<p15::ExtendedGuideList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideMaster")]
pub struct SlideMaster {
    #[ooxml(attr = "preserve")]
    pub preserve: Option<bool>,
    #[ooxml(child = "p:cSld", required)]
    pub c_sld: Option<Box<CommonSlideData>>,
    #[ooxml(child = "p:clrMap", required)]
    pub clr_map: Option<Box<a::ColorMapping>>,
    #[ooxml(child = "p:sldLayoutIdLst")]
    pub sld_layout_id_lst: Option<Box<SlideLayoutIdList>>,
    #[ooxml(child = "p:transition")]
    pub transition: Option<Box<SlideTransition>>,
    #[ooxml(child = "p:timing")]
    pub timing: Option<Box<SlideTiming>>,
    #[ooxml(child = "p:hf")]
    pub hf: Option<Box<HeaderFooter>>,
    #[ooxml(child = "p:txStyles")]
    pub tx_styles: Option<Box<SlideMasterTextStyles>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<SlideMasterExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideLayoutIdList")]
pub struct SlideLayoutIdList {
    #[ooxml(child = "p:sldLayoutId")]
    pub sld_layout_id: Vec<SlideLayoutIdListEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideLayoutIdListEntry")]
pub struct SlideLayoutIdListEntry {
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
#[ooxml(ct = "p:CT_SlideMasterTextStyles")]
pub struct SlideMasterTextStyles {
    #[ooxml(child = "p:titleStyle")]
    pub title_style: Option<Box<a::TextListStyle>>,
    #[ooxml(child = "p:bodyStyle")]
    pub body_style: Option<Box<a::TextListStyle>>,
    #[ooxml(child = "p:otherStyle")]
    pub other_style: Option<Box<a::TextListStyle>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideMasterExtensionList")]
pub struct SlideMasterExtensionList {
    /// `p:CT_ExtensionListModify@mod`, which the XSD gives this list and the Open
    /// XML SDK leaves out.
    #[ooxml(attr = "mod")]
    pub mod_: Option<bool>,
    #[ooxml(child = "p:ext")]
    pub ext: Vec<SlideMasterExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideMasterExtension")]
pub struct SlideMasterExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p15:sldGuideLst")]
    pub sld_guide_lst: Option<Box<p15::ExtendedGuideList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_HandoutMaster")]
pub struct HandoutMaster {
    #[ooxml(child = "p:cSld", required)]
    pub c_sld: Option<Box<CommonSlideData>>,
    #[ooxml(child = "p:clrMap", required)]
    pub clr_map: Option<Box<a::ColorMapping>>,
    #[ooxml(child = "p:hf")]
    pub hf: Option<Box<HeaderFooter>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<HandoutMasterExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_HandoutMasterExtensionList")]
pub struct HandoutMasterExtensionList {
    /// `p:CT_ExtensionListModify@mod`, which the XSD gives this list and the Open
    /// XML SDK leaves out.
    #[ooxml(attr = "mod")]
    pub mod_: Option<bool>,
    #[ooxml(child = "p:ext")]
    pub ext: Vec<HandoutMasterExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_HandoutMasterExtension")]
pub struct HandoutMasterExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p15:sldGuideLst")]
    pub sld_guide_lst: Option<Box<p15::ExtendedGuideList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NotesMaster")]
pub struct NotesMaster {
    #[ooxml(child = "p:cSld", required)]
    pub c_sld: Option<Box<CommonSlideData>>,
    #[ooxml(child = "p:clrMap", required)]
    pub clr_map: Option<Box<a::ColorMapping>>,
    #[ooxml(child = "p:hf")]
    pub hf: Option<Box<HeaderFooter>>,
    #[ooxml(child = "p:notesStyle")]
    pub notes_style: Option<Box<a::TextListStyle>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<NotesMasterExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NotesMasterExtensionList")]
pub struct NotesMasterExtensionList {
    /// `p:CT_ExtensionListModify@mod`, which the XSD gives this list and the Open
    /// XML SDK leaves out.
    #[ooxml(attr = "mod")]
    pub mod_: Option<bool>,
    #[ooxml(child = "p:ext")]
    pub ext: Vec<NotesMasterExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NotesMasterExtension")]
pub struct NotesMasterExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p15:sldGuideLst")]
    pub sld_guide_lst: Option<Box<p15::ExtendedGuideList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
