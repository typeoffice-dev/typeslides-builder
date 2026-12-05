#!/bin/bash
# Usage: ./run.sh <work-dir> <deck.ppt>... <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...), which the sandboxed app can
# write. Copies each binary presentation there and has PowerPoint open it and save it as a PPTX
# (`<name>.pptx`, PowerPoint's own conversion) and as a PDF (`<name>.pdf`, its drawing) under the
# PowerPoint lock; a deck PowerPoint does not open prints the open's answer. Every deck is closed
# on every way out (../lib/powerpoint.sh).
set -u
dir="$1"; shift
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
mkdir -p "$dir"
for deck in "$@"; do cp -- "$deck" "$dir/"; done
names=()
for deck in "$@"; do names+=("$(basename "$deck" .ppt)"); done
job="$(basename "$dir")"
typeslides_ppt_locked /bin/bash -c '
  here="$1"; dir="$2"; job="$3"; shift 3
  . "$here/../lib/powerpoint.sh"
  typeslides_ppt_lock
  . "$here/../wait-written.sh"
  typeslides_ppt_launch
  for name in "$@"; do
    typeslides_ppt_refuse_if_blocked "$name.ppt" || exit 3
    typeslides_ppt_watch "$name.ppt"
    TYPESLIDES_PPT_PENDING_OUTPUT="$dir/$name.pptx" typeslides_ppt_osascript 200 "$dir/$name.out" \
      "$here/convert.applescript" "$dir/$name.ppt" "$dir/$name.pptx" "$dir/$name.pdf" "$job"
    if [ $? -eq 124 ]; then
      echo "TIMEOUT on $name: $(osascript "$here/../cancel-dialog.applescript" "$name.ppt")"
    elif wait_written "$dir/$name.pptx" "$dir/$name.pdf" 2>/dev/null; then
      echo "$name: saved"
    else
      echo "$name: not saved: $(tr "\n" " " < "$dir/$name.out")"
      osascript "$here/../cancel-dialog.applescript" "$name.ppt" >/dev/null 2>&1
    fi
    typeslides_ppt_close_left || exit 4
  done
' _ "$here" "$dir" "$job" "${names[@]}"
