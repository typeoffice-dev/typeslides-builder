#!/bin/bash
# Usage: ./run.sh <out-dir> [--open-only]. For each <out-dir>/<deck>.pptx that make_cases.py wrote:
# under the PowerPoint lock, in a job folder inside PowerPoint's container, open it and save it as a
# presentation (save.applescript), or with --open-only open it and wait ten seconds
# (open.applescript); then read PowerPoint's on-screen windows. A prompt still up is captured
# (<deck>-prompt.png), cancelled with Escape posted to PowerPoint's process and recorded; the deck
# is closed by name. One line per deck goes to <out-dir>/results.txt, each saved deck to
# <out-dir>/<deck>.saved.pptx.
set -u
out="$1"
mode="${2:-save}"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
export out mode here probes
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  : > "$out/results.txt"
  for file in "$out"/*.pptx; do
    deck=$(basename "$file" .pptx)
    case "$deck" in *.saved) continue ;; esac
    job="link-forms-$deck-$$"
    dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
    mkdir -p "$dir"
    cp "$file" "$dir/$deck.pptx"
    typeslides_ppt_refuse_if_blocked "$deck.pptx" || exit 3
    if [ "$mode" = "--open-only" ]; then
      opened=$(osascript "$here/open.applescript" "$dir/$deck.pptx" "$job" 2>&1)
    else
      opened=$(osascript "$here/save.applescript" "$dir/$deck.pptx" "$job" "$dir/saved.pptx" 2>&1)
    fi
    sleep 2
    screen=$(typeslides_ppt_screen | tr "\n" ";")
    if [ -n "$screen" ]; then
      screencapture -x -o -l "$(swift "$here/prompt-window.swift" 2>/dev/null)" "$out/$deck-prompt.png" 2>/dev/null
      typeslides_ppt_escape
      sleep 2
    fi
    osascript "$probes/cancel-dialog.applescript" "$deck.pptx" > /dev/null 2>&1
    left=$(osascript -e "tell application \"Microsoft PowerPoint\" to get name of every presentation" 2>&1)
    size=$(stat -f%z "$dir/saved.pptx" 2>/dev/null || echo none)
    echo "$deck | opened: $opened | screen: $screen | saved bytes: $size | left: $left" >> "$out/results.txt"
    if [ "$size" != none ] && [ "$size" != 0 ]; then cp "$dir/saved.pptx" "$out/$deck.saved.pptx"; fi
    case "$left" in *"$deck"*|*saved*) echo "deck left open: $left" >> "$out/results.txt"; exit 1 ;; esac
    rm -rf "${dir:?}"
  done
'
