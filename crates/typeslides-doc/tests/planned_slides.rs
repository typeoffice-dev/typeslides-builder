//! What a plan says of a slide as the deck has it: the slide's key and the words of its title
//! placeholder, wherever the top of its shape tree holds it.

use std::path::Path;

use typecore_doc::Files;
use typeslides_doc::{DeckModel, ENTRY, build, planned_as, read_folder, slide_title, title_shape};
use typeslides_registry::plan::Rhythm;

/// The quarterly deck's master and theme with the slides `slides`, written in the deck module.
fn deck(slides: &str) -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
    let mut files: Files = read_folder(&root)
        .expect("the quarterly deck reads")
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    files.insert(
        ENTRY.into(),
        format!(
            "import {{ Br, P, Presentation, Shape, Slide, Title }} from \"@typeslides/components\";\n\
             import {{ CorporateMaster }} from \"./masters/corporate\";\n\n\
             export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    \
             <CorporateMaster />\n{slides}  </Presentation>\n);\n"
        )
        .into_bytes(),
    );
    files
}

#[test]
fn a_slide_is_planned_by_its_key_and_the_words_of_its_title_placeholder() {
    let mark = "<Shape key=\"mark\" geometry=\"rect\" frame={{ x: \"1cm\", y: \"1cm\", width: \"1cm\", height: \"1cm\" }} />";
    let slides = [
        format!(
            "    <Slide key=\"late\" layout=\"title-content\">{mark}<Title>다음<Br /> 분기</Title></Slide>\n"
        ),
        "    <Slide key=\"cover\" layout=\"title-content\"><Shape key=\"t\" placeholder={{ type: \"ctrTitle\" }}><P>표지</P><P>부제</P></Shape></Slide>\n"
            .to_string(),
        format!("    <Slide key=\"none\" layout=\"title-content\">{mark}</Slide>\n"),
    ]
    .concat();
    let built = build(&deck(&slides), ENTRY, None).expect("the deck builds");
    let deck = &DeckModel::of(&built).deck;
    let read: Vec<_> = deck
        .slides
        .iter()
        .map(|s| {
            let planned = planned_as(&s.key, &s.slide);
            assert_eq!(
                (planned.core_message.as_str(), planned.rhythm),
                ("", Rhythm::Dense)
            );
            (
                title_shape(&s.slide).map(|(at, _)| at),
                slide_title(&s.slide),
                planned.key,
                planned.title,
            )
        })
        .collect();
    let some = |text: &str| Some(text.to_string());
    assert_eq!(
        read,
        [
            (
                Some(1),
                some("다음\n 분기"),
                "late".into(),
                "다음 분기".into()
            ),
            (
                Some(0),
                some("표지\n부제"),
                "cover".into(),
                "표지 부제".into()
            ),
            (None, None, "none".into(), String::new()),
        ]
    );
}
