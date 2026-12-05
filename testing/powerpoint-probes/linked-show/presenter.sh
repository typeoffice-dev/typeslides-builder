#!/bin/bash
# Usage: ./presenter.sh <job-dir> <shots-dir> <virtual-display binary>. <job-dir> is inside
# PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>).
# Writes the decks, builds the mouse tool, then holds the end-to-end lane's display lock and the
# PowerPoint lock while presenter.py shows links.pptx with its presenter view beside an added
# 1600 x 900 display (<virtual-display binary> is the viewer end-to-end lane's
# desktop/virtual-display.m built) and presses its file link on the added display.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
job="$(mkdir -p "${1:?job dir}" && cd "$1" && pwd)"
shots="$(mkdir -p "${2:?shots dir}" && cd "$2" && pwd)"
python3 -I "$here/make_decks.py" "$job" || exit 2
mouse="$here/../../../target/probes/mouse"
if [ ! -x "$mouse" ]; then
  mkdir -p "$(dirname "$mouse")" && swiftc -O -o "$mouse" "$here/../shape-editing/mouse.swift" || exit 2
fi
lockf -t 1700 /tmp/typeoffice-e2e-desktop.lock \
  lockf -t 1700 /tmp/typeoffice-powerpoint.lock python3 -I "$here/presenter.py" "$job" "$shots" "$mouse" "${3:?display binary}"
exit $?
