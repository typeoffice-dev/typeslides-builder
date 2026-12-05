#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Builds the base package with
# `typeslides new` and `typeslides export`, writes the decks, has PowerPoint draw them through
# testing/reference render (which takes the PowerPoint lock itself, one deck per hold; do not wrap
# this in lockf) and reads the result into readings.json. `$REFERENCE` names a built reference
# binary and `$TYPESLIDES_CLI` a built typeslides to use instead of `cargo run`.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir"
cli() {
  if [ -n "${TYPESLIDES_CLI:-}" ]; then "$TYPESLIDES_CLI" "$@"; else cargo run -q -p typeslides-cli --manifest-path "$repo/Cargo.toml" -- "$@"; fi
}
rm -rf "${dir:?}/base"
typeslides new "$dir/base" || exit 1
typeslides export "$dir/base" "$dir/base.pptx" || exit 1
python3 -I "$here/make_decks.py" "$dir/base.pptx" "$dir" || exit 1
start=$(date +%s)
for deck in "$dir"/decks/*.pptx; do
  if [ -n "${REFERENCE:-}" ]; then
    "$REFERENCE" render "$deck" --out "$dir/out" --repo-root "$dir/decks" || exit 1
  else
    cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$deck" \
      --out "$dir/out" --repo-root "$dir/decks" || exit 1
  fi
done
echo "path-validity: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir" "$here/readings.json"
