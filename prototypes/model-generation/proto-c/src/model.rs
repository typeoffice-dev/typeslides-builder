// Generated once by xsdgen.py in semantic mode, then owned and edited by hand.
#![allow(clippy::all, dead_code)]

use ooxml_derive::Ooxml;
use ooxml_runtime::Unknown;
#[allow(unused_imports)]
use ooxml_runtime::value as units;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GeomGuide")]
pub struct GeomGuide {
    #[ooxml(attr = "name")]
    pub name: String,
    #[ooxml(attr = "fmla")]
    pub fmla: String,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GeomGuideList")]
pub struct GeomGuideList {
    #[ooxml(child = "a:gd")]
    pub gd: Vec<GeomGuide>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PresetTextShape")]
pub struct PresetTextShape {
    #[ooxml(child = "a:avLst")]
    pub av_lst: Option<GeomGuideList>,
    #[ooxml(attr = "prst")]
    pub prst: TextShapeType,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextNoAutofit")]
pub struct TextNoAutofit {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextNormalAutofit")]
pub struct TextNormalAutofit {
    #[ooxml(attr = "fontScale")]
    pub font_scale: Option<units::Percent>,
    #[ooxml(attr = "lnSpcReduction")]
    pub ln_spc_reduction: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextShapeAutofit")]
pub struct TextShapeAutofit {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextBodyPropertiesChoice {
    #[ooxml(child = "a:noAutofit")]
    NoAutofit(Box<TextNoAutofit>),
    #[ooxml(child = "a:normAutofit")]
    NormAutofit(Box<TextNormalAutofit>),
    #[ooxml(child = "a:spAutoFit")]
    SpAutoFit(Box<TextShapeAutofit>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SphereCoords")]
pub struct SphereCoords {
    #[ooxml(attr = "lat")]
    pub lat: units::Angle,
    #[ooxml(attr = "lon")]
    pub lon: units::Angle,
    #[ooxml(attr = "rev")]
    pub rev: units::Angle,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Camera")]
pub struct Camera {
    #[ooxml(child = "a:rot")]
    pub rot: Option<SphereCoords>,
    #[ooxml(attr = "prst")]
    pub prst: PresetCameraType,
    #[ooxml(attr = "fov")]
    pub fov: Option<units::Angle>,
    #[ooxml(attr = "zoom")]
    pub zoom: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LightRig")]
pub struct LightRig {
    #[ooxml(child = "a:rot")]
    pub rot: Option<SphereCoords>,
    #[ooxml(attr = "rig")]
    pub rig: LightRigType,
    #[ooxml(attr = "dir")]
    pub dir: LightRigDirection,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Point3D")]
pub struct Point3D {
    #[ooxml(attr = "x")]
    pub x: units::Emu,
    #[ooxml(attr = "y")]
    pub y: units::Emu,
    #[ooxml(attr = "z")]
    pub z: units::Emu,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Vector3D")]
pub struct Vector3D {
    #[ooxml(attr = "dx")]
    pub dx: units::Emu,
    #[ooxml(attr = "dy")]
    pub dy: units::Emu,
    #[ooxml(attr = "dz")]
    pub dz: units::Emu,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_OfficeArtExtension")]
pub struct OfficeArtExtension {
    #[ooxml(attr = "uri")]
    pub uri: String,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_OfficeArtExtensionList")]
pub struct OfficeArtExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<OfficeArtExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Backdrop")]
pub struct Backdrop {
    #[ooxml(child = "a:anchor")]
    pub anchor: Point3D,
    #[ooxml(child = "a:norm")]
    pub norm: Vector3D,
    #[ooxml(child = "a:up")]
    pub up: Vector3D,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Scene3D")]
pub struct Scene3D {
    #[ooxml(child = "a:camera")]
    pub camera: Camera,
    #[ooxml(child = "a:lightRig")]
    pub light_rig: LightRig,
    #[ooxml(child = "a:backdrop")]
    pub backdrop: Option<Backdrop>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Bevel")]
pub struct Bevel {
    #[ooxml(attr = "w")]
    pub w: Option<units::Emu>,
    #[ooxml(attr = "h")]
    pub h: Option<units::Emu>,
    #[ooxml(attr = "prst")]
    pub prst: Option<BevelPresetType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PositiveFixedPercentage")]
pub struct PositiveFixedPercentage {
    #[ooxml(attr = "val")]
    pub val: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ComplementTransform")]
pub struct ComplementTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_InverseTransform")]
pub struct InverseTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GrayscaleTransform")]
pub struct GrayscaleTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FixedPercentage")]
pub struct FixedPercentage {
    #[ooxml(attr = "val")]
    pub val: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PositivePercentage")]
pub struct PositivePercentage {
    #[ooxml(attr = "val")]
    pub val: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PositiveFixedAngle")]
pub struct PositiveFixedAngle {
    #[ooxml(attr = "val")]
    pub val: units::Angle,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Angle")]
pub struct Angle {
    #[ooxml(attr = "val")]
    pub val: units::Angle,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Percentage")]
pub struct Percentage {
    #[ooxml(attr = "val")]
    pub val: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GammaTransform")]
pub struct GammaTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_InverseGammaTransform")]
pub struct InverseGammaTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ScRgbColorChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ScRgbColor")]
pub struct ScRgbColor {
    #[ooxml(choice)]
    pub sc_rgb_color: Vec<ScRgbColorChoice>,
    #[ooxml(attr = "r")]
    pub r: units::Percent,
    #[ooxml(attr = "g")]
    pub g: units::Percent,
    #[ooxml(attr = "b")]
    pub b: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SRgbColorChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SRgbColor")]
pub struct SRgbColor {
    #[ooxml(choice)]
    pub s_rgb_color: Vec<SRgbColorChoice>,
    #[ooxml(attr = "val")]
    pub val: String,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum HslColorChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_HslColor")]
pub struct HslColor {
    #[ooxml(choice)]
    pub hsl_color: Vec<HslColorChoice>,
    #[ooxml(attr = "hue")]
    pub hue: units::Angle,
    #[ooxml(attr = "sat")]
    pub sat: units::Percent,
    #[ooxml(attr = "lum")]
    pub lum: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SystemColorChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SystemColor")]
pub struct SystemColor {
    #[ooxml(choice)]
    pub system_color: Vec<SystemColorChoice>,
    #[ooxml(attr = "val")]
    pub val: SystemColorVal,
    #[ooxml(attr = "lastClr")]
    pub last_clr: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SchemeColorChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SchemeColor")]
pub struct SchemeColor {
    #[ooxml(choice)]
    pub scheme_color: Vec<SchemeColorChoice>,
    #[ooxml(attr = "val")]
    pub val: SchemeColorVal,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum PresetColorChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PresetColor")]
pub struct PresetColor {
    #[ooxml(choice)]
    pub preset_color: Vec<PresetColorChoice>,
    #[ooxml(attr = "val")]
    pub val: PresetColorVal,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Color")]
pub struct Color {
    #[ooxml(choice)]
    pub color: ColorChoice,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Shape3D")]
pub struct Shape3D {
    #[ooxml(child = "a:bevelT")]
    pub bevel_t: Option<Bevel>,
    #[ooxml(child = "a:bevelB")]
    pub bevel_b: Option<Bevel>,
    #[ooxml(child = "a:extrusionClr")]
    pub extrusion_clr: Option<Color>,
    #[ooxml(child = "a:contourClr")]
    pub contour_clr: Option<Color>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(attr = "z")]
    pub z: Option<units::Emu>,
    #[ooxml(attr = "extrusionH")]
    pub extrusion_h: Option<units::Emu>,
    #[ooxml(attr = "contourW")]
    pub contour_w: Option<units::Emu>,
    #[ooxml(attr = "prstMaterial")]
    pub prst_material: Option<PresetMaterialType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FlatText")]
pub struct FlatText {
    #[ooxml(attr = "z")]
    pub z: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextBodyPropertiesChoice2 {
    #[ooxml(child = "a:sp3d")]
    Sp3d(Box<Shape3D>),
    #[ooxml(child = "a:flatTx")]
    FlatTx(Box<FlatText>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBodyProperties")]
pub struct TextBodyProperties {
    #[ooxml(child = "a:prstTxWarp")]
    pub prst_tx_warp: Option<PresetTextShape>,
    #[ooxml(choice)]
    pub text_body_properties: Option<TextBodyPropertiesChoice>,
    #[ooxml(child = "a:scene3d")]
    pub scene3d: Option<Scene3D>,
    #[ooxml(choice)]
    pub text_body_properties_choice2: Option<TextBodyPropertiesChoice2>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(attr = "rot")]
    pub rotation: Option<units::Angle>,
    #[ooxml(attr = "spcFirstLastPara")]
    pub spc_first_last_para: Option<bool>,
    #[ooxml(attr = "vertOverflow")]
    pub vertical_overflow: Option<TextVertOverflowType>,
    #[ooxml(attr = "horzOverflow")]
    pub horizontal_overflow: Option<TextHorzOverflowType>,
    #[ooxml(attr = "vert")]
    pub vertical: Option<TextVerticalType>,
    #[ooxml(attr = "wrap")]
    pub wrap: Option<TextWrappingType>,
    #[ooxml(attr = "lIns")]
    pub inset_left: Option<units::Emu>,
    #[ooxml(attr = "tIns")]
    pub inset_top: Option<units::Emu>,
    #[ooxml(attr = "rIns")]
    pub inset_right: Option<units::Emu>,
    #[ooxml(attr = "bIns")]
    pub inset_bottom: Option<units::Emu>,
    #[ooxml(attr = "numCol")]
    pub column_count: Option<i64>,
    #[ooxml(attr = "spcCol")]
    pub column_spacing: Option<units::Emu>,
    #[ooxml(attr = "rtlCol")]
    pub columns_right_to_left: Option<bool>,
    #[ooxml(attr = "fromWordArt")]
    pub from_word_art: Option<bool>,
    #[ooxml(attr = "anchor")]
    pub anchor: Option<TextAnchoringType>,
    #[ooxml(attr = "anchorCtr")]
    pub anchor_ctr: Option<bool>,
    #[ooxml(attr = "forceAA")]
    pub force_aa: Option<bool>,
    #[ooxml(attr = "upright")]
    pub upright: Option<bool>,
    #[ooxml(attr = "compatLnSpc")]
    pub compat_ln_spc: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextSpacingPercent")]
pub struct TextSpacingPercent {
    #[ooxml(attr = "val")]
    pub val: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextSpacingPoint")]
pub struct TextSpacingPoint {
    #[ooxml(attr = "val")]
    pub val: units::Emu,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextSpacingChoice {
    #[ooxml(child = "a:spcPct")]
    SpcPct(Box<TextSpacingPercent>),
    #[ooxml(child = "a:spcPts")]
    SpcPts(Box<TextSpacingPoint>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextSpacing")]
pub struct TextSpacing {
    #[ooxml(choice)]
    pub text_spacing: TextSpacingChoice,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletColorFollowText")]
pub struct TextBulletColorFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphPropertiesChoice {
    #[ooxml(child = "a:buClrTx")]
    BuClrTx(Box<TextBulletColorFollowText>),
    #[ooxml(child = "a:buClr")]
    BuClr(Box<Color>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletSizeFollowText")]
pub struct TextBulletSizeFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletSizePercent")]
pub struct TextBulletSizePercent {
    #[ooxml(attr = "val")]
    pub val: String,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletSizePoint")]
pub struct TextBulletSizePoint {
    #[ooxml(attr = "val")]
    pub val: units::FontSize,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphPropertiesChoice2 {
    #[ooxml(child = "a:buSzTx")]
    BuSzTx(Box<TextBulletSizeFollowText>),
    #[ooxml(child = "a:buSzPct")]
    BuSzPct(Box<TextBulletSizePercent>),
    #[ooxml(child = "a:buSzPts")]
    BuSzPts(Box<TextBulletSizePoint>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletTypefaceFollowText")]
pub struct TextBulletTypefaceFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextFont")]
pub struct TextFont {
    #[ooxml(attr = "typeface")]
    pub typeface: String,
    #[ooxml(attr = "panose")]
    pub panose: Option<String>,
    #[ooxml(attr = "pitchFamily")]
    pub pitch_family: Option<PitchFamily>,
    #[ooxml(attr = "charset")]
    pub charset: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphPropertiesChoice3 {
    #[ooxml(child = "a:buFontTx")]
    BuFontTx(Box<TextBulletTypefaceFollowText>),
    #[ooxml(child = "a:buFont")]
    BuFont(Box<TextFont>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextNoBullet")]
pub struct TextNoBullet {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextAutonumberBullet")]
pub struct TextAutonumberBullet {
    #[ooxml(attr = "type")]
    pub type_: TextAutonumberScheme,
    #[ooxml(attr = "startAt")]
    pub start_at: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextCharBullet")]
pub struct TextCharBullet {
    #[ooxml(attr = "char")]
    pub char: String,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaBiLevelEffect")]
pub struct AlphaBiLevelEffect {
    #[ooxml(attr = "thresh")]
    pub thresh: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaCeilingEffect")]
pub struct AlphaCeilingEffect {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaFloorEffect")]
pub struct AlphaFloorEffect {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum AlphaInverseEffectChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaInverseEffect")]
pub struct AlphaInverseEffect {
    #[ooxml(choice)]
    pub alpha_inverse_effect: Option<AlphaInverseEffectChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EffectReference")]
pub struct EffectReference {
    #[ooxml(attr = "ref")]
    pub ref_: String,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaModulateFixedEffect")]
pub struct AlphaModulateFixedEffect {
    #[ooxml(attr = "amt")]
    pub amt: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaOutsetEffect")]
pub struct AlphaOutsetEffect {
    #[ooxml(attr = "rad")]
    pub rad: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaReplaceEffect")]
pub struct AlphaReplaceEffect {
    #[ooxml(attr = "a")]
    pub a: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BiLevelEffect")]
pub struct BiLevelEffect {
    #[ooxml(attr = "thresh")]
    pub thresh: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BlendEffect")]
pub struct BlendEffect {
    #[ooxml(child = "a:cont")]
    pub cont: EffectContainer,
    #[ooxml(attr = "blend")]
    pub blend: BlendMode,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BlurEffect")]
pub struct BlurEffect {
    #[ooxml(attr = "rad")]
    pub rad: Option<units::Emu>,
    #[ooxml(attr = "grow")]
    pub grow: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ColorChangeEffect")]
pub struct ColorChangeEffect {
    #[ooxml(child = "a:clrFrom")]
    pub clr_from: Color,
    #[ooxml(child = "a:clrTo")]
    pub clr_to: Color,
    #[ooxml(attr = "useA")]
    pub use_a: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorReplaceEffectChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ColorReplaceEffect")]
pub struct ColorReplaceEffect {
    #[ooxml(choice)]
    pub color_replace_effect: ColorReplaceEffectChoice,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum DuotoneEffectChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_DuotoneEffect")]
pub struct DuotoneEffect {
    #[ooxml(choice)]
    pub duotone_effect: Vec<DuotoneEffectChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NoFillProperties")]
pub struct NoFillProperties {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SolidColorFillPropertiesChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SolidColorFillProperties")]
pub struct SolidColorFillProperties {
    #[ooxml(choice)]
    pub solid_color_fill_properties: Option<SolidColorFillPropertiesChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GradientStopChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GradientStop")]
pub struct GradientStop {
    #[ooxml(choice)]
    pub gradient_stop: GradientStopChoice,
    #[ooxml(attr = "pos")]
    pub pos: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GradientStopList")]
pub struct GradientStopList {
    #[ooxml(child = "a:gs")]
    pub gs: Vec<GradientStop>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LinearShadeProperties")]
pub struct LinearShadeProperties {
    #[ooxml(attr = "ang")]
    pub ang: Option<units::Angle>,
    #[ooxml(attr = "scaled")]
    pub scaled: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_RelativeRect")]
pub struct RelativeRect {
    #[ooxml(attr = "l")]
    pub l: Option<units::Percent>,
    #[ooxml(attr = "t")]
    pub t: Option<units::Percent>,
    #[ooxml(attr = "r")]
    pub r: Option<units::Percent>,
    #[ooxml(attr = "b")]
    pub b: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PathShadeProperties")]
pub struct PathShadeProperties {
    #[ooxml(child = "a:fillToRect")]
    pub fill_to_rect: Option<RelativeRect>,
    #[ooxml(attr = "path")]
    pub path: Option<PathShadeType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GradientFillPropertiesChoice {
    #[ooxml(child = "a:lin")]
    Lin(Box<LinearShadeProperties>),
    #[ooxml(child = "a:path")]
    Path(Box<PathShadeProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GradientFillProperties")]
pub struct GradientFillProperties {
    #[ooxml(child = "a:gsLst")]
    pub gs_lst: Option<GradientStopList>,
    #[ooxml(choice)]
    pub gradient_fill_properties: Option<GradientFillPropertiesChoice>,
    #[ooxml(child = "a:tileRect")]
    pub tile_rect: Option<RelativeRect>,
    #[ooxml(attr = "flip")]
    pub flip: Option<TileFlipMode>,
    #[ooxml(attr = "rotWithShape")]
    pub rot_with_shape: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TileInfoProperties")]
pub struct TileInfoProperties {
    #[ooxml(attr = "tx")]
    pub tx: Option<units::Emu>,
    #[ooxml(attr = "ty")]
    pub ty: Option<units::Emu>,
    #[ooxml(attr = "sx")]
    pub sx: Option<units::Percent>,
    #[ooxml(attr = "sy")]
    pub sy: Option<units::Percent>,
    #[ooxml(attr = "flip")]
    pub flip: Option<TileFlipMode>,
    #[ooxml(attr = "algn")]
    pub algn: Option<RectAlignment>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_StretchInfoProperties")]
pub struct StretchInfoProperties {
    #[ooxml(child = "a:fillRect")]
    pub fill_rect: Option<RelativeRect>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BlipFillPropertiesChoice {
    #[ooxml(child = "a:tile")]
    Tile(Box<TileInfoProperties>),
    #[ooxml(child = "a:stretch")]
    Stretch(Box<StretchInfoProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BlipFillProperties")]
pub struct BlipFillProperties {
    #[ooxml(child = "a:blip")]
    pub blip: Option<Blip>,
    #[ooxml(child = "a:srcRect")]
    pub src_rect: Option<RelativeRect>,
    #[ooxml(choice)]
    pub blip_fill_properties: Option<BlipFillPropertiesChoice>,
    #[ooxml(attr = "dpi")]
    pub dpi: Option<i64>,
    #[ooxml(attr = "rotWithShape")]
    pub rot_with_shape: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PatternFillProperties")]
pub struct PatternFillProperties {
    #[ooxml(child = "a:fgClr")]
    pub fg_clr: Option<Color>,
    #[ooxml(child = "a:bgClr")]
    pub bg_clr: Option<Color>,
    #[ooxml(attr = "prst")]
    pub prst: Option<PresetPatternVal>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GroupFillProperties")]
pub struct GroupFillProperties {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FillEffectChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:blipFill")]
    BlipFill(Box<BlipFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<GroupFillProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FillEffect")]
pub struct FillEffect {
    #[ooxml(choice)]
    pub fill_effect: FillEffectChoice,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FillOverlayEffectChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:blipFill")]
    BlipFill(Box<BlipFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<GroupFillProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FillOverlayEffect")]
pub struct FillOverlayEffect {
    #[ooxml(choice)]
    pub fill_overlay_effect: FillOverlayEffectChoice,
    #[ooxml(attr = "blend")]
    pub blend: BlendMode,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GlowEffectChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GlowEffect")]
pub struct GlowEffect {
    #[ooxml(choice)]
    pub glow_effect: GlowEffectChoice,
    #[ooxml(attr = "rad")]
    pub rad: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GrayscaleEffect")]
pub struct GrayscaleEffect {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_HSLEffect")]
pub struct HSLEffect {
    #[ooxml(attr = "hue")]
    pub hue: Option<units::Angle>,
    #[ooxml(attr = "sat")]
    pub sat: Option<units::Percent>,
    #[ooxml(attr = "lum")]
    pub lum: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum InnerShadowEffectChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_InnerShadowEffect")]
pub struct InnerShadowEffect {
    #[ooxml(choice)]
    pub inner_shadow_effect: InnerShadowEffectChoice,
    #[ooxml(attr = "blurRad")]
    pub blur_rad: Option<units::Emu>,
    #[ooxml(attr = "dist")]
    pub dist: Option<units::Emu>,
    #[ooxml(attr = "dir")]
    pub dir: Option<units::Angle>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LuminanceEffect")]
pub struct LuminanceEffect {
    #[ooxml(attr = "bright")]
    pub bright: Option<units::Percent>,
    #[ooxml(attr = "contrast")]
    pub contrast: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum OuterShadowEffectChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_OuterShadowEffect")]
pub struct OuterShadowEffect {
    #[ooxml(choice)]
    pub outer_shadow_effect: OuterShadowEffectChoice,
    #[ooxml(attr = "blurRad")]
    pub blur_rad: Option<units::Emu>,
    #[ooxml(attr = "dist")]
    pub dist: Option<units::Emu>,
    #[ooxml(attr = "dir")]
    pub dir: Option<units::Angle>,
    #[ooxml(attr = "sx")]
    pub sx: Option<units::Percent>,
    #[ooxml(attr = "sy")]
    pub sy: Option<units::Percent>,
    #[ooxml(attr = "kx")]
    pub kx: Option<units::Angle>,
    #[ooxml(attr = "ky")]
    pub ky: Option<units::Angle>,
    #[ooxml(attr = "algn")]
    pub algn: Option<RectAlignment>,
    #[ooxml(attr = "rotWithShape")]
    pub rot_with_shape: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum PresetShadowEffectChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PresetShadowEffect")]
pub struct PresetShadowEffect {
    #[ooxml(choice)]
    pub preset_shadow_effect: PresetShadowEffectChoice,
    #[ooxml(attr = "prst")]
    pub prst: PresetShadowVal,
    #[ooxml(attr = "dist")]
    pub dist: Option<units::Emu>,
    #[ooxml(attr = "dir")]
    pub dir: Option<units::Angle>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ReflectionEffect")]
pub struct ReflectionEffect {
    #[ooxml(attr = "blurRad")]
    pub blur_rad: Option<units::Emu>,
    #[ooxml(attr = "stA")]
    pub st_a: Option<units::Percent>,
    #[ooxml(attr = "stPos")]
    pub st_pos: Option<units::Percent>,
    #[ooxml(attr = "endA")]
    pub end_a: Option<units::Percent>,
    #[ooxml(attr = "endPos")]
    pub end_pos: Option<units::Percent>,
    #[ooxml(attr = "dist")]
    pub dist: Option<units::Emu>,
    #[ooxml(attr = "dir")]
    pub dir: Option<units::Angle>,
    #[ooxml(attr = "fadeDir")]
    pub fade_dir: Option<units::Angle>,
    #[ooxml(attr = "sx")]
    pub sx: Option<units::Percent>,
    #[ooxml(attr = "sy")]
    pub sy: Option<units::Percent>,
    #[ooxml(attr = "kx")]
    pub kx: Option<units::Angle>,
    #[ooxml(attr = "ky")]
    pub ky: Option<units::Angle>,
    #[ooxml(attr = "algn")]
    pub algn: Option<RectAlignment>,
    #[ooxml(attr = "rotWithShape")]
    pub rot_with_shape: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_RelativeOffsetEffect")]
pub struct RelativeOffsetEffect {
    #[ooxml(attr = "tx")]
    pub tx: Option<units::Percent>,
    #[ooxml(attr = "ty")]
    pub ty: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SoftEdgesEffect")]
pub struct SoftEdgesEffect {
    #[ooxml(attr = "rad")]
    pub rad: units::Emu,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TintEffect")]
pub struct TintEffect {
    #[ooxml(attr = "hue")]
    pub hue: Option<units::Angle>,
    #[ooxml(attr = "amt")]
    pub amt: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TransformEffect")]
pub struct TransformEffect {
    #[ooxml(attr = "sx")]
    pub sx: Option<units::Percent>,
    #[ooxml(attr = "sy")]
    pub sy: Option<units::Percent>,
    #[ooxml(attr = "kx")]
    pub kx: Option<units::Angle>,
    #[ooxml(attr = "ky")]
    pub ky: Option<units::Angle>,
    #[ooxml(attr = "tx")]
    pub tx: Option<units::Emu>,
    #[ooxml(attr = "ty")]
    pub ty: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum EffectContainerChoice {
    #[ooxml(child = "a:cont")]
    Cont(Box<EffectContainer>),
    #[ooxml(child = "a:effect")]
    Effect(Box<EffectReference>),
    #[ooxml(child = "a:alphaBiLevel")]
    AlphaBiLevel(Box<AlphaBiLevelEffect>),
    #[ooxml(child = "a:alphaCeiling")]
    AlphaCeiling(Box<AlphaCeilingEffect>),
    #[ooxml(child = "a:alphaFloor")]
    AlphaFloor(Box<AlphaFloorEffect>),
    #[ooxml(child = "a:alphaInv")]
    AlphaInv(Box<AlphaInverseEffect>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<AlphaModulateEffect>),
    #[ooxml(child = "a:alphaModFix")]
    AlphaModFix(Box<AlphaModulateFixedEffect>),
    #[ooxml(child = "a:alphaOutset")]
    AlphaOutset(Box<AlphaOutsetEffect>),
    #[ooxml(child = "a:alphaRepl")]
    AlphaRepl(Box<AlphaReplaceEffect>),
    #[ooxml(child = "a:biLevel")]
    BiLevel(Box<BiLevelEffect>),
    #[ooxml(child = "a:blend")]
    Blend(Box<BlendEffect>),
    #[ooxml(child = "a:blur")]
    Blur(Box<BlurEffect>),
    #[ooxml(child = "a:clrChange")]
    ClrChange(Box<ColorChangeEffect>),
    #[ooxml(child = "a:clrRepl")]
    ClrRepl(Box<ColorReplaceEffect>),
    #[ooxml(child = "a:duotone")]
    Duotone(Box<DuotoneEffect>),
    #[ooxml(child = "a:fill")]
    Fill(Box<FillEffect>),
    #[ooxml(child = "a:fillOverlay")]
    FillOverlay(Box<FillOverlayEffect>),
    #[ooxml(child = "a:glow")]
    Glow(Box<GlowEffect>),
    #[ooxml(child = "a:grayscl")]
    Grayscl(Box<GrayscaleEffect>),
    #[ooxml(child = "a:hsl")]
    Hsl(Box<HSLEffect>),
    #[ooxml(child = "a:innerShdw")]
    InnerShdw(Box<InnerShadowEffect>),
    #[ooxml(child = "a:lum")]
    Lum(Box<LuminanceEffect>),
    #[ooxml(child = "a:outerShdw")]
    OuterShdw(Box<OuterShadowEffect>),
    #[ooxml(child = "a:prstShdw")]
    PrstShdw(Box<PresetShadowEffect>),
    #[ooxml(child = "a:reflection")]
    Reflection(Box<ReflectionEffect>),
    #[ooxml(child = "a:relOff")]
    RelOff(Box<RelativeOffsetEffect>),
    #[ooxml(child = "a:softEdge")]
    SoftEdge(Box<SoftEdgesEffect>),
    #[ooxml(child = "a:tint")]
    Tint(Box<TintEffect>),
    #[ooxml(child = "a:xfrm")]
    Xfrm(Box<TransformEffect>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EffectContainer")]
pub struct EffectContainer {
    #[ooxml(choice)]
    pub effect_container: Vec<EffectContainerChoice>,
    #[ooxml(attr = "type")]
    pub type_: Option<EffectContainerType>,
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaModulateEffect")]
pub struct AlphaModulateEffect {
    #[ooxml(child = "a:cont")]
    pub cont: EffectContainer,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BlipChoice {
    #[ooxml(child = "a:alphaBiLevel")]
    AlphaBiLevel(Box<AlphaBiLevelEffect>),
    #[ooxml(child = "a:alphaCeiling")]
    AlphaCeiling(Box<AlphaCeilingEffect>),
    #[ooxml(child = "a:alphaFloor")]
    AlphaFloor(Box<AlphaFloorEffect>),
    #[ooxml(child = "a:alphaInv")]
    AlphaInv(Box<AlphaInverseEffect>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<AlphaModulateEffect>),
    #[ooxml(child = "a:alphaModFix")]
    AlphaModFix(Box<AlphaModulateFixedEffect>),
    #[ooxml(child = "a:alphaRepl")]
    AlphaRepl(Box<AlphaReplaceEffect>),
    #[ooxml(child = "a:biLevel")]
    BiLevel(Box<BiLevelEffect>),
    #[ooxml(child = "a:blur")]
    Blur(Box<BlurEffect>),
    #[ooxml(child = "a:clrChange")]
    ClrChange(Box<ColorChangeEffect>),
    #[ooxml(child = "a:clrRepl")]
    ClrRepl(Box<ColorReplaceEffect>),
    #[ooxml(child = "a:duotone")]
    Duotone(Box<DuotoneEffect>),
    #[ooxml(child = "a:fillOverlay")]
    FillOverlay(Box<FillOverlayEffect>),
    #[ooxml(child = "a:grayscl")]
    Grayscl(Box<GrayscaleEffect>),
    #[ooxml(child = "a:hsl")]
    Hsl(Box<HSLEffect>),
    #[ooxml(child = "a:lum")]
    Lum(Box<LuminanceEffect>),
    #[ooxml(child = "a:tint")]
    Tint(Box<TintEffect>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Blip")]
pub struct Blip {
    #[ooxml(choice)]
    pub blip: Vec<BlipChoice>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(attr = "r:embed")]
    pub r_embed: Option<String>,
    #[ooxml(attr = "r:link")]
    pub r_link: Option<String>,
    #[ooxml(attr = "cstate")]
    pub cstate: Option<BlipCompression>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBlipBullet")]
pub struct TextBlipBullet {
    #[ooxml(child = "a:blip")]
    pub blip: Blip,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphPropertiesChoice4 {
    #[ooxml(child = "a:buNone")]
    BuNone(Box<TextNoBullet>),
    #[ooxml(child = "a:buAutoNum")]
    BuAutoNum(Box<TextAutonumberBullet>),
    #[ooxml(child = "a:buChar")]
    BuChar(Box<TextCharBullet>),
    #[ooxml(child = "a:buBlip")]
    BuBlip(Box<TextBlipBullet>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextTabStop")]
pub struct TextTabStop {
    #[ooxml(attr = "pos")]
    pub pos: Option<units::Emu>,
    #[ooxml(attr = "algn")]
    pub algn: Option<TextTabAlignType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextTabStopList")]
pub struct TextTabStopList {
    #[ooxml(child = "a:tab")]
    pub tab: Vec<TextTabStop>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LinePropertiesChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PresetLineDashProperties")]
pub struct PresetLineDashProperties {
    #[ooxml(attr = "val")]
    pub val: Option<PresetLineDashVal>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_DashStop")]
pub struct DashStop {
    #[ooxml(attr = "d")]
    pub d: units::Percent,
    #[ooxml(attr = "sp")]
    pub sp: units::Percent,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_DashStopList")]
pub struct DashStopList {
    #[ooxml(child = "a:ds")]
    pub ds: Vec<DashStop>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LinePropertiesChoice2 {
    #[ooxml(child = "a:prstDash")]
    PrstDash(Box<PresetLineDashProperties>),
    #[ooxml(child = "a:custDash")]
    CustDash(Box<DashStopList>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineJoinRound")]
pub struct LineJoinRound {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineJoinBevel")]
pub struct LineJoinBevel {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineJoinMiterProperties")]
pub struct LineJoinMiterProperties {
    #[ooxml(attr = "lim")]
    pub lim: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LinePropertiesChoice3 {
    #[ooxml(child = "a:round")]
    Round(Box<LineJoinRound>),
    #[ooxml(child = "a:bevel")]
    Bevel(Box<LineJoinBevel>),
    #[ooxml(child = "a:miter")]
    Miter(Box<LineJoinMiterProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineEndProperties")]
pub struct LineEndProperties {
    #[ooxml(attr = "type")]
    pub type_: Option<LineEndType>,
    #[ooxml(attr = "w")]
    pub w: Option<LineEndWidth>,
    #[ooxml(attr = "len")]
    pub len: Option<LineEndLength>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineProperties")]
pub struct LineProperties {
    #[ooxml(choice)]
    pub line_properties: Option<LinePropertiesChoice>,
    #[ooxml(choice)]
    pub line_properties_choice2: Option<LinePropertiesChoice2>,
    #[ooxml(choice)]
    pub line_properties_choice3: Option<LinePropertiesChoice3>,
    #[ooxml(child = "a:headEnd")]
    pub head_end: Option<LineEndProperties>,
    #[ooxml(child = "a:tailEnd")]
    pub tail_end: Option<LineEndProperties>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(attr = "w")]
    pub w: Option<units::Emu>,
    #[ooxml(attr = "cap")]
    pub cap: Option<LineCap>,
    #[ooxml(attr = "cmpd")]
    pub cmpd: Option<CompoundLine>,
    #[ooxml(attr = "algn")]
    pub algn: Option<PenAlignment>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextCharacterPropertiesChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:blipFill")]
    BlipFill(Box<BlipFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<GroupFillProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EffectList")]
pub struct EffectList {
    #[ooxml(child = "a:blur")]
    pub blur: Option<BlurEffect>,
    #[ooxml(child = "a:fillOverlay")]
    pub fill_overlay: Option<FillOverlayEffect>,
    #[ooxml(child = "a:glow")]
    pub glow: Option<GlowEffect>,
    #[ooxml(child = "a:innerShdw")]
    pub inner_shdw: Option<InnerShadowEffect>,
    #[ooxml(child = "a:outerShdw")]
    pub outer_shdw: Option<OuterShadowEffect>,
    #[ooxml(child = "a:prstShdw")]
    pub prst_shdw: Option<PresetShadowEffect>,
    #[ooxml(child = "a:reflection")]
    pub reflection: Option<ReflectionEffect>,
    #[ooxml(child = "a:softEdge")]
    pub soft_edge: Option<SoftEdgesEffect>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextCharacterPropertiesChoice2 {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextUnderlineLineFollowText")]
pub struct TextUnderlineLineFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextCharacterPropertiesChoice3 {
    #[ooxml(child = "a:uLnTx")]
    ULnTx(Box<TextUnderlineLineFollowText>),
    #[ooxml(child = "a:uLn")]
    ULn(Box<LineProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextUnderlineFillFollowText")]
pub struct TextUnderlineFillFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextUnderlineFillGroupWrapperChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:blipFill")]
    BlipFill(Box<BlipFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<GroupFillProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextUnderlineFillGroupWrapper")]
pub struct TextUnderlineFillGroupWrapper {
    #[ooxml(choice)]
    pub text_underline_fill_group_wrapper: TextUnderlineFillGroupWrapperChoice,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextCharacterPropertiesChoice4 {
    #[ooxml(child = "a:uFillTx")]
    UFillTx(Box<TextUnderlineFillFollowText>),
    #[ooxml(child = "a:uFill")]
    UFill(Box<TextUnderlineFillGroupWrapper>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EmbeddedWAVAudioFile")]
pub struct EmbeddedWAVAudioFile {
    #[ooxml(attr = "r:embed")]
    pub r_embed: String,
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Hyperlink")]
pub struct Hyperlink {
    #[ooxml(child = "a:snd")]
    pub snd: Option<EmbeddedWAVAudioFile>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(attr = "r:id")]
    pub r_id: Option<String>,
    #[ooxml(attr = "invalidUrl")]
    pub invalid_url: Option<String>,
    #[ooxml(attr = "action")]
    pub action: Option<String>,
    #[ooxml(attr = "tgtFrame")]
    pub tgt_frame: Option<String>,
    #[ooxml(attr = "tooltip")]
    pub tooltip: Option<String>,
    #[ooxml(attr = "history")]
    pub history: Option<bool>,
    #[ooxml(attr = "highlightClick")]
    pub highlight_click: Option<bool>,
    #[ooxml(attr = "endSnd")]
    pub end_snd: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Boolean")]
pub struct Boolean {
    #[ooxml(attr = "val")]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextCharacterProperties")]
pub struct TextCharacterProperties {
    #[ooxml(child = "a:ln")]
    pub ln: Option<LineProperties>,
    #[ooxml(choice)]
    pub fill: Option<TextCharacterPropertiesChoice>,
    #[ooxml(choice)]
    pub effects: Option<TextCharacterPropertiesChoice2>,
    #[ooxml(child = "a:highlight")]
    pub highlight: Option<Color>,
    #[ooxml(choice)]
    pub underline_line: Option<TextCharacterPropertiesChoice3>,
    #[ooxml(choice)]
    pub underline_fill: Option<TextCharacterPropertiesChoice4>,
    #[ooxml(child = "a:latin")]
    pub latin: Option<TextFont>,
    #[ooxml(child = "a:ea")]
    pub ea: Option<TextFont>,
    #[ooxml(child = "a:cs")]
    pub cs: Option<TextFont>,
    #[ooxml(child = "a:sym")]
    pub sym: Option<TextFont>,
    #[ooxml(child = "a:hlinkClick")]
    pub hlink_click: Option<Hyperlink>,
    #[ooxml(child = "a:hlinkMouseOver")]
    pub hlink_mouse_over: Option<Hyperlink>,
    #[ooxml(child = "a:rtl")]
    pub rtl: Option<Boolean>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(attr = "kumimoji")]
    pub kumimoji: Option<bool>,
    #[ooxml(attr = "lang")]
    pub language: Option<String>,
    #[ooxml(attr = "altLang")]
    pub alternate_language: Option<String>,
    #[ooxml(attr = "sz")]
    pub size: Option<units::FontSize>,
    #[ooxml(attr = "b")]
    pub bold: Option<bool>,
    #[ooxml(attr = "i")]
    pub italic: Option<bool>,
    #[ooxml(attr = "u")]
    pub underline: Option<TextUnderlineType>,
    #[ooxml(attr = "strike")]
    pub strike: Option<TextStrikeType>,
    #[ooxml(attr = "kern")]
    pub kern: Option<i64>,
    #[ooxml(attr = "cap")]
    pub caps: Option<TextCapsType>,
    #[ooxml(attr = "spc")]
    pub spacing: Option<units::Measure>,
    #[ooxml(attr = "normalizeH")]
    pub normalize_h: Option<bool>,
    #[ooxml(attr = "baseline")]
    pub baseline: Option<units::Percent>,
    #[ooxml(attr = "noProof")]
    pub no_proofing: Option<bool>,
    #[ooxml(attr = "dirty")]
    pub dirty: Option<bool>,
    #[ooxml(attr = "err")]
    pub err: Option<bool>,
    #[ooxml(attr = "smtClean")]
    pub smt_clean: Option<bool>,
    #[ooxml(attr = "smtId")]
    pub smt_id: Option<i64>,
    #[ooxml(attr = "bmk")]
    pub bmk: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextParagraphProperties")]
pub struct TextParagraphProperties {
    #[ooxml(child = "a:lnSpc")]
    pub ln_spc: Option<TextSpacing>,
    #[ooxml(child = "a:spcBef")]
    pub spc_bef: Option<TextSpacing>,
    #[ooxml(child = "a:spcAft")]
    pub spc_aft: Option<TextSpacing>,
    #[ooxml(choice)]
    pub text_paragraph_properties: Option<TextParagraphPropertiesChoice>,
    #[ooxml(choice)]
    pub text_paragraph_properties_choice2: Option<TextParagraphPropertiesChoice2>,
    #[ooxml(choice)]
    pub text_paragraph_properties_choice3: Option<TextParagraphPropertiesChoice3>,
    #[ooxml(choice)]
    pub text_paragraph_properties_choice4: Option<TextParagraphPropertiesChoice4>,
    #[ooxml(child = "a:tabLst")]
    pub tab_lst: Option<TextTabStopList>,
    #[ooxml(child = "a:defRPr")]
    pub def_r_pr: Option<TextCharacterProperties>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(attr = "marL")]
    pub margin_left: Option<units::Emu>,
    #[ooxml(attr = "marR")]
    pub margin_right: Option<units::Emu>,
    #[ooxml(attr = "lvl")]
    pub level: Option<units::Emu>,
    #[ooxml(attr = "indent")]
    pub indent: Option<units::Emu>,
    #[ooxml(attr = "algn")]
    pub alignment: Option<TextAlignType>,
    #[ooxml(attr = "defTabSz")]
    pub default_tab_size: Option<units::Emu>,
    #[ooxml(attr = "rtl")]
    pub rtl: Option<bool>,
    #[ooxml(attr = "eaLnBrk")]
    pub east_asian_line_break: Option<bool>,
    #[ooxml(attr = "fontAlgn")]
    pub font_alignment: Option<TextFontAlignType>,
    #[ooxml(attr = "latinLnBrk")]
    pub latin_line_break: Option<bool>,
    #[ooxml(attr = "hangingPunct")]
    pub hanging_punctuation: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextListStyle")]
pub struct TextListStyle {
    #[ooxml(child = "a:defPPr")]
    pub def_p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl1pPr")]
    pub lvl1p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl2pPr")]
    pub lvl2p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl3pPr")]
    pub lvl3p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl4pPr")]
    pub lvl4p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl5pPr")]
    pub lvl5p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl6pPr")]
    pub lvl6p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl7pPr")]
    pub lvl7p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl8pPr")]
    pub lvl8p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:lvl9pPr")]
    pub lvl9p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<OfficeArtExtensionList>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_RegularTextRun")]
pub struct RegularTextRun {
    #[ooxml(child = "a:rPr")]
    pub properties: Option<TextCharacterProperties>,
    #[ooxml(child = "a:t", simple)]
    pub text: String,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextLineBreak")]
pub struct TextLineBreak {
    #[ooxml(child = "a:rPr")]
    pub r_pr: Option<TextCharacterProperties>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextField")]
pub struct TextField {
    #[ooxml(child = "a:rPr")]
    pub r_pr: Option<TextCharacterProperties>,
    #[ooxml(child = "a:pPr")]
    pub p_pr: Option<TextParagraphProperties>,
    #[ooxml(child = "a:t", simple)]
    pub t: Option<String>,
    #[ooxml(attr = "id")]
    pub id: String,
    #[ooxml(attr = "type")]
    pub type_: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphChoice {
    #[ooxml(child = "a:r")]
    R(Box<RegularTextRun>),
    #[ooxml(child = "a:br")]
    Br(Box<TextLineBreak>),
    #[ooxml(child = "a:fld")]
    Fld(Box<TextField>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextParagraph")]
pub struct TextParagraph {
    #[ooxml(child = "a:pPr")]
    pub properties: Option<TextParagraphProperties>,
    #[ooxml(choice)]
    pub text_paragraph: Vec<TextParagraphChoice>,
    #[ooxml(child = "a:endParaRPr")]
    pub end_properties: Option<TextCharacterProperties>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBody")]
pub struct TextBody {
    #[ooxml(child = "a:bodyPr")]
    pub body_properties: TextBodyProperties,
    #[ooxml(child = "a:lstStyle")]
    pub list_style: Option<TextListStyle>,
    #[ooxml(child = "a:p")]
    pub paragraphs: Vec<TextParagraph>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

ooxml_runtime::token_enum!(BevelPresetType, "a:ST_BevelPresetType", { RelaxedInset => "relaxedInset", Circle => "circle", Slope => "slope", Cross => "cross", Angle => "angle", SoftRound => "softRound", Convex => "convex", CoolSlant => "coolSlant", Divot => "divot", Riblet => "riblet", HardEdge => "hardEdge", ArtDeco => "artDeco" });
ooxml_runtime::token_enum!(BlendMode, "a:ST_BlendMode", { Over => "over", Mult => "mult", Screen => "screen", Darken => "darken", Lighten => "lighten" });
ooxml_runtime::token_enum!(BlipCompression, "a:ST_BlipCompression", { Email => "email", Screen => "screen", Print => "print", Hqprint => "hqprint", None => "none" });
ooxml_runtime::token_enum!(CompoundLine, "a:ST_CompoundLine", { Sng => "sng", Dbl => "dbl", ThickThin => "thickThin", ThinThick => "thinThick", Tri => "tri" });
ooxml_runtime::token_enum!(EffectContainerType, "a:ST_EffectContainerType", { Sib => "sib", Tree => "tree" });
ooxml_runtime::token_enum!(LightRigDirection, "a:ST_LightRigDirection", { Tl => "tl", T => "t", Tr => "tr", L => "l", R => "r", Bl => "bl", B => "b", Br => "br" });
ooxml_runtime::token_enum!(LightRigType, "a:ST_LightRigType", { LegacyFlat1 => "legacyFlat1", LegacyFlat2 => "legacyFlat2", LegacyFlat3 => "legacyFlat3", LegacyFlat4 => "legacyFlat4", LegacyNormal1 => "legacyNormal1", LegacyNormal2 => "legacyNormal2", LegacyNormal3 => "legacyNormal3", LegacyNormal4 => "legacyNormal4", LegacyHarsh1 => "legacyHarsh1", LegacyHarsh2 => "legacyHarsh2", LegacyHarsh3 => "legacyHarsh3", LegacyHarsh4 => "legacyHarsh4", ThreePt => "threePt", Balanced => "balanced", Soft => "soft", Harsh => "harsh", Flood => "flood", Contrasting => "contrasting", Morning => "morning", Sunrise => "sunrise", Sunset => "sunset", Chilly => "chilly", Freezing => "freezing", Flat => "flat", TwoPt => "twoPt", Glow => "glow", BrightRoom => "brightRoom" });
ooxml_runtime::token_enum!(LineCap, "a:ST_LineCap", { Rnd => "rnd", Sq => "sq", Flat => "flat" });
ooxml_runtime::token_enum!(LineEndLength, "a:ST_LineEndLength", { Sm => "sm", Med => "med", Lg => "lg" });
ooxml_runtime::token_enum!(LineEndType, "a:ST_LineEndType", { None => "none", Triangle => "triangle", Stealth => "stealth", Diamond => "diamond", Oval => "oval", Arrow => "arrow" });
ooxml_runtime::token_enum!(LineEndWidth, "a:ST_LineEndWidth", { Sm => "sm", Med => "med", Lg => "lg" });
ooxml_runtime::token_enum!(OnOff1, "s:ST_OnOff1", { On => "on", Off => "off" });
ooxml_runtime::token_enum!(PathShadeType, "a:ST_PathShadeType", { Shape => "shape", Circle => "circle", Rect => "rect" });
ooxml_runtime::token_enum!(PenAlignment, "a:ST_PenAlignment", { Ctr => "ctr", In => "in" });
ooxml_runtime::token_enum!(PitchFamily, "a:ST_PitchFamily", { V00 => "00", V01 => "01", V02 => "02", V16 => "16", V17 => "17", V18 => "18", V32 => "32", V33 => "33", V34 => "34", V48 => "48", V49 => "49", V50 => "50", V64 => "64", V65 => "65", V66 => "66", V80 => "80", V81 => "81", V82 => "82" });
ooxml_runtime::token_enum!(PresetCameraType, "a:ST_PresetCameraType", { LegacyObliqueTopLeft => "legacyObliqueTopLeft", LegacyObliqueTop => "legacyObliqueTop", LegacyObliqueTopRight => "legacyObliqueTopRight", LegacyObliqueLeft => "legacyObliqueLeft", LegacyObliqueFront => "legacyObliqueFront", LegacyObliqueRight => "legacyObliqueRight", LegacyObliqueBottomLeft => "legacyObliqueBottomLeft", LegacyObliqueBottom => "legacyObliqueBottom", LegacyObliqueBottomRight => "legacyObliqueBottomRight", LegacyPerspectiveTopLeft => "legacyPerspectiveTopLeft", LegacyPerspectiveTop => "legacyPerspectiveTop", LegacyPerspectiveTopRight => "legacyPerspectiveTopRight", LegacyPerspectiveLeft => "legacyPerspectiveLeft", LegacyPerspectiveFront => "legacyPerspectiveFront", LegacyPerspectiveRight => "legacyPerspectiveRight", LegacyPerspectiveBottomLeft => "legacyPerspectiveBottomLeft", LegacyPerspectiveBottom => "legacyPerspectiveBottom", LegacyPerspectiveBottomRight => "legacyPerspectiveBottomRight", OrthographicFront => "orthographicFront", IsometricTopUp => "isometricTopUp", IsometricTopDown => "isometricTopDown", IsometricBottomUp => "isometricBottomUp", IsometricBottomDown => "isometricBottomDown", IsometricLeftUp => "isometricLeftUp", IsometricLeftDown => "isometricLeftDown", IsometricRightUp => "isometricRightUp", IsometricRightDown => "isometricRightDown", IsometricOffAxis1Left => "isometricOffAxis1Left", IsometricOffAxis1Right => "isometricOffAxis1Right", IsometricOffAxis1Top => "isometricOffAxis1Top", IsometricOffAxis2Left => "isometricOffAxis2Left", IsometricOffAxis2Right => "isometricOffAxis2Right", IsometricOffAxis2Top => "isometricOffAxis2Top", IsometricOffAxis3Left => "isometricOffAxis3Left", IsometricOffAxis3Right => "isometricOffAxis3Right", IsometricOffAxis3Bottom => "isometricOffAxis3Bottom", IsometricOffAxis4Left => "isometricOffAxis4Left", IsometricOffAxis4Right => "isometricOffAxis4Right", IsometricOffAxis4Bottom => "isometricOffAxis4Bottom", ObliqueTopLeft => "obliqueTopLeft", ObliqueTop => "obliqueTop", ObliqueTopRight => "obliqueTopRight", ObliqueLeft => "obliqueLeft", ObliqueRight => "obliqueRight", ObliqueBottomLeft => "obliqueBottomLeft", ObliqueBottom => "obliqueBottom", ObliqueBottomRight => "obliqueBottomRight", PerspectiveFront => "perspectiveFront", PerspectiveLeft => "perspectiveLeft", PerspectiveRight => "perspectiveRight", PerspectiveAbove => "perspectiveAbove", PerspectiveBelow => "perspectiveBelow", PerspectiveAboveLeftFacing => "perspectiveAboveLeftFacing", PerspectiveAboveRightFacing => "perspectiveAboveRightFacing", PerspectiveContrastingLeftFacing => "perspectiveContrastingLeftFacing", PerspectiveContrastingRightFacing => "perspectiveContrastingRightFacing", PerspectiveHeroicLeftFacing => "perspectiveHeroicLeftFacing", PerspectiveHeroicRightFacing => "perspectiveHeroicRightFacing", PerspectiveHeroicExtremeLeftFacing => "perspectiveHeroicExtremeLeftFacing", PerspectiveHeroicExtremeRightFacing => "perspectiveHeroicExtremeRightFacing", PerspectiveRelaxed => "perspectiveRelaxed", PerspectiveRelaxedModerately => "perspectiveRelaxedModerately" });
ooxml_runtime::token_enum!(PresetColorVal, "a:ST_PresetColorVal", { AliceBlue => "aliceBlue", AntiqueWhite => "antiqueWhite", Aqua => "aqua", Aquamarine => "aquamarine", Azure => "azure", Beige => "beige", Bisque => "bisque", Black => "black", BlanchedAlmond => "blanchedAlmond", Blue => "blue", BlueViolet => "blueViolet", Brown => "brown", BurlyWood => "burlyWood", CadetBlue => "cadetBlue", Chartreuse => "chartreuse", Chocolate => "chocolate", Coral => "coral", CornflowerBlue => "cornflowerBlue", Cornsilk => "cornsilk", Crimson => "crimson", Cyan => "cyan", DarkBlue => "darkBlue", DarkCyan => "darkCyan", DarkGoldenrod => "darkGoldenrod", DarkGray => "darkGray", DarkGrey => "darkGrey", DarkGreen => "darkGreen", DarkKhaki => "darkKhaki", DarkMagenta => "darkMagenta", DarkOliveGreen => "darkOliveGreen", DarkOrange => "darkOrange", DarkOrchid => "darkOrchid", DarkRed => "darkRed", DarkSalmon => "darkSalmon", DarkSeaGreen => "darkSeaGreen", DarkSlateBlue => "darkSlateBlue", DarkSlateGray => "darkSlateGray", DarkSlateGrey => "darkSlateGrey", DarkTurquoise => "darkTurquoise", DarkViolet => "darkViolet", DkBlue => "dkBlue", DkCyan => "dkCyan", DkGoldenrod => "dkGoldenrod", DkGray => "dkGray", DkGrey => "dkGrey", DkGreen => "dkGreen", DkKhaki => "dkKhaki", DkMagenta => "dkMagenta", DkOliveGreen => "dkOliveGreen", DkOrange => "dkOrange", DkOrchid => "dkOrchid", DkRed => "dkRed", DkSalmon => "dkSalmon", DkSeaGreen => "dkSeaGreen", DkSlateBlue => "dkSlateBlue", DkSlateGray => "dkSlateGray", DkSlateGrey => "dkSlateGrey", DkTurquoise => "dkTurquoise", DkViolet => "dkViolet", DeepPink => "deepPink", DeepSkyBlue => "deepSkyBlue", DimGray => "dimGray", DimGrey => "dimGrey", DodgerBlue => "dodgerBlue", Firebrick => "firebrick", FloralWhite => "floralWhite", ForestGreen => "forestGreen", Fuchsia => "fuchsia", Gainsboro => "gainsboro", GhostWhite => "ghostWhite", Gold => "gold", Goldenrod => "goldenrod", Gray => "gray", Grey => "grey", Green => "green", GreenYellow => "greenYellow", Honeydew => "honeydew", HotPink => "hotPink", IndianRed => "indianRed", Indigo => "indigo", Ivory => "ivory", Khaki => "khaki", Lavender => "lavender", LavenderBlush => "lavenderBlush", LawnGreen => "lawnGreen", LemonChiffon => "lemonChiffon", LightBlue => "lightBlue", LightCoral => "lightCoral", LightCyan => "lightCyan", LightGoldenrodYellow => "lightGoldenrodYellow", LightGray => "lightGray", LightGrey => "lightGrey", LightGreen => "lightGreen", LightPink => "lightPink", LightSalmon => "lightSalmon", LightSeaGreen => "lightSeaGreen", LightSkyBlue => "lightSkyBlue", LightSlateGray => "lightSlateGray", LightSlateGrey => "lightSlateGrey", LightSteelBlue => "lightSteelBlue", LightYellow => "lightYellow", LtBlue => "ltBlue", LtCoral => "ltCoral", LtCyan => "ltCyan", LtGoldenrodYellow => "ltGoldenrodYellow", LtGray => "ltGray", LtGrey => "ltGrey", LtGreen => "ltGreen", LtPink => "ltPink", LtSalmon => "ltSalmon", LtSeaGreen => "ltSeaGreen", LtSkyBlue => "ltSkyBlue", LtSlateGray => "ltSlateGray", LtSlateGrey => "ltSlateGrey", LtSteelBlue => "ltSteelBlue", LtYellow => "ltYellow", Lime => "lime", LimeGreen => "limeGreen", Linen => "linen", Magenta => "magenta", Maroon => "maroon", MedAquamarine => "medAquamarine", MedBlue => "medBlue", MedOrchid => "medOrchid", MedPurple => "medPurple", MedSeaGreen => "medSeaGreen", MedSlateBlue => "medSlateBlue", MedSpringGreen => "medSpringGreen", MedTurquoise => "medTurquoise", MedVioletRed => "medVioletRed", MediumAquamarine => "mediumAquamarine", MediumBlue => "mediumBlue", MediumOrchid => "mediumOrchid", MediumPurple => "mediumPurple", MediumSeaGreen => "mediumSeaGreen", MediumSlateBlue => "mediumSlateBlue", MediumSpringGreen => "mediumSpringGreen", MediumTurquoise => "mediumTurquoise", MediumVioletRed => "mediumVioletRed", MidnightBlue => "midnightBlue", MintCream => "mintCream", MistyRose => "mistyRose", Moccasin => "moccasin", NavajoWhite => "navajoWhite", Navy => "navy", OldLace => "oldLace", Olive => "olive", OliveDrab => "oliveDrab", Orange => "orange", OrangeRed => "orangeRed", Orchid => "orchid", PaleGoldenrod => "paleGoldenrod", PaleGreen => "paleGreen", PaleTurquoise => "paleTurquoise", PaleVioletRed => "paleVioletRed", PapayaWhip => "papayaWhip", PeachPuff => "peachPuff", Peru => "peru", Pink => "pink", Plum => "plum", PowderBlue => "powderBlue", Purple => "purple", Red => "red", RosyBrown => "rosyBrown", RoyalBlue => "royalBlue", SaddleBrown => "saddleBrown", Salmon => "salmon", SandyBrown => "sandyBrown", SeaGreen => "seaGreen", SeaShell => "seaShell", Sienna => "sienna", Silver => "silver", SkyBlue => "skyBlue", SlateBlue => "slateBlue", SlateGray => "slateGray", SlateGrey => "slateGrey", Snow => "snow", SpringGreen => "springGreen", SteelBlue => "steelBlue", Tan => "tan", Teal => "teal", Thistle => "thistle", Tomato => "tomato", Turquoise => "turquoise", Violet => "violet", Wheat => "wheat", White => "white", WhiteSmoke => "whiteSmoke", Yellow => "yellow", YellowGreen => "yellowGreen" });
ooxml_runtime::token_enum!(PresetLineDashVal, "a:ST_PresetLineDashVal", { Solid => "solid", Dot => "dot", Dash => "dash", LgDash => "lgDash", DashDot => "dashDot", LgDashDot => "lgDashDot", LgDashDotDot => "lgDashDotDot", SysDash => "sysDash", SysDot => "sysDot", SysDashDot => "sysDashDot", SysDashDotDot => "sysDashDotDot" });
ooxml_runtime::token_enum!(PresetMaterialType, "a:ST_PresetMaterialType", { LegacyMatte => "legacyMatte", LegacyPlastic => "legacyPlastic", LegacyMetal => "legacyMetal", LegacyWireframe => "legacyWireframe", Matte => "matte", Plastic => "plastic", Metal => "metal", WarmMatte => "warmMatte", TranslucentPowder => "translucentPowder", Powder => "powder", DkEdge => "dkEdge", SoftEdge => "softEdge", Clear => "clear", Flat => "flat", Softmetal => "softmetal" });
ooxml_runtime::token_enum!(PresetPatternVal, "a:ST_PresetPatternVal", { Pct5 => "pct5", Pct10 => "pct10", Pct20 => "pct20", Pct25 => "pct25", Pct30 => "pct30", Pct40 => "pct40", Pct50 => "pct50", Pct60 => "pct60", Pct70 => "pct70", Pct75 => "pct75", Pct80 => "pct80", Pct90 => "pct90", Horz => "horz", Vert => "vert", LtHorz => "ltHorz", LtVert => "ltVert", DkHorz => "dkHorz", DkVert => "dkVert", NarHorz => "narHorz", NarVert => "narVert", DashHorz => "dashHorz", DashVert => "dashVert", Cross => "cross", DnDiag => "dnDiag", UpDiag => "upDiag", LtDnDiag => "ltDnDiag", LtUpDiag => "ltUpDiag", DkDnDiag => "dkDnDiag", DkUpDiag => "dkUpDiag", WdDnDiag => "wdDnDiag", WdUpDiag => "wdUpDiag", DashDnDiag => "dashDnDiag", DashUpDiag => "dashUpDiag", DiagCross => "diagCross", SmCheck => "smCheck", LgCheck => "lgCheck", SmGrid => "smGrid", LgGrid => "lgGrid", DotGrid => "dotGrid", SmConfetti => "smConfetti", LgConfetti => "lgConfetti", HorzBrick => "horzBrick", DiagBrick => "diagBrick", SolidDmnd => "solidDmnd", OpenDmnd => "openDmnd", DotDmnd => "dotDmnd", Plaid => "plaid", Sphere => "sphere", Weave => "weave", Divot => "divot", Shingle => "shingle", Wave => "wave", Trellis => "trellis", ZigZag => "zigZag" });
ooxml_runtime::token_enum!(PresetShadowVal, "a:ST_PresetShadowVal", { Shdw1 => "shdw1", Shdw2 => "shdw2", Shdw3 => "shdw3", Shdw4 => "shdw4", Shdw5 => "shdw5", Shdw6 => "shdw6", Shdw7 => "shdw7", Shdw8 => "shdw8", Shdw9 => "shdw9", Shdw10 => "shdw10", Shdw11 => "shdw11", Shdw12 => "shdw12", Shdw13 => "shdw13", Shdw14 => "shdw14", Shdw15 => "shdw15", Shdw16 => "shdw16", Shdw17 => "shdw17", Shdw18 => "shdw18", Shdw19 => "shdw19", Shdw20 => "shdw20" });
ooxml_runtime::token_enum!(RectAlignment, "a:ST_RectAlignment", { Tl => "tl", T => "t", Tr => "tr", L => "l", Ctr => "ctr", R => "r", Bl => "bl", B => "b", Br => "br" });
ooxml_runtime::token_enum!(SchemeColorVal, "a:ST_SchemeColorVal", { Bg1 => "bg1", Tx1 => "tx1", Bg2 => "bg2", Tx2 => "tx2", Accent1 => "accent1", Accent2 => "accent2", Accent3 => "accent3", Accent4 => "accent4", Accent5 => "accent5", Accent6 => "accent6", Hlink => "hlink", FolHlink => "folHlink", PhClr => "phClr", Dk1 => "dk1", Lt1 => "lt1", Dk2 => "dk2", Lt2 => "lt2" });
ooxml_runtime::token_enum!(SystemColorVal, "a:ST_SystemColorVal", { ScrollBar => "scrollBar", Background => "background", ActiveCaption => "activeCaption", InactiveCaption => "inactiveCaption", Menu => "menu", Window => "window", WindowFrame => "windowFrame", MenuText => "menuText", WindowText => "windowText", CaptionText => "captionText", ActiveBorder => "activeBorder", InactiveBorder => "inactiveBorder", AppWorkspace => "appWorkspace", Highlight => "highlight", HighlightText => "highlightText", BtnFace => "btnFace", BtnShadow => "btnShadow", GrayText => "grayText", BtnText => "btnText", InactiveCaptionText => "inactiveCaptionText", BtnHighlight => "btnHighlight", V3dDkShadow => "3dDkShadow", V3dLight => "3dLight", InfoText => "infoText", InfoBk => "infoBk", HotLight => "hotLight", GradientActiveCaption => "gradientActiveCaption", GradientInactiveCaption => "gradientInactiveCaption", MenuHighlight => "menuHighlight", MenuBar => "menuBar" });
ooxml_runtime::token_enum!(TextAlignType, "a:ST_TextAlignType", { L => "l", Ctr => "ctr", R => "r", Just => "just", JustLow => "justLow", Dist => "dist", ThaiDist => "thaiDist" });
ooxml_runtime::token_enum!(TextAnchoringType, "a:ST_TextAnchoringType", { T => "t", Ctr => "ctr", B => "b", Just => "just", Dist => "dist" });
ooxml_runtime::token_enum!(TextAutonumberScheme, "a:ST_TextAutonumberScheme", { AlphaLcParenBoth => "alphaLcParenBoth", AlphaUcParenBoth => "alphaUcParenBoth", AlphaLcParenR => "alphaLcParenR", AlphaUcParenR => "alphaUcParenR", AlphaLcPeriod => "alphaLcPeriod", AlphaUcPeriod => "alphaUcPeriod", ArabicParenBoth => "arabicParenBoth", ArabicParenR => "arabicParenR", ArabicPeriod => "arabicPeriod", ArabicPlain => "arabicPlain", RomanLcParenBoth => "romanLcParenBoth", RomanUcParenBoth => "romanUcParenBoth", RomanLcParenR => "romanLcParenR", RomanUcParenR => "romanUcParenR", RomanLcPeriod => "romanLcPeriod", RomanUcPeriod => "romanUcPeriod", CircleNumDbPlain => "circleNumDbPlain", CircleNumWdBlackPlain => "circleNumWdBlackPlain", CircleNumWdWhitePlain => "circleNumWdWhitePlain", ArabicDbPeriod => "arabicDbPeriod", ArabicDbPlain => "arabicDbPlain", Ea1ChsPeriod => "ea1ChsPeriod", Ea1ChsPlain => "ea1ChsPlain", Ea1ChtPeriod => "ea1ChtPeriod", Ea1ChtPlain => "ea1ChtPlain", Ea1JpnChsDbPeriod => "ea1JpnChsDbPeriod", Ea1JpnKorPlain => "ea1JpnKorPlain", Ea1JpnKorPeriod => "ea1JpnKorPeriod", Arabic1Minus => "arabic1Minus", Arabic2Minus => "arabic2Minus", Hebrew2Minus => "hebrew2Minus", ThaiAlphaPeriod => "thaiAlphaPeriod", ThaiAlphaParenR => "thaiAlphaParenR", ThaiAlphaParenBoth => "thaiAlphaParenBoth", ThaiNumPeriod => "thaiNumPeriod", ThaiNumParenR => "thaiNumParenR", ThaiNumParenBoth => "thaiNumParenBoth", HindiAlphaPeriod => "hindiAlphaPeriod", HindiNumPeriod => "hindiNumPeriod", HindiNumParenR => "hindiNumParenR", HindiAlpha1Period => "hindiAlpha1Period" });
ooxml_runtime::token_enum!(TextCapsType, "a:ST_TextCapsType", { None => "none", Small => "small", All => "all" });
ooxml_runtime::token_enum!(TextFontAlignType, "a:ST_TextFontAlignType", { Auto => "auto", T => "t", Ctr => "ctr", Base => "base", B => "b" });
ooxml_runtime::token_enum!(TextHorzOverflowType, "a:ST_TextHorzOverflowType", { Overflow => "overflow", Clip => "clip" });
ooxml_runtime::token_enum!(TextShapeType, "a:ST_TextShapeType", { TextNoShape => "textNoShape", TextPlain => "textPlain", TextStop => "textStop", TextTriangle => "textTriangle", TextTriangleInverted => "textTriangleInverted", TextChevron => "textChevron", TextChevronInverted => "textChevronInverted", TextRingInside => "textRingInside", TextRingOutside => "textRingOutside", TextArchUp => "textArchUp", TextArchDown => "textArchDown", TextCircle => "textCircle", TextButton => "textButton", TextArchUpPour => "textArchUpPour", TextArchDownPour => "textArchDownPour", TextCirclePour => "textCirclePour", TextButtonPour => "textButtonPour", TextCurveUp => "textCurveUp", TextCurveDown => "textCurveDown", TextCanUp => "textCanUp", TextCanDown => "textCanDown", TextWave1 => "textWave1", TextWave2 => "textWave2", TextDoubleWave1 => "textDoubleWave1", TextWave4 => "textWave4", TextInflate => "textInflate", TextDeflate => "textDeflate", TextInflateBottom => "textInflateBottom", TextDeflateBottom => "textDeflateBottom", TextInflateTop => "textInflateTop", TextDeflateTop => "textDeflateTop", TextDeflateInflate => "textDeflateInflate", TextDeflateInflateDeflate => "textDeflateInflateDeflate", TextFadeRight => "textFadeRight", TextFadeLeft => "textFadeLeft", TextFadeUp => "textFadeUp", TextFadeDown => "textFadeDown", TextSlantUp => "textSlantUp", TextSlantDown => "textSlantDown", TextCascadeUp => "textCascadeUp", TextCascadeDown => "textCascadeDown" });
ooxml_runtime::token_enum!(TextStrikeType, "a:ST_TextStrikeType", { NoStrike => "noStrike", SngStrike => "sngStrike", DblStrike => "dblStrike" });
ooxml_runtime::token_enum!(TextTabAlignType, "a:ST_TextTabAlignType", { L => "l", Ctr => "ctr", R => "r", Dec => "dec" });
ooxml_runtime::token_enum!(TextUnderlineType, "a:ST_TextUnderlineType", { None => "none", Words => "words", Sng => "sng", Dbl => "dbl", Heavy => "heavy", Dotted => "dotted", DottedHeavy => "dottedHeavy", Dash => "dash", DashHeavy => "dashHeavy", DashLong => "dashLong", DashLongHeavy => "dashLongHeavy", DotDash => "dotDash", DotDashHeavy => "dotDashHeavy", DotDotDash => "dotDotDash", DotDotDashHeavy => "dotDotDashHeavy", Wavy => "wavy", WavyHeavy => "wavyHeavy", WavyDbl => "wavyDbl" });
ooxml_runtime::token_enum!(TextVertOverflowType, "a:ST_TextVertOverflowType", { Overflow => "overflow", Ellipsis => "ellipsis", Clip => "clip" });
ooxml_runtime::token_enum!(TextVerticalType, "a:ST_TextVerticalType", { Horz => "horz", Vert => "vert", Vert270 => "vert270", WordArtVert => "wordArtVert", EaVert => "eaVert", MongolianVert => "mongolianVert", WordArtVertRtl => "wordArtVertRtl" });
ooxml_runtime::token_enum!(TextWrappingType, "a:ST_TextWrappingType", { None => "none", Square => "square" });
ooxml_runtime::token_enum!(TileFlipMode, "a:ST_TileFlipMode", { None => "none", X => "x", Y => "y", Xy => "xy" });

/// Every generated type's binding table.
pub fn bindings() -> Vec<ooxml_runtime::TypeBinding> {
    use ooxml_runtime::Bound;
    vec![GeomGuide::binding(), GeomGuideList::binding(), PresetTextShape::binding(), TextNoAutofit::binding(), TextNormalAutofit::binding(), TextShapeAutofit::binding(), SphereCoords::binding(), Camera::binding(), LightRig::binding(), Point3D::binding(), Vector3D::binding(), OfficeArtExtension::binding(), OfficeArtExtensionList::binding(), Backdrop::binding(), Scene3D::binding(), Bevel::binding(), PositiveFixedPercentage::binding(), ComplementTransform::binding(), InverseTransform::binding(), GrayscaleTransform::binding(), FixedPercentage::binding(), PositivePercentage::binding(), PositiveFixedAngle::binding(), Angle::binding(), Percentage::binding(), GammaTransform::binding(), InverseGammaTransform::binding(), ScRgbColor::binding(), SRgbColor::binding(), HslColor::binding(), SystemColor::binding(), SchemeColor::binding(), PresetColor::binding(), Color::binding(), Shape3D::binding(), FlatText::binding(), TextBodyProperties::binding(), TextSpacingPercent::binding(), TextSpacingPoint::binding(), TextSpacing::binding(), TextBulletColorFollowText::binding(), TextBulletSizeFollowText::binding(), TextBulletSizePercent::binding(), TextBulletSizePoint::binding(), TextBulletTypefaceFollowText::binding(), TextFont::binding(), TextNoBullet::binding(), TextAutonumberBullet::binding(), TextCharBullet::binding(), AlphaBiLevelEffect::binding(), AlphaCeilingEffect::binding(), AlphaFloorEffect::binding(), AlphaInverseEffect::binding(), EffectReference::binding(), AlphaModulateFixedEffect::binding(), AlphaOutsetEffect::binding(), AlphaReplaceEffect::binding(), BiLevelEffect::binding(), BlendEffect::binding(), BlurEffect::binding(), ColorChangeEffect::binding(), ColorReplaceEffect::binding(), DuotoneEffect::binding(), NoFillProperties::binding(), SolidColorFillProperties::binding(), GradientStop::binding(), GradientStopList::binding(), LinearShadeProperties::binding(), RelativeRect::binding(), PathShadeProperties::binding(), GradientFillProperties::binding(), TileInfoProperties::binding(), StretchInfoProperties::binding(), BlipFillProperties::binding(), PatternFillProperties::binding(), GroupFillProperties::binding(), FillEffect::binding(), FillOverlayEffect::binding(), GlowEffect::binding(), GrayscaleEffect::binding(), HSLEffect::binding(), InnerShadowEffect::binding(), LuminanceEffect::binding(), OuterShadowEffect::binding(), PresetShadowEffect::binding(), ReflectionEffect::binding(), RelativeOffsetEffect::binding(), SoftEdgesEffect::binding(), TintEffect::binding(), TransformEffect::binding(), EffectContainer::binding(), AlphaModulateEffect::binding(), Blip::binding(), TextBlipBullet::binding(), TextTabStop::binding(), TextTabStopList::binding(), PresetLineDashProperties::binding(), DashStop::binding(), DashStopList::binding(), LineJoinRound::binding(), LineJoinBevel::binding(), LineJoinMiterProperties::binding(), LineEndProperties::binding(), LineProperties::binding(), EffectList::binding(), TextUnderlineLineFollowText::binding(), TextUnderlineFillFollowText::binding(), TextUnderlineFillGroupWrapper::binding(), EmbeddedWAVAudioFile::binding(), Hyperlink::binding(), Boolean::binding(), TextCharacterProperties::binding(), TextParagraphProperties::binding(), TextListStyle::binding(), RegularTextRun::binding(), TextLineBreak::binding(), TextField::binding(), TextParagraph::binding(), TextBody::binding()]
}

/// Every generated token enum's binding table.
pub fn token_bindings() -> Vec<ooxml_runtime::TokenBinding> {
    vec![BevelPresetType::BINDING, BlendMode::BINDING, BlipCompression::BINDING, CompoundLine::BINDING, EffectContainerType::BINDING, LightRigDirection::BINDING, LightRigType::BINDING, LineCap::BINDING, LineEndLength::BINDING, LineEndType::BINDING, LineEndWidth::BINDING, OnOff1::BINDING, PathShadeType::BINDING, PenAlignment::BINDING, PitchFamily::BINDING, PresetCameraType::BINDING, PresetColorVal::BINDING, PresetLineDashVal::BINDING, PresetMaterialType::BINDING, PresetPatternVal::BINDING, PresetShadowVal::BINDING, RectAlignment::BINDING, SchemeColorVal::BINDING, SystemColorVal::BINDING, TextAlignType::BINDING, TextAnchoringType::BINDING, TextAutonumberScheme::BINDING, TextCapsType::BINDING, TextFontAlignType::BINDING, TextHorzOverflowType::BINDING, TextShapeType::BINDING, TextStrikeType::BINDING, TextTabAlignType::BINDING, TextUnderlineType::BINDING, TextVertOverflowType::BINDING, TextVerticalType::BINDING, TextWrappingType::BINDING, TileFlipMode::BINDING]
}
