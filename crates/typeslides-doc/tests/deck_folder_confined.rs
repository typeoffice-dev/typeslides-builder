//! Reading a deck folder stays inside it (`docs/design/deck-inputs.md`, 「덱 폴더 밖 읽기」):
//! a symbolic link that leads out of the folder is refused with an error naming the file, a
//! deck path that names a place outside is refused, and a link that stays inside is followed.
#![cfg(unix)]

use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use typecore_doc::{read_deck_file, remove_deck_file, write_deck_file};
use typeslides_doc::{CONFIG, read_folder, read_sources};

/// A fresh folder holding `deck/` with one module and `outside/secret.txt` beside it.
fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    let deck = dir.join("deck");
    let outside = dir.join("outside");
    std::fs::create_dir_all(deck.join("img")).expect("a deck folder");
    std::fs::create_dir_all(&outside).expect("an outside folder");
    std::fs::write(deck.join("deck.tsx"), "export default null;").expect("a module");
    std::fs::write(deck.join("img/a.txt"), "inside").expect("a file");
    std::fs::write(outside.join("secret.txt"), "secret").expect("an outside file");
    (deck, outside)
}

fn refused(error: io::Error, name: &str) {
    let message = error.to_string();
    assert!(
        message.contains(name) && message.contains("outside the document folder"),
        "{message}"
    );
}

#[test]
fn a_file_linked_out_of_the_deck_is_refused_by_name() {
    let (deck, outside) = scratch("confine-file");
    symlink(outside.join("secret.txt"), deck.join("img/leak.txt")).expect("a link");
    refused(read_folder(&deck).expect_err("refused"), "img/leak.txt");
    let Err(error) = read_sources(&deck, 0) else {
        panic!("a file linked out of the deck is read");
    };
    refused(error, "img/leak.txt");
}

#[test]
fn a_folder_linked_out_of_the_deck_is_refused_by_name() {
    let (deck, outside) = scratch("confine-folder");
    symlink(&outside, deck.join("data")).expect("a link");
    refused(read_folder(&deck).expect_err("refused"), "data");
}

#[test]
fn a_kept_hidden_file_linked_out_of_the_deck_is_refused() {
    let (deck, outside) = scratch("confine-hidden");
    let config = deck.join(CONFIG);
    std::fs::create_dir_all(config.parent().expect("a folder")).expect("the config folder");
    symlink(outside.join("secret.txt"), &config).expect("a link");
    refused(read_folder(&deck).expect_err("refused"), CONFIG);
}

#[test]
fn links_inside_the_deck_are_followed_and_a_cycle_ends() {
    let (deck, _) = scratch("confine-inside");
    symlink(deck.join("img/a.txt"), deck.join("alias.txt")).expect("a file link");
    symlink(deck.join("img"), deck.join("pictures")).expect("a folder link");
    symlink(&deck, deck.join("img/up")).expect("a link to the deck itself");
    let files = read_folder(&deck).expect("the deck reads");
    assert_eq!(files["alias.txt"], b"inside");
    assert_eq!(files["pictures/a.txt"], b"inside");
    assert_eq!(files["img/a.txt"], b"inside");
}

#[test]
fn a_deck_reached_through_a_link_reads_as_its_real_folder() {
    let (deck, _) = scratch("confine-root-link");
    let alias = deck.parent().expect("a parent").join("alias");
    symlink(&deck, &alias).expect("a link to the deck");
    let files = read_folder(&alias).expect("the deck reads");
    assert_eq!(files["img/a.txt"], b"inside");
}

#[test]
fn a_deck_path_naming_a_place_outside_is_refused() {
    let (deck, _) = scratch("confine-paths");
    assert_eq!(
        read_deck_file(&deck, "img/a.txt").expect("reads"),
        b"inside"
    );
    for path in [
        "../outside/secret.txt",
        "/etc/hosts",
        "img/../../outside/secret.txt",
        "a\\b",
        "",
    ] {
        let error = read_deck_file(&deck, path).expect_err(path);
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{path}");
    }
}

#[test]
fn a_released_file_swapped_for_a_link_out_is_not_read_again() {
    let (deck, outside) = scratch("confine-reread");
    let sources = read_sources(&deck, 0).expect("the deck reads");
    sources.release();
    std::fs::remove_file(deck.join("img/a.txt")).expect("removed");
    symlink(outside.join("secret.txt"), deck.join("img/a.txt")).expect("a link");
    let Err(error) = sources.read("img/a.txt") else {
        panic!("a file linked out of the deck is read");
    };
    assert!(
        error.to_string().contains("outside the document folder"),
        "{error}"
    );
}

#[test]
fn a_write_makes_its_folders_inside_and_follows_a_link_that_stays_inside() {
    let (deck, _) = scratch("confine-write-inside");
    write_deck_file(&deck, "a/b/c.txt", b"new").expect("written");
    assert_eq!(
        std::fs::read(deck.join("a/b/c.txt")).expect("reads"),
        b"new"
    );
    symlink(deck.join("img"), deck.join("pictures")).expect("a folder link");
    write_deck_file(&deck, "pictures/b.txt", b"linked").expect("written");
    assert_eq!(
        std::fs::read(deck.join("img/b.txt")).expect("reads"),
        b"linked"
    );
}

#[test]
fn a_write_through_a_link_out_of_the_deck_is_refused_and_writes_nothing_outside() {
    let (deck, outside) = scratch("confine-write-outside");
    symlink(&outside, deck.join("data")).expect("a folder link");
    symlink(outside.join("secret.txt"), deck.join("leak.txt")).expect("a file link");
    for path in ["data/new/x.txt", "data/secret.txt", "leak.txt"] {
        let error = write_deck_file(&deck, path, b"overwritten").expect_err(path);
        refused(error, path);
    }
    assert!(!outside.join("new").exists());
    assert_eq!(
        std::fs::read(outside.join("secret.txt")).expect("reads"),
        b"secret"
    );
    for path in ["../outside/secret.txt", "/tmp/x"] {
        let error = write_deck_file(&deck, path, b"overwritten").expect_err(path);
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{path}");
    }
}

#[test]
fn removing_a_file_linked_out_removes_the_link_and_not_its_target() {
    let (deck, outside) = scratch("confine-remove");
    symlink(outside.join("secret.txt"), deck.join("leak.txt")).expect("a file link");
    remove_deck_file(&deck, "leak.txt").expect("removed");
    assert!(std::fs::symlink_metadata(deck.join("leak.txt")).is_err());
    assert!(outside.join("secret.txt").exists());
    symlink(&outside, deck.join("data")).expect("a folder link");
    refused(
        remove_deck_file(&deck, "data/secret.txt").expect_err("refused"),
        "data/secret.txt",
    );
    assert!(outside.join("secret.txt").exists());
}

#[test]
fn a_write_replaces_the_file_whole_and_leaves_no_temporary_file() {
    let (deck, _) = scratch("confine-write-rename");
    write_deck_file(&deck, "img/a.txt", b"replaced").expect("written");
    assert_eq!(
        std::fs::read(deck.join("img/a.txt")).expect("reads"),
        b"replaced"
    );
    let names: Vec<_> = std::fs::read_dir(deck.join("img"))
        .expect("reads")
        .map(|e| e.expect("an entry").file_name())
        .collect();
    assert_eq!(names, ["a.txt"]);
}

#[test]
fn a_link_planted_at_a_temporary_name_is_not_written_through() {
    let (deck, outside) = scratch("confine-write-planted");
    // The name a write by this process would once have used beside the file.
    let planted = deck.join(format!("img/a.txt.{}.tmp", std::process::id()));
    symlink(outside.join("secret.txt"), &planted).expect("a planted link");
    write_deck_file(&deck, "img/a.txt", b"replaced").expect("written");
    assert_eq!(
        std::fs::read(deck.join("img/a.txt")).expect("reads"),
        b"replaced"
    );
    assert_eq!(
        std::fs::read(outside.join("secret.txt")).expect("reads"),
        b"secret"
    );
    assert!(
        std::fs::symlink_metadata(&planted)
            .expect("still there")
            .file_type()
            .is_symlink()
    );
}
