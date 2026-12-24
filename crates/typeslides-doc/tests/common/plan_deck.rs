//! The quarterly deck with extra text written on its plan slide or with other slides in place
//! of its own, and the changed-file set a memoized build is told.

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::Changed;
use typecore_doc::Files;
use typeslides_doc::{CONFIG, ENTRY, read_folder};

use super::pin;

/// The quarterly test deck's files.
pub fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// The module that writes the plan slide.
pub const PLAN: &str = "slides/plan.tsx";
const TITLE: &str = "      <Title>다음 분기 계획</Title>\n";

/// The quarterly deck with `extra` written on the plan slide after its title, every
/// component reachable as `SG.<name>`, and `first` as the module's first line.
pub fn with_plan(first: &str, extra: &str) -> Files {
    let mut files = quarterly();
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    assert!(plan.contains(TITLE));
    let plan = format!(
        "{first}\nimport * as SG from \"@typeslides/components\";\n{}",
        plan.replace(TITLE, &format!("{TITLE}{extra}\n"))
    );
    files.insert(PLAN.into(), plan.into_bytes());
    files
}

/// The quarterly deck's master with `slides` as its slides, every module marked imported so
/// no lint rule speaks, and `config` as its deck config.
pub fn written(slides: &str, config: &str) -> Files {
    let mut files = quarterly();
    let entry = format!(
        "// typecore: imported\n\
         import {{ BarChart, Box, Br, ChevronSteps, GraphicFrame, P, Picture, Presentation, R, Shape, Slide, SmartArt, Table, TableCell, TableColumn, TableRow, TextBox }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{slides}\n  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), entry.into_bytes());
    files.insert(CONFIG.into(), config.as_bytes().to_vec());
    pin(&mut files);
    files
}

/// A build told that `paths` changed.
pub fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

/// The fixture face's path under the deck folder's `fonts/`.
pub const FACE: &str = "fonts/TypecoreTest-Regular.ttf";

/// A text box sized by its words, set in the fixture face's family.
pub const IN_THE_FACE: &str = r#"<SG.Shape key="f" flexShrink={0} alignSelf="start" txBody={{ bodyPr: {}, p: [{ r: [{ rPr: { latin: { typeface: "Typecore Test" } }, t: "Words set in the deck's own face" }] }] }} />"#;

/// The module that writes the summary slide.
pub const SUMMARY: &str = "slides/summary.tsx";
/// The module that writes the cover slide.
pub const COVER: &str = "slides/cover.tsx";

/// `files` with `extra` written in the module `path` right after `anchor`, every component
/// reachable as `SG.<name>`.
fn with_extra(mut files: Files, path: &str, anchor: &str, extra: &str) -> Files {
    let module = String::from_utf8(files[path].clone()).unwrap();
    assert!(module.contains(anchor), "{path} has no {anchor}");
    let module = format!(
        "import * as SG from \"@typeslides/components\";\n{}",
        module.replace(anchor, &format!("{anchor}{extra}\n"))
    );
    files.insert(path.into(), module.into_bytes());
    files
}

/// `files` with `extra` written on the summary slide after its title.
pub fn with_summary(files: Files, extra: &str) -> Files {
    with_extra(files, SUMMARY, "<Title>요약</Title>\n", extra)
}

/// `files` with `extra` written on the cover slide after its title.
pub fn with_cover(files: Files, extra: &str) -> Files {
    with_extra(
        files,
        COVER,
        "<Title>SlideGlance 2 분기 보고</Title>\n",
        extra,
    )
}

/// A text box sized by its words, set in a family no `fonts/` file of these tests carries.
pub const IN_ANOTHER_FACE: &str = r#"<SG.Shape key="g" flexShrink={0} alignSelf="start" txBody={{ bodyPr: {}, p: [{ r: [{ rPr: { latin: { typeface: "Calibri" } }, t: "Words set in another face" }] }] }} />"#;

/// A text box sized by its words, set in a family no `fonts/` file of these tests carries, of
/// Hangul the family's face lacks.
pub const IN_HANGUL: &str = r#"<SG.Shape key="h" flexShrink={0} alignSelf="start" txBody={{ bodyPr: {}, p: [{ r: [{ rPr: { latin: { typeface: "Calibri" } }, t: "한한한한한한" }] }] }} />"#;
