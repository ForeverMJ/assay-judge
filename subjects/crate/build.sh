#!/usr/bin/env bash
# Build the test executables of a cargo workspace with one file replaced: build.sh SOURCE OUTPUT
# Env: CRATE_REPO (pristine checkout), CRATE_FILE (path of the replaced file inside it),
#      CRATE_TEST (cargo test arguments), CRATE_SLOTS (folder for worker copies), CRATE_JOBS.
# Each worker copy is mounted at /w in the sandbox, so paths and therefore bytes do not depend on it.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
mkdir -p "$CRATE_SLOTS"
for ((i = 0; i < CRATE_JOBS; i++)); do
  exec 9>"$CRATE_SLOTS/$i.lock"
  if flock -n 9; then slot="$CRATE_SLOTS/$i"; break; fi
done
[ -n "${slot:-}" ] || { echo "no free slot"; exit 3; }
if [ ! -d "$slot" ]; then cp -a "$CRATE_REPO" "$slot.tmp" && mv "$slot.tmp" "$slot"; fi
# a build killed by a timeout never restores its file: put back every changed file first
git -C "$slot" diff --name-only | while read -r f; do cp -p "$CRATE_REPO/$f" "$slot/$f"; done
cp "$1" "$slot/$CRATE_FILE"
# shellcheck disable=SC2086
"$here/../sandbox.sh" "$slot" env CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 \
  cargo test --locked $CRATE_TEST --no-run --message-format=json > "$slot/.build.json" 2> "$slot/.build.log" \
  || { tail -c 3000 "$slot/.build.log"; cp "$CRATE_REPO/$CRATE_FILE" "$slot/$CRATE_FILE"; exit 1; }
python3 "$here/pack.py" "$slot" "$2"
cp "$CRATE_REPO/$CRATE_FILE" "$slot/$CRATE_FILE"
