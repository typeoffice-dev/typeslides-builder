#!/bin/bash
# Usage: ./run.sh <out-dir>. For each case deck make_cases.py wrote (part, relative, whole), twice:
# under the PowerPoint lock, in a job folder inside PowerPoint's container holding the deck and
# linked.pptx beside it, open the deck and save it as a presentation beside it (saved.pptx) or in
# a folder below it (sub/saved.pptx), with link-forms/save.applescript; then read PowerPoint's
# on-screen windows. A prompt still up is captured (<case>-<where>-prompt.png), cancelled with
# Escape posted to PowerPoint's process and recorded. One line per run goes to
# <out-dir>/results.txt, each saved deck to <out-dir>/<case>-<where>.saved.pptx.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
export out here probes
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  : > "$out/results.txt"
  for deck in part relative whole; do
    for where in beside below; do
      job="deck-file-links-$deck-$where-$$"
      dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
      mkdir -p "$dir/sub"
      cp "$out/$deck.pptx" "$dir/$deck.pptx"
      cp "$out/linked.pptx" "$dir/linked.pptx"
      python3 -I "$here/make_cases.py" --fill "$dir/$deck.pptx" "$dir"
      case "$where" in beside) saved="$dir/saved.pptx" ;; *) saved="$dir/sub/saved.pptx" ;; esac
      typeslides_ppt_refuse_if_blocked "$deck.pptx" || exit 3
      opened=$(osascript "$probes/link-forms/save.applescript" "$dir/$deck.pptx" "$job" "$saved" 2>&1)
      sleep 2
      screen=$(typeslides_ppt_screen | tr "\n" ";")
      if [ -n "$screen" ]; then
        screencapture -x -o -l "$(swift "$probes/link-forms/prompt-window.swift" 2>/dev/null)" "$out/$deck-$where-prompt.png" 2>/dev/null
        typeslides_ppt_escape
        sleep 2
      fi
      osascript "$probes/cancel-dialog.applescript" "$deck.pptx" > /dev/null 2>&1
      left=$(osascript -e "tell application \"Microsoft PowerPoint\" to get name of every presentation" 2>&1)
      size=$(stat -f%z "$saved" 2>/dev/null || echo none)
      echo "$deck $where | dir: $dir | opened: $opened | screen: $screen | saved bytes: $size | left: $left" >> "$out/results.txt"
      if [ "$size" != none ] && [ "$size" != 0 ]; then cp "$saved" "$out/$deck-$where.saved.pptx"; fi
      case "$left" in *"$deck"*|*saved*) echo "deck left open: $left" >> "$out/results.txt"; exit 1 ;; esac
      rm -rf "${dir:?}"
    done
  done
'
