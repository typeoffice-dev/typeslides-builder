//! The masters, the notes and handout masters, and the settings parts.

use super::*;
use typecore_package::DrawingRoot;

impl<'d> Assembly<'d> {
    /// The masters, their layouts and themes.
    pub(super) fn masters(&mut self) {
        let deck = self.deck;
        let language = deck_language(deck);
        // Masters, their layouts and themes.
        let mut master_ids = Vec::new();
        let mut next_list_id = FIRST_MASTER_ID;
        let mut layout_number = 0;
        for (i, master) in deck.masters.iter().enumerate() {
            let name = format!("ppt/slideMasters/slideMaster{}.xml", i + 1);
            let r_id = self.presentation_rels.add(
                rel::SLIDE_MASTER,
                format!("slideMasters/slideMaster{}.xml", i + 1),
            );
            master_ids.push(p::SlideMasterIdListEntry {
                id: Some(next_list_id),
                r_id: Some(r_id),
                ..Default::default()
            });
            next_list_id += 1;
            let mut rels = Relationships::avoiding(&master.rels);
            let mut layout_ids = Vec::new();
            let mut layout_parts = Vec::new();
            for layout in &master.layouts {
                layout_number += 1;
                let r_id = rels.add(
                    rel::SLIDE_LAYOUT,
                    format!("../slideLayouts/slideLayout{layout_number}.xml"),
                );
                layout_ids.push(p::SlideLayoutIdListEntry {
                    id: Some(next_list_id),
                    r_id: Some(r_id),
                    ..Default::default()
                });
                next_list_id += 1;
                let mut layout_rels = Relationships::avoiding(&layout.rels);
                layout_rels.add(
                    rel::SLIDE_MASTER,
                    format!("../slideMasters/slideMaster{}.xml", i + 1),
                );
                if let Some(o) = &layout.theme_override {
                    self.override_number += 1;
                    let override_number = self.override_number;
                    layout_rels.add(
                        rel::THEME_OVERRIDE,
                        format!("../theme/themeOverride{override_number}.xml"),
                    );
                    layout_parts.push(theme_override_part(override_number, o));
                }
                let mut layout_part = layout.layout.clone();
                name_elements(&mut layout_part.c_sld, language);
                layout_parts.push((
                    format!("ppt/slideLayouts/slideLayout{layout_number}.xml"),
                    content_type::SLIDE_LAYOUT,
                    Root::SlideLayout(Box::new(layout_part)),
                    layout_rels,
                    layout.rels.clone(),
                ));
            }
            self.theme_number += 1;
            let theme_number = self.theme_number;
            rels.add(rel::THEME, format!("../theme/theme{theme_number}.xml"));
            self.themes
                .push((theme_number, master.theme.clone(), &master.theme_rels));
            let mut part = master.master.clone();
            name_elements(&mut part.c_sld, language);
            part.sld_layout_id_lst = (!layout_ids.is_empty()).then(|| {
                Box::new(p::SlideLayoutIdList {
                    sld_layout_id: layout_ids,
                    ..Default::default()
                })
            });
            self.pending.push((
                name,
                content_type::SLIDE_MASTER,
                Root::SlideMaster(Box::new(part)),
                rels,
                master.rels.clone(),
            ));
            self.pending.extend(layout_parts);
        }
        self.presentation.sld_master_id_lst = Some(Box::new(p::SlideMasterIdList {
            sld_master_id: master_ids,
            ..Default::default()
        }));
    }

    /// The notes master and the handout master, each with its theme.
    pub(super) fn notes_and_handout_masters(&mut self) {
        let deck = self.deck;
        let language = deck_language(deck);
        // The notes master and its theme.
        if let Some(nm) = &deck.notes_master {
            self.theme_number += 1;
            let theme_number = self.theme_number;
            let r_id = self
                .presentation_rels
                .add(rel::NOTES_MASTER, "notesMasters/notesMaster1.xml".into());
            let mut rels = Relationships::avoiding(&nm.rels);
            rels.add(rel::THEME, format!("../theme/theme{theme_number}.xml"));
            self.themes
                .push((theme_number, nm.theme.clone(), &nm.theme_rels));
            self.presentation.notes_master_id_lst = Some(Box::new(p::NotesMasterIdList {
                notes_master_id: Some(Box::new(p::NotesMasterIdListEntry {
                    r_id: Some(r_id),
                    ..Default::default()
                })),
                ..Default::default()
            }));
            let mut part = nm.master.clone();
            let c_sld = part.c_sld.as_deref_mut();
            if let Some(tree) = c_sld.and_then(|c| c.sp_tree.as_deref_mut()) {
                name_unnamed_on_notes_master(tree, language);
            }
            self.pending.push((
                "ppt/notesMasters/notesMaster1.xml".into(),
                content_type::NOTES_MASTER,
                Root::NotesMaster(Box::new(part)),
                rels,
                nm.rels.clone(),
            ));
        }

        // The handout master and its theme.
        if let Some(hm) = &deck.handout_master {
            self.theme_number += 1;
            let theme_number = self.theme_number;
            let r_id = self.presentation_rels.add(
                rel::HANDOUT_MASTER,
                "handoutMasters/handoutMaster1.xml".into(),
            );
            let mut rels = Relationships::avoiding(&hm.rels);
            rels.add(rel::THEME, format!("../theme/theme{theme_number}.xml"));
            self.themes
                .push((theme_number, hm.theme.clone(), &hm.theme_rels));
            self.presentation.handout_master_id_lst = Some(Box::new(p::HandoutMasterIdList {
                handout_master_id: Some(Box::new(p::HandoutMasterIdListEntry {
                    r_id: Some(r_id),
                    ..Default::default()
                })),
                ..Default::default()
            }));
            let mut part = hm.master.clone();
            name_elements(&mut part.c_sld, language);
            self.pending.push((
                "ppt/handoutMasters/handoutMaster1.xml".into(),
                content_type::HANDOUT_MASTER,
                Root::HandoutMaster(Box::new(part)),
                rels,
                hm.rels.clone(),
            ));
        }
    }

    /// The presentation's settings, its first master's theme and its table styles, as PowerPoint relates them.
    pub(super) fn settings(&mut self) {
        let deck = self.deck;
        // The presentation's settings, its first master's theme, and its table styles, as
        // PowerPoint relates them.
        let mut settings: Vec<Pending> = Vec::new();
        if let Some(props) = &deck.presentation_properties {
            self.presentation_rels
                .add(rel::PRESENTATION_PROPERTIES, "presProps.xml".into());
            settings.push((
                "ppt/presProps.xml".into(),
                content_type::PRESENTATION_PROPERTIES,
                Root::PresentationProperties(Box::new(props.clone())),
                Relationships::default(),
                deck.presentation_properties_rels.clone(),
            ));
        }
        if let Some(view) = &deck.view_properties {
            self.presentation_rels
                .add(rel::VIEW_PROPERTIES, "viewProps.xml".into());
            settings.push((
                "ppt/viewProps.xml".into(),
                content_type::VIEW_PROPERTIES,
                Root::ViewProperties(Box::new(view.clone())),
                Relationships::default(),
                deck.view_properties_rels.clone(),
            ));
        }
        self.presentation_rels
            .add(rel::THEME, "theme/theme1.xml".into());
        // Custom XML data items, related from the presentation, each with its properties.
        for item in &deck.custom_xml {
            self.presentation_rels.add(
                rel::CUSTOM_XML,
                relative("ppt/presentation.xml", &item.item),
            );
        }
        if let Some(styles) = &deck.table_styles {
            self.presentation_rels
                .add(rel::TABLE_STYLES, "tableStyles.xml".into());
            settings.push((
                "ppt/tableStyles.xml".into(),
                content_type::TABLE_STYLES,
                Root::Drawing(DrawingRoot::TableStyles(Box::new(styles.clone()))),
                Relationships::default(),
                Vec::new(),
            ));
        }

        self.settings = settings;
    }
}
