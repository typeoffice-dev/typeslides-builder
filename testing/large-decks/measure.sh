#!/bin/bash
# Usage: measure.sh <out-dir>
# Writes the large decks into <out-dir> (make_decks.py) and measures their import natively and
# built for wasm32-wasip1 under Node's WASI (measure_import, run_wasi.mjs), printing one table
# each and the machine they ran on.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
out="$(mkdir -p "${1:?out dir}" && cd "$1" && pwd)"
python3 -I "$here/make_decks.py" "$out"
cd "$repo"
cargo build -q --release -p typeslides-doc --example measure_import
cargo build -q --release --target wasm32-wasip1 -p typeslides-doc --example measure_import
decks=()
while IFS= read -r d; do
  decks+=("$d")
done < "$out/decks.txt"
echo "native"
target/release/examples/measure_import "${decks[@]}"
echo "wasm32-wasip1, Node $(node --version)"
node --no-warnings "$here/run_wasi.mjs" target/wasm32-wasip1/release/examples/measure_import.wasm "$out" "${decks[@]}"
echo "machine: $(uname -sm), $(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -p), $(( $(sysctl -n hw.memsize 2>/dev/null || echo 0) / 1073741824 )) GB"
