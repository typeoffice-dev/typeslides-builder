//! The contour of a solid the camera turns, against the picture `PowerPoint` 16.114 draws of it
//! (`testing/powerpoint-probes/three-d-kinds`, `contours` and `edges`).

use super::{AT, Pixels, TURNED, frame, scene, shape, solid_fill};

/// How often the row through the middle of a grey box with a red contour and blue sides, whose
/// material is `material`, crosses its contour.
fn crossed(material: &str) -> usize {
    let element = shape(&format!(
        r#"{}{}{}<a:sp3d extrusionH="381000" contourW="50800" prstMaterial="{material}"><a:extrusionClr><a:srgbClr val="4472C4"/></a:extrusionClr><a:contourClr><a:srgbClr val="FF0000"/></a:contourClr></a:sp3d>"#,
        frame(AT, "", "rect"),
        solid_fill("808080"),
        scene(TURNED),
    ));
    let pixels = Pixels::of(&element);
    let [x0, y0, x1, y1] = pixels.extent();
    let row = usize::midpoint(y0, y1);
    let red = |x: usize| {
        let [r, g, b] = pixels.at(x, row).map(i32::from);
        r > g + 60 && r > b + 60
    };
    (x0..=x1).filter(|&x| red(x) && !red(x - 1)).count()
}

#[test]
fn a_contour_runs_along_every_edge_of_a_box_and_the_box_hides_the_far_one() {
    // The far and the near end of the side it shows, and the near end of the one it does not.
    assert_eq!(crossed("matte"), 3);
    // What is clear shows the far end of that as well.
    assert_eq!(crossed("clear"), 4);
}
