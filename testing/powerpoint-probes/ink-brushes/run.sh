#!/bin/bash
# Usage: run.sh <job-dir> <out-dir> <name>... <job-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>). Writes the ink keep
# probe's deck and TypeSlides's keep of its strokes as the base, one brush probe deck per name
# (brushes.py), then under the PowerPoint lock opens each once (brush_run.py, the part's picture
# too). Names: pressure tips fit raster alpha tilt pen-hl hl-pen pen-t t-pen; pencil, galaxy,
# rainbow, gold and wchan are the decks PowerPoint 16.114 does not open (README.md).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
job="$(cd "${1:?job dir}" && pwd)"
out="$(mkdir -p "${2:?out dir}" && cd "$2" && pwd)"
shift 2
repo="$(cd "$here/../../.." && pwd)"

python3 -I "$here/../ink-keep/make_deck.py" "$job/ink-probe.pptx" || exit 2
(cd "$repo" && cargo run -q -p typeslides-doc --example keep_ink -- \
  "$job/ink-probe.pptx" "$job/base.pptx" 0) || exit 2
python3 -I "$here/brushes.py" "$job/base.pptx" "$job" "$@" || exit 2
decks=()
for name in "$@"; do decks+=("b-$name.pptx"); done
typeslides_ppt_launch
BRUSH_PNG=1 python3 -I "$here/brush_run.py" "$job" "$out" "${decks[@]}" || exit 1
