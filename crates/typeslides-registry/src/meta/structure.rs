//! The records of the components the deck builder reads: the structure components, the
//! layout container, the graphic components it lifts into frames, comments, and the
//! preserved components.

use super::*;

const fn optional(name: &'static str, ts: TsType, description: &'static str) -> PropMeta {
    PropMeta::new(name, ts, PropGroup::Common, description)
}

const fn advanced(name: &'static str, ts: TsType, description: &'static str) -> PropMeta {
    PropMeta::new(name, ts, PropGroup::Advanced, description)
}

const fn required(name: &'static str, ts: TsType, description: &'static str) -> PropMeta {
    PropMeta::new(name, ts, PropGroup::Required, description)
}

const STRING: TsType = TsType::Name("string");

/// `cSld` without its shape tree, which the part's children write.
const COMMON_SLIDE_DATA: PropMeta = advanced(
    "cSld",
    TsType::PropsOmit("p:CT_CommonSlideData", &["spTree"]),
    "Schema props of the part's common slide data; its shapes are the children.",
);

/// What names a frame for PowerPoint's morph transition.
const MORPH: PropMeta = optional(
    "morph",
    STRING,
    "Names the graphic frame \"!!\" and the value: PowerPoint's morph transition pairs it with the previous slide's frame of the same value.",
);

/// What gives a graphic frame its alt text.
const DESCR: PropMeta = optional(
    "descr",
    STRING,
    "The alt text a screen reader reads for the graphic frame.",
);

/// What marks a graphic frame as decoration, which a screen reader skips.
const DECORATIVE: PropMeta = optional(
    "decorative",
    TsType::Name("boolean"),
    "Marks the graphic frame as decoration: it needs no alt text.",
);

/// What a graphic frame's components take to place the frame.
const FRAME_PROPS: [PropMeta; 6] = [
    optional(
        "frame",
        TsType::Name("Frame"),
        "Where the graphic frame stands and how large it is.",
    ),
    optional("name", STRING, "The graphic frame's name."),
    MORPH,
    advanced(
        "graphicFrame",
        TsType::Props("p:CT_GraphicalObjectFrame"),
        "Schema props of the graphic frame.",
    ),
    DESCR,
    DECORATIVE,
];

const SHAPES: Slot = Slot {
    name: "shapes",
    accept: &[Accept::ShapeTree],
    min: 0,
    max: None,
    description: "The shapes of the part's shape tree.",
};

const UNLAID_SHAPES: Slot = Slot {
    accept: &[Accept::UnlaidShapeTree],
    ..SHAPES
};

const LAID_OUT: Slot = Slot {
    name: "elements",
    accept: &[Accept::LaidOut],
    min: 0,
    max: None,
    description: "The elements the container places.",
};

const fn one(name: &'static str, accept: &'static [Accept], description: &'static str) -> Slot {
    Slot {
        name,
        accept,
        min: 0,
        max: Some(1),
        description,
    }
}

const fn many(name: &'static str, accept: &'static [Accept], description: &'static str) -> Slot {
    Slot {
        name,
        accept,
        min: 0,
        max: None,
        description,
    }
}

const THEME: Slot = Slot {
    name: "theme",
    accept: &[Accept::Component("Theme")],
    min: 1,
    max: Some(1),
    description: "The theme the part's colors, fonts and formats come from.",
};

const OPTIONAL_THEME: Slot = one(
    "theme",
    &[Accept::Component("Theme")],
    "The theme the part's colors, fonts and formats come from.",
);

const THEME_OVERRIDE: Slot = one(
    "themeOverride",
    &[Accept::Component("ThemeOverride")],
    "The colors, fonts and formats the part takes in place of its master's theme.",
);

/// A record of the authoring tier whose props are declared and whose children are slots.
const fn structure(
    name: &'static str,
    summary: &'static str,
    guidance: Guidance,
    children: ChildRule,
    props: PropSource,
    layout: LayoutProps,
    related: &'static [&'static str],
) -> Record {
    Record {
        name,
        tier: Tier::Authoring,
        category: Category::Structure,
        area: None,
        summary,
        guidance: Some(guidance),
        children,
        props,
        layout,
        expands_to: None,
        fixes: &[],
        related,
    }
}

/// A record of the preserved tier.
const fn preserved(
    name: &'static str,
    category: Category,
    summary: &'static str,
    children: ChildRule,
    props: &'static [PropMeta],
) -> Record {
    Record {
        name,
        tier: Tier::Preserved,
        category,
        area: None,
        summary,
        guidance: None,
        children,
        props: PropSource::Declared(props),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related: &[],
    }
}

/// A record of a graphic component the builder lifts into a frame of its own part.
const fn graphic(
    name: &'static str,
    area: Area,
    category: Category,
    summary: &'static str,
    children: &'static [Slot],
    props: PropSource,
) -> Record {
    Record {
        name,
        tier: Tier::Primitive,
        category,
        area: Some(area),
        summary,
        guidance: None,
        children: ChildRule::Slots(children),
        props,
        layout: LayoutProps::Item,
        expands_to: None,
        fixes: &[],
        related: &[],
    }
}

const CHART_PARTS: &[Slot] = &[
    one(
        "chartStyle",
        &[Accept::Component("ChartStyle")],
        "The chart style part.",
    ),
    one(
        "colorStyle",
        &[Accept::Component("ColorStyle")],
        "The chart colors part.",
    ),
    one(
        "themeOverride",
        &[Accept::Component("ThemeOverride")],
        "The colors, fonts and formats the chart takes in place of its slide's theme.",
    ),
];

const CHART_SLOTS: &[Slot] = &[
    CHART_PARTS[0],
    CHART_PARTS[1],
    one(
        "userShapes",
        &[Accept::Component("CdrDrawing")],
        "The shapes drawn over the chart.",
    ),
    CHART_PARTS[2],
    many(
        "fields",
        &[Accept::Fields("c:CT_ChartSpace")],
        "Children that fill a field of the chart space.",
    ),
];

const EXTENDED_CHART_SLOTS: &[Slot] = &[
    CHART_PARTS[0],
    CHART_PARTS[1],
    CHART_PARTS[2],
    many(
        "fields",
        &[Accept::Fields("cx:CT_ChartSpace")],
        "Children that fill a field of the chart space.",
    ),
];

/// The presentation's structure components, in the order the registry lists them.
pub(crate) const RECORDS: &[Record] = &[
    structure(
        "Presentation",
        "The deck: masters, slides, sections, settings.",
        Guidance {
            use_when: "The root of deck.tsx, once per deck.",
            instead: &[],
        },
        ChildRule::Slots(&[
            Slot {
                name: "masters",
                accept: &[Accept::Component("Master")],
                min: 1,
                max: None,
                description: "",
            },
            one("notesMaster", &[Accept::Component("NotesMaster")], ""),
            one("handoutMaster", &[Accept::Component("HandoutMaster")], ""),
            one(
                "presentationProperties",
                &[Accept::Component("PresentationProperties")],
                "",
            ),
            one("viewProperties", &[Accept::Component("ViewProperties")], ""),
            one("tableStyles", &[Accept::Component("TableStyleList")], ""),
            one(
                "themeVariants",
                &[Accept::Component("ThemeVariantList")],
                "",
            ),
            many(
                "authors",
                &[Accept::Component("AuthorList")],
                "As imported.",
            ),
            many(
                "legacyAuthors",
                &[Accept::Component("CommentAuthorList")],
                "As imported.",
            ),
            many("slides", &[Accept::Component("Slide")], ""),
            many("sections", &[Accept::Component("Section")], ""),
            many("customShows", &[Accept::Component("CustomShow")], ""),
        ]),
        PropSource::DeclaredOver {
            over: "p:CT_Presentation",
            omit: &["notesSz"],
            declared: &[
                advanced(
                    "notesSz",
                    TsType::PropOf("p:CT_Presentation", "notesSz"),
                    "The notes page size; the new-deck size when absent.",
                ),
                advanced(
                    "package",
                    TsType::Name("Package"),
                    "Package kind and Strict form.",
                ),
                advanced(
                    "documentFiles",
                    TsType::Object(&[
                        ObjectField {
                            name: "core",
                            optional: true,
                            ty: STRING,
                        },
                        ObjectField {
                            name: "extended",
                            optional: true,
                            ty: STRING,
                        },
                        ObjectField {
                            name: "custom",
                            optional: true,
                            ty: STRING,
                        },
                        ObjectField {
                            name: "thumbnail",
                            optional: true,
                            ty: STRING,
                        },
                    ]),
                    "Files for the document properties and the thumbnail.",
                ),
                advanced("printerSettings", STRING, "File for the printer settings."),
                advanced(
                    "customXml",
                    TsType::Array(&TsType::Object(&[
                        ObjectField {
                            name: "item",
                            optional: false,
                            ty: STRING,
                        },
                        ObjectField {
                            name: "properties",
                            optional: true,
                            ty: STRING,
                        },
                    ])),
                    "Files written as custom XML parts.",
                ),
                advanced(
                    "preservedParts",
                    TsType::Array(&TsType::Name("PreservedPart")),
                    "Imported parts kept as written.",
                ),
            ],
        },
        LayoutProps::None,
        &["Master", "Slide", "Section"],
    ),
    structure(
        "Master",
        "A slide master: its theme, its layouts and its shapes.",
        Guidance {
            use_when: "A deck defines its look: one Master per look, with the layouts its slides follow.",
            instead: &[],
        },
        ChildRule::Slots(&[
            THEME,
            many(
                "layouts",
                &[Accept::Component("Layout")],
                "The layouts slides follow.",
            ),
            many(
                "fields",
                &[Accept::Fields("p:CT_SlideMaster")],
                "Children that fill a field of the master: its timing, its transition.",
            ),
            SHAPES,
        ]),
        PropSource::DeclaredOver {
            over: "p:CT_SlideMaster",
            omit: &["cSld", "clrMap"],
            declared: &[
                required("id", STRING, "The master's name in the deck."),
                COMMON_SLIDE_DATA,
                advanced(
                    "clrMap",
                    TsType::PropOf("p:CT_SlideMaster", "clrMap"),
                    "The color mapping; PowerPoint's new-deck mapping when absent.",
                ),
            ],
        },
        LayoutProps::Container,
        &["Layout", "Theme", "Presentation"],
    ),
    structure(
        "Layout",
        "A slide layout: its placeholders and shapes, which the slides that name it follow.",
        Guidance {
            use_when: "Slides of one arrangement share their placeholders: one Layout per arrangement, inside its Master.",
            instead: &[],
        },
        ChildRule::Slots(&[
            THEME_OVERRIDE,
            many(
                "fields",
                &[Accept::Fields("p:CT_SlideLayout")],
                "Children that fill a field of the layout: its timing, its transition.",
            ),
            SHAPES,
        ]),
        PropSource::DeclaredOver {
            over: "p:CT_SlideLayout",
            omit: &["cSld"],
            declared: &[
                required(
                    "id",
                    STRING,
                    "The layout's name, which slides give as their layout.",
                ),
                COMMON_SLIDE_DATA,
            ],
        },
        LayoutProps::Container,
        &["Master", "Slide", "Placeholder"],
    ),
    structure(
        "Slide",
        "A slide: the layout it follows, its shapes, its effects, its notes and its comments.",
        Guidance {
            use_when: "Every slide of the deck, one per slide module.",
            instead: &[],
        },
        ChildRule::Slots(&[
            one("notes", &[Accept::Component("Notes")], "The notes page."),
            THEME_OVERRIDE,
            one(
                "timing",
                &[Accept::Component("SlideTiming")],
                "The slide's timing, written by Animate or as schema props.",
            ),
            one(
                "narration",
                &[Accept::Component("Narration")],
                "The slide's recorded narration.",
            ),
            many(
                "sounds",
                &[Accept::Component("Sound")],
                "The sounds placed on the slide.",
            ),
            many("comments", &[Accept::Component("Comment")], "Comments."),
            many(
                "legacyComments",
                &[Accept::Component("LegacyComment")],
                "Legacy comments, kept for decks that carry them.",
            ),
            many(
                "commentList",
                &[Accept::Component("P188CommentList")],
                "Comments written as the comments part, as an imported deck writes them.",
            ),
            many(
                "legacyCommentList",
                &[Accept::Component("PCommentList")],
                "Legacy comments written as the comments part, as an imported deck writes them.",
            ),
            many(
                "fields",
                &[Accept::Fields("p:CT_Slide")],
                "Children that fill a field of the slide: its transition.",
            ),
            SHAPES,
        ]),
        PropSource::DeclaredOver {
            over: "p:CT_Slide",
            omit: &["cSld"],
            declared: &[
                required(
                    "layout",
                    TsType::Name("LayoutId"),
                    "The id of the layout the slide follows.",
                )
                .deck(DeckValues::LayoutId),
                COMMON_SLIDE_DATA,
            ],
        },
        LayoutProps::Container,
        &["Layout", "Title", "Notes", "Animate", "Narration", "Sound"],
    ),
    structure(
        "Box",
        "A container that places its children by flex or grid, written as a group only when `group` is set.",
        Guidance {
            use_when: "Elements are placed in rows, columns or a grid instead of at frames of their own.",
            instead: &[("shapes that must stay one object in PowerPoint", "Group")],
        },
        ChildRule::Slots(&[LAID_OUT]),
        PropSource::Declared(&[
            optional(
                "group",
                TsType::Name("boolean"),
                "Write the container as a group shape.",
            )
            .default("false"),
            optional(
                "area",
                TsType::Name("AreaSpec"),
                "The placeholder of the slide's layout whose place the container takes: its children are laid out in that frame, and the slide does not fill the placeholder.",
            ),
        ]),
        LayoutProps::ContainerItem,
        &["Group", "Slide"],
    ),
    structure(
        "Notes",
        "A slide's notes page: its paragraphs go into the body placeholder.",
        Guidance {
            use_when: "The speaker notes of a slide.",
            instead: &[],
        },
        ChildRule::Slots(&[
            THEME_OVERRIDE,
            many(
                "paragraphs",
                &[Accept::Component("P")],
                "The paragraphs of the notes body.",
            ),
            many(
                "fields",
                &[Accept::Fields("p:CT_NotesSlide")],
                "Children that fill a field of the notes page.",
            ),
            UNLAID_SHAPES,
        ]),
        PropSource::DeclaredOver {
            over: "p:CT_NotesSlide",
            omit: &["cSld"],
            declared: &[COMMON_SLIDE_DATA],
        },
        LayoutProps::None,
        &["Slide", "P"],
    ),
    structure(
        "NotesMaster",
        "The notes master: its theme and its shapes.",
        Guidance {
            use_when: "The deck's notes pages need a look of their own.",
            instead: &[],
        },
        ChildRule::Slots(&[
            OPTIONAL_THEME,
            many(
                "fields",
                &[Accept::Fields("p:CT_NotesMaster")],
                "Children that fill a field of the notes master.",
            ),
            UNLAID_SHAPES,
        ]),
        PropSource::DeclaredOver {
            over: "p:CT_NotesMaster",
            omit: &["cSld", "clrMap"],
            declared: &[
                COMMON_SLIDE_DATA,
                advanced(
                    "clrMap",
                    TsType::PropOf("p:CT_NotesMaster", "clrMap"),
                    "The color mapping; PowerPoint's new-deck mapping when absent.",
                ),
            ],
        },
        LayoutProps::None,
        &["Notes", "Presentation"],
    ),
    structure(
        "HandoutMaster",
        "The handout master: its theme and its shapes.",
        Guidance {
            use_when: "The deck's printed handouts need a look of their own.",
            instead: &[],
        },
        ChildRule::Slots(&[
            OPTIONAL_THEME,
            many(
                "fields",
                &[Accept::Fields("p:CT_HandoutMaster")],
                "Children that fill a field of the handout master.",
            ),
            UNLAID_SHAPES,
        ]),
        PropSource::DeclaredOver {
            over: "p:CT_HandoutMaster",
            omit: &["cSld", "clrMap"],
            declared: &[
                COMMON_SLIDE_DATA,
                advanced(
                    "clrMap",
                    TsType::PropOf("p:CT_HandoutMaster", "clrMap"),
                    "The color mapping; PowerPoint's new-deck mapping when absent.",
                ),
            ],
        },
        LayoutProps::None,
        &["Presentation"],
    ),
    structure(
        "Theme",
        "A theme: the color scheme, font scheme and format scheme of a master.",
        Guidance {
            use_when: "Inside every Master, once.",
            instead: &[(
                "a layout or slide that changes its master's theme",
                "ThemeOverride",
            )],
        },
        ChildRule::Schema("a:CT_OfficeStyleSheet"),
        PropSource::Schema("a:CT_OfficeStyleSheet"),
        LayoutProps::None,
        &["Master", "ThemeOverride"],
    ),
    structure(
        "ThemeOverride",
        "Colors, fonts and formats a layout, slide, notes page or chart takes in place of the theme it follows.",
        Guidance {
            use_when: "One layout, slide, notes page or chart uses colors, fonts or formats other than those of the theme it follows.",
            instead: &[("the look of a whole master", "Theme")],
        },
        ChildRule::Schema("a:CT_BaseStylesOverride"),
        PropSource::Schema("a:CT_BaseStylesOverride"),
        LayoutProps::None,
        &[
            "Theme",
            "Layout",
            "Slide",
            "Notes",
            "Chart",
            "ExtendedChart",
        ],
    ),
    structure(
        "Section",
        "A named run of slides.",
        Guidance {
            use_when: "The deck is divided into named parts PowerPoint shows as sections; every slide is then in one.",
            instead: &[],
        },
        ChildRule::Slots(&[many(
            "slides",
            &[Accept::Component("Slide")],
            "The slides of the section.",
        )]),
        PropSource::Declared(&[required("name", STRING, "The section's name.")]),
        LayoutProps::None,
        &["Presentation", "Slide"],
    ),
    structure(
        "CustomShow",
        "A custom show: a named list of slides, by key.",
        Guidance {
            use_when: "A presentation plays a subset of the slides in an order of its own.",
            instead: &[],
        },
        ChildRule::None,
        PropSource::Declared(&[
            required("name", STRING, "The show's name."),
            required(
                "slides",
                TsType::Array(&STRING),
                "The keys of the slides it plays, in order.",
            )
            .deck(DeckValues::SlideKey),
        ]),
        LayoutProps::None,
        &["Presentation", "Slide"],
    ),
    Record {
        name: "Comment",
        tier: Tier::Authoring,
        category: Category::Comment,
        area: None,
        summary: "A comment on a slide: its author, when it was made, where it sits, its text and its replies.",
        guidance: Some(Guidance {
            use_when: "A review remark attached to a slide, which PowerPoint shows in its comments pane.",
            instead: &[("text the audience reads", "TextBox")],
        }),
        children: ChildRule::Slots(&[many(
            "text",
            &[Accept::Text, Accept::Fields("a:CT_TextBody")],
            "The comment's text: text and runs as one paragraph, or its paragraphs with the text body's properties.",
        )]),
        props: PropSource::Declared(&[
            optional(
                "id",
                STRING,
                "The comment's GUID, braced; made from the comment's key when absent.",
            ),
            required("author", STRING, "The author's name."),
            optional("initials", STRING, "The author's initials."),
            required(
                "created",
                STRING,
                "When the comment was made: an ISO date and time.",
            ),
            optional(
                "status",
                TsType::Literals(&["active", "resolved", "closed"]),
                "Whether the comment is open.",
            )
            .default("\"active\""),
            optional(
                "pos",
                TsType::Object(&[
                    ObjectField {
                        name: "x",
                        optional: false,
                        ty: TsType::Name("Length"),
                    },
                    ObjectField {
                        name: "y",
                        optional: false,
                        ty: TsType::Name("Length"),
                    },
                ]),
                "Where the comment's marker sits on the slide.",
            )
            .unit(Unit::Length),
            optional(
                "replies",
                TsType::Array(&TsType::Name("CommentReply")),
                "The replies, in order.",
            ),
        ]),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related: &["Slide", "Notes"],
    },
    Record {
        name: "SmartArt",
        tier: Tier::Authoring,
        category: Category::Diagram,
        area: None,
        summary: "A SmartArt diagram of items, which PowerPoint lays out by its layout and fills with its colors.",
        guidance: Some(Guidance {
            use_when: "A list, a process or a cycle of short items that PowerPoint users will edit as SmartArt.",
            instead: &[("a list of items in a text box", "BulletList")],
        }),
        children: ChildRule::None,
        props: PropSource::Declared(&[
            required(
                "frame",
                TsType::Name("Frame"),
                "Where the diagram stands and how large it is.",
            ),
            optional("name", STRING, "The graphic frame's name."),
            MORPH,
            DESCR,
            DECORATIVE,
            optional(
                "layout",
                TsType::Literals(&["list", "process", "cycle"]),
                "How PowerPoint lays the items out.",
            )
            .default("\"list\""),
            optional(
                "colors",
                TsType::Literals(&[
                    "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
                ]),
                "The theme color the diagram is filled with.",
            )
            .default("\"accent1\"")
            .deck(DeckValues::ThemeColor),
            required(
                "items",
                TsType::Array(&TsType::Name("SmartArtItem")),
                "The items, each its text and sub-items shown as bullets under it.",
            ),
        ]),
        layout: LayoutProps::None,
        expands_to: None,
        fixes: &[],
        related: &["BulletList", "Diagram"],
    },
    graphic(
        "Chart",
        Area::Chart,
        Category::Chart,
        "A chart written as its chart part: its schema props and children write the chart, its ChartStyle, ColorStyle and CdrDrawing children write the parts beside it.",
        CHART_SLOTS,
        PropSource::DeclaredOver {
            over: "c:CT_ChartSpace",
            omit: &["userShapes"],
            declared: &[
                FRAME_PROPS[0],
                FRAME_PROPS[1],
                FRAME_PROPS[2],
                FRAME_PROPS[3],
                FRAME_PROPS[4],
                FRAME_PROPS[5],
                advanced(
                    "workbook",
                    TsType::Name("false"),
                    "Write no embedded workbook.",
                ),
            ],
        },
    ),
    graphic(
        "ExtendedChart",
        Area::Chart,
        Category::Chart,
        "An extended chart (box and whisker, funnel, histogram, Pareto, sunburst, treemap, waterfall) written as its chart part, its ChartStyle and ColorStyle children the parts beside it.",
        EXTENDED_CHART_SLOTS,
        PropSource::DeclaredOver {
            over: "cx:CT_ChartSpace",
            omit: &[],
            declared: &FRAME_PROPS,
        },
    ),
    graphic(
        "Diagram",
        Area::Diagram,
        Category::Diagram,
        "A SmartArt diagram written as its parts, its children: the data model, the layout, quick style and colors definitions, and the drawing it was read with. One without a definition is shown by its drawing, and PowerPoint takes the definition its data model names.",
        &[
            Slot {
                name: "dataModel",
                accept: &[Accept::Component("DataModelRoot")],
                min: 1,
                max: Some(1),
                description: "The data model part.",
            },
            one(
                "layout",
                &[Accept::Component("DiagramDefinition")],
                "The layout definition part.",
            ),
            one(
                "quickStyle",
                &[Accept::Component("StyleDefinition")],
                "The quick style part.",
            ),
            one(
                "colors",
                &[Accept::Component("ColorTransform")],
                "The colors part.",
            ),
            one(
                "drawing",
                &[Accept::Component("DspDrawing")],
                "The drawing PowerPoint cached for the diagram.",
            ),
        ],
        PropSource::Declared(&FRAME_PROPS),
    ),
    preserved(
        "AlternateContent",
        Category::Preserved,
        "`mc:AlternateContent` among the children of the element it sits in: its Choice and Fallback children hold props and children of that element.",
        ChildRule::Slots(&[
            many(
                "choices",
                &[Accept::Component("Choice")],
                "Branches for consumers that understand their namespaces.",
            ),
            one(
                "fallback",
                &[Accept::Component("Fallback")],
                "The branch for every other consumer.",
            ),
        ]),
        &[],
    ),
    preserved(
        "Choice",
        Category::Preserved,
        "A branch of AlternateContent for consumers that understand the namespaces `requires` names.",
        ChildRule::Slots(&[many(
            "content",
            &[Accept::Text, Accept::ShapeTree],
            "Children of the element the branch belongs to.",
        )]),
        &[
            required(
                "requires",
                STRING,
                "The prefixes of the namespaces the branch requires.",
            ),
            advanced(
                "namespaces",
                TsType::Name("Record<string, string>"),
                "The namespaces the prefixes name.",
            ),
            advanced(
                ANY_FIELD,
                TsType::Name("unknown"),
                "Props of the element the branch belongs to.",
            ),
        ],
    ),
    preserved(
        "Fallback",
        Category::Preserved,
        "The branch of AlternateContent for every other consumer.",
        ChildRule::Slots(&[many(
            "content",
            &[Accept::Text, Accept::ShapeTree],
            "Children of the element the branch belongs to.",
        )]),
        &[advanced(
            ANY_FIELD,
            TsType::Name("unknown"),
            "Props of the element the branch belongs to.",
        )],
    ),
    preserved(
        "Preserved",
        Category::Preserved,
        "XML no component declares, kept as written in a file under `preserved/`, before the sibling element `before` names.",
        ChildRule::None,
        &[
            required(
                "src",
                STRING,
                "The file under preserved/ that holds the XML.",
            ),
            advanced(
                "before",
                STRING,
                "The sibling element the XML is written before.",
            ),
        ],
    ),
    preserved(
        "LegacyComment",
        Category::Comment,
        "A legacy comment, kept for decks that carry them: `pos` is in the file's own units.",
        ChildRule::Text,
        &[
            required("author", STRING, "The author's name."),
            optional("initials", STRING, "The author's initials."),
            optional("created", STRING, "When the comment was made."),
            optional(
                "pos",
                TsType::Object(&[
                    ObjectField {
                        name: "x",
                        optional: false,
                        ty: TsType::Name("number"),
                    },
                    ObjectField {
                        name: "y",
                        optional: false,
                        ty: TsType::Name("number"),
                    },
                ]),
                "Where the marker sits, in the file's own units.",
            ),
        ],
    ),
];

/// The name of a declared prop that stands for every other field: the declarations write
/// it as an index signature.
pub const ANY_FIELD: &str = "[field: string]";
