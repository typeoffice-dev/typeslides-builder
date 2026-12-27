# shellcheck shell=bash
# Sourced by every shell script under testing/ that drives PowerPoint
# (testing/powerpoint-probes/check_lock.py fails on one that does not). It holds the machine-wide PowerPoint lock and leaves no deck of the script's behind:
#
#   . "<repo>/testing/powerpoint-probes/lib/powerpoint.sh"
#   typeslides_ppt_lock "$@"              # first thing: re-runs the script under the lock unless held
#   typeslides_ppt_locked <command...>    # or: one command (not a shell function) under the lock; a
#                                 # `bash -c` body sources "$TYPESLIDES_PPT_LIB/powerpoint.sh" and calls
#                                 # typeslides_ppt_lock, which then only installs the exit path
#   typeslides_ppt_launch                 # starts PowerPoint hidden when it is not running
#   typeslides_ppt_keep_awake             # with $TYPESLIDES_POWERPOINT_AWAKE set: at its usual speed to
#                                 # the script's end (the caller holds the screen lock too)
#   typeslides_ppt_refuse_if_blocked <deck>... || exit 3   # BLOCKED: a dialog up, or the deck open
#   typeslides_ppt_watch <deck>...        # decks (by file name) closed on every way out
#   typeslides_ppt_osascript <seconds> <out file> <osascript arguments...>   # 124 when stopped
#   typeslides_ppt_tool <tool.swift> <out> || exit 1   # an input tool built with events.swift
#   typeslides_ppt_close_left || exit 4   # closes and watches the decks now
#
# typeslides_ppt_lock also installs the exit path: on any exit (an error, a signal, the end) it waits for
# an operation left running by a run that was stopped or answered -1712 (the output file named
# by typeslides_ppt_pending stops growing, or the deck's presentation closes, or PowerPoint answers
# again; at most $TYPESLIDES_PPT_PENDING_LIMIT s, 600 by default), then closes every presentation of the
# watched decks, PowerPoint's repaired copies ("<deck>  -  복구됨") among them, without saving,
# and watches until none has named a deck for 10 s. A deck still there prints STUCK and makes
# the exit status 4. The lock is not reentrant: a script started by a holder sees the marker
# $TYPESLIDES_POWERPOINT_LOCK_HOLDER (or an ancestor lockf on the lock) and does not take it again. The
# work is done by powerpoint.py's command line, so the shell and Python scripts share one copy.

# Exported so a command run by typeslides_ppt_locked (a `bash -c` body) can source this file again.
TYPESLIDES_PPT_LIB="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export TYPESLIDES_PPT_LIB
TYPESLIDES_PPT_LOCK="${TYPESLIDES_POWERPOINT_LOCK:-/tmp/typeoffice-powerpoint.lock}"
TYPESLIDES_PPT_WAIT="${TYPESLIDES_POWERPOINT_LOCK_WAIT:-1800}"
TYPESLIDES_PPT_STATE=""
TYPESLIDES_PPT_KEEPER=""

_typeslides_ppt() {
  python3 -I "$TYPESLIDES_PPT_LIB/powerpoint.py" "$@"
}

# Runs a powerpoint.py command with the watched decks appended.
_typeslides_ppt_with_decks() {
  local decks=() n
  if [ -n "$TYPESLIDES_PPT_STATE" ] && [ -f "$TYPESLIDES_PPT_STATE/decks" ]; then
    while IFS= read -r n; do
      [ -n "$n" ] && decks+=("$n")
    done < "$TYPESLIDES_PPT_STATE/decks"
  fi
  _typeslides_ppt "$@" ${decks[@]+"${decks[@]}"}
}

# Builds the input tool $1 into $2 together with events.swift, unless it is newer than both.
typeslides_ppt_tool() {
  _typeslides_ppt tool "$1" "$2"
}

# Whether this process runs under a holder of the lock.
typeslides_ppt_held() {
  _typeslides_ppt held
}

typeslides_ppt_lock() {
  if ! typeslides_ppt_held; then
    if [ ! -f "$0" ]; then
      echo "typeslides_ppt_lock: the PowerPoint lock is not held and $0 is not a script to run again under it" >&2
      exit 2
    fi
    export TYPESLIDES_POWERPOINT_LOCK_HOLDER="$$:$0"
    exec lockf -k -t "$TYPESLIDES_PPT_WAIT" "$TYPESLIDES_PPT_LOCK" /bin/bash "$0" "$@"
  fi
  [ -n "$TYPESLIDES_PPT_STATE" ] && return 0
  TYPESLIDES_PPT_STATE="$(mktemp -d "${TMPDIR:-/tmp}/typeslides-ppt.XXXXXX")" || exit 2
  : > "$TYPESLIDES_PPT_STATE/decks"
  : > "$TYPESLIDES_PPT_STATE/closed"
  trap _typeslides_ppt_exit EXIT
  trap 'exit 129' HUP
  trap 'exit 130' INT
  trap 'exit 143' TERM
}

typeslides_ppt_locked() {
  if typeslides_ppt_held; then
    "$@"
    return
  fi
  TYPESLIDES_POWERPOINT_LOCK_HOLDER="$$:$0" lockf -k -t "$TYPESLIDES_PPT_WAIT" "$TYPESLIDES_PPT_LOCK" "$@"
}

_typeslides_ppt_need_session() {
  if [ -z "$TYPESLIDES_PPT_STATE" ]; then
    echo "$1: call typeslides_ppt_lock first" >&2
    exit 2
  fi
}

typeslides_ppt_watch() {
  _typeslides_ppt_need_session typeslides_ppt_watch
  local deck name
  for deck in "$@"; do
    name="$(basename "$deck")"
    grep -qxF -- "$name" "$TYPESLIDES_PPT_STATE/decks" || printf '%s\n' "$name" >> "$TYPESLIDES_PPT_STATE/decks"
  done
}

# PowerPoint's pid now (never kept: PowerPoint is relaunched now and then).
typeslides_ppt_pid() {
  _typeslides_ppt pid
}

typeslides_ppt_launch() {
  _typeslides_ppt launch
}

# Keeps PowerPoint at its usual speed until the script ends or somebody is at the machine
# (`keep_awake` of powerpoint.py), when $TYPESLIDES_POWERPOINT_AWAKE is set: its windows show meanwhile,
# so whoever sets it holds the screen lock as well.
typeslides_ppt_keep_awake() {
  _typeslides_ppt_need_session typeslides_ppt_keep_awake
  [ -n "${TYPESLIDES_POWERPOINT_AWAKE:-}" ] || return 0
  python3 -I "$TYPESLIDES_PPT_LIB/powerpoint.py" keep-awake >/dev/null 2>&1 &
  TYPESLIDES_PPT_KEEPER=$!
}

# Posts Escape to PowerPoint's process alone, looked up now.
typeslides_ppt_escape() {
  _typeslides_ppt escape
}

# PowerPoint's on-screen windows (../screen-windows.swift), which still hold a prompt
# accessibility does not list; nothing when there is none.
typeslides_ppt_screen() {
  _typeslides_ppt screen
}

# A dialog's text, EMBEDDED for a text-less one, UNREADABLE, or nothing; text-less dialogs titled
# with a watched deck are the deck's own window in a PowerPoint started hidden and are skipped.
typeslides_ppt_dialog() {
  local decks=() n
  if [ -n "$TYPESLIDES_PPT_STATE" ]; then
    while IFS= read -r n; do
      [ -n "$n" ] && decks+=(--exclude "$n")
    done < "$TYPESLIDES_PPT_STATE/decks"
  fi
  _typeslides_ppt dialog ${decks[@]+"${decks[@]}"}
}

# Prints BLOCKED and returns 3 when PowerPoint cannot take the decks named (and the watched ones)
# now: a path no file stands at, a dialog already up, PowerPoint modal, or a presentation of one of
# them already open. A deck to open is named by its path, one still to be written by its name alone.
typeslides_ppt_refuse_if_blocked() {
  local said
  said="$(_typeslides_ppt_with_decks blocked "$@")"
  if [ -n "$said" ]; then
    echo "$said"
    return 3
  fi
}

# Marks an operation as still running in PowerPoint (a run that was stopped or answered -1712);
# the exit path, or the next typeslides_ppt_close_left, waits for it. The argument names the file the
# operation writes, when it writes one.
typeslides_ppt_pending() {
  _typeslides_ppt_need_session typeslides_ppt_pending
  : > "$TYPESLIDES_PPT_STATE/pending"
  [ -n "${1:-}" ] && printf '%s\n' "$1" > "$TYPESLIDES_PPT_STATE/pending-output"
  return 0
}

# Runs osascript in the background with its output and errors in <out file>, and stops it after
# <seconds>. Returns its status, or 124 when it was stopped; a stop or an AppleEvent timeout
# (-1712) marks the run pending ($TYPESLIDES_PPT_PENDING_OUTPUT names the file the operation writes).
typeslides_ppt_osascript() {
  local seconds="$1" out="$2" pid status=124
  shift 2
  osascript "$@" > "$out" 2>&1 &
  pid=$!
  for _ in $(seq 1 "$seconds"); do
    if ! kill -0 "$pid" 2>/dev/null; then
      wait "$pid"
      status=$?
      break
    fi
    sleep 1
  done
  if kill -0 "$pid" 2>/dev/null; then
    kill "$pid" 2>/dev/null
    wait "$pid" 2>/dev/null
    status=124
  fi
  if [ "$status" -eq 124 ] || grep -q -e '-1712' "$out" 2>/dev/null; then
    typeslides_ppt_pending "${TYPESLIDES_PPT_PENDING_OUTPUT:-}"
  fi
  return "$status"
}

# Closes the watched decks' presentations after any pending operation, watches until none is
# left, and forgets them. Returns 4 when one is still there.
typeslides_ppt_close_left() {
  _typeslides_ppt_need_session typeslides_ppt_close_left
  [ -s "$TYPESLIDES_PPT_STATE/decks" ] || return 0
  if [ -f "$TYPESLIDES_PPT_STATE/pending" ]; then
    local output=""
    [ -s "$TYPESLIDES_PPT_STATE/pending-output" ] && output="$(cat "$TYPESLIDES_PPT_STATE/pending-output")"
    _typeslides_ppt_with_decks wait-pending ${output:+--output "$output"} --limit "${TYPESLIDES_PPT_PENDING_LIMIT:-600}"
    rm -f -- "$TYPESLIDES_PPT_STATE/pending" "$TYPESLIDES_PPT_STATE/pending-output"
  fi
  if _typeslides_ppt_with_decks close --closed-log "$TYPESLIDES_PPT_STATE/closed"; then
    : > "$TYPESLIDES_PPT_STATE/decks"
    return 0
  fi
  return 4
}

# The first repaired copy ("<deck>  -  복구됨") the script closed, if any.
typeslides_ppt_closed_repaired() {
  _typeslides_ppt_need_session typeslides_ppt_closed_repaired
  grep -m 1 "복구됨" "$TYPESLIDES_PPT_STATE/closed"
}

_typeslides_ppt_exit() {
  local status=$?
  trap - EXIT
  if [ -n "$TYPESLIDES_PPT_KEEPER" ]; then
    kill "$TYPESLIDES_PPT_KEEPER" 2>/dev/null
    wait "$TYPESLIDES_PPT_KEEPER" 2>/dev/null
  fi
  if ! typeslides_ppt_close_left; then
    echo "STUCK: a window of $(tr '\n' ' ' < "$TYPESLIDES_PPT_STATE/decks")is still open in PowerPoint"
    status=4
  fi
  rm -f -- "${TYPESLIDES_PPT_STATE:?}/decks" "${TYPESLIDES_PPT_STATE:?}/closed" "${TYPESLIDES_PPT_STATE:?}/pending" \
    "${TYPESLIDES_PPT_STATE:?}/pending-output"
  rmdir -- "${TYPESLIDES_PPT_STATE:?}" 2>/dev/null
  exit "$status"
}
