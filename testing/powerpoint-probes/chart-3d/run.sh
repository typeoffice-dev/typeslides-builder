#!/bin/bash
# Usage: ./run.sh <work-dir> [<deck>...]
# <work-dir> is inside PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...).
# Writes the decks, has PowerPoint draw the named decks (every deck when none is named) through
# testing/reference render, which takes the PowerPoint lock itself, one deck per hold (do not wrap
# this in lockf), and reads the result into readings.json. `$REFERENCE` names a built reference
# binary to use instead of `cargo run`. The decks are checked by testing/ooxml-validate first.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir/decks"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
# PowerPoint opens only decks the Open XML SDK validator passes.
(cd "$repo/testing/ooxml-validate" && dotnet run -c Release -- "$dir/decks") || exit 1
decks=()
if [ $# -eq 0 ]; then
  decks=("$dir"/decks/*.pptx)
else
  for name in "$@"; do decks+=("$dir/decks/$name.pptx"); done
fi
start=$(date +%s)
for deck in "${decks[@]}"; do
  if [ -n "${REFERENCE:-}" ]; then
    "$REFERENCE" render "$deck" --out "$dir/out" --repo-root "$dir/decks" || exit 1
  else
    cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$deck" \
      --out "$dir/out" --repo-root "$dir/decks" || exit 1
  fi
done
echo "chart-3d: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json"
