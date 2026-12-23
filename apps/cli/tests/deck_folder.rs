//! A deck that holds only the folder TypeSlides kept its own files in, `.slideglance/`: the first
//! command that writes into the deck's own folder moves it to `.typeslides/` and its `.gitignore`
//! lines with it, and the deck builds from what it held.

use crate::common;

use std::path::Path;
use std::process::{Command, Output};

use common::quarterly_copy;

fn typeslides(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env_remove("TYPECORE_FONTS")
        .output()
        .expect("typeslides runs")
}

fn path(p: &Path) -> &str {
    p.to_str().expect("a UTF-8 path")
}

#[test]
fn a_write_moves_the_earlier_folder_and_the_deck_builds_from_it() {
    let deck = quarterly_copy("deck-folder-earlier");
    let config = std::fs::read(deck.join(".typeslides/config.json")).expect("the config");
    let types = std::fs::read(deck.join(".typeslides/deck.d.ts")).expect("the types");
    std::fs::rename(deck.join(".typeslides"), deck.join(".slideglance")).expect("renamed");
    std::fs::write(
        deck.join(".gitignore"),
        ".slideglance/measures.json\nout/\n",
    )
    .expect("written");

    // Writing the deck's types moves it first.
    let written = typeslides(&["types", path(&deck)]);
    assert!(
        written.status.success(),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );
    assert!(!deck.join(".slideglance").exists());
    assert_eq!(
        std::fs::read(deck.join(".typeslides/config.json")).unwrap(),
        config
    );
    assert_eq!(
        std::fs::read(deck.join(".typeslides/deck.d.ts")).unwrap(),
        types
    );
    assert_eq!(
        std::fs::read_to_string(deck.join(".gitignore")).unwrap(),
        ".typeslides/measures.json\nout/\n"
    );
}
