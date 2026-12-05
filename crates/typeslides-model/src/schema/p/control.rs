//! Schema types `Control` to `TLTriggerRuntimeNode2`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Control")]
pub struct Control {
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
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(child = "p:pic")]
    pub pic: Option<Box<Picture>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommonSlideDataExtensionList")]
pub struct CommonSlideDataExtensionList {
    #[ooxml(child = "p:ext")]
    pub ext: Vec<CommonSlideDataExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommonSlideDataExtension")]
pub struct CommonSlideDataExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "p14:creationId")]
    pub creation_id: Option<Box<p14::RandomId>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideTransition")]
pub struct SlideTransition {
    #[ooxml(attr = "spd")]
    pub spd: Option<TransitionSpeed>,
    #[ooxml(attr = "p14:dur")]
    pub dur: Option<String>,
    #[ooxml(attr = "advClick")]
    pub adv_click: Option<bool>,
    #[ooxml(attr = "advTm")]
    pub adv_tm: Option<String>,
    #[ooxml(choice)]
    pub choice: Option<SlideTransitionChoiceChoice>,
    #[ooxml(child = "p:sndAc")]
    pub snd_ac: Option<Box<TransitionSoundAction>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TransitionSpeed, "p:ST_TransitionSpeed", { Slow => "slow", Med => "med", Fast => "fast" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_EightDirectionTransition")]
pub struct EightDirectionTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<TransitionEightDirectionType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::union_value!(TransitionEightDirectionType, "p:ST_TransitionEightDirectionType", { token TransitionSideDirectionType(TransitionSideDirectionType), token TransitionCornerDirectionType(TransitionCornerDirectionType) });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_OptionalBlackTransition")]
pub struct OptionalBlackTransition {
    #[ooxml(attr = "thruBlk")]
    pub thru_blk: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SplitTransition")]
pub struct SplitTransition {
    #[ooxml(attr = "orient")]
    pub orient: Option<Direction>,
    #[ooxml(attr = "dir")]
    pub dir: Option<TransitionInOutDirectionType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CornerDirectionTransition")]
pub struct CornerDirectionTransition {
    #[ooxml(attr = "dir")]
    pub dir: Option<TransitionCornerDirectionType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SlideTransitionChoiceChoice {
    #[ooxml(child = "p:blinds")]
    Blinds(Box<OrientationTransition>),
    #[ooxml(child = "p:checker")]
    Checker(Box<OrientationTransition>),
    #[ooxml(child = "p:circle")]
    Circle(Box<Empty>),
    #[ooxml(child = "p:dissolve")]
    Dissolve(Box<Empty>),
    #[ooxml(child = "p:comb")]
    Comb(Box<OrientationTransition>),
    #[ooxml(child = "p:cover")]
    Cover(Box<EightDirectionTransition>),
    #[ooxml(child = "p:cut")]
    Cut(Box<OptionalBlackTransition>),
    #[ooxml(child = "p:diamond")]
    Diamond(Box<Empty>),
    #[ooxml(child = "p:fade")]
    Fade(Box<OptionalBlackTransition>),
    #[ooxml(child = "p:newsflash")]
    Newsflash(Box<Empty>),
    #[ooxml(child = "p:plus")]
    Plus(Box<Empty>),
    #[ooxml(child = "p:pull")]
    Pull(Box<EightDirectionTransition>),
    #[ooxml(child = "p:push")]
    Push(Box<SideDirectionTransition>),
    #[ooxml(child = "p:random")]
    Random(Box<Empty>),
    #[ooxml(child = "p:randomBar")]
    RandomBar(Box<OrientationTransition>),
    #[ooxml(child = "p:split")]
    Split(Box<SplitTransition>),
    #[ooxml(child = "p:strips")]
    Strips(Box<CornerDirectionTransition>),
    #[ooxml(child = "p:wedge")]
    Wedge(Box<Empty>),
    #[ooxml(child = "p:wheel")]
    Wheel(Box<WheelTransition>),
    #[ooxml(child = "p:wipe")]
    Wipe(Box<SideDirectionTransition>),
    #[ooxml(child = "p:zoom")]
    Zoom(Box<InOutTransition>),
    #[ooxml(child = "p14:flash")]
    Flash(Box<Empty>),
    #[ooxml(child = "p14:vortex")]
    Vortex(Box<SideDirectionTransition>),
    #[ooxml(child = "p14:switch")]
    Switch(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:flip")]
    Flip(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:ripple")]
    Ripple(Box<p14::RippleTransition>),
    #[ooxml(child = "p14:glitter")]
    Glitter(Box<p14::GlitterTransition>),
    #[ooxml(child = "p14:honeycomb")]
    Honeycomb(Box<Empty>),
    #[ooxml(child = "p14:prism")]
    Prism(Box<p14::PrismTransition>),
    #[ooxml(child = "p14:doors")]
    Doors(Box<OrientationTransition>),
    #[ooxml(child = "p14:window")]
    Window(Box<OrientationTransition>),
    #[ooxml(child = "p14:shred")]
    Shred(Box<p14::ShredTransition>),
    #[ooxml(child = "p14:ferris")]
    Ferris(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:flythrough")]
    Flythrough(Box<p14::FlyThroughTransition>),
    #[ooxml(child = "p14:warp")]
    Warp(Box<InOutTransition>),
    #[ooxml(child = "p14:gallery")]
    Gallery(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:conveyor")]
    Conveyor(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:pan")]
    Pan(Box<SideDirectionTransition>),
    #[ooxml(child = "p14:reveal")]
    Reveal(Box<p14::RevealTransition>),
    #[ooxml(child = "p14:wheelReverse")]
    WheelReverse(Box<WheelTransition>),
    #[ooxml(child = "p15:prstTrans")]
    PrstTrans(Box<p15::PresetTransition>),
    #[ooxml(child = "p159:morph")]
    Morph(Box<p159::MorphTransition>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TransitionSoundAction")]
pub struct TransitionSoundAction {
    #[ooxml(choice, required)]
    pub choice: Option<TransitionSoundActionChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TransitionStartSoundAction")]
pub struct TransitionStartSoundAction {
    #[ooxml(attr = "loop")]
    pub loop_: Option<bool>,
    #[ooxml(child = "p:snd", required)]
    pub snd: Option<Box<a::EmbeddedWAVAudioFile>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TransitionSoundActionChoiceChoice {
    #[ooxml(child = "p:stSnd")]
    StSnd(Box<TransitionStartSoundAction>),
    #[ooxml(child = "p:endSnd")]
    EndSnd(Box<Empty>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideTiming")]
pub struct SlideTiming {
    /// `p:CT_TimeNodeList` as the XSD declares it; the Open XML SDK narrows the
    /// root list to a single `p:par`.
    #[ooxml(child = "p:tnLst")]
    pub tn_lst: Option<Box<TimeNodeList>>,
    #[ooxml(child = "p:bldLst")]
    pub bld_lst: Option<Box<BuildList>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTimeNodeParallel")]
pub struct TLTimeNodeParallel {
    #[ooxml(child = "p:cTn", required)]
    pub c_tn: Option<Box<TLCommonTimeNodeData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLCommonTimeNodeData")]
pub struct TLCommonTimeNodeData {
    #[ooxml(attr = "id")]
    pub id: Option<i64>,
    #[ooxml(attr = "presetID")]
    pub preset_id: Option<i64>,
    #[ooxml(attr = "presetClass")]
    pub preset_class: Option<TLTimeNodePresetClassType>,
    #[ooxml(attr = "presetSubtype")]
    pub preset_subtype: Option<i64>,
    #[ooxml(attr = "dur")]
    pub dur: Option<TLTime>,
    #[ooxml(attr = "repeatCount")]
    pub repeat_count: Option<TLTime>,
    #[ooxml(attr = "repeatDur")]
    pub repeat_dur: Option<TLTime>,
    #[ooxml(attr = "spd")]
    pub spd: Option<units::Percent>,
    #[ooxml(attr = "accel")]
    pub accel: Option<units::Percent>,
    #[ooxml(attr = "decel")]
    pub decel: Option<units::Percent>,
    #[ooxml(attr = "autoRev")]
    pub auto_rev: Option<bool>,
    #[ooxml(attr = "restart")]
    pub restart: Option<TLTimeNodeRestartType>,
    #[ooxml(attr = "fill")]
    pub fill: Option<TLTimeNodeFillType>,
    #[ooxml(attr = "syncBehavior")]
    pub sync_behavior: Option<TLTimeNodeSyncType>,
    #[ooxml(attr = "tmFilter")]
    pub tm_filter: Option<String>,
    #[ooxml(attr = "evtFilter")]
    pub evt_filter: Option<String>,
    #[ooxml(attr = "display")]
    pub display: Option<bool>,
    #[ooxml(attr = "masterRel")]
    pub master_rel: Option<TLTimeNodeMasterRelation>,
    #[ooxml(attr = "bldLvl")]
    pub bld_lvl: Option<i64>,
    #[ooxml(attr = "grpId")]
    pub grp_id: Option<i64>,
    #[ooxml(attr = "afterEffect")]
    pub after_effect: Option<bool>,
    #[ooxml(attr = "nodeType")]
    pub node_type: Option<TLTimeNodeType>,
    #[ooxml(attr = "nodePh")]
    pub node_ph: Option<bool>,
    #[ooxml(attr = "p14:presetBounceEnd")]
    pub preset_bounce_end: Option<i64>,
    #[ooxml(child = "p:stCondLst")]
    pub st_cond_lst: Option<Box<TLTimeConditionList>>,
    #[ooxml(child = "p:endCondLst")]
    pub end_cond_lst: Option<Box<TLTimeConditionList>>,
    #[ooxml(child = "p:endSync")]
    pub end_sync: Option<Box<TLTimeCondition>>,
    #[ooxml(child = "p:iterate")]
    pub iterate: Option<Box<TLIterateData>>,
    #[ooxml(child = "p:childTnLst")]
    pub child_tn_lst: Option<Box<TimeNodeList>>,
    #[ooxml(child = "p:subTnLst")]
    pub sub_tn_lst: Option<Box<TimeNodeList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLTimeNodePresetClassType, "p:ST_TLTimeNodePresetClassType", { Entr => "entr", Exit => "exit", Emph => "emph", Path => "path", Verb => "verb", Mediacall => "mediacall" });

typecore_ooxml::token_enum!(TLTimeIndefinite, "p:ST_TLTimeIndefinite", { Indefinite => "indefinite" });

typecore_ooxml::union_value!(TLTime, "p:ST_TLTime", { value Integer(i64), token TLTimeIndefinite(TLTimeIndefinite) });

typecore_ooxml::token_enum!(TLTimeNodeRestartType, "p:ST_TLTimeNodeRestartType", { Always => "always", WhenNotActive => "whenNotActive", Never => "never" });

typecore_ooxml::token_enum!(TLTimeNodeFillType, "p:ST_TLTimeNodeFillType", { Remove => "remove", Freeze => "freeze", Hold => "hold", Transition => "transition" });

typecore_ooxml::token_enum!(TLTimeNodeSyncType, "p:ST_TLTimeNodeSyncType", { CanSlip => "canSlip", Locked => "locked" });

typecore_ooxml::token_enum!(TLTimeNodeMasterRelation, "p:ST_TLTimeNodeMasterRelation", { SameClick => "sameClick", LastClick => "lastClick", NextClick => "nextClick" });

typecore_ooxml::token_enum!(TLTimeNodeType, "p:ST_TLTimeNodeType", { ClickEffect => "clickEffect", WithEffect => "withEffect", AfterEffect => "afterEffect", MainSeq => "mainSeq", InteractiveSeq => "interactiveSeq", ClickPar => "clickPar", WithGroup => "withGroup", AfterGroup => "afterGroup", TmRoot => "tmRoot" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTimeConditionList")]
pub struct TLTimeConditionList {
    #[ooxml(child = "p:cond", required)]
    pub cond: Vec<TLTimeCondition>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTimeCondition")]
pub struct TLTimeCondition {
    #[ooxml(attr = "evt")]
    pub evt: Option<TLTriggerEvent>,
    #[ooxml(attr = "delay")]
    pub delay: Option<TLTime>,
    #[ooxml(choice)]
    pub choice: Option<TLTimeConditionChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTimeTargetElement")]
pub struct TLTimeTargetElement {
    #[ooxml(choice, required)]
    pub choice: Option<TLTimeTargetElementChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLShapeTargetElement")]
pub struct TLShapeTargetElement {
    #[ooxml(attr = "spid", required)]
    pub spid: Option<String>,
    #[ooxml(choice)]
    pub choice: Option<TLShapeTargetElementChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLSubShapeId")]
pub struct TLSubShapeId {
    #[ooxml(attr = "spid", required)]
    pub spid: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLOleChartTargetElement")]
pub struct TLOleChartTargetElement {
    #[ooxml(attr = "type", required)]
    pub type_: Option<TLChartSubelementType>,
    #[ooxml(attr = "lvl")]
    pub lvl: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLChartSubelementType, "p:ST_TLChartSubelementType", { GridLegend => "gridLegend", Series => "series", Category => "category", PtInSeries => "ptInSeries", PtInCategory => "ptInCategory" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTextTargetElement")]
pub struct TLTextTargetElement {
    #[ooxml(choice)]
    pub choice: Option<TLTextTargetElementChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TLTextTargetElementChoiceChoice {
    #[ooxml(child = "p:charRg")]
    CharRg(Box<IndexRange>),
    #[ooxml(child = "p:pRg")]
    PRg(Box<IndexRange>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TLShapeTargetElementChoiceChoice {
    #[ooxml(child = "p:bg")]
    Bg(Box<Empty>),
    #[ooxml(child = "p:subSp")]
    SubSp(Box<TLSubShapeId>),
    #[ooxml(child = "p:oleChartEl")]
    OleChartEl(Box<TLOleChartTargetElement>),
    #[ooxml(child = "p:txEl")]
    TxEl(Box<TLTextTargetElement>),
    #[ooxml(child = "p:graphicEl")]
    GraphicEl(Box<a::AnimationElementChoice>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TLTimeTargetElementChoiceChoice {
    #[ooxml(child = "p:sldTgt")]
    SldTgt(Box<Empty>),
    #[ooxml(child = "p:sndTgt")]
    SndTgt(Box<a::EmbeddedWAVAudioFile>),
    #[ooxml(child = "p:spTgt")]
    SpTgt(Box<TLShapeTargetElement>),
    #[ooxml(child = "p:inkTgt")]
    InkTgt(Box<TLSubShapeId>),
    #[ooxml(child = "p14:bmkTgt")]
    BmkTgt(Box<p14::MediaBookmarkTarget>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTriggerTimeNodeID")]
pub struct TLTriggerTimeNodeID {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTriggerRuntimeNode")]
pub struct TLTriggerRuntimeNode {
    #[ooxml(attr = "val", required)]
    pub val: Option<TLTriggerRuntimeNode2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLTriggerRuntimeNode2, "p:ST_TLTriggerRuntimeNode", { First => "first", Last => "last", All => "all" });
