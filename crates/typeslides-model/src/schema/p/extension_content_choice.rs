//! The schema type `ExtensionContentChoice`.

use super::*;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ExtensionContentChoice {
    #[ooxml(child = "c16r3:dispNaAsBlank")]
    DispNaAsBlank(Box<c16r3::BooleanFalse>),
    #[ooxml(child = "a3danim:embedAnim")]
    EmbedAnim(Box<a3danim::EmbeddedAnimation>),
    #[ooxml(child = "a3danim:posterFrame")]
    PosterFrame(Box<a3danim::PosterFrame>),
    #[ooxml(child = "c15:filteredLineSeries")]
    FilteredLineSeries(Box<c15::FilteredLineSer>),
    #[ooxml(child = "c15:filteredPieSeries")]
    FilteredPieSeries(Box<c15::FilteredPieSer>),
    #[ooxml(child = "c15:fullRef")]
    FullRef(Box<c15::FullRef>),
    #[ooxml(child = "c15:levelRef")]
    LevelRef(Box<c15::LevelRef>),
    #[ooxml(child = "c15:formulaRef")]
    FormulaRef(Box<c15::FormulaRef>),
    #[ooxml(child = "c15:autoCat")]
    AutoCat(Box<c::Boolean>),
    #[ooxml(child = "c15:tx")]
    Tx(Box<c::Tx>),
    #[ooxml(child = "c15:dlblFieldTable")]
    DlblFieldTable(Box<c15::DataLabelFieldTable>),
    #[ooxml(child = "c15:showDataLabelsRange")]
    ShowDataLabelsRange(Box<c::Boolean>),
    #[ooxml(child = "c15:spPr")]
    SpPr(Box<a::ShapeProperties>),
    #[ooxml(child = "c15:layout")]
    Layout(Box<c::Layout>),
    #[ooxml(child = "c15:showLeaderLines")]
    ShowLeaderLines(Box<c::Boolean>),
    #[ooxml(child = "c15:leaderLines")]
    LeaderLines(Box<c::ChartLines>),
    #[ooxml(child = "c15:filteredScatterSeries")]
    FilteredScatterSeries(Box<c15::FilteredScatterSer>),
    #[ooxml(child = "c15:filteredRadarSeries")]
    FilteredRadarSeries(Box<c15::FilteredRadarSer>),
    #[ooxml(child = "c15:filteredBarSeries")]
    FilteredBarSeries(Box<c15::FilteredBarSer>),
    #[ooxml(child = "c15:filteredAreaSeries")]
    FilteredAreaSeries(Box<c15::FilteredAreaSer>),
    #[ooxml(child = "c15:filteredBubbleSeries")]
    FilteredBubbleSeries(Box<c15::FilteredBubbleSer>),
    #[ooxml(child = "c15:filteredSurfaceSeries")]
    FilteredSurfaceSeries(Box<c15::FilteredSurfaceSer>),
    #[ooxml(child = "c15:numFmt")]
    NumFmt(Box<c::NumFmt>),
    #[ooxml(child = "c15:xForSave")]
    XForSave(Box<c::Boolean>),
    #[ooxml(child = "c16:uniqueId")]
    UniqueId(Box<c16::ChartUniqueID>),
    #[ooxml(child = "c15:filteredSeriesTitle")]
    FilteredSeriesTitle(Box<c15::FilteredSeriesTitle>),
    #[ooxml(child = "c15:filteredCategoryTitle")]
    FilteredCategoryTitle(Box<c15::FilteredCategoryTitle>),
    #[ooxml(child = "c15:datalabelsRange")]
    DatalabelsRange(Box<c15::SeriesDataLabelsRange>),
    #[ooxml(child = "c15:categoryFilterExceptions")]
    CategoryFilterExceptions(Box<c15::CategoryFilterExceptions>),
    #[ooxml(child = "c16:categoryFilterExceptions")]
    CategoryFilterExceptions2(Box<c16::CategoryFilterExceptions>),
    #[ooxml(child = "c16:datapointuniqueidmap")]
    Datapointuniqueidmap(Box<c16::ChartDataPointUniqueIDMap>),
    #[ooxml(child = "c14:invertSolidFillFmt")]
    InvertSolidFillFmt(Box<c14::InvertSolidFillFmt>),
    #[ooxml(child = "c14:pivotOptions")]
    PivotOptions(Box<c14::PivotOptions>),
    #[ooxml(child = "c14:sketchOptions")]
    SketchOptions(Box<c14::SketchOptions>),
    #[ooxml(child = "c15:pivotSource")]
    PivotSource(Box<c::PivotSource>),
    #[ooxml(child = "dgm1611:autoBuNodeInfoLst")]
    AutoBuNodeInfoLst(Box<dgm1611::NumberDiagramInfoList>),
    #[ooxml(child = "dgm1612:lstStyle")]
    LstStyle(Box<a::TextListStyle>),
    #[ooxml(child = "a14:hiddenFill")]
    HiddenFill(Box<a::FillProperties>),
    #[ooxml(child = "a14:hiddenLine")]
    HiddenLine(Box<a::LineProperties>),
    #[ooxml(child = "a14:hiddenEffects")]
    HiddenEffects(Box<a::EffectProperties>),
    #[ooxml(child = "a14:hiddenScene3d")]
    HiddenScene3d(Box<a::Scene3D>),
    #[ooxml(child = "a14:hiddenSp3d")]
    HiddenSp3d(Box<a::Shape3D>),
    #[ooxml(child = "a14:shadowObscured")]
    ShadowObscured(Box<a14::ShadowObscured>),
    #[ooxml(child = "a14:isCanvas")]
    IsCanvas(Box<a14::IsGvmlCanvas>),
    #[ooxml(child = "a15:nonVisualGroupProps")]
    NonVisualGroupProps(Box<a15::NonVisualGroupProps>),
    #[ooxml(child = "thm15:themeFamily")]
    ThemeFamily(Box<thm15::ThemeFamily>),
    #[ooxml(child = "a:graphic")]
    Graphic(Box<a::GraphicalObject>),
    #[ooxml(child = "dsp:dataModelExt")]
    DataModelExt(Box<dsp::DataModelExtBlock>),
    #[ooxml(child = "dgm14:recolorImg")]
    RecolorImg(Box<dgm14::Boolean>),
    #[ooxml(child = "dgm14:cNvPr")]
    CNvPr(Box<a::NonVisualDrawingProps>),
    #[ooxml(child = "ahyp:hlinkClr")]
    HlinkClr(Box<ahyp::HyperlinkColor>),
    #[ooxml(child = "ask:lineSketchStyleProps")]
    LineSketchStyleProps(Box<ask::LineSketchStyleProperties>),
    #[ooxml(child = "a14:compatExt")]
    CompatExt(Box<a14::CompatExt>),
    #[ooxml(child = "a15:backgroundPr")]
    BackgroundPr(Box<a15::BackgroundPr>),
    #[ooxml(child = "a16:creationId")]
    CreationId(Box<a16::CreationId>),
    #[ooxml(child = "a16:predDERef")]
    PredDERef(Box<a16::PredecessorDrawingElementReference>),
    #[ooxml(child = "adec:decorative")]
    Decorative(Box<adec::Decorative>),
    #[ooxml(child = "aclsh:classification")]
    Classification(Box<aclsh::ClassificationOutcome>),
    #[ooxml(child = "asl:scriptLink")]
    ScriptLink(Box<asl::ScriptLink>),
    #[ooxml(child = "a14:cameraTool")]
    CameraTool(Box<a14::CameraTool>),
    #[ooxml(child = "a15:signatureLine")]
    SignatureLine(Box<a15::SignatureLine>),
    #[ooxml(child = "a15:objectPr")]
    ObjectPr(Box<a15::ObjectPr>),
    #[ooxml(child = "alf:liveFeedProps")]
    LiveFeedProps(Box<alf::LiveFeedProperties>),
    #[ooxml(child = "aif:imageFormula")]
    ImageFormula(Box<aif::ImageFormula>),
    #[ooxml(child = "a14:imgProps")]
    ImgProps(Box<a14::Photo>),
    #[ooxml(child = "a14:useLocalDpi")]
    UseLocalDpi(Box<a14::UseLocalDpi>),
    #[ooxml(child = "asvg:svgBlip")]
    SvgBlip(Box<asvg::SVGBlip>),
    #[ooxml(child = "a1611:picAttrSrcUrl")]
    PicAttrSrcUrl(Box<a1611::PictureAttributionSourceURL>),
    #[ooxml(child = "aoe:oembedShared")]
    OembedShared(Box<aoe::OEmbedShared>),
    #[ooxml(child = "p228:taskDetails")]
    TaskDetails(Box<p228::TaskDetails>),
    #[ooxml(child = "p223:reactions")]
    Reactions(Box<p223::Reactions>),
    #[ooxml(child = "p14:laserTraceLst")]
    LaserTraceLst(Box<p14::LaserTraceList>),
    #[ooxml(child = "p14:showEvtLst")]
    ShowEvtLst(Box<p14::ShowEventRecordList>),
    #[ooxml(child = "p188:commentRel")]
    CommentRel(Box<p188::CommentRelationship>),
    #[ooxml(child = "p14:creationId")]
    CreationId2(Box<p14::RandomId>),
    #[ooxml(child = "p14:browseMode")]
    BrowseMode(Box<p14::BrowseMode>),
    #[ooxml(child = "p14:laserClr")]
    LaserClr(Box<a::Color>),
    #[ooxml(child = "p14:showMediaCtrls")]
    ShowMediaCtrls(Box<p14::ShowMediaControls>),
    #[ooxml(child = "p15:presenceInfo")]
    PresenceInfo(Box<p15::PresenceInfo>),
    #[ooxml(child = "p15:threadingInfo")]
    ThreadingInfo(Box<p15::CommentThreading>),
    #[ooxml(child = "p15:sldGuideLst")]
    SldGuideLst(Box<p15::ExtendedGuideList>),
    #[ooxml(child = "p14:media")]
    Media(Box<p14::Media>),
    #[ooxml(child = "p14:modId")]
    ModId(Box<p14::RandomId>),
    #[ooxml(child = "p14:sectionPr")]
    SectionPr(Box<p14::SectionProperties>),
    #[ooxml(child = "p14:sectionLst")]
    SectionLst(Box<p14::SectionList>),
    #[ooxml(child = "p15:notesGuideLst")]
    NotesGuideLst(Box<p15::ExtendedGuideList>),
    #[ooxml(child = "p14:discardImageEditData")]
    DiscardImageEditData(Box<p14::DiscardImageEditData>),
    #[ooxml(child = "p14:defaultImageDpi")]
    DefaultImageDpi(Box<p14::DefaultImageDpi>),
    #[ooxml(child = "a14:m")]
    M(Box<a14::TextMath>),
    #[ooxml(child = "p15:chartTrackingRefBased")]
    ChartTrackingRefBased(Box<p15::ChartTrackingRefBased>),
    #[ooxml(child = "p232:phTypeExt")]
    PhTypeExt(Box<p232::PlaceholderTypeExtension>),
    #[ooxml(child = "a14:cpLocks")]
    CpLocks(Box<a14::ContentPartLocking>),
    #[ooxml(child = "a14:contentPart")]
    ContentPart(Box<a14::GvmlContentPart>),
    #[ooxml(child = "a14:nvContentPartPr")]
    NvContentPartPr(Box<a14::GvmlContentPartNonVisual>),
    #[ooxml(child = "cdr14:cNvContentPartPr")]
    CNvContentPartPr(Box<a14::NonVisualInkContentPartProperties>),
    #[ooxml(child = "a14:cNvContentPartPr")]
    CNvContentPartPr2(Box<a14::NonVisualInkContentPartProperties>),
    #[ooxml(child = "p14:cNvContentPartPr")]
    CNvContentPartPr3(Box<a14::NonVisualInkContentPartProperties>),
    #[ooxml(child = "a14:imgEffect")]
    ImgEffect(Box<a14::PictureEffect>),
    #[ooxml(child = "a14:backgroundRemoval")]
    BackgroundRemoval(Box<a14::PictureEffectBackgroundRemoval>),
    #[ooxml(child = "a14:backgroundMark")]
    BackgroundMark(Box<a14::PictureEffectBackgroundRemovalBackgroundMark>),
    #[ooxml(child = "a14:foregroundMark")]
    ForegroundMark(Box<a14::PictureEffectBackgroundRemovalForegroundMark>),
    #[ooxml(child = "a14:artisticBlur")]
    ArtisticBlur(Box<a14::PictureEffectBlur>),
    #[ooxml(child = "a14:brightnessContrast")]
    BrightnessContrast(Box<a14::PictureEffectBrightnessContrast>),
    #[ooxml(child = "a14:artisticCement")]
    ArtisticCement(Box<a14::PictureEffectCement>),
    #[ooxml(child = "a14:artisticChalkSketch")]
    ArtisticChalkSketch(Box<a14::PictureEffectChalkSketch>),
    #[ooxml(child = "a14:colorTemperature")]
    ColorTemperature(Box<a14::PictureEffectColorTemperature>),
    #[ooxml(child = "a14:artisticCrisscrossEtching")]
    ArtisticCrisscrossEtching(Box<a14::PictureEffectCrisscrossEtching>),
    #[ooxml(child = "a14:artisticCutout")]
    ArtisticCutout(Box<a14::PictureEffectCutout>),
    #[ooxml(child = "a14:artisticFilmGrain")]
    ArtisticFilmGrain(Box<a14::PictureEffectFilmGrain>),
    #[ooxml(child = "a14:artisticGlass")]
    ArtisticGlass(Box<a14::PictureEffectGlass>),
    #[ooxml(child = "a14:artisticGlowDiffused")]
    ArtisticGlowDiffused(Box<a14::PictureEffectGlowDiffused>),
    #[ooxml(child = "a14:artisticGlowEdges")]
    ArtisticGlowEdges(Box<a14::PictureEffectGlowEdges>),
    #[ooxml(child = "a14:artisticLightScreen")]
    ArtisticLightScreen(Box<a14::PictureEffectLightScreen>),
    #[ooxml(child = "a14:artisticLineDrawing")]
    ArtisticLineDrawing(Box<a14::PictureEffectLineDrawing>),
    #[ooxml(child = "a14:artisticMarker")]
    ArtisticMarker(Box<a14::PictureEffectMarker>),
    #[ooxml(child = "a14:artisticMosiaicBubbles")]
    ArtisticMosiaicBubbles(Box<a14::PictureEffectMosiaicBubbles>),
    #[ooxml(child = "a14:artisticPaintBrush")]
    ArtisticPaintBrush(Box<a14::PictureEffectPaintBrush>),
    #[ooxml(child = "a14:artisticPaintStrokes")]
    ArtisticPaintStrokes(Box<a14::PictureEffectPaintStrokes>),
    #[ooxml(child = "a14:artisticPastelsSmooth")]
    ArtisticPastelsSmooth(Box<a14::PictureEffectPastelsSmooth>),
    #[ooxml(child = "a14:artisticPencilGrayscale")]
    ArtisticPencilGrayscale(Box<a14::PictureEffectPencilGrayscale>),
    #[ooxml(child = "a14:artisticPencilSketch")]
    ArtisticPencilSketch(Box<a14::PictureEffectPencilSketch>),
    #[ooxml(child = "a14:artisticPhotocopy")]
    ArtisticPhotocopy(Box<a14::PictureEffectPhotocopy>),
    #[ooxml(child = "a14:artisticPlasticWrap")]
    ArtisticPlasticWrap(Box<a14::PictureEffectPlasticWrap>),
    #[ooxml(child = "a14:saturation")]
    Saturation(Box<a14::PictureEffectSaturation>),
    #[ooxml(child = "a14:sharpenSoften")]
    SharpenSoften(Box<a14::PictureEffectSharpenSoften>),
    #[ooxml(child = "a14:artisticTexturizer")]
    ArtisticTexturizer(Box<a14::PictureEffectTexturizer>),
    #[ooxml(child = "a14:artisticWatercolorSponge")]
    ArtisticWatercolorSponge(Box<a14::PictureEffectWatercolorSponge>),
    #[ooxml(child = "a14:imgLayer")]
    ImgLayer(Box<a14::PictureLayer>),
    #[ooxml(child = "am3d:attrSrcUrl")]
    AttrSrcUrl(Box<a1611::PictureAttributionSourceURL>),
    #[ooxml(child = "a16:cxnDERefs")]
    CxnDERefs(Box<a16::ConnectableReferences>),
    #[ooxml(child = "a16:rowId")]
    RowId(Box<a16::Identifier>),
    #[ooxml(child = "a16:colId")]
    ColId(Box<a16::Identifier>),
    #[ooxml(child = "am3d:blip")]
    Blip(Box<a::Blip>),
    #[ooxml(child = "oac:blipFill")]
    BlipFill(Box<a::BlipFillProperties>),
    #[ooxml(child = "oac:bounds")]
    Bounds(Box<a::BoundRect>),
    #[ooxml(child = "am3d:clr")]
    Clr(Box<a::Color>),
    #[ooxml(child = "p15:clr")]
    Clr2(Box<a::Color>),
    #[ooxml(child = "cx:clrMapOvr")]
    ClrMapOvr(Box<a::ColorMapping>),
    #[ooxml(child = "oac:stCxn")]
    StCxn(Box<a::Connection>),
    #[ooxml(child = "oac:endCxn")]
    EndCxn(Box<a::Connection>),
    #[ooxml(child = "oac:fontRef")]
    FontRef(Box<a::FontReference>),
    #[ooxml(child = "dsp:grpSpPr")]
    GrpSpPr(Box<a::GroupShapeProperties>),
    #[ooxml(child = "oac:grpSpPr")]
    GrpSpPr2(Box<oac::ResetGroupShapeProperties>),
    #[ooxml(child = "oac:lineProps")]
    LineProps(Box<a::LineProperties>),
    #[ooxml(child = "dsp:cNvPr")]
    CNvPr2(Box<a::NonVisualDrawingProps>),
    #[ooxml(child = "cdr14:cNvPr")]
    CNvPr3(Box<a::NonVisualDrawingProps>),
    #[ooxml(child = "a14:cNvPr")]
    CNvPr4(Box<a::NonVisualDrawingProps>),
    #[ooxml(child = "oac:cNvPr")]
    CNvPr5(Box<oac::ModifyNonVisualDrawingProps>),
    #[ooxml(child = "p14:cNvPr")]
    CNvPr6(Box<a::NonVisualDrawingProps>),
    #[ooxml(child = "dsp:cNvSpPr")]
    CNvSpPr(Box<a::NonVisualDrawingShapeProps>),
    #[ooxml(child = "dsp:cNvGrpSpPr")]
    CNvGrpSpPr(Box<a::NonVisualGroupDrawingShapeProps>),
    #[ooxml(child = "oac:cNvGrpSpPr")]
    CNvGrpSpPr2(Box<oac::ModifyNonVisualGroupDrawingShapeProps>),
    #[ooxml(child = "dsp:extLst")]
    ExtLst(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "cdr14:extLst")]
    ExtLst2(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "a14:extLst")]
    ExtLst3(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "pic14:extLst")]
    ExtLst4(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "sle:extLst")]
    ExtLst5(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "cs:extLst")]
    ExtLst6(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "tsle:extLst")]
    ExtLst7(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "am3d:extLst")]
    ExtLst8(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "aanim:extLst")]
    ExtLst9(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "a3danim:extLst")]
    ExtLst10(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "ask:extLst")]
    ExtLst11(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "alf:extLst")]
    ExtLst12(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "aoe:extLst")]
    ExtLst13(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "asl:extLst")]
    ExtLst14(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "thm15:extLst")]
    ExtLst15(Box<a::OfficeArtExtensionList>),
    #[ooxml(child = "oac:off")]
    Off(Box<a::Point2D>),
    #[ooxml(child = "p188:pos")]
    Pos(Box<a::Point2D>),
    #[ooxml(child = "am3d:pos")]
    Pos2(Box<a::Point3D>),
    #[ooxml(child = "am3d:lookAt")]
    LookAt(Box<a::Point3D>),
    #[ooxml(child = "am3d:sx")]
    Sx(Box<a::Ratio>),
    #[ooxml(child = "am3d:sy")]
    Sy(Box<a::Ratio>),
    #[ooxml(child = "am3d:sz")]
    Sz(Box<a::Ratio>),
    #[ooxml(child = "c14:spPr")]
    SpPr2(Box<a::ShapeProperties>),
    #[ooxml(child = "dsp:spPr")]
    SpPr3(Box<a::ShapeProperties>),
    #[ooxml(child = "cs:spPr")]
    SpPr4(Box<a::ShapeProperties>),
    #[ooxml(child = "oac:spPr")]
    SpPr5(Box<a::ShapeProperties>),
    #[ooxml(child = "c16:spPr")]
    SpPr6(Box<a::ShapeProperties>),
    #[ooxml(child = "cx:spPr")]
    SpPr7(Box<a::ShapeProperties>),
    #[ooxml(child = "dgm1612:spPr")]
    SpPr8(Box<a::ShapeProperties>),
    #[ooxml(child = "am3d:spPr")]
    SpPr9(Box<a::ShapeProperties>),
    #[ooxml(child = "dsp:style")]
    Style(Box<a::ShapeStyle>),
    #[ooxml(child = "pic14:style")]
    Style2(Box<a::ShapeStyle>),
    #[ooxml(child = "cx:minColor")]
    MinColor(Box<a::SolidColorFillProperties>),
    #[ooxml(child = "cx:midColor")]
    MidColor(Box<a::SolidColorFillProperties>),
    #[ooxml(child = "cx:maxColor")]
    MaxColor(Box<a::SolidColorFillProperties>),
    #[ooxml(child = "oac:lnRef")]
    LnRef(Box<a::StyleMatrixReference>),
    #[ooxml(child = "oac:fillRef")]
    FillRef(Box<a::StyleMatrixReference>),
    #[ooxml(child = "oac:effectRef")]
    EffectRef(Box<a::StyleMatrixReference>),
    #[ooxml(child = "dsp:txBody")]
    TxBody(Box<a::TextBody>),
    #[ooxml(child = "cx:rich")]
    Rich(Box<a::TextBody>),
    #[ooxml(child = "cx:txPr")]
    TxPr(Box<a::TextBody>),
    #[ooxml(child = "p188:txBody")]
    TxBody2(Box<a::TextBody>),
    #[ooxml(child = "cs:bodyPr")]
    BodyPr(Box<a::TextBodyProperties>),
    #[ooxml(child = "oac:bodyPr")]
    BodyPr2(Box<a::TextBodyProperties>),
    #[ooxml(child = "cs:defRPr")]
    DefRPr(Box<a::TextCharacterProperties>),
    #[ooxml(child = "oac:pPr")]
    PPr(Box<a::TextParagraphProperties>),
    #[ooxml(child = "dsp:txXfrm")]
    TxXfrm(Box<a::Transform2D>),
    #[ooxml(child = "cdr14:xfrm")]
    Xfrm(Box<a::Transform2D>),
    #[ooxml(child = "a14:xfrm")]
    Xfrm2(Box<a::Transform2D>),
    #[ooxml(child = "oac:xfrm")]
    Xfrm3(Box<a::Transform2D>),
    #[ooxml(child = "p14:xfrm")]
    Xfrm4(Box<a::Transform2D>),
    #[ooxml(child = "am3d:preTrans")]
    PreTrans(Box<a::Vector3D>),
    #[ooxml(child = "am3d:postTrans")]
    PostTrans(Box<a::Vector3D>),
    #[ooxml(child = "am3d:up")]
    Up(Box<a::Vector3D>),
    #[ooxml(child = "aanim:animPr")]
    AnimPr(Box<aanim::AnimationProperties>),
    #[ooxml(child = "a3danim:animPr")]
    AnimPr2(Box<aanim::AnimationProperties>),
    #[ooxml(child = "alf:Blur")]
    Blur(Box<alf::BackgroundBlurProperties>),
    #[ooxml(child = "alf:Custom")]
    Custom(Box<alf::BackgroundCustomProperties>),
    #[ooxml(child = "alf:Normal")]
    Normal(Box<alf::BackgroundNormalProperties>),
    #[ooxml(child = "alf:Removed")]
    Removed(Box<alf::BackgroundRemovedProperties>),
    #[ooxml(child = "alf:backgroundProps")]
    BackgroundProps(Box<alf::LiveFeedBackgroundProperties>),
    #[ooxml(child = "am3d:ambientLight")]
    AmbientLight(Box<am3d::AmbientLight>),
    #[ooxml(child = "am3d:dirLight")]
    DirLight(Box<am3d::DirectionalLight>),
    #[ooxml(child = "am3d:model3d")]
    Model3d(Box<am3d::Model3D>),
    #[ooxml(child = "am3d:camera")]
    Camera(Box<am3d::Model3DCamera>),
    #[ooxml(child = "am3d:ext")]
    Ext(Box<am3d::Model3DExtension>),
    #[ooxml(child = "am3d:raster")]
    Raster(Box<am3d::Model3DRaster>),
    #[ooxml(child = "am3d:trans")]
    Trans(Box<am3d::Model3DTransform>),
    #[ooxml(child = "am3d:objViewport")]
    ObjViewport(Box<am3d::ObjectViewport>),
    #[ooxml(child = "am3d:orthographic")]
    Orthographic(Box<am3d::OrthographicProjection>),
    #[ooxml(child = "am3d:perspective")]
    Perspective(Box<am3d::PerspectiveProjection>),
    #[ooxml(child = "am3d:ptLight")]
    PtLight(Box<am3d::PointLight>),
    #[ooxml(child = "am3d:meterPerModelUnit")]
    MeterPerModelUnit(Box<am3d::PositiveRatio>),
    #[ooxml(child = "am3d:illuminance")]
    Illuminance(Box<am3d::PositiveRatio>),
    #[ooxml(child = "am3d:intensity")]
    Intensity(Box<am3d::PositiveRatio>),
    #[ooxml(child = "am3d:rot")]
    Rot(Box<am3d::Rotate3D>),
    #[ooxml(child = "am3d:scale")]
    Scale(Box<am3d::Scale3D>),
    #[ooxml(child = "am3d:spotLight")]
    SpotLight(Box<am3d::SpotLight>),
    #[ooxml(child = "am3d:unkLight")]
    UnkLight(Box<am3d::UnknownLight>),
    #[ooxml(child = "am3d:winViewport")]
    WinViewport(Box<am3d::WindowViewport>),
    #[ooxml(child = "ask:lineSketchNone")]
    LineSketchNone(Box<ask::Empty>),
    #[ooxml(child = "ask:lineSketchCurved")]
    LineSketchCurved(Box<ask::Empty>),
    #[ooxml(child = "ask:lineSketchFreehand")]
    LineSketchFreehand(Box<ask::Empty>),
    #[ooxml(child = "ask:lineSketchScribble")]
    LineSketchScribble(Box<ask::Empty>),
    #[ooxml(child = "ask:type")]
    Type(Box<ask::LineSketchTypeProperties>),
    #[ooxml(child = "ask:seed", simple)]
    Seed(String),
    #[ooxml(child = "c14:dropZoneFilter")]
    DropZoneFilter(Box<c14::BooleanFalse>),
    #[ooxml(child = "c14:dropZoneCategories")]
    DropZoneCategories(Box<c14::BooleanFalse>),
    #[ooxml(child = "c14:dropZoneData")]
    DropZoneData(Box<c14::BooleanFalse>),
    #[ooxml(child = "c14:dropZoneSeries")]
    DropZoneSeries(Box<c14::BooleanFalse>),
    #[ooxml(child = "c14:dropZonesVisible")]
    DropZonesVisible(Box<c14::BooleanFalse>),
    #[ooxml(child = "c14:inSketchMode")]
    InSketchMode(Box<c14::BooleanFalse>),
    #[ooxml(child = "c14:showSketchBtn")]
    ShowSketchBtn(Box<c14::BooleanTrue>),
    #[ooxml(child = "c14:style")]
    Style3(Box<c14::Style>),
    #[ooxml(child = "c15:categoryFilterException")]
    CategoryFilterException(Box<c15::CategoryFilterException>),
    #[ooxml(child = "c15:dlblFTEntry")]
    DlblFTEntry(Box<c15::DataLabelFieldTableEntry>),
    #[ooxml(child = "c16:showExpandCollapseFieldButtons")]
    ShowExpandCollapseFieldButtons(Box<c16::BooleanFalse>),
    #[ooxml(child = "c16:categoryFilterException")]
    CategoryFilterException2(Box<c16::CategoryFilterException>),
    #[ooxml(child = "c16:ptentry")]
    Ptentry(Box<c16::ChartDataPointUniqueIDMapEntry>),
    #[ooxml(child = "c16:uniqueID")]
    UniqueID(Box<c16::ChartUniqueID>),
    #[ooxml(child = "c16:literalDataChart")]
    LiteralDataChart(Box<c16::LiteralDataChart>),
    #[ooxml(child = "c16:filteredLitCache")]
    FilteredLitCache(Box<c16::MultiLvlStrFilteredLiteralCache>),
    #[ooxml(child = "c16:filteredLitCache")]
    NumFilteredLiteralCache(Box<c16::NumFilteredLiteralCache>),
    #[ooxml(child = "c16:pivotOptions16")]
    PivotOptions16(Box<c16::PivotOptions16>),
    #[ooxml(child = "c16:filteredLitCache")]
    StrFilteredLiteralCache(Box<c16::StrFilteredLiteralCache>),
    #[ooxml(child = "c16r3:dataDisplayOptions16")]
    DataDisplayOptions16(Box<c16r3::DataDisplayOptions16>),
    #[ooxml(child = "c15:ser")]
    Ser(Box<c::AreaSer>),
    #[ooxml(child = "c15:cat")]
    Cat(Box<c::AxDataSource>),
    #[ooxml(child = "c15:invertIfNegative")]
    InvertIfNegative(Box<c::Boolean>),
    #[ooxml(child = "c15:bubble3D")]
    Bubble3D(Box<c::Boolean>),
    #[ooxml(child = "c16:invertIfNegative")]
    InvertIfNegative2(Box<c::Boolean>),
    #[ooxml(child = "c16:bubble3D")]
    Bubble3D2(Box<c::Boolean>),
    #[ooxml(child = "c15:dLbl")]
    DLbl(Box<c::DLbl>),
    #[ooxml(child = "c16:dLbl")]
    DLbl2(Box<c::DLbl>),
    #[ooxml(child = "c15:marker")]
    Marker(Box<c::Marker>),
    #[ooxml(child = "c16:marker")]
    Marker2(Box<c::Marker>),
    #[ooxml(child = "c16:multiLvlStrCache")]
    MultiLvlStrCache(Box<c::MultiLvlStrData>),
    #[ooxml(child = "c16ac:multiLvlStrLit")]
    MultiLvlStrLit(Box<c::MultiLvlStrData>),
    #[ooxml(child = "c16:numCache")]
    NumCache(Box<c::NumData>),
    #[ooxml(child = "c15:dlblRangeCache")]
    DlblRangeCache(Box<c::StrData>),
    #[ooxml(child = "c15:dlblFieldTableCache")]
    DlblFieldTableCache(Box<c::StrData>),
    #[ooxml(child = "c16:strCache")]
    StrCache(Box<c::StrData>),
    #[ooxml(child = "c15:explosion")]
    Explosion(Box<c::UnsignedInt>),
    #[ooxml(child = "c16:explosion")]
    Explosion2(Box<c::UnsignedInt>),
    #[ooxml(child = "cx:idx")]
    Idx(Box<c::UnsignedInt>),
    #[ooxml(child = "cdr14:nvPr")]
    NvPr(Box<cdr14::ApplicationNonVisualDrawingProps>),
    #[ooxml(child = "cdr14:contentPart")]
    ContentPart2(Box<cdr14::ContentPart>),
    #[ooxml(child = "cdr14:nvContentPartPr")]
    NvContentPartPr2(Box<cdr14::ContentPartNonVisual>),
    #[ooxml(child = "com14:compatSp")]
    CompatSp(Box<com14::CompatShape>),
    #[ooxml(child = "comp:legacyDrawing")]
    LegacyDrawing(Box<comp::Compat>),
    #[ooxml(child = "cs:categoryAxis")]
    CategoryAxis(Box<cs::AxisProps>),
    #[ooxml(child = "cs:seriesAxis")]
    SeriesAxis(Box<cs::AxisProps>),
    #[ooxml(child = "cs:valueAxis")]
    ValueAxis(Box<cs::AxisProps>),
    #[ooxml(child = "cs:chartStyle")]
    ChartStyle(Box<cs::ChartStyle>),
    #[ooxml(child = "cs:colorStyle")]
    ColorStyle(Box<cs::ColorStyle>),
    #[ooxml(child = "cs:variation")]
    Variation(Box<cs::ColorStyleVariation>),
    #[ooxml(child = "cs:dataLabels")]
    DataLabels(Box<cs::DataLabelsProps>),
    #[ooxml(child = "cs:dataSeries")]
    DataSeries(Box<cs::DataSeriesProps>),
    #[ooxml(child = "cs:dataTable")]
    DataTable(Box<cs::DataTableProps>),
    #[ooxml(child = "cs:fontRef")]
    FontRef2(Box<cs::FontReference>),
    #[ooxml(child = "cs:legend")]
    Legend(Box<cs::LegendProps>),
    #[ooxml(child = "cs:dataPointMarkerLayout")]
    DataPointMarkerLayout(Box<cs::MarkerLayout>),
    #[ooxml(child = "cs:styleClr")]
    StyleClr(Box<cs::StyleColor>),
    #[ooxml(child = "cs:axisTitle")]
    AxisTitle(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:chartArea")]
    ChartArea(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:dataLabel")]
    DataLabel(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:dataLabelCallout")]
    DataLabelCallout(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:dataPoint")]
    DataPoint(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:dataPoint3D")]
    DataPoint3D(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:dataPointLine")]
    DataPointLine(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:dataPointMarker")]
    DataPointMarker(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:dataPointWireframe")]
    DataPointWireframe(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:downBar")]
    DownBar(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:dropLine")]
    DropLine(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:errorBar")]
    ErrorBar(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:floor")]
    Floor(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:gridlineMajor")]
    GridlineMajor(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:gridlineMinor")]
    GridlineMinor(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:hiLoLine")]
    HiLoLine(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:leaderLine")]
    LeaderLine(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:plotArea")]
    PlotArea(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:plotArea3D")]
    PlotArea3D(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:seriesLine")]
    SeriesLine(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:title")]
    Title(Box<cs::TitleProps>),
    #[ooxml(child = "cs:trendline")]
    Trendline(Box<cs::TrendlineProps>),
    #[ooxml(child = "cs:trendlineLabel")]
    TrendlineLabel(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:upBar")]
    UpBar(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:wall")]
    Wall(Box<cs::StyleEntry>),
    #[ooxml(child = "cs:lnRef")]
    LnRef2(Box<cs::StyleReference>),
    #[ooxml(child = "cs:fillRef")]
    FillRef2(Box<cs::StyleReference>),
    #[ooxml(child = "cs:effectRef")]
    EffectRef2(Box<cs::StyleReference>),
    #[ooxml(child = "cs:view3D")]
    View3D(Box<cs::View3DProps>),
    #[ooxml(child = "cx:address")]
    Address(Box<cx::Address>),
    #[ooxml(child = "cx:aggregation")]
    Aggregation(Box<cx::Aggregation>),
    #[ooxml(child = "cx:axis")]
    Axis(Box<cx::Axis>),
    #[ooxml(child = "cx:title")]
    Title2(Box<cx::AxisTitle>),
    #[ooxml(child = "cx:units")]
    Units(Box<cx::AxisUnits>),
    #[ooxml(child = "cx:unitsLabel")]
    UnitsLabel(Box<cx::AxisUnitsLabel>),
    #[ooxml(child = "cx:binning")]
    Binning(Box<cx::Binning>),
    #[ooxml(child = "cx:catScaling")]
    CatScaling(Box<cx::CategoryAxisScaling>),
    #[ooxml(child = "cx:chart")]
    Chart(Box<cx::RelId>),
    #[ooxml(child = "cx:chartData")]
    ChartData(Box<cx::ChartData>),
    #[ooxml(child = "cx:chartSpace")]
    ChartSpace(Box<cx::ChartSpace>),
    #[ooxml(child = "cx:clear")]
    Clear(Box<cx::Clear>),
    #[ooxml(child = "cx:copyrights")]
    Copyrights(Box<cx::Copyrights>),
    #[ooxml(child = "cx:data")]
    Data(Box<cx::Data>),
    #[ooxml(child = "cx:dataId")]
    DataId(Box<cx::DataId>),
    #[ooxml(child = "cx:dataLabel")]
    DataLabel2(Box<cx::DataLabel>),
    #[ooxml(child = "cx:dataLabelHidden")]
    DataLabelHidden(Box<cx::DataLabelHidden>),
    #[ooxml(child = "cx:visibility")]
    Visibility(Box<cx::DataLabelVisibilities>),
    #[ooxml(child = "cx:dataLabels")]
    DataLabels2(Box<cx::DataLabels>),
    #[ooxml(child = "cx:dataPt")]
    DataPt(Box<cx::DataPoint>),
    #[ooxml(child = "cx:ext")]
    Ext2(Box<cx::Extension>),
    #[ooxml(child = "cx:extLst")]
    ExtLst16(Box<cx::ExtensionList>),
    #[ooxml(child = "cx:externalData")]
    ExternalData(Box<cx::ExternalData>),
    #[ooxml(child = "cx:extremeValue")]
    ExtremeValue(Box<cx::ExtremeValueColorPosition>),
    #[ooxml(child = "cx:fmtOvr")]
    FmtOvr(Box<cx::FormatOverride>),
    #[ooxml(child = "cx:fmtOvrs")]
    FmtOvrs(Box<cx::FormatOverrides>),
    #[ooxml(child = "cx:f")]
    F(Box<cx::Formula>),
    #[ooxml(child = "cx:nf")]
    Nf(Box<cx::Formula>),
    #[ooxml(child = "cx:geoCache")]
    GeoCache(Box<cx::GeoCache>),
    #[ooxml(child = "cx:geoChildEntities")]
    GeoChildEntities(Box<cx::GeoChildEntities>),
    #[ooxml(child = "cx:geoChildEntitiesQuery")]
    GeoChildEntitiesQuery(Box<cx::GeoChildEntitiesQuery>),
    #[ooxml(child = "cx:geoChildEntitiesQueryResult")]
    GeoChildEntitiesQueryResult(Box<cx::GeoChildEntitiesQueryResult>),
    #[ooxml(child = "cx:geoChildEntitiesQueryResults")]
    GeoChildEntitiesQueryResults(Box<cx::GeoChildEntitiesQueryResults>),
    #[ooxml(child = "cx:geoChildTypes")]
    GeoChildTypes(Box<cx::GeoChildTypes>),
    #[ooxml(child = "cx:geoData")]
    GeoData(Box<cx::GeoData>),
    #[ooxml(child = "cx:geoDataEntityQuery")]
    GeoDataEntityQuery(Box<cx::GeoDataEntityQuery>),
    #[ooxml(child = "cx:geoDataEntityQueryResult")]
    GeoDataEntityQueryResult(Box<cx::GeoDataEntityQueryResult>),
    #[ooxml(child = "cx:geoDataEntityQueryResults")]
    GeoDataEntityQueryResults(Box<cx::GeoDataEntityQueryResults>),
    #[ooxml(child = "cx:geoDataPointQuery")]
    GeoDataPointQuery(Box<cx::GeoDataPointQuery>),
    #[ooxml(child = "cx:geoDataPointToEntityQuery")]
    GeoDataPointToEntityQuery(Box<cx::GeoDataPointToEntityQuery>),
    #[ooxml(child = "cx:geoDataPointToEntityQueryResult")]
    GeoDataPointToEntityQueryResult(Box<cx::GeoDataPointToEntityQueryResult>),
    #[ooxml(child = "cx:geoDataPointToEntityQueryResults")]
    GeoDataPointToEntityQueryResults(Box<cx::GeoDataPointToEntityQueryResults>),
    #[ooxml(child = "cx:geoEntity")]
    GeoEntity(Box<cx::GeoEntity>),
    #[ooxml(child = "cx:geoHierarchyEntity")]
    GeoHierarchyEntity(Box<cx::GeoHierarchyEntity>),
    #[ooxml(child = "cx:geoLocation")]
    GeoLocation(Box<cx::GeoLocation>),
    #[ooxml(child = "cx:geoLocationQuery")]
    GeoLocationQuery(Box<cx::GeoLocationQuery>),
    #[ooxml(child = "cx:geoLocationQueryResult")]
    GeoLocationQueryResult(Box<cx::GeoLocationQueryResult>),
    #[ooxml(child = "cx:geoLocationQueryResults")]
    GeoLocationQueryResults(Box<cx::GeoLocationQueryResults>),
    #[ooxml(child = "cx:geoLocations")]
    GeoLocations(Box<cx::GeoLocations>),
    #[ooxml(child = "cx:geoParentEntitiesQuery")]
    GeoParentEntitiesQuery(Box<cx::GeoParentEntitiesQuery>),
    #[ooxml(child = "cx:geoParentEntitiesQueryResult")]
    GeoParentEntitiesQueryResult(Box<cx::GeoParentEntitiesQueryResult>),
    #[ooxml(child = "cx:geoParentEntitiesQueryResults")]
    GeoParentEntitiesQueryResults(Box<cx::GeoParentEntitiesQueryResults>),
    #[ooxml(child = "cx:geoParentEntity")]
    GeoParentEntity(Box<cx::GeoParentEntity>),
    #[ooxml(child = "cx:geoPolygon")]
    GeoPolygon(Box<cx::GeoPolygon>),
    #[ooxml(child = "cx:geoPolygons")]
    GeoPolygons(Box<cx::GeoPolygons>),
    #[ooxml(child = "cx:geography")]
    Geography(Box<cx::Geography>),
    #[ooxml(child = "cx:majorGridlines")]
    MajorGridlines(Box<cx::Gridlines>),
    #[ooxml(child = "cx:minorGridlines")]
    MinorGridlines(Box<cx::Gridlines>),
    #[ooxml(child = "cx:headerFooter")]
    HeaderFooter(Box<cx::HeaderFooter>),
    #[ooxml(child = "cx:legend")]
    Legend2(Box<cx::Legend>),
    #[ooxml(child = "cx:number")]
    Number(Box<cx::NumberColorPosition>),
    #[ooxml(child = "cx:numFmt")]
    NumFmt2(Box<cx::NumberFormat>),
    #[ooxml(child = "cx:numDim")]
    NumDim(Box<cx::NumericDimension>),
    #[ooxml(child = "cx:lvl")]
    Lvl(Box<cx::NumericLevel>),
    #[ooxml(child = "cx:pt")]
    Pt(Box<cx::NumericValue>),
    #[ooxml(child = "cx:offset")]
    Offset(Box<cx::Offset>),
    #[ooxml(child = "cx:pageMargins")]
    PageMargins(Box<cx::PageMargins>),
    #[ooxml(child = "cx:pageSetup")]
    PageSetup(Box<cx::PageSetup>),
    #[ooxml(child = "cx:parentLabelLayout")]
    ParentLabelLayout(Box<cx::ParentLabelLayout>),
    #[ooxml(child = "cx:percent")]
    Percent(Box<cx::PercentageColorPosition>),
    #[ooxml(child = "cx:plotArea")]
    PlotArea2(Box<cx::PlotArea>),
    #[ooxml(child = "cx:plotAreaRegion")]
    PlotAreaRegion(Box<cx::PlotAreaRegion>),
    #[ooxml(child = "cx:plotSurface")]
    PlotSurface(Box<cx::PlotSurface>),
    #[ooxml(child = "cx:printSettings")]
    PrintSettings(Box<cx::PrintSettings>),
    #[ooxml(child = "cx:regionLabelLayout")]
    RegionLabelLayout(Box<cx::RegionLabelLayout>),
    #[ooxml(child = "cx:series")]
    Series(Box<cx::Series>),
    #[ooxml(child = "cx:layoutPr")]
    LayoutPr(Box<cx::SeriesLayoutProperties>),
    #[ooxml(child = "cx:statistics")]
    Statistics(Box<cx::Statistics>),
    #[ooxml(child = "cx:strDim")]
    StrDim(Box<cx::StringDimension>),
    #[ooxml(child = "cx:subtotals")]
    Subtotals(Box<cx::Subtotals>),
    #[ooxml(child = "cx:tx")]
    Tx2(Box<cx::Text>),
    #[ooxml(child = "cx:txData")]
    TxData(Box<cx::TextData>),
    #[ooxml(child = "cx:tickLabels")]
    TickLabels(Box<cx::TickLabels>),
    #[ooxml(child = "cx:majorTickMarks")]
    MajorTickMarks(Box<cx::TickMarks>),
    #[ooxml(child = "cx:minorTickMarks")]
    MinorTickMarks(Box<cx::TickMarks>),
    #[ooxml(child = "cx:valScaling")]
    ValScaling(Box<cx::ValueAxisScaling>),
    #[ooxml(child = "cx:min")]
    Min(Box<cx::ValueColorEndPosition>),
    #[ooxml(child = "cx:max")]
    Max(Box<cx::ValueColorEndPosition>),
    #[ooxml(child = "cx:mid")]
    Mid(Box<cx::ValueColorMiddlePosition>),
    #[ooxml(child = "cx:valueColorPositions")]
    ValueColorPositions(Box<cx::ValueColorPositions>),
    #[ooxml(child = "cx:valueColors")]
    ValueColors(Box<cx::ValueColors>),
    #[ooxml(child = "cx:axisId", simple, value_attr = "val")]
    AxisId(String),
    #[ooxml(child = "cx:entityType", simple)]
    EntityType(String),
    #[ooxml(child = "dgm1611:buPr")]
    BuPr(Box<dgm1611::DiagramAutoBullet>),
    #[ooxml(child = "dgm1611:autoBuNodeInfo")]
    AutoBuNodeInfo(Box<dgm1611::NumberDiagramInfo>),
    #[ooxml(child = "dsp:drawing")]
    Drawing(Box<dsp::Drawing>),
    #[ooxml(child = "dsp:grpSp")]
    GrpSp(Box<dsp::GroupShape>),
    #[ooxml(child = "dsp:spTree")]
    SpTree(Box<dsp::GroupShape>),
    #[ooxml(child = "dsp:nvGrpSpPr")]
    NvGrpSpPr(Box<dsp::GroupShapeNonVisual>),
    #[ooxml(child = "dsp:sp")]
    Sp(Box<dsp::Shape>),
    #[ooxml(child = "dsp:nvSpPr")]
    NvSpPr(Box<dsp::ShapeNonVisual>),
    #[ooxml(child = "oac:compressPicPr")]
    CompressPicPr(Box<oac::CompressPictureProps>),
    #[ooxml(child = "oac:cxnSpMk")]
    CxnSpMk(Box<oac::ConnectorMoniker>),
    #[ooxml(child = "oac:cxnSpMkLst")]
    CxnSpMkLst(Box<oac::ConnectorMonikerList>),
    #[ooxml(child = "oac:dcMkLst")]
    DcMkLst(Box<oac::DocumentContextMonikerList>),
    #[ooxml(child = "oac:deMkLst")]
    DeMkLst(Box<oac::DrawingElementMonikerList>),
    #[ooxml(child = "oac:deMasterMkLst")]
    DeMasterMkLst(Box<oac::DrawingElementMonikerList>),
    #[ooxml(child = "oac:deSrcMkLst")]
    DeSrcMkLst(Box<oac::DrawingElementMonikerList>),
    #[ooxml(child = "oac:deTgtMkLst")]
    DeTgtMkLst(Box<oac::DrawingElementMonikerList>),
    #[ooxml(child = "oac:dePkg")]
    DePkg(Box<oac::DrawingElementPackage>),
    #[ooxml(child = "oac:dgMkLst")]
    DgMkLst(Box<oac::DrawingMonikerList>),
    #[ooxml(child = "oac:drSelLst")]
    DrSelLst(Box<oac::DrawingSelectionStgList>),
    #[ooxml(child = "oac:editorSelLst")]
    EditorSelLst(Box<oac::EditorSelectionStgList>),
    #[ooxml(child = "oac:geom")]
    Geom(Box<oac::Empty>),
    #[ooxml(child = "oac:fill")]
    Fill(Box<oac::Empty>),
    #[ooxml(child = "oac:ln")]
    Ln(Box<oac::Empty>),
    #[ooxml(child = "oac:effect")]
    Effect(Box<oac::Empty>),
    #[ooxml(child = "oac:scene3d")]
    Scene3d(Box<oac::Empty>),
    #[ooxml(child = "oac:sp3d")]
    Sp3d(Box<oac::Empty>),
    #[ooxml(child = "oac:extLst")]
    ExtLst17(Box<oac::Empty>),
    #[ooxml(child = "oac:bwMode")]
    BwMode(Box<oac::Empty>),
    #[ooxml(child = "oac:srcRect")]
    SrcRect(Box<oac::RelativeRectProps>),
    #[ooxml(child = "oac:fillMode")]
    FillMode(Box<oac::Empty>),
    #[ooxml(child = "oac:dpi")]
    Dpi(Box<oac::Empty>),
    #[ooxml(child = "oac:rotWithShape")]
    RotWithShape(Box<oac::Empty>),
    #[ooxml(child = "oac:noGrp")]
    NoGrp(Box<oac::Empty>),
    #[ooxml(child = "oac:noSelect")]
    NoSelect(Box<oac::Empty>),
    #[ooxml(child = "oac:noRot")]
    NoRot(Box<oac::Empty>),
    #[ooxml(child = "oac:noChangeAspect")]
    NoChangeAspect(Box<oac::Empty>),
    #[ooxml(child = "oac:noMove")]
    NoMove(Box<oac::Empty>),
    #[ooxml(child = "oac:noResize")]
    NoResize(Box<oac::Empty>),
    #[ooxml(child = "oac:noEditPoints")]
    NoEditPoints(Box<oac::Empty>),
    #[ooxml(child = "oac:noAdjustHandles")]
    NoAdjustHandles(Box<oac::Empty>),
    #[ooxml(child = "oac:noChangeArrowheads")]
    NoChangeArrowheads(Box<oac::Empty>),
    #[ooxml(child = "oac:noChangeShapeType")]
    NoChangeShapeType(Box<oac::Empty>),
    #[ooxml(child = "oac:lfPr")]
    LfPr(Box<oac::Empty>),
    #[ooxml(child = "oac:hlinkClick")]
    HlinkClick(Box<oac::Empty>),
    #[ooxml(child = "oac:hlinkHover")]
    HlinkHover(Box<oac::Empty>),
    #[ooxml(child = "oac:graphicFrameMk")]
    GraphicFrameMk(Box<oac::GraphicFrameMoniker>),
    #[ooxml(child = "oac:graphicFrameMkLst")]
    GraphicFrameMkLst(Box<oac::GraphicFrameMonikerList>),
    #[ooxml(child = "oac:graphicParentMkLst")]
    GraphicParentMkLst(Box<oac::GraphicParentMonikerList>),
    #[ooxml(child = "oac:grpCmd")]
    GrpCmd(Box<oac::GroupCommand>),
    #[ooxml(child = "oac:grpSpMk")]
    GrpSpMk(Box<oac::GroupShapeMoniker>),
    #[ooxml(child = "oac:grpSpMkLst")]
    GrpSpMkLst(Box<oac::GroupShapeMonikerList>),
    #[ooxml(child = "oac:hlinkMkLst")]
    HlinkMkLst(Box<oac::HyperlinkMonikerList>),
    #[ooxml(child = "oac:imgData", simple)]
    ImgData(String),
    #[ooxml(child = "oac:origImgData", simple)]
    OrigImgData(String),
    #[ooxml(child = "oac:sndData", simple)]
    SndData(String),
    #[ooxml(child = "oac:imgLink")]
    ImgLink(Box<oac::ImgLink>),
    #[ooxml(child = "oac:inkMk")]
    InkMk(Box<oac::InkMoniker>),
    #[ooxml(child = "oac:inkMkLst")]
    InkMkLst(Box<oac::InkMonikerList>),
    #[ooxml(child = "oac:model3DMkLst")]
    Model3DMkLst(Box<oac::Model3DMonikerList>),
    #[ooxml(child = "oac:hlink")]
    Hlink(Box<oac::ModifyHyperlinkProps>),
    #[ooxml(child = "oac:cNvCxnSpPr")]
    CNvCxnSpPr(Box<oac::ModifyNonVisualConnectorProps>),
    #[ooxml(child = "oac:cNvSpPr")]
    CNvSpPr2(Box<oac::ModifyNonVisualDrawingShapeProps>),
    #[ooxml(child = "oac:cNvGraphicFramePr")]
    CNvGraphicFramePr(Box<oac::ModifyNonVisualGraphicFrameProps>),
    #[ooxml(child = "oac:cNvInkPr")]
    CNvInkPr(Box<oac::ModifyNonVisualInkProps>),
    #[ooxml(child = "oac:cNvPicPr")]
    CNvPicPr(Box<oac::ModifyNonVisualPictureProps>),
    #[ooxml(child = "oac:style")]
    Style4(Box<oac::ModifyShapeStyleProps>),
    #[ooxml(child = "oac:picMk")]
    PicMk(Box<oac::PictureMoniker>),
    #[ooxml(child = "oac:picMkLst")]
    PicMkLst(Box<oac::PictureMonikerList>),
    #[ooxml(child = "oac:fillRect")]
    FillRect(Box<oac::RelativeRectProps>),
    #[ooxml(child = "oac:hlink")]
    ResetHyperlinkProps(Box<oac::ResetHyperlinkProps>),
    #[ooxml(child = "oac:cNvCxnSpPr")]
    ResetNonVisualConnectorProps(Box<oac::ResetNonVisualConnectorProps>),
    #[ooxml(child = "oac:cNvPicPr")]
    ResetNonVisualPictureProps(Box<oac::ResetNonVisualPictureProps>),
    #[ooxml(child = "oac:imgUrl")]
    ImgUrl(Box<oac::ResourceUrl>),
    #[ooxml(child = "oac:svgBlipMkLst")]
    SvgBlipMkLst(Box<oac::SVGBlipMonikerList>),
    #[ooxml(child = "oac:spMk")]
    SpMk(Box<oac::ShapeMoniker>),
    #[ooxml(child = "oac:spMkLst")]
    SpMkLst(Box<oac::ShapeMonikerList>),
    #[ooxml(child = "oac:spMkLst")]
    ShapePropsMonikerList(Box<oac::ShapePropsMonikerList>),
    #[ooxml(child = "oac:tcMkLst")]
    TcMkLst(Box<oac::TableCellMonikerList>),
    #[ooxml(child = "oac:gridColMkLst")]
    GridColMkLst(Box<oac::TableColumnMonikerList>),
    #[ooxml(child = "oac:tblMkLst")]
    TblMkLst(Box<oac::TableMonikerList>),
    #[ooxml(child = "oac:trMkLst")]
    TrMkLst(Box<oac::TableRowMonikerList>),
    #[ooxml(child = "oac:txBodyMkLst")]
    TxBodyMkLst(Box<oac::TextBodyMonikerList>),
    #[ooxml(child = "oac:txBodyPkg")]
    TxBodyPkg(Box<oac::TextBodyPackage>),
    #[ooxml(child = "oac:context")]
    Context(Box<oac::TextCharRangeContext>),
    #[ooxml(child = "oac:txMkLst")]
    TxMkLst(Box<oac::TextCharRangeMonikerList>),
    #[ooxml(child = "oac:viewSelLst")]
    ViewSelLst(Box<oac::ViewSelectionStgList>),
    #[ooxml(child = "p14:nvContentPartPr")]
    NvContentPartPr3(Box<p14::ContentPartNonVisual>),
    #[ooxml(child = "p14:flythrough")]
    Flythrough(Box<p14::FlyThroughTransition>),
    #[ooxml(child = "p14:glitter")]
    Glitter(Box<p14::GlitterTransition>),
    #[ooxml(child = "p14:tracePtLst")]
    TracePtLst(Box<p14::LaserTrace>),
    #[ooxml(child = "p14:tracePt")]
    TracePt(Box<p14::LaserTracePoint>),
    #[ooxml(child = "p14:switch")]
    Switch(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:flip")]
    Flip(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:ferris")]
    Ferris(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:gallery")]
    Gallery(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:conveyor")]
    Conveyor(Box<p14::LeftRightDirectionTransition>),
    #[ooxml(child = "p14:bmk")]
    Bmk(Box<p14::MediaBookmark>),
    #[ooxml(child = "p14:bmkLst")]
    BmkLst(Box<p14::MediaBookmarkList>),
    #[ooxml(child = "p14:bmkTgt")]
    BmkTgt(Box<p14::MediaBookmarkTarget>),
    #[ooxml(child = "p14:fade")]
    Fade(Box<p14::MediaFade>),
    #[ooxml(child = "p14:playEvt")]
    PlayEvt(Box<p14::MediaPlaybackEventRecord>),
    #[ooxml(child = "p14:stopEvt")]
    StopEvt(Box<p14::MediaPlaybackEventRecord>),
    #[ooxml(child = "p14:pauseEvt")]
    PauseEvt(Box<p14::MediaPlaybackEventRecord>),
    #[ooxml(child = "p14:resumeEvt")]
    ResumeEvt(Box<p14::MediaPlaybackEventRecord>),
    #[ooxml(child = "p14:seekEvt")]
    SeekEvt(Box<p14::MediaSeekEventRecord>),
    #[ooxml(child = "p14:trim")]
    Trim(Box<p14::MediaTrim>),
    #[ooxml(child = "p14:nullEvt")]
    NullEvt(Box<p14::NullEventRecord>),
    #[ooxml(child = "p14:prism")]
    Prism(Box<p14::PrismTransition>),
    #[ooxml(child = "p14:reveal")]
    Reveal(Box<p14::RevealTransition>),
    #[ooxml(child = "p14:ripple")]
    Ripple(Box<p14::RippleTransition>),
    #[ooxml(child = "p14:section")]
    Section(Box<p14::Section>),
    #[ooxml(child = "p14:sldIdLst")]
    SldIdLst(Box<p14::SectionSlideIdList>),
    #[ooxml(child = "p14:sldId")]
    SldId(Box<p14::SectionSlideIdListEntry>),
    #[ooxml(child = "p14:shred")]
    Shred(Box<p14::ShredTransition>),
    #[ooxml(child = "p14:triggerEvt")]
    TriggerEvt(Box<p14::TriggerEventRecord>),
    #[ooxml(child = "p15:guide")]
    Guide(Box<p15::ExtendedGuide>),
    #[ooxml(child = "p15:parentCm")]
    ParentCm(Box<p15::ParentCommentIdentifier>),
    #[ooxml(child = "p15:prstTrans")]
    PrstTrans(Box<p15::PresetTransition>),
    #[ooxml(child = "p159:morph")]
    Morph(Box<p159::MorphTransition>),
    #[ooxml(child = "p16:designElem")]
    DesignElem(Box<p16::DesignElement>),
    #[ooxml(child = "p1710:readonlyRecommended")]
    ReadonlyRecommended(Box<p1710::ReadonlyRecommended>),
    #[ooxml(child = "p173:track")]
    Track(Box<p173::Track>),
    #[ooxml(child = "p173:trackLst")]
    TrackLst(Box<p173::TrackList>),
    #[ooxml(child = "p173:tracksInfo")]
    TracksInfo(Box<p173::TracksInfo>),
    #[ooxml(child = "p184:classification")]
    Classification2(Box<p184::ClassificationOutcome>),
    #[ooxml(child = "p188:author")]
    Author(Box<p188::Author>),
    #[ooxml(child = "p188:authorLst")]
    AuthorLst(Box<p188::AuthorList>),
    #[ooxml(child = "p188:cm")]
    Cm(Box<p188::Comment>),
    #[ooxml(child = "p188:cmLst")]
    CmLst(Box<p188::CommentList>),
    #[ooxml(child = "p188:extLst")]
    ExtLst18(Box<p188::CommentPropertiesExtensionList>),
    #[ooxml(child = "p188:reply")]
    Reply(Box<p188::CommentReply>),
    #[ooxml(child = "p188:replyLst")]
    ReplyLst(Box<p188::CommentReplyList>),
    #[ooxml(child = "p188:unknownAnchor")]
    UnknownAnchor(Box<p188::CommentUnknownAnchor>),
    #[ooxml(child = "p1912:comment")]
    Comment(Box<p1912::CommentAnchor>),
    #[ooxml(child = "p1912:anchr")]
    Anchr(Box<p1912::TaskAnchor>),
    #[ooxml(child = "p1912:atrbtn")]
    Atrbtn(Box<p1912::TaskAssignUnassignUser>),
    #[ooxml(child = "p1912:asgn")]
    Asgn(Box<p1912::TaskAssignUnassignUser>),
    #[ooxml(child = "p1912:unAsgn")]
    UnAsgn(Box<p1912::TaskAssignUnassignUser>),
    #[ooxml(child = "p1912:history")]
    History(Box<p1912::TaskHistory>),
    #[ooxml(child = "p1912:taskHistoryDetails")]
    TaskHistoryDetails(Box<p1912::TaskHistoryDetails>),
    #[ooxml(child = "p1912:event")]
    Event(Box<p1912::TaskHistoryEvent>),
    #[ooxml(child = "p1912:pri")]
    Pri(Box<p1912::TaskPriorityRecord>),
    #[ooxml(child = "p1912:pcntCmplt")]
    PcntCmplt(Box<p1912::TaskProgressEventInfo>),
    #[ooxml(child = "p1912:date")]
    Date(Box<p1912::TaskScheduleEventInfo>),
    #[ooxml(child = "p1912:title")]
    Title3(Box<p1912::TaskTitleEventInfo>),
    #[ooxml(child = "p1912:undo")]
    Undo(Box<p1912::TaskUndo>),
    #[ooxml(child = "p1912:unknown")]
    Unknown(Box<p1912::TaskUnknownRecord>),
    #[ooxml(child = "p202:designPr")]
    DesignPr(Box<p202::DesignerDrawingProps>),
    #[ooxml(child = "p202:designTag")]
    DesignTag(Box<p202::DesignerTag>),
    #[ooxml(child = "p202:designTagLst")]
    DesignTagLst(Box<p202::DesignerTagList>),
    #[ooxml(child = "p216:comment")]
    Comment2(Box<p216::CommentAnchor>),
    #[ooxml(child = "p216:anchr")]
    Anchr2(Box<p216::TaskAnchor>),
    #[ooxml(child = "p216:atrbtn")]
    Atrbtn2(Box<p216::TaskAssignUnassignUser>),
    #[ooxml(child = "p216:asgn")]
    Asgn2(Box<p216::TaskAssignUnassignUser>),
    #[ooxml(child = "p216:unAsgn")]
    UnAsgn2(Box<p216::TaskAssignUnassignUser>),
    #[ooxml(child = "p216:history")]
    History2(Box<p216::TaskHistory>),
    #[ooxml(child = "p216:taskHistoryDetails")]
    TaskHistoryDetails2(Box<p216::TaskHistoryDetails>),
    #[ooxml(child = "p216:event")]
    Event2(Box<p216::TaskHistoryEvent>),
    #[ooxml(child = "p216:pri")]
    Pri2(Box<p216::TaskPriorityRecord>),
    #[ooxml(child = "p216:pcntCmplt")]
    PcntCmplt2(Box<p216::TaskProgressEventInfo>),
    #[ooxml(child = "p216:date")]
    Date2(Box<p216::TaskScheduleEventInfo>),
    #[ooxml(child = "p216:title")]
    Title4(Box<p216::TaskTitleEventInfo>),
    #[ooxml(child = "p216:undo")]
    Undo2(Box<p216::TaskUndo>),
    #[ooxml(child = "p216:unknown")]
    Unknown2(Box<p216::TaskUnknownRecord>),
    #[ooxml(child = "p223:rxn")]
    Rxn(Box<p223::Reaction>),
    #[ooxml(child = "p223:instance")]
    Instance(Box<p223::ReactionInstance>),
    #[ooxml(child = "p228:comment")]
    Comment3(Box<p228::CommentAnchor>),
    #[ooxml(child = "p228:anchr")]
    Anchr3(Box<p228::TaskAnchor>),
    #[ooxml(child = "p228:atrbtn")]
    Atrbtn3(Box<p228::TaskAssignUnassignUser>),
    #[ooxml(child = "p228:asgn")]
    Asgn3(Box<p228::TaskAssignUnassignUser>),
    #[ooxml(child = "p228:history")]
    History3(Box<p228::TaskHistory>),
    #[ooxml(child = "p228:event")]
    Event3(Box<p228::TaskHistoryEvent>),
    #[ooxml(child = "p228:pcntCmplt")]
    PcntCmplt3(Box<p228::TaskProgressEventInfo>),
    #[ooxml(child = "p228:date")]
    Date3(Box<p228::TaskScheduleEventInfo>),
    #[ooxml(child = "p228:title")]
    Title5(Box<p228::TaskTitleEventInfo>),
    #[ooxml(child = "p228:undo")]
    Undo3(Box<p228::TaskUndo>),
    #[ooxml(child = "p228:unknown")]
    Unknown3(Box<p228::TaskUnknownRecord>),
    #[ooxml(child = "p232:type")]
    Type2(Box<p232::PlaceholderTypeACB>),
    #[ooxml(child = "p14:nvPr")]
    NvPr2(Box<ApplicationNonVisualDrawingProps>),
    #[ooxml(child = "p14:honeycomb")]
    Honeycomb(Box<Empty>),
    #[ooxml(child = "p14:flash")]
    Flash(Box<Empty>),
    #[ooxml(child = "p1912:add")]
    Add(Box<Empty>),
    #[ooxml(child = "p1912:unasgnAll")]
    UnasgnAll(Box<Empty>),
    #[ooxml(child = "p216:add")]
    Add2(Box<Empty>),
    #[ooxml(child = "p216:unasgnAll")]
    UnasgnAll2(Box<Empty>),
    #[ooxml(child = "p228:add")]
    Add3(Box<Empty>),
    #[ooxml(child = "p228:unasgnAll")]
    UnasgnAll3(Box<Empty>),
    #[ooxml(child = "p232:cameo")]
    Cameo(Box<Empty>),
    #[ooxml(child = "p232:unknown")]
    Unknown4(Box<Empty>),
    #[ooxml(child = "p14:extLst")]
    ExtLst19(Box<ExtensionList>),
    #[ooxml(child = "p15:extLst")]
    ExtLst20(Box<ExtensionList>),
    #[ooxml(child = "p1912:extLst")]
    ExtLst21(Box<ExtensionList>),
    #[ooxml(child = "p202:extLst")]
    ExtLst22(Box<ExtensionList>),
    #[ooxml(child = "p216:extLst")]
    ExtLst23(Box<ExtensionList>),
    #[ooxml(child = "p223:extLst")]
    ExtLst24(Box<ExtensionList>),
    #[ooxml(child = "p228:extLst")]
    ExtLst25(Box<ExtensionList>),
    #[ooxml(child = "p14:warp")]
    Warp(Box<InOutTransition>),
    #[ooxml(child = "p14:doors")]
    Doors(Box<OrientationTransition>),
    #[ooxml(child = "p14:window")]
    Window(Box<OrientationTransition>),
    #[ooxml(child = "p14:vortex")]
    Vortex(Box<SideDirectionTransition>),
    #[ooxml(child = "p14:pan")]
    Pan(Box<SideDirectionTransition>),
    #[ooxml(child = "p14:wheelReverse")]
    WheelReverse(Box<WheelTransition>),
    #[ooxml(child = "pRoam:props")]
    Props(Box<p_roam::RoamingProperty>),
    #[ooxml(child = "pc2:cmRplyMk")]
    CmRplyMk(Box<pc2::CommentReplyV2Moniker>),
    #[ooxml(child = "pc2:cmRplyMkLst")]
    CmRplyMkLst(Box<pc2::CommentReplyV2MonikerList>),
    #[ooxml(child = "pc2:cmMK")]
    CmMK(Box<pc2::CommentV2Moniker>),
    #[ooxml(child = "pc2:cmMkLst")]
    CmMkLst(Box<pc2::CommentV2MonikerList>),
    #[ooxml(child = "pc:animEffectMkLst")]
    AnimEffectMkLst(Box<pc::AnimationEffectMonikerList>),
    #[ooxml(child = "pc:animEffectParentMkLst")]
    AnimEffectParentMkLst(Box<pc::AnimationEffectMonikerList>),
    #[ooxml(child = "pc:cmAuthorMkLst")]
    CmAuthorMkLst(Box<pc::CommentAuthorMonikerList>),
    #[ooxml(child = "pc:cmMkLst")]
    CmMkLst2(Box<pc::CommentMonikerList>),
    #[ooxml(child = "pc:custShowMkLst")]
    CustShowMkLst(Box<pc::CustomShowMonikerList>),
    #[ooxml(child = "pc:cXmlMkLst")]
    CXmlMkLst(Box<pc::CustomXmlPartMonikerList>),
    #[ooxml(child = "pc:designTagMkLst")]
    DesignTagMkLst(Box<pc::DesignerTagMonikerList>),
    #[ooxml(child = "pc:docMk")]
    DocMk(Box<pc::DocumentMoniker>),
    #[ooxml(child = "pc:docMkLst")]
    DocMkLst(Box<pc::DocumentMonikerList>),
    #[ooxml(child = "pc:handoutMkLst")]
    HandoutMkLst(Box<pc::HandoutMonikerList>),
    #[ooxml(child = "pc:sldMasterMkLst")]
    SldMasterMkLst(Box<pc::MainMasterMonikerList>),
    #[ooxml(child = "pc:notesMasterMkLst")]
    NotesMasterMkLst(Box<pc::NotesMasterMonikerList>),
    #[ooxml(child = "pc:notesMkLst")]
    NotesMkLst(Box<pc::NotesMonikerList>),
    #[ooxml(child = "pc:notesTxtMkLst")]
    NotesTxtMkLst(Box<pc::NotesTextMonikerList>),
    #[ooxml(child = "pc:tkAppMkLst")]
    TkAppMkLst(Box<pc::OsfTaskPaneAppMonikerList>),
    #[ooxml(child = "pc:sectionLnkObjMkLst")]
    SectionLnkObjMkLst(Box<pc::SectionLinkObjMonikerList>),
    #[ooxml(child = "pc:sectionMkLst")]
    SectionMkLst(Box<pc::SectionMonikerList>),
    #[ooxml(child = "pc:sldBaseMkLst")]
    SldBaseMkLst(Box<pc::SlideBaseMonikerList>),
    #[ooxml(child = "pc:sldLayoutMkLst")]
    SldLayoutMkLst(Box<pc::SlideLayoutMonikerList>),
    #[ooxml(child = "pc:sldMk")]
    SldMk(Box<pc::SlideMoniker>),
    #[ooxml(child = "pc:sldMkLst")]
    SldMkLst(Box<pc::SlideMonikerList>),
    #[ooxml(child = "pc:sldPosMkLst")]
    SldPosMkLst(Box<pc::SlidePosMonikerList>),
    #[ooxml(child = "pc:tagMkLst")]
    TagMkLst(Box<pc::StringTagMonikerList>),
    #[ooxml(child = "pc:tocMkLst")]
    TocMkLst(Box<pc::SummaryZoomMonikerList>),
    #[ooxml(child = "sle:slicer")]
    Slicer(Box<sle::Slicer>),
    #[ooxml(child = "thm15:themeVariant")]
    ThemeVariant(Box<thm15::ThemeVariant>),
    #[ooxml(child = "thm15:themeVariantLst")]
    ThemeVariantLst(Box<thm15::ThemeVariantList>),
    #[ooxml(child = "tsle:timeslicer")]
    Timeslicer(Box<tsle::Timeline>),
}
