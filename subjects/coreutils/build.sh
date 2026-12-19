#!/usr/bin/env bash
# Build the uutils multicall binary with one source file replaced: build.sh SOURCE OUTPUT
# Env: CU_REPO (pristine checkout, already built), CU_FILE (replaced file inside it),
#      CU_FEATURES (cargo features), CU_SLOTS (folder for worker copies), CU_JOBS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
mkdir -p "$CU_SLOTS"
for ((i = 0; i < CU_JOBS; i++)); do
  exec 9>"$CU_SLOTS/$i.lock"
  if flock -n 9; then slot="$CU_SLOTS/$i"; break; fi
done
[ -n "${slot:-}" ] || { echo "no free slot"; exit 3; }
if [ ! -d "$slot" ]; then cp -a "$CU_REPO" "$slot.tmp" && mv "$slot.tmp" "$slot"; fi
# a build killed by a timeout never restores its file: put back every changed file first
git -C "$slot" diff --name-only | while read -r f; do cp -p "$CU_REPO/$f" "$slot/$f"; done
cp "$1" "$slot/$CU_FILE"
restore() { cp -p "$CU_REPO/$CU_FILE" "$slot/$CU_FILE"; }
"$here/../sandbox.sh" "$slot" env CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 \
  cargo build --locked --no-default-features --features "$CU_FEATURES" > "$slot/.build.log" 2>&1 \
  || { tail -c 3000 "$slot/.build.log"; restore; exit 1; }
cp "$slot/target/debug/coreutils" "$2"
restore
