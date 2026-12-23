//! A language client over the in-memory connection, for the protocol tests: a deck held in
//! memory under a root no file system has, and a client that sends requests and waits for
//! what the server sends back.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use serde_json::{Value, json};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::{DocumentFaces, face_parses};
use typecore_font::AppFonts;
use typecore_lsp::{Host, Options, RenderFormat};
use typeslides_doc::{DeckModel, read_folder, text_resolver_with};
use typeslides_lsp::serve;

/// The folder the tests' decks stand in: no file system has it, so only the host reads it.
pub const ROOT: &str = "/typeslides-lsp-test/deck";

/// How long a test waits for what the server must send before it fails. Sized for a
/// starved machine: a debug build of a small deck takes seconds under load.
const HANG: Duration = Duration::from_secs(300);

/// A deck held in memory.
pub struct Memory {
    pub files: Mutex<Files>,
    /// The app font set the server measures in; a render resolves the slide's text through it
    /// from the faces the server hands over.
    pub fonts: Option<Arc<AppFonts>>,
    /// The font files and embedded parts each render parsed, in request order.
    pub parses: Mutex<Vec<u64>>,
}

impl Host for Memory {
    fn document_root(&self, file: &Path) -> Option<PathBuf> {
        file.starts_with(ROOT).then(|| PathBuf::from(ROOT))
    }

    fn read_document(&self, _: &Path) -> io::Result<Files> {
        Ok(self.files.lock().map(|f| f.clone()).unwrap_or_default())
    }

    fn read_file(&self, _: &Path, path: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.files.lock().ok().and_then(|f| f.get(path).cloned()))
    }

    fn render(
        &self,
        built: &Built,
        files: &Files,
        faces: &mut DocumentFaces,
        slide: usize,
        format: RenderFormat,
        _: f64,
    ) -> Result<Vec<u8>, String> {
        let deck_model = DeckModel::of(built);
        if let Some(app) = &self.fonts {
            let before = face_parses();
            text_resolver_with(&deck_model.deck, files, app, faces).map_err(|e| e.to_string())?;
            self.parses
                .lock()
                .map_err(|e| e.to_string())?
                .push(face_parses() - before);
        }
        // What was asked for, so the test sees the request reached the build's slide.
        Ok(format!("{format:?} {}", deck_model.deck.slides[slide].key).into_bytes())
    }
}

pub fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

pub fn uri(path: &str) -> String {
    let mut out = String::from("file://");
    for b in format!("{ROOT}/{path}").bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(b));
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The protocol position of byte `offset` of `text`.
pub fn position(text: &str, offset: usize) -> Value {
    let before = &text[..offset];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    json!({ "line": line, "character": before[start..].encode_utf16().count() })
}

/// The byte offset of a protocol position in `text`.
pub fn offset(text: &str, position: &Value) -> usize {
    let line = position["line"].as_u64().unwrap() as usize;
    let character = position["character"].as_u64().unwrap() as usize;
    let start = text
        .match_indices('\n')
        .nth(line.wrapping_sub(1))
        .map_or(0, |(i, _)| if line == 0 { 0 } else { i + 1 });
    let mut units = character;
    for (i, c) in text[start..].char_indices() {
        if units == 0 {
            return start + i;
        }
        units -= c.len_utf16();
    }
    text.len()
}

pub struct Client {
    connection: Connection,
    server: Option<JoinHandle<()>>,
    next: i32,
    /// Every notification the server sent, in order.
    pub notifications: Vec<Notification>,
    /// The open documents' texts and versions.
    pub texts: BTreeMap<String, (String, i32)>,
    pub host: Arc<Memory>,
    /// The edit count the server's deck has reached, as the client counts its changes.
    pub generation: u64,
    /// The server's answer to `initialize`.
    pub initialized: Value,
}

impl Client {
    pub fn start(files: Files, initialization: Value) -> Client {
        Client::start_with(files, initialization, Options::default())
    }

    pub fn start_with(files: Files, initialization: Value, options: Options) -> Client {
        Client::start_in(files, initialization, options, None)
    }

    /// A client whose `initialize` names `locale`, the language the server's words are made in.
    pub fn start_in(
        files: Files,
        initialization: Value,
        options: Options,
        locale: Option<&str>,
    ) -> Client {
        let (server_side, client_side) = Connection::memory();
        let host = Arc::new(Memory {
            files: Mutex::new(files),
            fonts: options.fonts.clone(),
            parses: Mutex::new(Vec::new()),
        });
        let served = Arc::clone(&host);
        let server = thread::spawn(move || {
            serve(&server_side, served, options).expect("the server runs");
        });
        let mut client = Client {
            connection: client_side,
            server: Some(server),
            next: 0,
            notifications: Vec::new(),
            texts: BTreeMap::new(),
            host,
            generation: 0,
            initialized: Value::Null,
        };
        let init = client.request(
            "initialize",
            json!({
                "capabilities": {},
                "rootUri": uri(""),
                "initializationOptions": initialization,
                "locale": locale,
            }),
        );
        let init = init.expect("initialize answers");
        assert_eq!(init["capabilities"]["positionEncoding"], "utf-16");
        client.initialized = init;
        client.notify("initialized", json!({}));
        client
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.connection
            .sender
            .send(Message::Notification(Notification::new(
                method.to_string(),
                params,
            )))
            .expect("the server listens");
    }

    fn receive(&mut self, until: Instant) -> Message {
        let left = until.saturating_duration_since(Instant::now());
        self.connection
            .receiver
            .recv_timeout(left)
            .unwrap_or_else(|_| panic!("the server sent nothing for {HANG:?}"))
    }

    /// Sends a request and waits for its response, keeping the notifications that come
    /// before it.
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, (i32, String)> {
        self.next += 1;
        let id = RequestId::from(self.next);
        self.connection
            .sender
            .send(Message::Request(Request::new(
                id.clone(),
                method.to_string(),
                params,
            )))
            .expect("the server listens");
        let until = Instant::now() + HANG;
        loop {
            match self.receive(until) {
                Message::Response(Response {
                    id: rid,
                    response_result,
                }) if rid == id => {
                    return response_result.map_err(|e| (e.code, e.message));
                }
                Message::Notification(n) => self.notifications.push(n),
                _ => {}
            }
        }
    }

    /// Waits for a `typeslides/built` of at least `version`, the edit count of the last
    /// change made.
    pub fn built(&mut self) -> Value {
        let want = self.generation;
        let until = Instant::now() + HANG;
        let seen = |n: &Notification| {
            n.method == "typeslides/built" && n.params["version"].as_u64().unwrap() >= want
        };
        if let Some(n) = self.notifications.iter().rev().find(|n| seen(n)) {
            return n.params.clone();
        }
        loop {
            if let Message::Notification(n) = self.receive(until) {
                let done = seen(&n);
                let params = n.params.clone();
                self.notifications.push(n);
                if done {
                    return params;
                }
            }
        }
    }

    /// Waits for the next notification of `method`.
    pub fn next_notification(&mut self, method: &str) -> Value {
        let until = Instant::now() + HANG;
        loop {
            if let Message::Notification(n) = self.receive(until) {
                let done = n.method == method;
                let params = n.params.clone();
                self.notifications.push(n);
                if done {
                    return params;
                }
            }
        }
    }

    /// The last diagnostics published for a file.
    pub fn diagnostics(&self, path: &str) -> Vec<Value> {
        let uri = uri(path);
        self.notifications
            .iter()
            .rev()
            .find(|n| {
                n.method == "textDocument/publishDiagnostics" && n.params["uri"] == uri.as_str()
            })
            .and_then(|n| n.params["diagnostics"].as_array().cloned())
            .unwrap_or_default()
    }

    /// Opens a file of the deck with its text in the host.
    pub fn open(&mut self, path: &str) {
        if self.generation == 0 {
            // The first file the server sees reads the deck.
            self.generation = 1;
        }
        let text = String::from_utf8(self.host.files.lock().unwrap()[path].clone()).unwrap();
        self.notify(
            "textDocument/didOpen",
            json!({ "textDocument": {
                "uri": uri(path), "languageId": "typescriptreact", "version": 1, "text": text
            }}),
        );
        self.texts.insert(path.to_string(), (text, 1));
    }

    /// Replaces bytes `range` of an open file with `with`, as one incremental change.
    pub fn change(&mut self, path: &str, range: Range<usize>, with: &str) {
        let (text, version) = self.texts.get_mut(path).expect("the file is open");
        let start = position(text, range.start);
        let end = position(text, range.end);
        text.replace_range(range, with);
        *version += 1;
        let v = *version;
        self.generation += 1;
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri(path), "version": v },
                "contentChanges": [{ "range": { "start": start, "end": end }, "text": with }],
            }),
        );
    }

    pub fn text(&self, path: &str) -> &str {
        &self.texts[path].0
    }

    /// The protocol position of the first `needle` in an open file, plus `ahead` bytes.
    pub fn at(&self, path: &str, needle: &str, ahead: usize) -> Value {
        let text = self.text(path);
        let i = text
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} is not in {path}"));
        position(text, i + ahead)
    }

    pub fn shutdown(mut self) {
        self.request("shutdown", Value::Null)
            .expect("shutdown answers");
        self.notify("exit", Value::Null);
        if let Some(server) = self.server.take() {
            server.join().expect("the server stops");
        }
    }
}

pub fn uri_value(path: &str) -> lsp_types::Uri {
    lsp_types::Uri::from_str(&uri(path)).expect("a URI")
}
