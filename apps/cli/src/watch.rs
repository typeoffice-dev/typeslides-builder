//! `typeslides watch`: one process answering queries over a deck folder, each one after the last
//! through the session's incremental path ([`Analyser`]), so a query after an edit builds
//! and measures again only what the changed files reach.

use std::collections::BTreeSet;
use std::io::BufRead as _;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_lang::QueryError;
use typecore_lang::Wants;
use typeslides_doc::{DeckOrigin, ENTRY, VariantSelection, read_folder};
use typeslides_lang::{Analyser, located, read_locator, validated};

use crate::args::{Args, say, usage};
use crate::fonts::{app_fonts, fonts_dir};
use crate::measures::KeptMeasures;
use crate::paginate::{PaginateFailure, paginate_folder, read_settings};
use typeslides_lang::PAGINATE;

/// The deck folder a watch answers for, and what its last query read of it.
struct Watch {
    folder: String,
    fonts: Option<Arc<AppFonts>>,
    analyser: Analyser,
    /// The files the last query read; `None` before the first.
    files: Option<Files>,
}

impl Watch {
    /// The deck's files as they are now, and which of them changed since the last query.
    fn read(&mut self) -> Result<(Files, Changed), QueryError> {
        let files =
            read_folder(self.folder.as_ref()).map_err(|e| QueryError::DocumentUnreadable {
                message: format!("{}: {e}", self.folder),
            })?;
        let changed = match &self.files {
            None => Changed::All,
            Some(last) => Changed::Files(changed_paths(last, &files)),
        };
        Ok((files, changed))
    }

    /// The watch over the deck in `folder`, holding the measurements an earlier run kept, and
    /// those measurements' file.
    fn open(folder: &str, fonts: Option<Arc<AppFonts>>) -> (Watch, Option<KeptMeasures>) {
        let mut kept = KeptMeasures::open(folder, &VariantSelection::default());
        let mut analyser = Analyser::default();
        if let Some(kept) = kept.as_mut() {
            std::mem::swap(analyser.texts(), &mut kept.texts);
        }
        let watch = Watch {
            folder: folder.to_string(),
            fonts,
            analyser,
            files: None,
        };
        (watch, kept)
    }

    /// Keeps the measurements the watch made in `kept`'s file.
    fn close(mut self, kept: Option<KeptMeasures>) {
        if let Some(mut kept) = kept {
            std::mem::swap(self.analyser.texts(), &mut kept.texts);
            kept.keep("watch");
        }
    }

    /// The answer to the query `line`, as one line of JSON.
    fn answer(&mut self, line: &str) -> String {
        self.answered(line).0
    }

    /// The answer to the query `line`, as one line of JSON, and whether it is an answer
    /// rather than an error.
    fn answered(&mut self, line: &str) -> (String, bool) {
        // A locator holds spaces of its own: `--at` takes the rest of the line.
        let (line, at) = match line.split_once(" --at ") {
            Some((head, locator)) => (head, Some(locator.trim())),
            None => (line, None),
        };
        let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        let answer = match words.split_first() {
            Some((query, rest)) => self.query(query, rest, at),
            None => Err(QueryError::QueryInvalid {
                message: "an empty line".to_string(),
            }),
        };
        match answer {
            Ok(value) => (value.to_string(), true),
            Err(e) => (json(&e).to_string(), false),
        }
    }

    /// `paginate [--max-rounds <n>] [--full]`: the deck's manuscripts flowed across its page
    /// slides as `typeslides paginate` flows them, the modules written into the folder; the next query
    /// reads them as changed files.
    fn paginate(
        &mut self,
        rest: &[String],
        at: Option<&str>,
    ) -> Result<serde_json::Value, QueryError> {
        let invalid = |message: String| QueryError::QueryInvalid { message };
        let args = Args::parse(rest, &["--max-rounds"], &["--full"]).map_err(invalid)?;
        if !args.words.is_empty() || at.is_some() {
            return Err(invalid(
                "paginate takes only --max-rounds and --full".to_string(),
            ));
        }
        let folder = self.folder.clone();
        let root = Path::new(&folder);
        let mut settings = read_settings(root).map_err(|e| QueryError::DocumentUnreadable {
            message: format!("{PAGINATE}: {e}"),
        })?;
        if let Some(rounds) = args.value("--max-rounds") {
            settings.max_rounds =
                rounds
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or_else(|| {
                        invalid(format!(
                            "--max-rounds takes a whole number above 0, not {rounds:?}"
                        ))
                    })?;
        }
        let (mut files, _) = self.read()?;
        match paginate_folder(
            root,
            &mut files,
            self.fonts.as_ref(),
            &settings,
            args.has("--full"),
            None,
        ) {
            Ok((report, cache_failed)) => {
                if let Some(e) = cache_failed {
                    eprintln!("typeslides watch: the converged plans are not kept: {e}");
                }
                Ok(json(&report))
            }
            Err(PaginateFailure::Query(e)) => Err(e),
            Err(PaginateFailure::Settings(reason)) => Err(invalid(format!("{PAGINATE}: {reason}"))),
            Err(PaginateFailure::Plain(message)) => Err(QueryError::Edit { message }),
        }
    }

    fn query(
        &mut self,
        query: &str,
        rest: &[String],
        at: Option<&str>,
    ) -> Result<serde_json::Value, QueryError> {
        if query == "paginate" {
            return self.paginate(rest, at);
        }
        let invalid = |message: String| QueryError::QueryInvalid { message };
        let args = Args::parse(rest, &["--slide"], &[]).map_err(invalid)?;
        if !args.words.is_empty() {
            return Err(invalid(format!("{query} takes no words")));
        }
        let keys = args.values("--slide");
        if query != "layout" && !keys.is_empty() {
            return Err(invalid(format!("{query} takes no --slide")));
        }
        if at.is_some() && (query == "check" || !keys.is_empty()) {
            return Err(invalid(format!("{query} takes no --at here")));
        }
        let locator = at.map(read_locator).transpose()?;
        let wants = match query {
            "layout" => Wants {
                layout: true,
                ..Wants::default()
            },
            "describe" => Wants {
                context: true,
                ..Wants::default()
            },
            "check" => Wants::default(),
            _ => {
                return Err(invalid(format!(
                    "{query} is not layout, describe, check or paginate"
                )));
            }
        };
        let (files, changed) = self.read()?;
        let mut analysis =
            self.analyser
                .analyse(&changed, &files, ENTRY, self.fonts.as_ref(), wants);
        let not_built = |report| QueryError::NotBuilt {
            check: Box::new(report),
        };
        let found = match (&locator, analysis.run.built.as_ref()) {
            (Some(l), Some(built)) => Some(located(built, l, &DeckOrigin::Folder)),
            _ => None,
        };
        let answer = match (query, found) {
            (_, Some(Err(e))) => Err(e),
            ("layout", Some(Ok(found))) => match analysis.layout.take() {
                Some(report) => Ok(json(&found.with_layout(&report))),
                None => Err(not_built(analysis.run.report)),
            },
            ("describe", Some(Ok(found))) => match analysis.context.take() {
                Some(context) => Ok(json(&found.with_context(&context.slides))),
                None => Err(not_built(analysis.run.report)),
            },
            ("layout", _) => match analysis.layout.take() {
                Some(report) if keys.is_empty() => Ok(json(&report)),
                Some(report) => report.of_slides(&keys).map(|r| json(&r)),
                None => Err(not_built(analysis.run.report)),
            },
            ("describe", _) => match analysis.context.take() {
                Some(context) => Ok(json(&context)),
                None => Err(not_built(analysis.run.report)),
            },
            _ => Ok(json(&validated(&files, self.fonts.as_ref(), analysis.run))),
        };
        self.files = Some(files);
        answer
    }
}

/// `value` as JSON; every answer serializes, its types holding no map with keys that are not
/// strings.
fn json(value: &impl Serialize) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or_else(
        |e| serde_json::json!({ "kind": "query-invalid", "message": e.to_string() }),
    )
}

/// The paths whose content differs between `last` and `now`, those added and those removed.
fn changed_paths(last: &Files, now: &Files) -> BTreeSet<String> {
    let removed = last.keys().filter(|p| !now.contains_key(*p));
    let written = now
        .iter()
        .filter(|(p, bytes)| last.get(*p) != Some(bytes))
        .map(|(p, _)| p);
    removed.chain(written).cloned().collect()
}

/// `typeslides watch <deck-folder>`: reads one query a line from standard input (`layout [--slide
/// <key>]... | --at <locator>`, `describe [--at <locator>]` or `check`) and writes each answer as one line of JSON, the answer
/// the command gives with `--json`, or the error. Each query reads the folder again and
/// rebuilds through the files that changed since the last. Ends at the end of the input.
pub fn watch(args: &[String]) -> ExitCode {
    let args = match Args::parse(args, &["--idle"], &["--serve"]) {
        Ok(a) => a,
        Err(e) => return usage("watch", &e),
    };
    let [folder] = args.words.as_slice() else {
        return usage("watch", "needs <deck-folder>");
    };
    let idle = match args.value("--idle").map(str::parse::<u64>) {
        None => DEFAULT_IDLE,
        Some(Ok(seconds)) if seconds > 0 => Duration::from_secs(seconds),
        Some(_) => return usage("watch", "--idle takes a whole number of seconds above 0"),
    };
    let fonts = match app_fonts("watch") {
        Ok(fonts) => fonts,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    if args.has("--serve") {
        let _ = fonts_dir();
        return serve::serve(folder, fonts, idle);
    }
    // The measurements an earlier run kept, taken at the start and kept again once the input
    // ends; an edit writes nothing.
    let (mut watch, kept) = Watch::open(folder, fonts);
    for line in std::io::stdin().lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(e) => {
                eprintln!("typeslides watch: cannot read standard input: {e}");
                watch.close(kept);
                return ExitCode::FAILURE;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        say(format_args!("{}", watch.answer(&line)));
    }
    watch.close(kept);
    ExitCode::SUCCESS
}

/// How long a served watch waits for a query before it stops.
const DEFAULT_IDLE: Duration = Duration::from_secs(15 * 60);

/// `typeslides query <deck-folder> "<query>"`: the answer of the watch serving the deck, or, where
/// none does, of a watch made for this one query; exits 1 when the answer is an error.
pub fn query(args: &[String]) -> ExitCode {
    let [folder, line] = args else {
        return usage("query", "needs <deck-folder> and one query in quotes");
    };
    // The folder by its whole path: asking the served watch stands this process in the deck's
    // dot folder.
    let folder = match Path::new(folder).canonicalize() {
        Ok(path) => path.to_string_lossy().into_owned(),
        Err(e) => {
            eprintln!("typeslides query: cannot read {folder}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let folder = folder.as_str();
    // Resolved now, before the process stands elsewhere.
    let _ = fonts_dir();
    match serve::ask(folder, line) {
        Some(Ok((answer, ok))) => finish_query(&answer, ok),
        Some(Err(e)) => {
            eprintln!("typeslides query: the watch serving {folder} did not answer: {e}");
            ExitCode::FAILURE
        }
        None => {
            if line.trim() == serve::STOP {
                eprintln!("typeslides query: no watch serves {folder}");
                return ExitCode::FAILURE;
            }
            let fonts = match app_fonts("query") {
                Ok(fonts) => fonts,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            };
            let (mut watch, kept) = Watch::open(folder, fonts);
            let (answer, ok) = watch.answered(line);
            watch.close(kept);
            finish_query(&answer, ok)
        }
    }
}

fn finish_query(answer: &str, ok: bool) -> ExitCode {
    say(format_args!("{answer}"));
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The served watch: one process per deck answering queries over a socket in the deck's
/// `.typeslides/watch/` folder, which only its owner may open.
#[cfg(unix)]
mod serve {
    use std::io::{self, BufRead as _, BufReader, Write as _};
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use typecore_font::AppFonts;

    use super::Watch;

    /// The query that stops a served watch.
    pub const STOP: &str = "stop";

    /// The socket's folder in the deck's dot folder, and the socket in it, by the paths the
    /// process uses once it stands in the dot folder: a socket's path is limited to about a
    /// hundred bytes, which a deck's own path can exceed.
    const FOLDER: &str = "watch";
    const SOCKET: &str = "watch/socket";

    /// How long between looks for a query while none waits.
    const POLL: Duration = Duration::from_millis(25);

    /// The deck folder `folder` with its links resolved, and its dot folder, made where
    /// missing; refused when the dot folder is a link or leads outside the deck.
    fn dot_folder(folder: &str) -> io::Result<(PathBuf, PathBuf)> {
        let root = Path::new(folder).canonicalize()?;
        // Serving is a writing open: an earlier dot folder moves to its name first.
        typeslides_doc::DECK_FOLDER.move_earlier(&root)?;
        let dot = root.join(typeslides_doc::DECK_FOLDER.name);
        std::fs::create_dir_all(&dot)?;
        let meta = std::fs::symlink_metadata(&dot)?;
        if meta.file_type().is_symlink() || !dot.canonicalize()?.starts_with(&root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} leads outside the deck folder", dot.display()),
            ));
        }
        Ok((root, dot))
    }

    /// The answer of the watch serving the deck in `folder` to `line`, and whether it is an
    /// answer rather than an error; `None` where no watch serves it.
    pub fn ask(folder: &str, line: &str) -> Option<io::Result<(String, bool)>> {
        let (_, dot) = dot_folder(folder).ok()?;
        std::env::set_current_dir(&dot).ok()?;
        let stream = UnixStream::connect(SOCKET).ok()?;
        Some(exchange(stream, line))
    }

    fn exchange(mut stream: UnixStream, line: &str) -> io::Result<(String, bool)> {
        writeln!(stream, "{}", line.replace('\n', " "))?;
        stream.flush()?;
        let mut answer = String::new();
        BufReader::new(stream).read_line(&mut answer)?;
        let (kind, json) = answer
            .trim_end()
            .split_once('\t')
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no answer"))?;
        Ok((json.to_string(), kind == "ok"))
    }

    /// Serves the deck in `folder` until a client asks [`STOP`] or no query arrives for
    /// `idle`, then keeps the measurements and removes the socket.
    pub fn serve(folder: &str, fonts: Option<Arc<AppFonts>>, idle: Duration) -> ExitCode {
        let (root, dot) = match dot_folder(folder) {
            Ok(found) => found,
            Err(e) => {
                eprintln!("typeslides watch: {folder}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let listener = match bind(&dot) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("typeslides watch: {folder}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let (mut watch, kept) = Watch::open(&root.to_string_lossy(), fonts);
        let mut last = Instant::now();
        let outcome = loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    match answer(&mut watch, stream) {
                        Ok(true) => break Ok(()),
                        Ok(false) => {}
                        // A client that went away takes nothing with it.
                        Err(e) => eprintln!("typeslides watch: a client: {e}"),
                    }
                    last = Instant::now();
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if last.elapsed() >= idle {
                        break Ok(());
                    }
                    std::thread::sleep(POLL);
                }
                Err(e) => break Err(e),
            }
        };
        let _ = std::fs::remove_file(SOCKET);
        watch.close(kept);
        match outcome {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("typeslides watch: {folder}: {e}");
                ExitCode::FAILURE
            }
        }
    }

    /// The socket in the owner-only folder of `dot`, standing in `dot`; refused while another
    /// watch serves the deck, and taking the place of a socket nobody serves.
    fn bind(dot: &Path) -> io::Result<UnixListener> {
        std::env::set_current_dir(dot)?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(FOLDER)?;
        if std::fs::symlink_metadata(FOLDER)?.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(".typeslides/{FOLDER} is a link"),
            ));
        }
        std::fs::set_permissions(FOLDER, std::fs::Permissions::from_mode(0o700))?;
        if Path::new(SOCKET).exists() {
            if UnixStream::connect(SOCKET).is_ok() {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    "another watch serves this deck",
                ));
            }
            std::fs::remove_file(SOCKET)?;
        }
        let listener = UnixListener::bind(SOCKET)?;
        std::fs::set_permissions(SOCKET, std::fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        Ok(listener)
    }

    /// Answers the one query `stream` sends; `true` when it asks the watch to stop.
    fn answer(watch: &mut Watch, stream: UnixStream) -> io::Result<bool> {
        stream.set_nonblocking(false)?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let mut stream = reader.into_inner();
        if line.trim() == STOP {
            writeln!(stream, "ok\t{{\"stopped\":true}}")?;
            return Ok(true);
        }
        let (answer, ok) = watch.answered(line.trim());
        writeln!(stream, "{}\t{answer}", if ok { "ok" } else { "error" })?;
        Ok(false)
    }
}

/// Where sockets are not available every query is answered by a watch made for it.
#[cfg(not(unix))]
mod serve {
    use std::io;
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::time::Duration;

    use typecore_font::AppFonts;

    pub const STOP: &str = "stop";

    pub fn ask(_folder: &str, _line: &str) -> Option<io::Result<(String, bool)>> {
        None
    }

    pub fn serve(folder: &str, _fonts: Option<Arc<AppFonts>>, _idle: Duration) -> ExitCode {
        eprintln!(
            "typeslides watch: {folder}: --serve needs local sockets, which this system lacks"
        );
        ExitCode::FAILURE
    }
}
