//! The layout report names the families laid out in faces installed on the machine, with
//! their file and slides, and names none where those faces are not read.

#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use typecore_doc::Files;
use typecore_font::{AppFonts, DirectorySource, InstalledFonts};
use typeslides_doc::{ENTRY, read_folder};
use typeslides_lang::{InstalledFont, built, layout_report, run};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn app() -> AppFonts {
    let dir = typecore_font::env::FONTS
        .get()
        .map_or_else(|| root().join("target/fonts"), PathBuf::from);
    AppFonts::checked(DirectorySource::new(dir))
        .expect("the app font set reads a face; run TypeCORE's scripts/fetch-fonts.py")
}

/// The quarterly deck's master with two slides a `Box` lays out: `named` in the fixture
/// family, `other` in a family no face carries.
fn deck() -> Files {
    let mut files = read_folder(&root().join("testing/decks/quarterly")).expect("the deck reads");
    let slide = |key: &str, family: &str| {
        format!(
            r#"    <Slide layout="title-content" key="{key}">
      <Box display="flex" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={{1}}
               txBody={{{{ bodyPr: {{ wrap: "square" }}, p: [{{ r: [{{ rPr: {{ latin: {{ typeface: "{family}" }}, sz: 2000 }}, t: "Abxyz zyx" }}] }}] }}}} />
      </Box>
    </Slide>
"#
        )
    };
    let entry = format!(
        "// typecore: imported\n\
         import {{ Box, Presentation, Shape, Slide }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{}{}  </Presentation>\n);\n",
        slide("named", "Typecore Test"),
        slide("other", "Nonesuch Display"),
    );
    files.insert(ENTRY.into(), entry.into_bytes());
    files
}

fn installed_of(files: &Files, fonts: &Arc<AppFonts>) -> Vec<InstalledFont> {
    let (built, tree) = built(run(files, ENTRY, Some(fonts))).expect("the deck builds");
    layout_report(&built, &tree, files, Some(fonts)).installed
}

#[test]
fn the_layout_report_names_the_installed_families_with_their_file_and_slides() {
    let dir = std::env::temp_dir().join(format!(
        "typeslides-installed-layout-{}",
        std::process::id()
    ));
    // A folder an earlier run left holds nothing this one reads.
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the folder is made");
    let bytes = typecore::fixture_face("TypecoreTest-Regular.ttf");
    fs::write(dir.join("TypecoreTest-Regular.ttf"), &bytes).expect("copied");
    let files = deck();

    let on =
        Arc::new(app().with_installed(Arc::new(InstalledFonts::in_directories(vec![dir.clone()]))));
    let digest: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        installed_of(&files, &on),
        vec![InstalledFont {
            family: "Typecore Test".to_string(),
            face: "Typecore Test".to_string(),
            sha256: digest,
            slides: vec!["named".to_string()],
        }]
    );
    assert!(installed_of(&files, &Arc::new(app())).is_empty());
    let _ = fs::remove_dir_all(&dir);
}
