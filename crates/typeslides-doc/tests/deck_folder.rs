//! A deck folder that holds only TypeSlides's `.slideglance/` is read from there, its files under
//! their `.typeslides/` paths, and read only: nothing moves until a write.

use typeslides_doc::{CONFIG, DECK_FOLDER, read_deck_path, read_folder};

#[test]
fn the_earlier_folder_is_read_under_the_folders_paths() {
    let deck = std::env::temp_dir().join(format!("typeslides-deck-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&deck);
    std::fs::create_dir_all(deck.join(".slideglance")).unwrap();
    std::fs::write(deck.join("deck.tsx"), b"export default null;\n").unwrap();
    std::fs::write(deck.join(".slideglance/config.json"), b"{\"lang\":\"ko\"}").unwrap();
    assert_eq!(CONFIG, ".typeslides/config.json");
    let files = read_folder(&deck).unwrap();
    assert_eq!(
        files.get(CONFIG).map(Vec::as_slice),
        Some(&b"{\"lang\":\"ko\"}"[..])
    );
    assert!(!files.keys().any(|k| k.starts_with(".slideglance")));
    assert_eq!(read_deck_path(&deck, CONFIG).unwrap(), b"{\"lang\":\"ko\"}");
    assert!(deck.join(".slideglance").is_dir());
    assert_eq!(DECK_FOLDER.read_from(&deck), ".slideglance");
    std::fs::remove_dir_all(&deck).unwrap();
}
