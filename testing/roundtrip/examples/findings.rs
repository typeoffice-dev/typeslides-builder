//! Usage: findings <deck-list.txt>
//! Prints every reading finding, grouped by message with the part kind.

use std::collections::BTreeMap;

use typeslides_pptx::Content;

fn main() {
    let list = std::env::args().nth(1).expect("deck list");
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    let (mut typed, mut xml, mut binary) = (0usize, 0usize, 0usize);
    for path in std::fs::read_to_string(list).expect("list").lines().filter(|l| !l.is_empty()) {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let Ok(p) = typeslides_pptx::read(&bytes) else { continue };
        for part in &p.parts {
            match part.content {
                Content::Typed { .. } => typed += 1,
                Content::Xml(_) => xml += 1,
                Content::Binary(_) => binary += 1,
            }
        }
        for f in p.findings {
            let kind = f.part.rsplit('/').next().unwrap_or("").trim_end_matches(|c: char| c.is_ascii_digit() || c == '.').to_string();
            let msg: String = f.message.chars().take(110).collect();
            *groups.entry(format!("{msg}  [{}]", kind.split('.').next().unwrap_or("").trim_end_matches(char::is_numeric))).or_default() += 1;
        }
    }
    println!("parts typed {typed} · untyped xml {xml} · binary {binary}");
    for (k, v) in groups {
        println!("{v:5} {k}");
    }
}
