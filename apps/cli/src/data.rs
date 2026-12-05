//! `typeslides data`: the data files a deck reads with their reads and values, and the cells of one
//! sheet for picking the cells to read.

use std::process::ExitCode;
use typeslides_lang::SLIDES_LANG;

use typecore_lang::{DataGrid, DataSources, data_read, data_sources};
use typeslides_doc::{DataStatus, ENTRY, evaluate};

use crate::args::{Args, deck, print_json, usage};

fn sources_text(sources: &DataSources) {
    for source in &sources.files {
        let f = &source.file;
        let status = match &f.status {
            DataStatus::Read => "read".to_string(),
            DataStatus::Missing => "missing".to_string(),
            DataStatus::Unreadable { message } => format!("unreadable: {message}"),
        };
        let kind = f.kind.as_deref().unwrap_or("?");
        if f.sheets.is_empty() {
            say!("{} {kind} {status}", f.path);
        } else {
            say!("{} {kind} {status}, sheets {}", f.path, f.sheets.join(", "));
        }
        for u in &source.uses {
            let at = u.read.at.as_deref().unwrap_or("?");
            let row = match (&u.read.column, u.read.row) {
                (Some(c), Some(r)) => format!(" row {r} column {c}"),
                _ => String::new(),
            };
            say!(
                "  {} {at}{row} = {} ({}:{}:{}){}",
                u.read.method,
                u.read.value,
                u.read.site.file,
                u.read.site.line,
                u.read.site.column,
                if u.elements.is_empty() {
                    String::new()
                } else {
                    format!(" at {}", u.elements.join(", "))
                }
            );
        }
    }
}

fn grid_text(grid: &DataGrid) {
    say!(
        "{} {} {}",
        grid.file,
        grid.sheet,
        grid.range.as_deref().unwrap_or("(no cells)")
    );
    for row in &grid.rows {
        let cells: Vec<String> = row
            .iter()
            .map(|v| match v {
                serde_json::Value::Null => String::new(),
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .collect();
        say!("{}", cells.join("\t"));
    }
}

/// `typeslides data <deck-folder> [<file> [--sheet <name>] [--range <range>] [--encoding <label>]]
/// [--json]`.
pub fn data(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &["--sheet", "--range", "--encoding"], &[]) {
        Ok(a) => a,
        Err(e) => return usage("data", &e),
    };
    let (folder, file) = match args.words.as_slice() {
        [folder] => (folder, None),
        [folder, file] => (folder, Some(file)),
        _ => return usage("data", "needs <deck-folder> and at most one <file>"),
    };
    let files = match deck("data", folder) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(file) = file else {
        // A deck whose data references do not resolve still evaluates, its reads as #REF!.
        let tree = evaluate(&files, ENTRY).ok().map(|e| e.root);
        let sources = data_sources(&SLIDES_LANG, &files, tree.as_ref());
        if args.json {
            if let Err(e) = print_json(&sources) {
                eprintln!("typeslides data: {e}");
                return ExitCode::FAILURE;
            }
        } else {
            sources_text(&sources);
        }
        return ExitCode::SUCCESS;
    };
    match data_read(
        &files,
        file,
        args.value("--sheet"),
        args.value("--range"),
        args.value("--encoding"),
    ) {
        Ok(grid) => {
            if args.json {
                if let Err(e) = print_json(&grid) {
                    eprintln!("typeslides data: {e}");
                    return ExitCode::FAILURE;
                }
            } else {
                grid_text(&grid);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if args.json {
                let _ = print_json(&e);
            }
            eprintln!("typeslides data: {e}");
            ExitCode::FAILURE
        }
    }
}
