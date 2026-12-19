#!/usr/bin/env bash
# Run every packed test executable against the pristine checkout: judge.sh ARTIFACT
# Each runs with its package folder as working directory, as cargo test does.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
tar -xf "$1" -C "$work"
SANDBOX_RO="$work $here" "$here/../sandbox.sh" "$CRATE_REPO" python3 "$here/run_tests.py" "$work"
