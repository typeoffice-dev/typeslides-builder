//! The animations of versions before PowerPoint 2002 ([MS-PPT] 2.8.2): a shape states one effect
//! for itself, how its text is built and what follows the effect. A page without a timeline gets
//! the one PowerPoint 16.114 makes of them (`testing/powerpoint-probes/binary-ppt`).

mod effects;

use std::fmt::Write;

use super::record::{Record, kind};
use super::sheet::Shape;
use super::text::{Text, TextColor};
use super::unread::Left;
use super::xml::{Context, Rels, is_connector};
use effects::{Act, Effect, Value};

/// The type of a shape that is a picture's frame.
const PICTURE: u16 = 75;
/// How long an effect takes for each word and for each letter of a text that appears by them, in
/// milliseconds.
const WORD: u32 = 300;
const LETTER: u32 = 75;

/// The animation a shape states (`AnimationInfoAtom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Animation {
    /// The colour the shape gets once the next one appears.
    dimmed: Option<TextColor>,
    flags: u32,
    sound: u32,
    /// How long it waits when it starts by itself, in milliseconds.
    delay: i32,
    order: i16,
    build: u8,
    effect: u8,
    direction: u8,
    after: u8,
    by: u8,
}

impl Animation {
    const REVERSED: u32 = 1;
    const BY_ITSELF: u32 = 1 << 2;
    const SOUND: u32 = 3 << 4;
    const SILENCES: u32 = 3 << 6;
    /// The shape appears, not only its text.
    const SHAPE: u32 = 1 << 14;

    /// The animation the `AnimationInfoContainer` `container` states.
    pub fn read(container: &Record<'_>) -> Option<Animation> {
        let atom = container.child(kind::ANIMATION_INFO_ATOM)?;
        Some(Animation {
            dimmed: TextColor::read(atom.data),
            flags: atom.u32(4)?,
            sound: atom.u32(8)?,
            delay: atom.i32(12)?,
            order: atom.i16(16)?,
            build: atom.u8(20)?,
            effect: atom.u8(21)?,
            direction: atom.u8(22)?,
            after: atom.u8(23)?,
            by: atom.u8(24)?,
        })
    }

    /// Whether the shape is animated: one that follows its master's or has none states so by the
    /// order or the build.
    fn plays(&self) -> bool {
        self.order >= 0 && !matches!(self.build, 0 | 0xFE)
    }

    fn states(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
}

/// The paragraphs of a text that say anything: the number of each, its outline level, and how many
/// letters and words it has.
fn paragraphs(text: &Text) -> Vec<Paragraph> {
    let mut found = Vec::new();
    let mut runs = text.paras.iter();
    let (mut level, mut until) = (0, 0usize);
    let mut at = 0usize;
    for (number, chars) in text.chars.split(|c| *c == 0x0D).enumerate() {
        while until <= at {
            let Some(run) = runs.next() else { break };
            until = until.saturating_add(run.count.max(1));
            level = run.level;
        }
        at += chars.len() + 1;
        let blank = |c: &u16| char::from_u32(u32::from(*c)).is_some_and(char::is_whitespace);
        let words = chars.split(blank).filter(|word| !word.is_empty()).count();
        if words > 0 {
            found.push(Paragraph {
                number,
                level,
                letters: chars.len(),
                words,
            });
        }
    }
    found
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Paragraph {
    number: usize,
    level: u16,
    letters: usize,
    words: usize,
}

/// When an effect starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    Click,
    /// After what is before it, so many milliseconds later.
    After(i32),
    /// With the one before it.
    With,
}

/// What an effect appears on.
struct Target {
    xml: String,
    /// How many letters and words of text it has; none for the shape itself.
    text: Option<(usize, usize)>,
}

/// The `p:timing` of a page whose shapes are `shapes`, by the animation each states for itself;
/// empty when none does. What cannot be written is counted.
pub(crate) fn older_timing(shapes: &[Shape], cx: &Context<'_>, rels: &mut Rels) -> String {
    let mut found = Vec::new();
    let mut pending: Vec<&Shape> = shapes.iter().rev().collect();
    while let Some(s) = pending.pop() {
        if let Some(animation) = s.animation.filter(Animation::plays) {
            found.push((s, animation));
        }
        pending.extend(s.children.iter().rev());
    }
    // Shapes of one order appear in the order they stand in.
    found.sort_by_key(|(_, animation)| animation.order);
    let mut page = Page::new(cx, rels);
    for (shape, animation) in found {
        page.shape(shape, &animation);
        if cx.over(page.nodes.len()) {
            return String::new();
        }
    }
    page.xml()
}

/// The timeline of a page while it is written.
struct Page<'a> {
    cx: &'a Context<'a>,
    rels: &'a mut Rels,
    nodes: String,
    builds: String,
    /// The number the next node gets: the root and the main sequence have the first two.
    next: u32,
    /// Whether a step and a group of effects are open.
    open: bool,
    /// When the group that is open began and when all in it have ended, since the click.
    began: u64,
    ended: u64,
}

impl<'a> Page<'a> {
    fn new(cx: &'a Context<'a>, rels: &'a mut Rels) -> Page<'a> {
        Page {
            cx,
            rels,
            nodes: String::new(),
            builds: String::new(),
            next: 3,
            open: false,
            began: 0,
            ended: 0,
        }
    }

    fn number(&mut self) -> u32 {
        let number = self.next;
        self.next += 1;
        number
    }

    /// Writes the effects of `shape`, one for each part of it that appears for itself.
    fn shape(&mut self, shape: &Shape, animation: &Animation) {
        let Some(effect) = Effect::read(animation.effect, animation.direction) else {
            self.cx.leave(Left::Animation);
            return;
        };
        let spid = shape.spid;
        let text = shape.text.as_deref().map(paragraphs).unwrap_or_default();
        let built = shape.children.is_empty()
            && shape.object.is_none()
            && shape.shape_type != PICTURE
            && !is_connector(shape);
        let whole = text.is_empty() || animation.states(Animation::SHAPE);
        let own = if animation.states(Animation::BY_ITSELF) {
            Start::After(animation.delay.max(0))
        } else {
            Start::Click
        };
        let mut build = String::new();
        if (2..=6).contains(&animation.build) && !text.is_empty() {
            let deepest = u16::from(animation.build) - 2;
            if whole {
                let xml = format!("<p:spTgt spid=\"{spid}\"><p:bg/></p:spTgt>");
                self.effect(&effect, animation, built, own, &Target { xml, text: None });
            }
            // A paragraph below the level appears with the one it stands under.
            let mut steps: Vec<Vec<Paragraph>> = Vec::new();
            for paragraph in text {
                match steps.last_mut() {
                    Some(step) if paragraph.level > deepest => step.push(paragraph),
                    _ => steps.push(vec![paragraph]),
                }
            }
            if animation.states(Animation::REVERSED) {
                steps.reverse();
            }
            for step in steps {
                for (i, p) in step.iter().enumerate() {
                    let number = p.number;
                    let target = Target {
                        xml: format!(
                            "<p:spTgt spid=\"{spid}\"><p:txEl><p:pRg st=\"{number}\" end=\"{number}\"/></p:txEl></p:spTgt>"
                        ),
                        text: Some((p.letters, p.words)),
                    };
                    let start = if i == 0 { own } else { Start::With };
                    self.effect(&effect, animation, built, start, &target);
                    if self.cx.over(self.nodes.len()) {
                        return;
                    }
                }
            }
            build.push_str(" build=\"p\"");
            if deepest > 0 {
                let _ = write!(build, " bldLvl=\"{}\"", deepest + 1);
            }
        } else {
            // A chart that appears by its parts appears as a whole.
            if animation.build > 6 {
                self.cx.leave(Left::Animation);
            }
            let xml = if whole {
                format!("<p:spTgt spid=\"{spid}\"/>")
            } else {
                format!(
                    "<p:spTgt spid=\"{spid}\"><p:txEl><p:charRg st=\"4294967295\" end=\"4294967295\"/></p:txEl></p:spTgt>"
                )
            };
            let (letters, words) = (text.iter()).fold((0, 0), |(letters, words), p| {
                (letters + p.letters, words + p.words)
            });
            let text = (!text.is_empty()).then_some((letters, words));
            self.effect(&effect, animation, built, own, &Target { xml, text });
        }
        if !built {
            return;
        }
        if whole {
            build.push_str(" animBg=\"1\"");
        }
        build.push_str(" autoUpdateAnimBg=\"0\"");
        if animation.states(Animation::REVERSED) {
            build.push_str(" rev=\"1\"");
        }
        if let Start::After(delay) = own
            && build.starts_with(" build")
        {
            let _ = write!(build, " advAuto=\"{delay}\"");
        }
        let _ = write!(self.builds, "<p:bldP spid=\"{spid}\" grpId=\"0\"{build}/>");
    }

    /// Opens the step or the group an effect that starts by `start` stands in.
    fn place(&mut self, start: Start) {
        let after = match start {
            Start::With if self.open => return,
            Start::After(_) => true,
            Start::Click | Start::With => false,
        };
        let first = !self.open;
        if self.open {
            // The group ends, and the step with it when a click starts the next one.
            self.nodes.push_str("</p:childTnLst></p:cTn></p:par>");
            if !after {
                self.nodes.push_str("</p:childTnLst></p:cTn></p:par>");
            }
        }
        if first || !after {
            let number = self.number();
            let by_itself = if first && after {
                "<p:cond evt=\"onBegin\" delay=\"0\"><p:tn val=\"2\"/></p:cond>"
            } else {
                ""
            };
            let _ = write!(
                self.nodes,
                "<p:par><p:cTn id=\"{number}\" fill=\"hold\" nodeType=\"clickPar\"><p:stCondLst><p:cond delay=\"indefinite\"/>{by_itself}</p:stCondLst><p:childTnLst>"
            );
            (self.began, self.ended) = (0, 0);
        } else {
            self.began = self.ended;
        }
        let kind = if first || !after {
            "withGroup"
        } else {
            "afterGroup"
        };
        let number = self.number();
        let _ = write!(
            self.nodes,
            "<p:par><p:cTn id=\"{number}\" fill=\"hold\" nodeType=\"{kind}\"><p:stCondLst><p:cond delay=\"{}\"/></p:stCondLst><p:childTnLst>",
            self.began
        );
        self.open = true;
    }

    /// Writes `effect` on `target`.
    fn effect(
        &mut self,
        effect: &Effect,
        animation: &Animation,
        built: bool,
        start: Start,
        target: &Target,
    ) {
        self.place(start);
        let id = self.number();
        let (starts, delay) = match start {
            Start::Click => ("clickEffect", 0),
            Start::After(delay) => ("afterEffect", delay),
            Start::With => ("withEffect", 0),
        };
        // By words or letters the effect takes a time for each of them.
        let (by, lasts) = match animation.by {
            1 => ("wd", WORD),
            2 => ("lt", LETTER),
            _ => ("", effect.lasts),
        };
        let mut iterate = String::new();
        let mut count = 1;
        if let (1 | 2, Some((letters, words))) = (animation.by, target.text) {
            count = if by == "wd" { words } else { letters };
            let pause = if effect.preset == Effect::APPEAR {
                format!("<p:tmAbs val=\"{lasts}\"/>")
            } else {
                "<p:tmPct val=\"100000\"/>".to_string()
            };
            iterate = format!("<p:iterate type=\"{by}\">{pause}</p:iterate>");
        }
        let length = u64::from(lasts).saturating_mul(count as u64);
        self.ended = self
            .ended
            .max(self.began + u64::from(delay.unsigned_abs()) + length);
        let group = if built { " grpId=\"0\"" } else { "" };
        let _ = write!(
            self.nodes,
            "<p:par><p:cTn id=\"{id}\" presetID=\"{}\" presetClass=\"entr\" presetSubtype=\"{}\" fill=\"hold\"{group} nodeType=\"{starts}\"><p:stCondLst><p:cond delay=\"{delay}\"/></p:stCondLst>{iterate}<p:childTnLst>",
            effect.preset, effect.kind
        );
        let xml = &target.xml;
        let number = self.number();
        let shown = if effect.flashes {
            format!("dur=\"{lasts}\"")
        } else {
            "dur=\"1\" fill=\"hold\"".to_string()
        };
        // One that does nothing else shows the shape as its time ends.
        let waits = if effect.acts.is_empty() && !effect.flashes {
            lasts - 1
        } else {
            0
        };
        let _ = write!(
            self.nodes,
            "<p:set><p:cBhvr><p:cTn id=\"{number}\" {shown}><p:stCondLst><p:cond delay=\"{waits}\"/></p:stCondLst></p:cTn><p:tgtEl>{xml}</p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val=\"visible\"/></p:to></p:set>"
        );
        for act in &effect.acts {
            let number = self.number();
            match act {
                Act::Shows(filter) => {
                    let _ = write!(
                        self.nodes,
                        "<p:animEffect transition=\"in\" filter=\"{filter}\"><p:cBhvr><p:cTn id=\"{number}\" dur=\"{lasts}\"/><p:tgtEl>{xml}</p:tgtEl></p:cBhvr></p:animEffect>"
                    );
                }
                Act::Moves(moves) => {
                    let adds = if moves.adds { " additive=\"base\"" } else { "" };
                    let holds = if moves.holds { " fill=\"hold\"" } else { "" };
                    let _ = write!(
                        self.nodes,
                        "<p:anim calcmode=\"lin\" valueType=\"num\"><p:cBhvr{adds}><p:cTn id=\"{number}\" dur=\"{lasts}\"{holds}/><p:tgtEl>{xml}</p:tgtEl><p:attrNameLst><p:attrName>{}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst>{}</p:tavLst></p:anim>",
                        moves.attribute,
                        values(&moves.from, &moves.to)
                    );
                }
            }
        }
        self.nodes.push_str("</p:childTnLst>");
        let under = self.under(animation, id, xml);
        if !under.is_empty() {
            let _ = write!(self.nodes, "<p:subTnLst>{under}</p:subTnLst>");
        }
        self.nodes.push_str("</p:cTn></p:par>");
    }

    /// What comes with the effect numbered `id` on `target`: what becomes of the shape after it,
    /// and its sound.
    fn under(&mut self, animation: &Animation, id: u32, target: &str) -> String {
        const NEXT: &str = "<p:cTn dur=\"1\" fill=\"hold\" display=\"0\" masterRel=\"nextClick\" afterEffect=\"1\"/>";
        let hides = |time: &str| {
            format!(
                "<p:set><p:cBhvr override=\"childStyle\">{time}<p:tgtEl>{target}</p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val=\"hidden\"/></p:to></p:set>"
            )
        };
        let mut out = match (animation.after, animation.dimmed) {
            (1, Some(color)) => format!(
                "<p:animClr clrSpc=\"rgb\" dir=\"cw\"><p:cBhvr override=\"childStyle\">{NEXT}<p:tgtEl>{target}</p:tgtEl><p:attrNameLst><p:attrName>ppt_c</p:attrName></p:attrNameLst></p:cBhvr><p:to>{}</p:to></p:animClr>",
                self.cx.colors.text_color(color)
            ),
            (2, _) => hides(NEXT),
            (3, _) => hides(&format!(
                "<p:cTn dur=\"1\" fill=\"hold\" display=\"0\" masterRel=\"sameClick\" afterEffect=\"1\"><p:stCondLst><p:cond evt=\"end\" delay=\"0\"><p:tn val=\"{id}\"/></p:cond></p:stCondLst></p:cTn>"
            )),
            _ => String::new(),
        };
        let begins = format!(
            "<p:cTn display=\"0\" masterRel=\"sameClick\"><p:stCondLst><p:cond evt=\"begin\" delay=\"0\"><p:tn val=\"{id}\"/></p:cond></p:stCondLst>"
        );
        if animation.states(Animation::SILENCES) {
            let _ = write!(
                out,
                "<p:cmd type=\"evt\" cmd=\"onstopaudio\"><p:cBhvr>{begins}</p:cTn><p:tgtEl><p:sldTgt/></p:tgtEl></p:cBhvr></p:cmd>"
            );
        } else if animation.states(Animation::SOUND) {
            match self.cx.sounds.attributes(animation.sound, self.rels) {
                Some(named) => {
                    let _ = write!(
                        out,
                        "<p:audio><p:cMediaNode>{begins}<p:endCondLst><p:cond evt=\"onStopAudio\" delay=\"0\"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:sndTgt {named}/></p:tgtEl></p:cMediaNode></p:audio>"
                    );
                }
                None => self.cx.leave(Left::Sound),
            }
        }
        out
    }

    /// The whole timing; empty when nothing on the page is animated.
    fn xml(mut self) -> String {
        if !self.open {
            return String::new();
        }
        self.nodes
            .push_str("</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>");
        let builds = match self.builds.as_str() {
            "" => String::new(),
            builds => format!("<p:bldLst>{builds}</p:bldLst>"),
        };
        format!(
            "<p:timing><p:tnLst><p:par><p:cTn id=\"1\" dur=\"indefinite\" restart=\"never\" nodeType=\"tmRoot\"><p:childTnLst><p:seq concurrent=\"1\" nextAc=\"seek\"><p:cTn id=\"2\" dur=\"indefinite\" nodeType=\"mainSeq\"><p:childTnLst>{}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt=\"onPrev\" delay=\"0\"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt=\"onNext\" delay=\"0\"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst>{builds}</p:timing>",
            self.nodes
        )
    }
}

/// The values an attribute has at the start and at the end of an effect.
fn values(from: &Value, to: &Value) -> String {
    let at = |time: u32, value: &Value| match value {
        Value::Text(value) => {
            format!("<p:tav tm=\"{time}\"><p:val><p:strVal val=\"{value}\"/></p:val></p:tav>")
        }
        Value::Number(value) => {
            format!("<p:tav tm=\"{time}\"><p:val><p:fltVal val=\"{value}\"/></p:val></p:tav>")
        }
        Value::Formula(formula) => format!(
            "<p:tav tm=\"{time}\" fmla=\"{formula}\"><p:val><p:fltVal val=\"0\"/></p:val></p:tav>"
        ),
    };
    // A formula runs from 0 to 1 and says the attribute's value at every moment.
    let end = match from {
        Value::Formula(_) => at(100_000, &Value::Number("1")),
        _ => at(100_000, to),
    };
    format!("{}{end}", at(0, from))
}

#[cfg(test)]
mod tests;
