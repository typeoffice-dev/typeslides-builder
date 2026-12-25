#!/usr/bin/env bash
# Run every merge gate at once, one lane each, and report each lane's time.
# The longest lane sets the wall time; split it rather than wait for it.
set -u
cd "$(dirname "$0")/.."
log=${1:-target/gates}
mkdir -p "$log"

lane() {
  local name=$1; shift
  local start=$SECONDS
  if "$@" >"$log/$name.log" 2>&1; then status=pass; else status=FAIL; fi
  printf '%-8s %-4s %4ss\n' "$name" "$status" $((SECONDS - start)) >>"$log/summary"
}

# rquickjs builds QuickJS from C for wasm32, which needs a clang with that target.
# Apple's clang has none; Homebrew's LLVM does.
if ! clang --print-targets 2>/dev/null | grep -q wasm32 && command -v brew >/dev/null; then
  llvm=$(brew --prefix llvm 2>/dev/null)
  if [ -x "$llvm/bin/clang" ]; then
    export CC_wasm32_unknown_unknown="$llvm/bin/clang" AR_wasm32_unknown_unknown="$llvm/bin/llvm-ar"
  fi
fi

# The TypeCORE checkout the workspace builds with (testing/typecore_checkout.py). The font
# fetcher and the model generator are TypeCORE's; scripts/model-gen.json is the presentation's
# configuration of the generator.
typecore=$(python3 -I testing/typecore_checkout.py) || exit 1
# The tests read TypeCORE's fixtures, probes and schemas from this checkout rather than each
# asking cargo for it.
export TYPECORE_DIR="$typecore"

: >"$log/summary"
# The tests measure in the app font set, so the pinned files are fetched (or checked) first.
if ! python3 -I "$typecore/scripts/fetch-fonts.py" --dest "${TYPECORE_FONTS:-target/fonts}" >"$log/fonts.log" 2>&1; then
  echo "fonts    FAIL: TypeCORE's scripts/fetch-fonts.py, see $log/fonts.log"
  exit 1
fi
lane fmt cargo fmt --all --check &
lane schemas python3 -I "$typecore/testing/schemas/verify.py" &
lane python bash -c 'for d in testing/coverage testing/schema-instances testing/powerpoint-open testing/powerpoint-probes testing/package-files; do python3 -m unittest discover -s "$d" -p "test_*.py" || exit 1; done' &
lane facets python3 -I "$typecore/tools/model-gen/facets.py" "$typecore/testing/schemas/open-xml-sdk" "$typecore/testing/schemas/ecma-376" crates/typeslides-model/src/schema=crates/typeslides-model/src/facets --config=scripts/model-gen.json --check &
lane roots python3 -I "$typecore/tools/model-gen/roots.py" "$typecore/testing/schemas/open-xml-sdk" --document=crates/typeslides-model/src/schema=crates/typeslides-pptx/src/roots.rs --config=scripts/model-gen.json --check &
CARGO_TARGET_DIR=target/gates-clippy lane clippy cargo clippy --workspace --all-targets -- -D warnings &
# nextest runs no doctests (a compile_fail doctest pins a type rule), so the doc lane follows
# the tests in their target directory, reusing what they compiled. The tests run on copies of
# the repository's decks: the decks lane fails when a file under testing/decks, ignored ones
# included, is added, changed or removed while they run.
(decks=$(git status --porcelain --ignored --untracked-files=all -- testing/decks)
 CARGO_TARGET_DIR=target/gates-test lane test cargo nextest run --workspace --no-tests=pass --no-fail-fast
 CARGO_TARGET_DIR=target/gates-test lane doc cargo test --doc --workspace
 lane decks bash -c '[ "$(git status --porcelain --ignored --untracked-files=all -- testing/decks)" = "$1" ] || { echo "the tests changed testing/decks:"; git status --short --ignored --untracked-files=all -- testing/decks; exit 1; }' decks "$decks") &
CARGO_TARGET_DIR=target/gates-wasm lane wasm cargo check --target wasm32-unknown-unknown --workspace --exclude typeslides-cli --exclude typeslides-eval &
wait
sort -k3 -n -r "$log/summary"
! grep -q FAIL "$log/summary"
