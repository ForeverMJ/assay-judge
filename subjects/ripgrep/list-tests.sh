#!/bin/sh
# Print the names of ripgrep's integration tests: list-tests.sh SRC
t=$("$(dirname "$0")"/testbin.sh "$1")
[ -n "$t" ] || { echo "no integration test binary under $1/target/debug/deps" >&2; exit 99; }
"$t" --list 2>/dev/null | sed -n 's/: test$//p'
