//! PowerPoint's default slide master as a deck holds it: the master 「슬라이드 마스터 삽입」 adds
//! with its eleven layouts and the default theme ([`typeslides_pptx::default_master_package`]),
//! read the way a deck's template is read. An editor that inserts a master writes this tree as a
//! module of its own and lists it; nothing here touches an open deck.

use crate::DeckError;
use typecore_doc::DocError;
use typecore_model::language::Language;
use typecore_package::RepairDate;
use typecore_registry::{Child, Node};
use typeslides_pptx::default_master_package;
pub use typeslides_pptx::{inserted_layout_name, inserted_theme_name};

use super::{ImportOptions, import_tree};

/// The default master fitted to a slide of `size` (width and height in EMU), its prompts and
/// names in `language`, its theme named `theme_name` and its date placeholder showing `today`:
/// the `Master` element with its `Theme` and its eleven `Layout`s, every value written where it
/// stands (no value shared with another module). Its `id` and its layouts' `id`s are the ones the
/// package gives them; an inserting editor gives each a free one.
///
/// # Errors
///
/// [`DocError`] when the package cannot be written or read back, which the default master's
/// own parts never cause.
pub fn default_master(
    language: Language,
    today: Option<RepairDate>,
    size: (i64, i64),
    theme_name: &str,
) -> Result<Node, DocError> {
    let bytes = default_master_package(language, today, size, theme_name)
        .map_err(|e| DocError::from(DeckError::Read(e)))?;
    let options = ImportOptions {
        template: true,
        repeat: usize::MAX,
        form_repeat: usize::MAX,
        ..ImportOptions::default()
    };
    let (_, root) = import_tree(&bytes, &options)?;
    root.children
        .iter()
        .find_map(|c| match c {
            Child::Node(n) if n.component == "Master" => Some(Node::clone(n)),
            _ => None,
        })
        .ok_or_else(|| {
            DocError::from(DeckError::Read(typeslides_pptx::PptxError::Zip(
                "the default master's package holds no master".into(),
            )))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_registry::Prop;

    fn layouts(master: &Node) -> Vec<&Node> {
        master
            .children
            .iter()
            .filter_map(|c| match c {
                Child::Node(n) if n.component == "Layout" => Some(&**n),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_default_master_reads_back_with_its_theme_and_eleven_layouts() {
        let master = default_master(
            Language::Korean,
            None,
            (12_192_000, 6_858_000),
            "디자인 사용자 지정",
        )
        .unwrap();
        let theme = master
            .children
            .iter()
            .find_map(|c| match c {
                Child::Node(n) if n.component == "Theme" => Some(n),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            theme.props.get("name"),
            Some(&Prop::String("디자인 사용자 지정".into()))
        );
        let names: Vec<Option<&Prop>> = layouts(&master)
            .iter()
            .map(|l| l.props.get("name"))
            .collect();
        assert_eq!(names.len(), 11);
        assert_eq!(names[0], Some(&Prop::String("제목 슬라이드".into())));
        assert_eq!(names[10], Some(&Prop::String("세로 제목 및 텍스트".into())));
    }
}
