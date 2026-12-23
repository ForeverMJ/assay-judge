#!/bin/sh
# Run one ripgrep integration test against BIN/rg: run-test.sh SRC TEST BIN
# tests/util.rs (Dir::bin) reads CARGO_BIN_EXE_rg at run time, so the test can point at any rg.
# Each run gets its own TMPDIR: the test folder is $TMPDIR/ripgrep-tests/<name>/<n>, which would
# otherwise collide between parallel runs of the same test.
t=$("$(dirname "$0")"/testbin.sh "$1")
[ -n "$t" ] || exit 99
bin=$(cd "$3" && pwd) || exit 99
tmp=$(mktemp -d "${TMPDIR:-/tmp}/rgcheck.XXXXXX") || exit 99
trap 'rm -rf "$tmp"' EXIT
cd "$tmp" || exit 99
env -u CROSS_RUNNER -u RIPGREP_CONFIG_PATH TMPDIR="$tmp" CARGO_BIN_EXE_rg="$bin/rg" \
  "$t" -q --exact "$2" --test-threads 1 </dev/null
