//! The transitions of PowerPoint's gallery: the group each stands in, its options in the order
//! the options menu lists them, the option and the duration it takes when it is picked, and
//! the element of `p:transition` each option writes (measured in PowerPoint 16.114,
//! `testing/powerpoint-probes/transition-gallery`).
//!
//! An option is stated as the XML PowerPoint writes, so the table is compared with a saved
//! deck as it stands. The same reading gives the value of the `transition` prop, and tells
//! from a slide's transition which one of the gallery it shows.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use typecore_ooxml::{Value, read_fragment};
use typecore_registry::Prop;
use typeslides_model::schema::p::SlideTransitionChoiceChoice as Choice;
use typeslides_model::schema::{p, p14};

use crate::transition::usual_side;
use crate::{PRESENTATION_COMPONENTS, Registry};

use TransitionGroup::{Dynamic, Exciting, Subtle};

/// The heading a transition stands under in the gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionGroup {
    Subtle,
    Exciting,
    /// The slide's background stays and its contents move.
    Dynamic,
}

/// One transition of the gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionPreset {
    /// The name it is looked up by, for its text and in a command.
    pub name: &'static str,
    pub group: TransitionGroup,
    /// The duration it takes when it is picked, in milliseconds, which its options share but for
    /// those of a duration of their own ([`TransitionPreset::length`]).
    pub duration: u32,
    /// What it can draw, in the order the options menu lists them: one for a transition
    /// with nothing to choose.
    pub options: &'static [TransitionOption],
    /// The place of the option it takes when it is picked.
    pub usual: usize,
}

/// One way a transition of the gallery is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionOption {
    /// The name it is looked up by; empty for the only one of its transition.
    pub name: &'static str,
    /// The element `p:transition` holds for it, as PowerPoint writes it.
    xml: &'static str,
    /// The duration it brings when it is picked, where that is not its transition's.
    duration: Option<u32>,
}

impl TransitionPreset {
    /// How long its option at `option` plays when it is picked, in milliseconds.
    #[must_use]
    pub fn length(&self, option: usize) -> u32 {
        let own = self.options.get(option).and_then(|o| o.duration);
        own.unwrap_or(self.duration)
    }
}

impl TransitionOption {
    /// The entry of the `transition` prop the option writes: the element's prop and its
    /// value; none for an option whose XML does not read, which the gallery has none of.
    #[must_use]
    pub fn entry(&self) -> Option<(String, Prop)> {
        ENTRIES
            .iter()
            .find(|e| e.xml == self.xml)
            .map(|e| (e.prop.clone(), e.value.clone()))
    }

    /// The transition the option draws, one that states no length: what a picture of it plays.
    #[must_use]
    pub fn transition(&self) -> Option<p::SlideTransition> {
        read_fragment(written(self.xml).as_bytes()).ok()
    }
}

const fn option(name: &'static str, xml: &'static str) -> TransitionOption {
    TransitionOption {
        name,
        xml,
        duration: None,
    }
}

/// An option that brings a duration of its own.
const fn timed(name: &'static str, xml: &'static str, duration: u32) -> TransitionOption {
    TransitionOption {
        name,
        xml,
        duration: Some(duration),
    }
}

/// The gallery's transitions but its first, which takes a transition away, in its order.
const PRESETS: &[TransitionPreset] = &[
    TransitionPreset {
        name: "morph",
        group: Subtle,
        duration: 2000,
        options: &[
            option("objects", r#"<p159:morph option="byObject"/>"#),
            option("words", r#"<p159:morph option="byWord"/>"#),
            option("characters", r#"<p159:morph option="byChar"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "fade",
        group: Subtle,
        duration: 700,
        options: &[
            option("smoothly", "<p:fade/>"),
            timed("throughBlack", r#"<p:fade thruBlk="1"/>"#, 1000),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "push",
        group: Subtle,
        duration: 1000,
        options: &[
            option("fromBottom", r#"<p:push dir="u"/>"#),
            option("fromLeft", r#"<p:push dir="r"/>"#),
            option("fromRight", "<p:push/>"),
            option("fromTop", r#"<p:push dir="d"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "wipe",
        group: Subtle,
        duration: 1000,
        options: &[
            option("fromRight", "<p:wipe/>"),
            option("fromTop", r#"<p:wipe dir="d"/>"#),
            option("fromLeft", r#"<p:wipe dir="r"/>"#),
            option("fromBottom", r#"<p:wipe dir="u"/>"#),
            option("fromTopRight", r#"<p:strips dir="ld"/>"#),
            option("fromBottomRight", "<p:strips/>"),
            option("fromTopLeft", r#"<p:strips dir="rd"/>"#),
            option("fromBottomLeft", r#"<p:strips dir="ru"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "split",
        group: Subtle,
        duration: 1500,
        options: &[
            option("verticalOut", r#"<p:split orient="vert"/>"#),
            option("horizontalIn", r#"<p:split dir="in"/>"#),
            option("horizontalOut", "<p:split/>"),
            option("verticalIn", r#"<p:split orient="vert" dir="in"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "reveal",
        group: Subtle,
        duration: 3400,
        options: &[
            option("smoothlyFromRight", "<p14:reveal/>"),
            option("smoothlyFromLeft", r#"<p14:reveal dir="r"/>"#),
            option("throughBlackFromRight", r#"<p14:reveal thruBlk="1"/>"#),
            option(
                "throughBlackFromLeft",
                r#"<p14:reveal thruBlk="1" dir="r"/>"#,
            ),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "cut",
        group: Subtle,
        duration: 100,
        options: &[
            option("cut", "<p:cut/>"),
            timed("throughBlack", r#"<p:cut thruBlk="1"/>"#, 500),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "randomBars",
        group: Subtle,
        duration: 1000,
        options: &[
            option("vertical", r#"<p:randomBar dir="vert"/>"#),
            option("horizontal", "<p:randomBar/>"),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "shape",
        group: Subtle,
        duration: 800,
        options: &[
            option("circle", "<p:circle/>"),
            option("diamond", "<p:diamond/>"),
            timed("plus", "<p:plus/>", 1000),
            timed("in", r#"<p:zoom dir="in"/>"#, 1200),
            timed("out", "<p:zoom/>", 1200),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "uncover",
        group: Subtle,
        duration: 750,
        options: &[
            option("fromRight", "<p:pull/>"),
            option("fromTop", r#"<p:pull dir="d"/>"#),
            option("fromLeft", r#"<p:pull dir="r"/>"#),
            option("fromBottom", r#"<p:pull dir="u"/>"#),
            timed("fromTopRight", r#"<p:pull dir="ld"/>"#, 1000),
            timed("fromBottomRight", r#"<p:pull dir="lu"/>"#, 1000),
            timed("fromTopLeft", r#"<p:pull dir="rd"/>"#, 1000),
            timed("fromBottomLeft", r#"<p:pull dir="ru"/>"#, 1000),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "cover",
        group: Subtle,
        duration: 1000,
        options: &[
            option("fromRight", "<p:cover/>"),
            option("fromTop", r#"<p:cover dir="d"/>"#),
            option("fromLeft", r#"<p:cover dir="r"/>"#),
            option("fromBottom", r#"<p:cover dir="u"/>"#),
            option("fromTopRight", r#"<p:cover dir="ld"/>"#),
            option("fromBottomRight", r#"<p:cover dir="lu"/>"#),
            option("fromTopLeft", r#"<p:cover dir="rd"/>"#),
            option("fromBottomLeft", r#"<p:cover dir="ru"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "flash",
        group: Subtle,
        duration: 1000,
        options: &[option("", "<p14:flash/>")],
        usual: 0,
    },
    TransitionPreset {
        name: "fallOver",
        group: Exciting,
        duration: 2000,
        options: &[
            option("left", r#"<p15:prstTrans prst="fallOver"/>"#),
            option("right", r#"<p15:prstTrans prst="fallOver" invX="1"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "drape",
        group: Exciting,
        duration: 2000,
        options: &[
            option("left", r#"<p15:prstTrans prst="drape"/>"#),
            option("right", r#"<p15:prstTrans prst="drape" invX="1"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "curtains",
        group: Exciting,
        duration: 6000,
        options: &[option("", r#"<p15:prstTrans prst="curtains"/>"#)],
        usual: 0,
    },
    TransitionPreset {
        name: "wind",
        group: Exciting,
        duration: 2000,
        options: &[
            option("right", r#"<p15:prstTrans prst="wind"/>"#),
            option("left", r#"<p15:prstTrans prst="wind" invX="1"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "prestige",
        group: Exciting,
        duration: 2000,
        options: &[option("", r#"<p15:prstTrans prst="prestige"/>"#)],
        usual: 0,
    },
    TransitionPreset {
        name: "fracture",
        group: Exciting,
        duration: 2000,
        options: &[option("", r#"<p15:prstTrans prst="fracture"/>"#)],
        usual: 0,
    },
    TransitionPreset {
        name: "crush",
        group: Exciting,
        duration: 2000,
        options: &[option("", r#"<p15:prstTrans prst="crush"/>"#)],
        usual: 0,
    },
    TransitionPreset {
        name: "peelOff",
        group: Exciting,
        duration: 1250,
        options: &[
            option("left", r#"<p15:prstTrans prst="peelOff"/>"#),
            option("right", r#"<p15:prstTrans prst="peelOff" invX="1"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "pageCurl",
        group: Exciting,
        duration: 1250,
        options: &[
            option("doubleLeft", r#"<p15:prstTrans prst="pageCurlDouble"/>"#),
            option(
                "doubleRight",
                r#"<p15:prstTrans prst="pageCurlDouble" invX="1"/>"#,
            ),
            option("singleLeft", r#"<p15:prstTrans prst="pageCurlSingle"/>"#),
            option(
                "singleRight",
                r#"<p15:prstTrans prst="pageCurlSingle" invX="1"/>"#,
            ),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "airplane",
        group: Exciting,
        duration: 1250,
        options: &[
            option("right", r#"<p15:prstTrans prst="airplane"/>"#),
            option("left", r#"<p15:prstTrans prst="airplane" invX="1"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "origami",
        group: Exciting,
        duration: 3250,
        options: &[
            option("left", r#"<p15:prstTrans prst="origami"/>"#),
            option("right", r#"<p15:prstTrans prst="origami" invX="1"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "dissolve",
        group: Exciting,
        duration: 1200,
        options: &[option("", "<p:dissolve/>")],
        usual: 0,
    },
    TransitionPreset {
        name: "checkerboard",
        group: Exciting,
        duration: 2500,
        options: &[
            option("fromLeft", "<p:checker/>"),
            option("fromTop", r#"<p:checker dir="vert"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "blinds",
        group: Exciting,
        duration: 1600,
        options: &[
            option("vertical", r#"<p:blinds dir="vert"/>"#),
            timed("horizontal", "<p:blinds/>", 1400),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "clock",
        group: Exciting,
        duration: 1000,
        options: &[
            option("clockwise", r#"<p:wheel spokes="1"/>"#),
            option("counterclockwise", r#"<p14:wheelReverse spokes="1"/>"#),
            option("wedge", "<p:wedge/>"),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "ripple",
        group: Exciting,
        duration: 1400,
        options: &[
            option("fromCenter", "<p14:ripple/>"),
            timed("fromTopRight", r#"<p14:ripple dir="ld"/>"#, 1500),
            timed("fromBottomRight", r#"<p14:ripple dir="lu"/>"#, 1500),
            timed("fromTopLeft", r#"<p14:ripple dir="rd"/>"#, 1500),
            timed("fromBottomLeft", r#"<p14:ripple dir="ru"/>"#, 1500),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "honeycomb",
        group: Exciting,
        duration: 4400,
        options: &[option("", "<p14:honeycomb/>")],
        usual: 0,
    },
    TransitionPreset {
        name: "glitter",
        group: Exciting,
        duration: 3900,
        options: &[
            option("diamondsFromLeft", r#"<p14:glitter dir="r"/>"#),
            option("diamondsFromRight", "<p14:glitter/>"),
            option("diamondsFromTop", r#"<p14:glitter dir="d"/>"#),
            option("diamondsFromBottom", r#"<p14:glitter dir="u"/>"#),
            option(
                "hexagonsFromLeft",
                r#"<p14:glitter dir="r" pattern="hexagon"/>"#,
            ),
            option("hexagonsFromRight", r#"<p14:glitter pattern="hexagon"/>"#),
            option(
                "hexagonsFromTop",
                r#"<p14:glitter dir="d" pattern="hexagon"/>"#,
            ),
            option(
                "hexagonsFromBottom",
                r#"<p14:glitter dir="u" pattern="hexagon"/>"#,
            ),
        ],
        usual: 5,
    },
    TransitionPreset {
        name: "vortex",
        group: Exciting,
        duration: 4000,
        options: &[
            option("fromLeft", r#"<p14:vortex dir="r"/>"#),
            option("fromRight", "<p14:vortex/>"),
            option("fromTop", r#"<p14:vortex dir="d"/>"#),
            option("fromBottom", r#"<p14:vortex dir="u"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "shred",
        group: Exciting,
        duration: 3000,
        options: &[
            option("stripsIn", "<p14:shred/>"),
            option("stripsOut", r#"<p14:shred dir="out"/>"#),
            option("particlesIn", r#"<p14:shred pattern="rectangle"/>"#),
            option(
                "particlesOut",
                r#"<p14:shred pattern="rectangle" dir="out"/>"#,
            ),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "switch",
        group: Exciting,
        duration: 1250,
        options: &[
            option("right", r#"<p14:switch dir="r"/>"#),
            option("left", r#"<p14:switch dir="l"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "flip",
        group: Exciting,
        duration: 1250,
        options: &[
            option("right", r#"<p14:flip dir="r"/>"#),
            option("left", r#"<p14:flip dir="l"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "gallery",
        group: Exciting,
        duration: 1600,
        options: &[
            option("fromRight", r#"<p14:gallery dir="l"/>"#),
            option("fromLeft", r#"<p14:gallery dir="r"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "cube",
        group: Exciting,
        duration: 1200,
        options: &[
            option("fromRight", "<p14:prism/>"),
            option("fromBottom", r#"<p14:prism dir="u"/>"#),
            option("fromLeft", r#"<p14:prism dir="r"/>"#),
            option("fromTop", r#"<p14:prism dir="d"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "doors",
        group: Exciting,
        duration: 1400,
        options: &[
            option("vertical", r#"<p14:doors dir="vert"/>"#),
            option("horizontal", "<p14:doors/>"),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "box",
        group: Exciting,
        duration: 1600,
        options: &[
            option("fromRight", r#"<p14:prism isInverted="1"/>"#),
            option("fromBottom", r#"<p14:prism dir="u" isInverted="1"/>"#),
            option("fromLeft", r#"<p14:prism dir="r" isInverted="1"/>"#),
            option("fromTop", r#"<p14:prism dir="d" isInverted="1"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "comb",
        group: Exciting,
        duration: 1000,
        options: &[
            option("horizontal", "<p:comb/>"),
            option("vertical", r#"<p:comb dir="vert"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "zoom",
        group: Exciting,
        duration: 900,
        options: &[
            option("in", r#"<p14:warp dir="in"/>"#),
            option("out", "<p14:warp/>"),
            timed("zoomAndRotate", "<p:newsflash/>", 1500),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "random",
        group: Exciting,
        duration: 1500,
        options: &[option("", "<p:random/>")],
        usual: 0,
    },
    TransitionPreset {
        name: "pan",
        group: Dynamic,
        duration: 1300,
        options: &[
            option("fromBottom", r#"<p14:pan dir="u"/>"#),
            option("fromLeft", r#"<p14:pan dir="r"/>"#),
            option("fromRight", "<p14:pan/>"),
            option("fromTop", r#"<p14:pan dir="d"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "ferrisWheel",
        group: Dynamic,
        duration: 2000,
        options: &[
            option("fromRight", r#"<p14:ferris dir="l"/>"#),
            option("fromLeft", r#"<p14:ferris dir="r"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "conveyor",
        group: Dynamic,
        duration: 1600,
        options: &[
            option("fromRight", r#"<p14:conveyor dir="l"/>"#),
            option("fromLeft", r#"<p14:conveyor dir="r"/>"#),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "rotate",
        group: Dynamic,
        duration: 2000,
        options: &[
            option("fromRight", r#"<p14:prism isContent="1"/>"#),
            option("fromBottom", r#"<p14:prism dir="u" isContent="1"/>"#),
            timed("fromLeft", r#"<p14:prism dir="r" isContent="1"/>"#, 1600),
            timed("fromTop", r#"<p14:prism dir="d" isContent="1"/>"#, 1600),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "window",
        group: Dynamic,
        duration: 1500,
        options: &[
            option("vertical", r#"<p14:window dir="vert"/>"#),
            option("horizontal", "<p14:window/>"),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "orbit",
        group: Dynamic,
        duration: 1600,
        options: &[
            option("fromRight", r#"<p14:prism isContent="1" isInverted="1"/>"#),
            option(
                "fromBottom",
                r#"<p14:prism dir="u" isContent="1" isInverted="1"/>"#,
            ),
            option(
                "fromLeft",
                r#"<p14:prism dir="r" isContent="1" isInverted="1"/>"#,
            ),
            option(
                "fromTop",
                r#"<p14:prism dir="d" isContent="1" isInverted="1"/>"#,
            ),
        ],
        usual: 0,
    },
    TransitionPreset {
        name: "flyThrough",
        group: Dynamic,
        duration: 800,
        options: &[
            option("in", "<p14:flythrough/>"),
            option("out", r#"<p14:flythrough dir="out"/>"#),
            timed("inWithBounce", r#"<p14:flythrough hasBounce="1"/>"#, 900),
            timed(
                "outWithBounce",
                r#"<p14:flythrough dir="out" hasBounce="1"/>"#,
                900,
            ),
        ],
        usual: 0,
    },
];

/// The transitions of PowerPoint's gallery but its first, which takes a transition away, in
/// the gallery's order.
#[must_use]
pub fn transition_presets() -> &'static [TransitionPreset] {
    PRESETS
}

/// The transition of the gallery named `name`.
#[must_use]
pub fn transition_preset(name: &str) -> Option<&'static TransitionPreset> {
    PRESETS.iter().find(|p| p.name == name)
}

/// The transition of the gallery the slide transition `t` shows and the place of its option;
/// none for a transition the gallery does not hold, one that states only times or sound
/// among them.
#[must_use]
pub fn transition_shown(t: &p::SlideTransition) -> Option<(&'static TransitionPreset, usize)> {
    let drawn = drawn(t.choice.as_ref()?);
    let entry = ENTRIES.iter().find(|e| e.drawn == drawn)?;
    Some((&PRESETS[entry.preset], entry.option))
}

/// An option of the gallery as it is read.
struct Entry {
    preset: usize,
    option: usize,
    xml: &'static str,
    /// The element and its attributes, those it leaves out at the schema's values.
    drawn: String,
    prop: String,
    value: Prop,
}

/// Every option of the gallery, in its order. An option that does not read is left out; the
/// test over the table proves there is none.
static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    PRESETS
        .iter()
        .enumerate()
        .flat_map(|(preset, p)| {
            p.options
                .iter()
                .enumerate()
                .filter_map(move |(option, o)| read(preset, option, o.xml))
        })
        .collect()
});

/// The namespaces the elements of the table are written in.
const NAMESPACES: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main""#;

/// The transition that holds the element `xml`, as a slide holds it.
fn written(xml: &str) -> String {
    format!("<p:transition {NAMESPACES}>{xml}</p:transition>")
}

fn read(preset: usize, option: usize, xml: &'static str) -> Option<Entry> {
    let whole = written(xml);
    let model: p::SlideTransition = read_fragment(whole.as_bytes()).ok()?;
    let (node, _) = Registry::new(&PRESENTATION_COMPONENTS)
        .node_from_xml("p:CT_SlideTransition", &whole, &BTreeMap::new())
        .ok()?;
    let (prop, value) = node.props.into_iter().next()?;
    Some(Entry {
        preset,
        option,
        xml,
        drawn: drawn(model.choice.as_ref()?),
        prop,
        value,
    })
}

/// What `choice` draws: its element and its attributes, one it leaves out at the value the
/// schema gives it.
fn drawn(choice: &Choice) -> String {
    let text = |name: &str, values: &[String]| {
        let mut out = name.to_string();
        for value in values {
            out.push(' ');
            out.push_str(value);
        }
        out
    };
    let flag = |b: Option<bool>| b.unwrap_or(false).to_string();
    match choice {
        Choice::Blinds(o) => text("blinds", &[or(&o.dir, "horz")]),
        Choice::Checker(o) => text("checker", &[or(&o.dir, "horz")]),
        Choice::Circle(_) => text("circle", &[]),
        Choice::Dissolve(_) => text("dissolve", &[]),
        Choice::Comb(o) => text("comb", &[or(&o.dir, "horz")]),
        Choice::Cover(e) => text("cover", &[or(&e.dir, "l")]),
        Choice::Cut(b) => text("cut", &[flag(b.thru_blk)]),
        Choice::Diamond(_) => text("diamond", &[]),
        Choice::Fade(b) => text("fade", &[flag(b.thru_blk)]),
        Choice::Newsflash(_) => text("newsflash", &[]),
        Choice::Plus(_) => text("plus", &[]),
        Choice::Pull(e) => text("pull", &[or(&e.dir, "l")]),
        Choice::Push(s) => text("push", &[or(&s.dir, "l")]),
        Choice::Random(_) => text("random", &[]),
        Choice::RandomBar(o) => text("randomBar", &[or(&o.dir, "horz")]),
        Choice::Split(s) => text("split", &[or(&s.orient, "horz"), or(&s.dir, "out")]),
        Choice::Strips(c) => text("strips", &[or(&c.dir, "lu")]),
        Choice::Wedge(_) => text("wedge", &[]),
        Choice::Wheel(w) => text("wheel", &[spokes(w)]),
        Choice::Wipe(s) => text("wipe", &[or(&s.dir, "l")]),
        Choice::Zoom(z) => text("zoom", &[or(&z.dir, "out")]),
        Choice::Flash(_) => text("p14:flash", &[]),
        Choice::Vortex(s) => text("p14:vortex", &[or(&s.dir, "l")]),
        Choice::Switch(d) => text("p14:switch", &[turned(d, "switch")]),
        Choice::Flip(d) => text("p14:flip", &[turned(d, "flip")]),
        Choice::Ripple(r) => text("p14:ripple", &[or(&r.dir, "center")]),
        Choice::Glitter(g) => text("p14:glitter", &[or(&g.dir, "l"), or(&g.pattern, "diamond")]),
        Choice::Honeycomb(_) => text("p14:honeycomb", &[]),
        Choice::Prism(s) => text(
            "p14:prism",
            &[or(&s.dir, "l"), flag(s.is_content), flag(s.is_inverted)],
        ),
        Choice::Doors(o) => text("p14:doors", &[or(&o.dir, "horz")]),
        Choice::Window(o) => text("p14:window", &[or(&o.dir, "horz")]),
        Choice::Shred(s) => text("p14:shred", &[or(&s.pattern, "strip"), or(&s.dir, "in")]),
        Choice::Ferris(d) => text("p14:ferris", &[turned(d, "ferris")]),
        Choice::Flythrough(f) => text("p14:flythrough", &[or(&f.dir, "in"), flag(f.has_bounce)]),
        Choice::Warp(z) => text("p14:warp", &[or(&z.dir, "out")]),
        Choice::Gallery(d) => text("p14:gallery", &[turned(d, "gallery")]),
        Choice::Conveyor(d) => text("p14:conveyor", &[turned(d, "conveyor")]),
        Choice::Pan(s) => text("p14:pan", &[or(&s.dir, "l")]),
        Choice::Reveal(r) => text("p14:reveal", &[flag(r.thru_blk), or(&r.dir, "l")]),
        Choice::WheelReverse(w) => text("p14:wheelReverse", &[spokes(w)]),
        Choice::PrstTrans(t) => text(
            "p15:prstTrans",
            &[
                t.prst.clone().unwrap_or_default(),
                flag(t.inv_x),
                flag(t.inv_y),
            ],
        ),
        Choice::Morph(m) => text("p159:morph", &[or(&m.option, "byObject")]),
    }
}

/// An attribute's token, `usual` where it is left out.
fn or<T: Value>(value: &Option<T>, usual: &str) -> String {
    value
        .as_ref()
        .map_or_else(|| usual.to_string(), Value::format)
}

/// The side the transition of the prop `name` goes to, the one it is written with where it states
/// none.
fn turned(d: &p14::LeftRightDirectionTransition, name: &str) -> String {
    or(&d.dir, usual_side(name).unwrap_or_default())
}

/// The spokes of a wheel, 4 where it states none.
fn spokes(w: &p::WheelTransition) -> String {
    w.spokes.unwrap_or(4).to_string()
}
