#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...), which the sandboxed app can
# write. Writes the decks, has PowerPoint open each and save a copy under the PowerPoint lock
# (a save still running after 120 s is stopped and its dialog cancelled; every deck closed on
# every way out, ../lib/powerpoint.sh), then reads every
# saved copy, with the dialog each open left behind ($dir/dialogs.txt), into readings.json.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
mkdir -p "$dir/saved"
: > "$dir/dialogs.txt"
python3 -I "$here/make_decks.py" "$dir" || exit 1
start=$(date +%s)
typeslides_ppt_locked /bin/bash -c '
  here="$1"; dir="$2"
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  . "$here/../wait-written.sh"
  typeslides_ppt_launch
  for name in $(python3 -I -c "import json,sys; print(\" \".join(json.load(open(sys.argv[1]))))" "$dir/cases.json"); do
    typeslides_ppt_refuse_if_blocked "$name.pptx" || exit 3
    typeslides_ppt_watch "$name.pptx"
    TYPESLIDES_PPT_PENDING_OUTPUT="$dir/saved/$name.pptx" typeslides_ppt_osascript 120 "$dir/$name.out" \
      "$here/../smartart-drawing/save_copy.applescript" "$dir/$name.pptx" "$dir/saved/$name.pptx" \
      "$name.pptx" "$name.pptx"
    if [ $? -ne 124 ]; then
      wait_written "$dir/saved/$name.pptx" || { echo "saved copy of $name not written; job folder kept: $dir"; exit 1; }
    fi
    echo "$name $(osascript "$here/../cancel-dialog.applescript" "$name.pptx")" >> "$dir/dialogs.txt"
    typeslides_ppt_close_left || exit 4
  done
' _ "$here" "$dir" || exit 1
echo "chartex-simple-forms: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir" "$here/readings.json"
