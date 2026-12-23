#!/bin/sh
# By-hand reproduction of findings/ripgrep.md: runs single integration tests against the real rg
# behind small wrappers that break it on purpose, and prints whether each test still passes.
# Usage: repro.sh SRC   (SRC: the ripgrep checkout, built as described in checkup.toml)
src=$(cd "$1" && pwd) || exit 2
rg=$src/target/debug/rg
here=$(cd "$(dirname "$0")" && pwd)
w=$(mktemp -d "${TMPDIR:-/tmp}/rgrepro.XXXXXX") || exit 2
trap 'rm -rf "$w"' EXIT

wrapper() { mkdir "$w/$1"; printf '#!/bin/sh\n%s\n' "$2" > "$w/$1/rg"; chmod +x "$w/$1/rg"; }
# the real rg, but die from SIGSEGV whenever it would have exited 1 or 2
wrapper segv "\"$rg\" \"\$@\"; s=\$?; [ \$s -ne 0 ] && kill -SEGV \$\$; exit \$s"
# the real rg, but exit 101 (a Rust panic in a debug build) whenever it would have failed
wrapper panic "\"$rg\" \"\$@\"; s=\$?; [ \$s -ne 0 ] && exit 101; exit \$s"
# the real rg with binary detection turned off
wrapper text "exec \"$rg\" --text \"\$@\""
# the real rg with its error messages dropped
wrapper nostderr "exec \"$rg\" \"\$@\" 2>/dev/null"

check() {  # check WRAPPER TEST
  if "$here/run-test.sh" "$src" "$2" "$w/$1" >/dev/null 2>&1; then v="passes"; else v="fails"; fi
  printf '%-9s %-45s %s\n' "$1" "$2" "$v"
}
check segv     misc::ignore_git
check panic    misc::ignore_git
check segv     regression::r483_non_matching_exit_code
check segv     misc::max_filesize_parse_error_length
check text     max_bytes::max_bytes_binary_quick
check nostderr input::in_non_existing_file
