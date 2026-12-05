//! Usage: where <deck-list.txt> <text> — lists deck and part of every finding containing <text>.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for path in std::fs::read_to_string(&args[0]).expect("list").lines().filter(|l| !l.is_empty()) {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let Ok(p) = typeslides_pptx::read(&bytes) else { continue };
        for f in p.findings.iter().filter(|f| f.message.contains(&args[1])) {
            println!("{} {} {}", path.rsplit('/').next().unwrap_or(path), f.part, f.message);
        }
    }
}
