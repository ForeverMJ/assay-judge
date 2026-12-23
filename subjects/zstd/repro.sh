#!/bin/sh
# Reproduce findings/zstd.md by hand: run the affected tests against small broken zstds, first as
# they are, then with test-fixes.patch applied. Env: ZSTD_SRC, a built zstd clone (see checkup.toml).
# Each line prints how many of the tests passed (a broken zstd should pass none) and how many times
# zstd was called (it shows whether a test got past its guard).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
real=$ZSTD_SRC/programs/zstd
work=$(mktemp -d "${TMPDIR:-/tmp}/zstd-repro.XXXXXX")
trap 'rm -rf "$work"' EXIT INT TERM

# The tests call zstd under several names (gzip, zstdcat, ...), and zstd acts on the name, so the
# fakes hand over to a link with the name they were called by.
mkdir "$work/links"
for name in $(cd "$ZSTD_SRC/tests/cli-tests" && python3 -I -B -c 'import sys; sys.path.insert(0, "."); import run; print(*run.ZSTD_SYMLINKS)'); do
    ln -s "$real" "$work/links/$name"
done
# fake NAME BODY: a folder $work/NAME holding a "zstd" script that runs BODY, then the real zstd
fake() {
    mkdir -p "$work/$1"
    printf '#!/bin/sh\necho >> "%s/%s.calls"\n%s\nexec "%s/links/$(basename "$0")" "$@"\n' "$work" "$1" "$2" "$work" > "$work/$1/zstd"
    chmod +x "$work/$1/zstd"
}
fake real ':'
fake crash 'kill -SEGV $$'
fake banner 'if [ "$*" = --version ]; then "'"$real"'" --version | sed "s/ (64-bit)//"; exit 0; fi'
fake segv-on-t 'for a; do [ "$a" = -t ] && kill -SEGV $$; done'
fake no-gzip 'case $(basename "$0") in gzip) echo "gzip mode broken" >&2; exit 1;; esac'
fake no-format-gzip 'for a; do [ "$a" = --format=gzip ] && { echo "gzip format broken" >&2; exit 1; }; done'
fake reserved-ok 'for a; do case $a in reserved-size.zst|error-size.zst) printf ABC; exit 0;; esac; done'
fake t-ok 'for a; do [ "$a" = -t ] && exit 0; done'
fake gzip-keeps-name 'case $(basename "$0") in gzip)
  for a; do shift; case $a in -n|--no-name) ;; *) set -- "$@" "$a";; esac; done
  exec gzip "$@";; esac'

guarded="create dst-rm recursive-source search-only sigint source-rm source-size"
guarded=$(for t in $guarded; do printf 'file-handling/%s-parent-race.sh ' "$t"; done)
guarded="$guarded file-handling/recursive-readdir.sh file-handling/source-identity.sh"

count() {  # count FAKE TEST...: how many of the tests pass, and how often zstd was called
    f=$1; shift; n=0; : > "$work/$f.calls"
    for t; do sh "$here/run.sh" "$work/$f" "$t" > /dev/null 2>&1 && n=$((n + 1)); done
    echo "$n of $# ($(wc -l < "$work/$f.calls") calls)"
}
row() {  # row FAKE TEST...
    printf '%-16s as is: %-20s fixed: %s\n' "$1" "$(count "$@")" "$(ZSTD_TESTS_PATCH=$here/test-fixes.patch count "$@")"
}
row real $guarded decompression/detectErrors.sh compression/gzip-compat.sh compression/basic.sh compression/format.sh \
    decompression/reserved-content-size.sh dictionaries/tiny-dictionary.sh
row reserved-ok decompression/reserved-content-size.sh
row t-ok dictionaries/tiny-dictionary.sh
row crash $guarded
row banner $guarded
row segv-on-t decompression/detectErrors.sh
row no-gzip compression/gzip-compat.sh compression/basic.sh
row gzip-keeps-name compression/gzip-compat.sh
row no-format-gzip compression/format.sh
