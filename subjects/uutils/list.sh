#!/bin/sh
# List the integration tests of one utility: list.sh REPO UTIL (REPO built with `cargo test --no-run`)
tests=$(ls "$1"/target/debug/deps/tests-* | grep -v '\.d$' | head -1)
"$tests" --list 2>/dev/null | sed -n "s/^\(test_$2::.*\): test\$/\1/p"
