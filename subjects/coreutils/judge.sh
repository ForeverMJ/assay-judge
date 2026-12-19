#!/usr/bin/env bash
# Run the pristine integration tests of one utility against a built binary: judge.sh BINARY
# Env: CU_REPO, CU_UTIL (e.g. uniq). The test executable is the pristine one, built beforehand.
# The multicall binary picks the utility from its own name, so it is linked in as "coreutils".
set -euo pipefail
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
ln "$(readlink -f "$1")" "$work/coreutils" 2>/dev/null || cp "$1" "$work/coreutils"
tests=$(ls "$CU_REPO"/target/debug/deps/tests-* | grep -v '\.d$' | head -1)
SANDBOX_RO="$work" "$(dirname "$(readlink -f "$0")")/../sandbox.sh" "$CU_REPO" \
  env UUTESTS_BINARY_PATH="$work/coreutils" "/w/${tests#"$CU_REPO"/}" -q --test-threads=4 "test_${CU_UTIL}::"
