#!/bin/sh
# Run one zstd CLI test (e.g. basic/help.sh) against the program in folder $1.
# Usage: run.sh BIN_FOLDER TEST. Env: ZSTD_SRC, a built zstd clone (see checkup.toml);
# ZSTD_TESTS_PATCH (optional), a patch applied to the copy of the tests, such as test-fixes.patch.
# run.py writes its zstd links and scratch folders inside the test folder, and assay runs tests
# (and repeats) in parallel, so each run gets a private copy of tests/cli-tests under $TMPDIR.
set -eu
bin=$1; test=$2
src=$ZSTD_SRC
tmp=$(mktemp -d "${TMPDIR:-/tmp}/zstd-cli.XXXXXX")
trap 'rm -rf "$tmp"' EXIT INT TERM
cp -r "$src/tests/cli-tests" "$tmp/t"
rm -rf "$tmp/t/bin/symlinks" "$tmp/t/scratch"
if [ -n "${ZSTD_TESTS_PATCH:-}" ]; then
    (cd "$tmp/t" && patch -s -p3 < "$ZSTD_TESTS_PATCH" && chmod +x ./*/*.sh)
fi
python3 "$src/tests/cli-tests/run.py" --test-dir "$tmp/t" --zstd "$bin/zstd" \
    --datagen "$src/tests/datagen" --zstdgrep "$src/programs/zstdgrep" --zstdless "$src/programs/zstdless" \
    --timeout 120 "$test"
