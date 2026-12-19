#!/bin/sh
# Run one integration test against the multicall binary in BIN, in the sandbox: run.sh REPO TEST BIN
tests=$(ls "$1"/target/debug/deps/tests-* | grep -v '\.d$' | head -1)
SANDBOX_RW="$3" exec "$(dirname "$0")/../sandbox.sh" "$1" \
  env UUTESTS_BINARY_PATH="$3/coreutils" "/w/${tests#"$1"/}" -q --exact "$2"
