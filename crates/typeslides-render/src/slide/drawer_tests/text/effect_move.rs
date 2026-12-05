//! Words of a shape moved by a transform effect (`a:effectDag` holding `a:xfrm`).

use typecore_draw::{Affine, Item};

use super::{all, para, render, text_shape};

/// The composed maps of the glyph runs a slide draws, in drawing order.
fn run_maps(slide: String) -> Vec<Affine> {
    let drawn = render(slide);
    all(&drawn)
        .into_iter()
        .filter_map(|(at, i)| matches!(i, Item::Glyphs(_)).then_some(at))
        .collect()
}

/// PowerPoint 16.113.4 for Mac draws a shape moved by its transform effect with
/// its words, and draws the words again where they stand without the effect,
/// above the moved shape (the feature deck's `effects/transform`:
/// `scale` shrunk with its box and at full size).
#[test]
fn a_moved_shape_draws_its_words_moved_and_again_in_place() {
    let plain = text_shape("rect", "", &para(">", "scale"));
    let moved = plain.replace(
        "</p:spPr>",
        r#"<a:effectDag type="tree"><a:xfrm sx="80000" sy="60000"/></a:effectDag></p:spPr>"#,
    );
    let [in_place] = run_maps(plain)[..] else {
        panic!("one run without the effect");
    };
    let maps = run_maps(moved);
    assert_eq!(maps.len(), 2, "{maps:?}");
    let [a, b, c, d, e, f] = maps[0].matrix();
    let [pa, pb, pc, pd, pe, pf] = in_place.matrix();
    let near = |x: f64, y: f64| (x - y).abs() < 1e-9;
    assert!(
        near(a, 0.8 * pa) && near(d, 0.6 * pd) && near(b, pb) && near(c, pc),
        "moved {:?}",
        maps[0]
    );
    assert!(
        near(e, 0.8 * pe) && near(f, 0.6 * pf),
        "moved {:?}",
        maps[0]
    );
    let unmoved = maps[1].matrix();
    assert!(
        unmoved
            .iter()
            .zip(in_place.matrix())
            .all(|(x, y)| near(*x, y)),
        "in place {:?}, plain {in_place:?}",
        maps[1]
    );
}
