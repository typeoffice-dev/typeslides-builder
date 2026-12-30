#!/bin/bash
# Usage: ./run.sh <work-dir> [--decks <deck>,<deck>...] [--materials <material>,...] [--rows <dir>].
# <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has PowerPoint
# draw every part through testing/reference render (which takes the PowerPoint lock itself, one
# part per hold; do not wrap this in lockf), retrying a part once, and reads the renders into
# readings.json. A part of more than about 100 slides sometimes stopped at an empty dialog in
# the reference tool, which is why the decks are split.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
reference=(cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" --)
[[ -n "${TYPESLIDES_REFERENCE:-}" ]] && reference=("$TYPESLIDES_REFERENCE")
screen="$repo/target/probes/screen-windows"
[[ -x "$screen" ]] || { mkdir -p "$(dirname "$screen")" &&
  swiftc -O -o "$screen" "$repo/testing/powerpoint-probes/screen-windows.swift" || exit 1; }
decks=()
[[ "${1:-}" == --decks ]] && { decks=(--decks "$2"); shift 2; }
materials=()
[[ "${1:-}" == --materials ]] && { materials=(--materials "$2"); shift 2; }
mkdir -p "$dir"
parts=()
if (( ${#decks[@]} )); then
  made=""
  for deck in ${decks[1]//,/ }; do
    if [[ "$deck" == lit-faces ]]; then
      python3 -I "$here/make_lit_decks.py" "$dir/$deck" || exit 1
      parts+=("$dir/$deck/$deck.pptx")
    else
      made+="${made:+,}$deck"
    fi
  done
  if [[ -n "$made" ]]; then
    python3 -I "$here/make_decks.py" "$dir" --decks "$made" ${materials[@]+"${materials[@]}"} || exit 1
    for deck in ${made//,/ }; do parts+=("$dir/$deck"/"$deck"-[0-9][0-9].pptx); done
  fi
else
  python3 -I "$here/make_decks.py" "$dir" ${materials[@]+"${materials[@]}"} || exit 1
  parts=("$dir"/*/*-[0-9][0-9].pptx)
fi
start=$(date +%s)
for part in "${parts[@]}"; do
  deck="$(dirname "$part")"
  for try in 1 2; do
    "${reference[@]}" render "$part" --out "$deck/out" --repo-root "$deck" > /dev/null 2>&1 \
      && [[ -s "$deck/out/$(basename "$part" .pptx)/deck.pdf" ]] && break
    # The reference tool cancels the dialogs it lists; a prompt PowerPoint draws without
    # listing it stays on screen, and the run stops for a person to look. A window seen for a
    # moment while a deck closes is gone 30 s later.
    sleep 10
    if [[ -n "$("$screen")" ]]; then
      sleep 20
      [[ -n "$("$screen")" ]] && { echo "three-d-scenes: a PowerPoint window is on screen after $part" >&2; exit 2; }
    fi
    [[ $try == 2 ]] && { echo "three-d-scenes: $part failed twice" >&2; exit 1; }
  done
done
echo "three-d-scenes: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir" "$here/readings.json" ${decks[@]+"${decks[@]}"} ${materials[@]+"${materials[@]}"} "$@"
