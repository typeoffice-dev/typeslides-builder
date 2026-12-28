//! Slides, notes pages and handouts through `PowerPoint`'s print path.
//!
//! `save as PDF` writes the slides in colour, each a page of its own size, whatever the
//! presentation's `print options` say, so a slide on paper or in black and white, a notes page or
//! a handout comes only from `print out`. `print out` goes to the printer `PowerPoint`
//! took as the default when it started: its `active printer` is read-only and it ignores
//! `print to file`. So a batch runs inside `print-switch.sh`, which makes the queue
//! [`REFERENCE_QUEUE`] the default, pauses every other queue and restores all of it from a trap,
//! and `PowerPoint` is quit and started again inside the switch. The job arrives on the queue's
//! device, a port on the loopback address that this process listens on ([`PrintReceiver`]). The
//! queue's PPD (`typeslides-reference.ppd`) passes PDF through unfiltered, so what arrives is
//! the PDF macOS made of `PowerPoint`'s print.
//!
//! The print script refuses to print unless the presentation's `active printer` is the
//! reference queue, so no page reaches a real printer even when the switch did not take.
//! `PowerPoint` is quit only while every presentation open is one of this run's job copies, and
//! after the restore it is started again and must read the person's printer.

use std::ffi::OsStr;
use std::io::{self, Read as _};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crate::powerpoint::{
    CONTAINER_FOLDER, ExportError, Launch, STOP_PREFIX, answer_dialog, close_by_name, dialog_text,
    hidden_modal, launch_in_background, locked_command, remove_finished_jobs,
};

/// The printer queue notes pages and handouts are printed through. `testing/reference/README.md`
/// names the command that adds it; this tool never adds, changes or removes a queue.
pub const REFERENCE_QUEUE: &str = "TypeSlides_Reference";

/// The local port [`REFERENCE_QUEUE`]'s device sends to: `socket://127.0.0.1:49631`.
pub const REFERENCE_QUEUE_PORT: u16 = 49_631;

/// The script that switches the default printer around one command and restores it.
const SWITCH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/print-switch.sh");

/// How long one print, the open and `print out`, may take before its script is killed by its
/// pid.
const PRINT_TIMEOUT: Duration = Duration::from_secs(150);

/// How long the job may take to reach the listener once `print out` has returned.
const RECEIVE_TIMEOUT: Duration = Duration::from_mins(2);

/// The script that prepares a print. Arguments: the deck, the job folder's name, the output's name
/// ([`PrintOutput::as_str`]) and the name `PowerPoint` gives the reference queue
/// (its `printer-info`).
///
/// The presentation is found by its full name, as the export script finds it. Before it
/// prints, the script reads the presentation's `active printer` (from the `properties`
/// record: `active printer of print options` read alone answers missing value on 16.114);
/// any other printer stops it with error 1004 and nothing is printed. It sets the whole deck in
/// colour, or in black and white when the output asks for it, with every other `print options`
/// property as `PowerPoint` sets it, and prints the properties the print will be made with, one
/// `name=value` per line. For `stated` it sets nothing: the print is made with the settings
/// `PowerPoint` read from the deck. [`PRINT_OUT_SCRIPT`] prints.
const PREPARE_SCRIPT: &str = r#"
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set jobName to item 2 of argv
	set outKind to item 3 of argv
	set queueName to item 4 of argv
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
			set po to print options of p
			if outKind is "stated" then
				-- The deck's own settings.
			else if outKind is "slides" or outKind is "slides-black-and-white" then
				set output type of po to print slides
			else if outKind is "notes" then
				set output type of po to print notes pages
			else if outKind is "handouts-2" then
				set output type of po to print two slide handouts
			else if outKind is "handouts-3" then
				set output type of po to print three slide handouts
			else if outKind is "handouts-4" then
				set output type of po to print four slide handouts
			else if outKind is "handouts-6" then
				set output type of po to print six slide handouts
			else if outKind is "handouts-9" then
				set output type of po to print nine slide handouts
			else
				error "unknown output " & outKind number 1003
			end if
			if outKind is not "stated" then
				set range type of po to print range all
				if outKind is "slides-black-and-white" then
					set print color type of po to print black and white
				else
					set print color type of po to print color
				end if
			end if
			set props to properties of po
			set printerName to (active printer of props) as text
			if printerName is not queueName then error "PowerPoint would print to " & printerName & ", not " & queueName number 1004
			set said to "active printer=" & printerName & linefeed
			set said to said & "output type=" & ((output type of props) as text) & linefeed
			set said to said & "fit to page=" & ((fit to page of props) as text) & linefeed
			set said to said & "frame slides=" & ((frame slides of props) as text) & linefeed
			set said to said & "print color type=" & ((print color type of props) as text) & linefeed
			set said to said & "print hidden slides=" & ((print hidden slides of props) as text) & linefeed
			set said to said & "print fonts as graphics=" & ((print fonts as graphics of props) as text) & linefeed
			return said
		end tell
	end timeout
end run
"#;

/// The script that prints the presentation [`PREPARE_SCRIPT`] prepared, found by its full name.
/// Arguments: the deck's file name and the job folder's name. It is run apart from the open,
/// where the repair prompt comes, so a dialog seen while it prints is named rather than answered.
/// A print batch starts `PowerPoint` shown ([`Launch::Visible`]): one started with `open -g -j`
/// holds no printer (`active printer` reads missing value on 16.114).
const PRINT_OUT_SCRIPT: &str = r#"
on run argv
	set deckName to item 1 of argv
	set jobName to item 2 of argv
	with timeout of 3600 seconds
		tell application "Microsoft PowerPoint"
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				set fullName to item i of fullNames as text
				if fullName contains jobName and fullName ends with ("/" & deckName) then set p to presentation (item i of names as text)
			end repeat
			if p is missing value then error "the presentation is no longer this job's" number 1002
			print out p showDialog false
		end tell
	end timeout
	return "printed"
end run
"#;

/// Each dialog window `PowerPoint` lists: its title, its text and its buttons, so a dialog seen
/// while a print runs is named in the run's account.
const DESCRIBE_DIALOGS_SCRIPT: &str = r#"
set found to ""
tell application "System Events" to tell process "Microsoft PowerPoint"
	repeat with w in windows
		try
			if subrole of w is "AXDialog" then
				set found to found & "dialog title=" & (name of w as text) & " text=" & ((value of every static text of w) as text) & " buttons=" & ((name of every button of w) as text) & linefeed
			end if
		end try
	end repeat
end tell
return found
"#;

/// What a print holds: slides, notes pages, handouts of so many slides to a page, or what the deck
/// itself states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintOutput {
    /// One slide to a page.
    Slides(PrintColour),
    /// One notes page per slide.
    Notes,
    /// Handouts, so many slides to a page.
    Handouts(Handouts),
    /// What the deck's `p:prnPr` states: the content, the colours, the frame, the fit to the paper
    /// and the hidden slides, as `PowerPoint` reads them when it opens the deck.
    Stated,
}

/// The colours slides are printed in, of the two `PowerPoint`'s `print options` offer to
/// `AppleScript`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintColour {
    /// In colour.
    Colour,
    /// Without colour.
    BlackAndWhite,
}

/// How many slides a handout page holds: the counts `PowerPoint`'s `print options` offer to
/// `AppleScript` (its dictionary's output types), which have no one-slide handout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handouts {
    /// Two slides to a page.
    Two,
    /// Three slides to a page, with lines for notes beside them.
    Three,
    /// Four slides to a page.
    Four,
    /// Six slides to a page.
    Six,
    /// Nine slides to a page.
    Nine,
}

/// Every output by the name [`PrintOutput::parse`] reads.
pub const OUTPUTS: [(&str, PrintOutput); 9] = [
    ("slides", PrintOutput::Slides(PrintColour::Colour)),
    (
        "slides-black-and-white",
        PrintOutput::Slides(PrintColour::BlackAndWhite),
    ),
    ("stated", PrintOutput::Stated),
    ("notes", PrintOutput::Notes),
    ("handouts-2", PrintOutput::Handouts(Handouts::Two)),
    ("handouts-3", PrintOutput::Handouts(Handouts::Three)),
    ("handouts-4", PrintOutput::Handouts(Handouts::Four)),
    ("handouts-6", PrintOutput::Handouts(Handouts::Six)),
    ("handouts-9", PrintOutput::Handouts(Handouts::Nine)),
];

impl PrintOutput {
    /// Reads a name of [`OUTPUTS`].
    pub fn parse(name: &str) -> Result<Self, String> {
        OUTPUTS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, output)| *output)
            .ok_or_else(|| {
                format!(
                    "`{name}` is not a print output; name slides, slides-black-and-white, stated, \
                     notes or handouts-N with N one of 2, 3, 4, 6 and 9"
                )
            })
    }

    /// The name [`PrintOutput::parse`] reads and the print script takes.
    pub fn as_str(self) -> &'static str {
        OUTPUTS
            .iter()
            .find(|(_, output)| *output == self)
            .map_or("notes", |(name, _)| name)
    }
}

/// The end of [`REFERENCE_QUEUE`] that receives one printed job. The port is taken before
/// the switch runs, so a job can never find it closed, and the job is read on a thread of
/// its own, so it is received even when `print out` never returns.
pub struct PrintReceiver {
    job: mpsc::Receiver<io::Result<Vec<u8>>>,
    /// Set when the receiver is dropped, so a print given up early frees the port for the next.
    stop: Arc<AtomicBool>,
}

impl Drop for PrintReceiver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl PrintReceiver {
    /// Takes the queue's port and waits on it for one job for at most `timeout`; an error
    /// when another process holds the port.
    pub fn listen(timeout: Duration) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, REFERENCE_QUEUE_PORT))?;
        listener.set_nonblocking(true)?;
        let (send, job) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        thread::spawn(move || {
            let _ = send.send(accept_one(&listener, timeout, &stopped));
        });
        Ok(Self { job, stop })
    }

    /// The bytes of the job, waiting at most `timeout` more for it.
    pub fn receive(&self, timeout: Duration) -> io::Result<Vec<u8>> {
        self.job.recv_timeout(timeout).unwrap_or_else(|_| {
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "no job reached {REFERENCE_QUEUE} within {} s",
                    timeout.as_secs()
                ),
            ))
        })
    }
}

/// The first connection to `listener` within `timeout`, read to its end; nothing once `stop`
/// is set.
fn accept_one(listener: &TcpListener, timeout: Duration, stop: &AtomicBool) -> io::Result<Vec<u8>> {
    let started = Instant::now();
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if stop.load(Ordering::Relaxed) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "the print was given up",
                    ));
                }
                if started.elapsed() > timeout {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!(
                            "no job reached {REFERENCE_QUEUE} within {} s",
                            timeout.as_secs()
                        ),
                    ));
                }
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e),
        }
    };
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(timeout))?;
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The name `PowerPoint` shows for [`REFERENCE_QUEUE`]: its `printer-info`, read through
/// `lpoptions`. An error when the queue is not installed.
pub fn reference_queue_name() -> Result<String, String> {
    let output = Command::new("lpoptions")
        .args(["-p", REFERENCE_QUEUE])
        .output()
        .map_err(|e| format!("lpoptions: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || text.trim().is_empty() {
        return Err(format!(
            "slides, notes pages and handouts are printed through the printer queue {REFERENCE_QUEUE}, \
             which this machine does not have; testing/reference/README.md names the command \
             that adds it"
        ));
    }
    printer_info(&text)
        .ok_or_else(|| format!("lpoptions names no printer-info for {REFERENCE_QUEUE}"))
}

/// The `printer-info` value of one `lpoptions -p` line, quoted or not.
pub fn printer_info(options: &str) -> Option<String> {
    let at = options.find("printer-info=")? + "printer-info=".len();
    let rest = &options[at..];
    if let Some(quoted) = rest.strip_prefix('\'') {
        quoted.find('\'').map(|end| quoted[..end].to_string())
    } else {
        Some(
            rest.split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string(),
        )
    }
}

/// One print to make: a deck, the output and the PDFs that each receive one print of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintJob {
    /// The deck.
    pub deck: PathBuf,
    /// What the print holds.
    pub output: PrintOutput,
    /// Where each print goes.
    pub pdfs: Vec<PathBuf>,
}

/// A job list as the locked session reads it: one job per line, tab separated, the output, the
/// deck and its PDFs.
pub fn write_jobs(jobs: &[PrintJob]) -> String {
    jobs.iter()
        .map(|job| {
            let mut fields = vec![job.output.as_str().to_string(), path_text(&job.deck)];
            fields.extend(job.pdfs.iter().map(|pdf| path_text(pdf)));
            fields.join("\t") + "\n"
        })
        .collect()
}

/// The job list [`write_jobs`] wrote.
pub fn read_jobs(text: &str) -> Result<Vec<PrintJob>, String> {
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [output, deck, pdfs @ ..] = fields.as_slice() else {
                return Err(format!("a job line names no deck: {line}"));
            };
            if pdfs.is_empty() {
                return Err(format!("a job line names no PDF: {line}"));
            }
            Ok(PrintJob {
                deck: PathBuf::from(deck),
                output: PrintOutput::parse(output)?,
                pdfs: pdfs.iter().map(PathBuf::from).collect(),
            })
        })
        .collect()
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// How a print batch treats a `PowerPoint` that is already running.
///
/// `PowerPoint` fixes its printer when it starts: every deck it opens reads the `active printer`
/// it chose at launch, whatever the default is when the deck is opened or printed (16.114). So a
/// print reaches the reference queue only from a `PowerPoint` started while the queue is the
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relaunch {
    /// Print only when `PowerPoint` is not running at the start; it is started inside the switch
    /// and quit before the switch restores the default, so it next starts with the person's
    /// printer.
    Never,
    /// Also quit a running `PowerPoint` first, which is refused when any presentation is open
    /// that is not one of this tool's job copies. Quitting needs the person's consent.
    IfRunning,
}

/// Prints every job in one session under the machine-wide lock, by running this binary's
/// `print-session` command under `lockf`. Returns the `print options` each print was made with,
/// one block per job.
pub fn print_locked(
    jobs: &[PrintJob],
    relaunch: Relaunch,
    list: &Path,
) -> Result<String, ExportError> {
    let exe = std::env::current_exe().map_err(|source| ExportError::Spawn {
        program: "reference",
        source,
    })?;
    std::fs::write(list, write_jobs(jobs)).map_err(|source| ExportError::Io {
        path: list.to_path_buf(),
        source,
    })?;
    let mut args: Vec<&OsStr> = vec![OsStr::new("print-session"), list.as_os_str()];
    if relaunch == Relaunch::IfRunning {
        args.push(OsStr::new("--relaunch"));
    }
    let mut command = locked_command(&exe, &args);
    let out = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|source| ExportError::Spawn {
            program: "lockf",
            source,
        })?;
    if out.status.success() {
        // The session's account of the cycle: what was open at each quit, the screen after
        // each launch, the restore and the printer read after it.
        let account = String::from_utf8_lossy(&out.stderr);
        if !account.trim().is_empty() {
            eprintln!("{}", account.trim());
        }
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    Err(ExportError::Session(
        String::from_utf8_lossy(&out.stderr).trim().to_string(),
    ))
}

/// Lists every open presentation's full name; an error when `PowerPoint` does not answer.
const PRESENTATIONS_SCRIPT: &str = r#"
if application "Microsoft PowerPoint" is running then
	with timeout of 20 seconds
		tell application "Microsoft PowerPoint"
			set listing to ""
			repeat with n in (full name of every presentation)
				set listing to listing & (n as text) & linefeed
			end repeat
			return listing
		end tell
	end timeout
end if
return ""
"#;

/// Quits `PowerPoint` without saving.
const QUIT_SCRIPT: &str = r#"
with timeout of 30 seconds
	tell application "Microsoft PowerPoint" to quit saving no
end timeout
"#;

/// Opens a deck and prints the `active printer` its `print options` hold, then closes it
/// unsaved. Arguments: the deck and the job folder's name.
const PRINTER_SCRIPT: &str = r#"
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set jobName to item 2 of argv
	with timeout of 120 seconds
		tell application "Microsoft PowerPoint"
			open deckFile
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then set p to presentation (item i of names as text)
			end repeat
			if p is missing value then error "the deck did not open" number 1001
			set printerName to (active printer of (properties of print options of p)) as text
			close p saving no
			return printerName
		end tell
	end timeout
end run
"#;

/// The `print-session` command, run under the lock: copies each job's deck into a job folder in
/// the container, then runs `print-inner` inside the printer switch, which starts `PowerPoint`
/// with the reference queue as the default, prints, and quits it; after the switch has restored
/// the default it starts `PowerPoint` again in the background and checks that its printer is no
/// longer the reference queue. Prints each job's `print options`; on failure prints the reason
/// (prefixed `stop: ` when the run must stop) and fails.
pub fn print_session(list: &Path, relaunch: Relaunch) -> Result<String, String> {
    session(list, relaunch).map_err(|e| {
        if e.aborts_run() {
            format!("{STOP_PREFIX}{e}")
        } else {
            e.to_string()
        }
    })
}

/// Whether a presentation open in `PowerPoint`, by its full name, is one of this run's job
/// copies: a file in `job_folder`. Nothing else may be open when `PowerPoint` is quit, so no
/// person's work and no other run's deck is ever closed by the quit.
pub fn own_copy(full_name: &str, job_folder: &Path) -> bool {
    full_name
        .strip_prefix(path_text(job_folder).as_str())
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
}

/// Lists every open presentation by its full name on stderr, so the run's output names what
/// was open at each quit, and returns the ones that are not this run's job copies.
fn foreign_presentations(job_folder: &Path, when: &str) -> Result<Vec<String>, ExportError> {
    let said = osascript_out(PRESENTATIONS_SCRIPT, &[]).ok_or_else(|| {
        ExportError::Session(format!(
            "{STOP_PREFIX}PowerPoint did not list its presentations"
        ))
    })?;
    let open: Vec<&str> = said.lines().filter(|name| !name.is_empty()).collect();
    eprintln!(
        "presentations open {when}: {}",
        if open.is_empty() {
            String::from("none")
        } else {
            open.join(", ")
        }
    );
    Ok(open
        .into_iter()
        .filter(|name| !own_copy(name, job_folder))
        .map(str::to_string)
        .collect())
}

/// Quits a running `PowerPoint` only when every presentation open is one of this run's job
/// copies; otherwise stops the run and leaves `PowerPoint` as it is.
fn quit_if_only_own(job_folder: &Path, when: &str) -> Result<(), ExportError> {
    if !powerpoint_running() {
        return Ok(());
    }
    let foreign = foreign_presentations(job_folder, when)?;
    if !foreign.is_empty() {
        return Err(ExportError::Session(format!(
            "{STOP_PREFIX}PowerPoint is not quit while presentations other than this run's are \
             open: {}",
            foreign.join(", ")
        )));
    }
    quit_powerpoint()
}

/// The printer the person prints to: the `printer-info` of the default destination `lpstat -d`
/// names, which is the name `PowerPoint` shows as its `active printer`. `lpstat` words its
/// answer in the system's language, so only the name after the last colon is read.
fn default_printer_name() -> Result<String, String> {
    let output = Command::new("lpstat")
        .arg("-d")
        .output()
        .map_err(|e| format!("lpstat: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let queue = default_queue(&text).ok_or_else(|| {
        format!(
            "no default printer to restore PowerPoint to (lpstat -d: {})",
            text.trim()
        )
    })?;
    let options = Command::new("lpoptions")
        .args(["-p", &queue])
        .output()
        .map_err(|e| format!("lpoptions: {e}"))?;
    printer_info(&String::from_utf8_lossy(&options.stdout))
        .ok_or_else(|| format!("lpoptions names no printer-info for {queue}"))
}

/// The destination one `lpstat -d` line names: the word after its last colon.
pub fn default_queue(said: &str) -> Option<String> {
    let line = said.lines().find(|line| line.contains(':'))?;
    let name = line.rsplit(':').next()?.trim();
    (!name.is_empty() && !name.contains(char::is_whitespace)).then(|| name.to_string())
}

/// The program that lists `PowerPoint`'s on-screen windows
/// (`testing/powerpoint-probes/screen-windows.swift`, built), named by `TYPESLIDES_SCREEN_WINDOWS`.
/// `PowerPoint` 16.114 can draw its repair prompt on screen without listing it to
/// accessibility, so after each launch inside the batch the screen is the place it is looked
/// for.
fn screen_windows_program() -> Result<PathBuf, ExportError> {
    std::env::var_os("TYPESLIDES_SCREEN_WINDOWS")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .ok_or_else(|| {
            ExportError::Script(String::from(
                "TYPESLIDES_SCREEN_WINDOWS names no built screen-windows program \
                 (swiftc -O -o <path> testing/powerpoint-probes/screen-windows.swift)",
            ))
        })
}

/// `PowerPoint`'s windows on screen, one line each.
fn screen_windows(program: &Path) -> Result<Vec<String>, ExportError> {
    let output = Command::new(program)
        .output()
        .map_err(|source| ExportError::Spawn {
            program: "screen-windows",
            source,
        })?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect())
}

/// Posts Escape to `PowerPoint`'s process alone, which cancels its repair prompt without
/// bringing it to the front (Return would choose 「복구」).
const ESCAPE_SCRIPT: &str = r#"
tell application "System Events" to set processId to unix id of process "Microsoft PowerPoint"
do shell script "osascript -l JavaScript -e 'ObjC.import(\"CoreGraphics\"); function run(argv) { var pid = parseInt(argv[0]); [true, false].forEach(function (down) { $.CGEventPostToPid(pid, $.CGEventCreateKeyboardEvent(null, 53, down)); delay(0.03); }); }' " & processId
"#;

/// The number of windows `PowerPoint` lists to accessibility.
const LISTED_WINDOWS_SCRIPT: &str = r#"
tell application "System Events" to return count of windows of process "Microsoft PowerPoint"
"#;

/// After a launch in the background, when no presentation is open: a window on screen that is
/// not a window `PowerPoint` shows of its own is a prompt. It is answered with Escape and looked
/// for again; one that stays stops the run. A hidden `PowerPoint` draws no window but a prompt;
/// a shown one draws its own windows (its start gallery), which accessibility lists, while the
/// repair prompt is drawn without being listed, so a shown `PowerPoint`'s windows are its own
/// when no more are on screen than are listed and none is a dialog or a hidden modal.
fn clear_screen_after_launch(
    program: &Path,
    launch: Launch,
    when: &str,
) -> Result<(), ExportError> {
    let windows = screen_windows(program)?;
    if windows.is_empty() {
        eprintln!("screen windows {when}: none");
        return Ok(());
    }
    if launch == Launch::Visible {
        let listed: usize = osascript_out(LISTED_WINDOWS_SCRIPT, &[])
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let dialog = dialog_text(&[]);
        let modal = hidden_modal();
        if windows.len() <= listed && dialog.is_empty() && modal.is_empty() {
            eprintln!(
                "screen windows {when}: {} ({listed} listed, no dialog): PowerPoint's own",
                windows.join(", ")
            );
            return Ok(());
        }
        eprintln!(
            "screen windows {when}: {} ({listed} listed, dialog `{dialog}`, modal `{modal}`)",
            windows.join(", ")
        );
    }
    eprintln!(
        "screen windows {when}: {}; posting Escape",
        windows.join(", ")
    );
    let _ = osascript_out(ESCAPE_SCRIPT, &[]);
    thread::sleep(Duration::from_secs(2));
    let left = screen_windows(program)?;
    if left.is_empty() {
        return Ok(());
    }
    Err(ExportError::Session(format!(
        "{STOP_PREFIX}PowerPoint shows a window on screen after its launch {when} that Escape did \
         not clear: {}",
        left.join(", ")
    )))
}

fn session(list: &Path, relaunch: Relaunch) -> Result<String, ExportError> {
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |source| ExportError::Io { path, source }
    };
    let text = std::fs::read_to_string(list).map_err(io(list))?;
    let jobs = read_jobs(&text).map_err(ExportError::Script)?;
    reference_queue_name().map_err(ExportError::Script)?;
    screen_windows_program()?;
    // The printer PowerPoint must hold again once the switch has restored the default.
    let restored = default_printer_name().map_err(ExportError::Script)?;
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ExportError::Io {
            path: PathBuf::from("~"),
            source: io::Error::other("HOME is not set"),
        })?;
    let container = home.join(CONTAINER_FOLDER);
    let folder = container.join(format!(
        "{}{}",
        crate::powerpoint::JOB_PREFIX,
        std::process::id()
    ));
    if powerpoint_running() {
        match relaunch {
            Relaunch::Never => {
                return Err(ExportError::Session(format!(
                    "{STOP_PREFIX}PowerPoint is running and holds the printer it started with; \
                     print when it is not running, or with --relaunch-powerpoint"
                )));
            }
            Relaunch::IfRunning => {
                // The job folder does not exist yet, so nothing may be open at all.
                let foreign = foreign_presentations(&folder, "before the batch")?;
                if !foreign.is_empty() {
                    return Err(ExportError::Session(format!(
                        "{STOP_PREFIX}PowerPoint is not quit while presentations other than this \
                         run's are open: {}",
                        foreign.join(", ")
                    )));
                }
            }
        }
    }
    remove_finished_jobs(&container);
    std::fs::create_dir_all(&folder).map_err(io(&folder))?;
    // Each job's copy is named by its position, so two decks of one name do not meet.
    let mut copies = Vec::new();
    for (index, job) in jobs.iter().enumerate() {
        let name = job
            .deck
            .file_name()
            .map_or_else(|| "deck.pptx".into(), |n| n.to_string_lossy().into_owned());
        let copy = folder.join(format!("{index}-{name}"));
        std::fs::copy(&job.deck, &copy).map_err(io(&copy))?;
        copies.push(PrintJob {
            deck: copy,
            output: job.output,
            pdfs: job.pdfs.clone(),
        });
    }
    let inner_list = folder.join("jobs.tsv");
    std::fs::write(&inner_list, write_jobs(&copies)).map_err(io(&inner_list))?;
    let exe = std::env::current_exe().map_err(|source| ExportError::Spawn {
        program: "reference",
        source,
    })?;
    let prints: u64 = copies.iter().map(|job| job.pdfs.len() as u64).sum();
    // Each print is two scripts, the wait for its job and the wait for a dialog to settle.
    let timeout = LAUNCH_ALLOWANCE
        + (PRINT_TIMEOUT * 2 + RECEIVE_TIMEOUT + DIALOG_SETTLE)
            * u32::try_from(prints).unwrap_or(u32::MAX);
    let out = Command::new(SWITCH)
        .arg(timeout.as_secs().to_string())
        .arg(exe)
        .arg("print-inner")
        .arg(&inner_list)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|source| ExportError::Spawn {
            program: "print-switch.sh",
            source,
        })?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let complaint = String::from_utf8_lossy(&out.stderr).trim().to_string();
    // What happened inside the switch (the presentations open at each quit, the screen after
    // each launch, the restore) is passed on; a failure carries it in its message.
    if out.status.success() && !complaint.is_empty() {
        eprintln!("{complaint}");
    }
    // PowerPoint is started again with the person's printer whatever happened inside.
    let after = restart_with_restored_printer(&copies, &folder, &restored);
    if let Err(e) = &after {
        eprintln!("after the restore: {e}");
    }
    if out.status.code() == Some(3) {
        return Err(ExportError::Session(format!(
            "{STOP_PREFIX}the printer switch reported a problem: {complaint}"
        )));
    }
    if !out.status.success() {
        return Err(ExportError::Session(complaint));
    }
    after?;
    remove_when_closed(&folder);
    Ok(said)
}

/// Removes the job folder once no presentation `PowerPoint` lists is in it. A deck it is still
/// closing stays listed with no window, and removing its file then raises an alert that blocks
/// every later presentation query; such a folder stays for a later run to remove.
fn remove_when_closed(folder: &Path) {
    let Some(said) = osascript_out(PRESENTATIONS_SCRIPT, &[]) else {
        eprintln!("job folder kept: PowerPoint did not list its presentations");
        return;
    };
    if said.lines().any(|name| own_copy(name, folder)) {
        eprintln!("job folder kept: PowerPoint still lists a deck in it");
        return;
    }
    let _ = std::fs::remove_dir_all(folder);
}

/// Starts `PowerPoint` shown after the switch and checks, on a deck of the batch, that its
/// printer is the person's again: `restored`, the default the switch put back. Then quits it
/// and starts it hidden, as every other run leaves it.
fn restart_with_restored_printer(
    copies: &[PrintJob],
    folder: &Path,
    restored: &str,
) -> Result<(), ExportError> {
    let screen = screen_windows_program()?;
    let front = front_application();
    launch_in_background(Launch::Visible)?;
    clear_screen_after_launch(&screen, Launch::Visible, "after the restore")?;
    let printer = copies
        .first()
        .map(|job| read_printer(&job.deck, folder, &front));
    hide_powerpoint_again(folder, &screen)?;
    let Some(printer) = printer else {
        return Ok(());
    };
    match printer {
        Some(printer) if printer == restored => {
            eprintln!("active printer after the restore: {printer}");
            Ok(())
        }
        Some(printer) => Err(ExportError::Session(format!(
            "{STOP_PREFIX}PowerPoint restarted with {printer} as its printer after the switch, \
             not {restored}"
        ))),
        None => Err(ExportError::Session(format!(
            "{STOP_PREFIX}PowerPoint's printer could not be read after the switch"
        ))),
    }
}

/// The `active printer` a deck's `print options` hold in the running `PowerPoint`, read by
/// opening the deck (a copy in `folder`) and closing it unsaved; nothing when it cannot be read.
fn read_printer(deck: &Path, folder: &Path, front: &str) -> Option<String> {
    let job_name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let printer = osascript_out(PRINTER_SCRIPT, &[&path_text(deck), &job_name]);
    if let Some(name) = deck.file_name() {
        close_by_name(&name.to_string_lossy());
    }
    keep_behind(front, "after reading the printer");
    printer
}

/// Quits `PowerPoint`, only while nothing but this run's copies is open, and starts it hidden.
fn hide_powerpoint_again(folder: &Path, screen: &Path) -> Result<(), ExportError> {
    quit_if_only_own(folder, "before the quit that hides PowerPoint again")?;
    launch_in_background(Launch::Hidden)?;
    clear_screen_after_launch(screen, Launch::Hidden, "after the hidden launch")
}

/// The name of the application in front, or nothing.
fn front_application() -> String {
    osascript_out(FRONT_SCRIPT, &[]).unwrap_or_default()
}

/// The application in front.
const FRONT_SCRIPT: &str = r#"
tell application "System Events" to return name of first process whose frontmost is true
"#;

/// Puts `front` back in front of a shown `PowerPoint`.
const PUT_BACK_SCRIPT: &str = r#"
on run argv
	tell application "System Events"
		if frontmost of process "Microsoft PowerPoint" then set frontmost of process (item 1 of argv) to true
	end tell
end run
"#;

/// A shown `PowerPoint` is never left in front: when it has come in front (it is started with
/// `open -g` and never activated, so only `PowerPoint` itself could bring it there), `front`,
/// the application that was in front before, is put back, and the account says so.
fn keep_behind(front: &str, when: &str) {
    if front.is_empty() || front == "Microsoft PowerPoint" {
        return;
    }
    if front_application() == "Microsoft PowerPoint" {
        let _ = osascript_out(PUT_BACK_SCRIPT, &[front]);
        eprintln!("PowerPoint came in front {when}; {front} put back in front");
    }
}

/// The `printer-probe` command, run under the lock with the person's consent to quit
/// `PowerPoint`: reads which printer a `PowerPoint` started shown takes, with no printer
/// changed and nothing printed. Quits `PowerPoint` (only when no presentation is open), starts
/// it with `open -g`, opens a copy of `deck` and reads its `active printer`, closes it, quits
/// `PowerPoint` and starts it hidden. Prints the printer read and the default's
/// `printer-info`.
pub fn printer_probe_session(deck: &Path) -> Result<String, String> {
    probe(deck).map_err(|e| e.to_string())
}

fn probe(deck: &Path) -> Result<String, ExportError> {
    let screen = screen_windows_program()?;
    let expected = default_printer_name().map_err(ExportError::Script)?;
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ExportError::Io {
            path: PathBuf::from("~"),
            source: io::Error::other("HOME is not set"),
        })?;
    let container = home.join(CONTAINER_FOLDER);
    let folder = container.join(format!(
        "{}{}",
        crate::powerpoint::JOB_PREFIX,
        std::process::id()
    ));
    let front = front_application();
    // The job folder does not exist yet, so nothing may be open at all.
    quit_if_only_own(&folder, "before the probe")?;
    remove_finished_jobs(&container);
    std::fs::create_dir_all(&folder).map_err(|source| ExportError::Io {
        path: folder.clone(),
        source,
    })?;
    let name = deck
        .file_name()
        .map_or_else(|| "deck.pptx".into(), |n| n.to_string_lossy().into_owned());
    let copy = folder.join(format!("0-{name}"));
    std::fs::copy(deck, &copy).map_err(|source| ExportError::Io {
        path: copy.clone(),
        source,
    })?;
    launch_in_background(Launch::Visible)?;
    let shown = clear_screen_after_launch(&screen, Launch::Visible, "after the shown launch");
    let printer = if shown.is_ok() {
        observe_open_deck(&copy, &folder, &screen, &front)
    } else {
        None
    };
    hide_powerpoint_again(&folder, &screen)?;
    shown?;
    remove_when_closed(&folder);
    let printer = printer.ok_or_else(|| {
        ExportError::Session(String::from("PowerPoint's printer could not be read"))
    })?;
    Ok(format!(
        "active printer={printer}\ndefault printer-info={expected}\nsame={}",
        printer == expected
    ))
}

/// Opens a deck (a copy in `folder`) and keeps it open while `active printer` is read at each
/// of [`PROBE_READS`], with how `PowerPoint` shows itself beside each reading: whether its
/// process is visible, each window's subrole and title (a hidden `PowerPoint` lists the deck's
/// window as an `AXDialog`, a shown one as an `AXStandardWindow`), its windows on screen and the
/// application in front. Closes the deck unsaved. Returns the first printer read that is not
/// missing value, else the last reading.
fn observe_open_deck(deck: &Path, folder: &Path, screen: &Path, front: &str) -> Option<String> {
    let job_name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = deck
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(presentation) = osascript_out(OPEN_SCRIPT, &[&path_text(deck), &job_name]) else {
        eprintln!("the probe's deck did not open");
        close_by_name(&name);
        return None;
    };
    let opened = Instant::now();
    let mut found = None;
    let mut last = None;
    for at in PROBE_READS {
        if let Some(wait) = at.checked_sub(opened.elapsed()) {
            thread::sleep(wait);
        }
        let printer = osascript_out(READ_PRINTER_SCRIPT, &[&presentation]);
        let state = osascript_out(SHOWN_STATE_SCRIPT, &[]).unwrap_or_default();
        let on_screen = screen_windows(screen)
            .map(|windows| windows.join(", "))
            .unwrap_or_default();
        eprintln!(
            "at {} s: active printer={}; {}; on screen: {}",
            at.as_secs(),
            printer.as_deref().unwrap_or("not read"),
            state.replace('\n', "; "),
            if on_screen.is_empty() {
                "none"
            } else {
                &on_screen
            }
        );
        keep_behind(front, "while the probe's deck is open");
        if found.is_none() && printer.as_deref().is_some_and(|p| p != "missing value") {
            found.clone_from(&printer);
        }
        last = printer;
    }
    close_by_name(&name);
    found.or(last)
}

/// When, after the probe's deck has opened, its `active printer` is read.
const PROBE_READS: [Duration; 5] = [
    Duration::from_secs(0),
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

/// Opens a deck and prints the name of the presentation whose full name holds the job folder.
/// Arguments: the deck and the job folder's name.
const OPEN_SCRIPT: &str = r#"
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set jobName to item 2 of argv
	with timeout of 120 seconds
		tell application "Microsoft PowerPoint"
			open deckFile
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then return item i of names as text
			end repeat
		end tell
	end timeout
	error "the deck did not open" number 1001
end run
"#;

/// Prints the `active printer` of the presentation named by the argument.
const READ_PRINTER_SCRIPT: &str = r#"
on run argv
	with timeout of 30 seconds
		tell application "Microsoft PowerPoint"
			return (active printer of (properties of print options of presentation (item 1 of argv))) as text
		end tell
	end timeout
end run
"#;

/// How `PowerPoint` shows itself: its process's `visible`, each window's subrole and title, and
/// the application in front.
const SHOWN_STATE_SCRIPT: &str = r#"
set said to ""
tell application "System Events"
	tell process "Microsoft PowerPoint"
		set said to said & "visible=" & (visible as text)
		repeat with w in windows
			try
				set said to said & linefeed & "window " & (subrole of w as text) & " `" & (name of w as text) & "`"
			end try
		end repeat
	end tell
	set said to said & linefeed & "front=" & (name of first process whose frontmost is true)
end tell
return said
"#;

/// Runs [`printer_probe_session`] under the machine-wide lock.
pub fn printer_probe_locked(deck: &Path) -> Result<String, ExportError> {
    let exe = std::env::current_exe().map_err(|source| ExportError::Spawn {
        program: "reference",
        source,
    })?;
    let out = locked_command(
        &exe,
        &[OsStr::new("printer-probe-session"), deck.as_os_str()],
    )
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .output()
    .map_err(|source| ExportError::Spawn {
        program: "lockf",
        source,
    })?;
    let account = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        if !account.is_empty() {
            eprintln!("{account}");
        }
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    Err(ExportError::Session(account))
}

/// How long quitting and starting `PowerPoint` inside the switch may take, beyond the prints.
const LAUNCH_ALLOWANCE: Duration = Duration::from_mins(3);

/// How long `PowerPoint` is given to quit.
const QUIT_WAIT: Duration = Duration::from_mins(1);

/// The `print-inner` command, run inside the printer switch: quits `PowerPoint` if it runs,
/// starts it in the background so it takes the reference queue as its printer, prints every job
/// of the list and quits it again. Prints each job's `print options`.
pub fn print_inner(list: &Path) -> Result<String, String> {
    inner(list).map_err(|e| {
        if e.aborts_run() {
            format!("{STOP_PREFIX}{e}")
        } else {
            e.to_string()
        }
    })
}

fn inner(list: &Path) -> Result<String, ExportError> {
    let text = std::fs::read_to_string(list).map_err(|source| ExportError::Io {
        path: list.to_path_buf(),
        source,
    })?;
    let jobs = read_jobs(&text).map_err(ExportError::Script)?;
    let queue = reference_queue_name().map_err(ExportError::Script)?;
    let screen = screen_windows_program()?;
    let job_folder = list.parent().unwrap_or(list);
    // Every deck of the batch: a window titled with one is this run's, never a prompt.
    let own: Vec<String> = jobs
        .iter()
        .filter_map(|job| job.deck.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .collect();
    let front = front_application();
    quit_if_only_own(job_folder, "before the quit that starts the batch")?;
    // Shown: a PowerPoint started hidden holds no printer.
    launch_in_background(Launch::Visible)?;
    let result = (|| {
        clear_screen_after_launch(&screen, Launch::Visible, "inside the switch")?;
        // The printer is read once before anything is printed, and a PowerPoint that did not
        // take the reference queue stops the batch.
        if let Some(job) = jobs.first() {
            let printer = read_printer(&job.deck, job_folder, &front);
            eprintln!(
                "active printer inside the switch: {}",
                printer.as_deref().unwrap_or("not read")
            );
            if printer.as_deref() != Some(queue.as_str()) {
                return Err(ExportError::Session(format!(
                    "{STOP_PREFIX}PowerPoint started inside the switch holds {}, not {queue}",
                    printer.as_deref().unwrap_or("no printer it would name")
                )));
            }
        }
        let batch = Batch {
            queue: &queue,
            own: &own,
            front: &front,
        };
        let mut said = Vec::new();
        for job in &jobs {
            let job_name = job
                .deck
                .parent()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = job
                .deck
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            for pdf in &job.pdfs {
                // A print that fails on its own is named in the account and the batch goes on,
                // so one output never costs the others; a failure that leaves PowerPoint
                // unusable stops it.
                let printed = print_one(&job.deck, pdf, &job_name, &name, job.output, &batch);
                keep_behind(&front, &format!("while printing {name}"));
                match printed {
                    Ok(options) => {
                        said.push(format!("{}\t{}\n{options}", name, job.output.as_str()));
                    }
                    Err(e) if !e.aborts_run() => {
                        eprintln!("print failed: {name} {}: {e}", job.output.as_str());
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(said.join("\n"))
    })();
    // Quit whatever happened, so PowerPoint never keeps the reference queue past the switch,
    // unless a presentation not of this run is open.
    let quit = quit_if_only_own(job_folder, "before the quit that ends the batch");
    let said = result?;
    quit?;
    Ok(said)
}

/// Quits `PowerPoint` when it runs and waits until it has gone.
fn quit_powerpoint() -> Result<(), ExportError> {
    if !powerpoint_running() {
        return Ok(());
    }
    let _ = osascript_out(QUIT_SCRIPT, &[]);
    let started = Instant::now();
    while started.elapsed() < QUIT_WAIT {
        if !powerpoint_running() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    Err(ExportError::Session(format!(
        "{STOP_PREFIX}PowerPoint did not quit within {} s",
        QUIT_WAIT.as_secs()
    )))
}

/// Whether `PowerPoint` runs; asking does not start it.
fn powerpoint_running() -> bool {
    osascript_out(
        r#"return application "Microsoft PowerPoint" is running"#,
        &[],
    )
    .as_deref()
        == Some("true")
}

/// Runs a script and returns what it printed, trimmed, when it succeeded.
fn osascript_out(script: &str, args: &[&str]) -> Option<String> {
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

/// One print: the listener first, then [`PREPARE_SCRIPT`], which opens the deck and is watched
/// for the repair prompt, then [`PRINT_OUT_SCRIPT`], during which a dialog is only named in the
/// account. Each script is killed by its pid after
/// [`PRINT_TIMEOUT`]; the deck is closed by name after.
/// What every print of a batch shares: the printer name the reference queue has in
/// `PowerPoint`, the file names of the batch's decks (a window titled with one is never a
/// prompt) and the application that was in front when the batch started.
struct Batch<'a> {
    queue: &'a str,
    own: &'a [String],
    front: &'a str,
}

fn print_one(
    deck: &Path,
    pdf: &Path,
    job_name: &str,
    name: &str,
    output: PrintOutput,
    batch: &Batch<'_>,
) -> Result<String, ExportError> {
    let Batch { queue, own, front } = *batch;
    if !dialog_text(own).is_empty() {
        return Err(ExportError::Blocked);
    }
    let modal = hidden_modal();
    if !modal.is_empty() {
        return Err(ExportError::Modal(modal));
    }
    let port = || PathBuf::from(format!("127.0.0.1:{REFERENCE_QUEUE_PORT}"));
    let receiver = PrintReceiver::listen(PRINT_TIMEOUT + RECEIVE_TIMEOUT).map_err(|source| {
        ExportError::Io {
            path: port(),
            source,
        }
    })?;
    let deck_text = path_text(deck);
    let said = run_watched(
        PREPARE_SCRIPT,
        &[&deck_text, job_name, output.as_str(), queue],
        name,
        own,
        Watch::AnswerDialogs,
    )?;
    keep_behind(front, &format!("while opening {name}"));
    run_watched(
        PRINT_OUT_SCRIPT,
        &[name, job_name],
        name,
        own,
        Watch::NameDialogs,
    )?;
    let bytes = receiver.receive(RECEIVE_TIMEOUT);
    // A dialog still up once the job has arrived is waited for, then answered.
    let started = Instant::now();
    while !dialog_text(own).is_empty() && started.elapsed() < DIALOG_SETTLE {
        thread::sleep(Duration::from_millis(500));
    }
    if !dialog_text(own).is_empty() {
        eprintln!("{}", describe_dialogs());
        return Err(answer_print_dialog(name, own));
    }
    close_by_name(name);
    let bytes = bytes.map_err(|source| ExportError::Io {
        path: port(),
        source,
    })?;
    if !bytes.starts_with(b"%PDF") {
        return Err(ExportError::NoPdf);
    }
    std::fs::write(pdf, &bytes).map_err(|source| ExportError::Io {
        path: pdf.to_path_buf(),
        source,
    })?;
    Ok(said)
}

/// How long a dialog may stay up after the job has arrived before it is answered.
const DIALOG_SETTLE: Duration = Duration::from_secs(15);

/// What a dialog seen while a script runs means.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Watch {
    /// A prompt the open raised: the script is stopped and the dialog answered.
    AnswerDialogs,
    /// Seen while `print out` runs: named in the account once, and the script runs on.
    NameDialogs,
}

/// Answers the dialog that is up during a print. A dialog with no text has the repair prompt's
/// shape, which cancel-dialog would answer with Return (choosing 「복구」), so it gets Escape
/// posted to `PowerPoint`'s process instead, and one that stays stops the run. A dialog with
/// text goes to cancel-dialog, which presses its Cancel button.
fn answer_print_dialog(name: &str, own: &[String]) -> ExportError {
    let text = dialog_text(own);
    if text != "EMBEDDED" {
        return answer_dialog(name, own);
    }
    let _ = osascript_out(ESCAPE_SCRIPT, &[]);
    thread::sleep(Duration::from_secs(2));
    close_by_name(name);
    let cleared = dialog_text(own).is_empty();
    eprintln!(
        "a dialog without text got Escape; {}",
        if cleared { "it is gone" } else { "it stayed" }
    );
    ExportError::Dialog { text, cleared }
}

/// The dialogs `PowerPoint` lists, described by [`DESCRIBE_DIALOGS_SCRIPT`], and its windows
/// on screen.
fn describe_dialogs() -> String {
    let listed = osascript_out(DESCRIBE_DIALOGS_SCRIPT, &[]).unwrap_or_default();
    let on_screen = screen_windows_program()
        .and_then(|program| screen_windows(&program))
        .map(|windows| windows.join(", "))
        .unwrap_or_default();
    format!("{listed} on screen: {on_screen}")
}

/// Runs one script against the presentation `name`, looking for a dialog every two seconds,
/// and returns what it printed. A script still running after [`PRINT_TIMEOUT`] is killed by
/// its pid and the deck closed.
fn run_watched(
    script: &str,
    args: &[&str],
    name: &str,
    own: &[String],
    watch: Watch,
) -> Result<String, ExportError> {
    let mut child = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| ExportError::Spawn {
            program: "osascript",
            source,
        })?;
    let started = Instant::now();
    let mut checked = Instant::now();
    let mut named = false;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|source| ExportError::Spawn {
            program: "osascript",
            source,
        })? {
            break status;
        }
        if checked.elapsed() >= Duration::from_secs(2) {
            checked = Instant::now();
            if !dialog_text(own).is_empty() {
                match watch {
                    Watch::AnswerDialogs => {
                        eprintln!("{}", describe_dialogs());
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(answer_print_dialog(name, own));
                    }
                    Watch::NameDialogs if !named => {
                        named = true;
                        eprintln!("while printing {name}: {}", describe_dialogs().trim());
                    }
                    Watch::NameDialogs => {}
                }
            }
        }
        if started.elapsed() > PRINT_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            eprintln!("{}", describe_dialogs());
            if !dialog_text(own).is_empty() {
                return Err(answer_print_dialog(name, own));
            }
            close_by_name(name);
            return Err(ExportError::TimedOut);
        }
        thread::sleep(Duration::from_millis(200));
    };
    let mut said = String::new();
    let mut complaint = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        let _ = pipe.read_to_string(&mut said);
    }
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut complaint);
    }
    if watch == Watch::AnswerDialogs && !dialog_text(own).is_empty() {
        eprintln!("{}", describe_dialogs());
        return Err(answer_print_dialog(name, own));
    }
    if !status.success() {
        close_by_name(name);
        return Err(ExportError::Script(complaint.trim().to_string()));
    }
    Ok(said.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_output_reads_back_by_its_name() {
        for (name, output) in OUTPUTS {
            assert_eq!(PrintOutput::parse(name), Ok(output));
            assert_eq!(output.as_str(), name);
        }
        assert!(PrintOutput::parse("handouts-1").is_err());
        assert!(PrintOutput::parse("outline").is_err());
    }

    #[test]
    fn a_job_list_reads_back_what_was_written() {
        let jobs = vec![
            PrintJob {
                deck: PathBuf::from("/decks/a b.pptx"),
                output: PrintOutput::Notes,
                pdfs: vec![PathBuf::from("/out/1.pdf"), PathBuf::from("/out/2.pdf")],
            },
            PrintJob {
                deck: PathBuf::from("/decks/c.pptx"),
                output: PrintOutput::Handouts(Handouts::Nine),
                pdfs: vec![PathBuf::from("/out/3.pdf")],
            },
        ];
        assert_eq!(read_jobs(&write_jobs(&jobs)), Ok(jobs));
        assert!(
            read_jobs("notes\t/decks/a.pptx\n").is_err(),
            "a job without a PDF"
        );
        assert!(read_jobs("outline\t/decks/a.pptx\t/out/1.pdf\n").is_err());
    }

    #[test]
    fn only_a_deck_in_this_runs_job_folder_is_its_own() {
        let folder = Path::new("/c/typeslides-powerpoint/reference-42");
        assert!(own_copy(
            "/c/typeslides-powerpoint/reference-42/0-notes.pptx",
            folder
        ));
        assert!(!own_copy("/c/typeslides-powerpoint/reference-42", folder));
        assert!(!own_copy(
            "/c/typeslides-powerpoint/reference-421/0-notes.pptx",
            folder
        ));
        assert!(!own_copy(
            "/c/typeslides-powerpoint/open-24852/deck.pptx",
            folder
        ));
        assert!(!own_copy(
            "/c/typeslides-powerpoint/w5-notes-probe/notes.pptx",
            folder
        ));
        assert!(!own_copy(
            "/c/typeslides-powerpoint/reference-42/sub/deck.pptx",
            folder
        ));
        assert!(!own_copy("/Users/someone/Documents/talk.pptx", folder));
    }

    #[test]
    fn the_default_queue_is_read_in_any_language() {
        assert_eq!(
            default_queue("시스템 기본 대상: _192_168_0_250\n").as_deref(),
            Some("_192_168_0_250")
        );
        assert_eq!(
            default_queue("system default destination: Office\n").as_deref(),
            Some("Office")
        );
        assert_eq!(default_queue("no system default destination\n"), None);
    }

    #[test]
    fn the_queue_name_is_read_quoted_or_bare() {
        let quoted = "copies=1 device-uri=socket://127.0.0.1:49631 printer-info='TypeSlides reference (to the reference tool)' printer-is-shared=true";
        assert_eq!(
            printer_info(quoted).as_deref(),
            Some("TypeSlides reference (to the reference tool)")
        );
        assert_eq!(
            printer_info("printer-info=Reference printer-location").as_deref(),
            Some("Reference")
        );
        assert_eq!(printer_info("copies=1"), None);
    }
}
