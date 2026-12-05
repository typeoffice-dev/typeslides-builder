//! The machine-wide `PowerPoint` lock is not reentrant: a run started under a holder (a script
//! holding it through `testing/powerpoint-probes/lib`, or this tool's own `lockf`) must not take
//! it again, or it waits for ever.

use typeslides_reference::powerpoint::{held_by, locks_file, marker_holds};

const LOCK: &str = "/tmp/typeoffice-powerpoint.lock";

fn chain(entries: &[(u32, &str)]) -> Vec<(u32, String)> {
    entries.iter().map(|(p, c)| (*p, (*c).to_owned())).collect()
}

#[test]
fn a_lockf_on_the_lock_is_told_from_other_commands() {
    assert!(locks_file(
        "lockf -k /tmp/typeoffice-powerpoint.lock /bin/bash run.sh",
        LOCK
    ));
    assert!(locks_file(
        "/usr/bin/lockf -t 900 /tmp/typeoffice-powerpoint.lock python3 x.py",
        LOCK
    ));
    assert!(!locks_file(
        "lockf -k /tmp/other.lock /bin/bash run.sh",
        LOCK
    ));
    assert!(!locks_file(
        "bash -c lockf-like /tmp/typeoffice-powerpoint.lock",
        LOCK
    ));
}

#[test]
fn the_marker_holds_only_for_a_process_of_the_chain() {
    let ancestry = chain(&[
        (300, "reference render"),
        (200, "bash run.sh"),
        (100, "zsh"),
    ]);
    assert!(marker_holds("200:run.sh", &ancestry));
    assert!(!marker_holds("999:run.sh", &ancestry));
    assert!(!marker_holds("run.sh", &ancestry));
}

#[test]
fn a_run_under_a_locked_script_does_not_take_the_lock_again() {
    // `reference render` started by a script the helper re-ran under lockf.
    let under_lockf = chain(&[
        (300, "target/debug/reference render deck.pptx"),
        (200, "/bin/bash run.sh deck.pptx"),
        (
            150,
            "lockf -k -t 1800 /tmp/typeoffice-powerpoint.lock /bin/bash run.sh deck.pptx",
        ),
        (100, "zsh"),
    ]);
    assert!(held_by(None, &under_lockf, LOCK));
    // A holder that took the lock itself (flock in Python) names itself in the marker.
    let under_marker = chain(&[(300, "reference render"), (200, "python3 drive.py")]);
    assert!(held_by(Some("200:drive.py"), &under_marker, LOCK));
    // A lockf of this very process does not count: it is the lock being taken, not held.
    let own = chain(&[(
        300,
        "lockf -k /tmp/typeoffice-powerpoint.lock reference export",
    )]);
    assert!(!held_by(None, &own, LOCK));
    // Nothing holds it.
    assert!(!held_by(Some("999:gone"), &under_marker, LOCK));
}
