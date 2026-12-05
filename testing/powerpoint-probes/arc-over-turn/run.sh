#!/bin/bash
# Usage: ./run.sh <work-dir> <reference binary>. <work-dir> is inside PowerPoint's container. Writes the
# deck, has PowerPoint draw it through testing/reference render (which takes the PowerPoint lock
# itself), and prints readings.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
python3 -I "$here/make_deck.py" "$dir" || exit 1
"$2" render "$dir/arc-over-turn.pptx" --out "$dir/out" --repo-root "$dir" || exit 1
python3 -I "$here/read.py" "$dir/out/arc-over-turn" "$dir/cases.json"
