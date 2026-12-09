//! The local `PowerPoint` for macOS, driven through `AppleScript` to save a deck as PDF.
//!
//! `PowerPoint` is sandboxed: opening or saving a path outside its container raises a file
//! access dialog. So the deck is copied into a job folder under the container
//! ([`CONTAINER_FOLDER`]), the PDF is saved there, and the caller moves it out. The save
//! target is passed as a `POSIX file`: given a string, `save … as save as PDF` exits 0 and
//! writes nothing. Paths reach the script as `osascript` arguments, never spliced into its
//! text.
//!
//! Another run may use the same `PowerPoint`, so a deck's exports run as one session under
//! the machine-wide lock ([`lock_path`]): the binary runs itself as `reference export`
//! under `lockf`. A session only ever closes the presentation it opened, by name and
//! without saving. It never quits `PowerPoint` and never touches another open
//! presentation, which is where this port departs from `TypeSlides` 1's, which quit
//! `PowerPoint` after any failure and refused to start beside a foreign presentation.

use std::ffi::OsStr;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The folder jobs are made in, relative to the home directory: inside `PowerPoint`'s
/// sandbox container, so nothing it opens or saves there asks for access.
pub const CONTAINER_FOLDER: &str =
    "Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint";
/// The lock every run holds while it drives `PowerPoint`, unless `TYPESLIDES_POWERPOINT_LOCK`
/// names another.
pub const DEFAULT_LOCK: &str = "/tmp/typeoffice-powerpoint.lock";
/// How long one export may take before it is abandoned.
pub const EXPORT_TIMEOUT: Duration = Duration::from_mins(2);
/// How long closing a presentation by name may take.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(20);

/// The export script. Arguments: the deck, the PDF and the job folder's name.
///
/// The presentation saved is the open one whose full name holds this job's folder, never
/// `active presentation`: `open` can return without opening anything (a dialog answered
/// with cancel), and a person's own presentation can stay in front of the one opened.
/// The `AppleEvent` timeout is longer than [`EXPORT_TIMEOUT`] so the driver decides when
/// an export has taken too long.
const EXPORT_SCRIPT: &str = r#"
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set pdfFile to POSIX file (item 2 of argv)
	set jobName to item 3 of argv
	with timeout of 3600 seconds
		tell application "Microsoft PowerPoint"
			open deckFile
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then set p to presentation (item i of names as text)
			end repeat
			if p is missing value then error "the deck did not open" number 1001
			save p in pdfFile as save as PDF
			if (full name of p) does not contain jobName then error "the presentation saved is no longer this job's" number 1002
			close p saving no
			return "saved"
		end tell
	end timeout
end run
"#;

/// Closes every presentation with the given name without saving.
const CLOSE_SCRIPT: &str = r#"
on run argv
	tell application "Microsoft PowerPoint"
		with timeout of 15 seconds
			close (every presentation whose name is (item 1 of argv)) saving no
		end timeout
	end tell
end run
"#;

/// How long a `PowerPoint` started for a session may take to answer.
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(90);

/// Prints `true` when `PowerPoint` is running. Asking whether an application is running
/// does not start it.
const RUNNING_SCRIPT: &str = r#"return application "Microsoft PowerPoint" is running"#;

/// Prints `PowerPoint`'s version once it answers, and fails while it is not running, so
/// the check never starts it.
const READY_SCRIPT: &str = r#"
if application "Microsoft PowerPoint" is running then
	tell application "Microsoft PowerPoint" to return version
end if
error "PowerPoint is not running" number 1
"#;

/// Every dialog window `PowerPoint` lists to accessibility, one per line as
/// `<title>\t<buttons>\t<text>`; [`prompt_text`] reads it. An empty document frame is not a
/// dialog: untitled (no name, or an empty one) and text-less, with its three window buttons and
/// the ribbon's tab group and the toolbar among its children, it is the window a hidden
/// `PowerPoint` leaves with no presentation in it, which it lists as an `AXDialog`
/// ([`close_empty_windows`] closes it). The repair prompt drawn inside a document window exposes
/// no button, so it is never taken for a frame.
const DIALOG_SCRIPT: &str = r#"
set found to ""
tell application "System Events" to tell process "Microsoft PowerPoint"
	repeat with w in windows
		try
			set frame to false
			set title to name of w
			if (title is missing value or (title as text) is "") and ((value of every static text of w) as text) is "" and (count of buttons of w) is greater than or equal to 3 then
				if (count of (UI elements of w whose role is "AXTabGroup")) > 0 and (count of (UI elements of w whose role is "AXToolbar")) > 0 then set frame to true
			end if
			if subrole of w is "AXDialog" and not frame then
				set found to found & (name of w as text) & tab & (count of buttons of w) & tab & ((value of every static text of w) as text) & linefeed
			end if
		end try
	end repeat
end tell
return found
"#;

/// Why `PowerPoint` is modal with no dialog window listed, or nothing; shared with the open
/// probe.
const HIDDEN_MODAL_SCRIPT: &str = include_str!("../../powerpoint-probes/hidden-modal.applescript");

/// Cancels `PowerPoint`'s open dialog, the in-window repair prompt included; shared with the
/// open probe.
const CANCEL_SCRIPT: &str = include_str!("../../powerpoint-probes/cancel-dialog.applescript");

/// Why a deck could not be exported.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// A file could not be copied, moved or made.
    #[error("{path}: {source}")]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
    /// `osascript`, `open` or `lockf` could not be started.
    #[error("{program}: {source}")]
    Spawn {
        /// The program.
        program: &'static str,
        /// Why it did not start.
        source: io::Error,
    },
    /// The export did not finish within [`EXPORT_TIMEOUT`].
    #[error("the export took longer than {}s", EXPORT_TIMEOUT.as_secs())]
    TimedOut,
    /// `PowerPoint` stopped at a dialog. `cleared` says whether it was cancelled; one left
    /// open makes every later open fail, so the run stops when it was not.
    #[error("PowerPoint stopped at a dialog: {text}")]
    Dialog {
        /// The dialog's text, or `EMBEDDED`.
        text: String,
        /// Whether the dialog is gone.
        cleared: bool,
    },
    /// A dialog was already up before the deck was opened: left by an earlier open or by
    /// somebody else, so it is not this deck's and is not touched, and the run stops.
    #[error("a dialog was already up before the open")]
    Blocked,
    /// `PowerPoint` was modal with no dialog window listed before the deck was opened (the
    /// reason follows); it is not touched, and the run stops.
    #[error("PowerPoint is modal with no dialog listed ({0})")]
    Modal(String),
    /// The script failed.
    #[error("the export script failed: {0}")]
    Script(String),
    /// The script finished and no PDF was written.
    #[error("PowerPoint wrote no PDF")]
    NoPdf,
    /// The locked export session failed; its own message follows.
    #[error("{0}")]
    Session(String),
    /// `PowerPoint` was not running and did not answer within [`LAUNCH_TIMEOUT`] of being
    /// started.
    #[error("PowerPoint did not answer within {}s of being started", LAUNCH_TIMEOUT.as_secs())]
    NotStarted,
}

impl ExportError {
    /// Whether nothing more can be exported after this failure.
    pub fn aborts_run(&self) -> bool {
        matches!(
            self,
            Self::Dialog { cleared: false, .. } | Self::Blocked | Self::Modal(_)
        ) || matches!(self, Self::Session(text) if text.starts_with(STOP_PREFIX))
    }

    /// Whether `PowerPoint` stopped at a dialog, in this process or in the locked session,
    /// whose failure comes back as its message.
    pub fn stopped_at_dialog(&self) -> bool {
        match self {
            Self::Dialog { .. } => true,
            Self::Session(text) => text
                .strip_prefix(STOP_PREFIX)
                .unwrap_or(text)
                .starts_with(DIALOG_MESSAGE),
            _ => false,
        }
    }
}

/// How a locked session says the run must stop.
pub(crate) const STOP_PREFIX: &str = "stop: ";

/// How [`ExportError::Dialog`]'s message starts.
pub const DIALOG_MESSAGE: &str = "PowerPoint stopped at a dialog: ";

/// The lock file runs share.
pub fn lock_path() -> PathBuf {
    std::env::var_os("TYPESLIDES_POWERPOINT_LOCK")
        .map_or_else(|| PathBuf::from(DEFAULT_LOCK), PathBuf::from)
}

/// The variable a holder of the lock names itself in (`<pid>:<label>`), which
/// `testing/powerpoint-probes/lib` reads and writes the same way.
pub const MARKER: &str = "TYPESLIDES_POWERPOINT_LOCK_HOLDER";

/// Whether `command` is a `lockf` run on `lock`.
#[must_use]
pub fn locks_file(command: &str, lock: &str) -> bool {
    let mut words = command.split_whitespace();
    words
        .next()
        .and_then(|w| Path::new(w).file_name())
        .is_some_and(|name| name == "lockf")
        && words.any(|w| w == lock)
}

/// Whether the marker `value` (`<pid>:<label>`) names a process of `chain`.
#[must_use]
pub fn marker_holds(value: &str, chain: &[(u32, String)]) -> bool {
    let pid = value.split(':').next().unwrap_or("");
    pid.parse::<u32>()
        .is_ok_and(|pid| chain.iter().any(|(p, _)| *p == pid))
}

/// Whether a process whose ancestry is `chain` (itself first) runs under a holder of `lock`:
/// the marker `marker` names one of them, or an ancestor is a `lockf` on the lock.
#[must_use]
pub fn held_by(marker: Option<&str>, chain: &[(u32, String)], lock: &str) -> bool {
    marker.is_some_and(|m| marker_holds(m, chain))
        || chain
            .iter()
            .skip(1)
            .any(|(_, command)| locks_file(command, lock))
}

/// This process and its ancestors, nearest first, with their command lines (64 at most).
fn ancestry() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let mut current = std::process::id();
    while current > 1 && out.len() < 64 {
        let Ok(found) = Command::new("ps")
            .args(["-o", "ppid=,command=", "-p", &current.to_string()])
            .output()
        else {
            break;
        };
        let line = String::from_utf8_lossy(&found.stdout).trim().to_string();
        let Some((ppid, command)) = line.split_once(' ') else {
            break;
        };
        let Ok(ppid) = ppid.trim().parse::<u32>() else {
            break;
        };
        out.push((current, command.trim().to_string()));
        current = ppid;
    }
    out
}

/// Whether this process runs under a holder of the lock, so a command it starts must not take
/// the lock again (the lock is not reentrant: a second `lockf` would wait for ever).
#[must_use]
pub fn lock_held() -> bool {
    let lock = lock_path();
    held_by(
        std::env::var(MARKER).ok().as_deref(),
        &ancestry(),
        &lock.to_string_lossy(),
    )
}

/// `exe` with `args`, run under the lock: through `lockf` unless the lock is already held, with
/// this process named the holder so what it starts does not take the lock again.
pub(crate) fn locked_command(exe: &Path, args: &[&OsStr]) -> Command {
    if lock_held() {
        let mut command = Command::new(exe);
        command.args(args);
        return command;
    }
    let mut command = Command::new("lockf");
    command
        .arg("-k")
        .arg(lock_path())
        .arg(exe)
        .args(args)
        .env(MARKER, format!("{}:reference", std::process::id()));
    command
}

/// Exports `deck` once per entry of `pdfs` in one session under the machine-wide lock, by
/// running this binary's `export` command under `lockf` (or directly when the lock is held).
pub fn export_locked(deck: &Path, pdfs: &[PathBuf]) -> Result<(), ExportError> {
    let exe = std::env::current_exe().map_err(|source| ExportError::Spawn {
        program: "reference",
        source,
    })?;
    let mut args: Vec<&OsStr> = vec![OsStr::new("export"), deck.as_os_str()];
    args.extend(pdfs.iter().map(|p| p.as_os_str()));
    let output = locked_command(&exe, &args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|source| ExportError::Spawn {
            program: "lockf",
            source,
        })?;
    if output.status.success() {
        return Ok(());
    }
    Err(ExportError::Session(
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}

/// The `export` command, run under the lock: copies `deck` into a job folder in the
/// container and saves it as PDF once per entry of `pdfs`, moving each PDF there. On
/// failure, prints the reason (prefixed `stop: ` when the run must stop) and fails.
pub fn export_session(deck: &Path, pdfs: &[PathBuf]) -> Result<(), String> {
    let result = export_all(deck, pdfs);
    result.map_err(|e| {
        if e.aborts_run() {
            format!("{STOP_PREFIX}{e}")
        } else {
            e.to_string()
        }
    })
}

fn export_all(deck: &Path, pdfs: &[PathBuf]) -> Result<(), ExportError> {
    launch_in_background(Launch::Hidden)?;
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ExportError::Io {
            path: PathBuf::from("~"),
            source: io::Error::other("HOME is not set"),
        })?;
    let container = home.join(CONTAINER_FOLDER);
    remove_finished_jobs(&container);
    let job = container.join(format!("{JOB_PREFIX}{}", std::process::id()));
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |source| ExportError::Io { path, source }
    };
    std::fs::create_dir_all(&job).map_err(io(&job))?;
    let result = (|| {
        let name = deck
            .file_name()
            .map_or_else(|| "deck.pptx".into(), |n| n.to_string_lossy().into_owned());
        let copy = job.join(&name);
        std::fs::copy(deck, &copy).map_err(io(&copy))?;
        let job_name = job
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        for (run, target) in pdfs.iter().enumerate() {
            let pdf = job.join(format!("export-{run}.pdf"));
            export_once(&copy, &pdf, &job_name, &name)?;
            move_file(&pdf, target).map_err(io(target))?;
        }
        Ok(())
    })();
    // After a failure PowerPoint can still be opening or saving the copy; deleting it then
    // raises "cannot read <deck>", an alert accessibility does not list, which blocks every
    // later presentation query. The folder stays until a later run finds this process gone.
    if result.is_ok() {
        let _ = std::fs::remove_dir_all(&job);
    }
    result
}

/// The name of a job folder before the id of the process that made it.
pub(crate) const JOB_PREFIX: &str = "reference-";

/// Removes the job folders in `container` left by failed runs whose process has ended.
pub(crate) fn remove_finished_jobs(container: &Path) {
    let Ok(entries) = std::fs::read_dir(container) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|n| n.strip_prefix(JOB_PREFIX))
            .and_then(|id| id.parse::<u32>().ok())
        else {
            continue;
        };
        if pid != std::process::id() && !process_runs(pid) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether a process with id `pid` exists; an unanswered question counts as running, so a
/// folder is never removed on a guess.
fn process_runs(pid: u32) -> bool {
    Command::new("ps")
        .args(["-p", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_or(true, |status| status.success())
}

/// One `save as PDF`, answering a dialog and closing the deck by name on failure.
fn export_once(deck: &Path, pdf: &Path, job_name: &str, name: &str) -> Result<(), ExportError> {
    let own = [name.to_string()];
    let dialog_text = || dialog_text(&own);
    let answer_dialog = || answer_dialog(name, &own);
    if !dialog_text().is_empty() {
        return Err(ExportError::Blocked);
    }
    let modal = hidden_modal();
    if !modal.is_empty() {
        return Err(ExportError::Modal(modal));
    }
    let mut child = Command::new("osascript")
        .arg("-e")
        .arg(EXPORT_SCRIPT)
        .arg(deck)
        .arg(pdf)
        .arg(job_name)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| ExportError::Spawn {
            program: "osascript",
            source,
        })?;
    let started = Instant::now();
    let mut checked = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|source| ExportError::Spawn {
            program: "osascript",
            source,
        })? {
            break status;
        }
        // The open blocks while a dialog is up, so it is looked for while waiting.
        if checked.elapsed() >= Duration::from_secs(2) {
            checked = Instant::now();
            if !dialog_text().is_empty() {
                std::thread::sleep(Duration::from_secs(1));
                if !dialog_text().is_empty() {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(answer_dialog());
                }
            }
        }
        if started.elapsed() > EXPORT_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            if !dialog_text().is_empty() {
                return Err(answer_dialog());
            }
            close_by_name(name);
            return Err(ExportError::TimedOut);
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    if !status.success() {
        let mut said = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            let _ = pipe.read_to_string(&mut said);
        }
        if !dialog_text().is_empty() {
            return Err(answer_dialog());
        }
        close_by_name(name);
        return Err(ExportError::Script(said.trim().to_string()));
    }
    // The script can return without a PDF while the open's dialog is still up.
    if !dialog_text().is_empty() {
        return Err(answer_dialog());
    }
    close_empty_windows();
    match std::fs::metadata(pdf) {
        Ok(meta) if meta.len() > 0 => Ok(()),
        _ => Err(ExportError::NoPdf),
    }
}

/// How a `PowerPoint` this tool starts shows itself. Either way it is started without being
/// activated (`open -g`), so it never comes in front of the person's work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    /// Hidden as well (`open -g -j`): no window of it is drawn, and 16.114 then lists each
    /// document window to accessibility as a text-less `AXDialog` titled with the deck's name
    /// and holds no printer (`active printer` reads missing value). Every launch but a print
    /// batch's.
    Hidden,
    /// Shown (`open -g`): its windows are drawn behind the front application, and it takes the
    /// default printer as its `active printer`. Only a print batch starts it so.
    Visible,
}

impl Launch {
    /// The arguments `open` starts `PowerPoint` with.
    pub fn open_args(self) -> &'static [&'static str] {
        match self {
            Self::Hidden => &["-g", "-j", "-a", "Microsoft PowerPoint"],
            Self::Visible => &["-g", "-a", "Microsoft PowerPoint"],
        }
    }
}

/// Starts `PowerPoint` behind the person's work when it is not running. An `AppleEvent` to
/// an application that is not running launches it in front; `open -g` launches it without
/// activating it ([`Launch`] says whether hidden too), and the session's own events then reach
/// it running.
pub(crate) fn launch_in_background(launch: Launch) -> Result<(), ExportError> {
    if osascript(RUNNING_SCRIPT, &[]).as_deref() == Some("true") {
        return Ok(());
    }
    let status = Command::new("open")
        .args(launch.open_args())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|source| ExportError::Spawn {
            program: "open",
            source,
        })?;
    if !status.success() {
        return Err(ExportError::NotStarted);
    }
    let started = Instant::now();
    while started.elapsed() < LAUNCH_TIMEOUT {
        if osascript(READY_SCRIPT, &[]).is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Err(ExportError::NotStarted)
}

/// The window titles `PowerPoint` may give the decks named in `own` (file names in a job
/// folder): the file name, and the name without its extension, which is what 16.114 shows.
pub fn own_titles(own: &[String]) -> Vec<String> {
    let mut titles = Vec::new();
    for name in own {
        titles.push(name.clone());
        if let Some(stem) = Path::new(name).file_stem() {
            let stem = stem.to_string_lossy().into_owned();
            if stem != *name {
                titles.push(stem);
            }
        }
    }
    titles
}

/// The prompt among the dialogs [`DIALOG_SCRIPT`] listed: the text of the first, `EMBEDDED`
/// when it exposes no text, or nothing. A dialog without text that has buttons and is titled
/// with a deck of `own` is that deck's own window, which a hidden `PowerPoint` lists as a
/// dialog with its three window buttons from the open to the close, and is never taken for a
/// prompt. The repair prompt drawn inside a document window exposes no button, so it is a
/// prompt whatever the window's title.
pub fn prompt_text(listing: &str, own: &[String]) -> String {
    let titles = own_titles(own);
    for line in listing.lines().filter(|line| !line.is_empty()) {
        let mut fields = line.splitn(3, '\t');
        let title = fields.next().unwrap_or_default();
        let buttons: u32 = fields
            .next()
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or(0);
        let text = fields.next().unwrap_or_default();
        if !text.is_empty() {
            return text.to_string();
        }
        if buttons == 0 || !titles.iter().any(|own| own == title) {
            return String::from("EMBEDDED");
        }
    }
    String::new()
}

/// Cancels the dialog that is up, closes the deck by name, and says whether the dialog is
/// gone. The titles of `own`'s windows go to cancel-dialog, which leaves those windows alone.
pub(crate) fn answer_dialog(name: &str, own: &[String]) -> ExportError {
    let text = dialog_text(own);
    let titles = own_titles(own);
    let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
    let _ = osascript(CANCEL_SCRIPT, &titles);
    std::thread::sleep(Duration::from_secs(1));
    close_by_name(name);
    let cleared = dialog_text(own).is_empty();
    ExportError::Dialog { text, cleared }
}

/// The prompt `PowerPoint` shows, or an empty string; the windows of the decks named in `own`
/// are not prompts ([`prompt_text`]).
pub(crate) fn dialog_text(own: &[String]) -> String {
    prompt_text(&osascript(DIALOG_SCRIPT, &[]).unwrap_or_default(), own)
}

/// Why `PowerPoint` is modal with no dialog window listed, or an empty string.
pub(crate) fn hidden_modal() -> String {
    osascript(HIDDEN_MODAL_SCRIPT, &[]).unwrap_or_default()
}

/// Closes every presentation named `name` without saving, giving up after
/// [`CLOSE_TIMEOUT`], then the windows the close left with no presentation in them.
pub(crate) fn close_by_name(name: &str) {
    close_presentations(name);
    close_empty_windows();
}

/// Closes every presentation named `name` without saving, giving up after [`CLOSE_TIMEOUT`].
fn close_presentations(name: &str) {
    let Ok(mut child) = Command::new("osascript")
        .arg("-e")
        .arg(CLOSE_SCRIPT)
        .arg(name)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let started = Instant::now();
    while started.elapsed() < CLOSE_TIMEOUT {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Closes the windows `PowerPoint` leaves with no presentation in them after a close: an
/// untitled standard window, or an empty document frame a hidden `PowerPoint` lists as an
/// `AXDialog`. Nothing when there is none.
pub(crate) fn close_empty_windows() {
    let _ = osascript(CANCEL_SCRIPT, &["--empty-windows"]);
}

/// Runs a script and returns what it printed, trimmed.
fn osascript(script: &str, args: &[&str]) -> Option<String> {
    let output = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Moves a file, copying across volumes when a rename cannot.
pub fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to)?;
    std::fs::remove_file(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_folders_of_ended_processes_are_removed() {
        let container =
            std::env::temp_dir().join(format!("typeslides-jobs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&container);
        let mut ended = Command::new("true").spawn().expect("spawn true");
        let ended_pid = ended.id();
        ended.wait().expect("wait true");
        let gone = container.join(format!("{JOB_PREFIX}{ended_pid}"));
        let own = container.join(format!("{JOB_PREFIX}{}", std::process::id()));
        let other = container.join("w3-notdrawn");
        for folder in [&gone, &own, &other] {
            std::fs::create_dir_all(folder).expect("create folder");
        }
        remove_finished_jobs(&container);
        assert!(!gone.exists(), "an ended process's folder stays");
        assert!(own.exists(), "the running process's folder was removed");
        assert!(other.exists(), "a folder that is not a job was removed");
        std::fs::remove_dir_all(&container).expect("remove container");
    }

    #[test]
    fn only_a_print_batch_starts_powerpoint_shown() {
        assert_eq!(
            Launch::Hidden.open_args(),
            ["-g", "-j", "-a", "Microsoft PowerPoint"]
        );
        assert_eq!(
            Launch::Visible.open_args(),
            ["-g", "-a", "Microsoft PowerPoint"]
        );
    }

    #[test]
    fn a_runs_own_deck_window_is_never_a_prompt() {
        let own = [String::from("0-handouts-wide.pptx")];
        // A hidden PowerPoint lists the deck's window as a text-less dialog with its title and
        // its three window buttons.
        assert_eq!(prompt_text("0-handouts-wide\t3\t\n", &own), "");
        assert_eq!(prompt_text("0-handouts-wide.pptx\t3\t\n", &own), "");
        // A text-less dialog with any other title, or none, is the repair prompt's shape.
        assert_eq!(prompt_text("\t3\t\n", &own), "EMBEDDED");
        assert_eq!(prompt_text("talk\t3\t\n", &own), "EMBEDDED");
        assert_eq!(prompt_text("1-handouts-wide\t3\t\n", &own), "EMBEDDED");
        assert_eq!(prompt_text("0-handouts-wide\t3\t\n", &[]), "EMBEDDED");
        // The repair prompt drawn inside the deck's window exposes no button.
        assert_eq!(prompt_text("0-handouts-wide\t0\t\n", &own), "EMBEDDED");
        // A dialog with text is a prompt whatever its title.
        assert_eq!(
            prompt_text("0-handouts-wide\t3\tcannot read\n", &own),
            "cannot read"
        );
        // The deck's window does not hide a prompt listed after it.
        assert_eq!(
            prompt_text("0-handouts-wide\t3\t\n\t1\tMicrosoft PowerPoint\n", &own),
            "Microsoft PowerPoint"
        );
        assert_eq!(prompt_text("", &own), "");
    }
}
