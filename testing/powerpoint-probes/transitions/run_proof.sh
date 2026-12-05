#!/bin/bash
# Usage: ./run_proof.sh <written.pptx> <work-dir>. <written.pptx> is the deck the test
# every_measured_transition_is_written_as_powerpoint_saved_it_and_reads_back_the_same
# (crates/typeslides-doc/tests/tsx_deck/transitions.rs) leaves in its temporary directory as
# transitions.pptx; <work-dir> is inside PowerPoint's container. Has PowerPoint save a copy
# through save_checked.sh under the PowerPoint lock, then compares the copy's transitions with the deck's
# into proof.json.
set -u
deck="$1"
dir="$2"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$dir/saved"
cp "$deck" "$dir/proof.pptx"
start=$(date +%s)
"$here/save_checked.sh" "$dir/proof.pptx" "$dir/saved/proof.pptx" || exit 1
echo "proof: $(( $(date +%s) - start )) s"
python3 -I "$here/read_proof.py" "$dir/proof.pptx" "$dir/saved/proof.pptx" "$here/proof.json"
