#!/bin/bash
# Usage: ./run_fallbacks.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the fallback probe's
# decks and has PowerPoint save a copy of each through save_checked.sh, taking the PowerPoint
# lock per deck so other users of PowerPoint run between them; DECKS names the decks to save
# (default every deck). The run stops at the first deck that does not save cleanly, then reads
# every saved copy into fallbacks.json.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$dir/saved"
python3 -I "$here/make_fallback_decks.py" "$dir" || exit 1
start=$(date +%s)
failed=0
for deck in ${DECKS:-p14 standard attrs-p14 p15 attrs-p15 morph attrs-p159 durations no-child no-child-durations prstTrans-unknown prstTrans-bare}; do
  "$here/save_checked.sh" \
    "$dir/fallback-$deck.pptx" "$dir/saved/fallback-$deck.pptx" || { failed=1; break; }
done
echo "fallbacks: $(( $(date +%s) - start )) s"
python3 -I "$here/read_fallbacks.py" "$dir" "$here/fallbacks.json"
exit $failed
