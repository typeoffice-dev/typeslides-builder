#!/bin/bash
# Makes TypeSlides_Reference the printer PowerPoint prints to for the length of one command,
# and puts everything back on any exit.
#
#   print-switch.sh <timeout-seconds> <command> [<argument>...]
#
# PowerPoint's `print out` goes to the default printer: its `active printer` is read-only and
# it ignores `print to file`. So for the seconds one print takes, this script records the
# default printer (`~/.cups/lpoptions`, byte for byte) and the `org.cups.PrintingPrefs`
# domain, pauses every other queue so nothing can reach a real printer, makes the reference
# queue the default (and turns off macOS's 「use the last printer」 preference, which would
# otherwise send the job to the printer used last), runs the command in the background, kills
# it by its pid after the timeout, and restores the recorded state from a trap. The restore
# checks that the default is back and that no job is queued on any paused queue, and cancels
# such a job by its id (and says so) if one ever lands there.
#
# The caller holds the PowerPoint lock and listens on the reference queue's port before it
# runs this. Exit status: the command's, 124 on a timeout, 3 when the restore found a
# problem.

set -u

REFERENCE=TypeSlides_Reference

if [ "$#" -lt 2 ]; then
    echo "usage: print-switch.sh <timeout-seconds> <command> [<argument>...]" >&2
    exit 2
fi
timeout=$1
shift

if ! lpstat -p "$REFERENCE" >/dev/null 2>&1; then
    echo "the printer queue $REFERENCE is not installed (testing/reference/README.md)" >&2
    exit 2
fi

state=$(mktemp -d "${TMPDIR:-/tmp}/print-switch.XXXXXX") || exit 2
had_lpoptions=0
if [ -f "$HOME/.cups/lpoptions" ]; then
    cp -p "$HOME/.cups/lpoptions" "$state/lpoptions" || exit 2
    had_lpoptions=1
fi
had_prefs=0
if defaults export org.cups.PrintingPrefs "$state/prefs.plist" 2>/dev/null; then
    had_prefs=1
fi
# `defaults import` sets the keys the export holds and leaves a key it lacks, so the one key
# written here is restored on its own.
use_last=$(defaults read org.cups.PrintingPrefs UseLastPrinter 2>/dev/null)
before_default=$(lpstat -d 2>/dev/null)
# Jobs already queued are somebody else's and are never cancelled here.
before_jobs=" $(lpstat -o 2>/dev/null | awk '{ print $1 }' | tr '\n' ' ') "
# Every installed queue but the reference one: the destinations `lpstat -e` names that have a
# device (`lpstat -v`). A printer macOS only discovered on the network has none and is never
# created or paused here; its queue is still checked for jobs on the way out. (`lpstat`'s
# wording follows the system language whatever the locale, so only the names are read.)
paused=()
discovered=()
while IFS= read -r queue; do
    [ -z "$queue" ] || [ "$queue" = "$REFERENCE" ] && continue
    if [ -n "$(lpstat -v "$queue" 2>/dev/null)" ]; then
        paused+=("$queue")
    else
        discovered+=("$queue")
    fi
done < <(lpstat -e 2>/dev/null)
child=

restore() {
    local status=$?
    trap - EXIT INT TERM HUP
    if [ -n "$child" ] && kill -0 "$child" 2>/dev/null; then
        kill "$child" 2>/dev/null
        wait "$child" 2>/dev/null
    fi
    local problem=0 queue job jobs
    # A job on a paused queue is cancelled before the queue is enabled again, which would
    # otherwise print it.
    for queue in ${paused[@]+"${paused[@]}"} ${discovered[@]+"${discovered[@]}"}; do
        jobs=$(lpstat -o "$queue" 2>/dev/null | awk '{ print $1 }')
        for job in $jobs; do
            case "$before_jobs" in *" $job "*) continue ;; esac
            cancel "$job"
            echo "print-switch: a job reached $queue and was cancelled: $job" >&2
            problem=1
        done
    done
    if [ "$had_lpoptions" = 1 ]; then
        cp -p "$state/lpoptions" "$HOME/.cups/lpoptions"
    else
        rm -f "$HOME/.cups/lpoptions"
    fi
    if [ "$had_prefs" = 1 ]; then
        defaults import org.cups.PrintingPrefs "$state/prefs.plist"
    else
        defaults delete org.cups.PrintingPrefs 2>/dev/null
    fi
    if [ -z "$use_last" ]; then
        defaults delete org.cups.PrintingPrefs UseLastPrinter 2>/dev/null
    else
        defaults write org.cups.PrintingPrefs UseLastPrinter -bool "$use_last"
    fi
    if [ "$(defaults read org.cups.PrintingPrefs UseLastPrinter 2>/dev/null)" != "$use_last" ]; then
        echo "print-switch: UseLastPrinter is not back to '$use_last'" >&2
        problem=1
    fi
    for queue in ${paused[@]+"${paused[@]}"}; do
        cupsenable "$queue" || problem=1
    done
    local after_default
    after_default=$(lpstat -d 2>/dev/null)
    if [ "$after_default" != "$before_default" ]; then
        echo "print-switch: the default printer is not back: before '$before_default', after '$after_default'" >&2
        problem=1
    fi
    echo "print-switch: restored; $after_default" >&2
    rm -rf "$state"
    if [ "$problem" = 1 ] && [ "$status" = 0 ]; then
        status=3
    fi
    exit "$status"
}
trap restore EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

for queue in ${paused[@]+"${paused[@]}"}; do
    cupsdisable "$queue" || exit 2
done
lpoptions -d "$REFERENCE" >/dev/null || exit 2
defaults write org.cups.PrintingPrefs UseLastPrinter -bool false || exit 2

"$@" &
child=$!
waited=0
while kill -0 "$child" 2>/dev/null; do
    if [ "$waited" -ge "$timeout" ]; then
        echo "print-switch: the command took longer than ${timeout}s and was stopped (pid $child)" >&2
        kill "$child" 2>/dev/null
        wait "$child" 2>/dev/null
        child=
        exit 124
    fi
    sleep 1
    waited=$((waited + 1))
done
wait "$child"
result=$?
child=
exit "$result"
