//! What the package lacks goes out of whatever stands around it: a slide put together at random, of
//! shapes, groups, branches in any order and elements the deck keeps as written, with references
//! that name nothing on any tag, namespaces declared on any, and comments that read like tags.

use typeslides_pptx::disassemble;

use super::stand_ins::{COMPATIBILITY, LOST_INK, STAND_IN};
use super::{SHOWS, SLIDE, changed, dangling, text, written};

/// Numbers by xorshift64*, the same in each run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let drawn = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33;
        usize::try_from(drawn).unwrap() % end
    }

    fn pick<'t>(&mut self, of: &[&'t str]) -> &'t str {
        of[self.below(of.len())]
    }
}

/// What may stand on a start tag beside what it has to state.
const STATED: [&str; 7] = [
    "",
    "",
    " r:id=\"rIdNone\"",
    " xmlns:y=\"urn:near\"",
    " xmlns=\"\" r:embed='rIdNone'",
    "\n\tr:id = \"rIdNone\"",
    " xmlns:y='urn:\"near\"' r:id=\"\"",
];

/// What stands between elements and is none.
const BETWEEN: [&str; 5] = [
    "",
    "",
    "",
    "<!-- <p:sp r:id=\"rIdNone\"> -->",
    "<?mark <p:sp r:id=\"rIdNone\">?>",
];

/// What an element the deck keeps as written may hold besides.
const TEXT: [&str; 3] = ["", "\"", "<![CDATA[<p:sp r:id=\"rIdNone\">]]>"];

/// A frame of a chart the package lacks.
const LOST_CHART: &str = concat!(
    "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"96\" name=\"Lost chart\"/>",
    "<p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic>",
    "<a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\">",
    "<c:chart xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" r:id=\"rIdNone\"/>",
    "</a:graphicData></a:graphic></p:graphicFrame>",
);

struct Trees {
    rng: Rng,
    /// The shapes written so far, each named by its number.
    shapes: usize,
    /// Those no branch stands around.
    sure: Vec<String>,
}

impl Trees {
    /// `many` elements at most, and what stands between them.
    fn elements(&mut self, many: usize, depth: usize, in_branch: bool) -> String {
        let mut out = String::new();
        for _ in 0..self.rng.below(many + 1) {
            out += self.rng.pick(&BETWEEN);
            out += &self.element(depth, in_branch);
        }
        out + self.rng.pick(&BETWEEN)
    }

    fn element(&mut self, depth: usize, in_branch: bool) -> String {
        let stated = self.rng.pick(&STATED);
        match self.rng.below(if depth == 0 { 3 } else { 6 }) {
            0 => {
                let name = format!("Shape {}", self.shapes);
                self.shapes += 1;
                if !in_branch {
                    self.sure.push(name.clone());
                }
                let shape = STAND_IN.replacen("<p:sp>", &format!("<p:sp{stated}>"), 1);
                shape.replacen("Stands in", &name, 1)
            }
            1 => LOST_CHART.to_string(),
            2 => {
                let held = [self.rng.pick(&BETWEEN), self.rng.pick(&TEXT)].concat();
                let within = self.rng.pick(&STATED);
                format!("<x:mark xmlns:x=\"urn:example\"{stated}>{held}<x:in{within}/></x:mark>")
            }
            3 => format!(
                "<p:grpSp{stated}><p:nvGrpSpPr><p:cNvPr id=\"98\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}</p:grpSp>",
                self.elements(3, depth - 1, in_branch)
            ),
            _ => {
                let mut branches = String::new();
                for _ in 0..1 + self.rng.below(3) {
                    branches += self.rng.pick(&BETWEEN);
                    branches += &self.branch(depth - 1);
                }
                format!(
                    "<mc:AlternateContent {COMPATIBILITY}{stated}>{branches}</mc:AlternateContent>"
                )
            }
        }
    }

    fn branch(&mut self, depth: usize) -> String {
        let stated = self.rng.pick(&STATED);
        let requires = "xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\" Requires=\"p14\"";
        match self.rng.below(4) {
            0 => LOST_INK.replacen("<mc:Choice", &format!("<mc:Choice{stated}"), 1),
            1 => format!(
                "<mc:Choice {requires}{stated}>{}</mc:Choice>",
                self.elements(2, depth, true)
            ),
            _ => format!(
                "<mc:Fallback{stated}>{}</mc:Fallback>",
                self.elements(2, depth, true)
            ),
        }
    }
}

/// The slide reads and is written with nothing that dangles, holds each shape no branch stands
/// around, and reads again as it was written.
#[test]
fn what_is_lost_goes_out_of_any_tree() {
    let mut trees = Trees {
        rng: Rng(0x9E37_79B9_7F4A_7C15),
        shapes: 0,
        sure: Vec::new(),
    };
    let held: String = (0..500).map(|_| trees.element(4, false)).collect();
    let back = changed(
        SHOWS,
        &[(SLIDE, "</p:spTree>", &format!("{held}</p:spTree>"))],
    );
    let package = written(&back);
    let mut left = dangling(&package);
    left.retain(|line| !line.contains(": a:hlink"));
    assert_eq!(left, [""; 0]);
    let slide = text(&package, SLIDE);
    assert!(trees.sure.len() > 100);
    for name in &trees.sure {
        assert!(slide.contains(&format!("name=\"{name}\"")), "{name}");
    }
    let again = disassemble(&package).unwrap();
    assert_eq!(again.dropped, [""; 0]);
    assert_eq!(text(&written(&again), SLIDE), slide);
}
