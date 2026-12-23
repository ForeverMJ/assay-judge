#!/bin/sh
# By-hand reproduction of findings/fish.md: runs single littlecheck tests against the real fish behind small
# wrappers that break it on purpose, and prints whether each test still passes. Then applies tests-fix.diff
# and runs the same tests again.
# Usage: repro.sh FISH_SRC   (FISH_SRC: the fish checkout, built with cargo build --release)
# Works on a copy of FISH_SRC's sources in a temporary folder, so the checkout's tests/.last-check-all-files
# is left alone. Needs python3; runs outside the sandbox.
src=$(cd "$1" && pwd) || exit 2
rel=$src/target/release
here=$(cd "$(dirname "$0")" && pwd)
w=$(mktemp -d "${TMPDIR:-/tmp}/fishrepro.XXXXXX") || exit 2
trap 'rm -rf "$w"' EXIT
mkdir "$w/tree"
(cd "$src" && tar cf - --exclude=./target --exclude=./.git --exclude=./tests/.last-check-all-files .) | tar xf - -C "$w/tree"

wrapper() {  # wrapper NAME BODY: a folder NAME holding fish (a script running BODY), fish_indent, fish_key_reader
  mkdir "$w/$1"; cp "$rel/fish_indent" "$rel/fish_key_reader" "$w/$1/"
  printf '#!/bin/sh\n%s\n' "$2" > "$w/$1/fish"; chmod +x "$w/$1/fish"
}
wrapper real      "exec \"$rel/fish\" \"\$@\""
# a fish that does nothing
wrapper exit1     "exit 1"
# the real fish, except that 'fish -c CMD' does nothing and exits 0
wrapper no-c      "[ \"\$1\" = -c ] && exit 0; exec \"$rel/fish\" \"\$@\""
# the real fish, except that 'fish -n FILE' rejects every file, silently
wrapper reject-n  "[ \"\$1\" = -n ] && exit 1; exec \"$rel/fish\" \"\$@\""
# the real fish, but a failing run ends in SIGABRT instead of exit status 1
wrapper abort     "\"$rel/fish\" \"\$@\"; s=\$?; [ \$s -ne 0 ] && kill -ABRT \$\$; exit \$s"
# the real fish with exit status 0 and 1 swapped
wrapper invert    "\"$rel/fish\" \"\$@\" && exit 1; exit 0"
# the real fish; counts the files given to 'fish -n'
wrapper count-n   "[ \"\$1\" = -n ] && echo x >> \"$w/n-calls\"; exec \"$rel/fish\" \"\$@\""

check() {  # check WRAPPER TEST
  rm -f "$w/tree/tests/.last-check-all-files"
  if (cd "$w/tree" && python3 tests/test_driver.py --max-concurrency 1 "$w/$1" "tests/checks/$2.fish") >/dev/null 2>&1
  then v="passes"; else v="fails"; fi
  printf '%-9s %-32s %s\n' "$1" "$2" "$v"
}
run_all() {
  for t in threads output-buffering check-all-fish-files __fish_tried_to_embed_manpages math; do
    check exit1 $t
  done
  check no-c     output-buffering
  check reject-n check-all-fish-files
  for t in threads output-buffering check-all-fish-files __fish_tried_to_embed_manpages; do
    check real $t
  done
}

echo "== tests as they are"
run_all
check abort  stack-overflow
check invert stack-overflow
check invert status
"$rel/fish" "$w/tree/tests/checks/stack-overflow.fish" >/dev/null 2>&1
echo "real fish on stack-overflow.fish exits $?"
rm -f "$w/tree/tests/.last-check-all-files"
for i in 1 2; do
  : > "$w/n-calls"
  (cd "$w/tree" && python3 tests/test_driver.py --max-concurrency 1 "$w/count-n" tests/checks/check-all-fish-files.fish) >/dev/null 2>&1
  echo "check-all-fish-files, run $i in the same tree: $(wc -l < "$w/n-calls") files checked"
done

echo "== with tests-fix.diff"
(cd "$w/tree" && patch -s -p1 < "$here/tests-fix.diff") || exit 1
run_all
