#!/bin/sh
# Provisions the pinned rasterizers the visual regression tests (testing/vrt, testing/reference)
# measure with: `rsvg-convert` (librsvg), taken as a prebuilt package of conda-forge into one
# folder, so nothing is compiled (Homebrew's librsvg builds LLVM from source on a machine without
# a bottle for it), and `pdftocairo` (poppler), which must already be on the `PATH` at the pinned
# version: conda-forge carries no poppler 26.08.0, so the script never installs one and removes
# any poppler from its folder, where it would shadow the pinned one.
#
#   scripts/vrt-tools.sh [--check]
#
# The folder is `$TYPESLIDES_TOOLS` (default `$HOME/.local/opt/typeslides-tools`); put its `bin` first on the
# `PATH` when running the tests:
#
#   PATH="$HOME/.local/opt/typeslides-tools/bin:$PATH" cargo run --manifest-path testing/vrt/Cargo.toml -- --against svg
#
# `micromamba` (a single static binary; `brew install micromamba` has a bottle) is found on the
# `PATH` or at `$MICROMAMBA`. With `--check` nothing is installed: the script only reports whether
# the folder holds the pinned versions. Exit 0 when it does, 1 when it does not, 2 on a usage or
# environment error.
set -eu

POPPLER=26.08.0
LIBRSVG=2.62.4
ROOT="${TYPESLIDES_TOOLS:-$HOME/.local/opt/typeslides-tools}"

pinned() {
  [ -x "$ROOT/bin/rsvg-convert" ] || return 1
  # The version lines are read into variables: a reader that stops early would end the tool
  # with a broken pipe. `pdftocairo` is the one a run resolves with the folder's `bin` first.
  poppler_line=$(PATH="$ROOT/bin:$PATH" pdftocairo -v 2>&1 || true)
  rsvg_line=$("$ROOT/bin/rsvg-convert" --version 2>&1 || true)
  case "$poppler_line" in *"pdftocairo version $POPPLER"*) ;; *) return 1 ;; esac
  case "$rsvg_line" in *"rsvg-convert version $LIBRSVG"*) ;; *) return 1 ;; esac
}

case "${1:-}" in
  --check)
    if pinned; then
      echo "ok: pdftocairo $POPPLER and rsvg-convert $LIBRSVG resolve with $ROOT/bin first on the PATH"
      exit 0
    fi
    echo "missing: pdftocairo $POPPLER (first on the PATH after $ROOT/bin) and rsvg-convert $LIBRSVG in $ROOT/bin (run scripts/vrt-tools.sh; poppler $POPPLER itself is installed outside it)" >&2
    exit 1
    ;;
  "") ;;
  *)
    echo "usage: scripts/vrt-tools.sh [--check]" >&2
    exit 2
    ;;
esac

if pinned; then
  echo "pdftocairo $POPPLER and rsvg-convert $LIBRSVG resolve with $ROOT/bin first on the PATH already"
  exit 0
fi

MM="${MICROMAMBA:-$(command -v micromamba || true)}"
if [ -z "$MM" ] || [ ! -x "$MM" ]; then
  echo "micromamba not found: install it (brew install micromamba) or set MICROMAMBA to its binary" >&2
  exit 2
fi

# `--override-channels` keeps the solve to conda-forge whatever the user's own configuration says.
"$MM" create -y -p "$ROOT" --override-channels -c conda-forge "librsvg=$LIBRSVG"
if ! pinned; then
  echo "rsvg-convert $LIBRSVG is installed in $ROOT/bin, but pdftocairo $POPPLER is not first on the PATH: install poppler $POPPLER (conda-forge has none) and put it on the PATH" >&2
  exit 1
fi
echo "rsvg-convert $LIBRSVG installed in $ROOT/bin; pdftocairo $POPPLER resolves with it first on the PATH"
