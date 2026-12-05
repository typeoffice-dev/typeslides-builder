//! Schema types `TLTimeConditionChoiceChoice` to `TLMediaNodeAudio`.

use super::*;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TLTimeConditionChoiceChoice {
    #[ooxml(child = "p:tgtEl")]
    TgtEl(Box<TLTimeTargetElement>),
    #[ooxml(child = "p:tn")]
    Tn(Box<TLTriggerTimeNodeID>),
    #[ooxml(child = "p:rtn")]
    Rtn(Box<TLTriggerRuntimeNode>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLIterateData")]
pub struct TLIterateData {
    #[ooxml(attr = "type")]
    pub type_: Option<IterateType>,
    #[ooxml(attr = "backwards")]
    pub backwards: Option<bool>,
    #[ooxml(choice, required)]
    pub choice: Option<TLIterateDataChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(IterateType, "p:ST_IterateType", { El => "el", Wd => "wd", Lt => "lt" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLIterateIntervalTime")]
pub struct TLIterateIntervalTime {
    #[ooxml(attr = "val", required)]
    pub val: Option<TLTime>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLIterateIntervalPercentage")]
pub struct TLIterateIntervalPercentage {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TLIterateDataChoiceChoice {
    #[ooxml(child = "p:tmAbs")]
    TmAbs(Box<TLIterateIntervalTime>),
    #[ooxml(child = "p:tmPct")]
    TmPct(Box<TLIterateIntervalPercentage>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TimeNodeList")]
pub struct TimeNodeList {
    #[ooxml(choice, required)]
    pub choice: Vec<TimeNodeListChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTimeNodeSequence")]
pub struct TLTimeNodeSequence {
    #[ooxml(attr = "concurrent")]
    pub concurrent: Option<bool>,
    #[ooxml(attr = "prevAc")]
    pub prev_ac: Option<TLPreviousActionType>,
    #[ooxml(attr = "nextAc")]
    pub next_ac: Option<TLNextActionType>,
    #[ooxml(child = "p:cTn", required)]
    pub c_tn: Option<Box<TLCommonTimeNodeData>>,
    #[ooxml(child = "p:prevCondLst")]
    pub prev_cond_lst: Option<Box<TLTimeConditionList>>,
    #[ooxml(child = "p:nextCondLst")]
    pub next_cond_lst: Option<Box<TLTimeConditionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLPreviousActionType, "p:ST_TLPreviousActionType", { None => "none", SkipTimed => "skipTimed" });

typecore_ooxml::token_enum!(TLNextActionType, "p:ST_TLNextActionType", { None => "none", Seek => "seek" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTimeNodeExclusive")]
pub struct TLTimeNodeExclusive {
    #[ooxml(child = "p:cTn", required)]
    pub c_tn: Option<Box<TLCommonTimeNodeData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimateBehavior")]
pub struct TLAnimateBehavior {
    #[ooxml(attr = "by")]
    pub by: Option<String>,
    #[ooxml(attr = "from")]
    pub from: Option<String>,
    #[ooxml(attr = "to")]
    pub to: Option<String>,
    #[ooxml(attr = "calcmode")]
    pub calcmode: Option<TLAnimateBehaviorCalcMode>,
    #[ooxml(attr = "valueType")]
    pub value_type: Option<TLAnimateBehaviorValueType>,
    #[ooxml(attr = "p14:bounceEnd")]
    pub bounce_end: Option<i64>,
    #[ooxml(child = "p:cBhvr", required)]
    pub c_bhvr: Option<Box<TLCommonBehaviorData>>,
    #[ooxml(child = "p:tavLst")]
    pub tav_lst: Option<Box<TLTimeAnimateValueList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLAnimateBehaviorCalcMode, "p:ST_TLAnimateBehaviorCalcMode", { Discrete => "discrete", Lin => "lin", Fmla => "fmla" });

typecore_ooxml::token_enum!(TLAnimateBehaviorValueType, "p:ST_TLAnimateBehaviorValueType", { Str => "str", Num => "num", Clr => "clr" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLCommonBehaviorData")]
pub struct TLCommonBehaviorData {
    #[ooxml(attr = "additive")]
    pub additive: Option<TLBehaviorAdditiveType>,
    #[ooxml(attr = "accumulate")]
    pub accumulate: Option<TLBehaviorAccumulateType>,
    #[ooxml(attr = "xfrmType")]
    pub xfrm_type: Option<TLBehaviorTransformType>,
    #[ooxml(attr = "from")]
    pub from: Option<String>,
    #[ooxml(attr = "to")]
    pub to: Option<String>,
    #[ooxml(attr = "by")]
    pub by: Option<String>,
    #[ooxml(attr = "rctx")]
    pub rctx: Option<String>,
    #[ooxml(attr = "override")]
    pub override_: Option<TLBehaviorOverrideType>,
    #[ooxml(child = "p:cTn", required)]
    pub c_tn: Option<Box<TLCommonTimeNodeData>>,
    #[ooxml(child = "p:tgtEl", required)]
    pub tgt_el: Option<Box<TLTimeTargetElement>>,
    #[ooxml(child = "p:attrNameLst")]
    pub attr_name_lst: Option<Box<TLBehaviorAttributeNameList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLBehaviorAdditiveType, "p:ST_TLBehaviorAdditiveType", { Base => "base", Sum => "sum", Repl => "repl", Mult => "mult", None => "none" });

typecore_ooxml::token_enum!(TLBehaviorAccumulateType, "p:ST_TLBehaviorAccumulateType", { None => "none", Always => "always" });

typecore_ooxml::token_enum!(TLBehaviorTransformType, "p:ST_TLBehaviorTransformType", { Pt => "pt", Img => "img" });

typecore_ooxml::token_enum!(TLBehaviorOverrideType, "p:ST_TLBehaviorOverrideType", { Normal => "normal", ChildStyle => "childStyle" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLBehaviorAttributeNameList")]
pub struct TLBehaviorAttributeNameList {
    #[ooxml(child = "p:attrName", simple, required)]
    pub attr_name: Vec<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTimeAnimateValueList")]
pub struct TLTimeAnimateValueList {
    #[ooxml(child = "p:tav")]
    pub tav: Vec<TLTimeAnimateValue>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLTimeAnimateValue")]
pub struct TLTimeAnimateValue {
    #[ooxml(attr = "tm")]
    pub tm: Option<units::AnimateValueTime>,
    #[ooxml(attr = "fmla")]
    pub fmla: Option<String>,
    #[ooxml(child = "p:val")]
    pub val: Option<Box<TLAnimVariant>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimVariant")]
pub struct TLAnimVariant {
    #[ooxml(choice, required)]
    pub choice: Option<TLAnimVariantChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimVariantBooleanVal")]
pub struct TLAnimVariantBooleanVal {
    #[ooxml(attr = "val", required)]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimVariantIntegerVal")]
pub struct TLAnimVariantIntegerVal {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimVariantFloatVal")]
pub struct TLAnimVariantFloatVal {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimVariantStringVal")]
pub struct TLAnimVariantStringVal {
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TLAnimVariantChoiceChoice {
    #[ooxml(child = "p:boolVal")]
    BoolVal(Box<TLAnimVariantBooleanVal>),
    #[ooxml(child = "p:intVal")]
    IntVal(Box<TLAnimVariantIntegerVal>),
    #[ooxml(child = "p:fltVal")]
    FltVal(Box<TLAnimVariantFloatVal>),
    #[ooxml(child = "p:strVal")]
    StrVal(Box<TLAnimVariantStringVal>),
    #[ooxml(child = "p:clrVal")]
    ClrVal(Box<a::Color>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimateColorBehavior")]
pub struct TLAnimateColorBehavior {
    #[ooxml(attr = "clrSpc")]
    pub clr_spc: Option<TLAnimateColorSpace>,
    #[ooxml(attr = "dir")]
    pub dir: Option<TLAnimateColorDirection>,
    #[ooxml(child = "p:cBhvr", required)]
    pub c_bhvr: Option<Box<TLCommonBehaviorData>>,
    #[ooxml(child = "p:by")]
    pub by: Option<Box<TLByAnimateColorTransform>>,
    #[ooxml(child = "p:from")]
    pub from: Option<Box<a::Color3>>,
    #[ooxml(child = "p:to")]
    pub to: Option<Box<a::Color3>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLAnimateColorSpace, "p:ST_TLAnimateColorSpace", { Rgb => "rgb", Hsl => "hsl" });

typecore_ooxml::token_enum!(TLAnimateColorDirection, "p:ST_TLAnimateColorDirection", { Cw => "cw", Ccw => "ccw" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLByAnimateColorTransform")]
pub struct TLByAnimateColorTransform {
    #[ooxml(choice, required)]
    pub choice: Option<TLByAnimateColorTransformChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLByRgbColorTransform")]
pub struct TLByRgbColorTransform {
    #[ooxml(attr = "r", required)]
    pub r: Option<units::Percent>,
    #[ooxml(attr = "g", required)]
    pub g: Option<units::Percent>,
    #[ooxml(attr = "b", required)]
    pub b: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLByHslColorTransform")]
pub struct TLByHslColorTransform {
    #[ooxml(attr = "h", required)]
    pub h: Option<units::Angle>,
    #[ooxml(attr = "s", required)]
    pub s: Option<units::Percent>,
    #[ooxml(attr = "l", required)]
    pub l: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TLByAnimateColorTransformChoiceChoice {
    #[ooxml(child = "p:rgb")]
    Rgb(Box<TLByRgbColorTransform>),
    #[ooxml(child = "p:hsl")]
    Hsl(Box<TLByHslColorTransform>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimateEffectBehavior")]
pub struct TLAnimateEffectBehavior {
    #[ooxml(attr = "transition")]
    pub transition: Option<TLAnimateEffectTransition>,
    #[ooxml(attr = "filter")]
    pub filter: Option<String>,
    #[ooxml(attr = "prLst")]
    pub pr_lst: Option<String>,
    #[ooxml(child = "p:cBhvr", required)]
    pub c_bhvr: Option<Box<TLCommonBehaviorData>>,
    #[ooxml(child = "p:progress")]
    /// `p:CT_TLAnimVariant` as the XSD declares it; the Open XML SDK narrows
    /// `p:progress` to a float value.
    pub progress: Option<Box<TLAnimVariant>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLAnimateEffectTransition, "p:ST_TLAnimateEffectTransition", { In => "in", Out => "out", None => "none" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimateMotionBehavior")]
pub struct TLAnimateMotionBehavior {
    #[ooxml(attr = "origin")]
    pub origin: Option<TLAnimateMotionBehaviorOrigin>,
    #[ooxml(attr = "path")]
    pub path: Option<String>,
    #[ooxml(attr = "pathEditMode")]
    pub path_edit_mode: Option<TLAnimateMotionPathEditMode>,
    #[ooxml(attr = "rAng")]
    pub r_ang: Option<units::Angle>,
    #[ooxml(attr = "ptsTypes")]
    pub pts_types: Option<String>,
    #[ooxml(attr = "p14:bounceEnd")]
    pub bounce_end: Option<i64>,
    #[ooxml(child = "p:cBhvr", required)]
    pub c_bhvr: Option<Box<TLCommonBehaviorData>>,
    #[ooxml(child = "p:by")]
    pub by: Option<Box<TLPoint>>,
    #[ooxml(child = "p:from")]
    pub from: Option<Box<TLPoint>>,
    #[ooxml(child = "p:to")]
    pub to: Option<Box<TLPoint>>,
    #[ooxml(child = "p:rCtr")]
    pub r_ctr: Option<Box<TLPoint>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLAnimateMotionBehaviorOrigin, "p:ST_TLAnimateMotionBehaviorOrigin", { Parent => "parent", Layout => "layout" });

typecore_ooxml::token_enum!(TLAnimateMotionPathEditMode, "p:ST_TLAnimateMotionPathEditMode", { Relative => "relative", Fixed => "fixed" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLPoint")]
pub struct TLPoint {
    #[ooxml(attr = "x", required)]
    pub x: Option<units::Percent>,
    #[ooxml(attr = "y", required)]
    pub y: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimateRotationBehavior")]
pub struct TLAnimateRotationBehavior {
    #[ooxml(attr = "by")]
    pub by: Option<units::Angle>,
    #[ooxml(attr = "from")]
    pub from: Option<units::Angle>,
    #[ooxml(attr = "to")]
    pub to: Option<units::Angle>,
    #[ooxml(attr = "p14:bounceEnd")]
    pub bounce_end: Option<i64>,
    #[ooxml(child = "p:cBhvr", required)]
    pub c_bhvr: Option<Box<TLCommonBehaviorData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLAnimateScaleBehavior")]
pub struct TLAnimateScaleBehavior {
    #[ooxml(attr = "zoomContents")]
    pub zoom_contents: Option<bool>,
    #[ooxml(attr = "p14:bounceEnd")]
    pub bounce_end: Option<i64>,
    #[ooxml(child = "p:cBhvr", required)]
    pub c_bhvr: Option<Box<TLCommonBehaviorData>>,
    #[ooxml(child = "p:by")]
    pub by: Option<Box<TLPoint>>,
    #[ooxml(child = "p:from")]
    pub from: Option<Box<TLPoint>>,
    #[ooxml(child = "p:to")]
    pub to: Option<Box<TLPoint>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLCommandBehavior")]
pub struct TLCommandBehavior {
    #[ooxml(attr = "type")]
    pub type_: Option<TLCommandType>,
    #[ooxml(attr = "cmd")]
    pub cmd: Option<String>,
    #[ooxml(child = "p:cBhvr", required)]
    pub c_bhvr: Option<Box<TLCommonBehaviorData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(TLCommandType, "p:ST_TLCommandType", { Evt => "evt", Call => "call", Verb => "verb" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLSetBehavior")]
pub struct TLSetBehavior {
    #[ooxml(child = "p:cBhvr", required)]
    pub c_bhvr: Option<Box<TLCommonBehaviorData>>,
    #[ooxml(child = "p:to")]
    pub to: Option<Box<TLAnimVariant>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TLMediaNodeAudio")]
pub struct TLMediaNodeAudio {
    #[ooxml(attr = "isNarration")]
    pub is_narration: Option<bool>,
    #[ooxml(child = "p:cMediaNode", required)]
    pub c_media_node: Option<Box<TLCommonMediaNodeData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
