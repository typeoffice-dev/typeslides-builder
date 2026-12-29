//! A diagram's drawing part (`dsp:drawing`) and the reference to it the data model
//! carries: PowerPoint relates the drawing from the slide that shows the diagram and
//! names that slide relationship in a `dsp:dataModelExt` of the data model
//! (`testing/powerpoint-probes/smartart-drawing`). The deck model holds the drawing on
//! the diagram and never the reference; the package writer makes it.

use typecore_model::schema::{a, dgm, dsp};

/// The relationship type of a SmartArt drawing.
pub(crate) const REL: &str =
    "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing";
/// The content type of a drawing part.
pub(crate) const CONTENT_TYPE: &str = "application/vnd.ms-office.drawingml.diagramDrawing+xml";
/// The extension the reference sits in, and the version PowerPoint names in it.
const EXT_URI: &str = "http://schemas.microsoft.com/office/drawing/2008/diagram";
const MIN_VER: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

/// The part name of the drawing of the diagram at `index`.
pub(crate) fn part_name(index: usize) -> String {
    format!("ppt/diagrams/drawing{}.xml", index + 1)
}

/// The relationship ID of the drawing `data` names, if it names one.
pub(crate) fn reference(data: &dgm::DataModelRoot) -> Option<&str> {
    let blocks = data.ext_lst.as_deref()?.ext.iter();
    let mut blocks = blocks.filter_map(|ext| ext.data_model_ext.as_deref());
    blocks.find_map(|block| block.rel_id.as_deref())
}

/// Takes the drawing reference out of `data`: the relationship ID it names, if it names
/// one. The extension list goes when nothing else is left in it.
pub(crate) fn take_reference(data: &mut dgm::DataModelRoot) -> Option<String> {
    let list = data.ext_lst.as_deref_mut()?;
    let mut id = None;
    list.ext.retain(|ext| match ext.data_model_ext.as_deref() {
        Some(block) => {
            id = id.take().or_else(|| block.rel_id.clone());
            false
        }
        None => true,
    });
    if list.ext.is_empty() && list.unknown == Default::default() {
        data.ext_lst = None;
    }
    id
}

/// `data` with a reference to the drawing the slide relates as `rel_id`.
pub(crate) fn with_reference(data: &dgm::DataModelRoot, rel_id: &str) -> dgm::DataModelRoot {
    let mut out = data.clone();
    let list = out.ext_lst.get_or_insert_with(Default::default);
    list.ext.push(a::DataModelExtension {
        uri: Some(EXT_URI.to_string()),
        data_model_ext: Some(Box::new(dsp::DataModelExtBlock {
            rel_id: Some(rel_id.to_string()),
            min_ver: Some(MIN_VER.to_string()),
            ..Default::default()
        })),
        ..Default::default()
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reference_comes_out_and_goes_back_in() {
        let data = with_reference(&dgm::DataModelRoot::default(), "rId6");
        let mut read = data.clone();
        assert_eq!(take_reference(&mut read).as_deref(), Some("rId6"));
        assert_eq!(read, dgm::DataModelRoot::default());
        assert_eq!(take_reference(&mut read), None);
    }

    #[test]
    fn an_extension_that_is_not_the_reference_stays_in_the_list() {
        let mut data = with_reference(&dgm::DataModelRoot::default(), "rId6");
        let other = a::DataModelExtension {
            uri: Some("urn:example:other".to_string()),
            ..Default::default()
        };
        let list = data.ext_lst.as_deref_mut().expect("the list");
        list.ext.insert(0, other.clone());
        assert_eq!(take_reference(&mut data).as_deref(), Some("rId6"));
        let list = data
            .ext_lst
            .as_deref()
            .expect("the other extension keeps the list");
        assert_eq!(list.ext, vec![other]);
    }

    #[test]
    fn a_list_with_content_of_its_own_stays_when_the_reference_goes() {
        let mut data = with_reference(&dgm::DataModelRoot::default(), "rId6");
        let list = data.ext_lst.as_deref_mut().expect("the list");
        list.unknown.whitespace = Some("\n".to_string());
        assert_eq!(take_reference(&mut data).as_deref(), Some("rId6"));
        let list = data
            .ext_lst
            .as_deref()
            .expect("the list's own content keeps it");
        assert!(list.ext.is_empty());
        assert_eq!(list.unknown.whitespace.as_deref(), Some("\n"));
    }
}
