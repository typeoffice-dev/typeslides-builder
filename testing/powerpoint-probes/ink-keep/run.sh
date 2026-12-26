#!/bin/bash
# Usage: run.sh <job-dir> <out-dir>. <job-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>). Writes the probe
# deck there (make_deck.py), then under the PowerPoint lock: draws and keeps ink in a show
# (drive.py, `keep highlighter`), writes TypeSlides's keep of the same strokes with the builder's
# `keep_ink` example and reopens that (reopen.py). Readings go to <out-dir>.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
job="$(cd "${1:?job dir}" && pwd)"
out="$(mkdir -p "${2:?out dir}" && cd "$2" && pwd)"
repo="$(cd "$here/../../.." && pwd)"

python3 -I "$here/make_deck.py" "$job/ink-probe.pptx" || exit 2
python3 -I "$here/../lib/powerpoint.py" tool "$here/input.swift" "$job/input" || exit 2
(cd "$repo" && cargo run -q -p typeslides-doc --example keep_ink -- \
  "$job/ink-probe.pptx" "$job/typeslides-written.pptx" 0) || exit 2

typeslides_ppt_launch
INK_KEEP_INPUT="$job/input" HL_AT="${HL_AT:-1258,1138}" \
  python3 -I "$here/drive.py" "$job" ink-probe.pptx "$out/show" keep highlighter || exit 1
python3 -I "$here/reopen.py" "$job" typeslides-written.pptx "$out/written" || exit 1
rm -f -- "$job/input"
