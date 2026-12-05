#!/bin/bash
# Usage: run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...), which the sandboxed app can write.
# Has PowerPoint make a new blank presentation (blank.pptx, the default master's fingerprint,
# and one-slide.pptx with a blank slide added), writes the probe deck over one-slide.pptx, has
# PowerPoint add a fade to every shape and save it (saved.pptx), and prints its build list.
# Each PowerPoint step holds /tmp/typeoffice-powerpoint.lock for its one deck; a step that
# fails or times out cancels any dialog, and every step closes its decks by name on every way out
# (../lib/powerpoint.sh).
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$here/.."
. "$probes/lib/powerpoint.sh"
mkdir -p "$dir"

# step <script> <deck names to close...> -- <script args...>
step() {
  local script="$1"; shift
  local names=()
  while [ "$1" != "--" ]; do names+=("$1"); shift; done
  shift
  typeslides_ppt_locked /bin/bash -c '
    script="$1"; probes="$2"; n="$3"; shift 3
    names=("${@:1:$n}"); shift "$n"
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    typeslides_ppt_lock
    typeslides_ppt_launch
    typeslides_ppt_refuse_if_blocked "${names[@]}" || exit 3
    typeslides_ppt_watch "${names[@]}"
    out=$(mktemp)
    typeslides_ppt_osascript 120 "$out" "$script" "$@"
    status=$?
    cat "$out"
    rm -f -- "$out"
    if [ $status -ne 0 ]; then
      osascript "$probes/cancel-dialog.applescript" "${names[@]}" >/dev/null 2>&1
    fi
    typeslides_ppt_close_left || status=4
    shown="$(typeslides_ppt_screen)"
    if [ -n "$shown" ]; then
      echo "a PowerPoint window is still on screen after $(basename "$script"): $shown" >&2
    fi
    exit $status
  ' _ "$script" "$probes" "${#names[@]}" "${names[@]}" "$@"
}

# PowerPoint 16.114's save can return before the file is written: a file counts once it
# exists and its size holds across two reads.
written() {
  local last=-1 size
  for _ in $(seq 1 30); do
    size=$(stat -f %z "$1" 2>/dev/null || echo 0)
    [ "$size" -gt 0 ] && [ "$size" = "$last" ] && return 0
    last=$size
    sleep 1
  done
  echo "PowerPoint wrote no $(basename "$1")"
  return 1
}

if [ ! -s "$dir/one-slide.pptx" ]; then
  step "$here/blank.applescript" one-slide.pptx blank.pptx -- "$dir/blank.pptx" "$dir/one-slide.pptx" one-slide.pptx || exit 1
fi
written "$dir/blank.pptx" && written "$dir/one-slide.pptx" || exit 1
python3 -I "$here/make_deck.py" "$dir/one-slide.pptx" "$dir/probe.pptx" || exit 1
step "$here/measure.applescript" probe.pptx saved.pptx -- "$dir/probe.pptx" "$dir/saved.pptx" probe.pptx saved.pptx || exit 1
written "$dir/saved.pptx" || exit 1
python3 -I "$here/extract.py" "$dir/saved.pptx"
