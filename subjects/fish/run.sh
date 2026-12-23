#!/bin/sh
# Run one littlecheck test of fish, tests/checks/TEST.fish, against the fish in BIN, in the sandbox:
#   run.sh FISH_SRC TEST BIN
# tests/test_driver.py wants fish, fish_indent and fish_key_reader in one folder: the real fish_indent and
# fish_key_reader are copied into BIN next to the program under test, so %fish in every #RUN line, and
# $fish inside the tests, is BIN/fish.
src=$1; test=$2; bin=$3
for b in fish_indent fish_key_reader; do
  [ -e "$bin/$b" ] || cp "$src/target/release/$b" "$bin/$b"
done
SANDBOX_RW="$bin" exec "$(dirname "$0")/../sandbox.sh" "$src" \
  python3 tests/test_driver.py --max-concurrency 1 "$bin" "tests/checks/$test.fish"
