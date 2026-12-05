//! `sg`, the earlier name of the command, names `typeslides` and answers as it does.

use std::process::Command;

#[test]
fn sg_names_typeslides_and_answers_as_it_does() {
    let args = ["no-such-command"];
    let new = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .output()
        .unwrap();
    let old = Command::new(env!("CARGO_BIN_EXE_sg"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(old.status.code(), new.status.code());
    assert_eq!(old.stdout, new.stdout);
    let said = String::from_utf8_lossy(&old.stderr);
    let (notice, rest) = said.split_once('\n').unwrap();
    assert!(notice.contains("typeslides"), "{notice}");
    assert_eq!(rest.as_bytes(), new.stderr.as_slice());
}
