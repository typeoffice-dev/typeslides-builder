#!/bin/bash
# Usage: run.sh <job-dir> <out-dir> '<steps json>' <virtual-display binary>. <job-dir> is inside
# PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>).
# Writes the probe deck, builds the input tool, then holds the end-to-end lane's display lock and the
# PowerPoint lock for the burst: a 1600 x 900 display is added (<virtual-display binary> is the lane's
# desktop/virtual-display.m built), the show starts with its presenter view and the steps run
# (probe.py). Pictures go to <out-dir>.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
job="$(cd "${1:?job dir}" && pwd)"
out="$(mkdir -p "${2:?out dir}" && cd "$2" && pwd)"
python3 -I "$here/make_deck.py" "$job/pm.pptx" || exit 2
python3 -I "$here/../lib/powerpoint.py" tool "$here/../ink-keep/input.swift" "$job/input" || exit 2
PRESENTER_JOB="$job" PRESENTER_INPUT="$job/input" PRESENTER_DISPLAY="${4:?display binary}" \
  lockf -t 1700 /tmp/typeoffice-e2e-desktop.lock \
  lockf -t 600 /tmp/typeoffice-powerpoint.lock python3 -I "$here/probe.py" "$out" "${3:?steps}"
status=$?
rm -f -- "${job:?}/input"
exit $status
