//! `typeslides render`: every slide of a deck drawn into a file of its own, as PNG,
//! SVG or PDF; or every slide's notes, as the notes page PowerPoint prints or
//! as pages of the notes' text alone.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use typecore_doc::DocumentFaces;
use typecore_doc::{Files, LinkedReader};
use typecore_draw::DisplayList;
use typecore_font::{
    AppFonts, CjkPlatform, FontFace, FontMapping, FontReport, FontResolver, InstalledRecord,
    default_font_mapping,
};
use typecore_model::linked::LinkedSource;
use typecore_pdf::{PdfOptions, PdfPage};
use typecore_render::UiLanguage;
use typeslides_doc::{
    DeckModel, ENTRY, InstalledUses, build_with_faces, read_folder, text_resolver_reporting,
    text_resolver_with,
};
use typeslides_model::deck::Deck;
use typeslides_playback::{
    At, Frame, PlaybackError, Played, SlidePicture, SlideRedraw, SlideTimeline, TriggerAt,
    play_redrawn, transition_into_redrawn,
};
use typeslides_render::{
    ColourMode, NotesTextOptions, RenderOptions, Rendered, TextFonts, render_notes_page,
    render_notes_text, render_slide, slide_fragment,
};

use crate::args::write_output;
use crate::fonts::{app_fonts, installed_warnings};
use crate::strings::Language;

/// What a slide is written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Png,
    Svg,
    Pdf,
}

impl Format {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "png" => Some(Self::Png),
            "svg" => Some(Self::Svg),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Pdf => "pdf",
        }
    }
}

/// What of a slide is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    Slide,
    /// The notes page as PowerPoint prints it.
    NotesPage,
    /// The notes as pages of text alone.
    NotesText,
}

/// The command's arguments.
struct Args {
    deck: PathBuf,
    out: PathBuf,
    format: Format,
    scale: f64,
    drawn: Drawn,
    ui_language: UiLanguage,
    /// The keys of the slides to draw; every slide where none is given.
    slides: Vec<String>,
    /// The positions of the show to draw instead of the slides at rest.
    positions: Vec<Wanted>,
    /// The language this tool's own messages are written in.
    language: Language,
    /// Whether the files the deck's pictures link are read (`--linked-files`); off, every
    /// link draws as one reaching no file.
    linked_files: bool,
    /// Colour, grayscale (`--grayscale`) or black and white (`--black-and-white`), each element
    /// by its `bwMode`.
    colour: ColourMode,
}

/// A picture of the slide show.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Wanted {
    /// A slide at a step, `t` ms into the step, with the trigger sequences `triggers` played, in
    /// the order they were started.
    At {
        slide: String,
        step: usize,
        t: u32,
        triggers: Vec<TriggerAt>,
    },
    /// The change into a slide, `t` ms into the slide's transition.
    Transition { slide: String, t: u32 },
}

/// The `count` operands of `option`: the next `count` arguments, or the next one split at its
/// commas.
fn operands<'a>(
    rest: &mut impl Iterator<Item = &'a String>,
    count: usize,
    takes: impl Fn() -> String,
) -> Result<Vec<String>, String> {
    let first = rest.next().ok_or_else(&takes)?;
    if first.contains(',') {
        let parts: Vec<String> = first.split(',').map(str::to_owned).collect();
        return if parts.len() == count {
            Ok(parts)
        } else {
            Err(takes())
        };
    }
    let mut out = vec![first.clone()];
    for _ in 1..count {
        out.push(rest.next().ok_or_else(&takes)?.clone());
    }
    Ok(out)
}

/// `value` as a whole number, or the message naming `option` and what `value` was to be.
fn whole(value: &str, option: &str, language: Language) -> Result<u32, String> {
    value.parse::<u32>().map_err(|_| {
        language.say(
            "render-whole-number",
            &[("option", option), ("value", value)],
        )
    })
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut deck = None;
    let mut out = None;
    let mut format = None;
    let mut scale = 1.0;
    let mut drawn = Drawn::Slide;
    let mut ui_language = UiLanguage::default();
    let mut slides = Vec::new();
    let mut positions = Vec::new();
    let mut linked_files = false;
    let mut colour = ColourMode::Colour;
    let language = Language::of_args(args).unwrap_or_default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--out" => out = Some(PathBuf::from(rest.next().ok_or("--out takes a folder")?)),
            "--format" => {
                let name = rest.next().ok_or("--format takes png, svg or pdf")?;
                format =
                    Some(Format::parse(name).ok_or_else(|| format!("unknown format `{name}`"))?);
            }
            "--scale" => {
                let value = rest.next().ok_or("--scale takes a number")?;
                scale = value
                    .parse::<f64>()
                    .ok()
                    .filter(|s| s.is_finite() && *s > 0.0)
                    .ok_or_else(|| format!("--scale takes a number above zero, not `{value}`"))?;
            }
            "--ui-language" => {
                let tag = rest.next().ok_or("--ui-language takes a language tag")?;
                ui_language = UiLanguage::from_tag(tag)
                    .ok_or_else(|| format!("--ui-language takes en or ko, not `{tag}`"))?;
            }
            "--slide" => slides.push(rest.next().ok_or("--slide takes a slide's key")?.clone()),
            "--linked-files" => linked_files = true,
            "--grayscale" => colour = ColourMode::Grayscale,
            "--black-and-white" => colour = ColourMode::BlackAndWhite,
            "--at" => {
                let takes = || language.say("render-at-takes", &[]);
                let [slide, step, t] = operands(&mut rest, 3, takes)?
                    .try_into()
                    .map_err(|_| language.say("render-at-takes", &[]))?;
                positions.push(Wanted::At {
                    slide,
                    step: usize::try_from(whole(&step, "--at", language)?)
                        .map_err(|e| e.to_string())?,
                    t: whole(&t, "--at", language)?,
                    triggers: Vec::new(),
                });
            }
            "--trigger" => {
                let takes = || language.say("render-trigger-takes", &[]);
                let [sequence, click, t] = operands(&mut rest, 3, takes)?
                    .try_into()
                    .map_err(|_| language.say("render-trigger-takes", &[]))?;
                let Some(Wanted::At { triggers, .. }) = positions.last_mut() else {
                    return Err(language.say("render-trigger-after-at", &[]));
                };
                let index = |value: &str| {
                    usize::try_from(whole(value, "--trigger", language)?).map_err(|e| e.to_string())
                };
                triggers.push(TriggerAt {
                    sequence: index(&sequence)?,
                    click: index(&click)?,
                    t: whole(&t, "--trigger", language)?,
                });
            }
            "--transition" => {
                let takes = || language.say("render-transition-takes", &[]);
                let [slide, t] = operands(&mut rest, 2, takes)?
                    .try_into()
                    .map_err(|_| language.say("render-transition-takes", &[]))?;
                positions.push(Wanted::Transition {
                    slide,
                    t: whole(&t, "--transition", language)?,
                });
            }
            "--notes" => {
                drawn = match rest.next().map(String::as_str) {
                    Some("page") => Drawn::NotesPage,
                    Some("text") => Drawn::NotesText,
                    Some(other) => {
                        return Err(format!("--notes takes page or text, not `{other}`"));
                    }
                    None => return Err("--notes takes page or text".into()),
                };
            }
            other if deck.is_none() && !other.starts_with("--") => {
                deck = Some(PathBuf::from(other));
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    if !positions.is_empty() && (drawn != Drawn::Slide || !slides.is_empty()) {
        return Err(language.say("render-position-alone", &[]));
    }
    Ok(Args {
        deck: deck.ok_or("needs a <deck-folder> or an <in.pptx>")?,
        out: out.ok_or("needs --out <folder>")?,
        format: format.ok_or("needs --format png|svg|pdf")?,
        scale,
        drawn,
        ui_language,
        slides,
        positions,
        language,
        linked_files,
        colour,
    })
}

/// The deck at `path`: a PPTX file read as it is, or a deck folder built
/// from its `deck.tsx` and laid out in `fonts`; with the folder's files and the faces of its
/// fonts the build parsed.
fn load(
    path: &Path,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<(Deck, Files, DocumentFaces), String> {
    if path.is_file() {
        let bytes =
            std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let package = typeslides_pptx::read(&bytes).map_err(|e| format!("{e}"))?;
        let deck = typeslides_pptx::disassemble(&package)
            .map_err(|e| format!("{e}"))?
            .deck;
        return Ok((deck, Files::new(), DocumentFaces::default()));
    }
    let files = read_folder(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut faces = DocumentFaces::default();
    let built = build_with_faces(&files, ENTRY, fonts, &mut faces).map_err(|e| format!("{e}"))?;
    let deck = Arc::clone(&DeckModel::of(&built).deck);
    // The build is the deck's only other holder: once it is let go the deck is taken, not
    // copied.
    drop(built);
    Ok((Arc::unwrap_or_clone(deck), files, faces))
}

/// The reader of a deck's linked files: from the folder of a PPTX file, or from a deck folder
/// itself; `None` for a file with no folder.
fn linked_reader(deck: &Path) -> Option<LinkedReader> {
    if deck.is_file() {
        LinkedReader::beside(deck)
    } else {
        Some(LinkedReader::new(deck))
    }
}

/// `rendered` as the bytes of a file in `format`.
pub(crate) fn encode(rendered: &Rendered, format: Format, scale: f64) -> Result<Vec<u8>, String> {
    encode_list(&rendered.list, rendered.faces.as_slice(), format, scale)
}

/// The display list `list`, its glyphs drawn in `faces`, as the bytes of a file in `format`.
fn encode_list(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    format: Format,
    scale: f64,
) -> Result<Vec<u8>, String> {
    match format {
        Format::Png => typecore_raster::render(list, faces, scale)
            .and_then(|raster| raster.to_png())
            .map_err(|e| e.to_string()),
        Format::Svg => typecore_svg::write_svg(list, faces, &slide_fragment)
            .map(String::into_bytes)
            .map_err(|e| e.to_string()),
        Format::Pdf => typecore_pdf::export(&[PdfPage::new(list, faces)], &PdfOptions::default())
            .map(|out| out.pdf)
            .map_err(|e| e.to_string()),
    }
}

/// `typeslides render <deck> --out <dir> --format png|svg|pdf [--scale <n>] [--notes page|text]
/// [--linked-files] [--grayscale | --black-and-white]
/// [--ui-language en|ko] [--slide <key>]...`.
pub fn render(args: &[String]) -> ExitCode {
    let args = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("typeslides render: {e}");
            return ExitCode::from(2);
        }
    };
    let fonts = match app_fonts("render") {
        Ok(Some(f)) => Some(f),
        Ok(None) => {
            eprintln!("typeslides render: $TYPECORE_FONTS is not set; no text is drawn");
            None
        }
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    draw(&args, fonts)
}

/// The slides `args` name drawn in `fonts`: the deck is built once, and the resolver the text
/// is drawn through takes the faces that build parsed.
fn draw(args: &Args, fonts: Option<Arc<AppFonts>>) -> ExitCode {
    let (deck, files, mut faces) = match load(&args.deck, fonts.as_ref()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("typeslides render: {}: {e}", args.deck.display());
            return ExitCode::FAILURE;
        }
    };
    // What each slide's text asks of the installed faces, taken after the slide is drawn.
    let report = Arc::new(FontReport::new());
    let resolver = match fonts
        .as_ref()
        .map(|app| text_resolver_reporting(&deck, &files, app, &mut faces, &report))
    {
        Some(Ok(r)) => Some(r),
        Some(Err(e)) => {
            eprintln!("typeslides render: {e}");
            return ExitCode::FAILURE;
        }
        None => None,
    };
    let mapping = default_font_mapping();
    // A deck from anywhere could name any file on the machine: links are read only when asked.
    let reader = args
        .linked_files
        .then(|| linked_reader(&args.deck))
        .flatten();
    let linked = reader.as_ref().map(|r| r as &dyn LinkedSource);
    let options = RenderOptions {
        text: resolver.as_deref().map(|resolver| TextFonts {
            resolver,
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ui_language: args.ui_language,
        linked,
        colour: args.colour,
        ..RenderOptions::default()
    };
    if !args.positions.is_empty() {
        // What building the chain asked belongs to no slide.
        report.take_installed();
        return draw_positions(args, &deck, &options, &report);
    }
    let unknown: Vec<&str> = args
        .slides
        .iter()
        .filter(|key| !deck.slides.iter().any(|s| &s.key == *key))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        let keys: Vec<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
        eprintln!(
            "typeslides render: the deck has no slide {}; its slides are {}",
            unknown.join(", "),
            keys.join(", ")
        );
        return ExitCode::FAILURE;
    }
    let wanted: Vec<usize> = deck
        .slides
        .iter()
        .enumerate()
        .filter(|(_, slide)| args.slides.is_empty() || args.slides.contains(&slide.key))
        .map(|(index, _)| index)
        .collect();
    // One chain and report per worker, so each slide's answers are its own; the first is the
    // chain made above.
    let count = workers_for(wanted.len());
    let mut chains = vec![(resolver, report)];
    while chains.len() < count {
        let report = Arc::new(FontReport::new());
        let resolver = match fonts
            .as_ref()
            .map(|app| text_resolver_reporting(&deck, &files, app, &mut faces, &report))
        {
            Some(Ok(r)) => Some(r),
            Some(Err(e)) => {
                eprintln!("typeslides render: {e}");
                return ExitCode::FAILURE;
            }
            None => None,
        };
        chains.push((resolver, report));
    }
    let drawn = draw_slides(args, &deck, (&mapping, linked), &chains, &wanted);
    let mut installed = InstalledUses::default();
    for (index, (asked, drawn)) in wanted.iter().zip(drawn) {
        // A file is numbered by the slide's place in the deck, whichever slides are drawn.
        let number = index + 1;
        installed.add(*index, &asked);
        let pages = match drawn {
            Ok(p) => p,
            Err(e) => {
                eprintln!("typeslides render: slide {number}: {e}");
                return ExitCode::FAILURE;
            }
        };
        for (page, (not_drawn, undrawn, encoded)) in pages.into_iter().enumerate() {
            for what in not_drawn {
                eprintln!("typeslides render: slide {number}: not drawn: {what}");
            }
            for what in undrawn {
                eprintln!(
                    "typeslides render: {}",
                    args.language.say(
                        "render-undrawn",
                        &[("slide", &number.to_string()), ("what", &what)],
                    )
                );
            }
            let bytes = match encoded {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("typeslides render: slide {number}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let name = match args.drawn {
                Drawn::Slide => format!("slide-{number}"),
                Drawn::NotesPage | Drawn::NotesText => format!("notes-{number}-{}", page + 1),
            };
            let path = args.out.join(format!("{name}.{}", args.format.extension()));
            if let Err(e) = write_output(&args.deck, &path, &bytes) {
                eprintln!("typeslides render: cannot write {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
    }
    for line in installed_warnings(&installed.into_list(), "drawn") {
        eprintln!("typeslides render: warning: {line}");
    }
    ExitCode::SUCCESS
}

/// The most slides drawn side by side: each worker holds its own font chain and caches, so
/// the count is bounded for memory as well as for the cores.
const MAX_WORKERS: usize = 8;

/// How many workers draw `slides` slides.
fn workers_for(slides: usize) -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    cores.min(MAX_WORKERS).min(slides).max(1)
}

/// One drawn page: what it left out, what PowerPoint draws as nothing and it did too, and its
/// encoded bytes or why they did not encode.
type Page = (Vec<String>, Vec<String>, Result<Vec<u8>, String>);

/// A font chain and the report it records into.
type Chain = (Option<Box<dyn FontResolver + Send + Sync>>, Arc<FontReport>);

/// One slide drawn: what its text asked of the installed faces, and its pages or why it did
/// not draw.
type DrawnSlide = (InstalledRecord, Result<Vec<Page>, String>);

/// Draws and encodes the slides at `wanted` side by side, a worker per chain of `chains`,
/// and answers for each, in the order of `wanted`, what its text asked of the installed
/// faces and its pages or why it did not draw. The order the workers finish in changes
/// nothing: a slide's drawing and answers depend on the slide alone.
fn draw_slides(
    args: &Args,
    deck: &Deck,
    (mapping, linked): (&FontMapping, Option<&dyn LinkedSource>),
    chains: &[Chain],
    wanted: &[usize],
) -> Vec<DrawnSlide> {
    let next = AtomicUsize::new(0);
    let done: Vec<Vec<(usize, DrawnSlide)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = chains
            .iter()
            .map(|(resolver, report)| {
                let next = &next;
                scope.spawn(move || {
                    let options = RenderOptions {
                        text: resolver.as_deref().map(|resolver| TextFonts {
                            resolver,
                            mapping,
                            platform: CjkPlatform::MacOs,
                        }),
                        ui_language: args.ui_language,
                        linked,
                        colour: args.colour,
                        ..RenderOptions::default()
                    };
                    // What building the chain asked belongs to no slide.
                    report.take_installed();
                    let mut out = Vec::new();
                    loop {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&index) = wanted.get(at) else {
                            break;
                        };
                        let drawn = match args.drawn {
                            Drawn::Slide => render_slide(deck, index, &options).map(|r| vec![r]),
                            Drawn::NotesPage => render_notes_page(deck, index, &options),
                            Drawn::NotesText => render_notes_text(
                                deck,
                                index,
                                &NotesTextOptions::default(),
                                &options,
                            ),
                        };
                        let asked = report.take_installed();
                        let pages = drawn.map_err(|e| e.to_string()).map(|pages| {
                            pages
                                .iter()
                                .map(|rendered| {
                                    (
                                        rendered
                                            .not_drawn
                                            .iter()
                                            .map(|n| n.what.to_string())
                                            .collect(),
                                        rendered
                                            .undrawn
                                            .iter()
                                            .map(|n| n.what.to_string())
                                            .collect(),
                                        encode(rendered, args.format, args.scale),
                                    )
                                })
                                .collect()
                        });
                        out.push((at, (asked, pages)));
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    let mut done: Vec<_> = done.into_iter().flatten().collect();
    done.sort_unstable_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, slide)| slide).collect()
}

/// The slides of a deck as the playback holds them, each read when first asked for.
struct Shown<'d, 'o> {
    deck: &'d Deck,
    options: &'o RenderOptions<'o>,
    /// What each slide's text asked of the installed faces.
    report: &'o FontReport,
    installed: InstalledUses,
    rests: BTreeMap<usize, Frame>,
    timelines: BTreeMap<usize, SlideTimeline>,
}

impl Shown<'_, '_> {
    /// Draws the slide at `index` at rest and reads its timeline, unless already done.
    fn load(&mut self, index: usize) -> Result<(), String> {
        if self.rests.contains_key(&index) {
            return Ok(());
        }
        let timeline = SlideTimeline::read(self.deck, index).map_err(|e| e.to_string())?;
        // Drawn as the outgoing side of the change into the next slide too, whose morph by word
        // or letter needs this slide's words apart; grouping draws the same pixels.
        let drawing = match SlideTimeline::read(self.deck, index + 1) {
            Ok(next) => timeline.drawing_into(self.options, &next),
            Err(_) => timeline.drawing(self.options),
        };
        let rendered = render_slide(self.deck, index, &drawing);
        self.installed.add(index, &self.report.take_installed());
        let rendered = rendered.map_err(|e| format!("slide {}: {e}", index + 1))?;
        self.rests.insert(index, Frame::at_rest(rendered));
        self.timelines.insert(index, timeline);
        Ok(())
    }

    /// What draws an element of the slide at `index` again, with the options its slide at rest
    /// was drawn with; `load` has read it.
    fn redraw(&self, index: usize) -> Result<SlideRedraw<'_>, String> {
        let timeline = self
            .timelines
            .get(&index)
            .ok_or_else(|| PlaybackError::NoSlide(index).to_string())?;
        Ok(SlideRedraw {
            deck: self.deck,
            index,
            options: timeline.drawing(self.options),
        })
    }

    /// The slide at `index` as the playback draws it; `load` has read it.
    fn picture(&self, index: usize) -> Result<SlidePicture<'_>, String> {
        let missing = || PlaybackError::NoSlide(index).to_string();
        Ok(SlidePicture {
            rest: self.rests.get(&index).ok_or_else(missing)?,
            timeline: self.timelines.get(&index).ok_or_else(missing)?,
        })
    }
}

/// The index of the slide `slide` names: its key, else its place in the deck from 1.
fn slide_index(deck: &Deck, slide: &str) -> Option<usize> {
    deck.slides
        .iter()
        .position(|s| s.key == slide)
        .or_else(|| slide.parse::<usize>().ok()?.checked_sub(1))
        .filter(|index| *index < deck.slides.len())
}

/// The position `wanted` names, drawn, with the number of its slide and the file name it is
/// written under (without the extension).
fn show(
    deck: &Deck,
    shown: &mut Shown<'_, '_>,
    wanted: &Wanted,
    language: Language,
) -> Result<(usize, String, Played), String> {
    let (Wanted::At { slide, .. } | Wanted::Transition { slide, .. }) = wanted;
    let index = slide_index(deck, slide).ok_or_else(|| {
        let keys: Vec<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
        language.say(
            "render-no-such-slide",
            &[("slide", slide), ("slides", &keys.join(", "))],
        )
    })?;
    let number = index + 1;
    let number_text = number.to_string();
    shown.load(index)?;
    match wanted {
        Wanted::At {
            step, t, triggers, ..
        } => {
            let SlidePicture { rest, timeline } = shown.picture(index)?;
            if *step >= timeline.steps() {
                return Err(language.say(
                    "render-no-such-step",
                    &[
                        ("slide", &number_text),
                        ("step", &step.to_string()),
                        ("steps", &timeline.steps().to_string()),
                    ],
                ));
            }
            for trigger in triggers {
                let clicks = timeline.trigger_clicks(trigger.sequence);
                if clicks.is_none_or(|clicks| trigger.click >= clicks) {
                    return Err(language.say(
                        "render-no-such-trigger",
                        &[
                            ("slide", &number_text),
                            ("sequence", &trigger.sequence.to_string()),
                            ("click", &trigger.click.to_string()),
                            ("sequences", &timeline.trigger_shapes().len().to_string()),
                        ],
                    ));
                }
            }
            let at = At {
                triggers: triggers.clone(),
                ..At::step(*step, *t)
            };
            let redraw = shown.redraw(index)?;
            let played = play_redrawn(rest, timeline, &at, &redraw).map_err(|e| e.to_string())?;
            let fired: String = triggers
                .iter()
                .map(|tr| format!("-trigger-{}-{}-{}ms", tr.sequence, tr.click, tr.t))
                .collect();
            Ok((
                number,
                format!("slide-{number}-step-{step}-{t}ms{fired}"),
                played,
            ))
        }
        Wanted::Transition { t, .. } => {
            let previous = index
                .checked_sub(1)
                .ok_or_else(|| language.say("render-first-slide", &[]))?;
            shown.load(previous)?;
            let (from, into) = (shown.redraw(previous)?, shown.redraw(index)?);
            let played = transition_into_redrawn(
                deck,
                index,
                shown.picture(previous)?,
                shown.picture(index)?,
                *t,
                (&from, &into),
            )
            .map_err(|e| match e {
                PlaybackError::NoTransition(_) => {
                    language.say("render-no-transition", &[("slide", &number_text)])
                }
                other => other.to_string(),
            })?;
            Ok((number, format!("transition-{number}-{t}ms"), played))
        }
    }
}

/// The positions of the show `args` name written into the output folder, one file each.
fn draw_positions(
    args: &Args,
    deck: &Deck,
    options: &RenderOptions<'_>,
    report: &FontReport,
) -> ExitCode {
    // Paragraph and chart builds play on the groups the render draws each paragraph and each
    // chart part in.
    let options = &RenderOptions {
        text_ranges: true,
        graphic_parts: true,
        ..*options
    };
    // Word and letter effects turn on the groups of their units per slide
    // (`SlideTimeline::drawing`).
    let mut shown = Shown {
        deck,
        options,
        report,
        installed: InstalledUses::default(),
        rests: BTreeMap::new(),
        timelines: BTreeMap::new(),
    };
    for wanted in &args.positions {
        let (number, name, played) = match show(deck, &mut shown, wanted, args.language) {
            Ok(drawn) => drawn,
            Err(e) => {
                eprintln!("typeslides render: {e}");
                return ExitCode::FAILURE;
            }
        };
        for approximated in &played.approximated {
            eprintln!(
                "typeslides render: {}",
                args.language.say(
                    "render-approximated",
                    &[("slide", &number.to_string()), ("what", approximated.what),],
                )
            );
        }
        let bytes = match encode_list(
            &played.frame.list,
            &played.frame.faces,
            args.format,
            args.scale,
        ) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("typeslides render: slide {number}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let path = args.out.join(format!("{name}.{}", args.format.extension()));
        if let Err(e) = write_output(&args.deck, &path, &bytes) {
            eprintln!("typeslides render: cannot write {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    }
    for line in installed_warnings(&shown.installed.into_list(), "drawn") {
        eprintln!("typeslides render: warning: {line}");
    }
    ExitCode::SUCCESS
}

/// The deck `deck` (built from `files`) drawn as one PDF of all its slides.
pub(crate) fn deck_pdf(
    deck: &Deck,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    faces: &mut DocumentFaces,
) -> Result<Vec<u8>, String> {
    let resolver = match fonts.map(|app| text_resolver_with(deck, files, app, faces)) {
        Some(Ok(r)) => Some(r),
        Some(Err(e)) => return Err(e.to_string()),
        None => None,
    };
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: resolver.as_deref().map(|resolver| TextFonts {
            resolver,
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    let drawn = (0..deck.slides.len())
        .map(|index| {
            render_slide(deck, index, &options).map_err(|e| format!("slide {}: {e}", index + 1))
        })
        .collect::<Result<Vec<Rendered>, String>>()?;
    let pages: Vec<PdfPage<'_>> = drawn
        .iter()
        .map(|rendered| PdfPage::new(&rendered.list, rendered.faces.as_slice()))
        .collect();
    typecore_pdf::export(&pages, &PdfOptions::default())
        .map(|out| out.pdf)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;

    use typecore_doc::face_parses;

    use super::*;
    use crate::fonts::app_fonts_detail;

    /// The quarterly deck with a face in its `fonts/`, written to a folder of its own.
    fn deck_with_a_face(folder: &Path) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files =
            read_folder(&root.join("testing/decks/quarterly")).expect("the quarterly deck reads");
        let fixture = crate::typecore_dir::fixture_face;
        files.insert(
            "fonts/TypecoreTest-Regular.ttf".into(),
            fixture("TypecoreTest-Regular.ttf"),
        );
        for (path, bytes) in files.iter() {
            let target = folder.join(path);
            std::fs::create_dir_all(target.parent().expect("a parent")).expect("creates");
            std::fs::write(&target, bytes).expect("writes");
        }
    }

    #[test]
    fn a_render_parses_each_face_of_the_deck_once() {
        let fonts = app_fonts_detail()
            .expect("the app font set reads")
            .expect("$TYPECORE_FONTS is set");
        let temp =
            std::env::temp_dir().join(format!("typeslides-render-faces-{}", std::process::id()));
        let deck = temp.join("deck");
        deck_with_a_face(&deck);
        let arguments: Vec<String> = [
            deck.to_str().expect("a path"),
            "--out",
            temp.join("out").to_str().expect("a path"),
            "--format",
            "svg",
            "--slide",
            "plan",
        ]
        .map(String::from)
        .to_vec();
        let args = parse(&arguments).expect("the arguments parse");
        let before = face_parses();
        let code = draw(&args, Some(fonts));
        let parsed = face_parses() - before;
        std::fs::remove_dir_all(&temp).expect("removes");
        assert!(code == ExitCode::SUCCESS, "the slide is drawn");
        assert_eq!(
            parsed, 1,
            "the build parses the face and the drawing does not"
        );
    }
}
