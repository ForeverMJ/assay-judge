#!/bin/sh
# Print the newest integration test binary of a ripgrep checkout: testbin.sh SRC
ls -t "$1"/target/debug/deps/integration-* 2>/dev/null | grep -v '\.d$' | head -1
