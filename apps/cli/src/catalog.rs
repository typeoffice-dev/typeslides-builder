//! `typeslides catalog` and `typeslides children`: components and slide patterns found by what they are
//! for, a component's card, and the children a component takes.

use std::io::{ErrorKind, Write as _};
use std::process::ExitCode;

use serde::Serialize;
use serde_json::Value;
use typecore_lang::QueryError;
use typecore_lang::{allowed_children, get_component};
use typeslides_lang::{
    CatalogFile, catalog_file, catalog_paths, search_components, search_patterns,
    search_patterns_in,
};
use typeslides_registry::Registry;
use typeslides_registry::plan::{PatternIntent, Relation};

use crate::args::{Args, print_json, usage};
use crate::deck::files_and_context;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// How many hits a search prints where `--limit` does not say.
const DEFAULT_LIMIT: usize = 10;

fn limit(args: &Args) -> Result<usize, String> {
    args.value("--limit").map_or(Ok(DEFAULT_LIMIT), |v| {
        v.parse()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("--limit takes a number above zero, not `{v}`"))
    })
}

/// Prints `value` as JSON, or `text` of it; exits 1 on a query error.
fn answer<T: Serialize>(
    command: &str,
    json: bool,
    value: Result<T, QueryError>,
    text: impl FnOnce(&T),
) -> ExitCode {
    match value {
        Ok(v) if json => match print_json(&v) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("typeslides {command}: {e}");
                ExitCode::FAILURE
            }
        },
        Ok(v) => {
            text(&v);
            ExitCode::SUCCESS
        }
        Err(e) => {
            if json {
                let _ = print_json(&e);
            }
            eprintln!("typeslides {command}: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `typeslides catalog search <words>... [--relation <relation>] [--all] [--limit <n>] [--json]`,
/// `typeslides catalog show <component> [--page <n>] [--json]`,
/// `typeslides catalog patterns [<words>...] [--intent <intent>] [--deck <deck-folder>] [--limit <n>] [--json]`,
/// `typeslides catalog file [<path>] [--json]`.
pub fn catalog(args: &[String]) -> ExitCode {
    let args = match Args::parse(
        args,
        &["--limit", "--intent", "--page", "--relation", "--deck"],
        &["--all"],
    ) {
        Ok(a) => a,
        Err(e) => return usage("catalog", &e),
    };
    let limit = match limit(&args) {
        Ok(l) => l,
        Err(e) => return usage("catalog", &e),
    };
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    match args.words.split_first() {
        Some((what, words)) if what == "search" && !words.is_empty() => {
            let relation = match args.value("--relation").map(|r| {
                serde_json::from_value::<Relation>(Value::String(r.into()))
                    .map_err(|_| format!("unknown relation `{r}`"))
            }) {
                Some(Err(e)) => return usage("catalog", &e),
                Some(Ok(r)) => Some(r),
                None => None,
            };
            let hits = search_components(
                &registry,
                &words.join(" "),
                relation,
                args.has("--all"),
                limit,
            );
            answer("catalog", args.json, Ok(hits), |hits| {
                for h in hits {
                    say!("{} ({}, {}): {}", h.name, h.tier, h.category, h.summary);
                }
            })
        }
        Some((what, [name])) if what == "show" => {
            let page = match args.value("--page").map(str::parse::<usize>) {
                None => 1,
                Some(Ok(p)) => p,
                Some(Err(_)) => return usage("catalog", "--page takes a number from 1"),
            };
            answer(
                "catalog",
                args.json,
                get_component(&registry, name, page),
                |card| {
                    say!("{:#}", card.content);
                    say!("(page {} of {})", card.page, card.pages);
                },
            )
        }
        Some((what, words)) if what == "patterns" => {
            let intent = match args.value("--intent").map(|i| {
                serde_json::from_value::<PatternIntent>(Value::String(i.into()))
                    .map_err(|_| format!("unknown pattern intent `{i}`"))
            }) {
                Some(Err(e)) => return usage("catalog", &e),
                Some(Ok(i)) => Some(i),
                None => None,
            };
            let hits = match args.value("--deck") {
                Some(folder) => match files_and_context("catalog", folder, args.json) {
                    Ok((files, context)) => {
                        search_patterns_in(&context, &files, &words.join(" "), intent, limit)
                    }
                    Err(code) => return code,
                },
                None => search_patterns(&words.join(" "), intent, limit),
            };
            answer("catalog", args.json, Ok(hits), |hits| {
                for h in hits {
                    say!(
                        "{} (layout {}): {} [{}, {}]",
                        h.id,
                        h.layout,
                        h.summary,
                        h.example.as_deref().unwrap_or("deck pattern"),
                        h.schema.as_deref().unwrap_or("-")
                    );
                    if let Some(fit) = &h.deck {
                        let placed = fit.layout.layout.as_deref().unwrap_or("none");
                        say!("  on {placed}: {:?}", fit.layout.placement);
                        for s in &fit.slots {
                            say!(
                                "  {} ({}): {} x {}",
                                s.name,
                                s.placeholder.as_deref().unwrap_or("body area"),
                                s.items,
                                s.chars.map_or("-".to_string(), |c| c.to_string())
                            );
                        }
                    }
                }
            })
        }
        Some((what, [])) if what == "file" => {
            answer("catalog", args.json, Ok(catalog_paths()), |paths| {
                for p in paths {
                    say!("{p}");
                }
            })
        }
        Some((what, [path])) if what == "file" => file(path, args.json),
        _ => usage(
            "catalog",
            "needs search <words>..., show <component>, patterns [<words>...] or file [<path>]",
        ),
    }
}

/// The catalog file at `path` as it is on stdout, or as a [`CatalogFile`] with `--json`
/// where it is text.
fn file(path: &str, json: bool) -> ExitCode {
    let (path, bytes) = match catalog_file(path) {
        Ok(f) => f,
        Err(e) => return answer::<CatalogFile>("catalog", json, Err(e), |_| {}),
    };
    if !json {
        return match std::io::stdout().lock().write_all(bytes) {
            Ok(()) => ExitCode::SUCCESS,
            // The reader has gone, as `say` ends the process for it.
            Err(e) if e.kind() == ErrorKind::BrokenPipe => ExitCode::from(141),
            Err(e) => {
                eprintln!("typeslides catalog: {e}");
                ExitCode::FAILURE
            }
        };
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => answer(
            "catalog",
            true,
            Ok(CatalogFile {
                path: path.to_string(),
                text: text.to_string(),
            }),
            |_| {},
        ),
        Err(_) => {
            eprintln!("typeslides catalog: {path} is not text; read it without --json");
            ExitCode::FAILURE
        }
    }
}

/// `typeslides children <component> [--json]`.
pub fn children(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &[], &[]) {
        Ok(a) => a,
        Err(e) => return usage("children", &e),
    };
    let [name] = args.words.as_slice() else {
        return usage("children", "needs <component>");
    };
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    answer(
        "children",
        args.json,
        allowed_children(&registry, name),
        |allowed| {
            for c in &allowed.children {
                say!("{c}");
            }
            if allowed.text {
                say!("(text)");
            }
        },
    )
}
