#!/bin/bash
# Usage: run.sh <out> [copy] [paste]
# Builds the probe deck (make_deck.py, then `typeslides export` from target/debug), compiles the
# pasteboard tool and runs probe.py, which takes the PowerPoint lock per deck. PowerPoint stays
# hidden: copies and pastes go through AppleScript.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
root="$here/../../.."
job="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/clipboard"
out="$(mkdir -p "$1" && cd "$1" && pwd)"
shift
mkdir -p "$job" "$out/tools"
swiftc -O -o "$out/tools/pasteboard" "$here/pasteboard.swift" || exit 1
python3 -I "$here/make_deck.py" "$job" || exit 1
"$root/target/debug/typeslides" export "$job/deck" "$job/source.pptx" || exit 1
python3 -I "$here/probe.py" "$job" "$out" "$@"
status=$?
# A deck PowerPoint may still be closing is left for the next run to remove.
"$root/target/probes/screen-windows" 2>/dev/null
exit $status
