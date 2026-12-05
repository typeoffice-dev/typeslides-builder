#!/bin/bash
# Usage: run.sh <out.pptx>. Exports deck.tsx with `typeslides export` (TYPECORE_FONTS set, `typeslides` on PATH
# or in $SG) beside copies of the feature deck's theme.ts, check.tsx and masters/, has PowerPoint
# open it from a job folder inside its container and save a copy, and writes that copy to
# <out.pptx>. The PowerPoint part runs under the machine-wide lock $TYPESLIDES_POWERPOINT_LOCK
# (/tmp/typeoffice-powerpoint.lock by default) and closes the deck on every way out
# (../lib/powerpoint.sh).
set -eu
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/wait-written.sh"
. "$probes/lib/powerpoint.sh"
deck="$here/../../feature-deck/deck"
cli="${TYPESLIDES_CLI:-typeslides}"
stage="$(mktemp -d)"
cp "$here/deck.tsx" "$deck/theme.ts" "$deck/check.tsx" "$stage/"
cp -R "$deck/masters" "$stage/masters"
"$cli" export "$stage" "$stage/diagram-cache.pptx"
job_name="typeslides-diagram-cache-$$"
job="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job_name"
mkdir -p "$job"
cp "$stage/diagram-cache.pptx" "$job/diagram-cache.pptx"
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_launch
  typeslides_ppt_refuse_if_blocked diagram-cache.pptx saved.pptx || exit 3
  typeslides_ppt_watch diagram-cache.pptx saved.pptx
  TYPESLIDES_PPT_PENDING_OUTPUT="$2/saved.pptx" typeslides_ppt_osascript 120 "$2/save.out" "$1/save_copy.applescript" \
    "$2/diagram-cache.pptx" "$2/saved.pptx" "$3"
  status=$?
  cat "$2/save.out"
  exit $status
' _ "$here" "$job" "$job_name"
wait_written "$job/saved.pptx" || { echo "saved copy not written; job folder kept: $job"; exit 1; }
cp "$job/saved.pptx" "$out"
rm -r "$job" "$stage"
