#!/bin/bash
# Usage: ./run.sh <work-dir> [--ours <dir>]. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has
# PowerPoint draw them through testing/reference render (which takes the PowerPoint lock
# itself, one deck per hold; do not wrap this in lockf) and reads the result into
# readings.json. The deck whose overlay names a missing picture goes last, since PowerPoint
# may stop at a repair prompt on it.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir"
python3 -I "$here/make_decks.py" "$dir" || exit 1
start=$(date +%s)
cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render \
  "$dir/text-fills.pptx" "$dir/preset-shadows.pptx" "$dir/fill-overlays.pptx" \
  "$dir/overlay-dangling.pptx" --out "$dir/out" --repo-root "$dir"
echo "fills-and-shadows: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/manifest.json" "$dir/out" "$here/readings.json" "$@"
