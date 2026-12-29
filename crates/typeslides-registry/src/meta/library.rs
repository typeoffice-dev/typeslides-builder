//! The records of the library components: what each one takes, what it expands to and
//! what it fixes there. Their expansions are in `crate::library`. A component whose
//! expansion's root is a schema component takes that root's schema props only through its
//! `shape` prop, as residue; one that expands to a run takes the run's own props
//! (`docs/design/agent-authoring.md`, authoring-tier props).

use super::effect_props::{
    ANIMATE_PROPS, DIRECTED_EFFECT_PROPS, GROW_PROPS, KEPT_PROPS, MOTION_PATH_PROPS,
    SHAPE_COLOR_PROPS, SPIN_PROPS, TEXT_COLOR_PROPS, TEXT_EFFECT_PROPS, TRANSPARENCY_PROPS,
};
use super::*;
use crate::library::generated as g;

pub(super) const fn optional(
    name: &'static str,
    ts: TsType,
    description: &'static str,
) -> PropMeta {
    PropMeta::new(name, ts, PropGroup::Common, description)
}

pub(super) const fn advanced(
    name: &'static str,
    ts: TsType,
    description: &'static str,
) -> PropMeta {
    PropMeta::new(name, ts, PropGroup::Advanced, description)
}

pub(super) const fn required(
    name: &'static str,
    ts: TsType,
    description: &'static str,
) -> PropMeta {
    PropMeta::new(name, ts, PropGroup::Required, description)
}

pub(super) const STRING: TsType = TsType::Name("string");
pub(super) const NUMBER: TsType = TsType::Name("number");

const FRAME: PropMeta = optional(
    "frame",
    TsType::Name("Frame"),
    "Where the shape stands and its size; a placeholder takes its layout's when absent.",
)
.unit(Unit::Length);
const GEOMETRY: PropMeta = optional(
    "geometry",
    TsType::Name("Geometry"),
    "The preset geometry, by name or with its adjust values.",
);
const FILL: PropMeta = optional("fill", TsType::Name("Fill"), "The shape's fill.");
const LINE: PropMeta = optional("line", TsType::Name("Line"), "The shape's outline.");
const NAME: PropMeta = optional("name", STRING, "The shape's name.");
const AUTOFIT: PropMeta = optional(
    "autofit",
    TsType::Literals(&["shrink", "shape"]),
    "The build fits the text: shrinks it, or sizes the shape.",
);
const TAGS: PropMeta = advanced("tags", TsType::Name("Tags"), "Tags written to a tags part.");
/// The `shape` prop of a component whose expansion's root is a component of `ct`: that
/// root's schema props, deep-merged over what the expansion writes, `null` deleting.
const fn residue(ct: &'static str) -> PropMeta {
    advanced(
        "shape",
        TsType::Residue(ct),
        "Schema props merged over what the expansion writes; null deletes.",
    )
}

const SHAPE: PropMeta = residue("p:CT_Shape");

const PLACEHOLDER_IDX: PropMeta = optional(
    "idx",
    NUMBER,
    "The placeholder index in its layout, when the type has several.",
)
.unit(Unit::Count)
.deck(DeckValues::PlaceholderIdx);

/// The text a text shape takes as children: text and runs become one paragraph.
const TEXT_CONTENT: &[Slot] = &[Slot {
    name: "content",
    accept: &[
        Accept::Text,
        Accept::Component("P"),
        Accept::Component("R"),
        Accept::Component("Br"),
        Accept::Component("Field"),
        Accept::Component("Footnote"),
        Accept::Component("SlideRef"),
    ],
    min: 0,
    max: None,
    description: "Paragraphs, or text and runs that become one paragraph.",
}];

/// What every structure component that writes text takes for its runs.
const RUN_TEXT_PROPS: [PropMeta; 2] = [
    optional(
        "size",
        TsType::Name("FontSize"),
        "The text size of every run.",
    )
    .unit(Unit::FontSize),
    optional(
        "color",
        TsType::Name("Color"),
        "The text color of every run.",
    ),
];

/// The props of a structure component that writes one run: `declared` beside the run's own,
/// which say how its text looks, without its text and its link, which the component writes.
const fn run_with(declared: &'static [PropMeta]) -> PropSource {
    PropSource::DeclaredOver {
        over: "a:CT_RegularTextRun",
        omit: &["t", "href"],
        declared,
    }
}

/// A structure component that writes a text box of what it reads of the deck structure.
const fn structure_list(
    name: &'static str,
    summary: &'static str,
    guidance: Guidance,
    props: &'static [PropMeta],
    related: &'static [&'static str],
) -> Record {
    Record {
        name,
        tier: Tier::Authoring,
        category: Category::Text,
        area: None,
        summary,
        guidance: Some(guidance),
        children: ChildRule::None,
        props: PropSource::Declared(props),
        layout: LayoutProps::Item,
        expands_to: Some("Shape"),
        fixes: &[("nvSpPr.cNvSpPr.txBox", "true")],
        related,
    }
}

const fn text_shape(
    name: &'static str,
    summary: &'static str,
    guidance: Guidance,
    props: &'static [PropMeta],
    fixes: &'static [(&'static str, &'static str)],
    related: &'static [&'static str],
) -> Record {
    Record {
        name,
        tier: Tier::Authoring,
        category: Category::Text,
        area: None,
        summary,
        guidance: Some(guidance),
        children: ChildRule::Slots(TEXT_CONTENT),
        props: PropSource::Declared(props),
        layout: LayoutProps::Item,
        expands_to: Some("Shape"),
        fixes,
        related,
    }
}

/// What every text shape declares: where it stands, its look, its name and tags, and its
/// shape's schema props.
const SHAPE_PROPS: &[PropMeta] = &[FRAME, GEOMETRY, FILL, LINE, NAME, TAGS, SHAPE];

/// A time of a narration's record: seconds, or the file's own `ST_UniversalTimeOffset`
/// notation (`"500"`, `"0.4s"`), which is written as read.
const TIME: TsType = TsType::Union(&[NUMBER, STRING]);

pub(super) const fn field(name: &'static str, optional: bool, ty: TsType) -> ObjectField {
    ObjectField { name, optional, ty }
}

/// What a show recorded (a click, a media playing, a seek): its kind, when, the shape it
/// happened on (by key, or the id a file states), a trigger's event as the file names it
/// (`onNext`, `onClick`, …) and a seek's place.
const NARRATION_EVENT: TsType = TsType::Object(&[
    field(
        "kind",
        false,
        TsType::Literals(&["trigger", "play", "stop", "pause", "resume", "seek", "null"]),
    ),
    field("at", false, TIME),
    field("target", false, TsType::Union(&[STRING, NUMBER])),
    field("event", true, STRING),
    field("to", true, TIME),
]);

/// One point of a laser trace: when, and where on the slide.
const LASER_POINT: TsType = TsType::Object(&[
    field("at", false, TIME),
    field("x", false, TsType::Name("Length")),
    field("y", false, TsType::Name("Length")),
]);

/// A narration's props (`docs/design/playback.md` 「내레이션」): the recording, what was recorded
/// with it, and the picture that carries it.
const NARRATION_PROPS: &[PropMeta] = &[
    required(
        "src",
        STRING,
        "The recording (.m4a with AAC or .wav with PCM) in the deck's files.",
    ),
    optional(
        "recorded",
        NUMBER,
        "How long the slide was shown while recording; without it the slide waits for a click.",
    )
    .unit(Unit::Seconds)
    .range(Some(0.0), None),
    optional(
        "clicks",
        TsType::Array(&NUMBER),
        "When each click of the main sequence was made, from the slide's start, in order.",
    )
    .unit(Unit::Seconds),
    advanced("length", TIME, "The recording's length.").unit(Unit::Seconds),
    optional(
        "trim",
        TsType::Object(&[field("start", true, TIME), field("end", true, TIME)]),
        "Time left unplayed at the start and end.",
    )
    .unit(Unit::Seconds),
    advanced(
        "events",
        TsType::Array(&NARRATION_EVENT),
        "Recorded show events: kind, at, target (key or id), event, to.",
    ),
    advanced(
        "laser",
        TsType::Array(&TsType::Array(&LASER_POINT)),
        "Recorded laser traces, lists of points.",
    ),
    advanced(
        "ink",
        TsType::Object(&[
            field("src", false, STRING),
            field("frame", false, TsType::Name("Frame")),
        ]),
        "Strokes drawn while recording: their file and box.",
    ),
    optional("volume", NUMBER, "The recording's volume, from 0 to 1.")
        .range(Some(0.0), Some(1.0))
        .default("0.8"),
    optional(
        "muted",
        TsType::Name("boolean"),
        "Whether the recording plays muted.",
    )
    .default("false"),
    advanced(
        "icon",
        STRING,
        "The picture the editing view shows, in the deck's files.",
    )
    .default("\"media/narration/icon.png\""),
    advanced("name", STRING, "The name of the picture.").default("\"Audio\""),
    optional(
        "frame",
        TsType::Name("Frame"),
        "The box of the picture; without it a 64 pt square in the slide's lower right corner.",
    ),
    residue("p:CT_Picture"),
];

/// A sound's props (`docs/design/playback.md` 「소리」): its file, the part of it that plays and how.
const SOUND_PROPS: &[PropMeta] = &[
    required(
        "src",
        STRING,
        "The sound (.mp3, .m4a or .wav) in the deck's files.",
    ),
    optional(
        "start",
        TsType::Object(&[field("step", true, NUMBER), field("delay", true, NUMBER)]),
        "The click step it starts in, 0 with the slide, and its delay in seconds.",
    )
    .default("{\"step\":0,\"delay\":0}"),
    optional("length", TIME, "The file's length.").unit(Unit::Seconds),
    optional(
        "trim",
        TsType::Object(&[field("start", true, TIME), field("end", true, TIME)]),
        "Time left unplayed at the start and end.",
    )
    .unit(Unit::Seconds),
    optional(
        "fade",
        TsType::Object(&[field("in", true, TIME), field("out", true, TIME)]),
        "How long it fades in and out.",
    )
    .unit(Unit::Seconds),
    optional("volume", NUMBER, "Its volume, from 0 to 1.")
        .range(Some(0.0), Some(1.0))
        .default("0.8"),
    optional("muted", TsType::Name("boolean"), "Whether it plays muted.").default("false"),
    optional(
        "loop",
        TsType::Name("boolean"),
        "Whether it plays again at its end.",
    )
    .default("false"),
    optional(
        "slides",
        NUMBER,
        "How many slides it plays across, its own first.",
    )
    .range(Some(1.0), None)
    .default("1"),
    advanced(
        "hideInShow",
        TsType::Name("boolean"),
        "Whether the show leaves its icon out while it is stopped.",
    )
    .default("false"),
    advanced(
        "bookmarks",
        TsType::Array(&TsType::Object(&[
            field("name", false, STRING),
            field("at", false, TIME),
        ])),
        "Named times of the file.",
    ),
    optional(
        "frame",
        TsType::Name("Frame"),
        "Where its icon stands; the slide's centre when absent.",
    )
    .unit(Unit::Length),
    advanced(
        "placeholder",
        TsType::Name("PlaceholderSpec"),
        "The placeholder of the slide's layout its icon takes the place of; the icon keeps its own frame.",
    ),
    advanced(
        "icon",
        STRING,
        "The picture it is drawn as, in the deck's files.",
    )
    .default("\"media/sound/icon.png\""),
    advanced(
        "name",
        STRING,
        "The icon's name in the selection pane; its file's when absent.",
    ),
    advanced("descr", STRING, "The icon's alternative text."),
];

/// An effect that brings a shape in or takes it away.
const fn effect(name: &'static str, summary: &'static str, props: &'static [PropMeta]) -> Record {
    animated(
        name,
        summary,
        "One step of a slide's Animate: a shape comes in, or goes, on a click or after the step before.",
        props,
    )
}

/// An effect on a shape that stays on the slide.
const fn emphasis(name: &'static str, summary: &'static str, props: &'static [PropMeta]) -> Record {
    animated(
        name,
        summary,
        "One step of a slide's Animate: a shape already on the slide is pointed out, on a click or after the step before.",
        props,
    )
}

const fn animated(
    name: &'static str,
    summary: &'static str,
    use_when: &'static str,
    props: &'static [PropMeta],
) -> Record {
    Record {
        name,
        tier: Tier::Authoring,
        category: Category::Animation,
        area: None,
        summary,
        guidance: Some(Guidance {
            use_when,
            instead: &[("a change of slide", "SlideTransition")],
        }),
        children: ChildRule::None,
        props: PropSource::Declared(props),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related: &["Animate"],
    }
}

const PLACEHOLDER_TYPE: PropMeta = required(
    "type",
    TsType::Name("PlaceholderType"),
    "The placeholder type in its layout.",
)
.deck(DeckValues::PlaceholderType);

const LIST_ITEMS: TsType = TsType::Array(&TsType::Name("ListItem"));

/// The text a styled text shape takes: text and runs, which take its run props.
const TEXT_RUNS: &[Slot] = &[Slot {
    name: "content",
    accept: &[
        Accept::Text,
        Accept::Component("R"),
        Accept::Component("Br"),
        Accept::Component("Field"),
        Accept::Component("Footnote"),
        Accept::Component("SlideRef"),
    ],
    min: 1,
    max: None,
    description: "Text and runs, set in the component's run props.",
}];

/// A library contract's tag, its props and summary as `packages/library` declares them
/// (`docs/design/component-model.md`, the registry records).
#[allow(clippy::too_many_arguments)]
const fn contract_tag(
    name: &'static str,
    props: &'static [PropMeta],
    summary: &'static str,
    category: Category,
    guidance: Guidance,
    children: ChildRule,
    expands_to: &'static str,
    related: &'static [&'static str],
) -> Record {
    Record {
        name,
        tier: Tier::Authoring,
        category,
        area: None,
        summary,
        guidance: Some(guidance),
        children,
        props: PropSource::Declared(props),
        layout: LayoutProps::Item,
        expands_to: Some(expands_to),
        fixes: &[],
        related,
    }
}

/// A slide pattern's tag: called once in a `Slide`, its designs draw the slide's
/// placeholders and body (`docs/design/component-model.md`, 「슬라이드 패턴」). Its guidance is
/// its contract's summary; a pattern that takes a component as its children names them.
const fn pattern_tag(
    name: &'static str,
    props: &'static [PropMeta],
    summary: &'static str,
    children: ChildRule,
    related: &'static [&'static str],
) -> Record {
    Record {
        name,
        tier: Tier::Authoring,
        category: Category::Pattern,
        area: None,
        summary,
        guidance: Some(Guidance {
            use_when: summary,
            instead: &[],
        }),
        children,
        props: PropSource::Declared(props),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related,
    }
}

/// The charts a pattern takes as its evidence.
const CHART_TAGS: [Accept; 6] = [
    Accept::Component("BarChart"),
    Accept::Component("LineChart"),
    Accept::Component("AreaChart"),
    Accept::Component("PieChart"),
    Accept::Component("ScatterChart"),
    Accept::Component("RadarChart"),
];

/// An alias tag: one component and one design together, the props of that design; its
/// related component is the component it names.
#[allow(clippy::too_many_arguments)]
const fn alias_tag(
    name: &'static str,
    props: &'static [PropMeta],
    summary: &'static str,
    category: Category,
    guidance: Guidance,
    children: ChildRule,
    expands_to: &'static str,
    component: &'static [&'static str],
) -> Record {
    contract_tag(
        name, props, summary, category, guidance, children, expands_to, component,
    )
}

impl Record {
    /// This record with `fixes`.
    const fn fixing(mut self, fixes: &'static [(&'static str, &'static str)]) -> Record {
        self.fixes = fixes;
        self
    }
}

const fn chart(
    name: &'static str,
    props: &'static [PropMeta],
    summary: &'static str,
    guidance: Guidance,
) -> Record {
    contract_tag(
        name,
        props,
        summary,
        Category::Chart,
        guidance,
        ChildRule::None,
        "Chart",
        &[
            "BarChart",
            "LineChart",
            "PieChart",
            "AreaChart",
            "ScatterChart",
            "RadarChart",
            "Chart",
        ],
    )
}

/// A relationship diagram's record: a Box of preset shapes and keyed connectors.
const fn diagram(
    name: &'static str,
    props: &'static [PropMeta],
    summary: &'static str,
    guidance: Guidance,
) -> Record {
    contract_tag(
        name,
        props,
        summary,
        Category::Diagram,
        guidance,
        ChildRule::None,
        "Box",
        &[
            "ProcessSteps",
            "Cycle",
            "Hierarchy",
            "Lanes",
            "Venn",
            "Quadrant",
            "Pyramid",
            "HubSpoke",
        ],
    )
}

const KPI_TILE: Guidance = Guidance {
    use_when: "A headline figure among a row of figures: revenue, growth, count.",
    instead: &[
        ("a figure over time", "LineChart"),
        ("one claim that fills the slide", "KeyMessage"),
    ],
};
const KEY_MESSAGE: Guidance = Guidance {
    use_when: "The one sentence the slide leaves the audience with, under the evidence.",
    instead: &[("a quote with its source", "Quote")],
};
const QUOTE: Guidance = Guidance {
    use_when: "Words someone said or wrote, credited.",
    instead: &[("the slide's own claim", "KeyMessage")],
};
const NUMBER_BADGE: Guidance = Guidance {
    use_when: "Marking steps or items by number beside their text.",
    instead: &[("a list of points", "BulletList")],
};
const PROCESS_STEPS: Guidance = Guidance {
    use_when: "A process of a few steps read left to right.",
    instead: &[
        ("steps that loop back", "Cycle"),
        ("steps with dates", "Lanes"),
    ],
};
const PYRAMID: Guidance = Guidance {
    use_when: "Levels from few at the top to many at the base: a pyramid of needs, a funnel read upward.",
    instead: &[("levels of equal weight", "BulletList")],
};

/// The presentation's library components.
pub(crate) const RECORDS: &[Record] = &[
    text_shape(
        "Placeholder",
        "A shape that fills the placeholder `type` (and `idx`) of its slide's layout.",
        Guidance {
            use_when: "Content goes into a layout placeholder other than the title: a body, a picture or a chart placeholder.",
            instead: &[
                ("the title", "Title"),
                ("text at a frame of its own", "TextBox"),
            ],
        },
        &[
            PLACEHOLDER_TYPE,
            PLACEHOLDER_IDX,
            optional(
                "items",
                LIST_ITEMS,
                "Items as paragraphs stating only their level, bullets from the layout; in place of children.",
            ),
            FRAME,
            GEOMETRY,
            FILL,
            LINE,
            NAME,
            TAGS,
            SHAPE,
        ],
        &[("nvSpPr.cNvSpPr.spLocks.noGrp", "true")],
        &["Title", "Subtitle", "Layout"],
    ),
    text_shape(
        "Title",
        "The slide's title, in its layout's title placeholder.",
        Guidance {
            use_when: "Every slide whose layout has a title placeholder.",
            instead: &[
                ("the title of a title slide", "CenteredTitle"),
                ("a heading that is not the slide's title", "TextBox"),
            ],
        },
        SHAPE_PROPS,
        &[
            ("placeholder.type", "\"title\""),
            ("nvSpPr.cNvSpPr.spLocks.noGrp", "true"),
        ],
        &["CenteredTitle", "Subtitle", "Placeholder"],
    ),
    text_shape(
        "CenteredTitle",
        "The centred title of a title slide.",
        Guidance {
            use_when: "The title of a cover or section slide whose layout has a centred title placeholder.",
            instead: &[("the title of a content slide", "Title")],
        },
        SHAPE_PROPS,
        &[
            ("placeholder.type", "\"ctrTitle\""),
            ("nvSpPr.cNvSpPr.spLocks.noGrp", "true"),
        ],
        &["Title", "Subtitle"],
    ),
    text_shape(
        "Subtitle",
        "The subtitle of a title slide.",
        Guidance {
            use_when: "The line under the title of a cover slide whose layout has a subtitle placeholder.",
            instead: &[("body text of a content slide", "Placeholder")],
        },
        SHAPE_PROPS,
        &[
            ("placeholder.type", "\"subTitle\""),
            ("placeholder.idx", "1"),
            ("nvSpPr.cNvSpPr.spLocks.noGrp", "true"),
        ],
        &["CenteredTitle", "Title"],
    ),
    text_shape(
        "TextBox",
        "A text box: a rectangle that holds text, at a frame.",
        Guidance {
            use_when: "Text at a place no layout placeholder holds: a label, a note, a callout's text.",
            instead: &[
                ("the slide's title", "Title"),
                ("content of a body placeholder", "Placeholder"),
                ("a list of items", "BulletList"),
            ],
        },
        &[
            FRAME,
            GEOMETRY.default("\"rect\""),
            FILL,
            LINE,
            NAME,
            AUTOFIT,
            TAGS,
            SHAPE,
        ],
        &[("nvSpPr.cNvSpPr.txBox", "true")],
        &["Title", "BulletList", "Shape"],
    ),
    text_shape(
        "SlideNumber",
        "The slide number, in its placeholder: a slide number field, or the children given.",
        Guidance {
            use_when: "A slide shows its number where its layout's slide number placeholder stands.",
            instead: &[("a slide number inside other text", "Field")],
        },
        &[
            PLACEHOLDER_IDX.default("12"),
            FRAME,
            GEOMETRY,
            FILL,
            LINE,
            NAME,
            TAGS,
            SHAPE,
        ],
        &[
            ("placeholder.type", "\"sldNum\""),
            ("nvSpPr.cNvSpPr.spLocks.noGrp", "true"),
        ],
        &["DateTime", "Footer", "Field"],
    ),
    text_shape(
        "DateTime",
        "The date, in the date placeholder: a date field of `format`, or the children given.",
        Guidance {
            use_when: "A slide shows a date where its layout's date placeholder stands.",
            instead: &[("a date inside other text", "Field")],
        },
        &[
            PLACEHOLDER_IDX.default("10"),
            optional(
                "format",
                STRING,
                "The date field's format, when there are no children.",
            )
            .default("\"datetime1\""),
            FRAME,
            GEOMETRY,
            FILL,
            LINE,
            NAME,
            TAGS,
            SHAPE,
        ],
        &[
            ("placeholder.type", "\"dt\""),
            ("nvSpPr.cNvSpPr.spLocks.noGrp", "true"),
        ],
        &["SlideNumber", "Footer"],
    ),
    text_shape(
        "Footer",
        "The footer text, in the footer placeholder.",
        Guidance {
            use_when: "A slide shows footer text where its layout's footer placeholder stands.",
            instead: &[("a source line under a chart", "SourceNote")],
        },
        &[
            PLACEHOLDER_IDX.default("11"),
            FRAME,
            GEOMETRY,
            FILL,
            LINE,
            NAME,
            TAGS,
            SHAPE,
        ],
        &[
            ("placeholder.type", "\"ftr\""),
            ("nvSpPr.cNvSpPr.spLocks.noGrp", "true"),
        ],
        &["SlideNumber", "DateTime"],
    ),
    structure_list(
        "Agenda",
        "The deck's sections, the current one in bold.",
        Guidance {
            use_when: "An agenda or contents slide lists the deck's sections, or a section divider marks where the deck stands.",
            instead: &[("a list of points that are not the deck's sections", "BulletList")],
        },
        &[
            optional(
                "highlight",
                STRING,
                "The section set bold: \"current\" for the section of the agenda's slide, a section's name, or \"none\".",
            )
            .default("\"current\""),
            optional("numbered", TsType::Name("boolean"), "Whether the sections are numbered.")
                .default("false"),
            optional(
                "pageNumbers",
                TsType::Name("boolean"),
                "Whether each section's first slide number follows its name after a tab.",
            )
            .default("false"),
            RUN_TEXT_PROPS[0],
            RUN_TEXT_PROPS[1],
            FRAME,
            NAME,
            SHAPE,
        ],
        &["Footnotes", "SlideRef", "BulletList"],
    ),
    Record {
        name: "Footnote",
        tier: Tier::Authoring,
        category: Category::Text,
        area: None,
        summary: "A footnote's raised number; Footnotes and SourceList show its text.",
        guidance: Some(Guidance {
            use_when: "A sentence or figure cites a source or needs a note shown at the slide's foot.",
            instead: &[("a source line under one chart", "SourceNote")],
        }),
        children: ChildRule::Text,
        props: run_with(&[optional(
            "id",
            STRING,
            "The footnote's name; a footnote of the same id (or, with none, the same text) has the same number.",
        )]),
        layout: LayoutProps::None,
        expands_to: Some("R"),
        fixes: &[("rPr.baseline", "\"30%\"")],
        related: &["Footnotes", "SourceList"],
    },
    structure_list(
        "Footnotes",
        "The footnotes of its slide.",
        Guidance {
            use_when: "A slide with footnotes shows them at its foot.",
            instead: &[("every footnote of the deck on one slide", "SourceList")],
        },
        &[
            RUN_TEXT_PROPS[0],
            RUN_TEXT_PROPS[1],
            FRAME,
            NAME,
            SHAPE,
        ],
        &["Footnote", "SourceList"],
    ),
    structure_list(
        "SourceList",
        "Every footnote of the deck.",
        Guidance {
            use_when: "A sources or references slide lists every footnote of the deck.",
            instead: &[("the footnotes of one slide", "Footnotes")],
        },
        &[
            optional("title", STRING, "The heading written above the footnotes, in bold."),
            RUN_TEXT_PROPS[0],
            RUN_TEXT_PROPS[1],
            FRAME,
            NAME,
            SHAPE,
        ],
        &["Footnote", "Footnotes"],
    ),
    Record {
        name: "SlideRef",
        tier: Tier::Authoring,
        category: Category::Text,
        area: None,
        summary: "Another slide's number and title, linked to it.",
        guidance: Some(Guidance {
            use_when: "Text points the reader at another slide (\"see slide 12\") and follows it when slides move.",
            instead: &[("a link to an address or a file", "R")],
        }),
        children: ChildRule::None,
        props: run_with(&[
            required("to", STRING, "The key of the slide referred to.").deck(DeckValues::SlideKey),
            optional(
                "format",
                STRING,
                "The text written: {n} is the slide's number, {title} its title.",
            )
            .default("\"{n}\""),
        ]),
        layout: LayoutProps::None,
        expands_to: Some("R"),
        fixes: &[("rPr.hlinkClick.action", "\"ppaction://hlinksldjump\"")],
        related: &["Agenda", "R"],
    },
    contract_tag(
        "BulletList",
        g::BULLET_LIST_PROPS,
        g::BULLET_LIST.summary,
        Category::List,
        Guidance {
            use_when: "Points of equal weight, with sub-points one level deeper.",
            instead: &[
                ("steps in order", "ProcessSteps"),
                ("one paragraph of prose", "TextBox"),
                (
                    "a body placeholder whose layout gives the bullets",
                    "Placeholder",
                ),
            ],
        },
        ChildRule::None,
        "Shape",
        &["TextBox", "P", "Placeholder"],
    )
    .fixing(&[("nvSpPr.cNvSpPr.txBox", "true")]),
    contract_tag(
        "DataTable",
        g::DATA_TABLE_PROPS,
        g::DATA_TABLE.summary,
        Category::Table,
        Guidance {
            use_when: "Values compared across rows and columns, as text.",
            instead: &[
                ("cells with borders of their own", "Table"),
                ("values best compared as bars or lines", "BarChart"),
            ],
        },
        ChildRule::None,
        "GraphicFrame",
        &["Table", "BarChart"],
    ),
    chart(
        "BarChart",
        g::BAR_CHART_PROPS,
        g::BAR_CHART.summary,
        Guidance {
            use_when: "Values compared across categories, or parts of a whole stacked.",
            instead: &[
                ("a trend over time", "LineChart"),
                ("shares of one whole", "PieChart"),
            ],
        },
    ),
    chart(
        "LineChart",
        g::LINE_CHART_PROPS,
        g::LINE_CHART.summary,
        Guidance {
            use_when: "A trend over ordered categories such as months.",
            instead: &[
                ("values compared across unordered categories", "BarChart"),
                ("the volume under a trend", "AreaChart"),
            ],
        },
    ),
    chart(
        "PieChart",
        g::PIE_CHART_PROPS,
        g::PIE_CHART.summary,
        Guidance {
            use_when: "Shares of one whole, a few slices.",
            instead: &[("more than one series or many categories", "BarChart")],
        },
    ),
    chart(
        "AreaChart",
        g::AREA_CHART_PROPS,
        g::AREA_CHART.summary,
        Guidance {
            use_when: "Volumes over ordered categories, or how parts add up over time.",
            instead: &[("a trend whose lines cross", "LineChart")],
        },
    ),
    chart(
        "ScatterChart",
        g::SCATTER_CHART_PROPS,
        g::SCATTER_CHART.summary,
        Guidance {
            use_when: "Two measures of the same items, to show how one varies with the other.",
            instead: &[("values over named categories", "LineChart")],
        },
    ),
    chart(
        "RadarChart",
        g::RADAR_CHART_PROPS,
        g::RADAR_CHART.summary,
        Guidance {
            use_when: "Several measures of a few items compared as shapes.",
            instead: &[("one measure across categories", "BarChart")],
        },
    ),
    contract_tag(
        "KpiTile",
        g::KPI_TILE_PROPS,
        g::KPI_TILE.summary,
        Category::Text,
        KPI_TILE,
        ChildRule::None,
        "Box",
        &["Box", "KeyMessage"],
    ),
    contract_tag(
        "KeyMessage",
        g::KEY_MESSAGE_PROPS,
        g::KEY_MESSAGE.summary,
        Category::Text,
        KEY_MESSAGE,
        ChildRule::Slots(TEXT_RUNS),
        "Shape",
        &["KpiTile", "Quote"],
    ),
    alias_tag(
        "TakeawayBand",
        g::TAKEAWAY_BAND_PROPS,
        g::KEY_MESSAGE.summary,
        Category::Text,
        KEY_MESSAGE,
        ChildRule::Slots(TEXT_RUNS),
        "Shape",
        &["KeyMessage"],
    ),
    contract_tag(
        "Quote",
        g::QUOTE_PROPS,
        g::QUOTE.summary,
        Category::Text,
        QUOTE,
        ChildRule::Slots(TEXT_RUNS),
        "Box",
        &["SourceNote", "KeyMessage"],
    ),
    alias_tag(
        "QuoteBlock",
        g::QUOTE_BLOCK_PROPS,
        g::QUOTE.summary,
        Category::Text,
        QUOTE,
        ChildRule::Slots(TEXT_RUNS),
        "Box",
        &["Quote"],
    ),
    contract_tag(
        "NumberBadge",
        g::NUMBER_BADGE_PROPS,
        g::NUMBER_BADGE.summary,
        Category::Shape,
        NUMBER_BADGE,
        ChildRule::None,
        "Shape",
        &["BulletList"],
    ),
    alias_tag(
        "NumberedBadge",
        g::NUMBERED_BADGE_PROPS,
        g::NUMBER_BADGE.summary,
        Category::Shape,
        NUMBER_BADGE,
        ChildRule::None,
        "Shape",
        &["NumberBadge"],
    ),
    contract_tag(
        "Callout",
        g::CALLOUT_PROPS,
        g::CALLOUT.summary,
        Category::Shape,
        Guidance {
            use_when: "A remark pointing at one part of a picture or chart.",
            instead: &[("a label with nothing to point at", "TextBox")],
        },
        ChildRule::Slots(TEXT_CONTENT),
        "Shape",
        &["TextBox"],
    ),
    contract_tag(
        "Swatch",
        g::SWATCH_PROPS,
        g::SWATCH.summary,
        Category::Shape,
        Guidance {
            use_when: "Showing a palette: each color with its name.",
            instead: &[("a filled shape that is not about its color", "Shape")],
        },
        ChildRule::None,
        "Box",
        &["Box"],
    ),
    contract_tag(
        "SourceNote",
        g::SOURCE_NOTE_PROPS,
        g::SOURCE_NOTE.summary,
        Category::Text,
        Guidance {
            use_when: "Naming where the evidence on the slide comes from.",
            instead: &[("footer text on every slide", "Footer")],
        },
        ChildRule::Slots(TEXT_RUNS),
        "Shape",
        &["Footer", "Quote"],
    ),
    diagram(
        "ProcessSteps",
        g::PROCESS_STEPS_PROPS,
        g::PROCESS_STEPS.summary,
        PROCESS_STEPS,
    ),
    alias_tag(
        "ChevronSteps",
        g::CHEVRON_STEPS_PROPS,
        g::PROCESS_STEPS.summary,
        Category::Diagram,
        PROCESS_STEPS,
        ChildRule::None,
        "Box",
        &["ProcessSteps"],
    ),
    diagram(
        "Cycle",
        g::CYCLE_PROPS,
        g::CYCLE.summary,
        Guidance {
            use_when: "Stages that repeat: a lifecycle, a feedback loop.",
            instead: &[("steps with an end", "ProcessSteps")],
        },
    ),
    diagram(
        "Hierarchy",
        g::HIERARCHY_PROPS,
        g::HIERARCHY.summary,
        Guidance {
            use_when: "An organization, a breakdown of a whole into parts.",
            instead: &[("parts with no order of rank", "HubSpoke")],
        },
    ),
    diagram(
        "Lanes",
        g::LANES_PROPS,
        g::LANES.summary,
        Guidance {
            use_when: "Who does what when: a plan by team and phase.",
            instead: &[("steps owned by no one", "ProcessSteps")],
        },
    ),
    diagram(
        "Venn",
        g::VENN_PROPS,
        g::VENN.summary,
        Guidance {
            use_when: "What two or three sets have in common.",
            instead: &[("two axes in contrast", "Quadrant")],
        },
    ),
    diagram(
        "Quadrant",
        g::QUADRANT_PROPS,
        g::QUADRANT.summary,
        Guidance {
            use_when: "Placing options by two criteria: effort and impact, risk and return.",
            instead: &[("sets that overlap", "Venn")],
        },
    ),
    diagram("Pyramid", g::PYRAMID_PROPS, g::PYRAMID.summary, PYRAMID),
    alias_tag(
        "TaperedStack",
        g::TAPERED_STACK_PROPS,
        g::PYRAMID.summary,
        Category::Diagram,
        PYRAMID,
        ChildRule::None,
        "Box",
        &["Pyramid"],
    ),
    diagram(
        "HubSpoke",
        g::HUB_SPOKE_PROPS,
        g::HUB_SPOKE.summary,
        Guidance {
            use_when: "One subject and the factors around it.",
            instead: &[("parts in ranks", "Hierarchy")],
        },
    ),
    Record {
        name: "Animate",
        tier: Tier::Authoring,
        category: Category::Animation,
        area: None,
        summary: "A slide's effects, played in the order written.",
        guidance: Some(Guidance {
            use_when: "Shapes of a slide come in one by one as the presenter speaks.",
            instead: &[],
        }),
        children: ChildRule::Slots(&[Slot {
            name: "effects",
            accept: &[Accept::Effects],
            min: 1,
            max: None,
            description: "The effects, in order.",
        }]),
        props: PropSource::Declared(ANIMATE_PROPS),
        layout: LayoutProps::None,
        expands_to: Some("SlideTiming"),
        fixes: &[],
        related: &["Appear", "Fade", "FlyIn", "Slide"],
    },
    Record {
        name: "Narration",
        tier: Tier::Authoring,
        category: Category::Media,
        area: None,
        summary: "A slide's recorded narration.",
        guidance: Some(Guidance {
            use_when: "The presenter's voice was recorded over a slide, as a slide show recording makes it.",
            instead: &[("a sound placed on the slide", "Sound")],
        }),
        children: ChildRule::None,
        props: PropSource::Declared(NARRATION_PROPS),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related: &["Slide", "Animate"],
    },
    Record {
        name: "Sound",
        tier: Tier::Authoring,
        category: Category::Media,
        area: None,
        summary: "A sound placed on a slide.",
        guidance: Some(Guidance {
            use_when: "Music or a sound plays with a slide, on a click or across the slides after it.",
            instead: &[
                ("the presenter's recorded voice", "Narration"),
                ("a sound the viewer starts by clicking its picture", "Picture"),
            ],
        }),
        children: ChildRule::None,
        props: PropSource::Declared(SOUND_PROPS),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related: &["Slide", "Narration", "Animate"],
    },
    effect("Appear", "The target appears at once.", TEXT_EFFECT_PROPS),
    effect("Fade", "The target fades in.", TEXT_EFFECT_PROPS),
    effect(
        "FlyIn",
        "The target flies in from an edge of the slide.",
        DIRECTED_EFFECT_PROPS,
    ),
    effect(
        "Wipe",
        "The target is wiped in from a side.",
        DIRECTED_EFFECT_PROPS,
    ),
    effect(
        "Zoom",
        "The target grows from its centre.",
        TEXT_EFFECT_PROPS,
    ),
    effect(
        "Split",
        "The target opens from its vertical centre line.",
        TEXT_EFFECT_PROPS,
    ),
    effect(
        "FloatIn",
        "The target fades in while rising a little.",
        TEXT_EFFECT_PROPS,
    ),
    emphasis(
        "FillColor",
        "The target's fill changes to another colour.",
        SHAPE_COLOR_PROPS,
    ),
    emphasis(
        "FontColor",
        "The target's text changes to another colour.",
        TEXT_COLOR_PROPS,
    ),
    emphasis(
        "GrowShrink",
        "The target grows or shrinks, once or through several sizes.",
        GROW_PROPS,
    ),
    emphasis(
        "LineColor",
        "The target's outline changes to another colour.",
        SHAPE_COLOR_PROPS,
    ),
    emphasis("Spin", "The target turns around its centre.", SPIN_PROPS),
    emphasis(
        "Transparency",
        "The target becomes see-through until the slide ends, or for its duration.",
        TRANSPARENCY_PROPS,
    ),
    effect("FadeOut", "The target fades out.", TEXT_EFFECT_PROPS),
    animated(
        "MotionPath",
        "The target moves along a path.",
        "A shape moves to another place as one step of a slide's Animate.",
        MOTION_PATH_PROPS,
    ),
    Record {
        name: "Kept",
        tier: Tier::Preserved,
        category: Category::Animation,
        area: None,
        summary: "An imported effect no effect component writes, kept as it was read.",
        guidance: Some(Guidance {
            use_when: "Written by the import for an effect of a slide's Animate that no effect component writes; its order and start may change, its time node does not.",
            instead: &[("an effect to author", "Fade")],
        }),
        children: ChildRule::None,
        props: PropSource::Declared(KEPT_PROPS),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related: &["Animate"],
    },
    pattern_tag(
        "Cover",
        g::COVER_PROPS,
        g::COVER.summary,
        ChildRule::None,
        &["CenteredTitle", "Subtitle", "Closing"],
    ),
    pattern_tag(
        "AgendaSlide",
        g::AGENDA_SLIDE_PROPS,
        g::AGENDA_SLIDE.summary,
        ChildRule::None,
        &["Agenda", "SectionBreak"],
    ),
    pattern_tag(
        "SectionBreak",
        g::SECTION_BREAK_PROPS,
        g::SECTION_BREAK.summary,
        ChildRule::None,
        &["Title", "AgendaSlide"],
    ),
    pattern_tag(
        "TwoOptions",
        g::TWO_OPTIONS_PROPS,
        g::TWO_OPTIONS.summary,
        ChildRule::None,
        &["Placeholder", "TableComparison"],
    ),
    pattern_tag(
        "MetricHighlight",
        g::METRIC_HIGHLIGHT_PROPS,
        g::METRIC_HIGHLIGHT.summary,
        ChildRule::None,
        &["KpiTile", "KeyMessage", "KpiRow"],
    ),
    pattern_tag(
        "KpiRow",
        g::KPI_ROW_PROPS,
        g::KPI_ROW.summary,
        ChildRule::None,
        &["KpiTile", "MetricHighlight"],
    ),
    pattern_tag(
        "Timeline",
        g::TIMELINE_PROPS,
        g::TIMELINE.summary,
        ChildRule::None,
        &["TextBox", "ProcessBand"],
    ),
    pattern_tag(
        "ProcessBand",
        g::PROCESS_BAND_PROPS,
        g::PROCESS_BAND.summary,
        ChildRule::None,
        &["ProcessSteps", "Timeline"],
    ),
    pattern_tag(
        "EvidenceSummary",
        g::EVIDENCE_SUMMARY_PROPS,
        g::EVIDENCE_SUMMARY.summary,
        ChildRule::Slots(&[Slot {
            name: "evidence",
            accept: &[
                CHART_TAGS[0],
                CHART_TAGS[1],
                CHART_TAGS[2],
                CHART_TAGS[3],
                CHART_TAGS[4],
                CHART_TAGS[5],
                Accept::Component("DataTable"),
            ],
            min: 1,
            max: Some(1),
            description: "The evidence: a chart or a table.",
        }]),
        &["KeyMessage", "BarChart", "ChartCommentary"],
    ),
    pattern_tag(
        "ChartCommentary",
        g::CHART_COMMENTARY_PROPS,
        g::CHART_COMMENTARY.summary,
        ChildRule::Slots(&[Slot {
            name: "chart",
            accept: &CHART_TAGS,
            min: 1,
            max: Some(1),
            description: "The chart the points are about.",
        }]),
        &["BulletList", "LineChart", "EvidenceSummary"],
    ),
    pattern_tag(
        "PictureCaption",
        g::PICTURE_CAPTION_PROPS,
        g::PICTURE_CAPTION.summary,
        ChildRule::None,
        &["Picture", "Title"],
    ),
    pattern_tag(
        "PageField",
        g::PAGE_FIELD_PROPS,
        g::PAGE_FIELD.summary,
        ChildRule::None,
        &["Shape", "TextBox", "QuoteSlide"],
    ),
    pattern_tag(
        "QuoteSlide",
        g::QUOTE_SLIDE_PROPS,
        g::QUOTE_SLIDE.summary,
        ChildRule::None,
        &["Quote", "PageField"],
    ),
    pattern_tag(
        "HubFactors",
        g::HUB_FACTORS_PROPS,
        g::HUB_FACTORS.summary,
        ChildRule::None,
        &["HubSpoke"],
    ),
    pattern_tag(
        "Closing",
        g::CLOSING_PROPS,
        g::CLOSING.summary,
        ChildRule::None,
        &["CenteredTitle", "Subtitle", "Cover"],
    ),
    pattern_tag(
        "TableRecord",
        g::TABLE_RECORD_PROPS,
        g::TABLE_RECORD.summary,
        ChildRule::None,
        &["DataTable", "TableMetric"],
    ),
    pattern_tag(
        "TableMetric",
        g::TABLE_METRIC_PROPS,
        g::TABLE_METRIC.summary,
        ChildRule::None,
        &["DataTable", "TableRecord"],
    ),
    pattern_tag(
        "TableComparison",
        g::TABLE_COMPARISON_PROPS,
        g::TABLE_COMPARISON.summary,
        ChildRule::None,
        &["DataTable", "TwoOptions"],
    ),
    pattern_tag(
        "TableFeature",
        g::TABLE_FEATURE_PROPS,
        g::TABLE_FEATURE.summary,
        ChildRule::None,
        &["DataTable", "TableRating"],
    ),
    pattern_tag(
        "TableRating",
        g::TABLE_RATING_PROPS,
        g::TABLE_RATING.summary,
        ChildRule::None,
        &["DataTable", "TableFeature"],
    ),
    pattern_tag(
        "TableHierarchy",
        g::TABLE_HIERARCHY_PROPS,
        g::TABLE_HIERARCHY.summary,
        ChildRule::None,
        &["DataTable", "TableRecord"],
    ),
    Record {
        name: "Variant",
        tier: Tier::Authoring,
        category: Category::Structure,
        area: None,
        summary: "Children kept only in some document variants.",
        guidance: Some(Guidance {
            use_when: "A slide or an element belongs to some variants of the deck only (an audience, a language, a size); a value or a text that differs goes in a variant file.",
            instead: &[],
        }),
        children: ChildRule::Slots(&[Slot {
            name: "content",
            accept: &[Accept::Parent],
            min: 0,
            max: None,
            description: "What the parent the Variant stands in takes.",
        }]),
        props: PropSource::Declared(&[
            optional(
                "only",
                VARIANT_MATCH,
                "The options, by axis, the children are kept in; every axis named must be at one of its options.",
            ),
            optional(
                "except",
                VARIANT_MATCH,
                "The options, by axis, the children are left out of.",
            ),
        ]),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related: &["Section", "Slide"],
    },
];

/// The options of each variant axis a `Variant` names (`VariantMatch` in the declarations).
const VARIANT_MATCH: TsType = TsType::Name("VariantMatch");
