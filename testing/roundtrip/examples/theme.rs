//! Usage: theme <deck.pptx> — prints what the first theme's format scheme read into.

use std::env;
use std::fs;

use typecore_ooxml::Element;
use typeslides_pptx::{Content, Root, read};
use typecore_package::DrawingRoot;

fn main() {
    let path = env::args().nth(1).expect("deck");
    let p = read(&fs::read(path).expect("read")).expect("package");
    for part in &p.parts {
        if let Content::Typed { root: Root::Drawing(DrawingRoot::Theme(t)), .. } = &part.content {
            let te = t.theme_elements.as_ref().expect("themeElements");
            println!("theme_elements unknown children: {:?}", te.unknown.children.iter().map(|(i, o)| (i, o.xml.chars().take(60).collect::<String>())).collect::<Vec<_>>());
            if let Some(f) = &te.fmt_scheme {
                println!("fmt_scheme: fill {} ln {} effect {} bg {} unknown {}", f.fill_style_lst.is_some(), f.ln_style_lst.is_some(), f.effect_style_lst.is_some(), f.bg_fill_style_lst.is_some(), f.unknown.children.len());
            }
            let mut missing = Vec::new();
            Element::missing_required(t.as_ref(), &mut missing);
            println!("{} {:?}", part.name, missing);
            break;
        }
    }
}
