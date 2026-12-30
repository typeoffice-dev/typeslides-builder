//! The TypeSlides command-line tool. Each command arrives with the crate that answers it.
// A deck shared across the threads that draw its slides is checked for `Sync` through every
// nested schema type, deeper than the default limit.
#![recursion_limit = "256"]

/// `println!` for what a command answers on stdout, through [`args::say`].
macro_rules! say {
    ($($arg:tt)*) => {
        $crate::args::say(format_args!($($arg)*))
    };
}

mod args;
mod batch;
mod catalog;
mod check;
mod data;
mod deck;
mod diff;
mod edit;
mod fonts;
mod help;
mod import;
mod kit;
mod kit_list;
mod lsp;
mod measures;
mod migrate;
mod paginate;
mod render;
mod saved_at;
mod strings;
mod suggest;
#[cfg(test)]
#[path = "../../../crates/typeslides-model/tests/typecore/mod.rs"]
mod typecore_dir;
mod variants;
mod versions;
mod watch;

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;
use typecore_lang::QueryError;
use typeslides_doc::{DECK_TYPES, ENTRY, deck_types, read_folder};
use typeslides_doc::{read_deck_path, write_deck_path};
use typeslides_lang::new_deck;

use crate::args::{Args, print_json, usage};

pub const USAGE: &str = "\
typeslides - TypeSlides command-line tool

USAGE
    typeslides <COMMAND>
    typeslides <COMMAND> --help

COMMANDS
    new <deck-folder> [--lang <tag>]
               Start a deck in an empty or missing folder: the master every catalog
               example and slide pattern is built with (its slide layouts named after
               their type), the cover pattern as its one slide, deck.tsx, and a
               .gitignore of what typeslides keeps in the folder between runs. --lang declares
               the language of the deck's text (ko-KR, en-US), the language its
               elements' default names are written in; without it the deck declares none
    export <deck-folder> <out.pptx | folder> [--variant <axis>=<option>,...]
           [--all-variants] [--embed-fonts used|all] [--saved-at <time>]
               Write the deck whose entry is <deck-folder>/deck.tsx as a PPTX.
               Text is measured in the app font set in $TYPECORE_FONTS
               (TypeCORE's scripts/fetch-fonts.py fetches it), or by estimate without it. An error
               refuses the deck; warnings and information go to stderr. --variant
               builds the document variant the options name (size=a4,language=en),
               --all-variants every combination, the defaults included, into the
               folder; a folder takes <deck> (<option label> · ...).pptx.
               --embed-fonts embeds the faces the text uses, only the characters it
               uses or every character (the deck config's embedFonts otherwise); a
               face its licence refuses, or no font holds, is a warning. The
               file says when it was saved: the time of the run, so two runs write
               different bytes, or the one --saved-at gives, in UTC to the second
               (2026-01-02T03:04:05Z) and in no other form, with which the same deck
               always gives the same file
    import <in.pptx> <deck-folder> [--literal | --strict | --applied] [--template]
           [--settings <file.json>] [--drop-proofing] [--theme-colours]
           [--merge-cards] [--drop-names]
               Write a PPTX as a deck folder: TSX sources and the files they refer to,
               restructured into library components, conveniences and unit strings
               where the rebuilt package is the same once shape numbers are renumbered.
               --strict keeps the package byte-identical, --applied also leaves out
               paragraph and run values a slide's text inherits the same, keeping
               every element's applied values, --literal writes basic
               components only, --template writes the theme, masters and slide
               layouts without slides. The normalisation flags change the deck on
               purpose: proofing state and language, hex colors equal to a theme slot,
               text boxes over a card, the names --settings dropNames matches. The
               settings file also takes generatedNames, residueRatio, repeat and formRepeat. The
               report per rewrite, values outside their simple types (value-range) and
               chart formulas outside their workbooks (chart-range-outside) go to stderr
    render <deck-folder | in.pptx> --out <folder> --format png|svg|pdf [--scale <n>]
           [--notes page|text] [--ui-language en|ko] [--linked-files]
           [--grayscale | --black-and-white] [--slide <key>]...
           [--at <slide> <step> <ms> [--trigger <sequence> <click> <ms>]...]...
           [--transition <slide> <ms>]...
               Draw every slide, or the slides --slide names by key, into
               <folder>/slide-<n>.<format>, <n> the slide's place in the deck, at the
               slide's size (PNG pixels: the slide's px times --scale, 1 by default).
               Text is drawn in the app font set in $TYPECORE_FONTS, and not at all
               without it.
               A picture linking its file is drawn from that file only with
               --linked-files, which reads a target relative to the deck's folder or an
               absolute path (never a share, a device or a web address); without it every
               link draws as one reaching no file, since a deck could name any file.
               With --grayscale, each element is drawn as its black-and-white mode
               (bwMode) asks, as PowerPoint prints in grayscale; the background white.
               With --black-and-white, it is drawn as PowerPoint prints in pure black
               and white.
               With --notes page, draw each slide's notes page as PowerPoint prints
               it instead, and with --notes text its notes as pages of text alone,
               into <folder>/notes-<n>-<page>.<format>. --ui-language (en by default)
               names what the renderer writes itself, such as a chart's display-unit
               label, in that language.
               --at draws the slide show instead: <slide> (its key, or its place from
               1) at <step> (0 is what plays when the slide starts, k the k-th click),
               <ms> into the step, into <folder>/slide-<n>-step-<step>-<ms>ms.<format>.
               Each --trigger after an --at adds a trigger sequence played at that
               position, in the order started: <sequence> (from 0, in the slide's
               order), <click> (from 0) and <ms> into that click; the file name gains
               -trigger-<sequence>-<click>-<ms>ms for each.
               --transition draws the change into <slide> from the slide before it,
               <ms> into the slide's transition, into <folder>/transition-<n>-<ms>ms.<format>.
               They repeat, take their operands as one comma-joined argument too
               (--at 2,1,500), and cannot be combined with --notes or --slide
    types <deck-folder> [--json]
               Build the deck and write <deck-folder>/.typeslides/deck.d.ts, which
               narrows Slide.layout to its slide layout ids and SchemeColor to the
               colors its themes define; commit it beside the deck
    check <deck-folder | in.pptx> [--fix] [--variant <axis>=<option>,...] [--json]
               Every diagnostic of the deck's build and review, or of the package as
               read (values outside their types, chart formulas outside their
               workbooks); exits 1 when one is an error. --fix (a deck folder only)
               first applies and writes each safe fix whose rebuilt deck changes only
               the fields its code declares. --variant checks the build of a
               document variant
    variants <deck-folder> [--json]
               The document variants' axes and options, and for each option its
               values and translations, the keys that find no literal, and the
               paragraphs untranslated or translated from a text that changed
    describe <deck-folder | in.pptx> [--at <locator>] [--json]
               The deck's slide size, themes, masters, slide layouts with their
               placeholders, and slides. A PPTX is read as the viewer reads one
    layout <deck-folder | in.pptx> [--slide <key>]... [--at <locator>] [--json]
               Where the layout put each element, its lines and overflow, in the
               deck's authoring unit. --slide reports the named slides alone: the
               deck is still built whole, and only their text is measured where the
               deck config keeps no review finding.
               --at reports the slide or element a locator names, the line the viewer's
               「Copy Element Location」 and 「Copy Slide Location」 copy:
               slides/summary.tsx:7#summary/points  (slide 7, element 2, @85525e49a235)
               or, from a PPTX, deck.pptx#sld262/sp7 \"Title 1\"  (slide 7, @85525e49a235);
               quote it whole. It answers the slide and element found, which field found
               each, its layout (or with describe its slide), its text and the locator as
               the deck is now. A slide whose content changed since the locator was
               copied is a warning; a locator that matches nothing exits 1
    data <deck-folder> [<file> [--sheet <name>] [--range <range>] [--encoding <label>]]
         [--json]
               The data files the deck reads, each with its format, status and sheets,
               and every read of it with its value and the elements that show it; with
               <file>, the cells of one sheet (the first by default) within --range, for
               picking the cells a deck reads
    diff <deck-a> <deck-b | file.pptx> [--json]
               The element difference from one deck to another: per slide (by key) the
               elements added, removed, moved and changed (by key, else by creation
               ID), each changed field with its two values and where the second deck's
               value was written. With a PPTX that came back from PowerPoint after
               <deck-a> was exported: the edits that write what PowerPoint changed into
               <deck-a>'s sources, and the changes no literal holds, with why
    suggest <deck> [--settings <file>] [--json]
               The cleanup items of the deck's imported modules, to apply or skip: element
               forms as components, near runs as one Box, hex colors as theme slots,
               inherited values and the spell-check state taken out; each with its edits,
               its equality and how far it moves an element. --settings reads the import
               settings' layoutTolerance (0.1cm by default)
    children <component> [--json]
               The components and text a component takes as children
    catalog search <words>... [--all] [--limit <n>] [--json]
    catalog show <component> [--page <n>] [--json]
    catalog patterns [<words>...] [--intent <intent>] [--deck <deck-folder>] [--limit <n>] [--json]
    catalog file [<path>] [--json]
               Components by what they are for (the authoring tier, or every tier
               with --all), one component's card (page 1, then the entries it
               folds, each page at most 2,000 characters), slide patterns (with
               --deck, each on the deck's slide layout with what its slots take
               there), and a
               file the catalog names by its path: catalog/guide.md (the authoring
               guide, read first), a pattern's module and schema, a card's example,
               catalog/plan.schema.json, catalog/glossary.schema.json,
               catalog/responses/<answer>.schema.json;
               without <path>, every path
    edit <deck-folder> --edits <file.json | -> [--json]
               Apply source edits or edits by element and prop, and keep them only
               when the rebuilt deck has no error it did not have and changes only
               what the request's expect allows; then apply the safe fixes of what
               they brought in. Exits 1 when they are refused
    edit <deck-folder> --element <path> --design <design> [--json]
               Swap the design of the library call at the element path through
               the same check; the content the new design does not draw stays in
               the source
    edit <deck-folder> --element <path> --hidden [--json]
               The roles and items the call's design does not draw, and the
               designs that draw them
    edit <deck-folder> --element <path> --component <component> [--design <design>]
         [--json]
               Make the library call at the element path a call of another component
               its contract declares a role mapping to (a chart kind change), through
               the same check; the target's design is written, its default without
               --design
    edit <deck-folder> --element <slide-path> --layout <id> [--plan]
         [--choices <file.json | ->] [--json]
               Change the slide's layout through the same check. Each placeholder
               pairs with the new layout's of its idx that takes its content, else with
               one of its type, else with one that takes its content; one left without
               a pair keeps its position as a frame unless --choices gives it another
               treatment (a move, or its text to the notes). --plan prints the pairs
               and treatments and edits nothing
    check-designs <package-folder> [--json]
               Read a library package (contract and design files, screen text) the way
               the generate step of packages/library does and report each check it
               fails without writing anything: a screen text that does not match the
               package's records is a library-text-missing warning, any other failure
               library-invalid. Exits 1 when an error is found
    upgrade-components <deck-folder> [--component <name>] [--check] [--json]
               Move the deck to the newest version of each library component it calls
               that has one: the edits pin the component's contract and the designs
               its calls name, rename the props and map the values the versions
               changed in every call, and list the props a version dropped, which stay
               where they are for you to fix. They are kept through the same check as
               edit. With --check nothing is written and it exits 1 when an update is
               waiting
    kit check <kit-folder> [--ui-language en|ko] [--json]
               Check a kit folder as an app installs it, writing nothing: its records
               (kit-invalid), each design's conformance on a scratch deck of the kit's
               master, and its screen text (library-text-missing warnings). Exits 1 when
               the kit does not install or a design fails
    kit apply <deck-folder> (<kit-folder> | --none) [--master <key>] [--check]
              [--ui-language en|ko] [--json]
               Apply a kit, or no kit, to the deck as one edit through the same check as
               edit: the kit copied into kits/<kit>/, its master placed, every slide moved
               to its slide layout with the same placeholder set and every call given the
               kit design that replaces its design. With --check the plan is printed and
               nothing is written. `typeslides kit apply --help` prints the options in
               --ui-language
    kit list <kits-folder> [--ui-language en|ko]
               Write the kits.json of a folder of kit folders, with the size and the
               SHA-256 of each file: an app gets the kits from the address the folder is
               served at over https
    batch <deck-folder> [--check] [--rows <from>-<to>] [--only <key>...]
          [--existing overwrite|skip] [--out <folder>] [--include-held <key>...]
          [--ui-language en|ko]
               Make one deck file for each row of a data file by setting the deck's
               document variables to the row's values (<deck-folder>/.typeslides/
               batch.json holds the settings). Every row is checked first; a row with an
               error or a held row (overflow, overlap, off the slide, missing translation)
               is not written. Exits 1 when a row is not made. `typeslides batch --help`
               prints the options in --ui-language
    migrate-designs <deck-folder> [--check] [--ui-language en|ko] [--json]
               Write every alias tag (ChevronSteps) as its component's tag and design
               (<ProcessSteps design=\"chevron\">) through the edit check, importing the
               component and taking the alias out of the imports that no longer name it.
               --check lists the calls and writes nothing. `typeslides migrate-designs --help`
               prints the options in --ui-language
    paginate <deck-folder> [--max-rounds <n>] [--full] [--ui-language en|ko] [--json]
               Flow each manuscript <deck-folder>/.typeslides/paginate.json names across
               the deck's page slides <id>-1, <id>-2, ...: build, measure each page's
               text box and move the page breaks until every page fits and every page
               but the last is full, then write the pages module the deck maps to slides.
               A converged plan is cached under .typeslides/paginate/, keyed by the
               deck's files, the settings, the fonts and the version; a run that stops
               at the round limit writes neither, names the pages left unsettled and
               exits 1. --full paginates again without reading the cache.
               `typeslides paginate --help` prints the options in --ui-language
    watch <deck-folder> [--serve [--idle <seconds>]]
               Answer queries over the deck, one a line on standard input (layout
               [--slide <key>]..., layout --at <locator>, describe [--at <locator>],
               check; --at takes the rest of the line), each as one line of JSON on
               standard output. Each query reads the folder again and builds and
               measures again only what the files changed since the last reach.
               paginate [--max-rounds <n>] [--full] flows the manuscripts as
               typeslides paginate does. --serve answers over a socket in
               .typeslides/watch/ that only its owner can open, one query at a
               time in the order they arrive, until stop or --idle <seconds>
               (default 900) pass without one; it keeps the measurements on exit
    query <deck-folder> '<query>'
               The answer of the watch serving the deck (typeslides watch --serve), or of
               a watch made for this one query when none does; exits 1 when the
               answer is an error
    lsp        Run the language server over standard input and output. It works
               beside tsserver: children a position takes, values the deck gives a
               prop, the build's diagnostics and fixes, the box and lines of each
               element, definitions and renames of slide layout ids and keys
               ($TYPECORE_FONTS measures the text)
    version    Print the version
    help       Print this message; with --help, a command prints its part of it

With --json a command prints its answer as JSON on stdout (the schemas are under
@typeslides/components/catalog/responses) and everything else on stderr.

With --system-fonts, anywhere among the arguments, text is also measured and drawn in the
fonts installed on this machine: a family the deck names that its own fonts lack is looked
for there before the app font set, and export and render warn which slides took one. Off by
default, so a command's results are the same on every machine.
";

/// `typeslides new <deck-folder> [--lang <tag>]`: writes a new deck into a folder that is missing or
/// empty, declaring the language `--lang` names.
fn new(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &["--lang"], &[]) {
        Ok(a) => a,
        Err(e) => return usage("new", &e),
    };
    let [folder] = args.words.as_slice() else {
        return usage("new", "needs <deck-folder>");
    };
    let folder = Path::new(folder);
    if std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some()) {
        eprintln!("typeslides new: {} is not empty", folder.display());
        return ExitCode::FAILURE;
    }
    let files = match new_deck(args.value("--lang")) {
        Ok(f) => f,
        Err(e @ QueryError::LanguageTag { .. }) => return usage("new", &e.to_string()),
        Err(e) => {
            eprintln!("typeslides new: {e}");
            return ExitCode::FAILURE;
        }
    };
    for (path, bytes) in &files {
        let target = folder.join(path);
        let written =
            std::fs::create_dir_all(folder).and_then(|()| write_deck_path(folder, path, bytes));
        if let Err(e) = written {
            eprintln!("typeslides new: cannot write {}: {e}", target.display());
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// What `typeslides types --json` prints: where the declarations went and whether they changed.
#[derive(Serialize)]
struct TypesWritten<'p> {
    path: &'p str,
    changed: bool,
}

/// `typeslides types <deck-folder> [--json]`.
fn types(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &[], &[]) {
        Ok(a) => a,
        Err(e) => return usage("types", &e),
    };
    let [folder] = args.words.as_slice() else {
        return usage("types", "needs <deck-folder>");
    };
    let files = match read_folder(Path::new(folder)) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("typeslides types: cannot read {folder}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let text = match deck_types(&files, ENTRY) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("typeslides types: {e}");
            return ExitCode::FAILURE;
        }
    };
    let target = Path::new(folder).join(DECK_TYPES);
    let changed = read_deck_path(Path::new(folder), DECK_TYPES)
        .ok()
        .as_deref()
        != Some(text.as_bytes());
    if let Err(e) = write_deck_path(Path::new(folder), DECK_TYPES, text.as_bytes()) {
        eprintln!("typeslides types: cannot write {}: {e}", target.display());
        return ExitCode::FAILURE;
    }
    if args.json
        && let Err(e) = print_json(&TypesWritten {
            path: DECK_TYPES,
            changed,
        })
    {
        eprintln!("typeslides types: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().collect();
    fonts::take_system_fonts(&mut args);
    let command = args.get(1).map(String::as_str);
    if help::asked(args.get(2..).unwrap_or_default())
        && let Some(text) = command.and_then(help::of_command)
    {
        say!("{text}");
        return ExitCode::SUCCESS;
    }
    match command {
        Some("new") => new(&args[2..]),
        Some("import") => import::import(&args[2..]),
        Some("export") => variants::export(&args[2..]),
        Some("variants") => variants::variants(&args[2..]),
        Some("render") => render::render(&args[2..]),
        Some("types") => types(&args[2..]),
        Some("check") => check::run(&args[2..]),
        Some("edit") => edit::edit(&args[2..]),
        Some("check-designs") => versions::check_designs(&args[2..]),
        Some("upgrade-components") => versions::upgrade(&args[2..]),
        Some("kit") => kit::run(&args[2..]),
        Some("describe") => deck::describe(&args[2..]),
        Some("layout") => deck::layout(&args[2..]),
        Some("children") => catalog::children(&args[2..]),
        Some("data") => data::data(&args[2..]),
        Some("diff") => diff::diff(&args[2..]),
        Some("suggest") => suggest::suggest(&args[2..]),
        Some("catalog") => catalog::catalog(&args[2..]),
        Some("batch") => batch::run(&args[2..]),
        Some("migrate-designs") => migrate::run(&args[2..]),
        Some("paginate") => paginate::run(&args[2..]),
        Some("lsp") => lsp::lsp(&args[2..]),
        Some("watch") => watch::watch(&args[2..]),
        Some("query") => watch::query(&args[2..]),
        Some("version" | "--version" | "-V") => {
            say!("typeslides {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("help" | "--help" | "-h") | None => {
            say!("{}", USAGE.trim_end_matches('\n'));
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("typeslides: unknown command `{other}`\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
