//! A slide's `p14:creationId`. PowerPoint writes it in the common slide data's extension
//! list (`p:cSld/p:extLst`), the one place the schema declares it. SlideGlance 1 wrote it
//! in the slide's own extension list (`p:sld/p:extLst`), where no document places it; the
//! deck carries it in PowerPoint's place, so it is written there once.

use typeslides_model::schema::{p, p14};

use crate::assemble::CREATION_ID_URI;

/// Moves the `p14:creationId` that `slide`'s own extension list holds into its common slide
/// data's extension list, unless that list already holds one. Only an extension holding
/// that one element and nothing else moves; any other leaves the slide as read.
pub(super) fn move_creation_id(slide: &mut p::Slide) {
    let Some(list) = slide.ext_lst.as_mut() else {
        return;
    };
    let Some(at) = list
        .ext
        .iter()
        .position(|e| e.uri.as_deref() == Some(CREATION_ID_URI))
    else {
        return;
    };
    let Some(id) = sole_creation_id(&list.ext[at]) else {
        return;
    };
    let common = slide
        .c_sld
        .get_or_insert_with(Default::default)
        .ext_lst
        .get_or_insert_with(Default::default);
    if common.ext.iter().any(|e| e.creation_id.is_some()) {
        return;
    }
    common.ext.push(p::CommonSlideDataExtension {
        uri: Some(CREATION_ID_URI.into()),
        creation_id: Some(Box::new(id)),
        ..Default::default()
    });
    list.ext.remove(at);
    if list.ext.is_empty() {
        slide.ext_lst = None;
    }
}

/// The creation ID `ext` holds when it holds nothing else: no other declared child and no
/// undeclared attribute or child.
fn sole_creation_id(ext: &p::SlideExtension) -> Option<p14::RandomId> {
    if ext.laser_trace_lst.is_some()
        || ext.show_evt_lst.is_some()
        || ext.comment_rel.is_some()
        || !ext.unknown.attrs.is_empty()
        || !ext.unknown.children.is_empty()
        || !ext.unknown.alternates.is_empty()
    {
        return None;
    }
    let id = ext.creation_id.as_deref()?;
    id.val.is_some().then(|| id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_ooxml::{read_fragment, write_fragment};

    const SLIDE: &str = r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree>COMMON</p:cSld>OWN</p:sld>"#;
    const OWN: &str = r#"<p:extLst><p:ext uri="{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}"><p14:creationId val="1000"/></p:ext></p:extLst>"#;
    const ID: &str = r#"<p:extLst><p:ext uri="{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}"><p14:creationId val="ID"/></p:ext></p:extLst></p:cSld>"#;

    fn moved(common: &str, own: &str) -> String {
        let xml = SLIDE.replace("COMMON", common).replace("OWN", own);
        let mut slide: p::Slide = read_fragment(xml.as_bytes()).unwrap();
        move_creation_id(&mut slide);
        write_fragment(&slide, "p:sld")
    }

    #[test]
    fn an_id_in_the_slides_own_list_moves_to_the_common_slide_data() {
        let written = moved("", OWN);
        assert!(written.contains(&ID.replace("ID", "1000")), "{written}");
        assert_eq!(written.matches("<p14:creationId").count(), 1, "{written}");
        assert!(!written.contains("</p:cSld><p:extLst>"), "{written}");
    }

    #[test]
    fn an_id_the_common_slide_data_holds_keeps_the_other_in_place() {
        let common = r#"<p:extLst><p:ext uri="{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}"><p14:creationId val="7"/></p:ext></p:extLst>"#;
        let written = moved(common, OWN);
        assert!(written.contains(&ID.replace("ID", "7")), "{written}");
        assert!(written.contains(&format!("</p:cSld>{OWN}")), "{written}");
    }

    #[test]
    fn an_extension_holding_more_than_the_id_stays_in_place() {
        let own = r#"<p:extLst><p:ext uri="{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}"><p14:creationId val="1000"/><p14:other/></p:ext></p:extLst>"#;
        let written = moved("", own);
        assert!(
            written.contains("</p:spTree></p:cSld><p:extLst>"),
            "{written}"
        );
        assert_eq!(written.matches("<p14:creationId").count(), 1, "{written}");
        assert!(written.contains("<p14:other"), "{written}");
    }
}
