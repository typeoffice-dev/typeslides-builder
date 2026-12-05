//! Schema types `NotesSlide` to `PlaceholderExtension`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NotesSlide")]
pub struct NotesSlide {
    #[ooxml(attr = "showMasterSp")]
    pub show_master_sp: Option<bool>,
    #[ooxml(attr = "showMasterPhAnim")]
    pub show_master_ph_anim: Option<bool>,
    #[ooxml(child = "p:cSld", required)]
    pub c_sld: Option<Box<CommonSlideData>>,
    #[ooxml(child = "p:clrMapOvr")]
    pub clr_map_ovr: Option<Box<a::ColorMappingOverride>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideSyncProperties")]
pub struct SlideSyncProperties {
    #[ooxml(attr = "serverSldId", required)]
    pub server_sld_id: Option<String>,
    #[ooxml(attr = "serverSldModifiedTime", required)]
    pub server_sld_modified_time: Option<String>,
    #[ooxml(attr = "clientInsertedTime", required)]
    pub client_inserted_time: Option<String>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_TagList")]
pub struct TagList {
    #[ooxml(child = "p:tag")]
    pub tag: Vec<StringTag>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_StringTag")]
pub struct StringTag {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_ViewProperties")]
pub struct ViewProperties {
    #[ooxml(attr = "lastView")]
    pub last_view: Option<ViewType>,
    #[ooxml(attr = "showComments")]
    pub show_comments: Option<bool>,
    #[ooxml(child = "p:normalViewPr")]
    pub normal_view_pr: Option<Box<NormalViewProperties>>,
    #[ooxml(child = "p:slideViewPr")]
    pub slide_view_pr: Option<Box<SlideViewProperties>>,
    #[ooxml(child = "p:outlineViewPr")]
    pub outline_view_pr: Option<Box<OutlineViewProperties>>,
    #[ooxml(child = "p:notesTextViewPr")]
    pub notes_text_view_pr: Option<Box<NotesTextViewProperties>>,
    #[ooxml(child = "p:sorterViewPr")]
    pub sorter_view_pr: Option<Box<SlideSorterViewProperties>>,
    #[ooxml(child = "p:notesViewPr")]
    pub notes_view_pr: Option<Box<NotesViewProperties>>,
    #[ooxml(child = "p:gridSpacing")]
    pub grid_spacing: Option<Box<a::PositiveSize2D>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(ViewType, "p:ST_ViewType", { SldView => "sldView", SldMasterView => "sldMasterView", NotesView => "notesView", HandoutView => "handoutView", NotesMasterView => "notesMasterView", OutlineView => "outlineView", SldSorterView => "sldSorterView", SldThumbnailView => "sldThumbnailView" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NormalViewProperties")]
pub struct NormalViewProperties {
    #[ooxml(attr = "showOutlineIcons")]
    pub show_outline_icons: Option<bool>,
    #[ooxml(attr = "snapVertSplitter")]
    pub snap_vert_splitter: Option<bool>,
    #[ooxml(attr = "vertBarState")]
    pub vert_bar_state: Option<SplitterBarState>,
    #[ooxml(attr = "horzBarState")]
    pub horz_bar_state: Option<SplitterBarState>,
    #[ooxml(attr = "preferSingleView")]
    pub prefer_single_view: Option<bool>,
    #[ooxml(child = "p:restoredLeft", required)]
    pub restored_left: Option<Box<NormalViewPortion>>,
    #[ooxml(child = "p:restoredTop", required)]
    pub restored_top: Option<Box<NormalViewPortion>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(SplitterBarState, "p:ST_SplitterBarState", { Minimized => "minimized", Restored => "restored", Maximized => "maximized" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NormalViewPortion")]
pub struct NormalViewPortion {
    #[ooxml(attr = "sz", required)]
    pub sz: Option<units::Percent>,
    #[ooxml(attr = "autoAdjust")]
    pub auto_adjust: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideViewProperties")]
pub struct SlideViewProperties {
    #[ooxml(child = "p:cSldViewPr", required)]
    pub c_sld_view_pr: Option<Box<CommonSlideViewProperties>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommonSlideViewProperties")]
pub struct CommonSlideViewProperties {
    #[ooxml(attr = "snapToGrid")]
    pub snap_to_grid: Option<bool>,
    #[ooxml(attr = "snapToObjects")]
    pub snap_to_objects: Option<bool>,
    #[ooxml(attr = "showGuides")]
    pub show_guides: Option<bool>,
    #[ooxml(child = "p:cViewPr", required)]
    pub c_view_pr: Option<Box<CommonViewProperties>>,
    #[ooxml(child = "p:guideLst")]
    pub guide_lst: Option<Box<GuideList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_CommonViewProperties")]
pub struct CommonViewProperties {
    #[ooxml(attr = "varScale")]
    pub var_scale: Option<bool>,
    #[ooxml(child = "p:scale", required)]
    pub scale: Option<Box<a::Scale2D>>,
    #[ooxml(child = "p:origin", required)]
    pub origin: Option<Box<a::Point2D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_GuideList")]
pub struct GuideList {
    #[ooxml(child = "p:guide")]
    pub guide: Vec<Guide>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Guide")]
pub struct Guide {
    #[ooxml(attr = "orient")]
    pub orient: Option<Direction>,
    #[ooxml(attr = "pos")]
    pub pos: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_OutlineViewProperties")]
pub struct OutlineViewProperties {
    #[ooxml(child = "p:cViewPr", required)]
    pub c_view_pr: Option<Box<CommonViewProperties>>,
    #[ooxml(child = "p:sldLst")]
    pub sld_lst: Option<Box<OutlineViewSlideList>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_OutlineViewSlideList")]
pub struct OutlineViewSlideList {
    #[ooxml(child = "p:sld")]
    pub sld: Vec<OutlineViewSlideEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_OutlineViewSlideEntry")]
pub struct OutlineViewSlideEntry {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(attr = "collapse")]
    pub collapse: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NotesTextViewProperties")]
pub struct NotesTextViewProperties {
    #[ooxml(child = "p:cViewPr", required)]
    pub c_view_pr: Option<Box<CommonViewProperties>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_SlideSorterViewProperties")]
pub struct SlideSorterViewProperties {
    #[ooxml(attr = "showFormatting")]
    pub show_formatting: Option<bool>,
    #[ooxml(child = "p:cViewPr", required)]
    pub c_view_pr: Option<Box<CommonViewProperties>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_NotesViewProperties")]
pub struct NotesViewProperties {
    #[ooxml(child = "p:cSldViewPr", required)]
    pub c_sld_view_pr: Option<Box<CommonSlideViewProperties>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_PlaceholderExtension")]
pub struct PlaceholderExtension {
    #[ooxml(child = "p232:phTypeExt")]
    pub ph_type_ext: Option<Box<p232::PlaceholderTypeExtension>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
